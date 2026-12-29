//! Camera animation projects artwork into the document frame. Editor pan
//! and zoom then position both the frame and its contents on screen.
use super::{camera_drag_mode, camera_viewport_corners, EditorApp, StageView};
use crate::panels::timeline_look::mix;
use crate::state::CameraDragMode;
use egui::{pos2, vec2, Color32, Context, FontId, Id, Painter, Pos2, Rect, Shape, Stroke, Vec2};

/// Edit In Place keeps the outer scene's camera at the frame on which we
/// entered the instance. Its local playhead can move independently.
pub(super) fn scene(app: &EditorApp) -> (u16, u32) {
    let session = &app.session;
    session
        .edit_in_place
        .first()
        .map_or((session.current_q0rg_id, session.current_frame), |root| {
            (root.parent_q0rg_id, root.parent_frame)
        })
}

pub(super) fn projection(app: &EditorApp) -> Option<q0s_format::transform::Affine> {
    if !app.session.viewport.through_camera() || app.session.tools3d.orbit.is_some() {
        return None;
    }
    let (scene, frame) = scene(app);
    let project = &app.state.project;
    project
        .camera_on(scene)
        .then(|| project.camera_affine_in(scene, frame))
}

fn ease(ctx: &Context, id: Id, on: bool, seconds: f32) -> f32 {
    let t = ctx.animate_bool_with_time(id, on, seconds);
    t * t * (3.0 - 2.0 * t)
}

pub(super) fn nearest(corners: &[Pos2; 4], point: Pos2) -> usize {
    (0..4)
        .min_by(|&a, &b| {
            corners[a]
                .distance_sq(point)
                .total_cmp(&corners[b].distance_sq(point))
        })
        .unwrap()
}

pub(super) fn zoom_cursor(corners: &[Pos2; 4], index: usize) -> egui::CursorIcon {
    let diagonal = corners[index] - corners[(index + 2) % 4];
    let angle = diagonal.angle() / std::f32::consts::FRAC_PI_4;
    match (angle.round() as i32).rem_euclid(4) {
        0 => egui::CursorIcon::ResizeHorizontal,
        1 => egui::CursorIcon::ResizeNwSe,
        2 => egui::CursorIcon::ResizeVertical,
        _ => egui::CursorIcon::ResizeNeSw,
    }
}

/// The hairline stays on the exact viewport. Focus brackets, rather than
/// the bounds used by the tools, move as the camera is selected or grabbed.
pub(super) fn overlay(
    app: &EditorApp,
    painter: &Painter,
    view: &StageView,
    frame: u32,
    id: Id,
    response: Option<&egui::Response>,
) {
    let ctx = painter.ctx();
    let corners = camera_viewport_corners(app, view, frame);
    let center = corners[0].lerp(corners[2], 0.5);
    let span = corners[0]
        .distance(corners[1])
        .min(corners[0].distance(corners[3]));
    let accent = app.settings.theme.accent.to_color32();
    let fade = |id, on, secs| {
        ease(
            ctx,
            id,
            on,
            if app.settings.timeline_motion {
                secs
            } else {
                0.0001
            },
        )
    };
    let selected = response.is_some() && app.camera_track_is_selected();
    let focus = fade(id.with("focus"), selected, 0.16);
    let drag = app.session.camera_stage_drag.filter(|_| selected);
    let held = fade(id.with("held"), drag.is_some(), 0.12);
    let hover = response
        .and_then(egui::Response::hover_pos)
        .filter(|_| selected && !app.session.viewport.hand_active && !app.session.viewport.panning);
    let hit = drag.map(|drag| (drag.corner, drag.mode)).or_else(|| {
        hover.map(|point| (nearest(&corners, point), camera_drag_mode(&corners, point)))
    });
    let ink = mix(accent, Color32::WHITE, 0.16 + 0.12 * held);
    let line = ink.gamma_multiply(0.58 + 0.34 * focus);
    let shade = Color32::from_black_alpha((92.0 + 60.0 * focus) as u8);
    painter.add(Shape::closed_line(
        corners.to_vec(),
        Stroke::new(2.6_f32, shade),
    ));
    painter.add(Shape::closed_line(
        corners.to_vec(),
        Stroke::new(1.0_f32, line),
    ));

    if held > 0.0 && span > 86.0 {
        // A transient rule-of-thirds guide for composing a shot.
        for t in [1.0 / 3.0, 2.0 / 3.0] {
            for n in 0..2 {
                let a = corners[n].lerp(corners[n + 1], t);
                let b = corners[(n + 3) % 4].lerp(corners[n + 2], t);
                painter.line_segment(
                    [a, b],
                    Stroke::new(2.0_f32, Color32::from_black_alpha((74.0 * held) as u8)),
                );
                painter.line_segment(
                    [a, b],
                    Stroke::new(1.0_f32, Color32::from_white_alpha((108.0 * held) as u8)),
                );
            }
        }
    }
    for i in 0..4 {
        let point = corners[i];
        let along = (corners[(i + 1) % 4] - point).normalized();
        let across = (corners[(i + 3) % 4] - point).normalized();
        let outward = -(along + across).normalized();
        let zoom = fade(
            id.with(("zoom", i)),
            hit == Some((i, CameraDragMode::Zoom)),
            0.11,
        );
        let turn = fade(
            id.with(("turn", i)),
            hit == Some((i, CameraDragMode::Rotate)),
            0.13,
        );
        let arm = (8.0 + 10.0 * focus + 5.0 * zoom).min(span * 0.24);
        let elbow = point + outward * ((3.0 + 4.5 * focus + zoom * 1.75) * (span / 70.0).min(1.0));
        let marks = [elbow + along * arm, elbow, elbow + across * arm];
        let lit = mix(accent, Color32::WHITE, 0.08 + zoom * 0.62);
        painter.add(Shape::line(marks.to_vec(), Stroke::new(4.0_f32, shade)));
        painter.add(Shape::line(
            marks.to_vec(),
            Stroke::new(2.0_f32, lit.gamma_multiply(0.68 + 0.32 * focus)),
        ));
        if focus > 0.0 {
            let radius = (3.6 * focus + zoom * 1.65).min(span * 0.2);
            if zoom > 0.0 {
                painter.circle_filled(point, radius + 5.0, accent.gamma_multiply(0.28 * zoom));
            }
            painter.circle(point, radius + 1.0, shade, Stroke::NONE);
            painter.circle(
                point,
                radius,
                mix(accent, Color32::WHITE, zoom).gamma_multiply(focus),
                Stroke::new(1.35_f32, Color32::WHITE.gamma_multiply(focus)),
            );
        }
        // The short arc appears before the pointer reaches the rotation
        // zone. A bead follows the pointer through it while turning.
        let near = hover.is_some_and(|p| p.distance(point) <= 44.0 && nearest(&corners, p) == i);
        let reveal = fade(
            id.with(("arc", i)),
            (near && drag.is_none()) || turn > 0.0,
            0.14,
        );
        if reveal > 0.0 && span > 42.0 {
            let radius = 13.0 + 5.0 * reveal + 2.5 * turn;
            let angle = outward.angle();
            let sweep = 0.79 * reveal;
            let arc: Vec<_> = (0..=14)
                .map(|step| {
                    point + Vec2::angled(angle + sweep * (step as f32 / 7.0 - 1.0)) * radius
                })
                .collect();
            painter.add(Shape::line(
                arc.clone(),
                Stroke::new(3.7_f32, shade.gamma_multiply(reveal)),
            ));
            painter.add(Shape::line(
                arc,
                Stroke::new(1.6_f32, lit.gamma_multiply(reveal)),
            ));
            if turn > 0.0 {
                let direction = ctx
                    .input(|i| i.pointer.latest_pos())
                    .map_or(outward, |p| (p - point).normalized());
                let delta = (outward.x * direction.y - outward.y * direction.x)
                    .atan2(outward.dot(direction));
                let at = point + Vec2::angled(angle + delta.clamp(-sweep, sweep)) * radius;
                painter.circle(at, 3.0 * turn, Color32::WHITE, Stroke::new(1.0_f32, shade));
            }
        }
    }

    if focus > 0.0 && span > 38.0 {
        let radius = 5.0 + (1.0 - focus) * 5.0 + 1.5 * held;
        let ring = ink.gamma_multiply(focus);
        painter.circle_stroke(
            center,
            radius,
            Stroke::new(3.0_f32, shade.gamma_multiply(focus)),
        );
        painter.circle_stroke(center, radius, Stroke::new(1.35_f32, ring));
        for axis in [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y] {
            let tick = [
                center + axis * (radius + 1.5),
                center + axis * (radius + 5.0),
            ];
            painter.line_segment(tick, Stroke::new(2.8_f32, shade.gamma_multiply(focus)));
            painter.line_segment(tick, Stroke::new(1.2_f32, ring));
        }
        if app.session.viewport.through_camera() {
            painter.circle_filled(center, 1.75, ring);
        }
    }
    let info = focus * (1.0 - held);
    if info > 0.0 && span > 110.0 {
        let pose = app
            .state
            .project
            .camera_world_state_in(app.session.current_q0rg_id, frame);
        let label = painter.layout_no_wrap(
            format!(
                "{:.0}%   {:.1}°",
                pose.zoom * 100.0,
                pose.rotation.to_degrees()
            ),
            FontId::monospace(11.0),
            Color32::WHITE.gamma_multiply(info),
        );
        let size = label.size() + vec2(38.0, 9.0);
        let top = corners[0].lerp(corners[1], 0.5);
        let normal = (top - center).normalized();
        let margin = normal.abs().dot(size) * 0.5 + 6.0 * info;
        let badge = Rect::from_center_size(top + normal * margin, size);
        if painter.clip_rect().contains_rect(badge) {
            painter.rect_filled(badge, 6.0, Color32::from_black_alpha((212.0 * info) as u8));
            painter.rect_stroke(
                badge,
                6.0,
                Stroke::new(1.0_f32, ink.gamma_multiply(0.86 * info)),
            );
            crate::ui::paint_icon(
                painter,
                Rect::from_center_size(badge.left_center() + vec2(14.0, 0.0), vec2(14.0, 14.0)),
                crate::ui::Icon::Camera,
                ink.gamma_multiply(info),
            );
            painter.galley(
                badge.left_center() + vec2(28.0, -label.size().y * 0.5),
                label,
                Color32::WHITE,
            );
        }
    }
    if let (Some(drag), Some(p)) = (drag, ctx.input(|i| i.pointer.latest_pos())) {
        let pose = app
            .state
            .project
            .camera_world_state_in(app.session.current_q0rg_id, frame);
        let text = match drag.mode {
            CameraDragMode::Move => format!("x {:.1}   y {:.1}", pose.center_x, pose.center_y),
            CameraDragMode::Zoom => format!("{:.1}%", pose.zoom * 100.0),
            CameraDragMode::Rotate => format!("{:.1}°", pose.rotation.to_degrees()),
        };
        let label = painter.layout_no_wrap(text, FontId::monospace(11.5), Color32::WHITE);
        let size = label.size() + vec2(16.0, 9.0);
        let clip = painter.clip_rect().shrink(5.0);
        if clip.width() >= size.x && clip.height() >= size.y {
            let x = if p.x + size.x + 16.0 > clip.right() {
                p.x - size.x - 16.0
            } else {
                p.x + 16.0
            };
            let y = p.y - size.y - 14.0 - held * 3.0;
            let origin = pos2(
                x.clamp(clip.left(), clip.right() - size.x),
                y.clamp(clip.top(), clip.bottom() - size.y),
            );
            let rect = Rect::from_min_size(origin, size);
            painter.rect_filled(rect, 5.0, Color32::from_black_alpha(215));
            painter.rect_stroke(rect, 5.0, Stroke::new(1.0_f32, ink));
            painter.galley(rect.center() - label.size() * 0.5, label, Color32::WHITE);
        }
    }
}

#[cfg(test)]
mod tests;
