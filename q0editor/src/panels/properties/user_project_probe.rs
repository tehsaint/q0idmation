use super::*;

fn load() -> Option<EditorApp> {
    let path = std::env::var("Q0_PROBE_PROJECT").ok()?;
    let bytes = std::fs::read(path).expect("the project");
    let mut app = EditorApp::default();
    app.state.project = q0s_format::v2::parse(&bytes).expect("a project");
    app.session.current_q0rg_id = app.state.project.q0rgs[0].q0rg_id;
    app.session.current_layer_id = app.state.project.q0rgs[0].layers[0].layer_id;
    app.session.current_tool = Tool::Select;
    Some(app)
}

/// Times each side panel, nothing selected, on a real project.
#[test]
#[ignore]
fn probe_side_panels_on_a_real_project() {
    let Some(mut app) = load() else {
        return;
    };
    app.session.current_frame = 4;
    let ctx = egui::Context::default();
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 900.0));
    let frame = |app: &mut EditorApp, label: &str, tab: Option<Tab>, which: u8| {
        for _ in 0..4 {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(rect),
                    ..Default::default()
                },
                |ctx| {
                    if let Some(tab) = tab {
                        ctx.data_mut(|d| d.insert_temp(egui::Id::new("properties_tab"), tab));
                    }
                    egui::SidePanel::right("probe")
                        .exact_width(320.0)
                        .show(ctx, |ui| {
                            let t = std::time::Instant::now();
                            match which {
                                0 => render(app, ui),
                                1 => crate::color_panel::render(app, ui),
                                _ => render_frame_picker(app, ui),
                            }
                            eprintln!("{label}: {:?}", t.elapsed());
                        });
                },
            );
        }
    };
    frame(&mut app, "properties (resting)", None, 0);
    frame(&mut app, "properties tool", Some(Tab::Tool), 0);
    frame(&mut app, "properties stage", Some(Tab::Stage), 0);
    frame(&mut app, "colour", None, 1);
    frame(&mut app, "frame picker", None, 2);
    app.session.current_tool = Tool::Brush;
    frame(&mut app, "properties brush", Some(Tab::Tool), 0);
    app.session.current_tool = Tool::Select;

    // A frame picked in the timeline: one cell on a tweened layer, then
    // a span over every layer.
    let q0rg = &app.state.project.q0rgs[0];
    let tweened = q0rg.layers.iter().find_map(|layer| {
        layer
            .placements
            .iter()
            .find(|p| p.tween.to_frame().is_some())
            .map(|p| (layer.layer_id, p.frame))
    });
    let first = q0rg.layers.first().map(|l| l.layer_id).unwrap_or(0);
    let last = q0rg.layers.last().map(|l| l.layer_id).unwrap_or(0);
    let frames = q0rg.frame_count.max(1) - 1;
    eprintln!(
        "layers {} frames {} tweened {tweened:?}",
        q0rg.layers.len(),
        q0rg.frame_count
    );
    if let Some((layer_id, at)) = tweened {
        app.session.timeline_selection =
            Some(crate::state::TimelineSelection::single(layer_id, at));
        app.session.current_frame = at;
        frame(&mut app, "one tween cell", None, 0);
    }
    app.session.timeline_selection = Some(crate::state::TimelineSelection {
        anchor_layer_id: first,
        anchor_frame: 0,
        focus_layer_id: last,
        focus_frame: frames,
    });
    frame(&mut app, "every layer, every frame", None, 0);
    frame(&mut app, "colour, span", None, 1);

    // The camera picked in the timeline.
    app.session.timeline_selection = None;
    app.session.current_q0rg_id = app.state.project.meta.entry_q0rg_id;
    app.session.current_frame = 124;
    app.session.camera_track_selected = true;
    eprintln!("camera on: {}", app.camera_track_is_selected());
    let t = std::time::Instant::now();
    let _ = app.state.project.clone();
    eprintln!("one project copy: {:?}", t.elapsed());
    frame(&mut app, "camera", None, 0);
}
