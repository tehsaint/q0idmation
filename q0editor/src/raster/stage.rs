//! Raster drawings on the stage: their meshes, and what the raster tools
//! draw over the stage (the nib ring, the selection).

use egui::epaint::Mesh;
use egui::{Color32, Context, Painter, Response};
use q0s_format::pixels::RasterAsset;
use q0s_format::transform::Affine;

use crate::app::EditorApp;
use crate::render::{StageView, TextureCache};

use super::RasterTool;

/// The meshes that draw `raster` placed by `transform` (its space to the
/// stage's), as the render pass asks for any asset.
pub(crate) fn meshes(
    textures: &mut TextureCache,
    ctx: &Context,
    raster: &RasterAsset,
    transform: Affine,
    view: &StageView,
    tint: Color32,
) -> Vec<Mesh> {
    let scale = transform.uniform_scale() * view.effective_scale();
    textures.raster.meshes(
        ctx,
        raster,
        |point| view.stage_to_screen(transform.apply(point)),
        scale,
        tint,
        Some(ctx.screen_rect().expand(8.0)),
    )
}

/// Draws over the stage while a raster tool is picked.
pub(crate) fn draw_overlay(
    app: &mut EditorApp,
    response: &Response,
    painter: &Painter,
    view: &StageView,
) {
    let Some(tool) = app.session.raster.tool else {
        return;
    };
    super::select::draw(app, painter, view);
    let ctx = painter.ctx().clone();
    let Some(pointer) = response.hover_pos() else {
        app.session.raster.hover_direction = Default::default();
        return;
    };
    match tool {
        RasterTool::Brush | RasterTool::Eraser | RasterTool::Smudge => {
            if ctx.input(|input| input.modifiers.alt) && !app.session.raster.painting() {
                return;
            }
            let Some(family) = tool.family() else {
                return;
            };
            let paintable = super::check_layer(app).is_ok();
            let active = app.session.raster.stroke.as_ref();
            let canvas = active
                .map(|s| s.canvas)
                .or_else(|| super::find_canvas(app).ok().flatten());
            let to_local = canvas.map_or(Affine::IDENTITY, |canvas| canvas.to_local);
            let world = to_local.inverse().unwrap_or(Affine::IDENTITY);
            let to_screen = Affine::compose(view.screen_transform(), world);
            let (at, settings, angle) = if let Some(active) = active {
                let at = active.stroke.nib().map_or(pointer, |(x, y)| {
                    let p = to_screen.apply(q0s_format::v2::Vec2::new(x, y));
                    egui::pos2(p.x, p.y)
                });
                (
                    at,
                    *active.stroke.settings(),
                    active.stroke.direction().angle(),
                )
            } else {
                let (_, mut settings) = app.settings.raster.preset(family);
                let density = canvas.map_or(1.0, |canvas| canvas.density());
                settings.size *= density;
                let direction = &mut app.session.raster.hover_direction;
                if settings.follow && paintable {
                    let p = to_local.apply(view.screen_to_stage(pointer));
                    direction.follow(
                        (p.x, p.y),
                        settings.size,
                        density / view.effective_scale().max(1e-4),
                    );
                } else {
                    *direction = Default::default();
                }
                (pointer, settings, direction.angle())
            };
            super::cursor::nib(
                &ctx,
                painter,
                super::cursor::Nib::new(at, &settings, angle, to_screen),
                pointer,
                &settings,
                tool,
                paintable,
                super::paint_color(app).map(|c| Color32::from_rgb(c.r, c.g, c.b)),
            );
        }
        RasterTool::Fill => {
            let fill = super::fill_color(app);
            super::cursor::bucket(
                &ctx,
                painter,
                pointer,
                Color32::from_rgb(fill.r, fill.g, fill.b),
            );
        }
        RasterTool::Picker => {
            // The raster paint under the pointer, read straight from the
            // drawings: a few lookups, never a render.
            let stage = view.screen_to_stage(pointer);
            let sample =
                super::sample_raster(app, stage).map(|[r, g, b, _]| Color32::from_rgb(r, g, b));
            crate::cursors::request_with_sample(
                &ctx,
                crate::cursors::CursorKind::Eyedropper,
                sample,
            );
        }
        RasterTool::Marquee => {
            let modifiers = ctx.input(|input| input.modifiers);
            crate::cursors::request(
                &ctx,
                super::select::pointer_kind(app, view, pointer, modifiers, false),
            );
        }
        RasterTool::Lasso => {
            let modifiers = ctx.input(|input| input.modifiers);
            crate::cursors::request(
                &ctx,
                super::select::pointer_kind(app, view, pointer, modifiers, true),
            );
        }
    }
}
