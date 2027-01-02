use super::super::controls::{self as c, Mark, Rail, Track};
use crate::ui::Icon;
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
    c::header(ui, Mark::Sound, &name);
    ui.label(
        egui::RichText::new(format!(
            "{source_seconds:.2} s · {} Hz · {}",
            header.spec.audio_sample_rate,
            match header.spec.audio_channels {
                1 => "Mono".to_owned(),
                2 => "Stereo".to_owned(),
                n => format!("{n} ch"),
            }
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
    clip_controls(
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
        if c::action(ui, Mark::Icon(Icon::Play), "Play clip").clicked() {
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
        }
    });
    if remove_clip {
        app.remove_audio_clip(reference.clip_idx);
        return true;
    }
    c::note(
        ui,
        "Clips can overlap on the same layer. Playback ends with the layer.",
    );
    if clip != original && !locked {
        if c::first_change(ui) {
            app.history
                .snapshot_with_session(&app.state.project, &app.session);
        }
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
    frame: u32,
) -> Option<AudioClipRef> {
    let clips = crate::audio::audio_clips_at_frame(&app.state.project, q0rg_id, layer_id, frame);
    if clips.is_empty() {
        return None;
    }
    let picker_id = ui.id().with(("audio_clip_picker", q0rg_id, layer_id));
    let mut picked = ui.data(|data| data.get_temp::<usize>(picker_id));
        // this is a request by the audio timeline to recieve a clip from the main timeline, so it isnt two copies of the same clip
    let request = egui::Id::new("audio_clip_pick_request");
    if let Some(idx) = ui.data_mut(|data| data.remove_temp::<usize>(request)) {
        picked = Some(idx);
    }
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
    timeline_length: u32,
    fps: u16,
    locked: bool,
) {
    ui.add_enabled_ui(!locked, |ui| {
        c::row(ui, "Timeline", |ui| {
            ui.label(format!(
                "{}–{} · {:.2}s",
                clip.start_frame + 1,
                reference.end_frame_exclusive,
                f64::from(reference.end_frame_exclusive - clip.start_frame) / f64::from(fps.max(1))
            ));
        });
        let mut seconds = clip.source_offset_samples as f64 / 48_000.;
        let start = c::row(ui, "Source start", |ui| {
            c::number(
                ui,
                egui::DragValue::new(&mut seconds)
                    .speed(0.01)
                    .suffix(" s")
                    .clamp_range(0.0..=(source_seconds - 1.0 / 48_000.0).max(0.)),
            )
        });
        if start.changed() {
            clip.source_offset_samples = (seconds * 48_000.).round() as u64;
        }
        let mut full = clip.duration_frames.is_none();
        if c::switch(ui, "Full source", &mut full).changed() {
            clip.duration_frames =
                (!full).then_some(reference.end_frame_exclusive - clip.start_frame);
        }
        if let Some(frames) = clip.duration_frames.as_mut() {
            c::row(ui, "Length", |ui| {
                c::number(
                    ui,
                    egui::DragValue::new(frames)
                        .suffix(" frames")
                        .clamp_range(1..=timeline_length.saturating_sub(clip.start_frame).max(1)),
                )
            });
        }
        c::header(ui, Mark::Sound, "Mix");
        let mut percent = clip.gain * 100.;
        let volume = ui.add(
            Rail::new("Volume", &mut percent, 0.0..=400.0)
                .track(Track::Steps)
                .suffix("%"),
        );
        if volume.changed() {
            clip.gain = percent / 100.;
        }
        ui.add(Rail::new("Balance", &mut clip.pan, -1.0..=1.0).track(Track::Balance))
            .on_hover_text("Left −1 · centre 0 · right +1");
        for (label, value, track) in [
            ("Fade in", &mut clip.fade_in_ms, Track::Size),
            ("Fade out", &mut clip.fade_out_ms, Track::Taper),
        ] {
            ui.add(
                Rail::new(label, value, 0..=60_000)
                    .curved()
                    .track(track)
                    .speed(10.)
                    .suffix(" ms"),
            );
        }
        c::switch(ui, "Mute", &mut clip.muted);
    });
}
