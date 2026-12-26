use egui::Ui;
use q0s_format::v2::LayerKey;

use crate::app::EditorApp;

use super::effects;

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
    crate::ui::section_header(ui, &layer.name);
    if app.state.project.layer_is_folder(q0rg_id, layer_id) {
        return;
    }
    let key = LayerKey::new(q0rg_id, layer_id);
    let mut metadata = app.state.project.layer_metadata(q0rg_id, layer_id);
    let before = metadata.fx;
    let locked = app.layer_refuses_timeline_edits(q0rg_id, layer_id)
        || app.state.project.layer_is_locked(q0rg_id, layer_id);
    ui.add_enabled_ui(!locked, |ui| {
        let mut filters = metadata.fx.visual();
        effects::render(ui, &mut filters, &[before.visual()]);
        metadata.fx.outline = filters.outline.take();
        metadata.fx.filters = filters;
    });
    let gesture = ui.id().with(("layer_fx_drag", q0rg_id, layer_id));
    let held = ui.input(|input| input.pointer.primary_down());
    let recorded = ui.data_mut(|data| {
        if held {
            data.get_temp::<bool>(gesture).unwrap_or(false)
        } else {
            data.remove::<bool>(gesture);
            false
        }
    });
    if metadata.fx != before {
        if !recorded {
            app.history
                .snapshot_with_session(&app.state.project, &app.session);
            if held {
                ui.data_mut(|data| data.insert_temp(gesture, true));
            }
        }
        app.state.project.layer_metadata.insert(key, metadata);
        app.mark_layer_fx_changed(q0rg_id);
    }
}
