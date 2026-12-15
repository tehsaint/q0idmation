//! Home fills the workspace. Only the lists scroll on a desktop.
mod flipbook;
mod logo;
pub(crate) use flipbook::Flipbook;

use egui::{pos2, vec2, Align2, Color32, FontId, Rect, RichText, ScrollArea, Sense, Stroke, Ui};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use crate::app::{Action, EditorApp, NewProjectSpec};
use crate::hotkeys::ShortcutCommand;
use crate::release_feed::{
    parse_release_markdown, short_date, MarkdownBlock, MarkdownSpan, MarkdownSpanKind,
    ReleaseFeedStatus, ReleaseNote,
};
use crate::ui::{blend, paint_icon, Icon};

pub fn render(app: &mut EditorApp, ui: &mut Ui) {
    app.release_feed.ensure_started(ui.ctx());
    app.release_feed.poll();
    page(app, ui);
}

fn page(app: &mut EditorApp, ui: &mut Ui) {
    if app.flipbook.expanded {
        flipbook(app, ui);
        return;
    }
    let size = ui.available_size();
    let margin = (size.x * 0.042).clamp(14., 112.);
    let width = size.x - 2. * margin;
    let wide = width >= 1540.;
    let gap = if wide { width * 0.022 } else { width * 0.03 };
    let banner = (size.y * if wide { 0.36 } else { 0.334 }).clamp(144., 480.);
    let pad = (size.y * 0.034).clamp(10., 48.);
    let tall = (size.y - banner - 2. * pad - 42.).max(286.);
    let separate = width >= 1010.;
    let stacked = width < 652.;
    let base = app.settings.theme.deep_bg.to_color32();
    ui.painter().rect_filled(
        ui.available_rect_before_wrap(),
        0.,
        blend(base, ui.visuals().text_color(), 0.022),
    );
    ScrollArea::vertical()
        .id_source("home_page")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.;
            hero(app, ui, margin, banner);
            ui.add_space(pad);
            egui::Frame::none()
                .inner_margin(egui::Margin::symmetric(margin, 0.))
                .show(ui, |ui| {
                    let width = ui.available_width();
                    ui.set_width(width);
                    if !app.autosave.recovered().is_empty() {
                        ui.scope(|ui| {
                            ui.spacing_mut().item_spacing.y = 5.;
                            recovered_work(app, ui);
                        });
                        ui.add_space(pad);
                    }
                    let origin = ui.cursor().min;
                    // Unfold tabs into neighboring columns as they gain enough room.
                    let mut column = |name: &str, x: f32, y: f32, w: f32, h: f32| {
                        let rect = Rect::from_min_size(origin + vec2(x, y), vec2(w, h));
                        let mut child = ui.child_ui_with_id_source(
                            rect,
                            egui::Layout::top_down(egui::Align::Min),
                            name,
                        );
                        child.set_clip_rect(ui.clip_rect().intersect(rect.expand(2.)));
                        child.spacing_mut().item_spacing = vec2(8., 6.);
                        child
                    };
                    if stacked {
                        quick_start(app, &mut column("sizes", 0., 0., width, 232.), 2);
                        workspace(app, &mut column("workspace", 0., 250., width, tall), 3);
                        ui.add_space(250.);
                    } else {
                        let left = if wide {
                            width * 0.163
                        } else {
                            (width * 0.224).max(214.)
                        };
                        let mut mid = width - left - gap;
                        quick_start(app, &mut column("sizes", 0., 0., left, tall), 1);
                        if separate {
                            let right = width * if wide { 0.224 } else { 0.277 };
                            mid -= right + gap;
                            let mut notes = column("notes", width - right, 0., right, tall);
                            heading(&mut notes, "What’s new");
                            release_feed(app, &mut notes);
                        }
                        if wide {
                            let w = mid * 0.53;
                            mid -= w + gap;
                            let mut pad = column("flipbook", left + mid + 2. * gap, 0., w, tall);
                            heading(&mut pad, "Flipbook");
                            pad.add_space(8.);
                            flipbook(app, &mut pad);
                        }
                        let tabs = if wide {
                            1
                        } else if separate {
                            2
                        } else {
                            3
                        };
                        workspace(
                            app,
                            &mut column("workspace", left + gap, 0., mid, tall),
                            tabs,
                        );
                    }
                    ui.add_space(tall + pad);
                    footer(app, ui);
                });
        });
}

fn dim(app: &EditorApp) -> Color32 {
    app.settings.theme.text_dim.to_color32()
}

fn accent(app: &EditorApp) -> Color32 {
    app.settings.theme.accent.to_color32()
}

fn hero(app: &mut EditorApp, ui: &mut Ui, margin: f32, height: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let base = app.settings.theme.deep_bg.to_color32();
    let accent = accent(app);
    let compact = rect.width() < 1050.;
    let tiny = rect.width() < 600.;
    let origin = rect.left_center() + vec2(margin, -height * 0.115);
    let size = if tiny {
        32.
    } else {
        (height * 0.245).clamp(40., 70.)
    };
    let ink = ui.visuals().strong_text_color();
    let p = ui.painter_at(rect);
    let width =
        if compact { 138.0_f32 } else { 202. }.min((rect.width() - margin * 2. - 10.) * 0.5);
    let title = p.layout_no_wrap("q0editor".to_owned(), FontId::proportional(size), ink);
    let controls = origin.x + (width * 2. + 10.).max(title.size().x + if tiny { 0. } else { 132. });
    logo::show(ui, rect, accent, base, controls);
    let mark = Align2::LEFT_CENTER.anchor_size(origin, title.size());
    p.galley(mark.min, title, ink);
    if !tiny {
        let version = env!("CARGO_PKG_VERSION").replace("-", "  ");
        p.text(
            pos2(mark.right() + 16., mark.center().y + size * 0.21),
            Align2::LEFT_CENTER,
            version,
            FontId::proportional(13.),
            blend(base, ink, 0.66),
        );
    }
    let height = (height * 0.17).clamp(38., 48.);
    let top = mark.bottom() + if compact { 11. } else { 16. };
    for (i, (command, icon, label, action)) in [
        (
            ShortcutCommand::NewProject,
            Icon::Add,
            "New project",
            Action::NewProject,
        ),
        (
            ShortcutCommand::OpenProject,
            Icon::Folder,
            "Open project",
            Action::OpenProject,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let area = Rect::from_min_size(
            pos2(origin.x + (width + 10.) * i as f32, top),
            vec2(width, height),
        );
        let response = ui
            .interact(area, ui.id().with(label), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, label));
        let hover = ui.ctx().animate_bool_with_time(
            response.id,
            response.hovered() || response.has_focus(),
            0.14,
        );
        let (fill, fg) = if i == 0 {
            (
                blend(accent, Color32::WHITE, 0.12 * hover),
                crate::theme::on_accent(accent),
            )
        } else {
            (blend(base, ink, 0.115 + 0.08 * hover), ink)
        };
        p.rect_filled(area, 8., fill);
        paint_icon(
            &p,
            Rect::from_center_size(area.left_center() + vec2(22., 0.), vec2(18., 18.)),
            icon,
            fg,
        );
        let label_rect = p.text(
            area.left_center() + vec2(39., 0.),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(15.),
            fg,
        );
        if let Some(chord) = app.settings.hotkeys.shortcuts(command).first() {
            let hint = p.layout_no_wrap(
                chord.display(),
                FontId::proportional(11.5),
                fg.gamma_multiply(0.75),
            );
            if hint.size().x + 24. < area.right() - label_rect.right() {
                p.galley(
                    area.right_center() - vec2(14. + hint.size().x, hint.size().y * 0.5),
                    hint,
                    fg,
                );
            }
        }
        if response.clicked() {
            app.queue(action);
        }
    }
}

fn heading(ui: &mut Ui, title: &str) {
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), 32.),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.label(RichText::new(title).size(20.).strong());
        },
    );
}

fn quick_start(app: &mut EditorApp, ui: &mut Ui, columns: usize) {
    heading(ui, "Quick start");
    let settings = NewProjectSpec::from_settings(&app.settings);
    let accent = accent(app);
    let (caption, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.), Sense::hover());
    let circle = caption.left_center() + vec2(7., 0.);
    let bg = settings.background;
    ui.painter().circle(
        circle,
        5.5,
        Color32::from_rgb(bg.r, bg.g, bg.b),
        Stroke::new(1.0_f32, dim(app)),
    );
    ui.painter().text(
        caption.left_center() + vec2(21., 0.),
        Align2::LEFT_CENTER,
        format!("{} fps   ·   {} frames", settings.fps, settings.frame_count),
        FontId::proportional(13.),
        dim(app),
    );
    let count = if ui.available_height() >= 460. {
        crate::new_project::SIZES.len()
    } else {
        6
    };
    let rows = count / columns;
    let row_height = ((ui.available_height() - 6.) / rows as f32).clamp(36., 88.);
    let width = (ui.available_width() - 8. * (columns - 1) as f32) / columns as f32;
    let (grid, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), row_height * rows as f32),
        Sense::hover(),
    );
    for (i, &(name, w, h)) in crate::new_project::SIZES[..count].iter().enumerate() {
        let r = Rect::from_min_size(
            grid.min
                + vec2(
                    (i % columns) as f32 * (width + 8.),
                    (i / columns) as f32 * row_height,
                ),
            vec2(width, row_height - 5.),
        );
        let response = ui
            .interact(r, ui.id().with(name), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(format!("Create a {w} × {h} project now"));
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, name));
        let hover = ui.ctx().animate_bool_with_time(
            response.id,
            response.hovered() || response.has_focus(),
            0.12,
        );
        let p = ui.painter_at(r);
        let base = app.settings.theme.deep_bg.to_color32();
        let ink = ui.visuals().text_color();
        p.rect_filled(r, 7., blend(blend(base, ink, 0.061), accent, hover * 0.18));
        let compact = r.width() < 196.;
        let glyph = Rect::from_center_size(
            r.left_center() + vec2(25., 0.),
            vec2(w as f32, h as f32) * (24. / w.max(h) as f32),
        );
        let color = blend(accent, ink, 0.28);
        p.rect(
            glyph,
            2.,
            color.gamma_multiply(0.12 + hover * 0.2),
            Stroke::new(1.4_f32, color),
        );
        let label = r.left_center() + vec2(49., if compact { -8. } else { 0. });
        p.text(
            label,
            Align2::LEFT_CENTER,
            name,
            FontId::proportional(14.5),
            ink,
        );
        let (pos, align) = if compact {
            (label + vec2(0., 17.), Align2::LEFT_CENTER)
        } else {
            (r.right_center() - vec2(15., 0.), Align2::RIGHT_CENTER)
        };
        p.text(
            pos,
            align,
            format!("{w} × {h}"),
            FontId::proportional(12.),
            blend(dim(app), ink, hover),
        );
        if response.clicked() {
            app.queue(Action::CreateProject(NewProjectSpec {
                width: w,
                height: h,
                ..settings.clone()
            }));
        }
    }
}
/// When each recent file last changed: `None` while it is still being
/// looked up, `Some(None)` for a file that is gone, `Some(Some(time))` (or
/// `Some(Some(None))` with no time) otherwise. Looked up on a thread of its
/// own and again after a minute: a project on a slow or unplugged drive
/// stalled the whole page while it was asked.
fn modified(ctx: &egui::Context, path: &Path) -> Option<Option<Option<SystemTime>>> {
    type Found = Option<Option<SystemTime>>;
    static SEEN: std::sync::OnceLock<
        std::sync::Mutex<std::collections::HashMap<PathBuf, (Instant, Found)>>,
    > = std::sync::OnceLock::new();
    static ASKING: std::sync::OnceLock<std::sync::Mutex<std::collections::HashSet<PathBuf>>> =
        std::sync::OnceLock::new();
    let seen = SEEN.get_or_init(Default::default);
    let asking = ASKING.get_or_init(Default::default);
    let known = seen.lock().ok().and_then(|seen| seen.get(path).copied());
    let stale = known.is_none_or(|(at, _)| at.elapsed() > Duration::from_secs(60));
    if stale {
        let fresh = asking
            .lock()
            .map(|mut asking| asking.insert(path.to_path_buf()))
            .unwrap_or(false);
        if fresh {
            let path = path.to_path_buf();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let found = std::fs::metadata(&path)
                    .ok()
                    .map(|metadata| metadata.modified().ok());
                if let Ok(mut seen) = seen.lock() {
                    seen.insert(path.clone(), (Instant::now(), found));
                }
                if let Ok(mut asking) = asking.lock() {
                    asking.remove(&path);
                }
                ctx.request_repaint();
            });
        }
    }
    known.map(|(_, found)| found)
}

/// "just now", "5 min ago", "3 h ago", "yesterday", "12 days ago".
fn ago(when: SystemTime) -> String {
    let seconds = SystemTime::now()
        .duration_since(when)
        .map_or(0, |since| since.as_secs());
    match seconds {
        0..=59 => "just now".to_string(),
        60..=3599 => format!("{} min ago", seconds / 60),
        3600..=86_399 => format!("{} h ago", seconds / 3600),
        86_400..=172_799 => "yesterday".to_string(),
        _ => format!("{} days ago", seconds / 86_400),
    }
}

fn flipbook(app: &mut EditorApp, ui: &mut Ui) {
    let shortcuts = app.flipbook_shortcuts_enabled();
    if let Some(project) = app.flipbook.show(ui, shortcuts) {
        app.open_unsaved_project(project);
    }
}

fn workspace(app: &mut EditorApp, ui: &mut Ui, tabs: usize) {
    let id = ui.id().with("home_tab");
    let mut tab = ui
        .data(|d| d.get_temp::<usize>(id))
        .unwrap_or(usize::from(app.settings.recent_projects.is_empty()));
    if tab >= tabs {
        tab = 0;
    }
    let compact = tabs > 1 && ui.available_width() < 462.;
    let mut search: String = ui
        .data(|d| d.get_temp(id.with("search")))
        .unwrap_or_default();
    let search_open = id.with("search_open");
    let mut show = ui
        .data(|d| d.get_temp::<bool>(search_open))
        .unwrap_or(false);
    let mut focus = false;
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), 32.),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = if compact { 12. } else { 22. };
            let names = [
                if compact { "Recent" } else { "Recent projects" },
                "Flipbook",
                "What’s new",
            ];
            for (i, title) in names.iter().enumerate().take(tabs) {
                if tabs == 1 {
                    ui.label(RichText::new(*title).size(20.).strong());
                    break;
                }
                let active = i == tab;
                let response = ui
                    .add(
                        egui::Label::new(
                            RichText::new(*title)
                                .size(if compact { 16. } else { 20. })
                                .color(if active {
                                    ui.visuals().strong_text_color()
                                } else {
                                    dim(app)
                                }),
                        )
                        .sense(Sense::click()),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                if active || response.hovered() {
                    let rect = response.rect;
                    ui.painter().rect_filled(
                        Rect::from_min_size(
                            rect.left_bottom() + vec2(0., 2.),
                            vec2(rect.width(), 2.),
                        ),
                        1.,
                        if active { accent(app) } else { dim(app) },
                    );
                }
                if response.clicked() {
                    tab = i;
                    ui.data_mut(|d| d.insert_temp(id, tab));
                }
            }
            if tab == 0 && !app.settings.recent_projects.is_empty() {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if crate::ui::icon_toggle(ui, Icon::Search, "Search recent projects", show)
                        .clicked()
                    {
                        show = !show;
                        focus = show;
                        if !show {
                            search.clear();
                        }
                        ui.data_mut(|d| d.insert_temp(search_open, show));
                    }
                });
            }
        },
    );
    ui.add_space(8.);
    match tab {
        1 => flipbook(app, ui),
        2 => release_feed(app, ui),
        _ => {
            if show {
                let response = crate::ui::search_field(ui, &mut search, "File or folder");
                if focus {
                    response.request_focus();
                }
                if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    ui.data_mut(|d| d.insert_temp(search_open, false));
                }
            }
            ui.data_mut(|d| d.insert_temp(id.with("search"), search.clone()));
            recent_projects(app, ui, search.trim());
        }
    }
}

fn recent_projects(app: &mut EditorApp, ui: &mut Ui, search: &str) {
    if app.settings.recent_projects.is_empty() {
        let (r, response) = ui.allocate_exact_size(
            vec2(ui.available_width(), ui.available_height()),
            Sense::click(),
        );
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        let p = ui.painter();
        p.rect_filled(
            r,
            10.,
            ui.visuals()
                .text_color()
                .gamma_multiply(if response.hovered() { 0.09 } else { 0.035 }),
        );
        paint_icon(
            p,
            Rect::from_center_size(r.center() - vec2(0., 30.), vec2(42., 42.)),
            Icon::Folder,
            accent(app),
        );
        p.text(
            r.center() + vec2(0., 14.),
            Align2::CENTER_CENTER,
            "No recent projects",
            FontId::proportional(18.),
            ui.visuals().strong_text_color(),
        );
        p.text(
            r.center() + vec2(0., 40.),
            Align2::CENTER_CENTER,
            "Drop a project here or click to browse",
            FontId::proportional(13.),
            dim(app),
        );
        if response.clicked() {
            app.queue(Action::OpenProject);
        }
        return;
    }
    let needle = search.to_lowercase();
    let mut open = None;
    let mut forget = None;
    let height = (ui.available_height() / 6. - 5.).clamp(56., 76.);
    ScrollArea::vertical()
        .id_source("home_recent_projects")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let mut found = false;
            for path in &app.settings.recent_projects {
                if !needle.is_empty() && !path.to_string_lossy().to_lowercase().contains(&needle) {
                    continue;
                }
                found = true;
                let state = modified(ui.ctx(), path);
                let missing = matches!(state, Some(None));
                let (r, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
                if !ui.is_rect_visible(r) {
                    continue;
                }
                let id = ui.id().with(path);
                let cross =
                    Rect::from_center_size(r.right_center() - vec2(17., 0.), vec2(26., 26.));
                let remove = ui
                    .interact(cross, id.with("remove"), Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text("Remove from recents. The file stays on disk.");
                let response = ui
                    .interact(
                        Rect::from_min_max(r.min, r.max - vec2(30., 0.)),
                        id,
                        Sense::click(),
                    )
                    .on_hover_text(path.display().to_string())
                    .on_hover_cursor(if missing {
                        egui::CursorIcon::Default
                    } else {
                        egui::CursorIcon::PointingHand
                    });
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Button, path.display().to_string())
                });
                let p = ui.painter_at(r);
                let hover = response.hovered() || response.has_focus() || remove.hovered();
                let fg = ui.visuals().strong_text_color();
                if hover {
                    p.rect_filled(r, 7., fg.gamma_multiply(0.055));
                }
                let c = r.left_center() + vec2(24., 0.);
                let glyph = Rect::from_center_size(c, vec2(37., 37.));
                let accent = blend(accent(app), fg, 0.25);
                let color = if missing { dim(app) } else { accent };
                p.rect_filled(glyph, 8., color.gamma_multiply(0.12));
                paint_icon(&p, glyph.shrink(8.), Icon::Graphics, color);
                let time = match state {
                    Some(Some(Some(time))) => ago(time),
                    Some(None) => "Missing".to_string(),
                    _ => String::new(),
                };
                let right = if r.width() >= 365. || missing {
                    p.text(
                        r.right_center() - vec2(36., 0.),
                        Align2::RIGHT_CENTER,
                        time,
                        FontId::proportional(12.),
                        if missing {
                            ui.visuals().error_fg_color
                        } else {
                            dim(app)
                        },
                    )
                    .left()
                        - 10.
                } else {
                    r.right() - 34.
                };
                let label = |text: &str, y: f32, size, color| {
                    let left = r.left_center() + vec2(56., y);
                    crate::ui::clipped_label(
                        &p,
                        Rect::from_min_size(left - vec2(0., 11.), vec2(right - left.x, 22.)),
                        text,
                        FontId::proportional(size),
                        color,
                    );
                };
                label(
                    &path.file_name().unwrap_or_default().to_string_lossy(),
                    -10.,
                    15.5,
                    if missing { dim(app) } else { fg },
                );
                label(
                    &path.parent().unwrap_or(Path::new("")).to_string_lossy(),
                    11.,
                    12.,
                    dim(app),
                );
                if hover || missing || remove.has_focus() {
                    paint_icon(
                        &p,
                        cross.shrink(6.),
                        Icon::Close,
                        if remove.hovered() { fg } else { dim(app) },
                    );
                }
                if remove.clicked() {
                    forget = Some(path.clone());
                }
                if response.clicked() && !missing {
                    open = Some(path.clone());
                }
            }
            if !found {
                ui.label(RichText::new("No matching projects").color(dim(app)));
            }
        });
    if let Some(path) = open {
        app.queue(Action::OpenProjectFromPath(path));
    }
    if let Some(path) = forget {
        app.settings.recent_projects.retain(|item| *item != path);
        app.settings.save();
    }
}

fn release_feed(app: &mut EditorApp, ui: &mut Ui) {
    let ink = ui.visuals().text_color();
    let base = app.settings.theme.deep_bg.to_color32();
    let bounds = ui.available_rect_before_wrap();
    ui.painter()
        .rect_filled(bounds, 10., blend(base, ink, 0.055));
    let mut content = ui.child_ui(bounds.shrink(18.), *ui.layout());
    let ui = &mut content;
    match app.release_feed.status() {
        ReleaseFeedStatus::Idle | ReleaseFeedStatus::Loading => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Checking GitHub for releases…");
            });
        }
        ReleaseFeedStatus::Error(error) => {
            ui.label(RichText::new("Couldn’t load releases").strong())
                .on_hover_text(error);
            if ui.button("Try again").clicked() {
                app.release_feed.retry(ui.ctx());
            }
        }
        ReleaseFeedStatus::Ready(notes) if notes.is_empty() => {
            ui.label("No releases yet.");
        }
        ReleaseFeedStatus::Ready(notes) => {
            let id = ui.id().with("release");
            let mut index = ui
                .data(|d| d.get_temp::<usize>(id))
                .unwrap_or_default()
                .min(notes.len() - 1);
            ui.horizontal(|ui| {
                let note = &notes[index];
                let accent = blend(accent(app), ink, 0.3);
                ui.label(RichText::new(&note.tag).color(accent).strong());
                if notes.len() > 1 {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if crate::ui::icon_button_enabled(
                            ui,
                            index + 1 < notes.len(),
                            Icon::Next,
                            "Older release",
                        )
                        .clicked()
                        {
                            index += 1;
                        }
                        if crate::ui::icon_button_enabled(
                            ui,
                            index > 0,
                            Icon::Previous,
                            "Newer release",
                        )
                        .clicked()
                        {
                            index -= 1;
                        }
                    });
                }
            });
            ui.data_mut(|d| d.insert_temp(id, index));
            let release = &notes[index];
            ScrollArea::vertical()
                .id_source(id.with(index))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    release_card(app, ui, release);
                });
        }
    }
}

fn release_card(app: &EditorApp, ui: &mut Ui, release: &ReleaseNote) {
    if release.title != release.tag {
        ui.label(RichText::new(&release.title).size(17.).strong());
    }
    ui.horizontal_wrapped(|ui| {
        if let Some(date) = short_date(release.published_at.as_deref()) {
            ui.label(RichText::new(date).color(dim(app)).small());
        }
        if release.prerelease {
            ui.label(RichText::new("Pre-release").small().color(dim(app)));
        }
    });
    ui.add_space(4.);
    render_release_markdown(app, ui, &release.body);
    ui.add_space(6.);
    ui.hyperlink_to("View on GitHub", &release.url);
}

fn footer(app: &EditorApp, ui: &mut Ui) {
    const TIPS: [&str; 8] = [
        "Hold Alt to draw a rectangle or ellipse from its center.",
        "F6 inserts a keyframe. F7 inserts a blank one.",
        "Hold Shift to snap a line to an angle.",
        "Use Edit frames to move several frames together.",
        "Drag a layer’s square onto another layer to set its parent.",
        "Right-click a frame span to add a motion or shape tween.",
        "Choose Straighten in the Pencil tool to smooth out shaky lines.",
        "Hold Ctrl and scroll over the timeline to zoom in or out.",
    ];
    let day = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |s| s.as_secs() / 86400) as usize;
    let id = ui.id().with("home_tip");
    let index = ui
        .data(|d| d.get_temp::<usize>(id))
        .unwrap_or(day % TIPS.len());
    ui.horizontal_wrapped(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(17., 17.), Sense::hover());
        paint_icon(
            ui.painter(),
            r,
            Icon::Light,
            blend(accent(app), ui.visuals().text_color(), 0.32),
        );
        ui.label(RichText::new(TIPS[index]).size(13.).color(dim(app)));
        if crate::ui::icon_button(ui, Icon::Next, "Next tip").clicked() {
            ui.data_mut(|d| d.insert_temp(id, (index + 1) % TIPS.len()));
        }
    });
}

/// Snapshots left behind by a session that did not exit cleanly.
fn recovered_work(app: &mut EditorApp, ui: &mut Ui) {
    use crate::autosave::DiscardTarget;

    let dim = app.settings.theme.text_dim.to_color32();
    let accent = app.settings.theme.accent.to_color32();
    let rows = app
        .autosave
        .recovered()
        .iter()
        .map(|entry| {
            (
                entry.title().to_string(),
                entry.detail(),
                entry.original_path(),
                entry.key().to_path_buf(),
            )
        })
        .collect::<Vec<_>>();
    let armed = app.autosave.discard_armed.clone();
    let mut open = None;
    let mut discard = None;
    let mut discard_all = false;
    let mut arm = None;
    crate::theme::surface(ui)
        .fill(app.settings.theme.panel.to_color32())
        .stroke(egui::Stroke::new(1.0_f32, accent))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Recovered work").size(19.0).strong());
            ui.label(
                RichText::new(
                    "These projects have unsaved changes. \
                     Open a copy to review it before saving.",
                )
                .color(dim),
            );
            ui.add_space(12.0);
            for (index, (title, detail, path, key)) in rows.iter().enumerate() {
                ui.horizontal_wrapped(|ui| {
                    if crate::theme::primary_button(ui, "Open", accent).clicked() {
                        open = Some(index);
                    }
                    let this = DiscardTarget::One(key.clone());
                    if armed.as_ref() == Some(&this) {
                        if ui.button("Delete for good").clicked() {
                            discard = Some(index);
                        }
                    } else if ui.button("Discard").clicked() {
                        arm = Some(this);
                    }
                    ui.label(RichText::new(title).strong());
                    ui.label(RichText::new(detail).small().color(dim));
                    let origin = match path {
                        Some(path) => path.display().to_string(),
                        None => "never saved".to_string(),
                    };
                    ui.label(RichText::new(origin).small().color(dim));
                });
                ui.add_space(4.0);
            }
            if rows.len() > 1 {
                ui.add_space(4.0);
                if armed == Some(DiscardTarget::All) {
                    if ui.button("Delete all for good").clicked() {
                        discard_all = true;
                    }
                } else if ui.button("Discard all").clicked() {
                    arm = Some(DiscardTarget::All);
                }
            }
        });
    if let Some(target) = arm {
        app.autosave.discard_armed = Some(target);
    }
    if let Some(index) = open {
        app.open_recovered_document(index);
    } else if let Some(index) = discard {
        app.autosave.discard_recovered(index);
    } else if discard_all {
        app.autosave.discard_all_recovered();
    }
}

fn render_release_markdown(app: &EditorApp, ui: &mut Ui, body: &str) {
    for block in parse_release_markdown(body) {
        match block {
            MarkdownBlock::Heading { level, spans } => {
                if level <= 2 {
                    ui.add_space(5.0);
                }
                let size = match level {
                    1 => 16.0,
                    2 => 14.5,
                    _ => 13.5,
                };
                render_markdown_spans(app, ui, &spans, size, true, false);
                ui.add_space(2.0);
            }
            MarkdownBlock::Bullet(spans) => {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.label(RichText::new("• ").color(ui.visuals().hyperlink_color));
                    render_markdown_spans_inline(app, ui, &spans, 13.0, false, true);
                });
                ui.add_space(2.0);
            }
            MarkdownBlock::Paragraph(spans) => {
                render_markdown_spans(app, ui, &spans, 13.0, false, true);
                ui.add_space(2.0);
            }
            MarkdownBlock::Spacer => ui.add_space(5.0),
        }
    }
}

fn render_markdown_spans(
    app: &EditorApp,
    ui: &mut Ui,
    spans: &[MarkdownSpan],
    size: f32,
    strong_all: bool,
    dim_plain: bool,
) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        render_markdown_spans_inline(app, ui, spans, size, strong_all, dim_plain);
    });
}

fn render_markdown_spans_inline(
    app: &EditorApp,
    ui: &mut Ui,
    spans: &[MarkdownSpan],
    size: f32,
    strong_all: bool,
    dim_plain: bool,
) {
    let accent = ui.visuals().hyperlink_color;
    let normal = if dim_plain {
        app.settings.theme.text_dim.to_color32()
    } else {
        ui.visuals().text_color()
    };

    for span in spans {
        let mut text = RichText::new(&span.text).size(size).color(normal);
        if strong_all || matches!(span.kind, MarkdownSpanKind::Strong) {
            text = text.strong();
        }
        match &span.kind {
            MarkdownSpanKind::Code => {
                ui.label(text.monospace().color(accent));
            }
            MarkdownSpanKind::Emphasis => {
                ui.label(text.italics());
            }
            MarkdownSpanKind::Link(url) => {
                ui.hyperlink_to(text.color(accent).underline(), url);
            }
            MarkdownSpanKind::Plain | MarkdownSpanKind::Strong => {
                ui.label(text);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home() -> (egui::Context, EditorApp) {
        let mut app = EditorApp::default();
        app.settings = Default::default();
        app.settings.theme =
            crate::settings::Theme::from_builtin(&crate::settings::Theme::PRESETS[1]);
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        crate::q0lang::fonts::install(&ctx, "Consolas");
        app.settings.theme.apply(&ctx);
        (ctx, app)
    }

    fn draw(
        ctx: &egui::Context,
        app: &mut EditorApp,
        size: egui::Vec2,
        events: Vec<egui::Event>,
    ) -> egui::FullOutput {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::none())
                    .show(ctx, |ui| page(app, ui));
            },
        )
    }
    fn find(out: &egui::FullOutput, label: &str) -> egui::Pos2 {
        out.shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == label => {
                    assert!(
                        s.clip_rect.contains(t.visual_bounding_rect().center()),
                        "clipped {label}"
                    );
                    Some(t.visual_bounding_rect().center())
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing {label}"))
    }

    fn click(ctx: &egui::Context, app: &mut EditorApp, size: egui::Vec2, pos: egui::Pos2) {
        for pressed in [true, false] {
            draw(
                ctx,
                app,
                size,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        pressed,
                        button: egui::PointerButton::Primary,
                        modifiers: Default::default(),
                    },
                ],
            );
        }
    }

    #[test]
    fn quick_sizes_are_visible_and_use_the_same_defaults_as_create() {
        for size in [vec2(900., 450.), vec2(1366., 658.), vec2(2560., 1330.)] {
            let (ctx, mut app) = home();
            app.settings.new_project_background = [14, 33, 78];
            app.settings.new_project_fps = 30;
            app.settings.new_project_frame_count = 120;
            let out = draw(&ctx, &mut app, size, vec![]);
            find(&out, "New project");
            find(&out, "Open project");
            let pos = find(&out, "Square");
            assert!(pos.y < size.y);
            assert!(find(&out, "What’s new").x > size.x * 0.55);
            click(&ctx, &mut app, size, pos);
            app.flush_pending_actions();
            let project = &app.state.project;
            assert_eq!(
                (project.meta.stage_width, project.meta.stage_height),
                (1080, 1080)
            );
            assert_eq!(
                project.meta.background_color,
                NewProjectSpec::from_settings(&app.settings).background
            );
            assert_eq!(project.meta.background_color.g, 33);
            assert_eq!((project.meta.fps, project.q0rgs[0].frame_count), (30, 120));
        }
    }

    #[test]
    fn flipbook_opens_editable_strokes_and_preserves_an_empty_middle_frame() {
        let (ctx, mut app) = home();
        let size = vec2(1366., 658.);
        let out = draw(&ctx, &mut app, size, vec![]);
        let paper = find(&out, "Draw here");
        click(&ctx, &mut app, size, paper);
        click(&ctx, &mut app, size, find(&out, "3"));
        click(&ctx, &mut app, size, paper + vec2(12., 22.));
        click(&ctx, &mut app, size, find(&out, "Open in editor"));
        assert!(app.has_active_project());
        assert!(app.state.dirty);
        let project = &app.state.project;
        assert_eq!(project.meta.fps, 8);
        let bytes = q0s_format::v2::write_packed(project).unwrap();
        let back = q0s_format::v2::parse(&bytes).unwrap();
        assert_eq!(back.assets.len(), 2);
        let scene = &back.q0rgs[0];
        assert_eq!(scene.frame_count, 3);
        assert!(scene.layers[0].is_blank_keyframe(1));
        assert_eq!(scene.layers[0].placements[1].frame, 2);
    }

    #[test]
    fn flipbook_drag_survives_resizing_to_a_dedicated_column() {
        let (ctx, mut app) = home();
        let small = vec2(900., 450.);
        let out = draw(&ctx, &mut app, small, vec![]);
        let start = find(&out, "Draw here") - vec2(44., 0.);
        let mouse = |pos, pressed| egui::Event::PointerButton {
            pos,
            pressed,
            button: egui::PointerButton::Primary,
            modifiers: Default::default(),
        };
        draw(
            &ctx,
            &mut app,
            small,
            vec![egui::Event::PointerMoved(start), mouse(start, true)],
        );
        for i in 1..=9 {
            draw(
                &ctx,
                &mut app,
                small,
                vec![egui::Event::PointerMoved(start + vec2(8. * i as f32, 0.))],
            );
        }
        draw(
            &ctx,
            &mut app,
            small,
            vec![mouse(start + vec2(80., 0.), false)],
        );
        let wide = vec2(2560., 1330.);
        let out = draw(&ctx, &mut app, wide, vec![]);
        assert!(find(&out, "Flipbook").x > find(&out, "Recent projects").x);
        click(&ctx, &mut app, wide, find(&out, "Open in editor"));
        let project = &app.state.project;
        assert_eq!(project.assets.len(), 1);
        let q0s_format::v2::Asset::Vector(stroke) = &project.assets[0] else {
            panic!("expected a vector")
        };
        assert!(stroke.paths[0].anchors.len() >= 9);
        assert!(stroke.stroke.is_some());
    }

    #[test]
    fn demo_and_expanded_view_keep_the_same_book_and_return_to_home() {
        let (ctx, mut app) = home();
        let size = vec2(1366., 658.);
        use egui::{Event, Key, Modifiers};
        let page = draw(&ctx, &mut app, size, vec![]);
        let demo = find(&page, "Try a loop");
        click(&ctx, &mut app, size, demo);

        let page = draw(&ctx, &mut app, size, vec![]);
        let expand = find(&page, "Open in editor") + vec2(69., 0.);
        click(&ctx, &mut app, size, expand);
        assert!(app.flipbook.expanded);
        let page = draw(&ctx, &mut app, size, vec![]);
        find(&page, "Save GIF");
        find(&page, "Open in editor");
        draw(
            &ctx,
            &mut app,
            size,
            vec![Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
        );
        assert!(!app.flipbook.expanded);
        let page = draw(&ctx, &mut app, size, vec![]);
        click(&ctx, &mut app, size, find(&page, "Open in editor"));
        assert_eq!(app.state.project.q0rgs[0].frame_count, 20);
    }
    #[test]
    fn recovered_work_lists_every_snapshot_of_a_crashed_session() {
        let root = crate::autosave::test_support::TestDir::new("home");
        let ctx = egui::Context::default();
        crate::autosave::test_support::leave_crashed_script(&root, "go 4");

        let mut app = EditorApp::default();
        crate::autosave::test_support::enable(&mut app, &root);
        crate::autosave::tick(&mut app, &ctx);
        let output = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| recovered_work(&mut app, ui));
        });
        assert!(!output.shapes.is_empty());
        assert_eq!(
            app.autosave.recovered().len(),
            1,
            "drawing discards nothing"
        );
        assert_eq!(root.files().len(), 2);
    }
}
