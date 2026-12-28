use super::*;
use egui::epaint::Tessellator;

fn palette() -> Palette {
    Palette::from_theme(&crate::settings::Theme::default())
}

fn mesh(shapes: Vec<Shape>) -> Mesh {
    let mut tessellator = Tessellator::new(1., Default::default(), [1, 1], Vec::new());
    let mut mesh = Mesh::default();
    for shape in shapes {
        tessellator.tessellate_shape(shape, &mut mesh);
    }
    mesh
}

fn picture(kind: CursorKind, at: Pos2, scale: f32, m: &Motion) -> Vec<Shape> {
    let mut shapes = Vec::new();
    paint(&mut shapes, kind, at, (scale, Xf::ID), palette(), m);
    shapes
}

#[test]
fn all_critters_blink_nap_and_wake_on_press_but_static_pointers_stay_awake() {
    for kind in own::EVERY {
        let rest = Motion::REST;
        let asleep = Motion {
            now: 12.,
            still: 11.,
            ..rest
        };
        let awake = Motion {
            held: true,
            pressed: 0.,
            ..asleep
        };
        assert_eq!(Pose::new(kind, &rest).lid, 0., "{kind:?}");
        assert_eq!(Pose::new(kind, &asleep).lid, 1., "{kind:?}");
        assert_eq!(Pose::new(kind, &awake).doze, 0., "{kind:?}");
        assert!(
            (0..=100).any(|i| {
                let m = Motion {
                    now: i as f32 * 0.05,
                    ..rest
                };
                Pose::new(kind, &m).lid > 0.8
            }),
            "{kind:?} never blinked"
        );
    }
}

#[test]
fn every_critter_reacts_to_motion_and_clicks_without_the_standard_drawing() {
    let at = pos2(31., 32.);
    for kind in own::EVERY {
        let idle = Motion {
            now: 0.43,
            ..Motion::REST
        };
        let held = Motion {
            pressed: 0.14,
            held: true,
            ..idle
        };
        let moving = Motion {
            lean: v(1150., -280.),
            pace: Pace::demo(0.5),
            ..idle
        };
        let still = picture(kind, at, 1., &idle);
        assert!(!still.is_empty(), "{kind:?}");
        assert!(
            still != picture(kind, at, 1., &held),
            "{kind:?} ignores clicks"
        );
        assert!(
            still != picture(kind, at, 1., &moving),
            "{kind:?} ignores motion"
        );
        let mut standard = Vec::new();
        paint_standard(&mut standard, kind, at, (1., Xf::ID), palette(), &idle);
        assert!(
            !still.starts_with(&standard[..standard.len().min(4)]),
            "{kind:?} reuses a standard cursor"
        );
    }
}

#[test]
fn no_spikes_in_the_tessellated_animation_at_extreme_scales_and_lean() {
    for kind in own::EVERY {
        for (scale, at) in [(0.75, pos2(1930.13, 401.82)), (1.75, pos2(311.6, 877.5))] {
            for step in (0..=64).chain([78, 147, 159, 279, 318, 420, 430]) {
                let t = step as f32 * 0.05;
                let mut m = Motion::demo(t as f64);
                if step % 2 == 0 {
                    m.lean = Vec2::angled(t * 5.) * 3100.;
                }
                if step > 56 {
                    m.still = 10.;
                }
                let mut shapes = Vec::new();
                let bend = if kind == CursorKind::ScreenPick {
                    Xf::ID
                } else {
                    Xf::stretch(Vec2::angled(t * 5.), [0.7, 1., 1.2][step % 3])
                };
                paint(&mut shapes, kind, at, (scale, bend), palette(), &m);
                let mut tessellator = Tessellator::new(1., Default::default(), [1, 1], Vec::new());
                let mut vertices = Mesh::default();
                assert!(!shapes.is_empty(), "{kind:?}");
                for shape in shapes {
                    let bounds = shape.visual_bounding_rect().expand(3.);
                    vertices.clear();
                    tessellator.tessellate_shape(shape, &mut vertices);
                    for vertex in &vertices.vertices {
                        assert!(
                            vertex.pos.distance(at) < scale * 36. + 3.
                                && bounds.contains(vertex.pos),
                            "{kind:?} at {t}/{scale} spike at {:?}",
                            vertex.pos - at
                        );
                    }
                }
            }
        }
    }
}

/// Test pixel centres in the antialiased triangles, including their fringes
/// and the shadow. A ring's bounding rectangle alone says very little here.
fn covers(mesh: &Mesh, at: Pos2) -> bool {
    let turn = |a: Pos2, b: Pos2, c: Pos2| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    mesh.indices.as_chunks::<3>().0.iter().any(|&idx| {
        let [a, b, c] = idx.map(|i| mesh.vertices[i as usize].pos);
        let area = turn(a, b, c);
        if area.abs() < 1e-6 {
            return false;
        }
        let sign = area.signum();
        turn(a, b, at) * sign >= 0. && turn(b, c, at) * sign >= 0. && turn(c, a, at) * sign >= 0.
    })
}

#[test]
fn the_ducks_ring_and_shadow_leave_a_clear_patch_at_every_scale() {
    let at = pos2(37.25, 39.91);
    for scale in [0.75, 1., 1.75] {
        for t in [0., 0.1, 0.56, 1.15, 1.27, 1.85, 2.07, 7.6, 13.9] {
            let sample = Color32::from_rgb(9, 237, 83);
            let motion = Motion {
                sample: Some(sample),
                ..Motion::demo(t)
            };
            let ring = mesh(picture(CursorKind::ScreenPick, at, scale, &motion));
            assert!(ring.vertices.iter().any(|v| v.color == sample));
            for x in 36..=38 {
                for y in 38..=40 {
                    let pos = pos2(x as f32 + 0.5, y as f32 + 0.5);
                    assert!(
                        !covers(&ring, pos),
                        "sample {pos:?} covered at {scale}, {t}"
                    );
                }
            }
        }
    }
}

#[test]
fn settings_exposes_all_shared_variants_without_changing_their_switch() {
    let ctx = Context::default();
    let mut seen = Vec::new();
    let kinds = CursorKind::STATES.into_iter().chain(CursorKind::ACTIONS);
    for base in kinds {
        let variants = preview::variants(base);
        if variants.is_empty() {
            seen.push(base);
            continue;
        }
        for (index, &kind) in variants.iter().enumerate() {
            let mouse = pos2(8. + (index as f32 + 0.5) * 58. / variants.len() as f32, 27.);
            for _ in 0..2 {
                ctx.data_mut(|data| data.remove::<Request>(Id::new(REQUEST_ID)));
                let _ = ctx.run(
                    egui::RawInput {
                        events: vec![egui::Event::PointerMoved(mouse)],
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            let response = super::super::preview(
                                ui,
                                base,
                                &CursorSettings {
                                    pack: CursorPack::Critters,
                                    animated: false,
                                    ..Default::default()
                                },
                                &crate::settings::Theme::default(),
                            );
                            assert!(response.rect.contains(mouse));
                        });
                    },
                );
            }
            let request = ctx.data(|d| d.get_temp::<Request>(Id::new(REQUEST_ID)));
            assert_eq!(request.map(|r| r.kind), Some(kind));
            assert_eq!(kind.key(), base.key());
            seen.push(kind);
        }
    }
    assert_eq!(seen.len(), own::EVERY.len());
    for kind in own::EVERY {
        assert!(seen.contains(&kind), "{kind:?}");
    }
}

#[test]
fn a_stationary_click_wakes_the_cursor_even_if_the_mouse_never_moves() {
    let ctx = Context::default();
    let mut runtime = CursorRuntime::default();
    let theme = crate::settings::Theme::default();
    let prefs = CursorSettings {
        pack: CursorPack::Critters,
        ..Default::default()
    };
    let pos = pos2(50., 50.);
    for (time, buttons) in [
        (0., &[][..]),
        (12., &[][..]),
        (12.2, &[true][..]),
        (12.25, &[false][..]),
        (23., &[true, false][..]),
    ] {
        let mut events = vec![egui::Event::PointerMoved(pos)];
        for &pressed in buttons {
            events.push(egui::Event::PointerButton {
                pos,
                pressed,
                button: egui::PointerButton::Primary,
                modifiers: Default::default(),
            });
        }
        let _ = ctx.run(
            egui::RawInput {
                events,
                time: Some(time),
                ..Default::default()
            },
            |ctx| {
                request(ctx, CursorKind::Link);
                runtime.finish_frame(ctx, &prefs, &theme, true);
            },
        );
        assert_eq!(runtime.shown, Some(CursorKind::Link));
        assert_eq!(runtime.moved_at, if buttons.is_empty() { 0. } else { time });
    }
    assert_eq!((runtime.pressed_at, runtime.released_at), (23., 23.));
    assert!(!runtime.held);
}

#[test]
fn all_pointed_tools_touch_the_same_pixel_during_a_flick_or_a_press() {
    use CursorKind::*;
    let at = pos2(90.43, 80.27);
    let mut pal = palette();
    pal.shadow = Color32::TRANSPARENT;
    for kind in [
        Arrow,
        Subselect,
        Link,
        Pen,
        PenClose,
        Pencil,
        Knife,
        KnifeCut,
        Eyedropper,
        Bucket,
        Lasso,
        RasterBrush,
        RasterEraser,
        Smudge,
        Snap,
        SelectAdd,
        SelectRemove,
        CopyDrag,
        Locked,
    ] {
        for t in [0., 0.1, 1.2, 1.54, 1.85, 1.93, 2.25, 14.] {
            let m = Motion {
                lean: Vec2::angled(t as f32 * 6.3) * 2300.,
                ..Motion::demo(t)
            };
            let mut shapes = Vec::new();
            paint(
                &mut shapes,
                kind,
                at,
                (1., Xf::stretch(Vec2::angled(1.17), 1.2)),
                pal,
                &m,
            );
            assert!(
                covers(&mesh(shapes), at),
                "{kind:?} missed its hotspot at {t}"
            );
        }
    }
}

#[test]
fn stationary_critters_keep_animating_even_asleep_and_stop_in_the_background() {
    use std::time::Duration;

    let ctx = Context::default();
    let mut runtime = CursorRuntime::default();
    let theme = crate::settings::Theme::default();
    let mut prefs = CursorSettings {
        pack: CursorPack::Critters,
        ..Default::default()
    };
    let mut frame = |time, prefs: &CursorSettings, vsync, focused, minimized| {
        let mut input = egui::RawInput {
            time: Some(time),
            focused,
            ..Default::default()
        };
        input
            .viewports
            .get_mut(&egui::ViewportId::ROOT)
            .unwrap()
            .minimized = Some(minimized);
        // Move once, then let the pointer rest with no further input.
        if time == 0.0 {
            input.events.push(egui::Event::PointerMoved(pos2(50., 50.)));
        }
        let out = ctx.run(input, |ctx| {
            request(ctx, CursorKind::Arrow);
            runtime.finish_frame(ctx, prefs, &theme, vsync);
        });
        out.viewport_output[&egui::ViewportId::ROOT].repaint_delay
    };
    frame(0., &prefs, true, true, false);
    // egui can carry an immediate request into one more frame. Check the
    // following frames too, after both startup and the nap transition.
    for time in [1., 2., 3., 10., 11., 12.] {
        assert_eq!(frame(time, &prefs, true, true, false), Duration::ZERO);
    }
    frame(13., &prefs, false, true, false);
    let unsynced = frame(14., &prefs, false, true, false);
    assert!(!unsynced.is_zero() && unsynced <= Duration::from_secs_f64(1. / 60.));
    assert_eq!(frame(15., &prefs, true, false, false), Duration::MAX);
    assert_eq!(frame(16., &prefs, true, true, true), Duration::MAX);
    prefs.animated = false;
    assert_eq!(frame(17., &prefs, true, true, false), Duration::MAX);
    prefs.animated = true;
    prefs.pack = CursorPack::Retro;
    assert_eq!(
        frame(18., &prefs, true, true, false),
        Duration::from_millis(125)
    );
    prefs.pack = CursorPack::Standard;
    assert_eq!(frame(19., &prefs, true, true, false), Duration::MAX);
}

#[test]
fn flicks_keep_the_same_pace_across_frame_rates_and_preserve_pointer_velocity() {
    let run = |pack, steps| {
        let mut runtime = CursorRuntime {
            held: true,
            ..Default::default()
        };
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            runtime.follow(pos2(-3000. * t, 4000. * t), t as f64, pack);
        }
        runtime
    };
    let reference = run(CursorPack::Critters, 60).pace;
    for fps in [30, 60, 144, 240] {
        let critter = run(CursorPack::Critters, fps);
        let standard = run(CursorPack::Standard, fps);
        assert_eq!(critter.velocity, standard.velocity);
        assert!(critter.lean.length() < 1800.);
        assert!((standard.travel - 5000.).abs() < 0.1);
        let pace = critter.pace;
        assert!((0.85..1.).contains(&pace.run));
        assert!((pace.run - reference.run).abs() < 0.001);
        assert_eq!(pace.drag, pace.run);
        assert!((pace.roll + pace.run * 0.6).abs() < 0.001);
    }
}

#[test]
fn a_reversal_brakes_the_wheels_and_a_pause_does_not_skip_a_cycle() {
    let mut pace = Pace::REST;
    let dt = 1. / 60.;
    let mut prev = 0.;
    for _ in 0..30 {
        let before = pace.run;
        pace.advance(2000., 2000., dt, true);
        let step = pace.run - before;
        assert!(step > prev && step <= dt);
        prev = step;
    }
    let forward = pace.roll;
    pace.advance(2000., -2000., dt, true);
    assert!(pace.roll > forward);
    for _ in 0..10 {
        pace.advance(2000., -2000., dt, true);
    }
    assert!(pace.roll < forward);
    let moving = pace;
    pace.advance(10000., 10000., 0.25, false);
    assert!(pace.run - moving.run < 0.045);
    for _ in 0..60 {
        pace.advance(0., 0., dt, false);
    }
    assert!(pace.rate.length() < 0.001);
    assert_eq!(pace.roll, moving.roll);
    assert_eq!(pace.drag, moving.drag);
}
