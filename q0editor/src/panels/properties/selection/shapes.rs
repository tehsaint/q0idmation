use egui::Ui;
use q0s_format::v2::{Asset, Stroke as VStroke};

use super::super::{
    controls::{self as c, Mark, Rail, Track},
    paint,
};
use crate::app::EditorApp;
use crate::color_picker::PaintChange;
use crate::ui::Icon;

/// A change to the selected outlines.
type Restyle = Box<dyn Fn(&mut VStroke)>;

/// Stroke and fill of the selected raw parts, editable in place.
pub(super) fn selected_stroke_properties(app: &mut EditorApp, ui: &mut Ui) {
    use q0s_format::geom::JoinShape;
    let crate::tools::SelectedPaint {
        stroke,
        fill,
        fill_gradient,
    } = crate::tools::selected_paint(&app.state.project, &app.session.selection);
    let dim = app.settings.theme.text_dim.to_color32();
    if let Some((stroke, mixed)) = stroke {
        c::header(ui, Mark::Weight, "Stroke");
        if mixed {
            ui.label(
                egui::RichText::new("Mixed styles - what you change is made the same")
                    .color(dim)
                    .small(),
            );
        }
        let mut restyle: Option<Restyle> = None;
        let mut rejoin: Option<JoinShape> = None;
        let mut color = stroke.color;
        let swatch = paint::swatch(ui, "Color", color, |ui| {
            crate::color_picker::edit_rgba(ui, &mut color)
        });
        if swatch.changed() {
            restyle = Some(Box::new(move |stroke| stroke.color = color));
        }
        let opacity = paint::opacity(ui, "Opacity", &mut color);
        if opacity.changed() {
            restyle = Some(Box::new(move |stroke| stroke.color.a = color.a));
        }
        let mut width = stroke.width;
        let weight = ui.add(
            Rail::new("Width", &mut width, 0.1..=64.0)
                .curved()
                .track(Track::Size)
                .suffix(" px"),
        );
        if weight.changed() {
            restyle = Some(Box::new(move |stroke| stroke.width = width));
        }
        let mut cap = stroke.cap;
        if paint::cap_control(ui, &mut cap) {
            restyle = Some(Box::new(move |stroke| stroke.cap = cap));
        }
        let mut join = stroke.join;
        if paint::join_control(ui, &mut join) {
            rejoin = Some(join);
        }
        if (rejoin.is_some() || restyle.is_some()) && c::first_change(ui) {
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
        c::header(ui, Mark::Icon(Icon::Color), "Fill");
        if mixed {
            ui.label(
                egui::RichText::new("Mixed colours - what you pick paints them all")
                    .color(dim)
                    .small(),
            );
        }
        let mut picked = None;
        let mut gradient = fill_gradient;
        let mut gradient_change = PaintChange::None;
        let mut shown = color;
        let (_, change) = paint::paint_swatch(
            ui,
            "Paint",
            shown,
            paint::caption(false, gradient.as_ref()),
            |ui| crate::color_picker::edit_paint(ui, &mut shown, Some(&mut gradient), None),
        );
        match change {
            PaintChange::Color => picked = Some(shown),
            PaintChange::Stops | PaintChange::Shape => gradient_change = change,
            PaintChange::None => {}
        }
        if gradient.is_none() {
            let response = paint::opacity(ui, "Opacity", &mut shown);
            if response.changed() {
                picked = Some(shown);
            }
        }
        if (picked.is_some() || gradient_change != PaintChange::None) && c::first_change(ui) {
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
    c::header(ui, Mark::Icon(Icon::Graphics), "Contour");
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
