//! A small, editable timing exercise. Everything here is ordinary ink.
use super::*;
use std::f32::consts::{PI, TAU};

pub(super) fn bounce(dark: bool) -> Book {
    let mut book = Book {
        dark,
        fps: 12,
        ..Book::default()
    };
    let [ink, red, gold, ..] = book.swatches();
    let shadow = blend(book.paper(), ink, 0.37);
    for i in 0..20 {
        let mut lines = Vec::new();
        let mut pen = |pen, width, points| lines.push(Arc::new(Line { pen, width, points }));
        // A parabola between impacts. The ball reverses horizontally,
        // rolling back on the second bounce so the last frame loops.
        let t = ((i + 5) % 10) as f32 / 10.;
        let x = if (5..15).contains(&i) {
            490. - 340. * t
        } else {
            150. + 340. * t
        };
        let lift = 4. * t * (1. - t);
        let squash = if t == 0. { 1. } else { 0. };
        let rx = 40. + 13. * squash - 5. * (1. - lift);
        let ry = 38. - 16. * squash + 8. * (1. - lift);
        let center = pos2(x, 299. - ry - lift * 180.);
        let arc = |c: Pos2, w: f32, h: f32, a: f32, sweep: f32, n: usize| {
            (0..=n)
                .map(|j| {
                    let u = a + sweep * j as f32 / n as f32;
                    c + vec2(u.cos() * w, u.sin() * h)
                })
                .collect::<Vec<_>>()
        };
        pen(shadow, 3., vec![pos2(86., 301.), pos2(554., 301.)]);
        pen(
            shadow,
            4.,
            arc(pos2(x, 301.), 48. - lift * 28., 6. - lift * 4., 0., TAU, 36),
        );
        for side in [-1., 1.] {
            if t <= 0.1 || t >= 0.9 {
                let base = if x < 320. { 150. } else { 490. };
                for j in 0..3 {
                    let angle = 0.19 + j as f32 * 0.35;
                    let dir = vec2(side * angle.cos(), -angle.sin());
                    let c = pos2(base, 293.);
                    let reach = if t == 0. { 56. } else { 75. };
                    pen(
                        gold,
                        4.,
                        vec![
                            c + dir * reach,
                            c + dir * (reach + if t == 0. { 17. } else { 6. }),
                        ],
                    );
                }
            }
        }
        pen(red, 7., arc(center, rx, ry, 0., TAU, 64));
        let angle = (x - 320.) / 88.;
        let star = (0..=10)
            .map(|j| {
                let a = angle - PI * 0.5 + j as f32 * TAU / 10.;
                let r = if j % 2 == 0 { 0.6 } else { 0.28 };
                center + vec2(a.cos() * rx * r, a.sin() * ry * r)
            })
            .collect();
        pen(ink, 4.5, star);
        pen(red, 3., arc(center, rx * 0.8, ry * 0.8, 3.65, 0.63, 9));
        book.sheets.push(Sheet {
            lines: Arc::new(lines),
            hold: 1,
        });
    }
    book
}
