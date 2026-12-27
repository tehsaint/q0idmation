//! Symbol playback and shared frame thumbnails. Engine frames are zero-based.

use egui::{ScrollArea, Ui};
use q0s_format::v2::{Q0rgPlayback, Q0rgPlaybackMode};

use crate::app::{Action, EditorApp};
use crate::state::PlacementRef;

use super::super::controls::{self as c, Mark, Rail, Track};
use super::PlacementEdit;
use crate::ui::Icon;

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
    if crate::touch::ENABLED {
        c::header(ui, Mark::Icon(Icon::Play), "Playback");
    } else {
        c::bar(ui, Mark::Icon(Icon::Play), "Playback", |ui| {
            if c::action(ui, Mark::Icon(Icon::Timeline), "Frame Picker…").clicked() {
                app.queue(Action::OpenFramePicker);
            }
        });
    }
    c::row(ui, "Mode", |ui| mode(app, ui, draft, child_id, max_frame));
    let playback = &mut draft.fx.q0rg_playback;
    if !matches!(
        playback.mode,
        Q0rgPlaybackMode::SingleFrame | Q0rgPlaybackMode::Manual
    ) {
        c::row(ui, "Speed", |ui| speed(ui, playback));
    }
    frames(ui, playback, playback_start_frame, child_frames, unlocked);
    let preview = q0s_format::v2::resolve_q0rg_playback_frame(
        &app.state.project,
        child_id,
        current_frame,
        playback_start_frame,
        *playback,
    );
    preview_strip(app, ui, child_id, preview, child_frames);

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
        }
    }
}

fn mode(app: &EditorApp, ui: &mut Ui, draft: &mut PlacementEdit, child_id: u16, max_frame: u16) {
    let playback = &mut draft.fx.q0rg_playback;
    let before = *playback;
    egui::ComboBox::from_id_source("placement_q0rg_playback_mode")
        .width(ui.available_width())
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
}

fn speed(ui: &mut Ui, playback: &mut Q0rgPlayback) {
    let mut speed = f32::from(playback.speed_percent) / 100.0;
    let number_width = (ui.available_width() - 74.).max(45.);
    let response = ui
        .allocate_ui(egui::vec2(number_width, c::height(ui)), |ui| {
            c::number(
                ui,
                egui::DragValue::new(&mut speed)
                    .clamp_range(0.01..=100.0)
                    .speed(0.01)
                    .max_decimals(2)
                    .suffix("×"),
            )
        })
        .inner
        .on_hover_text("Symbol playback speed. 0.5× is half speed; 2× is double speed.");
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
                }
                ui.close_menu();
            }
        }
    });
}

fn frames(
    ui: &mut Ui,
    playback: &mut Q0rgPlayback,
    playback_start_frame: u16,
    child_frames: u16,
    unlocked: bool,
) {
    let max_frame = child_frames - 1;
    if playback.mode == Q0rgPlaybackMode::SingleFrame {
        let mut display = playback.single_frame.min(max_frame) + 1;
        let response =
            ui.add(Rail::new("Frame", &mut display, 1..=child_frames).track(Track::Steps));
        if response.changed() {
            playback.single_frame = display.saturating_sub(1);
        }
    } else if playback.mode != Q0rgPlaybackMode::Manual {
        let mut first =
            q0rg_first_frame(*playback, playback_start_frame, child_frames).saturating_add(1);
        let response = c::row(ui, "First frame", |ui| {
            c::number(
                ui,
                egui::DragValue::new(&mut first)
                    .clamp_range(1..=u16::MAX)
                    .speed(1),
            )
        });
        if response.changed()
            || (response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
        {
            set_q0rg_first_frame(playback, first.saturating_sub(1), child_frames);
        }

        let label = if playback.follows_symbol_length() {
            "Last (auto)"
        } else {
            "Last frame"
        };
        let mut last = playback.last_frame.unwrap_or(max_frame).saturating_add(1);
        let response = c::row(ui, label, |ui| {
            c::number(
                ui,
                egui::DragValue::new(&mut last)
                    .clamp_range(playback.first_frame.saturating_add(1)..=u16::MAX)
                    .speed(1),
            )
        })
        .on_hover_text(
            "The full symbol range follows its length. Custom first/last frames stay fixed.",
        );
        if response.changed()
            || (response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
        {
            playback.set_range(playback.first_frame, last.saturating_sub(1), child_frames);
        }
        if playback.uses_parent_clock() && first != 1 {
            ui.horizontal_wrapped(|ui|{
            ui.label("Parent sync").on_hover_text(
                "This symbol follows the parent timeline. Pick a first frame to give it its own timing.",
            );
            if ui
                .add_enabled(unlocked, egui::Button::new("Start at 1").small())
                .on_hover_text("Play from frame 1 starting here")
                .clicked()
            {
                set_q0rg_first_frame(playback, 0, child_frames);
            }
            });
        }
    }
}

/// A miniature ruler follows the resolved frame. Hovering inspects a
/// different frame without changing either the playhead or the symbol.
fn preview_strip(app: &mut EditorApp, ui: &mut Ui, child_id: u16, frame: u16, count: u16) {
    use egui::{pos2, vec2, Sense, Stroke};
    ui.horizontal(|ui| {
        let text = format!("{} / {}", frame + 1, count);
        let font = egui::TextStyle::Monospace.resolve(ui.style());
        let label = ui.painter().layout_no_wrap(
            format!("{count} / {count}"),
            font,
            ui.visuals().text_color(),
        );
        let width =
            (ui.available_width() - label.size().x - ui.spacing().item_spacing.x - 3.).max(20.);
        let sense = if crate::touch::ENABLED {
            Sense::hover()
        } else {
            Sense::click()
        };
        let (r, resp) = ui.allocate_exact_size(vec2(width, 20.), sense);
        if ui.is_rect_visible(r) {
            let p = ui.painter();
            let ticks = usize::from(count).min((width / 4.).floor() as usize).max(1);
            let dx = width / ticks as f32;
            let t = (f32::from(frame) + 0.5) / f32::from(count.max(1));
            let x =
                r.left() + crate::panels::timeline_look::glide(ui.ctx(), resp.id, t, 0.11) * width;
            let ink = c::surface(ui, 0.32);
            let key = c::accent(ui);
            p.rect_filled(r, 3., c::surface(ui, 0.055));
            p.rect_filled(
                egui::Rect::from_min_max(r.min, pos2(x, r.bottom())),
                3.,
                key.gamma_multiply(0.12),
            );
            for i in 0..ticks {
                let at = r.left() + (i as f32 + 0.5) * dx;
                let h = if i % 5 == 0 { 9. } else { 5. };
                p.vline(
                    at,
                    r.bottom() - h - 3. ..=r.bottom() - 3.,
                    Stroke::new(1.1_f32, if at < x { c::muted(ui) } else { ink }),
                );
            }
            p.vline(x, r.y_range(), Stroke::new(1.6_f32, key));
            p.add(egui::Shape::convex_polygon(
                vec![
                    pos2(x - 3.5, r.top()),
                    pos2(x + 3.5, r.top()),
                    pos2(x, r.top() + 5.),
                ],
                key,
                Stroke::NONE,
            ));
        }
        if resp.clicked() && !crate::touch::ENABLED {
            app.queue(Action::OpenFramePicker);
        }
        if let Some(pos) = resp.hover_pos() {
            let inspect = (((pos.x - r.left()) / r.width() * f32::from(count)) as u16)
                .min(count.saturating_sub(1));
            let x = r.left() + (f32::from(inspect) + 0.5) / f32::from(count.max(1)) * r.width();
            ui.painter().vline(
                x,
                r.y_range(),
                Stroke::new(1.2_f32, ui.visuals().strong_text_color()),
            );
            resp.on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_ui_at_pointer(|ui| {
                    let (thumb, _) = ui.allocate_exact_size(vec2(104., 72.), Sense::hover());
                    frame_preview(app, ui, child_id, inspect, thumb);
                    ui.label(format!("Frame {}", inspect + 1));
                });
        }
        ui.label(egui::RichText::new(text).monospace())
            .on_hover_text("Preview frame");
    });
}

pub(super) fn q0rg_frame_grid(
    app: &mut EditorApp,
    ui: &mut Ui,
    child_id: u16,
    child_frames: u16,
    selected_frame: u16,
) -> Option<u16> {
    let mut picked = None;
    crate::ui::preview_card_grid(ui, usize::from(child_frames), None, |ui, index, rect| {
        let frame = index as u16;
        let (response, preview_rect) =
            crate::ui::preview_card_at(ui, &(frame + 1).to_string(), frame == selected_frame, rect);
        frame_preview(app, ui, child_id, frame, preview_rect);
        crate::ui::preview_card_overlay(ui, &response, rect, frame == selected_frame);
        if response.clicked() {
            picked = Some(frame);
        }
    });
    picked
}

fn frame_preview(
    app: &mut EditorApp,
    ui: &Ui,
    child_id: u16,
    frame: u16,
    preview_rect: egui::Rect,
) {
    let render_revision = (
        app.active_project_tab_id().unwrap_or(0),
        app.state.render_revision(),
    );
    let light = app.settings.theme.library_preview_light.to_color32();
    let dark = app.settings.theme.library_preview_dark.to_color32();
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
}
