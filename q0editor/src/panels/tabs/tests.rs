use super::*;

fn pointer(pos: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    }
}

fn label(out: &egui::FullOutput, title: &str) -> egui::Pos2 {
    out.shapes
        .iter()
        .find_map(|item| match &item.shape {
            egui::Shape::Text(text) if text.galley.job.text == title => {
                Some(text.visual_bounding_rect().center())
            }
            _ => None,
        })
        .expect("visible tab label")
}

fn projects() -> (Context, EditorApp, Vec<u64>) {
    let ctx = Context::default();
    crate::theme::install(&ctx);
    crate::q0lang::fonts::install(&ctx, "Consolas");
    let mut app = EditorApp::default();
    app.settings = Default::default();
    app.settings.theme.apply(&ctx);
    let ids = ["one", "another project with a wide name", "end"].map(|name| {
        let mut project = crate::state::default_project();
        project.meta.name = name.into();
        app.open_online_project(project).unwrap()
    });
    (ctx, app, ids.to_vec())
}

fn frame(
    ctx: &Context,
    app: &mut EditorApp,
    width: f32,
    events: Vec<egui::Event>,
) -> egui::FullOutput {
    let output = ctx.run(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 480.))),
            events,
            ..Default::default()
        },
        |ctx| render(app, ctx),
    );
    app.flush_pending_actions();
    output
}

fn order(app: &EditorApp) -> Vec<u64> {
    app.document_tab_summaries().iter().map(|s| s.id).collect()
}

#[test]
fn dragging_a_title_opens_a_gap_and_drops_once_without_switching_documents() {
    use egui::Event::PointerMoved;
    let (ctx, mut app, ids) = projects();
    let run = |app: &mut EditorApp, events| frame(&ctx, app, 940., events);
    let out = run(&mut app, vec![]);
    let start = label(&out, "one.q1s");
    let end = label(&out, "end.q1s");
    run(&mut app, vec![PointerMoved(start), pointer(start, true)]);
    let out = run(&mut app, vec![PointerMoved(end)]);
    let lifted = label(&out, "one.q1s");
    assert!(lifted.x > start.x && lifted.x < end.x);
    assert!(label(&out, "end.q1s").x < end.x);
    for _ in 0..20 {
        run(&mut app, vec![]);
    }
    assert_eq!(order(&app), ids);
    // The empty strip after the last tab is a drop zone too.
    let blank = pos2(837., end.y);
    run(&mut app, vec![PointerMoved(blank), pointer(blank, false)]);
    assert_eq!(order(&app), [ids[1], ids[2], ids[0]]);
    assert_eq!(app.active_project_tab_id(), Some(ids[2]));
    for _ in 0..35 {
        run(&mut app, vec![]);
    }
    let out = run(&mut app, vec![]);
    let back = label(&out, "one.q1s");
    assert!(back.x > label(&out, "end.q1s").x && back.x < blank.x);
    run(&mut app, vec![PointerMoved(back), pointer(back, true)]);
    run(&mut app, vec![PointerMoved(start)]);
    run(&mut app, vec![pointer(start, false)]);
    assert_eq!(order(&app), ids);
}

#[test]
fn drag_scrolls_overflow_and_escape_puts_the_tabs_back() {
    use egui::Event::{Key, PointerMoved};
    for cancel in [true, false] {
        let (ctx, mut app, ids) = projects();
        let run = |app: &mut EditorApp, events| frame(&ctx, app, 354., events);
        let out = run(&mut app, vec![]);
        let start = label(&out, "one.q1s");
        let edge = pos2(348., start.y);
        run(&mut app, vec![PointerMoved(start), pointer(start, true)]);
        run(&mut app, vec![PointerMoved(edge)]);
        for _ in 0..45 {
            run(&mut app, vec![]);
        }
        let out = run(&mut app, vec![]);
        assert!(label(&out, "end.q1s").x < edge.x);
        if cancel {
            run(
                &mut app,
                vec![Key {
                    key: egui::Key::Escape,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Default::default(),
                }],
            );
        }
        run(&mut app, vec![pointer(edge, false)]);
        assert_eq!(
            order(&app),
            if cancel {
                ids.clone()
            } else {
                vec![ids[1], ids[2], ids[0]]
            }
        );
    }
}

#[test]
fn the_grip_moves_a_tab_and_its_close_button_still_targets_that_document() {
    use egui::Event::PointerMoved;

    for style in UiStyle::ALL {
        let (ctx, mut app, ids) = projects();
        app.settings.theme.ui_style = style;
        app.settings.theme.apply(&ctx);
        app.state.dirty = false;
        let gap = ctx.style().spacing.item_spacing.x;
        let run = |app: &mut EditorApp, events| frame(&ctx, app, 980., events);
        let title = |out: &egui::FullOutput| {
            out.shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.job.text == "end.q1s" => Some((
                        t.pos.x,
                        t.galley.size().x,
                        t.visual_bounding_rect().center().y,
                    )),
                    _ => None,
                })
                .unwrap()
        };
        let out = run(&mut app, vec![]);
        let (x, _, y) = title(&out);
        let grip = pos2(x - 4. - gap - 6., y);
        let left = pos2(88., y);
        run(&mut app, vec![PointerMoved(grip), pointer(grip, true)]);
        run(&mut app, vec![PointerMoved(left)]);
        run(&mut app, vec![pointer(left, false)]);
        assert_eq!(order(&app), [ids[2], ids[0], ids[1]], "{style:?}");
        for _ in 0..30 {
            run(&mut app, vec![]);
        }
        let (x, width, y) = title(&run(&mut app, vec![]));
        let close = pos2(
            x + width.max(65.) + 4. + gap + crate::ui::ICON_CONTROL_SIZE * 0.5,
            y,
        );
        run(&mut app, vec![PointerMoved(close), pointer(close, true)]);
        run(&mut app, vec![pointer(close, false)]);
        assert_eq!(order(&app), [ids[0], ids[1]], "{style:?}");
    }
}

#[test]
fn short_document_titles_fit_and_switch_tabs_under_every_chrome() {
    let ctx = Context::default();
    crate::theme::install(&ctx);
    crate::q0lang::fonts::install(&ctx, "Consolas");
    let mut app = EditorApp::default();
    app.settings = Default::default();
    let mut project = crate::state::default_project();
    project.meta.name = "run cycle".into();
    let first = app.open_online_project(project.clone()).unwrap();
    project.meta.name = "skyline".into();
    let second = app.open_online_project(project).unwrap();
    for style in UiStyle::ALL {
        app.settings.theme.ui_style = style;
        app.settings.theme.apply(&ctx);
        let frame = |app: &mut EditorApp, events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(860., 480.))),
                    events,
                    ..Default::default()
                },
                |ctx| render(app, ctx),
            )
        };
        for (title, id) in [("run cycle.q1s", first), ("skyline.q1s", second)] {
            let out = frame(&mut app, Vec::new());
            let pos = out
                .shapes
                .iter()
                .find_map(|item| {
                    let egui::Shape::Text(label) = &item.shape else {
                        return None;
                    };
                    if label.galley.job.text != title {
                        return None;
                    }
                    assert!(!label.galley.elided, "{style:?} {title}");
                    Some(label.visual_bounding_rect().center())
                })
                .expect("document tab");
            for pressed in [true, false] {
                let _ = frame(
                    &mut app,
                    vec![
                        egui::Event::PointerMoved(pos),
                        egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: Default::default(),
                        },
                    ],
                );
            }
            app.flush_pending_actions();
            assert_eq!(app.active_project_tab_id(), Some(id), "{style:?} {title}");
        }
    }
}
