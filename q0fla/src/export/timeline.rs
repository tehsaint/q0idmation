use super::*;
use q0s_format::raster::{active_placement_states_with, ActivePlacementState, LayerTimeline};

pub(super) fn blank(out: &mut String, frame: u16, duration: u16) {
    write!(
        out,
        r#"<DOMFrame index="{frame}" duration="{duration}" keyMode="9728"><elements/></DOMFrame>"#
    )
    .unwrap();
}

pub(super) fn write(
    lib: &Library<'_>,
    q: &Q0rg,
    name: &str,
    out: &mut String,
    report: &mut ExportReport,
) -> io::Result<()> {
    let project = lib.project;
    write!(out, r#"<DOMTimeline name="{}""#, xml(name)).unwrap();
    if q.layers.iter().any(|l| {
        project
            .layer_metadata(q.q0rg_id, l.layer_id)
            .fx
            .filters
            .blend_mode
            != BlendMode::Normal
            && !lib
                .isolated_fx
                .contains_key(&LayerKey::new(q.q0rg_id, l.layer_id))
    }) {
        out.push_str(r#" layerDepthEnabled="true""#);
    }
    out.push_str("><layers>");
    // Adobe numbers layers from the top. q0s stores them in painting order.
    let layers: Vec<_> = q
        .layers
        .iter()
        .rev()
        .filter(|l| {
            if matches!(
                project.layer_metadata(q.q0rg_id, l.layer_id).kind,
                LayerKind::Force(_)
            ) {
                report.warn("Force layers are omitted. Bake the affected artwork first.");
                false
            } else {
                true
            }
        })
        .collect();
    let indices: HashMap<_, _> = layers
        .iter()
        .enumerate()
        .map(|(i, l)| (l.layer_id, i))
        .collect();
    let mut nonempty = false;
    for layer in layers {
        let meta = project.layer_metadata(q.q0rg_id, layer.layer_id);
        let mask = meta.mask_layer_id;
        let kind = match meta.kind {
            LayerKind::Mask => "mask",
            _ if mask.is_some() => "masked",
            LayerKind::Folder => "folder",
            _ => "normal",
        };
        write!(
            out,
            r##"<DOMLayer name="{}" color="#4F9BEB" layerType="{kind}""##,
            xml(&layer.name)
        )
        .unwrap();
        if let Some(idx) = mask
            .or(meta.parent_folder_id)
            .and_then(|id| indices.get(&id))
        {
            write!(out, r#" parentLayerIndex="{idx}""#).unwrap();
        }
        if meta.locked {
            out.push_str(r#" locked="true""#)
        }
        if meta.hidden {
            out.push_str(r#" visible="false""#)
        }
        if meta.collapsed {
            out.push_str(r#" open="false""#)
        }
        out.push_str("><frames>");
        if meta.kind != LayerKind::Folder {
            frames(lib, q, layer, out, report)?;
            nonempty = true;
        }
        out.push_str("</frames></DOMLayer>");
    }
    if !nonempty {
        out.push_str(r#"<DOMLayer name="Layer 1"><frames>"#);
        blank(out, 0, q.frame_count.max(1));
        out.push_str("</frames></DOMLayer>");
    }
    // Independent audio and label tracks never split a classic tween.
    for clip in project
        .audio_clips
        .iter()
        .filter(|c| c.q0rg_id == q.q0rg_id)
    {
        media::audio_layer(out, lib, q, *clip)?;
    }
    let mut labels: Vec<_> = project
        .runtime
        .frame_labels
        .iter()
        .filter(|(k, _)| k.q0rg_id == q.q0rg_id)
        .collect();
    if !labels.is_empty() {
        labels.sort_by_key(|(key, _)| key.frame);
        out.push_str(r#"<DOMLayer name="Labels"><frames>"#);
        if labels[0].0.frame > 0 {
            blank(out, 0, labels[0].0.frame);
        }
        for (i, (key, label)) in labels.iter().enumerate() {
            let end = labels.get(i + 1).map_or(q.frame_count, |(k, _)| k.frame);
            write!(out,r#"<DOMFrame index="{}" duration="{}" name="{}" labelType="name" keyMode="9728"><elements/></DOMFrame>"#,key.frame,end.saturating_sub(key.frame).max(1),xml(label)).unwrap();
        }
        out.push_str("</frames></DOMLayer>");
    }
    out.push_str("</layers></DOMTimeline>");
    Ok(())
}

fn classic(
    lib: &Library<'_>,
    layer: &Layer,
    states: &[ActivePlacementState],
    index: &LayerTimeline,
    end: u16,
) -> Option<Easing> {
    let [state] = states else { return None };
    let p = &layer.placements[state.index];
    if !p.tween.is_motion() || p.tween.to_frame() != Some(end) || p.tween.easing() == Easing::Hold {
        return None;
    }
    let destination = active_placement_states_with(layer, end, index);
    let [to] = destination.as_slice() else {
        return None;
    };
    if p.target != layer.placements[to.index].target || lib.symbol(p.target).is_none() {
        return None;
    }
    Some(p.tween.easing())
}

fn frames(
    lib: &Library<'_>,
    q: &Q0rg,
    layer: &Layer,
    out: &mut String,
    report: &mut ExportReport,
) -> io::Result<()> {
    let mut keys = layer.keyframe_frames();
    let length = layer
        .timeline_frame_count
        .unwrap_or(q.frame_count)
        .min(q.frame_count);
    keys.retain(|&k| k < length);
    if keys.first() != Some(&0) {
        keys.insert(0, 0)
    }
    keys.push(length);
    let index = LayerTimeline::new(layer);
    let project = lib.project;
    let instance_fx = lib
        .isolated_fx
        .get(&LayerKey::new(q.q0rg_id, layer.layer_id))
        .copied();
    // Animate's advanced-layer blend applies after the complete frame has
    // been composited. Applying it to each child changes overlaps and glows.
    let mut frame_fx = project
        .layer_metadata(q.q0rg_id, layer.layer_id)
        .fx
        .visual();
    let blend = frame_fx.blend_mode;
    frame_fx.blend_mode = BlendMode::Normal;
    if instance_fx.is_none() && !frame_fx.is_identity() {
        report
            .warn("Some layer effects cannot be applied to individual drawings and were omitted.");
    }
    let rig = q0s_format::rig::rig_for_q0rg(project, q.q0rg_id);
    let parent = q0s_format::parenting::parent_of(project, q.q0rg_id, layer.layer_id).is_some();
    let camera = project.camera_on(q.q0rg_id);
    for pair in keys.windows(2) {
        let (start, end) = (pair[0], pair[1]);
        if start == end {
            continue;
        }
        let states = active_placement_states_with(layer, start, &index);
        if states.is_empty() {
            blank(out, start, end - start);
            continue;
        }
        let dynamic = states
            .iter()
            .any(|s| s.fx.q0rg_playback.speed_percent != 100)
            || parent
            || camera
            || rig.is_some();
        let tween = if dynamic {
            None
        } else {
            classic(lib, layer, &states, &index, end)
        };
        let bake = tween.is_none()
            && (dynamic
                || states
                    .iter()
                    .any(|s| layer.placements[s.index].tween != Tween::None));
        let count = if bake { end - start } else { 1 };
        // Pair the source contours with their destinations once per span.
        let morph_plan = if count > 1
            && states
                .iter()
                .any(|s| layer.placements[s.index].tween.is_shape())
        {
            q0s_format::shape_tween::span_at(layer, start + 1).and_then(|span| {
                q0s_format::shape_tween::prepare_layer_morph(layer, span, |id| {
                    match lib.assets.get(&id).copied()? {
                        Asset::Vector(v) => Some(v),
                        _ => None,
                    }
                })
            })
        } else {
            None
        };
        report.baked_frames += usize::from(count - 1);
        for frame in start..start + count {
            let duration = if bake { 1 } else { end - start };
            let key_mode = if tween.is_some() { 22017 } else { 9728 };
            write!(
                out,
                r#"<DOMFrame index="{frame}" duration="{duration}" keyMode="{key_mode}""#
            )
            .unwrap();
            if instance_fx.is_none() {
                blend_mode(out, blend);
            }
            if let Some(e) = tween {
                ease(out, e)
            } else {
                out.push('>')
            }
            out.push_str("<elements>");
            let sampled;
            let active = if frame == start {
                &states
            } else {
                sampled = active_placement_states_with(layer, frame, &index);
                &sampled
            };
            let morph = morph_plan.as_ref().and_then(|plan| {
                q0s_format::shape_tween::span_at(layer, frame).map(|span| plan.sample(span.t))
            });
            let world =
                q0s_format::parenting::parent_world(project, q.q0rg_id, layer.layer_id, frame)
                    .unwrap_or(Affine::IDENTITY);
            let world = if camera {
                Affine::compose(project.camera_affine_in(q.q0rg_id, frame), world)
            } else {
                world
            };
            let pose = rig.map(|r| q0s_format::rig::evaluate_rig(r, f32::from(frame), &[]));
            // Animate has one merge-drawing surface per layer/keyframe. Loose
            // DOMShape siblings overwrite each other and sit behind instances.
            // Keep a lone path raw, but give stacked artwork independent depth
            // without adding library symbols or flattening translucent fills.
            let stacked = active.len() > 1;
            for state in active {
                let p = &layer.placements[state.index];
                let m = pose
                    .as_ref()
                    .and_then(|r| r.binding_transform(p.instance_id))
                    .unwrap_or_else(|| Affine::from_transform(state.transform));
                let m = Affine::compose(world, m);
                if let Some(shapes) = morph.as_ref().and_then(|m| m.for_placement(state.index)) {
                    for v in shapes {
                        shape::write(out, v, None, m, stacked || shapes.len() > 1);
                    }
                    continue;
                }
                if let Some(name) = lib.symbol(p.target) {
                    let instance = project
                        .runtime
                        .instance_names
                        .get(&InstanceKey::new(q.q0rg_id, p.instance_id));
                    let frames = match p.target {
                        Target::Q0rg(id) => lib.timelines[&id].frame_count,
                        _ => 1,
                    };
                    let mut placed = *state;
                    if let Some(fx) = instance_fx {
                        placed.fx = fx;
                    }
                    symbol(
                        out, name, instance, p.pivot, m, &placed, frame, frames, report,
                    );
                } else if let Target::Asset(id) = p.target {
                    asset(out, lib, id, m, stacked, report)?;
                } else if let Target::Q0rg(id) = p.target {
                    if let Some(asset_id) = lib.drawing_objects.get(&id) {
                        asset(out, lib, *asset_id, m, true, report)?;
                        continue;
                    }
                    return Err(invalid(format!("Missing nested symbol {:?}", p.target)));
                }
            }
            out.push_str("</elements></DOMFrame>");
            if out.len() > super::super::MAX_DOM_DOCUMENT_BYTES as usize {
                return Err(invalid("Timeline too large for FLA export"));
            }
        }
    }
    if length < q.frame_count {
        blank(out, length, q.frame_count - length);
    }
    Ok(())
}

fn blend_mode(out: &mut String, mode: BlendMode) {
    let name = match mode {
        BlendMode::Normal => return,
        BlendMode::Multiply => "multiply",
        BlendMode::Screen => "screen",
        BlendMode::Add => "add",
        BlendMode::Overlay => "overlay",
    };
    write!(out, r#" blendMode="{name}""#).unwrap();
}

fn ease(out: &mut String, e: Easing) {
    out.push_str(r#" tweenType="motion" motionTweenSnap="true""#);
    match e {
        Easing::Linear | Easing::Hold => out.push('>'),
        Easing::Preset { family, mode } => {
            let method = format!("{}{:?}", format!("{family:?}").to_lowercase(), mode);
            write!(out,r#" easeMethodName="{method}"><tweens><Ease target="all" method="{method}" intensity="100"/></tweens>"#).unwrap()
        }
        Easing::CubicBezier { x1, y1, x2, y2 } => {
            write!(out,r#" hasCustomEase="true"><tweens><CustomEase target="all"><Point x="0" y="0"/><Point x="{x1}" y="{y1}"/><Point x="{x2}" y="{y2}"/><Point x="1" y="1"/></CustomEase></tweens>"#).unwrap();
        }
    }
}

pub(super) fn asset(
    out: &mut String,
    lib: &Library<'_>,
    id: u16,
    m: Affine,
    object: bool,
    report: &mut ExportReport,
) -> io::Result<()> {
    let a = lib
        .assets
        .get(&id)
        .ok_or_else(|| invalid(format!("Missing asset {id}")))?;
    if let Some((name, offset)) = lib.bitmaps.get(&id) {
        write!(
            out,
            r#"<DOMBitmapInstance libraryItemName="{}">"#,
            xml(name)
        )
        .unwrap();
        matrix(out, Affine::compose(m, *offset));
        out.push_str("</DOMBitmapInstance>");
        if let Asset::Vector(v) = a {
            if v.stroke.is_some() {
                let mut outline = (*v).clone();
                outline.fill = None;
                // The outline must remain above the embedded bitmap.
                shape::write(out, &outline, None, m, true);
            }
        }
    } else if let Asset::Vector(v) = a {
        let appearance = lib.project.asset_appearances.get(&id);
        if let (Some(source), Some(fill), None, None) = (
            lib.project.asset_names.get(&id),
            v.fill,
            v.stroke,
            appearance,
        ) {
            if shape::text(out, source, fill, m) {
                return Ok(());
            }
        }
        shape::write(out, v, appearance, m, object);
    } else if !matches!(a, Asset::Raster(_)) {
        report.warn("Some media cannot be displayed on an Animate timeline and were skipped.");
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn symbol(
    out: &mut String,
    name: &str,
    instance: Option<&String>,
    pivot: Option<Vec2>,
    m: Affine,
    state: &ActivePlacementState,
    frame: u16,
    frames: u16,
    report: &mut ExportReport,
) {
    let fx = state.fx;
    let filtered = fx.blur.is_some() || fx.glow.is_some() || fx.shadow.is_some();
    write!(out, r#"<DOMSymbolInstance libraryItemName="{}""#, xml(name)).unwrap();
    // Animate ignores filters on graphic instances. A one-frame drawing can
    // use a movie clip without acquiring an independent animation clock.
    // Keep animated graphics synchronized to their parent's playhead.
    if frames == 1 && (filtered || fx.blend_mode != BlendMode::Normal) {
        out.push_str(r#" symbolType="movie clip""#);
    } else {
        let playback = fx.q0rg_playback;
        let first = playback.resolve(frame, state.playback_start_frame, frames);
        let mode = if playback.speed_percent != 100 || frames == 1 {
            "single frame"
        } else {
            match playback.mode {
                Q0rgPlaybackMode::Loop => "loop",
                Q0rgPlaybackMode::PlayOnce => "play once",
                Q0rgPlaybackMode::LoopReversed => "loop reverse",
                Q0rgPlaybackMode::PlayReversedOnce => "play once reverse",
                Q0rgPlaybackMode::SingleFrame | Q0rgPlaybackMode::Manual => "single frame",
            }
        };
        write!(
            out,
            r#" symbolType="graphic" loop="{mode}" firstFrame="{first}""#
        )
        .unwrap();
        if let Some(last) = playback.last_frame {
            write!(out, r#" lastFrame="{last}""#).unwrap();
        }
    }
    if let Some(instance) = instance {
        write!(out, r#" name="{}""#, xml(instance)).unwrap();
    }
    blend_mode(out, fx.blend_mode);
    out.push('>');
    matrix(out, m);
    if let Some(p) = pivot {
        write!(
            out,
            r#"<transformationPoint><Point x="{}" y="{}"/></transformationPoint>"#,
            p.x, p.y
        )
        .unwrap();
    }
    if fx.opacity != 1. || fx.tint.is_some() {
        write!(out, r#"<color><Color alphaMultiplier="{}""#, fx.opacity).unwrap();
        if let Some(t) = fx.tint {
            write!(
                out,
                r#" tintColor="{}" tintMultiplier="{}""#,
                hex(t.color),
                t.amount
            )
            .unwrap();
        }
        out.push_str("/></color>");
    }
    if filtered {
        out.push_str("<filters>");
        if let Some(b) = fx.blur {
            write!(
                out,
                r#"<BlurFilter blurX="{}" blurY="{}" quality="{}"/>"#,
                b.radius_x, b.radius_y, b.quality
            )
            .unwrap();
        }
        if let Some(g) = fx.glow {
            write!(out,r#"<GlowFilter color="{}" alpha="{}" blurX="{}" blurY="{}" quality="{}" strength="{}"/>"#,hex(g.color),f32::from(g.color.a)/255.,g.radius_x,g.radius_y,g.quality,g.strength).unwrap();
        }
        if let Some(s) = fx.shadow {
            write!(out,r#"<DropShadowFilter color="{}" alpha="{}" blurX="{}" blurY="{}" quality="{}" strength="{}" angle="{}" distance="{}"/>"#,hex(s.color),f32::from(s.color.a)/255.,s.blur_radius,s.blur_radius,s.quality,s.strength,s.offset_y.atan2(s.offset_x).to_degrees(),s.offset_x.hypot(s.offset_y)).unwrap();
        }
        out.push_str("</filters>");
    }
    if fx.outline.is_some() {
        report.warn("Instance outline effects are omitted.");
    }
    if fx.three.is_some() {
        report.warn("3D transforms are reduced to their 2D placement.");
    }
    out.push_str("</DOMSymbolInstance>");
}
