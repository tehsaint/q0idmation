use egui::Ui;

use crate::app::EditorApp;
use crate::state::BrushSizePreview;

use super::{tool_hint, update_brush_size_preview};

pub(super) fn render(app: &mut EditorApp, ui: &mut Ui) {
    tool_hint(
        app,
        ui,
        "A brush that takes away: erases raw graphics along its stroke. Synced, it is the brush exactly; otherwise it keeps its own nib, size, smoothing and dynamics.",
    );
    let brush_before = app.session.brush;
    let eraser_before = app.session.eraser;
    let mut eraser_size_response = None;
    let mut eraser_min_size_response = None;
    egui::Grid::new("classic_eraser_settings")
        .num_columns(2)
        .show(ui, |ui| {
            ui.label("Sync with brush");
            crate::ui::switch(ui, &mut app.session.brush.sync_with_eraser, "");
            ui.end_row();

            let settings = if app.session.brush.sync_with_eraser {
                &mut app.session.brush
            } else {
                &mut app.session.eraser
            };
            ui.label("Nib");
            egui::ComboBox::from_id_source("classic_eraser_nib")
                .selected_text(settings.nib.label())
                .show_ui(ui, |ui| {
                    for nib in crate::brush::BrushNib::ALL {
                        ui.selectable_value(&mut settings.nib, nib, nib.label());
                    }
                });
            ui.end_row();

            ui.label("Size");
            eraser_size_response = Some(
                ui.add(
                    egui::DragValue::new(&mut settings.size)
                        .speed(0.25)
                        .clamp_range(0.1..=512.0),
                ),
            );
            ui.end_row();

            ui.label("Smoothing");
            ui.add(egui::Slider::new(&mut settings.smoothing, 0..=100));
            ui.end_row();

            ui.label("Pressure size");
            crate::ui::switch(ui, &mut settings.pressure_size, "");
            ui.end_row();

            ui.label("Speed size");
            crate::ui::switch(ui, &mut settings.velocity_size, "");
            ui.end_row();

            let dynamics = settings.pressure_size || settings.velocity_size;
            ui.label("Sensitivity");
            ui.add_enabled(
                dynamics,
                egui::Slider::new(&mut settings.dynamics_sensitivity, 0..=100),
            );
            ui.end_row();

            ui.label("Minimum size");
            eraser_min_size_response = Some(ui.add_enabled(
                dynamics,
                egui::Slider::new(&mut settings.dynamics_min_size, 0.01..=1.0),
            ));
            ui.end_row();

            ui.label("Scale with stage");
            crate::ui::switch(ui, &mut settings.scale_with_stage, "");
            ui.end_row();
        });
    if let Some(resp) = eraser_size_response {
        update_brush_size_preview(app, &resp, BrushSizePreview::EraserSize);
    }
    if let Some(resp) = eraser_min_size_response {
        update_brush_size_preview(app, &resp, BrushSizePreview::EraserMinimumSize);
    }
    persist_brush_preferences(app, brush_before);
    if app.session.eraser != eraser_before {
        app.settings.eraser.update_from_runtime(app.session.eraser);
        app.settings.save();
    }
}

fn persist_brush_preferences(app: &mut EditorApp, before: crate::brush::BrushSettings) {
    if app.session.brush != before {
        app.settings.brush.update_from_runtime(app.session.brush);
        app.settings.save();
    }
}
