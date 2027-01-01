use std::cell::RefCell;

#[derive(Debug)]
struct SimulatedCrash(&'static str);

enum Mode {
    Idle,
    Record(Vec<&'static str>),
    CrashAt {
        target: usize,
        count: usize,
        fired: Option<&'static str>,
    },
}

thread_local! {
    static MODE: RefCell<Mode> = const { RefCell::new(Mode::Idle) };
}

pub(crate) fn hit(name: &'static str) {
    let crash = MODE.with(|cell| {
        let mut mode = cell.borrow_mut();
        match &mut *mode {
            Mode::Idle => false,
            Mode::Record(hits) => {
                hits.push(name);
                false
            }
            Mode::CrashAt {
                target,
                count,
                fired,
            } => {
                let current = *count;
                *count += 1;
                if current == *target {
                    *fired = Some(name);
                    true
                } else {
                    false
                }
            }
        }
    });
    if crash {
        std::panic::panic_any(SimulatedCrash(name));
    }
}

fn record<R>(f: impl FnOnce() -> R) -> (R, Vec<&'static str>) {
    MODE.with(|cell| *cell.borrow_mut() = Mode::Record(Vec::new()));
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
    let hits = MODE.with(
        |cell| match std::mem::replace(&mut *cell.borrow_mut(), Mode::Idle) {
            Mode::Record(hits) => hits,
            _ => Vec::new(),
        },
    );
    match result {
        Ok(value) => (value, hits),
        Err(payload) => std::panic::resume_unwind(payload),
    }
}

fn run_crashing_at<R>(target: usize, f: impl FnOnce() -> R) -> Option<&'static str> {
    MODE.with(|cell| {
        *cell.borrow_mut() = Mode::CrashAt {
            target,
            count: 0,
            fired: None,
        };
    });
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
    let fired = MODE.with(
        |cell| match std::mem::replace(&mut *cell.borrow_mut(), Mode::Idle) {
            Mode::CrashAt { fired, .. } => fired,
            _ => None,
        },
    );
    match result {
        Ok(_) => None,
        Err(payload) => {
            if let Some(crash) = payload.downcast_ref::<SimulatedCrash>() {
                Some(crash.0)
            } else {
                let _ = fired;
                std::panic::resume_unwind(payload);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{engine::Engine, model::*};
    use std::{
        collections::BTreeMap,
        fs,
        io::Write,
        path::{Path, PathBuf},
    };

    fn noop(_: Progress) {}

    fn add_rule(text: &str) -> RenameRule {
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

    #[derive(Clone)]
    struct Scenario {
        name: &'static str,
        build: fn(&Path) -> (Vec<String>, Vec<String>, Vec<RenameRule>),
    }

    fn build_nested(root: &Path) -> (Vec<String>, Vec<String>, Vec<RenameRule>) {
        let dir = root.join("dir");
        fs::create_dir_all(dir.join("sub")).unwrap();
        fs::write(dir.join("sub/file.txt"), b"nested-payload").unwrap();
        fs::write(dir.join("keep.txt"), b"keep-payload").unwrap();
        let mut engine = Engine::open(&root.join("tmp-recovery.jsonl"));
        let entries = engine
            .scan(vec![dir.to_str().unwrap().into()], true, true, &noop)
            .unwrap();
        let ids: Vec<_> = entries.iter().map(|e| e.id.clone()).collect();
        let selected: Vec<_> = entries
            .iter()
            .filter(|e| e.name != "keep.txt")
            .map(|e| e.id.clone())
            .collect();
        (ids, selected, vec![add_rule("new_")])
    }

    fn build_dependency_chain(root: &Path) -> (Vec<String>, Vec<String>, Vec<RenameRule>) {
        fs::write(root.join("a.txt"), b"chain-a").unwrap();
        fs::write(root.join("aa.txt"), b"chain-aa").unwrap();
        fs::write(root.join("b.txt"), b"chain-b").unwrap();
        let paths: Vec<String> = ["a.txt", "aa.txt", "b.txt"]
            .into_iter()
            .map(|name| root.join(name).to_str().unwrap().into())
            .collect();
        (paths.clone(), paths, vec![add_rule("a")])
    }

    fn build_case_only(root: &Path) -> (Vec<String>, Vec<String>, Vec<RenameRule>) {
        fs::write(root.join("case.txt"), b"case-payload").unwrap();
        let path = root.join("case.txt").to_str().unwrap().to_string();
        let rule = RenameRule {
            id: "case".into(),
            enabled: true,
            scope: "stem".into(),
            config: RuleConfig::Case {
                mode: "upper".into(),
                delimiters: " ".into(),
            },
        };
        (vec![path.clone()], vec![path], vec![rule])
    }

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    fn build_exchange(root: &Path) -> (Vec<String>, Vec<String>, Vec<RenameRule>) {
        fs::write(root.join("ab.txt"), b"swap-a").unwrap();
        fs::write(root.join("ba.txt"), b"swap-b").unwrap();
        let paths: Vec<String> = ["ab.txt", "ba.txt"]
            .into_iter()
            .map(|name| root.join(name).to_str().unwrap().into())
            .collect();
        let rule = RenameRule {
            id: "move".into(),
            enabled: true,
            scope: "stem".into(),
            config: RuleConfig::Move {
                selection: Selection::default(),
                distance: 1,
                left: false,
            },
        };
        (paths.clone(), paths, vec![rule])
    }

    fn scenarios() -> Vec<Scenario> {
        let mut list = vec![
            Scenario {
                name: "nested",
                build: build_nested,
            },
            Scenario {
                name: "dependency_chain",
                build: build_dependency_chain,
            },
            Scenario {
                name: "case_only",
                build: build_case_only,
            },
        ];
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        list.push(Scenario {
            name: "exchange",
            build: build_exchange,
        });
        list
    }

    /// Capture every directory and file under `work`, preserving exact filename casing.
    fn snapshot_tree(work: &Path) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
        let mut map = BTreeMap::new();
        fn walk(root: &Path, dir: &Path, map: &mut BTreeMap<PathBuf, Option<Vec<u8>>>) {
            for entry in fs::read_dir(dir).unwrap() {
                let entry = entry.unwrap();
                let path = entry.path();
                let rel = path.strip_prefix(root).unwrap().to_path_buf();
                let meta = fs::symlink_metadata(&path).unwrap();
                if meta.is_dir() {
                    map.insert(rel, None);
                    walk(root, &path, map);
                } else {
                    map.insert(rel, Some(fs::read(&path).unwrap()));
                }
            }
        }
        walk(work, work, &mut map);
        map
    }

    fn payloads_multiset(snapshot: &BTreeMap<PathBuf, Option<Vec<u8>>>) -> Vec<Vec<u8>> {
        let mut payloads: Vec<_> = snapshot.values().filter_map(Clone::clone).collect();
        payloads.sort();
        payloads
    }

    fn setup(
        scenario: &Scenario,
    ) -> (
        tempfile::TempDir,
        PathBuf,
        PathBuf,
        Vec<String>,
        Vec<String>,
        Vec<RenameRule>,
    ) {
        let temp =
            tempfile::tempdir_in(dunce::canonicalize(std::env::temp_dir()).unwrap()).unwrap();
        let work = temp.path().join("work");
        fs::create_dir(&work).unwrap();
        let recovery = temp.path().join("rename-recovery.jsonl");
        let (scan_paths, selected, rules) = (scenario.build)(&work);
        (temp, work, recovery, scan_paths, selected, rules)
    }

    fn prepare_engine(
        recovery: &Path,
        work: &Path,
        rules: &[RenameRule],
        selected_names_or_ids: &[String],
    ) -> (Engine, RenamePlan) {
        let mut engine = Engine::open(recovery);
        let entries = engine
            .scan(vec![work.to_str().unwrap().into()], true, true, &noop)
            .unwrap();
        let ids: Vec<_> = entries
            .iter()
            .filter(|e| e.path != work.to_str().unwrap())
            .map(|e| e.id.clone())
            .collect();
        let selected: Vec<_> = entries
            .iter()
            .filter(|e| e.path != work.to_str().unwrap() && selected_names_or_ids.contains(&e.id))
            .map(|e| e.id.clone())
            .collect();
        let plan = engine.preview(ids, selected, rules.to_vec(), 1).unwrap();
        assert_eq!(plan.conflicts, 0, "{:?}", plan);
        (engine, plan)
    }

    fn expected_after_execute(
        original: &BTreeMap<PathBuf, Option<Vec<u8>>>,
        plan: &RenamePlan,
        work: &Path,
    ) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
        let mut expected = BTreeMap::new();
        let mapping: BTreeMap<PathBuf, PathBuf> = plan
            .rows
            .iter()
            .map(|row| {
                (
                    Path::new(&row.original_path)
                        .strip_prefix(work)
                        .unwrap()
                        .to_path_buf(),
                    Path::new(&row.target_path)
                        .strip_prefix(work)
                        .unwrap()
                        .to_path_buf(),
                )
            })
            .collect();
        for (rel, data) in original {
            let new_rel = mapping.get(rel).cloned().unwrap_or_else(|| {
                let mut cur = PathBuf::new();
                let mut out = PathBuf::new();
                for comp in rel.components() {
                    cur.push(comp);
                    if let Some(mapped) = mapping.get(&cur) {
                        out = mapped.clone();
                    } else {
                        out.push(comp);
                    }
                }
                out
            });
            expected.insert(new_rel, data.clone());
        }
        expected
    }

    #[test]
    fn forward_crash_at_every_fault_point_recovers_cleanly() {
        for scenario in scenarios() {
            for trailing_garbage in [false, true] {
                let (_temp, work, recovery, _scan, selected, rules) = setup(&scenario);
                let original = snapshot_tree(&work);
                let expected_payloads = payloads_multiset(&original);
                let (mut engine, plan) = prepare_engine(&recovery, &work, &rules, &selected);
                let target_tree = expected_after_execute(&original, &plan, &work);
                let (result, hits) = record(|| engine.execute(&plan.id, &noop));
                assert!(result.is_ok(), "{}", scenario.name);
                assert!(!hits.is_empty(), "{}", scenario.name);
                assert_eq!(snapshot_tree(&work), target_tree, "{}", scenario.name);
                drop(engine);

                for idx in 0..hits.len() {
                    let (_temp, work, recovery, _scan, selected, rules) = setup(&scenario);
                    let original = snapshot_tree(&work);
                    let (mut engine, plan) = prepare_engine(&recovery, &work, &rules, &selected);
                    let fired = run_crashing_at(idx, || engine.execute(&plan.id, &noop));
                    assert_eq!(
                        fired,
                        Some(hits[idx]),
                        "scenario={} idx={idx}",
                        scenario.name
                    );
                    drop(engine);

                    // Payload conservation right after simulated power loss.
                    assert_eq!(
                        payloads_multiset(&snapshot_tree(&work)),
                        expected_payloads,
                        "payload lost after crash: scenario={} fault={}({idx})",
                        scenario.name,
                        hits[idx]
                    );

                    if trailing_garbage && recovery.exists() {
                        fs::OpenOptions::new()
                            .append(true)
                            .open(&recovery)
                            .unwrap()
                            .write_all(b"{\"event\":\"applied\"")
                            .unwrap();
                    }

                    let mut reopened = Engine::open(&recovery);
                    assert!(
                        reopened.journal.issue().is_none(),
                        "{:?}",
                        reopened.journal.issue()
                    );
                    let finished = hits[idx] == "journal.before_remove_finished"
                        || (hits[idx] == "journal.after_append"
                            && hits.get(idx + 1) == Some(&"journal.before_remove_finished"));
                    if finished {
                        assert!(reopened.journal.history().is_empty());
                        assert!(!recovery.exists());
                        assert_eq!(
                            snapshot_tree(&work),
                            target_tree,
                            "scenario={} fault={}",
                            scenario.name,
                            hits[idx]
                        );
                    } else {
                        let history = reopened.journal.history();
                        assert_eq!(
                            history.len(),
                            1,
                            "scenario={} fault={}",
                            scenario.name,
                            hits[idx]
                        );
                        assert_eq!(history[0].status, "recoveryNeeded");
                        let op_id = history[0].id.clone();
                        let undone = reopened.undo(&op_id, &noop).unwrap();
                        assert_eq!(undone.status, "rolledBack");
                        assert!(!recovery.exists());
                        assert_eq!(
                            snapshot_tree(&work),
                            original,
                            "scenario={} fault={}({idx}) trailing={trailing_garbage}",
                            scenario.name,
                            hits[idx]
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn reentrant_double_crash_during_recovery_completes_without_data_loss() {
        for scenario in scenarios() {
            let (_temp, work, recovery, _scan, selected, rules) = setup(&scenario);
            let (mut engine, plan) = prepare_engine(&recovery, &work, &rules, &selected);
            let (_, forward_hits) = record(|| engine.execute(&plan.id, &noop).unwrap());

            let candidate_indices: Vec<usize> = [
                forward_hits
                    .iter()
                    .position(|&h| h == "move_step.after_prepare"),
                forward_hits
                    .iter()
                    .position(|&h| h == "move_step.after_fs_move"),
                forward_hits
                    .iter()
                    .rposition(|&h| h == "move_step.after_applied"),
            ]
            .into_iter()
            .flatten()
            .collect();

            for forward_idx in candidate_indices {
                // Probe how many fault points the recovery run visits.
                let (recovery_hits, _) = {
                    let (_temp, work, recovery, _scan, selected, rules) = setup(&scenario);
                    let (mut engine, plan) = prepare_engine(&recovery, &work, &rules, &selected);
                    assert!(
                        run_crashing_at(forward_idx, || engine.execute(&plan.id, &noop)).is_some()
                    );
                    drop(engine);
                    let mut reopened = Engine::open(&recovery);
                    let op_id = reopened.journal.history()[0].id.clone();
                    let (res, hits) = record(|| reopened.undo(&op_id, &noop));
                    assert!(res.is_ok());
                    (hits, ())
                };

                for rec_idx in 0..recovery_hits.len() {
                    let (_temp, work, recovery, _scan, selected, rules) = setup(&scenario);
                    let original = snapshot_tree(&work);
                    let (mut engine, plan) = prepare_engine(&recovery, &work, &rules, &selected);
                    assert!(
                        run_crashing_at(forward_idx, || engine.execute(&plan.id, &noop)).is_some()
                    );
                    drop(engine);

                    let mut reopened = Engine::open(&recovery);
                    let op_id = reopened.journal.history()[0].id.clone();
                    let rec_fault =
                        run_crashing_at(rec_idx, || reopened.undo(&op_id, &noop)).unwrap();
                    drop(reopened);

                    let mut final_engine = Engine::open(&recovery);
                    assert!(final_engine.journal.issue().is_none());
                    let finished = rec_fault == "journal.before_remove_finished"
                        || (rec_fault == "journal.after_append"
                            && recovery_hits.get(rec_idx + 1)
                                == Some(&"journal.before_remove_finished"));
                    if finished {
                        assert!(!recovery.exists());
                        assert!(final_engine.journal.history().is_empty());
                    } else {
                        let history = final_engine.journal.history();
                        assert_eq!(history[0].status, "recoveryNeeded");
                        let undone = final_engine.undo(&op_id, &noop).unwrap();
                        assert_eq!(undone.status, "rolledBack");
                        assert!(!recovery.exists());
                    }
                    assert_eq!(
                        snapshot_tree(&work),
                        original,
                        "scenario={} fwd={forward_idx} rec={rec_idx}({rec_fault})",
                        scenario.name
                    );
                }
            }
        }
    }

    #[test]
    fn interrupted_normal_undo_at_every_fault_point_restores_original_tree() {
        for scenario in scenarios() {
            let undo_hits = {
                let (_temp, work, recovery, _scan, selected, rules) = setup(&scenario);
                let (mut engine, plan) = prepare_engine(&recovery, &work, &rules, &selected);
                let op = engine.execute(&plan.id, &noop).unwrap().operation;
                let (res, hits) = record(|| engine.undo(&op.id, &noop));
                assert!(res.is_ok());
                hits
            };
            assert!(!undo_hits.is_empty(), "{}", scenario.name);

            for undo_idx in 0..undo_hits.len() {
                let (_temp, work, recovery, _scan, selected, rules) = setup(&scenario);
                let original = snapshot_tree(&work);
                let (mut engine, plan) = prepare_engine(&recovery, &work, &rules, &selected);
                let op = engine.execute(&plan.id, &noop).unwrap().operation;
                let fault = run_crashing_at(undo_idx, || engine.undo(&op.id, &noop)).unwrap();
                drop(engine);

                let mut reopened = Engine::open(&recovery);
                assert!(reopened.journal.issue().is_none());
                let finished = fault == "journal.before_remove_finished"
                    || (fault == "journal.after_append"
                        && undo_hits.get(undo_idx + 1) == Some(&"journal.before_remove_finished"));
                if finished {
                    assert!(!recovery.exists());
                    assert!(reopened.journal.history().is_empty());
                } else {
                    let history = reopened.journal.history();
                    assert_eq!(history.len(), 1);
                    assert_eq!(history[0].status, "recoveryNeeded");
                    let finished = reopened.undo(&op.id, &noop).unwrap();
                    assert_eq!(finished.status, "undone");
                    assert!(!recovery.exists());
                }
                assert_eq!(
                    snapshot_tree(&work),
                    original,
                    "scenario={} undo_idx={undo_idx} fault={fault}",
                    scenario.name
                );
            }
        }
    }
}
