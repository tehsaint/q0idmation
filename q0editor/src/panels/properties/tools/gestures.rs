//! Visual reminders for tools whose controls are mostly on the stage.
use super::super::controls as c;
use egui::{vec2, Align2, Rect, RichText, Sense, Shape, Stroke, TextStyle, Ui};

#[derive(Clone, Copy)]
pub(super) enum Gesture {
    Move,
    Copy,
    Pivot,
    Chain,
    Marquee,
    Bend,
    Handles,
    Lasso,
    Pan,
}

/// Short, illustrated gestures. The same gesture is drawn at rest and
/// on hover, so the examples remain readable with motion disabled.
pub(super) fn guide(ui: &mut Ui, examples: &[(Gesture, &str, &str)]) {
    ui.add_space(3.);
    for &(gesture, input, action) in examples {
        ui.horizontal(|ui| {
            let h = ui.text_style_height(&TextStyle::Body)
                + ui.text_style_height(&TextStyle::Small)
                + 10.;
            let (r, _) = ui.allocate_exact_size(vec2(56., h), Sense::hover());
            let width = ui.available_width();
            let (text, _) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
            let hit = ui.interact(r.union(text), ui.auto_id_with(input), Sense::hover());
            if !ui.is_rect_visible(hit.rect) {
                return;
            }
            let hot = c::hover(ui, &hit);
            let ink = ui.visuals().text_color();
            let label = crate::ui::blend(c::muted(ui), ink, hot);
            let mid = text.center().y;
            let input_font = TextStyle::Small.resolve(ui.style());
            let job = ui
                .painter()
                .layout_no_wrap(input.to_owned(), input_font.clone(), label);
            let pad = (job.size().y + 2.) * 0.5;
            ui.painter().text(
                egui::pos2(text.left(), mid - pad),
                Align2::LEFT_CENTER,
                input,
                input_font,
                label,
            );
            let area = Rect::from_min_max(egui::pos2(text.left(), mid), text.max - vec2(0., 1.));
            crate::ui::clipped_label(
                ui.painter(),
                area,
                action,
                TextStyle::Body.resolve(ui.style()),
                ink,
            );
            if job.size().x > width
                || ui
                    .painter()
                    .layout_no_wrap(action.to_owned(), TextStyle::Body.resolve(ui.style()), ink)
                    .size()
                    .x
                    > width
            {
                hit.on_hover_text(format!("{input}\n{action}"));
            }
            gesture.paint(ui, r, hot);
        });
    }
}

impl Gesture {
    fn paint(self, ui: &Ui, rect: Rect, hot: f32) {
        let p = ui.painter_at(rect);
        let accent = c::accent(ui);
        let ink = crate::ui::blend(c::muted(ui), ui.visuals().strong_text_color(), hot);
        let normal = Stroke::new(1.25_f32, ink);
        let key = Stroke::new(1.65_f32, accent);
        let soft = accent.gamma_multiply(0.20);
        let at = |x, y| rect.center() + vec2(x, y);
        let point = |v, active| {
            let fill = if active { accent } else { ink };
            p.rect_filled(Rect::from_center_size(v, vec2(4., 4.)), 0.8, fill);
        };
        p.rect_filled(rect, c::radius(ui), c::surface(ui, 0.05 + 0.027 * hot));
        match self {
            Self::Move | Self::Copy => {
                let a = at(-11., 4.);
                let b = at(6. + hot * 6., -3. - hot * 2.);
                p.rect(
                    Rect::from_center_size(a, vec2(14., 14.)),
                    2.,
                    c::surface(ui, 0.09),
                    if matches!(self, Self::Copy) {
                        normal
                    } else {
                        Stroke::new(1_f32, c::surface(ui, 0.27))
                    },
                );
                p.rect(Rect::from_center_size(b, vec2(14., 14.)), 2., soft, key);
                p.arrow(a, b - a - vec2(3., -1.), normal);
            }
            Self::Pivot => {
                p.rect_stroke(
                    Rect::from_center_size(rect.center(), vec2(31., 20.)),
                    1.,
                    normal,
                );
                for corner in [at(-15.5, -10.), at(15.5, 10.)] {
                    point(corner, false);
                }
                let pivot = at(3. + 7. * hot, 1. - hot * 6.);
                p.circle_stroke(pivot, 4., key);
                for v in [vec2(7., 0.), vec2(0., 7.)] {
                    p.line_segment([pivot - v, pivot + v], key);
                }
            }
            Self::Chain | Self::Marquee => {
                let pts = vec![at(-20., 7.), at(-8., -7.), at(7., 5.), at(19., -8.)];
                let marquee = matches!(self, Self::Marquee);
                if marquee {
                    p.rect(
                        Rect::from_min_max(at(-14., -12.), at(10. + hot * 6., 10.)),
                        2.,
                        soft,
                        key,
                    );
                }
                p.add(Shape::line(pts.clone(), if marquee { normal } else { key }));
                for (i, pt) in pts.into_iter().enumerate() {
                    point(pt, !marquee || i == 1 || i == 2);
                }
            }
            Self::Bend | Self::Handles => {
                let left = at(-18., 8.);
                let right = at(18., 8.);
                let depth = 8. + hot * 6.;
                let a = at(-13., -depth);
                let b = at(12., -depth);
                if matches!(self, Self::Handles) {
                    for [start, end] in [[left, a], [right, b]] {
                        p.line_segment([start, end], normal);
                        p.circle_filled(end, 2.4, ink);
                    }
                } else {
                    p.arrow(at(0., 9.), vec2(0., -10. - hot * 5.), normal);
                }
                p.add(egui::epaint::CubicBezierShape::from_points_stroke(
                    [left, a, b, right],
                    false,
                    egui::Color32::TRANSPARENT,
                    key,
                ));
                point(left, false);
                point(right, false);
            }
            Self::Pan => {
                let delta = hot * 7.;
                for x in -4..=4 {
                    for y in -2..=2 {
                        p.circle_filled(
                            at(x as f32 * 8. + delta, y as f32 * 8.),
                            0.85,
                            c::surface(ui, 0.22),
                        );
                    }
                }
                p.rect(
                    Rect::from_center_size(at(delta - 5., 0.), vec2(27., 19.)),
                    2.,
                    soft,
                    key,
                );
                p.arrow(at(-12. + delta, 1.), vec2(21., 0.), normal);
            }
            Self::Lasso => {
                p.circle_filled(at(-5., 0.), 6., ink);
                point(at(8., -5.), false);
                let curve = (0..=32)
                    .map(|i| {
                        let a = std::f32::consts::TAU * (i as f32 / 32. - 0.06);
                        at(
                            -1. + a.cos() * (15. + hot * 4.),
                            a.sin() * 11. - a.cos() * 3.,
                        )
                    })
                    .collect();
                p.add(Shape::line(curve, key));
                p.line_segment([at(14. + hot * 4., -3.), at(18., 10.)], key);
            }
        }
    }
}

pub(super) fn hint(ui: &mut Ui, key: &str, description: &str) {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 6.;
        egui::Frame::none()
            .fill(c::surface(ui, 0.07))
            .rounding(3.)
            .inner_margin(egui::Margin::symmetric(5., 2.))
            .show(ui, |ui| {
                ui.label(
                    RichText::new(key)
                        .small()
                        .color(ui.visuals().strong_text_color()),
                );
            });
        ui.add(egui::Label::new(RichText::new(description).color(c::muted(ui))).wrap(true));
    });
}
