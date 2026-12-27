use egui::Ui;
use q0s_format::v2::{BlurFx, DropShadowFx, GlowFx, PlacementFx, Rgba};

use super::{c, caption, details, fx_toggle, paint, FxEdits, FxField, Rail, Track};

pub(super) fn render(
    ui: &mut Ui,
    fx: &mut PlacementFx,
    values: &[PlacementFx],
    edits: &mut FxEdits,
) {
    ui.push_id("fx_glow", |ui| glow(ui, fx, values, edits));
    ui.push_id("fx_blur", |ui| blur(ui, fx, values, edits));
    ui.push_id("fx_shadow", |ui| shadow(ui, fx, values, edits));
    ui.push_id("fx_outline", |ui| outline(ui, fx, values, edits));
}

struct Fields<'a> {
    values: &'a [PlacementFx],
    edits: &'a mut FxEdits,
}
impl Fields<'_> {
    fn color(&mut self, ui: &mut Ui, field: FxField, color: &mut Rgba) {
        let label = caption("Color", field, self.values);
        let r = paint::swatch(ui, &label, *color, |ui| {
            crate::color_picker::edit_rgba(ui, color)
        });
        self.edits.response(field, &r);
    }
    fn quality(&mut self, ui: &mut Ui, field: FxField, value: &mut u8) {
        let label = caption("Quality", field, self.values);
        let r = ui.add(Rail::new(&label, value, 1..=15).track(Track::Steps));
        self.edits.response(field, &r);
    }
    fn strength(&mut self, ui: &mut Ui, field: FxField, value: &mut f32) {
        let label = caption("Strength", field, self.values);
        let r = ui.add(Rail::new(&label, value, 0.0..=4.0).suffix("×"));
        self.edits.response(field, &r);
    }
    fn radius(&mut self, ui: &mut Ui, field: FxField, label: &str, value: &mut f32) {
        let label = caption(label, field, self.values);
        let r = ui.add(
            Rail::new(&label, value, 0.0..=256.0)
                .speed(0.25)
                .suffix(" px")
                .decimals(2)
                .curved()
                .track(Track::Size),
        );
        self.edits.response(field, &r);
    }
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
    if let Some(v) = fx.glow.as_mut() {
        details(ui, |ui| {
            let mut f = Fields { values, edits };
            f.color(ui, FxField::GlowColor, &mut v.color);
            f.radius(ui, FxField::GlowRadiusX, "Radius X", &mut v.radius_x);
            f.radius(ui, FxField::GlowRadiusY, "Radius Y", &mut v.radius_y);
            f.strength(ui, FxField::GlowStrength, &mut v.strength);
            f.quality(ui, FxField::GlowQuality, &mut v.quality);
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
    if let Some(v) = fx.blur.as_mut() {
        details(ui, |ui| {
            let mut f = Fields { values, edits };
            f.radius(ui, FxField::BlurRadiusX, "Radius X", &mut v.radius_x);
            f.radius(ui, FxField::BlurRadiusY, "Radius Y", &mut v.radius_y);
            f.quality(ui, FxField::BlurQuality, &mut v.quality);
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
    if let Some(v) = fx.shadow.as_mut() {
        details(ui, |ui| {
            let mut f = Fields { values, edits };
            f.color(ui, FxField::ShadowColor, &mut v.color);
            f.radius(ui, FxField::ShadowBlur, "Blur", &mut v.blur_radius);
            for (field, label, offset) in [
                (FxField::ShadowOffsetX, "Offset X", &mut v.offset_x),
                (FxField::ShadowOffsetY, "Offset Y", &mut v.offset_y),
            ] {
                let r = c::row(ui, &caption(label, field, values), |ui| {
                    c::number(ui, egui::DragValue::new(offset).speed(0.25).suffix(" px"))
                });
                f.edits.response(field, &r);
            }
            f.strength(ui, FxField::ShadowStrength, &mut v.strength);
            f.quality(ui, FxField::ShadowQuality, &mut v.quality);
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
    if let Some(v) = fx.outline.as_mut() {
        details(ui, |ui| {
            let mut f = Fields { values, edits };
            f.color(ui, FxField::OutlineColor, &mut v.color);
            let label = caption("Width", FxField::OutlineWidth, values);
            let r = ui.add(
                Rail::new(&label, &mut v.width, 0.5..=64.0)
                    .suffix(" px")
                    .track(Track::Size)
                    .curved(),
            );
            f.edits.response(FxField::OutlineWidth, &r);
        });
    }
}
