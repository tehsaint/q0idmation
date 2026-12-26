//! Placement coordinates and rotation around the same anchor as the stage handles.

use egui::Ui;
use q0s_format::transform::Affine;
use q0s_format::v2::{Transform2D, Vec2};

use crate::app::EditorApp;
use crate::state::PlacementRef;

use super::PlacementEdit;

pub(super) fn render(
    app: &mut EditorApp,
    ui: &mut Ui,
    draft: &mut PlacementEdit,
    source_frame: u16,
    source_pivot: Option<Vec2>,
) {
    let rig_bound = draft.rig_bound;
    let current_frame = draft.current_frame;
    let q0rg_id = draft.reference.q0rg_id;
    let mut transform = draft.transform;
    crate::ui::section_header(ui, "Placement");
    if rig_bound {
        ui.label(
            egui::RichText::new("transform edits the rig pose; linked bones stay connected")
                .small()
                .color(app.settings.theme.text_dim.to_color32()),
        );
        crate::rigging::render_pose_tween_options(app, ui, q0rg_id);
    }
    if source_frame != current_frame {
        let held_message = if rig_bound {
            format!(
                "held from frame {}; bone binding stays connected",
                source_frame + 1
            )
        } else {
            format!(
                "held from frame {}; editing creates a keyframe at {}",
                source_frame + 1,
                current_frame + 1
            )
        };
        ui.label(
            egui::RichText::new(held_message)
                .small()
                .color(app.settings.theme.text_dim.to_color32()),
        );
    }
    egui::Grid::new("placement_props")
        .num_columns(2)
        .show(ui, |ui| {
            ui.label("Keyframe");
            ui.label(format!("{}", source_frame + 1));
            ui.end_row();

            let mut row =
                |ui: &mut Ui, label: &str, widget: egui::DragValue<'_>| -> egui::Response {
                    ui.label(label);
                    let response = ui.add(widget);
                    if response.drag_started() || response.gained_focus() {
                        draft.changes.wants_snapshot = true;
                    }
                    if response.changed() {
                        draft.changes.transform_dirty = true;
                    }
                    ui.end_row();
                    response
                };
            row(ui, "X", egui::DragValue::new(&mut transform.tx).speed(0.5));
            row(ui, "Y", egui::DragValue::new(&mut transform.ty).speed(0.5));
            let scale_x_response = row(
                ui,
                "Scale X",
                egui::DragValue::new(&mut transform.sx)
                    .speed(0.01)
                    .clamp_range(-64.0..=64.0),
            );
            if scale_x_response.changed() {
                transform.sx = crate::tools::valid_scale(transform.sx);
            }
            let scale_y_response = row(
                ui,
                "Scale Y",
                egui::DragValue::new(&mut transform.sy)
                    .speed(0.01)
                    .clamp_range(-64.0..=64.0),
            );
            if scale_y_response.changed() {
                transform.sy = crate::tools::valid_scale(transform.sy);
            }
            let mut rotation_degrees = transform.rotation.to_degrees();
            let rotation_response = row(
                ui,
                "Rotation (deg)",
                egui::DragValue::new(&mut rotation_degrees).speed(1.0),
            );
            if rotation_response.changed() {
                let pivot =
                    rotation_pivot(app, draft.reference, current_frame, transform, source_pivot);
                let world = Affine::from_transform(transform).apply(pivot);
                transform = crate::tools::rotate_placement_about_local_point(
                    transform,
                    pivot,
                    world,
                    rotation_degrees.to_radians() - transform.rotation,
                );
                draft.rotation_pivot = Some(pivot);
            }
        });
    draft.transform = transform;
}

// Numeric rotation must use the same local anchor as the stage
// handles. Changing only the angle rotates off-origin artwork
// around empty target coordinates instead of its visible pivot.
fn rotation_pivot(
    app: &mut EditorApp,
    reference: PlacementRef,
    current_frame: u16,
    transform: Transform2D,
    source_pivot: Option<Vec2>,
) -> Vec2 {
    let PlacementRef {
        q0rg_id,
        layer_id,
        placement_idx,
    } = reference;
    source_pivot
        .or_else(|| {
            app.session
                .transform_pivot
                .as_ref()
                .filter(|pivot| pivot.selection == app.session.selection)
                .and_then(|pivot| {
                    let plane_point = crate::tools::stage_point_to_placement_plane(
                        &app.state.project,
                        q0rg_id,
                        layer_id,
                        placement_idx,
                        app.session.current_frame,
                        pivot.point,
                    );
                    Affine::from_transform(transform)
                        .inverse()
                        .map(|inverse| inverse.apply(plane_point))
                })
        })
        .or_else(|| {
            let revision = (
                app.active_project_tab_id().unwrap_or(0),
                app.state.render_revision(),
            );
            app.textures
                .with_placement_bounds_cache(&app.state.project, revision, |bounds, _| {
                    bounds
                        .placement_shown_local_bbox(
                            &app.state.project,
                            q0rg_id,
                            layer_id,
                            placement_idx,
                            current_frame,
                        )
                        .map(|(x0, y0, x1, y1)| Vec2::new((x0 + x1) * 0.5, (y0 + y1) * 0.5))
                })
        })
        .unwrap_or(Vec2::new(0.0, 0.0))
}
