//! Tool-specific options and the common drawing aids.

mod brush;
mod brush_library;
mod brush_preview;
mod eraser;
mod gestures;
use gestures::Gesture;
mod shapes;

use super::controls::{self as c, Mark, Rail, Strip, Track};
use crate::ui::Icon;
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

fn pending_save() -> egui::Id {
    egui::Id::new("properties_preferences_pending")
}

/// Keep feedback live without serializing and atomically replacing the
/// settings file for every sampled point of a drag.
fn save_preferences(app: &EditorApp, ui: &Ui) {
    if ui.input(|i| i.pointer.primary_down()) {
        ui.data_mut(|d| d.insert_temp(pending_save(), true));
    } else {
        app.settings.save();
    }
}

pub(super) fn finish_gesture(app: &EditorApp, ui: &Ui) {
    if !ui.input(|i| i.pointer.primary_down())
        && ui
            .data_mut(|d| d.remove_temp::<bool>(pending_save()))
            .unwrap_or(false)
    {
        app.settings.save();
    }
}

pub(super) fn render(app: &mut EditorApp, ui: &mut Ui) {
    // The tool's shortcut sits by its name, quietly, to change it right here.
    let tool = app.session.current_tool;
    let command = crate::hotkeys::ShortcutCommand::for_tool(tool);
    c::bar(ui, Mark::Tool(tool), tool.label(), |ui| {
        crate::panels::shortcuts::chip(app, ui, command)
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
            c::note(ui, crate::object_drawing::EDIT_HINT);
        } else {
            aid_checkbox(
                app,
                ui,
                |aids| &mut aids.object_drawing,
                Some(Mark::Icon(Icon::ObjectDrawing)),
                "Object Drawing Mode",
                crate::object_drawing::HINT,
            );
        }
    }

    match tool_property_kind(app.session.current_tool) {
        ToolPropertyKind::Select => {
            aid_checkbox(
                app,
                ui,
                |aids| &mut aids.transform_box,
                Some(Mark::Transform),
                "Transform box",
                "Hide the handles when you only want to move artwork.",
            );
            gestures::guide(
                ui,
                &[
                    (Gesture::Move, "Drag artwork", "Move the selection"),
                    (Gesture::Copy, "Alt + drag artwork", "Make a copy"),
                    (Gesture::Pivot, "Alt + drag the cross", "Move the pivot"),
                    (
                        Gesture::Chain,
                        "Double-click a line",
                        "Select connected lines",
                    ),
                ],
            );
        }
        ToolPropertyKind::Lasso => {
            gestures::guide(
                ui,
                &[(Gesture::Lasso, "Draw a loop", "Select inside the loop")],
            );
            c::note(ui, "Objects and outlines that touch the loop are included.");
        }
        ToolPropertyKind::Text => {
            crate::text_tool::render_tool_defaults(app, ui);
            c::note(
                ui,
                "Click the stage to add text. Click existing text to edit it.",
            );
        }
        ToolPropertyKind::Hand => {
            gestures::guide(ui, &[(Gesture::Pan, "Drag the stage", "Pan the view")]);
            gestures::hint(ui, "Space", "Hold to pan with another tool active.");
        }
        ToolPropertyKind::Subselect => {
            gestures::guide(
                ui,
                &[
                    (Gesture::Handles, "Drag a point or handle", "Reshape a path"),
                    (
                        Gesture::Marquee,
                        "Drag across empty space",
                        "Select several points",
                    ),
                    (Gesture::Bend, "Drag the middle of a line", "Bend the line"),
                ],
            );
            c::note(
                ui,
                "Drag any selected point to move them all, even across multiple lines.",
            );
        }
        ToolPropertyKind::Pen => {
            shapes::stroke_tool_properties(app, ui, "Pen path", true, true);
            crossing_option(app, ui);
            c::note(
                ui,
                "Click to add a corner. Drag for a curve. Click the first point to close the path.",
            );
            gestures::hint(ui, "Alt", "Drag a single handle");
            gestures::hint(ui, "Shift", "Snap to 45° steps");
            gestures::hint(ui, "Backspace", "Remove the last point");
            gestures::hint(ui, "Enter", "Finish the path, or double-click");
        }
        ToolPropertyKind::Pencil => {
            use crate::settings::PencilMode;
            shapes::stroke_tool_properties(app, ui, "Freehand line", false, true);
            let before = app.settings.pencil_mode;
            c::header(ui, Mark::Smoothing, "Line finish");
            c::choices(
                ui,
                &mut app.settings.pencil_mode,
                &[
                    (PencilMode::Ink, "Ink", None),
                    (PencilMode::Smooth, "Smooth", None),
                    (PencilMode::Straighten, "Straighten", None),
                ],
                Strip::Options,
            );
            let smoothed = ui
                .add(
                    Rail::new("Smoothing", &mut app.settings.pencil_smoothing, 0..=100).suffix("%"),
                )
                .on_hover_text(match app.settings.pencil_mode {
                    PencilMode::Ink => "Keeps the line as drawn, wobbles and all",
                    PencilMode::Smooth => "Evens out curves while keeping sharp turns",
                    PencilMode::Straighten => "Straightens nearly straight sections",
                });
            if app.settings.pencil_mode != before || smoothed.changed() {
                save_preferences(app, ui);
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
            shapes::stroke_tool_properties(app, ui, "Stroke & fill", true, false);
            middle_option(app, ui);
        }
        ToolPropertyKind::Polygon => {
            shapes::polygon(app, ui);
            shapes::stroke_tool_properties(app, ui, "Stroke & fill", true, false);
            c::note(
                ui,
                "Drag from the centre to size and turn the polygon. Hold Shift to snap the angle.",
            );
        }
        ToolPropertyKind::Fill => shapes::fill_tool_properties(app, ui),
        ToolPropertyKind::Eyedropper => {
            c::note(ui,"Click vector artwork to copy its fill or stroke. Click elsewhere to sample the visible colour.");
            gestures::hint(
                ui,
                "Drag",
                "Start on the stage and sample anywhere on screen",
            );
            gestures::hint(ui, "Shift", "Pick the stroke colour");
        }
        ToolPropertyKind::Rig => crate::rigging::render_properties(app, ui),
    }
}

fn knife_properties(app: &mut EditorApp, ui: &mut Ui) {
    c::note(
        ui,
        "Drag across artwork to split fills and open outlines along the cut.",
    );
    gestures::hint(ui, "Shift", "Cut a straight line");
    let mut gap = app.settings.aids.knife_gap;
    let gap_response = ui
        .add(
            Rail::new("Gap", &mut gap, 0..=24)
                .track(Track::Size)
                .suffix(" px"),
        )
        .on_hover_text("How wide a crack the cut leaves; 0 only parts the pieces");
    update_brush_size_preview(app, &gap_response, BrushSizePreview::KnifeGap);
    if gap_response.changed() {
        app.settings.aids.knife_gap = gap;
        save_preferences(app, ui);
    }
    aid_checkbox(
        app,
        ui,
        |aids| &mut aids.knife_jagged,
        None,
        "Jagged crack",
        "Cut along a zigzag following the line drawn, for broken and cracked looks",
    );
}

fn middle_option(app: &mut EditorApp, ui: &mut Ui) {
    aid_checkbox(
        app,
        ui,
        |aids| &mut aids.from_middle,
        None,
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
        None,
        "Cut lines where they cross",
        "New lines and the lines they cross are cut where they meet, so each piece can be picked on its own",
    );
}

/// A switch kept in the settings, saved as soon as it is flipped.
fn aid_checkbox(
    app: &mut EditorApp,
    ui: &mut Ui,
    value: fn(&mut crate::settings::DrawingAids) -> &mut bool,
    mark: Option<Mark>,
    label: &str,
    hint: &str,
) {
    let mut on = *value(&mut app.settings.aids);
    if c::toggle(ui, mark, label, &mut on, false)
        .on_hover_text(hint)
        .changed()
    {
        *value(&mut app.settings.aids) = on;
        save_preferences(app, ui);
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
