//! Materialize held keys, retain local transforms and invalidate the affected caches.

use q0s_format::v2::{PlacementFx, Target};

use crate::app::EditorApp;
use crate::state::{PlacementRef, Selection};

use super::{Changes, PlacementEdit};

pub(super) fn commit(app: &mut EditorApp, ui: &egui::Ui, draft: PlacementEdit) {
    let PlacementEdit {
        reference,
        current_frame,
        active,
        transform,
        rig_bound,
        rotation_pivot,
        fx,
        changes,
    } = draft;
    let PlacementRef {
        q0rg_id,
        layer_id,
        placement_idx,
    } = reference;
    let Changes {
        transform_dirty,
        fx_dirty,
        ..
    } = changes;
    let authored_transform = active.transform;
    if !transform_dirty && !fx_dirty {
        return;
    }
    if super::super::controls::first_change(ui) {
        app.history
            .snapshot_with_session(&app.state.project, &app.session);
    }
    if rig_bound && transform_dirty && !fx_dirty {
        if crate::frame_edit::set_transform_at_frame(app, reference, current_frame, transform) {
            store_rotation_pivot(app, reference, rotation_pivot);
            app.mark_placement_transforms_changed(&[(q0rg_id, layer_id, placement_idx)]);
        } else {
            app.session.status = "could not update the rig-bound transform".to_string();
        }
        return;
    }
    let placements_before = placement_count(app, reference);
    let parented =
        q0s_format::parenting::parent_of(&app.state.project, q0rg_id, layer_id).is_some();
    if let Some(new_idx) = apply_placement_edit_at_frame(
        app,
        reference,
        current_frame,
        if rig_bound || parented || !transform_dirty {
            authored_transform
        } else {
            transform
        },
        fx,
    ) {
        let placements_after = placement_count(app, reference);
        // Playback settings also split/join continuous tracks. Rebuild their
        // cached origins even when the edit landed on an existing key.
        let topology_changed = new_idx != placement_idx
            || placements_before != placements_after
            || active.fx.q0rg_playback != fx.q0rg_playback;
        store_rotation_pivot(
            app,
            PlacementRef {
                placement_idx: new_idx,
                ..reference
            },
            rotation_pivot,
        );
        if (rig_bound || parented) && transform_dirty {
            if crate::frame_edit::set_transform_at_frame(
                app,
                PlacementRef {
                    placement_idx: new_idx,
                    ..reference
                },
                current_frame,
                transform,
            ) {
                app.mark_placement_transforms_changed(&[(q0rg_id, layer_id, new_idx)]);
            } else if rig_bound {
                app.session.status = "could not update the rig-bound transform".to_string();
            }
        }
        finish_placement_edit(
            app,
            reference,
            new_idx,
            current_frame,
            changes,
            topology_changed,
        );
    }
}

fn placement_count(app: &EditorApp, reference: PlacementRef) -> Option<usize> {
    app.state
        .project
        .q0rgs
        .iter()
        .find(|q| q.q0rg_id == reference.q0rg_id)
        .and_then(|q| q.layers.iter().find(|l| l.layer_id == reference.layer_id))
        .map(|l| l.placements.len())
}

pub(super) fn finish_placement_edit(
    app: &mut EditorApp,
    reference: PlacementRef,
    new_idx: usize,
    frame: u16,
    changes: Changes,
    topology_changed: bool,
) {
    let Changes {
        manual_playback_edit,
        transform_dirty,
        fx_dirty,
        ..
    } = changes;
    let PlacementRef {
        q0rg_id, layer_id, ..
    } = reference;
    let playback_propagated = manual_playback_edit.is_some();
    if let Some(playback) = manual_playback_edit {
        propagate_manual_q0rg_playback(
            &mut app.state.project,
            q0rg_id,
            layer_id,
            new_idx,
            frame,
            playback,
        );
    }
    app.session.selection = Selection::Placement {
        q0rg_id,
        layer_id,
        placement_idx: new_idx,
    };
    if app.session.onion.edit_frames {
        crate::frame_edit::remap(
            app,
            &[reference],
            &[PlacementRef {
                placement_idx: new_idx,
                ..reference
            }],
        );
    }
    if topology_changed || playback_propagated {
        app.mark_timeline_render_dirty();
    } else {
        if transform_dirty {
            app.mark_placement_transforms_changed(&[(q0rg_id, layer_id, new_idx)]);
        }
        if fx_dirty {
            app.mark_placement_fx_changed(&[(q0rg_id, layer_id, new_idx)]);
        }
    }
}

fn propagate_manual_q0rg_playback(
    project: &mut q0s_format::v2::ProjectV2,
    q0rg_id: u16,
    layer_id: u16,
    selected_placement_idx: usize,
    frame: u16,
    playback: q0s_format::v2::Q0rgPlayback,
) {
    let Some(layer) = project
        .q0rgs
        .iter_mut()
        .find(|q0rg| q0rg.q0rg_id == q0rg_id)
        .and_then(|q0rg| {
            q0rg.layers
                .iter_mut()
                .find(|layer| layer.layer_id == layer_id)
        })
    else {
        return;
    };
    let Some(selected) = layer.placements.get(selected_placement_idx) else {
        return;
    };
    if selected.frame != frame {
        return;
    }
    let target = selected.target;
    if !matches!(target, Target::Q0rg(_)) {
        return;
    }
    let instance_id = selected.instance_id;
    if instance_id != 0 {
        for placement in &mut layer.placements {
            if placement.frame >= frame
                && placement.instance_id == instance_id
                && placement.target == target
            {
                placement.fx.q0rg_playback = playback;
            }
        }
        return;
    }

    // Older placements without persistent IDs follow their order at each key.
    let occurrence = layer
        .placements
        .iter()
        .take(selected_placement_idx)
        .filter(|placement| placement.frame == frame && placement.target == target)
        .count();
    let mut positions = std::collections::BTreeMap::<u16, usize>::new();
    for placement in &mut layer.placements {
        if placement.frame < frame || placement.target != target {
            continue;
        }
        let position = positions.entry(placement.frame).or_default();
        if *position == occurrence && placement.instance_id == 0 {
            placement.fx.q0rg_playback = playback;
        }
        *position += 1;
    }
}

/// Persist only after the numeric edit succeeded (and a held key was isolated).
fn store_rotation_pivot(
    app: &mut EditorApp,
    reference: PlacementRef,
    pivot: Option<q0s_format::v2::Vec2>,
) {
    let Some(pivot) = pivot else {
        return;
    };
    if let Some(placement) = super::get_mut(&mut app.state.project, reference) {
        placement.pivot = Some(pivot);
    }
}

pub(super) fn apply_placement_edit_at_frame(
    app: &mut EditorApp,
    reference: PlacementRef,
    frame: u16,
    transform: q0s_format::v2::Transform2D,
    fx: PlacementFx,
) -> Option<usize> {
    let new_idx = crate::tools::materialize_placement_keyframe_for_edit(
        &mut app.state.project,
        reference.q0rg_id,
        reference.layer_id,
        reference.placement_idx,
        frame,
    )?;
    let placement = super::get_mut(
        &mut app.state.project,
        PlacementRef {
            placement_idx: new_idx,
            ..reference
        },
    )?;
    placement.transform = transform;
    placement.fx = fx;
    Some(new_idx)
}
