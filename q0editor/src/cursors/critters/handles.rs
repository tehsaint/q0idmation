//! Creatures with directional silhouettes. The tips always stay on the
//! handle's axis even when the body between them goes quite rubbery.
use super::*;

pub(super) fn octopus(c: &mut Canvas, p: &Pose) {
    let Palette { fill, accent, .. } = c.pal;
    let at = p.lag * 1.15 + v(0., 0.46 * p.breathe());
    for i in 0..4 {
        let dir = Vec2::angled(i as f32 * FRAC_PI_2);
        let across = dir.rot90();
        let wriggle = (p.gait() + i as f32 * 1.5).sin() * (1. - p.doze);
        let reach = 11.4 + 2. * wobble(p.m.enter - i as f32 * 0.044, 18., 7.)
            - 1.5 * p.press
            - 1.6 * dir.dot(p.lag);
        let tip = dir * reach;
        let arm = curve(at, dir * 5.3 + across * wriggle * 2.85, tip - 3.65 * dir);
        c.line(&arm, 1.94, accent);
        c.silhouette(&head(tip, dir, 4.5, 3.5), fill);
    }
    let centre = at - v(0., 0.6);
    c.oval(
        centre,
        4.86 + 0.5 * p.press,
        5.2 - 0.68 * p.press + 0.4 * p.bounce,
        accent,
    );
    c.eyes(centre - v(0., 0.4), 1.86, p, Vec2::ZERO);
    c.dot(
        centre + v(0., 2.2),
        1.14 + p.speed * 0.45,
        mix(accent, fill, 0.45),
    );
    c.spot(centre + v(0., 2.2), 0.48 + 0.3 * p.speed, c.pal.outline);
    c.nap(v(4.7, -6.4), p);
}

/// A two-ended caterpillar. Pulling along its axis stretches the joints
/// and sets the tiny pairs of legs along its belly running.
pub(super) fn stretch(c: &mut Canvas, p: &Pose, kind: CursorKind) {
    let angle = match kind {
        CursorKind::ResizeV => FRAC_PI_2,
        CursorKind::ResizeNwSe => FRAC_PI_4,
        CursorKind::ResizeNeSw => -FRAC_PI_4,
        _ => 0.,
    };
    let along = Vec2::angled(angle).dot(p.lag);
    let corner = matches!(kind, CursorKind::ResizeNwSe | CursorKind::ResizeNeSw);
    let Palette { fill, accent, .. } = c.pal;
    let stretch = 1.4 * p.bounce + along.abs() * 1.7 + p.wag(5.) * 0.65 - p.press * 0.65;
    c.with(Xf::rotate(angle), |c| {
        for sign in [-1., 1.] {
            let length = 12.15 + stretch - sign * along;
            let pos = v(sign * (length - 6.9), 0.);
            let foot = pos
                + v(
                    (p.gait() + sign).cos() * 1.42 * (1. - p.doze),
                    5.12 + 0.88 * (p.gait() + sign).sin() * (1. - p.doze),
                );
            if corner {
                // One diagonal pincer on each end.
                let claw = pos + v(3.05 * sign, 0.);
                c.silhouette(
                    &[
                        claw - v(1.42 * sign, 0.),
                        claw + v(-sign, -4.3),
                        claw + v(4. * sign, 0.),
                        claw + v(-sign, 4.3),
                    ],
                    fill,
                );
                c.flat(
                    &[
                        claw + v(0.13 * sign, -1.45),
                        claw + v(2.55 * sign, 0.),
                        claw + v(0.13 * sign, 1.45),
                    ],
                    accent,
                );
            } else {
                c.line(&[pos, foot, foot + v(sign * 1.39, -0.19)], 1.21, fill);
                c.silhouette(&head(v(length * sign, 0.), v(sign, 0.), 4.8, 4.15), fill);
            }
            c.oval(
                lerp(pos, Vec2::ZERO, 0.05),
                2.45 + stretch * 0.18,
                2.85 - stretch * 0.13,
                accent,
            );
            c.oval(pos * 0.52, 2.22, 3.18, mix(fill, accent, 0.53));
        }
    });
    let bob = 0.57 * p.wag(5.) + 0.77 * p.press;
    let centre = v(0., bob);
    for sign in [-1., 1.] {
        let tip = centre + v(sign * (2.8 + 0.71 * p.wag(5. + sign)), -5.59 + p.lag.y);
        c.line(&[centre, tip], 0.89, accent);
        c.dot(tip, 1.24, fill);
    }
    c.oval(
        centre,
        3.85,
        3.4 - 0.4 * p.press,
        if corner { accent } else { fill },
    );
    c.eyes(centre - v(0., 0.32), 1.44, p, Vec2::ZERO);
    c.smile(centre + v(0., 1.65), 0.92, p);
    c.nap(v(5.8, -3.8), p);
}

/// A small spiny dragon swimming after its own tail. The wedge of its
/// snout reads as the head of a circular arrow.
pub(super) fn dragon(c: &mut Canvas, p: &Pose) {
    let Palette { fill, accent, .. } = c.pal;
    let rolling = p.m.travel * 0.027 + p.m.drift * 0.005;
    let turn = rolling + 0.22 * p.wag(4.2) - 0.95 * (1. - ease_out(p.m.enter / 0.42));
    c.with(Xf::rotate(turn), |c| {
        let r = 7.65 + 0.42 * p.breathe() - 0.64 * p.press;
        let end = 1.46 * PI;
        let start = 0.06 + 0.35 * p.wag(6.) - 0.15 * p.press;
        // Keep the crest clear of the heavy outline around the spine.
        for i in 0..5 {
            let theta = 1.24 + i as f32 * 0.55;
            let dir = Vec2::angled(theta);
            let a = dir * (r + 1.68);
            let flick = (p.gait() - i as f32 * 0.78).sin() * (1. - p.doze);
            let tip = a + dir * (4.55 + 0.6 * flick) + dir.rot90() * (0.63 + flick);
            c.silhouette(
                &[a - dir.rot90() * 2.15, tip, a + dir.rot90() * 2.15],
                accent,
            );
        }
        c.line(&arc(Vec2::ZERO, r, r, start, end, 32), 3.65, fill);
        for i in 0..6 {
            c.spot(Vec2::angled(0.9 + i as f32 * 0.54) * r, 0.91, accent);
        }
        c.dot(Vec2::angled(start) * r, 1.52, accent);
        let face = Vec2::angled(end) * r;
        c.silhouette(
            &[
                face + v(-3., 0.),
                face + v(1.7, -5.),
                face + v(9., 0.),
                face + v(1.7, 4.85),
            ],
            accent,
        );
        // A quick forked tongue darts after the tail on press.
        let lick = p.tap.max(pulse(p.m.enter - 0.12, 0.32));
        if lick > 0.08 {
            let base = face + v(6.21, 0.86);
            let reach = base + v(3.1, 2.3) * lick;
            let tip = reach + v(0.2, 2.8) * lick;
            c.lines(&[
                (
                    &[base, reach, tip, tip + v(1.21, 1.27) * lick],
                    1.03,
                    accent,
                ),
                (&[tip, tip + v(-1.4, 1.) * lick], 1.03, accent),
            ]);
        }
        c.eye(face + v(0.9, -0.32), 2.05, p, v(0.55, 0.38));
        c.spot(face + v(5.2, -0.32), 0.54, c.eye_colours().1);
        c.hairline(
            &curve(
                face + v(2.2, 1.7),
                face + v(3.35, 2.45),
                face + v(5.1, 1.64),
            ),
            0.79,
            c.eye_colours().1,
        );
    });
    c.nap(v(7., -7.5), p);
}

/// Two fish facing opposite ways carry the shear directions.
pub(super) fn shoal(c: &mut Canvas, p: &Pose, vertical: bool) {
    let Palette { fill, accent, .. } = c.pal;
    let turn = if vertical { FRAC_PI_2 } else { 0. };
    let pull = Vec2::angled(turn).dot(p.lag);
    for side in [-1., 1.] {
        let angle = if side < 0. { turn + PI } else { turn };
        c.with(Xf::rotate(angle), |c| {
            let at = v(
                0.94 - 1.7 * pull + 1.23 * p.wag(4.) + p.bounce,
                -3.62 - 0.6 * p.press,
            );
            let kick = p.wag(9.) * 1.05;
            let body = if side > 0. { accent } else { fill };
            let fin = if side > 0. { fill } else { accent };
            c.silhouette(
                &[
                    at + v(-3., 0.),
                    at + v(-9.2, -2.94 + kick),
                    at + v(-8., kick),
                    at + v(-9.2, 2.94 + kick),
                ],
                fin,
            );
            c.silhouette(
                &[
                    at + v(-5.7, 0.),
                    at + v(-2., -2.2),
                    at + v(2., -2.3),
                    at + v(2., -3.92),
                    at + v(8.3, 0.),
                    at + v(2., 3.92),
                    at + v(2., 2.3),
                    at + v(-2., 2.2),
                ],
                body,
            );
            c.eye(at + v(2., -0.22), 1.48, p, v(0.45, 0.));
            c.hairline(
                &[at + v(-1., -1.), at + v(-2.3, 0.), at + v(-1., 1.)],
                1.15,
                fin,
            );
        });
    }
    c.nap(if vertical { v(6., -6.) } else { v(9., -5.) }, p);
}

/// Little roller skates spin with actual distance, including across wraps.
pub(super) fn skater(c: &mut Canvas, p: &Pose) {
    let Palette {
        fill,
        accent,
        outline,
        ..
    } = c.pal;
    let run = -p.lag.x;
    let at = v(run * 0.65, -0.9 + p.breathe() * 0.7 + p.press * 0.8);
    for s in [-1., 1.] {
        let step = (p.m.sweep * 0.21 + s).sin() * p.speed;
        let foot = v(3.3 * s + step, 4.1 + p.breathe() * 0.24);
        c.dot(foot, 1.84, fill);
        c.hairline(
            &[foot, foot + Vec2::angled(p.m.sweep * 0.25) * 1.4],
            1.,
            accent,
        );
        let point = v(s * (11.8 + p.bounce * 1.3 + 0.43 * p.wag(7.)), 0.);
        let col = if s * run > 0.27 { accent } else { fill };
        c.line(
            &[point - v(s * 3.4, 3.65), point, point + v(-s * 3.4, 3.65)],
            2.1,
            col,
        );
    }
    c.oval(at, 5.75, 4.1, accent);
    let ear = at + v(-2.1 - run * 2.75, -3.9 + p.wag(6.) * 0.4);
    c.line(
        &[ear + v(3.1, 1.), ear, ear + v(-1.6 - run, -1.8)],
        1.42,
        fill,
    );
    c.eyes(at + v(run * 1.4, 0.), 1.94, p, v(run, 0.));
    c.hairline(&[at + v(-1., 2.52), at + v(1., 2.52)], 0.96, outline);
    c.nap(at + v(4.4, -5.7), p);
}
