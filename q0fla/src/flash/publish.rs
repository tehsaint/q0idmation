//! Round trip an edited timeline through its source SWF. Re-import on a
//! changed project to bind q0rg/layer IDs to Flash sprite IDs and depths.
//! Names are display metadata, not a reliable identity for script targets.

use super::*;

#[derive(Default)]
pub(super) struct Bindings {
    pub depths: HashMap<LayerKey, u16>,
    pub bitmaps: HashMap<u16, CharacterId>,
    pub sprites: HashMap<u16, CharacterId>,
}

fn linked(
    bytes: &[u8],
    name: &str,
    bindings: Option<&mut Bindings>,
) -> Result<ImportedProject, ImportError> {
    crate::xfl_content::forget_drawings();
    let mut imported = convert_swf(bytes, name, bindings)?;
    crate::masks::normalize(&mut imported)?;
    q0s_format::v2::assign_missing_instance_ids(&mut imported.project)
        .map_err(|e| ImportError::Invalid(e.to_string()))?;
    Ok(imported)
}

/// A linked project gets persistent identities up front, before the editor
/// can assign them to previously anonymous shapes.
pub fn import_linked(bytes: &[u8], name: &str) -> Result<ImportedProject, ImportError> {
    linked(bytes, name, None)
}

pub fn publish_swf(bytes: &[u8], project: &ProjectV2) -> Result<(Vec<u8>, String), String> {
    q0s_format::v2::validate(project).map_err(|e| e.to_string())?;
    let mut bindings = Bindings::default();
    let base = linked(bytes, &project.meta.name, Some(&mut bindings)).map_err(|e| e.to_string())?;
    if q0s_format::v2::wire_equivalent(&base.project, project) {
        return Ok((bytes.to_vec(), "unchanged after saving".into()));
    }
    let mut source = swf::decompress_swf(bytes).map_err(|e| e.to_string())?;
    let mut header = source.header.swf_header().clone();
    let mut edits = changes(base.project, project, &bindings, &mut header)?;
    let report = format!(
        "{} bitmap(s), {} placement key(s), {} background change(s)",
        edits.images.len(),
        edits.timelines.values().map(Vec::len).sum::<usize>(),
        usize::from(edits.background.is_some())
    );
    if edits.images.is_empty()
        && edits.timelines.is_empty()
        && edits.background.is_none()
        && header == *source.header.swf_header()
    {
        return Ok((bytes.to_vec(), "editor metadata only".into()));
    }
    source.data = rewrite(&source.data, header.version, 0, &mut edits)?;
    if !edits.images.is_empty() || !edits.timelines.is_empty() || edits.background.is_some() {
        return Err("not all edited Flash elements were found in the original stream".into());
    }
    let mut result = Vec::new();
    // Edited movies use zlib. Preserve untouched tags, in particular all ABC
    // and compressed image data, without a lossy SWF parse/write cycle.
    if header.version >= 6 {
        header.compression = swf::Compression::Zlib;
    }
    swf::write::write_swf_raw_tags(&header, &source.data, &mut result)
        .map_err(|e| e.to_string())?;
    let check = swf::decompress_swf(result.as_slice()).map_err(|e| e.to_string())?;
    if check.data != source.data || check.header.swf_header() != &header {
        return Err("published SWF did not survive decompression".into());
    }
    swf::parse_swf(&check).map_err(|e| e.to_string())?;
    Ok((result, report))
}

#[derive(Default)]
struct Edits {
    images: HashMap<CharacterId, BitmapAsset>,
    timelines: HashMap<CharacterId, Vec<Cue>>,
    background: Option<Rgba>,
}

#[derive(Clone, Copy)]
struct Cue {
    frame: u16,
    end: u16,
    depth: u16,
    matrix: Option<Matrix>,
    alpha: Option<swf::Fixed8>,
}

fn matrix(t: Transform2D) -> Result<Matrix, String> {
    let a = Affine::from_transform(t);
    if [a.a11, a.a12, a.a21, a.a22]
        .iter()
        .any(|n| !n.is_finite() || n.abs() >= 16384.0)
        || a.tx.abs() >= 53_687_088.0
        || a.ty.abs() >= 53_687_088.0
    {
        return Err("transform exceeds the SWF matrix range".into());
    }
    let fixed = |v: f32| swf::Fixed16::from_bits((v * 65536.0).round() as i32);
    let twips = |v: f32| swf::Twips::new((v * 20.0).round() as i32);
    Ok(Matrix {
        a: fixed(a.a11),
        b: fixed(a.a21),
        c: fixed(a.a12),
        d: fixed(a.a22),
        tx: twips(a.tx),
        ty: twips(a.ty),
    })
}

// Account for every meaningful difference before touching the stream.
// Reject unsupported edits rather than quietly shipping a stale scene.
fn changes(
    mut base: ProjectV2,
    edited: &ProjectV2,
    bindings: &Bindings,
    header: &mut swf::Header,
) -> Result<Edits, String> {
    let mut edits = Edits::default();
    if base.meta.fps != edited.meta.fps {
        if edited.meta.fps > 127 {
            return Err("linked scene frame rate exceeds the signed SWF rate range".into());
        }
        header.frame_rate = swf::Fixed8::from_f32(f32::from(edited.meta.fps));
        base.meta.fps = edited.meta.fps;
    }
    if base.meta.stage_width != edited.meta.stage_width
        || base.meta.stage_height != edited.meta.stage_height
    {
        base.meta.stage_width = edited.meta.stage_width;
        base.meta.stage_height = edited.meta.stage_height;
        let rect = &mut header.stage_size;
        rect.x_max = rect.x_min + swf::Twips::new(i32::from(base.meta.stage_width) * 20);
        rect.y_max = rect.y_min + swf::Twips::new(i32::from(base.meta.stage_height) * 20);
    }
    if base.meta.background_color != edited.meta.background_color {
        if edited.meta.background_color.a != 255 {
            return Err("Flash stage background must be opaque".into());
        }
        base.meta.background_color = edited.meta.background_color;
        edits.background = Some(base.meta.background_color);
    }
    let assets: HashMap<_, _> = edited.assets.iter().map(|a| (a.id(), a)).collect();
    for asset in &mut base.assets {
        let Some(&new) = assets.get(&asset.id()) else {
            return Err(format!(
                "asset {} was removed from a linked scene",
                asset.id()
            ));
        };
        if asset != new {
            let (Asset::Bitmap(_), Asset::Bitmap(image), Some(&id)) =
                (&*asset, new, bindings.bitmaps.get(&asset.id()))
            else {
                return Err(format!("asset {} is not a linked Flash bitmap. Only bitmap replacement is supported for library art", asset.id()));
            };
            edits.images.insert(id, image.clone());
            *asset = new.clone();
        }
    }

    let symbols: HashMap<_, _> = edited.q0rgs.iter().map(|q| (q.q0rg_id, q)).collect();
    for q in &mut base.q0rgs {
        let id = q.q0rg_id;
        let new = symbols
            .get(&id)
            .ok_or_else(|| format!("removed symbol {id}"))?;
        q.name.clone_from(&new.name);
        for (layer, after) in q.layers.iter_mut().zip(&new.layers) {
            let key = LayerKey::new(id, layer.layer_id);
            layer.name.clone_from(&after.name);
            let mut meta = base.layer_metadata.get(&key).copied().unwrap_or_default();
            let next_meta = edited.layer_metadata(id, layer.layer_id);
            meta.locked = next_meta.locked;
            meta.collapsed = next_meta.collapsed;
            meta.mask_preview = next_meta.mask_preview;
            meta.parent_folder_id = next_meta.parent_folder_id;
            let hide = !meta.hidden && next_meta.hidden;
            if hide && meta.kind == LayerKind::Mask {
                return Err(format!(
                    "{}: Flash masks clip by shape even when transparent",
                    layer.name
                ));
            }
            meta.hidden = next_meta.hidden;
            if meta != next_meta {
                return Err(format!(
                    "unsupported layer effect or mask edit in {} / {}",
                    q.name, layer.name
                ));
            }
            let keys = layer.keyframe_frames();
            for (old, new) in layer.placements.iter_mut().zip(&after.placements) {
                old.pivot = new.pivot;
                if old == new && !hide {
                    continue;
                }
                let transform = old.transform != new.transform;
                let opacity = hide || old.fx.opacity != new.fx.opacity;
                if opacity && meta.kind == LayerKind::Mask {
                    return Err(format!(
                        "{}: Flash mask opacity cannot change its clipping",
                        layer.name
                    ));
                }
                old.transform = new.transform;
                old.fx.opacity = new.fx.opacity;
                let context = || {
                    format!(
                        "{} / {}, frame {}",
                        q.name,
                        layer.name,
                        u32::from(old.frame) + 1
                    )
                };
                if old != new {
                    return Err(format!(
                        "{}: only placement transforms and opacity are editable in a linked SWF",
                        context()
                    ));
                }
                let Some((&sprite, &depth)) =
                    bindings.sprites.get(&id).zip(bindings.depths.get(&key))
                else {
                    return Err(format!("{}: edit a placed instance on the parent timeline, this layer is generated",context()));
                };
                let end = keys
                    .get(keys.partition_point(|&k| k <= old.frame))
                    .copied()
                    .unwrap_or(q.frame_count);
                edits.timelines.entry(sprite).or_default().push(Cue {
                    frame: old.frame,
                    end,
                    depth,
                    matrix: transform.then(|| matrix(new.transform)).transpose()?,
                    alpha: opacity.then(|| {
                        swf::Fixed8::from_bits(if hide {
                            0
                        } else {
                            (new.fx.opacity * 256.0).round() as i16
                        })
                    }),
                });
            }
        }
    }
    base.layer_metadata.clone_from(&edited.layer_metadata);
    base.asset_names.clone_from(&edited.asset_names);
    base.runtime
        .library_folders
        .clone_from(&edited.runtime.library_folders);
    base.runtime
        .library_item_folders
        .clone_from(&edited.runtime.library_item_folders);
    if !q0s_format::v2::wire_equivalent(&base, edited) {
        return Err("unsupported changes to linked timeline structure, code, instance names or media. Keep the original symbols, keys and script bindings".into());
    }
    Ok(edits)
}

fn write_tag(out: &mut Vec<u8>, version: u8, tag: Tag<'_>) -> Result<(), String> {
    swf::write::write_tag(&tag, version, out).map_err(|e| e.to_string())
}

fn bitmap(out: &mut Vec<u8>, version: u8, id: u16, image: BitmapAsset) -> Result<(), String> {
    use std::io::Write;
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    let mut row = vec![0; usize::from(image.width) * 4];
    for pixels in image.rgba.chunks_exact(row.len()) {
        for (src, dest) in pixels.chunks_exact(4).zip(row.chunks_exact_mut(4)) {
            let a = u16::from(src[3]);
            let premul = |c| ((u16::from(c) * a + 127) / 255) as u8;
            dest.copy_from_slice(&[src[3], premul(src[0]), premul(src[1]), premul(src[2])]);
        }
        encoder.write_all(&row).map_err(|e| e.to_string())?;
    }
    let data = encoder.finish().map_err(|e| e.to_string())?;
    write_tag(
        out,
        version,
        Tag::DefineBitsLossless(swf::DefineBitsLossless {
            version: 2,
            id,
            format: swf::BitmapFormat::Rgb32,
            width: image.width,
            height: image.height,
            data: data.into(),
        }),
    )
}

#[derive(Default)]
struct Display {
    matrix: Matrix,
    color: ColorTransform,
    matrix_dirty: bool,
    color_dirty: bool,
    current: Option<Cue>,
}

impl Display {
    // Keep the original state separate from the published override. SWF
    // modifies only the fields it specifies. An alpha-only key following
    // a translated key must recover the original matrix, and vice versa.
    fn apply(&mut self, place: &PlaceObject<'_>) {
        if let Some(m) = place.matrix {
            self.matrix = m;
            self.matrix_dirty = true;
        }
        if let Some(c) = place.color_transform {
            self.color = c;
            self.color_dirty = true;
        }
    }

    fn emit(
        &mut self,
        depth: u16,
        frame: u16,
        next: Option<Cue>,
        version: u8,
        out: &mut Vec<u8>,
    ) -> Result<(), String> {
        let old = self.current;
        self.current = next.or(old.filter(|c| frame < c.end));
        let active = self.current;
        let matrix = match active.and_then(|c| c.matrix) {
            Some(m) if next.is_some() || self.matrix_dirty => Some(m),
            None if old.and_then(|c| c.matrix).is_some() => Some(self.matrix),
            _ => None,
        };
        let color_transform = match active.and_then(|c| c.alpha) {
            Some(alpha) if next.is_some() || self.color_dirty => Some(ColorTransform {
                a_multiply: alpha,
                a_add: 0,
                ..self.color
            }),
            None if old.and_then(|c| c.alpha).is_some() => Some(self.color),
            _ => None,
        };
        self.matrix_dirty = false;
        self.color_dirty = false;
        if matrix.is_none() && color_transform.is_none() {
            return Ok(());
        }
        // A Modify tag keeps the original display object, its instance name,
        // mask, filters, event handlers and independent playback clock.
        write_tag(
            out,
            version,
            Tag::PlaceObject(Box::new(PlaceObject {
                version: 2,
                action: PlaceObjectAction::Modify,
                depth,
                matrix,
                color_transform,
                ratio: None,
                name: None,
                clip_depth: None,
                class_name: None,
                filters: None,
                background_color: None,
                blend_mode: None,
                clip_actions: None,
                has_image: false,
                is_bitmap_cached: None,
                is_visible: None,
                amf_data: None,
            })),
        )
    }
}

fn rewrite(
    mut input: &[u8],
    version: u8,
    sprite: u16,
    edits: &mut Edits,
) -> Result<Vec<u8>, String> {
    let cues = edits.timelines.remove(&sprite).unwrap_or_default();
    let depths: HashSet<_> = cues.iter().map(|c| c.depth).collect();
    let mut starts: HashMap<_, _> = cues.iter().map(|&c| ((c.frame, c.depth), c)).collect();
    if starts.len() != cues.len() {
        return Err(format!(
            "overlapping edits at the same Flash depth in sprite {sprite}"
        ));
    }
    let mut live: BTreeMap<u16, Display> = BTreeMap::new();
    let mut frame = 0u16;
    let mut out = Vec::with_capacity(input.len());
    while !input.is_empty() {
        let mut reader = swf::read::Reader::new(input, version);
        let (code, len) = reader
            .read_tag_code_and_length()
            .map_err(|e| e.to_string())?;
        let (body, rest) = reader
            .get_ref()
            .split_at_checked(len)
            .ok_or("truncated SWF tag")?;
        let raw = &input[..input.len() - rest.len()];
        input = rest;
        let character = || -> Result<u16, String> {
            Ok(u16::from_le_bytes(
                body.first_chunk::<2>()
                    .copied()
                    .ok_or("missing SWF character id")?,
            ))
        };
        match code {
            6 | 20 | 21 | 35 | 36 | 90 if sprite == 0 => {
                let id = character()?;
                if let Some(image) = edits.images.remove(&id) {
                    bitmap(&mut out, version, id, image)?;
                    continue;
                }
            }
            9 if sprite == 0 => {
                if let Some(c) = edits.background.take() {
                    write_tag(
                        &mut out,
                        version,
                        Tag::SetBackgroundColor(swf::Color {
                            r: c.r,
                            g: c.g,
                            b: c.b,
                            a: 255,
                        }),
                    )?;
                    continue;
                }
            }
            39 if sprite == 0 => {
                let id = character()?;
                if edits.timelines.contains_key(&id) {
                    let (prefix, tags) = body.split_at_checked(4).ok_or("invalid sprite")?;
                    let inner = rewrite(tags, version, id, edits)?;
                    let size = u32::try_from(inner.len() + 4).map_err(|_| "oversized sprite")?;
                    out.extend_from_slice(&((39_u16 << 6) | 63).to_le_bytes());
                    out.extend_from_slice(&size.to_le_bytes());
                    out.extend_from_slice(prefix);
                    out.extend_from_slice(&inner);
                    continue;
                }
            }
            4 | 5 | 26 | 28 | 70 | 94 if !depths.is_empty() => {
                match swf::read::Reader::new(raw, version)
                    .read_tag()
                    .map_err(|e| e.to_string())?
                {
                    Tag::PlaceObject(p) if depths.contains(&p.depth) => {
                        if matches!(p.action, PlaceObjectAction::Place(_)) {
                            live.insert(p.depth, Display::default());
                        }
                        live.entry(p.depth).or_default().apply(&p);
                    }
                    Tag::RemoveObject(r) => {
                        live.remove(&r.depth);
                    }
                    _ => {}
                }
            }
            1 => {
                for (&depth, item) in &mut live {
                    item.emit(
                        depth,
                        frame,
                        starts.remove(&(frame, depth)),
                        version,
                        &mut out,
                    )?;
                }
                frame = frame.saturating_add(1);
            }
            0 => {
                out.extend_from_slice(raw);
                out.extend_from_slice(input);
                break;
            }
            _ => {}
        }
        out.extend_from_slice(raw);
    }
    if !starts.is_empty() {
        return Err(format!(
            "one or more edited objects are absent from Flash sprite {sprite}"
        ));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use swf::{Fixed8, FrameLabel, Header, Sprite, Twips};

    fn place(action: PlaceObjectAction) -> Tag<'static> {
        let first = matches!(action, PlaceObjectAction::Place(_));
        Tag::PlaceObject(Box::new(PlaceObject {
            version: 2,
            action,
            depth: 7,
            matrix: first.then_some(Matrix {
                tx: Twips::new(60),
                ..Matrix::IDENTITY
            }),
            color_transform: (!first).then_some(ColorTransform {
                a_multiply: Fixed8::from_f32(0.75),
                ..ColorTransform::IDENTITY
            }),
            ratio: None,
            name: first.then_some(SwfStr::from_utf8_str("seed")),
            clip_depth: None,
            class_name: None,
            filters: None,
            background_color: None,
            blend_mode: None,
            clip_actions: None,
            has_image: false,
            is_bitmap_cached: None,
            is_visible: None,
            amf_data: None,
        }))
    }

    fn fixture() -> Vec<u8> {
        let mut header = Header::default_with_swf_version(9);
        header.num_frames = 1;
        header.frame_rate = Fixed8::from_f32(24.0);
        header.stage_size.x_max = Twips::new(9600);
        header.stage_size.y_max = Twips::new(6000);
        let tags = [
            Tag::SetBackgroundColor(swf::Color {
                r: 6,
                g: 8,
                b: 9,
                a: 255,
            }),
            Tag::DoAbc(b"preserved ABC bytes"),
            Tag::DefineSprite(Sprite {
                id: 33,
                num_frames: 1,
                tags: vec![Tag::ShowFrame],
            }),
            Tag::DefineSprite(Sprite {
                id: 42,
                num_frames: 3,
                tags: vec![
                    place(PlaceObjectAction::Place(33)),
                    Tag::ShowFrame,
                    Tag::ShowFrame,
                    place(PlaceObjectAction::Modify),
                    Tag::ShowFrame,
                ],
            }),
            Tag::FrameLabel(FrameLabel {
                label: SwfStr::from_utf8_str("  label \n"),
                is_anchor: false,
            }),
            place(PlaceObjectAction::Place(42)),
            Tag::ShowFrame,
        ];
        let mut source = Vec::new();
        swf::write_swf(&header, &tags, &mut source).unwrap();
        source
    }

    #[test]
    fn nested_pose_holds_until_the_next_key_then_recovers_inherited_matrix() {
        let source = fixture();
        let mut p = import_linked(&source, "room").unwrap().project;
        let packed = q0s_format::v2::write_packed(&p).unwrap();
        p = q0s_format::v2::parse(&packed).unwrap();
        assert_eq!(p.runtime.frame_label(1, 0), Some("label"));
        assert_eq!(publish_swf(&source, &p).unwrap().0, source);
        p.meta.background_color.b = 128;
        let symbol = p.q0rgs.iter_mut().find(|q| q.frame_count == 3).unwrap();
        let first = &mut symbol.layers[0].placements[0];
        first.transform.tx = 10.25;
        first.fx.opacity = 0.25;
        let bytes = publish_swf(&source, &p).unwrap().0;
        let tags = swf::decompress_swf(bytes.as_slice()).unwrap();
        assert!(swf::parse_swf(&tags)
            .unwrap()
            .tags
            .contains(&Tag::DoAbc(b"preserved ABC bytes")));
        let result = import_linked(&bytes, "room").unwrap().project;
        let symbol = result.q0rgs.iter().find(|q| q.frame_count == 3).unwrap();
        let keys = &symbol.layers[0].placements;
        assert_eq!(keys.len(), 2);
        assert_eq!(keys[0].transform.tx, 10.25);
        assert_eq!(keys[0].fx.opacity, 0.25);
        assert_eq!(keys[1].frame, 2);
        assert_eq!(keys[1].transform.tx, 3.0);
        assert_eq!(keys[1].fx.opacity, 0.75);
        assert_eq!(keys[0].instance_id, keys[1].instance_id);
        assert_eq!(result.meta.background_color.b, 128);
        assert_eq!(result.runtime.instance_names, p.runtime.instance_names);
        p.q0rgs[0].script.push_str("stop!");
        assert!(publish_swf(&source, &p).is_err());
    }

    #[test]
    fn bitmap_replacement_encodes_the_edited_pixels_as_lossless_argb() {
        let source = fixture();
        let buf = swf::decompress_swf(source.as_slice()).unwrap();
        let mut tags = Vec::new();
        bitmap(
            &mut tags,
            9,
            20,
            BitmapAsset {
                width: 2,
                height: 1,
                asset_id: 1,
                rgba: Arc::new(vec![255; 8]),
            },
        )
        .unwrap();
        tags.extend_from_slice(&buf.data);
        let mut source = Vec::new();
        swf::write::write_swf_raw_tags(buf.header.swf_header(), &tags, &mut source).unwrap();
        let mut p = import_linked(&source, "bitmap").unwrap().project;
        let Asset::Bitmap(img) = &mut p.assets[0] else {
            panic!()
        };
        img.rgba = Arc::new(vec![255, 0, 0, 128, 22, 44, 66, 255]);
        let published = publish_swf(&source, &p).unwrap().0;
        let reread = import_linked(&published, "bitmap").unwrap();
        assert_eq!(p.assets, reread.project.assets);
    }
}
