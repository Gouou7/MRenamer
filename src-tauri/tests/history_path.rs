mod common;
use renamer_lib::{
    engine::Engine,
    rename_log::{RenameLog, Retention, LOG_FILE},
    storage::{APP_SUBDIRECTORY, RECOVERY_FILE},
};
use std::fs;

#[test]
fn new_storage_leaves_the_old_database_in_place() {
    let root = common::tempdir().unwrap();
    let data = root.path().join(APP_SUBDIRECTORY);
    fs::create_dir_all(&data).unwrap();
    let legacy = data.join("history.sqlite3");
    fs::write(&legacy, b"legacy operation data").unwrap();
    assert!(Engine::open(&data.join(RECOVERY_FILE))
        .journal
        .history()
        .is_empty());
    let mut log = RenameLog::new(data.join(LOG_FILE));
    log.set_retention(Retention::Off, chrono::Utc::now());
    assert!(!log.status().available);
    assert_eq!(fs::read(legacy).unwrap(), b"legacy operation data");
}
