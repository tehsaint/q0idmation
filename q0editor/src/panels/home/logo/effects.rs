//! Short, reversible transformations of the home mark, in units of its radius.
use super::{blend, ease, pulse, quad, Mark, Pose, HOLE, SIDES, TAIL};
use egui::{vec2, Color32, Mesh, Painter, Rect, Shape, Vec2};
use std::f32::consts::{PI, TAU};

// Each lit cell travels to one destination and back. The brighter cells
// describe the specular highlight in the upper left of the pixel heart.
const PIXEL_Q: [&str; 14] = [
    "....######....",
    "...########...",
    "..##########..",
    ".############.",
    "#####....#####",
    "####......####",
    "####......####",
    "####......####",
    "####......####",
    "#####...######",
    ".############.",
    "..##########..",
    "...##########.",
    "....######..##",
];
const HEART: [&str; 13] = [
    "..####...####..",
    ".##++##.######.",
    "##++###########",
    "#++############",
    "#+#############",
    "###############",
    ".#############.",
    "..###########..",
    "...#########...",
    "....#######....",
    ".....#####.....",
    "......###......",
    ".......#.......",
];

fn cells(rows: &'static [&str]) -> impl Iterator<Item = (Vec2, u8)> {
    let centre = vec2(rows[0].len() as f32 - 1., rows.len() as f32 - 1.) * 0.5;
    rows.iter().enumerate().flat_map(move |(y, row)| {
        row.bytes().enumerate().filter_map(move |(x, cell)| {
            (cell != b'.').then(|| (vec2(x as f32, y as f32) - centre, cell))
        })
    })
}

impl Mark {
    pub(super) fn heart(&self, p: &Painter, t: f32) {
        let grid = pulse(t, 0., 0.115, 0.885, 1.);
        if grid < 1. {
            let mut face = self.face(p.ctx().pixels_per_point());
            for vertex in &mut face.vertices {
                vertex.color = vertex.color.gamma_multiply(1. - ease((grid - 0.55) / 0.45));
            }
            p.add(Shape::mesh(face));
        }
        let beat = pulse(t, 0.31, 0.38, 0.39, 0.48) + pulse(t, 0.495, 0.565, 0.58, 0.69);
        let pixel = 0.119 + 0.017 * beat;
        let mut mesh = Mesh::default();
        for ((from, _), (to, cell)) in cells(&PIXEL_Q).zip(cells(&HEART)) {
            let a = from / 7.;
            let b = to * pixel;
            let lag = (a.x + a.y) * 0.026;
            let k = pulse(t, 0.135 + lag, 0.295 + lag, 0.705 + lag, 0.865 + lag);
            let travel = 4. * k * (1. - k);
            let pos = a + (b - a) * k + vec2(-a.y, a.x) * (0.19 * travel);
            let side = (1. / 7. + (pixel - 1. / 7.) * k) * (0.94 - 0.32 * travel);
            let shade = (0.88 - 0.064 * to.y - 0.022 * to.x).clamp(0., 1.);
            let bright = if cell == b'+' {
                0.75
            } else {
                0.08 * beat + 0.16 * (-b.y).max(0.)
            };
            let ink = blend(blend(self.top, self.bottom, shade), Color32::WHITE, bright);
            mesh.add_colored_rect(
                Rect::from_center_size(
                    self.center + pos * self.radius,
                    Vec2::splat(side * self.radius),
                ),
                blend(self.color(a), ink, k).gamma_multiply(grid),
            );
        }
        // Little stepped sparkles, timed to alternate beats.
        for (x, y, start) in [
            (-0.84, 0.56, 0.30),
            (0.82, -0.84, 0.34),
            (0.81, 0.54, 0.49),
            (-0.87, -0.81, 0.53),
        ] {
            let k = pulse(t, start, start + 0.055, start + 0.07, start + 0.16);
            if k > 0. {
                let pos = self.center + vec2(x, y - (t - start) * 0.85) * self.radius;
                for size in [vec2(3., 1.), vec2(1., 3.)] {
                    mesh.add_colored_rect(
                        Rect::from_center_size(pos, size * (0.052 * k * self.radius)),
                        blend(self.bottom, Color32::WHITE, k * 0.6),
                    );
                }
            }
        }
        p.add(Shape::mesh(mesh));
    }

    pub(super) fn flip(&self, p: &Painter, t: f32) {
        let flight = ((t - 0.18) / 0.5).clamp(0., 1.);
        let arc = |s: f32| (4. * s * (1. - s)).max(0.);
        let leap = arc(flight);
        let rebound = arc((t - 0.765) / 0.155);
        let squash = 0.26 * pulse(t, 0., 0.12, 0.135, 0.18)
            + 0.30 * pulse(t, 0.68, 0.716, 0.725, 0.765)
            + 0.06 * pulse(t, 0.92, 0.948, 0.95, 1.);
        let scale = 1. - 0.38 * leap;
        let size = vec2(scale * (1. + 0.27 * squash), scale * (1. - squash));
        // Keep the bottom planted through compression. Leave room for the
        // tail to clear the top of the banner at the apex of the flip.
        let floor = self.center + vec2(0., self.radius);
        let lift = 0.78 * leap + 0.135 * rebound;
        let centre = floor - vec2(0., self.radius * (size.y + lift));
        let pose = Pose {
            pitch: -TAU * flight,
            yaw: 0.47 * (PI * flight).sin(),
        };
        let mut body = self.rotated(pose, p.ctx().pixels_per_point() * size.y);
        for v in &mut body.vertices {
            v.pos = centre + (v.pos - self.center) * size;
        }
        let ink = blend(self.background, self.bottom, 0.42);
        let shadow = pulse(t, 0., 0.145, 0.92, 1.);
        let mut mesh = Mesh::default();
        mesh.colored_vertex(floor, ink.gamma_multiply(shadow * (1. - 0.64 * leap)));
        let extent = vec2(0.86 - 0.41 * leap, 0.075) * self.radius;
        for i in 0..=40 {
            mesh.colored_vertex(
                floor + Vec2::angled(i as f32 * TAU / 40.) * extent,
                Color32::TRANSPARENT,
            );
            if i > 0 {
                mesh.add_triangle(0, i, i + 1);
            }
        }
        p.add(Shape::mesh(mesh));
        p.add(Shape::mesh(body));

        let hit = (t - 0.68) / 0.17;
        if (0.0..1.).contains(&hit) {
            for side in [-1., 1.] {
                for i in 0..3 {
                    let angle = 0.12 + 0.45 * i as f32;
                    let src = floor + vec2(0.63 * side, -0.035) * self.radius;
                    let dir = vec2(side * angle.cos(), -angle.sin()) * self.radius;
                    let tip = 0.49 * (1. - (1. - hit).powi(3));
                    let length = 0.28 * arc(hit);
                    p.line_segment(
                        [src + dir * (tip - length), src + dir * tip],
                        (
                            0.031 * self.radius * arc(hit),
                            blend(self.bottom, Color32::WHITE, 0.5 * (1. - hit)),
                        ),
                    );
                }
            }
        }
    }

    // Animate the actual control points of four cubic segments. Pulling the
    // handles in makes a keyframe diamond, extending them rounds out a square.
    pub(super) fn bezier(&self, p: &Painter, t: f32) {
        let edit = pulse(t, 0., 0.14, 0.84, 1.);
        let fold = pulse(t, 0.115, 0.29, 0.34, 0.535);
        let stretch = pulse(t, 0.37, 0.565, 0.63, 0.81);
        let handle = 0.552_285 - 0.45 * fold + 0.39 * stretch;
        let r = self.radius * (1. - 0.075 * stretch);
        let twist = -0.12 * fold + 0.095 * stretch;
        let axes = std::array::from_fn::<_, 4, _>(|i| Vec2::angled(twist + i as f32 * PI * 0.5));
        let mut outer = Vec::with_capacity(SIDES);
        for axis in axes {
            let next = -axis.rot90();
            let curve = egui::epaint::CubicBezierShape::from_points_stroke(
                [axis, axis + next * handle, next + axis * handle, next]
                    .map(|v| self.center + v * r),
                false,
                Color32::TRANSPARENT,
                egui::Stroke::NONE,
            );
            outer.extend((0..SIDES / 4).map(|i| curve.sample(i as f32 / (SIDES / 4) as f32)));
        }
        let inner: Vec<_> = outer
            .iter()
            .map(|&v| self.center + (v - self.center) * HOLE)
            .collect();
        let fill = |v| {
            blend(
                self.color((v - self.center) / self.radius),
                self.background,
                0.78 * edit,
            )
        };
        let mut mesh = Mesh::default();
        for i in 0..SIDES {
            mesh.colored_vertex(outer[i], fill(outer[i]));
            mesh.colored_vertex(inner[i], fill(inner[i]));
            let a = 2 * i as u32;
            let b = 2 * ((i + 1) % SIDES) as u32;
            quad(&mut mesh, a, b, b + 1, a + 1);
        }
        p.add(Shape::mesh(mesh));
        let width = (r * 0.016).clamp(1.2, 2.8);
        let stroke = (width, self.bottom.gamma_multiply(edit));
        p.add(Shape::closed_line(outer, stroke));
        p.add(Shape::closed_line(inner, stroke));
        let tail = TAIL.map(|v| self.center + v * r);
        let mut mesh = Mesh::default();
        for point in tail {
            mesh.colored_vertex(point, fill(point));
        }
        quad(&mut mesh, 0, 1, 2, 3);
        p.add(Shape::mesh(mesh));
        p.add(Shape::closed_line(tail.to_vec(), stroke));

        let hot = blend(self.bottom, Color32::WHITE, 0.58);
        let dot = (r * 0.029).clamp(1.65, 5.) * edit;
        for axis in axes {
            let centre = self.center + axis * r;
            let tangent = axis.rot90() * (r * handle * edit);
            let ends = [centre - tangent, centre + tangent];
            p.line_segment(
                ends,
                (width * 0.66, self.bottom.gamma_multiply(edit * 0.86)),
            );
            for point in ends {
                p.circle_filled(point, dot, hot);
            }
            p.rect(
                Rect::from_center_size(centre, Vec2::splat(dot * 2.65)),
                dot * 0.28,
                self.background,
                (width * edit, hot),
            );
        }
    }

    // Open the ring at six o'clock. Its two ends become the terminals
    // of a travelling wave, with progressively delayed traces behind it.
    pub(super) fn wave(&self, p: &Painter, t: f32) {
        let open = pulse(t, 0.09, 0.31, 0.69, 0.91);
        let signal = pulse(t, 0.14, 0.35, 0.65, 0.86);
        let phase = t * TAU * 2.45;
        let r = self.radius;
        let point = |i: usize, lag: f32| {
            let x = 2. * i as f32 / SIDES as f32 - 1.;
            let angle = PI * x * (1. - open);
            let ring = vec2(angle.sin(), -angle.cos()) * (0.5 * (1. + HOLE));
            let envelope = (1. - x * x).powi(2);
            let y = (2.45 * PI * x - phase + lag).sin()
                + 0.23 * (4. * PI * x + phase * 0.65 - lag * 0.5).sin();
            let line = vec2(1.115 * x, 0.73 * signal * envelope * y);
            self.center + (ring + (line - ring) * open) * r
        };
        let hot = blend(self.bottom, Color32::WHITE, 0.73);
        if signal > 0. {
            for j in (1..=12).rev() {
                let lag = j as f32 / 12.;
                let path = (0..=SIDES).map(|i| point(i, lag * PI * 1.15)).collect();
                let color = self.bottom.gamma_multiply(signal * (0.79 - 0.67 * lag));
                p.add(Shape::line(path, ((r * 0.009).max(1.), color)));
            }
        }
        let path: Vec<_> = (0..=SIDES).map(|i| point(i, 0.)).collect();
        if signal > 0. {
            for (width, intensity) in [(0.16, 0.12), (0.09, 0.22), (0.055, 0.53)] {
                p.add(Shape::line(
                    path.clone(),
                    (r * width, self.bottom.gamma_multiply(signal * intensity)),
                ));
            }
        }
        let mut mesh = Mesh::default();
        let half = r * (0.5 * (1. - HOLE) * (1. - open) + 0.011 * open);
        for i in 0..=SIDES {
            let dir = if open == 0. && (i == 0 || i == SIDES) {
                Vec2::Y
            } else {
                (path[(i + 1).min(SIDES)] - path[i.saturating_sub(1)])
                    .normalized()
                    .rot90()
            };
            for sign in [-1., 1.] {
                let v = path[i] + dir * (sign * half);
                let color = self.color((v - self.center) / r);
                mesh.colored_vertex(v, blend(blend(color, self.bottom, open), hot, signal));
            }
            if i > 0 {
                let j = 2 * i as u32;
                quad(&mut mesh, j - 2, j - 1, j + 1, j);
            }
        }
        let tail = 1. - pulse(t, 0., 0.09, 0.91, 1.);
        if tail > 0. {
            let start = mesh.vertices.len() as u32;
            for v in TAIL {
                let pos = vec2(0.53, 0.53) * (1. - tail) + v * tail;
                mesh.colored_vertex(self.center + pos * r, self.color(pos));
            }
            quad(&mut mesh, start, start + 1, start + 2, start + 3);
        }
        p.add(Shape::mesh(mesh));
        if signal > 0. {
            for end in [path[0], path[SIDES]] {
                p.circle_filled(end, r * 0.046 * signal, self.bottom);
                p.circle_filled(end, r * 0.023 * signal, hot);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Frame, Motion};
    use super::*;

    #[test]
    fn each_pixel_has_a_destination() {
        assert_eq!(cells(&PIXEL_Q).count(), cells(&HEART).count());
    }

    #[test]
    fn new_motions_fit_the_header_at_both_sizes() {
        let ctx = egui::Context::default();
        for radius in [26., 198.] {
            let centre = egui::pos2(250., 250.);
            let mark = Mark::new(centre, radius, Color32::RED, true, Color32::BLACK);
            let bounds = Rect::from_center_size(centre, Vec2::splat(radius / 0.413));
            for motion in [Motion::Heart, Motion::Flip, Motion::Bezier, Motion::Wave] {
                for i in 1..40 {
                    let frame = Frame::Play(motion, i as f32 / 40.);
                    let out = ctx.run(egui::RawInput::default(), |ctx| {
                        mark.paint(&ctx.layer_painter(egui::LayerId::background()), frame);
                    });
                    let parts = ctx.tessellate(out.shapes, out.pixels_per_point);
                    assert!(!parts.is_empty());
                    for part in parts {
                        if let egui::epaint::Primitive::Mesh(mesh) = part.primitive {
                            assert!(mesh.is_valid());
                            assert!(
                                mesh.vertices.iter().all(|v| bounds.contains(v.pos)),
                                "{motion:?} at {i}/40, radius {radius}"
                            );
                        }
                    }
                }
            }
        }
    }
}
