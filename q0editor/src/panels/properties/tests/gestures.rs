//! End-to-end pointer and keyboard interactions through the real inspector.
use super::*;
fn symbol_panel(frame: u32, count: usize) -> (EditorApp, egui::Context) {
    use crate::state::{LibraryItem, PlacementRef};
    use q0s_format::v2::Vec2;
    let mut app = EditorApp::default();
    let mut child = app.state.project.q0rgs[0].clone();
    child.q0rg_id = 2;
    child.name = "Orbit".into();
    child.frame_count = 12;
    app.state.project.q0rgs.push(child);
    app.session.current_tool = Tool::Select;
    for i in 0..count {
        app.place_library_item_at(LibraryItem::Q0rg(2), Vec2::new(36. + i as f32 * 20., 60.));
    }
    if count > 1 {
        app.session.selection = Selection::Multi(
            (0..count)
                .map(|placement_idx| PlacementRef {
                    q0rg_id: 1,
                    layer_id: 1,
                    placement_idx,
                })
                .collect(),
        );
    }
    app.session.current_frame = frame;
    let ctx = egui::Context::default();
    crate::theme::install(&ctx);
    app.settings.theme.apply(&ctx);
    draw(&ctx, &mut app, vec![], render);
    (app, ctx)
}

fn pointer(pos: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    }
}

#[test]
fn dragging_opacity_creates_one_undo_step_and_a_stable_track_even_on_a_held_frame() {
    for count in [1, 2] {
        for frame in [0, 5] {
            let (mut app, ctx) = symbol_panel(frame, count);
            let initial = app.state.project.clone();
            let panel = draw(&ctx, &mut app, vec![], render);
            let row_y = label(&panel, "Alpha").expect("opacity track").y;
            let opacity = |app: &EditorApp| {
                let layer = &app.state.project.q0rgs[0].layers[0];
                let active = q0s_format::raster::active_placement_states_at(layer, frame);
                assert_eq!(active.len(), count);
                assert!(active.iter().all(|a| a.fx.opacity == active[0].fx.opacity));
                active[0].fx.opacity
            };
            for _ in 0..2 {
                let start = egui::pos2(154., row_y);
                draw(
                    &ctx,
                    &mut app,
                    vec![egui::Event::PointerMoved(start), pointer(start, true)],
                    render,
                );
                let mut last = opacity(&app);
                assert!(last < 0.35, "track press did not set opacity, got {last}");
                for x in [188., 225., 266., 297.] {
                    let pos = egui::pos2(x, row_y);
                    let out = draw(&ctx, &mut app, vec![egui::Event::PointerMoved(pos)], render);
                    assert!((label(&out, "Alpha").unwrap().y - row_y).abs() < 1.);
                    let next = opacity(&app);
                    assert!(
                        next > last,
                        "opacity drag stalled at {last} (object count {count}, frame {frame})"
                    );
                    last = next;
                }
                draw(
                    &ctx,
                    &mut app,
                    vec![pointer(egui::pos2(307., row_y), false)],
                    render,
                );
                assert!(last > 0.65 && last < 1.);
                app.handle(&ctx, Action::Undo);
                assert!(
                    app.state.project == initial,
                    "a single undo restores the whole gesture"
                );
                draw(&ctx, &mut app, vec![], render);
            }
        }
    }
}

#[test]
fn rotation_dial_turns_through_the_seam_and_snaps_with_shift() {
    let (mut app, ctx) = symbol_panel(0, 1);
    let original = app.state.project.clone();
    let panel = draw(&ctx, &mut app, vec![], render);
    let center = dial_center(&panel, "Rotation");
    for (i, d) in [60_f32, 145., 216., 304., 397.].into_iter().enumerate() {
        let pos = center + egui::Vec2::angled(d.to_radians()) * 10.;
        let mut events = vec![egui::Event::PointerMoved(pos)];
        if i == 0 {
            events.push(pointer(pos, true));
        }
        let _ = ctx.run(
            egui::RawInput {
                events,
                modifiers: egui::Modifiers::SHIFT,
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(420., 1300.),
                )),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| render(&mut app, ui));
            },
        );
        let rotation = app.state.project.q0rgs[0].layers[0].placements[0]
            .transform
            .rotation
            .to_degrees();
        assert!(
            (rotation - (d / 15.).round() * 15.).abs() < 0.01,
            "angle {rotation} at {d}°"
        );
    }
    draw(&ctx, &mut app, vec![pointer(center, false)], render);
    app.handle(&ctx, Action::Undo);
    assert!(app.state.project == original);
}

#[test]
fn a_rail_accepts_a_pen_tap_and_exact_entry_without_changing_an_idle_value() {
    use controls::{Rail, Track};
    use egui::{pos2, Event, Key, Modifiers};
    let ctx = egui::Context::default();
    let mut value = 42.12346_f32;
    let key = |key| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    let step = |events: Vec<Event>, value: &mut f32, enabled: bool| {
        let mut changed = false;
        let mut row = egui::Rect::NOTHING;
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(300., 140.),
                )),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let r = ui.add_enabled(
                        enabled,
                        Rail::new("Volume", value, 0.0..=100.0)
                            .suffix("%")
                            .track(Track::Size)
                            .curved(),
                    );
                    changed = r.changed();
                    row = r.rect;
                });
            },
        );
        (changed, row)
    };
    let (changed, row) = step(vec![], &mut value, true);
    assert!(!changed);
    assert_eq!(value, 42.12346);
    let p = pos2(row.left() - 32., row.center().y);
    let tap = |p| vec![Event::PointerMoved(p), pointer(p, true), pointer(p, false)];
    assert!(!step(tap(p), &mut value, true).0);
    let tap_pos = pos2(row.left() + 15., row.center().y);
    assert!(step(tap(tap_pos), &mut value, true).0);
    assert!(value < 10.);
    let field = pos2(row.right() - 24., row.center().y);
    step(tap(field), &mut value, true);
    step(vec![Event::Text("37.5".into())], &mut value, true);
    step(vec![key(Key::Enter)], &mut value, true);
    assert_eq!(value, 37.5);
    value = 160.;
    assert!(!step(vec![], &mut value, true).0);
    assert_eq!(value, 160.);
    step(vec![], &mut value, false);
    assert!(!step(tap(tap_pos), &mut value, false).0);
    assert_eq!(value, 160.);
}

#[test]
fn themed_pages_keep_their_controls_in_view_in_a_narrow_dock() {
    use crate::settings::{MenuButtons, Theme};
    let (mut app, ctx) = symbol_panel(0, 1);
    let _ = crate::q0lang::fonts::install_with_ui(
        &ctx,
        app.settings.theme.ui_font.as_deref(),
        &app.settings.q0lang_font_name,
    );
    app.session.current_tool = Tool::Brush;
    app.session.brush_mode = crate::advanced_brush::BrushMode::Classic;
    let original = app.state.project.clone();
    for (preset, width, buttons) in [
        (1, 306., MenuButtons::Text),
        (2, 222., MenuButtons::Icons),
        (0, 252., MenuButtons::Adaptive),
    ] {
        app.settings.theme = Theme::from_builtin(&Theme::PRESETS[preset]);
        app.settings.theme.apply(&ctx);
        app.settings.menu_buttons = buttons;
        for (tab, caption) in [
            (Tab::Selection, "Position"),
            (Tab::Stage, "Background"),
            (Tab::Tool, "Smoothing"),
            (Tab::Layer, "Effects"),
        ] {
            ctx.data_mut(|d| {
                d.insert_temp(egui::Id::new("properties_tab"), tab);
                d.remove::<Seen>(egui::Id::new("properties_seen"));
            });
            let mut previous = None;
            for frame in 0..4 {
                let height = 440.;
                let output = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(width, height),
                        )),
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| render(&mut app, ui));
                    },
                );
                let pos = label(&output, caption)
                    .unwrap_or_else(|| panic!("missing {caption} on {tab:?} at {width}"));
                assert!(
                    pos.x > 0. && pos.x < width && pos.y > 0. && pos.y < height,
                    "{tab:?} at {width}: {caption} outside the dock at {pos:?}"
                );
                if frame == 3 {
                    assert_eq!(previous, Some(pos), "{tab:?} moved at rest");
                    for shape in &output.shapes {
                        if let egui::Shape::Text(text) = &shape.shape {
                            let rect = text.visual_bounding_rect();
                            if rect.top() < height - 5. {
                                assert!(
                                    rect.right() <= width + 1.0,
                                    "{tab:?} '{:?}' extends to {rect:?} at width {width}",
                                    text.galley.job.text
                                );
                            }
                        }
                    }
                }
                previous = Some(pos);
            }
        }
    }
    assert!(app.state.project == original);
}

#[test]
fn stage_swap_and_library_rename_only_record_real_edits() {
    let mut app = EditorApp::default();
    app.session.current_tool = Tool::Select;
    let ctx = egui::Context::default();
    crate::theme::install(&ctx);
    app.settings.theme.apply(&ctx);
    let initial = app.state.project.clone();
    let mut panel = draw(&ctx, &mut app, vec![], render);
    let (w, h) = (initial.meta.stage_width, initial.meta.stage_height);
    let swap = label(&panel, &stage::aspect_ratio(w, h)).unwrap();
    click(&ctx, &mut app, swap);
    let meta = &app.state.project.meta;
    assert_eq!((meta.stage_width, meta.stage_height), (h, w));
    app.handle(&ctx, Action::Undo);
    assert!(app.state.project == initial);
    app.session.selection = Selection::Q0rg(1);
    let old = app.history.snapshot_revision();
    for _ in 0..2 {
        panel = draw(&ctx, &mut app, vec![], render);
    }
    let row = label(&panel, "Name").unwrap();
    click(&ctx, &mut app, egui::pos2(240., row.y));
    assert_eq!(app.history.snapshot_revision(), old);
    for letter in ["s", "u", "n"] {
        draw(
            &ctx,
            &mut app,
            vec![egui::Event::Text(letter.into())],
            render,
        );
    }
    assert_ne!(app.state.project.q0rgs[0].name, initial.q0rgs[0].name);
    app.handle(&ctx, Action::Undo);
    assert!(app.state.project == initial);
}

#[test]
fn card_tilt_edits_the_held_frame_with_one_undo() {
    let (mut app, ctx) = symbol_panel(5, 1);
    let initial = app.state.project.clone();
    let panel = draw(&ctx, &mut app, vec![], render);
    click(&ctx, &mut app, label(&panel, "Place in 3D").unwrap());
    let keyed = app.state.project.clone();
    let layer = &keyed.q0rgs[0].layers[0];
    assert_eq!(layer.placements.len(), 2);
    assert!(layer.placements[0].fx.three.is_none());
    assert_eq!(layer.placements[1].frame, 5);
    assert!(layer.placements[1].fx.three.is_some());
    let panel = draw(&ctx, &mut app, vec![], render);
    let center = dial_center(&panel, "Lean back");
    let start = center + egui::vec2(8., 5.);
    draw(
        &ctx,
        &mut app,
        vec![egui::Event::PointerMoved(start), pointer(start, true)],
        render,
    );
    let below = center + egui::vec2(0., 10.);
    draw(
        &ctx,
        &mut app,
        vec![egui::Event::PointerMoved(below)],
        render,
    );
    draw(&ctx, &mut app, vec![pointer(below, false)], render);
    let card = app.state.project.q0rgs[0].layers[0].placements[1]
        .fx
        .three
        .unwrap();
    assert!((card.tilt_x - 90.).abs() < 0.01);
    app.handle(&ctx, Action::Undo);
    assert!(app.state.project == keyed);
    app.handle(&ctx, Action::Undo);
    assert!(app.state.project == initial);
}

#[test]
fn polygon_preview_and_side_count_stay_in_sync() {
    let mut app = EditorApp::default();
    app.session.current_tool = Tool::Polygon;
    app.session.polygon_star = false;
    app.session.polygon_sides = 5;
    let ctx = egui::Context::default();
    crate::theme::install(&ctx);
    app.settings.theme.apply(&ctx);
    let panel = draw(&ctx, &mut app, vec![], render);
    click(&ctx, &mut app, label(&panel, "Star").expect("star option"));
    assert!(app.session.polygon_star);
    let panel = draw(&ctx, &mut app, vec![], render);
    let center = egui::pos2(47., label(&panel, "Sides").unwrap().y - 12.);
    draw(
        &ctx,
        &mut app,
        vec![egui::Event::PointerMoved(center), pointer(center, true)],
        render,
    );
    let up = center - egui::vec2(0., 18.);
    draw(&ctx, &mut app, vec![egui::Event::PointerMoved(up)], render);
    draw(&ctx, &mut app, vec![pointer(up, false)], render);
    assert_eq!(app.session.polygon_sides, 8);
    assert!(!app.history.can_undo());
}

#[test]
fn raster_presets_scroll_independently_with_a_visible_handle() {
    use egui::{vec2, Event::PointerMoved, Event::Scroll, Shape};
    for style in crate::settings::UiStyle::ALL {
        let mut app = EditorApp::default();
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        crate::q0lang::fonts::install(&ctx, "Consolas");
        app.settings = Default::default();
        app.session.current_tool = Tool::Brush;
        crate::raster::add_raster_layer(&mut app, &ctx);
        let presets = crate::raster::presets::paint();
        let last = presets.last().unwrap();
        let width = 220.;
        let frame = |app: &mut EditorApp, events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        vec2(width, 400.),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::none())
                        .show(ctx, |ui| render(app, ui));
                },
            )
        };
        app.settings.theme.ui_style = style;
        app.settings.theme.apply(&ctx);
        for _ in 0..10 {
            frame(&mut app, vec![]);
        }
        let panel = frame(&mut app, vec![]);
        assert!(label(&panel, &format!("{} presets", presets.len())).is_some());
        let nib = label(&panel, "Nib").unwrap();
        let second = label(&panel, presets[1].label).unwrap();
        let grid = panel
            .shapes
            .iter()
            .rev()
            .find_map(|s| match &s.shape {
                Shape::Rect(r) if r.rect.contains(second) => Some(s.clip_rect),
                _ => None,
            })
            .expect("tile behind the preset name");
        let thumb = panel
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Rect(r)
                    if r.rect.left() > grid.right()
                        && r.rect.top() == grid.top()
                        && r.rect.height() < grid.height()
                        && r.fill.a() > 0 =>
                {
                    Some(r.rect)
                }
                _ => None,
            })
            .expect("the grid scrollbar is visible before hover");
        assert!(thumb.right() < width - ctx.style().spacing.scroll.bar_width);
        assert!(label(&panel, last.label).is_none());

        // A wheel step moves the tiles without pushing the nib controls up.
        let ink = label(&panel, presets[2].label).unwrap();
        frame(&mut app, vec![PointerMoved(ink), Scroll(vec2(0., -35.))]);
        let panel = frame(&mut app, vec![]);
        assert!(label(&panel, presets[2].label).unwrap().y < ink.y);
        assert_eq!(label(&panel, "Nib"), Some(nib));

        for _ in 0..14 {
            frame(&mut app, vec![]);
        }
        let from = thumb.center();
        let to = egui::pos2(from.x, grid.bottom());
        frame(&mut app, vec![PointerMoved(from), pointer(from, true)]);
        frame(&mut app, vec![PointerMoved(to)]);
        let panel = frame(&mut app, vec![pointer(to, false)]);
        assert_eq!(label(&panel, "Nib"), Some(nib));
        let pick = label(&panel, last.label).expect("dragging the handle reaches the last preset");
        for pressed in [true, false] {
            frame(&mut app, vec![PointerMoved(pick), pointer(pick, pressed)]);
        }
        assert_eq!(app.settings.raster.brush, last.key);
    }
}

#[test]
fn classic_and_advanced_switch_keep_the_right_library_and_size() {
    use crate::advanced_brush::BrushMode;
    let mut app = EditorApp::default();
    app.settings.timeline_motion = false;
    app.session.current_tool = Tool::Brush;
    app.session.brush_mode = BrushMode::Classic;
    app.session.brush.size = 27.;
    app.session.advanced_brush.size = 93.;
    let ctx = egui::Context::default();
    crate::theme::install(&ctx);
    app.settings.theme.apply(&ctx);
    let panel = draw(&ctx, &mut app, vec![], render);
    click(&ctx, &mut app, label(&panel, "Advanced").unwrap());
    assert_eq!(app.session.brush_mode, BrushMode::Advanced);
    let panel = draw(&ctx, &mut app, vec![], render);
    let name = &app.session.advanced_brush_preset_name;
    let library = label(
        &panel,
        if name.is_empty() {
            "Brush library"
        } else {
            name
        },
    )
    .unwrap();
    assert!(label(&panel, "Builtin").is_none());
    click(&ctx, &mut app, library);
    let panel = draw(&ctx, &mut app, vec![], render);
    assert!(label(&panel, "Builtin").is_some());
    click(&ctx, &mut app, label(&panel, "Classic").unwrap());
    assert_eq!(app.session.brush_mode, BrushMode::Classic);
    assert_eq!(app.session.brush.size, 27.);
    assert_eq!(app.session.advanced_brush.size, 93.);
}

fn dial_center(panel: &egui::FullOutput, name: &str) -> egui::Pos2 {
    let y = label(panel, name).unwrap().y;
    panel
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Circle(c) if (c.center.y - y).abs() < 2. && c.radius >= 9. => {
                Some(c.center)
            }
            _ => None,
        })
        .expect("rotation dial")
}

#[test]
fn inspecting_a_symbol_frame_and_curve_is_read_only() {
    use q0s_format::v2::{Easing, Tween};
    let (mut app, ctx) = symbol_panel(4, 1);
    let placements = &mut app.state.project.q0rgs[0].layers[0].placements;
    let mut next = placements[0].clone();
    next.frame = 9;
    next.transform.tx += 87.;
    placements[0].tween = Tween::Eased {
        to_frame: 9,
        easing: Easing::CubicBezier {
            x1: 0.5,
            y1: 0.,
            x2: 0.3,
            y2: 1.4,
        },
    };
    placements.push(next);
    app.state.mark_dirty();
    let original = app.state.project.clone();
    let history = app.history.snapshot_revision();
    draw(&ctx, &mut app, vec![], render);
    let panel = draw(&ctx, &mut app, vec![], render);
    let y = label(&panel, "Custom cubic").unwrap().y + 50.;
    let chart = draw(
        &ctx,
        &mut app,
        vec![egui::Event::PointerMoved(egui::pos2(150., y))],
        render,
    );
    assert!(label(&chart, "% →").is_some());
    let y = label(&panel, " / 12").unwrap().y;
    for x in [46., 80., 167., 258.] {
        let p = egui::pos2(x, y);
        draw(&ctx, &mut app, vec![egui::Event::PointerMoved(p)], render);
    }
    assert_eq!(app.session.current_frame, 4);
    assert_eq!(app.history.snapshot_revision(), history);
    assert!(app.state.project == original);
}
