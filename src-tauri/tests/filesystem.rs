mod common;
use common::tempdir;
use renamer_lib::{engine::Engine, model::*, platform};
use std::{fs, path::Path};

#[test]
fn hardlink_target_outside_the_batch_is_a_conflict() {
    let t = tempdir().unwrap();
    let a = t.path().join("a.txt");
    let target = t.path().join("new_a.txt");
    fs::write(&a, "content").unwrap();
    fs::hard_link(&a, &target).unwrap();
    let mut e = Engine::open(&t.path().join("rename-recovery.jsonl"));
    let entries = load(&mut e, &a, false);
    let ids = entries.iter().map(|v| v.id.clone()).collect::<Vec<_>>();
    let plan = e.preview(ids.clone(), ids, vec![add("new_")], 0).unwrap();
    assert_eq!(plan.conflicts, 1);
    assert!(e.execute(&plan.id, &noop).is_err());
    assert!(a.exists());
    assert_eq!(fs::read_to_string(target).unwrap(), "content");
}

#[cfg(windows)]
#[test]
fn locked_source_keeps_its_name_and_other_files_continue() {
    use std::os::windows::fs::OpenOptionsExt;
    let t = tempdir().unwrap();
    let a = t.path().join("a.txt");
    let b = t.path().join("b.txt");
    let c = t.path().join("c.txt");
    fs::write(&a, "A").unwrap();
    fs::write(&b, "B").unwrap();
    fs::write(&c, "C").unwrap();
    let mut e = Engine::open(&t.path().join("rename-recovery.jsonl"));
    let entries = e
        .scan(
            [&a, &b, &c]
                .map(|path| path.to_str().unwrap().into())
                .to_vec(),
            false,
            false,
            &noop,
        )
        .unwrap();
    let ids = entries.iter().map(|v| v.id.clone()).collect::<Vec<_>>();
    let p = e.preview(ids.clone(), ids, vec![add("new_")], 0).unwrap();
    let locked = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&b)
        .unwrap();
    let result = e.execute(&p.id, &noop).unwrap();
    assert_eq!(result.operation.count, 2);
    assert_eq!(e.journal.changes(&result.operation.id).len(), 2);
    drop(locked);
    assert_eq!(fs::read_to_string(t.path().join("new_a.txt")).unwrap(), "A");
    assert_eq!(fs::read_to_string(&b).unwrap(), "B");
    assert_eq!(fs::read_to_string(t.path().join("new_c.txt")).unwrap(), "C");
    assert!(!a.exists());
    assert!(!c.exists());
    assert!(!t.path().join("new_b.txt").exists());
    assert!(!fs::read_dir(t.path())
        .unwrap()
        .flatten()
        .any(|entry| entry.file_name().to_string_lossy().starts_with(".renamer-")));
    e.undo(&result.operation.id, &noop).unwrap();
    assert_eq!(fs::read_to_string(a).unwrap(), "A");
    assert_eq!(fs::read_to_string(b).unwrap(), "B");
    assert_eq!(fs::read_to_string(c).unwrap(), "C");
}

#[cfg(unix)]
fn link_directory(target: &Path, link: &Path) {
    std::os::unix::fs::symlink(target, link).unwrap();
}

#[cfg(windows)]
fn link_directory(target: &Path, link: &Path) {
    let output = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[cfg(any(unix, windows))]
#[test]
fn linked_ancestors_are_resolved_for_rename_and_undo() {
    let t = tempdir().unwrap();
    let real = t.path().join("real");
    let folder = real.join("sub");
    let file = folder.join("a.txt");
    fs::create_dir_all(&folder).unwrap();
    fs::write(&file, "original").unwrap();
    let alternate = t.path().join("alternate");
    fs::create_dir_all(alternate.join("sub")).unwrap();
    fs::write(alternate.join("sub/a.txt"), "alternate").unwrap();
    let alias = t.path().join("alias");
    link_directory(&real, &alias);

    let recovery = t.path().join("rename-recovery.jsonl");
    let mut engine = Engine::open(&recovery);
    let entries = engine
        .scan(
            [alias.join("sub"), alias.join("sub/a.txt"), file.clone()]
                .into_iter()
                .map(|path| path.to_str().unwrap().into())
                .collect(),
            false,
            false,
            &noop,
        )
        .unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].path, folder.to_str().unwrap());
    assert_eq!(entries[1].path, file.to_str().unwrap());
    let ids: Vec<_> = entries.into_iter().map(|entry| entry.id).collect();
    let plan = engine
        .preview(ids.clone(), ids, vec![add("new_")], 0)
        .unwrap();
    assert_eq!(plan.conflicts, 0);
    assert_eq!(plan.changes, 2);
    let renamed = real.join("new_sub/new_a.txt");
    assert_eq!(Path::new(&plan.rows[1].target_path), renamed);

    fs::rename(&alias, t.path().join("old_alias")).unwrap();
    link_directory(&alternate, &alias);
    let op = engine.execute(&plan.id, &noop).unwrap().operation;
    assert_eq!(fs::read_to_string(&renamed).unwrap(), "original");
    assert_eq!(
        fs::read_to_string(alias.join("sub/a.txt")).unwrap(),
        "alternate"
    );

    engine.undo(&op.id, &noop).unwrap();
    assert_eq!(fs::read_to_string(file).unwrap(), "original");
    assert!(!renamed.exists());
}
fn noop(_: Progress) {}

#[test]
fn clearing_history_keeps_files_and_other_operations_undoable_in_session() {
    let t = tempdir().unwrap();
    let a = t.path().join("a.txt");
    let b = t.path().join("b.txt");
    fs::write(&a, "A").unwrap();
    fs::write(&b, "B").unwrap();
    let path = t.path().join("rename-recovery.jsonl");
    let mut engine = Engine::open(&path);
    let entries = load(&mut engine, &a, false);
    let first = execute(&mut engine, &entries, vec![add("new_")]);
    let entries = load(&mut engine, &b, false);
    let second = execute(&mut engine, &entries, vec![add("new_")]);
    engine.journal.clear_history(Some(&first.id)).unwrap();
    assert_eq!(fs::read_to_string(t.path().join("new_a.txt")).unwrap(), "A");
    assert_eq!(fs::read_to_string(t.path().join("new_b.txt")).unwrap(), "B");
    engine.undo(&second.id, &noop).unwrap();
    assert_eq!(fs::read_to_string(&b).unwrap(), "B");
    assert_eq!(fs::read_to_string(t.path().join("new_a.txt")).unwrap(), "A");
    assert!(engine.journal.changes(&first.id).is_empty());
    drop(engine);
    let mut restarted = Engine::open(&path);
    assert!(restarted.journal.history().is_empty());
    assert_eq!(
        restarted.undo(&second.id, &noop).unwrap_err().code,
        "nothingToUndo"
    );
}

#[test]
fn folder_contents_respects_kind_and_recursion_preferences() {
    let t = tempdir().unwrap();
    let root = t.path().join("objects");
    fs::create_dir_all(root.join("sub/nested")).unwrap();
    fs::write(root.join("a.txt"), "A").unwrap();
    fs::write(root.join("sub/b.txt"), "B").unwrap();
    fs::write(root.join("sub/nested/c.txt"), "C").unwrap();
    let mut e = Engine::open(&t.path().join("rename-recovery.jsonl"));
    for (files, folders, recursive, expected) in [
        (true, true, false, vec!["a.txt", "sub"]),
        (true, false, false, vec!["a.txt"]),
        (false, true, false, vec!["sub"]),
        (true, false, true, vec!["a.txt", "b.txt", "c.txt"]),
        (false, true, true, vec!["nested", "sub"]),
        (
            true,
            true,
            true,
            vec!["a.txt", "b.txt", "c.txt", "nested", "sub"],
        ),
        (false, false, true, vec![]),
    ] {
        let entries = e
            .scan_folder_contents(
                vec![root.to_str().unwrap().into(), root.to_str().unwrap().into()],
                files,
                folders,
                recursive,
                &noop,
            )
            .unwrap();
        let mut names: Vec<_> = entries.iter().map(|entry| entry.name.as_str()).collect();
        names.sort();
        assert_eq!(names, expected);
        let ids: Vec<_> = entries.iter().map(|entry| entry.id.clone()).collect();
        let plan = e.preview(ids.clone(), ids, vec![], 0).unwrap();
        assert_eq!(plan.rows.len(), expected.len());
    }
    let entries = e
        .scan(vec![root.to_str().unwrap().into()], false, false, &noop)
        .unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].name, "objects");
}

#[cfg(any(unix, windows))]
#[test]
fn folder_contents_resolves_selected_directory_and_skips_discovered_links() {
    let t = tempdir().unwrap();
    let root = t.path().join("objects");
    let outside = t.path().join("outside");
    fs::create_dir(&root).unwrap();
    let nested = outside.join("nested");
    fs::create_dir_all(&nested).unwrap();
    let file = nested.join("sample.txt");
    fs::write(&file, "content").unwrap();
    let alias = root.join("alias");
    link_directory(&outside, &alias);
    let mut e = Engine::open(&t.path().join("rename-recovery.jsonl"));

    let entries = load(&mut e, &alias, true);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].error.as_deref(), Some("unsupportedLink"));

    let entries = e
        .scan_folder_contents(
            vec![root.to_str().unwrap().into()],
            true,
            false,
            true,
            &noop,
        )
        .unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].kind, "link");
    assert_eq!(entries[0].error.as_deref(), Some("unsupportedLink"));
    let entries = e
        .scan_folder_contents(
            vec![
                alias.to_str().unwrap().into(),
                alias.join("nested").to_str().unwrap().into(),
            ],
            true,
            false,
            true,
            &noop,
        )
        .unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].path, file.to_str().unwrap());
    execute(&mut e, &entries, vec![add("new_")]);
    assert!(nested.join("new_sample.txt").is_file());
}

#[test]
fn alphabetic_preview_matches_execution_and_undo() {
    for (style, names) in [
        (NumberStyle::Upper, ["Za.txt", "AA子目录"]),
        (NumberStyle::Lower, ["za.txt", "aa子目录"]),
    ] {
        let t = tempdir().unwrap();
        fs::write(t.path().join("a.txt"), "file content").unwrap();
        fs::create_dir(t.path().join("子目录")).unwrap();
        fs::write(t.path().join("子目录/child.txt"), "child content").unwrap();
        let recovery = t.path().join("rename-recovery.jsonl");
        let mut engine = Engine::open(&recovery);
        let entries = engine
            .scan(
                ["a.txt", "子目录"]
                    .map(|name| t.path().join(name).to_str().unwrap().into())
                    .to_vec(),
                false,
                false,
                &noop,
            )
            .unwrap();
        let ids = entries
            .iter()
            .map(|entry| entry.id.clone())
            .collect::<Vec<_>>();
        let rule = RenameRule {
            id: "letters".into(),
            enabled: true,
            scope: "stem".into(),
            config: RuleConfig::Number {
                style,
                start: 26,
                step: 1,
                width: 3,
                fill: "0".into(),
                per_directory: false,
                position: Position {
                    mode: "prefix".into(),
                    ..Default::default()
                },
            },
        };
        let plan = engine.preview(ids.clone(), ids, vec![rule], 0).unwrap();
        assert_eq!(plan.conflicts, 0);
        assert_eq!(plan.rows[0].new_name, names[0]);
        assert_eq!(plan.rows[1].new_name, names[1]);
        let op = engine.execute(&plan.id, &noop).unwrap().operation;
        assert_eq!(
            fs::read_to_string(t.path().join(names[0])).unwrap(),
            "file content"
        );
        assert_eq!(
            fs::read_to_string(t.path().join(names[1]).join("child.txt")).unwrap(),
            "child content"
        );
        engine.undo(&op.id, &noop).unwrap();
        assert_eq!(
            fs::read_to_string(t.path().join("a.txt")).unwrap(),
            "file content"
        );
        assert_eq!(
            fs::read_to_string(t.path().join("子目录/child.txt")).unwrap(),
            "child content"
        );
        assert!(!t.path().join(names[0]).exists());
        assert!(!t.path().join(names[1]).exists());
    }
}

fn add(text: &str) -> RenameRule {
    RenameRule {
        id: "add".into(),
        enabled: true,
        scope: "stem".into(),
        config: RuleConfig::Add {
            text: text.into(),
            pad: false,
            width: 8,
            position: Position {
                mode: "prefix".into(),
                ..Default::default()
            },
        },
    }
}
fn load(e: &mut Engine, p: &Path, recursive: bool) -> Vec<FileEntry> {
    e.scan(
        vec![p.to_str().unwrap().into()],
        recursive,
        recursive,
        &noop,
    )
    .unwrap()
}
fn execute(e: &mut Engine, entries: &[FileEntry], rules: Vec<RenameRule>) -> HistoryEntry {
    let ids = entries.iter().map(|x| x.id.clone()).collect::<Vec<_>>();
    let plan = e.preview(ids.clone(), ids, rules, 1).unwrap();
    assert_eq!(plan.conflicts, 0, "{:?}", plan);
    e.execute(&plan.id, &noop).unwrap().operation
}
#[test]
fn rename_nested_and_undo() {
    let t = tempdir().unwrap();
    let root = t.path().join("folder");
    fs::create_dir_all(root.join("child")).unwrap();
    fs::write(root.join("child/file.txt"), "payload").unwrap();
    fs::write(root.join("child/keep.txt"), "unchanged name").unwrap();
    let recovery = t.path().join("rename-recovery.jsonl");
    let mut e = Engine::open(&recovery);
    let entries = load(&mut e, &root, true);
    let ids = entries.iter().map(|entry| entry.id.clone()).collect();
    let selected = entries
        .iter()
        .filter(|entry| entry.name != "keep.txt")
        .map(|entry| entry.id.clone())
        .collect();
    let plan = e.preview(ids, selected, vec![add("new_")], 1).unwrap();
    let op = e.execute(&plan.id, &noop).unwrap().operation;
    assert_eq!(
        fs::read_to_string(t.path().join("new_folder/new_child/new_file.txt")).unwrap(),
        "payload"
    );
    assert!(t.path().join("new_folder/new_child/keep.txt").exists());
    assert_eq!(e.journal.changes(&op.id).len(), 3);
    assert!(e
        .journal
        .changes(&op.id)
        .iter()
        .any(|change| Path::new(&change.to) == t.path().join("new_folder/new_child/new_file.txt")));
    e.journal.start_undo(&op.id).unwrap();
    drop(e);
    let mut e = Engine::open(&recovery);
    e.undo(&op.id, &noop).unwrap();
    assert_eq!(
        fs::read_to_string(root.join("child/file.txt")).unwrap(),
        "payload"
    );
}
#[test]
fn exchange_names_and_case_only() {
    let t = tempdir().unwrap();
    let a = t.path().join("ab.txt");
    let b = t.path().join("ba.txt");
    fs::write(&a, "A").unwrap();
    fs::write(&b, "B").unwrap();
    let mut e = Engine::open(&t.path().join("rename-recovery.jsonl"));
    let entries = e
        .scan(
            vec![a.to_str().unwrap().into(), b.to_str().unwrap().into()],
            false,
            false,
            &noop,
        )
        .unwrap();
    let movement = RenameRule {
        id: "move".into(),
        enabled: true,
        scope: "stem".into(),
        config: RuleConfig::Move {
            selection: Default::default(),
            distance: 1,
            left: false,
        },
    };
    let ids = entries
        .iter()
        .map(|entry| entry.id.clone())
        .collect::<Vec<_>>();
    let plan = e.preview(ids.clone(), ids, vec![movement], 0).unwrap();
    if cfg!(any(target_os = "linux", target_os = "macos")) {
        let op = e.execute(&plan.id, &noop).unwrap().operation;
        assert_eq!(fs::read_to_string(&a).unwrap(), "B");
        assert_eq!(fs::read_to_string(&b).unwrap(), "A");
        assert!(e.journal.changes(&op.id).iter().any(|change| {
            change.from == a.to_str().unwrap() && change.to == b.to_str().unwrap()
        }));
        e.undo(&op.id, &noop).unwrap();
    } else {
        assert_eq!(plan.conflicts, 2);
        assert!(plan
            .rows
            .iter()
            .all(|row| row.error.as_deref() == Some("atomicRenameUnavailable")));
        assert!(e.execute(&plan.id, &noop).is_err());
    }
    assert_eq!(fs::read_to_string(&a).unwrap(), "A");
    assert_eq!(fs::read_to_string(&b).unwrap(), "B");
    let entries = load(&mut e, &a, false);
    let case = RenameRule {
        id: "case".into(),
        enabled: true,
        scope: "stem".into(),
        config: RuleConfig::Case {
            mode: "upper".into(),
            delimiters: " ".into(),
        },
    };
    let op = execute(&mut e, &entries, vec![case]);
    let has_name = |name| {
        fs::read_dir(t.path())
            .unwrap()
            .any(|entry| entry.unwrap().file_name() == name)
    };
    assert!(has_name("AB.txt"));
    assert!(!has_name("ab.txt"));
    assert_eq!(
        e.journal.changes(&op.id)[0].to,
        t.path().join("AB.txt").to_str().unwrap()
    );
    e.undo(&op.id, &noop).unwrap();
    assert!(has_name("ab.txt"));
    assert!(!has_name("AB.txt"));
    assert_eq!(fs::read_to_string(&a).unwrap(), "A");
}
#[test]
fn conflicts_and_stale_preview_do_not_touch_files() {
    let t = tempdir().unwrap();
    let a = t.path().join("a.txt");
    let b = t.path().join("new_a.txt");
    fs::write(&a, "A").unwrap();
    fs::write(&b, "B").unwrap();
    let mut e = Engine::open(&t.path().join("rename-recovery.jsonl"));
    let entries = load(&mut e, &a, false);
    let ids = entries.iter().map(|x| x.id.clone()).collect::<Vec<_>>();
    let p = e
        .preview(ids.clone(), ids.clone(), vec![add("new_")], 1)
        .unwrap();
    assert_eq!(p.conflicts, 1);
    assert!(e.execute(&p.id, &noop).is_err());
    assert_eq!(fs::read_to_string(&b).unwrap(), "B");
    let p = e.preview(ids.clone(), ids, vec![add("ok_")], 2).unwrap();
    fs::write(&a, "changed").unwrap();
    assert!(e.execute(&p.id, &noop).is_err());
    assert!(!t.path().join("ok_a.txt").exists());
}

#[test]
fn missing_selected_files_are_row_errors_and_can_be_excluded() {
    let t = tempdir().unwrap();
    let a = t.path().join("a.txt");
    let b = t.path().join("b.txt");
    fs::write(&a, "A").unwrap();
    fs::write(&b, "B").unwrap();
    let mut engine = Engine::open(&t.path().join("rename-recovery.jsonl"));
    let entries = engine
        .scan(
            vec![a.to_str().unwrap().into(), b.to_str().unwrap().into()],
            false,
            false,
            &noop,
        )
        .unwrap();
    let ids = entries.iter().map(|e| e.id.clone()).collect::<Vec<_>>();
    fs::remove_file(&b).unwrap();
    let plan = engine
        .preview(ids.clone(), ids.clone(), vec![add("new_")], 1)
        .unwrap();
    assert_eq!(plan.conflicts, 1);
    let missing = plan
        .rows
        .iter()
        .find(|r| r.original_path == b.to_str().unwrap())
        .unwrap();
    assert!(missing.selected);
    assert_eq!(missing.error.as_deref(), Some("io"));
    assert_eq!(
        engine.execute(&plan.id, &noop).unwrap_err().code,
        "conflicts"
    );
    assert!(a.exists());
    let plan = engine
        .preview(ids, vec![a.to_str().unwrap().into()], vec![add("new_")], 2)
        .unwrap();
    assert_eq!(plan.conflicts, 0);
    assert_eq!(plan.changes, 1);
    engine.execute(&plan.id, &noop).unwrap();
    assert_eq!(fs::read_to_string(t.path().join("new_a.txt")).unwrap(), "A");
}

#[test]
fn unselected_changes_after_preview_do_not_block_execution() {
    for remove in [false, true] {
        let t = tempdir().unwrap();
        let a = t.path().join("a.txt");
        let b = t.path().join("b.txt");
        fs::write(&a, "A").unwrap();
        fs::write(&b, "B").unwrap();
        let mut engine = Engine::open(&t.path().join("rename-recovery.jsonl"));
        let entries = engine
            .scan(
                vec![a.to_str().unwrap().into(), b.to_str().unwrap().into()],
                false,
                false,
                &noop,
            )
            .unwrap();
        let ids = entries.iter().map(|e| e.id.clone()).collect::<Vec<_>>();
        let plan = engine
            .preview(ids, vec![a.to_str().unwrap().into()], vec![add("new_")], 1)
            .unwrap();
        if remove {
            fs::remove_file(&b).unwrap();
        } else {
            fs::write(&b, "external change").unwrap();
        }
        let operation = engine.execute(&plan.id, &noop).unwrap().operation;
        assert_eq!(fs::read_to_string(t.path().join("new_a.txt")).unwrap(), "A");
        engine.undo(&operation.id, &noop).unwrap();
        assert_eq!(fs::read_to_string(&a).unwrap(), "A");
        if !remove {
            assert_eq!(fs::read_to_string(&b).unwrap(), "external change");
        }
    }
}

#[test]
fn unselected_parent_identity_is_checked_without_requiring_unchanged_contents() {
    for replace_parent in [false, true] {
        let t = tempdir().unwrap();
        let parent = t.path().join("parent");
        fs::create_dir(&parent).unwrap();
        let a = parent.join("a.txt");
        fs::write(&a, "A").unwrap();
        let mut engine = Engine::open(&t.path().join("rename-recovery.jsonl"));
        let entries = load(&mut engine, &parent, true);
        let ids = entries.iter().map(|e| e.id.clone()).collect::<Vec<_>>();
        let plan = engine
            .preview(ids, vec![a.to_str().unwrap().into()], vec![add("new_")], 1)
            .unwrap();
        if replace_parent {
            let moved = t.path().join("moved");
            platform::rename_no_replace(&parent, &moved).unwrap();
            fs::create_dir(&parent).unwrap();
            // Keep the child's file identity unchanged to isolate the parent check.
            fs::hard_link(moved.join("a.txt"), &a).unwrap();
            assert_eq!(
                engine.execute(&plan.id, &noop).unwrap_err().code,
                "stalePlan"
            );
            assert!(a.exists());
            assert!(!parent.join("new_a.txt").exists());
        } else {
            fs::write(parent.join("unrelated.txt"), "external").unwrap();
            engine.execute(&plan.id, &noop).unwrap();
            assert_eq!(fs::read_to_string(parent.join("new_a.txt")).unwrap(), "A");
        }
    }
}
#[test]
fn undo_collision_is_preflighted() {
    let t = tempdir().unwrap();
    let a = t.path().join("a.txt");
    fs::write(&a, "A").unwrap();
    let mut e = Engine::open(&t.path().join("rename-recovery.jsonl"));
    let entries = load(&mut e, &a, false);
    let op = execute(&mut e, &entries, vec![add("new_")]);
    fs::write(&a, "B").unwrap();
    assert!(e.undo(&op.id, &noop).is_err());
    assert_eq!(fs::read_to_string(&a).unwrap(), "B");
    assert_eq!(fs::read_to_string(t.path().join("new_a.txt")).unwrap(), "A");
}
#[test]
fn interrupted_forward_step_can_be_recovered_before_or_after_the_move() {
    for moved in [false, true] {
        let t = tempdir().unwrap();
        let a = t.path().join("a");
        let b = t.path().join(if moved { ".renamer-legacy" } else { "b" });
        fs::write(&a, "content").unwrap();
        let recovery = t.path().join("rename-recovery.jsonl");
        let mut engine = Engine::open(&recovery);
        let identity = fingerprint(&a).unwrap().identity;
        engine
            .journal
            .create(
                "interrupted",
                vec![renamer_lib::storage::PathChange {
                    from: a.to_str().unwrap().into(),
                    to: b.to_str().unwrap().into(),
                }],
            )
            .unwrap();
        engine
            .journal
            .prepare(a.to_str().unwrap(), b.to_str().unwrap(), &identity)
            .unwrap();
        if moved {
            platform::rename_no_replace(&a, &b).unwrap();
            // Recovery records written by the staged implementation have no direct flag.
            let legacy = fs::read_to_string(&recovery)
                .unwrap()
                .replace(",\"direct\":true", "");
            fs::write(&recovery, legacy).unwrap();
        }
        // Simulate a final partial record after all committed records.
        use std::io::Write;
        fs::OpenOptions::new()
            .append(true)
            .open(&recovery)
            .unwrap()
            .write_all(b"{\"event\":")
            .unwrap();
        drop(engine);
        let mut engine = Engine::open(&recovery);
        let entry = &engine.journal.history()[0];
        assert_eq!(entry.status, "recoveryNeeded");
        assert_eq!(
            entry.pending_paths,
            if moved {
                vec![b.to_str().unwrap().to_string()]
            } else {
                vec![]
            }
        );
        assert_eq!(
            engine.undo("interrupted", &noop).unwrap().status,
            "rolledBack"
        );
        assert_eq!(fs::read_to_string(&a).unwrap(), "content");
        assert!(!b.exists());
        assert!(!recovery.exists());
    }
}

#[test]
fn dependent_names_move_in_order_and_keep_their_names_if_the_target_cannot_be_freed() {
    let t = tempdir().unwrap();
    let a = t.path().join("a.txt");
    let aa = t.path().join("aa.txt");
    let aaa = t.path().join("aaa.txt");
    let b = t.path().join("b.txt");
    fs::write(&a, "A").unwrap();
    fs::write(&aa, "AA").unwrap();
    fs::write(&b, "B").unwrap();
    let mut engine = Engine::open(&t.path().join("rename-recovery.jsonl"));
    let entries = engine
        .scan(
            [&a, &aa, &b]
                .map(|path| path.to_str().unwrap().into())
                .to_vec(),
            false,
            false,
            &noop,
        )
        .unwrap();
    let op = execute(&mut engine, &entries, vec![add("a")]);
    assert_eq!(fs::read_to_string(&aa).unwrap(), "A");
    assert_eq!(fs::read_to_string(&aaa).unwrap(), "AA");
    engine.undo(&op.id, &noop).unwrap();
    let ids = entries
        .iter()
        .map(|entry| entry.id.clone())
        .collect::<Vec<_>>();
    let plan = engine.preview(ids.clone(), ids, vec![add("a")], 0).unwrap();
    fs::write(&aaa, "external").unwrap();
    let result = engine.execute(&plan.id, &noop).unwrap();
    assert_eq!(result.operation.count, 1);
    assert_eq!(fs::read_to_string(&a).unwrap(), "A");
    assert_eq!(fs::read_to_string(&aa).unwrap(), "AA");
    assert_eq!(fs::read_to_string(&aaa).unwrap(), "external");
    assert_eq!(fs::read_to_string(t.path().join("ab.txt")).unwrap(), "B");
}

#[test]
fn interrupted_undo_resumes_before_or_after_a_reverse_move() {
    for moved in [false, true] {
        let t = tempdir().unwrap();
        let original = t.path().join("a.txt");
        fs::write(&original, "content").unwrap();
        let recovery = t.path().join("rename-recovery.jsonl");
        let mut engine = Engine::open(&recovery);
        let entries = load(&mut engine, &original, false);
        let op = execute(&mut engine, &entries, vec![add("new_")]);
        engine.journal.start_undo(&op.id).unwrap();
        let (seq, step) = engine.journal.active_steps().next_back().unwrap();
        let step = step.clone();
        engine.journal.restore_intent(seq).unwrap();
        if moved {
            platform::rename_no_replace(Path::new(&step.to), Path::new(&step.from)).unwrap();
        }
        drop(engine);
        let mut engine = Engine::open(&recovery);
        assert_eq!(engine.journal.history()[0].status, "recoveryNeeded");
        assert_eq!(engine.undo(&op.id, &noop).unwrap().status, "undone");
        assert_eq!(fs::read_to_string(&original).unwrap(), "content");
        assert!(!t.path().join("new_a.txt").exists());
        assert!(!recovery.exists());
    }
}

#[test]
fn platform_never_overwrites_existing_target() {
    let t = tempdir().unwrap();
    let a = t.path().join("a");
    let b = t.path().join("b");
    fs::write(&a, "A").unwrap();
    fs::write(&b, "B").unwrap();
    assert!(platform::rename_no_replace(&a, &b).is_err());
    assert_eq!(fs::read_to_string(&b).unwrap(), "B");
}

#[test]
fn target_taken_during_batch_leaves_only_that_file_unchanged() {
    let t = tempdir().unwrap();
    let a = t.path().join("a.txt");
    let b = t.path().join("b.txt");
    fs::write(&a, "A").unwrap();
    fs::write(&b, "B").unwrap();
    let mut e = Engine::open(&t.path().join("rename-recovery.jsonl"));
    let entries = e
        .scan(
            vec![a.to_str().unwrap().into(), b.to_str().unwrap().into()],
            false,
            false,
            &noop,
        )
        .unwrap();
    let ids = entries.iter().map(|r| r.id.clone()).collect::<Vec<_>>();
    let p = e.preview(ids.clone(), ids, vec![add("new_")], 0).unwrap();
    let created = std::cell::Cell::new(false);
    let occupied = t.path().join("new_b.txt");
    let result = e.execute(&p.id, &|progress| {
        if progress.done == 1 && !created.replace(true) {
            fs::write(&occupied, "external").unwrap();
        }
    });
    let result = result.unwrap();
    assert_eq!(result.operation.count, 1);
    assert_eq!(
        result.paths,
        [t.path().join("new_a.txt"), b.clone()].map(|path| path.to_str().unwrap().to_owned())
    );
    assert!(!a.exists());
    assert_eq!(fs::read_to_string(t.path().join("new_a.txt")).unwrap(), "A");
    assert_eq!(fs::read_to_string(b).unwrap(), "B");
    assert_eq!(fs::read_to_string(occupied).unwrap(), "external");
    assert_eq!(e.journal.history()[0].status, "completed");
}

#[test]
fn three_way_cycle_and_hardlink_exchange_are_rejected_in_preview() {
    // 3-way cycle: abc.txt -> bca.txt -> cab.txt -> abc.txt
    let t = tempdir().unwrap();
    let names = ["abc.txt", "bca.txt", "cab.txt"];
    for (i, name) in names.iter().enumerate() {
        fs::write(t.path().join(name), format!("content-{i}")).unwrap();
    }
    let mut e = Engine::open(&t.path().join("rename-recovery.jsonl"));
    let entries = e
        .scan(
            names
                .iter()
                .map(|n| t.path().join(n).to_str().unwrap().into())
                .collect(),
            false,
            false,
            &noop,
        )
        .unwrap();
    let rotate_left_one = RenameRule {
        id: "rotate".into(),
        enabled: true,
        scope: "stem".into(),
        config: RuleConfig::Move {
            selection: Selection {
                mode: "range".into(),
                index: 1,
                length: 1,
                ..Default::default()
            },
            distance: 2,
            left: false,
        },
    };
    let ids: Vec<_> = entries.iter().map(|entry| entry.id.clone()).collect();
    let plan = e
        .preview(ids.clone(), ids, vec![rotate_left_one], 0)
        .unwrap();
    assert_eq!(plan.conflicts, 3);
    assert!(plan
        .rows
        .iter()
        .all(|row| row.error.as_deref() == Some("atomicRenameUnavailable")));
    assert!(e.execute(&plan.id, &noop).is_err());
    for (i, name) in names.iter().enumerate() {
        assert_eq!(
            fs::read_to_string(t.path().join(name)).unwrap(),
            format!("content-{i}")
        );
    }

    // 2-way hardlink swap: ab.txt <-> ba.txt pointing to the same inode/file ID
    let t2 = tempdir().unwrap();
    let a = t2.path().join("ab.txt");
    let b = t2.path().join("ba.txt");
    fs::write(&a, "shared-hardlink").unwrap();
    fs::hard_link(&a, &b).unwrap();
    let mut e2 = Engine::open(&t2.path().join("rename-recovery.jsonl"));
    let entries = e2
        .scan(
            vec![a.to_str().unwrap().into(), b.to_str().unwrap().into()],
            false,
            false,
            &noop,
        )
        .unwrap();
    let swap = RenameRule {
        id: "swap".into(),
        enabled: true,
        scope: "stem".into(),
        config: RuleConfig::Move {
            selection: Selection::default(),
            distance: 1,
            left: false,
        },
    };
    let ids: Vec<_> = entries.iter().map(|entry| entry.id.clone()).collect();
    let plan = e2.preview(ids.clone(), ids, vec![swap], 0).unwrap();
    assert_eq!(plan.conflicts, 2);
    assert!(plan
        .rows
        .iter()
        .all(|row| row.error.as_deref() == Some("atomicRenameUnavailable")));
    assert!(e2.execute(&plan.id, &noop).is_err());
    assert_eq!(fs::read_to_string(&a).unwrap(), "shared-hardlink");
    assert_eq!(fs::read_to_string(&b).unwrap(), "shared-hardlink");
}
