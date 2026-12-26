//! Built-in and saved presets share the same picker and filters.

use egui::Ui;

use crate::app::EditorApp;
use crate::state::BrushLibraryFilter;

use super::brush_preview;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BrushLibrarySource {
    Builtin,
    Created,
}

impl BrushLibrarySource {
    const fn label(self) -> &'static str {
        match self {
            Self::Builtin => "builtin",
            Self::Created => "created",
        }
    }
}

#[derive(Debug, Clone)]
struct BrushLibraryEntry {
    name: String,
    settings: crate::advanced_brush::AdvancedBrushSettings,
    source: BrushLibrarySource,
}

fn advanced_brush_library_entries(
    custom: &[crate::settings::AdvancedBrushPreset],
) -> Vec<BrushLibraryEntry> {
    crate::advanced_brush::builtin_presets()
        .into_iter()
        .map(|(name, settings)| BrushLibraryEntry {
            name: name.to_string(),
            settings,
            source: BrushLibrarySource::Builtin,
        })
        .chain(custom.iter().map(|preset| BrushLibraryEntry {
            name: preset.name.clone(),
            settings: preset.settings.to_runtime(),
            source: BrushLibrarySource::Created,
        }))
        .collect()
}

fn brush_library_entry_visible(filter: BrushLibraryFilter, source: BrushLibrarySource) -> bool {
    match filter {
        BrushLibraryFilter::All => true,
        BrushLibraryFilter::Builtin => source == BrushLibrarySource::Builtin,
        BrushLibraryFilter::Created => source == BrushLibrarySource::Created,
    }
}

pub(super) fn render(app: &mut EditorApp, ui: &mut Ui) {
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        crate::ui::section_title(ui, "Brush library");
        for filter in BrushLibraryFilter::ALL {
            ui.selectable_value(
                &mut app.session.advanced_brush_library_filter,
                filter,
                filter.label(),
            );
        }
    });

    let entries = advanced_brush_library_entries(&app.settings.advanced_brush_presets);
    let filter = app.session.advanced_brush_library_filter;
    let mut visible = 0usize;
    for entry in entries
        .iter()
        .filter(|entry| brush_library_entry_visible(filter, entry.source))
    {
        visible += 1;
        let selected = match entry.source {
            BrushLibrarySource::Builtin => {
                app.session.advanced_brush_selected_preset.is_none()
                    && app.session.advanced_brush_preset_name == entry.name
            }
            BrushLibrarySource::Created => app
                .session
                .advanced_brush_selected_preset
                .as_deref()
                .is_some_and(|name| name.eq_ignore_ascii_case(&entry.name)),
        };

        if advanced_brush_library_card(ui, entry, selected) {
            app.session.advanced_brush = entry.settings;
            app.session.advanced_brush_preset_name = entry.name.clone();
            app.session.advanced_brush_selected_preset = match entry.source {
                BrushLibrarySource::Builtin => None,
                BrushLibrarySource::Created => Some(entry.name.clone()),
            };
        }
    }

    if visible == 0 {
        ui.label(
            egui::RichText::new("No created brushes yet")
                .small()
                .color(app.settings.theme.text_dim.to_color32()),
        );
    }
    ui.add_space(4.0);
}

fn advanced_brush_library_card(ui: &mut Ui, entry: &BrushLibraryEntry, selected: bool) -> bool {
    let width = ui.available_width().max(120.0);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 54.0), egui::Sense::click());
    let visuals = ui.visuals();
    let widget = if selected {
        &visuals.widgets.active
    } else if response.hovered() {
        &visuals.widgets.hovered
    } else {
        &visuals.widgets.inactive
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 6.0, widget.bg_fill);
    painter.rect_stroke(rect, 6.0, widget.bg_stroke);

    painter.text(
        rect.left_top() + egui::vec2(8.0, 6.0),
        egui::Align2::LEFT_TOP,
        &entry.name,
        egui::FontId::proportional(12.5),
        visuals.text_color(),
    );
    painter.text(
        rect.right_top() + egui::vec2(-8.0, 7.0),
        egui::Align2::RIGHT_TOP,
        entry.source.label(),
        egui::FontId::proportional(9.5),
        visuals.weak_text_color(),
    );

    let preview_rect = egui::Rect::from_min_max(
        rect.left_top() + egui::vec2(8.0, 25.0),
        rect.right_bottom() - egui::vec2(8.0, 6.0),
    );
    brush_preview::paint(ui, response.id, preview_rect, entry.settings);
    response.clicked()
}

pub(super) fn preset_actions(app: &mut EditorApp, ui: &mut Ui) {
    ui.separator();
    ui.label("Save current brush");
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut app.session.advanced_brush_preset_name)
                .desired_width(120.0),
        );
        if ui.button("Save / update").clicked() {
            let name: String = app
                .session
                .advanced_brush_preset_name
                .trim()
                .chars()
                .take(48)
                .collect();
            if !name.is_empty() {
                let settings = crate::settings::AdvancedBrushPreferences::from_runtime(
                    app.session.advanced_brush,
                );
                let original = app.session.advanced_brush_selected_preset.clone();
                let existing_index = original
                    .as_deref()
                    .and_then(|original| {
                        app.settings
                            .advanced_brush_presets
                            .iter()
                            .position(|preset| preset.name.eq_ignore_ascii_case(original))
                    })
                    .or_else(|| {
                        app.settings
                            .advanced_brush_presets
                            .iter()
                            .position(|preset| preset.name.eq_ignore_ascii_case(&name))
                    });
                if let Some(index) = existing_index {
                    app.settings.advanced_brush_presets[index].name = name.clone();
                    app.settings.advanced_brush_presets[index].settings = settings;
                    app.session.advanced_brush_selected_preset = Some(name);
                } else if app.settings.advanced_brush_presets.len() < 64 {
                    app.settings.advanced_brush_presets.push(
                        crate::settings::AdvancedBrushPreset {
                            name: name.clone(),
                            settings,
                        },
                    );
                    app.session.advanced_brush_selected_preset = Some(name);
                }
            }
        }
        let can_delete = app.session.advanced_brush_selected_preset.is_some();
        if ui
            .add_enabled(can_delete, egui::Button::new("Delete"))
            .clicked()
        {
            if let Some(original) = app.session.advanced_brush_selected_preset.take() {
                app.settings
                    .advanced_brush_presets
                    .retain(|preset| !preset.name.eq_ignore_ascii_case(&original));
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brush_library_unifies_builtin_and_created_entries_with_source_filters() {
        let custom = vec![crate::settings::AdvancedBrushPreset {
            name: "My Needle".to_string(),
            settings: crate::settings::AdvancedBrushPreferences::from_runtime(
                crate::advanced_brush::AdvancedBrushSettings {
                    size: 7.0,
                    roundness: 0.2,
                    ..Default::default()
                },
            ),
        }];
        let entries = advanced_brush_library_entries(&custom);
        let builtin_count = crate::advanced_brush::builtin_presets().len();

        assert_eq!(entries.len(), builtin_count + 1);
        assert_eq!(
            entries
                .iter()
                .filter(|entry| brush_library_entry_visible(
                    BrushLibraryFilter::Builtin,
                    entry.source
                ))
                .count(),
            builtin_count
        );
        assert_eq!(
            entries
                .iter()
                .filter(|entry| brush_library_entry_visible(
                    BrushLibraryFilter::Created,
                    entry.source
                ))
                .count(),
            1
        );
        let created = entries
            .iter()
            .find(|entry| entry.source == BrushLibrarySource::Created)
            .expect("created brush must be present in the unified library");
        assert_eq!(created.name, "My Needle");
        assert_eq!(created.settings.size, 7.0);
        assert_eq!(created.settings.roundness, 0.2);
    }
}
