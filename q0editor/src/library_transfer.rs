use std::collections::{HashMap, HashSet, VecDeque};

use q0s_format::v2::{
    Asset, FrameLabelKey, InstanceKey, LayerKey, Placement, ProjectV2, RigDeformer, Target,
};

use crate::state::LibraryItem;

#[derive(Debug, Clone)]
struct TransferClosure {
    // First-use order is stable across id remapping. Two otherwise identical
    // symbols need not have been created in the same order in their projects.
    q0rgs: Vec<u16>,
    assets: Vec<u16>,
}

#[derive(Default)]
struct TransferIds {
    q0rgs: HashMap<u16, u16>,
    assets: HashMap<u16, u16>,
}

fn collect_transfer_closure(
    source: &ProjectV2,
    roots: impl IntoIterator<Item = LibraryItem>,
) -> Result<TransferClosure, String> {
    let mut seen_q0rgs = HashSet::new();
    let mut seen_assets = HashSet::new();
    let mut q0rgs = Vec::new();
    let mut assets = Vec::new();
    let mut q0rg_queue = VecDeque::new();
    let mut asset_queue = VecDeque::new();

    for root in roots {
        match root {
            LibraryItem::Q0rg(id) => q0rg_queue.push_back(id),
            LibraryItem::Asset(id) => asset_queue.push_back(id),
        }
    }

    loop {
        while let Some(q0rg_id) = q0rg_queue.pop_front() {
            if !seen_q0rgs.insert(q0rg_id) {
                continue;
            }
            q0rgs.push(q0rg_id);
            let q0rg = source
                .q0rgs
                .iter()
                .find(|q| q.q0rg_id == q0rg_id)
                .ok_or_else(|| format!("source library q0rg {q0rg_id} is missing"))?;
            for placement in q0rg.layers.iter().flat_map(|layer| &layer.placements) {
                match placement.target {
                    Target::Q0rg(id) => q0rg_queue.push_back(id),
                    Target::Asset(id) => asset_queue.push_back(id),
                }
            }
            for clip in source
                .audio_clips
                .iter()
                .filter(|clip| clip.q0rg_id == q0rg_id)
            {
                asset_queue.push_back(clip.asset_id);
            }
            for asset in &source.assets {
                if let Asset::Rig(rig) = asset {
                    if rig.owner_q0rg_id == q0rg_id {
                        asset_queue.push_back(rig.asset_id);
                    }
                }
            }
        }

        let Some(asset_id) = asset_queue.pop_front() else {
            if q0rg_queue.is_empty() {
                break;
            }
            continue;
        };
        if !seen_assets.insert(asset_id) {
            continue;
        }
        assets.push(asset_id);
        let asset = source
            .assets
            .iter()
            .find(|asset| asset.id() == asset_id)
            .ok_or_else(|| format!("source library asset {asset_id} is missing"))?;
        if let Asset::Rig(rig) = asset {
            q0rg_queue.push_back(rig.owner_q0rg_id);
            for deformer in &rig.deformers {
                asset_queue.push_back(deformer.asset_id());
            }
            for variant in &rig.variants {
                for choice in &variant.choices {
                    match choice.target {
                        Target::Q0rg(id) => q0rg_queue.push_back(id),
                        Target::Asset(id) => asset_queue.push_back(id),
                    }
                }
            }
        }
    }

    Ok(TransferClosure { q0rgs, assets })
}

/// Keep just the library dependency closure needed by copied placements.
/// This lets the editor clipboard survive a project-tab switch without holding
/// a second copy of every unrelated bitmap and video in the source project.
pub fn snapshot_library_items(
    source: &ProjectV2,
    roots: &[LibraryItem],
) -> Result<ProjectV2, String> {
    let closure = collect_transfer_closure(source, roots.iter().copied())?;
    closure.snapshot(source, &closure.ids_in(&closure))
}

impl TransferClosure {
    fn ids_in(&self, other: &Self) -> TransferIds {
        TransferIds {
            q0rgs: self
                .q0rgs
                .iter()
                .copied()
                .zip(other.q0rgs.iter().copied())
                .collect(),
            assets: self
                .assets
                .iter()
                .copied()
                .zip(other.assets.iter().copied())
                .collect(),
        }
    }

    fn snapshot(&self, source: &ProjectV2, ids: &TransferIds) -> Result<ProjectV2, String> {
        let mut out = ProjectV2 {
            meta: source.meta.clone(),
            assets: Vec::with_capacity(self.assets.len()),
            asset_names: Default::default(),
            asset_appearances: Default::default(),
            layer_metadata: Default::default(),
            audio_clips: Vec::new(),
            runtime: Default::default(),
            q0rgs: Vec::with_capacity(self.q0rgs.len()),
        };
        copy_items(source, &mut out, self, ids)?;
        Ok(out)
    }
}

fn allocate_ids(
    used: impl Iterator<Item = u16>,
    source_ids: &[u16],
) -> Result<HashMap<u16, u16>, String> {
    let mut used: HashSet<u16> = used.collect();
    let mut next = 1_u32;
    let mut map = HashMap::with_capacity(source_ids.len());
    for &source_id in source_ids {
        while next <= u32::from(u16::MAX) && used.contains(&(next as u16)) {
            next += 1;
        }
        if next > u32::from(u16::MAX) {
            return Err("destination id space exhausted while importing library item".to_string());
        }
        let id = next as u16;
        used.insert(id);
        map.insert(source_id, id);
        next += 1;
    }
    Ok(map)
}

fn remap_target(
    target: Target,
    q0rg_ids: &HashMap<u16, u16>,
    asset_ids: &HashMap<u16, u16>,
) -> Result<Target, String> {
    match target {
        Target::Q0rg(id) => q0rg_ids
            .get(&id)
            .copied()
            .map(Target::Q0rg)
            .ok_or_else(|| format!("missing imported q0rg mapping for {id}")),
        Target::Asset(id) => asset_ids
            .get(&id)
            .copied()
            .map(Target::Asset)
            .ok_or_else(|| format!("missing imported asset mapping for {id}")),
    }
}

fn remap_deformer_asset(
    deformer: &mut RigDeformer,
    asset_ids: &HashMap<u16, u16>,
) -> Result<(), String> {
    let old = deformer.asset_id();
    let new = *asset_ids
        .get(&old)
        .ok_or_else(|| format!("missing rig deformer asset mapping for {old}"))?;
    match deformer {
        RigDeformer::Skin { asset_id, .. }
        | RigDeformer::Bend { asset_id, .. }
        | RigDeformer::Cage { asset_id, .. } => *asset_id = new,
    }
    Ok(())
}

// Scene roots and project-specific setups aren't part of a library snapshot.
// Don't link to a symbol that would silently add one of those to pasted art.
fn has_project_setup(project: &ProjectV2, id: u16) -> bool {
    let runtime = &project.runtime;
    project.is_scene_root(id)
        || runtime.lighting.setup(id).is_some()
        || runtime.scene3d.setup(id).is_some()
        || runtime.scene3d.poses.iter().any(|p| p.q0rg_id == id)
        || runtime.particles.emitters.iter().any(|e| e.q0rg_id == id)
        || runtime.physics.scene(id).is_some()
        || runtime.physics.bodies.iter().any(|b| b.q0rg_id == id)
        || runtime.physics.liquids.iter().any(|l| l.q0rg_id == id)
        || runtime.physics.links.iter().any(|l| l.q0rg_id == id)
}

/// Match whole symbols, never just a name or a project-local numeric id.
/// Walking both graphs in first-use order gives a *possible* correspondence.
/// Rewriting the source under those ids and checking equality also verifies
/// sharing, artwork, rig bindings, audio, layer metadata and scripts.
fn matching_symbols(source: &ProjectV2, destination: &ProjectV2) -> Result<TransferIds, String> {
    if source.q0rgs.is_empty() {
        return Ok(TransferIds::default());
    }
    let mut by_name = HashMap::<_, Vec<_>>::new();
    for q in &destination.q0rgs {
        if !destination.is_scene_root(q.q0rg_id) && !crate::graphics::is_group_q0rg(q) {
            by_name.entry(q.name.as_str()).or_default().push(q.q0rg_id);
        }
    }
    let mut ids = TransferIds::default();
    let mut used_q0rgs = HashSet::new();
    let mut used_assets = HashSet::new();
    for q in &source.q0rgs {
        if ids.q0rgs.contains_key(&q.q0rg_id) {
            continue;
        }
        let Some(candidates) = by_name.get(q.name.as_str()) else {
            continue;
        };
        let original = collect_transfer_closure(source, [LibraryItem::Q0rg(q.q0rg_id)])?;
        for &candidate in candidates {
            if used_q0rgs.contains(&candidate) {
                continue;
            }
            let existing = collect_transfer_closure(destination, [LibraryItem::Q0rg(candidate)])?;
            if original.q0rgs.len() != existing.q0rgs.len()
                || original.assets.len() != existing.assets.len()
                || existing
                    .q0rgs
                    .iter()
                    .any(|&id| has_project_setup(destination, id))
            {
                continue;
            }
            // Distinct symbols in one selection must remain distinct. A child
            // shared by two parents must map to the same child in both.
            let links = original.ids_in(&existing);
            let compatible =
                |pairs: &HashMap<u16, u16>, known: &HashMap<u16, u16>, used: &HashSet<u16>| {
                    pairs.iter().all(|(from, to)| match known.get(from) {
                        Some(id) => id == to,
                        None => !used.contains(to),
                    })
                };
            if !compatible(&links.q0rgs, &ids.q0rgs, &used_q0rgs)
                || !compatible(&links.assets, &ids.assets, &used_assets)
            {
                continue;
            }
            let mut expected = original.snapshot(source, &links)?;
            expected.meta = destination.meta.clone();
            if expected == existing.snapshot(destination, &existing.ids_in(&existing))? {
                used_q0rgs.extend(existing.q0rgs);
                used_assets.extend(existing.assets);
                ids.q0rgs.extend(links.q0rgs);
                ids.assets.extend(links.assets);
                break;
            }
        }
    }
    Ok(ids)
}

/// The clipboard snapshot already contains precisely the dependencies of all
/// copied placements. Import missing items once for the whole selection. A
/// complete match can paste into the live project with no project clone.
pub(crate) fn prepare_clipboard_paste(
    snapshot: &ProjectV2,
    destination: &ProjectV2,
    placements: &mut [Placement],
) -> Result<Option<ProjectV2>, String> {
    let mut ids = matching_symbols(snapshot, destination)?;
    let missing = TransferClosure {
        q0rgs: snapshot
            .q0rgs
            .iter()
            .map(|q| q.q0rg_id)
            .filter(|id| !ids.q0rgs.contains_key(id))
            .collect(),
        assets: snapshot
            .assets
            .iter()
            .map(Asset::id)
            .filter(|id| !ids.assets.contains_key(id))
            .collect(),
    };
    let mut candidate = None;
    if !missing.q0rgs.is_empty() || !missing.assets.is_empty() {
        let mut out = destination.clone();
        import_missing(snapshot, &mut out, &missing, &mut ids)?;
        let merged = merged_duplicate_media(&mut out);
        for id in ids.assets.values_mut() {
            if let Some(&kept) = merged.get(id) {
                *id = kept;
            }
        }
        candidate = Some(out);
    }
    for placement in placements {
        placement.target = remap_target(placement.target, &ids.q0rgs, &ids.assets)?;
    }
    Ok(candidate)
}

/// Clone one library item from another open project into `destination`.
///
/// Q0rg roots pull their full reachable symbol/asset graph. IDs are always
/// destination-local and freshly allocated, so identical numeric ids in two
/// open q1s documents can never alias each other. The returned project is
/// validated before it is exposed to the caller; the input projects are never
/// mutated on failure.
pub fn import_library_item(
    source: &ProjectV2,
    destination: &ProjectV2,
    root: LibraryItem,
) -> Result<(ProjectV2, LibraryItem), String> {
    let (mut out, root) = import_library_item_copied(source, destination, root)?;
    // Media the destination has already is used as it is, not copied again.
    let merged = merged_duplicate_media(&mut out);
    let root = match root {
        LibraryItem::Asset(id) => LibraryItem::Asset(*merged.get(&id).unwrap_or(&id)),
        other => other,
    };
    Ok((out, root))
}

/// [`import_library_item`], every item copied, media too.
fn import_library_item_copied(
    source: &ProjectV2,
    destination: &ProjectV2,
    root: LibraryItem,
) -> Result<(ProjectV2, LibraryItem), String> {
    let closure = collect_transfer_closure(source, [root])?;
    let mut out = destination.clone();
    let mut ids = TransferIds::default();
    import_missing(source, &mut out, &closure, &mut ids)?;
    let imported_root = match root {
        LibraryItem::Q0rg(id) => LibraryItem::Q0rg(ids.q0rgs[&id]),
        LibraryItem::Asset(id) => LibraryItem::Asset(ids.assets[&id]),
    };
    Ok((out, imported_root))
}

fn import_missing(
    source: &ProjectV2,
    out: &mut ProjectV2,
    missing: &TransferClosure,
    ids: &mut TransferIds,
) -> Result<(), String> {
    ids.q0rgs.extend(allocate_ids(
        out.q0rgs.iter().map(|q| q.q0rg_id),
        &missing.q0rgs,
    )?);
    ids.assets.extend(allocate_ids(
        out.assets.iter().map(Asset::id),
        &missing.assets,
    )?);
    copy_items(source, out, missing, ids)?;
    q0s_format::v2::validate(out)
        .map_err(|error| format!("imported library item is invalid: {error}"))
}

/// Only materialize new items. References inside them may point at items
/// already in the destination, whose metadata and scripts must stay untouched.
fn copy_items(
    source: &ProjectV2,
    out: &mut ProjectV2,
    closure: &TransferClosure,
    ids: &TransferIds,
) -> Result<(), String> {
    let q0rg_ids = &ids.q0rgs;
    let asset_ids = &ids.assets;
    for &source_asset_id in &closure.assets {
        let mut asset = source
            .assets
            .iter()
            .find(|asset| asset.id() == source_asset_id)
            .cloned()
            .ok_or_else(|| format!("source library asset {source_asset_id} disappeared"))?;
        let new_asset_id = asset_ids[&source_asset_id];
        match &mut asset {
            Asset::Bitmap(bitmap) => bitmap.asset_id = new_asset_id,
            Asset::Vector(vector) => vector.asset_id = new_asset_id,
            Asset::Model(model) => model.asset_id = new_asset_id,
            Asset::Raster(raster) => raster.asset_id = new_asset_id,
            Asset::Q0v(video) => {
                video.asset_id = new_asset_id;
                // Keep item IDs independent, but reuse immutable media bytes.
                if let Some(shared) = out.assets.iter().find_map(|asset| match asset {
                    Asset::Q0v(existing)
                        if std::sync::Arc::ptr_eq(&existing.bytes, &video.bytes)
                            || existing.bytes.as_slice() == video.bytes.as_slice() =>
                    {
                        Some(existing.bytes.clone())
                    }
                    _ => None,
                }) {
                    video.bytes = shared;
                }
            }
            Asset::Rig(rig) => {
                rig.asset_id = new_asset_id;
                rig.owner_q0rg_id = *q0rg_ids.get(&rig.owner_q0rg_id).ok_or_else(|| {
                    "rig owner q0rg was not included in library transfer".to_string()
                })?;
                for deformer in &mut rig.deformers {
                    remap_deformer_asset(deformer, asset_ids)?;
                }
                for variant in &mut rig.variants {
                    for choice in &mut variant.choices {
                        choice.target = remap_target(choice.target, q0rg_ids, asset_ids)?;
                    }
                }
            }
        }
        out.assets.push(asset);
        if let Some(name) = source.asset_names.get(&source_asset_id) {
            out.asset_names.insert(new_asset_id, name.clone());
        }
        if let Some(appearance) = source.asset_appearances.get(&source_asset_id) {
            out.asset_appearances
                .insert(new_asset_id, appearance.clone());
        }
    }

    for &source_q0rg_id in &closure.q0rgs {
        let mut q0rg = source
            .q0rgs
            .iter()
            .find(|q| q.q0rg_id == source_q0rg_id)
            .cloned()
            .ok_or_else(|| format!("source library q0rg {source_q0rg_id} disappeared"))?;
        q0rg.q0rg_id = q0rg_ids[&source_q0rg_id];
        for placement in q0rg
            .layers
            .iter_mut()
            .flat_map(|layer| &mut layer.placements)
        {
            placement.target = remap_target(placement.target, q0rg_ids, asset_ids)?;
        }
        out.q0rgs.push(q0rg);
    }

    let copied: HashSet<_> = closure.q0rgs.iter().copied().collect();
    let copied_id = |id: u16| copied.contains(&id).then(|| q0rg_ids[&id]);
    for (key, parent) in &source.runtime.layer_parents {
        if let Some(new_id) = copied_id(key.q0rg_id) {
            out.runtime
                .layer_parents
                .insert(LayerKey::new(new_id, key.layer_id), *parent);
        }
    }
    for (key, metadata) in &source.layer_metadata {
        if let Some(new_q0rg_id) = copied_id(key.q0rg_id) {
            out.layer_metadata
                .insert(LayerKey::new(new_q0rg_id, key.layer_id), *metadata);
        }
    }
    for clip in &source.audio_clips {
        let Some(new_q0rg_id) = copied_id(clip.q0rg_id) else {
            continue;
        };
        let Some(&new_asset_id) = asset_ids.get(&clip.asset_id) else {
            return Err(format!(
                "missing imported audio asset mapping for {}",
                clip.asset_id
            ));
        };
        let mut clip = *clip;
        clip.q0rg_id = new_q0rg_id;
        clip.asset_id = new_asset_id;
        out.audio_clips.push(clip);
    }

    for script in &source.runtime.frame_scripts {
        if let Some(new_q0rg_id) = copied_id(script.q0rg_id) {
            let mut script = script.clone();
            script.q0rg_id = new_q0rg_id;
            out.runtime.frame_scripts.push(script);
        }
    }
    for (key, name) in &source.runtime.instance_names {
        if let Some(new_q0rg_id) = copied_id(key.q0rg_id) {
            out.runtime
                .instance_names
                .insert(InstanceKey::new(new_q0rg_id, key.instance_id), name.clone());
        }
    }
    for (key, name) in &source.runtime.frame_labels {
        if let Some(new_q0rg_id) = copied_id(key.q0rg_id) {
            out.runtime
                .frame_labels
                .insert(FrameLabelKey::new(new_q0rg_id, key.frame), name.clone());
        }
    }

    Ok(())
}

/// Collapse video and sound assets whose bytes are the same into one: the
/// one with the lowest id stays and everything that used another now uses
/// it. Media never changes once imported, so a symbol duplicated ninety
/// times can share one clip instead of holding ninety. The `.q1s` stores
/// shared bytes once either way, but a room's document cannot, and there
/// ninety copies of one video were gigabytes. Returns how many went.
pub fn merge_duplicate_media(project: &mut ProjectV2) -> usize {
    merged_duplicate_media(project).len()
}

/// Media bytes by asset id.
type MediaBytes = (u16, std::sync::Arc<Vec<u8>>);

/// [`merge_duplicate_media`], telling which asset each removed one became.
fn merged_duplicate_media(project: &mut ProjectV2) -> HashMap<u16, u16> {
    use std::hash::{Hash, Hasher};
    let mut keep_by_content: HashMap<u64, Vec<MediaBytes>> = HashMap::new();
    let mut replace: HashMap<u16, u16> = HashMap::new();
    let mut media: Vec<MediaBytes> = project
        .assets
        .iter()
        .filter_map(|asset| match asset {
            Asset::Q0v(video) => Some((video.asset_id, video.bytes.clone())),
            _ => None,
        })
        .collect();
    media.sort_by_key(|(id, _)| *id);
    for (id, bytes) in media {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        bytes.len().hash(&mut hasher);
        // The ends and a stride through the middle tell clips apart without
        // reading all of every large one; equal ones are compared in full.
        let step = (bytes.len() / 4096).max(1);
        for byte in bytes.iter().step_by(step).take(8192) {
            byte.hash(&mut hasher);
        }
        let bucket = keep_by_content.entry(hasher.finish()).or_default();
        match bucket.iter().find(|(_, kept)| {
            std::sync::Arc::ptr_eq(kept, &bytes) || kept.as_slice() == bytes.as_slice()
        }) {
            Some((kept_id, _)) => {
                replace.insert(id, *kept_id);
            }
            None => bucket.push((id, bytes)),
        }
    }
    if replace.is_empty() {
        return replace;
    }
    let remap = |target: &mut Target| {
        if let Target::Asset(id) = target {
            if let Some(kept) = replace.get(id) {
                *id = *kept;
            }
        }
    };
    for q0rg in &mut project.q0rgs {
        for layer in &mut q0rg.layers {
            for placement in &mut layer.placements {
                remap(&mut placement.target);
            }
        }
    }
    for clip in &mut project.audio_clips {
        if let Some(kept) = replace.get(&clip.asset_id) {
            clip.asset_id = *kept;
        }
    }
    for asset in &mut project.assets {
        if let Asset::Rig(rig) = asset {
            for variant in &mut rig.variants {
                for choice in &mut variant.choices {
                    remap(&mut choice.target);
                }
            }
        }
    }
    for emitter in &mut project.runtime.particles.emitters {
        if let q0s_format::particles::ParticleLook::Item(target) = &mut emitter.look {
            remap(target);
        }
    }
    project.assets.retain(
        |asset| !matches!(asset, Asset::Q0v(video) if replace.contains_key(&video.asset_id)),
    );
    for id in replace.keys() {
        project.asset_names.remove(id);
        project.asset_appearances.remove(id);
        project
            .runtime
            .library_item_folders
            .remove(&q0s_format::v2::LibraryItemReference::Asset(*id));
    }
    replace
}

/// Give a symbol its own complete editable dependency graph. Shared references
/// inside the copy stay shared, but none of its assets or nested symbols alias
/// the original. Keep the copies in their source library folders.
pub fn duplicate_symbol(project: &ProjectV2, root_id: u16) -> Result<(ProjectV2, u16), String> {
    use q0s_format::v2::LibraryItemReference;

    let closure = collect_transfer_closure(project, [LibraryItem::Q0rg(root_id)])?;
    let (mut out, imported) =
        import_library_item_copied(project, project, LibraryItem::Q0rg(root_id))?;
    let LibraryItem::Q0rg(new_root_id) = imported else {
        return Err("duplicated library item is not a symbol".to_string());
    };
    let mut names = project
        .q0rgs
        .iter()
        .map(|q| q.name.clone())
        .collect::<HashSet<_>>();
    for (&old_id, copied) in closure
        .q0rgs
        .iter()
        .zip(&mut out.q0rgs[project.q0rgs.len()..])
    {
        let base = format!("{} copy", copied.name);
        let mut name = base.clone();
        let mut suffix = 2_u32;
        while names.contains(&name) {
            name = format!("{base} #{suffix}");
            suffix += 1;
        }
        names.insert(name.clone());
        copied.name = name;
        if let Some(folder) = project
            .runtime
            .library_item_folders
            .get(&LibraryItemReference::Q0rg(old_id))
        {
            out.runtime
                .library_item_folders
                .insert(LibraryItemReference::Q0rg(copied.q0rg_id), folder.clone());
        }
    }
    for (&old_id, copied) in closure
        .assets
        .iter()
        .zip(&out.assets[project.assets.len()..])
    {
        if let Some(folder) = project
            .runtime
            .library_item_folders
            .get(&LibraryItemReference::Asset(old_id))
        {
            out.runtime
                .library_item_folders
                .insert(LibraryItemReference::Asset(copied.id()), folder.clone());
        }
    }
    merge_duplicate_media(&mut out);
    q0s_format::v2::validate(&out)
        .map_err(|error| format!("duplicated symbol is invalid: {error}"))?;
    Ok((out, new_root_id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use q0s_format::v2::{
        Anchor, FrameScript, Layer, LayerMetadata, Path as VPath, Placement, Q0rg, Rgba,
        Transform2D, Tween, Vec2, VectorAppearance, VectorAsset, VectorMaterial,
    };

    fn vector(id: u16, x: f32) -> Asset {
        Asset::Vector(VectorAsset {
            asset_id: id,
            paths: vec![VPath {
                anchors: vec![
                    Anchor {
                        point: Vec2::new(x, 0.0),
                        in_handle: None,
                        out_handle: None,
                    },
                    Anchor {
                        point: Vec2::new(x + 10.0, 0.0),
                        in_handle: None,
                        out_handle: None,
                    },
                    Anchor {
                        point: Vec2::new(x + 10.0, 10.0),
                        in_handle: None,
                        out_handle: None,
                    },
                ],
                closed: true,
            }],
            fill: Some(Rgba {
                r: 10,
                g: 20,
                b: 30,
                a: 255,
            }),
            stroke: None,
        })
    }

    fn nested_symbols() -> ProjectV2 {
        let mut source = crate::state::default_project();
        source.assets.push(vector(50, 0.0));
        source.assets.push(vector(51, 20.0));
        source.asset_names.insert(50, "source vector".into());
        source.asset_appearances.insert(
            50,
            VectorAppearance {
                material: VectorMaterial::Solid,
                erase_mask: Vec::new(),
                material_source: Vec::new(),
                clip_mask: Vec::new(),
                field_transform: q0s_format::transform::Affine::IDENTITY,
                fill_gradient: None,
            },
        );
        source.q0rgs.push(Q0rg {
            q0rg_id: 20,
            name: "child".into(),
            frame_count: 1,
            script: String::new(),
            layers: vec![Layer {
                layer_id: 7,
                timeline_frame_count: None,
                name: "child layer".into(),
                explicit_keyframes: Vec::new(),
                placements: vec![Placement {
                    pivot: None,
                    instance_id: 200,
                    frame: 0,
                    target: Target::Asset(51),
                    transform: Transform2D::IDENTITY,
                    tween: Tween::None,
                    fx: Default::default(),
                }],
            }],
        });
        source.q0rgs.push(Q0rg {
            q0rg_id: 21,
            name: "root symbol".into(),
            frame_count: 1,
            script: String::new(),
            layers: vec![Layer {
                layer_id: 8,
                timeline_frame_count: None,
                name: "root layer".into(),
                explicit_keyframes: Vec::new(),
                placements: vec![
                    Placement {
                        pivot: None,
                        instance_id: 300,
                        frame: 0,
                        target: Target::Asset(50),
                        transform: Transform2D::IDENTITY,
                        tween: Tween::None,
                        fx: Default::default(),
                    },
                    Placement {
                        pivot: None,
                        instance_id: 301,
                        frame: 0,
                        target: Target::Q0rg(20),
                        transform: Transform2D::IDENTITY,
                        tween: Tween::None,
                        fx: Default::default(),
                    },
                ],
            }],
        });
        source.layer_metadata.insert(
            LayerKey::new(21, 8),
            LayerMetadata {
                locked: true,
                ..Default::default()
            },
        );
        source.runtime.frame_scripts.push(FrameScript {
            q0rg_id: 21,
            layer_id: 8,
            frame: 0,
            source: "stop();".into(),
        });
        source
            .runtime
            .instance_names
            .insert(InstanceKey::new(21, 300), "hand".into());
        source
            .runtime
            .frame_labels
            .insert(FrameLabelKey::new(21, 0), "idle".into());
        source
    }

    #[test]
    fn clipboard_shares_nested_symbols_across_roots_and_imports_only_what_is_missing() {
        let source = nested_symbols();
        let mut parent = source.q0rgs[2].layers[0].placements[1].clone();
        let child = parent.clone();
        parent.target = Target::Q0rg(21);
        let snapshot =
            snapshot_library_items(&source, &[LibraryItem::Q0rg(21), LibraryItem::Q0rg(20)])
                .unwrap();
        let mut placements = [parent.clone(), child.clone(), parent.clone()];
        let destination = crate::state::default_project();
        let first = prepare_clipboard_paste(&snapshot, &destination, &mut placements)
            .unwrap()
            .unwrap();
        assert_eq!((first.q0rgs.len(), first.assets.len()), (3, 2));
        assert_eq!(placements[0].target, placements[2].target);
        assert_eq!(
            first.q0rgs[1].layers[0].placements[1].target,
            placements[1].target
        );
        let mut again = [parent.clone(), child.clone(), parent.clone()];
        assert!(prepare_clipboard_paste(&snapshot, &first, &mut again)
            .unwrap()
            .is_none());
        assert_eq!(placements, again);

        // The destination already has the child under a different id.
        let (partial, LibraryItem::Q0rg(existing)) =
            import_library_item(&source, &destination, LibraryItem::Q0rg(20)).unwrap()
        else {
            panic!("child symbol")
        };
        let mut both = [parent.clone(), child.clone()];
        let mut completed = prepare_clipboard_paste(&snapshot, &partial, &mut both)
            .unwrap()
            .unwrap();
        assert_eq!((completed.q0rgs.len(), completed.assets.len()), (3, 2));
        assert_eq!(both[1].target, Target::Q0rg(existing));
        assert_eq!(
            completed.q0rgs[2].layers[0].placements[1].target,
            both[1].target
        );
        assert!(prepare_clipboard_paste(
            &snapshot,
            &completed,
            &mut [parent.clone(), child.clone()]
        )
        .unwrap()
        .is_none());

        // A different script on an otherwise identical parent is meaningful.
        completed.runtime.frame_scripts[0].source = "play();".into();
        let next = prepare_clipboard_paste(&snapshot, &completed, &mut [parent, child])
            .unwrap()
            .unwrap();
        assert_eq!(next.q0rgs.len(), 4);
        assert_eq!(next.runtime.frame_scripts.len(), 2);
        assert_eq!(
            next.q0rgs[3].layers[0].placements[1].target,
            Target::Q0rg(existing)
        );
        q0s_format::v2::validate(&next).unwrap();
    }

    #[test]
    fn q0rg_transfer_recursively_remaps_nested_symbols_and_assets() {
        let source = nested_symbols();

        let mut destination = crate::state::default_project();
        destination.assets.push(vector(50, 100.0)); // Deliberate numeric collision.
        destination.q0rgs.push(Q0rg {
            q0rg_id: 20,
            name: "existing".into(),
            frame_count: 1,
            script: String::new(),
            layers: vec![],
        });
        let original_source = source.clone();

        let (imported, root) =
            import_library_item(&source, &destination, LibraryItem::Q0rg(21)).unwrap();
        let LibraryItem::Q0rg(new_root) = root else {
            panic!("q0rg root")
        };
        assert_ne!(new_root, 21);
        assert_eq!(
            source, original_source,
            "cross-project drag must never mutate its source library"
        );
        let root = imported
            .q0rgs
            .iter()
            .find(|q| q.q0rg_id == new_root)
            .unwrap();
        let nested = match root.layers[0].placements[1].target {
            Target::Q0rg(id) => id,
            _ => panic!("nested q0rg"),
        };
        assert_ne!(nested, 20);
        let root_asset = match root.layers[0].placements[0].target {
            Target::Asset(id) => id,
            _ => panic!("root asset"),
        };
        assert_ne!(root_asset, 50);
        let nested_q0rg = imported.q0rgs.iter().find(|q| q.q0rg_id == nested).unwrap();
        let nested_asset = match nested_q0rg.layers[0].placements[0].target {
            Target::Asset(id) => id,
            _ => panic!("nested asset"),
        };
        assert!(imported
            .assets
            .iter()
            .any(|asset| asset.id() == nested_asset));
        assert_eq!(
            imported.asset_names.get(&root_asset).map(String::as_str),
            Some("source vector")
        );
        assert!(imported.asset_appearances.contains_key(&root_asset));
        assert!(imported
            .layer_metadata
            .contains_key(&LayerKey::new(new_root, 8)));
        assert!(imported
            .runtime
            .frame_scripts
            .iter()
            .any(|script| script.q0rg_id == new_root));
        assert_eq!(
            imported
                .runtime
                .instance_names
                .get(&InstanceKey::new(new_root, 300))
                .map(String::as_str),
            Some("hand")
        );
        assert_eq!(
            imported
                .runtime
                .frame_labels
                .get(&FrameLabelKey::new(new_root, 0))
                .map(String::as_str),
            Some("idle")
        );
        q0s_format::v2::validate(&imported).unwrap();
    }

    #[test]
    fn asset_transfer_allocates_a_fresh_destination_id_and_keeps_metadata() {
        let mut source = crate::state::default_project();
        source.assets.push(vector(9, 0.0));
        source.asset_names.insert(9, "shared hand".into());
        let mut destination = crate::state::default_project();
        destination.assets.push(vector(9, 100.0));
        let (imported, item) =
            import_library_item(&source, &destination, LibraryItem::Asset(9)).unwrap();
        let LibraryItem::Asset(new_id) = item else {
            panic!("asset root")
        };
        assert_ne!(new_id, 9);
        assert_eq!(
            imported.asset_names.get(&new_id).map(String::as_str),
            Some("shared hand")
        );
        assert_eq!(imported.assets.len(), destination.assets.len() + 1);
        q0s_format::v2::validate(&imported).unwrap();
    }

    /// A real little sound, `frames` samples long.
    fn sound(frames: u32) -> Vec<u8> {
        let spec = q0video::q0v::Q0vSpec {
            width: 0,
            height: 0,
            fps: 48_000,
            timeline_frames: frames,
            video: false,
            audio: true,
            audio_sample_rate: 48_000,
            audio_channels: 2,
        };
        let mut writer =
            q0video::q0v::Q0vWriter::new(std::io::Cursor::new(Vec::new()), spec).unwrap();
        let pcm: Vec<i16> = (0..frames * 2).map(|i| (i % 7) as i16 * 900).collect();
        writer.write_audio_pcm_i16(&pcm).unwrap();
        writer.finish().unwrap().into_inner()
    }

    fn media_project() -> ProjectV2 {
        use q0s_format::v2::{AudioClip, Q0vAsset};
        let mut project = crate::state::default_project();
        let clip = std::sync::Arc::new(sound(4800));
        // Two copies sharing the bytes, one with equal bytes of its own, and
        // one that differs.
        for (id, bytes) in [
            (40, clip.clone()),
            (41, clip.clone()),
            (42, std::sync::Arc::new(sound(4800))),
            (43, std::sync::Arc::new(sound(2400))),
        ] {
            project.assets.push(Asset::Q0v(Q0vAsset {
                asset_id: id,
                bytes,
            }));
            project.asset_names.insert(id, format!("clip {id}"));
        }
        let layer = &mut project.q0rgs[0].layers[0];
        for (frame, id) in [(0, 41), (1, 42), (2, 43)] {
            layer.placements.push(Placement {
                pivot: None,
                instance_id: 0,
                frame,
                target: Target::Asset(id),
                transform: Transform2D::IDENTITY,
                tween: Tween::None,
                fx: Default::default(),
            });
        }
        project.audio_clips.push(AudioClip {
            q0rg_id: project.q0rgs[0].q0rg_id,
            layer_id: 99,
            start_frame: 0,
            asset_id: 42,
            gain: 1.0,
            muted: false,
            ..Default::default()
        });
        project
    }

    #[test]
    fn identical_media_is_kept_once_and_every_use_follows() {
        let mut project = media_project();
        assert_eq!(merge_duplicate_media(&mut project), 2);
        let ids: Vec<u16> = project
            .assets
            .iter()
            .filter_map(|asset| match asset {
                Asset::Q0v(video) => Some(video.asset_id),
                _ => None,
            })
            .collect();
        assert_eq!(ids, vec![40, 43]);
        let targets: Vec<Target> = project.q0rgs[0].layers[0]
            .placements
            .iter()
            .map(|placement| placement.target)
            .collect();
        assert_eq!(
            targets,
            vec![Target::Asset(40), Target::Asset(40), Target::Asset(43)]
        );
        assert_eq!(project.audio_clips[0].asset_id, 40);
        assert!(!project.asset_names.contains_key(&41));
        assert_eq!(
            merge_duplicate_media(&mut project),
            0,
            "nothing left to merge"
        );
    }

    #[test]
    fn a_duplicated_symbol_shares_its_video() {
        let mut project = media_project();
        project.audio_clips.clear();
        merge_duplicate_media(&mut project);
        let symbol = project.q0rgs[0].q0rg_id;
        let videos = |project: &ProjectV2| {
            project
                .assets
                .iter()
                .filter(|asset| matches!(asset, Asset::Q0v(_)))
                .count()
        };
        let before = videos(&project);
        let (duplicated, _) = duplicate_symbol(&project, symbol).unwrap();
        assert_eq!(videos(&duplicated), before, "no second copy of the clip");
        q0s_format::v2::validate(&duplicated).unwrap();
    }
}
