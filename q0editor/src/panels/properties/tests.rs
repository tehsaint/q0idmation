use q0s_format::v2::{Q0rgPlayback, Rgba};

use crate::app::Action;

use super::*;

fn seen(selection: Selection, tool: Tool, context: Option<&'static str>) -> Seen {
    Seen {
        selection,
        tool,
        context,
    }
}

#[test]
fn the_page_follows_what_was_touched() {
    let idle = seen(Selection::None, Tool::Select, None);
    assert_eq!(follow_focus(None, None, &idle), Tab::Stage);
    // Picking a symbol in the library brings its page forward.
    let symbol = seen(Selection::Q0rg(4), Tool::Select, Some("Symbol"));
    assert_eq!(
        follow_focus(Some(Tab::Stage), Some(&idle), &symbol),
        Tab::Selection
    );
    // Picking a tool brings the tool's page forward.
    let brush = seen(Selection::Q0rg(4), Tool::Brush, Some("Symbol"));
    assert_eq!(
        follow_focus(Some(Tab::Selection), Some(&symbol), &brush),
        Tab::Tool
    );
    // Clicking away leaves the selection's page for the stage's.
    let away = seen(Selection::None, Tool::Select, None);
    assert_eq!(
        follow_focus(Some(Tab::Selection), Some(&symbol), &away),
        Tab::Stage
    );
    // A page picked by hand stays while nothing changes.
    assert_eq!(follow_focus(Some(Tab::Tool), Some(&idle), &idle), Tab::Tool);
}

#[test]
fn drawing_does_not_pull_the_page_away_from_the_tool() {
    let before = seen(Selection::None, Tool::Brush, None);
    let drawn = seen(Selection::Paths(Vec::new()), Tool::Brush, Some("Shape"));
    assert_eq!(
        follow_focus(Some(Tab::Tool), Some(&before), &drawn),
        Tab::Tool
    );
}

fn collect_painted_text(shape: &egui::epaint::Shape, text: &mut String) {
    match shape {
        egui::epaint::Shape::Text(label) => {
            text.push_str(&label.galley.job.text);
            text.push('\n');
        }
        egui::epaint::Shape::Vec(shapes) => {
            for shape in shapes {
                collect_painted_text(shape, text);
            }
        }
        _ => {}
    }
}

fn draw(
    ctx: &egui::Context,
    app: &mut EditorApp,
    events: Vec<egui::Event>,
    panel: fn(&mut EditorApp, &mut Ui),
) -> egui::FullOutput {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(420.0, 1300.0),
        )),
        events,
        ..Default::default()
    };
    ctx.run(input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            panel(app, ui);
        });
    })
}

fn label(output: &egui::FullOutput, text: &str) -> Option<egui::Pos2> {
    output.shapes.iter().find_map(|s| match &s.shape {
        egui::Shape::Text(t) if t.galley.job.text.contains(text) => {
            Some(t.visual_bounding_rect().center())
        }
        _ => None,
    })
}

fn click(ctx: &egui::Context, app: &mut EditorApp, pos: egui::Pos2) {
    for pressed in [true, false] {
        let click = egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        draw(
            ctx,
            app,
            vec![egui::Event::PointerMoved(pos), click],
            render,
        );
    }
}

#[test]
fn rename_new_scene_replaces_the_default_inside_its_row() {
    let mut app = EditorApp::default();
    let ctx = egui::Context::default();
    crate::theme::install(&ctx);
    app.settings.theme.apply(&ctx);
    app.handle(&ctx, Action::AddScene);
    let scene_id = app.session.scene_rename.as_ref().unwrap().scene_id;
    let out = draw(&ctx, &mut app, vec![], stage::render);
    let field = out.platform_output.ime.unwrap().rect;
    assert!(field.right() < 380.0);
    draw(
        &ctx,
        &mut app,
        vec![
            egui::Event::Text("звёзды".into()),
            egui::Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            },
        ],
        stage::render,
    );
    app.flush_pending_actions();
    let scene = app
        .state
        .project
        .scenes()
        .into_iter()
        .find(|s| s.scene_id == scene_id)
        .unwrap();
    assert_eq!(scene.name, "звёзды");
    let out = draw(&ctx, &mut app, vec![], stage::render);
    assert!(field.contains(label(&out, "звёзды").unwrap()));
}

#[test]
fn legacy_loop_reports_its_actual_start_and_can_restart_from_one() {
    let mut app = EditorApp::default();
    app.state.project.q0rgs[0].frame_count = 618;
    let mut child = app.state.project.q0rgs[0].clone();
    child.q0rg_id = 24;
    child.name = "Symbol 24".into();
    child.frame_count = 31;
    app.state.project.q0rgs.push(child);
    app.session.current_tool = Tool::Select;
    app.session.current_frame = 603;
    app.place_library_item_at(
        crate::state::LibraryItem::Q0rg(24),
        q0s_format::v2::Vec2::new(10.0, 10.0),
    );
    // Reproduce a placement saved before new drops had their own clock.
    let placement = &mut app.state.project.q0rgs[0].layers[0].placements[0];
    placement.fx.q0rg_playback = Q0rgPlayback::default();

    let ctx = egui::Context::default();
    crate::theme::install(&ctx);
    app.settings.theme.apply(&ctx);
    let original = app.state.project.clone();
    // Scrubbing a held frame must not change which first frame is selected.
    app.session.current_frame = 606;
    let picker = draw(&ctx, &mut app, vec![], render_frame_picker);
    assert!(label(&picker, "First frame (parent sync) 15 / 31").is_some());
    app.session.current_frame = 603;
    draw(&ctx, &mut app, vec![], render);
    let panel = draw(&ctx, &mut app, vec![], render);
    assert!(label(&panel, "15 / 31").is_some());
    let pos = label(&panel, "Start at 1").unwrap();
    assert!(app.state.project == original);
    click(&ctx, &mut app, pos);
    let panel = draw(&ctx, &mut app, vec![], render);
    assert!(label(&panel, "Start at 1").is_none());
    assert!(label(&panel, "1 / 31").is_some());
    let picker = draw(&ctx, &mut app, vec![], render_frame_picker);
    assert!(label(&picker, "First frame 1 / 31").is_some());
    app.handle(&ctx, Action::Undo);
    assert!(app.state.project == original);
}

#[test]
fn reset_shared_effects_preserves_each_symbols_playback_and_undo() {
    use crate::state::{LibraryItem, PlacementRef};
    use q0s_format::v2::Vec2;

    // Exercise both direct writes and editing a held frame.
    for frame in [0, 5] {
        let mut app = EditorApp::default();
        let mut child = app.state.project.q0rgs[0].clone();
        child.q0rg_id = 2;
        child.frame_count = 12;
        child.name = "Wheel".into();
        app.state.project.q0rgs.push(child);
        app.session.current_tool = Tool::Select;
        for x in [10.0, 40.0] {
            app.place_library_item_at(LibraryItem::Q0rg(2), Vec2::new(x, 0.0));
        }
        let placed = &mut app.state.project.q0rgs[0].layers[0].placements;
        placed[0].fx.opacity = 0.2;
        placed[1].fx.opacity = 0.75;
        placed[1].fx.q0rg_playback.set_range(2, 8, 12);
        app.session.current_frame = frame;
        app.session.selection = Selection::Multi(
            (0..2)
                .map(|placement_idx| PlacementRef {
                    q0rg_id: 1,
                    layer_id: 1,
                    placement_idx,
                })
                .collect(),
        );
        let original = app.state.project.clone();
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        app.settings.theme.apply(&ctx);
        draw(&ctx, &mut app, vec![], render);
        let panel = draw(&ctx, &mut app, vec![], render);
        click(&ctx, &mut app, label(&panel, "Reset").unwrap());

        let layer = &app.state.project.q0rgs[0].layers[0];
        let before = &original.q0rgs[0].layers[0].placements;
        let active = q0s_format::raster::active_placement_states_at(layer, frame);
        assert_eq!(active.len(), 2);
        for (current, previous) in active.iter().zip(before) {
            assert!(current.fx.is_identity());
            assert_eq!(current.fx.q0rg_playback, previous.fx.q0rg_playback);
        }
        if frame > 0 {
            assert_eq!(&layer.placements[..2], before);
        }
        app.handle(&ctx, Action::Undo);
        assert!(app.state.project == original);
    }
}

#[test]
fn selected_raw_graphics_do_not_hide_closed_shape_fill_controls() {
    let mut app = EditorApp::default();
    app.session.current_tool = Tool::Rectangle;
    app.session.fill_color = Some(crate::state::DEFAULT_FILL);
    app.session.selection = Selection::Path {
        q0rg_id: u16::MAX,
        layer_id: u16::MAX,
        placement_idx: usize::MAX,
        path_idx: usize::MAX,
    };

    let painted_text = painted_properties_text(&mut app);
    assert!(painted_text.contains("Rectangle"));
    assert!(painted_text.contains("Fill paint"));
    assert!(painted_text.contains("Fill opacity"));
}

/// The text a frame of the Properties panel paints for `app`.
fn painted_properties_text(app: &mut EditorApp) -> String {
    let context = egui::Context::default();
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(420.0, 900.0),
        )),
        ..Default::default()
    };
    let _first_frame = context.run(input.clone(), |context| {
        egui::CentralPanel::default().show(context, |ui| render(app, ui));
    });
    let output = context.run(input, |context| {
        egui::CentralPanel::default().show(context, |ui| render(app, ui));
    });
    let mut painted_text = String::new();
    for clipped in &output.shapes {
        collect_painted_text(&clipped.shape, &mut painted_text);
    }
    painted_text
}

#[test]
fn object_drawing_switch_is_visible_for_drawing_tools_and_hides_crossing_cuts() {
    let mut app = EditorApp::default();
    for tool in [
        Tool::Brush,
        Tool::Pen,
        Tool::Pencil,
        Tool::Rectangle,
        Tool::Oval,
        Tool::Polygon,
        Tool::Line,
    ] {
        app.session.current_tool = tool;
        let text = painted_properties_text(&mut app);
        assert!(text.contains("Object Drawing Mode"), "{tool:?} {text}");
    }
    assert!(painted_properties_text(&mut app).contains("Cut lines where they cross"));
    app.settings.aids.object_drawing = true;
    assert!(!painted_properties_text(&mut app).contains("Cut lines where they cross"));
    app.session.current_tool = Tool::Eraser;
    assert!(!painted_properties_text(&mut app).contains("Object Drawing Mode"));
}

#[test]
fn shape_tools_show_fill_and_stroke_with_no_on_off_switches() {
    let mut app = EditorApp::default();
    app.session.current_tool = Tool::Oval;
    let text = painted_properties_text(&mut app);
    assert!(text.contains("Stroke color") && text.contains("Fill paint"));
    assert!(text.contains("Stroke opacity") && text.contains("Fill opacity"));
    assert!(!text.contains("Enabled"), "none lives in the picker now");
}

#[test]
fn a_paint_of_none_keeps_its_box_and_drops_its_opacity() {
    let mut app = EditorApp::default();
    app.session.current_tool = Tool::Rectangle;
    app.session.fill_color = None;
    let text = painted_properties_text(&mut app);
    assert!(
        text.contains("Fill paint"),
        "none is picked in the same box"
    );
    assert!(!text.contains("Fill opacity"));
    assert!(text.contains("Stroke opacity"));

    app.session.fill_color = Some(crate::state::DEFAULT_FILL);
    app.session.stroke_none = true;
    let text = painted_properties_text(&mut app);
    assert!(text.contains("Fill opacity") && !text.contains("Stroke opacity"));
}

#[test]
fn the_bucket_pours_its_colour_even_when_the_fill_is_none() {
    let mut app = EditorApp::default();
    app.session.current_tool = Tool::Bucket;
    app.session.fill_color = None;
    app.session.fill_kept = Rgba {
        r: 12,
        g: 34,
        b: 56,
        a: 255,
    };
    let _ = painted_properties_text(&mut app);
    assert_eq!(
        app.session.fill_color, None,
        "showing the bucket changes nothing"
    );
}

mod gestures;
