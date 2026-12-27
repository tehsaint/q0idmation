//! The second poses one sees on the timeline, in the library and while
//! editing a selection. Keep their action symbols visible throughout a click.
use super::*;

/// A delivery drone and a parcel suspended from its rotor. The hub is the
/// drop point. The cross on the wrapping turns into a ribbon on landing.
pub(super) fn delivery(c: &mut Canvas, p: &Pose) {
    let Palette {
        fill,
        accent,
        outline,
        ..
    } = c.pal;
    let hub = Vec2::ZERO;
    let rotor = (p.m.now * 12.2 + p.m.drift * 0.079).cos() * (1. - p.doze) + p.doze;
    let reach = 1.7 + 4.14 * rotor.abs();
    let tip = v(reach, 0.93 * rotor);
    let bob = 1.07 * p.breathe() + 1.3 * p.bounce - 0.84 * p.press;
    let at = v(3. + 2.5 * p.lag.x + 1.3 * p.wag(4.), 12. + bob);
    for s in [-1., 1.] {
        let corner = at + v(s * 5.5, -4.5);
        c.line(&[hub, corner], 0.92, fill);
        c.tilt(tip * s, v(reach * 0.74, 1.18), 0.13 * rotor, fill);
        let foot = at
            + v(
                3.22 * s,
                5.8 + (p.gait() + s * 1.55).sin() * 0.76 * (1. - p.doze),
            );
        c.line(&[at, foot, foot + v(s, 0.)], 1.41, fill);
    }
    c.dot(hub, 1.55, accent);
    c.with(
        Xf::rotate(-0.16 * p.lag.x + 0.055 * p.wag(4.)).then(Xf::translate(at)),
        |c| {
            c.silhouette(&[v(-6., -4.9), v(6., -4.9), v(6., 5.), v(-6., 5.)], accent);
            c.flat(
                &[v(-1.4, -4.7), v(1.4, -4.7), v(1.4, 4.6), v(-1.4, 4.6)],
                fill,
            );
            c.silhouette(
                &[
                    v(-6.63, -5.14),
                    v(6.63, -5.14),
                    v(6.63, -2.2),
                    v(-6.63, -2.2),
                ],
                fill,
            );
            c.hairline(&[v(-1.4, -3.66), v(1.4, -3.66)], 1.86, accent);
            c.eyes(v(0., 0.35), 2.18, p, v(0., 0.47));
            c.hairline(&[v(-0.67, 3.26), v(0.67, 3.26)], 0.98, outline);
        },
    );
}

/// The diamond stays in the middle of the wings so a frame drag is easy
/// to spot against the small timeline cells.
pub(super) fn bat(c: &mut Canvas, p: &Pose) {
    let Palette { fill, accent, .. } = c.pal;
    for s in [-1., 1.] {
        let beat = p.flutter() * 3.12 + p.lag.y * 1.41 + s * p.lag.x;
        let extent = 12.7 - 2.41 * p.doze - 1.2 * p.press;
        let wing = |x: f32, y: f32| v(s * x, y);
        c.silhouette(
            &[
                wing(3., -1.36),
                wing(7.8, -5.21 + beat * 0.52),
                wing(extent, -5.73 + beat),
                wing(extent - 1.29, -1.48 + beat),
                wing(extent - 0.65, 1.62 + beat),
                wing(extent - 2.72, 0.87 + beat * 0.7),
                wing(7.2, 3.36 + beat * 0.41),
                wing(4.85, 2.18),
                wing(3., 3.52),
            ],
            fill,
        );
        c.hairline(
            &[
                wing(5.64, -0.67),
                wing(8.46, -2.63 + beat * 0.59),
                wing(extent - 1.14, -4.95 + beat),
            ],
            0.89,
            accent,
        );
        c.silhouette(
            &[
                wing(0.8, -2.7),
                wing(4.7, -6.35 + 1.25 * p.doze),
                wing(4., -0.28),
            ],
            accent,
        );
    }
    let w = 6.65 + 0.46 * p.press;
    let h = 7.18 + 0.43 * p.breathe() - p.press;
    c.silhouette(&[v(0., -h), v(w, 0.), v(0., h), v(-w, 0.)], accent);
    c.eyes(v(0., -0.53), 2., p, v(-p.lag.x, 0.));
    for s in [-1., 1.] {
        c.flat(&[v(s * 0.42, 2.), v(s * 1.91, 2.), v(s * 1.1, 3.73)], fill);
    }
    c.nap(v(7., -6.), p);
}

/// Two chain links with noses. They share a heart when attached, and
/// recoil from the little spark between them when detached.
pub(super) fn friends(c: &mut Canvas, p: &Pose, joined: bool) {
    let Palette { fill, accent, .. } = c.pal;
    let axis = Vec2::angled(-FRAC_PI_4 + 0.076 * p.wag(4.) + 0.15 * p.lag.x);
    let side = -axis.rot90();
    let gap = if joined {
        0.5 - 0.5 * p.bounce
    } else {
        5.7 + 1.73 * p.bounce + 0.47 * p.wag(5.)
    };
    let a = axis * 3.03;
    let b = a + axis * (11. + gap);
    for (s, from, colour) in [(1., a, fill), (-1., b, accent)] {
        if joined {
            let mut link = arc(Vec2::ZERO, 5.42, 3., 0., TAU, 24);
            let centre = from + axis * s * 2.93;
            for pt in &mut link {
                *pt = centre + axis * pt.x + side * pt.y;
            }
            c.line(&link, 1.73, colour);
        } else {
            // Leave real space between the broken ends at the smallest size.
            for hand in [-1., 1.] {
                let end = from
                    + axis * s * (4.59 - 0.5 * p.bounce)
                    + side * hand * (2.21 + 0.29 * p.wag(6.));
                c.line(&[from, end, end + side * hand * 1.1], 1.23, colour);
            }
        }
    }
    for (s, at, colour) in [(1., a, fill), (-1., b, accent)] {
        c.oval(at, 3.82, 3.63, colour);
        c.eyes(at - v(0., 0.38), 1.56, p, s * axis);
        let mouth = at + v(0., 1.51);
        if joined {
            c.smile(mouth, 0.93, p);
        } else {
            c.spot(mouth, 0.76 + 0.23 * p.bounce, c.eye_colours().1);
        }
    }
    let centre = (a + b) * 0.5;
    if joined {
        let h = centre + v(-2.84, -3.53 - p.breathe() * 0.79);
        let r = 2.28 + 0.31 * p.wag(7.) + 0.26 * p.tap;
        c.silhouette(
            &[
                h + v(0., r),
                h + v(-r, -0.13),
                h + v(-r, -1.63),
                h + v(-0.87, -2.26),
                h + v(0., -1.32),
                h + v(1., -2.26),
                h + v(r, -1.74),
                h + v(r, 0.),
            ],
            accent,
        );
    } else {
        c.line(&[centre - side * 3.48, centre + side * 3.48], 1.27, accent);
        c.star(centre, 1.7 + 1.12 * p.bounce + 0.5 * p.wag(7.), fill);
    }
    c.nap(b + v(3.8, -3.7), p);
}

pub(super) fn selection(c: &mut Canvas, p: &Pose, add: bool) {
    let Palette { fill, accent, .. } = c.pal;
    let at = v(6.55, 7.76) + p.lag * 1.42 - v(0., 0.89 * p.press);
    let badge = at + v(5.61, 6.84) + v(0.7 * p.wag(5.), 0.61 * p.breathe() - 1.37 * p.bounce);
    // The helpers are siblings of the ordinary pointer. One has floppy
    // ears, the other has little horns and a permanent scowl.
    for s in [-1., 1.] {
        if add {
            let base = at + v(1. + 2.1 * s, -3.3);
            let angle = -1.17 + 0.36 * s + 0.16 * p.wag(6. + s) + 0.23 * p.lag.x;
            c.tilt(base + Vec2::angled(angle) * 2.1, v(3.68, 1.41), angle, fill);
        } else {
            c.silhouette(
                &[
                    at + v(s * 1.1, -3.66),
                    at + v(s * 5.41, -6.31 + p.wag(4.)),
                    at + v(s * 4.79, -0.81),
                ],
                accent,
            );
        }
    }
    pointers::drop_body(
        c,
        at,
        5.27 + 0.35 * p.breathe(),
        if add { accent } else { fill },
    );
    c.eyes(at - v(0.41, 0.81), 1.67, p, v(0.27, 0.34));
    if add {
        c.smile(at + v(-0.48, 1.31), 1.08, p);
    } else {
        for s in [-1., 1.] {
            c.hairline(
                &[at + v(-0.4, -1.66), at + v(3.17 * s, -3.22)],
                1.14,
                c.pal.outline,
            );
        }
    }
    let centre = Vec2::ZERO;
    c.with(
        Xf::rotate(if add {
            -FRAC_PI_2 * (1. - ease_out(p.m.enter / 0.34))
        } else {
            0.
        })
        .then(Xf::translate(badge)),
        |c| {
            c.dot(centre, 4.63 + p.tap * 0.35, accent);
            c.hairline(&[v(-3., 0.), v(3., 0.)], 1.91, fill);
            if add {
                c.hairline(&[v(0., -3.), v(0., 3.)], 1.91, fill);
            }
        },
    );
    for s in [-1., 1.] {
        c.dot(badge + v(s * 4.42, -1.44 + p.breathe()), 1.26, fill);
    }
    c.nap(at + v(6.3, -4.32), p);
}

/// On Alt-drag a tiny sibling buds off the back of the pointer.
pub(super) fn twins(c: &mut Canvas, p: &Pose) {
    let Palette { fill, accent, .. } = c.pal;
    let split = 0.26 + 0.74 * ease_back(p.m.enter / 0.46);
    let lead = v(5.83, 7.05) + 1.43 * p.lag;
    let other =
        lead + v(6.15 + 0.54 * p.wag(6.), 7.26 + p.breathe() - p.bounce) * split + 1.22 * p.lag;
    c.with(Xf::translate(other - v(5.2, 5.2)), |c| {
        pointers::drop_body(c, v(5.2, 5.2), 4.94, accent);
        c.eyes(v(5.1, 4.93), 1.64, p, -p.look);
        c.smile(v(5.1, 7.24), 0.96, p);
    });
    pointers::drop_body(c, lead, 5.14, fill);
    c.eyes(lead - v(0.13, 0.55), 1.78, p, v(0.36, 0.5));
    c.smile(lead + v(0., 1.63), 0.94, p);
    let badge = other + v(4., -4.15);
    c.lines(&[
        (&[badge - v(2., 0.), badge + v(2., 0.)], 1.36, fill),
        (&[badge - v(0., 2.), badge + v(0., 2.)], 1.36, fill),
    ]);
    c.nap(other + v(4., -9.), p);
}

/// A moon in orbit around the actual transform anchor. Keep the centre
/// deliberately small and independent of the orbit.
pub(super) fn orbit(c: &mut Canvas, p: &Pose) {
    let Palette { fill, accent, .. } = c.pal;
    let zero = Vec2::ZERO;
    let turn = p.m.now * 0.93 + p.m.travel * 0.025 + 0.64 * (1. - ease_out(p.m.enter / 0.52));
    let radius = 7.76 + 0.59 * p.breathe() - 0.77 * p.press;
    let orbit = arc(zero, radius, radius, 0., TAU, 32);
    c.line(&orbit, 1.33, fill);
    for i in 0..4 {
        let d = Vec2::angled(i as f32 * FRAC_PI_2);
        c.line(&[d * (radius - 0.56), d * (radius + 2.38)], 1.32, accent);
    }
    c.dot(zero, 2.17, accent);
    c.spot(zero, 0.92, fill);
    let at = Vec2::angled(turn) * radius;
    c.oval(at, 4.41, 3.99, accent);
    c.eyes(at - v(0., 0.27), 1.63, p, -at.normalized() * 0.64);
    c.smile(at + v(0., 1.85), 1.18, p);
    c.dot(-at, 1.6, accent);
    c.nap(v(6., -7.), p);
}

/// The magnet catches a spark between its spring-loaded jaws.
pub(super) fn magnet(c: &mut Canvas, p: &Pose) {
    let Palette { fill, accent, .. } = c.pal;
    let close = ease_back(p.m.enter / 0.31);
    let gap = 4.6 - 1.02 * close - 0.37 * p.tap;
    let at = v(6.73, -6.73) + p.lag;
    let angle = -FRAC_PI_4 + p.wag(5.) * 0.07;
    let axis = Vec2::angled(angle);
    let n = -axis.rot90();
    let mut bow = arc(Vec2::ZERO, 5., 5., -FRAC_PI_2, FRAC_PI_2, 16);
    for pt in &mut bow {
        *pt = at + axis * pt.x + n * pt.y;
    }
    let reach = 3.7 - 2.26 * close;
    bow.insert(0, axis * reach - n * gap);
    bow.push(axis * reach + n * gap);
    c.line(&bow, 3.67, accent);
    for s in [-1., 1.] {
        let end = axis * reach + s * gap * n;
        c.hairline(&[end - axis * 0.96, end + axis * 2.1], 3.61, fill);
    }
    let head = at + axis * 3.75;
    c.oval(head, 4.71, 4.26, accent);
    c.eyes(head - v(0., 0.53), 1.91, p, -axis * 0.5);
    c.smile(head + v(0., 1.94), 1.14, p);
    c.dot(Vec2::ZERO, 1.03, accent);
    c.star(
        Vec2::ZERO,
        1.8 + 1.79 * pulse(p.m.enter, 0.4) + 0.43 * p.wag(8.),
        fill,
    );
    c.nap(head + v(5., -4.), p);
}

/// A grumpy padlock with a pair of floppy ears. Trying to draw rattles
/// the shackle and wakes the watchdog.
pub(super) fn watchdog(c: &mut Canvas, p: &Pose) {
    let Palette {
        fill,
        accent,
        outline,
        ..
    } = c.pal;
    let shake = wobble(p.m.pressed, 54., 7.);
    let at = v(
        7.2 + 1.42 * shake,
        11.65 + p.breathe() * 0.76 + 0.5 * p.press,
    ) + p.lag * 0.74;
    c.silhouette(&[Vec2::ZERO, at + v(0., -3.2), at + v(-5.9, 1.1)], fill);
    let shackle = at
        + v(
            0.52 * shake,
            -5.4 - 1.88 * (1. - ease_out(p.m.enter / 0.29)),
        );
    let mut hoop = arc(shackle, 4., 4., PI, TAU, 14);
    hoop.insert(0, at + v(-4., -2.));
    hoop.push(at + v(4., -2.));
    c.line(&hoop, 2.21, fill);
    for s in [-1., 1.] {
        c.tilt(
            at + v(s * 6.33, -1.88 + 0.56 * p.wag(5.)),
            v(2.2, 3.32),
            0.39 * s + 0.27 * shake,
            fill,
        );
    }
    c.silhouette(
        &[
            at + v(-6.11, -4.7),
            at + v(6.11, -4.7),
            at + v(6.11, 3.57),
            at + v(4.6, 5.46),
            at + v(-4.6, 5.46),
            at + v(-6.11, 3.57),
        ],
        accent,
    );
    c.eyes(at - v(0., 1.52), 2.02, p, v(-0.3, -0.1));
    for s in [-1., 1.] {
        let brow = at + v(0., -2.5 + 0.51 * p.tap);
        c.hairline(&[brow, brow + v(4.26 * s, -1.56)], 1.35, outline);
        c.patch(at + v(s * 1.61, 1.71), 2.18, 1.52, fill);
    }
    c.spot(at + v(0., 1.14), 1.2, outline);
    c.flat(
        &[at + v(0., 0.95), at + v(-1.46, 4.5), at + v(1.46, 4.5)],
        outline,
    );
    c.nap(at + v(6.6, -6.9), p);
}
