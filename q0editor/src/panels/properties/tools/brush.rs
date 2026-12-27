//! Vector brush and eraser settings. Save once after all controls have run.

use egui::Ui;
use q0s_format::v2::Rgba;

use crate::advanced_brush::BrushMode;
use crate::app::EditorApp;
use crate::color_picker::PaintChange;
use crate::state::BrushSizePreview;

use super::super::{
    controls::{self as c, Mark, Rail, Strip, Track},
    paint,
};
use super::{brush_library, update_brush_size_preview, update_brush_size_preview_any};
use crate::brush::{BrushNib, BrushSettings};

pub(super) fn render(app: &mut EditorApp, ui: &mut Ui) {
    let paint_before = app.settings.aids.paint_mode;
    let mode_before = app.session.brush_mode;
    let classic_before = app.session.brush;
    let advanced_before = app.session.advanced_brush;
    let presets_before = app.settings.advanced_brush_presets.clone();

    c::choices(
        ui,
        &mut app.session.brush_mode,
        &[
            (BrushMode::Classic, "Classic", Some(Mark::Weight)),
            (BrushMode::Advanced, "Advanced", Some(Mark::Dynamics)),
        ],
        Strip::Options,
    );

    match app.session.brush_mode {
        BrushMode::Classic => {
            ui.push_id("classic", |ui| classic(app, ui));
        }
        BrushMode::Advanced => {
            ui.push_id("advanced", |ui| advanced(app, ui));
        }
    }

    app.session.advanced_brush = app.session.advanced_brush.sanitized();
    if app.settings.aids.paint_mode != paint_before
        || app.session.brush_mode != mode_before
        || app.session.brush != classic_before
        || app.session.advanced_brush != advanced_before
        || app.settings.advanced_brush_presets != presets_before
    {
        app.settings.brush_mode = app.session.brush_mode.into();
        app.settings.brush.update_from_runtime(app.session.brush);
        app.settings
            .advanced_brush
            .update_from_runtime(app.session.advanced_brush);
        super::save_preferences(app, ui);
    }
}

fn brush_paint(
    ui: &mut Ui,
    color: &mut Rgba,
    gradient: &mut Option<crate::paint::PaintGradient>,
    mode: &mut crate::settings::PaintMode,
) {
    paint::paint_swatch(
        ui,
        "Fill",
        *color,
        paint::caption(false, gradient.as_ref()),
        |ui| tool_paint_box(ui, color, gradient),
    );
    paint::opacity(ui, "Opacity", color);
    c::row(ui, "Paint mode", |ui| {
        egui::ComboBox::from_id_source("brush_paint_mode")
            .width(ui.available_width())
            .selected_text(mode.label())
            .show_ui(ui, |ui| {
                for choice in crate::settings::PaintMode::ALL {
                    ui.selectable_value(mode, choice, choice.label())
                        .on_hover_text(choice.hint());
                }
            })
            .response
            .on_hover_text(mode.hint());
    });
}

fn classic(app: &mut EditorApp, ui: &mut Ui) {
    brush_paint(
        ui,
        &mut app.session.brush.color,
        &mut app.session.brush_gradient,
        &mut app.settings.aids.paint_mode,
    );
    let (size, minimum) = classic_tip(ui, &mut app.session.brush, true);
    update_brush_size_preview(app, &size, BrushSizePreview::Size);
    update_brush_size_preview(app, &minimum, BrushSizePreview::MinimumSize);
    c::switch(
        ui,
        "Sync with eraser",
        &mut app.session.brush.sync_with_eraser,
    );
}

/// Brush and eraser share the same nib, size and pressure response.
pub(super) fn classic_tip(
    ui: &mut Ui,
    b: &mut BrushSettings,
    show_direction: bool,
) -> (egui::Response, egui::Response) {
    ui.add_space(2.);
    let options = BrushNib::ALL.map(|n| (n, n.label(), Some(Mark::Nib(n))));
    c::row(ui, "Nib", |ui| {
        c::choices(ui, &mut b.nib, &options, Strip::Shapes)
    });
    super::brush_preview::classic(ui, *b, !show_direction);
    let size = ui.add(
        Rail::new("Size", &mut b.size, 0.1..=512.0)
            .curved()
            .track(Track::Size)
            .speed(0.25)
            .suffix(" px")
            .decimals(2),
    );
    ui.add(Rail::new("Smoothing", &mut b.smoothing, 0..=100).suffix("%"));
    c::header(ui, Mark::Dynamics, "Dynamics");
    dynamics(ui, &mut b.pressure_size, &mut b.velocity_size);
    if show_direction && b.velocity_size {
        c::row(ui, "Faster is", |ui| {
            c::choices(
                ui,
                &mut b.velocity_grows,
                &[(false, "Thinner", None), (true, "Thicker", None)],
                Strip::Options,
            )
        });
    }
    let dynamics = b.pressure_size || b.velocity_size;
    ui.add_enabled(
        dynamics,
        Rail::new("Sensitivity", &mut b.dynamics_sensitivity, 0..=100).suffix("%"),
    );
    let min = ui.add_enabled(
        dynamics,
        Rail::new("Minimum size", &mut b.dynamics_min_size, 0.01..=1.0).track(Track::Size),
    );
    c::switch(ui, "Scale with stage", &mut b.scale_with_stage);
    (size, min)
}

fn dynamics(ui: &mut Ui, pressure: &mut bool, speed: &mut bool) {
    if ui.available_width() >= 222. {
        ui.columns(2, |columns| {
            c::switch(&mut columns[0], "Pressure", pressure)
                .on_hover_text("Use pen pressure to control size");
            c::switch(&mut columns[1], "Speed", speed)
                .on_hover_text("Use stroke speed to control size");
        });
    } else {
        c::switch(ui, "Pressure size", pressure);
        c::switch(ui, "Speed size", speed);
    }
}

fn advanced(app: &mut EditorApp, ui: &mut Ui) {
    brush_library::render(app, ui);
    let b = &mut app.session.advanced_brush;
    brush_paint(
        ui,
        &mut b.color,
        &mut app.session.brush_gradient,
        &mut app.settings.aids.paint_mode,
    );
    let size = ui.add(
        Rail::new("Size", &mut b.size, 0.1..=1024.0)
            .curved()
            .track(Track::Size)
            .speed(0.25)
            .suffix(" px")
            .decimals(2),
    );
    ui.add(Rail::new("Smoothing", &mut b.smoothing, 0..=100).suffix("%"));
    ui.add(Rail::new("Stabilizer", &mut b.stabilizer, 0..=100).suffix("%"));
    c::header(ui, Mark::Nib(BrushNib::Slash), "Brush tip");
    let roundness = ui.add(Rail::new("Roundness", &mut b.roundness, 0.05..=1.0).track(Track::Size));
    let angle = c::angle(ui, "Angle", &mut b.angle_degrees, true);
    c::switch(ui, "Auto angle", &mut b.auto_angle)
        .on_hover_text("Turn the nib with the stroke. Angle sets the offset.");
    ui.add(Rail::new("Taper start", &mut b.taper_start, 0.0..=0.95).track(Track::Size));
    ui.add(Rail::new("Taper end", &mut b.taper_end, 0.0..=0.95).track(Track::Taper));
    c::header(ui, Mark::Dynamics, "Dynamics");
    c::switch(ui, "Pressure size", &mut b.pressure_size);
    let min = ui.add_enabled(
        b.pressure_size,
        Rail::new("Minimum size", &mut b.pressure_min_size, 0.01..=1.0).track(Track::Size),
    );
    ui.add(Rail::new("Velocity size", &mut b.velocity_size, 0.0..=1.0));
    c::switch(ui, "Scale with stage", &mut b.scale_with_stage);
    #[cfg(feature = "appearance-mask-eraser")]
    let glow = {
        ui.add_space(3.);
        c::toggle(ui, Some(Mark::Glow), "Glow", &mut b.glow, false);
        let mut response = None;
        if b.glow {
            response = Some(
                ui.add(
                    Rail::new("Glow radius", &mut b.glow_radius, 0.25..=256.0)
                        .curved()
                        .track(Track::Size)
                        .speed(0.25)
                        .suffix(" px")
                        .decimals(2),
                ),
            );
            let rgb = egui::Color32::from_rgb(b.color.r, b.color.g, b.color.b);
            ui.add(
                Rail::new("Glow opacity", &mut b.glow_opacity, 0.0..=1.0)
                    .track(Track::Opacity(rgb)),
            );
        }
        response
    };
    update_brush_size_preview_any(app, &[&size, &roundness, &angle], BrushSizePreview::Size);
    update_brush_size_preview(app, &min, BrushSizePreview::MinimumSize);
    #[cfg(feature = "appearance-mask-eraser")]
    if let Some(response) = glow {
        update_brush_size_preview(app, &response, BrushSizePreview::GlowRadius);
    } else if app.session.brush_size_preview == Some(BrushSizePreview::GlowRadius) {
        app.session.brush_size_preview = None;
    }
    brush_library::preset_actions(app, ui);
}

/// The paint box for a tool's fill: its colour and gradient.
fn tool_paint_box(
    ui: &mut Ui,
    color: &mut Rgba,
    gradient: &mut Option<crate::paint::PaintGradient>,
) {
    let (_, change) = crate::color_picker::edit_paint(ui, color, Some(gradient), None);
    if let Some(first) = gradient.as_ref().and_then(|g| g.stops.first()) {
        // the drawing's own colour follows the gradient's first stop, so a
        // gradient turned off later leaves a colour from it
        if change == PaintChange::Stops || change == PaintChange::Shape {
            *color = first.color;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drag_brush_slider(track_id: &str, alpha: u8, gradient: bool, values: &[u8]) -> Vec<[u8; 4]> {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut color = Rgba {
            r: 240,
            g: 106,
            b: 180,
            a: alpha,
        };
        let mut gradient = gradient.then(|| {
            crate::paint::PaintGradient::starting_from(color, q0s_format::v2::GradientKind::Linear)
        });
        let mut draw = |color: &mut Rgba, events, open| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(900.0, 1100.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        if open {
                            let owner = ui.auto_id_with("screen_color_popup");
                            ui.memory_mut(|memory| memory.open_popup(owner));
                        }
                        tool_paint_box(ui, color, &mut gradient);
                    });
                },
            )
        };
        draw(&mut color, vec![], true);
        draw(&mut color, vec![], false);
        let output = draw(&mut color, vec![], false);
        let texture = ctx.data(|data| {
            data.get_temp::<(u64, [usize; 2], egui::TextureHandle)>(egui::Id::new(track_id))
                .unwrap()
                .2
                .id()
        });
        let track = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Rect(rect) if rect.fill_texture_id == texture => Some(rect.rect),
                _ => None,
            })
            .expect("slider in brush popup");
        let mut samples = Vec::new();
        for &value in values {
            let inset = track.height() * 0.5;
            let pos = egui::pos2(
                track.left() + inset + (track.width() - 2.0 * inset) * f32::from(value) / 255.0,
                track.center().y,
            );
            let mut events = vec![egui::Event::PointerMoved(pos)];
            if samples.is_empty() {
                events.push(egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Default::default(),
                });
            }
            draw(&mut color, events, false);
            samples.push([color.r, color.g, color.b, color.a]);
        }
        samples
    }

    #[test]
    fn dragging_brush_opacity_through_zero_keeps_the_original_rgb() {
        let values = [128, 64, 1, 0, 32, 128, 255];
        for gradient in [false, true] {
            let samples = drag_brush_slider("color_picker_ui_alpha", 255, gradient, &values);
            assert_eq!(
                samples,
                values.map(|a| [240, 106, 180, a]),
                "gradient {gradient}"
            );
        }
    }

    #[test]
    fn dragging_brush_hue_keeps_the_same_brightness_at_half_opacity() {
        let samples = drag_brush_slider("color_picker_ui_hue", 128, false, &[0, 85, 170, 255]);
        assert_eq!(
            samples,
            [
                [240, 106, 106, 128],
                [106, 240, 106, 128],
                [106, 106, 240, 128],
                [240, 106, 106, 128],
            ]
        );
    }
}
