//! Symbol playback and shared frame thumbnails. Engine frames are zero-based.

use egui::{ScrollArea, Ui};
use q0s_format::v2::{Q0rgPlayback, Q0rgPlaybackMode};

use crate::app::{Action, EditorApp};
use crate::state::PlacementRef;

use super::{Changes, PlacementEdit};

pub(super) fn q0rg_playback_mode_name(mode: Q0rgPlaybackMode) -> &'static str {
    match mode {
        Q0rgPlaybackMode::Loop => "Loop",
        Q0rgPlaybackMode::PlayOnce => "Play once",
        Q0rgPlaybackMode::LoopReversed => "Loop reversed",
        Q0rgPlaybackMode::PlayReversedOnce => "Play reversed once",
        Q0rgPlaybackMode::SingleFrame => "Single frame",
        Q0rgPlaybackMode::Manual => "manual",
    }
}

/// Legacy loops store zero even when the instance entered mid-cycle. Show
/// the frame at the start of its track, not the one under the playhead.
pub(super) fn q0rg_first_frame(playback: Q0rgPlayback, start: u16, frame_count: u16) -> u16 {
    if playback.uses_parent_clock() {
        playback.resolve(start, start, frame_count)
    } else {
        playback.first_frame
    }
}

pub(super) fn set_q0rg_first_frame(playback: &mut Q0rgPlayback, first: u16, frame_count: u16) {
    let last = playback
        .last_frame
        .unwrap_or(frame_count.saturating_sub(1))
        .max(first);
    playback.set_range(first, last, frame_count);
}

impl Changes {
    fn note_playback_response(&mut self, response: &egui::Response) {
        if response.drag_started() || response.gained_focus() || response.changed() {
            self.wants_snapshot = true;
        }
        if response.changed() {
            self.fx_dirty = true;
        }
    }
}

pub(super) fn render(
    app: &mut EditorApp,
    ui: &mut Ui,
    draft: &mut PlacementEdit,
    child_id: u16,
    child_frames: u16,
    unlocked: bool,
) {
    let PlacementRef {
        q0rg_id,
        layer_id,
        placement_idx,
    } = draft.reference;
    let current_frame = draft.current_frame;
    let playback_start_frame = draft.active.playback_start_frame;
    let max_frame = child_frames - 1;
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        crate::ui::section_title(ui, "Playback");
        if !crate::touch::ENABLED && ui.small_button("Frame Picker…").clicked() {
            app.queue(Action::OpenFramePicker);
        }
    });
    egui::Grid::new("placement_q0rg_playback")
        .num_columns(2)
        .show(ui, |ui| {
            mode(app, ui, draft, child_id, max_frame);
            let playback = &mut draft.fx.q0rg_playback;
            let changes = &mut draft.changes;
            speed(ui, playback, changes);
            frames(
                ui,
                playback,
                changes,
                playback_start_frame,
                child_frames,
                unlocked,
            );
            let preview_frame = q0s_format::v2::resolve_q0rg_playback_frame(
                &app.state.project,
                child_id,
                current_frame,
                playback_start_frame,
                *playback,
            );
            ui.label("Preview frame");
            ui.label(format!("{} / {}", preview_frame + 1, child_frames));
            ui.end_row();
        });

    let playback = &mut draft.fx.q0rg_playback;
    if playback.mode == Q0rgPlaybackMode::Manual {
        let selected_frame = playback.single_frame.min(max_frame);
        let picked = ScrollArea::vertical()
            .id_source((
                "placement_q0rg_manual_frames",
                q0rg_id,
                layer_id,
                placement_idx,
            ))
            .max_height(190.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                q0rg_frame_grid(app, ui, child_id, child_frames, selected_frame)
            })
            .inner;
        if let Some(frame) = picked {
            playback.single_frame = frame;
            draft.changes.manual_playback_edit = Some(*playback);
            draft.changes.mark_fx();
        }
    }
}

fn mode(app: &EditorApp, ui: &mut Ui, draft: &mut PlacementEdit, child_id: u16, max_frame: u16) {
    ui.label("Mode");
    let playback = &mut draft.fx.q0rg_playback;
    let before = *playback;
    egui::ComboBox::from_id_source("placement_q0rg_playback_mode")
        .selected_text(q0rg_playback_mode_name(playback.mode))
        .show_ui(ui, |ui| {
            for mode in [
                Q0rgPlaybackMode::Loop,
                Q0rgPlaybackMode::PlayOnce,
                Q0rgPlaybackMode::LoopReversed,
                Q0rgPlaybackMode::PlayReversedOnce,
                Q0rgPlaybackMode::SingleFrame,
                Q0rgPlaybackMode::Manual,
            ] {
                ui.selectable_value(&mut playback.mode, mode, q0rg_playback_mode_name(mode));
            }
        });
    if playback.mode != before.mode {
        draft.changes.mark_fx();
        playback.placement_relative = true;
        if playback.mode == Q0rgPlaybackMode::Manual {
            // Start manual editing on the frame the user was seeing.
            playback.single_frame = q0s_format::v2::resolve_q0rg_playback_frame(
                &app.state.project,
                child_id,
                draft.current_frame,
                draft.active.playback_start_frame,
                before,
            )
            .min(max_frame);
            draft.changes.manual_playback_edit = Some(*playback);
        } else if playback.mode != Q0rgPlaybackMode::SingleFrame
            && playback.first_frame != 0
            && playback.last_frame.is_none()
        {
            playback.last_frame = Some(max_frame.max(playback.first_frame));
        }
    }
    ui.end_row();
}

fn speed(ui: &mut Ui, playback: &mut Q0rgPlayback, changes: &mut Changes) {
    ui.label("Speed");
    let runs_automatically = !matches!(
        playback.mode,
        Q0rgPlaybackMode::SingleFrame | Q0rgPlaybackMode::Manual
    );
    ui.add_enabled_ui(runs_automatically, |ui| {
        ui.horizontal(|ui| {
            let mut speed = f32::from(playback.speed_percent) / 100.0;
            let response = ui
                .add(
                    egui::DragValue::new(&mut speed)
                        .clamp_range(0.01..=100.0)
                        .speed(0.01)
                        .max_decimals(2)
                        .suffix("×"),
                )
                .on_hover_text("Symbol playback speed. 0.5× is half speed; 2× is double speed.");
            changes.note_playback_response(&response);
            if response.changed() {
                playback.speed_percent = (speed * 100.0).round().clamp(1.0, 10_000.0) as u16;
                playback.placement_relative = true;
            }
            ui.menu_button("Presets", |ui| {
                for (percent, label) in [
                    (25, "0.25×"),
                    (50, "0.5×"),
                    (100, "1×"),
                    (150, "1.5×"),
                    (200, "2×"),
                    (300, "3×"),
                    (400, "4×"),
                ] {
                    if ui
                        .selectable_label(playback.speed_percent == percent, label)
                        .clicked()
                    {
                        if playback.speed_percent != percent {
                            playback.speed_percent = percent;
                            playback.placement_relative = true;
                            changes.mark_fx();
                        }
                        ui.close_menu();
                    }
                }
            });
        });
    });
    ui.end_row();
}

fn frames(
    ui: &mut Ui,
    playback: &mut Q0rgPlayback,
    changes: &mut Changes,
    playback_start_frame: u16,
    child_frames: u16,
    unlocked: bool,
) {
    let max_frame = child_frames - 1;
    if playback.mode == Q0rgPlaybackMode::SingleFrame {
        ui.label("Frame");
        let mut display = playback.single_frame.min(max_frame) + 1;
        let response = ui.add(
            egui::DragValue::new(&mut display)
                .clamp_range(1..=child_frames)
                .speed(1),
        );
        changes.note_playback_response(&response);
        if response.changed() {
            playback.single_frame = display.saturating_sub(1);
        }
        ui.end_row();
    } else if playback.mode != Q0rgPlaybackMode::Manual {
        let mut first =
            q0rg_first_frame(*playback, playback_start_frame, child_frames).saturating_add(1);
        if playback.uses_parent_clock() && first != 1 {
            ui.label("Parent sync").on_hover_text(
                "This symbol follows the parent timeline. Pick a first frame to give it its own timing.",
            );
            if ui
                .add_enabled(unlocked, egui::Button::new("Start at 1").small())
                .on_hover_text("Play from frame 1 starting here")
                .clicked()
            {
                set_q0rg_first_frame(playback, 0, child_frames);
                first = 1;
                changes.mark_fx();
            }
            ui.end_row();
        }
        ui.label("First frame");
        let response = ui.add(
            egui::DragValue::new(&mut first)
                .clamp_range(1..=u16::MAX)
                .speed(1),
        );
        changes.note_playback_response(&response);
        if response.changed()
            || (response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
        {
            let before = *playback;
            set_q0rg_first_frame(playback, first.saturating_sub(1), child_frames);
            if *playback != before {
                changes.mark_fx();
            }
        }
        ui.end_row();

        ui.label(if playback.follows_symbol_length() {
            "Last frame (auto)"
        } else {
            "Last frame"
        })
        .on_hover_text(
            "The full symbol range follows its length. Custom first/last frames stay fixed.",
        );
        let mut last = playback.last_frame.unwrap_or(max_frame).saturating_add(1);
        let response = ui.add(
            egui::DragValue::new(&mut last)
                .clamp_range(playback.first_frame.saturating_add(1)..=u16::MAX)
                .speed(1),
        );
        changes.note_playback_response(&response);
        if response.changed()
            || (response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
        {
            let before = *playback;
            playback.set_range(playback.first_frame, last.saturating_sub(1), child_frames);
            if *playback != before {
                changes.mark_fx();
            }
        }
        ui.end_row();
    }
}

pub(super) fn q0rg_frame_grid(
    app: &mut EditorApp,
    ui: &mut Ui,
    child_id: u16,
    child_frames: u16,
    selected_frame: u16,
) -> Option<u16> {
    let render_revision = (
        app.active_project_tab_id().unwrap_or(0),
        app.state.render_revision(),
    );
    let light = app.settings.theme.library_preview_light.to_color32();
    let dark = app.settings.theme.library_preview_dark.to_color32();
    let mut picked = None;
    crate::ui::preview_card_grid(ui, usize::from(child_frames), None, |ui, index, rect| {
        let frame = index as u16;
        let (response, preview_rect) =
            crate::ui::preview_card_at(ui, &(frame + 1).to_string(), frame == selected_frame, rect);
        crate::panels::library::draw_cached_q0rg_frame_preview(
            &ui.painter_at(preview_rect),
            &app.state.project,
            child_id,
            frame,
            preview_rect,
            &mut app.textures,
            ui.ctx(),
            render_revision,
            light,
            dark,
        );
        crate::ui::preview_card_overlay(ui, &response, rect, frame == selected_frame);
        if response.clicked() {
            picked = Some(frame);
        }
    });
    picked
}
