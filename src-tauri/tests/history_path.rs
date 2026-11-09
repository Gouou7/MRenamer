mod common;
use renamer_lib::{
    engine::Engine,
    storage::{history_path, Journal},
};
use std::fs;

#[test]
fn stores_history_in_the_nested_data_directory() {
    let root = common::tempdir().unwrap();
    let legacy = root
        .path()
        .join("dev.govo.mrenamer")
        .join("history.sqlite3");
    fs::create_dir_all(legacy.parent().unwrap()).unwrap();
    let journal = Journal::open(&legacy).unwrap();
    journal.create("legacy-operation", 1).unwrap();
    journal.status("legacy-operation", "completed", "").unwrap();
    drop(journal);

    let path = history_path(root.path());
    assert_eq!(path, root.path().join("dev.govo/mrenamer/history.sqlite3"));
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let engine = Engine::open(&path).unwrap();
    assert!(engine.journal.history().unwrap().is_empty());
    engine.journal.create("new-operation", 1).unwrap();
    engine
        .journal
        .status("new-operation", "completed", "")
        .unwrap();
    drop(engine);

    assert_eq!(
        Engine::open(&path).unwrap().journal.history().unwrap()[0].id,
        "new-operation"
    );
    assert_eq!(
        Journal::open(&legacy).unwrap().history().unwrap()[0].id,
        "legacy-operation"
    );
}
