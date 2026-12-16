use super::*;
use crate::hotkeys::{ShortcutChord, ShortcutCommand, ShortcutKey};
use crate::settings::Theme;
use egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput};

fn setup(light: bool) -> (Context, EditorApp) {
    let ctx = Context::default();
    crate::theme::install(&ctx);
    crate::q0lang::fonts::install(&ctx, "Consolas");
    let mut app = EditorApp::default();
    app.settings = Default::default();
    app.settings.theme = Theme::from_builtin(if light {
        Theme::PRESETS.iter().find(|p| p.id == "light").unwrap()
    } else {
        &Theme::PRESETS[1]
    });
    app.settings.theme.apply(&ctx);
    (ctx, app)
}

#[test]
fn topics_are_complete_and_search_follows_editor_key_bindings() {
    let mut deck = Deck::today();
    for topic in Topic::ALL {
        deck.filter(Some(topic));
        assert!(deck.indices().count() >= 8);
        assert_eq!(TIPS[deck.current].topic, topic);
    }
    deck.filter(None);
    assert_eq!(deck.indices().count(), TIPS.len());
    let mut titles = std::collections::HashSet::new();
    for t in TIPS {
        assert!(titles.insert(t.title));
        assert!(!t.detail.is_empty());
    }
    assert!(matches(&TIPS[0], "Alt + Drag", "alt+drag"));
    let mut settings = crate::hotkeys::HotkeySettings::default();
    let tip = TIPS
        .iter()
        .find(|t| t.title == "Start with a clean frame")
        .unwrap();
    let command = ShortcutCommand::InsertBlankKeyframe;
    assert_eq!(tip.shortcut(&settings), "F7");
    settings.set(command, vec![ShortcutChord::cmd_shift(ShortcutKey::J)]);
    let keys = tip.shortcut(&settings);
    assert!(matches(tip, &keys, "timeline Ctrl+Shift+J"));
    assert!(!matches(tip, &keys, "F7"));
    settings.set(command, vec![]);
    assert!(tip.shortcut(&settings).is_empty());
}

fn panel(
    ctx: &Context,
    app: &EditorApp,
    width: f32,
    events: Vec<Event>,
    index: Option<usize>,
) -> (egui::FullOutput, Deck) {
    let mut deck = None;
    let out = ctx.run(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 640.))),
            events,
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::none())
                .show(ctx, |ui| {
                    ui.add_space(480.);
                    let id = ui.id().with("home_tips");
                    if let Some(index) = index {
                        let mut value = Deck::today();
                        value.current = index;
                        ui.data_mut(|d| d.insert_temp(id, value));
                    }
                    let top = ui.cursor().top();
                    show(app, ui);
                    assert_eq!(ui.cursor().top() - top - ui.spacing().item_spacing.y, 26.);
                    deck = ui.data(|d| d.get_temp::<Deck>(id));
                });
        },
    );
    (out, deck.unwrap())
}

fn label(out: &egui::FullOutput, name: &str) -> Pos2 {
    out.shapes
        .iter()
        .rev()
        .find_map(|s| match &s.shape {
            egui::Shape::Text(t)
                if t.galley.text() == name
                    && s.clip_rect.contains(t.visual_bounding_rect().center()) =>
            {
                Some(t.visual_bounding_rect().center())
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("missing {name}"))
}

#[test]
fn browse_search_select_and_cycle_on_home() {
    let (ctx, app) = setup(false);
    let draw = |events| panel(&ctx, &app, 1100., events, None);
    let click = |pos: Pos2| {
        for pressed in [true, false] {
            draw(vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ]);
        }
        draw(vec![])
    };
    let (first, _) = panel(&ctx, &app, 1100., vec![], Some(0));
    let counter = label(&first, "01 / 64");
    assert_eq!(click(counter - vec2(41., 0.)).1.current, TIPS.len() - 1);
    assert_eq!(click(counter + vec2(41., 0.)).1.current, 0);
    assert_ne!(click(pos2(13., counter.y)).1.current, 0);
    let search = counter - vec2(67., 0.);
    click(search);
    let (menu, _) = draw(vec![]);
    click(label(&menu, "Flipbook"));
    let (list, state) = draw(vec![]);
    assert_eq!(state.filter, Some(Topic::Flipbook));
    let (_, picked) = click(label(&list, "Sketch the next pose"));
    assert_eq!(TIPS[picked.current].title, "Sketch the next pose");
    assert!(!ctx.memory(|m| m.any_popup_open()));
    let after = click(counter + vec2(41., 0.)).1;
    assert_eq!(TIPS[after.current].topic, Topic::Flipbook);
    click(search);
    let (menu, _) = draw(vec![]);
    click(label(&menu, "All tips"));
    let (list, _) = draw(vec![]);
    click(label(&list, "Search tips or shortcuts"));
    draw(vec![Event::Text("Ctrl+Enter".into())]);
    let (results, _) = draw(vec![]);
    let (_, selected) = click(label(&results, "Preview the whole movie"));
    assert_eq!(TIPS[selected.current].title, "Preview the whole movie");
}

#[test]
fn every_tip_stays_in_one_line_even_with_long_shortcuts() {
    for light in [false, true] {
        let (ctx, mut app) = setup(light);
        app.settings.hotkeys.set(
            ShortcutCommand::PasteInPlace,
            vec![ShortcutChord::cmd_shift(ShortcutKey::Backspace)],
        );
        for w in [284., 360., 416., 559., 560., 652., 940., 1320.] {
            for (i, tip) in TIPS.iter().enumerate() {
                let (out, _) = panel(&ctx, &app, w, vec![], Some(i));
                let mut text = Vec::new();
                for shape in &out.shapes {
                    if let egui::Shape::Text(t) = &shape.shape {
                        let r = t.visual_bounding_rect();
                        let caption = t.galley.text();
                        assert_eq!(t.galley.rows.len(), 1);
                        assert!(
                            r.top() >= 480. && r.bottom() <= 506.,
                            "outside row at {w}: {caption}"
                        );
                        if caption == tip.detail || caption == tip.title {
                            assert!(!t.galley.elided, "needlessly cut off at {w}: {caption}");
                        }
                        assert!(
                            shape.clip_rect.expand(1.).contains_rect(r),
                            "clipped {caption} at {w}, {r:?}"
                        );
                        text.push((caption, r));
                    }
                }
                let full = text.iter().any(|(s, _)| *s == tip.detail);
                let short = text.iter().any(|(s, _)| *s == tip.title);
                assert_ne!(full, short);
                assert!(w < 652. || full, "too short at {w}: {}", tip.detail);
                for (j, (s, r)) in text.iter().enumerate() {
                    for (other, box2) in &text[j + 1..] {
                        assert!(
                            !r.shrink(1.).intersects(*box2),
                            "overlap at {w}: {s} and {other}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn tap_short_tip_for_the_full_instruction() {
    let (ctx, app) = setup(false);
    let (first, _) = panel(&ctx, &app, 302., vec![], Some(0));
    let pos = label(&first, TIPS[0].title);
    for pressed in [true, false] {
        panel(
            &ctx,
            &app,
            302.,
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ],
            None,
        );
    }
    let (open, _) = panel(&ctx, &app, 302., vec![], None);
    assert!(label(&open, TIPS[0].detail).y < pos.y);
}
