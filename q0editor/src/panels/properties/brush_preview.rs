use std::f32::consts::{PI, TAU};

use egui::{Color32, ColorImage, Id, Rect, TextureHandle, TextureOptions, Ui};
use q0s_format::v2::Vec2;

use crate::advanced_brush::{
    advanced_dabs, dab_surfaces, AdvancedBrushSample, AdvancedBrushSettings, AdvancedBrushStroke,
};

// One canonical gesture, rendered at double resolution for linear sampling.
const WIDTH: usize = 240;
const HEIGHT: usize = 23;
const SCALE: usize = 2;

#[derive(Clone)]
struct Preview {
    settings: AdvancedBrushSettings,
    texture: TextureHandle,
}

pub(super) fn paint(ui: &Ui, id: Id, rect: Rect, settings: AdvancedBrushSettings) {
    if !ui.is_rect_visible(rect) {
        return;
    }

    // Keep one white mask per card. Resizing, hovering and switching themes
    // only change how we display the mask.
    let settings = settings.sanitized();
    let cached = ui.data(|data| data.get_temp::<Preview>(id));
    let texture = match cached.filter(|preview| preview.settings == settings) {
        Some(preview) => preview.texture,
        None => {
            let image = render(settings);
            let texture = ui
                .ctx()
                .load_texture("brush preview", image, TextureOptions::LINEAR);
            ui.data_mut(|data| {
                data.insert_temp(
                    id,
                    Preview {
                        settings,
                        texture: texture.clone(),
                    },
                )
            });
            texture
        }
    };
    let tint = ui
        .visuals()
        .strong_text_color()
        .gamma_multiply(f32::from(settings.color.a.max(96)) / 255.0);
    ui.painter().image(
        texture.id(),
        rect,
        Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
        tint,
    );
}

// Use the same gesture for every brush, independent of the panel width.
// Press down on the first curve, then accelerate into a light upstroke.
fn stroke(mut settings: AdvancedBrushSettings) -> AdvancedBrushStroke {
    let mut size = (5.0 + 1.5 * settings.size.sqrt()).clamp(5.0, 12.0);
    let glow = settings.glow && settings.glow_opacity > 0.0;
    if glow {
        size *= 0.8;
    }
    settings.glow_radius = (settings.glow_radius * size / settings.size).min(11.0);
    settings.size = size;
    let amplitude = if glow { 3.9 } else { 5.4 };
    const STEPS: usize = 56;
    let samples = (0..=STEPS)
        .map(|index| {
            let t = index as f32 / STEPS as f32;
            let phase = 1.33 * t - 0.15 - 0.075 * (TAU * t).sin();
            let pressure = (PI * t).sin() * (1.34 - 0.8 * t);
            AdvancedBrushSample {
                position: Vec2::new(
                    7.0 + (WIDTH as f32 - 14.0) * t,
                    HEIGHT as f32 * 0.5 - amplitude * (TAU * phase).sin(),
                ),
                pressure: Some(0.08 + 0.92 * pressure),
                time_seconds: f64::from(0.06 * t + 0.77 * (1.0 - (1.0 - t).powi(8))),
            }
        })
        .collect();
    AdvancedBrushStroke { settings, samples }
}

// This gesture always travels left to right with no loops. Each column
// therefore has one interval of ink. Take its outer edges from the same
// nib bridges as a finished stroke, preserving subpixel coverage at both edges.
fn render(settings: AdvancedBrushSettings) -> ColorImage {
    let scale = SCALE as f64;
    let stroke = stroke(settings);
    let mut spans = [(f64::INFINITY, f64::NEG_INFINITY); WIDTH * SCALE];
    for surface in dab_surfaces(&advanced_dabs(&stroke)) {
        for edge in surface.exterior().0.windows(2) {
            let (a, b) = (edge[0], edge[1]);
            let start = (a.x.min(b.x) * scale - 0.5).ceil() as usize;
            let end = (a.x.max(b.x) * scale - 0.5).ceil() as usize;
            for (x, (top, bottom)) in spans.iter_mut().enumerate().take(end).skip(start) {
                let t = ((x as f64 + 0.5) / scale - a.x) / (b.x - a.x);
                let y = (a.y + (b.y - a.y) * t) * scale;
                *top = top.min(y);
                *bottom = bottom.max(y);
            }
        }
    }
    let mut mask =
        image::GrayImage::from_fn((WIDTH * SCALE) as u32, (HEIGHT * SCALE) as u32, |x, y| {
            let (top, bottom) = spans[x as usize];
            let y = f64::from(y);
            let coverage = (bottom.min(y + 1.0) - top.max(y)).max(0.0);
            image::Luma([(coverage * 255.0).round() as u8])
        });
    let settings = stroke.settings;
    if settings.glow && settings.glow_opacity > 0.0 {
        // Match the soft halo material's support radius in the vector renderer.
        let halo = image::imageops::blur(&mask, settings.glow_radius * SCALE as f32 / 3.5);
        for (body, glow) in mask.iter_mut().zip(halo.iter()) {
            *body = (*body).max((f32::from(*glow) * settings.glow_opacity).round() as u8);
        }
    }
    ColorImage {
        size: [mask.width() as usize, mask.height() as usize],
        pixels: mask
            .into_raw()
            .into_iter()
            .map(|a| Color32::from_rgba_premultiplied(a, a, a, a))
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swatches_cover_the_entire_sweep_even_with_a_flat_nib() {
        let mut presets = crate::advanced_brush::builtin_presets();
        presets.push((
            "thin custom nib",
            AdvancedBrushSettings {
                size: 1.0,
                roundness: 0.05,
                auto_angle: true,
                ..Default::default()
            },
        ));
        for (name, settings) in presets {
            let image = render(settings);
            let width = image.width();
            let ink = |x| image.pixels[x..].iter().step_by(width).any(|p| p.a() > 0);
            let first = (0..width).find(|&x| ink(x)).expect("visible stroke");
            let last = (0..width).rfind(|&x| ink(x)).unwrap();
            assert!(last - first > width * 9 / 10, "{name} is too short");
            for x in first..=last {
                assert!(ink(x), "{name} has a gap at column {x}");
            }
        }
    }

    #[test]
    fn resized_and_rethemed_cards_reuse_the_mask_until_the_preset_changes() {
        let ctx = egui::Context::default();
        let uploads = |width, settings| {
            let output = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let rect = Rect::from_min_size(ui.cursor().min, egui::vec2(width, 23.0));
                    paint(ui, Id::new("card"), rect, settings);
                });
            });
            output
                .textures_delta
                .set
                .iter()
                .filter(|(_, delta)| matches!(delta.image, egui::ImageData::Color(_)))
                .count()
        };
        let mut settings = AdvancedBrushSettings::default();
        assert_eq!(uploads(120.0, settings), 1);
        ctx.set_visuals(egui::Visuals::light());
        assert_eq!(uploads(650.0, settings), 0);
        settings.roundness = 0.2;
        assert_eq!(uploads(650.0, settings), 1);
    }
}
