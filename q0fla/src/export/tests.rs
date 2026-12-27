use super::*;
use std::io::Read;

fn placed(target: Target, frame: u32) -> Placement {
    Placement {
        instance_id: 0,
        target,
        frame,
        transform: Transform2D::IDENTITY,
        pivot: None,
        tween: Tween::None,
        fx: PlacementFx::default(),
    }
}

fn rect(a: f32, b: f32) -> Path {
    Path {
        closed: true,
        anchors: [(a, a), (b, a), (b, b), (a, b)]
            .map(|(x, y)| Anchor {
                point: Vec2::new(x, y),
                in_handle: None,
                out_handle: None,
            })
            .to_vec(),
    }
}

fn layer(id: u16, placements: Vec<Placement>) -> Layer {
    Layer {
        layer_id: id,
        timeline_frame_count: None,
        name: format!("Layer {id}"),
        explicit_keyframes: vec![],
        placements,
    }
}

const RED: Rgba = Rgba {
    r: 255,
    g: 20,
    b: 40,
    a: 255,
};

fn project() -> ProjectV2 {
    ProjectV2 {
        meta: ProjectMeta {
            name: "Test".into(),
            stage_width: 64,
            stage_height: 64,
            fps: 25,
            background_color: RED,
            entry_q0rg_id: 1,
        },
        assets: vec![Asset::Vector(VectorAsset {
            asset_id: 1,
            paths: vec![rect(4., 36.), rect(14., 24.)],
            fill: Some(RED),
            stroke: None,
        })],
        asset_names: Default::default(),
        asset_appearances: Default::default(),
        layer_metadata: Default::default(),
        audio_clips: vec![],
        runtime: Default::default(),
        q0rgs: vec![Q0rg {
            q0rg_id: 1,
            name: "Scene & <1>".into(),
            frame_count: 12,
            script: String::new(),
            layers: vec![layer(1, vec![placed(Target::Asset(1), 0)])],
        }],
    }
}

fn contents(bytes: &[u8], name: &str) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    zip.by_name(name).unwrap().read_to_string(&mut xml).unwrap();
    xml
}

fn read(bytes: &[u8]) -> ProjectV2 {
    let zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let result = crate::import_fla_archive(std::path::Path::new("test.fla"), zip, "test").unwrap();
    q0s_format::v2::validate(&result.project).unwrap();
    result.project
}

fn pixels(p: &ProjectV2, f: u32) -> Vec<u8> {
    q0s_format::raster::rasterize_q0rg_frame(p, p.meta.entry_q0rg_id, f, 64, 64, 1, [0; 4])
}

#[test]
fn long_timeline_keeps_its_key_index_and_hold_duration_in_xfl() {
    let mut p = project();
    let stage = &mut p.q0rgs[0];
    stage.frame_count = 1_000_000;
    stage.layers[0] = layer(1, vec![placed(Target::Asset(1), 65_536)]);
    let (bytes, _) = export_fla(&p).unwrap();
    let loaded = read(&bytes);
    let stage = loaded
        .q0rgs
        .iter()
        .find(|q| q.q0rg_id == loaded.meta.entry_q0rg_id)
        .unwrap();
    assert_eq!(stage.frame_count, 1_000_000);
    assert!(stage
        .layers
        .iter()
        .flat_map(|l| &l.placements)
        .any(|p| p.frame == 65_536));
    assert_ne!(pixels(&loaded, 65_535), pixels(&loaded, 999_999));
}

#[test]
fn stacked_fills_and_outline_remain_independent_inside_a_symbol() {
    let mut p = project();
    let Asset::Vector(v) = &mut p.assets[0] else {
        unreachable!()
    };
    v.paths.truncate(1);
    p.assets.push(Asset::Vector(VectorAsset {
        asset_id: 2,
        paths: vec![rect(12., 28.)],
        fill: Some(Rgba {
            r: 0,
            g: 255,
            b: 0,
            a: 175,
        }),
        stroke: None,
    }));
    p.assets.push(Asset::Vector(VectorAsset {
        asset_id: 3,
        paths: vec![rect(4., 36.)],
        fill: None,
        stroke: Some(Stroke {
            color: Rgba {
                r: 0,
                g: 0,
                b: 0,
                a: 255,
            },
            width: 1.,
            cap: q0s_format::geom::CapShape::Round,
            join: q0s_format::geom::JoinShape::Round,
        }),
    }));
    p.q0rgs.push(Q0rg {
        q0rg_id: 2,
        name: "Artwork".into(),
        frame_count: 1,
        script: String::new(),
        layers: vec![layer(
            1,
            (1..=3).map(|id| placed(Target::Asset(id), 0)).collect(),
        )],
    });
    p.q0rgs[0].layers[0].placements = vec![placed(Target::Q0rg(2), 0)];
    let (bytes, report) = export_fla(&p).unwrap();
    assert_eq!((report.bitmaps, report.symbols), (0, 1));
    let xml = contents(&bytes, "LIBRARY/Artwork.xml");
    // Our importer also accepts several loose DOMShapes. Animate only keeps
    // the last one, so a round trip through our own reader alone is insufficient.
    assert_eq!(
        xml.matches(r#"<DOMShape isDrawingObject="true">"#).count(),
        3
    );
    assert_eq!(xml.matches("<DOMShape>").count(), 0);
    assert!(xml.find("#FF1428").unwrap() < xml.find("#00FF00").unwrap());
    assert!(xml.find("#00FF00").unwrap() < xml.find("<SolidStroke").unwrap());
    assert!(xml.contains(r#"<SolidStroke scaleMode="normal" weight="1""#));
    let got = read(&bytes);
    assert!(pixels(&got, 0) == pixels(&p, 0));
}

#[test]
fn a_shape_tween_can_split_into_separate_drawings_on_one_inbetween() {
    let mut p = project();
    let Asset::Vector(v) = &mut p.assets[0] else {
        unreachable!()
    };
    v.paths.truncate(1);
    p.assets.push(Asset::Vector(VectorAsset {
        asset_id: 2,
        paths: vec![rect(40., 56.)],
        fill: Some(RED),
        stroke: None,
    }));
    let mut start = placed(Target::Asset(1), 0);
    start.tween = Tween::Shape {
        to_frame: 2,
        easing: Easing::Linear,
    };
    p.q0rgs[0].layers[0].placements = vec![
        start,
        placed(Target::Asset(1), 2),
        placed(Target::Asset(2), 2),
    ];
    let (bytes, _) = export_fla(&p).unwrap();
    let xml = contents(&bytes, "DOMDocument.xml");
    let frames: Vec<_> = xml
        .split("<elements>")
        .skip(1)
        .map(|s| s.split_once("</elements>").unwrap().0)
        .collect();
    assert_eq!(frames.len(), 3);
    assert!(frames[0].starts_with("<DOMShape>"));
    for frame in &frames[1..] {
        assert_eq!(
            frame
                .matches(r#"<DOMShape isDrawingObject="true">"#)
                .count(),
            2
        );
    }
}

#[test]
fn filtered_sprites_use_movie_clips_without_retiming_animated_graphics() {
    let mut p = project();
    for (q0rg_id, name, frame_count) in [(2, "Spark", 1), (3, "Burst", 5)] {
        p.q0rgs.push(Q0rg {
            q0rg_id,
            name: name.into(),
            frame_count,
            script: String::new(),
            layers: vec![layer(1, vec![placed(Target::Asset(1), 0)])],
        });
    }
    let mut spark = placed(Target::Q0rg(2), 0);
    spark.fx.glow = Some(GlowFx {
        color: RED,
        radius_x: 3.,
        radius_y: 3.,
        strength: 1.25,
        quality: 1,
    });
    let mut burst = placed(Target::Q0rg(3), 0);
    burst.fx.blend_mode = BlendMode::Add;
    burst.fx.q0rg_playback.mode = Q0rgPlaybackMode::PlayOnce;
    burst.fx.q0rg_playback.first_frame = 2;
    p.q0rgs[0].layers[0].placements = vec![spark, placed(Target::Asset(1), 0), burst];
    let (bytes, _) = export_fla(&p).unwrap();
    let xml = contents(&bytes, "DOMDocument.xml");
    let spark = xml
        .find(r#"libraryItemName="Spark" symbolType="movie clip">"#)
        .unwrap();
    let drawing = xml.find(r#"<DOMShape isDrawingObject="true">"#).unwrap();
    let burst = xml
        .find(r#"libraryItemName="Burst" symbolType="graphic" loop="play once" firstFrame="2""#)
        .unwrap();
    assert!(spark < drawing && drawing < burst);
    assert!(xml[spark..drawing].contains("<GlowFilter"));
    assert!(xml[burst..].contains(r#"blendMode="add""#));
}

#[test]
fn layer_blend_is_applied_once_after_overlapping_drawings() {
    let mut p = project();
    let mut front = placed(Target::Asset(1), 3);
    front.transform.tx = 6.;
    p.q0rgs[0]
        .layers
        .push(layer(2, vec![placed(Target::Asset(1), 3), front]));
    p.layer_metadata
        .entry(LayerKey::new(1, 2))
        .or_default()
        .fx
        .filters
        .blend_mode = BlendMode::Add;
    let (bytes, report) = export_fla(&p).unwrap();
    assert!(report.warnings.is_empty());
    let xml = contents(&bytes, "DOMDocument.xml");
    assert!(xml.contains(r#"layerDepthEnabled="true""#));
    assert_eq!(xml.matches(r#"blendMode="add""#).count(), 1);
    assert!(xml.contains(r#"<DOMFrame index="3" duration="9" keyMode="9728" blendMode="add">"#));
    let got = read(&bytes);
    let entry = got.meta.entry_q0rg_id;
    let root = got.q0rgs.iter().find(|q| q.q0rg_id == entry).unwrap();
    let blended = root.layers.iter().find(|l| l.name == "Layer 2").unwrap();
    assert_eq!(
        got.layer_metadata(entry, blended.layer_id)
            .fx
            .filters
            .blend_mode,
        BlendMode::Add
    );
    assert!(blended
        .placements
        .iter()
        .all(|p| p.fx.blend_mode == BlendMode::Normal));
    for f in [0, 3, 11] {
        assert!(
            pixels(&p, f) == pixels(&got, f),
            "layer blend changed at {f}"
        );
    }
}

#[test]
fn isolated_layer_filters_use_one_reusable_symbol_but_never_split_a_composite() {
    let mut p = project();
    let fx = &mut p
        .layer_metadata
        .entry(LayerKey::new(1, 1))
        .or_default()
        .fx
        .filters;
    fx.blend_mode = BlendMode::Screen;
    fx.blur = Some(BlurFx {
        radius_x: 4.,
        radius_y: 1.5,
        quality: 3,
    });
    p.q0rgs[0].layers[0]
        .placements
        .push(placed(Target::Asset(1), 6));
    let (bytes, report) = export_fla(&p).unwrap();
    assert!(report.warnings.is_empty());
    assert_eq!((report.bitmaps, report.symbols), (0, 1));
    let xml = contents(&bytes, "DOMDocument.xml");
    assert_eq!(
        xml.matches(r#"symbolType="movie clip" blendMode="screen""#)
            .count(),
        2
    );
    assert_eq!(xml.matches("<BlurFilter").count(), 2);
    assert!(pixels(&p, 6) == pixels(&read(&bytes), 6));

    p.q0rgs[0].layers[0]
        .placements
        .push(placed(Target::Asset(1), 0));
    let (bytes, report) = export_fla(&p).unwrap();
    assert!(report.warnings.iter().any(|w| w.contains("layer effects")));
    let xml = contents(&bytes, "DOMDocument.xml");
    assert!(!xml.contains("<BlurFilter"));
    assert_eq!(xml.matches(r#"blendMode="screen""#).count(), 2);
}

#[test]
fn archive_has_proxy_and_editable_curves_holes_gradients_and_blank_keys() {
    let mut p = project();
    let Asset::Vector(v) = &mut p.assets[0] else {
        panic!()
    };
    v.paths[1].anchors.reverse();
    v.paths[0].anchors[0].out_handle = Some(Vec2::new(5., -2.));
    v.paths[0].anchors[1].in_handle = Some(Vec2::new(30., 11.));
    p.asset_appearances.insert(
        1,
        VectorAppearance {
            material: VectorMaterial::Solid,
            erase_mask: vec![],
            clip_mask: vec![],
            material_source: vec![],
            field_transform: Affine::IDENTITY,
            fill_gradient: Some(GradientFill {
                kind: GradientKind::Linear,
                stops: vec![
                    GradientStop {
                        position: 0.,
                        color: RED,
                    },
                    GradientStop {
                        position: 1.,
                        color: Rgba {
                            r: 0,
                            g: 255,
                            b: 60,
                            a: 120,
                        },
                    },
                ],
                transform: Affine {
                    tx: 20.,
                    ..Affine::from_uniform_scale(16.)
                },
            }),
        },
    );
    p.q0rgs[0].layers[0].explicit_keyframes = vec![0, 8];
    let (bytes, report) = export_fla_named(&p, "../test").unwrap();
    assert!(report.warnings.is_empty());
    assert_eq!(contents(&bytes, "_test.xfl"), "PROXY-CS5");
    assert_eq!(contents(&bytes, "mimetype"), "application/vnd.adobe.xfl");
    let xml = contents(&bytes, "DOMDocument.xml");
    for part in [
        "Scene &amp; &lt;1&gt;",
        "<DOMShape>",
        "fillStyle1",
        "[",
        "<LinearGradient>",
    ] {
        assert!(xml.contains(part), "{part} {xml}");
    }
    for edge in xml.split(r#" edges=""#).skip(1) {
        let edges = edge.split_once('"').unwrap().0;
        assert_eq!(
            edges.matches('!').count(),
            edges.matches(['[', '|']).count()
        );
    }
    let got = read(&bytes);
    assert_eq!(got.meta.fps, 25);
    assert_eq!(got.q0rgs[0].frame_count, 12);
    assert_eq!(got.q0rgs[0].layers[0].keyframe_frames(), [0, 8]);
    let image = pixels(&got, 5);
    let original = pixels(&p, 5);
    assert!(image[(8 * 64 + 8) * 4 + 3] > 128);
    assert_eq!(image[(18 * 64 + 18) * 4 + 3], 0);
    assert_eq!(
        &image[(9 * 64 + 10) * 4..(9 * 64 + 11) * 4],
        &original[(9 * 64 + 10) * 4..(9 * 64 + 11) * 4]
    );
    assert!(pixels(&got, 8).iter().all(|&p| p == 0));
}

#[test]
fn library_references_are_unique_and_classic_tweens_survive() {
    let mut p = project();
    for id in [2, 3] {
        p.q0rgs.push(Q0rg {
            q0rg_id: id,
            name: "a&b".into(),
            frame_count: 1,
            script: String::new(),
            layers: vec![layer(1, vec![placed(Target::Asset(1), 0)])],
        });
        p.runtime
            .library_item_folders
            .insert(LibraryItemReference::Q0rg(id), "actors".into());
    }
    let mut a = placed(Target::Q0rg(2), 0);
    let easing = Easing::CubicBezier {
        x1: 0.4,
        y1: 0.1,
        x2: 0.6,
        y2: 0.9,
    };
    a.tween = Tween::Eased {
        to_frame: 10,
        easing,
    };
    let mut b = placed(Target::Q0rg(2), 10);
    b.transform.tx = 20.;
    p.q0rgs[0].layers[0].placements = vec![a, b];
    let (bytes, report) = export_fla(&p).unwrap();
    assert_eq!(report.symbols, 2);
    assert_eq!(report.baked_frames, 0);
    let dom = contents(&bytes, "DOMDocument.xml");
    assert!(dom.contains("actors/a&amp;b 2.xml"));
    assert!(dom.contains(r#"tweenType="motion""#));
    assert!(contents(&bytes, "LIBRARY/actors/a&b.xml").contains("<DOMShape>"));
    let got = read(&bytes);
    let root = got
        .q0rgs
        .iter()
        .find(|q| q.q0rg_id == got.meta.entry_q0rg_id)
        .unwrap();
    assert_eq!(
        root.layers[0].placements[0].tween,
        Tween::Eased {
            to_frame: 10,
            easing
        }
    );
    for f in [0, 5, 10, 11] {
        assert!(
            pixels(&p, f) == pixels(&got, f),
            "pose differs on frame {f}"
        );
    }
}

#[test]
fn embeds_transparent_bitmap_and_trimmed_audio() {
    let mut p = project();
    let bitmap = BitmapAsset {
        asset_id: 2,
        width: 2,
        height: 1,
        rgba: std::sync::Arc::new(vec![255, 0, 0, 255, 0, 128, 0, 128]),
    };
    p.assets.push(Asset::Bitmap(bitmap));
    let mut image = placed(Target::Asset(2), 0);
    image.transform.tx = 40.;
    p.q0rgs[0].layers[0].placements.push(image);
    let pcm = vec![0; 48_000 * 2];
    let bytes = crate::audio::wrap_audio(&[], false, 48_000, 1, 48_000, &pcm).unwrap();
    p.assets.push(Asset::Q0v(Q0vAsset {
        asset_id: 3,
        bytes: bytes.into(),
    }));
    p.audio_clips.push(AudioClip {
        asset_id: 3,
        q0rg_id: 1,
        layer_id: 1,
        start_frame: 3,
        gain: 0.5,
        pan: 0.25,
        muted: false,
        source_offset_samples: 4800,
        duration_frames: Some(5),
        fade_in_ms: 0,
        fade_out_ms: 0,
    });
    let (bytes, report) = export_fla(&p).unwrap();
    assert_eq!((report.bitmaps, report.sounds), (1, 1));
    let got = read(&bytes);
    let bmp = got
        .assets
        .iter()
        .find_map(|a| {
            if let Asset::Bitmap(b) = a {
                Some(b)
            } else {
                None
            }
        })
        .unwrap();
    assert_eq!(bmp.rgba.as_slice(), [255, 0, 0, 255, 0, 128, 0, 128]);
    let clip = got.audio_clips[0];
    assert_eq!(
        (
            clip.start_frame,
            clip.duration_frames,
            clip.source_offset_samples
        ),
        (3, Some(5), 4800)
    );
    assert_eq!((clip.gain, clip.pan), (0.5, 0.25));
}

#[test]
fn ordered_scenes_layer_hierarchy_labels_and_object_drawing() {
    let mut p = project();
    p.q0rgs[0].layers = vec![
        layer(1, vec![placed(Target::Q0rg(2), 0)]),
        layer(2, vec![placed(Target::Asset(1), 0)]),
        layer(3, vec![]),
    ];
    p.layer_metadata.insert(
        LayerKey::new(1, 3),
        LayerMetadata {
            kind: LayerKind::Folder,
            ..Default::default()
        },
    );
    p.layer_metadata.insert(
        LayerKey::new(1, 2),
        LayerMetadata {
            kind: LayerKind::Mask,
            parent_folder_id: Some(3),
            locked: true,
            ..Default::default()
        },
    );
    p.layer_metadata.insert(
        LayerKey::new(1, 1),
        LayerMetadata {
            mask_layer_id: Some(2),
            parent_folder_id: Some(3),
            ..Default::default()
        },
    );
    p.q0rgs.push(Q0rg {
        q0rg_id: 2,
        name: "\u{1f}q0group:drawing:2".into(),
        frame_count: 1,
        script: String::new(),
        layers: vec![layer(1, vec![placed(Target::Asset(1), 0)])],
    });
    p.q0rgs.push(Q0rg {
        q0rg_id: 3,
        name: "Second".into(),
        frame_count: 5,
        script: String::new(),
        layers: vec![layer(1, vec![])],
    });
    p.runtime.scenes = vec![
        ProjectScene {
            scene_id: 1,
            q0rg_id: 1,
            name: "Первая".into(),
        },
        ProjectScene {
            scene_id: 2,
            q0rg_id: 3,
            name: "Second".into(),
        },
    ];
    p.runtime
        .frame_labels
        .insert(FrameLabelKey::new(1, 3), "jump".into());
    let (bytes, report) = export_fla(&p).unwrap();
    assert_eq!((report.scenes, report.symbols), (2, 0));
    let dom = contents(&bytes, "DOMDocument.xml");
    for s in [
        r#"layerType="masked" parentLayerIndex="1""#,
        r#"layerType="mask" parentLayerIndex="0""#,
        r#"isDrawingObject="true""#,
        r#"name="jump" labelType="name""#,
    ] {
        assert!(dom.contains(s), "{dom}");
    }
    let got = read(&bytes);
    let scenes = got.scenes();
    assert_eq!(scenes.len(), 2);
    assert_eq!(scenes[0].name, "Первая");
    assert_eq!(scenes[1].name, "Second");
    assert!(got
        .layer_metadata
        .values()
        .any(|m| m.kind == LayerKind::Mask && m.locked));
    assert!(got
        .layer_metadata
        .values()
        .any(|m| m.mask_layer_id.is_some() && m.parent_folder_id.is_some()));
}

#[test]
fn shape_tweens_bake_into_editable_inbetweens() {
    let mut p = project();
    let Asset::Vector(v) = &mut p.assets[0] else {
        unreachable!()
    };
    v.paths.truncate(1);
    p.assets.push(Asset::Vector(VectorAsset {
        asset_id: 2,
        paths: vec![rect(14., 46.)],
        fill: Some(RED),
        stroke: None,
    }));
    let mut a = placed(Target::Asset(1), 0);
    a.tween = Tween::Shape {
        to_frame: 4,
        easing: Easing::Linear,
    };
    p.q0rgs[0].layers[0].placements = vec![a, placed(Target::Asset(2), 4)];
    let (bytes, report) = export_fla(&p).unwrap();
    assert_eq!(report.baked_frames, 3);
    let got = read(&bytes);
    assert_eq!(got.q0rgs[0].layers[0].keyframe_frames(), [0, 1, 2, 3, 4]);
    assert!(got.assets.iter().all(|v| matches!(v, Asset::Vector(_))));
    assert!(pixels(&got, 0) != pixels(&got, 2));
    for f in 0..=4 {
        assert!(
            pixels(&p, f) == pixels(&got, f),
            "morph differs on frame {f}"
        );
    }
}

#[test]
fn unsupported_features_are_reported_and_invalid_references_fail() {
    let mut p = project();
    p.q0rgs[0].script = "q0.log!(1)".into();
    let (bytes, report) = export_fla(&p).unwrap();
    assert!(report.warnings.iter().any(|w| w.contains("q0lang")));
    assert!(!contents(&bytes, "DOMDocument.xml").contains("q0.log"));
    p.assets.clear();
    assert!(export_fla(&p).is_err());
}

#[test]
fn cropped_pixel_layers_keep_their_stage_offset_and_alpha() {
    let mut p = project();
    let raster = q0s_format::pixels::RasterAsset::from_straight(
        1,
        -3,
        7,
        2,
        1,
        &[255, 0, 0, 255, 0, 128, 0, 128],
    );
    p.assets[0] = Asset::Raster(raster);
    p.q0rgs[0].layers[0].placements[0].transform.tx = 11.;
    let (bytes, report) = export_fla(&p).unwrap();
    assert_eq!(report.bitmaps, 1);
    let got = read(&bytes);
    let transform = got.q0rgs[0].layers[0].placements[0].transform;
    assert_eq!((transform.tx, transform.ty), (8., 7.));
    let Asset::Bitmap(bitmap) = &got.assets[0] else {
        unreachable!()
    };
    assert_eq!(bitmap.rgba.as_slice(), [255, 0, 0, 255, 0, 128, 0, 128]);
}

#[test]
fn text_source_and_stroke_styles_stay_editable() {
    let mut p = project();
    p.asset_names.insert(
        1,
        "\u{1f}q0text:2:{\"text\":\"q < a & b\",\"font\":\"Arial\",\"size\":26}".into(),
    );
    let Asset::Vector(mut outline) = p.assets[0].clone() else {
        unreachable!()
    };
    outline.asset_id = 2;
    outline.fill = None;
    outline.stroke = Some(Stroke {
        color: RED,
        width: 3.,
        cap: q0s_format::geom::CapShape::Square,
        join: q0s_format::geom::JoinShape::Bevel,
    });
    p.assets.push(Asset::Vector(outline));
    p.q0rgs[0].layers[0]
        .placements
        .push(placed(Target::Asset(2), 0));
    let (bytes, _) = export_fla(&p).unwrap();
    let dom = contents(&bytes, "DOMDocument.xml");
    assert!(dom.contains("<characters>q &lt; a &amp; b</characters>"));
    assert!(dom.contains(r#"face="Arial" size="26""#));
    assert!(dom.contains(r#"weight="3" caps="square" joints="bevel""#));
    assert!(!dom.contains("q0text"));
    let Asset::Vector(line) = &mut p.assets[1] else {
        unreachable!()
    };
    line.stroke.as_mut().unwrap().width = 0.;
    let (bytes, _) = export_fla(&p).unwrap();
    assert!(contents(&bytes, "DOMDocument.xml").contains(r#"scaleMode="none" weight="0""#));
}
