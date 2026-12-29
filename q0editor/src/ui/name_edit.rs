//! Name fields select the original once. Subsequent clicks and drags belong
//! to TextEdit, including when the text is wider than its cell.

use egui::text::{CCursor, CCursorRange};
use egui::{pos2, vec2, Color32, Context, FontId, Id, Key, Rect, Response, Stroke, TextEdit, Ui};

fn all(text: &str) -> CCursorRange {
    CCursorRange::two(CCursor::new(0), CCursor::new(text.chars().count()))
}

fn note_focus(ctx: &Context) {
    let frame = ctx.frame_nr();
    ctx.data_mut(|data| data.insert_temp(Id::new("name_edit_focus"), frame));
}

/// egui releases focus on Escape before the editor checks its shortcuts.
/// Leave the key for the field which owned it, preserving the selection.
pub(crate) fn takes_escape(ctx: &Context) -> bool {
    ctx.input(|i| i.key_pressed(Key::Escape)) && {
        let last = ctx.data(|data| data.get_temp::<u64>(Id::new("name_edit_focus")));
        last.is_some_and(|frame| frame + 1 == ctx.frame_nr())
    }
}

/// Prime a newly opened editor before the next input events. Don't inherit
/// the previous draft's text undo stack or horizontal scroll offset.
pub(crate) fn start(ctx: &Context, id: Id, text: &str) {
    let mut state = egui::text_edit::TextEditState::default();
    state.cursor.set_char_range(Some(all(text)));
    state.store(ctx, id);

    // A double-click can arrive after the row was painted as a label. egui
    // permits focusing next frame's TextEdit, but AccessKit requires the
    // focused node in this very frame. Register the same id now so typing
    // immediately still replaces the selection, even before the next paint.
    ctx.accesskit_node_builder(id, |node| {
        if node.role() == egui::accesskit::Role::Unknown {
            node.set_role(egui::accesskit::Role::TextInput);
            node.set_value(text);
            node.add_action(egui::accesskit::Action::Focus);
        }
    });
    ctx.memory_mut(|memory| memory.request_focus(id));
    note_focus(ctx);
    let now = ctx.input(|input| input.time);
    ctx.data_mut(|data| data.insert_temp(id.with("name_start"), now));
    ctx.request_repaint();
}

/// The same short ease as the timeline's opening rows.
pub(crate) fn opening(ctx: &Context, id: Id) -> f32 {
    let now = ctx.input(|i| i.time);
    let start = ctx
        .data(|data| data.get_temp::<f64>(id.with("name_start")))
        .unwrap_or(now - 1.0);
    let t = ((now - start) as f32 / 0.16).clamp(0.0, 1.0);
    if t < 1.0 {
        ctx.request_repaint();
    }
    1.0 - (1.0 - t).powi(3)
}

pub(crate) fn text(ui: &mut Ui, text: &mut String) -> Response {
    field(ui, TextEdit::singleline(text))
}

/// An always-visible name, e.g. the Name property in the inspector.
pub(crate) fn field(ui: &mut Ui, edit: TextEdit<'_>) -> Response {
    show(ui, edit, true, super::accent(ui))
}

fn show(ui: &mut Ui, edit: TextEdit<'_>, select_on_focus: bool, accent: Color32) -> Response {
    let mut output = edit.show(ui);
    let response = output.response;
    let select_all = select_on_focus && response.gained_focus() && !response.changed();
    if select_all {
        output
            .state
            .cursor
            .set_char_range(Some(all(output.galley.text())));
        ui.ctx().request_repaint();
    }
    if response.has_focus() {
        note_focus(ui.ctx());
        // egui paints a translucent selection over the glyphs. On light
        // themes the highlight all but disappears. Redraw just the selected
        // run, respecting the field's horizontal scroll and clipping.
        if let Some(range) = output
            .state
            .cursor
            .range(&output.galley)
            .filter(|r| !r.is_empty())
        {
            let [first, last] = range.sorted_cursors();
            let left = output.galley.pos_from_cursor(&first).left_top();
            let right = output.galley.pos_from_cursor(&last).left_bottom();
            let selected = Rect::from_min_max(left, right)
                .translate(output.galley_pos.to_vec2())
                .intersect(output.text_clip_rect);
            if selected.is_positive() {
                let ink = if egui::Rgba::from(accent).intensity() > 0.22 {
                    Color32::BLACK
                } else {
                    Color32::WHITE
                };
                let painter = ui.painter_at(selected);
                painter.rect_filled(selected, 0.0, accent);
                painter.galley_with_override_text_color(output.galley_pos, output.galley, ink);
            }
        }
    }
    if select_all {
        output.state.store(ui.ctx(), response.id);
    }
    response
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Finish {
    Save,
    Cancel,
}

/// A label-sized editor. It uses a child ui so text length and focus never
/// change the row's layout. The frame can ease away after editing ends.
pub(crate) struct NameCell {
    pub id: Id,
    pub rect: Rect,
    pub font: FontId,
    pub ink: Color32,
    pub accent: Color32,
    pub progress: f32,
}

impl NameCell {
    pub fn show(self, ui: &mut Ui, draft: Option<&mut String>) -> Option<Finish> {
        let Self {
            id,
            rect,
            font,
            ink,
            accent,
            progress,
        } = self;
        let mut cell = ui.child_ui(rect, egui::Layout::left_to_right(egui::Align::Center));
        cell.set_clip_rect(ui.clip_rect().intersect(rect));
        let inset = 3.0 * progress;
        let frame = rect.shrink(0.5);
        let painter = cell.painter();
        painter.rect_filled(
            frame,
            4.0,
            ui.visuals()
                .extreme_bg_color
                .gamma_multiply(0.94 * progress),
        );
        painter.rect_stroke(
            frame,
            4.0,
            Stroke::new(1.0_f32, accent.gamma_multiply(0.78 * progress)),
        );
        let start = frame.left_bottom() + vec2(4.0, -0.5);
        painter.line_segment(
            [
                start,
                pos2(start.x + (frame.width() - 8.0).max(0.0) * progress, start.y),
            ],
            Stroke::new(1.5_f32, accent.gamma_multiply(progress)),
        );
        let draft = draft?;
        cell.visuals_mut().text_cursor_preview = false;
        let response = show(
            &mut cell,
            TextEdit::singleline(draft)
                .id(id)
                .font(font)
                .frame(false)
                .text_color(ink)
                .margin(vec2(inset, 0.0))
                .vertical_align(egui::Align::Center)
                .min_size(rect.size())
                .desired_width(f32::INFINITY),
            false,
            accent,
        );
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            response.surrender_focus();
            return Some(Finish::Cancel);
        }
        if !ui.memory(|memory| memory.has_focus(id)) {
            return Some(if draft.trim().is_empty() {
                Finish::Cancel
            } else {
                Finish::Save
            });
        }
        None
    }
}
