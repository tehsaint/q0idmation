//! The floating picker edits the same key and playback range as Properties.

use egui::{ScrollArea, Ui};
use q0s_format::raster::ActivePlacementState;
use q0s_format::v2::{Placement, ProjectV2, Q0rgPlaybackMode, Target};

use crate::app::EditorApp;
use crate::state::{PlacementRef, Selection};

use super::edit::{apply_placement_edit_at_frame, finish_placement_edit};
use super::playback::{
    q0rg_first_frame, q0rg_frame_grid, q0rg_playback_mode_name, set_q0rg_first_frame,
};
use super::Changes;

fn active_placement_at_frame(
    project: &ProjectV2,
    reference: PlacementRef,
    frame: u16,
) -> Option<(&Placement, ActivePlacementState)> {
    let layer = project
        .q0rgs
        .iter()
        .find(|q| q.q0rg_id == reference.q0rg_id)?
        .layers
        .iter()
        .find(|layer| layer.layer_id == reference.layer_id)?;
    let source = layer.placements.get(reference.placement_idx)?;
    let active = q0s_format::raster::active_placement_states_at(layer, frame)
        .into_iter()
        .find(|active| active.index == reference.placement_idx)?;
    Some((source, active))
}

pub(crate) fn render_frame_picker(app: &mut EditorApp, ui: &mut Ui) {
    let Selection::Placement {
        q0rg_id,
        layer_id,
        placement_idx,
    } = app.session.selection
    else {
        ui.weak("Select a symbol instance on the stage");
        return;
    };
    let reference = PlacementRef {
        q0rg_id,
        layer_id,
        placement_idx,
    };
    let frame = crate::frame_edit::frame_for(app, reference);
    let project = &app.state.project;
    let symbol =
        active_placement_at_frame(project, reference, frame).and_then(|(source, active)| {
            let Target::Q0rg(child_id) = source.target else {
                return None;
            };
            project
                .q0rgs
                .iter()
                .find(|q| q.q0rg_id == child_id)
                .map(|symbol| (symbol, active))
        });
    let Some((symbol, active)) = symbol else {
        ui.weak("Select a symbol instance on the stage");
        return;
    };

    let child_id = symbol.q0rg_id;
    let child_frames = symbol.frame_count.max(1);
    let locked = project.layer_is_locked(q0rg_id, layer_id);
    let mut fx = active.fx;
    let mode = fx.q0rg_playback.mode;
    let single = matches!(
        mode,
        Q0rgPlaybackMode::SingleFrame | Q0rgPlaybackMode::Manual
    );
    let (caption, selected_frame) = if single {
        ("Frame", fx.q0rg_playback.single_frame)
    } else {
        let first = q0rg_first_frame(fx.q0rg_playback, active.playback_start_frame, child_frames);
        let caption = if fx.q0rg_playback.uses_parent_clock() && first != 0 {
            "First frame (parent sync)"
        } else {
            "First frame"
        };
        (caption, first)
    };
    let selected_frame = selected_frame.min(child_frames - 1);
    crate::ui::section_header(ui, crate::graphics::display_q0rg_name(symbol));
    ui.weak(format!(
        "{} · {caption} {} / {child_frames}",
        q0rg_playback_mode_name(mode),
        selected_frame + 1
    ));
    if locked {
        ui.weak("Unlock this layer to pick a frame");
    }

    let project_tab = app.active_project_tab_id();
    let picked = ScrollArea::vertical()
        .id_source(("frame_picker", project_tab, child_id))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_enabled_ui(!locked, |ui| {
                ui.push_id((q0rg_id, layer_id, placement_idx, frame), |ui| {
                    q0rg_frame_grid(app, ui, child_id, child_frames, selected_frame)
                })
                .inner
            })
            .inner
        })
        .inner;
    let Some(picked) = picked.filter(|picked| *picked != selected_frame) else {
        return;
    };
    if single {
        fx.q0rg_playback.single_frame = picked;
    } else {
        set_q0rg_first_frame(&mut fx.q0rg_playback, picked, child_frames);
    }

    app.history
        .snapshot_with_session(&app.state.project, &app.session);
    if let Some(new_idx) =
        apply_placement_edit_at_frame(app, reference, frame, active.transform, fx)
    {
        let manual = (mode == Q0rgPlaybackMode::Manual).then_some(fx.q0rg_playback);
        let changes = Changes {
            manual_playback_edit: manual,
            fx_dirty: true,
            ..Default::default()
        };
        finish_placement_edit(app, reference, new_idx, frame, changes, true);
        ui.ctx().request_repaint();
    }
}
