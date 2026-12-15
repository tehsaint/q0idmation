//! User-chosen shortcuts only. The adjacent menu bar already owns panel toggles.
use super::*;
use crate::settings::TitleAction::*;
use egui::{Id, Painter, Vec2, WindowLevel};

const ALL: [TitleAction; 12] = [
    Playback,
    Save,
    Open,
    Import,
    Undo,
    Redo,
    Preview,
    FastPreview,
    StageOnly,
    Outline,
    Script,
    Pin,
];

fn label(item: TitleAction) -> &'static str {
    match item {
        Playback => "Playback & frame counter",
        Save => "Save",
        Open => "Open project",
        Import => "Import media",
        Undo => "Undo",
        Redo => "Redo",
        Preview => "Animation preview",
        FastPreview => "Fast preview · current scene",
        StageOnly => "Stage only",
        Outline => "Outline mode",
        Script => "Script editor",
        Pin => "Always on top",
    }
}

pub(super) fn available(app: &EditorApp, item: TitleAction, project: bool) -> bool {
    match item {
        Pin => true,
        Open => app.model_studio.is_none(),
        Save => app.has_active_document() && app.model_studio.is_none(),
        Preview => project,
        _ => project && !app.session.show_animation_preview,
    }
}

fn pinned(ctx: &Context) -> bool {
    ctx.data(|d| {
        d.get_temp::<bool>(Id::new("editor_topmost"))
            .unwrap_or(false)
    })
}

fn pin(ctx: &Context, on: bool) {
    ctx.data_mut(|d| d.insert_temp(Id::new("editor_topmost"), on));
    ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if on {
        WindowLevel::AlwaysOnTop
    } else {
        WindowLevel::Normal
    }));
}

fn run(app: &mut EditorApp, ctx: &Context, item: TitleAction) {
    let action = match item {
        Playback => Action::TogglePlay,
        Save => Action::SaveProject,
        Open => Action::OpenProject,
        Import => Action::ImportMedia,
        Undo => Action::Undo,
        Redo => Action::Redo,
        Preview => return crate::panels::animation_preview::toggle(app, ctx),
        FastPreview => Action::FastPreview(true),
        StageOnly => Action::ToggleStageOnly,
        Outline => Action::ToggleOutlineMode,
        Script => Action::OpenQ0langEditor(None),
        Pin => return pin(ctx, !pinned(ctx)),
    };
    app.queue(action);
}

fn glyph(p: &Painter, r: Rect, item: TitleAction, ink: Color32) {
    let at = |x: f32, y: f32| r.min + vec2(x, y) * r.size() / 16.;
    let line = Stroke::new(1.45_f32, ink);
    let path = |points: &[(f32, f32)]| {
        p.add(egui::Shape::line(
            points.iter().map(|&(x, y)| at(x, y)).collect(),
            line,
        ))
    };
    let icon = match item {
        Playback => Icon::Play,
        Open => {
            path(&[
                (1.5, 13.),
                (1.5, 3.),
                (6., 3.),
                (8., 5.),
                (13., 5.),
                (13., 7.),
            ]);
            path(&[(1.5, 13.), (4., 7.), (15., 7.), (12.5, 13.), (1.5, 13.)]);
            return;
        }
        Import => Icon::Import,
        Undo => Icon::Undo,
        Redo => Icon::Redo,
        StageOnly => Icon::Fit,
        Preview => Icon::Camera,
        Save => {
            path(&[
                (2., 2.),
                (11., 2.),
                (14., 5.),
                (14., 14.),
                (2., 14.),
                (2., 2.),
            ]);
            path(&[(5., 14.), (5., 9.), (11., 9.), (11., 14.)]);
            path(&[(5., 2.), (5., 6.), (10., 6.), (10., 2.)]);
            return;
        }
        FastPreview => {
            for x in [2., 8.] {
                path(&[(x, 3.), (x + 5., 8.), (x, 13.)]);
            }
            return;
        }
        Outline => {
            path(&[(2., 13.), (7., 2.), (13., 13.), (2., 13.)]);
            for (x, y) in [(2., 13.), (7., 2.), (13., 13.)] {
                p.rect_filled(Rect::from_center_size(at(x, y), Vec2::splat(3.)), 0., ink);
            }
            return;
        }
        Script => {
            path(&[(5., 4.), (1., 8.), (5., 12.)]);
            path(&[(11., 4.), (15., 8.), (11., 12.)]);
            path(&[(9.5, 2.), (6.5, 14.)]);
            return;
        }
        Pin => {
            path(&[
                (5., 2.),
                (11., 2.),
                (11., 7.),
                (13., 10.),
                (3., 10.),
                (5., 7.),
                (5., 2.),
            ]);
            path(&[(8., 10.), (8., 15.)]);
            return;
        }
    };
    ui::paint_icon(p, r, icon, ink);
}

pub(super) fn button(app: &mut EditorApp, ui: &Ui, item: TitleAction, r: Rect, ch: Chrome) {
    if item == Playback {
        return super::playback(app, ui, r, ch);
    }
    let enabled = match item {
        Undo => app.online.connected() || app.history.can_undo(),
        Redo => app.online.connected() || app.history.can_redo(),
        _ => true,
    };
    let selected = match item {
        StageOnly => app.stage_only,
        Outline => app.session.outline_mode,
        Preview => app.session.show_animation_preview,
        Pin => pinned(ui.ctx()),
        _ => false,
    };
    let hit = ui.interact(
        r,
        ui.id().with(("quick", item)),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    if enabled {
        ui::paint_control(ui, &hit, r, 5., selected);
    }
    let ink = if selected {
        ui.visuals().selection.stroke.color
    } else if enabled {
        ch.text
    } else {
        ch.text.gamma_multiply(0.35)
    };
    glyph(
        ui.painter(),
        Rect::from_center_size(r.center(), Vec2::splat(16.)),
        item,
        ink,
    );
    if hit.on_hover_text(label(item)).clicked() && enabled {
        run(app, ui.ctx(), item);
    }
}

pub(super) fn customize(app: &mut EditorApp, ui: &Ui, layout: &Layout, project: bool, ch: Chrome) {
    let rect = layout.customize;
    let popup = ui.id().with("title_actions");
    let hit = ui.interact(rect, ui.id().with("customize"), Sense::click());
    if hit.clicked() {
        ui.memory_mut(|m| m.toggle_popup(popup));
    }
    let open = ui.memory(|m| m.is_popup_open(popup));
    ui::paint_control(ui, &hit, rect, 5., open);
    let ink = if open {
        ui.visuals().selection.stroke.color
    } else {
        ch.text.gamma_multiply(0.82)
    };
    let c = rect.center();
    for (x, y) in [(-3., -4.), (3., 0.), (-2., 4.)] {
        ui.painter()
            .hline(c.x - 7.0..=c.x + 7., c.y + y, (1.1, ink));
        ui.painter().circle_filled(c + vec2(x, y), 2., ink);
    }
    if !open {
        hit.on_hover_text("Customize title bar");
        return;
    }
    let ctx = ui.ctx();
    let area = egui::Area::new(popup)
        .order(egui::Order::Foreground)
        .fixed_pos(rect.right_bottom() + vec2(0., 5.))
        .pivot(Align2::RIGHT_TOP)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_width(272.);
                ui.horizontal(|ui| {
                    ui.strong("Title bar");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui::icon_button(ui, Icon::Close, "Done").clicked() {
                            ui.memory_mut(|m| m.close_popup());
                        }
                    });
                });
                let hidden: Vec<_> = app
                    .settings
                    .title_actions
                    .iter()
                    .copied()
                    .filter(|&a| available(app, a, project))
                    .skip(layout.actions.len())
                    .collect();
                if !hidden.is_empty() {
                    ui.weak("More actions");
                    ui.horizontal_wrapped(|ui| {
                        for item in hidden {
                            let (r, _) = ui.allocate_exact_size(
                                vec2(if item == Playback { 156. } else { 24. }, 24.),
                                Sense::hover(),
                            );
                            button(app, ui, item, r, ch);
                        }
                    });
                }
                ui.separator();
                let mut items = app.settings.title_actions.clone();
                egui::ScrollArea::vertical()
                    .max_height((ctx.screen_rect().height() - 155.).max(80.))
                    .show(ui, |ui| {
                        editor(ui, &mut items, ch);
                    });
                if items != app.settings.title_actions {
                    if !items.contains(&Pin) && pinned(ctx) {
                        pin(ctx, false);
                    }
                    app.settings.title_actions = items;
                    app.settings.save();
                    ctx.request_repaint();
                }
            });
        });
    if (area.response.clicked_elsewhere() && !hit.clicked())
        || ctx.input(|i| i.key_pressed(egui::Key::Escape))
    {
        ui.memory_mut(|m| m.close_popup());
    }
}

fn editor(ui: &mut Ui, items: &mut Vec<TitleAction>, ch: Chrome) {
    let current = items.clone();
    if !current.is_empty() {
        ui.horizontal(|ui| {
            ui.weak("On the title bar");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Clear all").clicked() {
                    items.clear();
                }
            });
        });
    }
    for (idx, &item) in current.iter().enumerate() {
        ui.push_id(("shown", item), |ui| {
            ui.horizontal(|ui| {
                let (icon, _) = ui.allocate_exact_size(Vec2::splat(16.), Sense::hover());
                glyph(ui.painter(), icon, item, ch.text);
                ui.label(label(item));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 1.;
                    if ui::sized_icon_button(ui, Icon::Close, "Remove", 20.).clicked() {
                        items.remove(idx);
                    }
                    if idx + 1 < current.len()
                        && ui::sized_icon_button(ui, Icon::Down, "Move right", 20.).clicked()
                    {
                        items.swap(idx, idx + 1);
                    }
                    if idx > 0 && ui::sized_icon_button(ui, Icon::Up, "Move left", 20.).clicked() {
                        items.swap(idx, idx - 1);
                    }
                });
            });
        });
    }
    if !current.is_empty() && current.len() < ALL.len() {
        ui.separator();
    }
    if current.len() < ALL.len() {
        ui.weak("Add buttons");
    }
    for item in ALL.into_iter().filter(|a| !current.contains(a)) {
        let (r, hit) = ui.allocate_exact_size(vec2(ui.available_width(), 24.), Sense::click());
        if hit.hovered() {
            ui.painter()
                .rect_filled(r, 4., ch.accent.gamma_multiply(0.14));
        }
        let icon = Rect::from_center_size(r.left_center() + vec2(12., 0.), Vec2::splat(16.));
        glyph(ui.painter(), icon, item, ch.text);
        ui.painter().text(
            r.left_center() + vec2(29., 0.),
            Align2::LEFT_CENTER,
            label(item),
            egui::TextStyle::Button.resolve(ui.style()),
            ch.text,
        );
        ui::paint_icon(
            ui.painter(),
            Rect::from_center_size(r.right_center() - vec2(12., 0.), Vec2::splat(14.)),
            Icon::Add,
            ch.accent,
        );
        if hit.clicked() {
            items.push(item);
        }
    }
}
