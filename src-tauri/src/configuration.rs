use crate::model::{AppError, Result};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
};

pub type Values = BTreeMap<String, String>;
pub const WINDOW_STATE_FILE: &str = "window-state.json";
const SETTINGS: &str = "settings";
const UI: &str = "uiState";
const VERSION: u32 = 1;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Document {
    schema_version: u32,
    values: Values,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub settings: Values,
    pub ui_state: Values,
    pub issues: Vec<AppError>,
}

pub struct Configuration {
    directory: PathBuf,
    snapshot: Snapshot,
}

fn defaults(group: &str) -> Values {
    if group != SETTINGS {
        return Values::new();
    }
    [
        ("renamer.theme", "system"),
        ("renamer.language", "system"),
        ("renamer.includeFiles", "true"),
        ("renamer.includeFolders", "true"),
        ("renamer.recursive", "false"),
    ]
    .into_iter()
    .map(|(k, v)| (k.into(), v.into()))
    .collect()
}

fn filename(group: &str) -> Result<&'static str> {
    match group {
        SETTINGS => Ok("settings.json"),
        UI => Ok("ui-state.json"),
        _ => Err(AppError::new("configurationValue", group)),
    }
}

fn valid_layout(value: &str, panels: &[&str]) -> bool {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(value) else {
        return false;
    };
    let Some(object) = value.as_object() else {
        return false;
    };
    let valid = |numbers: Vec<Option<f64>>| {
        numbers.len() == panels.len()
            && numbers
                .iter()
                .all(|n| n.is_some_and(|n| n.is_finite() && (0.0..=100.0).contains(&n)))
            && (numbers.iter().flatten().sum::<f64>() - 100.0).abs() < 0.1
    };
    if object.len() == panels.len() && panels.iter().all(|p| object.contains_key(*p)) {
        return valid(panels.iter().map(|p| object[*p].as_f64()).collect());
    }
    // Older versions of react-resizable-panels stored layouts by panel list.
    object
        .get(&panels.join(","))
        .and_then(|v| v.get("layout"))
        .and_then(|v| v.as_array())
        .is_some_and(|items| valid(items.iter().map(|v| v.as_f64()).collect()))
}

fn valid(group: &str, key: &str, value: &str) -> bool {
    if value.len() > 16_384 {
        return false;
    }
    if group == SETTINGS {
        return match key {
            "renamer.theme" => ["system", "light", "dark"].contains(&value),
            "renamer.language" => ["system", "zh-CN", "en"].contains(&value),
            "renamer.includeFiles" | "renamer.includeFolders" | "renamer.recursive" => {
                ["true", "false"].contains(&value)
            }
            _ => false,
        };
    }
    match key {
        "mrenamer.sidebar-widths" => serde_json::from_str::<serde_json::Value>(value)
            .ok()
            .is_some_and(|v| {
                ["library", "sequence"].iter().all(|k| {
                    v.get(k)
                        .and_then(|n| n.as_f64())
                        .is_some_and(|n| n.is_finite() && n > 0.0 && n <= 100_000.0)
                })
            }),
        "react-resizable-panels:renamer.vertical"
        | "react-resizable-panels:renamer.vertical:rules:files" => {
            valid_layout(value, &["rules", "files"])
        }
        "react-resizable-panels:renamer.columns.flat-v3"
        | "react-resizable-panels:renamer.columns.flat-v3:library:sequence:configuration" => {
            valid_layout(value, &["library", "sequence", "configuration"])
        }
        _ => false,
    }
}

fn error(code: &str, path: &Path, detail: impl ToString) -> AppError {
    AppError::new(code, format!("{}: {}", path.display(), detail.to_string()))
}

fn atomic_write(path: &Path, bytes: &[u8], replace: bool) -> Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| error("configurationSave", path, "parent"))?;
    fs::create_dir_all(parent).map_err(|e| error("configurationSave", path, e))?;
    let temporary = parent.join(format!(".configuration-{}.tmp", uuid::Uuid::new_v4()));
    let result = (|| -> Result<()> {
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&temporary)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        if replace {
            replace_file(&temporary, path)?;
        } else {
            crate::platform::rename_no_replace(&temporary, path)?;
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result.map_err(|e| error("configurationSave", path, e.detail))
}

#[cfg(not(windows))]
fn replace_file(from: &Path, to: &Path) -> std::io::Result<()> {
    // Configuration updates intentionally replace this application's own file.
    fs::rename(from, to)
}

#[cfg(windows)]
fn replace_file(from: &Path, to: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
    };
    let from: Vec<u16> = from.as_os_str().encode_wide().chain(Some(0)).collect();
    let to: Vec<u16> = to.as_os_str().encode_wide().chain(Some(0)).collect();
    if unsafe {
        MoveFileExW(
            from.as_ptr(),
            to.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    } == 0
    {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

fn backup(path: &Path, bytes: &[u8]) -> Result<PathBuf> {
    let destination = path.with_file_name(format!(
        "{}.invalid-{}.bak",
        path.file_name().unwrap().to_string_lossy(),
        uuid::Uuid::new_v4()
    ));
    atomic_write(&destination, bytes, false)?;
    Ok(destination)
}

fn write_document(path: &Path, values: &Values, replace: bool) -> Result<()> {
    let doc = Document {
        schema_version: VERSION,
        values: values.clone(),
    };
    let mut bytes =
        serde_json::to_vec_pretty(&doc).map_err(|e| error("configurationSave", path, e))?;
    bytes.push(b'\n');
    atomic_write(path, &bytes, replace)
}

fn read_document(
    directory: &Path,
    group: &str,
    legacy: &Values,
    issues: &mut Vec<AppError>,
) -> Result<Values> {
    let path = directory.join(filename(group)?);
    let bytes = match fs::read(&path) {
        Ok(bytes) => Some(bytes),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(error("configurationRead", &path, e)),
    };
    let mut values = defaults(group);
    if let Some(bytes) = bytes {
        let parsed = serde_json::from_slice::<serde_json::Value>(&bytes);
        if let Ok(ref doc) = parsed {
            if doc
                .get("schemaVersion")
                .and_then(|v| v.as_u64())
                .is_some_and(|v| v > VERSION as u64)
            {
                return Err(error(
                    "configurationVersion",
                    &path,
                    "unsupported schemaVersion",
                ));
            }
        }
        let document = parsed.ok();
        let mut damaged = document.as_ref().is_none_or(|doc| {
            doc.get("schemaVersion").and_then(|v| v.as_u64()) != Some(VERSION as u64)
                || !doc.get("values").is_some_and(|v| v.is_object())
        });
        if let Some(entries) = document
            .as_ref()
            .and_then(|v| v.get("values"))
            .and_then(|v| v.as_object())
        {
            for (key, value) in entries {
                if let Some(value) = value.as_str().filter(|value| valid(group, key, value)) {
                    values.insert(key.clone(), value.into());
                } else {
                    damaged = true;
                }
            }
        }
        if damaged {
            let saved = backup(&path, &bytes)?;
            write_document(&path, &values, true)?;
            issues.push(error(
                "configurationRecovered",
                &path,
                format!("backup: {}", saved.display()),
            ));
        }
    } else {
        for (key, value) in legacy {
            if valid(group, key, value) {
                values.insert(key.clone(), value.clone());
            }
        }
        // File existence is the migration marker. Keep old WebView data as a fallback.
        write_document(&path, &values, false)?;
    }
    Ok(values)
}

impl Configuration {
    pub fn open(directory: &Path, legacy: &Values) -> Result<Self> {
        let mut issues = Vec::new();
        let settings = read_document(directory, SETTINGS, legacy, &mut issues)?;
        let ui_state = read_document(directory, UI, legacy, &mut issues)?;
        Ok(Self {
            directory: directory.into(),
            snapshot: Snapshot {
                settings,
                ui_state,
                issues,
            },
        })
    }
    pub fn snapshot(&self) -> Snapshot {
        self.snapshot.clone()
    }
    pub fn save(
        &mut self,
        group: &str,
        changes: BTreeMap<String, Option<String>>,
        reset: bool,
    ) -> Result<Values> {
        let name = filename(group)?;
        let previous = if group == SETTINGS {
            &self.snapshot.settings
        } else {
            &self.snapshot.ui_state
        };
        let mut values = if reset {
            defaults(group)
        } else {
            previous.clone()
        };
        for (key, value) in changes {
            match value {
                Some(value) if valid(group, &key, &value) => {
                    values.insert(key, value);
                }
                None if group == UI && previous.contains_key(&key) => {
                    values.remove(&key);
                }
                _ => return Err(AppError::new("configurationValue", key)),
            }
        }
        write_document(&self.directory.join(name), &values, true)?;
        if group == SETTINGS {
            self.snapshot.settings = values.clone();
        } else {
            self.snapshot.ui_state = values.clone();
        }
        Ok(values)
    }
}

pub fn migrate_window_state(directory: &Path) -> Result<()> {
    let destination = directory.join(WINDOW_STATE_FILE);
    if destination.try_exists()? {
        let bytes =
            fs::read(&destination).map_err(|e| error("configurationRead", &destination, e))?;
        if !serde_json::from_slice::<serde_json::Value>(&bytes).is_ok_and(|v| v.is_object()) {
            let saved = backup(&destination, &bytes)?;
            atomic_write(&destination, b"{}\n", true)?;
            return Err(error(
                "configurationRecovered",
                &destination,
                format!("backup: {}", saved.display()),
            ));
        }
        return Ok(());
    }
    let old = directory.join(".window-state.json");
    let bytes = match fs::read(&old) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(error("configurationRead", &old, e)),
    };
    if !serde_json::from_slice::<serde_json::Value>(&bytes).is_ok_and(|v| v.is_object()) {
        let saved = backup(&old, &bytes)?;
        return Err(error(
            "configurationRecovered",
            &old,
            format!("backup: {}", saved.display()),
        ));
    }
    atomic_write(&destination, &bytes, false)
}
