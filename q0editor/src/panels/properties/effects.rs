//! Shared visual effects. Multi-selection applies the edited fields only.

mod filters;

use super::{
    controls::{self as c, Mark, Rail, Track},
    paint,
};
use crate::ui::Icon;

use egui::Ui;
use q0s_format::v2::{BlendMode, PlacementFx, Rgba};

fn blend_mode_name(mode: BlendMode) -> &'static str {
    match mode {
        BlendMode::Normal => "Normal",
        BlendMode::Multiply => "Multiply",
        BlendMode::Screen => "Screen",
        BlendMode::Add => "Add",
        BlendMode::Overlay => "Overlay",
    }
}

#[derive(Clone, Copy)]
enum FxField {
    Opacity,
    Blend,
    TintEnabled,
    TintColor,
    TintAmount,
    GlowEnabled,
    GlowColor,
    GlowRadiusX,
    GlowRadiusY,
    GlowStrength,
    GlowQuality,
    BlurEnabled,
    BlurRadiusX,
    BlurRadiusY,
    BlurQuality,
    ShadowEnabled,
    ShadowColor,
    ShadowBlur,
    ShadowOffsetX,
    ShadowOffsetY,
    ShadowStrength,
    ShadowQuality,
    OutlineEnabled,
    OutlineWidth,
    OutlineColor,
    Reset,
}

impl FxField {
    fn mixed(self, values: &[PlacementFx]) -> bool {
        let Some(first) = values.first() else {
            return false;
        };
        values.iter().skip(1).any(|value| match self {
            Self::Opacity => value.opacity != first.opacity,
            Self::Blend => value.blend_mode != first.blend_mode,
            Self::TintEnabled => value.tint.is_some() != first.tint.is_some(),
            Self::TintColor => value.tint.map(|v| v.color) != first.tint.map(|v| v.color),
            Self::TintAmount => value.tint.map(|v| v.amount) != first.tint.map(|v| v.amount),
            Self::GlowEnabled => value.glow.is_some() != first.glow.is_some(),
            Self::GlowColor => value.glow.map(|v| v.color) != first.glow.map(|v| v.color),
            Self::GlowRadiusX => value.glow.map(|v| v.radius_x) != first.glow.map(|v| v.radius_x),
            Self::GlowRadiusY => value.glow.map(|v| v.radius_y) != first.glow.map(|v| v.radius_y),
            Self::GlowStrength => value.glow.map(|v| v.strength) != first.glow.map(|v| v.strength),
            Self::GlowQuality => value.glow.map(|v| v.quality) != first.glow.map(|v| v.quality),
            Self::BlurEnabled => value.blur.is_some() != first.blur.is_some(),
            Self::BlurRadiusX => value.blur.map(|v| v.radius_x) != first.blur.map(|v| v.radius_x),
            Self::BlurRadiusY => value.blur.map(|v| v.radius_y) != first.blur.map(|v| v.radius_y),
            Self::BlurQuality => value.blur.map(|v| v.quality) != first.blur.map(|v| v.quality),
            Self::ShadowEnabled => value.shadow.is_some() != first.shadow.is_some(),
            Self::ShadowColor => value.shadow.map(|v| v.color) != first.shadow.map(|v| v.color),
            Self::ShadowBlur => {
                value.shadow.map(|v| v.blur_radius) != first.shadow.map(|v| v.blur_radius)
            }
            Self::ShadowOffsetX => {
                value.shadow.map(|v| v.offset_x) != first.shadow.map(|v| v.offset_x)
            }
            Self::ShadowOffsetY => {
                value.shadow.map(|v| v.offset_y) != first.shadow.map(|v| v.offset_y)
            }
            Self::ShadowStrength => {
                value.shadow.map(|v| v.strength) != first.shadow.map(|v| v.strength)
            }
            Self::ShadowQuality => {
                value.shadow.map(|v| v.quality) != first.shadow.map(|v| v.quality)
            }
            Self::OutlineEnabled => value.outline.is_some() != first.outline.is_some(),
            Self::OutlineWidth => value.outline.map(|v| v.width) != first.outline.map(|v| v.width),
            Self::OutlineColor => value.outline.map(|v| v.color) != first.outline.map(|v| v.color),
            Self::Reset => false,
        })
    }
}

#[derive(Default)]
pub(super) struct FxEdits(u32);

impl FxEdits {
    fn mark(&mut self, field: FxField) {
        self.0 |= 1 << field as u32;
    }
    fn has(&self, field: FxField) -> bool {
        self.0 & (1 << field as u32) != 0
    }
    pub(super) fn changed(&self) -> bool {
        self.0 != 0
    }
    fn response(&mut self, field: FxField, response: &egui::Response) {
        if response.changed() {
            self.mark(field);
        }
    }

    /// Apply only the controls edited by the user. In particular, a tint color
    /// must not copy the first object's alpha, filters or playback into others.
    pub(super) fn apply(&self, value: &mut PlacementFx, draft: PlacementFx) {
        if self.has(FxField::Reset) {
            let playback = value.q0rg_playback;
            *value = PlacementFx::default();
            value.q0rg_playback = playback;
        }
        if self.has(FxField::Opacity) {
            value.opacity = draft.opacity;
        }
        if self.has(FxField::Blend) {
            value.blend_mode = draft.blend_mode;
        }
        macro_rules! optional {
            ($member:ident, $enabled:ident, $($field:ident => $property:ident),+ $(,)?) => {
                if self.has(FxField::$enabled) {
                    if let Some(source) = draft.$member { value.$member.get_or_insert(source); }
                    else { value.$member = None; }
                }
                if $(self.has(FxField::$field))||+ {
                    if let Some(source) = draft.$member {
                        let target = value.$member.get_or_insert(source);
                        $(if self.has(FxField::$field) { target.$property = source.$property; })+
                    }
                }
            };
        }
        optional!(tint, TintEnabled, TintColor => color, TintAmount => amount);
        optional!(glow, GlowEnabled, GlowColor => color, GlowRadiusX => radius_x,
            GlowRadiusY => radius_y, GlowStrength => strength, GlowQuality => quality);
        optional!(blur, BlurEnabled, BlurRadiusX => radius_x, BlurRadiusY => radius_y, BlurQuality => quality);
        optional!(shadow, ShadowEnabled, ShadowColor => color, ShadowBlur => blur_radius,
            ShadowOffsetX => offset_x, ShadowOffsetY => offset_y, ShadowStrength => strength,
            ShadowQuality => quality);
        optional!(outline, OutlineEnabled, OutlineWidth => width, OutlineColor => color);
    }
}

fn caption(label: &str, field: FxField, values: &[PlacementFx]) -> String {
    if field.mixed(values) {
        format!("{label} (mixed)")
    } else {
        label.into()
    }
}

fn fx_toggle(
    ui: &mut Ui,
    enabled: &mut bool,
    field: FxField,
    label: &str,
    values: &[PlacementFx],
) -> egui::Response {
    let mark = match field {
        FxField::TintEnabled => Mark::Tint,
        FxField::GlowEnabled => Mark::Glow,
        FxField::BlurEnabled => Mark::Blur,
        FxField::ShadowEnabled => Mark::Shadow,
        FxField::OutlineEnabled => Mark::Outline,
        _ => unreachable!("non-switch effect field"),
    };
    c::toggle(ui, Some(mark), label, enabled, field.mixed(values))
}

// Isolate the control ids of each filter. Inserting a filter above another
// must not transfer the latter's focus, picker or hover animation to it.
fn details(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    egui::Frame::none()
        .fill(c::surface(ui, 0.038))
        .rounding(c::radius(ui))
        .inner_margin(egui::Margin::symmetric(8., 6.))
        .show(ui, body);
}

pub(super) fn render(ui: &mut Ui, fx: &mut PlacementFx, values: &[PlacementFx]) -> FxEdits {
    let mut edits = FxEdits::default();
    c::bar(ui, Mark::Icon(Icon::Properties), "Effects", |ui| {
        let reset = ui
            .add_enabled_ui(values.iter().any(|v| !v.is_identity()), |ui| {
                c::action(ui, Mark::Icon(Icon::Undo), "Reset")
            })
            .inner;
        if reset.clicked() {
            let playback = fx.q0rg_playback;
            *fx = PlacementFx::default();
            fx.q0rg_playback = playback;
            edits.mark(FxField::Reset);
        }
    });
    compositing(ui, fx, values, &mut edits);
    ui.add_space(4.0);
    ui.push_id("fx_tint", |ui| tint(ui, fx, values, &mut edits));
    filters::render(ui, fx, values, &mut edits);
    edits
}

fn compositing(ui: &mut Ui, fx: &mut PlacementFx, values: &[PlacementFx], edits: &mut FxEdits) {
    let mut percent = fx.opacity * 100.;
    let label = caption("Alpha", FxField::Opacity, values);
    let response = ui.add(
        Rail::new(&label, &mut percent, 0.0..=100.0)
            .track(Track::Opacity(ui.visuals().strong_text_color()))
            .suffix("%"),
    );
    edits.response(FxField::Opacity, &response);
    if response.changed() {
        fx.opacity = (percent / 100.).clamp(0., 1.);
    }
    c::row(ui, "Blend", |ui| {
        egui::ComboBox::from_id_source("placement_fx_blend")
            .width(ui.available_width())
            .selected_text(if FxField::Blend.mixed(values) {
                "Mixed"
            } else {
                blend_mode_name(fx.blend_mode)
            })
            .show_ui(ui, |ui| {
                for mode in [
                    BlendMode::Normal,
                    BlendMode::Multiply,
                    BlendMode::Screen,
                    BlendMode::Add,
                    BlendMode::Overlay,
                ] {
                    if ui
                        .selectable_value(&mut fx.blend_mode, mode, blend_mode_name(mode))
                        .clicked()
                    {
                        edits.mark(FxField::Blend);
                    }
                }
            });
    });
}

fn tint(ui: &mut Ui, fx: &mut PlacementFx, values: &[PlacementFx], edits: &mut FxEdits) {
    let mut tint_enabled = fx.tint.is_some();
    let toggle = fx_toggle(
        ui,
        &mut tint_enabled,
        FxField::TintEnabled,
        "Tint Color Effect",
        values,
    );
    if toggle.changed() {
        fx.tint = tint_enabled.then_some(q0s_format::v2::TintFx {
            color: Rgba {
                r: 255,
                g: 64,
                b: 64,
                a: 255,
            },
            amount: 0.5,
        });
        edits.mark(FxField::TintEnabled);
    }
    if let Some(tint) = fx.tint.as_mut() {
        details(ui, |ui| {
            let mut rgb = [tint.color.r, tint.color.g, tint.color.b];
            let response = paint::swatch(
                ui,
                &caption("Color", FxField::TintColor, values),
                tint.color,
                |ui| crate::color_picker::color_edit_button_srgb(ui, &mut rgb),
            );
            edits.response(FxField::TintColor, &response);
            if response.changed() {
                let [r, g, b] = rgb;
                tint.color = Rgba { r, g, b, a: 255 };
            }
            let mut percent = tint.amount * 100.;
            let label = caption("Amount", FxField::TintAmount, values);
            let color = egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
            let response = ui.add(
                Rail::new(&label, &mut percent, 0.0..=100.0)
                    .track(Track::Opacity(color))
                    .suffix("%"),
            );
            edits.response(FxField::TintAmount, &response);
            if response.changed() {
                tint.amount = percent / 100.;
            }
        });
    }
}
