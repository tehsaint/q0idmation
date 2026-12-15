//! A compact, draggable title strip in the editor's own theme.
mod actions;
mod sizing;
#[cfg(test)]
mod tests;
pub(crate) use sizing::install;

use crate::app::{Action, EditorApp};
use crate::settings::TitleAction;
use crate::ui::{self, blend, Chrome, Icon};
use egui::{
    pos2, vec2, Align2, Color32, Context, FontId, PointerButton, Rect, Sense, Stroke, Ui,
    ViewportCommand,
};

struct Layout {
    caption: Rect,
    actions: Vec<(TitleAction, Rect)>,
    customize: Rect,
    buttons: [Rect; 3],
}

impl Layout {
    fn new(bar: Rect, items: impl Iterator<Item = TitleAction>) -> Self {
        let w = (bar.width() / 5.).min(44.);
        let buttons = std::array::from_fn(|i| {
            Rect::from_min_size(
                pos2(bar.right() - (3 - i) as f32 * w, bar.top()),
                vec2(w, bar.height()),
            )
        });
        let size = (bar.height() - 6.).min(28.);
        let customize = Rect::from_center_size(
            pos2(buttons[0].left() - 8. - size / 2., bar.center().y),
            vec2(size, size),
        );
        // Keep the leftmost shortcuts first when horizontal space is tight.
        let mut left = customize.left() - 4.;
        let mut actions = Vec::new();
        for item in items {
            let width = if item == TitleAction::Playback {
                156.
            } else {
                size
            };
            if left - width < bar.left() + 260. {
                break;
            }
            actions.push((item, width));
            left -= width + 3.;
        }
        let caption = Rect::from_min_max(bar.min, pos2(left, bar.bottom()));
        let mut x = left + 3.;
        let actions = actions
            .into_iter()
            .map(|(item, width)| {
                let rect =
                    Rect::from_center_size(pos2(x + width / 2., bar.center().y), vec2(width, size));
                x += width + 3.;
                (item, rect)
            })
            .collect();
        Self {
            caption,
            actions,
            customize,
            buttons,
        }
    }
}

pub(crate) fn render(app: &mut EditorApp, ctx: &Context) {
    if ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)) {
        return;
    }
    let ch = ui::chrome(ctx);
    egui::TopBottomPanel::top("q0editor_title")
        .exact_height(ch.tab_height() + 7.)
        .resizable(false)
        .show_separator_line(false)
        .frame(egui::Frame::none())
        .show(ctx, |ui| {
            let bar = ui.max_rect();
            let p = ui.painter_at(bar);
            let focused = ctx.input(|i| i.focused);
            let ink = if focused {
                ch.text
            } else {
                blend(ch.text, ch.window_flat, 0.38)
            };
            let accent = if focused {
                ch.accent
            } else {
                blend(ch.accent, ch.window_flat, 0.5)
            };
            let project = app.has_active_project()
                && !app.home_visible()
                && !app.active_document_is_q0lang()
                && !app.active_document_is_plugin_studio()
                && app.model_studio.is_none();
            let layout = Layout::new(
                bar,
                app.settings
                    .title_actions
                    .iter()
                    .copied()
                    .filter(|&item| actions::available(app, item, project)),
            );
            let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
            let caption = ui.interact(
                layout.caption,
                ui.id().with("caption"),
                Sense::click_and_drag(),
            );
            if double_click(&caption) {
                ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
            } else if caption.drag_started_by(PointerButton::Primary)
                && ctx.input(|i| i.pointer.primary_down())
            {
                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
            }

            let (name, dirty, path) = if app.home_visible() {
                ("Home".to_owned(), false, None)
            } else if app.active_document_is_plugin_studio() {
                (
                    app.plugins.studio.tab_title(),
                    app.plugins.studio.dirty(),
                    None,
                )
            } else if let Some(doc) = app.active_q0lang_document() {
                (
                    doc.path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                    doc.dirty,
                    Some(doc.path.as_path()),
                )
            } else {
                let path = app.state.file_path.as_deref();
                (
                    crate::app::project_library_title(&app.state.project.meta.name, path),
                    app.state.dirty,
                    path,
                )
            };
            let y = bar.center().y;
            let mark = Rect::from_center_size(pos2(bar.left() + 21., y), vec2(22., 22.));
            let r = ui::resolved_control_rounding(ch, 6., mark);
            p.rect_filled(mark, r, accent);
            p.text(
                mark.center(),
                Align2::CENTER_CENTER,
                "q0",
                FontId::proportional(13.),
                crate::theme::on_accent(accent),
            );
            let brand = p.text(
                pos2(mark.right() + 6., y),
                Align2::LEFT_CENTER,
                "editor",
                FontId::proportional(14.),
                ink,
            );
            let left = brand.right() + 18.;
            let right = layout.caption.right() - 10.;
            if right > left + 28. {
                let mut job = egui::text::LayoutJob::simple_singleline(
                    name.clone(),
                    egui::TextStyle::Button.resolve(ui.style()),
                    ink,
                );
                job.wrap.max_width = right - left - 24.;
                job.wrap.max_rows = 1;
                job.wrap.break_anywhere = true;
                let title = p.layout_job(job);
                let width = title.size().x + if dirty { 16. } else { 0. };
                let x = (bar.center().x - width * 0.5).min(right - width).max(left);
                let text = Rect::from_center_size(pos2(x + title.size().x * 0.5, y), title.size());
                if x - left > 115. {
                    ch.trim(
                        &p,
                        Rect::from_min_max(pos2(left, bar.top()), pos2(x - 8., bar.bottom())),
                    );
                }
                p.galley(text.min, title, ink);
                if dirty {
                    let center = pos2(text.right() + 10., y);
                    p.add(egui::Shape::convex_polygon(
                        [vec2(0., -4.), vec2(4., 0.), vec2(0., 4.), vec2(-4., 0.)]
                            .map(|d| center + d)
                            .to_vec(),
                        blend(accent, ink, 0.28),
                        Stroke::NONE,
                    ));
                }
                if caption
                    .hover_pos()
                    .is_some_and(|pos| text.expand2(vec2(18., 6.)).contains(pos))
                {
                    let label = path.map_or_else(|| name.clone(), |p| p.display().to_string());
                    caption.clone().on_hover_text(if dirty {
                        format!("{label}\nUnsaved changes")
                    } else {
                        label
                    });
                }
            }
            let mut save = false;
            caption.context_menu(|ui| {
                if app.has_active_document() {
                    save = ui.button("Save").clicked();
                    if save {
                        ui.close_menu();
                    }
                    if let Some(path) = path {
                        if ui.button("Copy file path").clicked() {
                            ui.output_mut(|o| o.copied_text = path.display().to_string());
                            ui.close_menu();
                        }
                    }
                    ui.separator();
                }
                if ui
                    .button(if maximized { "Restore" } else { "Maximize" })
                    .clicked()
                {
                    ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
                    ui.close_menu();
                }
                if ui.button("Minimize").clicked() {
                    ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                    ui.close_menu();
                }
            });
            if save {
                app.queue(Action::SaveProject);
            }
            for &(item, r) in &layout.actions {
                actions::button(app, ui, item, r, ch);
            }
            actions::customize(app, ui, &layout, project, ch);
            window_buttons(app, ui, layout.buttons, maximized, ink);
        });
}

// egui 0.27 counts clicks globally, including clicks on other controls.
// Only a pair close together on the caption should change the window size.
fn double_click(caption: &egui::Response) -> bool {
    if !caption.clicked_by(PointerButton::Primary) {
        return false;
    }
    let Some(pos) = caption.interact_pointer_pos() else {
        return false;
    };
    let id = caption.id.with("last_click");
    let now = caption.ctx.input(|i| i.time);
    caption.ctx.data_mut(|data| {
        if let Some((time, previous)) = data.get_temp::<(f64, egui::Pos2)>(id) {
            if now - time < 0.35 && previous.distance(pos) <= 6.0 {
                data.remove::<(f64, egui::Pos2)>(id);
                return true;
            }
        }
        data.insert_temp(id, (now, pos));
        false
    })
}

// A small live transport remains reachable even when the timeline is hidden.
fn playback(app: &mut EditorApp, ui: &Ui, r: Rect, ch: Chrome) {
    let s = &app.session;
    let Some(q) = app
        .state
        .project
        .q0rgs
        .iter()
        .find(|q| q.q0rg_id == s.current_q0rg_id)
    else {
        return;
    };
    let count = q.frame_count.max(1);
    let frame = s.timeline_frame().min(count - 1);
    let playing = s.playing;
    let response = ui.interact(r, ui.id().with("playback"), Sense::click());
    ui::paint_control(ui, &response, r, 5., playing);
    let p = ui.painter_at(r);
    let y = r.center().y;
    let ink = if playing {
        ui.visuals().selection.stroke.color
    } else {
        ch.text
    };
    ui::paint_icon(
        &p,
        Rect::from_center_size(pos2(r.left() + 14., y), vec2(16., 16.)),
        if playing { Icon::Pause } else { Icon::Play },
        ink,
    );
    let label = p.text(
        pos2(r.right() - 8., y),
        Align2::RIGHT_CENTER,
        format!("{} / {}", frame + 1, count),
        FontId::monospace(11.),
        ink,
    );
    let x0 = r.left() + 29.;
    let x1 = label.left() - 12.;
    if x1 > x0 + 12. {
        let t = f32::from(frame) / f32::from((count - 1).max(1));
        let x = egui::lerp(x0..=x1, t);
        let highlight = if playing { ink } else { ch.accent };
        p.hline(x0..=x1, y, (2., ink.gamma_multiply(0.28)));
        p.hline(x0..=x, y, (2., highlight));
        p.circle_filled(pos2(x, y), 3.5, highlight);
    }
    let tip = format!(
        "{} · {} fps\n{}",
        q.name,
        app.state.project.meta.fps,
        if playing { "Pause" } else { "Play" }
    );
    if response
        .on_hover_text(tip)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
    {
        app.queue(Action::TogglePlay);
    }
}

fn window_buttons(
    app: &mut EditorApp,
    ui: &mut Ui,
    buttons: [Rect; 3],
    maximized: bool,
    ink: Color32,
) {
    let first = buttons[0];
    let y = first.center().y;
    ui.painter().vline(
        first.left(),
        y - 7.0..=y + 7.0,
        (1.0, ink.gamma_multiply(0.16)),
    );
    let labels = [
        "Minimize",
        if maximized { "Restore" } else { "Maximize" },
        "Close",
    ];
    for (i, r) in buttons.into_iter().enumerate() {
        let hit = ui.interact(r, ui.id().with(("window", i)), Sense::click());
        hit.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, labels[i]));
        let p = ui.painter_at(r);
        let color = if i == 2 {
            let strength = ui::hover_strength(ui, &hit);
            let danger = ui.visuals().error_fg_color;
            p.rect_filled(r, 0., danger.gamma_multiply(strength));
            blend(ink, crate::theme::on_accent(danger), strength)
        } else {
            ui::paint_control(ui, &hit, r.shrink2(vec2(2., 3.)), 4., false);
            ink
        };
        let c = r.center()
            + vec2(
                0.,
                if hit.is_pointer_button_down_on() {
                    1.
                } else {
                    0.
                },
            );
        let stroke = Stroke::new(1.35_f32, color);
        match i {
            0 => {
                p.hline(c.x - 5.5..=c.x + 5.5, c.y + 3., stroke);
            }
            1 if maximized => {
                let face = Rect::from_center_size(c + vec2(-1.5, 1.5), vec2(8., 8.));
                let back = face.translate(vec2(3., -3.));
                p.line_segment([face.left_top() + vec2(3., 0.), back.left_top()], stroke);
                p.line_segment([back.left_top(), back.right_top()], stroke);
                p.line_segment([back.right_top(), back.right_bottom()], stroke);
                p.line_segment(
                    [back.right_bottom(), back.right_bottom() - vec2(3., 0.)],
                    stroke,
                );
                p.rect_stroke(face, 1., stroke);
            }
            1 => {
                p.rect_stroke(Rect::from_center_size(c, vec2(10., 10.)), 1., stroke);
            }
            _ => {
                for dy in [-5., 5.] {
                    let d = vec2(5., dy);
                    p.line_segment([c - d, c + d], stroke);
                }
            }
        }
        if hit.on_hover_text(labels[i]).clicked() {
            match i {
                0 => ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true)),
                1 => ui
                    .ctx()
                    .send_viewport_cmd(ViewportCommand::Maximized(!maximized)),
                _ => app.queue(Action::Exit),
            }
        }
    }
}
