use egui::Ui;

use crate::app::EditorApp;
use crate::state::BrushSizePreview;

use super::super::controls as c;
use super::{brush, update_brush_size_preview};

pub(super) fn render(app: &mut EditorApp, ui: &mut Ui) {
    let brush_before = app.session.brush;
    let eraser_before = app.session.eraser;
    c::switch(
        ui,
        "Sync with brush",
        &mut app.session.brush.sync_with_eraser,
    )
    .on_hover_text(
        "Use the brush nib, size and dynamics. Turn off for independent eraser settings.",
    );
    let b = if app.session.brush.sync_with_eraser {
        &mut app.session.brush
    } else {
        &mut app.session.eraser
    };
    let (size, minimum) = brush::classic_tip(ui, b, false);
    update_brush_size_preview(app, &size, BrushSizePreview::EraserSize);
    update_brush_size_preview(app, &minimum, BrushSizePreview::EraserMinimumSize);

    if app.session.brush != brush_before || app.session.eraser != eraser_before {
        app.settings.brush.update_from_runtime(app.session.brush);
        app.settings.eraser.update_from_runtime(app.session.eraser);
        super::save_preferences(app, ui);
    }
}
