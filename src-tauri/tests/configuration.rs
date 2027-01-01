mod common;
use renamer_lib::configuration::{migrate_window_state, Configuration, Values, WINDOW_STATE_FILE};
use std::{collections::BTreeMap, fs};

fn values(items: &[(&str, &str)]) -> Values {
    items
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}
fn changes(items: &[(&str, &str)]) -> BTreeMap<String, Option<String>> {
    items
        .iter()
        .map(|(k, v)| (k.to_string(), Some(v.to_string())))
        .collect()
}

#[test]
fn log_retention_defaults_to_seven_days_and_is_saved_natively() {
    let temp = common::tempdir().unwrap();
    let legacy = values(&[("renamer.logRetention", "off")]);
    let mut store = Configuration::open(temp.path(), &legacy).unwrap();
    assert_eq!(store.snapshot().settings["renamer.logRetention"], "7d");
    assert!(store
        .save(
            "settings",
            changes(&[("renamer.logRetention", "unknown")]),
            false
        )
        .is_err());
    for retention in ["1d", "7d", "30d", "3mo", "1y", "forever", "off"] {
        store
            .save(
                "settings",
                changes(&[("renamer.logRetention", retention)]),
                false,
            )
            .unwrap();
    }
    let store = Configuration::open(temp.path(), &Values::new()).unwrap();
    assert_eq!(store.snapshot().settings["renamer.logRetention"], "off");
}

#[test]
fn video_time_local_defaults_to_false_and_persists() {
    let temp = common::tempdir().unwrap();
    let mut store = Configuration::open(temp.path(), &Values::new()).unwrap();
    assert_eq!(store.snapshot().settings["renamer.videoTimeLocal"], "false");
    assert!(store
        .save(
            "settings",
            changes(&[("renamer.videoTimeLocal", "maybe")]),
            false
        )
        .is_err());
    store
        .save(
            "settings",
            changes(&[("renamer.videoTimeLocal", "true")]),
            false,
        )
        .unwrap();
    let reopened = Configuration::open(temp.path(), &Values::new()).unwrap();
    assert_eq!(
        reopened.snapshot().settings["renamer.videoTimeLocal"],
        "true"
    );
}

#[test]
fn migration_preserves_keys_and_new_files_take_precedence_after_reopening() {
    let temp = common::tempdir().unwrap();
    let legacy = values(&[
        ("renamer.theme", "dark"),
        ("renamer.language", "en"),
        ("renamer.includeFiles", "false"),
        (
            "mrenamer.sidebar-widths",
            r#"{"library":230,"sequence":360}"#,
        ),
        (
            "react-resizable-panels:renamer.vertical:rules:files",
            r#"{"rules":40,"files":60}"#,
        ),
        ("unrelated", "ignored"),
    ]);
    let mut store = Configuration::open(temp.path(), &legacy).unwrap();
    assert_eq!(store.snapshot().settings["renamer.theme"], "dark");
    assert_eq!(store.snapshot().settings["renamer.recursive"], "false");
    assert_eq!(store.snapshot().ui_state.len(), 2);
    assert!(!store.snapshot().settings.contains_key("unrelated"));
    store
        .save("settings", changes(&[("renamer.theme", "light")]), false)
        .unwrap();
    drop(store);
    let mut store = Configuration::open(temp.path(), &legacy).unwrap();
    assert_eq!(store.snapshot().settings["renamer.theme"], "light");
    store.save("uiState", BTreeMap::new(), true).unwrap();
    store.save("settings", BTreeMap::new(), true).unwrap();
    drop(store);
    let store = Configuration::open(temp.path(), &legacy).unwrap();
    assert_eq!(store.snapshot().settings["renamer.theme"], "system");
    assert!(store.snapshot().ui_state.is_empty());
}

#[test]
fn corrupt_files_are_backed_up_and_invalid_fields_do_not_discard_valid_preferences() {
    let temp = common::tempdir().unwrap();
    let settings =
        br#"{"schemaVersion":1,"values":{"renamer.theme":"dark","renamer.language":"invalid","renamer.recursive":42}}"#;
    fs::write(temp.path().join("settings.json"), settings).unwrap();
    fs::write(temp.path().join("ui-state.json"), b"{broken").unwrap();
    let store = Configuration::open(temp.path(), &Values::new()).unwrap();
    assert_eq!(store.snapshot().issues.len(), 2);
    assert_eq!(store.snapshot().settings["renamer.theme"], "dark");
    assert_eq!(store.snapshot().settings["renamer.language"], "system");
    assert!(store.snapshot().ui_state.is_empty());
    let backups: Vec<_> = fs::read_dir(temp.path())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "bak"))
        .map(|p| fs::read(p).unwrap())
        .collect();
    assert!(backups.contains(&settings.to_vec()));
    assert!(backups.contains(&b"{broken".to_vec()));
    assert!(Configuration::open(temp.path(), &Values::new())
        .unwrap()
        .snapshot()
        .issues
        .is_empty());
}

#[test]
fn future_versions_and_unreadable_paths_are_not_overwritten() {
    let temp = common::tempdir().unwrap();
    let path = temp.path().join("settings.json");
    let future = br#"{"schemaVersion":2,"values":{"renamer.theme":"dark"}}"#;
    fs::write(&path, future).unwrap();
    assert!(
        matches!(Configuration::open(temp.path(), &Values::new()), Err(e) if e.code == "configurationVersion")
    );
    assert_eq!(fs::read(&path).unwrap(), future);
    fs::remove_file(&path).unwrap();
    fs::create_dir(&path).unwrap();
    assert!(
        matches!(Configuration::open(temp.path(), &Values::new()), Err(e) if e.code == "configurationRead")
    );
    assert!(path.is_dir());
}

#[test]
fn failed_or_invalid_writes_leave_the_saved_and_in_memory_values_unchanged() {
    let temp = common::tempdir().unwrap();
    let mut store =
        Configuration::open(temp.path(), &values(&[("renamer.theme", "dark")])).unwrap();
    let path = temp.path().join("settings.json");
    let previous = fs::read(&path).unwrap();
    assert!(store
        .save("settings", changes(&[("renamer.theme", "invalid")]), false)
        .is_err());
    assert_eq!(fs::read(&path).unwrap(), previous);
    fs::remove_file(&path).unwrap();
    fs::create_dir(&path).unwrap();
    assert!(store
        .save("settings", changes(&[("renamer.theme", "light")]), false)
        .is_err());
    assert_eq!(store.snapshot().settings["renamer.theme"], "dark");
    assert!(fs::read_dir(temp.path()).unwrap().all(|e| !e
        .unwrap()
        .file_name()
        .to_string_lossy()
        .ends_with(".tmp")));
    fs::remove_dir(&path).unwrap();
    fs::write(&path, previous).unwrap();
    store
        .save("settings", changes(&[("renamer.theme", "light")]), false)
        .unwrap();
    assert_eq!(
        Configuration::open(temp.path(), &Values::new())
            .unwrap()
            .snapshot()
            .settings["renamer.theme"],
        "light"
    );
}

#[test]
fn layouts_are_validated_and_preferences_are_independent_of_layout_reset() {
    let temp = common::tempdir().unwrap();
    let mut store = Configuration::open(temp.path(), &Values::new()).unwrap();
    for value in [
        r#"{"rules":-1,"files":101}"#,
        r#"{"rules":10,"files":20}"#,
        "null",
    ] {
        assert!(store
            .save(
                "uiState",
                changes(&[("react-resizable-panels:renamer.vertical:rules:files", value)]),
                false
            )
            .is_err());
    }
    store
        .save(
            "uiState",
            changes(&[(
                "react-resizable-panels:renamer.vertical",
                r#"{"rules,files":{"layout":[30,70]}}"#,
            )]),
            false,
        )
        .unwrap();
    store
        .save("settings", changes(&[("renamer.recursive", "true")]), false)
        .unwrap();
    store.save("uiState", BTreeMap::new(), true).unwrap();
    assert_eq!(store.snapshot().settings["renamer.recursive"], "true");
}

#[test]
fn window_state_is_copied_without_removing_legacy_or_overwriting_the_new_file() {
    let temp = common::tempdir().unwrap();
    let old = temp.path().join(".window-state.json");
    let new = temp.path().join(WINDOW_STATE_FILE);
    let data = br#"{"main":{"x":100,"y":200}}"#;
    fs::write(&old, data).unwrap();
    migrate_window_state(temp.path()).unwrap();
    assert_eq!(fs::read(&new).unwrap(), data);
    assert_eq!(fs::read(&old).unwrap(), data);
    let current = br#"{"main":{"x":300,"y":400}}"#;
    fs::write(&new, current).unwrap();
    migrate_window_state(temp.path()).unwrap();
    assert_eq!(fs::read(&new).unwrap(), current);
}

#[test]
fn damaged_window_state_is_backed_up_before_resetting_for_the_plugin() {
    let temp = common::tempdir().unwrap();
    let path = temp.path().join(WINDOW_STATE_FILE);
    fs::write(&path, b"{unfinished").unwrap();
    assert!(
        matches!(migrate_window_state(temp.path()), Err(e) if e.code == "configurationRecovered")
    );
    assert_eq!(fs::read(&path).unwrap(), b"{}\n");
    let backup = fs::read_dir(temp.path())
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.extension().is_some_and(|e| e == "bak"))
        .unwrap();
    assert_eq!(fs::read(backup).unwrap(), b"{unfinished");
    migrate_window_state(temp.path()).unwrap();
}
