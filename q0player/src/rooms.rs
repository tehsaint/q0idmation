//! On-demand QIR scene files. Only aliases listed in the manifest are loadable.
use super::*;
use std::collections::BTreeMap;
use std::path::PathBuf;

pub(super) struct RoomFiles {
    folder: PathBuf,
    checksums: BTreeMap<String, u64>,
    entry: Option<String>,
    first: Option<String>,
}

impl RoomFiles {
    pub(super) fn contains(&self, name: &str) -> bool {
        self.checksums.contains_key(name)
    }

    pub(super) fn load(&self, name: &str) -> Result<ProjectV2, PlayerLoadError> {
        let expected = self
            .checksums
            .get(name)
            .filter(|_| q0qir::is_room_alias(name))
            .ok_or(Error::Validation("invalid QIR room alias"))?;
        let path = self.folder.join(format!("{name}.q0s"));
        let file = File::open(path)?;
        let size = file.metadata()?.len();
        if size > MAX_Q0S_FILE_BYTES {
            return Err(PlayerLoadError::TooLarge {
                size,
                max: MAX_Q0S_FILE_BYTES,
            });
        }
        let mut bytes = Vec::with_capacity(size as usize);
        file.take(MAX_Q0S_FILE_BYTES + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 != size || q0qir::checksum(&bytes) != *expected {
            return Err(Error::Validation("QIR room checksum mismatch").into());
        }
        let mut project = parse_q0s_v2(&bytes)?;
        q0s_format::v2::assign_missing_instance_ids(&mut project)?;
        Ok(project)
    }
}

impl Player {
    /// Load a game exported with a rooms table. The entry movie is embedded,
    /// so even its first line can switch rooms or read saved values.
    pub fn from_qir_rooms(
        movie: &[u8],
        folder: &Path,
        checksums: &BTreeMap<String, u64>,
        app: AppGlobals,
    ) -> Result<Self, PlayerLoadError> {
        let hash = q0qir::checksum(movie);
        let alias = checksums
            .iter()
            .find(|(_, h)| **h == hash)
            .map(|(k, _)| k.clone());
        let files = RoomFiles {
            folder: folder.into(),
            checksums: checksums.clone(),
            entry: None,
            first: alias.clone(),
        };
        Ok(Self::init_project(
            parse_q0s_v2(movie)?,
            Some(files),
            alias,
            app,
        )?)
    }

    pub(super) fn enter_room(&mut self, previous: &str) {
        if let Some(vm) = &mut self.q0lang {
            vm.reset_room_handlers();
            vm.vars.insert(
                "room.previous".into(),
                RuntimeValue::String(previous.into()),
            );
            vm.vars.insert(
                "room.current".into(),
                RuntimeValue::String(self.active_scene_alias.clone().unwrap_or_default()),
            );
            vm.vars
                .insert("mouse.hand".into(), RuntimeValue::Bool(false));
            vm.vars
                .insert("mouse.hide_cursor".into(), RuntimeValue::Bool(false));
            if let (Some(files), Some(alias)) = (&mut self.rooms, &self.active_scene_alias) {
                files.entry = encode_entry(vm, alias, previous);
            }
        }
    }

    pub(super) fn checkpoint(&mut self, slot: u8) {
        let Some(entry) = self.rooms.as_ref().and_then(|r| r.entry.clone()) else {
            return;
        };
        self.request_window(WindowCommand::AppSave {
            key: format!("_room_{slot}"),
            value: RuntimeValue::String(entry),
        });
        self.request_window(WindowCommand::AppSave {
            key: format!("slot{slot}"),
            value: RuntimeValue::Bool(true),
        });
    }

    pub(super) fn restore_checkpoint(&mut self, slot: u8, budget: &mut usize) -> bool {
        let Some(RuntimeValue::String(text)) = self.app.saves.get(&format!("_room_{slot}")) else {
            return false;
        };
        let Some((vm, alias, previous)) = decode_entry(text) else {
            return false;
        };
        self.load_state(vm, alias, previous, budget)
    }

    pub(super) fn restart_rooms(&mut self, budget: &mut usize) -> bool {
        let Some(alias) = self.rooms.as_ref().and_then(|r| r.first.clone()) else {
            return false;
        };
        self.load_state(Runtime::new(), alias, String::new(), budget)
    }

    fn load_state(
        &mut self,
        vm: Runtime,
        alias: String,
        previous: String,
        budget: &mut usize,
    ) -> bool {
        if !self
            .rooms
            .as_ref()
            .is_some_and(|files| files.contains(&alias))
        {
            return false;
        }
        let old = self.q0lang.replace(vm);
        let old_alias = self.active_scene_alias.replace(previous);
        let generation = self.scene_generation;
        self.switch_to_bundled_scene(&alias, budget);
        if self.scene_generation == generation {
            self.active_scene_alias = old_alias;
            self.q0lang = old;
            return false;
        }
        true
    }
}

// Snapshot values at the room boundary. Never deserialize code, handlers or
// paths from the save file. The destination always comes from the manifest.
const MAX_SNAPSHOT: usize = 8 * 1024 * 1024;

#[derive(serde::Serialize, serde::Deserialize)]
struct Entry {
    alias: String,
    previous: String,
    globals: BTreeMap<String, serde_json::Value>,
    data: Vec<(String, u32, serde_json::Value)>,
}

fn store_value(v: &RuntimeValue) -> Option<serde_json::Value> {
    Some(match v {
        RuntimeValue::Number(n) => serde_json::Number::from_f64(*n)?.into(),
        RuntimeValue::Bool(on) => (*on).into(),
        RuntimeValue::String(text) => text.clone().into(),
        RuntimeValue::Null => serde_json::Value::Null,
        _ => return None,
    })
}

fn read_value(v: serde_json::Value) -> Option<RuntimeValue> {
    Some(match v {
        serde_json::Value::Number(n) => RuntimeValue::Number(n.as_f64()?),
        serde_json::Value::String(text) => RuntimeValue::String(text),
        serde_json::Value::Bool(b) => RuntimeValue::Bool(b),
        serde_json::Value::Null => RuntimeValue::Null,
        _ => return None,
    })
}

fn encode_entry(vm: &Runtime, alias: &str, previous: &str) -> Option<String> {
    let globals = vm
        .vars
        .iter()
        .filter(|(k, _)| {
            ![
                "app.", "save.", "mouse.", "input.", "window.", "time.", "stage.", "room.",
            ]
            .iter()
            .any(|p| k.starts_with(p))
        })
        .filter_map(|(k, v)| Some((k.clone(), store_value(v)?)))
        .collect();
    let data = vm
        .indexed_data()
        .entries()
        .filter_map(|(k, i, v)| Some((k.to_owned(), i, store_value(v)?)))
        .collect();
    serde_json::to_string(&Entry {
        alias: alias.into(),
        previous: previous.into(),
        globals,
        data,
    })
    .ok()
    .filter(|s| s.len() <= MAX_SNAPSHOT)
}

fn decode_entry(text: &str) -> Option<(Runtime, String, String)> {
    if text.len() > MAX_SNAPSHOT {
        return None;
    }
    let e: Entry = serde_json::from_str(text).ok()?;
    if e.globals.len() > 65536 || e.data.len() > 65536 {
        return None;
    }
    let mut vm = Runtime::new();
    for (k, v) in e.globals {
        vm.vars.insert(k, read_value(v)?);
    }
    for (k, i, v) in e.data {
        vm.set_indexed_value(k, i, read_value(v)?).ok()?;
    }
    Some((vm, e.alias, e.previous))
}
