//! Stay on one side of the contact point so the raster engine's nib
//! outline and stabilizer string are still useful.
use super::*;

pub(super) fn fox(c: &mut Canvas, p: &Pose) {
    let Palette { fill, accent, .. } = c.pal;
    let (light, dark) = c.eye_colours();
    let angle = -0.82 + 0.17 * p.lag.x + 0.09 * p.bounce;
    let axis = Vec2::angled(angle);
    let n = -axis.rot90();
    let brush = |along: f32, across: f32| axis * along + n * across;
    let bend = 1.36 * p.lag.x + 0.56 * p.wag(5.);
    let spread = 1.55 * p.press + 0.42 * p.tap;
    let root = brush(13., 2.);
    let head = brush(14.5 - 1.7 * p.press, 0.6) + v(0., p.breathe() * 0.7);
    // A fluffy brush tail bends into the stroke. The tuft touching the
    // canvas fans out under pressure, while the pointed end stays put.
    let tuft = [
        Vec2::ZERO,
        brush(3., -1. - spread * 0.5),
        brush(5., -3.3 - spread + bend),
        brush(8., -4. + bend),
        brush(11., -2. + bend),
        root,
        brush(9., 3. + bend),
        brush(6., 3.2 + spread + bend),
        brush(3., 2.2 + spread * 0.5),
    ];
    c.silhouette(&tuft, accent);
    c.flat(
        &[
            tuft[0],
            tuft[1],
            tuft[2],
            brush(4.6, -0.74 + bend),
            brush(7., 0.4 + bend),
            brush(4.5, 1.12 + bend),
            tuft[7],
            tuft[8],
        ],
        fill,
    );
    c.hairline(
        &[brush(1., 0.1), brush(4., 0.5 + bend * 0.5)],
        0.81,
        mix(fill, accent, 0.7),
    );
    for s in [-1., 1.] {
        let ear = head
            + v(
                s * (4.74 + 0.63 * p.wag(6. + s)),
                -6.67 + 1.6 * p.press + p.doze * 2.,
            );
        c.silhouette(
            &[head + v(s * 5., 0.), ear, head + v(s * 0.42, -2.)],
            accent,
        );
        c.flat(
            &[
                head + v(s * 4., -1.),
                lerp(head, ear, 0.78),
                head + v(s * 2., -2.46),
            ],
            fill,
        );
    }
    c.oval(head, 5.22 + 0.41 * p.press, 4.56 - p.press * 0.39, accent);
    c.flat(
        &[
            head + v(-5., 0.),
            head + v(-2.8, 1.6),
            head + v(-0.6, 1.04),
            head + v(2., 1.53),
            head + v(5.05, -0.12),
            head + v(3.68, 2.54),
            head + v(0., 4.45),
            head + v(-3.6, 3.28),
        ],
        light,
    );
    c.eyes(head + v(-0.48, -0.49), 1.67, p, v(-0.32, 0.38));
    c.spot(head + v(-0.68, 1.64), 0.93, dark);
    if p.m.release < 0.32 {
        let t = p.m.release / 0.32;
        c.dot(
            v(2. + 5.4 * t, 0.15 - 3.1 * pulse(t, 1.)),
            1.2 - 0.74 * t,
            accent,
        );
    }
    c.nap(head + v(6., -4.), p);
}

/// Two eraser ears flop at different speeds. Scrubbing rocks the whole
/// block on its lower corner and scatters crumbs behind it.
pub(super) fn bunny(c: &mut Canvas, p: &Pose) {
    let Palette {
        fill,
        accent,
        outline,
        ..
    } = c.pal;
    let rub = (p.m.travel * 0.42).sin() * p.press;
    let angle = -0.83 + 0.15 * rub + 0.14 * p.lag.x + 0.09 * p.bounce;
    let dir = Vec2::angled(angle);
    let n = -dir.rot90();
    let h = 12.2 + p.bounce - 1.42 * p.press;
    let pt = |x: f32, y: f32| dir * y + n * (x + 4.7);
    let head = pt(0., h - 2.25);
    for side in [-1., 1.] {
        let hinge = head + v(side * 1.6, -1.3);
        let flap = 0.36 + 0.18 * p.wag(6. + side) + p.bounce * 0.29 + 0.28 * rub + 0.77 * p.doze;
        let a = -FRAC_PI_2 + (flap * side + 0.41 * p.lag.x);
        let mid = hinge + Vec2::angled(a) * 3.96;
        c.tilt(mid, v(4.52, 1.86), a, fill);
        c.hairline(
            &[
                hinge + Vec2::angled(a) * 1.26,
                hinge + Vec2::angled(a) * 6.65,
            ],
            1.38,
            accent,
        );
    }
    c.silhouette(
        &[
            Vec2::ZERO,
            pt(-4.7, h),
            pt(-3.42, h + 1.27),
            pt(3.38, h + 1.27),
            pt(4.7, h),
            pt(4.7, 0.),
        ],
        fill,
    );
    c.flat(
        &[
            pt(-4.5, 0.36),
            pt(-4.5, 4.35),
            pt(4.37, 4.35),
            pt(4.37, 0.36),
        ],
        mix(accent, fill, 0.3),
    );
    c.hairline(&[pt(-4.63, 4.4), pt(4.65, 4.4)], 0.86, outline);
    c.oval(head, 5.34 + 0.47 * p.press, 4.47 - 0.4 * p.press, fill);
    c.eyes(head - v(0.4, 0.52), 1.64, p, v(-0.5, 0.24));
    c.spot(head + v(-0.71, 1.36), 0.85, accent);
    for side in [-1., 1.] {
        c.spot(head + v(side * 3.1, 1.08), 0.73, mix(accent, fill, 0.5));
    }
    if p.m.held || p.m.release < 0.35 {
        for i in 0..3 {
            let t = (p.m.travel * 0.042 + i as f32 / 3. + p.m.release.min(0.35) * 2.).fract();
            let pos = v(1.8 + t * 6.8, 1.63 + (i as f32 - 1.) * t * 2.);
            c.dot(pos, 0.91 - 0.51 * t, if i % 2 == 1 { fill } else { accent });
        }
    }
    c.nap(head + v(5.4, -4.), p);
}

pub(super) fn snail(c: &mut Canvas, p: &Pose) {
    let Palette {
        fill,
        accent,
        outline,
        ..
    } = c.pal;
    let pace = (p.gait() * 0.6).sin() * (1. - p.doze);
    let squish = 1.23 * p.press + 0.44 * pace;
    let butt = v(14. + 1.3 * pace + 2.25 * p.lag.x, -2. - p.lag.y);
    let head = v(4.63 - 0.67 * p.press, -5.6 + squish + p.breathe());
    let shell = v(11.1 + 0.85 * pace, -7.6 + squish * 0.43);
    // Slime trails along the direction of travel.
    if p.speed > 0.13 || p.m.held {
        let tail = butt + v(3.2, 0.) + p.lag * 4.;
        c.line(
            &curve(butt, lerp(butt, tail, 0.55) + v(0., 1.22 * pace), tail),
            1.23,
            accent,
        );
    }
    c.silhouette(
        &[
            Vec2::ZERO,
            head - v(3.26, 0.),
            head + v(3., -0.6),
            butt + v(3.4, 0.),
            butt + v(-3.4, 2.),
            v(4.5, 0.42),
        ],
        mix(accent, fill, 0.53),
    );
    c.dot(shell, 5.62, accent);
    let coil = (0..=28)
        .map(|i| {
            let t = i as f32 / 28.;
            shell + Vec2::angled(TAU * t * 1.42 - 0.66 * pace + 0.26 * p.press) * (0.42 + t * 3.83)
        })
        .collect::<Vec<_>>();
    c.hairline(&coil, 1.19, fill);
    c.oval(
        head,
        3.8 + 0.42 * p.press,
        3.75 - 0.52 * p.press,
        mix(fill, accent, 0.66),
    );
    for side in [-1., 1.] {
        let tip =
            head + v(
                side * (2.62 + 0.71 * p.wag(6. + side)) - 0.87,
                -6.27 + p.doze * 3.65 + p.lag.y + side * pace,
            ) + p.lag * 1.6;
        c.line(&[head + v(side * 1.68, -1.), tip], 1.25, fill);
        c.dot(tip, 2.31, accent);
        c.eye(tip, 1.83, p, v(-0.17, 0.43));
    }
    c.hairline(
        &curve(
            head + v(-2., 0.36),
            head + v(-0.2, 2.3),
            head + v(1.46, 0.36),
        ),
        0.92,
        outline,
    );
    c.nap(shell + v(4.7, -5.7), p);
}
