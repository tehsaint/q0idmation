//! Small line drawings for the inspector, in the same two inks as the tool dock.
use crate::brush::BrushNib;
use crate::panels::toolbar::{draw_tool_icon, ToolIcon};
use crate::state::Tool;
use crate::ui::{paint_icon, Icon};
use egui::{vec2, Color32, Painter, Rect, Shape, Stroke};
use q0s_format::geom::{CapShape, JoinShape};

#[derive(Clone, Copy)]
pub(crate) enum Mark {
    Icon(Icon),
    Tool(Tool),
    Raster(crate::raster::RasterTool),
    Nib(BrushNib),
    Cap(CapShape),
    Join(JoinShape),
    Turn(bool),
    Script,
    Key,
    Stack,
    Symbol,
    Canvas,
    Transform,
    Sound,
    Star,
    Dynamics,
    Smoothing,
    Weight,
    Tint,
    Glow,
    Blur,
    Shadow,
    Outline,
    Swap,
    Info,
}

impl Mark {
    pub(crate) fn paint(self, painter: &Painter, rect: Rect, ink: Color32, accent: Color32) {
        let size = rect.width().min(rect.height());
        let u = size / 20.0;
        let c = rect.center();
        let p = |x: f32, y: f32| c + vec2((x - 10.0) * u, (y - 10.0) * u);
        let box_at = |x, y, w: f32, h: f32| Rect::from_min_size(p(x, y), vec2(w * u, h * u));
        let pen = Stroke::new((1.7 * u).max(1.12), ink);
        let bright = Stroke::new(pen.width, accent);
        let soft = accent.gamma_multiply(0.2);
        let line = |a, b, s| {
            painter.line_segment([a, b], s);
        };
        let path = |pts: &[(f32, f32)], s| {
            painter.add(Shape::line(pts.iter().map(|&(x, y)| p(x, y)).collect(), s));
        };
        match self {
            Self::Icon(icon) => paint_icon(painter, rect, icon, ink),
            Self::Raster(tool) => crate::raster::ui::paint_icon(painter, rect, tool, ink, accent),
            Self::Tool(tool) => {
                draw_tool_icon(painter, rect, ToolIcon::for_tool(tool), ink, accent)
            }
            Self::Nib(nib) => {
                let angle = match nib {
                    BrushNib::Vertical => std::f32::consts::FRAC_PI_2,
                    BrushNib::Slash => -std::f32::consts::FRAC_PI_4,
                    BrushNib::Backslash => std::f32::consts::FRAC_PI_4,
                    _ => 0.0,
                };
                match nib {
                    BrushNib::Circle => {
                        painter.circle_filled(c, 6.5 * u, ink);
                    }
                    BrushNib::Square => {
                        painter.rect_filled(box_at(4., 4., 12., 12.), 0.7 * u, ink);
                    }
                    _ => {
                        let v = egui::Vec2::angled(angle) * 6.4 * u;
                        line(c - v, c + v, Stroke::new(4.8 * u, ink));
                    }
                }
            }
            Self::Cap(cap) => {
                let right = if cap == CapShape::Square { 17. } else { 13. };
                painter.rect_filled(box_at(1., 5.5, right - 1., 9.), 0., ink);
                if cap == CapShape::Round {
                    painter.circle_filled(p(13., 10.), 4.5 * u, ink);
                }
                line(p(13., 1.), p(13., 4.), bright);
                line(p(13., 16.), p(13., 19.), bright);
                painter.circle_filled(p(13., 10.), 1.5 * u, accent);
            }
            Self::Join(join) => {
                // Two legs with a common inner corner and distinct outer profiles.
                for side in [-1., 1.] {
                    let mut pts = vec![
                        p(10., 11.),
                        p(10. + 4.6 * side, 18.8),
                        p(10. + 10. * side, 15.7),
                        p(10. + 4. * side, 5.),
                    ];
                    match join {
                        JoinShape::Miter => pts.push(p(10., -1.)),
                        JoinShape::Round => {
                            for i in 1..=5 {
                                let a = i as f32 * std::f32::consts::FRAC_PI_2 / 5.;
                                pts.push(p(10. + 4. * side * a.cos(), 5. - 4. * a.sin()));
                            }
                        }
                        JoinShape::Bevel => pts.push(p(10., 5.)),
                    }
                    painter.add(Shape::convex_polygon(pts, ink, Stroke::NONE));
                }
            }
            Self::Turn(clockwise) => {
                let sign = if clockwise { 1. } else { -1. };
                let arc = (0..=20)
                    .map(|i| {
                        let a = std::f32::consts::PI * (0.23 + i as f32 * 1.56 / 20.);
                        p(10. + 7.5 * a.cos() * sign, 10. + 7.5 * a.sin())
                    })
                    .collect();
                painter.add(Shape::line(arc, pen));
                let tip = p(10. + 6. * sign, 5.4);
                line(tip - vec2(4.7 * u * sign, 0.), tip, bright);
                line(tip - vec2(0., 4.6 * u), tip, bright);
            }
            Self::Script => {
                path(&[(6., 5.), (1., 10.), (6., 15.)], pen);
                line(p(12., 2.), p(8., 18.), bright);
                path(&[(14., 5.), (19., 10.), (14., 15.)], pen);
            }
            Self::Key => {
                painter.add(Shape::convex_polygon(
                    vec![p(10., 2.), p(17., 10.), p(10., 18.), p(3., 10.)],
                    soft,
                    pen,
                ));
                painter.circle_filled(c, 2. * u, accent);
            }
            Self::Symbol => {
                painter.add(Shape::convex_polygon(
                    vec![p(10., 1.), p(19., 10.), p(10., 19.), p(1., 10.)],
                    soft,
                    pen,
                ));
                painter.rect_filled(box_at(7., 7., 6., 6.), u, accent);
            }
            Self::Stack => {
                painter.add(Shape::convex_polygon(
                    vec![p(10., 1.5), p(19., 6.), p(10., 10.5), p(1., 6.)],
                    soft,
                    pen,
                ));
                for y in [10., 14.] {
                    path(
                        &[(1., y), (10., y + 4.5), (19., y)],
                        if y == 14. { bright } else { pen },
                    );
                }
            }
            Self::Canvas => {
                painter.rect(box_at(2., 3.5, 16., 12.), 2. * u, soft, pen);
                line(p(7., 18.), p(13., 18.), bright);
                path(&[(5., 9.), (5., 6.5), (8., 6.5)], bright);
                path(&[(12., 12.5), (15., 12.5), (15., 10.)], bright);
            }
            Self::Transform => {
                painter.rect_stroke(box_at(4., 4., 12., 12.), u, pen);
                for (x, y) in [(2., 2.), (14., 2.), (2., 14.), (14., 14.)] {
                    painter.rect_filled(box_at(x, y, 4., 4.), u, accent);
                }
                painter.circle_filled(c, 1.65 * u, ink);
            }
            Self::Sound => {
                for (i, h) in [2., 5., 8., 4., 6., 2.].into_iter().enumerate() {
                    let x = 2.5 + 3. * i as f32;
                    line(
                        p(x, 10. - h),
                        p(x, 10. + h),
                        if i == 2 || i == 3 { bright } else { pen },
                    );
                }
            }
            Self::Star => {
                let mut pts = Vec::with_capacity(10);
                for i in 0..10 {
                    let r = if i % 2 == 0 { 8.7 } else { 4. };
                    pts.push(
                        c + egui::Vec2::angled((i as f32 * 0.2 - 0.5) * std::f32::consts::PI)
                            * r
                            * u,
                    );
                }
                painter.add(Shape::closed_line(pts, pen));
            }
            Self::Dynamics => {
                path(
                    &[
                        (1., 11.),
                        (5., 11.),
                        (8., 3.),
                        (12., 17.),
                        (15., 9.),
                        (19., 9.),
                    ],
                    pen,
                );
                painter.circle_filled(p(8., 3.), 2. * u, accent);
            }
            Self::Smoothing => {
                painter.add(egui::epaint::CubicBezierShape::from_points_stroke(
                    [p(1.5, 15.), p(8., -10.), p(12., 30.), p(18.5, 5.)],
                    false,
                    Color32::TRANSPARENT,
                    pen,
                ));
                painter.circle_filled(p(18.5, 5.), 1.7 * u, accent);
            }
            Self::Weight => {
                for (i, w) in [1.2, 2.6, 4.].into_iter().enumerate() {
                    let y = 3. + 6. * i as f32;
                    line(
                        p(3., y),
                        p(17., y),
                        Stroke::new(w * u, if i == 2 { accent } else { ink }),
                    );
                }
            }
            Self::Tint => {
                painter.circle(p(7., 8.), 5.3 * u, soft, pen);
                painter.circle(p(13., 12.), 5.3 * u, soft, bright);
            }
            Self::Glow => {
                painter.circle(c, 4.1 * u, soft, bright);
                for i in 0..8 {
                    let d = egui::Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_4) * u;
                    line(c + d * 7., c + d * 9., pen);
                }
            }
            Self::Blur => {
                for x in 0..4 {
                    for y in 0..3 {
                        painter.circle_filled(
                            p(3. + 4.8 * x as f32, 5. + 5. * y as f32),
                            (2.2 - 0.46 * x as f32) * u,
                            if x < 2 { ink } else { accent },
                        );
                    }
                }
            }
            Self::Shadow => {
                painter.rect_filled(box_at(7., 7., 11., 11.), 2.5 * u, soft);
                path(
                    &[(16., 7.), (18., 7.), (18., 18.), (7., 18.), (7., 16.)],
                    bright,
                );
                painter.rect_stroke(box_at(2., 2., 11., 11.), 2.5 * u, pen);
            }
            Self::Outline => {
                painter.rect_stroke(box_at(2., 2., 16., 16.), 4. * u, pen);
                painter.rect_stroke(box_at(6., 6., 8., 8.), 1.5 * u, bright);
            }
            Self::Swap => {
                path(&[(2., 6.5), (17., 6.5), (13., 2.5)], pen);
                path(&[(18., 13.5), (3., 13.5), (7., 17.5)], bright);
            }
            Self::Info => {
                painter.circle_stroke(c, 8. * u, pen);
                line(p(10., 9.), p(10., 14.), pen);
                painter.circle_filled(p(10., 6.), 1.2 * u, ink);
            }
        }
    }
}
