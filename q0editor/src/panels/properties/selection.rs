//! Identify the active selection and route it to its inspector.

mod audio;
mod camera;
mod library;
mod multiple;
mod shapes;

use egui::Ui;
use q0s_format::v2::Target;

use crate::app::EditorApp;
use crate::state::Selection;

use super::{
    controls::{self as c, Mark},
    placement,
};
use crate::ui::Icon;

/// The name of the selection's page, or `None` with nothing selected.
pub(super) fn label(app: &EditorApp) -> Option<&'static str> {
    if crate::text_tool::has_text_selection(app) {
        return Some("Text");
    }
    if app.camera_track_is_selected() {
        return Some("Camera");
    }
    let audio = matches!(app.session.selection, Selection::None)
        && app.session.timeline_selection.is_some_and(|selection| {
            crate::audio::audio_clip_at_frame(
                &app.state.project,
                app.session.current_q0rg_id,
                selection.focus_layer_id,
                selection.focus_frame,
            )
            .is_some()
        });
    if audio {
        return Some("Sound");
    }
    if !crate::easing::selected_tween_targets(app).is_empty() {
        return Some("Tween");
    }
    Some(match &app.session.selection {
        Selection::None => return None,
        Selection::Asset(_) => "Asset",
        Selection::Q0rg(_) => "Symbol",
        Selection::Placement {
            q0rg_id,
            layer_id,
            placement_idx,
        } => {
            let symbol = app
                .state
                .project
                .q0rgs
                .iter()
                .find(|q| q.q0rg_id == *q0rg_id)
                .and_then(|q| q.layers.iter().find(|l| l.layer_id == *layer_id))
                .and_then(|l| l.placements.get(*placement_idx))
                .is_some_and(|p| matches!(p.target, Target::Q0rg(_)));
            if symbol {
                "Symbol"
            } else {
                "Object"
            }
        }
        Selection::Multi(_) => "Objects",
        _ => "Shape",
    })
}

/// The page of what is selected: a symbol, shapes, text, a tween…
pub(super) fn render(app: &mut EditorApp, ui: &mut Ui) {
    if crate::text_tool::has_text_selection(app) {
        crate::text_tool::render_properties(app, ui);
        if app.session.text_editor.is_none() {
            if let Selection::Placement {
                q0rg_id,
                layer_id,
                placement_idx,
            } = app.session.selection
            {
                ui.separator();
                placement::render(app, ui, q0rg_id, layer_id, placement_idx);
            }
        }
        return;
    }
    if app.camera_track_is_selected() {
        let camera_tweens = crate::easing::selected_tween_targets(app);
        if !camera_tweens.is_empty() {
            crate::easing::render_selected_tween_properties(app, ui, &camera_tweens);
        } else {
            camera::render(app, ui);
        }
        return;
    }
    if matches!(app.session.selection, Selection::None) && audio::render(app, ui) {
        return;
    }
    if let Selection::Placement {
        q0rg_id,
        layer_id,
        placement_idx,
    } = app.session.selection
    {
        let symbol = app
            .state
            .project
            .q0rgs
            .iter()
            .find(|q| q.q0rg_id == q0rg_id)
            .and_then(|q| q.layers.iter().find(|l| l.layer_id == layer_id))
            .and_then(|l| l.placements.get(placement_idx))
            .and_then(|p| match p.target {
                Target::Q0rg(id) => app.state.project.q0rgs.iter().find(|q| q.q0rg_id == id),
                _ => None,
            });
        if let Some(symbol) = symbol {
            c::header(ui, Mark::Symbol, crate::graphics::display_q0rg_name(symbol));
        }
    }
    let timeline_tweens = crate::easing::selected_tween_targets(app);
    if !timeline_tweens.is_empty() {
        crate::easing::render_selected_tween_properties(app, ui, &timeline_tweens);
        return;
    }
    match app.session.selection.clone() {
        Selection::None => {}
        Selection::Asset(id) => library::asset_properties(app, ui, id),
        Selection::Q0rg(id) => library::q0rg_properties(app, ui, id),
        Selection::Placement {
            q0rg_id,
            layer_id,
            placement_idx,
        } => {
            placement::render(app, ui, q0rg_id, layer_id, placement_idx);
            if app.session.onion.edit_frames {
                shapes::selected_stroke_properties(app, ui);
            }
        }
        Selection::Path {
            q0rg_id,
            layer_id,
            placement_idx,
            path_idx,
        } => {
            shapes::raw_path_properties(app, ui, q0rg_id, layer_id, placement_idx, path_idx);
            shapes::selected_stroke_properties(app, ui);
        }
        Selection::Paths(refs) => {
            c::header(
                ui,
                Mark::Icon(Icon::Graphics),
                &format!("{} contours", refs.len()),
            );
            ui.label(
                egui::RichText::new("Delete removes only these selected contours")
                    .color(app.settings.theme.text_dim.to_color32())
                    .small(),
            );
            shapes::selected_stroke_properties(app, ui);
        }
        Selection::StrokeSegment(segment) => {
            c::header(ui, Mark::Icon(Icon::Graphics), "Stroke segment");
            ui.label(
                egui::RichText::new(format!("Segment {}", segment.segment_idx + 1))
                    .color(app.settings.theme.text_dim.to_color32())
                    .small(),
            );
            ui.label(
                egui::RichText::new("Drag to detach this part of the outline")
                    .color(app.settings.theme.text_dim.to_color32())
                    .small(),
            );
            shapes::selected_stroke_properties(app, ui);
        }
        Selection::RawParts {
            fills,
            strokes,
            stroke_segments,
            objects,
        } => {
            ui.label(
                egui::RichText::new(format!(
                    "{} fill part(s) + {} outline(s) + {} outline segment(s) + {} object(s)",
                    fills.len(),
                    strokes.len(),
                    stroke_segments.len(),
                    objects.len()
                ))
                .strong(),
            );
            ui.label(
                egui::RichText::new("Drag to detach only the selected raw parts")
                    .color(app.settings.theme.text_dim.to_color32())
                    .small(),
            );
            if !fills.is_empty() || !strokes.is_empty() || !stroke_segments.is_empty() {
                shapes::selected_stroke_properties(app, ui);
            }
        }
        Selection::PathPoints { anchor_indices, .. } => {
            ui.label(
                egui::RichText::new(format!(
                    "Partial fill: {} boundary points",
                    anchor_indices.len()
                ))
                .strong(),
            );
            ui.label(
                egui::RichText::new("V drag reshapes only this selected area")
                    .color(app.settings.theme.text_dim.to_color32())
                    .small(),
            );
        }
        Selection::SubselectPoints {
            path,
            anchor_indices,
            ..
        } => {
            let more: Vec<usize> = app
                .session
                .subselect_more
                .iter()
                .filter(|(other, _)| *other != path)
                .map(|(_, indices)| indices.len())
                .collect();
            let points = anchor_indices.len() + more.iter().sum::<usize>();
            ui.label(
                egui::RichText::new(if more.is_empty() {
                    format!("Subselect: {points} vector point(s)")
                } else {
                    format!(
                        "Subselect: {points} vector point(s) on {} paths",
                        more.len() + 1
                    )
                })
                .strong(),
            );
            ui.label(
                egui::RichText::new("Switching to Select transforms the whole raw path")
                    .color(app.settings.theme.text_dim.to_color32())
                    .small(),
            );
        }
        Selection::RawArea {
            placements,
            objects,
            ..
        } => {
            ui.label(
                egui::RichText::new(format!(
                    "Selected fill area across {} drawing(s) + {} object(s)",
                    placements.len(),
                    objects.len()
                ))
                .strong(),
            );
            ui.label(
                egui::RichText::new("The original geometry is unchanged until you drag")
                    .color(app.settings.theme.text_dim.to_color32())
                    .small(),
            );
            // Its paint, straight away: changing it cuts the area out first.
            if objects.is_empty() {
                shapes::selected_stroke_properties(app, ui);
            }
        }
        Selection::Mixed { paths, objects } => {
            ui.label(
                egui::RichText::new(format!(
                    "{} contours + {} objects",
                    paths.len(),
                    objects.len()
                ))
                .strong(),
            );
            ui.label(
                egui::RichText::new("Free transform edits them as one group")
                    .color(app.settings.theme.text_dim.to_color32())
                    .small(),
            );
            shapes::selected_stroke_properties(app, ui);
        }
        Selection::Multi(refs) => {
            c::header(
                ui,
                Mark::Icon(Icon::ObjectDrawing),
                &format!("{} objects", refs.len()),
            );
            if app.session.onion.edit_frames {
                shapes::selected_stroke_properties(app, ui);
            }
        }
    }

    let selected_objects = match &app.session.selection {
        Selection::Multi(objects)
        | Selection::Mixed { objects, .. }
        | Selection::RawParts { objects, .. }
        | Selection::RawArea { objects, .. } => objects.clone(),
        _ => Vec::new(),
    };
    if !selected_objects.is_empty() {
        multiple::render(app, ui, selected_objects);
        placement::object_actions(app, ui, false);
    }
}
