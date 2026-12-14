//! Force layers have ordinary F5/F6/F7 keys and motion tweens. Their empty
//! vector carries a pose, while all handles are painted only in the editor.
use crate::app::{Action, EditorApp};
use crate::render::StageView;
use crate::state::{Selection, TimelineSelection};
use crate::ui::FitToScreen;
use egui::{vec2, Color32, Context, Painter, Pos2, Rect, Stroke, Ui};
use q0physics::force::Field;
use q0s_format::v2::{
    Asset, ForceKind, ForceSettings, Layer, LayerKey, LayerKind, Placement, ProjectV2, Rgba,
    Target, Transform2D, Tween, Vec2,
};

pub const COLOR: Color32 = Color32::from_rgb(48, 201, 184);

#[derive(Default, Clone, Debug)]
pub struct ForceSession {
    pub open: bool,
    pro: bool,
    filter: String,
    bake_message: String,
    drag: Option<Drag>,
    editing: Option<(u16, u16, u16)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Grip {
    Move,
    Radius,
    Aim,
    Strength,
}

#[derive(Clone, Copy, Debug)]
struct Drag {
    owner: u16,
    layer: u16,
    frame: u16,
    grip: Grip,
    press: Vec2,
    start: Transform2D,
    index: Option<usize>,
}

fn name(kind: ForceKind) -> &'static str {
    match kind {
        ForceKind::Wind => "Wind",
        ForceKind::Gravity => "Gravity",
        ForceKind::Explosion => "Explosion",
        ForceKind::Attraction => "Attraction",
        ForceKind::Vortex => "Vortex",
    }
}

fn layers(project: &ProjectV2, q: u16) -> impl Iterator<Item = (&Layer, ForceSettings)> {
    project
        .q0rgs
        .iter()
        .find(|s| s.q0rg_id == q)
        .into_iter()
        .flat_map(|s| &s.layers)
        .filter_map(move |l| {
            let LayerKind::Force(settings) = project.layer_metadata(q, l.layer_id).kind else {
                return None;
            };
            Some((l, settings))
        })
}

fn select(app: &mut EditorApp, id: u16) {
    let s = &mut app.session;
    s.current_layer_id = id;
    s.selection = Selection::None;
    s.camera_track_selected = false;
    s.camera_timeline_selection = None;
    s.timeline_rig_key_selection = None;
    s.timeline_layer_selection = None;
    s.timeline_cell_selection = None;
    s.pending_timeline_frame = None;
    s.timeline_selection = Some(TimelineSelection::single(id, s.current_frame));
}

fn carrier(project: &mut ProjectV2) -> Result<u16, String> {
    const NAME: &str = "Force anchor";
    if let Some(id) = project.assets.iter().find_map(|asset| match asset {
        Asset::Vector(v)
            if v.paths.is_empty()
                && project
                    .asset_names
                    .get(&v.asset_id)
                    .is_some_and(|n| n == NAME) =>
        {
            Some(v.asset_id)
        }
        _ => None,
    }) {
        return Ok(id);
    }
    let mut ids = crate::sim_bake::AssetIds::new(project);
    crate::sim_bake::add_drawing(
        project,
        &mut ids,
        Vec::new(),
        Rgba {
            r: 0,
            g: 0,
            b: 0,
            a: 0,
        },
        NAME.into(),
        crate::sim_bake::PHYSICS_FOLDER,
    )
}

fn add(app: &mut EditorApp, kind: ForceKind, existing: Option<u16>) -> Result<(), String> {
    let q = app.session.current_q0rg_id;
    let frame = app.session.current_frame;
    let project = &mut app.state.project;
    if existing.is_some_and(|id| project.layer_is_locked(q, id)) {
        return Err("unlock the force layer first".into());
    }
    app.history.snapshot_with_session(project, &app.session);
    let asset = carrier(project)?;
    let id = if let Some(id) = existing {
        id
    } else {
        let title = format!("Force / {}", name(kind));
        let mut label = title.clone();
        let mut n = 1;
        while layers(project, q).any(|(l, _)| l.name == label) {
            n += 1;
            label = format!("{title} {n}");
        }
        let id = crate::sim_bake::effect_layer(project, q, None, &label)?;
        project
            .layer_metadata
            .entry(LayerKey::new(q, id))
            .or_default()
            .kind = LayerKind::Force(ForceSettings::new(kind));
        id
    };
    let meta = &project.meta;
    let transform = Transform2D {
        tx: f32::from(meta.stage_width) * 0.5,
        ty: f32::from(meta.stage_height) * 0.5,
        sx: (f32::from(meta.stage_height.min(meta.stage_width)) * 0.0035).max(0.5),
        sy: if kind == ForceKind::Gravity {
            1.98
        } else {
            1.75
        },
        rotation: if kind == ForceKind::Gravity {
            std::f32::consts::FRAC_PI_2
        } else {
            0.0
        },
        ..Transform2D::IDENTITY
    };
    crate::sim_bake::reach_frame(project, q, id, frame);
    crate::sim_bake::key_frame(
        project,
        q,
        id,
        frame,
        vec![Placement {
            instance_id: 0,
            frame,
            target: Target::Asset(asset),
            transform,
            pivot: Some(Vec2::new(0.0, 0.0)),
            tween: Tween::None,
            fx: Default::default(),
        }],
    );
    app.state.mark_dirty();
    app.session.force.filter.clear();
    select(app, id);
    app.session.status =
        "drag the centre to move the force, or key and tween it on the timeline".into();
    Ok(())
}

fn key(app: &mut EditorApp, id: u16, snapshot: bool) -> Option<usize> {
    let q = app.session.current_q0rg_id;
    let frame = app.session.current_frame;
    let project = &mut app.state.project;
    if project.layer_is_locked(q, id) || !project.layer_is_visible(q, id) {
        return None;
    }
    let (l, cfg) = layers(project, q).find(|(l, _)| l.layer_id == id)?;
    let (i, _) = Field::on_layer(l, cfg, frame)?;
    let held = l.placements[i].frame != frame;
    if snapshot {
        app.history
            .snapshot_layers_with_session(project, &app.session, &[(q, id)], &[]);
    }
    if !held {
        return Some(i);
    }
    let map = crate::tools::materialize_layer_keyframe_for_edit(project, q, id, frame)?;
    app.mark_timeline_render_dirty();
    map.get(&i).copied()
}

fn set_pose(app: &mut EditorApp, id: u16, index: usize, pose: Transform2D) {
    let q = app.session.current_q0rg_id;
    let project = &mut app.state.project;
    if project.layer_is_locked(q, id)
        || !project.layer_is_visible(q, id)
        || !matches!(project.layer_metadata(q, id).kind, LayerKind::Force(_))
    {
        return;
    }
    let Some(p) = project
        .q0rgs
        .iter_mut()
        .find(|s| s.q0rg_id == q)
        .and_then(|s| s.layers.iter_mut().find(|l| l.layer_id == id))
        .and_then(|l| l.placements.get_mut(index))
    else {
        return;
    };
    if p.frame == app.session.current_frame && p.transform != pose {
        p.transform = pose;
        app.mark_placement_transforms_changed(&[(q, id, index)]);
    }
}

pub fn render_window(app: &mut EditorApp, ctx: &Context) {
    if !app.settings.physics_enabled || !app.session.force.open {
        app.session.force.drag = None;
        app.session.force.editing = None;
        return;
    }
    let mut open = true;
    crate::dialog::Dialog::new("Force")
        .open(&mut open)
        .default_size([385.0, 660.0])
        .default_pos(ctx.screen_rect().right_top() + vec2(-720.0, 80.0))
        .max_height((ctx.screen_rect().height() - 100.0).max(240.0))
        .resizable(true)
        .fit_to_screen(ctx)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| contents(app, ui));
        });
    app.session.force.open = open;
}

fn glyph(p: &Painter, rect: Rect, kind: ForceKind, ink: Color32) {
    let c = rect.center();
    let r = rect.width() * 0.43;
    let stroke = Stroke::new(1.5_f32, ink);
    match kind {
        ForceKind::Wind => crate::ui::paint_icon(p, rect, crate::ui::Icon::Force, ink),
        ForceKind::Gravity => {
            for x in [-0.62, 0.0, 0.62] {
                p.arrow(c + vec2(x * r, -r), vec2(0.0, r * 1.5), stroke);
            }
            p.line_segment([c + vec2(-r, r), c + vec2(r, r)], stroke);
        }
        ForceKind::Vortex => {
            let points = (0..=40)
                .map(|i| {
                    let t = i as f32 / 40.0;
                    c + egui::Vec2::angled(t * 10.0) * (0.1 + t) * r
                })
                .collect();
            p.add(egui::Shape::line(points, stroke));
        }
        ForceKind::Explosion | ForceKind::Attraction => {
            p.circle_filled(c, r * 0.14, ink);
            for i in 0..6 {
                let v = egui::Vec2::angled(i as f32 * std::f32::consts::TAU / 6.0) * r;
                let (a, b) = if kind == ForceKind::Explosion {
                    (0.4, 0.68)
                } else {
                    (1.08, -0.68)
                };
                p.arrow(c + v * a, v * b, stroke);
            }
        }
    }
}

fn preset(ui: &mut Ui, kind: ForceKind, width: f32) -> egui::Response {
    let label = name(kind);
    let (rect, response) = ui.allocate_exact_size(vec2(width, 53.0), egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, label));
    let visuals = ui.style().interact(&response);
    ui.painter()
        .rect(rect, 6.0, visuals.weak_bg_fill, visuals.bg_stroke);
    let ink = visuals.fg_stroke.color;
    glyph(
        ui.painter(),
        Rect::from_center_size(rect.center_top() + vec2(0.0, 17.0), vec2(21.0, 21.0)),
        kind,
        if ui.visuals().dark_mode { COLOR } else { ink },
    );
    ui.painter().text(
        rect.center_bottom() - vec2(0.0, 5.0),
        egui::Align2::CENTER_BOTTOM,
        label,
        egui::FontId::proportional(11.0),
        ink,
    );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(match kind {
            ForceKind::Wind => "Push in the arrow direction inside a circle",
            ForceKind::Gravity => "Add acceleration across the whole scene",
            ForceKind::Explosion => "Push outwards once on each key",
            ForceKind::Attraction => "Pull towards the centre",
            ForceKind::Vortex => "Swirl clockwise around the centre",
        })
}

fn add_group(groups: &mut u32, n: u8) {
    if *groups == u32::MAX {
        *groups = 0;
    }
    *groups |= 1u32 << n;
}

/// The dark rim and the small baseline shadow keep each group readable
/// independently of the theme's rectangular button style.
fn group_chip(ui: &mut Ui, n: u8) -> egui::Response {
    let (r, response) = ui.allocate_exact_size(vec2(47., 26.), egui::Sense::click());
    let label = n.to_string();
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, format!("Remove group {n}"))
    });
    let tint = crate::physics::group_color(n);
    let rim = Color32::from_rgb(21, 26, 32);
    let face = crate::ui::blend(rim, tint, if response.hovered() { 0.5 } else { 0.26 });
    let p = ui.painter();
    let rect = r.shrink(1.).translate(vec2(
        0.,
        if response.is_pointer_button_down_on() {
            1.
        } else {
            0.
        },
    ));
    p.rect_filled(rect.translate(vec2(0., 1.5)), 9., rim);
    p.rect(
        rect,
        9.,
        face,
        Stroke::new(
            1.3_f32,
            if response.hovered() {
                Color32::WHITE
            } else {
                tint
            },
        ),
    );
    let at = rect.center() + vec2(-6., 0.);
    p.text(
        at,
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(14.),
        Color32::WHITE,
    );
    let x = rect.right_center() - vec2(10., 0.);
    for d in [vec2(3., 3.), vec2(3., -3.)] {
        p.line_segment([x - d, x + d], Stroke::new(1.5_f32, Color32::WHITE));
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(format!(
            "Remove group {n}. Right-click to keep only this group."
        ))
}

fn group_mask(ui: &mut Ui, groups: &mut u32) {
    const MAX: u8 = q0s_format::physics::MAX_COLLISION_GROUP;
    let id = ui.make_persistent_id("force_group_number");
    let mut number = ui.data(|d| d.get_temp::<u8>(id)).unwrap_or(1);
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        ui.strong("Collision groups");
        ui.weak(format!("{} / 32", groups.count_ones()));
        if ui.small_button("All").clicked() {
            *groups = u32::MAX;
        }
        if ui.small_button("Clear").clicked() {
            *groups = 0;
        }
        if ui.small_button("Invert").clicked() {
            *groups = !*groups;
        }
    });
    ui.horizontal_wrapped(|ui| {
        if crate::ui::sized_icon_button(ui, crate::ui::Icon::Previous, "Previous group", 26.)
            .clicked()
        {
            number = number.checked_sub(1).unwrap_or(MAX);
        }
        let entry = ui.add_sized(
            [48., 26.],
            egui::DragValue::new(&mut number)
                .clamp_range(0..=MAX)
                .speed(0.15),
        );
        if crate::ui::sized_icon_button(ui, crate::ui::Icon::Next, "Next group", 26.).clicked() {
            number = (number + 1) % 32;
        }
        let all = *groups == u32::MAX;
        let exists = !all && *groups & (1u32 << number) != 0;
        let button = egui::Button::new(if all {
            "Use only"
        } else if exists {
            "Added"
        } else {
            "+ Add"
        })
        .rounding(8.)
        .min_size(vec2(76., 26.));
        if ui.add_enabled(!exists, button).clicked()
            || (entry.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
        {
            add_group(groups, number);
            number = (1..=32)
                .map(|step| (number + step) % 32)
                .find(|n| *groups & (1u32 << *n) == 0)
                .unwrap_or(number);
        }
        if number == 0 {
            ui.weak("Ungrouped");
        }
    });
    ui.data_mut(|d| d.insert_temp(id, number));
    let fill = ui.visuals().extreme_bg_color;
    egui::Frame::none()
        .inner_margin(7.)
        .rounding(9.)
        .fill(fill)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(5., 5.);
                match *groups {
                    0 => {
                        ui.weak("No groups selected. This field is muted.");
                    }
                    u32::MAX => {
                        ui.label("All groups");
                        ui.weak("including ungrouped objects");
                    }
                    mask => {
                        for n in 0..=MAX {
                            let bit = 1u32 << n;
                            if mask & bit == 0 {
                                continue;
                            }
                            let response = group_chip(ui, n);
                            if response.clicked() {
                                *groups &= !bit;
                            }
                            if response.secondary_clicked() {
                                *groups = bit;
                            }
                        }
                    }
                }
            });
        });
}

/// Sample the original span before changing it. Extra keys on a pulse
/// layer would trigger extra impulses, so only expand continuous fields.
fn bake_tween(app: &mut EditorApp, id: u16, index: usize) -> Option<usize> {
    let q = app.session.current_q0rg_id;
    let project = &app.state.project;
    let (layer, cfg) = layers(project, q).find(|(l, _)| l.layer_id == id)?;
    if cfg.impulse || project.layer_is_locked(q, id) || !project.layer_is_visible(q, id) {
        return None;
    }
    let source = layer.placements.get(index)?;
    let end = source.tween.to_frame()?;
    if !source.tween.is_motion() || end <= source.frame.saturating_add(1) {
        return None;
    }
    let mut keys = Vec::new();
    let timeline = q0s_format::raster::LayerTimeline::new(layer);
    for frame in source.frame + 1..end {
        let sample = q0s_format::raster::active_placement_states_with(layer, frame, &timeline)
            .into_iter()
            .find(|s| s.index == index)?;
        keys.push(Placement {
            frame,
            transform: sample.transform,
            fx: sample.fx,
            tween: Tween::None,
            ..source.clone()
        });
    }
    let count = keys.len();
    app.history
        .snapshot_layers_with_session(project, &app.session, &[(q, id)], &[]);
    let layer = app
        .state
        .project
        .q0rgs
        .iter_mut()
        .find(|s| s.q0rg_id == q)?
        .layers
        .iter_mut()
        .find(|l| l.layer_id == id)?;
    layer.placements[index].tween = Tween::None;
    layer.placements.extend(keys);
    layer.placements.sort_by_key(|p| p.frame);
    app.mark_timeline_render_dirty();
    Some(count)
}

fn bake_controls(app: &mut EditorApp, ui: &mut Ui, q: u16) {
    let physics = app.session.physics.bake_options();
    let particles = &app.session.particles;
    let one_emitter = particles.only_selected && particles.selected.is_some();
    let body_label = if physics.only.is_some() {
        "Bake selected body"
    } else {
        "Bake physics"
    };
    let emitter_label = if one_emitter {
        "Bake selected emitter"
    } else {
        "Bake particles"
    };
    ui.horizontal_wrapped(|ui| {
        if ui.button(body_label)
            .on_hover_text("Bake bodies and liquid using the Physics range and key spacing. Includes all visible forces.")
            .clicked(){
            crate::physics::bake_into_project(app,q);
            app.session.force.bake_message=app.session.physics.message.clone();
        }
        if ui.button(emitter_label)
            .on_hover_text("Bake particles over their emitter ranges with all visible forces.")
            .clicked(){
            crate::particles::bake_into_project(app,q);
            app.session.force.bake_message=app.session.particles.message.clone();
        }
    });
    if !app.session.force.bake_message.is_empty() {
        ui.small(&app.session.force.bake_message);
    }
}

fn layer_controls(ui: &mut Ui, cfg: &mut ForceSettings, pro: bool) {
    ui.separator();
    crate::ui::section_header(ui, "Whole layer");
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut cfg.impulse, false, "Continuous");
        ui.selectable_value(&mut cfg.impulse, true, "Pulse on keys");
        ui.checkbox(&mut cfg.options.reverse, "Reverse");
    });
    if cfg.impulse {
        ui.horizontal_wrapped(|ui| {
            ui.label("Repeat every");
            ui.add(
                egui::DragValue::new(&mut cfg.options.repeat)
                    .clamp_range(0..=65535)
                    .suffix(" frames"),
            );
            ui.weak("0 = keys only");
        });
    }
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut cfg.global, false, "Local");
        ui.selectable_value(&mut cfg.global, true, "Entire scene");
    });
    if !cfg.global {
        ui.add(
            egui::Slider::new(&mut cfg.falloff, 0..=100)
                .text("Edge fade")
                .suffix("%"),
        );
        if pro || cfg.options.inner_percent > 0 {
            ui.add(
                egui::Slider::new(&mut cfg.options.inner_percent, 0..=99)
                    .text("Hollow centre")
                    .suffix("%"),
            );
        }
    }
    if pro || cfg.options.arc_degrees < 360 {
        ui.add(
            egui::Slider::new(&mut cfg.options.arc_degrees, 1..=360)
                .text("Sector")
                .suffix(" deg"),
        );
    }
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut cfg.bodies, "Bodies & ropes");
        ui.checkbox(&mut cfg.liquids, "Liquid");
        ui.checkbox(&mut cfg.particles, "Particles");
    });
    group_mask(ui, &mut cfg.options.groups);
    if pro {
        if ui
            .small_button("Reset layer settings")
            .on_hover_text("Keep keyframes and motion tweens")
            .clicked()
        {
            *cfg = ForceSettings::new(cfg.kind);
        }
    }
}

fn contents(app: &mut EditorApp, ui: &mut Ui) {
    let q = app.session.current_q0rg_id;
    let frame = app.session.current_frame;
    if !ui.input(|i| i.pointer.primary_down()) {
        app.session.force.editing = None;
    }
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut app.session.force.pro, false, "Simple");
        ui.selectable_value(&mut app.session.force.pro, true, "Pro");
        ui.separator();
        ui.weak("Preview");
        let preview = app.session.physics.previewing;
        if ui
            .selectable_label(preview, "Physics")
            .on_hover_text("Play or scrub the timeline to see bodies and liquid")
            .clicked()
        {
            if preview {
                app.session.physics.stop_preview();
            } else {
                app.session.physics.open = true;
                app.session.physics.previewing = true;
            }
        }
        if app.settings.particles_enabled {
            let particles = &mut app.session.particles;
            if ui
                .selectable_label(particles.previewing, "Particles")
                .clicked()
            {
                if particles.previewing {
                    particles.stop_preview();
                } else {
                    particles.open = true;
                    particles.previewing = true;
                }
            }
        }
    });
    bake_controls(app, ui, q);
    ui.separator();
    ui.strong("Add force layer");
    let width = ((ui.available_width() - 16.0) / 5.0)
        .floor()
        .clamp(62.0, 105.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for kind in [
            ForceKind::Wind,
            ForceKind::Explosion,
            ForceKind::Gravity,
            ForceKind::Attraction,
            ForceKind::Vortex,
        ] {
            if preset(ui, kind, width).clicked() {
                if let Err(e) = add(app, kind, None) {
                    app.session.status = e;
                }
            }
        }
    });
    let rows = layers(&app.state.project, q)
        .map(|(l, c)| (l.layer_id, l.name.clone(), c))
        .collect::<Vec<_>>();
    if rows.is_empty() {
        ui.label("Add a field, then drag it on stage. Forces act on dynamic bodies, liquid and particles in this timeline.");
        return;
    }
    ui.separator();
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut app.session.force.filter)
                .hint_text("Search forces")
                .desired_width((ui.available_width() * 0.62).max(60.)),
        );
        ui.weak(format!("{} forces", rows.len()));
    });
    let filter = app.session.force.filter.trim().to_lowercase();
    egui::ScrollArea::vertical()
        .id_source("force_list")
        .max_height(160.)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            let mut shown = false;
            for (id, label, cfg) in rows.iter().rev() {
                if !label.to_lowercase().contains(&filter)
                    && !name(cfg.kind).to_lowercase().contains(&filter)
                {
                    continue;
                }
                shown = true;
                ui.push_id(*id, |ui| {
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(16., 16.), egui::Sense::hover());
                        glyph(ui.painter(), r, cfg.kind, ui.visuals().text_color());
                        let active = app.session.current_layer_id == *id;
                        let shown = app.state.project.layer_is_visible(q, *id);
                        let locked = app.state.project.layer_is_locked(q, *id);
                        let info = if !shown {
                            "hidden"
                        } else if locked {
                            "locked"
                        } else if cfg.impulse {
                            "pulse"
                        } else {
                            "continuous"
                        };
                        let title = format!("{label} / {info}");
                        // Allocate the actual themed button first. A guessed
                        // text width feeds any overflow back into the next frame.
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add_enabled(!locked, egui::Button::new("Remove").small())
                                .clicked()
                            {
                                app.queue(Action::DeleteLayer(q, *id));
                            }
                            let width = ui.available_width();
                            let (rect, response) =
                                ui.allocate_exact_size(vec2(width, 23.), egui::Sense::click());
                            response.widget_info(|| {
                                egui::WidgetInfo::selected(egui::WidgetType::Button, active, &title)
                            });
                            if active || response.hovered() {
                                ui.painter().rect_filled(
                                    rect,
                                    6.,
                                    COLOR.gamma_multiply(if active { 0.25 } else { 0.1 }),
                                );
                            }
                            if active {
                                ui.painter().rect_filled(
                                    Rect::from_center_size(
                                        rect.left_center() + vec2(3., 0.),
                                        vec2(3., 15.),
                                    ),
                                    1.5,
                                    COLOR,
                                );
                            }
                            crate::ui::clipped_label(
                                ui.painter(),
                                rect.shrink2(vec2(8., 0.)),
                                &title,
                                egui::FontId::proportional(12.),
                                ui.visuals().text_color(),
                            );
                            if response.on_hover_text(&title).clicked() {
                                select(app, *id);
                            }
                        });
                    })
                });
            }
            if !shown {
                ui.weak("No matching forces");
            }
        });
    let id = app.session.current_layer_id;
    let Some(&(_, _, mut cfg)) = rows.iter().find(|r| r.0 == id) else {
        ui.weak("Select a force above or on the stage.");
        return;
    };
    let project = &app.state.project;
    if project.layer_is_locked(q, id) || !project.layer_is_visible(q, id) {
        ui.label("Show and unlock this layer to edit the force.");
        return;
    }
    let layer = layers(project, q)
        .find(|(l, _)| l.layer_id == id)
        .unwrap()
        .0;
    let Some((i, field)) = Field::on_layer(layer, cfg, frame) else {
        ui.weak("No force on this frame.");
        let previous = cfg;
        if ui.button("Add force key here").clicked() {
            if let Err(e) = add(app, cfg.kind, Some(id)) {
                app.session.status = e;
            }
        }
        layer_controls(ui, &mut cfg, app.session.force.pro);
        store_options(app, id, previous, cfg);
        return;
    };
    let source = &layer.placements[i];
    let tween = source.tween;
    let source_frame = source.frame;
    let keyed = source_frame == frame;
    let in_span = tween.to_frame().is_some_and(|f| frame < f);
    let pro = app.session.force.pro;
    let mut pose = field.pose;
    let mut strength = field.strength();
    let mut radius = field.radius();
    let mut degrees = pose.rotation.to_degrees();
    let mut expand = false;
    let can_bake = !cfg.impulse
        && tween
            .to_frame()
            .is_some_and(|end| end > source_frame.saturating_add(1));
    ui.horizontal_wrapped(|ui| {
        ui.strong(format!("Frame {}", u32::from(frame) + 1));
        ui.weak(if keyed {
            "Key"
        } else if in_span {
            "Tween"
        } else {
            "Hold"
        });
        if ui.button("Key  F6").clicked() {
            app.queue(Action::InsertKeyframe);
        }
        if in_span {
            expand = ui.add_enabled(can_bake,egui::Button::new("Bake tween"))
                .on_disabled_hover_text("Needs a continuous tween with intermediate frames. Extra keys would retrigger pulses.")
                .on_hover_text("Replace this force tween with one editable key per frame").clicked();
        }
        if !keyed && !in_span && ui.button("Motion tween").clicked() {
            app.queue(Action::CreateMotionTween);
        }
    });
    if expand {
        if let Some(count) = bake_tween(app, id, i) {
            app.session.force.bake_message =
                format!("Added {count} force keys. Undo restores the tween.");
        }
        return;
    }
    ui.label(
        "Drag the centre to move, Ctrl-drag vertically for strength. Shift locks an axis or snaps direction to 15 degrees.",
    );
    if ui
        .add(
            egui::Slider::new(&mut strength, 0.0..=100000.0)
                .logarithmic(true)
                .smallest_positive(1.0)
                .text("Strength")
                .suffix(if cfg.impulse { " px/s" } else { " px/s²" }),
        )
        .changed()
    {
        pose.sy = 1.0 + strength / 1000.0;
    }
    if !cfg.global
        && ui
            .add(
                egui::Slider::new(&mut radius, 1.0..=100000.0)
                    .logarithmic(true)
                    .text("Radius")
                    .suffix(" px"),
            )
            .changed()
    {
        pose.sx = radius / 100.0;
    }
    if (directional(cfg.kind) || cfg.options.arc_degrees < 360)
        && ui
            .add(
                egui::DragValue::new(&mut degrees)
                    .speed(1.0)
                    .prefix("Direction  ")
                    .suffix(" deg"),
            )
            .changed()
    {
        pose.rotation = degrees.to_radians();
    }
    if directional(cfg.kind) || cfg.options.arc_degrees < 360 {
        ui.horizontal_wrapped(|ui| {
            for (label, angle) in [
                ("Right", 0_f32),
                ("Down", 90.),
                ("Left", 180.),
                ("Up", -90.),
            ] {
                if ui.small_button(label).clicked() {
                    pose.rotation = angle.to_radians();
                }
            }
        });
    }
    if pro {
        ui.horizontal(|ui| {
            ui.add(egui::DragValue::new(&mut pose.tx).speed(0.5).prefix("X  "));
            ui.add(egui::DragValue::new(&mut pose.ty).speed(0.5).prefix("Y  "));
        });
    }
    layer_controls(ui, &mut cfg, pro);
    let snapshot = store_options(app, id, field.settings, cfg);
    if pose != field.pose {
        if let Some(index) = key(app, id, snapshot) {
            set_pose(app, id, index, pose);
        }
        app.session.force.editing = Some((q, id, frame));
    } else if in_span {
        crate::easing::render_tween_properties(app, ui, q, id, i, tween);
    }
}

fn store_options(
    app: &mut EditorApp,
    id: u16,
    previous: ForceSettings,
    cfg: ForceSettings,
) -> bool {
    let q = app.session.current_q0rg_id;
    let frame = app.session.current_frame;
    let snapshot = app.session.force.editing != Some((q, id, frame));
    if cfg != previous {
        if snapshot {
            app.history
                .snapshot_with_session(&app.state.project, &app.session);
        }
        app.state
            .project
            .layer_metadata
            .entry(LayerKey::new(q, id))
            .or_default()
            .kind = LayerKind::Force(cfg);
        app.state.mark_dirty();
        app.session.force.editing = Some((q, id, frame));
    }
    snapshot && cfg == previous
}

fn directional(kind: ForceKind) -> bool {
    matches!(kind, ForceKind::Wind | ForceKind::Gravity)
}

struct Handles {
    centre: Pos2,
    radius: Option<Pos2>,
    aim: Option<Pos2>,
}

fn handles(view: &StageView, f: Field) -> Handles {
    let pose = f.pose;
    let centre = view.stage_to_screen(Vec2::new(pose.tx, pose.ty));
    let (sin, cos) = pose.rotation.sin_cos();
    let along = view.stage_to_screen(Vec2::new(pose.tx + cos, pose.ty + sin)) - centre;
    let aim = (directional(f.settings.kind) || f.settings.options.arc_degrees < 360)
        .then(|| centre + along.normalized() * 64.0);
    let radius = (!f.settings.global).then(|| {
        let (x, y) = if aim.is_some() {
            (sin, -cos)
        } else {
            (1.0, 0.0)
        };
        let v = view.stage_to_screen(Vec2::new(
            pose.tx + x * f.radius(),
            pose.ty + y * f.radius(),
        )) - centre;
        centre + v.normalized() * v.length().max(30.0)
    });
    Handles {
        centre,
        radius,
        aim,
    }
}

fn visible(app: &EditorApp) -> impl Iterator<Item = (u16, Field)> + '_ {
    let q = app.session.current_q0rg_id;
    let project = &app.state.project;
    layers(project, q).filter_map(move |(l, c)| {
        if !project.layer_is_visible(q, l.layer_id) {
            return None;
        }
        let (_, f) = Field::on_layer(l, c, app.session.current_frame)?;
        Some((l.layer_id, f))
    })
}

fn hit(app: &EditorApp, view: &StageView, at: Pos2) -> Option<(u16, Field, Grip)> {
    let mut best = None;
    let mut score = f32::INFINITY;
    for (id, f) in visible(app) {
        let selected = app.session.current_layer_id == id;
        let h = handles(view, f);
        for (pos, grip) in [
            (Some(h.centre), Grip::Move),
            (h.radius, Grip::Radius),
            (h.aim, Grip::Aim),
        ] {
            let Some(pos) = pos else {
                continue;
            };
            if !selected && grip != Grip::Move {
                continue;
            }
            let d = pos.distance(at);
            let rank = d + if selected { 0.0 } else { 3.0 };
            if d <= if grip == Grip::Move { 17.0 } else { 13.0 } && rank < score {
                best = Some((id, f, grip));
                score = rank;
            }
        }
    }
    best
}

pub fn paint_stage_overlay(app: &EditorApp, p: &Painter, view: &StageView) {
    if !app.settings.physics_enabled || !app.session.force.open {
        return;
    }
    let ink = Color32::from_rgb(11, 30, 38);
    let accent = Color32::from_rgb(91, 245, 216);
    let hover = p
        .ctx()
        .pointer_hover_pos()
        .and_then(|pos| hit(app, view, pos));
    for (id, f) in visible(app) {
        let selected = id == app.session.current_layer_id;
        let h = handles(view, f);
        let hot = |grip| {
            app.session
                .force
                .drag
                .is_some_and(|d| d.layer == id && d.grip == grip)
                || hover.is_some_and(|(l, _, g)| l == id && g == grip)
        };
        let stroke = |g| {
            Stroke::new(
                if hot(g) { 2.6_f32 } else { 1.7_f32 },
                if hot(g) { Color32::WHITE } else { accent },
            )
        };
        let c = h.centre;
        if selected {
            let options = f.settings.options;
            let arc = f32::from(options.arc_degrees).to_radians();
            if let Some(handle) = h.radius {
                // Sample the actual local circle, including in-place nonuniform transforms.
                let point = |i: usize, scale: f32| {
                    let angle = f.pose.rotation + (i as f32 / 96.0 - 0.5) * arc;
                    view.stage_to_screen(Vec2::new(
                        f.pose.tx + f.radius() * scale * angle.cos(),
                        f.pose.ty + f.radius() * scale * angle.sin(),
                    ))
                };
                let ring = (0..=96).map(|i| point(i, 1.0)).collect::<Vec<_>>();
                p.add(egui::Shape::line(
                    ring.clone(),
                    Stroke::new(3.5_f32, Color32::from_black_alpha(115)),
                ));
                p.add(egui::Shape::line(ring, stroke(Grip::Radius)));
                let hole = f32::from(options.inner_percent) * 0.01;
                if hole > 0.0 {
                    p.add(egui::Shape::line(
                        (0..=96).map(|i| point(i, hole)).collect(),
                        stroke(Grip::Radius),
                    ));
                }
                if options.arc_degrees < 360 {
                    for i in [0, 96] {
                        p.line_segment([point(i, hole), point(i, 1.)], stroke(Grip::Radius));
                    }
                }
                let inner = 1.0 - f32::from(f.settings.falloff) * 0.01;
                if inner > hole && inner < 1.0 {
                    for i in (0..96).step_by(3) {
                        p.line_segment(
                            [point(i, inner), point(i + 1, inner)],
                            Stroke::new(1.3_f32, accent.gamma_multiply(0.72)),
                        );
                    }
                }
                p.line_segment(
                    [c, handle],
                    Stroke::new(1.0_f32, accent.gamma_multiply(0.65)),
                );
                p.rect(
                    Rect::from_center_size(handle, vec2(12.0, 12.0)),
                    3.0,
                    ink,
                    stroke(Grip::Radius),
                );
            }
            if f.settings.global && options.arc_degrees < 360 {
                for angle in [f.pose.rotation - arc * 0.5, f.pose.rotation + arc * 0.5] {
                    let end = view.stage_to_screen(Vec2::new(
                        f.pose.tx + angle.cos(),
                        f.pose.ty + angle.sin(),
                    ));
                    p.line_segment(
                        [
                            c,
                            c + (end - c).normalized() * p.clip_rect().size().length(),
                        ],
                        Stroke::new(1.4_f32, accent),
                    );
                }
            }
            if let Some(aim) = h.aim {
                let d = (aim - c).normalized();
                let (start, delta) = if options.reverse && directional(f.settings.kind) {
                    (aim, -d * 50.)
                } else {
                    (c + d * 14., d * 50.)
                };
                p.arrow(start, delta, Stroke::new(5.0_f32, ink));
                p.arrow(start, delta, stroke(Grip::Aim));
                p.circle(aim, 5.0, ink, stroke(Grip::Aim));
            } else {
                for i in 0..8 {
                    let v = egui::Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_4);
                    let (a, b) = match f.settings.kind {
                        ForceKind::Attraction => (v * 39.0, v * (-18.0)),
                        ForceKind::Vortex => (v * 30.0, vec2(-v.y, v.x) * 16.0),
                        _ => (v * 20.0, v * 18.0),
                    };
                    let (a, b) = if options.reverse { (a + b, -b) } else { (a, b) };
                    p.arrow(c + a, b, Stroke::new(3.6_f32, ink));
                    p.arrow(c + a, b, Stroke::new(1.65_f32, accent));
                }
            }
            if let Some(d) = app.session.force.drag.filter(|d| d.layer == id) {
                let message = match d.grip {
                    Grip::Move => format!(
                        "{}   {:.0}, {:.0}",
                        name(f.settings.kind),
                        f.pose.tx,
                        f.pose.ty
                    ),
                    Grip::Strength => format!("Strength   {:.0}", f.strength()),
                    Grip::Radius => format!("Radius   {:.0} px", f.radius()),
                    Grip::Aim => format!("Direction   {:.0} deg", f.pose.rotation.to_degrees()),
                };
                let galley =
                    p.layout_no_wrap(message, egui::FontId::proportional(12.0), Color32::WHITE);
                let rect =
                    Rect::from_center_size(c + vec2(0.0, 56.0), galley.size() + vec2(18.0, 10.0));
                p.rect_filled(rect, 6.0, ink);
                p.galley(rect.min + vec2(9.0, 5.0), galley, Color32::WHITE);
            }
        }
        let r = if selected || hot(Grip::Move) {
            13.0
        } else {
            9.0
        };
        p.circle_filled(c, r + 3.0, Color32::from_black_alpha(90));
        p.circle(c, r, ink, stroke(Grip::Move));
        glyph(
            p,
            Rect::from_center_size(c, vec2(r * 1.3, r * 1.3)),
            f.settings.kind,
            accent,
        );
    }
}

pub fn retarget_drag_after_keyframe(app: &mut EditorApp) {
    if let Some(d) = &mut app.session.force.drag {
        if d.owner == app.session.current_q0rg_id && d.layer == app.session.current_layer_id {
            d.frame = app.session.current_frame;
            d.index = None;
        }
    }
}

pub fn handle_stage(
    app: &mut EditorApp,
    response: &egui::Response,
    cursor: Option<Vec2>,
    view: &StageView,
) -> bool {
    if !app.settings.physics_enabled || !app.session.force.open {
        app.session.force.drag = None;
        return false;
    }
    let primary = egui::PointerButton::Primary;
    let q = app.session.current_q0rg_id;
    let frame = app.session.current_frame;
    // Select starts a marquee before egui reports drag_started. Reserve a
    // handle press immediately, without creating an undo step for a click.
    if response.is_pointer_button_down_on()
        && !response.dragged()
        && response
            .ctx
            .input(|i| i.pointer.press_origin())
            .is_some_and(|p| hit(app, view, p).is_some())
    {
        return true;
    }
    if response.drag_started_by(primary) || response.clicked_by(primary) {
        app.session.force.drag = None;
        let Some(origin) = response
            .ctx
            .input(|i| i.pointer.press_origin())
            .or_else(|| response.interact_pointer_pos())
        else {
            return false;
        };
        let Some((id, f, grip)) = hit(app, view, origin) else {
            return false;
        };
        select(app, id);
        if app.state.project.layer_is_locked(q, id) {
            app.session.status = "unlock the force layer to edit it".into();
            return true;
        }
        if response.clicked_by(primary) {
            return true;
        }
        let grip = if grip == Grip::Move
            && response
                .ctx
                .input(|i| i.modifiers.command || i.modifiers.ctrl)
        {
            Grip::Strength
        } else {
            grip
        };
        let press = view.screen_to_stage(origin);
        app.session.force.drag = Some(Drag {
            owner: q,
            layer: id,
            frame,
            grip,
            press,
            start: f.pose,
            index: None,
        });
    }
    let Some(mut d) = app.session.force.drag.take() else {
        if let Some((_, _, grip)) = response.hover_pos().and_then(|p| hit(app, view, p)) {
            response.ctx.set_cursor_icon(match grip {
                Grip::Move => egui::CursorIcon::Move,
                Grip::Strength => egui::CursorIcon::ResizeVertical,
                Grip::Aim => egui::CursorIcon::Crosshair,
                Grip::Radius => egui::CursorIcon::Grab,
            });
        }
        return false;
    };
    if d.owner != q
        || d.frame != frame
        || d.layer != app.session.current_layer_id
        || !(response.dragged_by(primary) || response.drag_stopped_by(primary))
    {
        return true;
    }
    let snap = response.ctx.input(|i| i.modifiers.shift);
    if let Some(at) = cursor.or_else(|| {
        response
            .interact_pointer_pos()
            .map(|p| view.screen_to_stage(p))
    }) {
        let mut pose = d.start;
        let x = at.x - d.press.x;
        let y = at.y - d.press.y;
        let relative = |p: Vec2| (p.x - pose.tx, p.y - pose.ty);
        let (px, py) = relative(d.press);
        let (ax, ay) = relative(at);
        match d.grip {
            Grip::Move => {
                if !snap || x.abs() >= y.abs() {
                    pose.tx += x;
                }
                if !snap || x.abs() < y.abs() {
                    pose.ty += y;
                }
            }
            Grip::Strength => {
                let dy = view.stage_to_screen(at).y - view.stage_to_screen(d.press).y;
                let magnitude = ((pose.sy - 1.0) * 1000.0 - dy * 10.0).clamp(0.0, 100000.0);
                pose.sy = 1.0 + magnitude / 1000.0;
            }
            Grip::Radius => {
                let radius = pose.sx * 100.0 + ax.hypot(ay) - px.hypot(py);
                pose.sx = (if snap {
                    (radius / 10.0).round() * 10.0
                } else {
                    radius
                })
                .clamp(1.0, 100000.0)
                    / 100.0;
            }
            Grip::Aim => {
                let delta = ay.atan2(ax) - py.atan2(px);
                pose.rotation += delta.sin().atan2(delta.cos());
                if snap {
                    pose.rotation =
                        ((pose.rotation.to_degrees() / 15.0).round() * 15.0).to_radians();
                }
            }
        }
        if pose != d.start || d.index.is_some() {
            if d.index.is_none() {
                d.index = key(app, d.layer, true);
            }
            if let Some(index) = d.index {
                set_pose(app, d.layer, index, pose);
            }
        }
    }
    if !response.drag_stopped_by(primary) {
        app.session.force.drag = Some(d);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{pos2, Event, PointerButton, Sense};
    use q0physics::force::fields_at;

    fn editor(kind: ForceKind) -> EditorApp {
        let mut app = EditorApp::default();
        app.state.project = crate::state::default_project();
        app.state.project.meta.stage_width = 400;
        app.state.project.meta.stage_height = 300;
        app.settings.physics_enabled = true;
        app.session.force.open = true;
        app.session.current_q0rg_id = 1;
        app.session.current_frame = 0;
        add(&mut app, kind, None).unwrap();
        app
    }

    fn pointer(app: &mut EditorApp, ctx: &Context, pos: Pos2, button: Option<bool>) {
        let mut events = vec![Event::PointerMoved(pos)];
        if let Some(pressed) = button {
            events.push(Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            });
        }
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(400., 300.));
        let view = StageView {
            origin: rect.min,
            scale: 1.,
            stage_rect: rect,
            edit_transform: q0s_format::transform::Affine::IDENTITY,
        };
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(rect),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::none())
                    .show(ctx, |ui| {
                        let response = ui.allocate_rect(rect, Sense::click_and_drag());
                        crate::tools::handle(app, &response, ui.painter(), &view, ctx);
                        paint_stage_overlay(app, ui.painter(), &view);
                    });
            },
        );
    }

    fn drag(app: &mut EditorApp, ctx: &Context, from: Pos2, to: Pos2) {
        pointer(app, ctx, from, None);
        pointer(app, ctx, from, Some(true));
        pointer(app, ctx, from.lerp(to, 0.5), None);
        pointer(app, ctx, to, Some(false));
    }

    #[test]
    fn force_and_emitter_reserve_slow_drags_before_marquee() {
        for emitter in [false, true] {
            let mut app = editor(ForceKind::Wind);
            let ctx = Context::default();
            app.session.current_tool = crate::state::Tool::Select;
            if emitter {
                app.session.force.open = false;
                app.settings.particles_enabled = true;
                app.session.particles.open = true;
                app.session.particles.selected = Some(1);
                app.state.project.runtime.particles.emitters.push(
                    q0s_format::particles::ParticleEmitter::new(1, 1, [200., 150.]),
                );
            }
            for (x, b) in [
                (200., None),
                (200., Some(true)),
                (204., None),
                (210., None),
                (230., Some(false)),
            ] {
                pointer(&mut app, &ctx, pos2(x, 150.), b);
                assert!(
                    matches!(app.session.tool_state, crate::state::ToolState::Idle),
                    "emitter={emitter}, x={x}"
                );
            }
            let x = if emitter {
                app.state.project.runtime.particles.emitters[0].position[0]
            } else {
                fields_at(&app.state.project, 1, 0, true)[0].pose.tx
            };
            assert_eq!(x, 230.);
        }
    }

    #[test]
    fn force_drag_f6_tween_easing_and_save() {
        let mut app = editor(ForceKind::Wind);
        let ctx = Context::default();
        let id = app.session.current_layer_id;
        app.session.current_frame = 10;
        app.handle(&ctx, Action::InsertKeyframe);
        drag(&mut app, &ctx, pos2(200., 150.), pos2(300., 150.));
        assert_eq!(fields_at(&app.state.project, 1, 10, true)[0].pose.tx, 300.);
        drag(&mut app, &ctx, pos2(300., 45.), pos2(300., 15.));
        drag(&mut app, &ctx, pos2(364., 150.), pos2(300., 214.));
        app.session.current_frame = 5;
        app.session.timeline_selection = Some(TimelineSelection::single(id, 5));
        app.handle(&ctx, Action::CreateMotionTween);
        let mid = fields_at(&app.state.project, 1, 5, true)[0];
        assert_eq!(mid.pose.tx, 250., "{}", app.session.status);
        assert!((mid.radius() - 120.).abs() < 0.01);
        assert!((mid.pose.rotation - std::f32::consts::FRAC_PI_4).abs() < 0.001);
        let p = &mut app.state.project;
        let easing = q0s_format::v2::Easing::Preset {
            family: q0s_format::v2::EasingFamily::Sine,
            mode: q0s_format::v2::EasingMode::In,
        };
        p.q0rgs[0].layers.last_mut().unwrap().placements[0].tween = Tween::Eased {
            to_frame: 10,
            easing,
        };
        let expected = 200. + 100. * easing.sample(0.5);
        for restored in [
            q0s_format::v2::parse(&q0s_format::v2::write(p).unwrap()).unwrap(),
            q0s_format::parse_q0s_v2(&q0s_format::write_q0s_v2(p).unwrap()).unwrap(),
        ] {
            assert!((fields_at(&restored, 1, 5, true)[0].pose.tx - expected).abs() < 0.01);
            assert_eq!(restored.layer_metadata(1, id), p.layer_metadata(1, id));
        }
    }

    #[test]
    fn force_strength_and_split_easing_survive_a_drag_inside_a_tween() {
        let mut app = editor(ForceKind::Wind);
        let ctx = Context::default();
        let id = app.session.current_layer_id;
        let easing = q0s_format::v2::Easing::Preset {
            family: q0s_format::v2::EasingFamily::Sine,
            mode: q0s_format::v2::EasingMode::In,
        };
        app.session.current_frame = 10;
        app.handle(&ctx, Action::InsertKeyframe);
        let layer = app.state.project.q0rgs[0].layers.last_mut().unwrap();
        layer.placements[0].tween = Tween::Eased {
            to_frame: 10,
            easing,
        };
        layer.placements[1].transform.sy = 1.0;
        app.session.current_frame = 5;
        app.session.timeline_selection = Some(TimelineSelection::single(id, 5));
        drag(&mut app, &ctx, pos2(200., 150.), pos2(100., 150.));
        let mid = fields_at(&app.state.project, 1, 5, true)[0];
        assert!((mid.strength() - 750. * (1. - easing.sample(0.5))).abs() < 0.01);
        let layer = app.state.project.q0rgs[0].layers.last().unwrap();
        assert_eq!(
            layer.placements[0].tween,
            Tween::Eased {
                to_frame: 5,
                easing
            }
        );
        assert_eq!(
            layer
                .placements
                .iter()
                .find(|p| p.frame == 5)
                .unwrap()
                .tween,
            Tween::Eased {
                to_frame: 10,
                easing
            }
        );
    }

    #[test]
    fn force_drag_creates_one_key_undo_and_lock() {
        let mut app = editor(ForceKind::Wind);
        let ctx = Context::default();
        let id = app.session.current_layer_id;
        app.session.current_frame = 4;
        let before = app.state.project.clone();
        drag(&mut app, &ctx, pos2(200., 150.), pos2(100., 150.));
        assert_eq!(fields_at(&app.state.project, 1, 4, true)[0].pose.tx, 100.);
        assert_eq!(fields_at(&app.state.project, 1, 3, true)[0].pose.tx, 200.);
        app.handle(&ctx, Action::Undo);
        assert_eq!(app.state.project, before);
        app.state
            .project
            .layer_metadata
            .get_mut(&LayerKey::new(1, id))
            .unwrap()
            .locked = true;
        let locked = app.state.project.clone();
        drag(&mut app, &ctx, pos2(200., 150.), pos2(100., 150.));
        assert_eq!(app.state.project, locked);
    }

    #[test]
    fn force_group_picker_adds_only_requested_groups() {
        let mut groups = u32::MAX;
        for n in [1, 5, 5, 31, 0] {
            add_group(&mut groups, n);
        }
        assert_eq!(groups, 0x80000023);
    }

    #[test]
    fn force_bake_tween_samples_easing_and_undo() {
        let mut app = editor(ForceKind::Wind);
        let ctx = Context::default();
        let id = app.session.current_layer_id;
        app.session.current_frame = 8;
        app.handle(&ctx, Action::InsertKeyframe);
        let layer = app.state.project.q0rgs[0].layers.last_mut().unwrap();
        layer.placements[1].transform.tx = 330.;
        layer.placements[1].transform.sy = 2.5;
        layer.placements[0].tween = Tween::Eased {
            to_frame: 8,
            easing: q0s_format::v2::Easing::Preset {
                family: q0s_format::v2::EasingFamily::Sine,
                mode: q0s_format::v2::EasingMode::In,
            },
        };
        let before = app.state.project.clone();
        assert_eq!(bake_tween(&mut app, id, 0), Some(7));
        for frame in 0..=8 {
            assert_eq!(
                fields_at(&before, 1, frame, true)[0].pose,
                fields_at(&app.state.project, 1, frame, true)[0].pose
            );
        }
        q0s_format::v2::write(&app.state.project).unwrap();
        app.handle(&ctx, Action::Undo);
        assert_eq!(app.state.project, before);
    }

    #[test]
    fn force_bake_buttons_work_without_opening_other_windows() {
        use q0s_format::physics::{PhysicsLiquid, PhysicsScene};
        for label in ["Bake particles", "Bake physics"] {
            let mut app = editor(ForceKind::Wind);
            let mut emitter = q0s_format::particles::ParticleEmitter::new(1, 1, [200., 150.]);
            emitter.burst = 3;
            emitter.end_frame = 4;
            let runtime = &mut app.state.project.runtime;
            runtime.particles.emitters.push(emitter);
            let mut scene = PhysicsScene::new(1);
            scene.end_frame = 4;
            runtime.physics.scenes.push(scene);
            runtime
                .physics
                .liquids
                .push(PhysicsLiquid::new(1, 1, [150., 100., 60., 40.]));
            let ctx = Context::default();
            let before = app.state.project.clone();
            let mut draw = |events| {
                ctx.run(
                    egui::RawInput {
                        events,
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default()
                            .show(ctx, |ui| bake_controls(&mut app, ui, 1));
                    },
                )
            };
            let output = draw(vec![]);
            let pos = output
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == label => {
                        Some(t.pos + t.galley.size() * 0.5)
                    }
                    _ => None,
                })
                .unwrap();
            for pressed in [true, false] {
                draw(vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ]);
            }
            assert!(
                app.session.force.bake_message.starts_with("Baked"),
                "{}",
                app.session.force.bake_message
            );
            assert!(app.state.project.q0rgs[0].layers.len() > before.q0rgs[0].layers.len());
            app.handle(&ctx, Action::Undo);
            assert_eq!(app.state.project, before);
        }
    }

    #[test]
    fn force_modes_have_stable_width_with_editor_fonts() {
        let ctx = Context::default();
        let mut app = editor(ForceKind::Wind);
        crate::theme::install(&ctx);
        app.settings.theme.apply(&ctx);
        app.settings.particles_enabled = true;
        for pro in [false, true] {
            app.session.force.pro = pro;
            let mut widths = Vec::new();
            for _ in 0..8 {
                let _ = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 800.))),
                        ..Default::default()
                    },
                    |ctx| render_window(&mut app, ctx),
                );
                widths.push(
                    ctx.memory(|m| m.area_rect(egui::Id::new("Force")))
                        .unwrap()
                        .width(),
                );
            }
            assert!(
                widths[3..].windows(2).all(|w| (w[0] - w[1]).abs() < 0.5),
                "{widths:?}"
            );
        }
    }

    #[test]
    fn force_particle_filter_and_frame_transfer() {
        use q0s_format::particles::ParticleEmitter;
        let mut app = editor(ForceKind::Wind);
        let id = app.session.current_layer_id;
        let p = &mut app.state.project;
        let mut emitter = ParticleEmitter::new(1, 1, [200.0, 150.0]);
        emitter.burst = 5;
        emitter.end_frame = 2;
        p.runtime.particles.emitters.push(emitter);
        let sample = |p: &ProjectV2| {
            crate::particles::simulate(p, 1, None).unwrap().emitters[0].frames[1][0].position[0]
        };
        let wind = sample(p);
        let mut cfg = ForceSettings::new(ForceKind::Wind);
        cfg.options.groups = (1 << 3) | (1 << 31);
        p.layer_metadata
            .get_mut(&LayerKey::new(1, id))
            .unwrap()
            .kind = LayerKind::Force(cfg);
        assert!(wind > sample(p) + 0.5);
        p.runtime.particles.emitters[0].force_group = 31;
        assert_eq!(wind, sample(p));
        cfg.particles = false;
        p.layer_metadata
            .get_mut(&LayerKey::new(1, id))
            .unwrap()
            .kind = LayerKind::Force(cfg);
        assert!(wind > sample(p) + 0.5);
        let before = p.clone();
        assert!(
            crate::timeline_edit::move_frames(p, 1, TimelineSelection::single(id, 0), 1, 3)
                .is_none()
        );
        assert_eq!(*p, before);
    }

    #[test]
    fn force_advanced_options_round_trip_and_repeat() {
        let mut app = editor(ForceKind::Explosion);
        let p = &mut app.state.project;
        let key = LayerKey::new(1, app.session.current_layer_id);
        let mut cfg = ForceSettings::new(ForceKind::Explosion);
        cfg.options = q0s_format::v2::ForceOptions {
            groups: 0x80000009,
            reverse: true,
            repeat: 4,
            inner_percent: 27,
            arc_degrees: 90,
        };
        p.layer_metadata.get_mut(&key).unwrap().kind = LayerKind::Force(cfg);
        let mut e = q0s_format::particles::ParticleEmitter::new(1, 1, [200., 150.]);
        e.force_group = 31;
        p.runtime.particles.emitters.push(e);
        let bytes = q0s_format::write_q0s_v2(p).unwrap();
        let restored = q0s_format::parse_q0s_v2(&bytes).unwrap();
        assert_eq!(restored.runtime.particles.emitters[0].force_group, 31);
        assert_eq!(restored.layer_metadata[&key].kind, LayerKind::Force(cfg));
        assert!(fields_at(&restored, 1, 3, true).is_empty());
        assert_eq!(fields_at(&restored, 1, 4, true).len(), 1);
        assert!(fields_at(&restored, 1, 4, false).is_empty());
    }

    #[test]
    fn force_burst_only_on_entry_continuous_holds_and_blank_stops() {
        let mut app = editor(ForceKind::Explosion);
        let project = &mut app.state.project;
        let id = app.session.current_layer_id;
        assert_eq!(fields_at(project, 1, 0, true).len(), 1);
        assert!(fields_at(project, 1, 0, false).is_empty());
        assert!(fields_at(project, 1, 1, true).is_empty());
        let key = LayerKey::new(1, id);
        project.layer_metadata.get_mut(&key).unwrap().kind =
            LayerKind::Force(ForceSettings::new(ForceKind::Gravity));
        project.q0rgs[0]
            .layers
            .last_mut()
            .unwrap()
            .ensure_explicit_keyframe(6);
        assert_eq!(fields_at(project, 1, 5, false).len(), 1);
        assert!(fields_at(project, 1, 6, true).is_empty());
        project.layer_metadata.get_mut(&key).unwrap().hidden = true;
        assert!(fields_at(project, 1, 0, true).is_empty());
    }
}
