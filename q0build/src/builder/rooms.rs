//! A native QIR game may open a different project on demand. Keep the
//! editable q1s files separate and only hold one extra room in memory.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::{size, Artifact, Level, Report};
use crate::profile::{OutputOptions, Profile};
use q0s_format::v2::ProjectDependencySource;

fn at(path: &Path) -> impl FnOnce(io::Error) -> String + '_ {
    |error| format!("{}: {error}", path.display())
}

fn sources(paths: &[PathBuf]) -> Result<Vec<(&str, &Path)>, String> {
    let mut seen = BTreeSet::new();
    let mut rooms = Vec::with_capacity(paths.len());
    for path in paths {
        let alias = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        if !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("q1s"))
            || !q0qir::is_room_alias(alias)
        {
            return Err(format!(
                "invalid room {}. Use a q1s filename with letters a-z, digits, _ or -",
                path.display()
            ));
        }
        if !seen.insert(alias.to_ascii_lowercase()) {
            return Err(format!("duplicate room name {alias:?}"));
        }
        if !path.is_file() {
            return Err(format!("room project missing: {}", path.display()));
        }
        rooms.push((alias, path.as_path()));
    }
    Ok(rooms)
}

/// Refuse a redirected rooms folder. A file rename replaces a leaf, but
/// walking through a junction could put the whole game in another project.
fn room_folder(output: &Path) -> Result<PathBuf, String> {
    if output.join(".q0build-air").exists() {
        return Err("choose a separate output folder for the native game".into());
    }
    let folder = output.join("rooms");
    match fs::symlink_metadata(&folder) {
        Ok(meta) => {
            #[cfg(windows)]
            let linked = {
                use std::os::windows::fs::MetadataExt;
                meta.file_attributes() & 0x400 != 0
            };
            #[cfg(not(windows))]
            let linked = meta.is_symlink();
            if linked || !meta.is_dir() {
                return Err(format!(
                    "expected an ordinary directory at {}",
                    folder.display()
                ));
            }
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(at(&folder)(error)),
    }
    Ok(folder)
}

pub(super) struct Package {
    pub root: PathBuf,
    pub files: Vec<PathBuf>,
}

impl Drop for Package {
    fn drop(&mut self) {
        // This path is created privately by prepare(), never supplied by a profile.
        let _ = fs::remove_dir_all(&self.root);
    }
}

impl Package {
    pub fn prepare(
        profile: &Profile,
        output: &Path,
        entry: &[u8],
        manifest: &mut q0qir::Manifest,
        report: &mut Report,
    ) -> Result<Self, String> {
        let projects = sources(&profile.rooms)?;
        room_folder(output)?;
        let movie = profile.movie.as_ref().ok_or("choose the entry movie")?;
        let entry_path = fs::canonicalize(movie).map_err(at(movie))?;
        if !q0s_format::is_q0s_v2(entry) {
            return Err("a room package needs a vector q1s or q0s entry project".into());
        }
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let root = output.join(format!(".q0build-rooms-{}-{stamp}", std::process::id()));
        fs::create_dir(&root).map_err(at(&root))?;
        let mut package = Self {
            root,
            files: Vec::new(),
        };
        fs::create_dir(package.root.join("rooms")).map_err(at(&package.root))?;
        let mut total = 0u64;
        for (index, (alias, path)) in projects.into_iter().enumerate() {
            report.progress(
                0.06 + 0.66 * index as f32 / profile.rooms.len() as f32,
                format!("packing room {alias}"),
            );
            let file = PathBuf::from("rooms").join(format!("{alias}.q0s"));
            let destination = package.root.join(&file);
            let same = fs::canonicalize(path).map_err(at(path))? == entry_path;
            let (bytes, sum) = pack(
                path,
                same.then_some(entry),
                &destination,
                profile.output.verify,
            )
            .map_err(|error| format!("room {alias}: {error}"))?;
            total += bytes;
            manifest.rooms.insert(alias.into(), sum);
            report.log(
                Level::Info,
                format!("{} → {} ({})", path.display(), file.display(), size(bytes)),
            );
            package.files.push(file);
        }
        report.log(
            Level::Good,
            format!(
                "{} native rooms ({}) indexed in the QIR manifest",
                package.files.len(),
                size(total)
            ),
        );
        Ok(package)
    }

    /// An invalid or unreadable room fails before any previous build is touched.
    pub fn publish(
        &self,
        output: &Path,
        artifacts: &mut [Artifact],
        settings: &OutputOptions,
    ) -> Result<(), String> {
        let folder = room_folder(output)?;
        fs::create_dir_all(&folder).map_err(at(&folder))?;
        let mut names = Vec::new();
        for artifact in artifacts {
            let name = PathBuf::from(artifact.path.file_name().ok_or("missing app filename")?);
            artifact.path = output.join(&name);
            names.push(name.clone());
            if settings.zip {
                names.push(name.with_extension("exe.zip"));
            }
        }
        names.extend(self.files.iter().cloned());
        if settings.checksums {
            names.push("SHA256SUMS.txt".into());
        }
        // Try the executable first, so a running Windows game keeps its
        // matching room files. Keep unrelated files, including local saves.
        for name in names {
            let destination = output.join(&name);
            fs::rename(self.root.join(&name), &destination).map_err(at(&destination))?;
        }
        Ok(())
    }
}

fn pack(
    source: &Path,
    entry: Option<&[u8]>,
    destination: &Path,
    verify: bool,
) -> Result<(u64, u64), String> {
    let (project, _, _) = crate::inspect::load_project(source)?;
    if project
        .runtime
        .project_graph
        .nodes
        .iter()
        .any(|node| matches!(&node.source, ProjectDependencySource::External(_)))
    {
        return Err(
            "embed external script and movie dependencies in q0editor before publishing".into(),
        );
    }
    let (_, issues) = crate::inspect::check_scripts(&project);
    if let Some(issue) = issues.first() {
        return Err(format!(
            "{} line {}: {}",
            issue.place, issue.line, issue.message
        ));
    }
    let packed;
    let bytes = match entry {
        Some(entry) => entry,
        None => {
            packed = q0s_format::write_q0s_v2(&project).map_err(|e| e.to_string())?;
            &packed
        }
    };
    fs::write(destination, bytes).map_err(at(destination))?;
    if verify {
        let written = fs::read(destination).map_err(at(destination))?;
        if written != bytes {
            return Err("room bytes changed after writing".into());
        }
        let reopened = q0s_format::parse_q0s_v2(&written).map_err(|e| e.to_string())?;
        if !q0s_format::v2::wire_equivalent(&project, &reopened) {
            return Err("packed room differs from its q1s project".into());
        }
    }
    Ok((bytes.len() as u64, q0qir::checksum(bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_and_invalid_rooms_are_rejected() {
        let root =
            std::env::temp_dir().join(format!("q0build-native-names-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        fs::create_dir(root.join("nested")).unwrap();
        let a = root.join("hall.q1s");
        let b = root.join("nested/HALL.q1s");
        fs::write(&a, []).unwrap();
        fs::write(&b, []).unwrap();
        assert!(sources(&[a.clone(), b.clone()])
            .unwrap_err()
            .contains("duplicate"));
        assert!(sources(&[a.with_extension("swf")])
            .unwrap_err()
            .contains("invalid"));
        fs::remove_file(a).unwrap();
        fs::remove_file(b).unwrap();
        fs::remove_dir(root.join("nested")).unwrap();
        fs::remove_dir(root).unwrap();
    }
}
