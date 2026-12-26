use egui::Ui;

use crate::app::EditorApp;

pub(super) fn render(app: &mut EditorApp, ui: &mut Ui) {
    let frame = app.session.current_frame;
    // The fields edit a copy of the camera, so the project is still as it
    // was when an edit lands and is snapshotted then. Copying the whole
    // project here "just in case" cost a big project its frame rate for as
    // long as the camera stayed selected.
    let mut state = app
        .state
        .project
        .camera_state_in(app.session.current_q0rg_id, frame);
    let has_exact_key = app.camera().has_keyframe(frame);
    let mut changed = false;
    let mut wants_snapshot = false;

    crate::ui::section_header(ui, "Camera");
    ui.label(
        egui::RichText::new(if has_exact_key {
            format!("keyframe {}", frame + 1)
        } else {
            format!("held/interpolated state at frame {}", frame + 1)
        })
        .small()
        .color(app.settings.theme.text_dim.to_color32()),
    );
    ui.add_space(6.0);

    egui::Grid::new("camera_properties")
        .num_columns(2)
        .show(ui, |ui| {
            ui.label("X");
            let response = ui.add(egui::DragValue::new(&mut state.center_x).speed(1.0));
            wants_snapshot |= response.drag_started() || response.gained_focus();
            changed |= response.changed();
            ui.end_row();

            ui.label("Y");
            let response = ui.add(egui::DragValue::new(&mut state.center_y).speed(1.0));
            wants_snapshot |= response.drag_started() || response.gained_focus();
            changed |= response.changed();
            ui.end_row();

            ui.label("Zoom");
            let mut zoom_percent = state.zoom * 100.0;
            let response = ui.add(
                egui::DragValue::new(&mut zoom_percent)
                    .speed(1.0)
                    .clamp_range(1.0..=6400.0)
                    .suffix("%"),
            );
            wants_snapshot |= response.drag_started() || response.gained_focus();
            if response.changed() {
                state.zoom = (zoom_percent / 100.0).clamp(0.01, 64.0);
                changed = true;
            }
            ui.end_row();

            ui.label("Rotation");
            let mut degrees = state.rotation.to_degrees();
            let response = ui.add(egui::DragValue::new(&mut degrees).speed(0.5).suffix(" deg"));
            wants_snapshot |= response.drag_started() || response.gained_focus();
            if response.changed() {
                state.rotation = degrees.to_radians();
                changed = true;
            }
            ui.end_row();
        });

    ui.add_space(6.0);
    if ui.button("Reset camera at this frame").clicked() {
        state = app.state.project.default_camera_state();
        changed = true;
        wants_snapshot = true;
    }
    ui.label(
        egui::RichText::new("F6 creates a camera key. Tween animates position, zoom and rotation.")
            .small()
            .color(app.settings.theme.text_dim.to_color32()),
    );

    if changed {
        if wants_snapshot {
            app.history
                .snapshot_with_session(&app.state.project, &app.session);
        }
        app.camera_mut().insert_key(frame, state);
        if let Some(key) = app
            .state
            .project
            .runtime
            .camera
            .keys
            .iter_mut()
            .find(|key| key.frame == frame)
        {
            key.state = state;
        }
        app.state.mark_dirty();
        app.session.status = format!("camera updated at frame {}", frame + 1);
    }
}
