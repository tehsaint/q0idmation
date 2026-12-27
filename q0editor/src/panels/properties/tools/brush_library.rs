//! Built-in and saved presets share the same picker and filters.

use egui::Ui;

use crate::app::EditorApp;
use crate::state::BrushLibraryFilter;

use super::super::controls::{self as c, Mark, Strip};
use super::brush_preview;
use crate::panels::timeline_look::fade;
use crate::ui::{blend, Icon};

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
    use egui::{pos2, vec2, Rect, Sense, Stroke};
    let id = ui.make_persistent_id("brush_library");
    let mut library =
        egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false);
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 48.), Sense::click());
    if response.clicked() {
        library.toggle(ui);
    }
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let hover = fade(
            ui.ctx(),
            id.with("hover"),
            response.hovered() || response.has_focus(),
            0.1,
        );
        let open = fade(ui.ctx(), id.with("expanded"), library.is_open(), 0.16);
        let key = c::accent(ui);
        let ink = ui.visuals().text_color();
        p.rect_filled(
            rect,
            c::radius(ui),
            blend(c::surface(ui, 0.055), key, 0.09 * hover + 0.05 * open),
        );
        let caption = Rect::from_min_max(
            rect.min + vec2(7., 2.),
            pos2(rect.right() - 27., rect.top() + 23.),
        );
        let title = app.session.advanced_brush_preset_name.trim();
        let title = if title.is_empty() {
            "Brush library"
        } else {
            title
        };
        crate::ui::clipped_label(
            p,
            caption,
            title,
            egui::TextStyle::Body.resolve(ui.style()),
            ink,
        );
        let preview = Rect::from_min_max(rect.min + vec2(9., 23.), rect.max - vec2(9., 4.));
        brush_preview::paint(ui, id.with("sample"), preview, app.session.advanced_brush);
        let center = pos2(rect.right() - 14., rect.top() + 12.);
        let dy = 3. * (1. - 2. * open);
        p.add(egui::Shape::line(
            vec![
                center - vec2(4., dy * 0.5),
                center + vec2(0., dy * 0.5),
                center + vec2(4., -dy * 0.5),
            ],
            Stroke::new(1.6_f32, ink),
        ));
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::SelectableLabel,
            library.is_open(),
            "Brush library",
        )
    });
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if !library.is_open() {
        response.on_hover_text("Brush library");
    }
    let motion = app.settings.timeline_motion;
    let mut picked = false;
    let mut body = |ui: &mut Ui| {
        let filters = BrushLibraryFilter::ALL.map(|f| (f, f.label(), None));
        c::choices(
            ui,
            &mut app.session.advanced_brush_library_filter,
            &filters,
            Strip::Options,
        );
        egui::ScrollArea::vertical()
            .id_source("brush_presets")
            .max_height(205.)
            .auto_shrink([false, true])
            .show(ui, |ui| picked = entries(app, ui));
    };
    if motion {
        library.show_body_unindented(ui, body);
    } else {
        if library.is_open() {
            body(ui);
        }
        library.store(ui.ctx());
    }
    if picked {
        library.set_open(false);
        library.store(ui.ctx());
        ui.ctx().request_repaint();
    }
}

fn entries(app: &mut EditorApp, ui: &mut Ui) -> bool {
    let mut picked = false;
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
            picked = true;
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
    picked
}

fn advanced_brush_library_card(ui: &mut Ui, entry: &BrushLibraryEntry, selected: bool) -> bool {
    let width = ui.available_width().max(120.0);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 54.0), egui::Sense::click());
    if !ui.is_rect_visible(rect) {
        return false;
    }
    let hover = fade(
        ui.ctx(),
        response.id.with("hover"),
        response.hovered() || response.has_focus(),
        0.12,
    );
    let painter = ui.painter();
    let fill = blend(
        c::surface(ui, 0.04),
        c::accent(ui),
        0.1 * hover + if selected { 0.12 } else { 0. },
    );
    painter.rect_filled(rect, c::radius(ui), fill);
    if selected {
        painter.rect_stroke(
            rect,
            c::radius(ui),
            egui::Stroke::new(1.0_f32, c::accent(ui)),
        );
    }
    crate::ui::clipped_label(
        painter,
        egui::Rect::from_min_max(
            rect.min + egui::vec2(8., 4.),
            rect.right_top() + egui::vec2(-55., 22.),
        ),
        &entry.name,
        egui::TextStyle::Body.resolve(ui.style()),
        ui.visuals().text_color(),
    );
    painter.text(
        rect.right_top() + egui::vec2(-8.0, 7.0),
        egui::Align2::RIGHT_TOP,
        entry.source.label(),
        egui::TextStyle::Small.resolve(ui.style()),
        c::muted(ui),
    );

    let preview_rect = egui::Rect::from_min_max(
        rect.left_top() + egui::vec2(8.0, 25.0),
        rect.right_bottom() - egui::vec2(8.0, 6.0),
    );
    brush_preview::paint(ui, response.id, preview_rect, entry.settings);
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

pub(super) fn preset_actions(app: &mut EditorApp, ui: &mut Ui) {
    c::header(ui, Mark::Icon(Icon::Library), "Save current brush");
    ui.horizontal_wrapped(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut app.session.advanced_brush_preset_name)
                .desired_width((ui.available_width() - 175.).clamp(84., 220.)),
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
