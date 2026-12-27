//! Line, shape and bucket paint settings.

use egui::Ui;

use crate::app::EditorApp;
use crate::color_picker::PaintChange;
use crate::state::BrushSizePreview;

use super::super::{
    controls::{self as c, Mark, Rail, Strip, Track},
    paint,
};
use super::update_brush_size_preview;
use crate::color_panel::{self as colors, Slot};

pub(super) fn stroke_tool_properties(
    app: &mut EditorApp,
    ui: &mut Ui,
    title: &str,
    supports_fill: bool,
    supports_cap: bool,
) {
    c::header(ui, Mark::Weight, title);
    let stroke = colors::tool_look(&app.session, Slot::Stroke);
    paint::paint_swatch(
        ui,
        "Stroke color",
        stroke.color,
        paint::caption(stroke.none, None),
        |ui| tool_stroke_box(app, ui, supports_fill),
    );
    if app.session.stroke_none {
        if !supports_fill {
            c::note(ui, "Pick a stroke colour to draw lines.");
        }
    } else {
        tool_opacity(app, ui, Slot::Stroke, "Stroke opacity");
    }
    let width = ui.add(
        Rail::new("Width", &mut app.session.stroke_width, 0.1..=64.0)
            .speed(0.1)
            .suffix(" px")
            .curved()
            .track(Track::Size),
    );
    update_brush_size_preview(app, &width, BrushSizePreview::StrokeWidth);
    if supports_cap {
        let cap = paint::cap_control(ui, &mut app.session.brush_cap);
        let join = paint::join_control(ui, &mut app.session.brush_join);
        if cap || join {
            app.settings.brush_cap = app.session.brush_cap.into();
            app.settings.brush_join = app.session.brush_join.into();
            app.settings.save();
        }
    }
    if supports_fill {
        let fill = colors::tool_look(&app.session, Slot::Fill);
        paint::paint_swatch(
            ui,
            "Fill paint",
            fill.color,
            paint::caption(fill.none, fill.gradient.as_ref()),
            |ui| tool_fill_box(app, ui, true),
        );
        if app.session.fill_color.is_some() {
            tool_opacity(app, ui, Slot::Fill, "Fill opacity");
        }
    }
}

/// The tools' fill box: a colour or a gradient, and none where `allow_none`
/// and the stroke is not none already.
fn tool_fill_box(app: &mut EditorApp, ui: &mut Ui, allow_none: bool) {
    let mut look = colors::tool_look(&app.session, Slot::Fill);
    look.none &= allow_none;
    let none = allow_none.then(|| crate::color_picker::NoneSlot {
        none: &mut look.none,
        allowed: colors::none_allowed(&app.session, Slot::Fill),
    });
    let (_, change) =
        crate::color_picker::edit_paint(ui, &mut look.color, Some(&mut look.gradient), none);
    if change != PaintChange::None {
        let paint = look.paint(change == PaintChange::Shape);
        colors::set_tool_paint(&mut app.session, Slot::Fill, &paint);
    }
}

/// The tools' stroke colour box, with none where `allow_none` and the fill
/// is not none already.
fn tool_stroke_box(app: &mut EditorApp, ui: &mut Ui, allow_none: bool) {
    use crate::color_panel::Paint;
    let mut look = colors::tool_look(&app.session, Slot::Stroke);
    look.none &= allow_none;
    let none = allow_none.then(|| crate::color_picker::NoneSlot {
        none: &mut look.none,
        allowed: colors::none_allowed(&app.session, Slot::Stroke),
    });
    let (response, _) = crate::color_picker::edit_paint(ui, &mut look.color, None, none);
    if response.changed() {
        let paint = if look.none {
            Paint::None
        } else {
            Paint::Color(look.color)
        };
        colors::set_tool_paint(&mut app.session, Slot::Stroke, &paint);
    }
}

/// The opacity of the tools' fill or stroke.
fn tool_opacity(app: &mut EditorApp, ui: &mut Ui, slot: Slot, label: &str) {
    let mut color = colors::tool_look(&app.session, slot).color;
    if !paint::opacity(ui, label, &mut color).changed() {
        return;
    }
    let alpha = color.a;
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
    c::note(ui,
        "Fills enclosed raw regions on the active layer. Existing fills are recolored without changing their geometry.",
    );
    let fill = colors::tool_look(&app.session, Slot::Fill);
    paint::paint_swatch(
        ui,
        "Fill paint",
        fill.color,
        paint::caption(false, fill.gradient.as_ref()),
        |ui| tool_fill_box(app, ui, false),
    );
    tool_opacity(app, ui, Slot::Fill, "Opacity");
    c::row(ui, "Close gaps", |ui| {
        let before = app.settings.aids.bucket_gap;
        egui::ComboBox::from_id_source("bucket_gap")
            .width(ui.available_width())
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
    });
}

/// This is the same path that the gesture on the stage will produce. Pull
/// the silhouette up to add points, or use the neighbouring exact fields.
pub(super) fn polygon(app: &mut EditorApp, ui: &mut Ui) {
    use egui::{vec2, Rect, Sense, Stroke};
    use q0s_format::v2::Vec2;
    let session = &mut app.session;
    let w = (ui.available_width() * 0.26).clamp(46., 84.);
    let h = c::height(ui) * 2. + ui.spacing().item_spacing.y + 1.;
    let mut sides = session.polygon_sides.clamp(3, 32);
    let mut inset = session.polygon_star_inset.clamp(0.1, 0.9);
    ui.horizontal_top(|ui| {
        let (tile, response) = ui.allocate_exact_size(vec2(w, h), Sense::click_and_drag());
        let id = response.id.with("sides");
        if response.drag_started() {
            ui.data_mut(|d| d.insert_temp(id, sides));
        }
        if response.dragged() {
            if let Some(dy) =
                ui.input(|i| Some(i.pointer.press_origin()?.y - i.pointer.interact_pos()?.y))
            {
                let base = ui.data(|d| d.get_temp::<u8>(id)).unwrap_or(sides);
                sides = (f32::from(base) + dy / 6.).round().clamp(3., 32.) as u8;
                session.polygon_sides = sides;
            }
        }
        let hot = c::hover(ui, &response);
        response
            .on_hover_cursor(egui::CursorIcon::ResizeVertical)
            .on_hover_text("Drag up or down to change the number of sides.");
        ui.vertical(|ui| {
            c::choices(
                ui,
                &mut session.polygon_star,
                &[
                    (
                        false,
                        "Polygon",
                        Some(Mark::Tool(crate::state::Tool::Polygon)),
                    ),
                    (true, "Star", Some(Mark::Star)),
                ],
                Strip::Options,
            );
            if ui
                .add(Rail::new("Sides", &mut sides, 3..=32).track(Track::Steps))
                .changed()
            {
                session.polygon_sides = sides;
            }
        });
        if ui.is_rect_visible(tile) {
            let painter = ui.painter();
            let ink = c::accent(ui);
            painter.rect_filled(tile, c::radius(ui), c::surface(ui, 0.05 + hot * 0.03));
            let center = tile.center();
            let radius = w.min(h) * 0.38 + hot * 1.8;
            let origin = Vec2::new(center.x, center.y);
            let edge = Vec2::new(center.x, center.y - radius);
            if let Some(path) =
                crate::tools::polygon_path(origin, edge, sides, session.polygon_star, inset)
            {
                let mut mesh = egui::Mesh::default();
                let fill = ink.gamma_multiply(0.26 + hot * 0.17);
                mesh.colored_vertex(center, fill);
                let points: Vec<_> = path
                    .anchors
                    .into_iter()
                    .map(|a| egui::pos2(a.point.x, a.point.y))
                    .collect();
                let n = points.len() as u32;
                for (i, &point) in points.iter().enumerate() {
                    mesh.colored_vertex(point, fill);
                    mesh.add_triangle(0, i as u32 + 1, (i as u32 + 1) % n + 1);
                }
                painter.add(mesh);
                let line = crate::ui::blend(ink, ui.visuals().text_color(), 0.22);
                painter.add(egui::Shape::closed_line(
                    points,
                    Stroke::new(1.35_f32, line),
                ));
                painter.rect_filled(
                    Rect::from_center_size(egui::pos2(edge.x, edge.y), vec2(4., 4.)),
                    1.,
                    ink,
                );
            }
        }
    });
    if session.polygon_star
        && ui
            .add(Rail::new("Inner radius", &mut inset, 0.1..=0.9).track(Track::Taper))
            .on_hover_text("A smaller inner radius makes sharper points.")
            .changed()
    {
        session.polygon_star_inset = inset;
    }
}
