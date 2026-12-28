//! A clear aiming cross and a small travelling companion for each shape.
//! The badge's silhouette is the shape that the tool will draw.
use super::*;

pub(super) fn shape(c: &mut Canvas, p: &Pose, kind: CursorKind) {
    let Palette { fill, accent, .. } = c.pal;
    let gap = 2.46 - 0.61 * p.press;
    let reach = 6.03 + 0.99 * p.bounce - 0.45 * p.press;
    for i in 0..4 {
        let d = Vec2::angled(i as f32 * FRAC_PI_2);
        c.line(&[d * gap, d * reach], 1.13, fill);
        c.spot(d * reach, 0.73, accent);
    }
    let at = v(8.49, 8.4) + v(0.36 * p.wag(4.), p.breathe() * 0.86 + 0.65 * p.press) + 0.55 * p.lag;
    match kind {
        CursorKind::Line => stick(c, p, at),
        CursorKind::Rect => boxbot(c, p, at),
        CursorKind::Oval => puffer(c, p, at),
        CursorKind::Polygon => starfish(c, p, at),
        _ => unreachable!(),
    }
    c.nap(at + v(4.9, -5.), p);
}

/// A stick insect, a joint at either end of the line.
fn stick(c: &mut Canvas, p: &Pose, at: Vec2) {
    let Palette { accent, fill, .. } = c.pal;
    let dir = Vec2::angled(-0.78 + 0.13 * p.wag(4.) + 0.21 * p.lag.x);
    let length = 6.6 - 0.75 * p.press + p.bounce;
    let head = at + dir * length * 0.73;
    let end = at - dir * length;
    c.line(&[end, head], 2.34, accent);
    c.dot(end, 1.84, fill);
    for s in [-1., 1.] {
        let antenna = head + v(s * 2.22 + 1.2 * p.wag(6. + s), -4.34);
        c.line(&[head, antenna], 0.72, accent);
    }
    c.dot(head, 3.36, accent);
    c.eyes(head, 1.51, p, v(-0.35, -0.24));
}

/// A wind-up square with a spring antenna and a visor.
fn boxbot(c: &mut Canvas, p: &Pose, at: Vec2) {
    let Palette { fill, accent, .. } = c.pal;
    let w = 4.96 + 0.7 * p.press;
    let h = 4.68 - 1.03 * p.press + 0.43 * p.bounce;
    let top = at - v(0., h);
    let tip = top + v(p.wag(6.) + p.lag.x, -2.21 + 0.63 * p.press);
    c.line(&[top, tip], 0.67, fill);
    c.dot(tip, 1.07, accent);
    c.silhouette(
        &[at - v(w, h), at + v(w, -h), at + v(w, h), at + v(-w, h)],
        fill,
    );
    let visor = h * 0.66;
    c.flat(
        &[
            at - v(w, visor),
            at + v(w, -visor),
            at + v(w, visor),
            at + v(-w, visor),
        ],
        accent,
    );
    c.eyes(at, 2.03, p, v(-0.36, -0.35));
}

/// The little puffer fish inflates into a circle on a press.
fn puffer(c: &mut Canvas, p: &Pose, at: Vec2) {
    let Palette { fill, accent, .. } = c.pal;
    let puff = p.press.max(p.tap);
    let w = 5.57 + 0.38 * puff;
    let h = 3.96 + puff * 1.98 + 0.43 * p.breathe();
    let tail = at + v(w + 2.2, p.wag(8.) * 1.23);
    c.silhouette(
        &[at + v(w - 2., 0.), tail - v(0., 3.48), tail + v(0., 3.48)],
        fill,
    );
    c.oval(at, w, h, accent);
    c.patch(
        at + v(0., h * 0.48),
        w * 0.7,
        h * 0.33,
        mix(fill, accent, 0.26),
    );
    c.eye(at + v(-1.76, -0.46), 2.23, p, v(-0.37, -0.18));
    c.tilt(
        at + v(2.52, 0.29),
        v(1.73, 0.99),
        -0.37 + 0.48 * p.wag(6.),
        fill,
    );
    if p.tap > 0.1 {
        c.dot(
            at - v(w + 1.1, 1.27 + p.m.pressed * 11.),
            0.63 + p.tap * 0.37,
            fill,
        );
    }
}

fn starfish(c: &mut Canvas, p: &Pose, at: Vec2) {
    let Palette { fill, accent, .. } = c.pal;
    let t = 0.15 * p.wag(4.) + p.m.pace.drag * TAU * 0.28 + ease_out(p.m.pressed / 0.45) * TAU;
    let arms: [Vec2; 10] = std::array::from_fn(|i| {
        let wobble = (p.gait() + i as f32 * 0.54).sin() * (1. - p.doze);
        let r = if i % 2 == 0 {
            7.27 + wobble * 0.54 + p.bounce
        } else {
            4.44 + 0.85 * p.press
        };
        at + Vec2::angled(t - FRAC_PI_2 + i as f32 * PI / 5.) * r
    });
    c.silhouette(&arms, accent);
    for arm in arms.iter().step_by(2) {
        c.spot(lerp(at, *arm, 0.75), 0.62, fill);
    }
    c.eyes(at, 1.94, p, v(-0.4, -0.42));
}
