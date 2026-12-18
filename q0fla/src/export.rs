//! Editable, compressed XFL (the ZIP-based FLA format).
mod media;
mod shape;
#[cfg(test)]
mod tests;
mod timeline;

use q0s_format::transform::Affine;
use q0s_format::v2::*;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;
use std::io::{self, Cursor, Write};
use zip::{write::FileOptions, CompressionMethod, ZipWriter};

const NS: &str = r#"xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns="http://ns.adobe.com/xfl/2008/""#;

#[derive(Default, Debug, Clone)]
pub struct ExportReport {
    pub scenes: usize,
    pub symbols: usize,
    pub bitmaps: usize,
    pub sounds: usize,
    pub baked_frames: usize,
    pub warnings: Vec<String>,
}

impl ExportReport {
    fn warn(&mut self, message: &str) {
        if !self.warnings.iter().any(|s| s == message) {
            self.warnings.push(message.into());
        }
    }
}

/// Returns an in-memory archive so callers can use their own atomic file writer.
pub fn export_fla(project: &ProjectV2) -> io::Result<(Vec<u8>, ExportReport)> {
    export_fla_named(project, &project.meta.name)
}

/// The marker inside the package follows the destination file's stem.
pub fn export_fla_named(project: &ProjectV2, stem: &str) -> io::Result<(Vec<u8>, ExportReport)> {
    let scenes = project.scenes();
    if scenes.is_empty() {
        return Err(invalid("Missing scene timeline"));
    }
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    entry(
        &mut zip,
        &format!("{}.xfl", component(stem, "movie")),
        b"PROXY-CS5",
        false,
    )?;
    for directory in ["LIBRARY/", "META-INF/", "publishtemplates/", "bin/"] {
        zip.add_directory(directory, FileOptions::default())?;
    }
    let mut library = Library::new(project);
    let mut report = ExportReport::default();
    let runtime = &project.runtime;
    if !runtime.frame_scripts.is_empty() || project.q0rgs.iter().any(|q| !q.script.is_empty()) {
        report.warn("q0lang scripts are not converted to ActionScript.");
    }
    if !runtime.lighting.is_empty() {
        report.warn("Stage lighting is not exported.");
    }
    if !runtime.physics.is_empty() || !runtime.particles.emitters.is_empty() {
        report.warn("Only baked keys are exported for physics and particles.");
    }
    let mut media = String::new();
    media::write(&mut zip, &mut library, &mut media, &mut report)?;
    let mut symbols = String::new();
    for a in &project.assets {
        let id = a.id();
        let Some(name) = library.wrapped.get(&id) else {
            continue;
        };
        let item = format!("00000004-{id:08x}");
        let label = xml(name);
        let mut body = format!(
            r#"<DOMSymbolItem {NS} name="{label}" itemID="{item}" symbolType="graphic"><timeline><DOMTimeline name="{label}"><layers><DOMLayer name="Artwork"><frames><DOMFrame index="0" keyMode="9728"><elements>"#
        );
        timeline::asset(
            &mut body,
            &library,
            id,
            Affine::IDENTITY,
            false,
            &mut report,
        )?;
        body.push_str("</elements></DOMFrame></frames></DOMLayer></layers></DOMTimeline></timeline></DOMSymbolItem>");
        entry(
            &mut zip,
            &format!("LIBRARY/{name}.xml"),
            body.as_bytes(),
            true,
        )?;
        write!(
            symbols,
            r#"<Include href="{label}.xml" itemIcon="1" loadImmediate="false" itemID="{item}"/>"#
        )
        .unwrap();
        report.symbols += 1;
    }
    for q in &project.q0rgs {
        let Some(name) = library.symbols.get(&q.q0rg_id) else {
            continue;
        };
        let item = format!("00000001-{:08x}", q.q0rg_id);
        let label = xml(name);
        let mut body = format!(
            r#"<DOMSymbolItem {NS} name="{label}" itemID="{item}" symbolType="graphic"><timeline>"#
        );
        timeline::write(
            &library,
            q,
            name.rsplit('/').next().unwrap(),
            &mut body,
            &mut report,
        )?;
        body.push_str("</timeline></DOMSymbolItem>");
        entry(
            &mut zip,
            &format!("LIBRARY/{name}.xml"),
            body.as_bytes(),
            true,
        )?;
        write!(
            symbols,
            r#"<Include href="{label}.xml" itemIcon="1" loadImmediate="false" itemID="{item}"/>"#
        )
        .unwrap();
        report.symbols += 1;
    }
    let meta = &project.meta;
    report.scenes = scenes.len();
    if meta.background_color.a != 255 {
        report.warn("Animate stage backgrounds are opaque.");
    }
    let mut dom = format!(
        r#"<DOMDocument {NS} width="{}" height="{}" frameRate="{}" backgroundColor="{}" currentTimeline="1" xflVersion="2.971" creatorInfo="q0editor" nextSceneIdentifier="{}">"#,
        meta.stage_width,
        meta.stage_height,
        meta.fps,
        hex(meta.background_color),
        scenes.len() + 1
    );
    if !library.folders.is_empty() {
        dom.push_str("<folders>");
        for folder in &library.folders {
            zip.add_directory(format!("LIBRARY/{folder}/"), FileOptions::default())?;
            write!(dom, r#"<DOMFolderItem name="{}"/>"#, xml(folder)).unwrap();
        }
        dom.push_str("</folders>");
    }
    write!(
        dom,
        "<media>{media}</media><symbols>{symbols}</symbols><timelines>"
    )
    .unwrap();
    for scene in scenes {
        let q = library
            .timelines
            .get(&scene.q0rg_id)
            .ok_or_else(|| invalid("Missing scene timeline"))?;
        timeline::write(&library, q, &scene.name, &mut dom, &mut report)?;
    }
    dom.push_str("</timelines></DOMDocument>");
    entry(&mut zip, "DOMDocument.xml", dom.as_bytes(), true)?;
    entry(&mut zip, "META-INF/metadata.xml", b"", false)?;
    entry(&mut zip, "MobileSettings.xml", b"", false)?;
    entry(&mut zip, "PublishSettings.xml",br#"<flash_profiles><flash_profile version="1.0" name="Default" current="true"><PublishFormatProperties enabled="true"><defaultNames>1</defaultNames><flash>1</flash></PublishFormatProperties><PublishFlashProperties enabled="true"><ActionScriptVersion>3</ActionScriptVersion></PublishFlashProperties></flash_profile></flash_profiles>"#,true)?;
    entry(&mut zip, "mimetype", b"application/vnd.adobe.xfl", false)?;
    Ok((zip.finish()?.into_inner(), report))
}

type Archive = ZipWriter<Cursor<Vec<u8>>>;

fn entry(zip: &mut Archive, path: &str, bytes: &[u8], compress: bool) -> io::Result<()> {
    let method = if compress {
        CompressionMethod::Deflated
    } else {
        CompressionMethod::Stored
    };
    zip.start_file(path, FileOptions::default().compression_method(method))?;
    zip.write_all(bytes)
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn xml(text: &str) -> String {
    let clean: String = text
        .chars()
        .filter(|c| {
            matches!(c, '\t' | '\n' | '\r') || (*c >= ' ' && !matches!(c, '\u{fffe}' | '\u{ffff}'))
        })
        .collect();
    quick_xml::escape::escape(&clean).into_owned()
}

// No file system paths from a user project are trusted as archive paths.
fn component(value: &str, fallback: &str) -> String {
    let safe: String = value
        .chars()
        .take(100)
        .map(|c| {
            if c.is_control()
                || matches!(
                    c,
                    '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\u{fffe}' | '\u{ffff}'
                )
            {
                '_'
            } else {
                c
            }
        })
        .collect();
    let name = safe.trim().trim_matches('.').trim();
    if name.is_empty() {
        return fallback.into();
    }
    let device = name.split('.').next().unwrap_or("").to_ascii_uppercase();
    if matches!(device.as_str(), "AUX" | "CON" | "PRN" | "NUL")
        || (device.len() == 4
            && (device.starts_with("COM") || device.starts_with("LPT"))
            && device.as_bytes()[3].is_ascii_digit())
    {
        return format!("_{name}");
    }
    name.into()
}

fn hex(c: Rgba) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r, c.g, c.b)
}

fn matrix(out: &mut String, m: Affine) {
    if m == Affine::IDENTITY {
        return;
    }
    write!(
        out,
        r#"<matrix><Matrix a="{}" b="{}" c="{}" d="{}" tx="{}" ty="{}"/></matrix>"#,
        m.a11, m.a21, m.a12, m.a22, m.tx, m.ty
    )
    .unwrap();
}

struct Library<'a> {
    project: &'a ProjectV2,
    assets: HashMap<u16, &'a Asset>,
    timelines: HashMap<u16, &'a Q0rg>,
    symbols: HashMap<u16, String>,
    wrapped: HashMap<u16, String>,
    drawing_objects: HashMap<u16, u16>,
    // Effects that can be moved to the sole drawing on each key without
    // changing the result of compositing the layer.
    isolated_fx: HashMap<LayerKey, PlacementFx>,
    bitmaps: HashMap<u16, (String, Affine)>,
    sounds: HashMap<u16, String>,
    folders: BTreeSet<String>,
    names: HashSet<String>,
}

impl<'a> Library<'a> {
    fn new(project: &'a ProjectV2) -> Self {
        let mut lib = Self {
            project,
            assets: project.assets.iter().map(|a| (a.id(), a)).collect(),
            timelines: project.q0rgs.iter().map(|q| (q.q0rg_id, q)).collect(),
            symbols: HashMap::new(),
            wrapped: HashMap::new(),
            drawing_objects: HashMap::new(),
            isolated_fx: HashMap::new(),
            bitmaps: HashMap::new(),
            sounds: HashMap::new(),
            folders: BTreeSet::new(),
            names: HashSet::new(),
        };
        for folder in &project.runtime.library_folders {
            lib.folder(folder);
        }
        // A classic tween or filter must target an instance. Wrap only the
        // artwork that needs a symbol, leaving ordinary paths directly editable.
        let mut wrap = HashSet::new();
        for q in &project.q0rgs {
            for layer in &q.layers {
                let isolated = lib.isolated_layer_fx(q.q0rg_id, layer);
                if let Some(fx) = isolated {
                    lib.isolated_fx
                        .insert(LayerKey::new(q.q0rg_id, layer.layer_id), fx);
                }
                for p in &layer.placements {
                    if isolated.is_some()
                        || p.tween.is_motion()
                        || !p.fx.is_identity()
                        || p.fx.three.is_some()
                        || project
                            .runtime
                            .instance_names
                            .contains_key(&InstanceKey::new(q.q0rg_id, p.instance_id))
                    {
                        wrap.insert(match p.target {
                            Target::Asset(id) => LibraryItemReference::Asset(id),
                            Target::Q0rg(id) => LibraryItemReference::Q0rg(id),
                        });
                    }
                }
            }
        }
        for a in &project.assets {
            let id = a.id();
            let item = LibraryItemReference::Asset(id);
            if matches!(a, Asset::Vector(_) | Asset::Bitmap(_) | Asset::Raster(_))
                && (wrap.contains(&item)
                    || (matches!(a, Asset::Vector(_))
                        && project.runtime.library_item_folders.contains_key(&item)))
            {
                let label = project
                    .asset_names
                    .get(&id)
                    .filter(|n| !n.starts_with('\u{1f}'))
                    .cloned()
                    .unwrap_or_else(|| format!("Artwork {id}"));
                let name = lib.name(item, &label, "");
                lib.wrapped.insert(id, name);
            }
        }
        for q in &project.q0rgs {
            if project.is_scene_root(q.q0rg_id) {
                continue;
            }
            if q.name.starts_with("\u{1f}q0group:drawing:")
                && !wrap.contains(&LibraryItemReference::Q0rg(q.q0rg_id))
                && q.frame_count == 1
                && q.layers.len() == 1
            {
                if let [p] = q.layers[0].placements.as_slice() {
                    if let Target::Asset(id) = p.target {
                        if matches!(lib.assets.get(&id), Some(Asset::Vector(_)))
                            && p.fx.is_identity()
                            && p.transform == Transform2D::IDENTITY
                        {
                            lib.drawing_objects.insert(q.q0rg_id, id);
                            continue;
                        }
                    }
                }
            }
            let label = if q.name.starts_with('\u{1f}') {
                format!("Drawing {}", q.q0rg_id)
            } else {
                q.name.clone()
            };
            let name = lib.name(LibraryItemReference::Q0rg(q.q0rg_id), &label, "");
            lib.symbols.insert(q.q0rg_id, name);
        }
        lib
    }

    fn isolated_layer_fx(&self, owner: u16, layer: &Layer) -> Option<PlacementFx> {
        let meta = self.project.layer_metadata(owner, layer.layer_id);
        let fx = meta.fx.visual();
        if meta.kind != LayerKind::Normal
            || meta.mask_layer_id.is_some()
            || fx.outline.is_some()
            || (fx.blur.is_none() && fx.glow.is_none() && fx.shadow.is_none())
            || layer.placements.is_empty()
        {
            return None;
        }
        // Filtering individual pieces of overlapping artwork gives a
        // different image. Never distribute a layer filter over siblings.
        let mut keys = HashSet::new();
        for p in &layer.placements {
            if !keys.insert(p.frame) || p.tween != Tween::None || p.fx != PlacementFx::default() {
                return None;
            }
            match p.target {
                Target::Asset(id)
                    if matches!(
                        self.assets.get(&id),
                        Some(Asset::Vector(_) | Asset::Bitmap(_) | Asset::Raster(_))
                    ) => {}
                Target::Q0rg(id) if self.timelines.get(&id)?.frame_count == 1 => {}
                _ => return None,
            }
        }
        Some(fx)
    }

    fn symbol(&self, target: Target) -> Option<&String> {
        match target {
            Target::Q0rg(id) => self.symbols.get(&id),
            Target::Asset(id) => self.wrapped.get(&id),
        }
    }

    fn folder(&mut self, raw: &str) -> String {
        let mut path = String::new();
        for part in raw.split(['/', '\\']).filter(|s| !s.is_empty()).take(48) {
            if !path.is_empty() {
                path.push('/')
            }
            path.push_str(&component(part, "folder"));
            self.folders.insert(path.clone());
            self.names.insert(path.to_lowercase());
        }
        path
    }

    fn name(&mut self, item: LibraryItemReference, label: &str, extension: &str) -> String {
        let prefix = self
            .project
            .runtime
            .library_item_folders
            .get(&item)
            .map(|folder| format!("{}/", self.folder(folder)))
            .unwrap_or_default();
        let leaf = component(label, "Untitled");
        let base = format!("{prefix}{}", leaf.strip_suffix(extension).unwrap_or(&leaf));
        let mut candidate = format!("{base}{extension}");
        let mut suffix = 2;
        while !self.names.insert(candidate.to_lowercase()) {
            candidate = format!("{base} {suffix}{extension}");
            suffix += 1;
        }
        candidate
    }
}
