//! The timing is shared by the coloured drawing and its shadow. In particular,
//! eyelids and pupils don't need another timer or a new random number per frame.
use super::*;

pub(super) struct Pose<'a> {
    pub m: &'a Motion,
    /// A bounded spring, pointing back along the last movement.
    pub lag: Vec2,
    pub speed: f32,
    pub press: f32,
    /// A very short click is still visible after the button comes up.
    pub tap: f32,
    pub bounce: f32,
    pub doze: f32,
    pub lid: f32,
    pub look: Vec2,
    phase: f32,
}

fn unit(delta: Vec2) -> Vec2 {
    delta / delta.length().max(1.)
}

fn jitter(n: u32) -> f32 {
    let x = n.wrapping_mul(2_654_435_761) ^ 0x9e37_79b9;
    (x >> 8) as f32 / (1u32 << 24) as f32
}

impl<'a> Pose<'a> {
    pub fn new(kind: CursorKind, m: &'a Motion) -> Self {
        let seed = kind as u32;
        let period = 3.4 + jitter(seed) * 1.6;
        let t = (m.now + 0.4 + jitter(seed + 7) * (period - 0.8)).rem_euclid(period);
        let blink = pulse(t, 0.16).max(if seed % 3 == 1 {
            pulse(t - 0.24, 0.12)
        } else {
            0.
        });
        let doze = if m.held {
            0.
        } else {
            clamp01((m.still - 6.5) / 2.5)
        };
        let phase = jitter(seed) * TAU;
        let lag = unit(-m.lean / 820.);
        let speed = lag.length();
        let wander = clamp01((m.still - 0.9) * 1.6) * (1. - doze);
        let glance = v(
            (m.now * 1.8 + phase).sin(),
            (m.now * 1.2 + phase).cos() * 0.55,
        );
        Self {
            m,
            lag,
            speed,
            press: m.press(),
            tap: pulse(m.pressed, 0.29),
            bounce: wobble(m.enter, 18., 6.6) + wobble(m.release, 21., 7.),
            doze,
            lid: blink.max(doze * doze),
            look: unit(lag * 1.3 + glance * wander),
            phase,
        }
    }

    /// Slow motion continues while asleep. Fast actions die away.
    pub fn breathe(&self) -> f32 {
        (self.m.now * 2.75 + self.phase).sin() * (0.55 + self.doze * 0.45)
    }

    pub fn wag(&self, rate: f32) -> f32 {
        (self.m.now * rate + self.phase).sin() * (1. - self.doze)
    }

    pub fn gait(&self) -> f32 {
        self.m.drift * 0.32 + self.m.now * 4. + self.phase
    }

    /// Wings use a slower beat at rest so they read at the pack's idle rate.
    pub fn flutter(&self) -> f32 {
        (self.m.now * 11. + self.m.drift * 0.082 + self.phase).sin() * (1. - self.doze)
    }
}

pub(super) fn curve(a: Vec2, control: Vec2, b: Vec2) -> [Vec2; 9] {
    std::array::from_fn(|i| {
        let t = i as f32 / 8.;
        lerp(lerp(a, control, t), lerp(control, b, t), t)
    })
}

impl Canvas {
    /// egui's closed stroke uses unbounded miters. Folded wings and
    /// flicking tails can almost double back, sending a corner far past
    /// the cursor. Close the stroke in the middle of an edge instead:
    /// the open stroke bevels every sharp turn, including the first vertex.
    pub(super) fn silhouette(&mut self, vertices: &[Vec2], fill: Color32) {
        let mut points = self.map_closed(vertices);
        if points.len() < 3 {
            return;
        }
        let colour = self.ink(fill);
        fill_polygon(&mut self.shapes, &points, colour);
        let seam = points[0].lerp(points[points.len() - 1], 0.5);
        points.insert(0, seam);
        points.push(seam);
        self.shapes.push(Shape::line(
            points,
            Stroke::new(self.line, self.ink(self.pal.outline)),
        ));
    }

    /// The rim and body of a light theme are reversed. A glint stays light
    /// and pupils stay dark, even for those palettes and pinned colours.
    pub(super) fn eye_colours(&self) -> (Color32, Color32) {
        let brightness = |c: Color32| u16::from(c.r()) + 2 * u16::from(c.g()) + u16::from(c.b());
        let Palette { fill, outline, .. } = self.pal;
        if brightness(fill) > brightness(outline) {
            (fill, outline)
        } else {
            (outline, fill)
        }
    }

    /// An ellipse as a single convex path. Unlike a circular spot, this
    /// stretches with a creature's moving limb, and with the edge squash.
    pub(super) fn oval(&mut self, at: Vec2, rx: f32, ry: f32, fill: Color32) {
        self.oval_at(at, v(rx, ry), 0., fill, self.line, self.pal.outline);
    }

    pub(super) fn tilt(&mut self, at: Vec2, radii: Vec2, angle: f32, fill: Color32) {
        self.oval_at(at, radii, angle, fill, self.line, self.pal.outline);
    }

    pub(super) fn patch(&mut self, at: Vec2, rx: f32, ry: f32, fill: Color32) {
        if !self.shadow {
            self.oval_at(at, v(rx, ry), 0., fill, 0., Color32::TRANSPARENT);
        }
    }

    fn oval_at(
        &mut self,
        at: Vec2,
        radii: Vec2,
        angle: f32,
        fill: Color32,
        width: f32,
        rim: Color32,
    ) {
        let (s, co) = angle.sin_cos();
        let x = v(co, s) * radii.x;
        let y = v(-s, co) * radii.y;
        static CIRCLE: std::sync::LazyLock<[Vec2; 16]> = std::sync::LazyLock::new(|| {
            std::array::from_fn(|i| Vec2::angled(i as f32 * TAU / 16.))
        });
        let points = CIRCLE
            .iter()
            .map(|d| self.at(at + x * d.x + y * d.y))
            .collect();
        self.shapes.push(Shape::convex_polygon(
            points,
            self.ink(fill),
            Stroke::new(width, self.ink(rim)),
        ));
    }

    pub(super) fn eye(&mut self, at: Vec2, r: f32, p: &Pose, bias: Vec2) {
        if self.shadow {
            return;
        }
        let (light, dark) = self.eye_colours();
        let aim = unit(p.look + bias);
        let rim = (self.scale * 0.54).max(0.5);
        let happy = p.tap > 0.38 && p.speed < 0.72;
        if p.lid > 0.79 || happy {
            let tilt = if happy { -0.63 } else { 0.35 };
            let ends = v(0.76 * r, 0.);
            let blink = [at - ends, at + v(0., tilt * r), at + ends];
            self.hairline(&blink, 1.45, light);
            self.hairline(&blink, 0.86, dark);
            return;
        }
        let openness = 1. - 0.82 * p.lid;
        let ry = r * openness * (1.0 + 0.085 * p.speed);
        self.oval_at(at, v(r, ry), 0., light, rim, dark);
        let pupil = at + v(aim.x * r, aim.y * ry) * 0.36;
        let size = 0.58 - 0.12 * p.speed;
        self.patch(pupil, r * size, ry * size, dark);
        if r > 1.3 && openness > 0.65 {
            self.spot(pupil - v(0.16, 0.22) * r, r * 0.15, light);
        }
    }

    pub(super) fn eyes(&mut self, at: Vec2, r: f32, p: &Pose, bias: Vec2) {
        for side in [-1., 1.] {
            self.eye(
                at + v(side * r * 1.05, side * p.lag.y * 0.33),
                r,
                p,
                bias - v(side * 0.18, 0.),
            );
        }
    }

    /// A tiny mouth opens wide when startled. For the smallest faces this
    /// is a single stroke, so it reads even at 100% scale.
    pub(super) fn smile(&mut self, at: Vec2, half: f32, p: &Pose) {
        if self.shadow {
            return;
        }
        let (light, dark) = self.eye_colours();
        let gasp = p.speed.max(p.tap);
        if gasp > 0.52 || p.doze > 0.9 {
            self.patch(
                at,
                half * (0.35 + 0.38 * gasp),
                half * (0.42 + 0.36 * gasp),
                dark,
            );
            self.spot(
                at + v(0., 0.31 * half),
                half * 0.23,
                mix(self.pal.accent, light, 0.4),
            );
        } else {
            self.hairline(
                &curve(at - v(half, 0.), at + v(0., half * 0.94), at + v(half, 0.)),
                0.9,
                dark,
            );
        }
    }

    pub(super) fn star(&mut self, at: Vec2, size: f32, colour: Color32) {
        if self.shadow || size < 0.1 {
            return;
        }
        let points: [Vec2; 8] = std::array::from_fn(|i| {
            let radius = if i % 2 == 0 { size } else { size * 0.31 };
            at + Vec2::angled(i as f32 * FRAC_PI_4) * radius
        });
        self.flat(&points, colour);
    }

    pub(super) fn nap(&mut self, from: Vec2, p: &Pose) {
        if self.shadow || p.doze < 0.92 {
            return;
        }
        // At the end of a long pointer the Zs float back over the head.
        let from = v(from.x.min(17.), from.y.max(-12.5));
        let drift = if from.x > 10. { -5. } else { 3. };
        for i in 0..2 {
            let t = (p.m.now * 0.5 + i as f32 * 0.5).fract();
            let size = 2.0 + 1.5 * t;
            let at = from + v(drift * t + (t * TAU).sin() * 0.65, -6.5 * t);
            let alpha = (1. - t) * clamp01((p.doze - 0.92) * 12.5);
            let z = [at, at + v(size, 0.), at + v(0., size), at + v(size, size)];
            self.hairline(&z, 1.85, self.pal.outline.gamma_multiply(alpha));
            self.hairline(&z, 0.9, self.pal.fill.gamma_multiply(alpha));
        }
    }
}
