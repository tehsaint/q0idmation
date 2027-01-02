//An audio timeline viewer for easier audio editing within animations for a project. may potentially have usage for games, but
//i think this helps animators with giving them a bigger suite to play with. How fun!!
// - Saint
//
// Stage 3: release to indev and let them experiment with it and find bugs in how its used
use egui::{pos2, vec2, Align2, FontId, Id, Mesh, Rect, Sense, Stroke, Ui};
 
use super::timeline_look as look;
use crate::app::{Action, EditorApp};
use crate::hotkeys::ShortcutCommand;
use crate::state::{
    AudioClipDrag, AudioClipDragMode, LayerRenameSource, LibraryDragPayload, Selection,
    TimelineSelection,
};
use crate::ui::name_edit::{Finish, NameCell};
use crate::ui::{icon_button, icon_toggle, Icon};
 
const HEADER: f32 = 120.0;
const RULER: f32 = 26.0;
const DEFAULT_LANE: f32 = 40.0;
const EDGE: f32 = 6.0;
const FADE_TAG: f32 = 12.0;
const VOLUME_HIT_SLOP: f32 = 4.0;

fn fade_tags(
    rect: Rect,
    clip: q0s_format::v2::AudioClip,
    zoom: f32,
    fps: u16,
) -> (Rect, Rect) {
    let fps = f32::from(fps.max(1));
    let tag_height = FADE_TAG * 0.7;
    let fade_in_x = rect.left() + clip.fade_in_ms as f32 * fps / 1000.0 * zoom;
    let fade_out_x = rect.right() - clip.fade_out_ms as f32 * fps / 1000.0 * zoom;
    (
        Rect::from_center_size(
            pos2(fade_in_x, rect.top() + tag_height * 0.5),
            vec2(FADE_TAG, tag_height),
        ),
        Rect::from_center_size(
            pos2(fade_out_x, rect.top() + tag_height * 0.5),
            vec2(FADE_TAG, tag_height),
        ),
    )
}

fn volume_line_y(rect: Rect, gain: f32) -> f32 {
    let half_height = (rect.height() * 0.5).max(1.0);
    let gain = gain.clamp(0.0, 4.0);
    if gain <= 1.0 {
        rect.center().y + (1.0 - gain) * half_height
    } else {
        rect.center().y - ((gain - 1.0) / 3.0) * half_height
    }
}

fn follow_frame_scroll(
    scroll: f64,
    frame_position: f64,
    frame_width: f32,
    viewport_width: f32,
    max_scroll: f64,
) -> f64 {
    let frame_x = frame_position * f64::from(frame_width);
    let mut next = scroll;
    if frame_x < next {
        next = frame_x;
    }
    if frame_x + f64::from(frame_width) > next + f64::from(viewport_width) {
        next = frame_x + f64::from(frame_width) - f64::from(viewport_width);
    }
    next.clamp(0.0, max_scroll)
}

fn playback_playhead_position(frame: u32, fps: u16, elapsed: std::time::Duration) -> f64 {
    let progress = elapsed.as_secs_f64() * f64::from(fps.max(1));
    f64::from(frame) + progress.clamp(0.0, 1.0)
}

fn clip_mix_at_pointer(
    clip: q0s_format::v2::AudioClip,
    reference: crate::audio::AudioClipRef,
    mode: AudioClipDragMode,
    rect: Rect,
    pointer: egui::Pos2,
    zoom: f32,
    fps: u16,
) -> Option<(f32, u32, u32)> {
    let fps = u32::from(fps.max(1));
    let duration_frames = reference
        .end_frame_exclusive
        .saturating_sub(reference.start_frame);
    let max_fade_ms = (duration_frames as f32 * 1000.0 / fps.max(1) as f32)
        .round()
        .clamp(0.0, 60_000.0) as u32;
    let fade_ms = |distance: f32| {
        (distance.max(0.0) / zoom.max(1.0) * 1000.0 / fps.max(1) as f32)
            .round()
            .clamp(0.0, max_fade_ms as f32) as u32
    };
    match mode {
        AudioClipDragMode::FadeIn => Some((
            clip.gain,
            fade_ms(pointer.x - rect.left()),
            clip.fade_out_ms,
        )),
        AudioClipDragMode::FadeOut => Some((
            clip.gain,
            clip.fade_in_ms,
            fade_ms(rect.right() - pointer.x),
        )),
        AudioClipDragMode::Volume => {
            let half_height = (rect.height() * 0.5).max(1.0);
            let position = ((rect.center().y - pointer.y) / half_height).clamp(-1.0, 1.0);
            let gain = if position < 0.0 {
                1.0 + position
            } else {
                1.0 + position * 3.0
            };
            Some((gain, clip.fade_in_ms, clip.fade_out_ms))
        }
        _ => None,
    }
}

fn paint_clip_mix(
    painter: &egui::Painter,
    rect: Rect,
    clip: q0s_format::v2::AudioClip,
    zoom: f32,
    fps: u16,
    accent: egui::Color32,
    ink: egui::Color32,
) {
    let (fade_in_tag, fade_out_tag) = fade_tags(rect, clip, zoom, fps);
    let fade_in_end = fade_in_tag.center().x;
    let fade_out_start = fade_out_tag.center().x;
    let guide = Stroke::new(1.5_f32, accent.gamma_multiply(0.9));
    if clip.fade_in_ms > 0 {
        painter.line_segment(
            [
                pos2(rect.left() + 1.0, rect.bottom() - 3.0),
                pos2(fade_in_end, fade_in_tag.center().y),
            ],
            guide,
        );
    }
    if clip.fade_out_ms > 0 {
        painter.line_segment(
            [
                pos2(fade_out_start, fade_out_tag.center().y),
                pos2(rect.right() - 1.0, rect.bottom() - 3.0),
            ],
            guide,
        );
    }
    for tag in [fade_in_tag, fade_out_tag] {
        painter.rect_filled(tag, 2.0, accent);
        painter.rect_stroke(tag, 2.0, Stroke::new(0.8_f32, ink.gamma_multiply(0.8)));
    }
    let volume_y = volume_line_y(rect, clip.gain);
    painter.hline(rect.x_range(), volume_y, Stroke::new(1.5_f32, ink));
    painter.circle_filled(pos2(rect.center().x, volume_y), 3.0, ink);
}
 
pub(crate) fn render(app: &mut EditorApp, ui: &mut Ui) {
    let q0rg_id = app.session.current_q0rg_id;
    let Some(q0rg) = app
        .state
        .project
        .q0rgs
        .iter()
        .find(|q| q.q0rg_id == q0rg_id)
    else {
        return;
    };
    let frame_count = q0rg.frame_count;
    let fps = app.state.project.meta.fps.max(1);
 
    // supposed to show only layers with sounds
    // TODO: fix that it shows every layer, even those without sounds
    let layers: Vec<u16> = crate::panels::timeline::visible_layer_ids(&app.state.project, q0rg_id)
        .into_iter()
        .filter(|&id| !app.state.project.layer_is_folder(q0rg_id, id))
        .collect();
    if app.session.layer_rename.as_ref().is_some_and(|rename| {
        rename.source == LayerRenameSource::AudioTimeline
            && (rename.q0rg_id != q0rg_id || !layers.contains(&rename.layer_id))
    }) {
        app.session.layer_rename = None;
    }
 
    let layer_names: Vec<(u16, String)> = layers
        .iter()
        .filter_map(|&layer_id| {
            q0rg
                .layers
                .iter()
                .find(|layer| layer.layer_id == layer_id)
                .map(|layer| (layer_id, layer.name.clone()))
        })
        .collect();
 
    // Lane height: drag the bottom edge of a track name to change it.
    let lane_id = Id::new("audio_editor_lane_height");
    let lane_h = ui
        .data(|d| d.get_temp::<f32>(lane_id))
        .unwrap_or(DEFAULT_LANE);
 
    // Kept here, not in the session: the main Timeline clears the session's
    // clip drag, which would lose the edit when both panels are on screen.
    let drag_id = Id::new("audio_editor_clip_drag");
 
    let zoom_id = Id::new("audio_editor_zoom");
    let mut zoom = ui.data(|d| d.get_temp::<f32>(zoom_id)).unwrap_or(8.0);
    if ui.rect_contains_pointer(ui.max_rect()) {
        zoom *= ui.input(|input| input.zoom_delta());
    }
    ui.horizontal(|ui| {
        transport(app, ui, frame_count);
        ui.separator();
        ui.add(
            egui::Slider::new(&mut zoom, 1.0..=48.0)
                .logarithmic(true)
                .show_value(false)
                .text("zoom"),
        );
    });
    zoom = zoom.clamp(1.0, 48.0);
    ui.data_mut(|d| d.insert_temp(zoom_id, zoom));
 
    if layers.is_empty() {
        ui.weak("There are no sounds in this project.");
        return;
    }
 
    let accent = app.settings.theme.accent.to_color32();
    let frames_width = f64::from(frame_count) * f64::from(zoom);
    let frame_view_width = (ui.available_width() - HEADER - 12.0).max(zoom);
    let max_horizontal_scroll = (frames_width - f64::from(frame_view_width)).max(0.0);
    let horizontal_scroll_id = Id::new("audio_editor_horizontal_scroll");
    let mut horizontal_scroll = ui
        .data(|data| data.get_temp::<f64>(horizontal_scroll_id))
        .unwrap_or(0.0)
        .clamp(0.0, max_horizontal_scroll);
    // Predict between frame ticks so playback follows smoothly, not one cell at a time.
    let playhead_frame = app.session.timeline_frame();
    let playhead_position = if app.session.playing {
        playback_playhead_position(playhead_frame, fps, app.session.last_tick.elapsed())
    } else {
        f64::from(playhead_frame)
    };
    let follow_id = Id::new(("audio_followed_frame", q0rg_id));
    let followed = ui.data(|data| data.get_temp::<u32>(follow_id));
    if app.session.playing || followed.is_some_and(|frame| frame != playhead_frame) {
        horizontal_scroll = follow_frame_scroll(
            horizontal_scroll,
            playhead_position,
            zoom,
            frame_view_width,
            max_horizontal_scroll,
        );
    }
    ui.data_mut(|data| data.insert_temp(follow_id, playhead_frame));
    // steal more ui from the main animation timeline
    crate::panels::timeline::timeline_frame_scrollbar(
        ui,
        &app.settings.theme,
        (HEADER, frame_view_width, frames_width),
        ((playhead_position + 0.5) * f64::from(zoom), frames_width),
        ui.id().with("audio_editor_frame_scrollbar"),
        &mut horizontal_scroll,
    );
    let scroll_viewport = ui.available_rect_before_wrap();
    egui::ScrollArea::vertical()
        .id_source("audio_editor_scroll")
        .auto_shrink([false, false])
        .drag_to_scroll(false)
        .show(ui, |ui| {
            let size = vec2(
                HEADER + frame_count as f32 * zoom,
                RULER + layers.len() as f32 * lane_h,
            )
            .max(ui.available_size());
            let (area, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
            if response.hovered() {
                let delta = ui.input(|input| {
                    if input.modifiers.shift {
                        input.smooth_scroll_delta.y + input.smooth_scroll_delta.x
                    } else {
                        input.smooth_scroll_delta.x
                    }
                });
                if delta != 0.0 {
                    horizontal_scroll =
                        (horizontal_scroll - f64::from(delta)).clamp(0.0, max_horizontal_scroll);
                    ui.ctx().request_repaint();
                }
                ui.input_mut(|input| {
                    if input.modifiers.shift {
                        input.smooth_scroll_delta.y = 0.0;
                    }
                    input.smooth_scroll_delta.x = 0.0;
                });
            }
            ui.data_mut(|data| data.insert_temp(horizontal_scroll_id, horizontal_scroll));
            let view = ui.clip_rect().intersect(scroll_viewport);
            let visuals = ui.visuals().clone();
            let painter = ui.painter_at(view);
            let origin = area.left() + HEADER - horizontal_scroll as f32;
            let x_of = |frame: u32| origin + frame as f32 * zoom;
            let tab_id = app.active_project_tab_id();
            painter.rect_filled(view, 0.0, visuals.extreme_bg_color);
 
            let selected = selected_clip(app, ui.ctx());
            let mut drag = ui.data(|d| d.get_temp::<AudioClipDrag>(drag_id));
            let drawn = ui.ctx().frame_nr();
            ui.data_mut(|d| d.insert_temp(drawn_id(), drawn));
            let mut hits = Vec::new();
            for (row, &layer_id) in layers.iter().enumerate() {
                let top = area.top() + RULER + row as f32 * lane_h;
                if app.state.project.layer_is_locked(q0rg_id, layer_id) {
                    painter.rect_filled(
                        Rect::from_x_y_ranges(view.x_range(), top..=top + lane_h),
                        0.0,
                        visuals.weak_text_color().gamma_multiply(0.12),
                    );
                }
                painter.hline(
                    view.x_range(),
                    top + lane_h,
                    visuals.widgets.noninteractive.bg_stroke,
                );
                let (clips, overlaps) = crate::audio::audio_clip_lanes_for_layer(
                    &app.state.project,
                    q0rg_id,
                    layer_id,
                    frame_count,
                );
                let height = (lane_h - 4.0) / overlaps.max(1) as f32;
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
                    hits.push((rect, reference, clip));
                    painter.rect_filled(rect, 3.0, color.gamma_multiply(0.18));
                    let outline = if selected == Some(reference.clip_idx) {
                        Stroke::new(2.0_f32, visuals.strong_text_color())
                    } else {
                        Stroke::new(1.0_f32, color.gamma_multiply(0.7))
                    };
                    painter.rect_stroke(rect, 3.0, outline);
 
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
                        let waveform_gain = drag
                            .filter(|active| {
                                active.clip_idx == reference.clip_idx
                                    && active.mode == AudioClipDragMode::Volume
                            })
                            .and_then(|_| ui.input(|input| input.pointer.latest_pos()))
                            .and_then(|pointer| {
                                clip_mix_at_pointer(
                                    clip,
                                    reference,
                                    AudioClipDragMode::Volume,
                                    rect,
                                    pointer,
                                    zoom,
                                    fps,
                                )
                                .map(|mix| mix.0)
                            })
                            .unwrap_or(clip.gain);
                        if !bins.is_empty() {
                            let mut mesh = Mesh::default();
                            let column_width = 1.5_f32;
                            let columns = (visible.width() / column_width)
                                .ceil()
                                .clamp(1.0, 4096.0) as usize;
                            for column in 0..columns {
                                let x = visible.left()
                                    + column as f32 * visible.width() / columns as f32;
                                let next_x = visible.left()
                                    + (column + 1) as f32 * visible.width() / columns as f32;
                                let first = bin_at(x).min(bins.len().saturating_sub(1));
                                let last = bin_at(next_x)
                                    .saturating_add(1)
                                    .clamp(first + 1, bins.len());
                                let (low, high) = bins[first..last]
                                    .iter()
                                    .fold((0.0_f32, 0.0_f32), |(l, h), &(min, max)| {
                                        (l.min(min), h.max(max))
                                    });
                                let low = (low * waveform_gain).clamp(-1.0, 1.0);
                                let high = (high * waveform_gain).clamp(-1.0, 1.0);
                                let half = rect.height() * 0.45;
                                mesh.add_colored_rect(
                                    Rect::from_min_max(
                                        pos2(x, rect.center().y - high * half),
                                        pos2(next_x, rect.center().y - low * half + 0.5),
                                    ),
                                    color,
                                );
                            }
                            painter.add(mesh);
                        }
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
            let hovered_clip_idx = response.hover_pos().and_then(|pointer| {
                hits.iter()
                    .rev()
                    .find(|(rect, _, _)| rect.contains(pointer))
                    .map(|(_, reference, _)| reference.clip_idx)
            });
            for (rect, reference, _) in &hits {
                let dragging_mix = drag.is_some_and(|active| {
                    active.clip_idx == reference.clip_idx
                        && matches!(
                            active.mode,
                            AudioClipDragMode::FadeIn
                                | AudioClipDragMode::FadeOut
                                | AudioClipDragMode::Volume
                        )
                });
                if dragging_mix
                    || (selected != Some(reference.clip_idx)
                        && hovered_clip_idx != Some(reference.clip_idx))
                {
                    continue;
                }
                if let Some(&clip) = app.state.project.audio_clips.get(reference.clip_idx) {
                    let visible = rect.intersect(view);
                    paint_clip_mix(
                        &painter.with_clip_rect(visible),
                        *rect,
                        clip,
                        zoom,
                        fps,
                        accent,
                        visuals.strong_text_color(),
                    );
                }
            }
 
            // playhead but like. stolen from the timeline
            let theme = &app.settings.theme;
            look::set_style(theme.timeline_style);
            let playhead_color = theme.playhead.to_color32();
            let frame = app.session.timeline_frame();
            let glide = if app.session.playing || !app.settings.timeline_motion {
                0.0
            } else {
                0.12
            };
            let snapped_or_gliding = ui.ctx().animate_value_with_time(
                Id::new(("audio_playhead_glide", q0rg_id)),
                frame as f32,
                glide,
            );
            let shown = if app.session.playing {
                playhead_position as f32
            } else {
                snapped_or_gliding
            };
            let playhead = origin + (shown + 0.5) * zoom;
            painter.rect_filled(
                Rect::from_x_y_ranges(
                    playhead - zoom * 0.5..=playhead + zoom * 0.5,
                    view.y_range(),
                ),
                0.0,
                playhead_color.gamma_multiply(0.06),
            );
            look::paint_playhead_line(
                &painter,
                playhead,
                (view.top() + RULER, view.bottom()),
                playhead_color,
                app.session.playing.then(|| zoom * 4.0),
            );
 
            // playtime ruler
            let ruler = Rect::from_min_size(view.min, vec2(view.width(), RULER));
            crate::panels::timeline::paint_ruler_background(ui, &painter, ruler, theme);
            let frame_ruler = painter.with_clip_rect(
                view.intersect(Rect::from_min_max(
                    pos2(view.left() + HEADER, ruler.top()),
                    ruler.max,
                )),
            );
            crate::panels::timeline::paint_ruler_ticks(
                &frame_ruler,
                ruler,
                view.left() + HEADER,
                horizontal_scroll,
                zoom,
                frame_count,
                frame_count,
                u32::from(fps),
                frame,
                theme,
            );
 
            // the playhead sits in the center of a frame, so instead of aligning the playhead, 
            // we just make the playhead go above the frame numbers. this is just the rendering order controller thingymajig.
            let beside_names = Rect::from_min_max(pos2(view.left() + HEADER, view.top()), view.max);
            look::paint_playhead_head(
                &painter.with_clip_rect(view.intersect(beside_names)),
                playhead,
                ruler,
                (frame + 1).to_string(),
                playhead_color,
            );
 
            // layer names
            for (row, &layer_id) in layers.iter().enumerate() {
                let top = area.top() + RULER + row as f32 * lane_h;
                let header = Rect::from_min_size(pos2(view.left(), top), vec2(HEADER, lane_h));
                let name = layer_names
                    .iter()
                    .find(|(id, _)| *id == layer_id)
                    .map_or("", |(_, name)| name.as_str());
                let below_ruler = view.intersect(Rect::everything_below(ruler.bottom()));
                let shown = below_ruler.intersect(header);
                let p = painter.with_clip_rect(shown);
                p.rect_filled(header, 0.0, visuals.panel_fill);
                let lock_rect = Rect::from_center_size(
                    pos2(header.right() - 14.0, header.center().y),
                    vec2(18.0, 18.0),
                );
                let edit_id =
                    crate::panels::timeline::layer_name_id(tab_id, q0rg_id, layer_id);
                let mut name_result = None;
                let editing = {
                    let rename = app
                        .session
                        .layer_rename
                        .as_mut()
                        .filter(|rename| {
                            rename.source == LayerRenameSource::AudioTimeline
                                && rename.q0rg_id == q0rg_id
                                && rename.layer_id == layer_id
                        });
                    if let Some(rename) = rename {
                        let t = look::fade(ui.ctx(), edit_id.with("audio_frame"), true, 0.16);
                        let progress = t * t * (3.0 - 2.0 * t);
                        let edit_height = (lane_h - 3.0).min(23.0);
                        let cell = NameCell {
                            id: edit_id,
                            rect: Rect::from_min_max(
                                pos2(header.left() + 6.0, header.center().y - edit_height * 0.5),
                                pos2(
                                    lock_rect.left() - 2.0,
                                    header.center().y + edit_height * 0.5,
                                ),
                            ),
                            font: FontId::proportional(12.0),
                            ink: visuals.text_color(),
                            accent,
                            progress,
                        };
                        if std::mem::take(&mut rename.focus_requested) {
                            ui.scroll_to_rect(cell.rect, None);
                        }
                        name_result = cell.show(ui, Some(&mut rename.draft));
                        true
                    } else {
                        false
                    }
                };
                if !editing {
                    let t = look::fade(ui.ctx(), edit_id.with("audio_frame"), false, 0.16);
                    let progress = t * t * (3.0 - 2.0 * t);
                    let mut text_rect = shown.intersect(header.with_max_x(lock_rect.left()));
                    text_rect.min.x += 3.0 * progress;
                    crate::ui::clipped_label(
                        &p,
                        text_rect,
                        name,
                        FontId::proportional(12.0),
                        visuals.text_color(),
                    );
                }
                if let Some(finish) = name_result {
                    if let Some(rename) = app
                        .session
                        .layer_rename
                        .take()
                        .filter(|rename| {
                            rename.source == LayerRenameSource::AudioTimeline
                                && rename.q0rg_id == q0rg_id
                                && rename.layer_id == layer_id
                        })
                    {
                        ui.memory_mut(|memory| memory.surrender_focus(edit_id));
                        if finish == Finish::Save && !rename.draft.trim().is_empty() {
                            app.queue(Action::RenameLayer(q0rg_id, layer_id, rename.draft));
                        }
                        ui.ctx().request_repaint();
                    }
                }
 
                // steals the timeline's lock
                let locked = app.state.project.layer_is_locked(q0rg_id, layer_id);
                crate::panels::timeline::draw_lock_icon(
                    &p,
                    lock_rect.shrink2(vec2(2.0, 3.0)),
                    ui.ctx()
                        .animate_bool(Id::new(("audio_lock", q0rg_id, layer_id)), locked),
                    visuals.text_color(),
                );
                if shown.contains(lock_rect.center()) {
                    let button = ui
                        .interact(
                            lock_rect,
                            ui.id().with(("audio_lock_button", layer_id)),
                            Sense::click(),
                        )
                        .on_hover_text(if locked { "Unlock layer" } else { "Lock layer" });
                    if button.clicked() {
                        app.queue(if ui.input(|i| i.modifiers.alt) {
                            Action::ToggleOtherLayerLocks(q0rg_id, layer_id)
                        } else {
                            Action::ToggleLayerLock(q0rg_id, layer_id)
                        });
                    }
                }
                if response.double_clicked()
                    && response
                        .interact_pointer_pos()
                        .is_some_and(|pointer| shown.contains(pointer) && !lock_rect.contains(pointer))
                {
                    crate::panels::timeline::begin_layer_rename(
                        app,
                        ui.ctx(),
                        q0rg_id,
                        layer_id,
                        LayerRenameSource::AudioTimeline,
                    );
                }
            }
            painter.rect_filled(
                Rect::from_min_size(view.min, vec2(HEADER, RULER)),
                0.0,
                visuals.panel_fill,
            );
 
            // drag and drop sound from library
            let sound = response
                .dnd_hover_payload::<LibraryDragPayload>()
                .filter(|payload| {
                    // lets sounds cross projects
                    app.project_for_document_tab(payload.source_tab_id)
                        .is_some_and(|project| {
                            crate::audio::library_item_is_audio_only(project, payload.item)
                        })
                });
            if let (Some(_), Some(pointer)) = (sound, ui.input(|i| i.pointer.interact_pos())) {
                if pointer.x >= view.left() + HEADER && !layers.is_empty() {
                    let row = ((pointer.y - area.top() - RULER) / lane_h).max(0.0) as usize;
                    let row = row.min(layers.len() - 1);
                    let frame = ((pointer.x - origin) / zoom).max(0.0) as u32;
                    let frame = frame.min(frame_count.saturating_sub(1));
                    let lane = Rect::from_min_size(
                        pos2(view.left() + HEADER, area.top() + RULER + row as f32 * lane_h),
                        vec2(view.width() - HEADER, lane_h),
                    );
                    let locked = app.state.project.layer_is_locked(q0rg_id, layers[row]);
                    if locked {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::NoDrop);
                    } else {
                        painter.rect_filled(lane, 0.0, accent.gamma_multiply(0.1));
                        painter.vline(x_of(frame), lane.y_range(), Stroke::new(2.0_f32, accent));
                    }
                    if let Some(payload) = response.dnd_release_payload::<LibraryDragPayload>() {
                        if locked {
                            app.session.status =
                                "can't add a sound there: the layer is locked".to_string();
                        } else {
                            app.queue(Action::PlaceLibraryDragOnTimeline(
                                *payload,
                                layers[row],
                                frame,
                            ));
                        }
                    }
                }
            }
 
            // move or trim clip function
            let frame_at = |x: f32| ((x - origin) / zoom).max(0.0);
            let clip_at = |p: egui::Pos2| {
                if p.x < view.left() + HEADER || p.y < view.top() + RULER {
                    return None;
                }
                let (rect, clip, clip_data) =
                    hits.iter().rev().find(|(rect, _, _)| rect.contains(p))?;
                let has_mix_controls =
                    selected == Some(clip.clip_idx) || hovered_clip_idx == Some(clip.clip_idx);
                if has_mix_controls {
                    let (fade_in_tag, fade_out_tag) = fade_tags(*rect, *clip_data, zoom, fps);
                    if fade_in_tag.expand(2.0).contains(p) {
                        return Some((*clip, AudioClipDragMode::FadeIn));
                    }
                    if fade_out_tag.expand(2.0).contains(p) {
                        return Some((*clip, AudioClipDragMode::FadeOut));
                    }
                    if (p.y - volume_line_y(*rect, clip_data.gain)).abs() <= VOLUME_HIT_SLOP {
                        return Some((*clip, AudioClipDragMode::Volume));
                    }
                }
                let edge = EDGE.min(rect.width() * 0.3);
                let mode = if p.x - rect.left() <= edge {
                    AudioClipDragMode::TrimStart
                } else if rect.right() - p.x <= edge {
                    AudioClipDragMode::TrimEnd
                } else {
                    AudioClipDragMode::Move
                };
                Some((*clip, mode))
            };
            let is_locked = |app: &EditorApp, clip_idx: usize| {
                app.state
                    .project
                    .audio_clips
                    .get(clip_idx)
                    .is_some_and(|c| app.state.project.layer_is_locked(q0rg_id, c.layer_id))
            };
            if drag.is_none() {
                if let Some((clip, mode)) = response.hover_pos().and_then(clip_at) {
                    ui.ctx().set_cursor_icon(match mode {
                        _ if is_locked(app, clip.clip_idx) => egui::CursorIcon::NotAllowed,
                        AudioClipDragMode::Move => egui::CursorIcon::Grab,
                        AudioClipDragMode::Volume => egui::CursorIcon::ResizeVertical,
                        _ => egui::CursorIcon::ResizeHorizontal,
                    });
                }
                if response.drag_started_by(egui::PointerButton::Primary) {
                    if let Some(press) = ui.input(|i| i.pointer.press_origin()) {
                        drag = clip_at(press).map(|(clip, mode)| AudioClipDrag {
                            q0rg_id,
                            clip_idx: clip.clip_idx,
                            mode,
                            grab: (frame_at(press.x) as u32).saturating_sub(clip.start_frame),
                        });
                        if drag.is_some_and(|d| is_locked(app, d.clip_idx)) {
                            drag = None;
                            app.session.status =
                                "can't move that sound: the layer is locked".to_string();
                        }
                    }
                }
            }
            // Remember the hovered clip, so Backspace knows what to delete.
            let hovered = if drag.is_none() && !ui.input(|i| i.pointer.primary_down()) {
                response.hover_pos().and_then(clip_at)
            } else {
                None
            };
            ui.data_mut(|d| match hovered {
                Some((clip, _)) => d.insert_temp(hover_id(), clip.clip_idx),
                None => d.remove::<usize>(hover_id()),
            });
            let dragging_clip = drag.is_some();
            if let Some(current) = drag.filter(|d| d.q0rg_id == q0rg_id) {
                let clip = crate::audio::audio_clip_ref(&app.state.project, current.clip_idx);
                let source = app.state.project.audio_clips.get(current.clip_idx).copied();
                let pointer = ui.input(|i| i.pointer.latest_pos());
                if let (Some(clip), Some(source), Some(pointer)) = (clip, source, pointer) {
                    if matches!(
                        current.mode,
                        AudioClipDragMode::FadeIn
                            | AudioClipDragMode::FadeOut
                            | AudioClipDragMode::Volume
                    ) {
                        if let Some((rect, reference, _)) = hits
                            .iter()
                            .find(|(_, reference, _)| reference.clip_idx == current.clip_idx)
                        {
                            if let Some((gain, fade_in_ms, fade_out_ms)) = clip_mix_at_pointer(
                                source,
                                *reference,
                                current.mode,
                                *rect,
                                pointer,
                                zoom,
                                fps,
                            ) {
                                let preview_clip = q0s_format::v2::AudioClip {
                                    gain,
                                    fade_in_ms,
                                    fade_out_ms,
                                    ..source
                                };
                                paint_clip_mix(
                                    &painter.with_clip_rect(rect.intersect(view)),
                                    *rect,
                                    preview_clip,
                                    zoom,
                                    fps,
                                    accent,
                                    visuals.strong_text_color(),
                                );
                                ui.ctx().set_cursor_icon(match current.mode {
                                    AudioClipDragMode::Volume => egui::CursorIcon::ResizeVertical,
                                    _ => egui::CursorIcon::ResizeHorizontal,
                                });
                                if response.drag_stopped_by(egui::PointerButton::Primary) {
                                    app.queue(Action::EditAudioClipMix(
                                        current.clip_idx,
                                        gain,
                                        fade_in_ms,
                                        fade_out_ms,
                                    ));
                                    select_clip(
                                        app,
                                        ui.ctx(),
                                        current.clip_idx,
                                        source.layer_id,
                                        source.start_frame,
                                    );
                                }
                            }
                        }
                    } else {
                        let boundary = frame_at(pointer.x).round() as u32;
                        let (layer_id, start, end) = match current.mode {
                            AudioClipDragMode::Move => {
                                let row =
                                    ((pointer.y - area.top() - RULER) / lane_h).max(0.0) as usize;
                                let layer_id = layers
                                    .get(row.min(layers.len().saturating_sub(1)))
                                    .copied()
                                    .unwrap_or(source.layer_id);
                                let start =
                                    (frame_at(pointer.x) as u32).saturating_sub(current.grab);
                                let length = clip.end_frame_exclusive - clip.start_frame;
                                (layer_id, start, start.saturating_add(length))
                            }
                            AudioClipDragMode::TrimStart => (
                                source.layer_id,
                                boundary.min(clip.end_frame_exclusive.saturating_sub(1)),
                                clip.end_frame_exclusive,
                            ),
                            AudioClipDragMode::TrimEnd => (
                                source.layer_id,
                                clip.start_frame,
                                boundary.max(clip.start_frame + 1),
                            ),
                            AudioClipDragMode::FadeIn
                            | AudioClipDragMode::FadeOut
                            | AudioClipDragMode::Volume => unreachable!(),
                        };
                        ui.ctx().set_cursor_icon(match current.mode {
                            AudioClipDragMode::Move => egui::CursorIcon::Grabbing,
                            _ => egui::CursorIcon::ResizeHorizontal,
                        });
                        if let Some(row) = layers.iter().position(|&id| id == layer_id) {
                            let y = area.top() + RULER + row as f32 * lane_h;
                            let preview = Rect::from_min_max(
                                pos2(x_of(start), y),
                                pos2(x_of(end), y + lane_h),
                            )
                            .shrink(1.5);
                            painter.rect_filled(preview, 3.0, accent.gamma_multiply(0.25));
                            painter.rect_stroke(preview, 3.0, Stroke::new(1.5_f32, accent));
                        }
                        if response.drag_stopped_by(egui::PointerButton::Primary) {
                            app.queue(Action::EditAudioClip(
                                current.clip_idx,
                                layer_id,
                                start,
                                end,
                            ));
                            if !app.state.project.layer_is_locked(q0rg_id, layer_id) {
                                select_clip(app, ui.ctx(), current.clip_idx, layer_id, start);
                            }
                        }
                    }
                }
            }
            if !ui.input(|i| i.pointer.primary_down()) {
                drag = None;
            }
            ui.data_mut(|d| match drag {
                Some(drag) => d.insert_temp(drag_id, drag),
                None => d.remove::<AudioClipDrag>(drag_id),
            });
 
            // steals the timeline's lane resizing
            for row in 0..layers.len() {
                let y = area.top() + RULER + (row + 1) as f32 * lane_h;
                if y < view.top() + RULER {
                    continue;
                }
                let edge = Rect::from_x_y_ranges(view.left()..=view.left() + HEADER, y - 3.0..=y + 3.0);
                let handle = ui
                    .interact(edge, ui.id().with(("audio_lane_edge", row)), Sense::click_and_drag())
                    .on_hover_cursor(egui::CursorIcon::ResizeVertical);
                if handle.dragged() {
                    let height = (lane_h + handle.drag_delta().y).clamp(24.0, 160.0);
                    ui.data_mut(|d| d.insert_temp(lane_id, height));
                }
                if handle.double_clicked() {
                    ui.data_mut(|d| d.insert_temp(lane_id, DEFAULT_LANE));
                }
            }
 
            // clicking in the timeline of the audio editor drags the playhead
            // clicking a clip selects the cell it starts on, like the timeline does
            let clicked_clip = response
                .interact_pointer_pos()
                .filter(|_| response.clicked())
                .and_then(clip_at);
            if let Some((clip, _)) = clicked_clip {
                let source = app.state.project.audio_clips.get(clip.clip_idx).copied();
                if let Some(source) = source {
                    select_clip(app, ui.ctx(), clip.clip_idx, source.layer_id, source.start_frame);
                    app.go_to_frame(source.start_frame);
                }
            }
            // Dragging past either edge advances the playhead while the view follows it.
            let left_edge = view.left() + HEADER;
            let right_edge = left_edge + frame_view_width;
            let pressed_on_frames = ui
                .input(|input| input.pointer.press_origin())
                .is_some_and(|press| press.x >= left_edge);
            let carry_id = Id::new("audio_scrub_edge_carry");
            let mut carry = 0.0_f32;
            if !dragging_clip
                && clicked_clip.is_none()
                && (response.clicked()
                    || (pressed_on_frames && response.dragged_by(egui::PointerButton::Primary)))
            {
                if let Some(pointer) = response
                    .interact_pointer_pos()
                    .filter(|pointer| response.dragged() || pointer.x >= left_edge)
                {
                    let past = if pointer.x < left_edge {
                        pointer.x - left_edge
                    } else if pointer.x > right_edge {
                        pointer.x - right_edge
                    } else {
                        0.0
                    };
                    if past == 0.0 || !response.dragged() {
                        app.go_to_frame(((pointer.x - origin) / zoom).max(0.0) as u32);
                    } else {
                        let dt = ui.input(|input| input.unstable_dt).clamp(0.0, 0.1);
                        carry = ui
                            .data(|data| data.get_temp::<f32>(carry_id))
                            .unwrap_or(0.0)
                            + crate::panels::timeline::edge_scrub_rate(past.abs()) * dt;
                        let steps = carry.floor();
                        carry -= steps;
                        let steps = steps as u32;
                        let playhead = app.session.timeline_frame();
                        let scroll = horizontal_scroll as f32;
                        let last = frame_count.saturating_sub(1);
                        let next = if past < 0.0 {
                            let edge = (scroll / zoom).ceil() as u32;
                            playhead.min(edge).saturating_sub(steps)
                        } else {
                            let edge = ((scroll + frame_view_width) / zoom).floor() as u32;
                            playhead
                                .max(edge.saturating_sub(1))
                                .saturating_add(steps)
                                .min(last)
                        };
                        app.go_to_frame(next);
                        ui.ctx().request_repaint();
                    }
                }
            }
            ui.data_mut(|data| data.insert_temp(carry_id, carry));
        });
}
 
/// steals the timeline's animation controls
fn transport(app: &mut EditorApp, ui: &mut Ui, frame_count: u32) {
    let hint = |app: &EditorApp, command, label| app.settings.hotkeys.hint(command, label);
    let label = hint(app, ShortcutCommand::FirstFrame, "First frame");
    if icon_button(ui, Icon::First, &label).clicked() {
        app.queue(Action::FirstFrame);
    }
    let label = hint(app, ShortcutCommand::PreviousFrame, "Previous frame");
    if icon_button(ui, Icon::Previous, &label).clicked() {
        app.queue(Action::PreviousFrame);
    }
    let playing = app.session.playing;
    let (icon, name) = if playing {
        (Icon::Pause, "Pause")
    } else {
        (Icon::Play, "Play")
    };
    let label = hint(app, ShortcutCommand::PlaybackToggle, name);
    if icon_toggle(ui, icon, &label, playing).clicked() {
        app.queue(Action::TogglePlay);
    }
    let label = hint(app, ShortcutCommand::NextFrame, "Next frame");
    if icon_button(ui, Icon::Next, &label).clicked() {
        app.queue(Action::NextFrame);
    }
    let label = hint(app, ShortcutCommand::LastFrame, "Last frame");
    if icon_button(ui, Icon::Last, &label).clicked() {
        app.queue(Action::LastFrame);
    }
    let mut frame = app.session.timeline_frame() + 1;
    if ui
        .add(
            egui::DragValue::new(&mut frame)
                .clamp_range(1..=frame_count.max(1))
                .prefix("frame ")
                .speed(0.25),
        )
        .on_hover_text("Current frame; drag or type a frame number")
        .changed()
    {
        app.go_to_frame(frame - 1);
    }
}

fn hover_id() -> Id {Id::new("audio_timeline_hovered_clip")}
fn selected_id() -> Id {Id::new("audio_timeline_selected_clip")}
fn drawn_id() -> Id {Id::new("audio_timeline_drawn")}
// state definitions

fn select_clip(app: &mut EditorApp, ctx: &egui::Context, clip_idx: usize, layer_id: u16, start: u32) {
    let session = &mut app.session;
    session.selection = Selection::None;
    session.timeline_layer_selection = None;
    session.timeline_cell_selection = None;
    session.camera_timeline_selection = None;
    session.camera_track_selected = false;
    session.timeline_selection = Some(TimelineSelection::single(layer_id, start));
    session.current_layer_id = layer_id;
    let key = (session.current_q0rg_id, layer_id, start, clip_idx);
    ctx.data_mut(|d| {
        d.insert_temp(selected_id(), key);
        // Tells Properties which one to show where sounds overlap.
        d.insert_temp(Id::new("audio_clip_pick_request"), clip_idx);
    });
}
 
/// selected clips bring the playhead to the first frame of the clip
fn selected_clip(app: &EditorApp, ctx: &egui::Context) -> Option<usize> {
    let (q0rg_id, layer_id, start, clip_idx) =
        ctx.data(|d| d.get_temp::<(u16, u16, u32, usize)>(selected_id()))?;
    let session = &app.session;
    let clip = app.state.project.audio_clips.get(clip_idx)?;
    (session.current_q0rg_id == q0rg_id
        && matches!(session.selection, Selection::None)
        && session.timeline_layer_selection.is_none()
        && !session.camera_track_selected
        && session.timeline_selection == Some(TimelineSelection::single(layer_id, start))
        && (clip.q0rg_id, clip.layer_id, clip.start_frame) == (q0rg_id, layer_id, start))
    .then_some(clip_idx)
}
 
/// stops deletion if in a text field
pub(crate) fn delete_hovered_clip(app: &mut EditorApp, ctx: &egui::Context) {
    if ctx.wants_keyboard_input() {
        return;
    }
    // only while this panel is on screen
    let drawn = ctx.data(|d| d.get_temp::<u64>(drawn_id()));
    if !drawn.is_some_and(|stamp| ctx.frame_nr() <= stamp + 1) {
        return;
    }
    let hovered = ctx.data(|d| d.get_temp::<usize>(hover_id()));
    let Some(clip_idx) = selected_clip(app, ctx).or(hovered) else {
        return; // "Hey Steve, is this clip selected?" "IS THE CLIP SELECTED?" *family_feud_buzzer.mp3* "Alright, kill it then."
    };
    let pressed = ctx.input_mut(|input| {
        super::menu::consume_shortcut(
            input,
            &app.settings.hotkeys,
            ShortcutCommand::Delete, // hotkey reusing my beloved <3
            false,
            false,
        )
    });
    if !pressed || ctx.input(|i| i.pointer.primary_down()) {
        return; // doesnt delete while dragging a clip
    }
    ctx.data_mut(|d| {
        d.remove::<usize>(hover_id());
        d.remove::<(u16, u16, u32, usize)>(selected_id()); // men in black reference?
        // this just makes it forget the last selected or hovered clip if it is deleted
    });
    app.remove_audio_clip(clip_idx); //and then kills it from the project (not library)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playhead_follow_scroll_keeps_frame_visible_at_both_edges() {
        assert_eq!(follow_frame_scroll(0.0, 20.0, 10.0, 100.0, 900.0), 110.0);
        assert_eq!(follow_frame_scroll(200.0, 5.0, 10.0, 100.0, 900.0), 50.0);
        assert_eq!(follow_frame_scroll(100.0, 15.0, 10.0, 100.0, 900.0), 100.0);
        assert_eq!(follow_frame_scroll(10.0, 10.25, 10.0, 100.0, 900.0), 12.5);
        assert_eq!(follow_frame_scroll(890.0, 99.0, 10.0, 100.0, 900.0), 900.0);
    }

    #[test]
    fn playback_playhead_predicts_fractional_frames_between_ticks() {
        assert_eq!(
            playback_playhead_position(10, 20, std::time::Duration::from_millis(25)),
            10.5
        );
        assert_eq!(
            playback_playhead_position(10, 20, std::time::Duration::from_millis(100)),
            11.0
        );
    }

    #[test]
    fn fade_handles_map_horizontal_drag_to_duration() {
        let clip = q0s_format::v2::AudioClip {
            gain: 1.0,
            ..Default::default()
        };
        let reference = crate::audio::AudioClipRef {
            clip_idx: 0,
            asset_id: 1,
            start_frame: 10,
            end_frame_exclusive: 58,
        };
        let rect = Rect::from_min_max(pos2(80.0, 0.0), pos2(464.0, 40.0));

        assert_eq!(
            clip_mix_at_pointer(
                clip,
                reference,
                AudioClipDragMode::FadeIn,
                rect,
                pos2(272.0, 0.0),
                8.0,
                24,
            ),
            Some((1.0, 1_000, 0)),
        );
        assert_eq!(
            clip_mix_at_pointer(
                clip,
                reference,
                AudioClipDragMode::FadeOut,
                rect,
                pos2(272.0, 0.0),
                8.0,
                24,
            ),
            Some((1.0, 0, 1_000)),
        );

        let clip = q0s_format::v2::AudioClip {
            fade_in_ms: 1_000,
            fade_out_ms: 500,
            ..clip
        };
        let (fade_in_tag, fade_out_tag) = fade_tags(rect, clip, 8.0, 24);
        assert_eq!(fade_in_tag.center().x, 272.0);
        assert_eq!(fade_out_tag.center().x, 368.0);
    }

    #[test]
    fn clip_property_representations() {
        let clip = q0s_format::v2::AudioClip {
            gain: 1.0,
            ..Default::default()
        };
        let reference = crate::audio::AudioClipRef {
            clip_idx: 0,
            asset_id: 1,
            start_frame: 0,
            end_frame_exclusive: 10,
        };
        let rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(100.0, 40.0));

        for (y, expected) in [(0.0, 4.0), (20.0, 1.0), (40.0, 0.0)] {
            let (gain, _, _) = clip_mix_at_pointer(
                clip,
                reference,
                AudioClipDragMode::Volume,
                rect,
                pos2(50.0, y),
                8.0,
                24,
            )
            .unwrap();
            assert!((gain - expected).abs() < f32::EPSILON);
        }
    }
}
 