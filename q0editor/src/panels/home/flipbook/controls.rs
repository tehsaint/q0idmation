use super::*;
use crate::panels::toolbar::{draw_tool_icon, ToolIcon};
use crate::ui::{chrome, sized_icon_button, sized_icon_toggle};
use egui::{Align, Align2, FontId, Key, Layout, Modifiers, Stroke};

impl Flipbook {
    pub(in crate::panels::home) fn show(
        &mut self,
        ui: &mut Ui,
        shortcuts: bool,
    ) -> Option<ProjectV2> {
        let now = ui.input(|i| i.time);
        if self.book.sheets.is_empty() {
            self.book.dark = ui.visuals().dark_mode;
        }
        let expanded = self.expanded;
        if !ui.input(|i| i.pointer.primary_down()) {
            self.timing_drag = None;
        }
        let mut area = ui.available_rect_before_wrap();
        if expanded {
            let margin = (area.height() * 0.025).clamp(6., 26.);
            area = area.shrink(margin);
            let width = ((area.height() - 169.) * SIZE.x / SIZE.y)
                .max(680.)
                .min(area.width());
            area = Rect::from_center_size(area.center(), vec2(width, area.height()));
        }
        let mut inner =
            ui.child_ui_with_id_source(area, Layout::top_down(Align::Min), "flipbook_controls");
        let ui = &mut inner;
        ui.set_clip_rect(ui.clip_rect().intersect(area.expand(1.)));
        let wide = area.width() >= 640.;
        let tight = area.height() < 300.;
        let gutter = if tight {
            4.
        } else if expanded {
            10.
        } else {
            7.
        };
        let row = if tight {
            28.
        } else if expanded {
            36.
        } else {
            31.
        };
        let strip = if tight {
            40.
        } else if expanded && wide {
            72.
        } else if area.width() < 428. {
            47.
        } else {
            55.
        };
        ui.spacing_mut().item_spacing = vec2(3., gutter);
        if ui.input(|i| i.pointer.any_pressed()) {
            self.engaged = ui.rect_contains_pointer(area);
        }
        if shortcuts
            && (self.engaged || expanded)
            && self.gesture.is_none()
            && !ui.ctx().wants_keyboard_input()
            && !ui.memory(|m| m.any_popup_open())
            && ui.input(|i| i.focused)
        {
            self.keys(ui, now);
        }
        if self.notice.is_some_and(|(_, end)| now > end) {
            self.notice = None;
        }
        self.advance(ui, now);
        let before = (self.expanded, self.book.current, self.playing);
        let open = ui
            .allocate_ui_with_layout(
                vec2(area.width(), row),
                Layout::left_to_right(Align::Center),
                |ui| self.instruments(ui, expanded),
            )
            .inner;
        let available = ui.available_height() - row - 20. - 2. * gutter;
        let canvas_width = available * SIZE.x / SIZE.y;
        // In short columns a horizontal strip would use up a third of
        // the drawing area. Fold it into the unused margin instead.
        if !expanded && available >= 122. && area.width() - canvas_width >= 75. {
            let (bounds, _) = ui.allocate_exact_size(vec2(area.width(), available), Sense::hover());
            let page = Rect::from_min_size(bounds.min, vec2(canvas_width, available));
            let rail = Rect::from_min_max(page.right_top() + vec2(gutter, 0.), bounds.max);
            let rows = ((available / 52.).round() as usize).clamp(3, 10);
            let cols = ((rail.width() / 58.).round() as usize).clamp(1, MAX_SHEETS / rows);
            let mut pad = ui.child_ui_with_id_source(page, *ui.layout(), "page");
            let mut grid = ui.child_ui_with_id_source(rail, *ui.layout(), "grid");
            self.canvas(&mut pad, available, now);
            self.strip(&mut grid, available, cols, rows);
        } else {
            let height = (available - strip - gutter)
                .max(68.)
                .min(area.width() * SIZE.y / SIZE.x);
            self.canvas(ui, height, now);
            let slots = ((area.width() / if expanded { 88. } else { 56. }).floor() as usize)
                .clamp(4, if expanded { 18 } else { 10 });
            self.strip(ui, strip, slots, 1);
        }
        ui.allocate_ui_with_layout(
            vec2(area.width(), row),
            Layout::left_to_right(Align::Center),
            |ui| self.transport(ui, now),
        );
        ui.allocate_ui_with_layout(
            vec2(area.width(), 20.),
            Layout::left_to_right(Align::Center),
            |ui| self.footer(ui, now),
        );
        if before != (self.expanded, self.book.current, self.playing) {
            ui.ctx().request_repaint();
        }
        if open {
            self.playing = None;
            self.expanded = false;
            self.engaged = false;
            return Some(self.book.project());
        }
        None
    }

    fn keys(&mut self, ui: &Ui, now: f64) {
        let key = |m, k| ui.input_mut(|i| i.consume_key(m, k));
        if key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || key(Modifiers::COMMAND, Key::Y) {
            self.history(true);
        } else if key(Modifiers::COMMAND, Key::Z) {
            self.history(false);
        }
        let pressed = |k| key(Modifiers::NONE, k);
        if pressed(Key::Space) {
            self.toggle_play(now);
        }
        if pressed(Key::ArrowLeft) {
            self.select(self.book.current.saturating_sub(1));
        }
        if pressed(Key::ArrowRight) {
            self.select(self.book.current + 1);
        }
        if pressed(Key::F6) {
            self.insert(true);
        }
        if pressed(Key::F7) {
            self.insert(false);
        }
        if pressed(Key::Delete) {
            self.remove();
        }
        if pressed(Key::B) {
            self.erasing = false;
        }
        if pressed(Key::E) {
            self.erasing = true;
        }
        if pressed(Key::O) {
            self.onion = !self.onion;
        }
        let value = if self.erasing {
            &mut self.rubber
        } else {
            &mut self.brush
        };
        if pressed(Key::OpenBracket) {
            *value = value.saturating_sub(1).max(1);
        }
        if pressed(Key::CloseBracket) {
            *value = (*value + 1).min(64);
        }
        if pressed(Key::Escape) {
            if self.confirm_reset {
                self.confirm_reset = false;
            } else {
                self.expanded = false;
                self.engaged = false;
            }
        }
    }

    fn instruments(&mut self, ui: &mut Ui, expanded: bool) -> bool {
        let width = ui.available_width();
        let full = width >= 460.;
        let icon = if width < 360. {
            22.
        } else if expanded && width > 680. {
            32.
        } else {
            26.
        };
        let accent = chrome(ui.ctx()).accent;
        if expanded && width > 740. {
            if sized_icon_button(ui, Icon::Back, "Back to home  ·  Esc", icon).clicked() {
                self.expanded = false;
            }
            ui.strong("Flipbook");
            ui.add_space(18.);
        }
        for (eraser, tool, name) in [
            (false, ToolIcon::Pencil, "Pencil  ·  B"),
            (
                true,
                ToolIcon::Eraser,
                "Eraser  ·  E  ·  or hold the right mouse button",
            ),
        ] {
            let (rect, r) = ui.allocate_exact_size(Vec2::splat(icon), Sense::click());
            if r.clicked() {
                self.erasing = eraser;
            }
            let selected = self.erasing == eraser;
            crate::ui::paint_control(ui, &r, rect.shrink(0.5), 5., selected);
            let fg = if selected {
                ui.visuals().selection.stroke.color
            } else {
                ui.visuals().text_color()
            };
            draw_tool_icon(
                ui.painter(),
                rect.shrink(icon * 0.16),
                tool,
                fg,
                if selected { fg } else { accent },
            );
            r.on_hover_text(name);
        }
        let size = if self.erasing {
            &mut self.rubber
        } else {
            &mut self.brush
        };
        ui.add(
            egui::DragValue::new(size)
                .speed(0.32)
                .suffix(" px")
                .clamp_range(1..=64),
        )
        .on_hover_text("Drag to resize, or use [ and ]");
        if full {
            ui.add_space(4.);
        }
        // Keep the tool buttons reachable even in a narrow Home tab.
        let end = if full { 120. } else { 48. };
        let step = if expanded { 26. } else { 22. };
        let slots = ((ui.available_width() - end - 3. * (icon + 3.) - 43.) / step)
            .floor()
            .clamp(0., 6.) as usize;
        for (i, pen) in self.book.swatches().into_iter().enumerate().take(slots) {
            let (r, response) = ui.allocate_exact_size(vec2(step - 3., icon), Sense::click());
            if response.clicked() {
                self.erasing = false;
                self.custom = None;
                self.pen = i;
            }
            let selected = self.custom.is_none() && i == self.pen && !self.erasing;
            let radius = if response.hovered() { 8.5 } else { 7.35 };
            ui.painter().circle(
                r.center(),
                radius,
                pen,
                Stroke::new(0.75_f32, Color32::from_white_alpha(74)),
            );
            if selected {
                ui.painter().circle_stroke(
                    r.center(),
                    9.7,
                    Stroke::new(1.35_f32, ui.visuals().strong_text_color()),
                );
            }
            response.on_hover_cursor(egui::CursorIcon::PointingHand);
        }
        let mut color = crate::color_picker::to_rgba(self.color());
        let (box_rect, picker) = ui.allocate_exact_size(vec2(icon - 3., icon), Sense::click());
        let (changed, _) = crate::color_picker::paint_popup(
            ui,
            picker.id.with("custom_ink"),
            picker.clicked(),
            box_rect,
            egui::color_picker::Alpha::Opaque,
            crate::color_picker::PaintTarget {
                color: &mut color,
                gradient: None,
                none: None,
            },
        );
        let color = crate::color_picker::to_color32(color);
        if changed {
            self.erasing = false;
            self.custom = Some(color);
        }
        let center = box_rect.center();
        for i in 0..32 {
            let t = i as f32 / 32.;
            let rgb: Color32 = egui::ecolor::Hsva::new(t, 0.78, 1., 1.).into();
            let pt = |j: f32| center + Vec2::angled(std::f32::consts::TAU * j) * 8.;
            ui.painter()
                .line_segment([pt(t), pt(t + 1.18 / 32.)], Stroke::new(2.8_f32, rgb));
        }
        if slots == 0 || self.custom.is_some() {
            ui.painter().circle_filled(center, 5., color);
        } else {
            crate::ui::paint_icon(
                ui.painter(),
                Rect::from_center_size(center, Vec2::splat(10.)),
                Icon::Add,
                ui.visuals().text_color(),
            );
        }
        picker.on_hover_text("Custom ink colour");
        if full {
            ui.add_space(4.);
        }
        for (redo, enabled, kind, tip) in [
            (false, !self.undo.is_empty(), Icon::Undo, "Undo  ·  Ctrl+Z"),
            (
                true,
                !self.redo.is_empty(),
                Icon::Redo,
                "Redo  ·  Ctrl+Shift+Z",
            ),
        ] {
            if control(ui, enabled, kind, tip, icon) {
                self.history(redo);
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if !expanded || width <= 740. {
                let (kind, tip) = if expanded {
                    (Icon::Close, "Back to home  ·  Esc")
                } else {
                    (Icon::Fit, "Expand flipbook")
                };
                if sized_icon_button(ui, kind, tip, icon).clicked() {
                    self.expanded = !expanded;
                }
            }
            let button = egui::Button::new(if full { "Open in editor" } else { "Edit" })
                .rounding(6.)
                .min_size(vec2(if full { 106. } else { 40. }, icon));
            ui.add_enabled(self.book.has_ink(), button)
                .on_hover_text("Copy this loop to a new project with editable strokes and timing")
                .clicked()
        })
        .inner
    }

    fn transport(&mut self, ui: &mut Ui, now: f64) {
        let w = ui.available_width();
        let icon = if w < 360. {
            23.
        } else if w > 680. {
            30.
        } else {
            26.
        };
        let playing = self.playing.is_some();
        let count = self.book.sheets.len();
        if control(
            ui,
            count > 1,
            if playing { Icon::Pause } else { Icon::Play },
            "Loop from here  ·  Space",
            icon,
        ) {
            self.toggle_play(now);
        }
        if control(
            ui,
            self.book.current > 0,
            Icon::Previous,
            "Previous frame  ·  Left",
            icon,
        ) {
            self.select(self.book.current - 1);
        }
        if control(
            ui,
            self.book.current + 1 < MAX_SHEETS,
            Icon::Next,
            "Next frame  ·  Right",
            icon,
        ) {
            self.select(self.book.current + 1);
        }
        if w >= 412. {
            ui.add_space(4.);
            ui.label(
                egui::RichText::new(format!(
                    "{:02} / {:02}",
                    self.book.current + 1,
                    count.max(self.book.current + 1)
                ))
                .monospace()
                .size(12.),
            );
            ui.add_space(4.);
        }
        let mut fps = self.book.fps;
        let speed = ui
            .add(
                egui::DragValue::new(&mut fps)
                    .clamp_range(1..=60)
                    .speed(0.17)
                    .suffix(" fps"),
            )
            .on_hover_text("Drag or type the playback speed");
        self.timing(&speed, now, |b| b.fps = fps);
        if w >= 510. {
            ui.add_space(5.);
            ui.weak(format!(
                "{:.2} s",
                self.book.duration() as f32 / self.book.fps as f32
            ));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let menu = sized_icon_button(ui, Icon::Menu, "Timing, move and clear frames", icon);
            let id = menu.id.with("frame_menu");
            if menu.clicked() {
                self.playing = None;
                ui.memory_mut(|m| m.toggle_popup(id));
            }
            egui::popup::popup_above_or_below_widget(
                ui,
                id,
                &menu,
                egui::AboveOrBelow::Above,
                |ui| self.frame_menu(ui),
            );
            let can_insert = count.max(self.book.current + 1) < MAX_SHEETS;
            if control(
                ui,
                can_insert,
                Icon::Add,
                "Insert a blank frame  ·  F7",
                icon,
            ) {
                self.insert(false);
            }
            if control(
                ui,
                can_insert && self.book.current < count,
                Icon::Layer,
                "Duplicate frame  ·  F6",
                icon,
            ) {
                self.insert(true);
            }
            if w >= 372.
                && control(
                    ui,
                    self.book.current < count,
                    Icon::Delete,
                    "Delete frame  ·  Delete",
                    icon,
                )
            {
                self.remove();
            }
            if w >= 460. {
                ui.add_space(5.);
            }
            if sized_icon_toggle(
                ui,
                Icon::Onion,
                "Onion skin  ·  O\nBlue behind, coral ahead",
                self.onion,
                icon,
            )
            .clicked()
            {
                self.onion = !self.onion;
            }
        });
    }

    fn footer(&mut self, ui: &mut Ui, now: f64) {
        if self.confirm_reset {
            ui.label("Clear all frames?");
            if ui.button("Clear all").clicked() {
                self.edit(|b| {
                    *b = Book {
                        dark: b.dark,
                        ..Default::default()
                    }
                });
            }
            if ui.button("Cancel").clicked() {
                self.confirm_reset = false;
            }
            return;
        }
        if let Some((msg, _)) = self.notice {
            ui.weak(msg);
            return;
        }
        let empty = self.book.sheets.is_empty();
        if empty
            && ui
                .small_button("Try a loop")
                .on_hover_text("Load a bouncing ball you can redraw frame by frame")
                .clicked()
        {
            self.edit(|b| *b = super::example::bounce(b.dark));
            self.toggle_play(now);
        }
        self.export.button(ui, &self.book);
        let right = ui.available_rect_before_wrap();
        let font = FontId::proportional(12.);
        let color = ui.visuals().weak_text_color();
        let status = self.draft.status(ui);
        let label = ui.painter().text(
            right.right_center(),
            Align2::RIGHT_CENTER,
            status,
            font.clone(),
            color,
        );
        let tip = if empty {
            "F7  new frame"
        } else if self.expanded {
            "Space  play    ·    F6  duplicate    ·    F7  blank    ·    Shift-drag  reorder    ·    Esc  back"
        } else {
            "Space  play    ·    F6  duplicate    ·    F7  blank"
        };
        let hint = ui.painter().layout_no_wrap(tip.to_string(), font, color);
        if hint.size().x + 22. < label.left() - right.left() {
            ui.painter().galley(
                right.left_center() + vec2(8., -hint.size().y * 0.5),
                hint,
                color,
            );
        }
    }
}

fn control(ui: &mut Ui, enabled: bool, icon: Icon, tip: &str, size: f32) -> bool {
    ui.add_enabled_ui(enabled, |ui| sized_icon_button(ui, icon, tip, size))
        .inner
        .clicked()
}
