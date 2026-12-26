//! Vector brush and eraser settings. Save once after all controls have run.

use egui::Ui;
use q0s_format::v2::Rgba;

use crate::advanced_brush::BrushMode;
use crate::app::EditorApp;
use crate::color_picker::PaintChange;
use crate::state::BrushSizePreview;

use super::super::paint::{color32_to_rgba, rgba_to_color32};
use super::{
    brush_library, opacity_control, tool_hint, update_brush_size_preview,
    update_brush_size_preview_any,
};

pub(super) fn render(app: &mut EditorApp, ui: &mut Ui) {
    let mode_before = app.session.brush_mode;
    let classic_before = app.session.brush;
    let advanced_before = app.session.advanced_brush;
    let presets_before = app.settings.advanced_brush_presets.clone();

    ui.horizontal(|ui| {
        ui.label("Mode");
        for mode in BrushMode::ALL {
            ui.selectable_value(&mut app.session.brush_mode, mode, mode.label());
        }
    });
    ui.separator();

    match app.session.brush_mode {
        BrushMode::Classic => classic(app, ui),
        BrushMode::Advanced => advanced(app, ui),
    }

    app.session.advanced_brush = app.session.advanced_brush.sanitized();
    if app.session.brush_mode != mode_before
        || app.session.brush != classic_before
        || app.session.advanced_brush != advanced_before
        || app.settings.advanced_brush_presets != presets_before
    {
        app.settings.brush_mode = app.session.brush_mode.into();
        app.settings.brush.update_from_runtime(app.session.brush);
        app.settings
            .advanced_brush
            .update_from_runtime(app.session.advanced_brush);
        app.settings.save();
    }
}

fn classic(app: &mut EditorApp, ui: &mut Ui) {
    tool_hint(
        app,
        ui,
        "Flash-style vector brush: continuous fill-only sweep and boundary smoothing, with optional \
         pressure/speed size dynamics. No stabilizer, taper or raster materials.",
    );
    egui::Grid::new("classic_brush_settings")
        .num_columns(2)
        .show(ui, |ui| {
            ui.label("Fill");
            tool_paint_box(
                ui,
                &mut app.session.brush.color,
                &mut app.session.brush_gradient,
            );
            ui.end_row();

            ui.label("Opacity");
            opacity_control(ui, &mut app.session.brush.color.a);
            ui.end_row();

            ui.label("Mode");
            let mut mode = app.settings.aids.paint_mode;
            egui::ComboBox::from_id_source("classic_brush_mode")
                .selected_text(mode.label())
                .show_ui(ui, |ui| {
                    for choice in crate::settings::PaintMode::ALL {
                        ui.selectable_value(&mut mode, choice, choice.label())
                            .on_hover_text(choice.hint());
                    }
                })
                .response
                .on_hover_text(mode.hint());
            if mode != app.settings.aids.paint_mode {
                app.settings.aids.paint_mode = mode;
                app.settings.save();
            }
            ui.end_row();

            ui.label("Nib");
            egui::ComboBox::from_id_source("classic_brush_nib")
                .selected_text(app.session.brush.nib.label())
                .show_ui(ui, |ui| {
                    for nib in crate::brush::BrushNib::ALL {
                        ui.selectable_value(&mut app.session.brush.nib, nib, nib.label());
                    }
                });
            ui.end_row();

            ui.label("Size");
            let size_response = ui.add(
                egui::DragValue::new(&mut app.session.brush.size)
                    .speed(0.25)
                    .clamp_range(0.1..=512.0),
            );
            update_brush_size_preview(app, &size_response, BrushSizePreview::Size);
            ui.end_row();

            ui.label("Smoothing");
            ui.add(egui::Slider::new(&mut app.session.brush.smoothing, 0..=100));
            ui.end_row();

            ui.label("Pressure size");
            crate::ui::switch(ui, &mut app.session.brush.pressure_size, "");
            ui.end_row();

            ui.label("Speed size");
            crate::ui::switch(ui, &mut app.session.brush.velocity_size, "");
            ui.end_row();

            ui.label("Faster is");
            let speed_on = app.session.brush.velocity_size;
            ui.add_enabled_ui(speed_on, |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut app.session.brush.velocity_grows, false, "Thinner")
                        .on_hover_text("Quick strokes come out thin, slow ones full size");
                    ui.selectable_value(&mut app.session.brush.velocity_grows, true, "Thicker")
                        .on_hover_text(
                            "Quick strokes come out full size, slow ones at the minimum size",
                        );
                });
            });
            ui.end_row();

            let dynamics_enabled =
                app.session.brush.pressure_size || app.session.brush.velocity_size;
            ui.label("Sensitivity");
            ui.add_enabled(
                dynamics_enabled,
                egui::Slider::new(&mut app.session.brush.dynamics_sensitivity, 0..=100),
            );
            ui.end_row();

            ui.label("Minimum size");
            let min_size_response = ui.add_enabled(
                dynamics_enabled,
                egui::Slider::new(&mut app.session.brush.dynamics_min_size, 0.01..=1.0),
            );
            update_brush_size_preview(app, &min_size_response, BrushSizePreview::MinimumSize);
            ui.end_row();

            ui.label("Scale with stage");
            crate::ui::switch(ui, &mut app.session.brush.scale_with_stage, "");
            ui.end_row();

            ui.label("Sync with eraser");
            crate::ui::switch(ui, &mut app.session.brush.sync_with_eraser, "");
            ui.end_row();
        });
}

fn advanced(app: &mut EditorApp, ui: &mut Ui) {
    tool_hint(
        app,
        ui,
        "Dynamic vector brush with a GPU-mesh live preview. Stabilizer, pressure, velocity, taper \
         and tip dynamics are resolved into compact fill geometry; Glow is an optional material effect.",
    );
    ui.label(
        egui::RichText::new("GPU preview: OpenGL / eframe Glow")
            .small()
            .color(app.settings.theme.text_dim.to_color32()),
    );

    brush_library::render(app, ui);

    egui::Grid::new("advanced_brush_settings")
        .num_columns(2)
        .show(ui, |ui| {
            ui.label("Paint");
            tool_paint_box(
                ui,
                &mut app.session.advanced_brush.color,
                &mut app.session.brush_gradient,
            );
            ui.end_row();

            ui.label("Opacity");
            opacity_control(ui, &mut app.session.advanced_brush.color.a);
            ui.end_row();

            ui.label("Mode");
            let mut mode = app.settings.aids.paint_mode;
            egui::ComboBox::from_id_source("advanced_brush_mode")
                .selected_text(mode.label())
                .show_ui(ui, |ui| {
                    for choice in crate::settings::PaintMode::ALL {
                        ui.selectable_value(&mut mode, choice, choice.label())
                            .on_hover_text(choice.hint());
                    }
                })
                .response
                .on_hover_text(mode.hint());
            if mode != app.settings.aids.paint_mode {
                app.settings.aids.paint_mode = mode;
                app.settings.save();
            }
            ui.end_row();

            ui.label("Size");
            let size_response = ui.add(
                egui::DragValue::new(&mut app.session.advanced_brush.size)
                    .speed(0.25)
                    .clamp_range(0.1..=1024.0),
            );
            ui.end_row();

            ui.label("Smoothing");
            ui.add(egui::Slider::new(
                &mut app.session.advanced_brush.smoothing,
                0..=100,
            ));
            ui.end_row();

            ui.label("Stabilizer");
            ui.add(egui::Slider::new(
                &mut app.session.advanced_brush.stabilizer,
                0..=100,
            ));
            ui.end_row();

            ui.label("Roundness");
            let roundness_response = ui.add(egui::Slider::new(
                &mut app.session.advanced_brush.roundness,
                0.05..=1.0,
            ));
            ui.end_row();

            ui.label("Angle");
            let angle_response = ui.add(
                egui::DragValue::new(&mut app.session.advanced_brush.angle_degrees)
                    .speed(0.5)
                    .clamp_range(-180.0..=180.0)
                    .suffix("°"),
            );
            update_brush_size_preview_any(
                app,
                &[&size_response, &roundness_response, &angle_response],
                BrushSizePreview::Size,
            );
            ui.end_row();

            ui.label("Auto angle");
            crate::ui::switch(ui, &mut app.session.advanced_brush.auto_angle, "");
            ui.end_row();

            ui.label("Taper start");
            ui.add(egui::Slider::new(
                &mut app.session.advanced_brush.taper_start,
                0.0..=0.95,
            ));
            ui.end_row();

            ui.label("Taper end");
            ui.add(egui::Slider::new(
                &mut app.session.advanced_brush.taper_end,
                0.0..=0.95,
            ));
            ui.end_row();

            ui.label("Pressure size");
            crate::ui::switch(ui, &mut app.session.advanced_brush.pressure_size, "");
            ui.end_row();

            ui.label("Pressure min size");
            let min_size_response = ui.add_enabled(
                app.session.advanced_brush.pressure_size,
                egui::Slider::new(
                    &mut app.session.advanced_brush.pressure_min_size,
                    0.01..=1.0,
                ),
            );
            update_brush_size_preview(app, &min_size_response, BrushSizePreview::MinimumSize);
            ui.end_row();

            ui.label("Velocity size");
            ui.add(egui::Slider::new(
                &mut app.session.advanced_brush.velocity_size,
                0.0..=1.0,
            ));
            ui.end_row();

            #[cfg(feature = "appearance-mask-eraser")]
            {
                ui.label("Glow");
                crate::ui::switch(ui, &mut app.session.advanced_brush.glow, "");
                ui.end_row();

                ui.label("Glow radius");
                let glow_radius_response = ui.add_enabled(
                    app.session.advanced_brush.glow,
                    egui::DragValue::new(&mut app.session.advanced_brush.glow_radius)
                        .speed(0.25)
                        .clamp_range(0.25..=256.0),
                );
                update_brush_size_preview(app, &glow_radius_response, BrushSizePreview::GlowRadius);
                ui.end_row();

                ui.label("Glow opacity");
                ui.add_enabled(
                    app.session.advanced_brush.glow,
                    egui::Slider::new(&mut app.session.advanced_brush.glow_opacity, 0.0..=1.0),
                );
                ui.end_row();
            }

            ui.label("Scale with stage");
            crate::ui::switch(ui, &mut app.session.advanced_brush.scale_with_stage, "");
            ui.end_row();
        });
    brush_library::preset_actions(app, ui);
}

/// The paint box for a tool's fill: its colour and gradient.
fn tool_paint_box(
    ui: &mut Ui,
    color: &mut Rgba,
    gradient: &mut Option<crate::paint::PaintGradient>,
) {
    let mut shown = rgba_to_color32(*color);
    let (_, change) = crate::color_picker::paint_edit_button(ui, &mut shown, gradient);
    if change == PaintChange::Color {
        *color = color32_to_rgba(shown);
    }
    if let Some(first) = gradient.as_ref().and_then(|g| g.stops.first()) {
        // the drawing's own colour follows the gradient's first stop, so a
        // gradient turned off later leaves a colour from it
        if change == PaintChange::Stops || change == PaintChange::Shape {
            *color = first.color;
        }
    }
}
