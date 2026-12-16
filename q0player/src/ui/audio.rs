//! Shared timeline and one-shot sound output for q0player and QIR.
use std::{collections::VecDeque, sync::Arc, time::Duration};

use q0s_format::v2::Asset;
use q0video::q0v::Q0vFile;
use rodio::{OutputStream, OutputStreamHandle, Sink, Source};

use crate::Player;

#[derive(Clone)]
struct PlayerAudioSource {
    timeline: crate::PlayerAudioTimeline,
    sample_frame: u64,
    channel: u16,
}

impl PlayerAudioSource {
    fn new(timeline: crate::PlayerAudioTimeline) -> Self {
        let sample_frame = timeline.start_sample_frame;
        Self {
            timeline,
            sample_frame,
            channel: 0,
        }
    }
}

impl Iterator for PlayerAudioSource {
    type Item = f32;

    fn next(&mut self) -> Option<Self::Item> {
        if self.sample_frame >= self.timeline.total_sample_frames {
            return None;
        }
        let sample = crate::sample_audio_timeline(&self.timeline, self.sample_frame, self.channel);
        self.channel += 1;
        if self.channel >= crate::PLAYER_AUDIO_CHANNELS {
            self.channel = 0;
            self.sample_frame += 1;
        }
        Some(sample)
    }
}

impl Source for PlayerAudioSource {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> u16 {
        crate::PLAYER_AUDIO_CHANNELS
    }

    fn sample_rate(&self) -> u32 {
        crate::PLAYER_AUDIO_SAMPLE_RATE
    }

    fn total_duration(&self) -> Option<Duration> {
        let remaining = self
            .timeline
            .total_sample_frames
            .saturating_sub(self.sample_frame);
        Some(Duration::from_secs_f64(
            remaining as f64 / f64::from(crate::PLAYER_AUDIO_SAMPLE_RATE),
        ))
    }
}

pub(super) struct TimelineAudioPlayback {
    _stream: OutputStream,
    handle: OutputStreamHandle,
    sink: Option<Sink>,
    sounds: Sounds,
    voices: VecDeque<Sink>,
}

impl TimelineAudioPlayback {
    pub(super) fn set_gain(&self, gain: f32) {
        for sink in self.sink.iter().chain(self.voices.iter()) {
            sink.set_volume(gain);
        }
    }

    pub(super) fn clear_voices(&mut self) {
        self.voices.clear();
    }

    pub(super) fn new() -> Result<Self, String> {
        let (stream, handle) = OutputStream::try_default()
            .map_err(|error| format!("open default audio output: {error}"))?;
        Ok(Self {
            _stream: stream,
            handle,
            sink: None,
            sounds: Sounds::default(),
            voices: VecDeque::new(),
        })
    }

    pub(super) fn sync(&mut self, player: &Player) -> Result<(), String> {
        if let Some(sink) = self.sink.take() {
            sink.stop();
        }
        let Some(audio) = player.audio_timeline() else {
            return Ok(());
        };
        let sink = Sink::try_new(&self.handle)
            .map_err(|error| format!("create timeline audio sink: {error}"))?;
        if audio.start_sample_frame < audio.total_sample_frames {
            sink.append(PlayerAudioSource::new(audio.clone()));
        }
        if player.is_loop_enabled() && audio.total_sample_frames > 0 {
            let mut loop_audio = audio;
            loop_audio.start_sample_frame = 0;
            sink.append(PlayerAudioSource::new(loop_audio).repeat_infinite());
        }
        if !player.is_playing() {
            sink.pause();
        }
        self.sink = Some(sink);
        Ok(())
    }

    pub(super) fn set_playing(&self, playing: bool) {
        let Some(sink) = self.sink.as_ref() else {
            return;
        };
        if playing {
            sink.play();
        } else {
            sink.pause();
        }
    }
}

// Sounds in an app can overlap without moving the main timeline or
// restarting its music. Cache only short cues and bound concurrent voices.
const MAX_VOICES: usize = 24;
const MAX_CACHED: usize = 16;
const MAX_CUE_BYTES: u64 = 4 * 1024 * 1024;

#[derive(Default)]
pub(crate) struct Sounds {
    clips: VecDeque<(Arc<Vec<u8>>, crate::PlayerAudioTimeline)>,
}

impl Sounds {
    pub(crate) fn cue(
        &mut self,
        player: &Player,
        id: u16,
        volume: u8,
    ) -> Option<crate::PlayerAudioTimeline> {
        if volume == 0 {
            return None;
        }
        let Asset::Q0v(asset) = player.project_v2()?.assets.iter().find(|a| a.id() == id)? else {
            return None;
        };
        // An id can refer to different sounds after a scene switch.
        let mut audio = if let Some((_, clip)) = self
            .clips
            .iter()
            .find(|(bytes, _)| Arc::ptr_eq(bytes, &asset.bytes))
        {
            clip.clone()
        } else {
            let media = Q0vFile::parse_shared(asset.bytes.clone()).ok()?;
            if !media.spec.audio || media.spec.video {
                return None;
            }
            let nbytes = media
                .audio_samples_per_channel
                .saturating_mul(u64::from(media.spec.audio_channels))
                .saturating_mul(2);
            let audio = crate::build_q0v_audio_timeline(Arc::new(media))?;
            if nbytes <= MAX_CUE_BYTES {
                if self.clips.len() == MAX_CACHED {
                    self.clips.pop_front();
                }
                self.clips.push_back((asset.bytes.clone(), audio.clone()));
            }
            audio
        };
        audio.clips[0].gain = f32::from(volume.min(100)) / 100.0;
        Some(audio)
    }
}

impl TimelineAudioPlayback {
    pub(super) fn effect(
        output: &mut Option<Self>,
        player: &Player,
        id: u16,
        volume: u8,
    ) -> Result<(), String> {
        if volume == 0 {
            return Ok(());
        }
        let mixer = match output {
            Some(mixer) => mixer,
            None => output.insert(Self::new()?),
        };
        let audio = mixer
            .sounds
            .cue(player, id, volume)
            .ok_or_else(|| format!("no playable sound in asset {id}"))?;
        mixer.voices.retain(|voice| !voice.empty());
        if mixer.voices.len() == MAX_VOICES {
            mixer.voices.pop_front();
        }
        let voice = Sink::try_new(&mixer.handle).map_err(|e| e.to_string())?;
        voice.append(PlayerAudioSource::new(audio));
        mixer.voices.push_back(voice);
        Ok(())
    }
}
