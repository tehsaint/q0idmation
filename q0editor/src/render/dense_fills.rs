//! Display meshes for detailed vector sheets. Editing, selection and export
//! keep their own geometry. A zoom or pan changes only the view transform.
use super::{
    build_cached_vector_render_geometry, flatten_path, pos2, tessellate_complex_fill,
    vector_conservative_local_bounds, Affine, Asset, CachedVectorGroupFill, Color32, HashMap,
    HashSet, Mesh, Pos2, Rect, StageView, Target, TextureCache, VectorAsset, Vertex,
};
use std::sync::atomic::{AtomicUsize, Ordering};

// At normal zoom most of the little curves of traced art need only one or
// two chords. Keep the error under a tenth of a logical screen pixel. Beyond
// that magnification use the editor's regular detailed mesh; keep both warm.
const LOCAL_TOLERANCE: f32 = 0.008;
const MAX_SCALE: f32 = 12.0;
const MIN_ANCHORS: usize = 128;
const PREPARE_BYTES: usize = 320 * 1024 * 1024;

/// CPU-side vector meshes that can travel from the importer to the UI thread.
#[derive(Default)]
pub struct PreparedVectors {
    dense: HashMap<u16, CachedVectorGroupFill>,
    fills: HashMap<u16, CachedVectorGroupFill>,
    strokes: HashMap<u16, CachedVectorGroupFill>,
    bounds: HashMap<u16, Option<(f32, f32, f32, f32)>>,
}

impl From<PreparedVectors> for TextureCache {
    fn from(prepared: PreparedVectors) -> Self {
        Self {
            dense_fills: prepared.dense,
            vector_group_fill_by_asset: prepared.fills,
            vector_group_stroke_by_asset: prepared.strokes,
            vector_bounds_by_asset: prepared.bounds,
            ..Self::default()
        }
    }
}

pub(super) fn anchor_count(vector: &VectorAsset) -> usize {
    vector.paths.iter().map(|p| p.anchors.len()).sum()
}

fn eligible(vector: &VectorAsset) -> bool {
    vector.fill.is_some() && vector.stroke.is_none()
}

fn adaptive(vector: &VectorAsset) -> bool {
    anchor_count(vector) >= MIN_ANCHORS
        || vector.paths.iter().any(|path| {
            path.closed
                && path.anchors.len() >= 3
                && path
                    .anchors
                    .iter()
                    .any(|a| a.in_handle.is_some() || a.out_handle.is_some())
        })
}

pub(super) fn fits_view(transform: Affine, view: &StageView) -> bool {
    let t = Affine::compose(view.screen_transform(), transform);
    // Bound the largest singular value, including skew and nonuniform scales.
    let (a, b, c, d) = (t.a11.abs(), t.a12.abs(), t.a21.abs(), t.a22.abs());
    (a + b).max(c + d) * (a + c).max(b + d) <= MAX_SCALE * MAX_SCALE
}

pub(super) fn build_fill(vector: &VectorAsset) -> Option<CachedVectorGroupFill> {
    let color = vector.fill?;
    let contours: Vec<Vec<Pos2>> = vector
        .paths
        .iter()
        .filter(|p| p.closed)
        .map(|path| {
            // A cut-out and its hole must use the same sampling, regardless
            // of the number of anchors elsewhere in either drawing. Keep
            // full detail on two-arc lenses so they cannot collapse to lines.
            let points = if path.anchors.len() < 3 {
                flatten_path(path)
            } else {
                q0s_format::geom::flatten_path_within(path, LOCAL_TOLERANCE, 1024)
            };
            points.into_iter().map(|v| pos2(v.x, v.y)).collect()
        })
        .collect();
    let mut triangles = tessellate_complex_fill(&contours)?;
    if triangles.indices.is_empty() {
        return None;
    }
    // Only the GPU mesh is retained. Don't also keep contours, positions
    // and another copy of the indices for every frame of the sheet.
    let mut bounds = Rect::NOTHING;
    let vertices = triangles
        .vertices
        .into_iter()
        .map(|v| {
            let pos = pos2(v.x, v.y);
            bounds.extend_with(pos);
            Vertex {
                pos,
                uv: Pos2::ZERO,
                color: Color32::WHITE,
            }
        })
        .collect();
    triangles.indices.shrink_to_fit();
    let mesh = Mesh {
        vertices,
        indices: triangles.indices,
        ..Default::default()
    };
    Some(CachedVectorGroupFill::from_mesh(mesh, bounds, color))
}

pub(super) fn reserve_bytes(remaining: &AtomicUsize, bytes: usize) -> bool {
    remaining
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| {
            Some(n.saturating_sub(bytes))
        })
        .is_ok_and(|previous| previous >= bytes)
}

pub(super) fn prepare_vector(
    v: &VectorAsset,
    remaining: &AtomicUsize,
) -> Option<CachedVectorGroupFill> {
    if remaining.load(Ordering::Relaxed) == 0 {
        return None;
    }
    // For stroke-only art reuse exactly the normal local triangle builder.
    // Non-uniform transforms still use their own path.
    let fill = if let Some(stroke) = v.stroke {
        CachedVectorGroupFill::from_stroke(&build_cached_vector_render_geometry(v), stroke.color)?
    } else {
        build_fill(v)?
    };
    let bytes = fill.mesh.vertices.capacity() * size_of::<Vertex>()
        + fill.mesh.indices.capacity() * size_of::<u32>();
    reserve_bytes(remaining, bytes).then_some(fill)
}

impl TextureCache {
    pub(super) fn stage_fill(
        &mut self,
        vector: &VectorAsset,
        transform: Affine,
        view: &StageView,
    ) -> Option<CachedVectorGroupFill> {
        if fits_view(transform, view) {
            if let Some(fill) = self.dense_fills.get(&vector.asset_id) {
                return Some(fill.clone());
            }
            if eligible(vector) {
                if let Some(ready) = self.take_opening_mesh(vector) {
                    if adaptive(vector) {
                        self.dense_fills.insert(vector.asset_id, ready.clone());
                    } else {
                        self.vector_group_fill_by_asset
                            .insert(vector.asset_id, ready.clone());
                    }
                    return Some(ready);
                }
                if adaptive(vector) {
                    if let Some(fill) = build_fill(vector) {
                        #[cfg(test)]
                        {
                            self.vector_render_geometry_build_count += 1;
                        }
                        self.dense_fills.insert(vector.asset_id, fill.clone());
                        return Some(fill);
                    }
                }
            }
        }
        self.vector_group_fill(vector)
    }
}

impl PreparedVectors {
    /// Runs on the FLA open worker. Only the entry scene's reachable assets
    /// are worth preparing. Hidden library spares and pending font replacements
    /// can always take the on-demand path instead.
    pub fn prepare(imported: &q0fla::ImportedProject) -> Self {
        Self::prepare_scene(&imported.project, imported.pending_text_asset_ids())
    }

    fn prepare_scene(
        project: &super::ProjectV2,
        pending_text: impl IntoIterator<Item = u16>,
    ) -> Self {
        let mut pending = vec![project.meta.entry_q0rg_id];
        let mut visited = HashSet::new();
        let mut visible = HashSet::new();
        let symbols: HashMap<_, _> = project.q0rgs.iter().map(|q| (q.q0rg_id, q)).collect();
        while let Some(id) = pending.pop() {
            if !visited.insert(id) {
                continue;
            }
            if let Some(q) = symbols.get(&id) {
                for p in q.layers.iter().flat_map(|l| &l.placements) {
                    match p.target {
                        Target::Q0rg(child) => pending.push(child),
                        Target::Asset(asset) => {
                            visible.insert(asset);
                        }
                    }
                }
            }
        }
        for id in pending_text {
            visible.remove(&id);
        }
        let mut vectors: Vec<_> = project
            .assets
            .iter()
            .filter_map(|asset| match asset {
                Asset::Vector(v)
                    if visible.contains(&v.asset_id)
                        && !project.asset_appearances.contains_key(&v.asset_id)
                        && (eligible(v)
                            || (v.fill.is_none() && v.stroke.is_some_and(|s| s.width > 0.0))) =>
                {
                    Some(v)
                }
                _ => None,
            })
            .collect();
        // For a large sheet also prepare the many small flat shapes.
        // Ordinary imports stay lazy.
        if vectors.iter().map(|v| anchor_count(v)).sum::<usize>() < 32_768 {
            return Self::default();
        }
        vectors.sort_by_cached_key(|v| std::cmp::Reverse(anchor_count(v)));
        let workers = std::thread::available_parallelism()
            .map_or(1, |n| n.get())
            .saturating_sub(1)
            .clamp(1, 6)
            .min(vectors.len());
        let next = AtomicUsize::new(0);
        let remaining = AtomicUsize::new(PREPARE_BYTES);
        let worker = || {
            let mut ready = Vec::new();
            while remaining.load(Ordering::Relaxed) > 0 {
                let Some(v) = vectors.get(next.fetch_add(1, Ordering::Relaxed)) else {
                    break;
                };
                if let Some(fill) = prepare_vector(v, &remaining) {
                    ready.push((*v, fill, vector_conservative_local_bounds(v)));
                }
            }
            ready
        };
        std::thread::scope(|scope| {
            let threads: Vec<_> = (1..workers)
                .filter_map(|_| {
                    std::thread::Builder::new()
                        .name("q0editor-fill".into())
                        .spawn_scoped(scope, &worker)
                        .ok()
                })
                .collect();
            let mut prepared = Self::default();
            let batches =
                std::iter::once(worker()).chain(threads.into_iter().filter_map(|h| h.join().ok()));
            for (v, fill, bounds) in batches.flatten() {
                let cache = if v.stroke.is_some() {
                    &mut prepared.strokes
                } else if adaptive(v) {
                    &mut prepared.dense
                } else {
                    &mut prepared.fills
                };
                cache.insert(v.asset_id, fill);
                prepared.bounds.insert(v.asset_id, bounds);
            }
            prepared
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use q0s_format::v2::{Anchor, Path, Placement, Rgba, Transform2D, Tween, Vec2};
    use std::sync::Arc;

    fn detailed_fill() -> VectorAsset {
        let mut circle = Vec::new();
        for i in 0..256 {
            let (y, x) = (std::f32::consts::TAU * i as f32 / 256.0).sin_cos();
            let point = Vec2::new(x * 20., y * 20.);
            circle.push(Anchor {
                point,
                in_handle: Some(Vec2::new(point.x + y * 0.16, point.y - x * 0.16)),
                out_handle: Some(Vec2::new(point.x - y * 0.16, point.y + x * 0.16)),
            });
        }
        let hole = vec![
            Anchor {
                point: Vec2::new(-4., 0.),
                in_handle: Some(Vec2::new(-4., -5.)),
                out_handle: Some(Vec2::new(-4., 5.)),
            },
            Anchor {
                point: Vec2::new(4., 0.),
                in_handle: Some(Vec2::new(4., 5.)),
                out_handle: Some(Vec2::new(4., -5.)),
            },
        ];
        VectorAsset {
            asset_id: 1,
            fill: Some(Rgba {
                r: 255,
                g: 255,
                b: 255,
                a: 255,
            }),
            stroke: None,
            paths: vec![
                Path {
                    anchors: circle,
                    closed: true,
                },
                Path {
                    anchors: hole,
                    closed: true,
                },
            ],
        }
    }

    fn contains(mesh: &Mesh, point: Pos2) -> bool {
        mesh.indices.chunks_exact(3).any(|tri| {
            let side = |i: usize| {
                let a = mesh.vertices[tri[i] as usize].pos;
                let b = mesh.vertices[tri[(i + 1) % 3] as usize].pos;
                (b.x - a.x) * (point.y - a.y) - (b.y - a.y) * (point.x - a.x)
            };
            let edges = [side(0), side(1), side(2)];
            edges.iter().all(|&v| v >= 0.) || edges.iter().all(|&v| v <= 0.)
        })
    }

    #[test]
    fn detailed_fill_keeps_holes_and_reuses_both_scales_across_pan_and_zoom() {
        let mut cache = TextureCache::default();
        let vector = detailed_fill();
        let mut view = StageView {
            origin: Pos2::ZERO,
            scale: 0.75,
            stage_rect: Rect::EVERYTHING,
            edit_transform: Affine::IDENTITY,
        };
        let first = cache.stage_fill(&vector, Affine::IDENTITY, &view).unwrap();
        assert!(cache.vector_render_by_asset.is_empty());
        view.origin = pos2(231., -52.);
        view.scale = 2.3;
        let second = cache.stage_fill(&vector, Affine::IDENTITY, &view).unwrap();
        assert!(Arc::ptr_eq(&first.mesh, &second.mesh));
        let stretch = Affine {
            a11: 19.,
            a22: 0.1,
            ..Affine::IDENTITY
        };
        let close = cache.stage_fill(&vector, stretch, &view).unwrap();
        assert!(first.mesh.vertices.len() * 5 < close.mesh.vertices.len());
        view.scale = 24.;
        let zoomed = cache.stage_fill(&vector, Affine::IDENTITY, &view).unwrap();
        assert!(Arc::ptr_eq(&close.mesh, &zoomed.mesh));
        for mesh in [&first.mesh, &close.mesh] {
            assert!(!contains(mesh, pos2(0.25, 0.25)));
            assert!(contains(mesh, pos2(10.25, 0.25)));
            assert!(!contains(mesh, pos2(21.25, 0.25)));
        }
        view.scale = 1.;
        let back = cache.stage_fill(&vector, Affine::IDENTITY, &view).unwrap();
        assert!(Arc::ptr_eq(&first.mesh, &back.mesh));
        cache.invalidate_asset(1);
        assert!(cache.dense_fills.is_empty());
        assert!(cache.vector_group_fill_by_asset.is_empty());
    }

    #[test]
    fn a_small_cutout_and_a_dense_drawing_share_the_same_edge_at_both_zoom_levels() {
        let mut body = detailed_fill();
        let mut inset = Path {
            closed: true,
            anchors: [(4., 0.), (0., 4.), (-4., 0.), (0., -4.)]
                .map(|(x, y)| Anchor {
                    point: Vec2::new(x, y),
                    in_handle: Some(Vec2::new(x + 0.55 * y, y - 0.55 * x)),
                    out_handle: Some(Vec2::new(x - 0.55 * y, y + 0.55 * x)),
                })
                .to_vec(),
        };
        body.paths[1] = inset.clone();
        inset.anchors.reverse();
        for a in &mut inset.anchors {
            std::mem::swap(&mut a.in_handle, &mut a.out_handle);
        }
        let piece = VectorAsset {
            asset_id: 2,
            paths: vec![inset],
            fill: body.fill,
            stroke: None,
        };
        let mut cache = TextureCache::default();
        for scale in [0.7, 11.99, 12.01, 43.39] {
            let view = StageView {
                origin: pos2(-61.4, 18.7),
                scale,
                stage_rect: Rect::EVERYTHING,
                edit_transform: Affine::IDENTITY,
            };
            let contour = |mesh: &Mesh| {
                mesh.vertices
                    .iter()
                    .filter(|v| v.pos.distance(Pos2::ZERO) < 6.0)
                    .map(|v| (v.pos.x.to_bits(), v.pos.y.to_bits()))
                    .collect::<HashSet<_>>()
            };
            let outer = cache.stage_fill(&body, Affine::IDENTITY, &view).unwrap();
            let inner = cache.stage_fill(&piece, Affine::IDENTITY, &view).unwrap();
            let hole = contour(&outer.mesh);
            assert!(hole.len() > 4);
            assert_eq!(hole, contour(&inner.mesh), "at scale {scale}");
        }
    }

    #[test]
    fn oversized_mesh_stops_further_speculative_work() {
        let remaining = AtomicUsize::new(65);
        assert!(reserve_bytes(&remaining, 32));
        assert!(!reserve_bytes(&remaining, 34));
        assert_eq!(remaining.load(Ordering::Relaxed), 0);
        assert!(!reserve_bytes(&remaining, 1));
        assert!(prepare_vector(&detailed_fill(), &remaining).is_none());
    }

    #[test]
    fn opening_meshes_follow_nested_keys_and_discard_edits_and_distant_frames() {
        let mut project = crate::state::default_project();
        let mut symbol = project.q0rgs[0].clone();
        symbol.q0rg_id = 2;
        symbol.frame_count = 100;
        let placement = |target, frame| Placement {
            target,
            frame,
            instance_id: 0,
            pivot: None,
            transform: Transform2D::IDENTITY,
            tween: Tween::None,
            fx: Default::default(),
        };
        let root = &mut project.q0rgs[0];
        root.frame_count = u32::MAX;
        // Repeating a placement on another key continues its child clock.
        root.layers[0].placements =
            vec![placement(Target::Q0rg(2), 0), placement(Target::Q0rg(2), 8)];
        for (id, frame) in [(1, 0), (2, 1), (3, 23), (4, 24), (5, 90)] {
            let mut v = detailed_fill();
            v.asset_id = id;
            project.assets.push(Asset::Vector(v));
            symbol.layers[0]
                .placements
                .push(placement(Target::Asset(id), frame));
        }
        project.q0rgs.push(symbol);
        let mut cache = TextureCache::default();
        cache.prepare_opening(&project, 0, (1, 1));
        let mut scheduled = cache.opening_meshes.keys().copied().collect::<Vec<_>>();
        scheduled.sort_unstable();
        assert_eq!(scheduled, [1, 2, 3]);
        let Asset::Vector(v) = &project.assets[0] else {
            unreachable!()
        };
        let view = StageView {
            origin: Pos2::ZERO,
            scale: 1.0,
            stage_rect: Rect::EVERYTHING,
            edit_transform: Affine::IDENTITY,
        };
        let ready = cache.stage_fill(v, Affine::IDENTITY, &view).unwrap();
        assert_eq!(ready.mesh, build_fill(v).unwrap().mesh);
        assert!(!cache.opening_meshes.contains_key(&1));
        let mut changed = v.clone();
        changed.asset_id = 2;
        changed.paths[0].anchors[0].point.x += 3.0;
        assert!(cache.take_opening_mesh(&changed).is_none());
        cache.invalidate_asset(3);
        assert!(cache.opening_meshes.is_empty());
        cache.prepare_opening(&project, 0, (1, 1));
        cache.invalidate();
        assert!(cache.opening_meshes.is_empty());
    }

    #[test]
    fn preparation_skips_unplaced_art_and_pending_fonts_and_survives_frame_changes() {
        let mut project = crate::state::default_project();
        let mut v = detailed_fill();
        for id in 1..=133 {
            v.asset_id = id;
            if id == 133 {
                v.stroke = Some(q0s_format::v2::Stroke {
                    color: v.fill.take().unwrap(),
                    width: 2.0,
                    cap: q0s_format::geom::CapShape::Round,
                    join: q0s_format::geom::JoinShape::Round,
                });
            }
            project.assets.push(Asset::Vector(v.clone()));
            if id != 132 {
                project.q0rgs[0].layers[0].placements.push(Placement {
                    target: Target::Asset(id),
                    instance_id: 0,
                    pivot: None,
                    frame: u32::from(id % 2),
                    tween: Tween::None,
                    transform: Transform2D::IDENTITY,
                    fx: Default::default(),
                });
            }
        }
        let ready = PreparedVectors::prepare_scene(&project, [1]);
        let mut cache = TextureCache::from(ready);
        cache.invalidate_timeline_caches();
        assert_eq!(cache.dense_fills.len(), 130);
        assert!(!cache.dense_fills.contains_key(&1));
        assert!(!cache.dense_fills.contains_key(&132));
        cache.render_index(&project, Some((7, 1)));
        assert_eq!(cache.vector_bounds_by_asset.len(), 131);
        let stroke = cache.vector_group_stroke(&v).unwrap();
        assert!(cache.vector_render_by_asset.is_empty());
        let mut cold = TextureCache::default();
        let reference = cold.vector_group_stroke(&v).unwrap();
        assert_eq!(stroke.mesh, reference.mesh);
        cache.render_index(&project, Some((7, 2)));
        assert!(cache.vector_bounds_by_asset.is_empty());
        cache.invalidate();
        assert!(cache.dense_fills.is_empty());
    }
}
