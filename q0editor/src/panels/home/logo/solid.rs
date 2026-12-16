//! The turned home mark. Build one closed extrusion in logo space, then light
//! and project its visible surfaces into a single ordinary egui mesh.
use super::{Mark, Pose, HOLE, SIDES, TAIL};
use egui::{vec2, Color32, Mesh, Vec2};
use q0s_format::three::V3;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::sync::OnceLock;

const HALF_DEPTH: f32 = 0.175;
const BEVEL: f32 = 0.047;
const STEPS: usize = 7;
const DISTANCE: f32 = 6.2;

struct Sample {
    point: V3,
    normal: V3,
    inner: bool,
}

#[derive(Default)]
struct Model {
    samples: Vec<Sample>,
    walls: Vec<[u32; 4]>,
    faces: Vec<[u32; 4]>,
}

// One cross section of the bevel. Offset all four straight edges as well as
// both circles, then cut the arcs at the new intersections with the tail.
struct Section {
    outer: Vec<Vec2>,
    inner: Vec<Vec2>,
    tail: [Vec2; 4],
}

impl Section {
    fn new(inset: f32) -> Self {
        let axis = (TAIL[3] - TAIL[0]).normalized();
        let tail = std::array::from_fn(|i| {
            let y = if i < 2 { inset } else { -inset };
            let across = if i == 0 || i == 3 { inset } else { -inset };
            TAIL[i] + vec2((across + axis.x * y) / axis.y, y)
        });
        let arc = |radius: f32| {
            let exit = |p: Vec2| {
                let along = p.dot(axis);
                let t = (along * along + radius * radius - p.length_sq()).sqrt() - along;
                (p + axis * t).angle()
            };
            let start = exit(tail[0]);
            let span = exit(tail[1]) + TAU - start;
            (0..=SIDES)
                .map(|i| Vec2::angled(start + span * i as f32 / SIDES as f32) * radius)
                .collect()
        };
        Self {
            outer: arc(1. - inset),
            inner: arc(HOLE + inset),
            tail,
        }
    }

    fn boundary(&self, inner: bool) -> (&[Vec2], [Vec2; 4]) {
        let [a, b, c, d] = self.tail;
        if inner {
            (&self.inner, [self.inner[SIDES], b, a, self.inner[0]])
        } else {
            (&self.outer, [self.outer[SIDES], c, d, self.outer[0]])
        }
    }
}

impl Model {
    fn build() -> Self {
        let mut model = Self::default();
        // Two quarter circles joined by the straight side. The extra station
        // in the middle lets the recessed wall darken away from both lips.
        let mut profile = Vec::new();
        for step in 0..=STEPS {
            let (radial, axial) = (step as f32 * FRAC_PI_2 / STEPS as f32).sin_cos();
            profile.push((
                Section::new(BEVEL * (1. - radial)),
                HALF_DEPTH - BEVEL + BEVEL * axial,
                radial,
                axial,
            ));
        }
        for inner in [false, true] {
            let mut prev = None;
            let back = profile.iter().map(|row| (row, -1.));
            let middle = std::iter::once((&profile[STEPS], 0.));
            let front = profile.iter().rev().map(|row| (row, 1.));
            for ((section, z, radial, axial), sign) in back.chain(middle).chain(front) {
                let (arc, tail) = section.boundary(inner);
                let first = model.samples.len() as u32;
                let mut vertex = |p: Vec2, n: Vec2, link: bool| {
                    let k = model.samples.len() as u32;
                    let n = n * if inner { -*radial } else { *radial };
                    model.samples.push(Sample {
                        point: V3::new(p.x, p.y, z * sign),
                        normal: V3::new(n.x, n.y, axial * sign),
                        inner,
                    });
                    if let Some(base) = prev {
                        if link {
                            let j = base + (k - first);
                            model.walls.push(if inner {
                                [j, j - 1, k - 1, k]
                            } else {
                                [j - 1, j, k, k - 1]
                            });
                        }
                    }
                };
                for (i, &p) in arc.iter().enumerate() {
                    vertex(p, p.normalized(), i > 0);
                }
                // Duplicate the corner normals so the tail keeps its sharp cut.
                for edge in tail.windows(2) {
                    let v = (edge[1] - edge[0]).normalized();
                    let n = vec2(v.y, -v.x);
                    vertex(edge[0], n, false);
                    vertex(edge[1], n, true);
                }
                prev = Some(first);
            }
        }
        for sign in [-1., 1.] {
            model.cap(&profile[0].0, sign);
        }
        model
    }

    fn cap(&mut self, section: &Section, sign: f32) {
        let mut vertex = |p: Vec2| {
            let i = self.samples.len() as u32;
            self.samples.push(Sample {
                point: V3::new(p.x, p.y, HALF_DEPTH * sign),
                normal: V3::Z * sign,
                inner: false,
            });
            i
        };
        let mut face = |mut corners: [u32; 4]| {
            if sign < 0. {
                corners.reverse();
            }
            self.faces.push(corners);
        };
        // Each annular strip closes across the tail. The tip and the end
        // inside the hole share this edge, with no overlapping coplanar faces.
        let [a, b, c, d] = section.tail.map(&mut vertex);
        let mut previous = [0; SIDES + 1];
        for band in 0..=4 {
            let ring = std::array::from_fn(|i| {
                let p = match band {
                    0 => section.outer[i],
                    4 => section.inner[i],
                    _ => {
                        section.outer[i]
                            + (section.inner[i] - section.outer[i]) * (band as f32 / 4.)
                    }
                };
                vertex(p)
            });
            if band == 0 {
                face([ring[0], ring[SIDES], c, d]);
            } else {
                for i in 0..=SIDES {
                    let next = (i + 1) % (SIDES + 1);
                    face([previous[i], previous[next], ring[next], ring[i]]);
                }
            }
            previous = ring;
        }
        face([a, b, previous[SIDES], previous[0]]);
    }
}

struct View {
    right: V3,
    down: V3,
    near: V3,
    scale: f32,
    perspective: f32,
    finish: f32,
}

impl View {
    fn new(mark: &Mark, pose: Pose) -> Self {
        let (s, c) = pose.yaw.sin_cos();
        let (t, u) = pose.pitch.sin_cos();
        let down = V3::new(s * t, u, -c * t);
        let near = V3::new(-s * u, t, c * u);
        // Bring perspective and reflections in together. At rest the camera
        // sees exactly the flat design, including the diameter of the hole.
        let finish = super::ease((2. - 2. * near.z).max(0.).sqrt() / 0.38);
        let perspective = finish / DISTANCE;
        let mut scale = mark.radius * (1. - perspective * HALF_DEPTH);
        // Limit the projecting tip at steep drag angles, without resizing
        // the round portion as it turns through a normal revolution.
        for corner in TAIL {
            for z in [-HALF_DEPTH, HALF_DEPTH] {
                let p = V3::new(corner.x, corner.y, z);
                scale = scale
                    .min(mark.radius * 1.12 * (1. - perspective * near.dot(p)) / down.dot(p).abs());
            }
        }
        Self {
            right: V3::new(c, 0., s),
            down,
            near,
            scale,
            finish,
            perspective,
        }
    }

    fn rotate(&self, p: V3) -> V3 {
        V3::new(self.right.dot(p), self.down.dot(p), self.near.dot(p))
    }

    fn shade(&self, mark: &Mark, sample: &Sample, p: V3) -> Color32 {
        let n = self.rotate(sample.normal);
        let eye = (V3::Z - p * self.perspective).normalized();
        let facing = n.dot(eye).max(0.);
        let reflection = n * (2. * facing) - eye;
        let cap = sample.normal.z.abs();
        let lip = 4. * cap * (1. - cap);
        let key = (-n.x * 0.44 - n.y * 0.79 + n.z * 0.43).max(0.);
        let ambient = if sample.inner {
            0.45 + 0.55 * (sample.point.z / HALF_DEPTH).powi(2)
        } else {
            1.
        };
        let gradient = (0.5 + 0.5 * sample.point.y).clamp(0., 1.);
        let lighting = 0.78 + 0.19 * facing + 0.23 * key;
        let side = (0.155 + 0.53 * key + 0.22 * (1. - facing) + 0.10 * p.y) * ambient;

        // Studio lights are fixed in camera space. A narrow highlight on the
        // bevel rolls into a much wider, softer reflection on the flat face.
        let lobe = |x: f32| (1. + x * x).recip().powi(2);
        let upper = reflection.y + 0.26 * reflection.x + 0.69;
        let strip = 0.37 * lobe(upper / 0.15) + 0.19 * lobe(upper / 0.44);
        let bounce = 0.18 * lobe((reflection.y - 0.4 * reflection.x - 0.78) / 0.26);
        let sweep = reflection.x + 0.48 * reflection.y;
        let box_light = (0.21 * lobe((sweep + 0.74) / 0.15) + 0.17 * lobe((sweep - 0.78) / 0.12))
            * (reflection.z + 0.48).clamp(0., 1.);
        // The light cards end before the silhouette. Reflecting a white
        // light all the way to grazing incidence outlines the entire hole.
        let edge = 0.10 * lip.powi(4);
        let exposure = super::ease(facing / 0.45);
        let face = cap * cap * (1. - lip * (1. - exposure));
        let specular = (strip + bounce) * (0.78 - 0.59 * cap + 1.06 * lip) + box_light + edge;
        let shine = (specular * ambient * self.finish * exposure).clamp(0., 0.88);
        let channel = |top: u8, tint: u8| {
            let base = top as f32 + (tint as f32 - top as f32) * gradient;
            let side = tint as f32 * side;
            let lit = side + (base * lighting - side) * face + tint as f32 * lip * 0.19 * exposure;
            let value = base + (lit - base) * self.finish;
            (value + (255. - value) * shine * (0.85 + tint as f32 / 1024.)).round() as u8
        };
        let (a, b) = (mark.top, mark.bottom);
        Color32::from_rgb(
            channel(a.r(), b.r()),
            channel(a.g(), b.g()),
            channel(a.b(), b.b()),
        )
    }
}

// MSAA can shade a covered sample at a pixel centre outside the triangle.
// Limit steep colour gradients on foreshortened bevels so this extrapolation
// cannot turn a tiny piece of the silhouette white.
fn triangle(mesh: &mut Mesh, ids: [u32; 3], pixels_per_point: f32) {
    let verts = ids.map(|i| mesh.vertices[i as usize]);
    let [a, b, c] = verts.map(|v| v.pos);
    let (u, v) = (b - a, c - a);
    let area = (u.x * v.y - u.y * v.x).abs();
    // |dC/dx| + |dC/dy| per channel, with the common area factor
    // left on both sides of the comparison to avoid division by zero.
    let [a, b, c] = verts.map(|v| v.color.to_array());
    let mut slope = 0.0_f32;
    for i in 0..3 {
        let gradient = u * (c[i] as f32 - a[i] as f32) - v * (b[i] as f32 - a[i] as f32);
        slope = slope.max(gradient.x.abs() + gradient.y.abs());
    }
    // At most half a pixel to the centre, i.e. 32 levels per channel.
    let limit = 64. * pixels_per_point * area;
    if slope <= limit {
        mesh.indices.extend(ids);
        return;
    }
    // Keep the mean colour without changing any neighbouring triangles.
    let mean = |i: usize| ((a[i] as u16 + b[i] as u16 + c[i] as u16 + 1) / 3) as u8;
    let color = Color32::from_rgb(mean(0), mean(1), mean(2));
    let i = mesh.vertices.len() as u32;
    for v in verts {
        mesh.colored_vertex(v.pos, super::blend(color, v.color, limit / slope));
    }
    mesh.add_triangle(i, i + 1, i + 2);
}

pub(super) fn turn(mark: &Mark, pose: Pose, pixels_per_point: f32) -> Mesh {
    static MODEL: OnceLock<Model> = OnceLock::new();
    let model = MODEL.get_or_init(Model::build);
    let view = View::new(mark, pose);
    let projected: Vec<_> = model
        .samples
        .iter()
        .map(|sample| {
            let p = view.rotate(sample.point);
            let screen =
                mark.center + vec2(p.x, p.y) * (view.scale / (1. - view.perspective * p.z));
            (p, screen)
        })
        .collect();
    let visible = |&[a, b, _, d]: &[u32; 4]| {
        let at = |i: u32| projected[i as usize].1;
        let v = at(b) - at(a);
        let w = at(d) - at(a);
        v.x * w.y > v.y * w.x
    };
    // egui composites triangles in submission order. The near cap occludes
    // the walls unconditionally, so only the curved sides need sorting.
    let mut walls: Vec<_> = model
        .walls
        .iter()
        .copied()
        .filter(visible)
        .map(|q| {
            let depth = q.iter().map(|&i| projected[i as usize].0.z).sum::<f32>();
            (depth, q)
        })
        .collect();
    walls.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));

    // Shade each visible vertex once and share it on smooth gradients.
    let mut mesh = Mesh::default();
    let mut ids = vec![u32::MAX; projected.len()];
    let count = walls.len() + model.faces.len() / 2;
    mesh.vertices.reserve(count + SIDES * 4);
    mesh.indices.reserve(count * 6);
    for patch in walls
        .into_iter()
        .map(|(_, q)| q)
        .chain(model.faces.iter().copied().filter(visible))
    {
        let [a, b, c, d] = patch.map(|k| {
            let i = k as usize;
            if ids[i] == u32::MAX {
                let (p, screen) = projected[i];
                ids[i] = mesh.vertices.len() as u32;
                mesh.colored_vertex(screen, view.shade(mark, &model.samples[i], p));
            }
            ids[i]
        });
        triangle(&mut mesh, [a, b, c], pixels_per_point);
        triangle(&mut mesh, [a, c, d], pixels_per_point);
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_rims_and_the_tail_join_the_caps_without_seams() {
        let model = Model::build();
        // Corners intentionally share positions but not normals. After joining
        // those positions every edge must have two oppositely wound neighbours.
        let point = |i: u32| {
            model.samples[i as usize]
                .point
                .to_array()
                .map(|x| (x * 100_000.).round() as i32)
        };
        let mut edges = std::collections::HashMap::new();
        for patch in model.walls.iter().chain(&model.faces) {
            let [a, b, _, d] = patch.map(|i| &model.samples[i as usize]);
            assert!((b.point - a.point).cross(d.point - a.point).dot(a.normal) > 0.);
            for i in 0..4 {
                let (a, b) = (point(patch[i]), point(patch[(i + 1) % 4]));
                assert_ne!(a, b);
                let count = edges.entry((a.min(b), a.max(b))).or_insert([0, 0]);
                count[usize::from(a < b)] += 1;
            }
        }
        for (edge, count) in edges {
            assert_eq!(count, [1, 1], "open or overlapping edge {edge:?}");
        }
    }

    #[test]
    fn gold_inner_rim_does_not_flash_white_with_msaa() {
        let gold = Color32::from_rgb(255, 204, 0);
        let mark = Mark::new(egui::pos2(216.9, 241.), 192.05, gold, true, Color32::BLACK);
        let pose = Pose {
            yaw: -0.5275,
            pitch: -0.005,
        };
        let mesh = turn(&mark, pose, 1.);
        // The far lip of the hole projects to a fraction of a pixel here.
        // Check 4x coverage, but interpolate the colour at the pixel centre
        // like the desktop shader. White specks have a high blue component.
        let mut hits = 0;
        for tri in mesh.indices.chunks_exact(3) {
            let [a, b, c] = [0, 1, 2].map(|i| mesh.vertices[tri[i] as usize]);
            let (u, v) = (b.pos - a.pos, c.pos - a.pos);
            let cross = |a: Vec2, b: Vec2| a.x * b.y - a.y * b.x;
            let area = cross(u, v);
            let weights = |p| {
                let s = cross(p, v) / area;
                let t = cross(u, p) / area;
                [1. - s - t, s, t]
            };
            for p in [egui::pos2(155.5, 247.5), egui::pos2(156.5, 256.5)] {
                let centre = p - a.pos;
                for (x, y) in [(-1., -3.), (3., -1.), (-3., 1.), (1., 3.)] {
                    if weights(centre + vec2(x, y) / 8.).iter().all(|w| *w >= 0.) {
                        let [s, t, r] = weights(centre);
                        let blue = s * a.color.b() as f32
                            + t * b.color.b() as f32
                            + r * c.color.b() as f32;
                        assert!(blue < 48., "gold rim at {p:?} turned blue/white ({blue})");
                        hits += 1;
                    }
                }
            }
        }
        assert!(hits > 0);
    }

    #[test]
    fn drag_extremes_fit_and_the_theme_only_changes_the_material() {
        let c = egui::pos2(150., 150.);
        let red = Mark::new(c, 100., Color32::RED, true, Color32::BLACK);
        let blue = Mark::new(c, 100., Color32::BLUE, false, Color32::WHITE);
        for yaw in [0., 0.67, FRAC_PI_2, 2.85, 4.65, 5.6] {
            for pitch in [-1.38, -0.8, 0., 0.8, 1.38] {
                let pose = Pose { yaw, pitch };
                let mesh = turn(&red, pose, 1.);
                assert!(mesh.is_valid() && !mesh.indices.is_empty());
                assert!(mesh
                    .vertices
                    .iter()
                    .all(|v| (v.pos.y - c.y).abs() <= 112.01 && v.pos.x.is_finite()));
            }
        }
        let pose = Pose {
            yaw: 1.,
            pitch: -0.37,
        };
        let a = turn(&red, pose, 1.);
        let b = turn(&blue, pose, 1.);
        assert_eq!(a.indices.len(), b.indices.len());
        assert!(a.indices.iter().zip(&b.indices).all(|(&i, &j)| {
            let (a, b) = (a.vertices[i as usize], b.vertices[j as usize]);
            a.pos == b.pos && a.color.r() > a.color.b() && b.color.b() > b.color.r()
        }));
    }
}
