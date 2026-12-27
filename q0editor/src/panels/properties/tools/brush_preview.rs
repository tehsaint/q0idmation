use std::f32::consts::{PI, TAU};
use std::sync::Arc;

use egui::{Color32, ColorImage, Id, Rect, TextureHandle, TextureOptions, Ui};
use q0s_format::v2::Vec2;

use super::super::controls as c;
use crate::advanced_brush::{
    advanced_dabs, dab_surfaces, AdvancedBrushSample, AdvancedBrushSettings, AdvancedBrushStroke,
};
use crate::brush::{self, BrushSample, BrushSettings};

// One canonical gesture, rendered at double resolution for linear sampling.
const WIDTH: usize = 240;
const HEIGHT: usize = 23;
const SCALE: usize = 2;

#[derive(Clone)]
struct Preview<T, D> {
    settings: T,
    texture: TextureHandle,
    data: D,
}

pub(super) fn paint(ui: &Ui, id: Id, rect: Rect, settings: AdvancedBrushSettings) {
    if !ui.is_rect_visible(rect) {
        return;
    }

    // Keep one white mask per card. Resizing, hovering and switching themes
    // only change how we display the mask.
    let alpha = settings.color.a;
    let mut settings = settings.sanitized();
    settings.color = q0s_format::v2::Rgba {
        r: 255,
        g: 255,
        b: 255,
        a: 255,
    };
    let (texture, ()) = cached_mask(ui, id, settings, |settings| (render(settings), ()));
    let tint = ui
        .visuals()
        .strong_text_color()
        .gamma_multiply(f32::from(alpha.max(96)) / 255.0);
    ui.painter().image(
        texture.id(),
        rect,
        Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
        tint,
    );
}

fn cached_mask<T, D>(
    ui: &Ui,
    id: Id,
    settings: T,
    rasterize: impl FnOnce(T) -> (ColorImage, D),
) -> (TextureHandle, D)
where
    T: Copy + PartialEq + Send + Sync + 'static,
    D: Clone + Send + Sync + 'static,
{
    let cached = ui.data(|data| data.get_temp::<Preview<T, D>>(id));
    if let Some(preview) = cached.filter(|preview| preview.settings == settings) {
        return (preview.texture, preview.data);
    }
    let (image, data) = rasterize(settings);
    let preview = Preview {
        settings,
        texture: ui
            .ctx()
            .load_texture("brush preview", image, TextureOptions::LINEAR),
        data,
    };
    ui.data_mut(|d| d.insert_temp(id, preview.clone()));
    (preview.texture, preview.data)
}

// Each doubling still changes the swatch, even well past its physical height.
// Keep a legible minimum for fine tips and leave room for the bends.
fn sample_width(size: f32, maximum: f32) -> f32 {
    let t = (size.clamp(0.1, maximum) / 0.1).ln() / (maximum / 0.1).ln();
    egui::lerp(2.0..=12.0, t)
}

// Use the same gesture for every brush, independent of the panel width.
// Press down on the first curve, then accelerate into a light upstroke.
fn stroke(mut settings: AdvancedBrushSettings) -> AdvancedBrushStroke {
    let mut size = sample_width(settings.size, 1024.0);
    let glow = settings.glow && settings.glow_opacity > 0.0;
    if glow {
        size *= 0.8;
    }
    settings.glow_radius = (settings.glow_radius * size / settings.size).min(11.0);
    settings.size = size;
    let amplitude = if glow { 3.9 } else { 5.4 };
    let samples = gesture(amplitude).collect();
    AdvancedBrushStroke { settings, samples }
}

fn gesture(amplitude: f32) -> impl Iterator<Item = AdvancedBrushSample> {
    const STEPS: usize = 56;
    (0..=STEPS).map(move |index| {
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
}

// This gesture always travels left to right with no loops. Each column
// therefore has one interval of ink. Take its outer edges from the same
// nib bridges as a finished stroke, preserving subpixel coverage at both edges.
fn render(settings: AdvancedBrushSettings) -> ColorImage {
    let stroke = stroke(settings);
    let mut spans = Spans::new();
    for surface in dab_surfaces(&advanced_dabs(&stroke)) {
        for edge in surface.exterior().0.windows(2) {
            let (a, b) = (edge[0], edge[1]);
            spans.edge(a.x, a.y, b.x, b.y);
        }
    }
    let mut mask = spans.mask();
    let settings = stroke.settings;
    if settings.glow && settings.glow_opacity > 0.0 {
        // Match the soft halo material's support radius in the vector renderer.
        let halo = image::imageops::blur(&mask, settings.glow_radius * SCALE as f32 / 3.5);
        for (body, glow) in mask.iter_mut().zip(halo.iter()) {
            *body = (*body).max((f32::from(*glow) * settings.glow_opacity).round() as u8);
        }
    }
    texture_image(mask)
}

struct Spans([(f64, f64); WIDTH * SCALE]);
impl Spans {
    fn new() -> Self {
        Self([(f64::INFINITY, f64::NEG_INFINITY); WIDTH * SCALE])
    }

    fn edge(&mut self, ax: f64, ay: f64, bx: f64, by: f64) {
        let scale = SCALE as f64;
        let start = (ax.min(bx) * scale - 0.5).ceil() as usize;
        let end = (ax.max(bx) * scale - 0.5).ceil() as usize;
        for (x, (top, bottom)) in self.0.iter_mut().enumerate().take(end).skip(start) {
            let t = ((x as f64 + 0.5) / scale - ax) / (bx - ax);
            let y = (ay + (by - ay) * t) * scale;
            *top = top.min(y);
            *bottom = bottom.max(y);
        }
    }

    fn mask(&self) -> image::GrayImage {
        image::GrayImage::from_fn((WIDTH * SCALE) as u32, (HEIGHT * SCALE) as u32, |x, y| {
            let (top, bottom) = self.0[x as usize];
            let y = f64::from(y);
            let coverage = (bottom.min(y + 1.) - top.max(y)).max(0.);
            image::Luma([(coverage * 255.).round() as u8])
        })
    }
}

fn texture_image(mask: image::GrayImage) -> ColorImage {
    ColorImage {
        size: [mask.width() as usize, mask.height() as usize],
        pixels: mask
            .into_raw()
            .into_iter()
            .map(|a| Color32::from_rgba_premultiplied(a, a, a, a))
            .collect(),
    }
}

type Dabs = Arc<[(Vec2, f32)]>;

/// The same pressure / speed gesture as the advanced presets, swept by
/// the classic brush engine, including the actual square and chisel tips.
fn classic_mask(settings: BrushSettings) -> (ColorImage, Dabs) {
    let mut points =
        gesture(4.8).map(|s| BrushSample::pointer(s.position, s.pressure, s.time_seconds));
    let mut stroke = brush::brush_begin(settings, points.next().unwrap());
    for sample in points {
        brush::brush_add_sample(&mut stroke, settings, sample);
    }
    let mut spans = Spans::new();
    for segment in brush::brush_prerender_geometry(&mut stroke) {
        for (a, b) in segment.iter().zip(segment.iter().cycle().skip(1)) {
            spans.edge(a.x.into(), a.y.into(), b.x.into(), b.y.into());
        }
    }
    (
        texture_image(spans.mask()),
        brush::brush_prerender_dabs(&stroke).into(),
    )
}

// Preview samples travel left to right. Interpolate in the brush's space
// before scaling to the dock so the outline follows the ink at any width.
fn dab_at(dabs: &[(Vec2, f32)], x: f32) -> (Vec2, f32) {
    let i = dabs
        .partition_point(|(p, _)| p.x < x)
        .clamp(1, dabs.len() - 1);
    let (a, sa) = dabs[i - 1];
    let (b, sb) = dabs[i];
    let t = egui::remap_clamp(x, a.x..=b.x, 0.0..=1.0);
    (
        Vec2::new(egui::lerp(a.x..=b.x, t), egui::lerp(a.y..=b.y, t)),
        egui::lerp(sa..=sb, t),
    )
}

pub(super) fn classic(ui: &mut Ui, mut brush: BrushSettings, eraser: bool) {
    let (r, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 35.), egui::Sense::hover());
    if !ui.is_rect_visible(r) {
        return;
    }
    // Only the tip and size response affect a raw sweep. Keep the mask
    // when the user edits colour, smoothing, stage scale or eraser sync.
    let alpha = brush.color.a;
    brush.size = sample_width(brush.size, 512.0);
    brush.color = BrushSettings::default().color;
    brush.smoothing = 0;
    brush.sync_with_eraser = false;
    brush.scale_with_stage = false;
    let (mask, dabs) = cached_mask(ui, response.id.with("nib_preview"), brush, classic_mask);
    let p = ui.painter();
    let paper = c::surface(ui, 0.05);
    let ink = ui.visuals().strong_text_color();
    let band = crate::ui::blend(paper, c::accent(ui), 0.64);
    p.rect_filled(r, c::radius(ui), if eraser { band } else { paper });
    let area = r.shrink2(egui::vec2(7., 5.));
    p.image(
        mask.id(),
        area,
        Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
        if eraser {
            ui.visuals().panel_fill
        } else {
            ink.gamma_multiply(f32::from(alpha.max(96)) / 255.0)
        },
    );
    if let Some(pos) = response.hover_pos() {
        let scale = area.size() / egui::vec2(WIDTH as f32, HEIGHT as f32);
        let (point, size) = dab_at(&dabs, (pos.x - area.left()) / scale.x);
        let outline = brush::nib_outline(brush.nib, size, point);
        p.add(egui::Shape::closed_line(
            outline
                .into_iter()
                .map(|p| area.min + egui::vec2(p.x, p.y) * scale)
                .collect(),
            egui::Stroke::new(1.5_f32, if eraser { ink } else { c::accent(ui) }),
        ));
    }
    response.on_hover_text(
        "Tip preview at a reduced scale. Pressure peaks early and speed increases towards the end.",
    );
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
    fn swatches_grow_past_36_px_and_the_hover_outline_tracks_pressure() {
        let coverage =
            |image: ColorImage| image.pixels.iter().map(|p| u32::from(p.a())).sum::<u32>();
        let mut previous = (0, 0);
        for size in [0.1, 1., 18., 36., 80., 158., 512.] {
            let (mask, _) = classic_mask(BrushSettings {
                size: sample_width(size, 512.),
                ..Default::default()
            });
            let advanced = render(AdvancedBrushSettings {
                size,
                ..Default::default()
            });
            let next = (coverage(mask), coverage(advanced));
            assert!(
                next.0 > previous.0 && next.1 > previous.1,
                "size {size} stopped changing the preview"
            );
            previous = next;
        }
        let (_, dabs) = classic_mask(BrushSettings {
            size: 10.,
            pressure_size: true,
            ..Default::default()
        });
        let (point, peak) = dab_at(&dabs, 102.5);
        assert!((point.x - 102.5).abs() < 0.01);
        assert!(peak > dab_at(&dabs, 0.).1 * 2.);
        assert!(peak > dab_at(&dabs, WIDTH as f32).1 * 2.);
    }

    #[test]
    fn classic_tips_have_continuous_distinct_profiles() {
        let mut profiles = Vec::new();
        for nib in brush::BrushNib::ALL {
            let settings = BrushSettings {
                size: 9.,
                nib,
                ..Default::default()
            };
            let (image, _) = classic_mask(settings);
            let [width, height] = image.size;
            for x in 8 * SCALE..width - 8 * SCALE {
                assert!(
                    (0..height).any(|y| image.pixels[y * width + x].a() > 0),
                    "{nib:?} has a gap at {x}"
                );
            }
            assert!(
                !profiles.contains(&image),
                "{nib:?} must have its own silhouette"
            );
            profiles.push(image);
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
        settings.color.a = 77;
        settings.color.g = 13;
        assert_eq!(uploads(650.0, settings), 0);
        settings.roundness = 0.2;
        assert_eq!(uploads(650.0, settings), 1);
    }
}
