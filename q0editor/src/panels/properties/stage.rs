use egui::{ScrollArea, Ui};

use crate::app::{Action, EditorApp};

pub(super) fn render(app: &mut EditorApp, ui: &mut Ui) {
    use super::controls::{self as c, Mark, Strip};
    use egui::DragValue;

    let meta = &mut app.state.project.meta;
    let meta_before = meta.clone();
    c::bar(ui, Mark::Canvas, "Canvas", |ui| {
        let ratio = aspect_ratio(meta.stage_width, meta.stage_height);
        if c::action(ui, Mark::Swap, &ratio)
            .on_hover_text("Swap stage width and height")
            .clicked()
        {
            std::mem::swap(&mut meta.stage_width, &mut meta.stage_height);
        }
    });
    ui.add_space(2.);
    let name = c::row(ui, "Name", |ui| {
        crate::ui::name_edit::field(
            ui,
            egui::TextEdit::singleline(&mut meta.name).desired_width(ui.available_width()),
        )
    });
    let name_snapshot = c::first_text_edit(ui, &name);
    let h = c::height(ui);
    let gap = ui.spacing().item_spacing.y;
    let preview_w = (ui.available_width() * 0.32).clamp(54., 160.);
    ui.horizontal(|ui| {
        let (r, _) =
            ui.allocate_exact_size(egui::vec2(preview_w, 2. * h + gap), egui::Sense::hover());
        ui.vertical(|ui| {
            for (axis, dimension) in [
                ("Width", &mut meta.stage_width),
                ("Height", &mut meta.stage_height),
            ] {
                c::row(ui, axis, |ui| {
                    c::number(
                        ui,
                        DragValue::new(dimension)
                            .clamp_range(1..=8192)
                            .suffix(" px"),
                    );
                });
            }
        });
        canvas_preview(
            ui,
            r,
            meta.stage_width,
            meta.stage_height,
            meta.background_color,
        );
    });
    let bg = meta.background_color;
    let mut rgb = [bg.r, bg.g, bg.b];
    if super::paint::swatch(ui, "Background", bg, |ui| {
        crate::color_picker::color_edit_button_srgb(ui, &mut rgb)
    })
    .changed()
    {
        let [r, g, b] = rgb;
        meta.background_color = q0s_format::v2::Rgba { r, g, b, a: 255 };
    }
    ui.horizontal(|ui| {
        ui.label("FPS");
        let w = (ui.available_width() - ui.spacing().item_spacing.x - 48.).max(80.);
        ui.allocate_ui(egui::vec2(w, h), |ui| {
            c::choices(
                ui,
                &mut meta.fps,
                &[
                    (12, "12", None),
                    (24, "24", None),
                    (30, "30", None),
                    (60, "60", None),
                ],
                Strip::Options,
            );
        });
        c::number(ui, DragValue::new(&mut meta.fps).clamp_range(1..=240));
    });
    let dirty = *meta != meta_before;
    if dirty && (name_snapshot || (!name.changed() && c::first_change(ui))) {
        let mut snapshot_before = app.state.project.clone();
        snapshot_before.meta = meta_before;
        app.history
            .snapshot_with_session(&snapshot_before, &app.session);
    }
    if dirty {
        app.state.mark_dirty();
    }
    ui.add_space(4.);
    scene_properties(app, ui);
}

pub(super) fn aspect_ratio(w: u16, h: u16) -> String {
    let (mut a, mut b) = (w, h);
    while b != 0 {
        (a, b) = (b, a % b);
    }
    let divisor = a.max(1);
    format!("{}:{}", w / divisor, h / divisor)
}

/// A small pasteboard reflects the actual frame, including portrait and
/// ultrawide stages. Never render the project's contents just for a thumbnail.
fn canvas_preview(ui: &Ui, rect: egui::Rect, w: u16, h: u16, color: q0s_format::v2::Rgba) {
    use super::controls as c;
    use egui::{vec2, Color32, Rect, Stroke};
    if !ui.is_rect_visible(rect) {
        return;
    }
    let p = ui.painter();
    p.rect_filled(rect, c::radius(ui), c::surface(ui, 0.045));
    let center = rect.center();
    let dots = c::surface(ui, 0.21);
    let bounds = rect.shrink(4.);
    let columns = (bounds.width() / 12.) as i32;
    let rows = (bounds.height() / 12.) as i32;
    for y in -rows..=rows {
        for x in -columns..=columns {
            p.circle_filled(center + vec2(x as f32, y as f32) * 6., 0.65, dots);
        }
    }
    let raw = vec2(f32::from(w.max(1)), f32::from(h.max(1)));
    let fit = (rect.shrink(9.).size() / raw).min_elem();
    let stage = Rect::from_center_size(center, (raw * fit).max(vec2(1., 1.)));
    p.rect_filled(stage, 0., Color32::from_rgb(color.r, color.g, color.b));
    let stroke = Stroke::new(1.2_f32, c::accent(ui));
    for (corner, sx, sy) in [
        (stage.left_top(), 1., 1.),
        (stage.right_top(), -1., 1.),
        (stage.left_bottom(), 1., -1.),
        (stage.right_bottom(), -1., -1.),
    ] {
        let at = corner - vec2(sx, sy) * 2.5;
        p.line_segment([at, at + vec2(sx * 5., 0.)], stroke);
        p.line_segment([at, at + vec2(0., sy * 5.)], stroke);
    }
}

fn scene_properties(app: &mut EditorApp, ui: &mut Ui) {
    use crate::ui::name_edit::{self, Finish, NameCell};
    use crate::ui::{icon_button, icon_button_enabled, Icon};
    let scenes = app.state.project.scenes();
    let tab = app.active_project_tab_id();
    app.session.scene_rename = app
        .session
        .scene_rename
        .take()
        .filter(|edit| scenes.iter().any(|scene| scene.scene_id == edit.scene_id));
    let active_scene_q0rg = app
        .session
        .breadcrumb
        .first()
        .copied()
        .unwrap_or(app.session.current_q0rg_id);
    use super::controls::{self as c, Mark};
    c::bar(ui, Mark::Icon(Icon::Frame), "Scenes", |ui| {
        if c::action(ui, Mark::Icon(Icon::Add), "Add")
            .on_hover_text("Add scene")
            .clicked()
        {
            app.queue(Action::AddScene);
        }
    });
    egui::Frame::none()
        .fill(c::surface(ui, 0.035))
        .rounding(c::radius(ui))
        .inner_margin(egui::Margin::same(4.0))
        .show(ui, |ui| {
            ScrollArea::vertical()
                .id_source("project_scenes")
                .max_height(104.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    // Each row is laid out from the right: the buttons first,
                    // then the name takes what is left. Sizing the name by a
                    // guess at the buttons' width overflowed, and every row
                    // that overflowed widened the list for the rows below.
                    let row_width = ui.available_width();
                    for scene in &scenes {
                        let row = egui::Layout::right_to_left(egui::Align::Center);
                        ui.allocate_ui_with_layout(
                            egui::vec2(row_width, crate::ui::ICON_CONTROL_SIZE),
                            row,
                            |ui| {
                                let id = egui::Id::new(("scene_name", tab, scene.scene_id));
                                if let Some(edit) = app
                                    .session
                                    .scene_rename
                                    .as_mut()
                                    .filter(|edit| edit.scene_id == scene.scene_id)
                                {
                                    let cancel =
                                        icon_button(ui, Icon::Close, "Cancel scene rename");
                                    let save = icon_button_enabled(
                                        ui,
                                        !edit.draft.trim().is_empty(),
                                        Icon::Check,
                                        "Save scene name",
                                    );
                                    let (rect, _) = ui.allocate_exact_size(
                                        egui::vec2(
                                            ui.available_width().max(1.0),
                                            crate::ui::ICON_CONTROL_SIZE,
                                        ),
                                        egui::Sense::hover(),
                                    );
                                    if std::mem::take(&mut edit.focus_requested) {
                                        name_edit::start(ui.ctx(), id, &edit.draft);
                                        ui.scroll_to_rect(rect, None);
                                    }
                                    let field = NameCell {
                                        id,
                                        rect,
                                        font: egui::TextStyle::Button.resolve(ui.style()),
                                        ink: ui.visuals().text_color(),
                                        accent: c::accent(ui),
                                        progress: name_edit::opening(ui.ctx(), id),
                                    };
                                    let finish = field.show(ui, Some(&mut edit.draft));
                                    // Wait for a press on a button to turn into a click.
                                    if cancel.is_pointer_button_down_on()
                                        || save.is_pointer_button_down_on()
                                    {
                                        return;
                                    }
                                    if finish.is_some() || cancel.clicked() || save.clicked() {
                                        if !cancel.clicked()
                                            && (save.clicked() || finish == Some(Finish::Save))
                                        {
                                            let draft = std::mem::take(&mut edit.draft);
                                            app.queue(Action::RenameScene(scene.scene_id, draft));
                                        }
                                        app.session.scene_rename = None;
                                        ui.ctx().request_repaint();
                                    }
                                    return;
                                }
                                if icon_button_enabled(
                                    ui,
                                    scenes.len() > 1,
                                    Icon::Delete,
                                    if scenes.len() > 1 {
                                        "Delete scene"
                                    } else {
                                        "The project needs at least one scene"
                                    },
                                )
                                .clicked()
                                {
                                    app.queue(Action::DeleteScene(scene.scene_id));
                                }
                                let rename =
                                    icon_button(ui, Icon::Rename, "Rename scene").clicked();
                                let active = scene.q0rg_id == active_scene_q0rg;
                                let name = crate::ui::name_button(
                                    ui,
                                    &scene.name,
                                    active,
                                    ui.available_width().max(0.0),
                                )
                                .on_hover_text("Switch to this scene. Double-click to rename");
                                if rename || name.double_clicked() {
                                    name_edit::start(ui.ctx(), id, &scene.name);
                                    app.session.scene_rename = Some(crate::state::SceneRename {
                                        scene_id: scene.scene_id,
                                        draft: scene.name.clone(),
                                        focus_requested: false,
                                    });
                                } else if name.clicked() {
                                    app.queue(Action::SwitchScene(scene.scene_id));
                                }
                            },
                        );
                    }
                });
        });
}
