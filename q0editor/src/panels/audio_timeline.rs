//An audio timeline viewer for easier audio editing within animations for a project. may potentially have usage for games, but
//i think this helps animators with giving them a bigger suite to play with. How fun!!
// - Saint
//
//
use egui::{pos2, vec2, Align2, FontId, Id, Mesh, Rect, Sense, Stroke, Ui};

use crate::app::{Action, EditorApp};
use crate::state::LibraryDragPayload;

const HEADER: f32 = 120.0;
const RULER: f32 = 22.0;
const LANE: f32 = 64.0;

pub(crate) fn render(app: &mut EditorApp, ui: &mut Ui) {
    let q0rg_id = app.session.current_q0rg_id;
    let Some(frame_count) = app
        .state
        .project
        .q0rgs
        .iter()
        .find(|q| q.q0rg_id == q0rg_id)
        .map(|q| q.frame_count)
    else {
        return;
    };
    let fps = app.state.project.meta.fps.max(1);

    // supposed to show only layers with sounds
    // TODO: fix that it shows every layer, even those without sounds
    let layers: Vec<u16> = crate::panels::timeline::visible_layer_ids(&app.state.project, q0rg_id)
        .into_iter()
        .filter(|&id| !app.state.project.layer_is_folder(q0rg_id, id))
        .collect();

    let zoom_id = Id::new("audio_editor_zoom");
    let mut zoom = ui.data(|d| d.get_temp::<f32>(zoom_id)).unwrap_or(8.0);
    if ui.rect_contains_pointer(ui.max_rect()) {
        zoom *= ui.input(|i| i.zoom_delta());
    }
    ui.add(
        egui::Slider::new(&mut zoom, 1.0..=48.0)
            .logarithmic(true)
            .show_value(false)
            .text("zoom"),
    );
    zoom = zoom.clamp(1.0, 48.0);
    ui.data_mut(|d| d.insert_temp(zoom_id, zoom));

    if layers.is_empty() {
        ui.weak("There are no sounds in this project.");
        return;
    }

    let accent = app.settings.theme.accent.to_color32();
    egui::ScrollArea::both()
        .id_source("audio_editor_scroll")
        .auto_shrink([false, false])
        .drag_to_scroll(false)
        .show(ui, |ui| {
            let size = vec2(
                HEADER + frame_count as f32 * zoom,
                RULER + layers.len() as f32 * LANE,
            )
            .max(ui.available_size());
            let (area, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
            let view = ui.clip_rect();
            let visuals = ui.visuals().clone();
            let painter = ui.painter_at(view);
            let origin = area.left() + HEADER;
            let x_of = |frame: u32| origin + frame as f32 * zoom;
            painter.rect_filled(view, 0.0, visuals.extreme_bg_color);

            for (row, &layer_id) in layers.iter().enumerate() {
                let top = area.top() + RULER + row as f32 * LANE;
                painter.hline(
                    view.x_range(),
                    top + LANE,
                    visuals.widgets.noninteractive.bg_stroke,
                );
                let (clips, overlaps) = crate::audio::audio_clip_lanes_for_layer(
                    &app.state.project,
                    q0rg_id,
                    layer_id,
                    frame_count,
                );
                let height = (LANE - 4.0) / overlaps.max(1) as f32;
                for (reference, lane) in clips {
                    let Some(&clip) = app.state.project.audio_clips.get(reference.clip_idx) else {
                        continue;
                    };
                    let end = reference.end_frame_exclusive.min(frame_count);
                    let y = top + 2.0 + lane as f32 * height;
                    let rect = Rect::from_min_max(
                        pos2(x_of(clip.start_frame), y),
                        pos2(x_of(end), y + height - 1.0),
                    );
                    let visible = rect.intersect(view);
                    if !visible.is_positive() {
                        continue;
                    }
                    let color = if clip.muted {
                        visuals.weak_text_color()
                    } else {
                        accent
                    };
                    painter.rect_filled(rect, 3.0, color.gamma_multiply(0.18));
                    painter.rect_stroke(rect, 3.0, Stroke::new(1.0_f32, color.gamma_multiply(0.7)));

                    if let Some((waveform, complete)) = app
                        .textures
                        .audio_waveform(&app.state.project, clip.asset_id)
                    {
                        if !complete {
                            ui.ctx()
                                .request_repaint_after(std::time::Duration::from_millis(30));
                        }
                        let bins = &waveform.bins;
                        // Length of the whole source on the shared 48 kHz clock.
                        let source = waveform.samples_per_channel as f64 * 48_000.0
                            / f64::from(waveform.sample_rate.max(1));
                        let bin_at = |x: f32| {
                            let seconds = f64::from((x - rect.left()) / zoom) / f64::from(fps);
                            let sample = clip.source_offset_samples as f64 + seconds * 48_000.0;
                            (sample / source.max(1.0) * bins.len() as f64) as usize
                        };
                        let mut mesh = Mesh::default();
                        let mut x = visible.left();
                        while x < visible.right() && !bins.is_empty() {
                            let first = bin_at(x).min(bins.len() - 1);
                            let last = bin_at(x + 1.0).clamp(first + 1, bins.len());
                            let (low, high) = bins[first..last]
                                .iter()
                                .fold((0.0_f32, 0.0_f32), |(l, h), &(min, max)| {
                                    (l.min(min), h.max(max))
                                });
                            let half = rect.height() * 0.45;
                            mesh.add_colored_rect(
                                Rect::from_min_max(
                                    pos2(x, rect.center().y - high * half),
                                    pos2(x + 1.0, rect.center().y - low * half + 0.5),
                                ),
                                color,
                            );
                            x += 1.0;
                        }
                        painter.add(mesh);
                    }

                    let name = app.state.project.asset_names.get(&clip.asset_id);
                    painter.with_clip_rect(visible).text(
                        pos2(visible.left() + 4.0, rect.top() + 2.0),
                        Align2::LEFT_TOP,
                        name.map_or("Audio", String::as_str),
                        FontId::proportional(10.0),
                        visuals.text_color(),
                    );
                }
            }

            // playhead.
            let playhead = x_of(app.session.timeline_frame());
            painter.vline(playhead, view.y_range(), Stroke::new(1.5_f32, accent));

            // playtime ruler
            let ruler = Rect::from_min_size(view.min, vec2(view.width(), RULER));
            painter.rect_filled(ruler, 0.0, visuals.panel_fill);
            let step = fps as usize * (50.0 / (zoom * fps as f32)).ceil().max(1.0) as usize;
            for frame in (0..=frame_count).step_by(step) {
                let x = x_of(frame);
                if x < view.left() - 50.0 || x > view.right() {
                    continue;
                }
                painter.vline(x, ruler.y_range(), visuals.widgets.noninteractive.bg_stroke);
                let seconds = frame / u32::from(fps);
                painter.text(
                    pos2(x + 3.0, ruler.center().y),
                    Align2::LEFT_CENTER,
                    format!("{}:{:02}", seconds / 60, seconds % 60),
                    FontId::proportional(10.0),
                    visuals.weak_text_color(),
                );
            }

            // layer names
            for (row, &layer_id) in layers.iter().enumerate() {
                let top = area.top() + RULER + row as f32 * LANE;
                let header = Rect::from_min_size(pos2(view.left(), top), vec2(HEADER, LANE));
                let name = app
                    .state
                    .project
                    .q0rgs
                    .iter()
                    .find(|q| q.q0rg_id == q0rg_id)
                    .and_then(|q| q.layers.iter().find(|l| l.layer_id == layer_id))
                    .map_or("", |l| l.name.as_str());
                let below_ruler = view.intersect(Rect::everything_below(ruler.bottom()));
                let p = painter.with_clip_rect(below_ruler.intersect(header));
                p.rect_filled(header, 0.0, visuals.panel_fill);
                p.text(
                    pos2(header.left() + 6.0, header.center().y),
                    Align2::LEFT_CENTER,
                    name,
                    FontId::proportional(12.0),
                    visuals.text_color(),
                );
            }
            painter.rect_filled(
                Rect::from_min_size(view.min, vec2(HEADER, RULER)),
                0.0,
                visuals.panel_fill,
            );

            // drag and drop sound from library
            let tab = app.active_project_tab_id();
            let sound = response
                .dnd_hover_payload::<LibraryDragPayload>()
                .filter(|p| {
                    Some(p.source_tab_id) == tab
                        && crate::audio::library_item_is_audio_only(&app.state.project, p.item)
                });
            if let (Some(_), Some(pointer)) = (sound, ui.input(|i| i.pointer.interact_pos())) {
                if pointer.x >= view.left() + HEADER && !layers.is_empty() {
                    let row = ((pointer.y - area.top() - RULER) / LANE).max(0.0) as usize;
                    let row = row.min(layers.len() - 1);
                    let frame = ((pointer.x - origin) / zoom).max(0.0) as u32;
                    let frame = frame.min(frame_count.saturating_sub(1));
                    let lane = Rect::from_min_size(
                        pos2(view.left() + HEADER, area.top() + RULER + row as f32 * LANE),
                        vec2(view.width() - HEADER, LANE),
                    );
                    painter.rect_filled(lane, 0.0, accent.gamma_multiply(0.1));
                    painter.vline(x_of(frame), lane.y_range(), Stroke::new(2.0_f32, accent));
                    if let Some(payload) = response.dnd_release_payload::<LibraryDragPayload>() {
                        app.queue(Action::PlaceLibraryDragOnTimeline(
                            *payload,
                            layers[row],
                            frame,
                        ));
                    }
                }
            }

            // clicking in the timeline of the audio editor drags the playhead
            if response.clicked() || response.dragged() {
                if let Some(pointer) = response.interact_pointer_pos() {
                    if pointer.x >= view.left() + HEADER {
                        let frame = ((pointer.x - origin) / zoom).max(0.0) as u32;
                        app.go_to_frame(frame);
                    }
                }
            } else if app.session.playing {
                let follow = Rect::from_x_y_ranges(playhead..=playhead + 40.0, view.y_range());
                ui.scroll_to_rect(follow, None);
            }
        });
}
