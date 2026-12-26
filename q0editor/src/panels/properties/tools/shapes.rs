//! Line, shape and bucket paint settings.

use egui::Ui;

use crate::app::EditorApp;
use crate::color_picker::PaintChange;
use crate::state::BrushSizePreview;

use super::super::paint::{rgba_to_color32, stroke_shape_pickers, unmultiplied};
use super::{opacity_control, tool_hint, update_brush_size_preview};

pub(super) fn stroke_tool_properties(
    app: &mut EditorApp,
    ui: &mut Ui,
    title: &str,
    supports_fill: bool,
    supports_cap: bool,
) {
    tool_hint(app, ui, title);
    egui::Grid::new(format!("tool_style_{:?}", app.session.current_tool))
        .num_columns(2)
        .show(ui, |ui| {
            ui.label("Stroke color");
            // Shapes may drop their stroke (not their fill too); a line is
            // its stroke, so it only takes a colour.
            tool_stroke_box(app, ui, supports_fill);
            ui.end_row();

            if app.session.stroke_none {
                if !supports_fill {
                    ui.label("");
                    ui.label(
                        egui::RichText::new("The stroke is none: pick a colour to draw lines")
                            .small()
                            .color(app.settings.theme.text_dim.to_color32()),
                    );
                    ui.end_row();
                }
            } else {
                ui.label("Stroke opacity");
                tool_opacity(app, ui, crate::color_panel::Slot::Stroke);
                ui.end_row();
            }

            ui.label("Width");
            let width_response = ui.add(
                egui::DragValue::new(&mut app.session.stroke_width)
                    .speed(0.1)
                    .clamp_range(0.1..=64.0),
            );
            update_brush_size_preview(app, &width_response, BrushSizePreview::StrokeWidth);
            ui.end_row();

            if supports_cap {
                cap_control(app, ui);
            }
            if supports_fill {
                optional_fill_control(app, ui);
            }
        });
}

fn cap_control(app: &mut EditorApp, ui: &mut Ui) {
    let mut cap = app.session.brush_cap;
    let mut join = app.session.brush_join;
    if stroke_shape_pickers(ui, app.session.current_tool, &mut cap, &mut join) {
        app.session.brush_cap = cap;
        app.session.brush_join = join;
        app.settings.brush_cap = cap.into();
        app.settings.brush_join = join.into();
        app.settings.save();
    }
}

/// The fill of the shape tools and the pen: a colour, a gradient, or none
/// (picked in its popup), as long as the stroke is not none as well.
fn optional_fill_control(app: &mut EditorApp, ui: &mut Ui) {
    ui.label("Fill paint");
    tool_fill_box(app, ui, true);
    ui.end_row();

    if app.session.fill_color.is_some() {
        ui.label("Fill opacity");
        tool_opacity(app, ui, crate::color_panel::Slot::Fill);
        ui.end_row();
    }
}

/// The tools' fill box: a colour or a gradient, and none where `allow_none`
/// and the stroke is not none already.
fn tool_fill_box(app: &mut EditorApp, ui: &mut Ui, allow_none: bool) {
    use crate::color_panel::{self as colors, Slot};
    let look = colors::tool_look(&app.session, Slot::Fill);
    let mut shown = rgba_to_color32(look.color);
    let mut gradient = look.gradient.clone();
    let mut none = look.none && allow_none;
    let (_, change) = if allow_none {
        crate::color_picker::optional_paint_edit_button(
            ui,
            &mut shown,
            &mut gradient,
            &mut none,
            colors::none_allowed(&app.session, Slot::Fill),
        )
    } else {
        crate::color_picker::paint_edit_button(ui, &mut shown, &mut gradient)
    };
    if change != PaintChange::None {
        let paint = colors::Look {
            color: unmultiplied(shown),
            gradient,
            none,
        }
        .paint(change == PaintChange::Shape);
        colors::set_tool_paint(&mut app.session, Slot::Fill, &paint);
    }
}

/// The tools' stroke colour box, with none where `allow_none` and the fill
/// is not none already.
fn tool_stroke_box(app: &mut EditorApp, ui: &mut Ui, allow_none: bool) {
    use crate::color_panel::{self as colors, Paint, Slot};
    let look = colors::tool_look(&app.session, Slot::Stroke);
    let mut shown = rgba_to_color32(look.color);
    let mut none = look.none;
    let changed = if allow_none {
        crate::color_picker::optional_color_edit_button(
            ui,
            &mut shown,
            &mut none,
            colors::none_allowed(&app.session, Slot::Stroke),
        )
        .changed()
    } else {
        let changed = crate::color_picker::color_edit_button_srgba(ui, &mut shown).changed();
        if changed {
            none = false;
        }
        changed
    };
    if changed {
        let paint = if none {
            Paint::None
        } else {
            Paint::Color(unmultiplied(shown))
        };
        colors::set_tool_paint(&mut app.session, Slot::Stroke, &paint);
    }
}

/// The opacity of the tools' fill or stroke.
fn tool_opacity(app: &mut EditorApp, ui: &mut Ui, slot: crate::color_panel::Slot) {
    use crate::color_panel::Slot;
    let mut alpha = crate::color_panel::tool_look(&app.session, slot).color.a;
    let before = alpha;
    opacity_control(ui, &mut alpha);
    if alpha == before {
        return;
    }
    match slot {
        Slot::Fill => {
            if let Some(fill) = app.session.fill_color.as_mut() {
                fill.a = alpha;
            }
            app.session.fill_kept.a = alpha;
        }
        Slot::Stroke => app.session.stroke_color.a = alpha,
    }
}

pub(super) fn fill_tool_properties(app: &mut EditorApp, ui: &mut Ui) {
    tool_hint(
        app,
        ui,
        "Fills enclosed raw regions on the active layer. Existing fills are recolored without changing their geometry.",
    );
    egui::Grid::new("bucket_fill_settings")
        .num_columns(2)
        .show(ui, |ui| {
            ui.label("Fill paint");
            tool_fill_box(app, ui, false);
            ui.end_row();

            ui.label("Opacity");
            tool_opacity(app, ui, crate::color_panel::Slot::Fill);
            ui.end_row();

            ui.label("Close gaps");
            let before = app.settings.aids.bucket_gap;
            egui::ComboBox::from_id_source("bucket_gap")
                .selected_text(before.label())
                .show_ui(ui, |ui| {
                    for gap in crate::settings::GapSize::ALL {
                        ui.selectable_value(&mut app.settings.aids.bucket_gap, gap, gap.label());
                    }
                })
                .response
                .on_hover_text("Fill outlines that are not quite closed");
            if app.settings.aids.bucket_gap != before {
                app.settings.save();
            }
            ui.end_row();
        });
}
