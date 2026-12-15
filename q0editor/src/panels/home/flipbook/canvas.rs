use super::*;
use egui::{Align2, FontId, Painter, PointerButton, Shape, Stroke};

pub(super) struct Gesture {
    before: Book,
    button: PointerButton,
    erase: bool,
    changed: bool,
    last: Option<Pos2>,
}

impl Flipbook {
    fn sample(&mut self, pos: Pos2, now: f64) {
        let Some(drag) = self.gesture.as_mut() else {
            return;
        };
        let last = drag.last;
        if last.is_some_and(|p| p.distance_sq(pos) < 0.36) {
            return;
        }
        if drag.erase {
            let Some(sheet) = self.book.sheets.get_mut(self.book.current) else {
                return;
            };
            match erase::erase(sheet, last.unwrap_or(pos), pos, self.rubber as f32) {
                Ok(changed) => drag.changed |= changed,
                Err(()) => self.notice = Some(("Stroke limit · try a larger eraser", now + 2.5)),
            }
        } else {
            let pen = self
                .custom
                .unwrap_or_else(|| self.book.swatches()[self.pen]);
            let lines = Arc::make_mut(&mut self.book.active().lines);
            if last.is_none() || lines.last().is_some_and(|l| l.points.len() == MAX_POINTS) {
                if lines.len() >= MAX_LINES {
                    self.notice = Some(("Stroke limit · add another frame", now + 2.5));
                    return;
                }
                let mut points = Vec::new();
                points.extend(last);
                points.push(pos);
                lines.push(Arc::new(Line {
                    pen,
                    width: self.brush as f32,
                    points,
                }));
            } else if let Some(line) = lines.last_mut() {
                let pts = &mut Arc::make_mut(line).points;
                // Tame jitter between closely spaced samples, keeping the
                // endpoints and sharp changes of direction under the cursor.
                let n = pts.len();
                if n > 1 {
                    let a = pts[n - 2];
                    let b = pts[n - 1];
                    if a.distance_sq(pos) < 324. && (b - a).dot(pos - b) > 0. {
                        pts[n - 1] = b.lerp(a.lerp(pos, 0.5), 0.36);
                    }
                }
                pts.push(pos);
            }
            drag.changed = true;
        }
        drag.last = Some(pos);
    }

    pub(super) fn finish_gesture(&mut self) {
        if let Some(drag) = self.gesture.take() {
            if drag.changed {
                self.commit(drag.before);
            }
        }
    }

    fn pointer(&mut self, ui: &Ui, paper: Rect, response: &egui::Response, now: f64) {
        let scale = paper.width() / SIZE.x;
        let captured = response.is_pointer_button_down_on()
            || response.clicked()
            || response.secondary_clicked()
            || response.drag_stopped();
        if !captured && self.gesture.is_none() {
            return;
        }
        // Multiple pointer samples can arrive between two egui paints.
        // Ignore all motion before the actual press, even in a single batch.
        ui.input(|input| {
            for event in &input.events {
                let pos = match *event {
                    egui::Event::PointerButton {
                        pos,
                        button,
                        pressed: true,
                        ..
                    } if captured
                        && self.gesture.is_none()
                        && paper.contains(pos)
                        && matches!(button, PointerButton::Primary | PointerButton::Secondary) =>
                    {
                        self.playing = None;
                        self.confirm_reset = false;
                        self.gesture = Some(Gesture {
                            before: self.book.clone(),
                            button,
                            erase: self.erasing || button == PointerButton::Secondary,
                            changed: false,
                            last: None,
                        });
                        pos
                    }
                    egui::Event::PointerMoved(pos) if self.gesture.is_some() => pos,
                    egui::Event::PointerButton {
                        pos,
                        button,
                        pressed: false,
                        ..
                    } if self.gesture.as_ref().is_some_and(|g| g.button == button) => pos,
                    _ => continue,
                };
                if paper.contains(pos) {
                    let local = ((pos - paper.min) / scale).to_pos2();
                    self.sample(Rect::from_min_size(Pos2::ZERO, SIZE).clamp(local), now);
                } else if let Some(drag) = self.gesture.as_mut() {
                    // Re-entering the page starts a new path, never a
                    // connector along its edge.
                    drag.last = None;
                }
                if matches!(event, egui::Event::PointerButton { pressed: false, .. }) {
                    self.finish_gesture();
                }
            }
            if self
                .gesture
                .as_ref()
                .is_some_and(|g| !input.pointer.button_down(g.button))
                || !input.focused
            {
                self.finish_gesture();
            }
        });
    }

    pub(super) fn canvas(&mut self, ui: &mut Ui, height: f32, now: f64) {
        let (bounds, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        let scale = (bounds.width() / SIZE.x).min(bounds.height() / SIZE.y);
        let paper = Rect::from_center_size(bounds.center(), SIZE * scale);
        let response = ui.interact(paper, ui.id().with("sketchpad"), Sense::click_and_drag());
        self.pointer(ui, paper, &response, now);
        if !ui.is_rect_visible(bounds) {
            return;
        }
        let bg = self.book.paper();
        let ink = self.book.swatches()[0];
        ui.painter()
            .rect_filled(bounds, 7., Color32::from_black_alpha(40));
        let p = ui.painter_at(paper);
        p.rect_filled(paper, 4., bg);
        if self.book.sheets.is_empty() && self.gesture.is_none() {
            guide(&p, paper, bg, ink);
        }
        let i = self.book.current;
        if self.onion && self.playing.is_none() {
            for (index, tint) in [
                (i.wrapping_sub(1), Color32::from_rgb(35, 167, 230)),
                (i + 1, Color32::from_rgb(247, 94, 82)),
            ] {
                if let Some(sheet) = self.book.sheets.get(index) {
                    paint(
                        &p,
                        paper,
                        sheet,
                        Some(blend(bg, tint, if self.book.dark { 0.40 } else { 0.32 })),
                        false,
                    );
                }
            }
        }
        if let Some(sheet) = self.book.sheets.get(i) {
            paint(&p, paper, sheet, None, false);
        }
        if response.hovered() || self.gesture.is_some() {
            if let Some(pos) = response
                .hover_pos()
                .or_else(|| response.interact_pointer_pos())
            {
                let eraser = self.gesture.as_ref().map_or(self.erasing, |g| g.erase);
                let r = (if eraser { self.rubber } else { self.brush }) as f32 * scale * 0.5;
                if eraser || r >= 3. {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::None);
                    p.circle_stroke(
                        pos,
                        r.max(2.),
                        Stroke::new(2.7_f32, Color32::from_black_alpha(170)),
                    );
                    p.circle_stroke(pos, r.max(2.), Stroke::new(1.2_f32, Color32::WHITE));
                    if !eraser {
                        p.circle_filled(pos, 1.45, self.color());
                    }
                } else {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
                }
            }
        }
    }
}

pub(super) fn paint(
    p: &Painter,
    area: Rect,
    sheet: &Sheet,
    tint: Option<Color32>,
    miniature: bool,
) {
    let scale = (area.width() / SIZE.x).min(area.height() / SIZE.y);
    let origin = area.center() - SIZE * (scale * 0.5);
    for line in sheet.lines.iter() {
        let width = (line.width * scale).max(if miniature { 1.1 } else { 0.82 });
        let pen = tint.unwrap_or(line.pen);
        let mut points = Vec::with_capacity(if miniature {
            line.points.len().min(96)
        } else {
            line.points.len()
        });
        for (i, point) in line.points.iter().enumerate() {
            let pt = origin + point.to_vec2() * scale;
            if miniature
                && i + 1 < line.points.len()
                && points
                    .last()
                    .is_some_and(|p: &Pos2| p.distance_sq(pt) < 0.8)
            {
                continue;
            }
            points.push(pt);
        }
        p.circle_filled(points[0], width * 0.5, pen);
        if points.len() > 1 {
            if !miniature {
                p.circle_filled(*points.last().unwrap(), width * 0.5, pen);
            }
            p.add(Shape::line(points, Stroke::new(width, pen)));
        }
    }
}

fn guide(p: &Painter, paper: Rect, bg: Color32, ink: Color32) {
    let center = paper.center();
    let k = (paper.height() / 245.).clamp(0.65, 1.4);
    let cols = (paper.width() / 18.).round() as i32;
    let rows = (paper.height() / 18.).round() as i32;
    for x in 1..cols {
        for y in 1..rows {
            let pt = paper.min
                + vec2(
                    x as f32 * paper.width() / cols as f32,
                    y as f32 * paper.height() / rows as f32,
                );
            if (pt.x - center.x).abs() > 82. * k || (pt.y - center.y).abs() > 49. * k {
                p.circle_filled(pt, 0.92, blend(bg, ink, 0.14));
            }
        }
    }
    let color = blend(bg, ink, 0.70);
    let rect = Rect::from_center_size(center - vec2(0., 14. * k), Vec2::splat(32. * k));
    crate::panels::toolbar::draw_tool_icon(
        p,
        rect,
        crate::panels::toolbar::ToolIcon::Pencil,
        color,
        blend(bg, ink, 0.41),
    );
    p.text(
        center + vec2(0., 19. * k),
        Align2::CENTER_CENTER,
        "Draw here",
        FontId::proportional((18. * k).clamp(14., 22.)),
        color,
    );
}
