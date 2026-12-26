//! Tab focus and dispatch for the Properties panel. The floating frame picker
//! shares symbol playback and keyframe editing with the placement inspector.

mod effects;
mod layer;
mod paint;
mod placement;
mod selection;
mod stage;
mod tools;

pub(crate) use placement::render_frame_picker;

use egui::{ScrollArea, Ui};

use crate::app::EditorApp;
use crate::state::{Selection, Tool};

/// The Properties panel's pages, as tabs along its top. The panel brings
/// forward the page of what was just worked with: picking something shows
/// its page, picking a tool the tool's, clicking away the stage's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tab {
    Selection,
    Tool,
    #[default]
    Stage,
    Layer,
}

/// What the panel saw last frame, to tell what was just touched.
#[derive(Clone, Debug, PartialEq)]
struct Seen {
    selection: Selection,
    tool: Tool,
    /// The selection page's name, `None` when nothing is selected.
    context: Option<&'static str>,
}

/// The page to show this frame.
fn follow_focus(stored: Option<Tab>, before: Option<&Seen>, now: &Seen) -> Tab {
    // With a drawing tool in hand its page comes first; with a pointer, the
    // selection's, or the stage's when nothing is picked.
    let resting = if !pointer_tool(now.tool) {
        Tab::Tool
    } else if now.context.is_some() {
        Tab::Selection
    } else {
        Tab::Stage
    };
    let mut tab = stored.unwrap_or(if now.context.is_some() && selection_takes_focus(now) {
        Tab::Selection
    } else {
        resting
    });
    if let Some(before) = before {
        if before.tool != now.tool {
            tab = Tab::Tool;
        }
        if before.selection != now.selection || before.context != now.context {
            if now.context.is_some() {
                if selection_takes_focus(now) {
                    tab = Tab::Selection;
                }
            } else if tab == Tab::Selection {
                tab = resting;
            }
        }
    }
    if tab == Tab::Selection && now.context.is_none() {
        tab = resting;
    }
    tab
}

/// Tools that pick and move things rather than draw them.
fn pointer_tool(tool: Tool) -> bool {
    matches!(
        tool,
        Tool::Select | Tool::Subselect | Tool::Lasso | Tool::Hand
    )
}

/// Whether a new selection is something the user picked, rather than the
/// stroke a drawing tool just left selected: that stays on the tool's page.
fn selection_takes_focus(now: &Seen) -> bool {
    matches!(
        now.tool,
        Tool::Select | Tool::Subselect | Tool::Lasso | Tool::Hand | Tool::Rig | Tool::Text
    ) || matches!(now.selection, Selection::Q0rg(_) | Selection::Asset(_))
        || matches!(now.context, Some("Camera" | "Sound" | "Tween"))
}

pub fn render(app: &mut EditorApp, ui: &mut Ui) {
    crate::ui::inspector_style(ui);
    let tab_id = egui::Id::new("properties_tab");
    let seen_id = egui::Id::new("properties_seen");
    let seen = Seen {
        selection: app.session.selection.clone(),
        tool: app.session.current_tool,
        context: selection::label(app),
    };
    let (stored, before) = ui
        .ctx()
        .data(|d| (d.get_temp::<Tab>(tab_id), d.get_temp::<Seen>(seen_id)));
    let mut tab = follow_focus(stored, before.as_ref(), &seen);
    let mut tabs = Vec::with_capacity(4);
    if let Some(label) = seen.context {
        tabs.push((Tab::Selection, label));
    }
    tabs.push((
        Tab::Tool,
        app.session
            .raster
            .tool
            .map_or(app.session.current_tool.label(), |tool| tool.label()),
    ));
    tabs.push((Tab::Stage, "Stage"));
    tabs.push((Tab::Layer, "Layer"));
    tab_strip(ui, &tabs, &mut tab);
    ui.ctx().data_mut(|d| {
        d.insert_temp(tab_id, tab);
        d.insert_temp(seen_id, seen);
    });
    ScrollArea::both()
        .id_source(("properties_scroll", tab as u8))
        .auto_shrink([false, true])
        .show(ui, |ui| match tab {
            Tab::Selection => selection::render(app, ui),
            Tab::Tool if app.session.raster.active() => crate::raster::ui::tool_options(app, ui),
            Tab::Tool => tools::render(app, ui),
            Tab::Stage => stage::render(app, ui),
            Tab::Layer => layer::render(app, ui),
        });
}

/// The pages' tabs, sharing the panel's width, worn like the tool buttons.
fn tab_strip(ui: &mut Ui, tabs: &[(Tab, &str)], current: &mut Tab) {
    const GAP: f32 = 4.0;
    let count = tabs.len().max(1) as f32;
    let width = ((ui.available_width() - GAP * (count - 1.0)) / count).max(24.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        for &(tab, label) in tabs {
            let selected = *current == tab;
            let (rect, response) =
                ui.allocate_exact_size(egui::vec2(width, 26.0), egui::Sense::click());
            response.widget_info(|| {
                egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, selected, label)
            });
            if ui.is_rect_visible(rect) {
                crate::ui::paint_control(ui, &response, rect, 6.0, selected);
                let color = if selected {
                    ui.visuals().strong_text_color()
                } else {
                    ui.visuals().text_color()
                };
                let font = egui::FontId::proportional(13.0);
                let galley = ui
                    .painter()
                    .layout_no_wrap(label.to_owned(), font.clone(), color);
                if galley.size().x <= rect.width() - 12.0 {
                    ui.painter()
                        .galley(rect.center() - galley.size() * 0.5, galley, color);
                } else {
                    crate::ui::clipped_label(
                        ui.painter(),
                        rect.shrink2(egui::vec2(6.0, 0.0)),
                        label,
                        font,
                        color,
                    );
                }
            }
            if response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                *current = tab;
            }
        }
    });
    ui.add_space(4.0);
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod user_project_probe;
