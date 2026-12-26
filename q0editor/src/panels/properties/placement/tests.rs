use q0s_format::v2::{Asset, GlowFx, Rgba};

use crate::state::Selection;

use super::edit::apply_placement_edit_at_frame;
use super::*;

#[test]
fn properties_transform_on_held_object_creates_current_keyframe() {
    let mut app = EditorApp::default();
    app.state.project.q0rgs[0].frame_count = 12;
    app.state.project.q0rgs[0].layers[0].placements = vec![q0s_format::v2::Placement {
        pivot: None,
        instance_id: 0,
        frame: 0,
        target: q0s_format::v2::Target::Asset(77),
        transform: q0s_format::v2::Transform2D::IDENTITY,
        tween: q0s_format::v2::Tween::None,
        fx: Default::default(),
    }];
    let changed = q0s_format::v2::Transform2D {
        tx: 42.0,
        ty: 13.0,
        ..q0s_format::v2::Transform2D::IDENTITY
    };

    let changed_fx = PlacementFx {
        opacity: 0.6,
        glow: Some(GlowFx {
            color: Rgba {
                r: 255,
                g: 0,
                b: 0,
                a: 255,
            },
            radius_x: 8.0,
            radius_y: 8.0,
            strength: 1.0,
            quality: 3,
        }),
        ..Default::default()
    };
    let new_idx = apply_placement_edit_at_frame(
        &mut app,
        PlacementRef {
            q0rg_id: 1,
            layer_id: 1,
            placement_idx: 0,
        },
        5,
        changed,
        changed_fx,
    )
    .expect("properties edit must create keyframe");

    let layer = &app.state.project.q0rgs[0].layers[0];
    assert_eq!(new_idx, 1);
    assert_eq!(layer.placements[0].frame, 0);
    assert_eq!(
        layer.placements[0].transform,
        q0s_format::v2::Transform2D::IDENTITY
    );
    assert_eq!(layer.placements[1].frame, 5);
    assert_eq!(layer.placements[1].transform, changed);
    assert_eq!(layer.placements[1].fx, changed_fx);
    assert!(layer.placements[0].fx.is_identity());
}

#[test]
fn editing_fx_on_parented_symbol_keeps_parent_local_transform() {
    let mut app = EditorApp::default();
    let child_q0rg_id = 2;
    app.state
        .project
        .assets
        .push(Asset::Vector(q0s_format::v2::VectorAsset {
            asset_id: 1,
            paths: vec![q0s_format::v2::Path {
                anchors: [(-10.0, -10.0), (10.0, -10.0), (10.0, 10.0), (-10.0, 10.0)]
                    .into_iter()
                    .map(|(x, y)| q0s_format::v2::Anchor {
                        point: q0s_format::v2::Vec2::new(x, y),
                        in_handle: None,
                        out_handle: None,
                    })
                    .collect(),
                closed: true,
            }],
            fill: Some(Rgba {
                r: 255,
                g: 255,
                b: 255,
                a: 255,
            }),
            stroke: None,
        }));
    app.state.project.q0rgs.push(q0s_format::v2::Q0rg {
        q0rg_id: child_q0rg_id,
        name: "Cube".into(),
        frame_count: 1,
        script: String::new(),
        layers: vec![q0s_format::v2::Layer {
            layer_id: 1,
            timeline_frame_count: None,
            name: "art".into(),
            explicit_keyframes: vec![0],
            placements: vec![q0s_format::v2::Placement {
                pivot: None,
                instance_id: 0,
                frame: 0,
                target: Target::Asset(1),
                transform: q0s_format::v2::Transform2D::IDENTITY,
                tween: q0s_format::v2::Tween::None,
                fx: PlacementFx::default(),
            }],
        }],
    });
    let q0rg_id = app.state.project.meta.entry_q0rg_id;
    app.state.project.q0rgs[0].layers = vec![
        q0s_format::v2::Layer {
            layer_id: 1,
            timeline_frame_count: None,
            name: "parent".into(),
            explicit_keyframes: vec![0],
            placements: vec![q0s_format::v2::Placement {
                pivot: None,
                instance_id: 10,
                frame: 0,
                target: Target::Asset(1),
                transform: q0s_format::v2::Transform2D {
                    tx: 250.0,
                    ty: 180.0,
                    ..q0s_format::v2::Transform2D::IDENTITY
                },
                tween: q0s_format::v2::Tween::None,
                fx: PlacementFx::default(),
            }],
        },
        q0s_format::v2::Layer {
            layer_id: 2,
            timeline_frame_count: None,
            name: "child".into(),
            explicit_keyframes: vec![0],
            placements: vec![q0s_format::v2::Placement {
                pivot: None,
                instance_id: 20,
                frame: 0,
                target: Target::Q0rg(child_q0rg_id),
                transform: q0s_format::v2::Transform2D {
                    tx: 300.0,
                    ty: 200.0,
                    ..q0s_format::v2::Transform2D::IDENTITY
                },
                tween: q0s_format::v2::Tween::None,
                fx: PlacementFx::default(),
            }],
        },
    ];
    q0s_format::parenting::set_parent(&mut app.state.project, q0rg_id, 2, Some(1))
        .expect("parent child layer to parent layer");
    let local_before = app.state.project.q0rgs[0].layers[1].placements[0].transform;
    assert!((local_before.tx - 50.0).abs() < 1.0e-3);
    assert!((local_before.ty - 20.0).abs() < 1.0e-3);

    app.session.current_q0rg_id = q0rg_id;
    app.session.current_layer_id = 2;
    app.session.current_frame = 0;
    app.session.selection = Selection::Placement {
        q0rg_id,
        layer_id: 2,
        placement_idx: 0,
    };

    let ctx = egui::Context::default();
    let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(400.0, 2000.0));
    let mut toggle_pos = None;
    // Locate the "Tint Color Effect" widget position from the rendered text galley.
    let output = ctx.run(
        egui::RawInput {
            screen_rect: Some(rect),
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                render(&mut app, ui, q0rg_id, 2, 0);
            });
        },
    );
    for clipped in &output.shapes {
        if let egui::Shape::Text(text) = &clipped.shape {
            if text.galley.text().contains("Tint Color Effect") {
                toggle_pos = Some(text.pos + egui::vec2(10.0, 6.0));
                break;
            }
        }
    }
    let click_at = toggle_pos.expect("Tint Color Effect toggle must render");
    for events in [
        vec![
            egui::Event::PointerMoved(click_at),
            egui::Event::PointerButton {
                pos: click_at,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
        vec![
            egui::Event::PointerMoved(click_at),
            egui::Event::PointerButton {
                pos: click_at,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    ] {
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(rect),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    render(&mut app, ui, q0rg_id, 2, 0);
                });
            },
        );
    }

    let after = &app.state.project.q0rgs[0].layers[1].placements[0];
    assert!(after.fx.tint.is_some(), "Tint FX must have been enabled");
    assert!(
        (after.transform.tx - local_before.tx).abs() < 1.0e-3
            && (after.transform.ty - local_before.ty).abs() < 1.0e-3,
        "enabling FX on a parented symbol must keep its parent-local transform ({:?}), got {:?}",
        local_before,
        after.transform
    );
    let (stage_after, _) =
        crate::tools::placement_transform_for_edit(&app.state.project, q0rg_id, 2, 0, 0)
            .expect("stage transform");
    assert!(
        (stage_after.tx - 300.0).abs() < 1.0e-3 && (stage_after.ty - 200.0).abs() < 1.0e-3,
        "parented symbol must stay at (300, 200) on stage after enabling FX, got ({}, {})",
        stage_after.tx,
        stage_after.ty
    );
}
