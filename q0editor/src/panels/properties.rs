//! Tab focus and dispatch for the Properties panel. The floating frame picker
//! shares symbol playback and keyframe editing with the placement inspector.

pub(crate) mod controls;
mod effects;
mod layer;
pub(crate) mod paint;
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
    use crate::ui::Icon;
    use controls::Mark;
    controls::begin_gesture(ui);
    tools::finish_gesture(app, ui);
    crate::ui::inspector_style(ui);
    crate::panels::timeline_look::set_motion(app.settings.timeline_motion);
    ui.spacing_mut().item_spacing.y = if crate::touch::ENABLED { 6.0 } else { 4.0 };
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
        let mark = match label {
            "Symbol" => Mark::Symbol,
            "Sound" => Mark::Sound,
            "Camera" => Mark::Icon(Icon::Camera),
            "Tween" => Mark::Icon(Icon::Tween),
            "Text" => Mark::Tool(Tool::Text),
            "Asset" => Mark::Icon(Icon::Library),
            "Shape" => Mark::Icon(Icon::Graphics),
            _ => Mark::Transform,
        };
        tabs.push((Tab::Selection, label, Some(mark)));
    }
    tabs.push((Tab::Tool, "Tool", Some(Mark::Icon(Icon::Tools))));
    tabs.push((Tab::Stage, "Stage", Some(Mark::Canvas)));
    tabs.push((Tab::Layer, "Layer", Some(Mark::Stack)));
    controls::choices(
        ui,
        &mut tab,
        &tabs,
        controls::Strip::Tabs(app.settings.menu_buttons),
    );
    ui.add_space(1.0);
    let page = match tab {
        Tab::Tool => egui::Id::new((seen.tool as u8, app.session.raster.tool)),
        Tab::Selection => egui::Id::new(seen.context),
        _ => egui::Id::new(tab as u8),
    };
    ui.ctx().data_mut(|d| {
        d.insert_temp(tab_id, tab);
        d.insert_temp(seen_id, seen);
    });
    ScrollArea::both()
        .id_source(("properties_scroll", tab as u8, page))
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.push_id(page, |ui| match tab {
                Tab::Selection => selection::render(app, ui),
                Tab::Tool if app.session.raster.active() => {
                    crate::raster::ui::tool_options(app, ui)
                }
                Tab::Tool => tools::render(app, ui),
                Tab::Stage => stage::render(app, ui),
                Tab::Layer => layer::render(app, ui),
            })
        });
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod user_project_probe;
