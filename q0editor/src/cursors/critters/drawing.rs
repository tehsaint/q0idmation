//! Tools with a precise working tip. The upper body leans around that
//! point, never around the middle of the animal.
use super::*;

pub(super) fn squid(c: &mut Canvas, p: &Pose, close: bool) {
    let Palette {
        fill,
        accent,
        outline,
        ..
    } = c.pal;
    let zero = Vec2::ZERO;
    if close {
        let range = TAU * (0.35 + 0.65 * ease_out(p.m.enter / 0.31));
        let r = 4.7 - p.press + 0.55 * p.bounce;
        c.line(
            &arc(zero, r, r, -FRAC_PI_4, range - FRAC_PI_4, 24),
            1.92,
            accent,
        );
        c.dot(Vec2::angled(range - FRAC_PI_4) * r, 1.32, fill);
    } else if p.tap > 0.08 {
        c.oval(zero, 2.95 * p.tap, 1.18 * p.tap, accent);
    }

    let angle = -0.91 + 0.16 * p.lag.x + 0.082 * p.wag(5.) - 0.11 * p.bounce;
    let dir = Vec2::angled(angle);
    let side = dir.rot90();
    let hip = dir * (9.55 - 1.14 * p.press);
    let centre = hip + dir * (4. + 0.41 * p.breathe() + 0.76 * p.bounce);
    for sign in [-1., 1.] {
        let a = hip + side * sign * 2.;
        for j in [0., 1.] {
            let wiggle = (p.gait() + sign * 1.6 + j * 2.5).sin() * (1.0 - p.doze);
            let b = a - dir * (3.5 - 2.7 * j + p.press + wiggle * 1.25)
                + side * (sign * (2.2 + j * 2.86));
            let control = lerp(a, b, 0.6) - dir * (2.5 + wiggle);
            c.line(
                &curve(a, control, b),
                1.6,
                if j > 0. {
                    accent
                } else {
                    mix(accent, fill, 0.48)
                },
            );
        }
    }
    // The beak of the squid is the split fountain nib.
    c.silhouette(
        &[
            zero,
            dir * 5.5 - side * 3.2,
            hip - side * 2.12,
            hip + side * 2.12,
            dir * 5.5 + side * 3.2,
        ],
        fill,
    );
    c.hairline(&[zero, dir * 5.1], 0.84, outline);
    c.spot(dir * 5.4, 1.03, outline);
    c.spot(dir * 5.4, 0.55, accent);
    let cap = centre + dir * (6. - p.press);
    c.silhouette(
        &[
            centre - side * 4.6,
            cap - side * 3.7,
            cap + dir * 1.68,
            cap + side * 3.7,
            centre + side * 4.6,
        ],
        accent,
    );
    c.oval(centre, 5.42 + 0.59 * p.press, 5.15 - 0.64 * p.press, accent);
    c.patch(centre + dir * 3.81, 1.63, 0.58, mix(accent, fill, 0.56));
    c.eyes(centre - v(0.58, 0.), 1.86, p, -dir * 0.6);
    c.smile(centre + v(-0.8, 2.38), 1.11, p);
    c.nap(centre + v(5., -4.), p);
}

pub(super) fn bee(c: &mut Canvas, p: &Pose) {
    let Palette {
        fill,
        accent,
        outline,
        ..
    } = c.pal;
    let angle = -0.91 + 0.22 * p.lag.x + 0.064 * p.wag(5.) + 0.09 * p.bounce;
    let dir = Vec2::angled(angle);
    let n = -dir.rot90();
    let hive = dir * (12.25 - p.press + 0.59 * p.bounce);
    let stripe = |t: f32, w: f32| hive + dir * t + n * w;
    // The wings beat out of phase. Fold them against the back for a nap.
    for s in [-1., 1.] {
        let hinge = stripe(0.74, s * 2.);
        let wing_angle = angle + s * (1.08 - p.doze * 0.69 + 0.33 * p.flutter());
        let wing = hinge + Vec2::angled(wing_angle) * 3.1;
        c.tilt(wing, v(4.24, 1.91 + 0.39 * p.flutter()), wing_angle, fill);
        c.hairline(&[hinge, wing + dir * 1.], 0.6, mix(fill, accent, 0.74));
    }
    let end = stripe(7.2, 0.);
    c.silhouette(
        &[
            Vec2::ZERO,
            dir * 5.6 - n * 2.8,
            end - n * 2.8,
            end + n * 2.8,
            dir * 5.6 + n * 2.8,
        ],
        fill,
    );
    c.flat(
        &[Vec2::ZERO, dir * 2.9 - n * 1.24, dir * 2.9 + n * 1.24],
        accent,
    );
    c.flat(
        &[
            dir * 5.6 - n * 2.8,
            stripe(5., -2.8),
            stripe(5., 2.8),
            dir * 5.6 + n * 2.8,
        ],
        accent,
    );
    for i in [0.6, 3.7] {
        c.hairline(&[stripe(i, -2.82), stripe(i, 2.82)], 1.46, outline);
    }
    c.hairline(&[stripe(5.38, -2.82), stripe(5.38, 2.82)], 0.85, outline);
    let head = stripe(-4., 0.);
    for side in [-1., 1.] {
        let foot = head - dir * 1.35 + n * side * 3.91;
        c.dot(foot, 1.2, fill);
    }
    c.oval(
        head,
        4.59 + p.press * 0.5,
        4.38 - p.press * 0.67,
        mix(accent, fill, 0.22),
    );
    c.eyes(head - v(0.3, 0.58), 1.85, p, v(-0.3, 0.28));
    c.smile(head + v(-0.42, 1.8), 1.13, p);
    c.nap(hive + v(6., -4.), p);
}

/// The lower edge of the swordfish is the knife. Its tail kicks faster
/// along a cut, and the jaws open to show little saw teeth.
pub(super) fn shark(c: &mut Canvas, p: &Pose, cutting: bool) {
    let Palette {
        fill,
        accent,
        outline,
        ..
    } = c.pal;
    let bite = if cutting { 1. } else { p.tap };
    let swim = (p.m.travel * 0.28 + p.m.now * 7.).sin() * bite;
    let dir = Vec2::angled(-0.94 + 0.21 * p.lag.x + 0.065 * swim);
    let n = -dir.rot90();
    let pt = |x: f32, y: f32| dir * x + n * y;
    let tail = pt(17.2, 0.);
    let flap = p.wag(7.) * 1.66 + swim + 1.6 * p.lag.y;
    c.silhouette(
        &[
            tail - dir * 2.,
            pt(20.6, -4.25 + flap),
            pt(20.2, flap),
            pt(22.3, 4.1 + flap),
        ],
        accent,
    );
    c.silhouette(
        &[pt(9., -3.), pt(16.4, -7.45 + p.breathe()), pt(15., -2.)],
        accent,
    );
    c.silhouette(
        &[
            Vec2::ZERO,
            pt(6.8, -2.),
            pt(10., -4.45),
            pt(13., -4.57),
            pt(18., -0.95),
            pt(18., 1.24),
            pt(13., 4.4),
            pt(9.4, 4.3),
            pt(6., 3.),
        ],
        accent,
    );
    let jaw = 2.72 + 1.22 * bite + 0.46 * swim;
    c.flat(
        &[
            pt(0.8, 0.12),
            pt(9., 0.62),
            pt(14.66, 2.73),
            pt(11., 3.81),
            pt(6., 2.54),
        ],
        fill,
    );
    c.flat(
        &[pt(5.4, 0.76), pt(12.75, 0.55), pt(9., jaw), pt(7.1, 2.15)],
        outline,
    );
    for x in [7.2, 9., 10.8] {
        c.flat(
            &[
                pt(x - 0.7, 0.57),
                pt(x + 0.7, 0.57),
                pt(x, 1.36 + 0.56 * bite),
            ],
            fill,
        );
    }
    c.eye(pt(10.95, -1.7), 1.97, p, -dir * 0.54);
    c.hairline(&[pt(8.6, -3.), pt(12.4, -4.1)], 0.95, outline);
    if cutting {
        let t = (p.m.travel * 0.057 + p.m.now * 2.2).fract();
        c.hairline(&[v(-6., 2.), v(-0.5, 0.)], 1.05, accent);
        c.star(v(-2. - t * 4., -5. * t), 2.46 * (1. - t), fill);
        c.star(v(-1.4, 2.8 + t * 2.), 1.75 * t, accent);
    }
    c.nap(pt(18., 0.) + v(4., -1.7), p);
}

pub(super) fn spider(c: &mut Canvas, p: &Pose) {
    let Palette { fill, accent, .. } = c.pal;
    let spin = 0.4 * p.lag.x + 0.26 * p.wag(3.3) + 0.7 * (1. - ease_out(p.m.enter / 0.45));
    let centre = v(4.75, -6.05) + p.lag * 1.05;
    let catch = 1. - 0.29 * p.press + 0.09 * p.bounce;
    let radius = v(7.34 * catch, 5.74 * catch);
    let mut web = ellipse(centre, radius.x, radius.y, spin);
    web.pop();
    let corner = web
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| a.length_sq().total_cmp(&b.length_sq()))
        .unwrap()
        .0;
    web.rotate_left(corner);
    web.push(web[0]);
    c.line(&web, 1.22, fill);
    c.line(&[web[0], Vec2::ZERO], 1.28, accent);
    c.dot(Vec2::ZERO, 1.16, accent);
    let at = centre + Xf::rotate(spin).apply(radius * 0.68) + v(1.7, -0.4 + p.breathe());
    for s in [-1., 1.] {
        for i in 0..3 {
            let y = i as f32 * 2. - 2.;
            let lift = (p.gait() + i as f32 * 2. + s).sin() * (1. - p.doze);
            let hinge = at + v(s * (5.35 - 0.28 * y), y * 1.72 - 0.95 + lift);
            c.line(&[at + v(0., y), hinge, hinge + v(s, 1.75)], 0.89, accent);
        }
    }
    c.oval(at, 4. + 0.46 * p.press, 4.24 - 0.37 * p.press, accent);
    c.eyes(at - v(0., 0.35), 1.77, p, v(-0.35, 0.4));
    for side in [-1., 1.] {
        c.flat(
            &[
                at + v(0., 1.63),
                at + v(side * 1.7, 1.63),
                at + v(side * 0.9, 3.1),
            ],
            fill,
        );
    }
    c.nap(at + v(4.75, -5.), p);
}
