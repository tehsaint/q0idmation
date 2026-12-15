use super::*;
use crate::settings::{Theme, UiDensity};
use egui::{Event, FullOutput, Pos2, RawInput, Shape, ViewportId};

fn setup() -> (Context, EditorApp) {
    let ctx = Context::default();
    crate::theme::install(&ctx);
    crate::q0lang::fonts::install(&ctx, "Consolas");
    let mut app = EditorApp::default();
    app.settings = Default::default();
    app.settings.theme.apply(&ctx);
    app.handle(&ctx, Action::CreateProject(Default::default()));
    (ctx, app)
}

fn draw(
    ctx: &Context,
    app: &mut EditorApp,
    w: f32,
    events: Vec<Event>,
    maximized: bool,
    fullscreen: bool,
) -> FullOutput {
    let mut input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, 640.))),
        events,
        focused: true,
        ..Default::default()
    };
    let viewport = input.viewports.get_mut(&ViewportId::ROOT).unwrap();
    viewport.maximized = Some(maximized);
    viewport.fullscreen = Some(fullscreen);
    ctx.run(input, |ctx| ui::editor_header(ctx, || render(app, ctx)))
}

fn mouse(pos: Pos2, pressed: bool) -> Vec<Event> {
    vec![
        Event::PointerMoved(pos),
        Event::PointerButton {
            pos,
            pressed,
            button: PointerButton::Primary,
            modifiers: Default::default(),
        },
    ]
}

fn click(ctx: &Context, app: &mut EditorApp, pos: Pos2, maximized: bool) -> Vec<ViewportCommand> {
    draw(ctx, app, 960., mouse(pos, true), maximized, false);
    let mut out = draw(ctx, app, 960., mouse(pos, false), maximized, false);
    out.viewport_output
        .remove(&ViewportId::ROOT)
        .unwrap()
        .commands
}

#[test]
fn caption_and_transport_are_independent_of_window_buttons() {
    let (ctx, mut app) = setup();
    app.settings.title_actions.push(TitleAction::Playback);
    let h = ui::chrome(&ctx).tab_height() + 7.;
    let layout = Layout::new(
        Rect::from_min_size(Pos2::ZERO, vec2(960., h)),
        app.settings.title_actions.iter().copied(),
    );
    draw(&ctx, &mut app, 960., vec![], false, false);
    let commands = click(&ctx, &mut app, layout.actions[0].1.center(), false);
    assert!(commands.is_empty());
    app.flush_pending_actions();
    assert!(app.session.playing);
    assert!(click(&ctx, &mut app, layout.actions[0].1.center(), false).is_empty());
    app.flush_pending_actions();
    assert!(!app.session.playing);
    assert!(click(&ctx, &mut app, layout.buttons[0].center(), false)
        .contains(&ViewportCommand::Minimized(true)));
    assert!(click(&ctx, &mut app, layout.buttons[1].center(), false)
        .contains(&ViewportCommand::Maximized(true)));
    assert!(click(&ctx, &mut app, layout.buttons[1].center(), true)
        .contains(&ViewportCommand::Maximized(false)));
    let pos = pos2(215., h * 0.5);
    assert!(click(&ctx, &mut app, pos, false).is_empty());
    assert!(click(&ctx, &mut app, pos, false).contains(&ViewportCommand::Maximized(true)));
    draw(&ctx, &mut app, 960., mouse(pos, true), false, false);
    let out = draw(
        &ctx,
        &mut app,
        960.,
        vec![Event::PointerMoved(pos + vec2(26., 2.))],
        false,
        false,
    );
    assert!(out.viewport_output[&ViewportId::ROOT]
        .commands
        .contains(&ViewportCommand::StartDrag));
}

#[test]
fn title_fits_and_follows_theme_without_reopening_window() {
    let (ctx, mut app) = setup();
    app.state.project.meta.name = "Анимация — café 0123456789 ".repeat(10);
    app.state.mark_dirty();
    app.settings.title_actions.push(TitleAction::Playback);
    for preset in Theme::PRESETS {
        for (width, density) in [
            (400., UiDensity::Compact),
            (900., UiDensity::Normal),
            (1440., UiDensity::Roomy),
        ] {
            app.settings.theme = Theme::from_builtin(preset);
            app.settings.theme.ui_density = density;
            app.settings.theme.apply(&ctx);
            let out = draw(&ctx, &mut app, width, vec![], false, false);
            let chrome = ui::chrome(&ctx);
            let h = chrome.tab_height() + 7.;
            let layout = Layout::new(
                Rect::from_min_size(Pos2::ZERO, vec2(width, h)),
                app.settings.title_actions.iter().copied(),
            );
            assert!(out.shapes.iter().any(|shape|matches!(&shape.shape,Shape::Rect(r) if r.fill==chrome.accent && r.rect.width()==22.)));
            let label = out
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    Shape::Text(t) if t.galley.text().starts_with("Анимация") => Some(t),
                    _ => None,
                })
                .expect("document title");
            assert!(label.galley.elided);
            let rect = label.visual_bounding_rect();
            assert!(
                rect.left() > 80.
                    && rect.right() + 16. <= layout.caption.right()
                    && rect.bottom() <= h,
                "{rect:?} {width}"
            );
            assert_eq!(
                out.shapes
                    .iter()
                    .any(|s| matches!(&s.shape,Shape::Text(t) if t.galley.text().contains(" / "))),
                width >= 660.
            );
        }
    }
    let full = draw(&ctx, &mut app, 960., vec![], false, true);
    assert!(!full
        .shapes
        .iter()
        .any(|s| matches!(&s.shape, Shape::Text(_))));
}

#[test]
fn customize_from_empty_then_restore_the_saved_order_and_clear() {
    use TitleAction::*;
    let (ctx, mut app) = setup();
    let bar = Rect::from_min_size(Pos2::ZERO, vec2(960., ui::chrome(&ctx).tab_height() + 7.));
    let layout = Layout::new(bar, app.settings.title_actions.iter().copied());
    assert!(layout.actions.is_empty());
    let default = draw(&ctx, &mut app, 960., vec![], false, false);
    assert!(!default
        .shapes
        .iter()
        .any(|s| matches!(&s.shape, Shape::Text(t) if t.galley.text().contains(" / "))));
    click(&ctx, &mut app, layout.customize.center(), false);
    let find = |app: &mut EditorApp, text: &str| {
        draw(&ctx, app, 960., vec![], false, false);
        let out = draw(&ctx, app, 960., vec![], false, false);
        out.shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.text() == text => {
                    Some(t.visual_bounding_rect().center())
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing {text}"))
    };
    for label in ["Playback & frame counter", "Save", "Always on top"] {
        let pos = find(&mut app, label);
        click(&ctx, &mut app, pos, false);
    }
    assert_eq!(app.settings.title_actions, [Playback, Save, Pin]);
    let first = find(&mut app, "Playback & frame counter");
    let right = layout.customize.right();
    click(&ctx, &mut app, pos2(right - 39., first.y), false);
    assert_eq!(app.settings.title_actions, [Save, Playback, Pin]);
    let second = find(&mut app, "Playback & frame counter");
    click(&ctx, &mut app, pos2(right - 18., second.y), false);
    assert_eq!(app.settings.title_actions, [Save, Pin]);
    let encoded = serde_json::to_vec(&app.settings).unwrap();
    let loaded: crate::settings::Settings = serde_json::from_slice(&encoded).unwrap();
    assert_eq!(loaded.title_actions, [Save, Pin]);
    let reset = find(&mut app, "Clear all");
    click(&ctx, &mut app, reset, false);
    assert!(app.settings.title_actions.is_empty());
    click(&ctx, &mut app, pos2(50., 320.), false);
    let out = draw(&ctx, &mut app, 960., vec![], false, false);
    assert!(!out
        .shapes
        .iter()
        .any(|s| matches!(&s.shape,Shape::Text(t) if t.galley.text()=="Add buttons")));
}

#[test]
fn menu_is_a_solid_band_without_lines_over_the_shared_header() {
    let (ctx, mut app) = setup();
    app.settings.theme = Theme::from_builtin(&Theme::PRESETS[1]);
    app.settings.theme.apply(&ctx);
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 720.))),
        ..Default::default()
    };
    let (mut menu_top, mut menu_bottom, mut bottom) = (0., 0., 0.);
    let output = ctx.run(input, |ctx| {
        ui::editor_header(ctx, || {
            render(&mut app, ctx);
            menu_top = ctx.available_rect().top();
            crate::panels::menu::render_bar(&mut app, ctx);
            menu_bottom = ctx.available_rect().top();
            crate::panels::tabs::render(&mut app, ctx);
        });
        bottom = ctx.available_rect().top();
    });
    let bars: Vec<_> = output
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            Shape::Mesh(m) if m.calc_bounds().width() >= 1279. => Some(m.calc_bounds()),
            _ => None,
        })
        .collect();
    assert_eq!(bars.len(), 1);
    assert_eq!(bars[0].top(), 0.);
    assert_eq!(bars[0].bottom(), bottom);
    assert!(menu_top > 0. && menu_bottom > menu_top && bottom > menu_bottom);
    let bar = ui::chrome(&ctx).bar;
    assert!(output.shapes.iter().any(|s| matches!(
        &s.shape, Shape::Rect(r) if r.rect.width() >= 1279.
            && r.rect.top() == menu_top && r.rect.bottom() == menu_bottom
            && r.fill.a() == 255 && !bar.contains(&r.fill) && r.stroke.is_empty()
    )));
    assert!(!output.shapes.iter().any(|s| matches!(
        &s.shape, Shape::LineSegment {points: [a,b], stroke}
            if b.x - a.x >= 1279. && a.y == b.y && !stroke.is_empty()
    )));
}
