//! Editable Flash projects. The q1s contains editor data. Its companion
//! keeps the original stream, including ABC, unknown tags and compressed
//! media. Unchanged linked files must survive publishing byte for byte.

use q0s_format::v2;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::Path;
use zip::{write::FileOptions, CompressionMethod, ZipArchive, ZipWriter};

fn fingerprint(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn create(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut file = fs::File::create_new(path).map_err(|e| format!("{}: {e}", path.display()))?;
    file.write_all(bytes).map_err(|e| e.to_string())
}

pub fn import(input: &Path, project: &Path) -> Result<(), String> {
    if input.is_dir() {
        if project.exists() {
            return Err(format!(
                "use a new directory for import: {}",
                project.display()
            ));
        }
        let mut paths = Vec::new();
        collect(input, &mut paths).map_err(|e| e.to_string())?;
        if paths.is_empty() {
            return Err("no SWF files in input".into());
        }
        paths.sort();
        for path in paths {
            let relative = path.strip_prefix(input).map_err(|e| e.to_string())?;
            import_one(&path, &project.join(relative).with_extension("q1s"))
                .map_err(|e| format!("{}: {e}", path.display()))?;
        }
        Ok(())
    } else {
        import_one(input, project)
    }
}

fn collect(dir: &Path, paths: &mut Vec<std::path::PathBuf>) -> std::io::Result<()> {
    for child in fs::read_dir(dir)? {
        let child = child?;
        let kind = child.file_type()?;
        if kind.is_dir() {
            // Libraries of native extensions travel with the runtime.
            if !child.file_name().eq_ignore_ascii_case("META-INF") {
                collect(&child.path(), paths)?;
            }
        } else if kind.is_file()
            && child
                .path()
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("swf"))
        {
            paths.push(child.path());
        }
    }
    Ok(())
}

fn import_one(input: &Path, project: &Path) -> Result<(), String> {
    if !project
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("q1s"))
    {
        return Err("an editable scene needs a .q1s path".into());
    }
    let link = project.with_extension("qflash");
    if project.exists() || link.exists() {
        return Err(format!(
            "will not replace an existing scene or source: {}",
            project.display()
        ));
    }
    let swf = fs::read(input).map_err(|e| e.to_string())?;
    let name = input.file_stem().unwrap_or_default().to_string_lossy();
    let imported = q0fla::flash::import_linked(&swf, &name).map_err(|e| e.to_string())?;
    let bytes = v2::write_packed(&imported.project).map_err(|e| e.to_string())?;
    let reopened = v2::parse(&bytes).map_err(|e| e.to_string())?;
    if !v2::wire_equivalent(&reopened, &imported.project) {
        return Err("import changed during q1s round trip".into());
    }
    let metadata = serde_json::json!({
        "version": 1, "source_sha256": fingerprint(&swf), "project_sha256": fingerprint(&bytes),
        "name": name, "document": project.file_stem().unwrap_or_default().to_string_lossy(),
        "layers": imported.report.imported_layers,
        "keys": imported.report.imported_keyframes, "warnings": imported.report.warnings,
    });
    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in [
        ("source.swf", swf),
        ("import.json", metadata.to_string().into_bytes()),
    ] {
        let opts = FileOptions::default().compression_method(CompressionMethod::Stored);
        archive.start_file(name, opts).map_err(|e| e.to_string())?;
        archive.write_all(&data).map_err(|e| e.to_string())?;
    }
    let archive = archive.finish().map_err(|e| e.to_string())?.into_inner();
    if let Some(dir) = project.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    create(&link, &archive)?;
    create(project, &bytes)?;
    println!("{}  {}", project.display(), imported.report.summary());
    Ok(())
}

fn read_member(
    archive: &mut ZipArchive<fs::File>,
    name: &str,
    max: u64,
) -> Result<Vec<u8>, String> {
    let entry = archive.by_name(name).map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    if entry.compression() != CompressionMethod::Stored || entry.size() > max {
        return Err(format!("invalid linked scene member {name}"));
    }
    entry
        .take(max + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    Ok(bytes)
}

pub fn publish(project: &Path, destination: &Path) -> Result<String, String> {
    let bytes = fs::read(project).map_err(|e| format!("{}: {e}", project.display()))?;
    let edited = v2::parse(&bytes).map_err(|e| e.to_string())?;
    let link = project.with_extension("qflash");
    let file = fs::File::open(&link).map_err(|e| format!("{}: {e}", link.display()))?;
    let mut archive = ZipArchive::new(file).map_err(|e| e.to_string())?;
    let meta: serde_json::Value =
        serde_json::from_slice(&read_member(&mut archive, "import.json", 1024 * 1024)?)
            .map_err(|e| e.to_string())?;
    let source = read_member(&mut archive, "source.swf", 1024 * 1024 * 1024)?;
    if meta["version"] != 1 || meta["source_sha256"] != fingerprint(&source) {
        return Err("damaged or unsupported .qflash source".into());
    }
    let expected = meta.get("document").unwrap_or(&meta["name"]).as_str();
    if expected != project.file_stem().and_then(|s| s.to_str()) {
        return Err("this .qflash belongs to another project".into());
    }
    let (compiled, report) = if meta["project_sha256"] == fingerprint(&bytes) {
        (source, "unchanged, source bytes preserved".to_owned())
    } else {
        q0fla::flash::publish_swf(&source, &edited)?
    };
    fs::write(destination, &compiled).map_err(|e| e.to_string())?;
    if fs::read(destination).map_err(|e| e.to_string())? != compiled {
        return Err("published scene failed read-back".into());
    }
    Ok(report)
}
