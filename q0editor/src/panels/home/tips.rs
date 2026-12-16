//! One line on Home. Titles, topics and the full list live in the search popup.
mod catalog;
#[cfg(test)]
mod tests;

use super::{accent, blend, paint_icon, EditorApp, Icon};
use catalog::{Tip, Topic, TIPS};
use egui::{pos2, vec2, Align2, Color32, FontId, Id, Rect, Response, Sense, Stroke, Ui, Vec2};
use std::time::SystemTime;

pub(super) const HEIGHT: f32 = 26.;

#[derive(Clone)]
struct Deck {
    current: usize,
    filter: Option<Topic>,
    search: String,
}

impl Deck {
    fn today() -> Self {
        let day = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() / 86400);
        Self {
            current: day as usize % TIPS.len(),
            filter: None,
            search: String::new(),
        }
    }

    fn indices(&self) -> impl Iterator<Item = usize> {
        let topic = self.filter;
        TIPS.iter()
            .enumerate()
            .filter(move |(_, t)| topic.is_none_or(|f| f == t.topic))
            .map(|(i, _)| i)
    }

    fn filter(&mut self, topic: Option<Topic>) {
        self.filter = topic;
        self.search.clear();
        if topic.is_some_and(|f| TIPS[self.current].topic != f) {
            self.current = self.indices().next().unwrap_or(0);
        }
    }
}

fn action(ui: &mut Ui, rect: Rect, label: &str, color: Color32) -> Response {
    let r = ui
        .interact(rect, ui.id().with(label), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, label));
    let hover = crate::ui::hover_strength(ui, &r);
    if hover > 0. {
        ui.painter()
            .rect_filled(rect, 5., color.gamma_multiply(0.12 * hover));
    }
    r.on_hover_text(label)
}

fn bulb(p: &egui::Painter, rect: Rect, color: Color32) {
    let c = rect.center() - vec2(0., 1.5);
    let stroke = Stroke::new(1.45_f32, color);
    p.circle(c, 4.7, color.gamma_multiply(0.18), stroke);
    for (y, w) in [(6.2, 2.6), (8.5, 1.5)] {
        p.line_segment([c + vec2(-w, y), c + vec2(w, y)], stroke);
    }
    for i in -4..=0 {
        let ray = Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_4);
        p.line_segment([c + ray * 7., c + ray * 9.], stroke);
    }
}

fn sentence(app: &EditorApp, ui: &mut Ui, tip: &Tip, rect: Rect) {
    let ink = ui.visuals().strong_text_color();
    let base = app.settings.theme.deep_bg.to_color32();
    let text = blend(base, ink, 0.75);
    let p = ui.painter_at(rect);
    let layout = |value: &str| {
        let mut job = egui::text::LayoutJob::simple_singleline(
            value.to_owned(),
            FontId::proportional(13.5),
            text,
        );
        job.wrap.max_width = rect.width();
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        p.layout_job(job)
    };
    let mut line = layout(tip.detail);
    let compact = line.elided;
    if compact {
        line = layout(tip.title);
    }
    let end = rect.left() + line.size().x;
    p.galley(
        rect.left_center() - vec2(0., line.size().y * 0.5),
        line,
        text,
    );

    // Keep the entire sentence even if a custom key binding is too long to fit beside it.
    let shortcut = tip.shortcut(&app.settings.hotkeys);
    let mut more = compact;
    if !shortcut.is_empty() && (compact || tip.is_command()) {
        let key = p.layout_no_wrap(shortcut.clone(), FontId::monospace(11.5), text);
        let cap = Rect::from_min_size(
            pos2(end + 9., rect.center().y - 9.),
            vec2(key.size().x + 12., 18.),
        );
        if cap.right() <= rect.right() {
            p.rect_filled(cap, 4., blend(base, ink, 0.099));
            p.galley(cap.center() - key.size() * 0.5, key, text);
        } else {
            more = true;
        }
    }

    let popup = ui.id().with("read_tip");
    if !more {
        ui.memory_mut(|m| {
            if m.is_popup_open(popup) {
                m.close_popup();
            }
        });
        return;
    }
    let read = ui
        .interact(rect, ui.id().with("summary"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if read.clicked() {
        ui.memory_mut(|m| m.toggle_popup(popup));
    }
    egui::popup::popup_above_or_below_widget(ui, popup, &read, egui::AboveOrBelow::Above, |ui| {
        ui.set_width((ui.ctx().screen_rect().width() - 48.).clamp(120., 360.));
        ui.label(tip.detail);
        if !shortcut.is_empty() {
            ui.monospace(shortcut);
        }
    });
}

pub(super) fn show(app: &EditorApp, ui: &mut Ui) {
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), HEIGHT), Sense::hover());
    if !ui.is_rect_visible(row) {
        return;
    }
    let id = ui.id().with("home_tips");
    let mut deck = ui
        .data(|d| d.get_temp::<Deck>(id))
        .unwrap_or_else(Deck::today);
    let old = deck.current;
    let items: Vec<_> = deck.indices().collect();
    let i = items.iter().position(|&v| v == old).unwrap_or(0);
    let n = items.len();
    let ink = ui.visuals().strong_text_color();
    let dim = blend(app.settings.theme.deep_bg.to_color32(), ink, 0.61);
    let mark = blend(
        accent(app),
        ink,
        if ui.visuals().dark_mode { 0.28 } else { 0.1 },
    );
    let p = ui.painter_at(row);
    let side = HEIGHT.min(row.width() / 4.);
    let button = |x| Rect::from_center_size(pos2(x, row.center().y), vec2(side, HEIGHT));
    let lamp = button(row.left() + side / 2.);
    if action(ui, lamp, "Random tip", mark).clicked() && n > 1 {
        let seed = ui
            .input(|i| i.time)
            .to_bits()
            .wrapping_mul(0x9e3779b97f4a7c15)
            >> 32;
        deck.current = items[(i + 1 + seed as usize % (n - 1)) % n];
    }
    bulb(&p, lamp, mark);

    let next = button(row.right() - side / 2.);
    let count_w = if row.width() >= 560. { 56. } else { 0. };
    let prev = button(next.left() - count_w - side / 2.);
    if count_w > 0. {
        p.text(
            next.left_center() - vec2(count_w / 2., 0.),
            Align2::CENTER_CENTER,
            format!("{:02} / {:02}", i + 1, n),
            FontId::monospace(11.5),
            dim,
        );
    }
    for (r, icon, label, target) in [
        (prev, Icon::Previous, "Previous tip", (i + n - 1) % n),
        (next, Icon::Next, "Next tip", (i + 1) % n),
    ] {
        let r_hit = action(ui, r, label, dim);
        if r_hit.clicked() {
            deck.current = items[target];
        }
        paint_icon(
            &p,
            r.shrink(5.5),
            icon,
            if r_hit.hovered() { ink } else { dim },
        );
    }

    let search = button(prev.left() - side / 2.);
    let popup = id.with("list");
    let list = action(ui, search, "Browse and search tips", dim);
    if list.clicked() {
        deck.search.clear();
        ui.memory_mut(|m| m.toggle_popup(popup));
    }
    let open = ui.memory(|m| m.is_popup_open(popup));
    paint_icon(
        &p,
        search.shrink(5.5),
        Icon::Search,
        if open || deck.filter.is_some() {
            mark
        } else if list.hovered() {
            ink
        } else {
            dim
        },
    );
    let copy = Rect::from_min_max(
        lamp.right_top() + vec2(4., 0.),
        search.left_bottom() - vec2(6., 0.),
    );
    if copy.width() > 10. {
        sentence(app, ui, &TIPS[old], copy);
    }
    if open {
        browser(app, ui, popup, &list, &mut deck);
    }
    if old != deck.current {
        ui.ctx().request_repaint();
    }
    ui.data_mut(|d| d.insert_temp(id, deck));
}

fn matches(tip: &Tip, shortcut: &str, query: &str) -> bool {
    if query.trim().is_empty() {
        return true;
    }
    let text = format!(
        "{} {} {} {}",
        tip.topic.name(),
        tip.title,
        tip.detail,
        shortcut
    )
    .to_lowercase();
    let text = text.replace(" + ", "+");
    query
        .to_lowercase()
        .replace(" + ", "+")
        .split_whitespace()
        .all(|part| text.contains(part))
}

fn browser(app: &EditorApp, ui: &Ui, id: Id, button: &Response, deck: &mut Deck) {
    let screen = ui.ctx().screen_rect();
    let width = (screen.width() - 46.).clamp(145., 460.);
    let mut close = ui.input(|i| i.key_pressed(egui::Key::Escape));
    let anchor = pos2(button.rect.right(), button.rect.top() - 7.);
    let panel = egui::Area::new(id.with("panel"))
        .order(egui::Order::Foreground)
        .pivot(Align2::RIGHT_BOTTOM)
        .fixed_pos(anchor)
        .constrain(true)
        .show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style())
                .inner_margin(12.)
                .rounding(10.)
                .show(ui, |ui| {
                    ui.set_width(width);
                    // Reserve the list on the first pass too, while egui is measuring this bottom-anchored area.
                    ui.set_max_height((screen.height() - 46.).max(180.));
                    ui.spacing_mut().item_spacing = vec2(5., 6.);
                    let field =
                        crate::ui::search_field(ui, &mut deck.search, "Search tips or shortcuts");
                    if button.clicked() {
                        field.request_focus();
                    }
                    let mut reset = field.changed();
                    ui.horizontal_wrapped(|ui| {
                        for option in std::iter::once(None).chain(Topic::ALL.map(Some)) {
                            if ui
                                .selectable_label(
                                    deck.filter == option,
                                    option.map_or("All tips", Topic::name),
                                )
                                .clicked()
                            {
                                deck.filter(option);
                                reset = true;
                            }
                        }
                    });
                    let height = (screen.height() - ui.min_rect().height() - 65.).clamp(82., 310.);
                    let mut scroll = egui::ScrollArea::vertical()
                        .id_source(id.with("results"))
                        .max_height(height)
                        .auto_shrink([false, false]);
                    if reset {
                        scroll = scroll.vertical_scroll_offset(0.);
                    }
                    scroll.show(ui, |ui| {
                        let mut found = false;
                        let ink = ui.visuals().strong_text_color();
                        let bg = app.settings.theme.deep_bg.to_color32();
                        for i in deck.indices() {
                            let tip = &TIPS[i];
                            let shortcut = tip.shortcut(&app.settings.hotkeys);
                            if !matches(tip, &shortcut, &deck.search) {
                                continue;
                            }
                            found = true;
                            let w = ui.available_width() - 9.;
                            let p = ui.painter().clone();
                            let keys = p.layout_no_wrap(
                                shortcut,
                                FontId::monospace(11.),
                                ui.visuals().text_color(),
                            );
                            let title = p.layout(
                                tip.title.into(),
                                FontId::proportional(14.5),
                                ink,
                                (w - keys.size().x - 34.).max(64.),
                            );
                            let body = p.layout(
                                tip.detail.into(),
                                FontId::proportional(13.),
                                blend(bg, ink, 0.72),
                                w - 22.,
                            );
                            let (rect, r) = ui.allocate_exact_size(
                                vec2(w, title.size().y + body.size().y + 17.),
                                Sense::click(),
                            );
                            let r = r.on_hover_cursor(egui::CursorIcon::PointingHand);
                            if r.clicked() {
                                deck.current = i;
                                close = true;
                            }
                            if ui.is_rect_visible(rect) {
                                let active = i == deck.current;
                                let fill = if active {
                                    blend(bg, accent(app), 0.18)
                                } else {
                                    blend(bg, ink, 0.053)
                                };
                                p.rect_filled(
                                    rect,
                                    6.,
                                    if r.hovered() {
                                        blend(fill, ink, 0.075)
                                    } else {
                                        fill
                                    },
                                );
                                let pos = rect.min + vec2(11., 7.);
                                p.galley(pos + vec2(0., title.size().y + 3.), body, ink);
                                p.galley(pos, title, ink);
                                p.galley(
                                    rect.right_top() + vec2(-keys.size().x - 11., 9.),
                                    keys,
                                    ink,
                                );
                            }
                        }
                        if !found {
                            ui.weak("No matching tips. Try another topic or a shorter search.");
                        }
                    });
                });
        });
    if close || (!button.clicked() && panel.response.clicked_elsewhere()) {
        ui.memory_mut(|m| m.close_popup());
        ui.ctx().request_repaint();
    }
}
