use super::*;
use q0s_format::geom::{CapShape, JoinShape};

fn solid(out: &mut String, c: Rgba) {
    write!(
        out,
        r#"<SolidColor color="{}" alpha="{}"/>"#,
        hex(c),
        f32::from(c.a) / 255.
    )
    .unwrap();
}

fn gradient(out: &mut String, g: &GradientFill, field: Affine) {
    let tag = match g.kind {
        GradientKind::Linear => "LinearGradient",
        GradientKind::Radial => "RadialGradient",
    };
    write!(out, "<{tag}>").unwrap();
    let local = Affine::compose(field, g.transform);
    matrix(
        out,
        Affine::compose(local, Affine::from_uniform_scale(20. / 16384.)),
    );
    for p in &g.stops {
        write!(
            out,
            r#"<GradientEntry color="{}" alpha="{}" ratio="{}"/>"#,
            hex(p.color),
            f32::from(p.color.a) / 255.,
            p.position
        )
        .unwrap();
    }
    write!(out, "</{tag}>").unwrap();
}

// Animate represents a fill by the side of every edge that it occupies.
// The editor fills with nonzero winding. Nested contours with the same
// winding share paint on both sides. Only a return to zero opens a hole.
fn fill_sides(paths: &[Path]) -> Vec<u8> {
    let polygons: Vec<_> = paths
        .iter()
        .map(|path| {
            let poly = if path.closed {
                q0s_format::geom::flatten_path_within(path, 0.02, 64)
            } else {
                Vec::new()
            };
            let mut bounds = [
                f32::INFINITY,
                f32::INFINITY,
                f32::NEG_INFINITY,
                f32::NEG_INFINITY,
            ];
            for p in &poly {
                bounds[0] = bounds[0].min(p.x);
                bounds[1] = bounds[1].min(p.y);
                bounds[2] = bounds[2].max(p.x);
                bounds[3] = bounds[3].max(p.y);
            }
            (poly, bounds)
        })
        .collect();
    polygons
        .iter()
        .enumerate()
        .map(|(i, (poly, bounds))| {
            let Some(p) = poly.first() else { return 0 };
            let area: f64 = poly
                .windows(2)
                .map(|pair| {
                    f64::from(pair[0].x) * f64::from(pair[1].y)
                        - f64::from(pair[0].y) * f64::from(pair[1].x)
                })
                .sum();
            let mut outside = 0i32;
            for (j, (other, bb)) in polygons.iter().enumerate() {
                if i == j
                    || bb[0] > bounds[0]
                    || bb[1] > bounds[1]
                    || bb[2] < bounds[2]
                    || bb[3] < bounds[3]
                    || bb == bounds
                {
                    continue;
                }
                for pair in other.windows(2) {
                    let (a, b) = (pair[0], pair[1]);
                    if (a.y > p.y) != (b.y > p.y)
                        && p.x < a.x + (p.y - a.y) * (b.x - a.x) / (b.y - a.y)
                    {
                        outside += if b.y > a.y { 1 } else { -1 };
                    }
                }
            }
            if outside == 0 {
                u8::from(area >= 0.)
            } else if outside + if area >= 0. { 1 } else { -1 } == 0 {
                u8::from(area < 0.)
            } else {
                2
            }
        })
        .collect()
}

fn point(out: &mut String, p: Vec2) {
    // Half-twip grid keeps shared ends identical and avoids scientific notation.
    write!(
        out,
        "{} {}",
        (p.x * 40.).round() * 0.5,
        (p.y * 40.).round() * 0.5
    )
    .unwrap();
}

// Animate starts each edge with its own move, even when two consecutive
// segments share an endpoint. This also applies to subdivided cubics.
fn start_segment(out: &mut String, p: Vec2) {
    out.push('!');
    point(out, p);
}

fn mid(a: Vec2, b: Vec2) -> Vec2 {
    Vec2::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5)
}

// Inverse degree elevation gives two estimates of a quadratic's control.
// Subdivide a genuine cubic until both estimates agree within 0.1 px,
// bounding the approximation error to under 0.01 px before quantization.
fn curve(out: &mut String, a: Vec2, b: Vec2, c: Vec2, d: Vec2, depth: u8) {
    let q = Vec2::new(1.5 * b.x - 0.5 * a.x, 1.5 * b.y - 0.5 * a.y);
    let r = Vec2::new(1.5 * c.x - 0.5 * d.x, 1.5 * c.y - 0.5 * d.y);
    if depth >= 10 || (q.x - r.x).hypot(q.y - r.y) <= 0.1 {
        start_segment(out, a);
        out.push('[');
        point(out, mid(q, r));
        out.push(' ');
        point(out, d);
    } else {
        let ab = mid(a, b);
        let bc = mid(b, c);
        let cd = mid(c, d);
        let abc = mid(ab, bc);
        let bcd = mid(bc, cd);
        let m = mid(abc, bcd);
        curve(out, a, ab, abc, m, depth + 1);
        curve(out, m, bcd, cd, d, depth + 1);
    }
}

pub(super) fn write(
    out: &mut String,
    v: &VectorAsset,
    appearance: Option<&VectorAppearance>,
    transform: Affine,
    object: bool,
) {
    if object {
        out.push_str(r#"<DOMShape isDrawingObject="true">"#)
    } else {
        out.push_str("<DOMShape>")
    }
    matrix(out, transform);
    if let Some(fill) = v.fill {
        out.push_str(r#"<fills><FillStyle index="1">"#);
        if let Some((g, field)) =
            appearance.and_then(|a| a.fill_gradient.as_ref().map(|g| (g, a.field_transform)))
        {
            gradient(out, g, field);
        } else {
            solid(out, fill)
        }
        out.push_str("</FillStyle></fills>");
    }
    if let Some(stroke) = v.stroke {
        let caps = match stroke.cap {
            CapShape::Round => "round",
            CapShape::Square => "square",
            CapShape::Butt => "none",
        };
        let joints = match stroke.join {
            JoinShape::Round => "round",
            JoinShape::Miter => "miter",
            JoinShape::Bevel => "bevel",
        };
        // The XFL default is "none", which makes even enlarged symbols
        // render with a fixed-width outline. Only hairlines should do that.
        let scale = if stroke.width == 0. { "none" } else { "normal" };
        write!(out,r#"<strokes><StrokeStyle index="1"><SolidStroke scaleMode="{scale}" weight="{}" caps="{caps}" joints="{joints}"><fill>"#,stroke.width).unwrap();
        solid(out, stroke.color);
        out.push_str("</fill></SolidStroke></StrokeStyle></strokes>");
    }
    out.push_str("<edges>");
    let sides = v.fill.map(|_| fill_sides(&v.paths));
    for (i, path) in v.paths.iter().enumerate() {
        let anchors = &path.anchors;
        if anchors.len() < 2 || (v.stroke.is_none() && (!path.closed || v.fill.is_none())) {
            continue;
        }
        out.push_str("<Edge");
        if let Some(sides) = &sides {
            if path.closed {
                if sides[i] == 2 {
                    out.push_str(r#" fillStyle0="1" fillStyle1="1""#);
                } else {
                    write!(out, r#" fillStyle{}="1""#, sides[i]).unwrap();
                }
            }
        }
        if v.stroke.is_some() {
            out.push_str(r#" strokeStyle="1""#)
        }
        out.push_str(r#" edges=""#);
        let count = anchors.len() - 1 + usize::from(path.closed);
        for j in 0..count {
            let a = &anchors[j];
            let b = &anchors[(j + 1) % anchors.len()];
            if a.out_handle.is_none() && b.in_handle.is_none() {
                start_segment(out, a.point);
                out.push('|');
                point(out, b.point);
            } else {
                curve(
                    out,
                    a.point,
                    a.out_handle.unwrap_or(a.point),
                    b.in_handle.unwrap_or(b.point),
                    b.point,
                    0,
                );
            }
        }
        out.push_str(r#""/>"#);
    }
    out.push_str("</edges></DOMShape>");
}

pub(super) fn text(out: &mut String, source: &str, fill: Rgba, m: Affine) -> bool {
    let Some((text, size, font)) = text_source(source) else {
        return false;
    };
    let width = (text.lines().map(|s| s.chars().count()).max().unwrap_or(1) as f32 * size).max(1.);
    let height = text.lines().count().max(1) as f32 * size * 1.25;
    write!(out,r#"<DOMStaticText width="{width}" height="{height}" autoExpand="true" isSelectable="false">"#).unwrap();
    matrix(out, m);
    write!(out,r#"<textRuns><DOMTextRun><characters>{}</characters><textAttrs><DOMTextAttrs face="{}" size="{size}" bitmapSize="{}" fillColor="{}" alpha="{}"/></textAttrs></DOMTextRun></textRuns></DOMStaticText>"#,xml(&text),xml(&font),(size*20.).round(),hex(fill),f32::from(fill.a)/255.).unwrap();
    true
}

fn text_source(source: &str) -> Option<(String, f32, String)> {
    if let Some(json) = source.strip_prefix("\u{1f}q0text:2:") {
        let v: serde_json::Value = serde_json::from_str(json).ok()?;
        let size = v["size"].as_f64()? as f32;
        if !(8.0..=512.0).contains(&size) {
            return None;
        }
        Some((v["text"].as_str()?.into(), size, v["font"].as_str()?.into()))
    } else {
        let (size, encoded) = source.strip_prefix("\u{1f}q0text:1:")?.split_once(':')?;
        if !encoded.is_ascii() || encoded.len() % 2 != 0 {
            return None;
        }
        let bytes = (0..encoded.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&encoded[i..i + 2], 16))
            .collect::<Result<Vec<_>, _>>()
            .ok()?;
        Some((
            String::from_utf8(bytes).ok()?,
            f32::from(size.parse::<u16>().ok()?),
            "Arial".into(),
        ))
    }
}
