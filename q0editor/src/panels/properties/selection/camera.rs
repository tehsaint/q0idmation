use super::super::controls::{self as c, Mark, Rail, Track};
use crate::ui::Icon;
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

    c::header(ui, Mark::Icon(Icon::Camera), "Camera");
    ui.label(
        egui::RichText::new(if has_exact_key {
            format!("Keyframe {}", frame + 1)
        } else {
            format!("Held or interpolated at frame {}", frame + 1)
        })
        .small()
        .color(c::muted(ui)),
    );
    let position = c::row(ui, "Position", |ui| {
        c::pair(
            ui,
            ["X", "Y"],
            [
                egui::DragValue::new(&mut state.center_x).speed(1.),
                egui::DragValue::new(&mut state.center_y).speed(1.),
            ],
        )
    });
    let mut percent = state.zoom * 100.;
    let zoom = ui.add(
        Rail::new("Zoom", &mut percent, 1.0..=6400.0)
            .curved()
            .track(Track::Size)
            .speed(1.)
            .suffix("%"),
    );
    if zoom.changed() {
        state.zoom = (percent / 100.).clamp(0.01, 64.);
    }
    let mut degrees = state.rotation.to_degrees();
    let rotation = c::angle(ui, "Rotation", &mut degrees, false);
    if rotation.changed() {
        state.rotation = degrees.to_radians();
    }
    for r in position.iter().chain([&zoom, &rotation]) {
        changed |= r.changed();
    }
    ui.add_space(4.);
    if c::action(ui, Mark::Icon(Icon::Undo), "Reset camera at this frame").clicked() {
        state = app.state.project.default_camera_state();
        changed = true;
    }
    c::note(
        ui,
        "F6 creates a camera key. Tween animates position, zoom and rotation.",
    );
    if changed {
        if c::first_change(ui) {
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
