use super::*;

#[test]
fn a_fast_eraser_splits_the_line_and_a_copy_keeps_the_original() {
    let mut pad = Flipbook::default();
    pad.book.active().lines = Arc::new(vec![Arc::new(Line {
        pen: INK,
        width: 6.,
        points: vec![pos2(40., 100.), pos2(500., 100.)],
    })]);
    pad.insert(true);
    pad.edit(|b| {
        assert!(erase::erase(b.active(), pos2(250., 45.), pos2(250., 155.), 22.).unwrap());
    });
    let sheets = &pad.book.sheets;
    assert_eq!(sheets[0].lines.len(), 1);
    let pieces = &sheets[1].lines;
    assert_eq!(pieces.len(), 2);
    assert!((pieces[0].points[1].x - 236.).abs() < 0.01);
    assert!((pieces[1].points[0].x - 264.).abs() < 0.01);
    pad.history(false);
    assert_eq!(pad.book.sheets[1].lines.len(), 1);
    pad.history(true);
    assert_eq!(pad.book.sheets[1].lines.len(), 2);
}

#[test]
fn long_loops_round_trip_holds_blanks_and_editable_ink() {
    let mut pad = Flipbook::default();
    pad.book = example::bounce(false);
    pad.book.active().hold = 4;
    pad.insert(false);
    pad.book.active().hold = 2;
    assert_eq!(pad.book.frame_at(3), 0);
    assert_eq!(pad.book.frame_at(4), 1);
    assert_eq!(pad.book.frame_at(6), 2);
    pad.select(20);
    pad.insert(false);
    let bytes = v2::write_packed(&pad.book.project()).unwrap();
    let project = v2::parse(&bytes).unwrap();
    let stage = &project.q0rgs[0];
    let layer = &stage.layers[0];
    assert_eq!(project.meta.fps, 12);
    assert_eq!(stage.frame_count, 26);
    assert_eq!(layer.explicit_keyframes.len(), 22);
    assert!(layer.is_blank_keyframe(4));
    assert!(layer.is_blank_keyframe(25));
    assert!(layer.placements.iter().any(|p| p.frame == 6));
    let v2::Asset::Vector(ball) = &project.assets[2] else {
        panic!()
    };
    assert_eq!(ball.stroke.as_ref().unwrap().width, 7.);
}

use egui::{Event, Key, Modifiers, PointerButton};

#[test]
fn pencil_eraser_history_and_frame_keys_work_in_the_real_panel() {
    let mut pad = Flipbook::default();
    let ctx = egui::Context::default();
    crate::theme::install(&ctx);
    crate::q0lang::fonts::install(&ctx, "Consolas");
    crate::settings::Theme::from_builtin(&crate::settings::Theme::PRESETS[1]).apply(&ctx);
    let draw = |pad: &mut Flipbook, events: Vec<Event>, modifiers| {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(545., 350.))),
                events,
                modifiers,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::none())
                    .show(ctx, |ui| {
                        pad.show(ui, true);
                    });
            },
        )
    };
    let empty = draw(&mut pad, vec![], Modifiers::NONE);
    let find = |label: &str| {
        empty
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(t) if t.galley.text() == label => {
                    Some(t.visual_bounding_rect().center())
                }
                _ => None,
            })
            .unwrap()
    };
    let drag = |pad: &mut Flipbook, a: Pos2, b: Pos2, button, mods| {
        let event = |pos, pressed| Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: mods,
        };
        draw(pad, vec![Event::PointerMoved(a), event(a, true)], mods);
        draw(
            pad,
            vec![Event::PointerMoved(a.lerp(b, 0.25)), Event::PointerMoved(b)],
            mods,
        );
        draw(pad, vec![event(b, false)], mods);
    };
    let press = |pad: &mut Flipbook, key, modifiers| {
        let key = |pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        };
        draw(pad, vec![key(true), key(false)], modifiers);
    };
    let center = find("Draw here");
    let x = vec2(74., 0.);
    let y = vec2(0., 40.);
    drag(
        &mut pad,
        center - x,
        center + x,
        PointerButton::Primary,
        Modifiers::NONE,
    );
    assert_eq!(pad.book.sheets[0].lines[0].points.len(), 3);
    press(&mut pad, Key::F6, Modifiers::NONE);
    assert_eq!(pad.book.current, 1);
    drag(
        &mut pad,
        center - y,
        center + y,
        PointerButton::Secondary,
        Modifiers::NONE,
    );
    assert_eq!(pad.book.sheets[1].lines.len(), 2);
    assert_eq!(pad.book.sheets[0].lines.len(), 1);
    press(&mut pad, Key::Z, Modifiers::COMMAND);
    assert_eq!(pad.book.sheets[1].lines.len(), 1);
    press(&mut pad, Key::Z, Modifiers::COMMAND | Modifiers::SHIFT);
    assert_eq!(pad.book.sheets[1].lines.len(), 2);
    press(&mut pad, Key::F7, Modifiers::NONE);
    assert!(pad.book.sheets[2].lines.is_empty());
    drag(
        &mut pad,
        find("2"),
        find("3"),
        PointerButton::Primary,
        Modifiers::SHIFT,
    );
    assert_eq!(pad.book.sheets[2].lines.len(), 2);
    drag(
        &mut pad,
        find("3"),
        find("1"),
        PointerButton::Primary,
        Modifiers::NONE,
    );
    assert_eq!(pad.book.current, 0);
    press(&mut pad, Key::Space, Modifiers::NONE);
    assert!(pad.playing.is_some());
    press(&mut pad, Key::Space, Modifiers::NONE);
    assert!(pad.playing.is_none());
}
