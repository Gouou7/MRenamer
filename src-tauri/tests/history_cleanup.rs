mod common;
use renamer_lib::storage::{Journal, Outcome};
use std::{fs, io::Write};

#[test]
fn clearing_all_preserves_the_unfinished_record_across_restart() {
    let root = common::tempdir().unwrap();
    let path = root.path().join("rename-recovery.jsonl");
    let mut journal = Journal::open(&path);
    journal.create("finished", vec![]).unwrap();
    journal.finish(Outcome::RolledBack, "").unwrap();
    journal.create("interrupted", vec![]).unwrap();
    assert_eq!(
        journal.clear_history(Some("interrupted")).unwrap_err().code,
        "historyProtected"
    );
    journal.clear_history(None).unwrap();
    assert_eq!(journal.history().len(), 1);
    let journal = Journal::open(&path);
    let history = journal.history();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].id, "interrupted");
    assert_eq!(history[0].status, "recoveryNeeded");
}

#[test]
fn a_terminal_marker_prevents_recovery_if_file_removal_was_interrupted() {
    let root = common::tempdir().unwrap();
    let path = root.path().join("rename-recovery.jsonl");
    let mut journal = Journal::open(&path);
    journal.create("will-finish", vec![]).unwrap();
    writeln!(
        fs::OpenOptions::new().append(true).open(&path).unwrap(),
        r#"{{"event":"finish","outcome":"rolledBack"}}"#
    )
    .unwrap();
    let journal = Journal::open(&path);
    assert!(journal.issue().is_none());
    assert!(journal.history().is_empty());
    assert!(!path.exists());
}

#[test]
fn malformed_complete_records_preserve_the_file_and_block_new_work() {
    let root = common::tempdir().unwrap();
    let path = root.path().join("rename-recovery.jsonl");
    let mut journal = Journal::open(&path);
    journal.create("unfinished", vec![]).unwrap();
    fs::OpenOptions::new()
        .append(true)
        .open(&path)
        .unwrap()
        .write_all(b"malformed\n")
        .unwrap();
    let bytes = fs::read(&path).unwrap();
    let mut journal = Journal::open(&path);
    assert_eq!(journal.issue().unwrap().code, "recoveryJournal");
    assert_eq!(
        journal.create("another", vec![]).unwrap_err().code,
        "recoveryJournal"
    );
    assert_eq!(fs::read(path).unwrap(), bytes);
}
