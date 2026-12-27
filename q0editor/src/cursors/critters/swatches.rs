//! Paint and colour sampling. The duck's swimming pool has to stay clear
//! even in the shadow pass: the screen picker reads actual screen pixels.
use super::*;

/// A sampled colour comes from outside the palette. During a pack's
/// crossfade its opacity still follows the rest of the drawing.
fn paint_colour(c: &Canvas, p: &Pose) -> Color32 {
    p.m.sample
        .map(|sample| sample.gamma_multiply(f32::from(c.pal.fill.a()) / 255.))
        .unwrap_or(c.pal.accent)
}

/// A hermit crab carrying a bucket. Tip the pail to pour at the hotspot.
pub(super) fn bucket(c: &mut Canvas, p: &Pose) {
    let Palette {
        fill,
        accent,
        outline,
        ..
    } = c.pal;
    let ink = paint_colour(c, p);
    let pour = p.tap.max(p.press * 0.85);
    let lip = v(0.8, -5.3 + 1.52 * pour) + p.lag * 0.7;
    let angle = -0.59 - 0.44 * pour + 0.11 * p.wag(4.) + 0.09 * p.bounce;
    let arm = Vec2::angled(angle);
    let bucket = |x: f32, y: f32| lip + arm * x - arm.rot90() * y;
    let top = bucket(6., 0.);
    let bottom = bucket(6., 9.);
    let stream = curve(lip, lip + v(-1.65 - 0.78 * p.lag.x, 1.7), Vec2::ZERO);
    if pour > 0.1 {
        c.line(&stream, 1.14 + 1.72 * pour, ink);
    } else {
        c.dot(lip + v(-0.61, 0.86 + p.breathe() * 0.59), 1.15, ink);
    }
    c.dot(Vec2::ZERO, 1.28 + 0.58 * pour, ink);
    if p.m.pressed < 0.35 {
        let t = p.m.pressed / 0.35;
        for side in [-1., 1.] {
            c.dot(v(side * 5.1 * t, -3.3 * pulse(t, 1.)), 0.95 - 0.55 * t, ink);
        }
    }

    // Carrying handle, the two feet and a snapping claw.
    c.line(
        &curve(lip, top + v(-5.2, -12.1), bucket(12., 0.)),
        1.27,
        fill,
    );
    for side in [-1., 1.] {
        let heel = bottom + v(3.1 * side, 0.);
        let toe = heel + v(side * 2.9, 1.7 + (p.gait() + side).sin() * (1. - p.doze));
        c.line(&[heel, toe - v(0., 1.2), toe], 1.12, accent);
    }
    let claw = bucket(14.37, 3.8) + v(0., p.wag(5.) - 1.23 * p.press);
    c.line(&[bucket(10., 6.), claw], 1.7, accent);
    let bite = 1.6 * (1. - pour);
    c.silhouette(
        &[
            claw + v(-2.3, 0.),
            claw + v(-1. - bite, -2.64),
            claw + v(0.13, -0.6),
            claw + v(1. + bite, -2.9),
            claw + v(2.38, 0.3),
            claw + v(1.14, 2.33),
            claw + v(-1.1, 2.19),
        ],
        accent,
    );
    c.silhouette(
        &[
            lip,
            bucket(12., 0.),
            bucket(10.73, 8.9),
            bucket(9.61, 9.62),
            bucket(2.24, 9.62),
            bucket(1., 8.87),
        ],
        fill,
    );
    c.tilt(top, v(6.46, 1.95), angle, ink);
    c.hairline(&[bucket(2., 8.19), bucket(10., 8.19)], 1.12, accent);
    let face = bucket(6., 3.4);
    for side in [-1., 1.] {
        let eye = face + v(2.34 * side, -1.83 - p.wag(4. + side) * 0.55 + 0.55 * pour);
        c.dot(eye, 2.22, accent);
        c.eye(eye, 1.8, p, v(-0.52, 0.24));
    }
    c.hairline(
        &curve(face + v(-1.6, 1.4), face + v(0., 3.54), face + v(1.5, 1.4)),
        0.92,
        outline,
    );
    c.nap(top + v(4.6, -6.), p);
}

/// The proboscis and belly both contain the current colour.
pub(super) fn mosquito(c: &mut Canvas, p: &Pose) {
    let Palette {
        fill,
        accent,
        outline,
        ..
    } = c.pal;
    let sample = paint_colour(c, p);
    let sip = p.tap.max(p.press);
    let angle = -0.86 + 0.18 * p.lag.x + 0.06 * p.wag(5.) - 0.11 * p.bounce;
    let axis = Vec2::angled(angle);
    let head = axis * (10.68 - 1.32 * sip);
    let belly = head + Vec2::angled(angle + 0.11 * p.wag(6.)) * 7.4;
    for side in [-1., 1.] {
        let angle = angle + side * (1.34 + 0.46 * p.flutter() - 0.63 * p.doze);
        let wing = head + axis * 3.6 + Vec2::angled(angle) * 4.33;
        c.tilt(wing, v(4.96, 1.73 + 0.34 * p.flutter()), angle, fill);
        c.spot(wing, 0.64, mix(fill, accent, 0.47));
    }
    for i in 0..2 {
        let base = head + v(2.2, 0.) + axis * 3. * (i as f32);
        let knee = base + v(3., 1.6 + p.wag(6. + i as f32));
        c.line(&[base, knee, knee + v(-1., 2.3)], 0.81, accent);
    }
    c.oval(belly, 4.06 + 0.89 * sip, 4.21 + 0.97 * sip, fill);
    c.patch(belly, 3.1 + 1.17 * sip, 3.28 + 1.16 * sip, sample);
    c.spot(belly - v(1.3, 1.4), 0.76, c.eye_colours().0);
    c.silhouette(
        &[
            Vec2::ZERO,
            axis * 3.3 + axis.rot90() * 1.46,
            head + axis.rot90() * 1.48,
            head - axis.rot90() * 1.48,
            axis * 3.3 - axis.rot90() * 1.46,
        ],
        fill,
    );
    c.hairline(&[axis * 1.42, axis * (4.34 + sip * 3.98)], 1.55, sample);
    c.spot(axis * (2. + 4.5 * pulse(p.m.pressed, 0.36)), 0.72, outline);
    c.oval(head, 4.75 + 0.35 * p.bounce, 4.28 - 0.34 * sip, accent);
    c.eyes(head - v(0.46, 0.18), 1.99, p, v(-0.45, 0.55));
    c.nap(belly + v(4., -3.9), p);
}

/// A duck floats on a live colour ring. No filled disc behind the ring,
/// no moving part near the central pixel, no squash or scale-in from zero.
pub(super) fn diver(c: &mut Canvas, p: &Pose) {
    let Palette {
        fill,
        accent,
        outline,
        ..
    } = c.pal;
    let sample = paint_colour(c, p);
    let width = 2.9 + 0.43 * p.bounce + 0.44 * p.tap;
    let radius = 7.85 + width * 0.5;
    for side in [-1., 1.] {
        let foot = v(5.2 * side, 9.9 + 0.54 * p.wag(8. + side));
        c.tilt(
            foot,
            v(3.2, 1.65),
            side * 0.46 + 0.3 * p.wag(8. + side),
            accent,
        );
    }
    // Use two actual strokes, so a seam or a triangle can never span the hole.
    c.shapes.push(Shape::circle_stroke(
        c.origin,
        radius * c.scale,
        Stroke::new(width * c.scale + 2. * c.line, c.ink(outline)),
    ));
    c.ripple(Vec2::ZERO, radius, width, sample);
    let turn = p.m.travel * 0.022 + 1.3 * (1. - ease_out(p.m.enter / 0.39));
    for i in 0..6 {
        let d = Vec2::angled(turn + i as f32 * TAU / 6.);
        c.hairline(
            &[d * (radius - width * 0.5), d * (radius + width * 0.5)],
            0.83,
            outline,
        );
    }
    for s in [-1., 1.] {
        c.tilt(
            v(s * 10.28, -2.75 + 0.89 * p.wag(6. + s)),
            v(1.52, 2.93),
            s * (0.43 + 0.42 * p.wag(5.)),
            fill,
        );
    }
    let head = v(
        0.61 + 0.77 * p.wag(4.) + 0.71 * p.lag.x,
        -13.34 + 0.55 * p.breathe() + 0.32 * p.press,
    );
    c.oval(head, 4.79 + 0.35 * p.press, 4.31 - 0.44 * p.press, fill);
    c.eyes(head + v(-0.48, -0.96), 1.56, p, v(-0.25, 0.6));
    let bill = head + v(-1.05, 1.48);
    c.oval(bill, 3.22, 1.32 + 0.39 * p.tap, accent);
    c.hairline(&[bill + v(-2., 0.), bill + v(1.17, 0.)], 0.63, outline);
    c.nap(head + v(5.45, -0.9), p);
}
