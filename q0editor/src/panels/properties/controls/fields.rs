//! Compact number pairs and a continuous, unbounded rotation dial.
use super::{accent, blend, fade, font, height, muted, radius, rail::number_at, surface};
use egui::{pos2, vec2, Align2, DragValue, Rect, Response, Sense, Stroke, Ui, Vec2};

pub(crate) fn number(ui: &mut Ui, widget: DragValue<'_>) -> Response {
    let (_, r) = ui.allocate_space(vec2(ui.available_width().max(32.), height(ui)));
    number_at(ui, r, widget)
}

/// Prefixes share the cell's background but are not part of the editable number.
pub(crate) fn pair(ui: &mut Ui, labels: [&str; 2], fields: [DragValue<'_>; 2]) -> [Response; 2] {
    let gap = 6.;
    let w = ((ui.available_width() - gap) * 0.5).max(30.);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        let mut fields = fields.into_iter();
        std::array::from_fn(|i| {
            let (_, r) = ui.allocate_space(vec2(w, height(ui)));
            let n = if w >= 94. { 25. } else { 18. };
            let bg = surface(ui, 0.065);
            ui.painter().rect_filled(r, radius(ui), bg);
            let color = blend(muted(ui), accent(ui), if i == 0 { 0.30 } else { 0.0 });
            ui.painter().text(
                pos2(r.left() + n * 0.5, r.center().y),
                Align2::CENTER_CENTER,
                labels[i],
                font(ui),
                color,
            );
            number_at(
                ui,
                Rect::from_min_max(r.min + vec2(n, 0.), r.max),
                fields.next().unwrap(),
            )
        })
    })
    .inner
}

/// A drag can pass the seam at +/-180 any number of times. Shift snaps
/// to 15-degree stops. The numeric field supports exact and multi-turn input.
pub(crate) fn angle(ui: &mut Ui, label: &str, degrees: &mut f32, limited: bool) -> Response {
    super::row(ui, label, |ui| {
        let old = *degrees;
        let size = height(ui).max(26.);
        let (rect, mut knob) = ui.allocate_exact_size(Vec2::splat(size), Sense::click_and_drag());
        let center = rect.center();
        if super::pointing(&knob) {
            if let Some(pointer) = knob.interact_pointer_pos() {
                let v = pointer - center;
                if v.length() > 2. {
                    let a = v.angle().to_degrees();
                    let mut next = if limited {
                        a
                    } else {
                        old + (a - old + 180.).rem_euclid(360.) - 180.
                    };
                    if ui.input(|i| i.modifiers.shift) {
                        next = (next / 15.).round() * 15.;
                    }
                    *degrees = next;
                }
            }
        }
        if knob.double_clicked() {
            *degrees = 0.;
        }
        if *degrees != old {
            knob.mark_changed();
        }
        let mut drag = DragValue::new(degrees)
            .speed(0.5)
            .max_decimals(2)
            .suffix("°");
        if limited {
            drag = drag.clamp_range(-180.0..=180.0);
        }
        let number = number(ui, drag);
        let hot = fade(
            ui.ctx(),
            knob.id,
            knob.hovered() || knob.dragged() || number.hovered(),
            0.12,
        );
        if ui.is_rect_visible(rect) {
            let p = ui.painter();
            let r = size / 2. - 3.;
            let accent = accent(ui);
            let ink = ui.visuals().strong_text_color();
            let vector = Vec2::angled(degrees.to_radians());
            p.circle(
                center,
                r,
                surface(ui, 0.08),
                Stroke::new(1.25_f32, blend(surface(ui, 0.38), accent, hot)),
            );
            for n in 0..4 {
                let v = Vec2::angled(n as f32 * std::f32::consts::FRAC_PI_2);
                p.line_segment(
                    [center + v * (r - 2.), center + v * r],
                    Stroke::new(1.0_f32, muted(ui)),
                );
            }
            p.line_segment(
                [center - vector * 1.5, center + vector * r],
                Stroke::new(1.6_f32, ink),
            );
            p.circle_filled(center + vector * (r - 1.), 2.7 + hot * 0.7, accent);
        }
        number.union(
            knob.on_hover_cursor(egui::CursorIcon::Grab)
                .on_hover_text("Drag to rotate. Hold Shift for 15° steps. Double-click to reset."),
        )
    })
}
