//! Apply only the edited effect fields to the selected instances.

use std::collections::BTreeMap;

use egui::Ui;
use q0s_format::v2::PlacementFx;

use crate::app::EditorApp;
use crate::state::PlacementRef;

use super::super::{effects, placement};

pub(super) fn render(app: &mut EditorApp, ui: &mut Ui, mut refs: Vec<PlacementRef>) {
    refs.sort_by_key(|r| (r.q0rg_id, r.layer_id, r.placement_idx));
    refs.dedup();
    let frames: Vec<_> = refs
        .iter()
        .map(|r| crate::frame_edit::frame_for(app, *r))
        .collect();
    let Some(values) = active_effects(app, &refs, &frames) else {
        ui.label("Selection is no longer available on this frame");
        return;
    };
    let Some(mut draft) = values.first().copied() else {
        return;
    };
    let replaceable_symbols = app.replaceable_symbol_count_in_selection();
    if replaceable_symbols > 0 {
        ui.horizontal(|ui| {
            crate::ui::section_title(ui, "Symbols");
            let label = if replaceable_symbols == 1 {
                "Replace q0rg".to_string()
            } else {
                format!("Replace {replaceable_symbols} q0rgs")
            };
            if ui.button(label).clicked() {
                app.open_replace_q0rg_dialog_for_selection();
            }
        });
        ui.add_space(4.0);
    }
    crate::ui::section_header(ui, "Shared effects");
    ui.label(egui::RichText::new("Changes apply to every selected object").small());
    let locked = refs
        .iter()
        .any(|r| app.state.project.layer_is_locked(r.q0rg_id, r.layer_id));
    if locked {
        ui.label("Unlock the selected layers to edit their properties");
    }
    let edits = ui
        .add_enabled_ui(!locked, |ui| effects::render(ui, &mut draft, &values))
        .inner;
    if !edits.changed() {
        return;
    }
    let updated: Vec<_> = values
        .iter()
        .copied()
        .map(|mut fx| {
            edits.apply(&mut fx, draft);
            fx
        })
        .collect();
    if updated == values {
        return;
    }

    let gesture = ui.id().with("multi_fx_drag");
    let held = ui.input(|input| input.pointer.primary_down());
    let recorded = ui.data_mut(|data| {
        if held {
            data.get_temp::<bool>(gesture).unwrap_or(false)
        } else {
            data.remove::<bool>(gesture);
            false
        }
    });
    let already_keyframed = refs.iter().zip(&frames).all(|(reference, frame)| {
        app.state
            .project
            .q0rgs
            .iter()
            .find(|q| q.q0rg_id == reference.q0rg_id)
            .and_then(|q| {
                q.layers
                    .iter()
                    .find(|layer| layer.layer_id == reference.layer_id)
            })
            .and_then(|layer| layer.placements.get(reference.placement_idx))
            .is_some_and(|placement| placement.frame == *frame)
    });
    if already_keyframed {
        if !recorded {
            app.history
                .snapshot_with_session(&app.state.project, &app.session);
            if held {
                ui.data_mut(|data| data.insert_temp(gesture, true));
            }
        }
        let mut locators = Vec::with_capacity(refs.len());
        for (reference, fx) in refs.iter().zip(updated) {
            if let Some(placement) = placement::get_mut(&mut app.state.project, *reference) {
                placement.fx = fx;
                locators.push((
                    reference.q0rg_id,
                    reference.layer_id,
                    reference.placement_idx,
                ));
            }
        }
        app.mark_placement_fx_changed(&locators);
        ui.ctx().request_repaint();
        app.session.status = format!("updated effects for {} selected objects", refs.len());
        return;
    }

    // Stage the entire edit so a failed keyframe materialization cannot leave
    // half of a multi-layer selection changed. Held/interpolated FX are baked
    // at this frame; past keys and per-instance playback remain intact.
    let mut project = app.state.project.clone();
    let Some(mapped) = crate::frame_edit::materialize_refs(&mut project, &refs, &frames) else {
        app.session.status = "could not create keyframes for the selected objects".into();
        return;
    };
    for (reference, fx) in mapped.iter().zip(updated) {
        let Some(placement) = placement::get_mut(&mut project, *reference) else {
            return;
        };
        placement.fx = fx;
    }
    if !recorded {
        app.history
            .snapshot_with_session(&app.state.project, &app.session);
        if held {
            ui.data_mut(|data| data.insert_temp(gesture, true));
        }
    }
    let mut edited_layers = BTreeMap::<u16, BTreeMap<u16, u16>>::new();
    for (reference, frame) in refs.iter().zip(&frames) {
        edited_layers
            .entry(reference.q0rg_id)
            .or_default()
            .insert(reference.layer_id, *frame);
    }
    for (q0rg_id, layers) in edited_layers {
        if app.session.onion.edit_frames {
            break;
        }
        crate::app::remap_selection_after_keyframes(
            &app.state.project,
            &project,
            &mut app.session.selection,
            &mut app.session.transform_pivot,
            q0rg_id,
            &layers,
        );
    }
    app.state.project = project;
    if app.session.onion.edit_frames {
        crate::frame_edit::remap(app, &refs, &mapped);
    }
    app.mark_timeline_render_dirty();
    ui.ctx().request_repaint();
    app.session.status = format!("updated effects for {} selected objects", refs.len());
}

// Resolve each layer once, even when many selected objects share its key.
fn active_effects(
    app: &mut EditorApp,
    refs: &[PlacementRef],
    frames: &[u16],
) -> Option<Vec<PlacementFx>> {
    let revision = (
        app.active_project_tab_id().unwrap_or(0),
        app.state.render_revision(),
    );
    let mut active_layers = BTreeMap::new();
    for (reference, frame) in refs.iter().zip(frames) {
        let key = (reference.q0rg_id, reference.layer_id, *frame);
        if active_layers.contains_key(&key) {
            continue;
        }
        if let Some(layer) = app
            .state
            .project
            .q0rgs
            .iter()
            .find(|q| q.q0rg_id == reference.q0rg_id)
            .and_then(|q| {
                q.layers
                    .iter()
                    .find(|layer| layer.layer_id == reference.layer_id)
            })
        {
            active_layers.insert(
                key,
                app.textures
                    .scoped_active_placement_states_at(
                        &app.state.project,
                        revision,
                        reference.q0rg_id,
                        layer,
                        *frame,
                    )
                    .into_iter()
                    .map(|active| (active.index, active.fx))
                    .collect::<BTreeMap<_, _>>(),
            );
        }
    }
    refs.iter()
        .zip(frames)
        .map(|(r, frame)| {
            active_layers
                .get(&(r.q0rg_id, r.layer_id, *frame))?
                .get(&r.placement_idx)
                .copied()
        })
        .collect()
}
