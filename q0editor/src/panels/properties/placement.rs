//! Inspect a single stage instance. Read the active frame once, edit a local
//! draft and only write keyframes after all sections have run.

mod edit;
mod frame_picker;
mod playback;
mod symbol;
mod transform;

pub(crate) use frame_picker::render_frame_picker;

use egui::Ui;
use q0s_format::raster::ActivePlacementState;
use q0s_format::v2::{Placement, PlacementFx, ProjectV2, Q0rgPlayback, Target, Transform2D, Vec2};

use crate::app::{Action, EditorApp};
use crate::state::PlacementRef;

use super::effects;

struct PlacementEdit {
    reference: PlacementRef,
    current_frame: u16,
    active: ActivePlacementState,
    transform: Transform2D,
    rig_bound: bool,
    rotation_pivot: Option<Vec2>,
    fx: PlacementFx,
    changes: Changes,
}

#[derive(Default)]
struct Changes {
    wants_snapshot: bool,
    transform_dirty: bool,
    fx_dirty: bool,
    manual_playback_edit: Option<Q0rgPlayback>,
}

impl Changes {
    fn mark_fx(&mut self) {
        self.fx_dirty = true;
        self.wants_snapshot = true;
    }
}

pub(super) fn render(
    app: &mut EditorApp,
    ui: &mut Ui,
    q0rg_id: u16,
    layer_id: u16,
    placement_idx: usize,
) {
    let reference = PlacementRef {
        q0rg_id,
        layer_id,
        placement_idx,
    };
    let current_frame = crate::frame_edit::frame_for(app, reference);
    let revision = (
        app.active_project_tab_id().unwrap_or(0),
        app.state.render_revision(),
    );
    let Some((source_frame, target, source_pivot, tween, active)) = app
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
        .and_then(|layer| {
            let source = layer.placements.get(reference.placement_idx)?;
            let active = app
                .textures
                .scoped_active_placement_states_at(
                    &app.state.project,
                    revision,
                    reference.q0rg_id,
                    layer,
                    current_frame,
                )
                .into_iter()
                .find(|active| active.index == reference.placement_idx)?;
            Some((
                source.frame,
                source.target,
                source.pivot,
                source.tween,
                active,
            ))
        })
    else {
        ui.label("Selection is no longer available");
        return;
    };
    let (transform, rig_bound) = crate::tools::placement_transform_for_edit(
        &app.state.project,
        q0rg_id,
        layer_id,
        placement_idx,
        current_frame,
    )
    .unwrap_or((active.transform, false));
    let mut draft = PlacementEdit {
        reference,
        current_frame,
        transform,
        rig_bound,
        rotation_pivot: None,
        fx: active.fx,
        active,
        changes: Changes::default(),
    };

    transform::render(app, ui, &mut draft, source_frame, source_pivot);
    crate::easing::render_tween_properties(app, ui, q0rg_id, layer_id, placement_idx, tween);
    if let Target::Q0rg(child_id) = target {
        symbol::render(app, ui, &mut draft, child_id);
    }
    crate::scene3d::placement_3d_properties(
        app,
        ui,
        reference,
        target,
        &mut draft.fx,
        current_frame,
        draft.active.playback_start_frame,
        &mut draft.changes.fx_dirty,
        &mut draft.changes.wants_snapshot,
    );

    let before = draft.fx;
    effects::render(ui, &mut draft.fx, &[before]);
    if draft.fx != before {
        draft.changes.mark_fx();
    }
    object_actions(app, ui, true);
    edit::commit(app, draft);
}

pub(super) fn object_actions(app: &mut EditorApp, ui: &mut Ui, single: bool) {
    let (can_break_apart, break_apart_fx_block) = app.break_apart_selection_state();
    if !single && !can_break_apart && break_apart_fx_block.is_none() {
        return;
    }
    ui.separator();
    let break_apart = ui.add_enabled(
        can_break_apart,
        crate::ui::shortcut_button(
            &app.settings.hotkeys,
            crate::hotkeys::ShortcutCommand::BreakApart,
            "Break Apart",
        ),
    );
    let break_apart = if let Some(reason) = break_apart_fx_block {
        break_apart.on_hover_text(reason)
    } else {
        break_apart
    };
    if break_apart.clicked() {
        app.queue(Action::BreakApartSelection);
    }
    if single
        && app.can_trace_bitmap_selection()
        && ui
            .button("Trace Bitmap…")
            .on_hover_text("Turn this bitmap into vector shapes")
            .clicked()
    {
        app.queue(Action::PromptTraceBitmap);
    }
    if let Some(reason) = break_apart_fx_block {
        ui.label(
            egui::RichText::new(reason)
                .small()
                .color(app.settings.theme.text_dim.to_color32()),
        );
    }
}

pub(super) fn get_mut(project: &mut ProjectV2, reference: PlacementRef) -> Option<&mut Placement> {
    project
        .q0rgs
        .iter_mut()
        .find(|q| q.q0rg_id == reference.q0rg_id)?
        .layers
        .iter_mut()
        .find(|layer| layer.layer_id == reference.layer_id)?
        .placements
        .get_mut(reference.placement_idx)
}

#[cfg(test)]
mod tests;
