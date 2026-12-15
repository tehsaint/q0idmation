use super::*;
use egui::{Align2, FontId, PointerButton, Stroke};

#[derive(Default)]
pub(super) struct Strip {
    first: usize,
    moving: Option<usize>,
}

impl Flipbook {
    pub(super) fn strip(&mut self, ui: &mut Ui, available: f32, columns: usize, rows: usize) {
        let width = ui.available_width();
        let count = columns * rows;
        let step = vec2(
            (width + 4.) / columns as f32,
            (available + 4.) / rows as f32,
        );
        let height = step.y - 4.;
        let (area, response) =
            ui.allocate_exact_size(vec2(width, available), Sense::click_and_drag());
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        if response.hovered() && self.book.sheets.len() > count {
            let delta = ui.input_mut(|i| {
                if i.modifiers.command {
                    return 0.;
                }
                let delta = i.raw_scroll_delta.x + i.raw_scroll_delta.y;
                i.smooth_scroll_delta = Vec2::ZERO;
                delta
            });
            if delta != 0. {
                let index = if delta < 0. {
                    self.book.current + 1
                } else {
                    self.book.current.saturating_sub(1)
                };
                self.select(index.min(self.book.sheets.len() - 1));
            }
        }
        let slots = self.book.sheets.len().max(self.book.current + 1).max(count);
        let current = self.book.current;
        if current < self.strip.first {
            self.strip.first = current;
        } else if current >= self.strip.first + count {
            self.strip.first = (current / count) * count;
        }
        self.strip.first = self.strip.first.min(slots.saturating_sub(count));
        let slot = |pos: Pos2| {
            let col = (((pos.x - area.left()) / step.x) as usize).min(columns - 1);
            let row = (((pos.y - area.top()) / step.y) as usize).min(rows - 1);
            row * columns + col
        };
        let hovered = response.hover_pos().map(slot);
        let target = response
            .interact_pointer_pos()
            .map(|pos| self.strip.first + slot(pos));
        if let Some(to) = target {
            if response.secondary_clicked() || response.clicked() {
                self.select(to);
            } else if response.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_down())
            {
                if ui.input(|i| i.pointer.primary_pressed() && i.modifiers.shift)
                    && to < self.book.sheets.len()
                {
                    self.strip.moving = Some(to);
                }
                if self.strip.moving.is_none() {
                    self.select(to);
                }
            }
            if response.drag_stopped_by(PointerButton::Primary) {
                if let Some(from) = self.strip.moving.take() {
                    self.reorder(from, to);
                }
            }
        }
        if !ui.input(|i| i.pointer.primary_down()) {
            self.strip.moving = None;
        }
        response.context_menu(|ui| self.frame_menu(ui));
        if self.book.current != current {
            ui.ctx().request_repaint();
        }
        let accent = crate::ui::chrome(ui.ctx()).accent;
        let fg = ui.visuals().text_color();
        let paper = self.book.paper();
        let base = ui.visuals().panel_fill;
        let font = FontId::proportional(if height >= 52. { 12. } else { 10.5 });
        for col in 0..count {
            let i = col + self.strip.first;
            let active = self.book.current == i;
            let frame = self.book.sheets.get(i);
            let drop = self.strip.moving.is_some() && target == Some(i) && frame.is_some();
            let rect = Rect::from_min_size(
                area.min
                    + vec2(
                        (col % columns) as f32 * step.x,
                        (col / columns) as f32 * step.y,
                    ),
                step - Vec2::splat(4.),
            );
            let visual = if active || drop {
                accent
            } else if hovered == Some(col) {
                blend(base, fg, 0.19)
            } else {
                blend(base, fg, 0.064)
            };
            let p = ui.painter();
            p.rect_filled(rect, 5., visual);
            let thumb = Rect::from_min_max(
                rect.min + vec2(2., 2.),
                rect.max - vec2(2., if height >= 52. { 18. } else { 15. }),
            );
            let muted = blend(base, fg, 0.029);
            p.rect_filled(
                thumb,
                3.,
                if frame.is_some() || active {
                    paper
                } else {
                    muted
                },
            );
            if let Some(sheet) = frame.filter(|s| !s.lines.is_empty()) {
                canvas::paint(&ui.painter_at(thumb), thumb.shrink(1.), sheet, None, true);
            } else {
                let dot = if active || frame.is_some() {
                    blend(paper, self.book.swatches()[0], 0.32)
                } else {
                    blend(muted, fg, 0.24)
                };
                p.circle_stroke(thumb.center(), 2.35, Stroke::new(1_f32, dot));
            }
            let label = if active || drop {
                crate::theme::on_accent(accent)
            } else if frame.is_some() {
                fg
            } else {
                blend(base, fg, 0.58)
            };
            let y = (rect.bottom() + thumb.bottom()) * 0.5;
            let hold = frame.map_or(1, |sheet| sheet.hold);
            let text = if hold > 1 && rect.width() > 39. {
                format!("{}  ×{}", i + 1, hold)
            } else {
                (i + 1).to_string()
            };
            p.text(
                pos2(rect.center().x, y),
                Align2::CENTER_CENTER,
                text,
                font.clone(),
                label,
            );
        }
        response
            .on_hover_text("Drag to scrub  ·  Shift-drag to reorder  ·  Right-click for timing");
    }

    pub(super) fn frame_menu(&mut self, ui: &mut Ui) {
        ui.set_min_width(184.);
        ui.spacing_mut().item_spacing.y = 5.;
        let current = self.book.current;
        let len = self.book.sheets.len();
        let can_insert = len.max(current + 1) < MAX_SHEETS;
        let live = current < len;
        ui.horizontal(|ui| {
            ui.label("Hold");
            let mut hold = self.book.sheets.get(current).map_or(1, |s| s.hold);
            let duration = ui.add(
                egui::DragValue::new(&mut hold)
                    .speed(0.12)
                    .clamp_range(1..=MAX_HOLD),
            );
            ui.label(if hold == 1 { "frame" } else { "frames" });
            self.timing(&duration, ui.input(|i| i.time), |book| {
                book.active().hold = hold
            });
        });
        ui.separator();
        let action = |ui: &mut Ui, enabled, label: &str| {
            let (label, hint) = label.split_once('\t').unwrap_or((label, ""));
            let clicked = ui
                .add_enabled(
                    enabled,
                    egui::Button::new(label)
                        .shortcut_text(hint)
                        .frame(false)
                        .min_size(vec2(175., 22.)),
                )
                .clicked();
            if clicked {
                ui.close_menu();
                ui.memory_mut(|m| m.close_popup());
            }
            clicked
        };
        if action(ui, live && can_insert, "Duplicate frame\tF6") {
            self.insert(true);
        }
        if action(ui, can_insert, "Insert blank\tF7") {
            self.insert(false);
        }
        if action(ui, live && current > 0, "Move left") {
            self.reorder(current, current - 1);
        }
        if action(ui, current + 1 < len, "Move right") {
            self.reorder(current, current + 1);
        }
        if action(
            ui,
            live && !self.book.sheets[current].lines.is_empty(),
            "Clear drawing",
        ) {
            self.edit(|book| book.active().lines = Arc::default());
        }
        if action(ui, live, "Delete frame") {
            self.remove();
        }
        ui.separator();
        if action(ui, len > 0, "Clear flipbook…") {
            self.playing = None;
            self.confirm_reset = true;
        }
    }
}
