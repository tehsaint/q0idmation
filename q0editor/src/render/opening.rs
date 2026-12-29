//! Prepare the first visible keys while the user is opening a document.
//! Each tab owns its work. Workers only keep weak references to queued
//! drawings, so closing the tab or editing an asset cancels its pending work.

use super::dense_fills::{anchor_count, prepare_vector, reserve_bytes};
use super::{
    layer_endpoints, tween_geometry_bytes, CachedShapeTween, ShapeSpan, ShapeTweenGeometry,
    TweenSource, SHAPE_TWEEN_CACHE_SPANS,
};
use super::{
    Asset, CachedVectorGroupFill, HashMap, HashSet, LayerFrameIndex, ProjectV2, RenderLookup,
    Target, TextureCache, VectorAsset,
};
use q0s_format::{shape_tween::span_at, v2::Layer};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    mpsc::{self, Sender},
    Arc, Mutex, OnceLock, Weak,
};

const LOOKAHEAD: u32 = 24;
const MAX_VISITS: usize = 400_000;
const MAX_ANCHORS: usize = 1_000_000;
const MAX_MESH_BYTES: usize = 160 * 1024 * 1024;
const MAX_TWEEN_BYTES: usize = 32 * 1024 * 1024;
const MAX_DRAWINGS: usize = 8192;
const MAX_DRAWING_ANCHORS: usize = 65_536;

pub(super) struct TweenSample {
    t: f32,
    source: Arc<TweenSource>,
    ready: Mutex<Option<ShapeTweenGeometry>>,
}

impl TweenSample {
    /// Never make playback wait for a queue. If we got here first the
    /// normal renderer can sample the same plan immediately.
    pub(super) fn take(&self) -> Option<ShapeTweenGeometry> {
        self.ready.lock().ok()?.take()
    }
}

enum Task {
    Drawing(Weak<OpeningMesh>),
    Tween(Weak<TweenSample>),
}

impl Task {
    fn run(self, tween_bytes: &AtomicUsize) {
        match self {
            Self::Drawing(queued) => {
                if let Some(job) = queued.upgrade() {
                    job.get();
                }
            }
            Self::Tween(queued) => {
                if tween_bytes.load(Ordering::Relaxed) == 0 {
                    return;
                }
                let Some(sample) = queued.upgrade() else {
                    return;
                };
                let Some(geometry) = sample.source.geometry(sample.t) else {
                    return;
                };
                if reserve_bytes(tween_bytes, tween_geometry_bytes(&geometry)) {
                    if let Ok(mut slot) = sample.ready.lock() {
                        *slot = Some(geometry);
                    }
                }
            }
        }
    }
}

#[derive(Default)]
struct FirstUses<'a> {
    drawings: HashMap<u16, u32>,
    tweens: Vec<(u16, &'a Layer, ShapeSpan)>,
}

pub(super) struct OpeningMesh {
    source: VectorAsset,
    ready: OnceLock<Option<CachedVectorGroupFill>>,
    budget: Arc<AtomicUsize>,
}

impl OpeningMesh {
    fn get(&self) -> Option<CachedVectorGroupFill> {
        self.ready
            .get_or_init(|| prepare_vector(&self.source, &self.budget))
            .clone()
    }
}

/// Earliest use of each drawing in the initial playback window. Follow the
/// child's own clock and visit each symbol pose once, even in a repeated
/// crowd. Bound the scan independently of document duration.
fn first_uses<'a>(
    cache: &mut TextureCache,
    lookup: &RenderLookup<'a>,
    first: u32,
) -> FirstUses<'a> {
    let project = lookup.project;
    let mut uses = FirstUses::default();
    let Some(root) = lookup.q0rg(project.meta.entry_q0rg_id) else {
        return uses;
    };
    let mut visited = HashSet::new();
    let mut todo = Vec::new();
    let mut budget = MAX_VISITS;
    for tick in first..first.saturating_add(LOOKAHEAD).min(root.frame_count) {
        todo.push((root, tick));
        while let Some((q, frame)) = todo.pop() {
            if !visited.insert((q.q0rg_id, frame)) {
                continue;
            }
            for layer in &q.layers {
                if budget == 0 {
                    return uses;
                }
                budget -= 1;
                if layer.timeline_frame_count.is_some_and(|n| frame >= n)
                    || !project.layer_is_visible(q.q0rg_id, layer.layer_id)
                {
                    continue;
                }
                // Reuse the actual renderer's index on the first paint.
                // Only the current key needs scanning after the first visit.
                let index = match cache
                    .active_placement_indexes
                    .entry((q.q0rg_id, layer.layer_id))
                {
                    std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
                    std::collections::hash_map::Entry::Vacant(e) => {
                        let work = layer.placements.len() + layer.explicit_keyframes.len();
                        let Some(left) = budget.checked_sub(work) else {
                            return uses;
                        };
                        budget = left;
                        e.insert(LayerFrameIndex::new_for_q0v_assets(
                            layer,
                            &lookup.index.q0v_assets,
                        ))
                    }
                };
                let active = index.sources_at(frame);
                let Some(left) = budget.checked_sub(active.len()) else {
                    return uses;
                };
                budget = left;
                let mut morph = false;
                for &(key, i) in active {
                    let p = &layer.placements[i];
                    morph |= key < frame && p.tween.is_shape();
                    match p.target {
                        Target::Asset(id) => {
                            uses.drawings.entry(id).or_insert(tick);
                        }
                        Target::Q0rg(id) => {
                            if let Some(child) = lookup.q0rg(id) {
                                let start = index
                                    .playback_starts
                                    .as_ref()
                                    .map_or(key, |starts| starts[i]);
                                let local =
                                    p.fx.q0rg_playback.resolve(frame, start, child.frame_count);
                                todo.push((child, local));
                            }
                        }
                    }
                }
                if morph && uses.tweens.len() < SHAPE_TWEEN_CACHE_SPANS * LOOKAHEAD as usize {
                    let Some(left) =
                        budget.checked_sub(layer.placements.len() + layer.explicit_keyframes.len())
                    else {
                        return uses;
                    };
                    budget = left;
                    if let Some(span) = span_at(layer, frame) {
                        uses.tweens.push((q.q0rg_id, layer, span));
                    }
                }
            }
        }
    }
    uses
}

impl TextureCache {
    pub(crate) fn prepare_opening(
        &mut self,
        project: &ProjectV2,
        first: u32,
        revision: (u64, u64),
    ) {
        let lookup = RenderLookup::new(project, self.render_index(project, Some(revision)), false);
        let uses = first_uses(self, &lookup, first);
        let mut drawings = Vec::new();
        let mut total = 0;
        for asset in &project.assets {
            let Asset::Vector(v) = asset else { continue };
            let Some(&tick) = uses.drawings.get(&v.asset_id) else {
                continue;
            };
            if project.asset_appearances.contains_key(&v.asset_id)
                || !(v.fill.is_some() && v.stroke.is_none()
                    || v.fill.is_none() && v.stroke.is_some_and(|s| s.width > 0.))
            {
                continue;
            }
            let count = anchor_count(v);
            if count == 0 || count > MAX_DRAWING_ANCHORS {
                continue;
            }
            total += count;
            drawings.push((tick, std::cmp::Reverse(count), v));
        }
        if total < 512 && uses.tweens.is_empty() {
            return;
        }
        drawings.sort_unstable_by_key(|&(frame, size, _)| (frame, size));
        let tween_budget = if uses.tweens.is_empty() {
            0
        } else {
            MAX_TWEEN_BYTES
        };
        let tween_bytes = Arc::new(AtomicUsize::new(tween_budget));
        let budget = Arc::new(AtomicUsize::new(MAX_MESH_BYTES - tween_budget));
        // Start on the first drawing while the next ones are still being
        // copied. Large sprite sheets can have thousands of distinct fills.
        let workers = std::thread::available_parallelism()
            .map_or(1, |n| n.get())
            .saturating_sub(1)
            .clamp(1, 6)
            .min(drawings.len() + uses.tweens.len())
            .min(total.div_ceil(2000) + uses.tweens.len());
        let queues: Vec<_> = (0..workers)
            .filter_map(|_| {
                let (send, receive) = mpsc::channel::<Task>();
                let tween_bytes = Arc::clone(&tween_bytes);
                std::thread::Builder::new()
                    .name("q0editor-opening".into())
                    .spawn(move || {
                        for queued in receive {
                            queued.run(&tween_bytes);
                        }
                    })
                    .ok()?;
                Some(send)
            })
            .collect();
        if queues.is_empty() {
            return;
        }
        let mut remaining = MAX_ANCHORS;
        for (_, std::cmp::Reverse(count), v) in drawings {
            if count > remaining {
                continue;
            }
            if self.opening_meshes.len() >= MAX_DRAWINGS {
                break;
            }
            remaining -= count;
            let job = Arc::new(OpeningMesh {
                source: v.clone(),
                ready: OnceLock::new(),
                budget: budget.clone(),
            });
            let queue = &queues[self.opening_meshes.len() % queues.len()];
            if queue.send(Task::Drawing(Arc::downgrade(&job))).is_err() {
                break;
            }
            self.opening_meshes.insert(v.asset_id, job);
        }

        self.prepare_opening_tweens(&lookup, uses.tweens, &queues, remaining);
    }

    fn prepare_opening_tweens(
        &mut self,
        lookup: &RenderLookup<'_>,
        spans: Vec<(u16, &Layer, ShapeSpan)>,
        queues: &[Sender<Task>],
        mut remaining: usize,
    ) {
        let vector = |id| match lookup.asset(id) {
            Some(Asset::Vector(v)) => Some(v),
            _ => None,
        };
        let mut skipped = HashSet::new();
        let mut cursor = 0;
        for (q, layer, span) in spans {
            let key = (q, layer.layer_id, span.from, span.to);
            if skipped.contains(&key) {
                continue;
            }
            let i = if let Some(i) = self.shape_tweens.iter().position(|s| s.key == key) {
                i
            } else {
                let i = self.shape_tweens.len();
                if i >= SHAPE_TWEEN_CACHE_SPANS {
                    continue;
                }
                let endpoints = || layer_endpoints(layer, span, vector);
                // A source may split into several targets. Bound the input
                // to the contour pairing algorithm before cloning anything.
                let (mut count, mut anchors) = (0usize, 0usize);
                for (_, _, _, v) in endpoints() {
                    count += 1;
                    anchors += anchor_count(v);
                    if count > 32 || anchors > 8192 {
                        break;
                    }
                }
                if count > 32
                    || anchors > remaining
                    || anchors.saturating_mul(count) > 32_768
                    || anchors > 8192
                {
                    skipped.insert(key);
                    continue;
                }
                remaining -= anchors;
                self.shape_tweens.push_back(CachedShapeTween::new(
                    q,
                    layer.layer_id,
                    span,
                    endpoints(),
                ));
                i
            };
            let tween = &mut self.shape_tweens[i];
            let progress = span.t.to_bits();
            if tween.pending.contains_key(&progress) || tween.pending.len() >= LOOKAHEAD as usize {
                continue;
            }
            let sample = Arc::new(TweenSample {
                source: tween.source.clone(),
                t: span.t,
                ready: Mutex::new(None),
            });
            if queues[cursor % queues.len()]
                .send(Task::Tween(Arc::downgrade(&sample)))
                .is_ok()
            {
                tween.pending.insert(progress, sample);
            }
            cursor += 1;
        }
    }

    pub(super) fn invalidate_opening_asset(&mut self, asset_id: u16) {
        self.opening_meshes.remove(&asset_id);
        self.shape_tweens.retain(|tween| {
            !tween
                .source
                .endpoints
                .iter()
                .any(|(_, _, _, v)| v.asset_id == asset_id)
        });
    }

    // Consume once, directly into the ordinary mesh cache. A newly reached
    // drawing can start its own job immediately if the workers are busy.
    pub(super) fn take_opening_mesh(
        &mut self,
        vector: &VectorAsset,
    ) -> Option<CachedVectorGroupFill> {
        let job = self.opening_meshes.remove(&vector.asset_id)?;
        if job.source != *vector {
            return None;
        }
        job.get()
    }
}
