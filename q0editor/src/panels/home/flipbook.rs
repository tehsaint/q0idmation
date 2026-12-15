//! A session sketchpad. Coordinates stay in stage pixels as Home is resized.
use crate::ui::{blend, icon_button_enabled, Icon};
use egui::{vec2, Color32, Pos2, Rect, Sense, Ui};
use q0s_format::v2::{self, ProjectV2};

const SIZE: egui::Vec2 = vec2(640., 360.);
const FPS: u16 = 8;
const SHEETS: usize = 8;
const PAPER: Color32 = Color32::from_rgb(246, 240, 226);
const PENS: [Color32; 5] = [
    Color32::from_rgb(41, 36, 54),
    Color32::from_rgb(209, 48, 76),
    Color32::from_rgb(232, 128, 42),
    Color32::from_rgb(21, 139, 123),
    Color32::from_rgb(75, 95, 205),
];

struct Line {
    pen: Color32,
    points: Vec<Pos2>,
}

#[derive(Default)]
pub(crate) struct Flipbook {
    frames: [Vec<Line>; SHEETS],
    current: usize,
    pen: usize,
    dark_paper: bool,
    playing: Option<f64>,
    drawing: bool,
    confirm_reset: bool,
}

impl Flipbook {
    fn paper(&self) -> Color32 {
        if self.dark_paper {
            Color32::from_rgb(44, 42, 50)
        } else {
            PAPER
        }
    }

    fn length(&self) -> usize {
        self.frames
            .iter()
            .rposition(|f| !f.is_empty())
            .map_or(0, |i| i + 1)
    }

    pub(super) fn show(&mut self, ui: &mut Ui) -> Option<ProjectV2> {
        let length = self.length();
        // Once a sketch has started its colors must survive theme changes.
        if length == 0 {
            self.dark_paper = ui.visuals().dark_mode;
        }
        let paper_color = self.paper();
        let mut pens = PENS;
        if self.dark_paper {
            pens[0] = PAPER;
            for pen in &mut pens[1..] {
                *pen = blend(*pen, PAPER, 0.23);
            }
        }
        let mut open = false;
        let narrow = ui.available_width() < 420.;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            if self.confirm_reset && narrow {
                ui.label("Clear all frames?");
            } else {
                for (i, pen) in pens.iter().enumerate() {
                    let (r, response) = ui.allocate_exact_size(vec2(23., 26.), Sense::click());
                    if response
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        self.pen = i;
                    }
                    ui.painter().circle(
                        r.center(),
                        8.,
                        *pen,
                        egui::Stroke::new(1.0_f32, Color32::from_white_alpha(70)),
                    );
                    if i == self.pen {
                        ui.painter().circle_stroke(
                            r.center(),
                            10.5,
                            egui::Stroke::new(1.4_f32, ui.visuals().text_color()),
                        );
                    }
                }
                if icon_button_enabled(
                    ui,
                    !self.frames[self.current].is_empty(),
                    Icon::Undo,
                    "Undo the last stroke on this frame",
                )
                .clicked()
                {
                    self.playing = None;
                    self.frames[self.current].pop();
                }
                if icon_button_enabled(ui, length > 0, Icon::Delete, "Clear the flipbook").clicked()
                {
                    self.confirm_reset = true;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.confirm_reset {
                    if ui.button("Cancel").clicked() {
                        self.confirm_reset = false;
                    }
                    if ui.button("Clear all").clicked() {
                        *self = Self::default();
                    }
                } else {
                    open = ui
                        .add_enabled(
                            length > 0,
                            egui::Button::new(if narrow { "Edit" } else { "Open in editor" }),
                        )
                        .on_hover_text("Copy these frames to a new project with editable strokes")
                        .clicked();
                }
            });
        });
        if open {
            self.playing = None;
            return Some(self.project());
        }
        let height = (ui.available_height() - 63.)
            .min(ui.available_width() * SIZE.y / SIZE.x)
            .max(100.);
        let (bounds, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        let scale = (bounds.width() / SIZE.x).min(bounds.height() / SIZE.y);
        let paper = Rect::from_center_size(bounds.center(), SIZE * scale);
        let response = ui
            .interact(paper, ui.id().with("sketchpad"), Sense::click_and_drag())
            .on_hover_cursor(egui::CursorIcon::Crosshair);
        let now = ui.input(|i| i.time);
        if let Some(start) = self.playing {
            self.current = (((now - start) * FPS as f64) as usize) % length.max(1);
            if ui.is_rect_visible(bounds) {
                let phase = ((now - start) * FPS as f64).fract();
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_secs_f64(
                        (1. - phase) / FPS as f64,
                    ));
            }
        }
        if let Some(pos) = response.interact_pointer_pos() {
            let pos = ((paper.clamp(pos) - paper.min) / scale).to_pos2();
            let lines = &mut self.frames[self.current];
            if response.dragged_by(egui::PointerButton::Primary)
                || (response.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_down()))
                || response.clicked()
                || response.drag_stopped_by(egui::PointerButton::Primary)
            {
                self.playing = None;
                self.confirm_reset = false;
                if !self.drawing || ui.input(|i| i.pointer.primary_pressed()) {
                    if lines.len() < 1024 {
                        lines.push(Line {
                            pen: pens[self.pen],
                            points: vec![pos],
                        });
                        self.drawing = true;
                    }
                } else if let Some(line) = lines.last_mut() {
                    if line.points.last().is_some_and(|p| p.distance(pos) > 1.)
                        && line.points.len() < 8192
                    {
                        line.points.push(pos);
                    }
                }
            }
        }
        self.drawing &= response.is_pointer_button_down_on();
        let p = ui.painter_at(paper);
        ui.painter()
            .rect_filled(bounds, 7., Color32::from_black_alpha(35));
        p.rect_filled(paper, 3., paper_color);
        let count = self.length();
        if count == 0 {
            for i in 1..32 {
                for j in 1..18 {
                    if (10..23).contains(&i) && (7..=11).contains(&j) {
                        continue;
                    }
                    p.circle_filled(
                        paper.min + vec2(i as f32, j as f32) * 20. * scale,
                        0.95,
                        blend(paper_color, pens[0], 0.13),
                    );
                }
            }
            p.text(
                paper.center(),
                egui::Align2::CENTER_CENTER,
                "Draw here",
                egui::FontId::proportional(19.),
                blend(paper_color, pens[0], 0.58),
            );
        }
        let paint = |index: usize, alpha: f32| {
            for line in &self.frames[index] {
                let points: Vec<_> = line
                    .points
                    .iter()
                    .map(|p| paper.min + p.to_vec2() * scale)
                    .collect();
                let pen = line.pen.gamma_multiply(alpha);
                let width = 4. * scale;
                if points.len() == 1 {
                    p.circle_filled(points[0], width * 0.5, pen);
                } else {
                    p.add(egui::Shape::line(points, egui::Stroke::new(width, pen)));
                }
            }
        };
        if self.current > 0 && self.playing.is_none() {
            paint(self.current - 1, 0.17);
        }
        paint(self.current, 1.);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            let playing = self.playing.is_some();
            if icon_button_enabled(
                ui,
                count > 1,
                if playing { Icon::Pause } else { Icon::Play },
                "Loop the drawn frames at 8 fps",
            )
            .clicked()
            {
                self.playing = if playing { None } else { Some(now) };
            }
            let width = (ui.available_width() - 4. * (SHEETS - 1) as f32) / SHEETS as f32;
            for (i, lines) in self.frames.iter().enumerate() {
                let (r, response) = ui.allocate_exact_size(vec2(width, 28.), Sense::click());
                let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
                if response.clicked() {
                    self.playing = None;
                    self.current = i;
                }
                let active = i == self.current;
                let bg = if active {
                    crate::ui::chrome(ui.ctx()).accent
                } else {
                    ui.style().interact(&response).weak_bg_fill
                };
                let ink = if active {
                    crate::theme::on_accent(bg)
                } else {
                    ui.visuals().text_color()
                };
                ui.painter().rect_filled(r, 5., bg);
                ui.painter().text(
                    r.center(),
                    egui::Align2::CENTER_CENTER,
                    (i + 1).to_string(),
                    egui::FontId::proportional(13.),
                    ink,
                );
                if !lines.is_empty() {
                    ui.painter()
                        .circle_filled(r.center_bottom() - vec2(0., 4.), 1.5, ink);
                }
            }
        });
        ui.weak(if narrow {
            "8 fps   ·   Kept until you quit"
        } else {
            "8 fps   ·   Open in the editor to save your sketch before quitting."
        });
        None
    }

    fn project(&self) -> ProjectV2 {
        let mut project = crate::state::default_project();
        let rgba = |c: Color32| v2::Rgba {
            r: c.r(),
            g: c.g(),
            b: c.b(),
            a: 255,
        };
        project.meta.name = "Flipbook".to_owned();
        project.meta.stage_width = SIZE.x as u16;
        project.meta.stage_height = SIZE.y as u16;
        project.meta.background_color = rgba(self.paper());
        project.meta.fps = FPS;
        let stage = &mut project.q0rgs[0];
        stage.frame_count = self.length().max(1) as u16;
        let layer = &mut stage.layers[0];
        for frame in 0..stage.frame_count {
            layer.ensure_explicit_keyframe(frame);
            for line in &self.frames[frame as usize] {
                let mut anchors: Vec<_> = line
                    .points
                    .iter()
                    .map(|p| v2::Anchor {
                        point: v2::Vec2::new(p.x, p.y),
                        in_handle: None,
                        out_handle: None,
                    })
                    .collect();
                // A tap is a very short segment with round caps.
                if anchors.len() == 1 {
                    let mut end = anchors[0].clone();
                    end.point.x += 0.1;
                    anchors.push(end);
                }
                let id = project.assets.len() as u16 + 1;
                project.assets.push(v2::Asset::Vector(v2::VectorAsset {
                    asset_id: id,
                    fill: None,
                    stroke: Some(v2::Stroke {
                        color: rgba(line.pen),
                        width: 4.,
                        cap: q0s_format::geom::CapShape::Round,
                        join: q0s_format::geom::JoinShape::Round,
                    }),
                    paths: vec![v2::Path {
                        closed: false,
                        anchors,
                    }],
                }));
                layer.placements.push(v2::Placement {
                    frame,
                    instance_id: 0,
                    target: v2::Target::Asset(id),
                    transform: v2::Transform2D::IDENTITY,
                    pivot: None,
                    tween: v2::Tween::None,
                    fx: Default::default(),
                });
            }
        }
        project
    }
}
