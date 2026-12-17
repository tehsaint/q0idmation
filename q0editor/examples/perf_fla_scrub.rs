//! Headless stage replay. Run in release with a path to a FLA. Timings cover
//! the editor and egui tessellation up to GL submission, excluding GPU time.
use std::time::Instant;

use q0editor::app::{Action, EditorApp, NewProjectSpec};
use q0editor::render::PreparedVectors;
use q0s_format::v2::Vec2;

fn main() {
    let path = std::env::args_os().nth(1).expect("FLA path");
    let start = Instant::now();
    let imported = q0fla::import_path(path.as_ref()).expect("import");
    let project = &imported.project;
    let frames = project
        .q0rgs
        .iter()
        .find(|q| q.q0rg_id == project.meta.entry_q0rg_id)
        .expect("entry scene")
        .frame_count;
    println!(
        "import={:?} frames={frames} assets={}",
        start.elapsed(),
        project.assets.len()
    );
    let ctx = egui::Context::default();
    let mut app = EditorApp::default();
    app.queue(Action::CreateProject(NewProjectSpec::default()));
    app.flush_pending_actions();
    let start = Instant::now();
    if !std::env::args_os().any(|arg| arg == "--cold") {
        app.textures = PreparedVectors::prepare(&imported).into();
    }
    println!("prepare={:?}", start.elapsed());
    app.session.current_q0rg_id = project.meta.entry_q0rg_id;
    app.state.project = imported.project;
    app.state.mark_dirty();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1870., 1000.));
    let views = [
        (0.889, 55., -63.3),
        (0.889, 55., -63.3),
        (2.3, -320., 120.),
        (1.41, 435., -88.),
        (0.612, 69.6, 9.4),
        (0.612, 69.6, 9.4),
    ];
    for (pass, (zoom, x, y)) in views.into_iter().enumerate() {
        let mut times = Vec::new();
        let mut vertices = 0_u64;
        let mut peak = 0;
        let mut items = 0;
        for index in 0..frames {
            let frame = if pass % 2 == 0 {
                index
            } else {
                frames - 1 - index
            };
            app.session.current_frame = frame;
            app.session.viewport.zoom = zoom;
            app.session.viewport.pan = Vec2::new(x, y);
            app.perf.begin_frame();
            let start = Instant::now();
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::none())
                        .show(ctx, |ui| {
                            q0editor::panels::stage::render(&mut app, ui);
                        });
                },
            );
            let _jobs = ctx.tessellate(output.shapes, output.pixels_per_point);
            times.push(start.elapsed().as_secs_f64() * 1000.0);
            app.perf.finish_frame();
            let scene = app.perf.latest_scene().expect("stage metrics");
            vertices += scene.vector_vertices;
            peak = peak.max(scene.vector_vertices);
            items += scene.vector_instances_batched;
        }
        times.sort_by(f64::total_cmp);
        println!("pass={pass} zoom={zoom} total_ms={:.1} p50_ms={:.2} p95_ms={:.2} max_ms={:.2} items={items} vertices={vertices} peak={peak}",
            times.iter().sum::<f64>(), times[times.len()/2], times[times.len()*95/100], times.last().unwrap());
    }
}
