use egui::Ui;
use q0s_format::v2::LayerKey;

use crate::app::EditorApp;

use super::{
    controls::{self as c, Mark},
    effects,
};
use crate::ui::Icon;

pub(super) fn render(app: &mut EditorApp, ui: &mut Ui) {
    let q0rg_id = app.session.current_q0rg_id;
    let layer_id = app.session.current_layer_id;
    let Some(layer) = app
        .state
        .project
        .q0rgs
        .iter()
        .find(|q| q.q0rg_id == q0rg_id)
        .and_then(|q| q.layers.iter().find(|layer| layer.layer_id == layer_id))
    else {
        return;
    };
    let folder = app.state.project.layer_is_folder(q0rg_id, layer_id);
    c::header(
        ui,
        if folder {
            Mark::Icon(Icon::Folder)
        } else {
            Mark::Stack
        },
        &layer.name,
    );
    if folder {
        c::note(ui, "Select a layer inside this folder to edit its effects.");
        return;
    }
    let key = LayerKey::new(q0rg_id, layer_id);
    let mut metadata = app.state.project.layer_metadata(q0rg_id, layer_id);
    let before = metadata.fx;
    let locked = app.layer_refuses_timeline_edits(q0rg_id, layer_id)
        || app.state.project.layer_is_locked(q0rg_id, layer_id);
    if locked {
        c::note(ui, "Unlock this layer in the timeline to edit its effects.");
    }
    ui.add_enabled_ui(!locked, |ui| {
        let mut filters = metadata.fx.visual();
        effects::render(ui, &mut filters, &[before.visual()]);
        metadata.fx.outline = filters.outline.take();
        metadata.fx.filters = filters;
    });
    if metadata.fx != before {
        if c::first_change(ui) {
            app.history
                .snapshot_with_session(&app.state.project, &app.session);
        }
        app.state.project.layer_metadata.insert(key, metadata);
        app.mark_layer_fx_changed(q0rg_id);
    }
}
