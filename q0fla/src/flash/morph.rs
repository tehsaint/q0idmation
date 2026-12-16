//! A morph becomes one editable symbol. Its frames hold the distinct ratios
//! used in the SWF. Each placement selects its own frame, even when several
//! instances of the same shape appear at different ratios simultaneously.

use super::{
    raw_shape_groups, Affine, CharacterId, Converter, Layer, LibraryItemReference,
    PlaceObjectAction, Placement, PlacementFx, Q0rg, Q0rgPlayback, RawFillStyle, RawShape, Rgba,
    Segment, Tag, Target, Transform2D, Tween, Vec2,
};
use q0s_format::v2::Q0rgPlaybackMode;
use std::collections::{BTreeSet, HashMap};
use swf::{DefineMorphShape, MorphShape, ShapeStyles};

#[derive(Default)]
pub(super) struct Morphs {
    ratios: HashMap<CharacterId, Vec<u16>>,
    extra_frames: usize,
    extra_records: usize,
}

impl Morphs {
    pub(super) fn collect(tags: &[Tag<'_>]) -> Self {
        let mut used: HashMap<_, _> = tags
            .iter()
            .filter_map(|tag| match tag {
                Tag::DefineMorphShape(shape) => Some((shape.id, BTreeSet::from([0]))),
                _ => None,
            })
            .collect();
        if !used.is_empty() {
            collect_ratios(tags, &mut used);
        }
        Self {
            ratios: used
                .into_iter()
                .map(|(id, values)| (id, values.into_iter().collect()))
                .collect(),
            ..Self::default()
        }
    }

    // A tiny SWF can request thousands of variants of a very large drawing.
    // Keep the default pose and sample the sorted ratios including both ends
    // when the per-movie expansion budget would otherwise be exceeded.
    fn limit(&mut self, id: CharacterId, cost: usize) -> bool {
        let ratios = self.ratios.entry(id).or_insert_with(|| vec![0]);
        let extra = (32_768usize.saturating_sub(self.extra_frames))
            .min(2_000_000usize.saturating_sub(self.extra_records) / cost.max(1))
            .min(ratios.len() - 1);
        self.extra_frames += extra;
        self.extra_records += extra * cost;
        if ratios.len() == extra + 1 {
            return false;
        }
        for i in 1..=extra {
            ratios[i] = ratios[i * (ratios.len() - 1) / extra];
        }
        ratios.truncate(extra + 1);
        true
    }

    pub(super) fn playback(&self, id: CharacterId, ratio: u16) -> Option<Q0rgPlayback> {
        let ratios = self.ratios.get(&id)?;
        let right = ratios.partition_point(|&value| value < ratio);
        let index = if right == ratios.len()
            || (right > 0 && ratio - ratios[right - 1] < ratios[right] - ratio)
        {
            right - 1
        } else {
            right
        };
        Some(Q0rgPlayback {
            mode: Q0rgPlaybackMode::SingleFrame,
            single_frame: index as u16,
            ..Q0rgPlayback::default()
        })
    }
}

fn collect_ratios(tags: &[Tag<'_>], used: &mut HashMap<CharacterId, BTreeSet<u16>>) {
    let mut depths = HashMap::new();
    for tag in tags {
        match tag {
            Tag::DefineSprite(sprite) => collect_ratios(&sprite.tags, used),
            Tag::PlaceObject(place) => {
                if let PlaceObjectAction::Place(id) | PlaceObjectAction::Replace(id) = place.action
                {
                    depths.insert(place.depth, id);
                }
                if let (Some(id), Some(ratio)) = (depths.get(&place.depth), place.ratio) {
                    if let Some(ratios) = used.get_mut(id) {
                        ratios.insert(ratio);
                    }
                }
            }
            Tag::RemoveObject(remove) => {
                depths.remove(&remove.depth);
            }
            _ => {}
        }
    }
}

fn groups(shape: &MorphShape) -> Vec<RawShape> {
    raw_shape_groups(
        &ShapeStyles {
            fill_styles: shape.fill_styles.clone(),
            line_styles: shape.line_styles.clone(),
        },
        &shape.shape,
    )
}

fn segments(groups: &[RawShape]) -> impl Iterator<Item = &Segment> {
    groups
        .iter()
        .flat_map(|group| &group.edges)
        .flat_map(|edge| &edge.segments)
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a * (1.0 - t) + b * t
}

fn point(a: Vec2, b: Vec2, t: f32) -> Vec2 {
    Vec2::new(mix(a.x, b.x, t), mix(a.y, b.y, t))
}

fn color(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let channel = |x: u8, y: u8| mix(f32::from(x), f32::from(y), t).round() as u8;
    Rgba {
        r: channel(a.r, b.r),
        g: channel(a.g, b.g),
        b: channel(a.b, b.b),
        a: channel(a.a, b.a),
    }
}

fn matrix(a: Affine, b: Affine, t: f32) -> Affine {
    Affine {
        a11: mix(a.a11, b.a11, t),
        a12: mix(a.a12, b.a12, t),
        a21: mix(a.a21, b.a21, t),
        a22: mix(a.a22, b.a22, t),
        tx: mix(a.tx, b.tx, t),
        ty: mix(a.ty, b.ty, t),
    }
}

fn interpolate_fill(a: &mut RawFillStyle, b: &RawFillStyle, t: f32) {
    match (a, b) {
        (RawFillStyle::Solid(a), RawFillStyle::Solid(b)) => *a = color(*a, *b, t),
        (RawFillStyle::Gradient(a), RawFillStyle::Gradient(b)) => {
            a.transform = matrix(a.transform, b.transform, t);
            for (x, y) in a.stops.iter_mut().zip(&b.stops) {
                x.color = color(x.color, y.color, t);
                x.position = mix(x.position, y.position, t);
            }
        }
        (RawFillStyle::Bitmap { transform: a, .. }, RawFillStyle::Bitmap { transform: b, .. }) => {
            *a = matrix(*a, *b, t)
        }
        _ => {}
    }
}

// StartEdges owns style assignments. EndEdges may omit style changes entirely,
// so pair absolute segments in drawing order, independently of edge runs.
fn interpolate(start: &[RawShape], end: &[RawShape], ratio: u16) -> Vec<RawShape> {
    let mut groups = start.to_vec();
    if ratio == 0 {
        return groups;
    }
    let t = f32::from(ratio) / f32::from(u16::MAX);
    for (group, other) in groups.iter_mut().zip(end) {
        for (id, fill) in &mut group.fills {
            if let Some(to) = other.fills.get(id) {
                interpolate_fill(fill, to, t);
            }
        }
        for (id, stroke) in &mut group.strokes {
            if let Some(to) = other.strokes.get(id) {
                stroke.width = mix(stroke.width, to.width, t);
                stroke.color = color(stroke.color, to.color, t);
            }
        }
    }
    let edges = groups.iter_mut().flat_map(|group| &mut group.edges);
    let control = |s: &Segment| s.control.unwrap_or_else(|| point(s.start, s.end, 0.5));
    for (a, b) in edges.flat_map(|e| &mut e.segments).zip(segments(end)) {
        if ratio == u16::MAX {
            *a = *b;
            continue;
        }
        if a.control.is_some() || b.control.is_some() {
            // A straight edge is a quadratic with its control at the midpoint.
            a.control = Some(point(control(a), control(b), t));
        }
        a.start = point(a.start, b.start, t);
        a.end = point(a.end, b.end, t);
    }
    groups
}

impl Converter {
    pub(super) fn morph(&mut self, shape: &DefineMorphShape) {
        let Some(q0rg_id) = self.alloc_q0rg() else {
            self.note("the movie has more symbols than one q0s project holds");
            return;
        };
        let name = self.item_name(shape.id, "Morph");
        let start = groups(&shape.start);
        let end = groups(&shape.end);
        let cost =
            shape.start.shape.len() + shape.start.fill_styles.len() + shape.start.line_styles.len();
        if segments(&start).count() != segments(&end).count() {
            self.morphs.ratios.insert(shape.id, vec![0]);
            self.note("a morph has mismatched edge counts, so its first pose was kept");
        }
        if self.morphs.limit(shape.id, cost) {
            self.note("a large shape tween was sampled to stay within the drawing budget");
        }
        let ratios = self.morphs.ratios[&shape.id].clone();
        let frame_count = ratios.len() as u16;
        let mut placements = Vec::new();
        for (frame, ratio) in ratios.into_iter().enumerate() {
            for group in interpolate(&start, &end, ratio) {
                for target in self.targets(&group, &name) {
                    placements.push(Placement {
                        pivot: None,
                        instance_id: 0,
                        frame: frame as u16,
                        target,
                        transform: Transform2D::IDENTITY,
                        tween: Tween::None,
                        fx: PlacementFx::default(),
                    });
                }
            }
        }
        self.project.q0rgs.push(Q0rg {
            q0rg_id,
            name,
            frame_count,
            script: String::new(),
            layers: vec![Layer {
                layer_id: 1,
                timeline_frame_count: None,
                name: "Shape tween".into(),
                explicit_keyframes: (0..frame_count).collect(),
                placements,
            }],
        });
        self.layers += 1;
        self.keyframes += usize::from(frame_count);
        self.file_under(LibraryItemReference::Q0rg(q0rg_id), "Morphs");
        self.characters.insert(shape.id, Target::Q0rg(q0rg_id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use swf::{
        Color, DefineMorphShapeFlag, FillStyle, Header, Matrix, PlaceObject, Point, PointDelta,
        Rectangle, ShapeRecord, StyleChangeData, Twips,
    };

    fn square(end: bool) -> MorphShape {
        let side = if end { 20.0 } else { 8.0 };
        let bounds = Rectangle {
            x_min: Twips::ZERO,
            y_min: Twips::ZERO,
            x_max: Twips::from_pixels(side),
            y_max: Twips::from_pixels(side),
        };
        let edge = |x, y| ShapeRecord::StraightEdge {
            delta: PointDelta::from_pixels(x, y),
        };
        MorphShape {
            shape_bounds: bounds,
            edge_bounds: bounds,
            fill_styles: vec![FillStyle::Color(Color::from_rgb(
                if end { 0x0000ff } else { 0xff0000 },
                255,
            ))],
            line_styles: Vec::new(),
            shape: vec![
                ShapeRecord::StyleChange(Box::new(StyleChangeData {
                    move_to: Some(Point::ZERO),
                    fill_style_0: None,
                    fill_style_1: (!end).then_some(1),
                    line_style: None,
                    new_styles: None,
                })),
                edge(side, 0.0),
                edge(0.0, side),
                edge(-side, 0.0),
                edge(0.0, -side),
            ],
        }
    }

    #[test]
    fn ratio_only_changes_survive_swf_import_and_q1s_roundtrip() {
        let placed = |action, ratio, dx: Option<f64>| {
            Tag::PlaceObject(Box::new(PlaceObject {
                version: 2,
                action,
                depth: 1,
                matrix: dx.map(|x| Matrix {
                    tx: Twips::from_pixels(x),
                    ..Matrix::IDENTITY
                }),
                color_transform: None,
                ratio,
                name: None,
                clip_depth: None,
                class_name: None,
                filters: None,
                background_color: None,
                blend_mode: None,
                clip_actions: None,
                has_image: false,
                is_bitmap_cached: None,
                is_visible: None,
                amf_data: None,
            }))
        };
        let mut header = Header::default_with_swf_version(9);
        header.num_frames = 4;
        header.stage_size = Rectangle {
            x_min: Twips::ZERO,
            y_min: Twips::ZERO,
            x_max: Twips::from_pixels(32.0),
            y_max: Twips::from_pixels(24.0),
        };
        let tags = [
            Tag::DefineMorphShape(Box::new(DefineMorphShape {
                id: 1,
                version: 1,
                flags: DefineMorphShapeFlag::HAS_NON_SCALING_STROKES,
                start: square(false),
                end: square(true),
            })),
            placed(PlaceObjectAction::Place(1), None, Some(2.0)),
            Tag::ShowFrame,
            placed(PlaceObjectAction::Modify, Some(32768), None),
            Tag::ShowFrame,
            placed(PlaceObjectAction::Modify, None, Some(4.0)),
            Tag::ShowFrame,
            placed(PlaceObjectAction::Modify, Some(65535), None),
            Tag::ShowFrame,
        ];
        let mut bytes = Vec::new();
        swf::write_swf(&header, &tags, &mut bytes).unwrap();
        let imported = super::super::import_swf_bytes(&bytes, "morph").unwrap();
        let bytes = q0s_format::v2::write(&imported.project).unwrap();
        let project = q0s_format::v2::parse(&bytes).unwrap();
        let placements = &project.q0rgs[0].layers[0].placements;
        assert_eq!(project.q0rgs[1].frame_count, 3);
        assert_eq!(placements.len(), 4);
        for (p, pose) in placements.iter().zip([0, 1, 1, 2]) {
            assert_eq!(p.instance_id, placements[0].instance_id);
            assert_eq!(p.fx.q0rg_playback.single_frame, pose);
        }
        let pixel = |frame, x: usize| {
            let rgba =
                q0s_format::raster::rasterize_q0rg_frame(&project, 1, frame, 32, 24, 1, [0; 4]);
            let i = 4 * (32 * 3 + x);
            <[u8; 4]>::try_from(&rgba[i..i + 4]).unwrap()
        };
        assert_eq!(pixel(0, 5), [255, 0, 0, 255]);
        assert_eq!(pixel(0, 12), [0; 4]);
        assert_eq!(pixel(1, 12), [127, 0, 128, 255]);
        assert_eq!(pixel(1, 17), [0; 4]);
        assert_eq!(pixel(2, 17), [127, 0, 128, 255]);
        assert_eq!(pixel(3, 21), [0, 0, 255, 255]);
    }

    #[test]
    fn straight_to_curve_uses_the_midpoint_as_the_first_control() {
        let mut end = square(true);
        end.shape[1] = ShapeRecord::CurvedEdge {
            control_delta: PointDelta::from_pixels(10.0, -8.0),
            anchor_delta: PointDelta::from_pixels(10.0, 8.0),
        };
        let middle = interpolate(&groups(&square(false)), &groups(&end), 32768);
        let first = segments(&middle).next().unwrap();
        let control = first.control.unwrap();
        assert!((control.x - 7.0).abs() < 0.001);
        assert!((control.y + 4.0).abs() < 0.001);
        assert!((first.end.x - 14.0).abs() < 0.001);
    }

    #[test]
    fn large_morph_uses_the_closest_retained_ratio() {
        let mut morphs = Morphs::default();
        morphs.ratios.insert(1, vec![0, 15, 20, 60, 90]);
        assert!(morphs.limit(1, 1_000_000));
        assert_eq!(morphs.ratios[&1], [0, 20, 90]);
        assert_eq!(morphs.playback(1, 15).unwrap().single_frame, 1);
        assert_eq!(morphs.playback(1, 60).unwrap().single_frame, 2);
        morphs.ratios.insert(2, vec![0, 65535]);
        assert!(morphs.limit(2, 1));
        assert_eq!(morphs.playback(2, 65535).unwrap().single_frame, 0);
    }
}
