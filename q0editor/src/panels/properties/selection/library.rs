//! Library items have their own editable data, independent of stage instances.

use egui::Ui;
use q0s_format::transform::Affine;
use q0s_format::v2::{Asset, GradientFill, Stroke as VStroke, VectorAppearance, VectorMaterial};

use crate::app::{Action, EditorApp};
use crate::color_picker::PaintChange;

use super::super::paint::{rgba_to_color32, stroke_shape_pickers, unmultiplied};

pub(super) fn asset_properties(app: &mut EditorApp, ui: &mut Ui, id: u16) {
    let Some(asset_idx) = app.state.project.assets.iter().position(|a| a.id() == id) else {
        ui.label("Selection is no longer available");
        return;
    };
    crate::ui::section_header(ui, "Asset");

    let mut gradient = app
        .state
        .project
        .asset_appearances
        .get(&id)
        .and_then(crate::paint::effective_fill_gradient);
    let mut gradient_dirty = false;
    let mut dirty = false;
    let asset = &mut app.state.project.assets[asset_idx];
    match asset {
        Asset::Bitmap(b) => {
            ui.label(format!("Bitmap {} x {}", b.width, b.height));
        }
        Asset::Raster(raster) => {
            ui.label(format!("Raster drawing: {} tiles", raster.tiles.len()));
        }
        Asset::Q0v(v) => match q0video::q0v::probe_header(&v.bytes) {
            Ok(header) => {
                ui.label(format!(
                    "q0v {} x {}",
                    header.spec.width, header.spec.height
                ));
                ui.label(format!(
                    "{} frame(s) at {} fps",
                    header.spec.timeline_frames, header.spec.fps
                ));
                ui.label(if header.spec.audio {
                    format!(
                        "audio: {} hz / {} channel(s)",
                        header.spec.audio_sample_rate, header.spec.audio_channels
                    )
                } else {
                    "audio: none".to_string()
                });
            }
            Err(error) => {
                ui.label(format!("invalid q0v: {error}"));
            }
        },
        Asset::Model(model) => {
            let data = &model.data;
            ui.label(format!("3D model: {} mesh(es)", data.meshes.len()));
            ui.label(format!(
                "{} vertices / {} triangles",
                data.vertex_count(),
                data.triangle_count()
            ));
            let bones = data.nodes.iter().filter(|node| node.bone).count();
            ui.label(format!("{bones} bone(s) / {} clip(s)", data.clips.len()));
        }
        Asset::Rig(rig) => {
            ui.label(format!("Rig for q0rg {}", rig.owner_q0rg_id));
            ui.label(format!(
                "{} bones / {} controls / {} constraints",
                rig.nodes.len(),
                rig.controls.len(),
                rig.constraints.len()
            ));
        }
        Asset::Vector(v) => {
            ui.label(format!("Vector: {} path(s)", v.paths.len()));
            let total_anchors: usize = v.paths.iter().map(|p| p.anchors.len()).sum();
            ui.label(format!("Boundary points: {total_anchors}"));

            ui.add_space(4.0);
            egui::Grid::new(format!("asset_style_{id}"))
                .num_columns(2)
                .show(ui, |ui| {
                    // None in the picker takes the stroke off, while
                    // the drawing keeps a fill.
                    ui.label("Stroke");
                    let mut no_stroke = v.stroke.is_none();
                    let mut c = rgba_to_color32(
                        v.stroke
                            .map_or(crate::state::DEFAULT_STROKE, |stroke| stroke.color),
                    );
                    if crate::color_picker::optional_color_edit_button(
                        ui,
                        &mut c,
                        &mut no_stroke,
                        v.fill.is_some(),
                    )
                    .changed()
                    {
                        if no_stroke {
                            v.stroke = None;
                        } else {
                            let color = unmultiplied(c);
                            match v.stroke.as_mut() {
                                Some(stroke) => stroke.color = color,
                                None => {
                                    v.stroke = Some(VStroke {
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
                    ui.end_row();

                    if let Some(s) = v.stroke.as_mut() {
                        ui.label("Width");
                        if ui
                            .add(
                                egui::DragValue::new(&mut s.width)
                                    .speed(0.1)
                                    .clamp_range(0.1..=64.0),
                            )
                            .changed()
                        {
                            dirty = true;
                        }
                        ui.end_row();

                        // Per-asset ends and corners, persisted in project and
                        // export files.
                        if stroke_shape_pickers(ui, ("asset", id), &mut s.cap, &mut s.join) {
                            dirty = true;
                        }
                    }

                    // A colour, a gradient, or none (while a stroke stays).
                    ui.label("Fill");
                    let bounds = crate::paint::vector_bounds(v).unwrap_or((
                        q0s_format::v2::Vec2::new(-50.0, -50.0),
                        q0s_format::v2::Vec2::new(50.0, 50.0),
                    ));
                    let mut no_fill = v.fill.is_none();
                    let mut c = rgba_to_color32(v.fill.unwrap_or(crate::state::DEFAULT_FILL));
                    let mut pick = gradient
                        .as_ref()
                        .map(|g| crate::paint::PaintGradient::from_fill(g, Some(bounds)));
                    let (_, change) = crate::color_picker::optional_paint_edit_button(
                        ui,
                        &mut c,
                        &mut pick,
                        &mut no_fill,
                        v.stroke.is_some(),
                    );
                    if no_fill {
                        if v.fill.take().is_some() {
                            dirty = true;
                        }
                    } else {
                        if v.fill.is_none() {
                            v.fill = Some(unmultiplied(c));
                            dirty = true;
                        }
                        match change {
                            PaintChange::None => {}
                            PaintChange::Color => {
                                v.fill = Some(unmultiplied(c));
                                dirty = true;
                            }
                            PaintChange::Stops => {
                                if let (Some(old), Some(pick)) = (gradient.as_mut(), pick.as_ref())
                                {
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
                    if v.fill.is_none() && gradient.take().is_some() {
                        gradient_dirty = true;
                    }
                    ui.end_row();

                    if let Some(fill_gradient) = gradient.as_mut() {
                        if edit_gradient_placement(ui, fill_gradient) {
                            gradient_dirty = true;
                        }
                    }
                });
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
        app.textures.invalidate_assets([id]);
        dirty = true;
    }

    if dirty {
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
    if is_group {
        crate::ui::section_header(ui, &symbol_name);
    } else {
        crate::ui::section_header(ui, &format!("Symbol: {symbol_name}"));
    }

    let mut wants_snapshot = false;
    let mut dirty = false;
    let mut queued_open_q0rg_id: Option<u16> = None;
    let mut requested_frame_count: Option<u16> = None;
    let mut name_draft = app.state.project.q0rgs[q0rg_idx].name.clone();
    {
        let q0rg = &mut app.state.project.q0rgs[q0rg_idx];
        egui::Grid::new("q0rg_props").num_columns(2).show(ui, |ui| {
            if !is_group {
                ui.label("Name");
                let r = ui.text_edit_singleline(&mut name_draft);
                if r.gained_focus() {
                    wants_snapshot = true;
                }
                if r.changed() {
                    dirty = true;
                }
                ui.end_row();
            }
            ui.label("Frames");
            let mut frame_count = q0rg.frame_count;
            let r = ui.add(egui::DragValue::new(&mut frame_count).clamp_range(1..=u16::MAX as i32));
            if r.changed() {
                requested_frame_count = Some(frame_count);
            }
            ui.end_row();
        });

        ui.add_space(6.0);
        ui.label(
            egui::RichText::new("Script (q0lang)")
                .color(app.settings.theme.text_dim.to_color32())
                .small(),
        );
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
        let preview = if preview_line.is_empty() {
            "<empty>".to_string()
        } else if preview_line.chars().count() > 48 {
            let mut s: String = preview_line.chars().take(45).collect();
            s.push_str("...");
            s
        } else {
            preview_line.to_string()
        };
        ui.label(
            egui::RichText::new(format!(
                "{line_count} line{}, {char_count} char{}",
                if line_count == 1 { "" } else { "s" },
                if char_count == 1 { "" } else { "s" },
            ))
            .small()
            .color(app.settings.theme.text_dim.to_color32()),
        );
        ui.label(
            egui::RichText::new(preview)
                .small()
                .italics()
                .color(app.settings.theme.text_dim.to_color32()),
        );
        let queued_open = ui
            .button("Open script editor...")
            .on_hover_text(
                "Full q0lang editor with syntax highlighting, line numbers, font picker (F9)",
            )
            .clicked();
        if queued_open {
            // Defer the action via the queue so we don't double-borrow `app`
            // (this fn already holds `&mut q0rg` from `app.state.project`).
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
    let labels = [
        ("Centre X", &mut gradient.transform.tx),
        ("Centre Y", &mut gradient.transform.ty),
        ("X axis X", &mut gradient.transform.a11),
        ("X axis Y", &mut gradient.transform.a21),
        ("Y axis X", &mut gradient.transform.a12),
        ("Y axis Y", &mut gradient.transform.a22),
    ];
    for (label, value) in labels {
        ui.label(label);
        if ui.add(egui::DragValue::new(value).speed(0.25)).changed() {
            changed = true;
        }
        ui.end_row();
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
