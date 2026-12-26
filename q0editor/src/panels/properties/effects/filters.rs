use egui::Ui;
use q0s_format::v2::{BlurFx, DropShadowFx, GlowFx, PlacementFx, Rgba};

use super::super::paint::{color32_to_rgba, rgba_to_color32};
use super::{fx_label, fx_toggle, FxEdits, FxField};

pub(super) fn render(
    ui: &mut Ui,
    fx: &mut PlacementFx,
    values: &[PlacementFx],
    edits: &mut FxEdits,
) {
    ui.add_space(4.0);
    ui.label(egui::RichText::new("Filters").small().strong());
    glow(ui, fx, values, edits);
    blur(ui, fx, values, edits);
    shadow(ui, fx, values, edits);
    outline(ui, fx, values, edits);
}

fn glow(ui: &mut Ui, fx: &mut PlacementFx, values: &[PlacementFx], edits: &mut FxEdits) {
    let mut glow_enabled = fx.glow.is_some();
    let glow_toggle = fx_toggle(ui, &mut glow_enabled, FxField::GlowEnabled, "Glow", values);
    if glow_toggle.changed() {
        fx.glow = glow_enabled.then_some(GlowFx {
            color: Rgba {
                r: 255,
                g: 32,
                b: 24,
                a: 255,
            },
            radius_x: 8.0,
            radius_y: 8.0,
            strength: 1.0,
            quality: 3,
        });
        edits.mark(FxField::GlowEnabled);
    }
    if let Some(glow) = fx.glow.as_mut() {
        ui.indent("placement_glow", |ui| {
            egui::Grid::new("placement_glow_grid")
                .num_columns(2)
                .show(ui, |ui| {
                    fx_label(ui, "Color", FxField::GlowColor, values);
                    let mut color = rgba_to_color32(glow.color);
                    let response = crate::color_picker::color_edit_button_srgba(ui, &mut color);
                    edits.response(FxField::GlowColor, &response);
                    if response.changed() {
                        glow.color = color32_to_rgba(color);
                    }
                    ui.end_row();
                    fx_label(ui, "Radius X", FxField::GlowRadiusX, values);
                    let response = ui.add(
                        egui::DragValue::new(&mut glow.radius_x)
                            .speed(0.25)
                            .clamp_range(0.0..=256.0)
                            .suffix(" px"),
                    );
                    edits.response(FxField::GlowRadiusX, &response);
                    ui.end_row();

                    fx_label(ui, "Radius Y", FxField::GlowRadiusY, values);
                    let response = ui.add(
                        egui::DragValue::new(&mut glow.radius_y)
                            .speed(0.25)
                            .clamp_range(0.0..=256.0)
                            .suffix(" px"),
                    );
                    edits.response(FxField::GlowRadiusY, &response);
                    ui.end_row();

                    fx_label(ui, "Strength", FxField::GlowStrength, values);
                    let response = ui.add(
                        egui::Slider::new(&mut glow.strength, 0.0..=4.0)
                            .suffix("x")
                            .show_value(true),
                    );
                    edits.response(FxField::GlowStrength, &response);
                    ui.end_row();

                    fx_label(ui, "Quality", FxField::GlowQuality, values);
                    let response =
                        ui.add(egui::DragValue::new(&mut glow.quality).clamp_range(1..=15));
                    edits.response(FxField::GlowQuality, &response);
                    ui.end_row();
                });
        });
    }
}

fn blur(ui: &mut Ui, fx: &mut PlacementFx, values: &[PlacementFx], edits: &mut FxEdits) {
    let mut blur_enabled = fx.blur.is_some();
    let blur_toggle = fx_toggle(ui, &mut blur_enabled, FxField::BlurEnabled, "Blur", values);
    if blur_toggle.changed() {
        fx.blur = blur_enabled.then_some(BlurFx {
            radius_x: 4.0,
            radius_y: 4.0,
            quality: 3,
        });
        edits.mark(FxField::BlurEnabled);
    }
    if let Some(blur) = fx.blur.as_mut() {
        ui.indent("placement_blur", |ui| {
            egui::Grid::new("placement_blur_grid")
                .num_columns(2)
                .show(ui, |ui| {
                    fx_label(ui, "Radius X", FxField::BlurRadiusX, values);
                    let response = ui.add(
                        egui::DragValue::new(&mut blur.radius_x)
                            .speed(0.25)
                            .clamp_range(0.0..=256.0)
                            .suffix(" px"),
                    );
                    edits.response(FxField::BlurRadiusX, &response);
                    ui.end_row();

                    fx_label(ui, "Radius Y", FxField::BlurRadiusY, values);
                    let response = ui.add(
                        egui::DragValue::new(&mut blur.radius_y)
                            .speed(0.25)
                            .clamp_range(0.0..=256.0)
                            .suffix(" px"),
                    );
                    edits.response(FxField::BlurRadiusY, &response);
                    ui.end_row();

                    fx_label(ui, "Quality", FxField::BlurQuality, values);
                    let response =
                        ui.add(egui::DragValue::new(&mut blur.quality).clamp_range(1..=15));
                    edits.response(FxField::BlurQuality, &response);
                    ui.end_row();
                });
        });
    }
}

fn shadow(ui: &mut Ui, fx: &mut PlacementFx, values: &[PlacementFx], edits: &mut FxEdits) {
    let mut shadow_enabled = fx.shadow.is_some();
    let shadow_toggle = fx_toggle(
        ui,
        &mut shadow_enabled,
        FxField::ShadowEnabled,
        "Drop shadow",
        values,
    );
    if shadow_toggle.changed() {
        fx.shadow = shadow_enabled.then_some(DropShadowFx {
            quality: 3,
            color: Rgba {
                r: 0,
                g: 0,
                b: 0,
                a: 180,
            },
            blur_radius: 6.0,
            offset_x: 4.0,
            offset_y: 4.0,
            strength: 1.0,
        });
        edits.mark(FxField::ShadowEnabled);
    }
    if let Some(shadow) = fx.shadow.as_mut() {
        ui.indent("placement_shadow", |ui| {
            egui::Grid::new("placement_shadow_grid")
                .num_columns(2)
                .show(ui, |ui| {
                    fx_label(ui, "Color", FxField::ShadowColor, values);
                    let mut color = rgba_to_color32(shadow.color);
                    let response = crate::color_picker::color_edit_button_srgba(ui, &mut color);
                    edits.response(FxField::ShadowColor, &response);
                    if response.changed() {
                        shadow.color = color32_to_rgba(color);
                    }
                    ui.end_row();

                    fx_label(ui, "Blur", FxField::ShadowBlur, values);
                    let response = ui.add(
                        egui::DragValue::new(&mut shadow.blur_radius)
                            .speed(0.25)
                            .clamp_range(0.0..=256.0)
                            .suffix(" px"),
                    );
                    edits.response(FxField::ShadowBlur, &response);
                    ui.end_row();

                    fx_label(ui, "Offset X", FxField::ShadowOffsetX, values);
                    let response = ui.add(egui::DragValue::new(&mut shadow.offset_x).speed(0.25));
                    edits.response(FxField::ShadowOffsetX, &response);
                    ui.end_row();

                    fx_label(ui, "Offset Y", FxField::ShadowOffsetY, values);
                    let response = ui.add(egui::DragValue::new(&mut shadow.offset_y).speed(0.25));
                    edits.response(FxField::ShadowOffsetY, &response);
                    ui.end_row();

                    fx_label(ui, "Strength", FxField::ShadowStrength, values);
                    let response = ui.add(
                        egui::Slider::new(&mut shadow.strength, 0.0..=4.0)
                            .suffix("x")
                            .show_value(true),
                    );
                    edits.response(FxField::ShadowStrength, &response);
                    ui.end_row();

                    fx_label(ui, "quality", FxField::ShadowQuality, values);
                    let response =
                        ui.add(egui::DragValue::new(&mut shadow.quality).clamp_range(1..=15));
                    edits.response(FxField::ShadowQuality, &response);
                    ui.end_row();
                });
        });
    }
}

fn outline(ui: &mut Ui, fx: &mut PlacementFx, values: &[PlacementFx], edits: &mut FxEdits) {
    let mut outline_enabled = fx.outline.is_some();
    if fx_toggle(
        ui,
        &mut outline_enabled,
        FxField::OutlineEnabled,
        "Outline",
        values,
    )
    .changed()
    {
        fx.outline = outline_enabled.then_some(q0s_format::v2::Outline2d {
            width: 2.0,
            color: Rgba {
                r: 0,
                g: 0,
                b: 0,
                a: 255,
            },
        });
        edits.mark(FxField::OutlineEnabled);
    }
    if let Some(outline) = &mut fx.outline {
        ui.horizontal(|ui| {
            fx_label(ui, "Width", FxField::OutlineWidth, values);
            let width = ui.add(
                egui::DragValue::new(&mut outline.width)
                    .clamp_range(0.5..=64.0)
                    .speed(0.1)
                    .suffix(" px"),
            );
            edits.response(FxField::OutlineWidth, &width);
            let mut color = rgba_to_color32(outline.color);
            let response = ui.color_edit_button_srgba(&mut color);
            edits.response(FxField::OutlineColor, &response);
            if response.changed() {
                outline.color = color32_to_rgba(color);
            }
        });
    }
}
