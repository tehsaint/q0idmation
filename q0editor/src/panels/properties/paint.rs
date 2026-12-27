//! Paint swatches, opacity and geometry shared by tools and selections.
use egui::{Color32, Response, Ui};
use q0s_format::geom::{CapShape, JoinShape};
use q0s_format::v2::Rgba;

use super::controls::{self as c, Mark, Rail, Strip, Track};

/// A wide swatch next to a copyable, unpremultiplied colour code.
pub(crate) fn swatch<R>(
    ui: &mut Ui,
    label: &str,
    color: Rgba,
    draw: impl FnOnce(&mut Ui) -> R,
) -> R {
    paint_swatch(ui, label, color, None, draw)
}

/// The stored solid colour is not the visible paint for these slots.
pub(super) fn caption(
    none: bool,
    gradient: Option<&crate::paint::PaintGradient>,
) -> Option<&'static str> {
    use q0s_format::v2::GradientKind;
    if none {
        return Some("None");
    }
    gradient.map(|g| match g.kind {
        GradientKind::Linear => "Linear",
        GradientKind::Radial => "Radial",
    })
}

pub(super) fn paint_swatch<R>(
    ui: &mut Ui,
    label: &str,
    color: Rgba,
    caption: Option<&str>,
    draw: impl FnOnce(&mut Ui) -> R,
) -> R {
    c::row(ui, label, |ui| {
        let width = ui.available_width();
        let code_size = egui::TextStyle::Monospace.resolve(ui.style()).size;
        let space = (code_size * 4.6 + ui.spacing().item_spacing.x + 4.).max(62.);
        let show_code = width >= space + 38.;
        ui.spacing_mut().interact_size.x = (width - if show_code { space } else { 0. }).max(26.);
        let result = draw(ui);
        if show_code {
            if let Some(caption) = caption {
                ui.label(egui::RichText::new(caption).color(c::muted(ui)));
                return result;
            }
            let code = format!("#{:02X}{:02X}{:02X}", color.r, color.g, color.b);
            let r = ui.add(
                egui::Label::new(egui::RichText::new(&code).monospace().color(c::muted(ui)))
                    .sense(egui::Sense::click())
                    .wrap(false),
            );
            if r.on_hover_cursor(egui::CursorIcon::Copy)
                .on_hover_text("Copy RGB hex")
                .clicked()
            {
                ui.output_mut(|o| o.copied_text = code);
            }
        }
        result
    })
}

pub(crate) fn opacity(ui: &mut Ui, label: &str, color: &mut Rgba) -> Response {
    let mut percent = f32::from(color.a) * 100. / 255.;
    let rgb = Color32::from_rgb(color.r, color.g, color.b);
    let response = ui.add(
        Rail::new(label, &mut percent, 0.0..=100.0)
            .track(Track::Opacity(rgb))
            .suffix("%"),
    );
    if response.changed() {
        color.a = (percent * 255. / 100.).round().clamp(0., 255.) as u8;
    }
    response
}

pub(super) fn cap_control(ui: &mut Ui, cap: &mut CapShape) -> bool {
    use CapShape::*;
    c::row(ui, "Ends", |ui| {
        c::choices(
            ui,
            cap,
            &[
                (Round, "Round", Some(Mark::Cap(Round))),
                (Butt, "Flat", Some(Mark::Cap(Butt))),
                (Square, "Square", Some(Mark::Cap(Square))),
            ],
            Strip::Shapes,
        )
    })
}

pub(super) fn join_control(ui: &mut Ui, join: &mut JoinShape) -> bool {
    use JoinShape::*;
    c::row(ui, "Corners", |ui| {
        c::choices(
            ui,
            join,
            &[
                (Miter, "Sharp", Some(Mark::Join(Miter))),
                (Round, "Round", Some(Mark::Join(Round))),
                (Bevel, "Bevel", Some(Mark::Join(Bevel))),
            ],
            Strip::Shapes,
        )
    })
}
