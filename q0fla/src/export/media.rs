use super::*;
use flate2::{write::ZlibEncoder, Compression};

pub(super) fn write(
    zip: &mut Archive,
    lib: &mut Library<'_>,
    out: &mut String,
    report: &mut ExportReport,
) -> io::Result<()> {
    for asset in &lib.project.assets {
        let id = asset.id();
        match asset {
            Asset::Bitmap(b) => bitmap(
                zip,
                lib,
                out,
                id,
                b.width.into(),
                b.height.into(),
                &b.rgba,
                Affine::IDENTITY,
            )?,
            Asset::Raster(r) => {
                let Some(rect) = r.exact_bounds() else {
                    continue;
                };
                let w = rect.width() as u32;
                let h = rect.height() as u32;
                check_size(w, h)?;
                let offset = Affine {
                    tx: rect.x0 as f32,
                    ty: rect.y0 as f32,
                    ..Affine::IDENTITY
                };
                bitmap(zip, lib, out, id, w, h, &r.compose_straight(rect), offset)?;
            }
            Asset::Vector(v) => {
                let Some(a) = lib.project.asset_appearances.get(&id) else {
                    continue;
                };
                if a.material == VectorMaterial::Solid
                    && a.erase_mask.is_empty()
                    && a.clip_mask.is_empty()
                {
                    continue;
                }
                if let Some(image) = q0s_format::raster::rasterize_vector_appearance_local(v, a, 1.)
                {
                    let mut m = Affine::from_uniform_scale(1. / image.pixels_per_unit);
                    m.tx = image.local_min.x;
                    m.ty = image.local_min.y;
                    bitmap(zip, lib, out, id, image.width, image.height, &image.rgba, m)?;
                    report.warn("Soft brush and masked fills are embedded as transparent bitmaps.");
                } else {
                    report.warn(
                        "A brush material could not be rendered. Its original paths are used.",
                    );
                }
            }
            Asset::Q0v(v) => {
                let spec = q0video::q0v::probe_header(&v.bytes).map_err(invalid)?.spec;
                if spec.video {
                    report.warn("Video clips are omitted.");
                    continue;
                }
                if spec.audio {
                    sound(zip, lib, out, v)?;
                }
            }
            Asset::Model(_) => report.warn("3D models are omitted."),
            Asset::Rig(_) => {
                report.warn("Rig bindings are sampled as keys. Mesh deformation is not exported.")
            }
        }
    }
    report.bitmaps = lib.bitmaps.len();
    report.sounds = lib.sounds.len();
    Ok(())
}

fn check_size(w: u32, h: u32) -> io::Result<()> {
    if w == 0
        || h == 0
        || w > u32::from(u16::MAX) / 4
        || h > u32::from(u16::MAX)
        || u64::from(w) * u64::from(h) > 100_000_000
    {
        return Err(invalid(format!(
            "Bitmap size {w} x {h} exceeds the FLA export limit"
        )));
    }
    Ok(())
}

fn media_name(lib: &mut Library<'_>, id: u16, kind: &str, ext: &str) -> String {
    let name = lib
        .project
        .asset_names
        .get(&id)
        .filter(|s| !s.starts_with('\u{1f}'))
        .cloned()
        .unwrap_or_else(|| format!("{kind} {id}"));
    lib.name(LibraryItemReference::Asset(id), &name, ext)
}

#[allow(clippy::too_many_arguments)]
fn bitmap(
    zip: &mut Archive,
    lib: &mut Library<'_>,
    out: &mut String,
    id: u16,
    w: u32,
    h: u32,
    rgba: &[u8],
    offset: Affine,
) -> io::Result<()> {
    check_size(w, h)?;
    if rgba.len() != (w * h * 4) as usize {
        return Err(invalid("Incomplete bitmap pixels"));
    }
    let name = media_name(lib, id, "Bitmap", ".png");
    let data = format!("M {id} 0.dat");
    let mut png = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png, w, h);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|e| invalid(e.to_string()))?;
        writer
            .write_image_data(rgba)
            .map_err(|e| invalid(e.to_string()))?;
        writer.finish().map_err(|e| invalid(e.to_string()))?;
    }
    entry(zip, &format!("LIBRARY/{name}"), &png, false)?;
    entry(
        zip,
        &format!("bin/{data}"),
        &bitmap_data(w as u16, h as u16, rgba)?,
        false,
    )?;
    let label = xml(&name);
    write!(out,r#"<DOMBitmapItem name="{label}" itemID="00000002-{id:08x}" href="{label}" bitmapDataHRef="{data}" frameRight="{}" frameBottom="{}" allowSmoothing="true" useImportedJPEGData="false" compressionType="lossless" originalCompressionType="lossless"/>"#,w*20,h*20).unwrap();
    lib.bitmaps.insert(id, (name, offset));
    Ok(())
}

// Animate reads a chunked zlib stream of premultiplied ARGB from bin/.
// The original straight RGBA is also retained in the library PNG.
fn bitmap_data(w: u16, h: u16, rgba: &[u8]) -> io::Result<Vec<u8>> {
    let mut out = vec![3, 5];
    for n in [w * 4, w, h] {
        out.extend(n.to_le_bytes());
    }
    for n in [0, u32::from(w) * 20, 0, u32::from(h) * 20] {
        out.extend(n.to_le_bytes());
    }
    out.extend([1, 1]);
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
    let mut row = Vec::with_capacity(usize::from(w) * 4);
    for pixels in rgba.chunks_exact(usize::from(w) * 4) {
        row.clear();
        for p in pixels.chunks_exact(4) {
            let a = p[3];
            if a == 0 || a == 255 {
                row.extend([a, p[0], p[1], p[2]]);
            } else {
                let premul = |c: u8| ((u16::from(c) * u16::from(a) + 128) / 256) as u8;
                row.extend([a + 1, premul(p[0]), premul(p[1]), premul(p[2])]);
            }
        }
        encoder.write_all(&row)?;
    }
    for chunk in encoder.finish()?.chunks(2048) {
        out.extend((chunk.len() as u16).to_le_bytes());
        out.extend_from_slice(chunk);
    }
    out.extend([0, 0]);
    Ok(out)
}

fn sound(
    zip: &mut Archive,
    lib: &mut Library<'_>,
    out: &mut String,
    asset: &Q0vAsset,
) -> io::Result<()> {
    let audio = q0video::q0v::audio_view_shared(&asset.bytes).map_err(invalid)?;
    let id = asset.asset_id;
    let rate = audio.spec.audio_sample_rate;
    let channels = audio.spec.audio_channels;
    let layout = match channels {
        1 => "Mono",
        2 => "Stereo",
        _ => return Err(invalid("FLA export needs mono or stereo audio")),
    };
    let name = media_name(lib, id, "Sound", ".wav");
    let pcm = audio.pcm_le_bytes();
    let len = u32::try_from(pcm.len())
        .ok()
        .filter(|n| *n <= u32::MAX - 36)
        .ok_or_else(|| invalid("Audio too long for WAV"))?;
    let mut wav = b"RIFF".to_vec();
    wav.extend((len + 36).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend(1u16.to_le_bytes());
    wav.extend(channels.to_le_bytes());
    wav.extend(rate.to_le_bytes());
    wav.extend((rate * u32::from(channels) * 2).to_le_bytes());
    wav.extend((channels * 2).to_le_bytes());
    wav.extend(16u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend(len.to_le_bytes());
    wav.extend_from_slice(pcm);
    entry(zip, &format!("LIBRARY/{name}"), &wav, true)?;
    let data = format!("S {id} 0.dat");
    entry(zip, &format!("bin/{data}"), pcm, true)?;
    let label = xml(&name);
    write!(out,r#"<DOMSoundItem name="{label}" href="{label}" itemID="00000003-{id:08x}" soundDataHRef="{data}" format="{}kHz 16bit {layout}" sampleCount="{}"/>"#,rate/1000,audio.samples_per_channel).unwrap();
    lib.sounds.insert(id, name);
    Ok(())
}

pub(super) fn audio_layer(
    out: &mut String,
    lib: &Library<'_>,
    q: &Q0rg,
    clip: AudioClip,
) -> io::Result<()> {
    let Some(name) = lib.sounds.get(&clip.asset_id) else {
        return Ok(());
    };
    let start = clip.start_frame;
    let end = audio_clip_end_frame(lib.project, clip)
        .ok_or_else(|| invalid("Invalid audio clip range"))?
        .min(q.frame_count);
    if end <= start {
        return Ok(());
    }
    let duration = end - start;
    let offset = clip.source_offset_samples * 44100 / 48000;
    let length = u64::from(duration) * 44100 / u64::from(lib.project.meta.fps.max(1));
    let label = xml(name);
    write!(
        out,
        r##"<DOMLayer name="{label}" color="#AE83EB"><frames>"##
    )
    .unwrap();
    if start > 0 {
        timeline::blank(out, 0, start);
    }
    write!(out,r#"<DOMFrame index="{start}" duration="{duration}" keyMode="9728" soundName="{label}" soundSync="stream" inPoint44="{offset}" outPoint44="{}"><SoundEnvelope>"#,offset+length).unwrap();
    let points = BTreeSet::from([
        0,
        (u64::from(clip.fade_in_ms) * 44100 / 1000).min(length),
        length.saturating_sub(u64::from(clip.fade_out_ms) * 44100 / 1000),
        length,
    ]);
    for t in points {
        let level = |c| {
            (audio_clip_channel_gain(clip, t, length + 1, 44100, c).clamp(0., 1.) * 32768.).round()
                as u32
        };
        write!(
            out,
            r#"<SoundEnvelopePoint mark44="{}" level0="{}" level1="{}"/>"#,
            offset + t,
            level(0),
            level(1)
        )
        .unwrap();
    }
    out.push_str("</SoundEnvelope><elements/></DOMFrame>");
    if end < q.frame_count {
        timeline::blank(out, end, q.frame_count - end);
    }
    out.push_str("</frames></DOMLayer>");
    Ok(())
}
