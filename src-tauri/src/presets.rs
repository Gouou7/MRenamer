use crate::model::{AppError, RenameRule, Result, RuleConfig};
use crate::platform;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};
use unicode_segmentation::UnicodeSegmentation;

pub const PRESETS_DIR: &str = "presets";
const SCHEMA_VERSION: u32 = 1;
const MAX_NAME_GRAPHEMES: usize = 64;
const MAX_RULES: usize = 64;
const MAX_FILE_BYTES: u64 = 512 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresetRule {
    pub enabled: bool,
    pub scope: String,
    pub config: RuleConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PresetDocument {
    schema_version: u32,
    name: String,
    updated_at: i64,
    rules: Vec<PresetRule>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresetSummary {
    pub name: String,
    pub rule_count: usize,
    pub rule_types: Vec<String>,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresetDetail {
    pub name: String,
    pub updated_at: i64,
    pub rules: Vec<RenameRule>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresetIssue {
    pub file_name: String,
    pub error: AppError,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresetList {
    pub entries: Vec<PresetSummary>,
    pub issues: Vec<PresetIssue>,
}

fn rule_type_name(config: &RuleConfig) -> &'static str {
    match config {
        RuleConfig::Add { .. } => "add",
        RuleConfig::Replace { .. } => "replace",
        RuleConfig::Remove { .. } => "remove",
        RuleConfig::Number { .. } => "number",
        RuleConfig::Move { .. } => "move",
        RuleConfig::Case { .. } => "case",
    }
}

fn is_reserved_windows_name(name: &str) -> bool {
    let base = name.split('.').next().unwrap_or(name).to_ascii_uppercase();
    matches!(
        base.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

pub fn validate_name(raw: &str) -> Result<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed == "."
        || trimmed == ".."
        || trimmed.graphemes(true).count() > MAX_NAME_GRAPHEMES
        || trimmed.ends_with('.')
        || trimmed.ends_with(' ')
        || trimmed.chars().any(|c| {
            c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
        })
        || is_reserved_windows_name(trimmed)
    {
        return Err(AppError::new("presetNameInvalid", raw));
    }
    Ok(trimmed.to_string())
}

fn validate_rules(rules: &[PresetRule]) -> Result<()> {
    if rules.is_empty() {
        return Err(AppError::new("presetEmpty", "empty rules"));
    }
    if rules.len() > MAX_RULES {
        return Err(AppError::new("presetTooManyRules", rules.len()));
    }
    for rule in rules {
        let candidate = RenameRule {
            id: String::new(),
            enabled: rule.enabled,
            scope: rule.scope.clone(),
            config: rule.config.clone(),
        };
        crate::rules::validate(&candidate)?;
    }
    Ok(())
}

fn presets_dir(config_dir: &Path) -> PathBuf {
    config_dir.join(PRESETS_DIR)
}

fn is_json_preset_file(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    !name.starts_with(".mrenamer-")
        && path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("json"))
}

fn find_existing_file(dir: &Path, clean_name: &str) -> Result<Option<PathBuf>> {
    platform::check_ancestors(dir)?;
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => {
            return Err(AppError::new(
                "presetRead",
                format!("{}: {e}", dir.display()),
            ))
        }
    };
    let target_lower = clean_name.to_lowercase();
    for entry in entries {
        let entry = entry.map_err(|e| AppError::new("presetRead", e))?;
        let path = entry.path();
        if !is_json_preset_file(&path) {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        if stem.to_lowercase() == target_lower {
            if platform::is_link(&path) {
                return Err(AppError::new("unsupportedLink", path.display()));
            }
            return Ok(Some(path));
        }
    }
    Ok(None)
}

fn read_preset_file(path: &Path) -> Result<PresetDocument> {
    platform::check_ancestors(path)?;
    if platform::is_link(path) {
        return Err(AppError::new("unsupportedLink", path.display()));
    }
    let metadata = fs::symlink_metadata(path)
        .map_err(|e| AppError::new("presetRead", format!("{}: {e}", path.display())))?;
    if !metadata.is_file() {
        return Err(AppError::new("presetRead", path.display()));
    }
    if metadata.len() > MAX_FILE_BYTES {
        return Err(AppError::new(
            "presetRead",
            format!("{}: file too large", path.display()),
        ));
    }
    let bytes = fs::read(path)
        .map_err(|e| AppError::new("presetRead", format!("{}: {e}", path.display())))?;
    let raw: serde_json::Value = serde_json::from_slice(&bytes)
        .map_err(|e| AppError::new("presetRead", format!("{}: {e}", path.display())))?;
    if raw
        .get("schemaVersion")
        .and_then(|v| v.as_u64())
        .is_some_and(|v| v > SCHEMA_VERSION as u64)
    {
        return Err(AppError::new(
            "presetVersion",
            format!("{}: unsupported schemaVersion", path.display()),
        ));
    }
    let mut doc: PresetDocument = serde_json::from_value(raw)
        .map_err(|e| AppError::new("presetRead", format!("{}: {e}", path.display())))?;
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| AppError::new("presetNameInvalid", path.display()))?;
    let validated_stem = validate_name(stem)?;
    // Keep the summary name aligned with the file stem so load/delete always resolve it.
    if doc.name.trim().to_lowercase() != validated_stem.to_lowercase() {
        doc.name = validated_stem;
    } else {
        doc.name = validate_name(&doc.name)?;
    }
    validate_rules(&doc.rules)?;
    Ok(doc)
}

fn summary_of(doc: &PresetDocument) -> PresetSummary {
    PresetSummary {
        name: doc.name.clone(),
        rule_count: doc.rules.len(),
        rule_types: doc
            .rules
            .iter()
            .map(|r| rule_type_name(&r.config).to_string())
            .collect(),
        updated_at: doc.updated_at,
    }
}

pub fn list_presets(config_dir: &Path) -> Result<PresetList> {
    let dir = presets_dir(config_dir);
    platform::check_ancestors(&dir)?;
    let read_dir = match fs::read_dir(&dir) {
        Ok(rd) => rd,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok(PresetList {
                entries: Vec::new(),
                issues: Vec::new(),
            });
        }
        Err(e) => {
            return Err(AppError::new(
                "presetRead",
                format!("{}: {e}", dir.display()),
            ));
        }
    };
    let mut entries = Vec::new();
    let mut issues = Vec::new();
    for item in read_dir {
        let item = match item {
            Ok(i) => i,
            Err(e) => {
                issues.push(PresetIssue {
                    file_name: String::new(),
                    error: AppError::new("presetRead", e),
                });
                continue;
            }
        };
        let path = item.path();
        if !is_json_preset_file(&path) {
            continue;
        }
        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        match read_preset_file(&path) {
            Ok(doc) => entries.push(summary_of(&doc)),
            Err(error) => issues.push(PresetIssue { file_name, error }),
        }
    }
    entries.sort_by(|a, b| {
        b.updated_at
            .cmp(&a.updated_at)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    issues.sort_by(|a, b| a.file_name.cmp(&b.file_name));
    Ok(PresetList { entries, issues })
}

pub fn load_preset(config_dir: &Path, name: &str) -> Result<PresetDetail> {
    let clean_name = validate_name(name)?;
    let dir = presets_dir(config_dir);
    let path = find_existing_file(&dir, &clean_name)?
        .ok_or_else(|| AppError::new("presetNotFound", &clean_name))?;
    let doc = read_preset_file(&path)?;
    let rules = doc
        .rules
        .into_iter()
        .map(|r| RenameRule {
            id: uuid::Uuid::new_v4().to_string(),
            enabled: r.enabled,
            scope: r.scope,
            config: r.config,
        })
        .collect();
    Ok(PresetDetail {
        name: doc.name,
        updated_at: doc.updated_at,
        rules,
    })
}

pub fn save_preset(
    config_dir: &Path,
    name: &str,
    rules: Vec<PresetRule>,
    overwrite: bool,
) -> Result<PresetSummary> {
    let clean_name = validate_name(name)?;
    validate_rules(&rules)?;
    let dir = presets_dir(config_dir);
    platform::check_ancestors(&dir)?;
    let existing = find_existing_file(&dir, &clean_name)?;
    if existing.is_some() && !overwrite {
        return Err(
            AppError::new("presetExists", &clean_name).with_params([("name", clean_name.as_str())])
        );
    }
    let target = dir.join(format!("{clean_name}.json"));
    let doc = PresetDocument {
        schema_version: SCHEMA_VERSION,
        name: clean_name,
        updated_at: chrono::Utc::now().timestamp(),
        rules,
    };
    let mut bytes = serde_json::to_vec_pretty(&doc)
        .map_err(|e| AppError::new("presetSave", format!("{}: {e}", target.display())))?;
    bytes.push(b'\n');
    platform::write_atomic(&target, &bytes, overwrite)
        .map_err(|e| AppError::new("presetSave", format!("{}: {}", target.display(), e.detail)))?;
    // On case-sensitive filesystems, clean up an old-casing duplicate after replacing.
    if let Some(old_path) = existing {
        if old_path != target
            && old_path
                .file_name()
                .map(|n| n.to_string_lossy().to_lowercase())
                == target
                    .file_name()
                    .map(|n| n.to_string_lossy().to_lowercase())
        {
            #[cfg(not(any(windows, target_os = "macos")))]
            {
                let _ = fs::remove_file(old_path);
            }
        }
    }
    Ok(summary_of(&doc))
}

pub fn delete_preset(config_dir: &Path, name: &str) -> Result<()> {
    let clean_name = validate_name(name)?;
    let dir = presets_dir(config_dir);
    let path = find_existing_file(&dir, &clean_name)?
        .ok_or_else(|| AppError::new("presetNotFound", &clean_name))?;
    if platform::is_link(&path) {
        return Err(AppError::new("unsupportedLink", path.display()));
    }
    fs::remove_file(&path)
        .map_err(|e| AppError::new("presetDelete", format!("{}: {e}", path.display())))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{NumberStyle, Position};

    fn sample_rule() -> PresetRule {
        PresetRule {
            enabled: true,
            scope: "stem".into(),
            config: RuleConfig::Add {
                text: "2026_".into(),
                pad: false,
                width: 8,
                position: Position {
                    mode: "prefix".into(),
                    ..Position::default()
                },
            },
        }
    }

    fn sample_number_rule() -> PresetRule {
        PresetRule {
            enabled: false,
            scope: "stem".into(),
            config: RuleConfig::Number {
                style: NumberStyle::Numeric,
                start: 1,
                step: 1,
                width: 3,
                fill: "0".into(),
                per_directory: false,
                position: Position::default(),
            },
        }
    }

    #[test]
    fn validates_preset_names() {
        assert_eq!(validate_name("  照片归档  ").unwrap(), "照片归档");
        for bad in [
            "", "   ", ".", "..", "a/b", "a\\b", "a:b", "CON", "nul.txt", "abc.",
        ] {
            assert_eq!(
                validate_name(bad).unwrap_err().code,
                "presetNameInvalid",
                "expected invalid for {bad:?}"
            );
        }
    }

    #[test]
    fn save_list_load_overwrite_and_delete_roundtrip() {
        let dir = tempfile::tempdir_in(dunce::canonicalize(std::env::temp_dir()).unwrap()).unwrap();
        let saved = save_preset(
            dir.path(),
            "照片整理",
            vec![sample_rule(), sample_number_rule()],
            false,
        )
        .unwrap();
        assert_eq!(saved.name, "照片整理");
        assert_eq!(saved.rule_count, 2);
        assert_eq!(saved.rule_types, vec!["add", "number"]);

        // Duplicate without overwrite fails with presetExists.
        let dup = save_preset(dir.path(), "照片整理", vec![sample_rule()], false).unwrap_err();
        assert_eq!(dup.code, "presetExists");

        // Overwrite succeeds.
        let updated = save_preset(dir.path(), "照片整理", vec![sample_rule()], true).unwrap();
        assert_eq!(updated.rule_count, 1);

        let list = list_presets(dir.path()).unwrap();
        assert_eq!(list.entries.len(), 1);
        assert!(list.issues.is_empty());

        let loaded_a = load_preset(dir.path(), "照片整理").unwrap();
        let loaded_b = load_preset(dir.path(), "照片整理").unwrap();
        assert_eq!(loaded_a.rules.len(), 1);
        assert_ne!(loaded_a.rules[0].id, loaded_b.rules[0].id);

        delete_preset(dir.path(), "照片整理").unwrap();
        assert!(list_presets(dir.path()).unwrap().entries.is_empty());
    }

    #[test]
    fn rejects_invalid_rules_and_preserves_corrupted_files() {
        let dir = tempfile::tempdir_in(dunce::canonicalize(std::env::temp_dir()).unwrap()).unwrap();
        let invalid_rule = PresetRule {
            enabled: true,
            scope: "stem".into(),
            config: RuleConfig::Add {
                text: String::new(),
                pad: false,
                width: 8,
                position: Position::default(),
            },
        };
        assert_eq!(
            save_preset(dir.path(), "坏规则", vec![invalid_rule], false)
                .unwrap_err()
                .code,
            "invalidRule"
        );
        assert_eq!(
            save_preset(dir.path(), "空预设", vec![], false)
                .unwrap_err()
                .code,
            "presetEmpty"
        );

        save_preset(dir.path(), "正常预设", vec![sample_rule()], false).unwrap();
        let broken = dir.path().join(PRESETS_DIR).join("broken.json");
        fs::write(&broken, "{not json").unwrap();
        let future = dir.path().join(PRESETS_DIR).join("future.json");
        fs::write(
            &future,
            r#"{"schemaVersion":99,"name":"future","updatedAt":1,"rules":[]}"#,
        )
        .unwrap();

        let list = list_presets(dir.path()).unwrap();
        assert_eq!(list.entries.len(), 1);
        assert_eq!(list.entries[0].name, "正常预设");
        assert_eq!(list.issues.len(), 2);
        assert_eq!(list.issues[0].file_name, "broken.json");
        assert_eq!(list.issues[0].error.code, "presetRead");
        assert_eq!(list.issues[1].file_name, "future.json");
        assert_eq!(list.issues[1].error.code, "presetVersion");
        // Broken files must remain untouched.
        assert_eq!(fs::read_to_string(&broken).unwrap(), "{not json");
    }
}
