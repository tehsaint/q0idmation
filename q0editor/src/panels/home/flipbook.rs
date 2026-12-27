//! Home's sketchbook. A sheet is a drawing, held for one or more ticks.
//! Only explicit sheets take time. The empty slots after them are shortcuts.
mod canvas;
mod controls;
mod draft;
mod erase;
mod example;
mod export;
mod strip;
#[cfg(test)]
mod tests;

use crate::ui::{blend, Icon};
use egui::{pos2, vec2, Color32, Pos2, Rect, Sense, Ui, Vec2};
use q0s_format::v2::{self, ProjectV2};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::Arc;

const SIZE: Vec2 = vec2(640., 360.);
const MAX_SHEETS: usize = 120;
const MAX_HOLD: u16 = 24;
// Each stroke becomes an independently editable vector with a u16 id.
const MAX_LINES: usize = u16::MAX as usize / MAX_SHEETS;
const MAX_POINTS: usize = 8192;
const PAPER: Color32 = Color32::from_rgb(246, 240, 226);
const INK: Color32 = Color32::from_rgb(41, 36, 54);

#[derive(Clone, Serialize, Deserialize)]
struct Line {
    pen: Color32,
    width: f32,
    points: Vec<Pos2>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Sheet {
    lines: Arc<Vec<Arc<Line>>>,
    hold: u16,
}

impl Default for Sheet {
    fn default() -> Self {
        Self {
            lines: Arc::default(),
            hold: 1,
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct Book {
    sheets: Vec<Sheet>,
    current: usize,
    fps: u16,
    dark: bool,
}

impl Default for Book {
    fn default() -> Self {
        Self {
            sheets: Vec::new(),
            current: 0,
            fps: 8,
            dark: true,
        }
    }
}

impl Book {
    fn paper(&self) -> Color32 {
        if self.dark {
            Color32::from_rgb(37, 36, 44)
        } else {
            PAPER
        }
    }

    fn swatches(&self) -> [Color32; 6] {
        let mut pens = [
            INK,
            Color32::from_rgb(215, 38, 70),
            Color32::from_rgb(235, 129, 30),
            Color32::from_rgb(10, 148, 115),
            Color32::from_rgb(50, 116, 219),
            Color32::from_rgb(154, 73, 202),
        ];
        if self.dark {
            pens[0] = PAPER;
            for pen in &mut pens[1..] {
                *pen = blend(*pen, PAPER, 0.23);
            }
        }
        pens
    }

    fn active(&mut self) -> &mut Sheet {
        if self.current >= self.sheets.len() {
            self.sheets.resize_with(self.current + 1, Sheet::default);
        }
        &mut self.sheets[self.current]
    }

    fn duration(&self) -> u16 {
        self.sheets.iter().map(|sheet| sheet.hold).sum()
    }

    fn frame_at(&self, mut tick: u16) -> usize {
        for (i, sheet) in self.sheets.iter().enumerate() {
            if tick < sheet.hold {
                return i;
            }
            tick -= sheet.hold;
        }
        0
    }

    fn has_ink(&self) -> bool {
        self.sheets.iter().any(|s| !s.lines.is_empty())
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
        project.meta.fps = self.fps;
        let stage = &mut project.q0rgs[0];
        stage.frame_count = u32::from(self.duration().max(1));
        let layer = &mut stage.layers[0];
        let mut frame = 0;
        for sheet in &self.sheets {
            // A hold needs no copies. The next explicit key ends its exposure,
            // including when the next drawing is blank.
            if frame != 0 {
                layer.explicit_keyframes.push(frame);
            }
            for line in sheet.lines.iter() {
                let mut anchors: Vec<_> = line
                    .points
                    .iter()
                    .map(|p| v2::Anchor {
                        point: v2::Vec2::new(p.x, p.y),
                        in_handle: None,
                        out_handle: None,
                    })
                    .collect();
                if anchors.len() == 1 {
                    let mut end = anchors[0].clone();
                    end.point.x += if end.point.x > SIZE.x - 0.1 {
                        -0.1
                    } else {
                        0.1
                    };
                    anchors.push(end);
                }
                let id = (project.assets.len() + 1) as u16;
                project.assets.push(v2::Asset::Vector(v2::VectorAsset {
                    asset_id: id,
                    fill: None,
                    stroke: Some(v2::Stroke {
                        color: rgba(line.pen),
                        width: line.width,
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
            frame += u32::from(sheet.hold);
        }
        project
    }
}

pub(crate) struct Flipbook {
    book: Book,
    undo: VecDeque<Book>,
    redo: Vec<Book>,
    draft: draft::Draft,
    export: export::Export,
    custom: Option<Color32>,
    pen: usize,
    erasing: bool,
    brush: u16,
    rubber: u16,
    onion: bool,
    playing: Option<f64>,
    timing_drag: Option<egui::Id>,
    gesture: Option<canvas::Gesture>,
    strip: strip::Strip,
    pub(super) expanded: bool,
    engaged: bool,
    confirm_reset: bool,
    notice: Option<(&'static str, f64)>,
}

impl Default for Flipbook {
    fn default() -> Self {
        let (draft, book) = draft::Draft::load();
        Self {
            book,
            draft,
            export: Default::default(),
            undo: VecDeque::new(),
            redo: Vec::new(),
            custom: None,
            pen: 0,
            erasing: false,
            brush: 4,
            rubber: 28,
            onion: true,
            playing: None,
            timing_drag: None,
            gesture: None,
            strip: Default::default(),
            expanded: false,
            engaged: false,
            confirm_reset: false,
            notice: None,
        }
    }
}

impl Flipbook {
    fn color(&self) -> Color32 {
        self.custom
            .unwrap_or_else(|| self.book.swatches()[self.pen])
    }

    fn commit(&mut self, before: Book) {
        // History and duplicated sheets share their unmodified strokes.
        if self.undo.len() >= 64 {
            self.undo.pop_front();
        }
        self.undo.push_back(before);
        self.redo.clear();
        self.confirm_reset = false;
        self.draft.save(&self.book);
    }

    fn edit(&mut self, change: impl FnOnce(&mut Book)) {
        self.playing = None;
        let before = self.book.clone();
        change(&mut self.book);
        self.commit(before);
    }

    fn history(&mut self, redo: bool) {
        self.playing = None;
        self.confirm_reset = false;
        if redo {
            let Some(next) = self.redo.pop() else { return };
            self.undo.push_back(std::mem::replace(&mut self.book, next));
        } else {
            let Some(prev) = self.undo.pop_back() else {
                return;
            };
            self.redo.push(std::mem::replace(&mut self.book, prev));
        }
        self.draft.save(&self.book);
    }

    fn select(&mut self, index: usize) {
        self.playing = None;
        self.confirm_reset = false;
        self.book.current = index.min(MAX_SHEETS - 1);
    }

    fn insert(&mut self, duplicate: bool) {
        if self.book.sheets.len().max(self.book.current + 1) >= MAX_SHEETS {
            return;
        }
        self.edit(|book| {
            let current = book.active();
            let next = if duplicate {
                current.clone()
            } else {
                Sheet::default()
            };
            book.current += 1;
            book.sheets.insert(book.current, next);
        });
    }

    fn remove(&mut self) {
        if self.book.current < self.book.sheets.len() {
            self.edit(|book| {
                book.sheets.remove(book.current);
                book.current = book.current.min(book.sheets.len().saturating_sub(1));
            });
        }
    }

    fn reorder(&mut self, from: usize, to: usize) {
        let len = self.book.sheets.len();
        if from < len && to < len && from != to {
            self.edit(|book| {
                let sheet = book.sheets.remove(from);
                book.sheets.insert(to, sheet);
                book.current = to;
            });
        }
    }

    // A continuous value drag is one undo step, even when it spans
    // many repaints. Keep the fractional playhead when changing speed.
    fn timing(&mut self, r: &egui::Response, now: f64, apply: impl FnOnce(&mut Book)) {
        if !r.changed() {
            return;
        }
        let before = self.book.clone();
        apply(&mut self.book);
        if let Some(start) = self.playing {
            self.playing = Some(now - (now - start) * before.fps as f64 / self.book.fps as f64);
        }
        if self.timing_drag == Some(r.id) {
            self.draft.save(&self.book);
        } else {
            self.commit(before);
        }
        self.timing_drag = r.dragged().then_some(r.id);
    }

    fn toggle_play(&mut self, now: f64) {
        if self.playing.take().is_none() && self.book.sheets.len() > 1 {
            let b = &mut self.book;
            if b.current >= b.sheets.len() {
                b.current = 0;
            }
            let start: u16 = b.sheets[..b.current].iter().map(|s| s.hold).sum();
            self.playing = Some(now - f64::from(start) / f64::from(b.fps));
        }
    }

    fn advance(&mut self, ui: &Ui, now: f64) {
        if let Some(start) = self.playing {
            let fps = self.book.fps as f64;
            let tick =
                ((now - start).max(0.) * fps + 1e-7) % f64::from(self.book.duration().max(1));
            self.book.current = self.book.frame_at(tick as u16);
            if ui.input(|i| i.focused) {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_secs_f64(
                        (1. - tick.fract()) / fps,
                    ));
            }
        }
    }
}
