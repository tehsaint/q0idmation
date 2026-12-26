use egui::Ui;
use q0s_format::v2::{Asset, AudioClip};

use crate::app::{Action, EditorApp};
use crate::audio::AudioClipRef;

pub(super) fn render(app: &mut EditorApp, ui: &mut Ui) -> bool {
    let Some(selection) = app.session.timeline_selection else {
        return false;
    };
    let q0rg_id = app.session.current_q0rg_id;
    let layer_id = selection.focus_layer_id;
    let frame = selection.focus_frame;
    let Some(reference) = pick_clip(app, ui, q0rg_id, layer_id, frame) else {
        return false;
    };
    let Some(header) = app
        .state
        .project
        .assets
        .iter()
        .find(|a| a.id() == reference.asset_id)
        .and_then(|a| match a {
            Asset::Q0v(media) => q0video::q0v::probe_header(&media.bytes).ok(),
            _ => None,
        })
    else {
        return false;
    };
    let original = app.state.project.audio_clips[reference.clip_idx];
    let mut clip = original;
    let name = app
        .state
        .project
        .asset_names
        .get(&clip.asset_id)
        .cloned()
        .unwrap_or_else(|| format!("Audio {}", clip.asset_id));
    let source_seconds =
        header.audio_samples_per_channel as f64 / f64::from(header.spec.audio_sample_rate.max(1));
    crate::ui::section_header(ui, &name);
    ui.label(
        egui::RichText::new(format!(
            "{source_seconds:.2}s · {} Hz · {} channels",
            header.spec.audio_sample_rate, header.spec.audio_channels
        ))
        .small()
        .color(app.settings.theme.text_dim.to_color32()),
    );
    ui.add_space(6.0);
    let locked = app.state.project.layer_is_locked(q0rg_id, layer_id);
    let timeline_length = app
        .state
        .project
        .q0rgs
        .iter()
        .find(|q| q.q0rg_id == q0rg_id)
        .map(|q| q.frame_count)
        .unwrap_or(1);
    let mut snapshot = clip_controls(
        ui,
        &mut clip,
        reference,
        source_seconds,
        timeline_length,
        app.state.project.meta.fps,
        locked,
    );
    ui.add_space(6.0);
    let mut keyframe_action = None;
    let mut remove_clip = false;
    ui.horizontal_wrapped(|ui| {
        if ui.button("Play clip").clicked() {
            app.session.current_layer_id = layer_id;
            app.session
                .set_timeline_frame(clip.start_frame, timeline_length);
            app.session.timeline_selection = Some(crate::state::TimelineSelection::single(
                layer_id,
                clip.start_frame,
            ));
            if app.session.playing {
                let _ = app.refresh_audio_playback();
            } else {
                app.queue(Action::TogglePlay);
            }
        }
        if ui
            .add_enabled(
                !locked && frame > clip.start_frame,
                egui::Button::new("Split here"),
            )
            .on_hover_text(
                "Split into two clips, preserving the position in the source recording (F6)",
            )
            .clicked()
        {
            keyframe_action = Some(true);
            return;
        }
        if ui
            .add_enabled(!locked, egui::Button::new("Stop here"))
            .on_hover_text("Stop audio at a blank keyframe (F7)")
            .clicked()
        {
            keyframe_action = Some(false);
            return;
        }
        if ui
            .add_enabled(!locked, egui::Button::new("Remove clip"))
            .clicked()
        {
            remove_clip = true;
            return;
        }
        if ui
            .add_enabled(!locked, egui::Button::new("Reset audio settings"))
            .clicked()
        {
            clip = q0s_format::v2::AudioClip {
                gain: 1.0,
                source_offset_samples: original.source_offset_samples,
                duration_frames: original.duration_frames,
                ..original
            };
            clip.pan = 0.0;
            clip.fade_in_ms = 0;
            clip.fade_out_ms = 0;
            clip.muted = false;
            snapshot = true;
        }
    });
    if remove_clip {
        app.remove_audio_clip(reference.clip_idx);
        return true;
    }
    ui.label(
        egui::RichText::new(
            "Plays as far as this layer's timeline runs. Sounds can overlap and share layers with artwork.",
        )
        .small()
        .color(app.settings.theme.text_dim.to_color32()),
    );
    if snapshot {
        app.history
            .snapshot_with_session(&app.state.project, &app.session);
    }
    if clip != original && !locked {
        app.state.project.audio_clips[reference.clip_idx] = clip;
        app.state.mark_dirty();
        if app.session.playing {
            let _ = app.refresh_audio_playback();
        }
    }
    if let Some(continue_audio) = keyframe_action {
        app.audio_keyframe_clip_at(reference.clip_idx, frame, continue_audio);
    }
    true
}

fn pick_clip(
    app: &EditorApp,
    ui: &mut Ui,
    q0rg_id: u16,
    layer_id: u16,
    frame: u16,
) -> Option<AudioClipRef> {
    let clips = crate::audio::audio_clips_at_frame(&app.state.project, q0rg_id, layer_id, frame);
    if clips.is_empty() {
        return None;
    }
    let picker_id = ui.id().with(("audio_clip_picker", q0rg_id, layer_id));
    let mut picked = ui.data(|data| data.get_temp::<usize>(picker_id));
    if !picked.is_some_and(|idx| clips.iter().any(|c| c.clip_idx == idx)) {
        picked = clips.last().map(|c| c.clip_idx);
    }
    if clips.len() > 1 {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new(format!("{} sounds here:", clips.len()))
                    .small()
                    .color(app.settings.theme.text_dim.to_color32()),
            );
            for (slot, entry) in clips.iter().enumerate() {
                let label = app
                    .state
                    .project
                    .asset_names
                    .get(&entry.asset_id)
                    .cloned()
                    .unwrap_or_else(|| format!("Audio {}", entry.asset_id));
                let active = picked == Some(entry.clip_idx);
                if ui
                    .selectable_label(active, format!("{}. {label}", slot + 1))
                    .clicked()
                {
                    picked = Some(entry.clip_idx);
                }
            }
        });
        ui.add_space(4.0);
    }
    let reference = picked
        .and_then(|idx| clips.iter().copied().find(|c| c.clip_idx == idx))
        .or_else(|| clips.last().copied())?;
    ui.data_mut(|data| data.insert_temp(picker_id, reference.clip_idx));
    Some(reference)
}

fn clip_controls(
    ui: &mut Ui,
    clip: &mut AudioClip,
    reference: AudioClipRef,
    source_seconds: f64,
    timeline_length: u16,
    fps: u16,
    locked: bool,
) -> bool {
    let mut snapshot = false;
    ui.add_enabled_ui(!locked, |ui| {
        egui::Grid::new("audio_clip_properties")
            .num_columns(2)
            .spacing([10.0, 7.0])
            .show(ui, |ui| {
                ui.label("Timeline");
                ui.label(format!(
                    "{}–{} · {:.2}s",
                    clip.start_frame + 1,
                    reference.end_frame_exclusive,
                    f64::from(reference.end_frame_exclusive - clip.start_frame)
                        / f64::from(fps.max(1))
                ));
                ui.end_row();
                ui.label("Source start");
                let mut seconds = clip.source_offset_samples as f64 / 48_000.0;
                let response = ui.add(
                    egui::DragValue::new(&mut seconds)
                        .speed(0.01)
                        .suffix(" s")
                        .clamp_range(0.0..=(source_seconds - 1.0 / 48_000.0).max(0.0)),
                );
                snapshot |= response.drag_started() || response.gained_focus();
                if response.changed() {
                    clip.source_offset_samples = (seconds * 48_000.0).round() as u64;
                }
                ui.end_row();
                ui.label("Length");
                ui.horizontal(|ui| {
                    let mut full = clip.duration_frames.is_none();
                    let response = crate::ui::switch(ui, &mut full, "Full source");
                    snapshot |= response.changed();
                    if response.changed() {
                        clip.duration_frames = if full {
                            None
                        } else {
                            Some(reference.end_frame_exclusive - clip.start_frame)
                        };
                    }
                    if let Some(mut frames) = clip.duration_frames {
                        let response = ui.add(
                            egui::DragValue::new(&mut frames)
                                .suffix(" frames")
                                .clamp_range(
                                    1..=timeline_length.saturating_sub(clip.start_frame).max(1),
                                ),
                        );
                        snapshot |= response.drag_started() || response.gained_focus();
                        if response.changed() {
                            clip.duration_frames = Some(frames);
                        }
                    }
                });
                ui.end_row();
                ui.label("Volume");
                let mut percent = clip.gain * 100.0;
                let response = ui.add(egui::Slider::new(&mut percent, 0.0..=400.0).suffix("%"));
                snapshot |= response.drag_started() || response.gained_focus();
                if response.changed() {
                    clip.gain = percent / 100.0;
                }
                ui.end_row();
                ui.label("Balance");
                let response = ui.add(egui::Slider::new(&mut clip.pan, -1.0..=1.0).text("L / R"));
                snapshot |= response.drag_started() || response.gained_focus();
                ui.end_row();
                for (label, value) in [
                    ("Fade in", &mut clip.fade_in_ms),
                    ("Fade out", &mut clip.fade_out_ms),
                ] {
                    ui.label(label);
                    let response = ui.add(
                        egui::DragValue::new(value)
                            .speed(10.0)
                            .suffix(" ms")
                            .clamp_range(0..=60_000),
                    );
                    snapshot |= response.drag_started() || response.gained_focus();
                    ui.end_row();
                }
                ui.label("Mute");
                snapshot |= crate::ui::switch(ui, &mut clip.muted, "").changed();
                ui.end_row();
            });
    });
    snapshot
}
