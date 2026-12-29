//! Drawing and interaction shared by Properties pages. All paint is in logical
//! points and uses the live theme. Only decoration glides, never the edit.
mod fields;
mod icons;
mod rail;

pub(crate) use fields::{angle, number, pair};
pub(crate) use icons::Mark;
pub(crate) use rail::{Rail, Track};

use crate::panels::timeline_look::{fade, glide};
use crate::ui::{blend, chrome, clipped_label};
use egui::{
    pos2, vec2, Align, Color32, FontId, Layout, Rect, Response, Sense, Stroke, Ui, WidgetInfo,
    WidgetType,
};

pub(crate) fn accent(ui: &Ui) -> Color32 {
    let color = chrome(ui.ctx()).accent;
    if color == Color32::TRANSPARENT {
        ui.visuals().selection.bg_fill
    } else {
        color
    }
}

pub(crate) fn surface(ui: &Ui, amount: f32) -> Color32 {
    blend(ui.visuals().panel_fill, ui.visuals().text_color(), amount)
}

pub(crate) fn muted(ui: &Ui) -> Color32 {
    surface(ui, 0.74)
}

pub(crate) fn radius(ui: &Ui) -> f32 {
    ui.visuals().widgets.inactive.rounding.nw.min(10.0)
}

pub(crate) fn height(ui: &Ui) -> f32 {
    let minimum = if crate::touch::ENABLED { 32. } else { 24. };
    (ui.text_style_height(&egui::TextStyle::Body) + 7.).max(minimum)
}

fn font(ui: &Ui) -> FontId {
    egui::TextStyle::Body.resolve(ui.style())
}

fn name(ui: &Ui, rect: Rect, label: &str, color: Color32) {
    clipped_label(ui.painter(), rect, label, font(ui), color);
}

fn text_width(ui: &Ui, text: &str) -> f32 {
    ui.painter()
        .layout_no_wrap(text.to_owned(), font(ui), ui.visuals().text_color())
        .size()
        .x
}

/// A compact caption for a section with inline controls to its right.
pub(crate) fn title(ui: &mut Ui, mark: Mark, label: &str) -> Response {
    let natural = text_width(ui, label);
    let w = (natural + 25.).min(ui.available_width()).max(0.);
    let (rect, response) = ui.allocate_exact_size(vec2(w, height(ui)), Sense::hover());
    if ui.is_rect_visible(rect) {
        let color = ui.visuals().strong_text_color();
        let highlight = accent(ui);
        mark.paint(
            ui.painter(),
            Rect::from_center_size(pos2(rect.left() + 9., rect.center().y), vec2(17., 17.)),
            blend(highlight, color, 0.38),
            highlight,
        );
        name(
            ui,
            Rect::from_min_max(rect.min + vec2(23., 0.), rect.max),
            label,
            color,
        );
    }
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, label));
    if w < natural + 23. {
        response.on_hover_text(label)
    } else {
        response
    }
}

pub(crate) fn header(ui: &mut Ui, mark: Mark, label: &str) {
    ui.add_space(3.);
    ui.horizontal(|ui| {
        title(ui, mark, label);
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width().max(0.), 1.), Sense::hover());
        if r.width() > 14. {
            ui.painter().hline(
                r.x_range(),
                r.center().y,
                Stroke::new(1_f32, surface(ui, 0.105)),
            );
        }
    });
}

/// A caption plus a right-aligned action or readout. Reserve the action's
/// width first so even a very long symbol name cannot move it off screen.
pub(crate) fn bar<R>(ui: &mut Ui, mark: Mark, label: &str, action: impl FnOnce(&mut Ui) -> R) -> R {
    ui.add_space(2.);
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), height(ui)),
        Layout::right_to_left(Align::Center),
        |ui| {
            let result = action(ui);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                title(ui, mark, label);
            });
            result
        },
    )
    .inner
}

pub(crate) fn note(ui: &mut Ui, text: &str) {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 5.;
        let (r, _) = ui.allocate_exact_size(vec2(14., 16.), Sense::hover());
        let ink = muted(ui);
        Mark::Info.paint(ui.painter(), r, ink, ink);
        ui.add(egui::Label::new(egui::RichText::new(text).small().color(ink)).wrap(true));
    });
}

/// Leave room for the Properties scrollbar even when it expands on hover.
/// The preset list keeps its own visible thumb while there is more to see.
pub(crate) fn preset_list(
    ui: &mut Ui,
    id: impl std::hash::Hash,
    height: f32,
    contents: impl FnOnce(&mut Ui),
) {
    ui.scope(|ui| {
        let parent = ui.spacing().scroll;
        let gutter = if parent.floating {
            parent.bar_width + 4.
        } else {
            0.
        };
        let width = (ui.available_width() - gutter).max(0.);
        let style = ui.style().clone();
        let accent = accent(ui);
        let thumb = blend(accent, ui.visuals().text_color(), 0.32);
        let track = surface(ui, 0.11);
        ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
        let visuals = ui.visuals_mut();
        visuals.extreme_bg_color = track;
        visuals.widgets.inactive.bg_fill = thumb;
        visuals.widgets.hovered.bg_fill = accent;
        visuals.widgets.active.bg_fill = accent;
        let list = egui::ScrollArea::vertical()
            .id_source(id)
            .max_width(width)
            .max_height(height)
            .auto_shrink([false, true])
            .show_viewport(ui, |ui, viewport| {
                ui.set_style(style);
                // Clip on the first frame too, before egui knows the list overflows.
                let view = viewport.translate(ui.min_rect().min.to_vec2());
                ui.set_clip_rect(ui.clip_rect().intersect(view.expand2(vec2(1., 0.))));
                contents(ui);
            });
        let rect = list.inner_rect;
        let top = list.state.offset.y;
        let bottom = list.content_size.y - rect.height() - top;
        let paper = ui.visuals().panel_fill;
        if top > 0. {
            let edge = rect.with_max_y(rect.top() + top.min(10.));
            crate::ui::paint_gradient(ui.painter(), edge, 0., [paper, Color32::TRANSPARENT]);
        }
        if bottom > 0. {
            let edge = rect.with_min_y(rect.bottom() - bottom.min(14.));
            crate::ui::paint_gradient(ui.painter(), edge, 0., [Color32::TRANSPARENT, paper]);
        }
    });
}

pub(crate) fn action(ui: &mut Ui, mark: Mark, label: &str) -> Response {
    let limit = if ui.layout().main_wrap {
        ui.max_rect().width()
    } else {
        ui.available_width()
    };
    let natural = text_width(ui, label) + 32.;
    let w = natural.min(limit).max(22.);
    let (r, resp) = ui.allocate_exact_size(vec2(w, height(ui)), Sense::click());
    if ui.is_rect_visible(r) {
        let hot = fade(
            ui.ctx(),
            resp.id.with("hot"),
            resp.hovered() || resp.has_focus(),
            0.12,
        );
        let down = fade(
            ui.ctx(),
            resp.id.with("down"),
            resp.is_pointer_button_down_on(),
            0.07,
        );
        let a = accent(ui);
        let bg = blend(surface(ui, 0.06), a, hot * 0.18 + down * 0.1);
        let rect = r.shrink(down);
        ui.painter().rect_filled(rect, radius(ui), bg);
        let ink = ui.visuals().text_color();
        let size = 14. + hot - down;
        mark.paint(
            ui.painter(),
            Rect::from_center_size(pos2(r.left() + 13., r.center().y), vec2(size, size)),
            ink,
            a,
        );
        name(
            ui,
            Rect::from_min_max(r.min + vec2(24., 0.), r.max - vec2(3., 0.)),
            label,
            ink,
        );
    }
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, label));
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if w < natural {
        resp.on_hover_text(label)
    } else {
        resp
    }
}

fn label_width(ui: &Ui, label: &str, width: f32) -> f32 {
    if label.is_empty() {
        return 0.;
    }
    let pad = ui.spacing().item_spacing.x + 3.;
    let base = (width * 0.32).clamp(68., 100.);
    (text_width(ui, label) + pad)
        .max(base)
        .min((width * 0.48).max(0.))
}

fn label_at(ui: &mut Ui, rect: Rect, label: &str, ink: Color32) {
    if label.is_empty() {
        return;
    }
    name(ui, rect, label, ink);
    if text_width(ui, label) > rect.width() {
        ui.interact(rect, ui.auto_id_with(("label", label)), Sense::hover())
            .on_hover_text(label);
    }
}

/// Keep the control anchored to the right edge, including on the first
/// frame. Using the remaining width of a grid here would feed back on itself.
pub(crate) fn row<R>(ui: &mut Ui, label: &str, body: impl FnOnce(&mut Ui) -> R) -> R {
    let width = label_width(ui, label, ui.available_width());
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(
            vec2((width - ui.spacing().item_spacing.x).max(0.), height(ui)),
            Sense::hover(),
        );
        label_at(ui, rect, label, ui.visuals().text_color());
        body(ui)
    })
    .inner
}

/// The full row is clickable. An indeterminate switch sets the effect on
/// for the whole selection on its first click.
pub(crate) fn toggle(
    ui: &mut Ui,
    mark: Option<Mark>,
    label: &str,
    on: &mut bool,
    mixed: bool,
) -> Response {
    let (rect, mut response) = ui.allocate_exact_size(
        vec2(ui.available_width().max(36.), height(ui)),
        Sense::click(),
    );
    if response.clicked() {
        *on = mixed || !*on;
        response.mark_changed();
    }
    response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, *on, label));
    if ui.is_rect_visible(rect) {
        let id = response.id;
        let hover = fade(
            ui.ctx(),
            id.with("over"),
            response.hovered() || response.has_focus(),
            0.13,
        );
        let press = fade(
            ui.ctx(),
            id.with("press"),
            response.is_pointer_button_down_on(),
            0.07,
        );
        let active = if mixed && !response.changed() {
            0.5
        } else {
            fade(ui.ctx(), id.with("enabled"), *on, 0.16)
        };
        let painter = ui.painter();
        let base = ui.visuals().panel_fill;
        let ink = ui.visuals().text_color();
        let key = accent(ui);
        if hover > 0. {
            painter.rect_filled(
                rect.expand2(vec2(2., 0.)),
                radius(ui),
                blend(base, ink, 0.045 * hover + 0.024 * press),
            );
        }
        let color = blend(ink, ui.visuals().strong_text_color(), hover);
        let left = if let Some(mark) = mark {
            let size = 16. + 1.5 * hover - press;
            let r =
                Rect::from_center_size(pos2(rect.left() + 11., rect.center().y), vec2(size, size));
            mark.paint(
                painter,
                r,
                blend(muted(ui), ink, active + hover * (1. - active)),
                blend(muted(ui), key, 0.52 + active * 0.48),
            );
            25.
        } else {
            2.
        };
        let track =
            Rect::from_center_size(pos2(rect.right() - 16., rect.center().y), vec2(27., 15.));
        let text = Rect::from_min_max(rect.min + vec2(left, 0.), rect.max - vec2(36., 0.));
        name(ui, text, label, color);
        let bg = blend(blend(base, ink, 0.16 + 0.06 * hover), key, active);
        painter.rect_filled(track, 8., bg);
        let x = egui::lerp(track.left() + 7.5..=track.right() - 7.5, active);
        let knob = blend(ink, crate::theme::on_accent(key), active);
        let middle = pos2(x, track.center().y);
        if mixed && !response.changed() {
            painter.line_segment(
                [middle - vec2(4., 0.), middle + vec2(4., 0.)],
                Stroke::new(2_f32, knob),
            );
        } else {
            painter.circle_filled(middle, 4.65 + hover * 0.7 - press * 0.9, knob);
        }
        if response.has_focus() {
            painter.rect_stroke(track.expand(2.), 10., Stroke::new(1_f32, ink));
        }
    }
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if mixed {
        response.on_hover_text("Different settings in this selection. Click to enable for all.")
    } else {
        response
    }
}

pub(crate) fn switch(ui: &mut Ui, label: &str, on: &mut bool) -> Response {
    toggle(ui, None, label, on, false)
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Strip {
    Tabs(crate::settings::MenuButtons),
    Options,
    Shapes,
}

/// A shared sliding highlight, independent of a widget's screen position.
/// The label stays put while the highlight catches up with the selection.
pub(crate) fn choices<T: Copy + PartialEq>(
    ui: &mut Ui,
    value: &mut T,
    options: &[(T, &str, Option<Mark>)],
    style: Strip,
) -> bool {
    use crate::settings::MenuButtons;
    if options.is_empty() {
        return false;
    }
    let tabs = matches!(style, Strip::Tabs(_));
    let width = ui.available_width().max(14. * options.len() as f32);
    let h = height(ui) + if tabs { 7. } else { 1. };
    let (id, rect) = ui.allocate_space(vec2(width, h));
    let gap = 2.;
    let part = (width - gap * 2.) / options.len() as f32;
    let cell = |i: f32| {
        Rect::from_min_size(
            rect.min + vec2(gap + i * part, gap),
            vec2(part, h - 2. * gap),
        )
    };
    let old = *value;
    let responses = options
        .iter()
        .enumerate()
        .map(|(i, (option, text, _))| {
            let resp = ui.interact(cell(i as f32), id.with(i), Sense::click());
            if resp.clicked() {
                *value = *option;
            }
            resp.widget_info(|| {
                WidgetInfo::selected(WidgetType::SelectableLabel, *value == *option, *text)
            });
            resp
        })
        .collect::<Vec<_>>();
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let key = accent(ui);
        let round = radius(ui);
        let base = surface(ui, 0.045);
        painter.rect_filled(rect, round + 1., base);
        if let Some(index) = options.iter().position(|(v, _, _)| *v == *value) {
            let i = glide(
                ui.ctx(),
                id.with(("picked", options.len())),
                index as f32,
                0.19,
            );
            let active = cell(i).shrink2(vec2(0.5, 0.));
            painter.rect_filled(
                active,
                round,
                blend(surface(ui, 0.105), key, if tabs { 0.21 } else { 0.17 }),
            );
            if tabs {
                let y = rect.bottom() - 1.;
                let center = active.center().x;
                let w = (active.width() * 0.33).clamp(6., 44.);
                painter.line_segment(
                    [pos2(center - w, y), pos2(center + w, y)],
                    Stroke::new(2_f32, key),
                );
            }
        }
        for (i, ((v, text, mark), resp)) in options.iter().zip(responses).enumerate() {
            let cell = cell(i as f32);
            let hover = fade(
                ui.ctx(),
                resp.id.with("hover"),
                resp.hovered() || resp.has_focus(),
                0.12,
            );
            let press = fade(
                ui.ctx(),
                resp.id.with("press"),
                resp.is_pointer_button_down_on(),
                0.07,
            );
            let picked = fade(ui.ctx(), resp.id.with("chosen"), *value == *v, 0.13);
            if hover > 0. {
                painter.rect_filled(
                    cell.shrink(press),
                    round,
                    ui.visuals().text_color().gamma_multiply(0.055 * hover),
                );
            }
            let ink = blend(
                muted(ui),
                ui.visuals().strong_text_color(),
                picked.max(hover),
            );
            let f = font(ui);
            let galley = painter.layout_no_wrap(text.to_string(), f.clone(), ink);
            let text_w = galley.size().x;
            let icon = mark.is_some() && style != Strip::Tabs(MenuButtons::Text);
            let both = icon && text_w + 28. <= part;
            let show_text = style != Strip::Shapes
                && style != Strip::Tabs(MenuButtons::Icons)
                && (!icon || both || (tabs && *value == *v && text_w + 5. <= part));
            let show_icon = icon && (!show_text || both);
            let mut c = cell.center() + vec2(0., press * 0.75);
            if show_icon {
                let size = ((if tabs {
                    16.
                } else if style == Strip::Shapes {
                    17.
                } else {
                    15.
                }) + hover * 1.35
                    - press)
                    .min(part - 3.);
                let mid = if show_text {
                    c - vec2((text_w + 5.) * 0.5, 0.)
                } else {
                    c
                };
                let icon_ink = if style == Strip::Shapes && *value == *v {
                    blend(key, ink, 0.36)
                } else {
                    ink
                };
                mark.unwrap().paint(
                    painter,
                    Rect::from_center_size(mid, vec2(size, size)),
                    icon_ink,
                    blend(ink, key, 0.55 + 0.45 * picked),
                );
                c.x += 10.5;
            }
            if show_text {
                if text_w <= part - 4. {
                    painter.galley(c - galley.size() * 0.5, galley, ink);
                } else {
                    clipped_label(painter, cell.shrink2(vec2(3., 0.)), text, f, ink);
                }
            }
            if resp.has_focus() {
                painter.rect_stroke(cell, round, Stroke::new(1_f32, key));
            }
            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            if !show_text || text_w > part - 4. {
                resp.on_hover_text(*text);
            }
        }
    }
    old != *value
}

/// One undo point on the first keystroke, without copying a project just
/// because its name received focus.
pub(super) fn first_text_edit(ui: &Ui, response: &Response) -> bool {
    let id = response.id.with("text_edited");
    let focused = response.has_focus();
    let gained = response.gained_focus();
    ui.data_mut(|data| {
        let first = gained || !data.get_temp::<bool>(id).unwrap_or(false);
        if !focused || gained {
            data.remove::<bool>(id);
        }
        if response.changed() && focused {
            data.insert_temp(id, true);
        }
        first && response.changed()
    })
}

/// Very short pen taps can start and end within one UI frame.
fn pointing(r: &Response) -> bool {
    r.enabled()
        && ((r.is_pointer_button_down_on() && r.ctx.input(|i| i.pointer.primary_down()))
            || r.clicked_by(egui::PointerButton::Primary)
            || r.drag_stopped_by(egui::PointerButton::Primary))
}

fn gesture_id() -> egui::Id {
    egui::Id::new("inspector_pointer_gesture")
}

/// egui clears press_start_time before dispatching the final pointer
/// position. Start a new group on press and keep it alive through release.
pub(crate) fn begin_gesture(ui: &Ui) {
    if ui.input(|i| i.pointer.primary_pressed()) {
        let frame = ui.ctx().frame_nr();
        ui.data_mut(|d| d.insert_temp(gesture_id(), frame));
    }
}

/// Call only for a real change. A track jumps on press, before the drag
/// threshold, and may also change on release. All phases belong to one
/// undo step, even if the first edit materializes a new key.
pub(crate) fn first_change(ui: &Ui) -> bool {
    if !ui.input(|i| i.pointer.primary_down() || i.pointer.primary_released()) {
        return true;
    }
    ui.data_mut(|d| {
        let Some(start) = d.get_temp::<u64>(gesture_id()) else {
            return true;
        };
        let snapshot = gesture_id().with("snapshot");
        if d.get_temp::<u64>(snapshot) == Some(start) {
            return false;
        }
        d.insert_temp(snapshot, start);
        true
    })
}

pub(crate) fn hover(ui: &Ui, response: &Response) -> f32 {
    fade(
        ui.ctx(),
        response.id.with("over"),
        response.hovered() || response.has_focus(),
        0.12,
    )
}
