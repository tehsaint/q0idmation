use super::*;
use crate::app::Action;
use egui::{Event, PointerButton};
use q0s_format::v2::{CameraState, Tween};

fn pass(app: &mut EditorApp, ctx: &Context, events: Vec<Event>) -> (Rect, egui::FullOutput) {
    let output = ctx.run(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(820.0, 600.0))),
            events,
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| super::super::render(app, ui));
        },
    );
    let canvas = ctx
        .data(|d| d.get_temp::<Rect>(Id::new(crate::online::CANVAS_RECT)))
        .unwrap();
    (canvas, output)
}

fn has_center(output: &egui::FullOutput, point: Pos2) -> bool {
    output.shapes.iter().any(|s| matches!(&s.shape, Shape::Circle(c) if c.radius == 1.75 && c.center.distance(point) < 0.002))
}

fn editor() -> (EditorApp, Context, CameraState) {
    let ctx = Context::default();
    let mut app = EditorApp::default();
    crate::theme::install(&ctx);
    app.settings.theme.apply(&ctx);
    app.queue(Action::AddScene);
    app.flush_pending_actions();
    let mut pose = app.state.project.default_camera_state();
    pose.center_x += 67.0;
    pose.center_y -= 38.0;
    pose.zoom = 1.6;
    pose.rotation = 0.45;
    app.camera_mut().enabled = true;
    app.camera_mut().insert_key(0, pose);
    app.session.camera_track_selected = true;
    app.session.viewport.pan = q0s_format::v2::Vec2::new(35.0, 84.0);
    (app, ctx, pose)
}

fn rim(output: &egui::FullOutput) -> [Pos2; 4] {
    output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            Shape::Path(path)
                if path.closed && path.stroke.width == 2.6 && path.points.len() == 4 =>
            {
                Some(path.points.as_slice().try_into().unwrap())
            }
            _ => None,
        })
        .expect("camera frame")
}

fn button(at: Pos2, button: PointerButton, pressed: bool) -> Vec<Event> {
    vec![
        Event::PointerMoved(at),
        Event::PointerButton {
            pos: at,
            button,
            pressed,
            modifiers: Default::default(),
        },
    ]
}

// Inspect a real placement submitted to the painter, independently of the overlay.
fn add_image(app: &mut EditorApp) {
    use q0s_format::v2::{Asset, BitmapAsset, Placement, Target, Transform2D};
    let project = &mut app.state.project;
    project.assets.push(Asset::Bitmap(BitmapAsset {
        asset_id: 8,
        width: 100,
        height: 64,
        rgba: vec![255; 100 * 64 * 4].into(),
    }));
    let scene = project
        .q0rgs
        .iter_mut()
        .find(|q| q.q0rg_id == app.session.current_q0rg_id)
        .unwrap();
    scene.frame_count = 24;
    scene.layers[0].push_placement(Placement {
        target: Target::Asset(8),
        frame: 0,
        tween: Tween::None,
        transform: Transform2D {
            tx: 310.,
            ty: 188.,
            ..Transform2D::IDENTITY
        },
        fx: Default::default(),
        pivot: None,
        instance_id: 1,
    });
    app.state.mark_dirty();
}

fn image(output: &egui::FullOutput) -> [Pos2; 4] {
    output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            Shape::Mesh(m)
                if m.texture_id != egui::TextureId::default() && m.vertices.len() == 4 =>
            {
                Some(std::array::from_fn(|i| m.vertices[i].pos))
            }
            _ => None,
        })
        .expect("bitmap placement")
}

fn near(actual: Pos2, expected: Pos2) {
    assert!(
        actual.distance(expected) < 0.003,
        "{actual:?} expected {expected:?}"
    );
}

// Both the frame and the art must follow exactly the same editor gesture.
fn check_navigation(
    before: &egui::FullOutput,
    after: &egui::FullOutput,
    map: impl Fn(Pos2) -> Pos2,
) {
    for geometry in [rim, image] {
        for (p, q) in geometry(before).into_iter().zip(geometry(after)) {
            near(q, map(p));
        }
    }
}

#[test]
fn through_camera_keys_only_move_artwork_after_editor_pan_and_zoom() {
    let (mut app, ctx, pose) = editor();
    add_image(&mut app);
    app.camera_mut().insert_key(
        10,
        CameraState {
            center_x: 290.,
            center_y: 252.,
            zoom: 0.75,
            rotation: -0.72,
        },
    );
    app.camera_mut().keys[0].tween = Tween::Linear { to_frame: 10 };
    let original = app.state.project.clone();
    let scene = app.session.current_q0rg_id;
    let (canvas, free) = pass(&mut app, &ctx, vec![]);
    let size = vec2(
        f32::from(original.meta.stage_width),
        f32::from(original.meta.stage_height),
    );
    let fit = (canvas.width() * 0.9 / size.x).min(canvas.height() * 0.9 / size.y);
    app.session.viewport.toggle_camera_view();
    let pan = vec2(47., -31.);
    app.session.viewport.pan = q0s_format::v2::Vec2::new(pan.x, pan.y);
    app.session.viewport.zoom = 0.72;
    let scale = fit * app.session.viewport.zoom;
    let r = Rect::from_center_size(canvas.center() + pan, size * scale);
    for f in [0, 2, 7, 10, 3, 0] {
        app.session.current_frame = f;
        app.session.playing = f == 2 || f == 7;
        app.session.timeline_scrubbing = f == 3;
        app.session.camera_track_selected = f != 10;
        let (_, output) = pass(&mut app, &ctx, vec![]);
        assert_eq!(
            rim(&output),
            [
                r.left_top(),
                r.right_top(),
                r.right_bottom(),
                r.left_bottom()
            ]
        );
        let camera = original.camera_affine_in(scene, f);
        for (corner, (x, y)) in
            image(&output)
                .into_iter()
                .zip([(310., 188.), (410., 188.), (410., 252.), (310., 252.)])
        {
            let p = camera.apply(q0s_format::v2::Vec2::new(x, y));
            near(corner, r.min + vec2(p.x, p.y) * scale);
        }
    }
    app.session.viewport.toggle_camera_view();
    let (_, restored) = pass(&mut app, &ctx, vec![]);
    assert_eq!(rim(&free), rim(&restored));
    assert_eq!(image(&free), image(&restored));
    assert_eq!(app.camera().keys[0].state, pose);
    assert_eq!(app.state.project, original);
}

#[test]
fn through_camera_pan_and_wheel_move_the_frame_and_art_together_without_editing_keys() {
    let (mut app, ctx, _) = editor();
    add_image(&mut app);
    let original = app.state.project.clone();
    let history = app.history.snapshot_revision();
    let free = app.session.viewport;
    app.session.viewport.toggle_camera_view();
    let (canvas, first) = pass(&mut app, &ctx, vec![]);
    let start = canvas.center();
    let end = start + vec2(64., -32.);
    pass(&mut app, &ctx, vec![Event::PointerMoved(start)]);
    pass(&mut app, &ctx, button(start, PointerButton::Middle, true));
    let (_, panned) = pass(&mut app, &ctx, vec![Event::PointerMoved(end)]);
    check_navigation(&first, &panned, |p| p + (end - start));
    assert!(has_center(&panned, end));
    pass(&mut app, &ctx, button(end, PointerButton::Middle, false));
    let cursor = image(&panned)[0];
    pass(&mut app, &ctx, vec![Event::PointerMoved(cursor)]);
    let (_, zoomed) = pass(&mut app, &ctx, vec![Event::Scroll(vec2(0., 90.))]);
    assert!(app.session.viewport.zoom > 1.);
    check_navigation(&panned, &zoomed, |p| {
        cursor + (p - cursor) * app.session.viewport.zoom
    });
    near(image(&zoomed)[0], cursor);
    let p = app.session.stage_cursor.unwrap();
    near(pos2(p.x, p.y), pos2(310., 188.));
    assert!(app.session.camera_stage_drag.is_none());
    app.session.viewport.toggle_camera_view();
    assert_eq!(app.session.viewport.pan, free.pan);
    assert_eq!(app.session.viewport.zoom, free.zoom);
    assert_eq!(app.history.snapshot_revision(), history);
    assert_eq!(app.state.project, original);
}

#[test]
fn through_camera_pan_and_wheel_during_playback_keep_the_shot_composed() {
    let (mut app, ctx, _) = editor();
    add_image(&mut app);
    app.camera_mut().insert_key(
        10,
        CameraState {
            center_x: 298.,
            center_y: 245.,
            zoom: 0.8,
            rotation: -0.57,
        },
    );
    app.camera_mut().keys[0].tween = Tween::Linear { to_frame: 10 };
    app.session.viewport.toggle_camera_view();
    app.session.playing = true;
    app.session.camera_track_selected = false;
    let scene = app.session.current_q0rg_id;
    let project = app.state.project.clone();
    let (canvas, first) = pass(&mut app, &ctx, vec![]);
    let start = canvas.center() - vec2(40., 23.);
    let delta = vec2(8., -5.);
    pass(&mut app, &ctx, vec![Event::PointerMoved(start)]);
    pass(&mut app, &ctx, button(start, PointerButton::Middle, true));
    let pivot = start + 5. * delta;
    for f in 1..=10 {
        app.session.current_frame = f;
        let events = match f {
            1..=5 => vec![Event::PointerMoved(start + delta * f as f32)],
            6 => button(pivot, PointerButton::Middle, false),
            7 => vec![Event::Scroll(vec2(0., -150.))],
            _ => vec![],
        };
        let (_, out) = pass(&mut app, &ctx, events);
        let zoom = app.session.viewport.zoom;
        let pan = delta * f.min(5) as f32;
        for (before, after) in rim(&first).into_iter().zip(rim(&out)) {
            near(after, pivot + (before + pan - pivot) * zoom);
        }
        // Deproject the painted object relative to the visible frame, even
        // while editor navigation and the animated camera change together.
        let [tl, tr, _, _] = rim(&out);
        let scale = (tr.x - tl.x) / f32::from(project.meta.stage_width);
        let point = project
            .camera_affine_in(scene, f)
            .apply(q0s_format::v2::Vec2::new(310., 188.));
        near(image(&out)[0], tl + vec2(point.x, point.y) * scale);
    }
    assert!(app.session.viewport.zoom < 1.);
    assert_eq!(app.state.project, project);
}

#[test]
fn through_camera_corner_drags_scale_and_turn_the_world_on_the_release_frame() {
    for rotate in [false, true] {
        let (mut app, ctx, pose) = editor();
        add_image(&mut app);
        app.session.viewport.toggle_camera_view();
        // The handles and their pivot must be on the navigated frame.
        app.session.viewport.zoom = 0.75;
        app.session.viewport.pan = q0s_format::v2::Vec2::new(-44., 29.);
        let (canvas, first) = pass(&mut app, &ctx, vec![]);
        let center = canvas.center() + vec2(-44., 29.);
        let corner = rim(&first)[1];
        let start = if rotate {
            corner + (corner - center).normalized() * 17.
        } else {
            corner
        };
        pass(&mut app, &ctx, button(start, PointerButton::Primary, true));
        for (t, release) in [(0.24, false), (0.45, true)] {
            let move_point = |p: Pos2| {
                let d = p - center;
                if rotate {
                    center + egui::emath::Rot2::from_angle(t) * d
                } else {
                    center + d * (1. - t)
                }
            };
            let end = move_point(start);
            let events = if release {
                button(end, PointerButton::Primary, false)
            } else {
                vec![Event::PointerMoved(end)]
            };
            let (_, out) = pass(&mut app, &ctx, events);
            assert_eq!(rim(&out), rim(&first));
            for (after, before) in image(&out).into_iter().zip(image(&first)) {
                near(after, move_point(before));
            }
            let key = app.camera().keys[0].state;
            if rotate {
                assert!((key.rotation - (pose.rotation - t)).abs() < 1e-5);
            } else {
                assert!((key.zoom - pose.zoom * (1. - t)).abs() < 1e-5);
            }
        }
        assert!(app.session.camera_stage_drag.is_none());
    }
}

#[test]
fn through_camera_selects_and_paints_at_the_visible_image_after_navigation() {
    use crate::state::{Selection, Tool, ToolState};
    let (mut app, ctx, _) = editor();
    add_image(&mut app);
    app.session.viewport.toggle_camera_view();
    app.session.viewport.pan = q0s_format::v2::Vec2::new(50., -22.);
    app.session.viewport.zoom = 1.3;
    app.session.camera_track_selected = false;
    app.session.current_tool = Tool::Select;
    let (_, first) = pass(&mut app, &ctx, vec![]);
    let [tl, _, br, _] = image(&first);
    let point = tl.lerp(br, 0.5);
    for down in [true, false] {
        pass(&mut app, &ctx, button(point, PointerButton::Primary, down));
        app.flush_pending_actions();
    }
    assert!(!matches!(app.session.selection, Selection::None));
    app.session.selection = Selection::None;
    app.session.current_tool = Tool::Brush;
    app.session.brush_mode = crate::advanced_brush::BrushMode::Classic;
    app.session.brush.smoothing = 0;
    pass(&mut app, &ctx, button(tl, PointerButton::Primary, true));
    pass(&mut app, &ctx, vec![Event::PointerMoved(br)]);
    let ToolState::BrushDrawing { stroke } = &app.session.tool_state else {
        panic!("brush did not start")
    };
    let sample = |i: usize| {
        let p = stroke.samples[i].position;
        pos2(p.x, p.y)
    };
    near(sample(0), pos2(310., 188.));
    near(sample(stroke.samples.len() - 1), pos2(410., 252.));
    pass(&mut app, &ctx, button(br, PointerButton::Primary, false));
    app.flush_pending_actions();
    assert!(app
        .state
        .project
        .assets
        .iter()
        .any(|a| matches!(a, q0s_format::v2::Asset::Vector(_))));
}

#[test]
fn through_camera_keeps_the_shot_while_editing_a_symbol_in_place() {
    use q0s_format::v2::{Target, Transform2D};
    let (mut app, ctx, pose) = editor();
    add_image(&mut app);
    app.session.camera_track_selected = false;
    app.session.viewport.toggle_camera_view();
    let scene = app.session.current_q0rg_id;
    let q = app
        .state
        .project
        .q0rgs
        .iter_mut()
        .find(|q| q.q0rg_id == scene)
        .unwrap();
    let mut child = q.clone();
    child.q0rg_id = 99;
    child.layers[0].placements[0].transform = Transform2D::IDENTITY;
    let layer_id = q.layers[0].layer_id;
    let parent = &mut q.layers[0].placements[0];
    parent.target = Target::Q0rg(99);
    parent.transform.rotation = 0.21;
    parent.transform.sy = 0.72;
    app.state.project.q0rgs.push(child);
    app.camera_mut().insert_key(
        10,
        CameraState {
            center_x: 240.,
            rotation: 0.9,
            ..pose
        },
    );
    app.session.current_frame = 10;
    let (_, first) = pass(&mut app, &ctx, vec![]);
    app.queue(Action::EnterQ0rgInPlace {
        q0rg_id: 99,
        layer_id,
        placement_idx: 0,
    });
    app.flush_pending_actions();
    assert_eq!(app.session.current_q0rg_id, 99);
    app.session.current_frame = 3;
    let (_, inside) = pass(&mut app, &ctx, vec![Event::PointerMoved(image(&first)[0])]);
    assert_eq!(rim(&first), rim(&inside));
    for (a, b) in image(&inside).into_iter().zip(image(&first)) {
        near(a, b);
    }
    let p = app.session.stage_cursor.unwrap();
    near(pos2(p.x, p.y), Pos2::ZERO);
    app.queue(Action::ExitQ0rg);
    app.flush_pending_actions();
    let (_, after) = pass(&mut app, &ctx, vec![]);
    assert_eq!(image(&first), image(&after));
}

#[test]
fn through_camera_keeps_the_perspective_of_3d_handles_at_different_depths() {
    use q0s_format::{
        three::{frame, V3},
        transform::Affine,
    };
    let (mut app, _, _) = editor();
    app.session.viewport.toggle_camera_view();
    let scene = app.session.current_q0rg_id;
    let project = &app.state.project;
    let base = StageView {
        origin: pos2(132., 75.),
        scale: 1.3,
        stage_rect: Rect::EVERYTHING,
        edit_transform: Affine::IDENTITY,
    };
    let view = StageView {
        edit_transform: projection(&app).unwrap(),
        ..base
    };
    let handles = crate::tools3d::stage_view3d(&app, &view);
    let mut look = frame::scene_look(project, scene, 0, |_| None);
    look.apply_timeline_camera(project, scene, 0);
    let expected = look.view(project, base.screen_transform(), [1, 1]);
    for z in [-80., 0., 120.] {
        let point = V3::new(380., 210., z);
        let [x, y, _] = handles.project(point).unwrap();
        let [a, b, _] = expected.project(point).unwrap();
        near(pos2(x, y), pos2(a, b));
    }
}

#[test]
fn through_camera_space_pinch_and_fit_keep_the_art_registered_to_the_frame() {
    use egui::{TouchDeviceId, TouchId, TouchPhase};
    let (mut app, ctx, _) = editor();
    add_image(&mut app);
    let original = app.state.project.clone();
    app.session.viewport.toggle_camera_view();
    let (canvas, first) = pass(&mut app, &ctx, vec![]);
    let c = canvas.center();
    let space = |pressed| Event::Key {
        key: egui::Key::Space,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Default::default(),
    };
    pass(&mut app, &ctx, vec![Event::PointerMoved(c), space(true)]);
    pass(&mut app, &ctx, button(c, PointerButton::Primary, true));
    let d = vec2(-55., 27.);
    let (_, panned) = pass(&mut app, &ctx, vec![Event::PointerMoved(c + d)]);
    check_navigation(&first, &panned, |p| p + d);
    pass(&mut app, &ctx, button(c + d, PointerButton::Primary, false));
    pass(&mut app, &ctx, vec![space(false), Event::PointerMoved(c)]);
    let fingers = |phase, p: Pos2, gap: f32| {
        [(-1., 0), (1., 1)]
            .into_iter()
            .map(|(dir, id)| Event::Touch {
                device_id: TouchDeviceId(1),
                id: TouchId(id),
                phase,
                pos: p + vec2(dir * gap, 0.),
                force: None,
            })
            .collect()
    };
    pass(&mut app, &ctx, fingers(TouchPhase::Start, c, 40.));
    let (_, touch) = pass(
        &mut app,
        &ctx,
        fingers(TouchPhase::Move, c + vec2(22., 14.), 58.),
    );
    assert!(app.session.viewport.zoom > 1.3);
    check_navigation(&panned, &touch, |p| c + vec2(22., 14.) + (p - c) * 1.45);
    pass(
        &mut app,
        &ctx,
        fingers(TouchPhase::End, c + vec2(22., 14.), 58.),
    );
    app.queue(Action::ZoomReset);
    app.flush_pending_actions();
    for _ in 0..30 {
        let (_, out) = pass(&mut app, &ctx, vec![]);
        let v = app.session.viewport;
        check_navigation(&first, &out, |p| {
            c + vec2(v.pan.x, v.pan.y) + (p - c) * v.zoom
        });
    }
    let (_, reset) = pass(&mut app, &ctx, vec![]);
    assert_eq!(rim(&reset), rim(&first));
    assert_eq!(image(&reset), image(&first));
    assert_eq!(app.state.project, original);
}

#[test]
fn through_camera_holds_camera_parented_art_and_restores_the_view_on_disable() {
    use q0s_format::parenting::{set_parent, CAMERA_LAYER};
    let (mut app, ctx, _) = editor();
    add_image(&mut app);
    let scene = app.session.current_q0rg_id;
    let layer = app
        .state
        .project
        .q0rgs
        .iter()
        .find(|q| q.q0rg_id == scene)
        .unwrap()
        .layers[0]
        .layer_id;
    set_parent(&mut app.state.project, scene, layer, Some(CAMERA_LAYER)).unwrap();
    app.session.viewport.zoom = 1.8;
    let free = app.session.viewport;
    app.session.viewport.toggle_camera_view();
    let (_, first) = pass(&mut app, &ctx, vec![]);
    app.camera_mut().insert_key(
        8,
        CameraState {
            center_x: -1500.,
            center_y: 650.,
            zoom: 2.35,
            rotation: 1.6,
        },
    );
    app.state.mark_dirty();
    app.session.current_frame = 8;
    let (_, moved) = pass(&mut app, &ctx, vec![]);
    assert_eq!(rim(&first), rim(&moved));
    for (a, b) in image(&first).into_iter().zip(image(&moved)) {
        near(a, b);
    }
    app.camera_mut().enabled = false;
    app.state.mark_dirty();
    pass(&mut app, &ctx, vec![]);
    assert!(!app.session.viewport.through_camera());
    assert_eq!(app.session.viewport.pan, free.pan);
    assert_eq!(app.session.viewport.zoom, free.zoom);
}

#[test]
fn through_camera_fits_large_stages_and_zooms_out_around_the_cursor() {
    let (mut app, ctx, _) = editor();
    app.state.project.meta.stage_width = 16384;
    app.state.project.meta.stage_height = 9216;
    let pose = app.state.project.default_camera_state();
    app.camera_mut().keys[0].state = pose;
    app.session.viewport.toggle_camera_view();
    let (canvas, initial) = pass(&mut app, &ctx, vec![]);
    let bounds = rim(&initial);
    assert!(canvas.contains(bounds[0]) && canvas.contains(bounds[2]));
    let p = canvas.center() + vec2(65., 88.);
    pass(&mut app, &ctx, vec![Event::PointerMoved(p)]);
    let a = app.session.stage_cursor.unwrap();
    let (_, out) = pass(&mut app, &ctx, vec![Event::Scroll(vec2(0., -110.))]);
    let b = app.session.stage_cursor.unwrap();
    assert!(app.session.viewport.zoom < 1.);
    near(pos2(a.x, a.y), pos2(b.x, b.y));
    for (before, after) in bounds.into_iter().zip(rim(&out)) {
        near(after, p + (before - p) * app.session.viewport.zoom);
    }
}

#[test]
fn camera_turn_crosses_the_negative_x_axis_without_a_full_turn() {
    let (mut app, ctx, _) = editor();
    let mut pose = app.state.project.default_camera_state();
    pose.zoom = 1.6;
    app.session.viewport.pan = Default::default();
    let size = vec2(
        f32::from(app.state.project.meta.stage_width),
        f32::from(app.state.project.meta.stage_height),
    );
    pose.rotation = size.y.atan2(size.x) - 0.08;
    app.camera_mut().keys[0].state = pose;
    let (canvas, _) = pass(&mut app, &ctx, vec![]);
    let scale = (canvas.width() * 0.9 / size.x).min(canvas.height() * 0.9 / size.y);
    let radius = size.length() * scale / (2.0 * pose.zoom) + 17.0;
    let at =
        |turn: f32| canvas.center() + Vec2::angled(std::f32::consts::PI - 0.08 + turn) * radius;
    let button = |pos, pressed| Event::PointerButton {
        pos,
        pressed,
        button: PointerButton::Primary,
        modifiers: Default::default(),
    };
    pass(
        &mut app,
        &ctx,
        vec![Event::PointerMoved(at(0.0)), button(at(0.0), true)],
    );
    for turn in [0.14, 0.45, 0.02, -0.18, 0.3] {
        pass(&mut app, &ctx, vec![Event::PointerMoved(at(turn))]);
        assert_eq!(
            app.session.camera_stage_drag.unwrap().mode,
            CameraDragMode::Rotate
        );
        let current = app.camera().keys[0].state;
        assert!(
            (current.rotation - pose.rotation - turn).abs() < 0.0001,
            "{current:?}"
        );
    }
    pass(
        &mut app,
        &ctx,
        vec![Event::PointerMoved(at(0.33)), button(at(0.33), false)],
    );
    assert!((app.camera().keys[0].state.rotation - pose.rotation - 0.33).abs() < 0.0001);
    assert!(app.session.camera_stage_drag.is_none());
}

#[test]
fn dragging_the_centered_camera_updates_only_the_active_scene_without_lag() {
    let (mut app, ctx, pose) = editor();
    add_image(&mut app);
    app.session.viewport.toggle_camera_view();
    let original = app.state.project.clone();
    let (canvas, first) = pass(&mut app, &ctx, vec![]);
    let start = canvas.center();
    let button = |pos, pressed| Event::PointerButton {
        pos,
        pressed,
        button: PointerButton::Primary,
        modifiers: Default::default(),
    };
    pass(
        &mut app,
        &ctx,
        vec![Event::PointerMoved(start), button(start, true)],
    );
    let to = start + vec2(75.0, 28.0);
    let (_, output) = pass(&mut app, &ctx, vec![Event::PointerMoved(to)]);
    assert!(has_center(&output, start));
    let moved = app.camera().keys[0].state;
    assert_ne!(moved, pose);
    near(image(&output)[0], image(&first)[0] + (to - start));
    assert_eq!(rim(&output), rim(&first));
    let end = to + vec2(10.0, 8.0);
    let (_, output) = pass(
        &mut app,
        &ctx,
        vec![Event::PointerMoved(end), button(end, false)],
    );
    assert!(has_center(&output, start));
    near(image(&output)[0], image(&first)[0] + (end - start));
    assert_eq!(rim(&output), rim(&first));
    assert_eq!(app.state.project.runtime.camera, original.runtime.camera);
    assert!(app.session.camera_stage_drag.is_none());
    app.queue(Action::Undo);
    app.flush_pending_actions();
    assert_eq!(app.state.project, original);
}
