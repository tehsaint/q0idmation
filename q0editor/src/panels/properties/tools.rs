//! Tool-specific options and the common drawing aids.

mod brush;
mod brush_library;
mod brush_preview;
mod eraser;
mod shapes;

use egui::Ui;

use crate::app::EditorApp;
use crate::state::{BrushSizePreview, Tool};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ToolPropertyKind {
    Select,
    Lasso,
    Hand,
    Subselect,
    Pen,
    Pencil,
    Brush,
    Eraser,
    Knife,
    Line,
    ClosedShape,
    Polygon,
    Fill,
    Eyedropper,
    Text,
    Rig,
}

fn tool_property_kind(tool: Tool) -> ToolPropertyKind {
    match tool {
        Tool::Select => ToolPropertyKind::Select,
        Tool::Lasso => ToolPropertyKind::Lasso,
        Tool::Hand => ToolPropertyKind::Hand,
        Tool::Subselect => ToolPropertyKind::Subselect,
        Tool::Pen => ToolPropertyKind::Pen,
        Tool::Pencil => ToolPropertyKind::Pencil,
        Tool::Brush => ToolPropertyKind::Brush,
        Tool::Eraser => ToolPropertyKind::Eraser,
        Tool::Knife => ToolPropertyKind::Knife,
        Tool::Line => ToolPropertyKind::Line,
        Tool::Rectangle | Tool::Oval => ToolPropertyKind::ClosedShape,
        Tool::Polygon => ToolPropertyKind::Polygon,
        Tool::Bucket => ToolPropertyKind::Fill,
        Tool::Eyedropper => ToolPropertyKind::Eyedropper,
        Tool::Text => ToolPropertyKind::Text,
        Tool::Rig => ToolPropertyKind::Rig,
    }
}

pub(super) fn render(app: &mut EditorApp, ui: &mut Ui) {
    // The tool's shortcut sits by its name, quietly, to change it right here.
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        crate::ui::section_title(ui, app.session.current_tool.label());
        let command = crate::hotkeys::ShortcutCommand::for_tool(app.session.current_tool);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            crate::panels::shortcuts::chip(app, ui, command);
        });
    });

    if matches!(
        app.session.current_tool,
        Tool::Brush
            | Tool::Pencil
            | Tool::Pen
            | Tool::Line
            | Tool::Rectangle
            | Tool::Oval
            | Tool::Polygon
    ) {
        if crate::object_drawing::editing(app) {
            tool_hint(app, ui, crate::object_drawing::EDIT_HINT);
        } else {
            aid_checkbox(
                app,
                ui,
                |aids| &mut aids.object_drawing,
                "Object Drawing Mode",
                crate::object_drawing::HINT,
            );
        }
    }

    match tool_property_kind(app.session.current_tool) {
        ToolPropertyKind::Select => {
            tool_hint(
                app,
                ui,
                "Drag artwork to move it; Alt-drag artwork to duplicate. Alt-drag the anchor cross to reposition it. Double-click a line to pick every line joined to it.",
            );
            aid_checkbox(
                app,
                ui,
                |aids| &mut aids.transform_box,
                "Transform box",
                "Off: the Select tool only moves things, with no handles to catch by mistake",
            );
        }
        ToolPropertyKind::Lasso => tool_hint(
            app,
            ui,
            "Draw a loop to select contours and objects inside or touching it.",
        ),
        ToolPropertyKind::Text => {
            crate::text_tool::render_tool_defaults(app, ui);
            tool_hint(
                app,
                ui,
                "Click the stage to add text. Click existing text to edit it.",
            );
        }
        ToolPropertyKind::Hand => tool_hint(
            app,
            ui,
            "Drag the stage to pan. Hold Space from any other tool for a temporary hand.",
        ),
        ToolPropertyKind::Subselect => tool_hint(
            app,
            ui,
            "Edit individual vector anchors and handles. Drag over empty stage to pick many points, on several lines at once, then drag one of them to move them all. Drag a line's middle to bend it.",
        ),
        ToolPropertyKind::Pen => {
            shapes::stroke_tool_properties(app, ui, "Pen path", true, true);
            crossing_option(app, ui);
            tool_hint(
                app,
                ui,
                "Click for a corner, drag for a curve (Alt: one handle, Shift: 45°). Click the first point to close; Enter or double-click ends. Backspace takes a point back.",
            );
        }
        ToolPropertyKind::Pencil => {
            use crate::settings::PencilMode;
            shapes::stroke_tool_properties(app, ui, "Freehand line", false, true);
            let before = app.settings.pencil_mode;
            ui.horizontal(|ui| {
                ui.label("Mode");
                for (mode, name, hint) in [
                    (
                        PencilMode::Ink,
                        "Ink",
                        "Keeps the line as drawn, wobbles and all",
                    ),
                    (
                        PencilMode::Smooth,
                        "Smooth",
                        "Evens the line into smooth curves; sharp turns stay corners",
                    ),
                    (
                        PencilMode::Straighten,
                        "Straighten",
                        "Stretches that run nearly straight become straight lines",
                    ),
                ] {
                    ui.selectable_value(&mut app.settings.pencil_mode, mode, name)
                        .on_hover_text(hint);
                }
            });
            let smoothed = ui
                .add(egui::Slider::new(&mut app.settings.pencil_smoothing, 0..=100).text("Smoothing"))
                .on_hover_text("How far the line is evened out; what you see while drawing is what you get");
            if app.settings.pencil_mode != before || smoothed.drag_stopped() || (smoothed.changed() && !smoothed.dragged()) {
                app.settings.save();
            }
        }
        ToolPropertyKind::Brush => brush::render(app, ui),
        ToolPropertyKind::Eraser => eraser::render(app, ui),
        ToolPropertyKind::Knife => knife_properties(app, ui),
        ToolPropertyKind::Line => {
            shapes::stroke_tool_properties(app, ui, "Straight line", false, true);
            middle_option(app, ui);
            crossing_option(app, ui);
        }
        ToolPropertyKind::ClosedShape => {
            shapes::stroke_tool_properties(app, ui, "Closed shape", true, false);
            middle_option(app, ui);
        }
        ToolPropertyKind::Polygon => {
            shapes::stroke_tool_properties(app, ui, "Polygon", true, false);
            ui.horizontal(|ui| {
                ui.label("Style");
                ui.selectable_value(&mut app.session.polygon_star, false, "Polygon");
                ui.selectable_value(&mut app.session.polygon_star, true, "Star");
            });
            let mut sides = app.session.polygon_sides.clamp(3, 32);
            if ui
                .add(egui::Slider::new(&mut sides, 3..=32).text("Sides"))
                .changed()
            {
                app.session.polygon_sides = sides;
            }
            if app.session.polygon_star {
                let mut inset = app.session.polygon_star_inset.clamp(0.1, 0.9);
                if ui
                    .add(
                        egui::Slider::new(&mut inset, 0.1..=0.9)
                            .fixed_decimals(2)
                            .text("Star point size"),
                    )
                    .changed()
                {
                    app.session.polygon_star_inset = inset;
                }
            }
            tool_hint(
                app,
                ui,
                "Drag from the centre to size and turn the polygon. Hold Shift to snap the angle.",
            );
        }
        ToolPropertyKind::Fill => shapes::fill_tool_properties(app, ui),
        ToolPropertyKind::Eyedropper => tool_hint(
            app,
            ui,
            "Click vector paint to copy its fill or stroke, or anything else to take the colour shown there. Drag from the stage to pick from anywhere on screen. Shift picks into the stroke.",
        ),
        ToolPropertyKind::Rig => crate::rigging::render_properties(app, ui),
    }
}

fn knife_properties(app: &mut EditorApp, ui: &mut Ui) {
    tool_hint(
        app,
        ui,
        "Drag across shapes on this layer to cut them apart; Shift cuts straight. Fills fall into pieces you can move or delete, outlines open along the cut.",
    );
    let mut gap = app.settings.aids.knife_gap;
    let gap_response = ui
        .add(
            egui::Slider::new(&mut gap, 0..=24)
                .text("Gap")
                .suffix(" px"),
        )
        .on_hover_text("How wide a crack the cut leaves; 0 only parts the pieces");
    update_brush_size_preview(app, &gap_response, BrushSizePreview::KnifeGap);
    if gap_response.changed() {
        app.settings.aids.knife_gap = gap;
        app.settings.save();
    }
    aid_checkbox(
        app,
        ui,
        |aids| &mut aids.knife_jagged,
        "Jagged crack",
        "Cut along a zigzag following the line drawn, for broken and cracked looks",
    );
}

fn middle_option(app: &mut EditorApp, ui: &mut Ui) {
    aid_checkbox(
        app,
        ui,
        |aids| &mut aids.from_middle,
        "Draw from the middle",
        "The drag starts in the middle and grows both ways. Hold Alt for the same; Shift keeps it square or at 45 degrees",
    );
}

fn crossing_option(app: &mut EditorApp, ui: &mut Ui) {
    if crate::object_drawing::enabled(app) {
        return;
    }
    aid_checkbox(
        app,
        ui,
        |aids| &mut aids.split_crossings,
        "Cut lines where they cross",
        "New lines and the lines they cross are cut where they meet, so each piece can be picked on its own",
    );
}

fn tool_hint(app: &EditorApp, ui: &mut Ui, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .color(app.settings.theme.text_dim.to_color32())
            .small(),
    );
}

/// A switch kept in the settings, saved as soon as it is flipped.
fn aid_checkbox(
    app: &mut EditorApp,
    ui: &mut Ui,
    value: fn(&mut crate::settings::DrawingAids) -> &mut bool,
    label: &str,
    hint: &str,
) {
    let mut on = *value(&mut app.settings.aids);
    if crate::ui::switch(ui, &mut on, label)
        .on_hover_text(hint)
        .changed()
    {
        *value(&mut app.settings.aids) = on;
        app.settings.save();
    }
}

fn update_brush_size_preview(
    app: &mut EditorApp,
    response: &egui::Response,
    kind: BrushSizePreview,
) {
    update_brush_size_preview_any(app, &[response], kind);
}

fn update_brush_size_preview_any(
    app: &mut EditorApp,
    responses: &[&egui::Response],
    kind: BrushSizePreview,
) {
    let active = responses
        .iter()
        .any(|r| r.is_pointer_button_down_on() || r.dragged() || r.changed() || r.has_focus());
    if active {
        app.session.brush_size_preview = Some(kind);
    } else if app.session.brush_size_preview == Some(kind) {
        app.session.brush_size_preview = None;
    }
}

fn opacity_control(ui: &mut Ui, alpha: &mut u8) {
    let mut opacity = f32::from(*alpha) * 100.0 / 255.0;
    if ui
        .add(egui::Slider::new(&mut opacity, 0.0..=100.0).suffix("%"))
        .changed()
    {
        *alpha = (opacity * 255.0 / 100.0).round().clamp(0.0, 255.0) as u8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_gets_a_specific_properties_kind() {
        let kinds = [
            tool_property_kind(Tool::Select),
            tool_property_kind(Tool::Lasso),
            tool_property_kind(Tool::Subselect),
            tool_property_kind(Tool::Pen),
            tool_property_kind(Tool::Pencil),
            tool_property_kind(Tool::Brush),
            tool_property_kind(Tool::Eraser),
            tool_property_kind(Tool::Line),
            tool_property_kind(Tool::Rectangle),
            tool_property_kind(Tool::Polygon),
            tool_property_kind(Tool::Bucket),
            tool_property_kind(Tool::Eyedropper),
            tool_property_kind(Tool::Text),
            tool_property_kind(Tool::Rig),
        ];
        for first in 0..kinds.len() {
            for second in (first + 1)..kinds.len() {
                assert_ne!(kinds[first], kinds[second]);
            }
        }
        assert_eq!(
            tool_property_kind(Tool::Rectangle),
            tool_property_kind(Tool::Oval),
            "rectangle and oval intentionally share the closed-shape panel"
        );
    }
}
