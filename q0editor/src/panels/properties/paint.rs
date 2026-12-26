//! Paint controls shared by tools, vector assets and selections.

use egui::{Color32, Ui};
use q0s_format::v2::Rgba;

pub(super) fn rgba_to_color32(c: Rgba) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
}

pub(super) fn color32_to_rgba(c: Color32) -> Rgba {
    let [r, g, b, a] = c.to_array();
    Rgba { r, g, b, a }
}

/// A colour as the paint stores it: unmultiplied.
pub(super) fn unmultiplied(color: Color32) -> Rgba {
    let [r, g, b, a] = color.to_srgba_unmultiplied();
    Rgba { r, g, b, a }
}

fn cap_label(cap: q0s_format::geom::CapShape) -> &'static str {
    match cap {
        q0s_format::geom::CapShape::Round => "Round",
        q0s_format::geom::CapShape::Butt => "Flat",
        q0s_format::geom::CapShape::Square => "Square",
    }
}

fn join_label(join: q0s_format::geom::JoinShape) -> &'static str {
    match join {
        q0s_format::geom::JoinShape::Miter => "Sharp",
        q0s_format::geom::JoinShape::Round => "Round",
        q0s_format::geom::JoinShape::Bevel => "Cut",
    }
}

/// Nib (end) and corner pickers; returns whether either changed.
pub(super) fn stroke_shape_pickers(
    ui: &mut Ui,
    id: impl std::fmt::Debug,
    cap: &mut q0s_format::geom::CapShape,
    join: &mut q0s_format::geom::JoinShape,
) -> bool {
    use q0s_format::geom::{CapShape, JoinShape};
    let before = (*cap, *join);
    ui.label("Ends");
    egui::ComboBox::from_id_source(format!("stroke_cap_{id:?}"))
        .selected_text(cap_label(*cap))
        .show_ui(ui, |ui| {
            for option in [CapShape::Round, CapShape::Butt, CapShape::Square] {
                ui.selectable_value(cap, option, cap_label(option));
            }
        })
        .response
        .on_hover_text("Round nib, flat cut at the end, or a square nib reaching past it");
    ui.end_row();
    ui.label("Corners");
    egui::ComboBox::from_id_source(format!("stroke_join_{id:?}"))
        .selected_text(join_label(*join))
        .show_ui(ui, |ui| {
            for option in [JoinShape::Miter, JoinShape::Round, JoinShape::Bevel] {
                ui.selectable_value(join, option, join_label(option));
            }
        })
        .response
        .on_hover_text("Sharp points, rounded corners, or corners cut flat");
    ui.end_row();
    before != (*cap, *join)
}
