//! Project setup with a live stage and a scrubbable timing preview.

use egui::{pos2, vec2, Align2, Color32, Context, FontId, Rect, RichText, Sense, Stroke, Ui};

use crate::app::NewProjectSpec;

/// Stage sizes to pick from: name, width, height.
pub(crate) const SIZES: [(&str, u16, u16); 8] = [
    ("Standard", 640, 360),
    ("Classic", 640, 480),
    ("HD", 1280, 720),
    ("Full HD", 1920, 1080),
    ("Portrait", 1080, 1920),
    ("Square", 1080, 1080),
    ("4K", 3840, 2160),
    ("Vertical HD", 720, 1280),
];

/// Backgrounds to pick from.
const BACKGROUNDS: [(&str, [u8; 3]); 5] = [
    ("White", [255, 255, 255]),
    ("Paper", [244, 238, 226]),
    ("Grey", [128, 128, 132]),
    ("Night", [26, 28, 36]),
    ("Black", [0, 0, 0]),
];

/// What the person did with the dialog this frame.
pub(crate) enum Outcome {
    Create,
    Cancel,
    Keep,
}

/// The theme colours the dialog draws with.
pub(crate) struct Colors {
    pub accent: Color32,
    pub dim: Color32,
}

/// Keep the footer reachable when the form has to scroll.
pub(crate) fn show(ctx: &Context, draft: &mut NewProjectSpec, colors: &Colors) -> Outcome {
    let mut open = true;
    let mut outcome = Outcome::Keep;
    let screen = ctx.screen_rect();
    let size = vec2(
        976.0_f32.min(screen.width() - 40.),
        564.0_f32.min(screen.height() - 44.),
    );
    let picker = crate::color_picker::is_open(ctx);
    crate::dialog::Dialog::new("Create project")
        .default_pos(screen.center() - size * 0.5)
        .default_size(size)
        .min_size([320., 300.])
        .inner_margin(18.)
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .vscroll(false)
        .constrain_to(screen)
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing = vec2(8., 6.);
            let height = (ui.available_height() - 53.).max(120.);
            egui::ScrollArea::vertical()
                .id_source("new_project_choices")
                .max_height(height)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let width = ui.available_width();
                    if width >= 736. {
                        let gap = 28.;
                        let form = (width * 0.535).clamp(440., 605.);
                        let left = width - form - gap;
                        let pos = ui.cursor().min;
                        let mut controls = ui.child_ui_with_id_source(
                            Rect::from_min_size(pos + vec2(left + gap, 0.), vec2(form, height)),
                            *ui.layout(),
                            "controls",
                        );
                        choices(&mut controls, draft, colors);
                        let full = controls.min_rect().height().max(height);
                        let mut art = ui.child_ui_with_id_source(
                            Rect::from_min_size(pos, vec2(left, full)),
                            *ui.layout(),
                            "stage",
                        );
                        preview_panel(&mut art, draft, colors, full);
                        ui.advance_cursor_after_rect(controls.min_rect().union(art.min_rect()));
                    } else {
                        choices(ui, draft, colors);
                        ui.add_space(18.);
                        preview_panel(ui, draft, colors, 330.);
                    }
                });
            crate::dialog::footer(ui, |ui| {
                if crate::dialog::button(ui, "Create project", crate::dialog::Kind::Primary)
                    .on_hover_text("Enter")
                    .clicked()
                {
                    outcome = Outcome::Create;
                }
                if crate::dialog::button(ui, "Cancel", crate::dialog::Kind::Secondary).clicked() {
                    outcome = Outcome::Cancel;
                }
                if ui.available_width() > 240. {
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!(
                                "{} × {} px    ·    {} fps    ·    {} frames",
                                draft.width, draft.height, draft.fps, draft.frame_count
                            ))
                            .color(colors.dim),
                        );
                    });
                }
            });
            if !picker && !crate::color_picker::is_open(ctx) {
                if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    outcome = Outcome::Create;
                }
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) && !ctx.wants_keyboard_input() {
                    outcome = Outcome::Cancel;
                }
            }
        });
    if !open || !matches!(outcome, Outcome::Keep) {
        ctx.data_mut(|d| d.remove::<Playback>(egui::Id::new("new_project_playback")));
    }
    if !open {
        Outcome::Cancel
    } else {
        outcome
    }
}

fn label(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(15.).strong());
}

fn choices(ui: &mut Ui, draft: &mut NewProjectSpec, colors: &Colors) {
    let width = ui.available_width();
    let compact = ui.available_height() < 428.;
    let gap = if !compact { 13. } else { 7. };
    label(ui, "Project name");
    crate::ui::name_edit::field(
        ui,
        egui::TextEdit::singleline(&mut draft.name)
            .hint_text("untitled")
            .font(FontId::proportional(16.))
            .desired_width(f32::INFINITY)
            .margin(vec2(10., 7.)),
    );
    ui.add_space(gap);
    ui.horizontal(|ui| {
        label(ui, "Stage size");
        if !SIZES
            .iter()
            .any(|&(_, w, h)| (w, h) == (draft.width, draft.height))
        {
            ui.label(RichText::new("Custom").color(colors.dim));
        }
    });
    let columns = if width >= 416. { 4 } else { 2 };
    let rows = SIZES.len() / columns;
    let card = vec2(
        (width - 6. * (columns - 1) as f32) / columns as f32,
        if compact { 48. } else { 61. },
    );
    let (grid, _) = ui.allocate_exact_size(
        vec2(width, (card.y + 6.) * rows as f32 - 6.),
        Sense::hover(),
    );
    for (i, &(name, w, h)) in SIZES.iter().enumerate() {
        let r = Rect::from_min_size(
            grid.min
                + vec2(
                    (i % columns) as f32 * (card.x + 6.),
                    (i / columns) as f32 * (card.y + 6.),
                ),
            card,
        );
        let active = draft.width == w && draft.height == h;
        let response = choice(ui, r, name, active, colors);
        let p = ui.painter_at(r);
        let ink = ui.visuals().strong_text_color();
        p.text(
            r.center() - vec2(0., 10.),
            Align2::CENTER_CENTER,
            name,
            FontId::proportional(14.),
            ink,
        );
        p.text(
            r.center() + vec2(0., 10.),
            Align2::CENTER_CENTER,
            format!("{w} × {h}"),
            FontId::proportional(12.),
            if active { ink } else { colors.dim },
        );
        if response.clicked() {
            draft.width = w;
            draft.height = h;
        }
    }
    ui.add_space(1.);
    ui.horizontal(|ui| {
        let w = (width - 44.) * 0.5;
        let small = width < 352.;
        ui.add_sized(
            [w, 30.],
            egui::DragValue::new(&mut draft.width)
                .clamp_range(1..=8192)
                .prefix(if small { "W  " } else { "Width    " })
                .suffix(" px"),
        );
        if swap_button(ui, colors)
            .on_hover_text("Swap width and height")
            .clicked()
        {
            std::mem::swap(&mut draft.width, &mut draft.height);
        }
        ui.add_sized(
            [w, 30.],
            egui::DragValue::new(&mut draft.height)
                .clamp_range(1..=8192)
                .prefix(if small { "H  " } else { "Height    " })
                .suffix(" px"),
        );
    });

    let units = ui.id().with("keep_duration");
    let mut seconds = ui.data(|d| d.get_temp::<bool>(units)).unwrap_or(false);
    ui.add_space(gap);
    ui.horizontal_wrapped(|ui| {
        label(ui, "Frame rate");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .checkbox(&mut seconds, "Keep duration")
                .on_hover_text("Adjust the frame count when you change fps")
                .changed()
            {
                ui.data_mut(|d| d.insert_temp(units, seconds));
            }
        });
    });
    // Keep the exact initial duration across consecutive rate changes.
    // Rounding on each drag step would accumulate an error of many frames.
    let duration_id = units.with("time");
    let original = draft.frame_count as f64 / draft.fps.max(1) as f64;
    let duration = ui
        .data(|d| d.get_temp::<f64>(duration_id))
        .filter(|time| seconds && frames_for_seconds(*time, draft.fps) == draft.frame_count)
        .unwrap_or(original);
    let old = draft.fps;
    ui.horizontal(|ui| {
        if let Some(rate) = options(
            ui,
            width - 98.,
            &[12, 24, 25, 30, 60],
            "",
            draft.fps,
            colors,
        ) {
            draft.fps = rate;
        }
        ui.add_sized(
            [90., 31.],
            egui::DragValue::new(&mut draft.fps)
                .clamp_range(1..=240)
                .suffix(" fps"),
        );
    });
    if seconds && old != draft.fps {
        draft.frame_count = frames_for_seconds(duration, draft.fps);
    }
    ui.add_space(gap);
    label(ui, "Duration");
    let fps = draft.fps.max(1);
    let wide = width >= 420.;
    let exact = if draft.frame_count % u32::from(fps) == 0 {
        (draft.frame_count / u32::from(fps)).try_into().unwrap_or(0)
    } else {
        0
    };
    let presets = |ui: &mut Ui, draft: &mut NewProjectSpec| {
        let w = if wide { width - 226. } else { width };
        if let Some(length) = options(ui, w, &[1, 2, 5, 10], " s", exact, colors) {
            draft.frame_count = u32::from(length) * u32::from(fps);
        }
    };
    if !wide {
        presets(ui, draft);
    }
    ui.horizontal(|ui| {
        if wide {
            presets(ui, draft);
        }
        let mut time = draft.frame_count as f64 / fps as f64;
        let step = 1. / fps as f64;
        if ui
            .add_sized(
                [94., 31.],
                egui::DragValue::new(&mut time)
                    .clamp_range(step..=u32::MAX as f64 * step)
                    .speed(step)
                    .max_decimals(3)
                    .suffix(" s"),
            )
            .changed()
        {
            draft.frame_count = frames_for_seconds(time, fps);
        }
        ui.add_sized(
            [116., 31.],
            egui::DragValue::new(&mut draft.frame_count)
                .clamp_range(1..=u32::MAX)
                .suffix(" frames"),
        );
    });
    if seconds && frames_for_seconds(duration, draft.fps) == draft.frame_count {
        ui.data_mut(|d| d.insert_temp(duration_id, duration));
    } else {
        ui.data_mut(|d| d.remove::<f64>(duration_id));
    }
}

fn frames_for_seconds(time: f64, fps: u16) -> u32 {
    ((time * fps as f64).round() as u32).max(1)
}

fn choice(ui: &Ui, r: Rect, name: &str, active: bool, colors: &Colors) -> egui::Response {
    let response = ui
        .interact(r, ui.id().with(name), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, active, name));
    let hover = ui.ctx().animate_bool_with_time(
        response.id,
        response.hovered() || response.has_focus(),
        0.12,
    );
    let base = ui.visuals().window_fill();
    let bg = crate::ui::blend(base, ui.visuals().text_color(), 0.062);
    let fill = crate::ui::blend(bg, colors.accent, if active { 0.2 } else { hover * 0.12 });
    let stroke = if active {
        Stroke::new(1.6_f32, colors.accent)
    } else {
        Stroke::new(1.0_f32, colors.accent.gamma_multiply(hover * 0.75))
    };
    ui.painter().rect(r.shrink(1.), 6., fill, stroke);
    response
}

fn options(
    ui: &mut Ui,
    width: f32,
    values: &[u16],
    suffix: &str,
    selected: u16,
    colors: &Colors,
) -> Option<u16> {
    let (row, _) = ui.allocate_exact_size(vec2(width, 31.), Sense::hover());
    let w = (width + 4.) / values.len() as f32;
    let mut result = None;
    for (i, value) in values.iter().enumerate() {
        let r = Rect::from_min_size(row.min + vec2(i as f32 * w, 0.), vec2(w - 4., row.height()));
        let text = format!("{value}{suffix}");
        if choice(ui, r, &text, *value == selected, colors).clicked() {
            result = Some(*value);
        }
        ui.painter().text(
            r.center(),
            Align2::CENTER_CENTER,
            text,
            FontId::proportional(14.),
            ui.visuals().strong_text_color(),
        );
    }
    result
}
/// Two arrows passing each other: swaps width and height.
fn swap_button(ui: &mut Ui, colors: &Colors) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(24.0, 22.0), Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    let hover = ui
        .ctx()
        .animate_bool_with_time(response.id, response.hovered(), 0.12);
    let ink = crate::ui::blend(colors.dim, colors.accent, hover);
    let painter = ui.painter();
    let c = rect.center();
    let stroke = Stroke::new(1.5_f32, ink);
    let shift = 2.0 * hover;
    // Right along the top, left along the bottom.
    let top = c.y - 3.5;
    painter.line_segment(
        [pos2(c.x - 7.0 + shift, top), pos2(c.x + 7.0 + shift, top)],
        stroke,
    );
    painter.line_segment(
        [
            pos2(c.x + 7.0 + shift, top),
            pos2(c.x + 4.0 + shift, top - 3.0),
        ],
        stroke,
    );
    let bottom = c.y + 3.5;
    painter.line_segment(
        [
            pos2(c.x - 7.0 - shift, bottom),
            pos2(c.x + 7.0 - shift, bottom),
        ],
        stroke,
    );
    painter.line_segment(
        [
            pos2(c.x - 7.0 - shift, bottom),
            pos2(c.x - 4.0 - shift, bottom + 3.0),
        ],
        stroke,
    );
    response
}

/// A background colour to pick: a round swatch that rings when chosen.
fn swatch(ui: &mut Ui, name: &str, rgb: [u8; 3], chosen: bool, colors: &Colors) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
    let response = response
        .on_hover_text(name)
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let ctx = ui.ctx();
    let hover = ctx.animate_bool_with_time(response.id, response.hovered(), 0.12);
    let pick = ctx.animate_bool_with_time(response.id.with("pick"), chosen, 0.18);
    let painter = ui.painter();
    let center = rect.center();
    painter.circle_filled(
        center,
        11.0 + 1.5 * hover,
        Color32::from_rgb(rgb[0], rgb[1], rgb[2]),
    );
    painter.circle_stroke(
        center,
        11.0 + 1.5 * hover,
        Stroke::new(1.0_f32, ui.visuals().widgets.noninteractive.bg_stroke.color),
    );
    if pick > 0.01 {
        painter.circle_stroke(
            center,
            14.5,
            Stroke::new(2.0_f32, colors.accent.gamma_multiply(pick)),
        );
    }
    response
}

/// Scrubbing and motion playback are local to the preview. No sample content
/// is inserted into the new document.
#[derive(Clone, Copy, Default)]
struct Playback {
    start: Option<f64>,
    frame: u32,
    sample: bool,
}

fn preview_panel(ui: &mut Ui, draft: &mut NewProjectSpec, colors: &Colors, height: f32) {
    let width = ui.available_width();
    ui.horizontal(|ui| {
        label(ui, "Stage preview");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(ratio(draft.width, draft.height)).color(colors.dim));
        });
    });
    let (r, _) = ui.allocate_exact_size(vec2(width, (height - 123.).max(173.)), Sense::hover());
    ui.add_space(7.);
    ui.horizontal(|ui| {
        label(ui, "Background");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let bg = draft.background;
            ui.label(
                RichText::new(format!("#{:02X}{:02X}{:02X}", bg.r, bg.g, bg.b))
                    .monospace()
                    .color(colors.dim),
            );
        });
    });
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.;
        let bg = &mut draft.background;
        let mut current = [bg.r, bg.g, bg.b];
        for (name, rgb) in BACKGROUNDS {
            if swatch(ui, name, rgb, current == rgb, colors).clicked() {
                current = rgb;
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            crate::color_picker::color_edit_button_srgb(ui, &mut current)
                .on_hover_text("Custom background color");
            if ui.available_width() >= 56. {
                ui.label(RichText::new("Custom").color(colors.dim));
            }
        });
        [bg.r, bg.g, bg.b] = current;
    });
    preview(ui, r, draft, colors);
}

fn preview(ui: &mut Ui, r: Rect, draft: &NewProjectSpec, colors: &Colors) {
    use crate::ui::{blend, paint_icon, Icon};
    let id = egui::Id::new("new_project_playback");
    let mut playback = ui.data(|d| d.get_temp::<Playback>(id)).unwrap_or_default();
    let p = ui.painter_at(r);
    let surface = blend(ui.visuals().extreme_bg_color, colors.dim, 0.055);
    p.rect_filled(r, 8., surface);
    let room = Rect::from_min_max(r.min + vec2(24., 20.), r.max - vec2(24., 64.));
    let aspect = draft.width.max(1) as f32 / draft.height.max(1) as f32;
    let height = room.height().min(room.width() / aspect);
    let size = vec2(height * aspect, height).max(vec2(1., 1.));
    let stage = Rect::from_center_size(room.center(), size);
    let background = Color32::from_rgb(draft.background.r, draft.background.g, draft.background.b);
    p.rect_filled(
        stage.translate(vec2(0., 3.)),
        1.,
        Color32::from_black_alpha(45),
    );
    p.rect(
        stage,
        1.,
        background,
        Stroke::new(1.0_f32, colors.dim.gamma_multiply(0.25)),
    );
    if size.min_elem() > 50. {
        let mut corners = vec![];
        for sign in [vec2(-1., -1.), vec2(1., -1.), vec2(-1., 1.), vec2(1., 1.)] {
            let a = stage.center() + sign * (size * 0.5 + vec2(4., 4.));
            corners.push(egui::Shape::line(
                vec![a - vec2(8. * sign.x, 0.), a, a - vec2(0., 8. * sign.y)],
                Stroke::new(1.0_f32, colors.dim.gamma_multiply(0.68)),
            ));
        }
        p.extend(corners);
    }
    let count = draft.frame_count.max(1);
    let fps = draft.fps.max(1) as f64;
    let now = ui.input(|i| i.time);
    let button = Rect::from_min_size(r.left_bottom() + vec2(9., -43.), vec2(31., 31.));
    let button_response = ui
        .interact(button, id.with("play"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("Preview a bouncing ball at this frame rate. The project starts blank.");
    if button_response.clicked() {
        playback.sample = true;
        playback.start = if playback.start.is_some() {
            None
        } else {
            Some(now - playback.frame as f64 / fps)
        };
    }
    let strip = Rect::from_min_max(
        button.right_top() + vec2(7., 0.),
        r.right_bottom() - vec2(16., 12.),
    );
    let scrub = ui
        .interact(strip, id.with("scrub"), Sense::click_and_drag())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if let Some(pos) = scrub.interact_pointer_pos() {
        playback.start = None;
        playback.sample = true;
        playback.frame = (((pos.x - strip.left()) / strip.width()).clamp(0., 1.)
            * (count - 1) as f32)
            .round() as u32;
    }
    if let Some(start) = playback.start {
        let frame = (now - start).max(0.) * fps;
        playback.frame = (frame % count as f64) as u32;
        if count > 1 && ui.is_rect_visible(r) {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64(
                    (1. - frame.fract()) / fps,
                ));
        }
    }
    playback.frame = playback.frame.min(count - 1);
    let t = playback.frame as f32 / (count - 1).max(1) as f32;
    if playback.sample {
        let radius = size.min_elem() * 0.065;
        let x = stage.left() + radius + (stage.width() - 2. * radius) * t;
        let y = stage.bottom() - radius - 4. * t * (1. - t) * (stage.height() - 2. * radius) * 0.82;
        p.with_clip_rect(stage).circle(
            pos2(x, y),
            radius,
            colors.accent,
            Stroke::new(
                1.0_f32,
                crate::theme::on_accent(background).gamma_multiply(0.4),
            ),
        );
    }
    let ink = ui.visuals().text_color();
    if button_response.hovered() {
        p.rect_filled(button, 5., ink.gamma_multiply(0.09));
    }
    paint_icon(
        &p,
        button.shrink(6.),
        if playback.start.is_none() {
            Icon::Play
        } else {
            Icon::Pause
        },
        ink,
    );
    let start = strip.left_center();
    let end = strip.right_center();
    let head = start + vec2(t * strip.width(), 0.);
    p.line_segment(
        [start, end],
        Stroke::new(3.0_f32, colors.dim.gamma_multiply(0.32)),
    );
    p.line_segment([start, head], Stroke::new(3.0_f32, colors.accent));
    p.circle_filled(head, if scrub.hovered() { 6. } else { 4.5 }, colors.accent);
    p.text(
        pos2(r.center().x, strip.center().y - 20.),
        Align2::CENTER_CENTER,
        if playback.sample {
            format!("Frame {} / {}", playback.frame + 1, count)
        } else {
            "Test playback".to_owned()
        },
        FontId::proportional(12.),
        colors.dim,
    );
    ui.data_mut(|d| d.insert_temp(id, playback));
}
/// "16:9", "4:3", "1:1", or a plain number when the sides share no small
/// ratio.
fn ratio(width: u16, height: u16) -> String {
    fn gcd(a: u16, b: u16) -> u16 {
        if b == 0 {
            a
        } else {
            gcd(b, a % b)
        }
    }
    let divisor = gcd(width, height).max(1);
    let (w, h) = (width / divisor, height / divisor);
    if w <= 32 && h <= 32 {
        format!("{w}:{h}")
    } else {
        format!("{:.2}:1", f32::from(width) / f32::from(height.max(1)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stage_shapes_read_as_their_ratios() {
        assert_eq!(ratio(1920, 1080), "16:9");
        assert_eq!(ratio(640, 480), "4:3");
        assert_eq!(ratio(1080, 1920), "9:16");
        assert_eq!(ratio(1080, 1080), "1:1");
        assert_eq!(ratio(1000, 517), "1.93:1");
    }

    #[test]
    fn duration_rounds_to_representable_whole_frames() {
        assert_eq!(frames_for_seconds(1.5, 25), 38);
        assert_eq!(frames_for_seconds(0., 24), 1);
        assert_eq!(frames_for_seconds(400., 240), 96_000);
    }

    #[test]
    fn presets_and_timing_controls_update_the_draft_in_place() {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        crate::q0lang::fonts::install(&ctx, "Consolas");
        let theme = crate::settings::Theme::from_builtin(&crate::settings::Theme::PRESETS[1]);
        theme.apply(&ctx);
        let colors = Colors {
            accent: theme.accent.to_color32(),
            dim: theme.text_dim.to_color32(),
        };
        let mut frame = 0;
        let mut draw = |draft: &mut NewProjectSpec, events| {
            frame += 1;
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1366., 768.))),
                    time: Some(frame as f64 * 0.1),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    assert!(matches!(show(ctx, draft, &colors), Outcome::Keep));
                },
            )
        };
        let mut draft = NewProjectSpec::default();
        for _ in 0..5 {
            draw(&mut draft, vec![]);
        }
        let mut press = |draft: &mut NewProjectSpec, label: &str| {
            let out = draw(draft, vec![]);
            let pos = out
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == label => {
                        let pos = t.visual_bounding_rect().center();
                        assert!(s.clip_rect.contains(pos), "clipped {label}");
                        Some(pos)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing {label}"));
            for pressed in [true, false] {
                draw(
                    draft,
                    vec![
                        egui::Event::PointerMoved(pos),
                        egui::Event::PointerButton {
                            pos,
                            pressed,
                            button: egui::PointerButton::Primary,
                            modifiers: Default::default(),
                        },
                    ],
                );
            }
        };
        press(&mut draft, "Portrait");
        assert_eq!((draft.width, draft.height), (1080, 1920));
        press(&mut draft, "5 s");
        assert_eq!(draft.frame_count, 120);
        press(&mut draft, "Keep duration");
        press(&mut draft, "30");
        assert_eq!((draft.fps, draft.frame_count), (30, 150));
        press(&mut draft, "Keep duration");
        press(&mut draft, "60");
        assert_eq!((draft.fps, draft.frame_count), (60, 150));
    }
    #[test]
    fn the_dialog_draws_and_waits() {
        let ctx = Context::default();
        let mut draft = NewProjectSpec::default();
        let colors = Colors {
            accent: Color32::from_rgb(90, 140, 255),
            dim: Color32::GRAY,
        };
        let mut outcome = None;
        let output = ctx.run(egui::RawInput::default(), |ctx| {
            outcome = Some(show(ctx, &mut draft, &colors));
        });
        assert!(!output.shapes.is_empty());
        assert!(matches!(outcome, Some(Outcome::Keep)));
    }
}
