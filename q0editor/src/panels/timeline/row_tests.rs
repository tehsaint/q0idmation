use super::*;
use egui::{Context, Event, Key, Pos2};
use q0s_format::v2::{LayerKind, LayerMetadata};

fn key(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    }
}

fn pointer(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    }
}

fn pass(app: &mut EditorApp, ctx: &Context, events: Vec<Event>) -> egui::FullOutput {
    let out = ctx.run(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1300.0, 320.0))),
            events,
            ..Default::default()
        },
        |ctx| {
            crate::panels::menu::handle_global_shortcuts(app, ctx);
            egui::CentralPanel::default()
                .frame(egui::Frame::none())
                .show(ctx, |ui| render(app, ui));
        },
    );
    app.flush_pending_actions();
    out
}

fn setup(kind: LayerKind) -> (EditorApp, Context, Pos2) {
    let mut app = EditorApp::default();
    let ctx = Context::default();
    crate::theme::install(&ctx);
    app.settings.theme.apply(&ctx);
    app.settings.timeline_layer_width = 192;
    app.settings.timeline_row_height = 26.0;
    app.settings.timeline_parenting_view = false;
    app.settings.timeline_motion = true;
    let q = app.session.current_q0rg_id;
    let layer = &mut app.state.project.q0rgs[0].layers[0];
    layer.name = "лунный свет 🌙".into();
    let layer_id = layer.layer_id;
    app.state.project.layer_metadata.insert(
        q0s_format::v2::LayerKey::new(q, layer_id),
        LayerMetadata {
            kind,
            ..Default::default()
        },
    );
    pass(&mut app, &ctx, vec![]);
    pass(&mut app, &ctx, vec![]);
    let body = ctx
        .data(|data| data.get_temp::<Rect>(body_frames_id(q)))
        .unwrap();
    let pos = pos2(body.left() - 150.0, body.top() + 13.0);
    (app, ctx, pos)
}

fn double_click(app: &mut EditorApp, ctx: &Context, pos: Pos2) -> egui::FullOutput {
    let click = |app: &mut EditorApp| {
        pass(app, ctx, vec![Event::PointerMoved(pos), pointer(pos, true)]);
        pass(app, ctx, vec![pointer(pos, false)])
    };
    click(app);
    let opened = click(app);
    assert!(app.session.layer_rename.is_some());
    assert!(ctx.wants_keyboard_input());
    opened
}

#[test]
fn double_click_keeps_accesskit_focus_valid_on_the_release_frame() {
    let (mut app, ctx, pos) = setup(LayerKind::Normal);
    ctx.enable_accesskit();
    let opened = double_click(&mut app, &ctx, pos);
    let focused = |out: egui::FullOutput, name: &str| {
        let update = out.platform_output.accesskit_update.unwrap();
        let (_, node) = update
            .nodes
            .iter()
            .find(|(id, _)| *id == update.focus)
            .expect("the focused layer name must exist before handing the frame to AccessKit");
        assert_eq!(node.role(), egui::accesskit::Role::TextInput);
        assert_eq!(node.value(), Some(name));
        update.focus
    };
    let id = focused(opened, "лунный свет 🌙");
    let typed = pass(&mut app, &ctx, vec![Event::Text("небо".into())]);
    assert_eq!(focused(typed, "небо"), id);
    let closed = pass(&mut app, &ctx, vec![key(Key::Enter)]);
    let update = closed.platform_output.accesskit_update.unwrap();
    assert!(update.nodes.iter().any(|(id, _)| *id == update.focus));
    assert_ne!(update.focus, id);
    assert_eq!(app.state.project.q0rgs[0].layers[0].name, "небо");
}

#[test]
fn inline_rename_replaces_the_entire_name_and_is_one_undo() {
    for kind in [LayerKind::Normal, LayerKind::Folder, LayerKind::Mask] {
        let (mut app, ctx, pos) = setup(kind);
        let original = app.state.project.clone();
        let snapshots = app.history.snapshot_revision();
        double_click(&mut app, &ctx, pos);
        let id = ctx.memory(|mem| mem.focused()).unwrap();
        let state = egui::text_edit::TextEditState::load(&ctx, id).unwrap();
        let selected = state.cursor.char_range().unwrap().sorted();
        assert_eq!(selected[0].index, 0);
        assert_eq!(selected[1].index, "лунный свет 🌙".chars().count());
        let out = pass(&mut app, &ctx, vec![Event::Text("нов".into())]);
        let ime = out.platform_output.ime.expect("focus in the layer row");
        assert!(ime.rect.contains(pos), "{:?} vs {pos:?}", ime.rect);
        assert!(ime.rect.right() < 192.0 - 58.0);
        pass(&mut app, &ctx, vec![Event::Text("ый".into())]);
        assert_eq!(app.session.layer_rename.as_ref().unwrap().draft, "новый");
        assert_eq!(app.history.snapshot_revision(), snapshots);
        pass(&mut app, &ctx, vec![key(Key::Enter)]);
        assert!(app.session.layer_rename.is_none());
        assert!(!ctx.wants_keyboard_input());
        assert_eq!(app.state.project.q0rgs[0].layers[0].name, "новый");
        assert_eq!(app.history.snapshot_revision(), snapshots + 1);
        app.handle(&ctx, Action::Undo);
        assert!(app.state.project == original);
    }
}

#[test]
fn rename_escape_preserves_layer_selection_and_drag_only_selects_text() {
    let (mut app, ctx, pos) = setup(LayerKind::Normal);
    double_click(&mut app, &ctx, pos);
    let selection = app.session.timeline_layer_selection;
    for _ in 0..18 {
        pass(&mut app, &ctx, vec![]);
    }
    pass(&mut app, &ctx, vec![pointer(pos, true)]);
    let end = pos + vec2(35.0, 0.0);
    pass(&mut app, &ctx, vec![Event::PointerMoved(end)]);
    assert!(app.session.timeline_layer_drag.is_none());
    pass(&mut app, &ctx, vec![pointer(end, false)]);
    pass(&mut app, &ctx, vec![Event::Text("X".into())]);
    let draft = &app.session.layer_rename.as_ref().unwrap().draft;
    assert!(draft.contains('X') && draft != "X", "{draft}");
    pass(&mut app, &ctx, vec![key(Key::Escape)]);
    assert!(app.session.layer_rename.is_none());
    assert_eq!(app.session.timeline_layer_selection, selection);
    assert_eq!(app.state.project.q0rgs[0].layers[0].name, "лунный свет 🌙");
}

#[test]
fn rename_f2_paste_and_click_elsewhere_even_in_a_tiny_row() {
    let (mut app, ctx, _) = setup(LayerKind::Mask);
    app.settings.timeline_motion = false;
    app.settings.timeline_layer_width = 112;
    app.settings.timeline_row_height = 16.0;
    app.settings.timeline_parenting_view = true;
    app.session.timeline_layer_selection =
        Some(TimelineLayerSelection::single(app.session.current_layer_id));
    let out = pass(&mut app, &ctx, vec![key(Key::F2)]);
    let ime = out.platform_output.ime.unwrap();
    let frames = ctx
        .data(|data| data.get_temp::<Rect>(body_frames_id(app.session.current_q0rg_id)))
        .unwrap();
    let controls = frames.left() - 81.0 - crate::layer_parenting_ui::COLUMN_WIDTH;
    assert!(ime.rect.right() < controls && ime.rect.width() >= 25.0);
    pass(&mut app, &ctx, vec![Event::Paste("  облака  ".into())]);
    let outside = pos2(300.0, ime.rect.center().y);
    pass(
        &mut app,
        &ctx,
        vec![Event::PointerMoved(outside), pointer(outside, true)],
    );
    pass(&mut app, &ctx, vec![pointer(outside, false)]);
    assert_eq!(app.state.project.q0rgs[0].layers[0].name, "облака");
    assert!(app.session.layer_rename.is_none());
}

#[test]
fn rename_frame_eases_both_ways_without_moving_the_timeline() {
    let (mut app, ctx, pos) = setup(LayerKind::Normal);
    double_click(&mut app, &ctx, pos);
    let body_id = body_frames_id(app.session.current_q0rg_id);
    let body = ctx.data(|data| data.get_temp::<Rect>(body_id));
    let width = |output: egui::FullOutput| {
        output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::LineSegment { points, stroke }
                    if (stroke.width - 1.5).abs() < 0.01
                        && (points[0].y - (pos.y + 10.5)).abs() < 0.1
                        && (points[0].x - 26.5).abs() < 0.1 =>
                {
                    Some(points[1].x - points[0].x)
                }
                _ => None,
            })
            .unwrap_or_default()
    };
    let mut frames = Vec::new();
    for i in 0..28 {
        let events = if i == 13 {
            vec![key(Key::Escape)]
        } else {
            vec![]
        };
        frames.push(width(pass(&mut app, &ctx, events)));
        assert_eq!(ctx.data(|data| data.get_temp::<Rect>(body_id)), body);
    }
    assert!(
        frames[0] > 0.0 && frames[0] < frames[5] && frames[5] < frames[12],
        "{frames:?}"
    );
    assert!(
        frames[14] > frames[19] && frames[19] > frames[27],
        "{frames:?}"
    );
    assert_eq!(frames[27], 0.0);
}

#[test]
fn context_menu_rename_can_be_cleared_without_an_empty_name_or_undo() {
    let (mut app, ctx, pos) = setup(LayerKind::Normal);
    let snapshots = app.history.snapshot_revision();
    for pressed in [true, false] {
        pass(
            &mut app,
            &ctx,
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Secondary,
                    pressed,
                    modifiers: Default::default(),
                },
            ],
        );
    }
    let out = pass(&mut app, &ctx, vec![]);
    let at = out
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Text(text) if text.galley.text() == "Rename layer" => {
                Some(text.visual_bounding_rect().center())
            }
            _ => None,
        })
        .expect("layer menu");
    for pressed in [true, false] {
        pass(
            &mut app,
            &ctx,
            vec![Event::PointerMoved(at), pointer(at, pressed)],
        );
    }
    pass(&mut app, &ctx, vec![key(Key::Backspace)]);
    assert!(app.session.layer_rename.as_ref().unwrap().draft.is_empty());
    pass(&mut app, &ctx, vec![key(Key::Enter)]);
    assert!(app.session.layer_rename.is_none());
    assert_eq!(app.state.project.q0rgs[0].layers[0].name, "лунный свет 🌙");
    assert_eq!(app.history.snapshot_revision(), snapshots);
}

#[test]
fn camera_center_button_only_changes_the_view() {
    for parenting in [false, true] {
        let (mut app, ctx, _) = setup(LayerKind::Normal);
        app.camera_mut().enabled = true;
        app.settings.timeline_parenting_view = parenting;
        app.settings.timeline_layer_width = 112;
        app.settings.timeline_row_height = 16.0;
        let before = app.state.project.clone();
        let history = app.history.snapshot_revision();
        let selection = app.session.timeline_layer_selection.clone();
        pass(&mut app, &ctx, vec![]);
        let body = ctx
            .data(|d| d.get_temp::<Rect>(body_frames_id(app.session.current_q0rg_id)))
            .unwrap();
        let point = pos2(body.left() - 16.0, body.top() + 8.0);
        for on in [true, false] {
            for down in [true, false] {
                pass(
                    &mut app,
                    &ctx,
                    vec![Event::PointerMoved(point), pointer(point, down)],
                );
            }
            assert_eq!(app.session.viewport.through_camera(), on);
            assert_eq!(app.session.timeline_layer_selection, selection);
            assert!(!app.camera_track_is_selected());
            assert_eq!(app.state.project, before);
            assert_eq!(app.history.snapshot_revision(), history);
        }
    }
}
