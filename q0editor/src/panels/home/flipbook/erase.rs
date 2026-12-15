//! Sweep a circular eraser over the ink. Intersect the whole pointer
//! segment, so a fast mouse cannot skip a thin stroke between events.
use super::*;

struct Sweep {
    a: Pos2,
    b: Pos2,
    r: f32,
    bounds: Rect,
}

impl Sweep {
    // The capsule consists of a strip between the two centres and two
    // disks. Its intersection with a segment is a single interval.
    fn cut(&self, p: Pos2, q: Pos2) -> Option<(f32, f32)> {
        if !self.bounds.intersects(Rect::from_two_pos(p, q)) {
            return None;
        }
        let step = q - p;
        let axis = self.b - self.a;
        let len = axis.length();
        let d2 = step.length_sq();
        let r2 = self.r * self.r;
        if d2 < 1e-8 {
            let t = ((p - self.a).dot(axis) / axis.length_sq().max(1e-8)).clamp(0., 1.);
            return (p.distance_sq(self.a + axis * t) <= r2).then_some((0., 1.));
        }
        let (mut lo, mut hi) = (1.0f32, 0.0f32);
        let mut include = |x: f32, y: f32| {
            if x <= y && y >= 0. && x <= 1. {
                lo = lo.min(x.max(0.));
                hi = hi.max(y.min(1.));
            }
        };
        for center in [self.a, self.b] {
            let t = (center - p).dot(step) / d2;
            let h2 = r2 - (p + step * t).distance_sq(center);
            if h2 >= 0. {
                let dt = (h2 / d2).sqrt();
                include(t - dt, t + dt);
            }
        }
        if len > 1e-4 {
            let dir = axis / len;
            let (mut l, mut h) = (0.0f32, 1.0f32);
            for (unit, min, max) in [(dir, 0., len), (dir.rot90(), -self.r, self.r)] {
                let v = step.dot(unit);
                let s = (p - self.a).dot(unit);
                if v.abs() < 1e-6 {
                    if s < min || s > max {
                        l = 2.;
                        break;
                    }
                } else {
                    let x = (min - s) / v;
                    let y = (max - s) / v;
                    l = l.max(x.min(y));
                    h = h.min(x.max(y));
                }
            }
            include(l, h);
        }
        (lo <= hi).then_some((lo, hi))
    }

    fn split(&self, line: &Line, out: &mut Vec<Arc<Line>>) -> bool {
        let points = &line.points;
        if points.len() == 1 {
            return self.cut(points[0], points[0]).is_some();
        }
        let mut start = 0;
        let mut tip = None;
        let emit = |out: &mut Vec<Arc<Line>>,
                    start: usize,
                    end: usize,
                    tip: Option<Pos2>,
                    tail: Option<Pos2>| {
            let pts: Vec<_> = tip
                .into_iter()
                .chain(points[start..end].iter().copied())
                .chain(tail)
                .collect();
            if !pts.is_empty() {
                out.push(Arc::new(Line {
                    points: pts,
                    width: line.width,
                    pen: line.pen,
                }));
            }
        };
        for (i, pair) in points.windows(2).enumerate() {
            let (a, b) = (pair[0], pair[1]);
            if let Some((lo, hi)) = self.cut(a, b) {
                if lo > 0. {
                    emit(out, start, i + 1, tip, Some(a.lerp(b, lo)));
                }
                tip = (hi < 1.).then(|| a.lerp(b, hi));
                start = i + 1;
            }
        }
        if start == 0 {
            return false;
        }
        if tip.is_some() {
            emit(out, start, points.len(), tip, None);
        }
        true
    }
}

pub(super) fn erase(sheet: &mut Sheet, a: Pos2, b: Pos2, diameter: f32) -> Result<bool, ()> {
    let mut kept = Vec::new();
    let mut last = 0;
    for (i, line) in sheet.lines.iter().enumerate() {
        // Leave room for the round caps on the two new endpoints.
        let r = (diameter + line.width) * 0.5;
        let sweep = Sweep {
            a,
            b,
            r,
            bounds: Rect::from_two_pos(a, b).expand(r),
        };
        let offset = kept.len();
        if sweep.split(line, &mut kept) {
            kept.splice(offset..offset, sheet.lines[last..i].iter().cloned());
            last = i + 1;
            if kept.len() > MAX_LINES {
                return Err(());
            }
        }
    }
    if last == 0 {
        return Ok(false);
    }
    kept.extend_from_slice(&sheet.lines[last..]);
    if kept.len() > MAX_LINES {
        return Err(());
    }
    sheet.lines = Arc::new(kept);
    Ok(true)
}
