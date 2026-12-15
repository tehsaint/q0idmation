//! The home mark in units of its outer radius. Its face and the walls of
//! the extrusion share the two circles and the four corners of the tail.
use crate::ui::blend;
use egui::{pos2, vec2, Color32, Mesh, Painter, Pos2, Rect, Sense, Shape, Ui, Vec2};
use std::f32::consts::{PI, TAU};
use std::time::Duration;

const HOLE: f32 = 0.49;
const DEPTH: f32 = 0.16;
const TAIL: [Vec2; 4] = [
    vec2(0.035, 0.216),
    vec2(0.376, 0.216),
    vec2(1.067, 0.99),
    vec2(0.726, 0.99),
];
const SIDES: usize = 112;

#[derive(Clone, Copy)]
enum Motion {
    Turn,
    Noise,
    Neon,
    Orbit,
}

impl Motion {
    fn duration(self) -> f64 {
        match self {
            Self::Turn => 1.55,
            Self::Noise => 0.62,
            Self::Neon => 1.85,
            Self::Orbit => 1.7,
        }
    }
    fn next(self) -> Self {
        match self {
            Self::Turn => Self::Noise,
            Self::Noise => Self::Neon,
            Self::Neon => Self::Orbit,
            Self::Orbit => Self::Turn,
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Pose {
    yaw: f32,
    pitch: f32,
    neon: Option<f32>,
    orbit: f32,
    glitch: usize,
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

impl Pose {
    fn motion(effect: Motion, t: f32) -> Self {
        let mut pose = Self::default();
        match effect {
            Motion::Turn => {
                // A short wind-up, one revolution, then settle face on.
                pose.yaw = -0.29 * ease(t / 0.19) + (TAU + 0.46) * ease((t - 0.15) / 0.68)
                    - 0.17 * ease((t - 0.82) / 0.18);
                pose.pitch = 0.24 * (TAU * t).sin() * (PI * t).sin();
            }
            Motion::Noise => {
                let frame = (t * 18.) as usize;
                if matches!(frame,1..=4|7..=8|11..=15) {
                    pose.glitch = frame;
                }
            }
            Motion::Neon => {
                // A weak first strike, a steady glow, and a brief dip on release.
                let pulse = |a: f32, b: f32, c: f32, d: f32| {
                    ease((t - a) / (b - a)) * ease((d - t) / (d - c))
                };
                let strike = pulse(0., 0.038, 0.1, 0.148);
                let steady = pulse(0.165, 0.228, 0.91, 1.);
                let dip = pulse(0.735, 0.774, 0.784, 0.832);
                pose.neon = Some(0.075 + 0.65 * strike + 0.925 * steady - 0.58 * dip);
            }
            Motion::Orbit => pose.orbit = t,
        }
        pose
    }
}

#[derive(Clone, Copy)]
struct Animation {
    next: Motion,
    start: f64,
    drag: Option<Pose>,
    release: Option<(f64, Pose)>,
    paused: bool,
}

impl Animation {
    fn new(now: f64) -> Self {
        Self {
            next: Motion::Turn,
            start: now + 1.6,
            drag: None,
            release: None,
            paused: false,
        }
    }

    fn sample(&mut self, now: f64) -> (Pose, Option<f64>) {
        if let Some(pose) = self.drag {
            return (pose, None);
        }
        if let Some((time, pose)) = self.release {
            let t = ((now - time) / 0.45) as f32;
            if t < 1. {
                let spring = (1. - t).powi(3) * (t * 5.).cos();
                return (
                    Pose {
                        yaw: pose.yaw * spring,
                        pitch: pose.pitch * spring,
                        ..Pose::default()
                    },
                    Some(0.),
                );
            }
            self.release = None;
        }
        if self.paused {
            return (Pose::default(), None);
        }
        if now < self.start {
            return (Pose::default(), Some(self.start - now));
        }
        let t = (now - self.start) / self.next.duration();
        if t >= 1. {
            self.next = self.next.next();
            self.start = now + 5.;
            return (Pose::default(), Some(5.));
        }
        // The glitches and neon holds do not need continuous redraws.
        let delay = match self.next {
            Motion::Noise => (1. - (t * 18.).fract()) / 18.,
            Motion::Neon if (0.228..0.735).contains(&t) => 0.735 - t,
            Motion::Neon if (0.832..0.91).contains(&t) => 0.91 - t,
            _ => 0.,
        };
        (
            Pose::motion(self.next, t as f32),
            Some(delay * self.next.duration()),
        )
    }
}

pub(super) fn show(ui: &mut Ui, rect: Rect, accent: Color32, base: Color32, controls: f32) {
    let dark = ui.visuals().dark_mode;
    let bg = if !dark {
        base
    } else if base.r() == base.g() && base.g() == base.b() {
        Color32::BLACK
    } else {
        blend(Color32::BLACK, base, 0.32)
    };
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0., bg);
    let available = rect.right() - controls;
    let (center, radius) = if available < 90. {
        // Narrow stacked layouts keep the mark on the title row.
        (rect.right_center() - vec2(56., rect.height() * 0.115), 26.)
    } else {
        (
            pos2(
                (rect.left() + rect.width() * 0.705).max(controls + available * 0.5),
                rect.center().y,
            ),
            (rect.height() * 0.413).min(available * 0.37),
        )
    };
    let area = Rect::from_center_size(center, Vec2::splat(radius * 2.22));
    if !ui.is_rect_visible(area) {
        return;
    }
    let id = ui.id().with("home_q");
    let response = ui.interact(area, id, Sense::click_and_drag());
    let now = ui.input(|i| i.time);
    let mut state = ui
        .data(|d| d.get_temp::<Animation>(id))
        .unwrap_or_else(|| Animation::new(now));
    if response.secondary_clicked() {
        state.paused = !state.paused;
        state.start = now + 0.2;
    }
    if response.clicked() {
        state.release = None;
        if now >= state.start {
            state.next = state.next.next();
        }
        state.start = now;
        state.paused = false;
    }
    if response.dragged_by(egui::PointerButton::Primary) {
        let delta = response.drag_delta() / radius;
        let pose = state.drag.get_or_insert_with(Pose::default);
        pose.yaw += delta.x * 2.2;
        pose.pitch = (pose.pitch - delta.y * 1.45).clamp(-1.38, 1.38);
    } else if let Some(mut pose) = state.drag.take() {
        pose.yaw = (pose.yaw + PI).rem_euclid(TAU) - PI;
        state.release = Some((now, pose));
        state.start = now + 5.;
    }
    let cursor = if state.drag.is_some() {
        egui::CursorIcon::Grabbing
    } else {
        egui::CursorIcon::Grab
    };
    response
        .on_hover_cursor(cursor)
        .on_hover_text(if state.paused {
            "Right-click to resume"
        } else {
            "Click to animate  ·  Drag to turn  ·  Right-click to pause"
        });
    let (pose, wake) = state.sample(now);
    ui.data_mut(|d| d.insert_temp(id, state));
    if ui.input(|i| i.focused) {
        if let Some(delay) = wake {
            if delay > 0. {
                ui.ctx()
                    .request_repaint_after(Duration::from_secs_f64(delay));
            } else {
                ui.ctx().request_repaint();
            }
        }
    }
    let mark = Mark::new(center, radius, accent, dark, bg);
    mark.paint(&painter, pose);
}

struct Mark {
    center: Pos2,
    radius: f32,
    top: Color32,
    bottom: Color32,
    background: Color32,
}

impl Mark {
    fn new(center: Pos2, radius: f32, accent: Color32, dark: bool, background: Color32) -> Self {
        let color = if accent == Color32::from_rgb(0xc8, 0x10, 0x2e) {
            Color32::from_rgb(248, 0, 0)
        } else {
            accent
        };
        let (top, bottom) = if dark {
            (blend(Color32::BLACK, color, 0.32), color)
        } else {
            (blend(Color32::BLACK, color, 0.5), color)
        };
        Self {
            center,
            radius,
            top,
            bottom,
            background,
        }
    }

    fn paint(&self, p: &Painter, pose: Pose) {
        if let Some(voltage) = pose.neon {
            return self.neon_sign(p, voltage);
        }
        if pose.orbit > 0. {
            return self.orbit(p, pose.orbit);
        }
        let turn = Turn::new(self, pose);
        if pose.yaw.abs() + pose.pitch.abs() > 0.001 {
            turn.walls(p);
        }
        let mut face = turn.face(p.ctx().pixels_per_point());
        turn.tail(&mut face);
        if pose.glitch > 0 {
            self.glitch(p, face, pose.glitch);
        } else {
            p.add(Shape::mesh(face));
        }
    }

    // The tear is clipped to the letter. Draw two displaced color channels
    // behind the moving slices, never a full-screen flash.
    fn glitch(&self, p: &Painter, face: Mesh, frame: usize) {
        let r = self.radius;
        let seed = frame as f32 * 23.;
        let ink = self.bottom;
        let echo = Color32::from_rgb(255 - ink.r(), 255 - ink.g(), 255 - ink.b());
        let mut y = -1.05;
        for i in 0..14 {
            if y >= 1.05 {
                break;
            }
            let k = ((i * i + 1) as f32 * 12.83 + seed * (i + 1) as f32).sin();
            let next = if i == 13 {
                1.05
            } else {
                (y + 0.15 + 0.102 * k).min(1.05)
            };
            let clip = Rect::from_min_max(
                self.center + vec2(-1.5, y) * r,
                self.center + vec2(1.5, next) * r,
            );
            let slice = p.with_clip_rect(clip);
            let dx = if k.abs() > 0.71 { 0.19 * k.powi(5) } else { 0. };
            for (offset, tint) in [(dx - 0.04, Some(echo)), (dx + 0.034, Some(ink)), (dx, None)] {
                if dx == 0. && tint.is_some() {
                    continue;
                }
                let mut part = face.clone();
                for v in &mut part.vertices {
                    v.pos.x += r * offset;
                    if let Some(color) = tint {
                        v.color = color.gamma_multiply(v.color.a() as f32 / 350.);
                    }
                }
                slice.add(Shape::mesh(part));
            }
            if k > 0.84 {
                slice.rect_filled(
                    Rect::from_min_size(self.center + vec2(-1.17, y) * r, vec2(0.65, 0.012) * r),
                    0.,
                    ink,
                );
            }
            y = next;
        }
    }

    // A neon tube has a hot core, a saturated edge and a soft falloff on
    // both sides. The paths stay fixed as the sign flickers on and off.
    fn neon_sign(&self, p: &Painter, voltage: f32) {
        let r = self.radius * 0.93;
        let tube = blend(self.background, self.bottom, voltage);
        let hot = blend(tube, Color32::WHITE, 0.86 * voltage.powi(2));
        let profile = [
            (0., hot),
            (0.014, hot),
            (0.023, blend(tube, hot, 0.72)),
            (0.034, tube),
            (0.045, tube.gamma_multiply(0.74)),
            (0.067, tube.gamma_multiply(0.42)),
            (0.10, tube.gamma_multiply(0.19)),
            (0.145, tube.gamma_multiply(0.065)),
            (0.195, Color32::TRANSPARENT),
        ];
        let mut mesh = Mesh::default();
        // Sweep the same cross section along each side and around the
        // ends. Each pair holds a point on the tube and its normal.
        let mut stroke = |path: &[(Vec2, Vec2)], closed: bool, width: f32| {
            let mut section = |point: Vec2, normal: Vec2, first: bool| {
                for (j, &(distance, color)) in profile.iter().enumerate() {
                    let offset = point + normal * (width * distance);
                    let k = mesh.vertices.len() as u32;
                    mesh.colored_vertex(self.center + offset * r, color);
                    if !first && j > 0 {
                        let prev = k - profile.len() as u32;
                        quad(&mut mesh, prev - 1, prev, k, k - 1);
                    }
                }
            };
            for side in [-1., 1.] {
                for (i, &(point, normal)) in path.iter().enumerate() {
                    section(point, normal * side, i == 0);
                }
                if !closed {
                    let (point, normal) = path[if side < 0. { 0 } else { path.len() - 1 }];
                    for i in 0..=12 {
                        let a = normal.angle() + side * PI * i as f32 / 12.;
                        section(point, Vec2::angled(a), i == 0);
                    }
                }
            }
        };
        let arc = |center: Vec2, radius: f32, start: f32, sweep: f32, steps: usize| {
            (0..=steps)
                .map(|i| {
                    let dir = Vec2::angled(start + sweep * i as f32 / steps as f32);
                    (center + dir * radius, dir)
                })
                .collect::<Vec<_>>()
        };

        stroke(&arc(Vec2::ZERO, 1., 0., TAU, SIDES), true, 1.);
        let tip = vec2(0.60, -0.65);
        let peak = vec2(0., -0.09);
        let n = (tip - peak).normalized().rot90();
        stroke(
            &[
                (vec2(-tip.x, tip.y), vec2(-n.x, n.y)),
                (peak, vec2(0., 1. / n.y)),
                (tip, n),
            ],
            false,
            1.2,
        );
        for x in [-0.515, 0.515] {
            let eye = vec2(x, -0.11);
            stroke(&arc(eye, 0.207, 0., TAU, 48), true, 0.89);
            if r * p.ctx().pixels_per_point() >= 46. {
                stroke(&arc(eye, 0.102, 3.52, 0.94, 10), false, 0.58);
            }
        }
        stroke(
            &arc(vec2(0., 1.19), 0.97, -PI * 0.5 - 0.84, 1.68, 48),
            false,
            1.1,
        );
        p.add(Shape::mesh(mesh));
    }

    // The four quarters unlock in pairs and orbit a keyframe diamond.
    fn orbit(&self, p: &Painter, t: f32) {
        let split = ease(t / 0.265) * ease((1. - t) / 0.245);
        let rotation = TAU * ease((t - 0.115) / 0.77);
        let mut mesh = Mesh::default();
        let feather = 0.5 / (self.radius * p.ctx().pixels_per_point());
        let gradient = |y: f32| blend(self.top, self.bottom, (0.5 + 0.5 * y).clamp(0., 1.));
        for part in 0..4 {
            let outer = part % 2 == 0;
            let center = (part as f32 + 0.5) * PI * 0.5 + if outer { rotation } else { -rotation };
            let ring = 0.5 * (1. + HOLE) * (1. - split) + split * if outer { 0.965 } else { 0.55 };
            let half_width =
                0.5 * (1. - HOLE) * (1. - split) + split * if outer { 0.125 } else { 0.086 };
            let span = PI * 0.5 + split * if outer { -0.54 } else { 0.45 };
            for i in 0..=SIDES / 4 {
                let t = i as f32 / (SIDES / 4) as f32;
                let dir = Vec2::angled(center + (t - 0.5) * span);
                let edge = half_width * (1. + split * (t - 0.5) * 0.72);
                for (j, radius) in [
                    ring - edge - feather,
                    ring - edge + feather,
                    ring + edge - feather,
                    ring + edge + feather,
                ]
                .into_iter()
                .enumerate()
                {
                    let front = if outer { t } else { 1. - t };
                    let color = blend(self.bottom, Color32::WHITE, 0.62 * front.powi(4));
                    let ink = if j == 0 || j == 3 {
                        Color32::TRANSPARENT
                    } else {
                        blend(
                            gradient(dir.y * radius),
                            color,
                            split * (0.62 + 0.38 * front),
                        )
                    };
                    let k = mesh.vertices.len() as u32;
                    mesh.colored_vertex(self.center + dir * radius * self.radius, ink);
                    if j > 0 && i > 0 {
                        quad(&mut mesh, k - 5, k - 4, k, k - 1);
                    }
                }
            }
        }
        let first = mesh.vertices.len() as u32;
        for (i, corner) in TAIL.into_iter().enumerate() {
            let key = Vec2::angled((i as f32 - 1.) * PI * 0.5) * 0.275;
            let pos = corner * (1. - split) + key * split;
            let color = blend(
                gradient(pos.y),
                blend(self.bottom, Color32::WHITE, 0.24),
                split,
            );
            mesh.colored_vertex(self.center + pos * self.radius, color);
        }
        quad(&mut mesh, first, first + 1, first + 2, first + 3);
        p.add(Shape::mesh(mesh));
    }
}

fn quad(mesh: &mut Mesh, a: u32, b: u32, c: u32, d: u32) {
    mesh.add_triangle(a, b, c);
    mesh.add_triangle(a, c, d);
}

struct Turn<'a> {
    mark: &'a Mark,
    sin: f32,
    cos: f32,
    tilt: f32,
    up: f32,
    scale: f32,
}

impl<'a> Turn<'a> {
    fn new(mark: &'a Mark, pose: Pose) -> Self {
        let (sin, cos) = pose.yaw.sin_cos();
        let (tilt, up) = pose.pitch.sin_cos();
        // A tilted tail can extend farther than the ring. Fit that corner
        // inside the header, including the depth of the back face.
        let reach = TAIL[2].y * up + TAIL[2].x * sin * tilt + DEPTH * (cos * tilt).abs();
        let scale = mark.radius / (reach / 1.12).max(1.);
        Self {
            mark,
            scale,
            sin,
            cos,
            tilt,
            up,
        }
    }

    fn project(&self, point: Vec2, z: f32) -> (Pos2, f32) {
        let x = point.x * self.cos + z * self.sin;
        let depth = z * self.cos - point.x * self.sin;
        let y = point.y * self.up - depth * self.tilt;
        (
            self.mark.center + vec2(x, y) * self.scale,
            depth * self.up + point.y * self.tilt,
        )
    }

    fn color(&self, point: Vec2) -> Color32 {
        let grad = blend(self.mark.top, self.mark.bottom, (point.y + 1.) * 0.5);
        let glint = (1. - (point.x * 0.65 + self.cos * 1.4).abs())
            .max(0.)
            .powi(3);
        blend(grad, Color32::WHITE, self.sin.abs() * glint * 0.48)
    }

    fn face(&self, pixels_per_point: f32) -> Mesh {
        let mut mesh = Mesh::default();
        let z = DEPTH * (self.cos * self.up).signum();
        let aa = 0.5 / (self.scale * pixels_per_point);
        // Feather both contours over one physical pixel.
        for i in 0..=SIDES {
            let dir = Vec2::angled(i as f32 * TAU / SIDES as f32);
            let transparent = Color32::TRANSPARENT;
            for (radius, color) in [
                (1. + aa, transparent),
                (1. - aa, self.color(dir)),
                (HOLE + aa, self.color(dir * HOLE)),
                (HOLE - aa, transparent),
            ] {
                mesh.colored_vertex(self.project(dir * radius, z).0, color);
            }
            if i > 0 {
                let start = 4 * i as u32 - 4;
                for k in start..start + 3 {
                    quad(&mut mesh, k, k + 1, k + 5, k + 4);
                }
            }
        }
        mesh
    }

    fn tail(&self, mesh: &mut Mesh) {
        let z = DEPTH * (self.cos * self.up).signum();
        let first = mesh.vertices.len() as u32;
        for point in TAIL {
            mesh.colored_vertex(self.project(point, z).0, self.color(point));
        }
        quad(mesh, first, first + 1, first + 2, first + 3);
    }

    // Trace the actual boundaries, leaving out the parts of the rings
    // covered by the tail. Only the walls facing the viewer are drawn.
    fn walls(&self, p: &Painter) {
        let mut walls = Vec::new();
        for radius in [1., HOLE] {
            let intersection = |from: Vec2, to: Vec2| {
                let dir = (to - from).normalized();
                let offset = from.dot(dir);
                let distance =
                    (offset * offset + radius * radius - from.length_sq()).sqrt() - offset;
                (from + dir * distance).angle()
            };
            let a = intersection(TAIL[0], TAIL[3]);
            let b = intersection(TAIL[1], TAIL[2]) + TAU;
            let mut outline: Vec<Vec2> = (0..=SIDES)
                .map(|i| Vec2::angled(a + (b - a) * i as f32 / SIDES as f32) * radius)
                .collect();
            if radius == HOLE {
                outline.extend([TAIL[1], TAIL[0]]);
                outline.reverse();
            } else {
                outline.extend([TAIL[2], TAIL[3]]);
            }
            outline.push(outline[0]);
            for edge in outline.windows(2) {
                let (a, za) = self.project(edge[0], -DEPTH);
                let (b, zb) = self.project(edge[1], -DEPTH);
                let (c, _) = self.project(edge[1], DEPTH);
                let (d, _) = self.project(edge[0], DEPTH);
                if (b - a).rot90().dot(d - a) >= 0. {
                    continue;
                }
                let v = (edge[1] - edge[0]).normalized();
                let diffuse = (v.x * 0.85 - v.y * self.cos * 0.38).max(0.);
                let color = blend(Color32::BLACK, self.mark.bottom, 0.17 + 0.43 * diffuse);
                walls.push((za + zb, [a, b, c, d], color));
            }
        }
        walls.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut mesh = Mesh::default();
        for (_, points, ink) in walls {
            let first = mesh.vertices.len() as u32;
            for point in points {
                mesh.colored_vertex(point, ink);
            }
            quad(&mut mesh, first, first + 1, first + 2, first + 3);
        }
        p.add(Shape::mesh(mesh));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_mark_sleeps_and_cycles() {
        let mut animation = Animation::new(100.);
        let (rest, wake) = animation.sample(100.);
        assert_eq!(rest.yaw, 0.);
        assert!(wake.unwrap() > 1.);
        assert!(animation.sample(102.4).0.yaw.abs() > 1.);
        assert_eq!(animation.sample(104.).1, Some(5.));
        assert!(animation.sample(109.1).0.glitch > 0);
        assert_eq!(animation.sample(110.).1, Some(5.));
        assert_eq!(animation.sample(116.2).0.neon, Some(1.));
        assert_eq!(animation.sample(117.).1, Some(5.));
        assert!(animation.sample(122.85).0.orbit > 0.49);
        assert_eq!(animation.sample(124.).1, Some(5.));
        assert!(matches!(animation.next, Motion::Turn));
        animation.paused = true;
        assert!(animation.sample(130.).1.is_none());
    }

    #[test]
    fn neon_flicker_keeps_the_outlines_fixed_and_the_inside_clear() {
        let ctx = egui::Context::default();
        let center = pos2(150., 150.);
        let mark = Mark::new(center, 100., Color32::RED, true, Color32::BLACK);
        let render = |t| {
            let out = ctx.run(egui::RawInput::default(), |ctx| {
                mark.paint(
                    &ctx.layer_painter(egui::LayerId::background()),
                    Pose::motion(Motion::Neon, t),
                );
            });
            let mut mesh = Mesh::default();
            for item in ctx.tessellate(out.shapes, out.pixels_per_point) {
                if let egui::epaint::Primitive::Mesh(part) = item.primitive {
                    mesh.append(part);
                }
            }
            mesh
        };
        let dim = render(0.15);
        let lit = render(0.5);
        assert_eq!(dim.indices, lit.indices);
        assert!(dim
            .vertices
            .iter()
            .map(|v| v.pos)
            .eq(lit.vertices.iter().map(|v| v.pos)));
        assert_ne!(dim.vertices[0].color, lit.vertices[0].color);
        // The areas above the brows and below the frown are just the header.
        for tri in lit.indices.as_chunks::<3>().0 {
            let [a, b, c] = tri.map(|i| lit.vertices[i as usize].pos);
            let side = |u: Pos2, v: Pos2, p: Pos2| (v - u).rot90().dot(p - u);
            if side(a, b, c).abs() < 1e-6 {
                continue;
            }
            for y in [-55., 55.] {
                let p = center + vec2(0., y);
                let edges = [side(a, b, p), side(b, c, p), side(c, a, p)];
                assert!(edges.iter().any(|&x| x < 0.) && edges.iter().any(|&x| x > 0.));
            }
        }
    }

    #[test]
    fn pointer_can_rotate_pause_and_restart_the_mark() {
        use egui::{Event, PointerButton};
        let ctx = egui::Context::default();
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(1000., 280.));
        let center = pos2(705., 140.);
        let mut time = 0.;
        let mut draw = |events| {
            time += 0.02;
            let mut state = None;
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(rect),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        show(ui, rect, Color32::RED, Color32::BLACK, 355.);
                        state = ui.data(|d| d.get_temp::<Animation>(ui.id().with("home_q")));
                    });
                },
            );
            state.unwrap()
        };
        let mouse = |pos, button, pressed| {
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    modifiers: Default::default(),
                },
            ]
        };
        draw(vec![]);
        draw(mouse(center, PointerButton::Secondary, true));
        assert!(draw(mouse(center, PointerButton::Secondary, false)).paused);
        draw(mouse(center, PointerButton::Primary, true));
        let moved = center + vec2(49., -22.);
        let pose = draw(vec![Event::PointerMoved(moved)]).drag.unwrap();
        assert!(pose.yaw > 0. && pose.pitch > 0.);
        assert!(draw(mouse(moved, PointerButton::Primary, false))
            .release
            .is_some());
        draw(mouse(center, PointerButton::Primary, true));
        let state = draw(mouse(center, PointerButton::Primary, false));
        assert!(!state.paused && state.release.is_none());
    }

    #[test]
    fn stays_in_header_and_keeps_depth_at_a_quarter_turn() {
        let ctx = egui::Context::default();
        let center = pos2(180., 155.);
        let mark = Mark::new(center, 112., Color32::RED, true, Color32::BLACK);
        for pose in [
            Pose {
                yaw: PI * 0.5,
                ..Default::default()
            },
            Pose::motion(Motion::Turn, 0.37),
            Pose::motion(Motion::Neon, 0.5),
            Pose::motion(Motion::Orbit, 0.5),
        ] {
            let output = ctx.run(egui::RawInput::default(), |ctx| {
                mark.paint(&ctx.layer_painter(egui::LayerId::background()), pose);
            });
            let bounds = output.shapes.iter().fold(Rect::NOTHING, |r, s| {
                r.union(s.shape.visual_bounding_rect())
            });
            assert!(bounds.width() > 30. && bounds.height() > 180.);
            assert!(bounds.top() >= 0. && bounds.bottom() <= 310.);
        }
    }
}
