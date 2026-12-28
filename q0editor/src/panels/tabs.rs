use crate::settings::{UiDensity, UiStyle};
use crate::ui::{blend, Chrome};
use crate::ui::{icon_button, icon_toggle, Icon};
use egui::{pos2, vec2, Context, Frame, Rect, Stroke, Ui};

use crate::app::{Action, DocumentTabSummary, EditorApp};
use crate::dock_look::glide;

pub fn render(app: &mut EditorApp, ctx: &Context) {
    let padding = match app.settings.theme.ui_density {
        UiDensity::Compact => 1.0,
        UiDensity::Normal => 3.0,
        UiDensity::Roomy => 5.0,
    };
    egui::TopBottomPanel::top("document_tabs")
        .resizable(false)
        .show_separator_line(false)
        .frame(Frame::side_top_panel(&ctx.style()).fill(egui::Color32::TRANSPARENT))
        .exact_height(36.0 + 2.0 * padding)
        .show(ctx, |ui| {
            ui.add_space(padding);
            strip(app, ui);
        });
}

/// Home, new document, and a tab for every open document, in one row.
pub(crate) fn strip(app: &mut EditorApp, ui: &mut Ui) {
    ui.horizontal(|ui| {
        if icon_toggle(ui, Icon::Home, "Home", app.home_visible()).clicked() {
            app.queue(Action::ShowHome);
        }
        if icon_button(
            ui,
            Icon::Add,
            &app.settings
                .hotkeys
                .hint(crate::hotkeys::ShortcutCommand::NewProject, "New project"),
        )
        .clicked()
        {
            app.queue(Action::NewProject);
        }
        ui.separator();
        let summaries = app.document_tab_summaries();
        let mut scroll = egui::ScrollArea::horizontal()
            .id_source("project_tab_scroll")
            .auto_shrink([false, true])
            .drag_to_scroll(crate::touch::ENABLED)
            .show_viewport(ui, |ui, viewport| row(app, ui, &summaries, viewport));
        if let Some(pointer_x) = scroll.inner {
            let bar = scroll.inner_rect;
            let edge = (bar.width() * 0.24).clamp(1., 44.);
            let speed = |d: f32| (1. - d / edge).clamp(0., 1.).powi(2);
            let direction = speed(bar.right() - pointer_x) - speed(pointer_x - bar.left());
            let dt = ui.input(|i| i.stable_dt.min(0.05));
            let max = (scroll.content_size.x - bar.width()).max(0.);
            let x = (scroll.state.offset.x + 850. * direction * dt).clamp(0., max);
            if x != scroll.state.offset.x {
                scroll.state.offset.x = x;
                scroll.state.store(ui.ctx(), scroll.id);
                ui.ctx().request_repaint();
            }
        }
    });
}

struct Tab<'a> {
    doc: &'a DocumentTabSummary,
    key: egui::Id,
    title: std::sync::Arc<egui::Galley>,
    // Slot in unscrolled coordinates, independent of the animation.
    left: f32,
    width: f32,
}

struct Drag {
    source: usize,
    target: usize,
    left: f32,
    released: bool,
}

impl Drag {
    fn read(ui: &Ui, tabs: &[Tab<'_>], row: Rect, viewport: Rect) -> Option<Self> {
        let ctx = ui.ctx();
        let id = ctx.dragged_id().or_else(|| ctx.drag_stopped_id())?;
        let source = tabs.iter().position(|tab| tab.key == id)?;
        let (down, released, focused) = ui.input(|i| {
            (
                i.pointer.primary_down(),
                i.pointer.primary_released(),
                i.focused,
            )
        });
        if !focused || ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            ctx.stop_dragging();
            return None;
        }
        let pointer = ctx.pointer_interact_pos()?;
        if (!down && !released) || (pointer.y - row.center().y).abs() > row.height() + 16. {
            return None;
        }
        let grabbed = ui.data(|d| d.get_temp::<f32>(id.with("grab")))?;
        let width = tabs[source].width;
        let left = (pointer.x - row.left() - grabbed).clamp(
            viewport.left(),
            (viewport.right() - width).max(viewport.left()),
        );
        // Compare the leading edge to each neighbour's original midpoint.
        // A neighbour sliding under the pointer cannot toggle its own target.
        let target = tabs
            .iter()
            .enumerate()
            .filter(|(i, tab)| {
                let edge = if *i < source { left } else { left + width };
                *i != source && edge > tab.left + tab.width * 0.5
            })
            .count();
        Some(Self {
            source,
            target,
            left,
            released,
        })
    }

    fn slot(&self, tabs: &[Tab<'_>], i: usize, gap: f32) -> f32 {
        let stride = tabs[self.source].width + gap;
        let left = tabs[i].left;
        if i == self.source {
            let end = &tabs[self.target];
            end.left
                + if self.target > i {
                    end.width - tabs[i].width
                } else {
                    0.
                }
        } else if i > self.source && i <= self.target {
            left - stride
        } else if i < self.source && i >= self.target {
            left + stride
        } else {
            left
        }
    }
}

/// The document order changes only on release. During the gesture we
/// animate the gap and paint the lifted tab last, above its neighbours.
fn row(
    app: &mut EditorApp,
    ui: &mut Ui,
    docs: &[DocumentTabSummary],
    viewport: Rect,
) -> Option<f32> {
    let ch = crate::ui::chrome(ui.ctx());
    let gap = ui.spacing().item_spacing.x;
    let inset = document_frame(ui, ch, false).inner_margin.left;
    let mut x = 0.;
    let tabs: Vec<_> = docs
        .iter()
        .map(|doc| {
            let title = document_title(ui, &doc.title);
            let width = inset * 2.
                + 12.
                + gap * 2.
                + title.size().x.max(65.)
                + 8.
                + crate::ui::ICON_CONTROL_SIZE
                + if doc.dirty { 6. + gap } else { 0. };
            let key = ui.make_persistent_id(("document_tab", doc.id));
            let left = x;
            x += width + gap;
            Tab {
                doc,
                key,
                title,
                left,
                width,
            }
        })
        .collect();
    let (row, _) = ui.allocate_exact_size(vec2((x - gap).max(0.), 30.), egui::Sense::hover());
    let drag = Drag::read(ui, &tabs, row, viewport);
    let held = drag.as_ref().map(|d| d.source);
    // Keep the returning tab on top until its shadow has faded, including
    // when dropping to the left or cancelling a drag.
    let landing = ui.id().with("document_landing");
    let front = held.or_else(|| {
        let key = ui.data(|d| d.get_temp::<egui::Id>(landing))?;
        tabs.iter().position(|tab| tab.key == key)
    });
    if let Some(d) = &drag {
        let tab = &tabs[d.source];
        ui.data_mut(|data| data.insert_temp(landing, tab.key));
        let slot = Rect::from_min_size(
            row.min + vec2(d.slot(&tabs, d.source, gap), 0.),
            vec2(tab.width, row.height()),
        );
        ui.painter().rect_filled(
            slot,
            document_frame(ui, ch, false).rounding,
            ch.accent.gamma_multiply(0.13),
        );
        if d.released {
            if d.source != d.target {
                app.queue(Action::MoveDocumentTab(tab.doc.id, d.target));
            }
        } else {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }
    }
    for i in (0..tabs.len()).filter(|i| Some(*i) != front).chain(front) {
        let tab = &tabs[i];
        let picked = held == Some(i);
        let (goal, period) = match &drag {
            Some(d) if picked && !d.released => (d.left, 0.08),
            Some(d) => (d.slot(&tabs, i, gap), 0.16),
            None => (tab.left, 0.16),
        };
        let left = glide(ui.ctx(), tab.key.with("left"), goal, period).0;
        let lift = ui
            .ctx()
            .animate_bool_with_time(tab.key.with("lift"), picked, 0.13);
        if Some(i) == front && !picked && lift <= 0. {
            ui.data_mut(|data| data.remove::<egui::Id>(landing));
        }
        let rect = Rect::from_min_size(
            row.min + vec2(left, -2. * lift),
            vec2(tab.width, row.height()),
        );
        if let Some(action) = tab.show(ui, ch, rect, lift, drag.is_none()) {
            app.queue(action);
        }
    }
    drag.filter(|d| !d.released)
        .and_then(|_| ui.ctx().pointer_interact_pos().map(|p| p.x))
}

impl Tab<'_> {
    fn show(&self, ui: &mut Ui, ch: Chrome, rect: Rect, lift: f32, idle: bool) -> Option<Action> {
        let tab = self.doc;
        let frame = document_frame(ui, ch, tab.active);
        let inset = frame.inner_margin.left;
        let size = crate::ui::ICON_CONTROL_SIZE;
        let close_rect = Rect::from_center_size(
            pos2(rect.right() - inset - size * 0.5, rect.center().y),
            vec2(size, size),
        );
        let mut body = rect;
        body.max.x = close_rect.left();
        // On touch, reserve title swipes for panning a long row. The grip
        // still reorders, and tapping either part still selects the tab.
        let mut handle = body;
        if crate::touch::ENABLED {
            handle.max.x = body.left() + inset + 12. + ui.spacing().item_spacing.x;
        }
        let mut response = ui.interact(handle, self.key, egui::Sense::click_and_drag());
        if crate::touch::ENABLED {
            body.min.x = handle.right();
            response |= ui.interact(body, self.key.with("title"), egui::Sense::click());
        }
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, tab.active, &tab.title)
        });
        if response.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_pressed()) {
            if let Some(pos) = ui.input(|i| i.pointer.press_origin()) {
                ui.data_mut(|d| d.insert_temp(self.key.with("grab"), pos.x - rect.left()));
            }
        }
        let close = ui.interact(close_rect, self.key.with("close"), egui::Sense::click());
        close.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, "Close document tab")
        });
        if idle {
            response = response
                .on_hover_cursor(egui::CursorIcon::Grab)
                .on_hover_ui(|ui| {
                    let path = tab
                        .path
                        .as_ref()
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|| "Unsaved project".into());
                    ui.label(path);
                    if tab.dirty {
                        ui.label("Unsaved changes");
                    }
                    ui.weak("Drag to reorder tabs");
                });
        }
        let action = if idle && response.clicked() {
            Some(Action::SwitchDocumentTab(tab.id))
        } else if idle && close.clicked() {
            Some(Action::CloseDocumentTab(tab.id))
        } else {
            None
        };
        if !ui.is_rect_visible(rect) {
            return action;
        }

        let hover = ui.ctx().animate_bool_with_time(
            self.key.with("hover"),
            idle && (response.hovered() || response.has_focus() || close.hovered()),
            0.12,
        );
        let p = ui.painter();
        let fill = blend(frame.fill, ui.visuals().text_color(), hover * 0.07);
        if lift > 0. {
            for (spread, alpha) in [(3., 20.), (1., 48.)] {
                p.rect_filled(
                    rect.expand(spread).translate(vec2(0., 2. * lift)),
                    frame.rounding,
                    egui::Color32::from_black_alpha((alpha * lift) as u8),
                );
            }
        }
        p.rect_filled(rect, frame.rounding, blend(fill, ch.accent, 0.13 * lift));
        if lift > 0. {
            p.rect_stroke(
                rect,
                frame.rounding,
                Stroke::new(1.0_f32, ch.accent.gamma_multiply(lift * 0.75)),
            );
        }
        if tab.active {
            mark_active(ui, ch, rect);
        }
        let gap = ui.spacing().item_spacing.x;
        let center = rect.center().y;
        let grip = Rect::from_center_size(pos2(rect.left() + inset + 6., center), vec2(12., 16.));
        crate::ui::paint_icon(
            p,
            grip,
            Icon::Grip,
            blend(ui.visuals().weak_text_color(), ch.accent, hover.max(lift)),
        );
        let mut x = grip.right() + gap;
        if tab.dirty {
            p.circle_filled(pos2(x + 3., center), 2.5, ui.visuals().text_color());
            x += 6. + gap;
        }
        p.galley(
            pos2(x + 4., center - self.title.size().y * 0.5),
            self.title.clone(),
            ui.visuals().text_color(),
        );
        crate::ui::paint_control(ui, &close, close_rect.shrink(1.), 6., false);
        crate::ui::paint_icon(
            p,
            close_rect.shrink(5.),
            Icon::Close,
            ui.style().interact(&close).fg_stroke.color,
        );
        if idle {
            close
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text("Close document tab");
        }
        action
    }
}

fn document_frame(ui: &Ui, ch: Chrome, active: bool) -> Frame {
    let (radius, inset) = match ch.ui_style {
        UiStyle::Modern => (7.0, 8.0),
        UiStyle::ClassicFlash => (2.0, 5.0),
        UiStyle::ProStudio => (0.0, 6.0),
        UiStyle::RetroBevel => (0.0, 6.0),
        UiStyle::GlassSoft => (16.0, 10.0),
        UiStyle::Industrial => (1.0, 5.0),
        UiStyle::MinimalFlat => (0.0, 4.0),
    };
    let bg = ui.visuals().panel_fill;
    Frame::none()
        .rounding(radius)
        .inner_margin(egui::Margin::symmetric(inset, 2.0))
        .fill(if active {
            blend(bg, ui.visuals().selection.bg_fill, 0.18)
        } else {
            bg
        })
}

fn mark_active(ui: &Ui, ch: Chrome, r: Rect) {
    let p = ui.painter();
    let ink = ch.accent;
    match ch.ui_style {
        UiStyle::GlassSoft => {
            p.rect_stroke(r, r.height() * 0.5, Stroke::new(1.0_f32, ink));
        }
        UiStyle::ClassicFlash | UiStyle::RetroBevel => {
            crate::ui::paint_bevel(
                p,
                r,
                false,
                ch.ui_style == UiStyle::RetroBevel,
                ch.dark,
                ch.stroke_dark,
            );
        }
        UiStyle::Industrial => {
            p.rect_stroke(r, 1.0, Stroke::new(1.0_f32, ch.stroke_dark));
            p.vline(
                r.left() + 2.5,
                r.top() + 4.0..=r.bottom() - 4.0,
                Stroke::new(3.0_f32, ink),
            );
        }
        UiStyle::Modern | UiStyle::MinimalFlat | UiStyle::ProStudio => {
            let (y, margin) = if ch.ui_style == UiStyle::ProStudio {
                (r.top() + 1.0, 0.0)
            } else {
                (r.bottom() - 1.0, 6.0)
            };
            p.hline(
                r.left() + margin..=r.right() - margin,
                y,
                Stroke::new(2.0_f32, ink),
            );
        }
    }
}

// Measure and draw the same galley. A second wrap at the measured width
// could lose the extension to an ellipsis after subpixel rounding.
fn document_title(ui: &Ui, text: &str) -> std::sync::Arc<egui::Galley> {
    let color = ui.visuals().text_color();
    let mut job = egui::text::LayoutJob::simple_singleline(
        text.to_owned(),
        egui::TextStyle::Button.resolve(ui.style()),
        color,
    );
    job.wrap.max_width = 180.0;
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    ui.painter().layout_job(job)
}

#[cfg(test)]
mod tests;
