//! A linked game is a set of independent editable documents. Read only
//! the index when opening it, and use ordinary document tabs (with separate
//! undo, dirty flags and saves) for the scenes the author actually opens.

use super::{Action, EditorApp, ProjectV2};
use std::path::{Component, Path, PathBuf};

#[derive(serde::Deserialize)]
struct Profile {
    movie: Option<PathBuf>,
    air: Option<Air>,
    #[serde(default)]
    rooms: Vec<PathBuf>,
}

#[derive(serde::Deserialize)]
struct Air {
    scenes: PathBuf,
    index: PathBuf,
}

pub(super) struct SceneIndex {
    profile: PathBuf,
    entries: Vec<(String, PathBuf)>,
    search: String,
}

pub(super) fn is_profile(path: &Path) -> bool {
    path.extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("q0build"))
}

pub(super) fn first_art_frame(project: &ProjectV2) -> u32 {
    project
        .q0rgs
        .iter()
        .find(|q| q.q0rg_id == project.meta.entry_q0rg_id)
        .into_iter()
        .flat_map(|q| &q.layers)
        .flat_map(|layer| &layer.placements)
        .map(|p| p.frame)
        .min()
        .unwrap_or(0)
}

fn read<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, String> {
    let data = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_slice(&data).map_err(|e| format!("{}: {e}", path.display()))
}

impl SceneIndex {
    fn load(path: &Path) -> Result<(Self, PathBuf), String> {
        let profile = std::path::absolute(path).map_err(|e| e.to_string())?;
        let dir = profile.parent().ok_or("missing project directory")?;
        let Profile { movie, air, rooms } = read(&profile)?;
        if !rooms.is_empty() && air.is_none() {
            let mut entries = Vec::with_capacity(rooms.len());
            for path in rooms {
                if !path
                    .extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case("q1s"))
                {
                    return Err(format!("invalid q0build room {}", path.display()));
                }
                let alias = path
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                entries.push((alias, dir.join(path)));
            }
            let entry = movie
                .map(|m| dir.join(m))
                .unwrap_or_else(|| entries[0].1.clone());
            if !entry
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("q1s"))
            {
                return Err("open a build profile with an editable entry movie".into());
            }
            if !entries.iter().any(|(_, p)| p == &entry) {
                entries.insert(0, ("entry".to_owned(), entry.clone()));
            }
            return Ok((
                Self {
                    profile,
                    entries,
                    search: String::new(),
                },
                entry,
            ));
        }
        let air = air.ok_or("open a linked AIR profile, or open the movie itself as a q1s")?;
        let scenes = dir.join(air.scenes);
        let names: Vec<String> = read(&dir.join(air.index))?;
        let mut entries = Vec::with_capacity(names.len());
        for name in names {
            let name = name.replace('\\', "/");
            let relative = Path::new(&name);
            if !relative
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("swf"))
                || relative
                    .components()
                    .any(|part| !matches!(part, Component::Normal(_)))
                || name.contains(':')
            {
                return Err(format!("invalid linked movie name {name}"));
            }
            let path = scenes.join(relative).with_extension("q1s");
            entries.push((
                relative
                    .with_extension("")
                    .to_string_lossy()
                    .replace('\\', "/"),
                path,
            ));
        }
        let first = entries.first().ok_or("empty AIR scene index")?;
        let entry = movie
            .map(|p| dir.join(p))
            .unwrap_or_else(|| first.1.clone());
        if !entries.iter().any(|(_, p)| *p == entry) {
            return Err("the editor entry must be a q1s in the AIR scene index".into());
        }
        Ok((
            Self {
                profile,
                entries,
                search: String::new(),
            },
            entry,
        ))
    }
}

impl EditorApp {
    pub(super) fn open_air_project(&mut self, ctx: &egui::Context, path: &Path) -> bool {
        let (index, entry) = match SceneIndex::load(path) {
            Ok(pair) => pair,
            Err(error) => {
                self.session.status = format!("open failed: {error}");
                return false;
            }
        };
        if !self.open_from_path(ctx, &entry) {
            return false;
        }
        self.air_projects.retain(|p| p.profile != index.profile);
        self.air_projects.push(index);
        self.settings.push_recent(path);
        let _ = self.settings.try_save();
        true
    }

    pub(super) fn air_scene_bar(&mut self, ctx: &egui::Context) {
        if self.air_projects.is_empty() || self.show_home || !self.project_active {
            return;
        }
        let Some(path) = &self.state.file_path else {
            return;
        };
        let Some((index, active)) = self.air_projects.iter_mut().rev().find_map(|project| {
            let pos = project.entries.iter().position(|(_, p)| p == path)?;
            Some((project, pos))
        }) else {
            return;
        };
        let mut open = None;
        egui::TopBottomPanel::top("air_scene_bar")
            .resizable(false)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.available_width() > 560.0 {
                        ui.strong(
                            index
                                .profile
                                .file_stem()
                                .unwrap_or_default()
                                .to_string_lossy(),
                        );
                        ui.separator();
                    }
                    let entries = &index.entries;
                    if ui
                        .add_enabled(active > 0, egui::Button::new("‹"))
                        .on_hover_text("previous scene in index")
                        .clicked()
                    {
                        open = Some(entries[active - 1].1.clone());
                    }
                    egui::ComboBox::from_id_source("linked_air_scenes")
                        .width((ui.available_width() - 160.0).clamp(110.0, 320.0))
                        .height(330.0)
                        .selected_text(&entries[active].0)
                        .show_ui(ui, |ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut index.search)
                                    .hint_text("filter scenes"),
                            );
                            let needle = index.search.trim().to_lowercase();
                            for (i, (label, file)) in entries.iter().enumerate() {
                                if (needle.is_empty() || label.to_lowercase().contains(&needle))
                                    && ui.selectable_label(i == active, label).clicked()
                                {
                                    open = Some(file.clone());
                                    index.search.clear();
                                }
                            }
                        });
                    if ui
                        .add_enabled(active + 1 < entries.len(), egui::Button::new("›"))
                        .on_hover_text("next scene in index")
                        .clicked()
                    {
                        open = Some(entries[active + 1].1.clone());
                    }
                    ui.weak(format!("{}/{}", active + 1, entries.len()));
                    #[cfg(windows)]
                    if ui
                        .button("q0build")
                        .on_hover_text(
                            "open the profile in q0build. save all edited scenes before building",
                        )
                        .clicked()
                    {
                        let launched = std::env::current_exe().and_then(|exe| {
                            std::process::Command::new(exe.with_file_name("q0build.exe"))
                                .arg(&index.profile)
                                .spawn()
                        });
                        if let Err(error) = launched {
                            self.session.status =
                                format!("could not open q0build beside q0editor: {error}");
                        }
                    }
                });
            });
        if let Some(path) = open {
            self.queue(Action::OpenProjectFromPath(path));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "set Q0EDITOR_ROOMS_FIXTURE to a native game profile"]
    fn native_rooms_edit_and_switch_tabs() {
        let path = PathBuf::from(std::env::var_os("Q0EDITOR_ROOMS_FIXTURE").unwrap());
        let ctx = egui::Context::default();
        let mut app = EditorApp::default();
        assert!(app.open_from_path(&ctx, &path), "{}", app.session.status);
        let first = app.state.file_path.clone().unwrap();
        let last = app.air_projects[0].entries.last().unwrap().1.clone();
        assert_ne!(first, last);
        let _ = ctx.run(Default::default(), |ctx| app.air_scene_bar(ctx));
        let count = app.air_projects[0].entries.len();
        let before = app.state.project.meta.name.clone();
        app.state.project.meta.name.push_str(" modified");
        app.state.mark_dirty();
        assert!(app.open_from_path(&ctx, &last), "{}", app.session.status);
        assert!(app.open_from_path(&ctx, &first));
        assert!(app.state.dirty);
        assert_eq!(app.state.project.meta.name, format!("{before} modified"));
        let copy = std::env::temp_dir().join(format!("native-rooms-{}.q1s", std::process::id()));
        assert!(!copy.exists());
        assert!(app.save_to(&copy), "{}", app.session.status);
        let reopened = crate::file_io::load_project(&copy).unwrap();
        std::fs::remove_file(copy).unwrap();
        assert!(q0s_format::v2::wire_equivalent(
            &app.state.project,
            &reopened
        ));
        println!(
            "{count} native rooms, {} to {}",
            first.display(),
            last.display()
        );
    }

    #[test]
    #[ignore = "set Q0EDITOR_AIR_FIXTURE to a linked AIR profile"]
    fn open_switch_edit_save_and_publish() {
        let profile = PathBuf::from(std::env::var_os("Q0EDITOR_AIR_FIXTURE").unwrap());
        let mut app = EditorApp::default();
        let ctx = egui::Context::default();
        assert!(app.open_from_path(&ctx, &profile), "{}", app.session.status);
        let path = app.state.file_path.clone().unwrap();
        let current = app.session.current_frame;
        assert_eq!(current, first_art_frame(&app.state.project));
        let paths = &app.air_projects[0].entries;
        let other = paths
            .iter()
            .find(|(_, p)| p != &path && p.parent() == path.parent())
            .unwrap()
            .1
            .clone();
        let _ = ctx.run(Default::default(), |ctx| app.air_scene_bar(ctx));
        let id = app.state.project.meta.entry_q0rg_id;
        let stage = app
            .state
            .project
            .q0rgs
            .iter_mut()
            .find(|q| q.q0rg_id == id)
            .unwrap();
        let p = stage
            .layers
            .iter_mut()
            .flat_map(|l| &mut l.placements)
            .find(|p| p.frame == current)
            .unwrap();
        let key = p.instance_id;
        p.transform.tx += 17.0;
        p.fx.opacity = 0.5;
        let expected = p.transform.tx;
        app.state.mark_dirty();
        assert!(app.open_from_path(&ctx, &other));
        assert!(app.open_from_path(&ctx, &path));
        assert!(app.state.dirty);
        assert_eq!(app.session.current_frame, current);
        let dir = std::env::temp_dir().join(format!("q0-air-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let copy = dir.join("scene.q1s");
        assert!(app.save_to(&copy), "{}", app.session.status);
        let project = crate::file_io::load_project(&copy).unwrap();
        let mut link =
            zip::ZipArchive::new(std::fs::File::open(path.with_extension("qflash")).unwrap())
                .unwrap();
        let mut source = Vec::new();
        std::io::Read::read_to_end(&mut link.by_name("source.swf").unwrap(), &mut source).unwrap();
        let (built, report) = q0fla::flash::publish_swf(&source, &project).unwrap();
        assert_ne!(source, built);
        let imported = q0fla::flash::import_linked(&built, "result").unwrap();
        let q = imported
            .project
            .q0rgs
            .iter()
            .find(|q| q.q0rg_id == id)
            .unwrap();
        let after = q
            .layers
            .iter()
            .flat_map(|l| &l.placements)
            .find(|p| p.instance_id == key && p.frame == current)
            .unwrap();
        assert!((after.transform.tx - expected).abs() < 0.03, "{report}");
        assert_eq!(after.fx.opacity, 0.5);
        println!(
            "{}: {} scenes, frame {}, {report}",
            path.display(),
            app.air_projects[0].entries.len(),
            current + 1
        );
        std::fs::remove_file(copy).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
}
