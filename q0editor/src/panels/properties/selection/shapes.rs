use egui::Ui;
use q0s_format::v2::{Asset, Rgba, Stroke as VStroke};

use crate::app::EditorApp;
use crate::color_picker::PaintChange;

use super::super::paint::{color32_to_rgba, rgba_to_color32};

/// A change to the selected outlines.
type Restyle = Box<dyn Fn(&mut VStroke)>;

/// Stroke and fill of the selected raw parts, editable in place.
pub(super) fn selected_stroke_properties(app: &mut EditorApp, ui: &mut Ui) {
    use q0s_format::geom::{CapShape, JoinShape};
    let crate::tools::SelectedPaint {
        stroke,
        fill,
        fill_gradient,
    } = crate::tools::selected_paint(&app.state.project, &app.session.selection);
    let dim = app.settings.theme.text_dim.to_color32();
    if let Some((stroke, mixed)) = stroke {
        crate::ui::section_header(ui, "Stroke");
        if mixed {
            ui.label(
                egui::RichText::new("Mixed styles - what you change is made the same")
                    .color(dim)
                    .small(),
            );
        }
        let mut snapshot = false;
        let mut restyle: Option<Restyle> = None;
        let mut rejoin: Option<JoinShape> = None;
        egui::Grid::new("selected_stroke_style")
            .num_columns(2)
            .show(ui, |ui| {
                ui.label("Color");
                let mut color = rgba_to_color32(stroke.color);
                let response = crate::color_picker::color_edit_button_srgba(ui, &mut color);
                if response.gained_focus() || response.clicked() {
                    snapshot = true;
                }
                if response.changed() {
                    let picked = color32_to_rgba(color);
                    restyle = Some(Box::new(move |stroke| stroke.color = picked));
                }
                ui.end_row();

                ui.label("Opacity");
                let mut opacity = f32::from(stroke.color.a) / 2.55;
                let response = ui.add(
                    egui::Slider::new(&mut opacity, 0.0..=100.0)
                        .suffix("%")
                        .fixed_decimals(0),
                );
                if response.drag_started() || response.gained_focus() {
                    snapshot = true;
                }
                if response.changed() {
                    let alpha = (opacity * 2.55).round().clamp(0.0, 255.0) as u8;
                    restyle = Some(Box::new(move |stroke| stroke.color.a = alpha));
                }
                ui.end_row();

                ui.label("Width");
                let mut width = stroke.width;
                let response = ui.add(
                    egui::DragValue::new(&mut width)
                        .speed(0.1)
                        .clamp_range(0.1..=64.0),
                );
                if response.drag_started() || response.gained_focus() {
                    snapshot = true;
                }
                if response.changed() {
                    restyle = Some(Box::new(move |stroke| stroke.width = width));
                }
                ui.end_row();

                ui.label("Ends");
                ui.horizontal(|ui| {
                    for (cap, label) in [
                        (CapShape::Round, "Round"),
                        (CapShape::Butt, "Flat"),
                        (CapShape::Square, "Square"),
                    ] {
                        if ui.selectable_label(stroke.cap == cap, label).clicked()
                            && stroke.cap != cap
                        {
                            snapshot = true;
                            restyle = Some(Box::new(move |stroke| stroke.cap = cap));
                        }
                    }
                });
                ui.end_row();

                ui.label("Corners");
                ui.horizontal(|ui| {
                    for (join, label) in [
                        (JoinShape::Round, "Round"),
                        (JoinShape::Miter, "Sharp"),
                        (JoinShape::Bevel, "Bevel"),
                    ] {
                        if ui.selectable_label(stroke.join == join, label).clicked()
                            && stroke.join != join
                        {
                            snapshot = true;
                            rejoin = Some(join);
                        }
                    }
                });
                ui.end_row();
            });
        if snapshot {
            app.history
                .snapshot_with_session(&app.state.project, &app.session);
        }
        if let Some(join) = rejoin {
            crate::tools::set_selected_stroke_join(app, join);
        }
        if let Some(restyle) = restyle {
            if crate::tools::restyle_selected_strokes(app, restyle) {
                if let Some((stroke, _)) =
                    crate::tools::selected_paint(&app.state.project, &app.session.selection).stroke
                {
                    app.session.stroke_width = stroke.width;
                }
            }
        }
        if ui
            .button("Convert to fill")
            .on_hover_text(
                "Turns the selected lines into fills of their colour, with their own ends and corners, so a gradient can paint them (Modify > Convert Lines to Fills)",
            )
            .clicked()
        {
            app.queue(crate::app::Action::ConvertStrokeToFill);
        }
    }
    if let Some((color, mixed)) = fill {
        crate::ui::section_header(ui, "Fill");
        if mixed {
            ui.label(
                egui::RichText::new("Mixed colours - what you pick paints them all")
                    .color(dim)
                    .small(),
            );
        }
        let mut snapshot = false;
        let mut picked = None;
        let mut gradient = fill_gradient;
        let mut gradient_change = PaintChange::None;
        egui::Grid::new("selected_fill_style")
            .num_columns(2)
            .show(ui, |ui| {
                ui.label("Paint");
                let mut shown = rgba_to_color32(color);
                let (response, change) =
                    crate::color_picker::paint_edit_button(ui, &mut shown, &mut gradient);
                if response.gained_focus() || response.clicked() {
                    snapshot = true;
                }
                match change {
                    PaintChange::Color => picked = Some(color32_to_rgba(shown)),
                    PaintChange::Stops | PaintChange::Shape => gradient_change = change,
                    PaintChange::None => {}
                }
                ui.end_row();

                if gradient.is_none() {
                    ui.label("Opacity");
                    let mut opacity = f32::from(color.a) / 2.55;
                    let response = ui.add(
                        egui::Slider::new(&mut opacity, 0.0..=100.0)
                            .suffix("%")
                            .fixed_decimals(0),
                    );
                    if response.drag_started() || response.gained_focus() {
                        snapshot = true;
                    }
                    if response.changed() {
                        picked = Some(Rgba {
                            a: (opacity * 2.55).round().clamp(0.0, 255.0) as u8,
                            ..color
                        });
                    }
                    ui.end_row();
                }
            });
        if snapshot {
            app.history
                .snapshot_with_session(&app.state.project, &app.session);
        }
        if let Some(picked) = picked {
            crate::tools::set_selected_fill(app, picked);
        }
        if gradient_change != PaintChange::None {
            crate::tools::paint_selected_fills(
                app,
                crate::tools::FillPaint::Gradient {
                    pick: gradient.as_ref(),
                    refit: gradient_change == PaintChange::Shape,
                },
            );
        }
    }
}

pub(super) fn raw_path_properties(
    app: &EditorApp,
    ui: &mut Ui,
    q0rg_id: u16,
    layer_id: u16,
    placement_idx: usize,
    path_idx: usize,
) {
    let path = app
        .state
        .project
        .q0rgs
        .iter()
        .find(|q| q.q0rg_id == q0rg_id)
        .and_then(|q| q.layers.iter().find(|layer| layer.layer_id == layer_id))
        .and_then(|layer| layer.placements.get(placement_idx))
        .and_then(|placement| match placement.target {
            q0s_format::v2::Target::Asset(asset_id) => app
                .state
                .project
                .assets
                .iter()
                .find(|asset| asset.id() == asset_id),
            q0s_format::v2::Target::Q0rg(_) => None,
        })
        .and_then(|asset| match asset {
            Asset::Vector(vector) => vector.paths.get(path_idx),
            Asset::Bitmap(_)
            | Asset::Q0v(_)
            | Asset::Rig(_)
            | Asset::Model(_)
            | Asset::Raster(_) => None,
        });
    let Some(path) = path else {
        ui.label("Selection is no longer available");
        return;
    };
    crate::ui::section_header(ui, "Contour");
    ui.label(format!("Contour {}", path_idx + 1));
    ui.label(format!("{} boundary points", path.anchors.len()));
    ui.label(if path.closed {
        "Filled / closed"
    } else {
        "Line / open"
    });
    ui.add_space(8.0);
    ui.label(
        egui::RichText::new("Drag to move this contour. Delete removes only this contour.")
            .color(app.settings.theme.text_dim.to_color32())
            .small(),
    );
}
