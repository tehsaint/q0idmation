//! Drawing, group, symbol and variant actions for a placed q0rg.

use egui::Ui;

use crate::app::{Action, EditorApp};
use crate::state::PlacementRef;

use super::{playback, PlacementEdit};

pub(super) fn render(app: &mut EditorApp, ui: &mut Ui, draft: &mut PlacementEdit, child_id: u16) {
    let PlacementRef {
        q0rg_id,
        layer_id,
        placement_idx,
    } = draft.reference;
    let child = app
        .state
        .project
        .q0rgs
        .iter()
        .find(|q| q.q0rg_id == child_id);
    let unlocked = !app.state.project.layer_is_locked(q0rg_id, layer_id);
    if let Some(group) = child.filter(|q| crate::graphics::is_group_q0rg(q)) {
        let is_drawing = crate::graphics::is_drawing_object(group);
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            if is_drawing {
                if ui
                    .add_enabled(unlocked, egui::Button::new("Edit drawing"))
                    .on_hover_text("Edit the paths in place, just like double-clicking with Select")
                    .clicked()
                {
                    app.queue(Action::EnterQ0rgInPlace {
                        q0rg_id: child_id,
                        layer_id,
                        placement_idx,
                    });
                }
            } else {
                crate::ui::section_title(ui, "Group");
            }
            if ui
                .add_enabled(unlocked, egui::Button::new("Convert to Symbol…"))
                .on_hover_text("Turn the selection into a reusable Library symbol")
                .clicked()
            {
                app.queue(Action::PromptSymbol(
                    crate::symbol_prompt::SymbolRequest::Convert,
                ));
            }
        });
        return;
    }
    let child_frames = child.map(|q| q.frame_count.max(1)).unwrap_or(1);
    symbol_actions(app, ui, draft.reference, child_id, unlocked);
    playback::render(app, ui, draft, child_id, child_frames, unlocked);
}

fn symbol_actions(
    app: &mut EditorApp,
    ui: &mut Ui,
    reference: PlacementRef,
    child_id: u16,
    unlocked: bool,
) {
    let PlacementRef {
        q0rg_id,
        layer_id,
        placement_idx,
    } = reference;
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        crate::ui::section_title(ui, "Symbol");
        if ui
            .add_enabled(unlocked, egui::Button::new("Replace q0rg"))
            .clicked()
        {
            app.open_replace_q0rg_dialog(q0rg_id, layer_id, placement_idx);
        }
    });
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(unlocked, egui::Button::new("Duplicate Symbol"))
            .on_hover_text(
                "Create an independent copy, including nested symbols, without changing the original",
            )
            .clicked()
        {
            app.queue(Action::PromptSymbol(
                crate::symbol_prompt::SymbolRequest::Duplicate(q0rg_id, layer_id, placement_idx),
            ));
        }
        if ui
            .add_enabled(unlocked, egui::Button::new("Make Variant"))
            .on_hover_text(
                "Copy this symbol as a variant of it (a broken, dented or wounded version), \
                 show the copy here and start drawing on it",
            )
            .clicked()
        {
            app.queue(Action::MakeVariant(q0rg_id, layer_id, placement_idx));
        }
    });
    let family = crate::variants::family(&app.state.project, child_id);
    if family.len() > 1 {
        let index = family.iter().position(|id| *id == child_id).unwrap_or(0);
        ui.horizontal(|ui| {
            ui.label("Variant");
            if ui
                .add_enabled(unlocked, egui::Button::new("<").small())
                .on_hover_text("Show the previous variant here")
                .clicked()
            {
                app.queue(Action::SwapVariant(q0rg_id, layer_id, placement_idx, -1));
            }
            ui.label(format!("{} / {}", index + 1, family.len()));
            if ui
                .add_enabled(unlocked, egui::Button::new(">").small())
                .on_hover_text("Show the next variant here")
                .clicked()
            {
                app.queue(Action::SwapVariant(q0rg_id, layer_id, placement_idx, 1));
            }
        });
    }
}
