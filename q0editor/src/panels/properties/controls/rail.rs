//! Direct-manipulation tracks with a separate, editable numeric readout.
use std::ops::RangeInclusive;

use super::{accent, blend, fade, height, label_at, label_width, radius, surface};
use egui::emath::Numeric;
use egui::{
    pos2, vec2, Align, Color32, DragValue, Key, Layout, Rect, Response, Sense, Shape, Stroke, Ui,
    WidgetInfo,
};

#[derive(Clone, Copy, Default)]
pub(crate) enum Track {
    #[default]
    Amount,
    Size,
    Taper,
    Opacity(Color32),
    Steps,
    Balance,
}

pub(crate) struct Rail<'a, T> {
    label: &'a str,
    value: &'a mut T,
    range: RangeInclusive<T>,
    track: Track,
    suffix: &'a str,
    speed: f64,
    decimals: usize,
    curve: f64,
    width: Option<f32>,
}

impl<'a, T: Numeric> Rail<'a, T> {
    pub(crate) fn new(label: &'a str, value: &'a mut T, range: RangeInclusive<T>) -> Self {
        let length = (range.end().to_f64() - range.start().to_f64()).abs();
        let (speed, decimals) = if T::INTEGRAL {
            (1., 0)
        } else if length <= 5. {
            (0.01, 2)
        } else {
            (0.1, 1)
        };
        Self {
            label,
            value,
            range,
            track: Track::Amount,
            suffix: "",
            speed,
            decimals,
            curve: 1.,
            width: None,
        }
    }
    /// A bounded width for cells in a Grid, whose free width is unbounded.
    pub(crate) fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }
    pub(crate) fn track(mut self, kind: Track) -> Self {
        self.track = kind;
        self
    }
    pub(crate) fn suffix(mut self, suffix: &'a str) -> Self {
        self.suffix = suffix;
        self
    }
    pub(crate) fn decimals(mut self, n: usize) -> Self {
        self.decimals = n;
        self
    }
    pub(crate) fn speed(mut self, s: f64) -> Self {
        self.speed = s;
        self
    }
    /// Give the small sizes a larger share of the track without limiting
    /// how large a brush can get. The numeric field always stays linear.
    pub(crate) fn curved(mut self) -> Self {
        self.curve = 2.5;
        self
    }
}

impl<T: Numeric> egui::Widget for Rail<'_, T> {
    fn ui(self, ui: &mut Ui) -> Response {
        let Self {
            label,
            value,
            range,
            track,
            suffix,
            speed,
            decimals,
            curve,
            width,
        } = self;
        let a = range.start().to_f64();
        let b = range.end().to_f64();
        // Control ranges authored in a rig need not be in ascending order.
        let (low, high) = (a.min(b), a.max(b));
        if !low.is_finite() || !high.is_finite() {
            return ui.add_enabled(false, egui::Label::new(label));
        }
        let span = high - low;
        let w = width.unwrap_or_else(|| ui.available_width()).max(92.);
        let (id, row) = ui.allocate_space(vec2(w, height(ui)));
        let label_w = label_width(ui, label, w).min((w - 96.).max(0.));
        let digits = if suffix.is_empty() {
            51.
        } else if high >= 1000. && decimals >= 2 {
            76.
        } else {
            64.
        };
        let num_w = (digits * (egui::TextStyle::Monospace.resolve(ui.style()).size / 12.))
            .clamp(46., (w - label_w - 36.).max(46.));
        let num_rect = Rect::from_min_max(pos2(row.right() - num_w, row.top()), row.max);
        let hit = Rect::from_min_max(
            row.min + vec2(label_w, 0.),
            pos2(num_rect.left() - 5., row.bottom()),
        );
        let bar = hit.shrink2(vec2(4., 0.));
        let mut handle = ui.interact(hit, id.with("track"), Sense::click_and_drag());
        let old = *value;
        let mut x = old.to_f64();
        if super::pointing(&handle) && span > 0. {
            if let Some(pos) = handle.interact_pointer_pos() {
                let t = ((pos.x - bar.left()) / bar.width().max(1.)).clamp(0., 1.);
                x = low + span * f64::from(t).powf(curve);
                // Give a bipolar control a reliably reachable centre.
                if matches!(track, Track::Balance) && (pos.x - bar.center().x).abs() < 2.5 {
                    x = (high + low) * 0.5;
                }
                let scale = 10f64.powi(decimals as i32);
                x = (x * scale).round() / scale;
            }
        }
        if handle.has_focus() && ui.is_enabled() {
            ui.input_mut(|i| {
                let mut key = |k| i.consume_key(egui::Modifiers::NONE, k);
                if key(Key::ArrowLeft) || key(Key::ArrowDown) {
                    x -= speed;
                }
                if key(Key::ArrowRight) || key(Key::ArrowUp) {
                    x += speed;
                }
                if key(Key::Home) {
                    x = low;
                }
                if key(Key::End) {
                    x = high;
                }
            });
        }
        if x != old.to_f64() && span > 0. {
            *value = T::from_f64(x.clamp(low, high));
        }
        // DragValue clamps even on a passive frame. Display out-of-range
        // imported values as authored and only clamp when actually edited.
        let mut display = *value;
        let limits = low.min(display.to_f64())..=high.max(display.to_f64());
        let field = number_at(
            ui,
            num_rect,
            DragValue::new(&mut display)
                .clamp_range(limits)
                .speed(speed)
                .max_decimals(decimals)
                .suffix(suffix),
        );
        if field.changed() {
            *value = T::from_f64(display.to_f64().clamp(low, high));
        }
        if *value != old {
            handle.mark_changed();
        }
        handle.widget_info(|| WidgetInfo::slider(value.to_f64(), label));
        if ui.is_rect_visible(row) {
            let held = handle.is_pointer_button_down_on() || field.dragged();
            let over =
                handle.hovered() || field.hovered() || field.has_focus() || handle.has_focus();
            let hover = fade(ui.ctx(), id.with("hover"), over, 0.12);
            let press = fade(ui.ctx(), id.with("down"), held, 0.07);
            let text = blend(
                ui.visuals().text_color(),
                ui.visuals().strong_text_color(),
                hover,
            );
            let label_rect =
                Rect::from_min_size(row.min, vec2((label_w - 4.).max(0.), row.height()));
            label_at(ui, label_rect, label, text);
            let t = if span > 0. {
                ((value.to_f64() - low) / span)
                    .clamp(0., 1.)
                    .powf(1. / curve) as f32
            } else {
                0.
            };
            paint(
                ui,
                bar,
                track,
                span,
                Grip {
                    t,
                    hover,
                    press,
                    focused: handle.has_focus(),
                },
            );
        }
        let handle = handle.on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
        if handle.has_focus() {
            handle.union(field)
        } else {
            field.union(handle)
        }
    }
}

pub(super) fn number_at(ui: &mut Ui, r: Rect, widget: DragValue<'_>) -> Response {
    let mut field = ui.child_ui(r, Layout::left_to_right(Align::Center));
    field.set_clip_rect(ui.clip_rect().intersect(r.expand(1.)));
    field.spacing_mut().interact_size = r.size();
    field.spacing_mut().button_padding = vec2(1., 0.);
    let fill = surface(ui, 0.065);
    let hot = blend(surface(ui, 0.105), accent(ui), 0.13);
    let key = accent(ui);
    let widgets = &mut field.visuals_mut().widgets;
    widgets.inactive.weak_bg_fill = fill;
    widgets.inactive.bg_stroke = Stroke::NONE;
    widgets.hovered.weak_bg_fill = hot;
    widgets.hovered.bg_stroke = Stroke::new(1_f32, key.gamma_multiply(0.6));
    widgets.hovered.expansion = 0.;
    widgets.active.expansion = 0.;
    field.add(widget)
}

struct Grip {
    t: f32,
    hover: f32,
    press: f32,
    focused: bool,
}

fn paint(ui: &Ui, rect: Rect, track: Track, span: f64, grip: Grip) {
    let Grip {
        t,
        hover,
        press,
        focused,
    } = grip;
    let p = ui.painter();
    let ink = ui.visuals().strong_text_color();
    let key = accent(ui);
    let color = blend(key, ink, 0.10 * hover + 0.08 * press);
    let rest = surface(ui, 0.16 + 0.05 * hover);
    let y = rect.center().y;
    let left = rect.left();
    let right = rect.right();
    let x = egui::lerp(left..=right, t);
    let thickness = 4. + 1.5 * hover;
    let bar = Rect::from_center_size(rect.center(), vec2(rect.width(), thickness));
    let active = |a: f32, b: f32| Rect::from_min_max(pos2(a, bar.top()), pos2(b, bar.bottom()));
    match track {
        Track::Size | Track::Taper => {
            let (a, b) = if matches!(track, Track::Taper) {
                (5., 0.9)
            } else {
                (0.9, 5.)
            };
            let wedge = |end, h, fill| {
                Shape::convex_polygon(
                    vec![
                        pos2(left, y - a),
                        pos2(end, y - h),
                        pos2(end, y + h),
                        pos2(left, y + a),
                    ],
                    fill,
                    Stroke::NONE,
                )
            };
            p.add(wedge(right, b, rest));
            if x > left {
                p.add(wedge(x, egui::lerp(a..=b, t), color));
            }
        }
        Track::Opacity(rgb) => {
            let area = Rect::from_center_size(rect.center(), vec2(rect.width(), 10.));
            let n = (area.width() / 5.).round().max(1.) as usize;
            let mut mesh = egui::Mesh::default();
            for i in 0..n {
                let a = egui::lerp(left..=right, i as f32 / n as f32);
                let b = egui::lerp(left..=right, (i + 1) as f32 / n as f32);
                for j in 0..2 {
                    let bg = if (i + j) % 2 == 0 {
                        Color32::from_gray(112)
                    } else {
                        Color32::from_gray(184)
                    };
                    let tint = blend(bg, rgb, (i as f32 + 0.5) / n as f32);
                    let top = area.top() + j as f32 * 5.;
                    mesh.add_colored_rect(
                        Rect::from_min_max(pos2(a, top), pos2(b, top + 5.)),
                        tint,
                    );
                }
            }
            p.add(mesh);
            p.rect_stroke(area, 1., Stroke::new(0.7_f32, rest));
        }
        Track::Steps => {
            let n = (span.round() as usize).max(1);
            let limit = (rect.width() / 4.).floor().clamp(3., 64.) as usize;
            let step = n.div_ceil(limit);
            for i in (0..=n).step_by(step) {
                let at = egui::lerp(left..=right, i as f32 / n as f32);
                let h = if (i / step).is_multiple_of(4) {
                    4.4
                } else {
                    2.5
                };
                p.vline(
                    at,
                    y - h..=y + h,
                    Stroke::new(2_f32, if at <= x { color } else { rest }),
                );
            }
        }
        Track::Amount | Track::Balance => {
            let start = if matches!(track, Track::Balance) {
                rect.center().x
            } else {
                left
            };
            p.rect_filled(bar, 3., rest);
            if (start - x).abs() > 0.1 {
                p.rect_filled(active(start.min(x), start.max(x)), 3., color);
            }
            if matches!(track, Track::Balance) {
                p.vline(
                    start,
                    y - 5.5..=y + 5.5,
                    Stroke::new(1_f32, super::muted(ui)),
                );
            }
        }
    }
    let grip = Rect::from_center_size(
        pos2(x, y),
        vec2(6. + hover * 1.5 + press, 13. + hover * 2.5),
    );
    let r = radius(ui).min(3.);
    if hover > 0. {
        p.rect_filled(
            grip.expand(3. + press),
            r + 3.,
            key.gamma_multiply(hover * 0.22),
        );
    }
    p.rect(grip, r, ink, Stroke::new(1_f32, ui.visuals().panel_fill));
    if focused {
        p.rect_stroke(grip.expand(1.5), r + 1., Stroke::new(1_f32, color));
    }
}
