//! The familiar drop, the two paws and the big eye live here alongside
//! the button frog, the little path kite and the bookworm.
use super::*;

/// Rounded at the back, tangent all the way to the tip. Clamp the trailing
/// end so a sharp turn can't pull the tip inside the circle.
pub(super) fn drop_body(c: &mut Canvas, centre: Vec2, r: f32, colour: Color32) {
    let toward_tip = (-centre.y).atan2(-centre.x);
    let spread = (r / centre.length().max(r + 0.1)).acos();
    let mut body = vec![Vec2::ZERO];
    body.extend(arc(
        centre,
        r,
        r,
        toward_tip + spread,
        toward_tip + TAU - spread,
        24,
    ));
    c.silhouette(&body, colour);
    let sheen = arc(centre, r * 0.76, r * 0.76, PI * 1.07, PI * 1.39, 5);
    c.hairline(&sheen, 0.8, mix(colour, c.eye_colours().0, 0.6));
}

pub(super) fn jelly(c: &mut Canvas, p: &Pose) {
    let mut centre =
        v(6.7, 7.8) * (1. - 0.17 * p.press) + p.lag * 2.9 + v(0., p.breathe() * 0.32 - p.bounce);
    let r = 5.65 + p.breathe() * 0.45 + 0.46 * p.press;
    centre *= ((r + 1.45) / centre.length()).max(1.);
    drop_body(c, centre, r, c.pal.accent);
    let at = centre - centre.normalized() * 0.45;
    c.eyes(at - v(0., 0.38), 1.64, p, -centre.normalized() * 0.48);
    c.smile(at + v(0., 1.93), 1.18, p);
    c.nap(centre + v(3.6, -6.2), p);
}

/// A little flying diamond. The tail is an actual Bezier handle.
pub(super) fn kite(c: &mut Canvas, p: &Pose) {
    let Palette {
        fill,
        accent,
        outline,
        ..
    } = c.pal;
    let centre = v(6., 7.) + p.lag * 1.3 + v(0., 0.4 * p.wag(5.) - p.press);
    let tail = centre + v(2.6 + 1.3 * p.wag(5.), 6.6 + p.bounce);
    let arm = Vec2::angled(-0.35 + p.wag(4.) * 0.25 + p.lag.x * 0.6 + 0.5 * p.press)
        * (4.6 + 1.8 * p.press + 0.8 * p.bounce);
    c.line(&[centre, tail], 1., accent);
    c.line(&[tail - arm, tail + arm], 0.85, fill);
    for pt in [tail - arm, tail + arm] {
        c.dot(pt, 1.1, accent);
    }
    c.silhouette(
        &[
            tail - v(1.7, 1.7),
            tail + v(1.7, -1.7),
            tail + v(1.7, 1.7),
            tail + v(-1.7, 1.7),
        ],
        if p.m.held { accent } else { fill },
    );
    let flap = p.flutter();
    c.silhouette(
        &[
            Vec2::ZERO,
            centre + v(4., -3.),
            centre + v(7., -4.5 + flap),
            centre + v(5., 1.),
            centre + v(-0.5, 5.),
            centre + v(-5., 2.),
            centre + v(-5.6, -0.5),
        ],
        fill,
    );
    c.flat(
        &[v(1.5, 1.3), centre + v(-2.8, -1.7), centre + v(-3., 0.4)],
        accent,
    );
    c.eyes(centre, 1.64, p, v(-0.14, -0.25));
    c.hairline(
        &[centre + v(-0.7, 2.2), centre + v(0.8, 2.2)],
        0.85,
        outline,
    );
    c.nap(centre + v(4.8, -4.8), p);
}

/// The frog springs up to a button and sticks to it by its tongue.
pub(super) fn frog(c: &mut Canvas, p: &Pose) {
    let Palette { fill, accent, .. } = c.pal;
    let hop = p.wag(5.8).abs() * (1. - p.press);
    let at = v(6.5, 10.7 - 1.86 * hop + 1.6 * p.press - 1.6 * p.bounce) + p.lag * 1.24;
    let stretch = hop - 1.3 * p.press;
    for s in [-1., 1.] {
        let heel = at + v(s * (5.7 - stretch), 2.6 + 1.3 * stretch);
        let toe = heel + v(1.7 * s, 1.3 + 0.75 * stretch);
        c.line(
            &[at + v(s * 3., 2.), heel - v(0., 1.45), heel, toe],
            1.65,
            accent,
        );
        c.dot(toe, 1., fill);
    }
    c.oval(at, 6.6 - stretch * 0.45, 4.65 + stretch * 0.58, accent);
    c.patch(
        at + v(0., 1.2),
        5.3 - stretch * 0.26,
        2.8 + stretch * 0.35,
        mix(fill, accent, 0.14),
    );
    for s in [-1., 1.] {
        let eye = at + v(3.31 * s, -3.2 - stretch * 0.65 + p.lag.y * s * 0.5);
        c.dot(eye, 2.58, accent);
        c.eye(eye, 1.85, p, v(-0.24, -0.55));
    }
    let mouth = at + v(-0.3, 0.66);
    c.hairline(
        &curve(
            mouth - v(3., 0.6),
            mouth + v(0., 2.15),
            mouth + v(3.6, -0.45),
        ),
        1.04,
        c.eye_colours().1,
    );
    let tongue = curve(
        mouth + v(-2.32, 0.37),
        v(-4.1 + 1.2 * p.wag(7.) + p.lag.x, 8.5),
        Vec2::ZERO,
    );
    c.line(&tongue, 1.22 + 0.8 * p.tap, mix(accent, fill, 0.46));
    c.dot(Vec2::ZERO, 1.16 + 0.7 * p.tap, fill);
    if p.m.release < 0.38 {
        let t = p.m.release / 0.38;
        let heart = at + v(6.6 + 2.2 * t, -3.8 - 5. * t);
        c.with(
            Xf::scale(pulse(t, 1.), pulse(t, 1.)).then(Xf::translate(heart)),
            |c| {
                c.silhouette(
                    &[
                        v(0., 2.2),
                        v(-2.1, 0.),
                        v(-2., -1.5),
                        v(-1., -2.),
                        v(0., -1.),
                        v(1., -2.),
                        v(2., -1.5),
                        v(2.1, 0.),
                    ],
                    accent,
                );
            },
        );
    }
    c.nap(at + v(5.5, -6.7), p);
}

/// A bookworm perched on a straight caret. Keep the typing line still.
pub(super) fn bookworm(c: &mut Canvas, p: &Pose) {
    let Palette {
        fill,
        accent,
        outline,
        ..
    } = c.pal;
    let h = 7.8 + 1.7 * p.bounce - 1.2 * p.press;
    let head = v(p.wag(4.) * 0.85 + p.lag.x, -h + 0.5 * p.doze);
    let tail = h - p.breathe() * 0.4;
    c.lines(&[
        (&[v(0., -h), v(0., tail)], 1.85, fill),
        (
            &[v(-4., tail + 0.6), v(0., tail), v(4., tail + 0.6)],
            1.55,
            fill,
        ),
    ]);
    for i in 0..4 {
        let y = i as f32 * 3.35 - 3.2;
        c.hairline(&[v(-1., y), v(1., y)], 1.64, accent);
    }
    for side in [-1., 1.] {
        let tip = head
            + v(
                side * (3.7 + p.wag(5.) * 0.5),
                -3.8 + p.lag.y + 0.86 * p.press,
            );
        c.line(&[head + v(side, 0.), tip], 0.84, fill);
        c.dot(tip, 1.05, accent);
    }
    c.oval(head, 4.3 + 0.67 * p.press, 3.44 - 0.68 * p.press, accent);
    c.eyes(head - v(0., 0.34), 1.84, p, v(0., 0.46));
    c.hairline(&[head + v(-1., 2.1), head + v(1., 2.1)], 0.8, outline);
    c.nap(head + v(5.4, -1.6), p);
}

pub(super) fn paw(c: &mut Canvas, p: &Pose, holding: bool) {
    let Palette {
        fill,
        accent,
        outline,
        ..
    } = c.pal;
    let curl = if holding {
        0.86 + 0.2 * p.tap
    } else {
        p.press * 0.32
    };
    let pad = v(0., 2. + p.breathe() * 0.4);
    let beans = mix(accent, fill, 0.28);
    let width = 5.4 - 0.5 * curl;
    c.oval(pad, width, 4.3 - curl * 0.4, fill);
    c.patch(pad + v(0., 0.3), 2.8, 2.1, beans);
    c.patch(pad - v(0., 0.7), 1.76, 1.7, beans);
    for (i, x) in [-5.25_f32, -1.87, 1.87, 5.25].into_iter().enumerate() {
        let fan = wobble(p.m.enter - i as f32 * 0.045, 18., 8.);
        let wave = (p.gait() + i as f32 * 1.35).sin() * (0.39 + 0.52 * p.speed) * (1. - p.doze);
        let y = if x.abs() > 3. { -2.25 } else { -4.4 };
        let at = v(
            x * (1. - curl * 0.3 + fan * 0.14),
            y + wave + curl * 3.25 - fan * 1.25,
        );
        if holding {
            let claw = at + v(-x * 0.11, -4.6 + 0.4 * p.wag(7.));
            c.silhouette(&[at - v(1.62, 0.), claw, at + v(1.62, 0.)], fill);
        }
        c.oval(at, 1.88, 2.32 - 0.36 * curl, fill);
        if holding {
            c.hairline(&[at + v(-0.74, 0.2), at + v(0.74, 0.2)], 0.75, outline);
        } else {
            c.patch(at + v(0., 0.16), 1.04, 1.36, beans);
        }
    }
    c.nap(v(5., -5.6), p);
}

pub(super) fn peeper(c: &mut Canvas, p: &Pose) {
    let Palette {
        fill,
        accent,
        outline,
        ..
    } = c.pal;
    let r = 5.55;
    let height = (r * (1. - 0.94 * p.lid) * (1. - p.tap * 0.6)).max(0.55);
    let twist = (1. - ease_out(p.m.enter / 0.36)) * FRAC_PI_2;
    for i in 0..4 {
        let dir = Vec2::angled(twist + i as f32 * FRAC_PI_2);
        c.line(
            &[dir * (r + 1.55), dir * (r + 3.9 + p.bounce - p.press)],
            1.25,
            fill,
        );
    }
    if height < 1.2 {
        c.line(&[v(-r + 0.65, 0.), v(r - 0.65, 0.)], 1.2, fill);
    } else {
        c.oval(Vec2::ZERO, r, height, fill);
    }
    if p.lid < 0.8 {
        let iris = v(p.look.x * 1.72, p.look.y * height * 0.3);
        let size = 2.98 + 0.48 * p.wag(3.) - 0.7 * p.speed;
        c.patch(iris, size, size * height / r, accent);
        c.patch(iris, 1.59, 1.59 * height / r, outline);
        c.spot(iris - v(0.65, 0.57), 0.57, fill);
    }
    c.nap(v(5.8, -5.65), p);
}
