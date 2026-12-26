use egui::{ScrollArea, Ui};

use crate::app::{Action, EditorApp};

use super::paint::{color32_to_rgba, rgba_to_color32};

pub(super) fn render(app: &mut EditorApp, ui: &mut Ui) {
    scene_properties(app, ui);
    crate::ui::section_header(ui, "Stage");
    let mut dirty = false;
    // Stage controls are drawn on every frame. Keep only the small metadata
    // value eagerly, then clone the full project if an edit actually starts.
    let meta_before = app.state.project.meta.clone();
    let mut wants_snapshot = false;
    egui::Grid::new("stage_props")
        .num_columns(2)
        .show(ui, |ui| {
            ui.label("Name");
            let r = ui.text_edit_singleline(&mut app.state.project.meta.name);
            if r.gained_focus() {
                wants_snapshot = true;
            }
            if r.changed() {
                dirty = true;
            }
            ui.end_row();

            ui.label("Width");
            let r = ui.add(
                egui::DragValue::new(&mut app.state.project.meta.stage_width).clamp_range(1..=8192),
            );
            if r.drag_started() || r.gained_focus() {
                wants_snapshot = true;
            }
            if r.changed() {
                dirty = true;
            }
            ui.end_row();

            ui.label("Height");
            let r = ui.add(
                egui::DragValue::new(&mut app.state.project.meta.stage_height)
                    .clamp_range(1..=8192),
            );
            if r.drag_started() || r.gained_focus() {
                wants_snapshot = true;
            }
            if r.changed() {
                dirty = true;
            }
            ui.end_row();

            ui.label("FPS");
            let r =
                ui.add(egui::DragValue::new(&mut app.state.project.meta.fps).clamp_range(1..=240));
            if r.drag_started() || r.gained_focus() {
                wants_snapshot = true;
            }
            if r.changed() {
                dirty = true;
            }
            ui.end_row();

            ui.label("Background");
            let mut background = rgba_to_color32(app.state.project.meta.background_color);
            let r = crate::color_picker::color_edit_button_srgba(ui, &mut background);
            if r.gained_focus() || r.clicked() {
                wants_snapshot = true;
            }
            if r.changed() {
                app.state.project.meta.background_color = color32_to_rgba(background);
                app.state.project.meta.background_color.a = 255;
                dirty = true;
            }
            ui.end_row();
        });
    if wants_snapshot {
        let mut snapshot_before = app.state.project.clone();
        snapshot_before.meta = meta_before;
        app.history
            .snapshot_with_session(&snapshot_before, &app.session);
    }
    if dirty {
        app.state.mark_dirty();
    }
}

fn scene_properties(app: &mut EditorApp, ui: &mut Ui) {
    use crate::ui::{icon_button, icon_button_enabled, Icon};
    let scenes = app.state.project.scenes();
    let active_scene_q0rg = app
        .session
        .breadcrumb
        .first()
        .copied()
        .unwrap_or(app.session.current_q0rg_id);
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        crate::ui::section_title(ui, "Scenes");
        if icon_button(ui, Icon::Add, "Add scene").clicked() {
            app.queue(Action::AddScene);
        }
    });
    egui::Frame::group(ui.style())
        .inner_margin(egui::Margin::same(4.0))
        .show(ui, |ui| {
            ScrollArea::vertical()
                .id_source("project_scenes")
                .max_height(104.0)
                .auto_shrink([false, false])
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
                                if icon_button(ui, Icon::Rename, "Rename scene").clicked() {
                                    app.session.scene_rename = Some(crate::state::SceneRename {
                                        scene_id: scene.scene_id,
                                        draft: scene.name.clone(),
                                        focus_requested: true,
                                    });
                                }
                                let active = scene.q0rg_id == active_scene_q0rg;
                                if crate::ui::name_button(
                                    ui,
                                    &scene.name,
                                    active,
                                    ui.available_width().max(0.0),
                                )
                                .on_hover_text("Switch to this scene")
                                .clicked()
                                {
                                    app.queue(Action::SwitchScene(scene.scene_id));
                                }
                            },
                        );
                    }
                });
        });

    let mut commit = None;
    let mut cancel = false;
    if let Some(rename) = app.session.scene_rename.as_mut() {
        if scenes.iter().any(|scene| scene.scene_id == rename.scene_id) {
            ui.horizontal_wrapped(|ui| {
                let response = ui.add(
                    egui::TextEdit::singleline(&mut rename.draft)
                        .desired_width((ui.available_width() - 65.0).max(50.0)),
                );
                if rename.focus_requested {
                    response.request_focus();
                    rename.focus_requested = false;
                }
                if response.has_focus() && ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                    cancel = true;
                }
                if !rename.draft.trim().is_empty()
                    && response.lost_focus()
                    && ui.input(|input| input.key_pressed(egui::Key::Enter))
                {
                    commit = Some((rename.scene_id, rename.draft.clone()));
                }
                if icon_button_enabled(
                    ui,
                    !rename.draft.trim().is_empty(),
                    Icon::Check,
                    "Save scene name",
                )
                .clicked()
                {
                    commit = Some((rename.scene_id, rename.draft.clone()));
                }
                if icon_button(ui, Icon::Close, "Cancel scene rename").clicked() {
                    cancel = true;
                }
            });
        } else {
            cancel = true;
        }
    }
    if cancel {
        app.session.scene_rename = None;
    }
    if let Some((scene_id, name)) = commit {
        app.queue(Action::RenameScene(scene_id, name));
    }
}
