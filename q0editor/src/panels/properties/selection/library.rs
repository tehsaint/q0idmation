//! Library items have their own editable data, independent of stage instances.

use egui::Ui;
use q0s_format::transform::Affine;
use q0s_format::v2::{Asset, GradientFill, Stroke as VStroke, VectorAppearance, VectorMaterial};

use crate::app::{Action, EditorApp};
use crate::color_picker::PaintChange;

use super::super::{
    controls::{self as c, Mark, Rail, Track},
    paint,
};
use crate::ui::Icon;

pub(super) fn asset_properties(app: &mut EditorApp, ui: &mut Ui, id: u16) {
    let Some(asset_idx) = app.state.project.assets.iter().position(|a| a.id() == id) else {
        ui.label("Selection is no longer available");
        return;
    };
    let asset = &app.state.project.assets[asset_idx];
    let (icon, kind) = match asset {
        Asset::Bitmap(_) => (Mark::Icon(Icon::Graphics), "Bitmap"),
        Asset::Raster(_) => (
            Mark::Raster(crate::raster::RasterTool::Brush),
            "Raster drawing",
        ),
        Asset::Q0v(_) => (Mark::Icon(Icon::Play), "Media"),
        Asset::Model(_) => (Mark::Icon(Icon::Cube), "3D model"),
        Asset::Rig(_) => (Mark::Tool(crate::state::Tool::Rig), "Rig"),
        Asset::Vector(_) => (Mark::Tool(crate::state::Tool::Pen), "Vector"),
    };
    let name = app
        .state
        .project
        .asset_names
        .get(&id)
        .map(String::as_str)
        .filter(|s| !s.is_empty())
        .unwrap_or(kind);
    c::header(ui, icon, name);
    let info = |ui: &mut Ui, label: &str, value: String| {
        c::row(ui, label, |ui| {
            ui.label(egui::RichText::new(value).color(c::muted(ui)))
        });
    };

    let mut gradient = app
        .state
        .project
        .asset_appearances
        .get(&id)
        .and_then(crate::paint::effective_fill_gradient);
    let mut gradient_dirty = false;
    let mut dirty = false;
    match asset {
        Asset::Bitmap(b) => info(ui, "Pixels", format!("{} × {}", b.width, b.height)),
        Asset::Raster(raster) => info(ui, "Tiles", raster.tiles.len().to_string()),
        Asset::Q0v(media) => match q0video::q0v::probe_header(&media.bytes) {
            Ok(header) => {
                if header.spec.video {
                    info(
                        ui,
                        "Pixels",
                        format!("{} × {}", header.spec.width, header.spec.height),
                    );
                    info(
                        ui,
                        "Frames",
                        format!("{} at {} fps", header.spec.timeline_frames, header.spec.fps),
                    );
                }
                if header.spec.audio {
                    info(
                        ui,
                        "Audio",
                        format!(
                            "{} Hz · {} ch",
                            header.spec.audio_sample_rate, header.spec.audio_channels
                        ),
                    );
                    let seconds = header.audio_samples_per_channel as f64
                        / f64::from(header.spec.audio_sample_rate.max(1));
                    info(ui, "Duration", format!("{seconds:.2} s"));
                } else {
                    info(ui, "Audio", "None".to_string());
                }
            }
            Err(error) => c::note(ui, &format!("Invalid q0v file ({error})")),
        },
        Asset::Model(model) => {
            let data = &model.data;
            info(ui, "Meshes", data.meshes.len().to_string());
            info(ui, "Vertices", data.vertex_count().to_string());
            info(ui, "Triangles", data.triangle_count().to_string());
            info(
                ui,
                "Bones",
                data.nodes
                    .iter()
                    .filter(|node| node.bone)
                    .count()
                    .to_string(),
            );
            info(ui, "Clips", data.clips.len().to_string());
        }
        Asset::Rig(rig) => {
            info(ui, "Symbol", format!("q0rg {}", rig.owner_q0rg_id));
            info(ui, "Bones", rig.nodes.len().to_string());
            info(ui, "Controls", rig.controls.len().to_string());
            info(ui, "Constraints", rig.constraints.len().to_string());
        }
        Asset::Vector(v) => {
            let total_anchors: usize = v.paths.iter().map(|path| path.anchors.len()).sum();
            info(ui, "Paths", v.paths.len().to_string());
            info(ui, "Points", total_anchors.to_string());
            c::header(ui, Mark::Weight, "Stroke & fill");
            let (mut outline, mut fill) = (v.stroke, v.fill);
            ui.push_id(("asset_style", id), |ui| {
                // None in the picker takes the stroke off, while
                // the drawing keeps a fill.
                let mut no_stroke = outline.is_none();
                let mut color = outline.map_or(crate::state::DEFAULT_STROKE, |stroke| stroke.color);
                let (response, _) = paint::paint_swatch(
                    ui,
                    "Stroke",
                    color,
                    paint::caption(no_stroke, None),
                    |ui| {
                        crate::color_picker::edit_paint(
                            ui,
                            &mut color,
                            None,
                            Some(crate::color_picker::NoneSlot {
                                none: &mut no_stroke,
                                allowed: fill.is_some(),
                            }),
                        )
                    },
                );
                if response.changed() {
                    if no_stroke {
                        outline = None;
                    } else {
                        match outline.as_mut() {
                            Some(stroke) => stroke.color = color,
                            None => {
                                outline = Some(VStroke {
                                    color,
                                    width: 1.0,
                                    cap: q0s_format::geom::CapShape::Round,
                                    join: q0s_format::geom::JoinShape::Bevel,
                                })
                            }
                        }
                    }
                    dirty = true;
                }
                if let Some(s) = outline.as_mut() {
                    dirty |= paint::opacity(ui, "Stroke opacity", &mut s.color).changed();
                    dirty |= ui
                        .add(
                            Rail::new("Width", &mut s.width, 0.1..=64.0)
                                .suffix(" px")
                                .curved()
                                .track(Track::Size),
                        )
                        .changed();
                    dirty |= paint::cap_control(ui, &mut s.cap);
                    dirty |= paint::join_control(ui, &mut s.join);
                }
                // A colour, a gradient, or none (while a stroke stays).
                let bounds = crate::paint::vector_bounds(v).unwrap_or((
                    q0s_format::v2::Vec2::new(-50.0, -50.0),
                    q0s_format::v2::Vec2::new(50.0, 50.0),
                ));
                let mut no_fill = fill.is_none();
                let mut color = fill.unwrap_or(crate::state::DEFAULT_FILL);
                let mut pick = gradient
                    .as_ref()
                    .map(|g| crate::paint::PaintGradient::from_fill(g, Some(bounds)));
                let (_, change) = paint::paint_swatch(
                    ui,
                    "Fill",
                    color,
                    paint::caption(no_fill, pick.as_ref()),
                    |ui| {
                        crate::color_picker::edit_paint(
                            ui,
                            &mut color,
                            Some(&mut pick),
                            Some(crate::color_picker::NoneSlot {
                                none: &mut no_fill,
                                allowed: outline.is_some(),
                            }),
                        )
                    },
                );
                if no_fill {
                    if fill.take().is_some() {
                        dirty = true;
                    }
                } else {
                    if fill.is_none() {
                        fill = Some(color);
                        dirty = true;
                    }
                    match change {
                        PaintChange::None => {}
                        PaintChange::Color => {
                            fill = Some(color);
                            dirty = true;
                        }
                        PaintChange::Stops => {
                            if let (Some(old), Some(pick)) = (gradient.as_mut(), pick.as_ref()) {
                                old.stops = pick.stops.clone();
                            }
                            gradient_dirty = true;
                        }
                        PaintChange::Shape => {
                            gradient = pick.map(|pick| pick.fit(bounds));
                            gradient_dirty = true;
                        }
                    }
                }
                if fill.is_none() && gradient.take().is_some() {
                    gradient_dirty = true;
                }

                if gradient.is_none() {
                    if let Some(color) = fill.as_mut() {
                        dirty |= paint::opacity(ui, "Fill opacity", color).changed();
                    }
                }
                if let Some(fill_gradient) = gradient.as_mut() {
                    c::header(ui, Mark::Transform, "Gradient");
                    if edit_gradient_placement(ui, fill_gradient) {
                        gradient_dirty = true;
                    }
                }
            });
            if (dirty || gradient_dirty) && c::first_change(ui) {
                app.history
                    .snapshot_with_session(&app.state.project, &app.session);
            }
            if dirty {
                if let Asset::Vector(vector) = &mut app.state.project.assets[asset_idx] {
                    vector.stroke = outline;
                    vector.fill = fill;
                }
            }
        }
    }

    if gradient_dirty {
        if let Some(fill_gradient) = gradient {
            let appearance = app
                .state
                .project
                .asset_appearances
                .entry(id)
                .or_insert_with(empty_vector_appearance);
            crate::paint::set_fill_gradient_local(appearance, fill_gradient);
        } else {
            let remove = if let Some(appearance) = app.state.project.asset_appearances.get_mut(&id)
            {
                appearance.fill_gradient = None;
                crate::paint::is_redundant_solid_appearance(appearance)
                    || appearance_is_empty(appearance)
            } else {
                false
            };
            if remove {
                app.state.project.asset_appearances.remove(&id);
            }
        }
        dirty = true;
    }

    if dirty {
        app.textures.invalidate_assets([id]);
        app.state.mark_dirty();
    }
}

pub(super) fn q0rg_properties(app: &mut EditorApp, ui: &mut Ui, id: u16) {
    let Some(q0rg_idx) = app.state.project.q0rgs.iter().position(|q| q.q0rg_id == id) else {
        ui.label("Selection is no longer available");
        return;
    };
    let is_group = crate::graphics::is_group_q0rg(&app.state.project.q0rgs[q0rg_idx]);
    let symbol_name =
        crate::graphics::display_q0rg_name(&app.state.project.q0rgs[q0rg_idx]).to_string();
    c::header(
        ui,
        if is_group {
            Mark::Transform
        } else {
            Mark::Symbol
        },
        &symbol_name,
    );
    let mut wants_snapshot = false;
    let mut dirty = false;
    let mut queued_open_q0rg_id: Option<u16> = None;
    let mut requested_frame_count: Option<u32> = None;
    let mut name_draft = app.state.project.q0rgs[q0rg_idx].name.clone();
    {
        let q0rg = &app.state.project.q0rgs[q0rg_idx];
        if !is_group {
            let name = c::row(ui, "Name", |ui| {
                crate::ui::name_edit::field(
                    ui,
                    egui::TextEdit::singleline(&mut name_draft).desired_width(ui.available_width()),
                )
            });
            wants_snapshot = c::first_text_edit(ui, &name);
            dirty = name.changed();
        }
        let mut frames = q0rg.frame_count;
        if c::row(ui, "Frames", |ui| {
            c::number(
                ui,
                egui::DragValue::new(&mut frames).clamp_range(1..=u32::MAX),
            )
        })
        .changed()
        {
            requested_frame_count = Some(frames);
        }
        c::header(ui, Mark::Script, "q0lang");
        // Compact preview: line / char count + first non-empty line. The
        // full editing surface lives in its own resizable window opened
        // via the button below (or F9), so we don't cram a tiny
        // unhighlighted multiline TextEdit into the side panel.
        let line_count = q0rg.script.lines().count().max(1);
        let char_count = q0rg.script.chars().count();
        let preview_line = q0rg
            .script
            .lines()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("");
        if !preview_line.is_empty() {
            let caption = format!(
                "{line_count} line{} · {char_count} character{}",
                if line_count == 1 { "" } else { "s" },
                if char_count == 1 { "" } else { "s" }
            );
            ui.label(egui::RichText::new(caption).small().color(c::muted(ui)));
            ui.add(egui::Label::new(egui::RichText::new(preview_line).monospace()).truncate(true));
        }
        if c::action(ui, Mark::Icon(Icon::Rename), "Open script editor…")
            .on_hover_text("Edit this symbol’s script (F9)")
            .clicked()
        {
            queued_open_q0rg_id = Some(id);
        }
    }

    if wants_snapshot {
        app.history
            .snapshot_with_session(&app.state.project, &app.session);
    }
    if dirty {
        app.state.project.q0rgs[q0rg_idx].name = name_draft;
        app.state.mark_dirty();
    }
    if let Some(id) = queued_open_q0rg_id {
        app.queue(Action::OpenQ0langEditor(Some(id)));
    }
    if let Some(frame_count) = requested_frame_count {
        app.queue(Action::SetQ0rgFrameCount(id, frame_count));
    }
}

/// Where a gradient sits on its drawing, exactly. The paint box covers
/// angle and size; this is for nudging its centre and axes by hand.
fn edit_gradient_placement(ui: &mut Ui, gradient: &mut GradientFill) -> bool {
    let mut changed = false;
    let t = &mut gradient.transform;
    for (label, x, y) in [
        ("Centre", &mut t.tx, &mut t.ty),
        ("X axis", &mut t.a11, &mut t.a21),
        ("Y axis", &mut t.a12, &mut t.a22),
    ] {
        let [a, b] = c::row(ui, label, |ui| {
            c::pair(
                ui,
                ["X", "Y"],
                [
                    egui::DragValue::new(x).speed(0.25),
                    egui::DragValue::new(y).speed(0.25),
                ],
            )
        });
        changed |= a.changed() || b.changed();
    }
    changed
}

fn empty_vector_appearance() -> VectorAppearance {
    VectorAppearance {
        material: VectorMaterial::Solid,
        erase_mask: Vec::new(),
        material_source: Vec::new(),
        clip_mask: Vec::new(),
        field_transform: Affine::IDENTITY,
        fill_gradient: None,
    }
}

fn appearance_is_empty(appearance: &VectorAppearance) -> bool {
    matches!(appearance.material, VectorMaterial::Solid)
        && appearance.erase_mask.is_empty()
        && appearance.material_source.is_empty()
        && appearance.clip_mask.is_empty()
        && appearance.field_transform == Affine::IDENTITY
        && appearance.fill_gradient.is_none()
}
