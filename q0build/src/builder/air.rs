//! Windows x86 captive AIR publishing. The editor supplies each scene. The
//! local AIR template supplies the runtime, descriptor, extensions and media.

use std::collections::BTreeSet;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use super::{app_icon, size, Artifact, Level, Report};
use crate::profile::{AirOptions, Profile};

const CAPTIVE: &str = "Adobe AIR/Versions/1.0/Resources/CaptiveAppEntry.exe";
const RUNTIME: &str = "Adobe AIR/Versions/1.0/Adobe AIR.dll";
const DESCRIPTOR: &str = "META-INF/AIR/application.xml";
const STAMP: &str = ".q0build-air";

fn at(path: &Path) -> impl FnOnce(io::Error) -> String + '_ {
    |error| format!("{}: {error}", path.display())
}

// Validate these as Windows paths even when inspecting profiles on Linux.
fn relative(name: &str, extension: &str) -> Result<PathBuf, String> {
    let name = name.replace('\\', "/");
    let invalid = name.split('/').any(|part| {
        let device = part
            .split('.')
            .next()
            .unwrap_or("")
            .trim_end()
            .to_ascii_uppercase();
        part.is_empty()
            || part.ends_with(['.', ' '])
            || part
                .chars()
                .any(|c| c.is_control() || r#"<>:"|?*"#.contains(c))
            || matches!(device.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            || (device.len() == 4
                && (device.starts_with("COM") || device.starts_with("LPT"))
                && device.as_bytes()[3].is_ascii_digit())
    });
    let path = PathBuf::from(&name);
    if invalid
        || !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case(extension))
    {
        return Err(format!("invalid relative .{extension} path: {name:?}"));
    }
    Ok(path)
}

fn is_link(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // A junction can redirect an apparently ordinary directory as well.
        metadata.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    metadata.is_symlink()
}

fn files(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let here = root.join(dir);
    for entry in fs::read_dir(&here).map_err(at(&here))? {
        let entry = entry.map_err(at(&here))?;
        let path = dir.join(entry.file_name());
        let metadata = fs::symlink_metadata(entry.path()).map_err(at(&path))?;
        if is_link(&metadata) || !(metadata.is_file() || metadata.is_dir()) {
            return Err(format!(
                "unsupported link or special file: {}",
                entry.path().display()
            ));
        }
        if metadata.is_dir() {
            files(root, &path, out)?;
        } else {
            out.push(path);
        }
    }
    Ok(())
}

fn scene_list(options: &AirOptions) -> Result<Vec<PathBuf>, String> {
    let json = fs::read(&options.index).map_err(at(&options.index))?;
    let paths: Vec<String> = serde_json::from_slice(&json)
        .map_err(|error| format!("{}: {error}", options.index.display()))?;
    let mut scenes = Vec::with_capacity(paths.len());
    let mut unique = BTreeSet::new();
    for name in paths {
        let path = relative(&name, "swf")?;
        if !unique.insert(path.to_string_lossy().to_lowercase()) {
            return Err(format!("duplicate scene: {name}"));
        }
        for extension in ["q1s", "qflash"] {
            let file = options.scenes.join(&path).with_extension(extension);
            let resolved = fs::canonicalize(&file).map_err(at(&file))?;
            if !resolved.starts_with(&options.scenes) || !resolved.is_file() {
                return Err(format!(
                    "scene source outside scenes directory: {}",
                    file.display()
                ));
            }
        }
        scenes.push(path);
    }
    let descriptor = options.resources.join(DESCRIPTOR);
    let xml = fs::read_to_string(&descriptor).map_err(at(&descriptor))?;
    let entry = xml
        .split_once("<content>")
        .and_then(|(_, body)| body.split_once("</content>"))
        .map(|(entry, _)| entry.trim())
        .ok_or_else(|| format!("missing <content> in {DESCRIPTOR}"))?;
    let entry = relative(entry, "swf")?;
    if !scenes.contains(&entry) {
        return Err(format!(
            "AIR entry scene missing from index: {}",
            entry.display()
        ));
    }
    Ok(scenes)
}

// Win32 resource editing may change file offsets. Compare the executable
// section and entry RVA, leaving icons, version and section layout free.
fn pe_code(bytes: &[u8]) -> Option<(u32, String)> {
    let read32 = |data: &[u8], offset| {
        Some(u32::from_le_bytes(
            data.get(offset..offset + 4)?.try_into().ok()?,
        ))
    };
    let pe = bytes.get(read32(bytes, 0x3c)? as usize..)?;
    if !bytes.starts_with(b"MZ") || !pe.starts_with(b"PE\0\0\x4c\x01") {
        return None;
    }
    let count = u16::from_le_bytes(pe.get(6..8)?.try_into().ok()?);
    let optional = u16::from_le_bytes(pe.get(20..22)?.try_into().ok()?);
    let entry = read32(pe, 40)?;
    let sections = pe.get(24 + usize::from(optional)..)?;
    for section in sections.chunks_exact(40).take(usize::from(count)) {
        if section.starts_with(b".text\0\0\0") {
            let len = read32(section, 16)? as usize;
            let start = read32(section, 20)? as usize;
            if len == 0 || entry.checked_sub(read32(section, 12)?)? as usize >= len {
                return None;
            }
            let data = bytes.get(start..start.checked_add(len)?)?;
            return Some((entry, format!("{:x}", Sha256::digest(data))));
        }
    }
    None
}

fn launcher(
    profile: &Profile,
    options: &AirOptions,
    staging: &Path,
    report: &mut Report,
) -> Result<(), String> {
    let template = staging.join(CAPTIVE);
    let bytes = fs::read(&template).map_err(at(&template))?;
    let code = pe_code(&bytes).ok_or("invalid Windows x86 AIR captive entry template")?;
    if options
        .code_sha256
        .as_ref()
        .is_some_and(|hash| !code.1.eq_ignore_ascii_case(hash))
    {
        return Err("the AIR template code does not match the profile's .text SHA-256".into());
    }
    let path = staging.join(&options.executable);
    fs::write(&path, bytes).map_err(at(&path))?;
    if profile.windows.file_info {
        let icon = app_icon(profile)?;
        crate::winres::apply(
            &path,
            &icon,
            &crate::winres::FileInfo {
                app: &profile.manifest.app,
                file_name: &options.executable,
                comment: "Built with Q0Build (Windows x86 AIR compatibility)",
            },
        )?;
    }
    if pe_code(&fs::read(&path).map_err(at(&path))?).as_ref() != Some(&code) {
        return Err(
            "the published launcher has a different executable section or entry point".into(),
        );
    }
    report.log(
        Level::Good,
        format!(
            "{} from {CAPTIVE}, verified x86 entry and .text SHA-256 {}",
            options.executable, code.1
        ),
    );
    Ok(())
}

fn digest(path: &Path) -> Result<String, String> {
    let mut file = fs::File::open(path).map_err(at(path))?;
    let mut hash = Sha256::new();
    io::copy(&mut file, &mut hash).map_err(at(path))?;
    Ok(format!("{:x}", hash.finalize()))
}

fn archive(folder: &Path, names: &[PathBuf], path: &Path) -> io::Result<()> {
    let mut zip = zip::ZipWriter::new(fs::File::create_new(path)?);
    let options =
        zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for name in names {
        zip.start_file(name.to_string_lossy().replace('\\', "/"), options)?;
        io::copy(&mut fs::File::open(folder.join(name))?, &mut zip)?;
    }
    zip.finish()?;
    Ok(())
}

// Build away from a running or previously successful application. No user
// directory is ever removed. Only this invocation's fresh scratch tree is.
struct Staging(PathBuf);

impl Drop for Staging {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn output(profile: &Profile, options: &AirOptions) -> Result<PathBuf, String> {
    let folder = profile
        .output_folder()
        .ok_or("choose an AIR output folder")?;
    let mut ancestor = folder.as_path();
    while !ancestor.exists() {
        ancestor = ancestor.parent().ok_or("invalid AIR output path")?;
    }
    let base = fs::canonicalize(ancestor).map_err(at(ancestor))?;
    let tail = folder
        .strip_prefix(ancestor)
        .map_err(|error| error.to_string())?;
    if tail
        .components()
        .any(|c| !matches!(c, std::path::Component::Normal(_)))
    {
        return Err("unsafe AIR output path".into());
    }
    let output = if tail.as_os_str().is_empty() {
        base
    } else {
        base.join(tail)
    };
    for input in [&options.resources, &options.scenes, &options.index]
        .into_iter()
        .chain(profile.movie.iter())
        .chain(profile.icon.iter())
    {
        let input = fs::canonicalize(input).map_err(at(input))?;
        if input.starts_with(&output) || output.starts_with(&input) {
            return Err(format!(
                "AIR output must be separate from {}",
                input.display()
            ));
        }
    }
    if output.exists() {
        let mut old = Vec::new();
        files(&output, Path::new(""), &mut old)?;
        if !old.is_empty()
            && fs::read_to_string(output.join(STAMP)).ok().as_deref() != Some(&options.executable)
        {
            return Err(format!(
                "choose an empty AIR build directory, {} contains other files",
                output.display()
            ));
        }
    }
    Ok(output)
}

pub(super) fn run(
    profile: &Profile,
    options: &AirOptions,
    report: &mut Report,
) -> Result<Vec<Artifact>, String> {
    let exe = relative(&options.executable, "exe")?;
    if exe.components().count() != 1 {
        return Err("air.executable must contain a single .exe filename".into());
    }
    let mut options = options.clone();
    options.resources = fs::canonicalize(&options.resources).map_err(at(&options.resources))?;
    options.scenes = fs::canonicalize(&options.scenes).map_err(at(&options.scenes))?;
    let output = output(profile, &options)?;
    report.log(
        Level::Info,
        format!(
            "Windows x86 AIR compatibility build in {}",
            output.display()
        ),
    );
    report.log(
        Level::Info,
        "publishing editable q1s scenes with preserved ActionScript via captive AIR",
    );
    let mut names = Vec::new();
    files(&options.resources, Path::new(""), &mut names)?;
    let scenes = scene_list(&options)?;
    if !options.resources.join(RUNTIME).is_file() {
        return Err(format!("missing {RUNTIME}"));
    }
    let parent = output
        .parent()
        .ok_or("AIR output cannot be the drive root")?;
    fs::create_dir_all(parent).map_err(at(parent))?;
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let temp = parent.join(format!(".q0build-{}-{nonce}", std::process::id()));
    fs::create_dir(&temp).map_err(at(&temp))?;
    let staging = Staging(temp);
    let stage = &staging.0;
    report.progress(0.01, "copying AIR runtime and media");
    for name in &names {
        let lower = name.to_string_lossy().replace('\\', "/").to_lowercase();
        if (lower.ends_with(".swf") && !lower.starts_with("meta-inf/air/extensions/"))
            || (lower.ends_with(".exe") && lower != CAPTIVE.to_lowercase())
            || matches!(lower.as_str(), STAMP | "build-log.txt" | "sha256sums.txt")
        {
            return Err(format!(
                "unexpected file in AIR resources: {}",
                name.display()
            ));
        }
        let src = options.resources.join(name);
        let dst = stage.join(name);
        fs::create_dir_all(dst.parent().unwrap()).map_err(at(&dst))?;
        fs::copy(&src, &dst).map_err(at(&src))?;
        if profile.output.verify && digest(&src)? != digest(&dst)? {
            return Err(format!("resource changed while copying {}", name.display()));
        }
    }
    report.log(
        Level::Good,
        format!("copied {} AIR and media files", names.len()),
    );
    launcher(profile, &options, stage, report)?;
    names.push(exe.clone());
    for (i, name) in scenes.iter().enumerate() {
        let label = name.display().to_string();
        report.progress(
            0.1 + 0.8 * i as f32 / scenes.len() as f32,
            format!("publishing {label}"),
        );
        let project = options.scenes.join(name).with_extension("q1s");
        let dst = stage.join(name);
        if dst.exists() {
            return Err(format!("scene collides with an AIR resource: {label}"));
        }
        fs::create_dir_all(dst.parent().unwrap()).map_err(at(&dst))?;
        let note = crate::air_scene::publish(&project, &dst)
            .map_err(|error| format!("{label}: {error}"))?;
        let mut header = [0; 9];
        fs::File::open(&dst)
            .and_then(|mut file| file.read_exact(&mut header))
            .map_err(at(&dst))?;
        if !matches!(&header[..3], b"FWS" | b"CWS" | b"ZWS") {
            return Err(format!("invalid published SWF: {label}"));
        }
        report.log(Level::Info, format!("{label}: {note}"));
        names.push(name.clone());
    }
    names.sort();
    report.progress(0.92, "verifying AIR package");
    if profile.output.zip {
        let zip = exe.with_extension("zip");
        let path = stage.join(&zip);
        archive(stage, &names, &path).map_err(at(&path))?;
        names.push(zip);
    }
    let mut sums = String::new();
    let mut total = 0;
    for name in &names {
        let path = stage.join(name);
        total += fs::metadata(&path).map_err(at(&path))?.len();
        if profile.output.checksums {
            sums.push_str(&format!(
                "{}  {}\n",
                digest(&path)?,
                name.to_string_lossy().replace('\\', "/")
            ));
        }
    }
    if profile.output.checksums {
        fs::write(stage.join("SHA256SUMS.txt"), sums).map_err(at(stage))?;
        report.log(
            Level::Good,
            format!("SHA256SUMS.txt covers {} files", names.len()),
        );
        names.push("SHA256SUMS.txt".into());
    }
    report.log(
        Level::Good,
        format!(
            "published {} AIR scenes, package {}",
            scenes.len(),
            size(total)
        ),
    );
    if profile.output.keep_log {
        fs::write(stage.join("build-log.txt"), report.lines.join("\n") + "\n")
            .map_err(at(stage))?;
        names.push("build-log.txt".into());
    }
    fs::write(stage.join(STAMP), &options.executable).map_err(at(stage))?;
    names.push(STAMP.into());
    if !output.exists() {
        fs::rename(stage, &output).map_err(at(&output))?;
    } else {
        // Keep saves and any other local files. Replace the executable first
        // so a running copy fails before we touch its game data on Windows.
        names.sort_by_key(|name| name != &exe);
        for name in &names {
            let dst = output.join(name);
            fs::create_dir_all(dst.parent().unwrap()).map_err(at(&dst))?;
            fs::rename(stage.join(name), &dst).map_err(at(&dst))?;
        }
    }
    report.progress(1.0, "done");
    Ok(vec![Artifact {
        target_slug: "windows-x86-air",
        path: output.join(exe),
        bytes: total,
    }])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scene_paths_stay_relative_on_windows() {
        for path in [
            "../a.swf",
            r"data\..\a.swf",
            r"C:\a.swf",
            r"\\server\a.swf",
            "/a.swf",
            "a:stream.swf",
            "x//a.swf",
            "data./a.swf",
            "aux.swf",
            "lpt1.swf",
            "con /a.swf",
            "a.q1s",
            "x.swf\n",
        ] {
            assert!(relative(path, "swf").is_err(), "{path}");
        }
        assert_eq!(
            relative(r"data\01\1_01.swf", "swf").unwrap(),
            Path::new("data/01/1_01.swf")
        );
    }

    #[test]
    fn pe_check_distinguishes_x86_code_from_resources() {
        let mut image = vec![0; 512];
        image[..2].copy_from_slice(b"MZ");
        image[0x3c] = 64;
        let pe = &mut image[64..];
        pe[..8].copy_from_slice(b"PE\0\0\x4c\x01\x01\0");
        pe[20] = 96;
        pe[40..44].copy_from_slice(&0x1002_u32.to_le_bytes());
        let section = &mut pe[120..];
        section[..8].copy_from_slice(b".text\0\0\0");
        section[12..16].copy_from_slice(&0x1000_u32.to_le_bytes());
        section[16..20].copy_from_slice(&16_u32.to_le_bytes());
        section[20..24].copy_from_slice(&256_u32.to_le_bytes());
        let code = pe_code(&image).unwrap();
        assert!(pe_code(&image[..270]).is_none());
        image[400] = 1;
        assert_eq!(pe_code(&image).unwrap(), code);
        image[264] = 1;
        assert_ne!(pe_code(&image).unwrap(), code);
        image[68..70].copy_from_slice(&0x8664_u16.to_le_bytes());
        assert!(pe_code(&image).is_none());
    }

    #[test]
    fn portable_profile_requires_an_entry_scene_and_separate_build_folder() {
        let scratch = std::env::temp_dir().join(format!("q0build-air-test-{}", std::process::id()));
        fs::create_dir(&scratch).unwrap();
        let temp = Staging(scratch);
        let root = &temp.0;
        let file = root.join("entry.q0build");
        fs::write(&file, r#"{"air":{"scenes":"scenes","resources":"air","index":"list.json","executable":"entry.exe"}}"#).unwrap();
        let mut profile = Profile::load(&file).unwrap();
        profile.save(&file).unwrap();
        assert_eq!(Profile::load(&file).unwrap(), profile);
        let mut options = profile.air.clone().unwrap();
        fs::create_dir(&options.scenes).unwrap();
        fs::create_dir_all(options.resources.join("META-INF/AIR")).unwrap();
        fs::write(
            options.resources.join(DESCRIPTOR),
            "<content>entry.swf</content>",
        )
        .unwrap();
        fs::write(&options.index, "[]").unwrap();
        options.scenes = fs::canonicalize(&options.scenes).unwrap();
        assert!(scene_list(&options).is_err());
        fs::write(&options.index, r#"["entry.swf"]"#).unwrap();
        fs::write(options.scenes.join("entry.q1s"), []).unwrap();
        assert!(scene_list(&options).is_err());
        fs::write(options.scenes.join("entry.qflash"), []).unwrap();
        assert_eq!(
            scene_list(&options).unwrap(),
            vec![PathBuf::from("entry.swf")]
        );
        fs::write(&options.index, r#"["entry.swf","ENTRY.swf"]"#).unwrap();
        assert!(scene_list(&options).is_err());
        assert!(output(&profile, &options).unwrap().ends_with("build"));
        for dir in [
            root.clone(),
            options.scenes.join("build"),
            options.resources.clone(),
        ] {
            profile.output.folder = Some(dir);
            assert!(output(&profile, &options).is_err());
        }
        let other = root.join("other");
        fs::create_dir(&other).unwrap();
        fs::write(other.join("save.dat"), b"keep").unwrap();
        profile.output.folder = Some(other.clone());
        assert!(output(&profile, &options).is_err());
        fs::write(other.join(STAMP), "entry.exe").unwrap();
        assert!(output(&profile, &options).is_ok());
    }
}
