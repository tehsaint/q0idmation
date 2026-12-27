//! A camera monitor with its own playhead. In player mode it replaces the
//! workspace so the editor does not build a second copy of the scene.
use std::time::{Duration, Instant};

use crate::app::{Action, EditorApp};
use crate::render::{StageRenderPass, StageView, TextureCache};
use crate::state::Session;
use crate::ui::{self, Icon};
use egui::{pos2, vec2, Align2, Color32, FontId, Key, Rect, Sense, Ui};

#[derive(Default)]
pub(crate) struct Preview {
    textures: TextureCache,
    revision: Option<(u64, u64)>,
    has_video: bool,
    last: Option<(FrameKey, Vec<egui::epaint::ClippedShape>)>,
}

#[derive(PartialEq)]
struct FrameKey {
    root: u16,
    frame: u32,
    rect: Rect,
    clip: Rect,
    density: f32,
    playing: bool,
}

#[derive(Clone, Copy)]
struct Timeline {
    root: u16,
    last: u32,
    start: u32,
    end: u32,
    fps: u16,
}

impl Timeline {
    fn new(app: &EditorApp) -> Self {
        let project = &app.state.project;
        let s = &app.session;
        let active = s.breadcrumb.first().copied().unwrap_or(s.current_q0rg_id);
        let root = if project.is_scene_root(active) {
            active
        } else {
            project.meta.entry_q0rg_id
        };
        let last = project
            .q0rgs
            .iter()
            .find(|q| q.q0rg_id == root)
            .map_or(0, |q| q.frame_count.saturating_sub(1));
        let (start, end) = match s.preview_loop_ranges.get(&root).copied() {
            Some((true, a, b)) => (a.min(last), b.max(a).min(last)),
            _ => (0, last),
        };
        Self {
            root,
            last,
            start,
            end,
            fps: project.meta.fps.max(1),
        }
    }

    fn tick(self, s: &mut Session, now: Instant) {
        s.animation_preview_frame = s.animation_preview_frame.min(self.last);
        if !s.animation_preview_playing {
            return;
        }
        if !(self.start..=self.end).contains(&s.animation_preview_frame) {
            s.animation_preview_frame = self.start;
            s.animation_preview_tick = now;
        }
        let interval = Duration::from_secs_f64(1.0 / f64::from(self.fps)).as_nanos();
        let elapsed = now
            .saturating_duration_since(s.animation_preview_tick)
            .as_nanos();
        let steps = elapsed / interval;
        if steps > 0 {
            let offset = u128::from(s.animation_preview_frame - self.start);
            let count = u128::from(self.end - self.start) + 1;
            s.animation_preview_frame = self.start + ((offset + steps) % count) as u32;
            s.animation_preview_tick = now - Duration::from_nanos((elapsed % interval) as u64);
        }
    }
}

pub(crate) fn toggle(app: &mut EditorApp, ctx: &egui::Context) {
    let s = &mut app.session;
    s.show_animation_preview = !s.show_animation_preview;
    s.animation_preview_frame = s.current_frame;
    s.animation_preview_playing = false;
    if s.show_animation_preview && !s.animation_preview_floating && s.playing {
        play_pause(app, ctx);
    }
    ctx.request_repaint();
}

fn play_pause(app: &mut EditorApp, ctx: &egui::Context) {
    if app.session.playing {
        app.handle(ctx, Action::TogglePlay);
    }
    let s = &mut app.session;
    s.animation_preview_playing = !s.animation_preview_playing;
    s.animation_preview_tick = Instant::now();
    Timeline::new(app).tick(&mut app.session, Instant::now());
    ctx.request_repaint();
}

fn seek(s: &mut Session, frame: u32) {
    s.animation_preview_playing = false;
    s.animation_preview_frame = frame;
}

pub(crate) fn shortcuts(app: &mut EditorApp, ctx: &egui::Context) {
    if ctx.wants_keyboard_input() {
        return;
    }
    let key = ctx.input_mut(|i| {
        [
            Key::Escape,
            Key::Space,
            Key::ArrowLeft,
            Key::ArrowRight,
            Key::Home,
            Key::End,
        ]
        .into_iter()
        .find(|&key| i.consume_key(egui::Modifiers::NONE, key))
    });
    let Some(key) = key else {
        return;
    };
    let t = Timeline::new(app);
    let s = &mut app.session;
    let f = s.animation_preview_frame;
    match key {
        Key::Escape => s.show_animation_preview = false,
        Key::Space => play_pause(app, ctx),
        Key::ArrowLeft => seek(s, f.saturating_sub(1)),
        Key::ArrowRight => seek(s, f.saturating_add(1).min(t.last)),
        Key::Home => seek(s, t.start),
        Key::End => seek(s, t.end),
        _ => {}
    }
    ctx.request_repaint();
}

pub(crate) fn render(app: &mut EditorApp, ctx: &egui::Context) {
    if app.session.show_animation_preview {
        if app.session.playing {
            app.session.animation_preview_playing = false;
        }
        let t = Timeline::new(app);
        t.tick(&mut app.session, Instant::now());
        if app.session.animation_preview_floating {
            let mut open = true;
            crate::dialog::Dialog::new("Animation Preview")
                .id(egui::Id::new("animation_camera_preview"))
                .open(&mut open)
                .live_content()
                .collapsible(false)
                .inner_margin(egui::Margin::ZERO)
                .min_size(vec2(286., 165.))
                .default_size(vec2(640., 432.))
                .constrain_to(ctx.screen_rect())
                .show(ctx, |ui| player(app, ui, t));
            app.session.show_animation_preview = open;
        } else {
            egui::CentralPanel::default()
                .frame(egui::Frame::none())
                .show(ctx, |ui| player(app, ui, t));
        }
        if app.session.animation_preview_playing && t.start != t.end {
            // Match editor playback. On Windows waiting another full frame
            // after a paint makes the timer late even for modest scenes.
            ctx.request_repaint();
        }
    }
    if !app.session.show_animation_preview {
        app.session.animation_preview_playing = false;
        if app.animation_preview.revision.is_some() {
            app.animation_preview = Preview::default();
            ctx.request_repaint();
        }
    }
}

fn player(app: &mut EditorApp, ui: &mut Ui, t: Timeline) {
    let ch = ui::chrome(ui.ctx());
    let (area, _) = ui.allocate_exact_size(ui.available_size().max(vec2(1., 1.)), Sense::hover());
    let mut screen = area;
    screen.max.y = (area.bottom() - 68.).max(area.top() + 1.);
    ui.painter().rect_filled(area, 0., ch.panel_flat);
    ui.painter()
        .rect_filled(screen, 0., ui::blend(ch.deep_flat, Color32::BLACK, 0.56));
    let hit = ui
        .interact(screen, ui.id().with("screen"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if hit.clicked() {
        play_pause(app, ui.ctx());
    }

    let pad = (area.width() * 0.035).min(24.);
    let bar = Rect::from_min_max(
        pos2(area.left() + pad, screen.bottom()),
        pos2(area.right() - pad, screen.bottom() + 24.),
    );
    let scrub = ui
        .interact(bar, ui.id().with("scrub"), Sense::click_and_drag())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let range = bar
        .shrink2(vec2(6_f32.min(bar.width() * 0.25), 0.))
        .x_range();
    let frame_at = |x: f32| egui::remap_clamp(x, range, 0.0..=(t.last as f32)).round() as u32;
    if let Some(pos) = scrub.interact_pointer_pos() {
        if scrub.clicked() || scrub.is_pointer_button_down_on() {
            seek(&mut app.session, frame_at(pos.x));
        }
    }
    let row = Rect::from_min_max(
        pos2(bar.left(), bar.bottom() + 3.),
        pos2(bar.right(), area.bottom() - 7.),
    );
    transport(app, ui, t, row);
    paint_scene(app, ui, t.root, screen, scrub.dragged());
    let at = |f: u32| egui::lerp(range, (f as f32) / (t.last.max(1) as f32));
    let p = ui.painter();
    let y = bar.center().y;
    let strip = |a, b, h, color| {
        p.rect_filled(Rect::from_min_max(pos2(a, y - h), pos2(b, y + h)), h, color)
    };
    strip(
        range.min,
        range.max,
        2.,
        ui::blend(ch.deep_flat, ch.text, 0.23),
    );
    if t.start != 0 || t.end != t.last {
        strip(at(t.start), at(t.end), 5., ch.accent.gamma_multiply(0.22));
        for f in [t.start, t.end] {
            p.vline(at(f), y - 6.0..=y + 6., (2., ch.accent));
        }
    }
    let x = at(app.session.animation_preview_frame);
    strip(range.min, x, 2., ch.accent);
    if let Some(pos) = scrub.hover_pos() {
        let f = frame_at(pos.x);
        p.vline(at(f), y - 4.0..=y + 4., (1., ch.text));
        let x = if bar.width() >= 48. {
            at(f).clamp(bar.left() + 24., bar.right() - 24.)
        } else {
            bar.center().x
        };
        let center = pos2(x, bar.top() - 13.);
        p.rect_filled(
            Rect::from_center_size(center, vec2(48., 21.)),
            4.,
            ch.deep_flat,
        );
        p.text(
            center,
            Align2::CENTER_CENTER,
            (f + 1).to_string(),
            FontId::monospace(12.),
            ch.text,
        );
    }
    p.circle_filled(
        pos2(x, y),
        if scrub.hovered() || scrub.dragged() {
            6.
        } else {
            4.5
        },
        ch.accent,
    );
}

fn transport(app: &mut EditorApp, ui: &mut Ui, t: Timeline, row: Rect) {
    let ch = ui::chrome(ui.ctx());
    let mut controls = ui.child_ui(row, egui::Layout::left_to_right(egui::Align::Center));
    controls.spacing_mut().item_spacing.x = 3.;
    let wide = row.width() >= 410.;
    let size = if wide { 29. } else { 24. };
    let frame = app.session.animation_preview_frame;
    if wide && ui::sized_icon_button(&mut controls, Icon::First, "Go to loop start", size).clicked()
    {
        seek(&mut app.session, t.start);
    }
    if ui::sized_icon_button(&mut controls, Icon::Previous, "Previous frame", size).clicked() {
        seek(&mut app.session, frame.saturating_sub(1));
    }
    let playing = app.session.animation_preview_playing;
    let (icon, label) = if playing {
        (Icon::Pause, "Pause")
    } else {
        (Icon::Play, "Play")
    };
    let (play, click) = controls.allocate_exact_size(vec2(32., 32.), Sense::click());
    let fill = if click.hovered() {
        ui::blend(ch.accent, ch.text, 0.2)
    } else {
        ch.accent
    };
    controls.painter().circle_filled(play.center(), 16., fill);
    let ink = if egui::Rgba::from(fill).intensity() > 0.55 {
        Color32::BLACK
    } else {
        Color32::WHITE
    };
    ui::paint_icon(controls.painter(), play.shrink(7.), icon, ink);
    if click.on_hover_text(label).clicked() {
        play_pause(app, ui.ctx());
    }
    if ui::sized_icon_button(&mut controls, Icon::Next, "Next frame", size).clicked() {
        seek(&mut app.session, frame.saturating_add(1).min(t.last));
    }
    if wide && ui::sized_icon_button(&mut controls, Icon::Last, "Go to loop end", size).clicked() {
        seek(&mut app.session, t.end);
    }
    controls.add_space(6.);
    let mut number = app.session.animation_preview_frame + 1;
    if controls
        .add(egui::DragValue::new(&mut number).clamp_range(1..=t.last + 1))
        .on_hover_text("Frame")
        .changed()
    {
        seek(&mut app.session, number - 1);
    }
    if row.width() >= 320. {
        controls.label(egui::RichText::new(format!("/ {}", t.last + 1)).color(ch.text));
    }
    let floating = app.session.animation_preview_floating;
    controls.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if !floating
            && ui::sized_icon_button(ui, Icon::Close, "Close preview (Esc)", size).clicked()
        {
            app.session.show_animation_preview = false;
        }
        let (mode, tip) = if floating {
            (Icon::Fit, "Fill workspace")
        } else {
            (Icon::Layout, "Floating preview")
        };
        if ui::sized_icon_button(ui, mode, tip, size).clicked() {
            app.session.animation_preview_floating = !floating;
            if floating && app.session.playing {
                app.handle(ui.ctx(), Action::TogglePlay);
            }
            ui.ctx().request_repaint();
        }
        if ui.available_width() > 140. {
            let f = app.session.animation_preview_frame;
            let sec = f / u32::from(t.fps);
            let tc = format!(
                "{:02}:{:02}:{:02}   {} fps",
                sec / 60,
                sec % 60,
                f % u32::from(t.fps),
                t.fps
            );
            ui.label(egui::RichText::new(tc).monospace().color(ch.text));
        }
        if !floating && ui.available_width() > 260. {
            ui.weak("Space   Play / pause      ←  →   Step");
        }
    });
}

fn paint_scene(app: &mut EditorApp, ui: &Ui, root: u16, screen: Rect, scrubbing: bool) {
    let sim = crate::sim_preview::stage_project(app);
    let project = sim
        .as_ref()
        .map(|(p, _)| p.as_ref())
        .unwrap_or(&app.state.project);
    let revision = (
        app.active_project_tab_id().unwrap_or(0),
        sim.as_ref().map_or(app.state.revision(), |(_, id)| *id),
    );
    let cache = &mut app.animation_preview;
    if cache.revision != Some(revision) {
        cache.last = None;
        cache.textures.invalidate();
        cache.has_video = project
            .assets
            .iter()
            .any(|a| matches!(a, q0s_format::v2::Asset::Q0v(_)));
        cache.revision = Some(revision);
    }
    let size = vec2(
        f32::from(project.meta.stage_width),
        f32::from(project.meta.stage_height),
    )
    .max(vec2(1., 1.));
    let scale = (screen.width() / size.x).min(screen.height() / size.y);
    let rect = Rect::from_center_size(screen.center(), size * scale);
    let painter = ui.painter_at(rect);
    if !painter.clip_rect().is_positive() || !ui.is_visible() {
        return;
    }
    let bg = project.meta.background_color;
    painter.rect_filled(
        rect,
        0.,
        Color32::from_rgba_unmultiplied(bg.r, bg.g, bg.b, bg.a),
    );
    let frame = app.session.animation_preview_frame;
    let playing = app.session.animation_preview_playing;
    let ctx = ui.ctx();
    let key = FrameKey {
        root,
        frame,
        rect,
        clip: painter.clip_rect(),
        density: ctx.pixels_per_point(),
        playing,
    };
    // Keep at most one submission, only while its textures are still current.
    // Video and worker-rendered content can change between two identical ticks.
    let layer = painter.layer_id();
    if let Some((_, shapes)) = cache.last.as_ref().filter(|(previous, _)| *previous == key) {
        ctx.graphics_mut(|g| {
            let list = g.entry(layer);
            for shape in shapes {
                list.add(shape.clip_rect, shape.shape.clone());
            }
        });
        return;
    }
    cache.last = None;
    let camera = project.camera_on(root);
    let view = StageView {
        origin: rect.min,
        scale,
        stage_rect: rect,
        edit_transform: if camera {
            project.camera_affine_in(root, frame)
        } else {
            q0s_format::transform::Affine::IDENTITY
        },
    };
    let textures = &mut cache.textures;
    textures.gpu_filter_cache_enabled = !playing && !scrubbing;
    textures.update_video_scrubbing(root, frame, playing, scrubbing);
    textures.reset_stage_traversal_stats();
    let first = ctx.graphics_mut(|g| g.entry(layer).all_entries().len());
    StageRenderPass::new_with_revision(project, textures, Some(revision))
        .through_timeline_camera(camera)
        .render(&painter, root, frame, &view, textures, ctx);
    if !cache.has_video && !textures.preview_paint_pending() {
        cache.last = ctx.graphics_mut(|g| {
            let shapes = g.get(layer)?.all_entries().skip(first);
            // Cloning a callback shares the GPU batch. Never duplicate a large CPU mesh.
            if shapes.len() > 2048 {
                return None;
            }
            let callbacks = shapes
                .map(|s| matches!(s.shape, egui::Shape::Callback(_)).then(|| s.clone()))
                .collect::<Option<Vec<_>>>()?;
            Some((key, callbacks))
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, PointerButton, Pos2};

    fn setup() -> (EditorApp, egui::Context) {
        let ctx = egui::Context::default();
        let mut app = EditorApp::default();
        app.handle(&ctx, Action::CreateProject(Default::default()));
        crate::theme::install(&ctx);
        app.settings.theme.apply(&ctx);
        app.state.project.q0rgs[0].frame_count = 51;
        app.session.current_frame = 7;
        toggle(&mut app, &ctx);
        (app, ctx)
    }

    fn draw(
        app: &mut EditorApp,
        ctx: &egui::Context,
        size: egui::Vec2,
        events: Vec<Event>,
    ) -> egui::FullOutput {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                events,
                ..Default::default()
            },
            |ctx| {
                if !app.session.animation_preview_floating {
                    shortcuts(app, ctx);
                }
                render(app, ctx);
            },
        )
    }

    fn button(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }
    }

    fn key(key: Key) -> Vec<Event> {
        [true, false]
            .into_iter()
            .map(|pressed| Event::Key {
                key,
                pressed,
                physical_key: None,
                repeat: false,
                modifiers: Modifiers::NONE,
            })
            .collect()
    }

    #[test]
    fn clock_keeps_remainder_and_wraps_inside_scene_loop() {
        let (mut app, _) = setup();
        let s = &mut app.session;
        let t = Timeline {
            root: 1,
            last: 50,
            start: 10,
            end: 13,
            fps: 25,
        };
        s.animation_preview_playing = true;
        let start = Instant::now();
        t.tick(s, start);
        assert_eq!(s.animation_preview_frame, 10);
        t.tick(s, start + Duration::from_millis(239));
        assert_eq!(s.animation_preview_frame, 11);
        t.tick(s, start + Duration::from_millis(240));
        assert_eq!(s.animation_preview_frame, 12);
        seek(s, 50);
        t.tick(s, start + Duration::from_secs(99));
        assert_eq!(s.animation_preview_frame, 50);
        assert_eq!(s.current_frame, 7);
    }

    #[test]
    fn canvas_keys_and_drag_seek_only_preview() {
        let (mut app, ctx) = setup();
        let size = vec2(800., 520.);
        draw(&mut app, &ctx, size, vec![]);
        let pos = pos2(350., 210.);
        draw(
            &mut app,
            &ctx,
            size,
            vec![Event::PointerMoved(pos), button(pos, true)],
        );
        draw(&mut app, &ctx, size, vec![button(pos, false)]);
        assert!(app.session.animation_preview_playing);
        let start = pos2(400., 464.);
        let end = pos2(770., 464.);
        draw(
            &mut app,
            &ctx,
            size,
            vec![Event::PointerMoved(start), button(start, true)],
        );
        draw(&mut app, &ctx, size, vec![Event::PointerMoved(end)]);
        draw(&mut app, &ctx, size, vec![button(end, false)]);
        assert!(!app.session.animation_preview_playing);
        assert_eq!(app.session.animation_preview_frame, 50);
        draw(&mut app, &ctx, size, key(Key::ArrowLeft));
        assert_eq!(app.session.animation_preview_frame, 49);
        draw(&mut app, &ctx, size, key(Key::Space));
        assert!(app.session.animation_preview_playing);
        draw(&mut app, &ctx, size, key(Key::Escape));
        assert!(!app.session.show_animation_preview);
        assert!(!app.session.animation_preview_playing);
        assert!(app.animation_preview.revision.is_none());
        assert_eq!(app.session.current_frame, 7);
    }

    fn moving_squares(app: &mut EditorApp, count: u32) {
        use q0s_format::v2::*;
        let p = &mut app.state.project;
        p.assets.push(Asset::Vector(VectorAsset {
            asset_id: 60000,
            paths: vec![Path {
                closed: true,
                anchors: [(-6., -6.), (6., -6.), (6., 6.), (-6., 6.)]
                    .into_iter()
                    .map(|(x, y)| Anchor {
                        point: Vec2::new(x, y),
                        in_handle: None,
                        out_handle: None,
                    })
                    .collect(),
            }],
            fill: Some(Rgba {
                r: 240,
                g: 60,
                b: 20,
                a: 255,
            }),
            stroke: None,
        }));
        p.q0rgs[0].frame_count = 60;
        for i in 0..count {
            let a = Placement {
                instance_id: i + 1,
                frame: 0,
                pivot: None,
                target: Target::Asset(60000),
                transform: Transform2D {
                    tx: 12. + (i % 30) as f32 * 16.,
                    ty: 12. + (i / 30) as f32 * 16.,
                    ..Transform2D::IDENTITY
                },
                tween: Tween::Linear { to_frame: 59 },
                fx: Default::default(),
            };
            let b = Placement {
                frame: 59,
                tween: Tween::None,
                transform: Transform2D {
                    tx: a.transform.tx + 30.,
                    ..a.transform
                },
                ..a.clone()
            };
            p.q0rgs[0].layers[0].placements.extend([a, b]);
        }
        app.state.mark_render_dirty();
    }

    #[test]
    fn redraw_reuses_scene_until_project_or_view_changes() {
        let (mut app, ctx) = setup();
        moving_squares(&mut app, 4);
        let size = vec2(800., 520.);
        let visits = |app: &EditorApp| {
            app.animation_preview
                .textures
                .stage_traversal_stats()
                .q0rg_visits
        };
        let callbacks = |out: egui::FullOutput| {
            out.shapes
                .iter()
                .filter(|s| matches!(s.shape, egui::Shape::Callback(_)))
                .count()
        };
        let first = callbacks(draw(&mut app, &ctx, size, vec![]));
        assert!(first > 0 && visits(&app) > 0);
        app.animation_preview.textures.reset_stage_traversal_stats();
        assert_eq!(callbacks(draw(&mut app, &ctx, size, vec![])), first);
        assert_eq!(visits(&app), 0);
        app.state.mark_artwork_dirty();
        draw(&mut app, &ctx, size, vec![]);
        assert!(visits(&app) > 0);
        app.animation_preview.textures.reset_stage_traversal_stats();
        draw(&mut app, &ctx, vec2(310., 360.), vec![]);
        assert!(visits(&app) > 0);
        let rect = app.animation_preview.last.as_ref().unwrap().0.rect;
        assert!((rect.center() - pos2(155., 146.)).length() < 0.1);
        app.session.animation_preview_floating = true;
        for _ in 0..5 {
            draw(&mut app, &ctx, size, vec![]);
        }
        let rect = app.animation_preview.last.as_ref().unwrap().0.rect;
        assert!(rect.is_positive() && rect.width() < size.x);
    }

    #[test]
    #[ignore = "manual CPU benchmark, run with --release --ignored --nocapture"]
    fn animation_preview_benchmark() {
        let (mut app, ctx) = setup();
        moving_squares(&mut app, 600);
        // The first dock activation reconciles the session and stops playback.
        // Warm it up before selecting a mode, then verify what we measured.
        app.session.show_animation_preview = false;
        let input = || egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 800.))),
            ..Default::default()
        };
        let _ = ctx.run(input(), |ctx| crate::workspace::render(&mut app, ctx));
        for mode in ["editing", "playback", "floating", "player"] {
            app.session.playing = mode == "playback";
            app.session.animation_preview_floating = mode == "floating";
            app.session.show_animation_preview = matches!(mode, "floating" | "player");
            app.session.animation_preview_playing = matches!(mode, "floating" | "player");
            let mut samples = Vec::new();
            for i in 0..72 {
                if matches!(mode, "editing" | "playback") {
                    app.session.current_frame = i % 60;
                }
                app.session.animation_preview_frame = i % 60;
                let start = Instant::now();
                let out = ctx.run(input(), |ctx| {
                    if mode != "player" {
                        crate::workspace::render(&mut app, ctx);
                    }
                    app.session.animation_preview_tick = Instant::now();
                    render(&mut app, ctx);
                });
                let _draw = ctx.tessellate(out.shapes, out.pixels_per_point);
                assert_eq!(app.session.playing, mode == "playback");
                if i >= 12 {
                    samples.push(start.elapsed());
                }
            }
            samples.sort();
            eprintln!("{mode} median {:?} p95 {:?}", samples[30], samples[56]);
        }
    }
}
