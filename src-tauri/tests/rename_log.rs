mod common;
use chrono::{Local, TimeDelta, TimeZone, Utc};
use renamer_lib::{
    rename_log::{RenameLog, Retention, LOG_FILE},
    storage::PathChange,
};
use std::fs;

#[test]
fn retention_prunes_at_the_exact_cutoff_with_calendar_months_and_offsets() {
    let root = common::tempdir().unwrap();
    let path = root.path().join(LOG_FILE);
    let now = Utc.with_ymd_and_hms(2028, 5, 31, 12, 0, 0).unwrap();
    let cases = [
        (Retention::Day, "2028-05-30T20:00:00+08:00"),
        (Retention::Week, "2028-05-24T20:00:00+08:00"),
        (Retention::ThirtyDays, "2028-05-01T20:00:00+08:00"),
        (Retention::ThreeMonths, "2028-02-29T20:00:00+08:00"),
        (Retention::Year, "2027-05-31T20:00:00+08:00"),
    ];
    for (retention, cutoff) in cases {
        let recent = format!(
            "{} RENAME \"recent\" -> \"new\"\n",
            (now - TimeDelta::seconds(1)).to_rfc3339()
        );
        fs::write(
            &path,
            format!("{cutoff} UNDO \"expired\" -> \"old\"\n{recent}"),
        )
        .unwrap();
        let mut log = RenameLog::new(path.clone());
        log.set_retention(retention, now);
        assert_eq!(fs::read_to_string(&path).unwrap(), recent);
        log.cleanup(now + TimeDelta::days(400));
        assert!(!path.exists());
    }
}

#[test]
fn logging_escapes_paths_and_disabling_deletes_the_log() {
    let root = common::tempdir().unwrap();
    let path = root.path().join(LOG_FILE);
    let mut log = RenameLog::new(path.clone());
    let timestamp = Local::now();
    let original = "/测试/one\n\"two\".txt";
    let target = r"C:\测试\new.txt";
    let change = [PathChange {
        from: original.into(),
        to: target.into(),
    }];
    log.set_retention(Retention::Forever, Utc::now());
    log.record(timestamp, false, &change);
    log.record(timestamp, true, &change);
    log.cleanup(Utc::now() + TimeDelta::days(400));
    let text = fs::read_to_string(&path).unwrap();
    let mut lines = text.lines();
    let from = serde_json::to_string(original).unwrap();
    let to = serde_json::to_string(target).unwrap();
    assert!(lines
        .next()
        .unwrap()
        .ends_with(&format!(" RENAME {from} -> {to}")));
    assert!(lines
        .next()
        .unwrap()
        .ends_with(&format!(" UNDO {to} -> {from}")));
    assert!(lines.next().is_none());
    assert!(log.status().available);
    log.set_retention(Retention::Off, Utc::now());
    assert!(!path.exists());
    log.record(timestamp, false, &change);
    assert!(!path.exists());
    log.set_retention(Retention::Week, Utc::now());
    assert!(!path.exists());
    log.record(timestamp, false, &change);
    assert!(path.exists());
}

#[test]
fn log_io_failures_keep_the_selected_policy_and_allow_retry() {
    let root = common::tempdir().unwrap();
    let path = root.path().join(LOG_FILE);
    let mut log = RenameLog::new(path.clone());
    log.set_retention(Retention::Forever, Utc::now());
    fs::create_dir(&path).unwrap();
    let change = [PathChange {
        from: "/fixture/old".into(),
        to: "/fixture/new".into(),
    }];
    log.record(Local::now(), false, &change);
    assert_eq!(log.status().issue.unwrap().code, "renameLogWrite");
    log.set_retention(Retention::Off, Utc::now());
    assert_eq!(log.status().issue.unwrap().code, "renameLogCleanup");
    fs::remove_dir(&path).unwrap();
    fs::write(&path, b"existing log\n").unwrap();
    log.cleanup(Utc::now());
    log.record(Local::now(), false, &change);
    assert!(log.status().issue.is_none());
    assert!(!path.exists());
}
