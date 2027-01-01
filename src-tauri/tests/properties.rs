mod common;

use proptest::prelude::*;
use renamer_lib::{
    engine::Engine,
    model::*,
    platform, rules,
    template::{Context, Template, TemplateSnapshot},
};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};
use unicode_segmentation::UnicodeSegmentation;

fn noop(_: Progress) {}

fn arb_unicode_name() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        "[a-zA-Z0-9._ -]{1,4}",
        prop::sample::select(vec![
            "中",
            "文",
            "e\u{0301}",
            "👨\u{200d}👩\u{200d}👧\u{200d}👦",
            "👍🏽",
            "a.b",
            ".hidden",
            "$1",
            "$$",
            "<Date>",
            "<>",
            " ",
            "..",
            "αβ",
        ])
        .prop_map(String::from),
    ];
    prop::collection::vec(piece, 0..=5).prop_map(|parts| parts.concat())
}

fn arb_position() -> impl Strategy<Value = Position> {
    (
        prop::sample::select(vec!["prefix", "suffix", "index", "before", "after"]),
        0usize..=6,
        any::<bool>(),
        prop::sample::select(vec!["", "_", ".", "e\u{0301}", "a", "中"]),
        0usize..=3,
    )
        .prop_map(|(mode, index, from_end, marker, occurrence)| Position {
            mode: mode.into(),
            index,
            from_end,
            marker: marker.into(),
            occurrence,
        })
}

fn arb_selection() -> impl Strategy<Value = Selection> {
    (
        prop::sample::select(vec!["range", "literal", "before", "after", "between"]),
        0usize..=5,
        0usize..=5,
        any::<bool>(),
        prop::sample::select(vec!["", "_", ".", "[", "a", "中"]),
        prop::sample::select(vec!["", "]", "_", ".", "b", "文"]),
        0usize..=3,
        any::<bool>(),
    )
        .prop_map(
            |(mode, index, length, from_end, marker, right, occurrence, include)| Selection {
                mode: mode.into(),
                index,
                length,
                from_end,
                marker: marker.into(),
                right: right.into(),
                occurrence,
                include,
            },
        )
}

fn arb_rule_config() -> impl Strategy<Value = RuleConfig> {
    prop_oneof![
        (
            arb_unicode_name(),
            any::<bool>(),
            0usize..=8,
            arb_position()
        )
            .prop_map(|(text, pad, width, position)| RuleConfig::Add {
                text,
                pad,
                width,
                position,
            }),
        (
            prop::sample::select(vec!["", "a", "([a-z]+)", "\\d+", "e\u{0301}", "_", "(?=a)"]),
            prop::sample::select(vec!["", "X", "$1", "${1}_<Stem>", "<<>>", "中"]),
            any::<bool>(),
            any::<bool>(),
            0usize..=3,
        )
            .prop_map(|(find, replacement, regex, sensitive, occurrence)| {
                RuleConfig::Replace {
                    find: find.into(),
                    replacement: replacement.into(),
                    regex,
                    sensitive,
                    occurrence,
                }
            }),
        (
            prop::sample::select(vec!["selection", "text", "category", "clear"]),
            any::<bool>(),
            arb_selection(),
            prop::sample::select(vec!["", "a", "_", "e\u{0301}"]),
            prop::sample::select(vec![
                "digits",
                "letters",
                "whitespace",
                "symbols",
                "punctuation",
                "invalid",
            ]),
        )
            .prop_map(
                |(mode, keep, selection, text, category)| RuleConfig::Remove {
                    mode: mode.into(),
                    keep,
                    selection,
                    text: text.into(),
                    category: category.into(),
                }
            ),
        (
            prop::sample::select(vec![
                NumberStyle::Numeric,
                NumberStyle::Upper,
                NumberStyle::Lower,
            ]),
            -3i64..=30,
            0u64..=5,
            0usize..=4,
            prop::sample::select(vec!["", "0", "_", "甲"]),
            any::<bool>(),
            arb_position(),
        )
            .prop_map(
                |(style, start, step, width, fill, per_directory, position)| {
                    RuleConfig::Number {
                        style,
                        start,
                        step,
                        width,
                        fill: fill.into(),
                        per_directory,
                        position,
                    }
                }
            ),
        (arb_selection(), 0usize..=8, any::<bool>()).prop_map(|(selection, distance, left)| {
            RuleConfig::Move {
                selection,
                distance,
                left,
            }
        }),
        (
            prop::sample::select(vec!["upper", "lower", "title", "sentence", "invert", "bad"]),
            prop::sample::select(vec!["", " _-", "."]),
        )
            .prop_map(|(mode, delimiters)| RuleConfig::Case {
                mode: mode.into(),
                delimiters: delimiters.into(),
            }),
    ]
}

fn arb_rule(id: String) -> impl Strategy<Value = RenameRule> {
    (
        any::<bool>(),
        prop::sample::select(vec!["full", "stem", "extension"]),
        arb_rule_config(),
    )
        .prop_map(move |(enabled, scope, config)| RenameRule {
            id: id.clone(),
            enabled,
            scope: scope.into(),
            config,
        })
}

fn split_scope(name: &str, directory: bool, scope: &str) -> (String, String, String) {
    match scope {
        "full" => (String::new(), name.to_string(), String::new()),
        "stem" => match name.rfind('.').filter(|&i| !directory && i > 0) {
            Some(i) => (String::new(), name[..i].to_string(), name[i..].to_string()),
            None => (String::new(), name.to_string(), String::new()),
        },
        "extension" => match name.rfind('.').filter(|&i| !directory && i > 0) {
            Some(i) => (
                name[..=i].to_string(),
                name[i + 1..].to_string(),
                String::new(),
            ),
            None => (name.to_string(), String::new(), String::new()),
        },
        _ => (String::new(), name.to_string(), String::new()),
    }
}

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

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    #[test]
    fn arbitrary_templates_never_panic_and_escaped_literals_roundtrip(input in ".*") {
        match Template::parse(&input) {
            Ok(_) => {}
            Err(error) => prop_assert_eq!(error.code, "invalidRule"),
        }

        let escaped = input.replace('<', "<<").replace('>', ">>");
        let parsed = Template::parse(&escaped).expect("escaped literals must parse");
        let entry = FileEntry {
            id: "id".into(),
            path: if cfg!(windows) { r"C:\parent\file.txt".into() } else { "/parent/file.txt".into() },
            name: "file.txt".into(),
            kind: "file".into(),
            fingerprint: None,
            error: None,
        };
        let snapshot = TemplateSnapshot::default();
        let expanded = parsed.expand(&Context {
            entry: &entry,
            current_name: "file.txt",
            snapshot: &snapshot,
        }).expect("literal templates must expand");
        prop_assert_eq!(&expanded.render(None), &input);

        // With regex capture expansion, literal '$' must also roundtrip when doubled.
        let regex_escaped = input
            .replace('$', "$$")
            .replace('<', "<<")
            .replace('>', ">>");
        let regex = regex::Regex::new("^(.*)$").unwrap();
        let captures = regex.captures("captured").unwrap();
        let expanded = Template::parse(&regex_escaped)
            .unwrap()
            .expand(&Context {
                entry: &entry,
                current_name: "file.txt",
                snapshot: &snapshot,
            })
            .unwrap();
        prop_assert_eq!(&expanded.render(Some(&captures)), &input);
    }

    #[test]
    fn rules_preserve_unicode_and_grapheme_invariants(
        name in arb_unicode_name(),
        directory in any::<bool>(),
        rule in arb_rule("r0".into()),
    ) {
        if rules::validate(&rule).is_err() {
            return Ok(());
        }
        let compiled = match rules::compile(std::slice::from_ref(&rule)) {
            Ok(compiled) => compiled,
            Err(error) => {
                prop_assert!(
                    error.code == "invalidRule" || error.code == "invalidRegex",
                    "unexpected compile error: {:?}",
                    error
                );
                return Ok(());
            }
        };
        let expansion = compiled[0]
            .template
            .as_ref()
            .map(|t| {
                let entry = FileEntry {
                    id: "id".into(),
                    path: if cfg!(windows) { r"C:\parent\a.txt".into() } else { "/parent/a.txt".into() },
                    name: name.clone(),
                    kind: if directory { "directory".into() } else { "file".into() },
                    fingerprint: None,
                    error: None,
                };
                t.expand(&Context {
                    entry: &entry,
                    current_name: &name,
                    snapshot: &TemplateSnapshot::default(),
                })
            })
            .transpose();

        if let Ok(expansion) = expansion {
            let output = match compiled[0].apply(&name, directory, 0, expansion.as_ref()) {
                Ok(output) => output,
                Err(error) => {
                    prop_assert_eq!(error.code, "invalidRule");
                    return Ok(());
                }
            };
            if matches!(rule.config, RuleConfig::Move { .. }) && rule.enabled {
                let (pre_in, seg_in, suf_in) = split_scope(&name, directory, &rule.scope);
                let expected_len = pre_in.len() + seg_in.len() + suf_in.len();
                prop_assert_eq!(expected_len, name.len());
                prop_assert!(output.starts_with(&pre_in));
                prop_assert!(output.ends_with(&suf_in));
                let seg_out = &output[pre_in.len()..output.len() - suf_in.len()];
                let mut before: Vec<&str> = seg_in.graphemes(true).collect();
                let mut after: Vec<&str> = seg_out.graphemes(true).collect();
                before.sort_unstable();
                after.sort_unstable();
                prop_assert_eq!(before, after);
            }
        }
    }
}

fn arb_batch_rules() -> impl Strategy<Value = Vec<RenameRule>> {
    prop::collection::vec(
        (
            prop::sample::select(vec!["full", "stem", "extension"]),
            prop_oneof![
                prop::sample::select(vec!["a", "new_", "A", "1_"]).prop_map(|text| {
                    RuleConfig::Add {
                        text: text.into(),
                        pad: false,
                        width: 4,
                        position: Position {
                            mode: "prefix".into(),
                            ..Default::default()
                        },
                    }
                }),
                prop::sample::select(vec!["a", "b", "_"]).prop_map(|find| RuleConfig::Replace {
                    find: find.into(),
                    replacement: "x".into(),
                    regex: false,
                    sensitive: true,
                    occurrence: 0,
                }),
                (
                    prop::sample::select(vec![
                        NumberStyle::Numeric,
                        NumberStyle::Upper,
                        NumberStyle::Lower,
                    ]),
                    1i64..=3,
                    1u64..=2,
                    any::<bool>(),
                )
                    .prop_map(|(style, start, step, per_directory)| {
                        RuleConfig::Number {
                            style,
                            start,
                            step,
                            width: 2,
                            fill: "0".into(),
                            per_directory,
                            position: Position {
                                mode: "prefix".into(),
                                ..Default::default()
                            },
                        }
                    }),
                prop::sample::select(vec!["upper", "lower"]).prop_map(|mode| RuleConfig::Case {
                    mode: mode.into(),
                    delimiters: " ".into(),
                }),
                (1usize..=2, any::<bool>()).prop_map(|(distance, left)| RuleConfig::Move {
                    selection: Selection {
                        mode: "range".into(),
                        index: 1,
                        length: 1,
                        ..Default::default()
                    },
                    distance,
                    left,
                }),
            ],
        ),
        1..=3,
    )
    .prop_map(|items| {
        items
            .into_iter()
            .enumerate()
            .map(|(i, (scope, config))| RenameRule {
                id: format!("r{i}"),
                enabled: true,
                scope: scope.into(),
                config,
            })
            .collect()
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn random_batches_uphold_plan_safety_and_lossless_undo(
        selected_mask in prop::collection::vec(any::<bool>(), 2..=6),
        include_dir in any::<bool>(),
        rules in arb_batch_rules(),
    ) {
        let temp = common::tempdir().unwrap();
        let work = temp.path().join("work");
        fs::create_dir(&work).unwrap();
        let recovery = temp.path().join("rename-recovery.jsonl");

        let candidates = ["a.txt", "aa.txt", "ab.txt", "ba.txt", "b.txt", "Case.txt"];
        let mut payloads_by_orig: HashMap<PathBuf, Vec<u8>> = HashMap::new();
        for (i, &name) in candidates.iter().take(selected_mask.len()).enumerate() {
            let p = work.join(name);
            let data = format!("payload-{i}-{name}").into_bytes();
            fs::write(&p, &data).unwrap();
            payloads_by_orig.insert(p, data);
        }
        if include_dir {
            let sub = work.join("sub");
            fs::create_dir(&sub).unwrap();
            let child = sub.join("a.txt");
            let data = b"payload-sub-a".to_vec();
            fs::write(&child, &data).unwrap();
            payloads_by_orig.insert(child, data);
        }

        let original = snapshot_tree(&work);
        let mut engine = Engine::open(&recovery);
        let entries = engine
            .scan(vec![work.to_str().unwrap().into()], true, true, &noop)
            .unwrap();
        let items: Vec<_> = entries
            .into_iter()
            .filter(|e| Path::new(&e.path) != work)
            .collect();
        let ids: Vec<_> = items.iter().map(|e| e.id.clone()).collect();
        let selected: Vec<_> = items
            .iter()
            .enumerate()
            .filter(|(idx, _)| selected_mask.get(*idx).copied().unwrap_or(true))
            .map(|(_, e)| e.id.clone())
            .collect();

        let plan = engine.preview(ids, selected, rules, 1).unwrap();
        if plan.conflicts == 0 {
            let case_sens = platform::case_sensitivity(&work).unwrap_or(!cfg!(any(windows, target_os = "macos")));
            let norm = |p: &Path| {
                let s = p.to_string_lossy().into_owned();
                if case_sens { s } else { s.to_lowercase() }
            };
            let mut target_locals = HashSet::new();
            let unselected_locals: HashSet<String> = plan
                .rows
                .iter()
                .filter(|r| !r.selected)
                .map(|r| norm(Path::new(&r.original_path)))
                .collect();
            for row in plan.rows.iter().filter(|r| r.selected) {
                prop_assert!(platform::valid_name(&row.new_name));
                let local = Path::new(&row.original_path).with_file_name(&row.new_name);
                let key = norm(&local);
                prop_assert!(target_locals.insert(key.clone()), "duplicate target: {}", local.display());
                if row.original_name != row.new_name {
                    prop_assert!(
                        !unselected_locals.contains(&key),
                        "selected target overwrites unselected entry: {}",
                        local.display()
                    );
                }
            }

            if plan.changes > 0 {
                let exec = engine.execute(&plan.id, &noop).unwrap();
                for row in plan.rows.iter().filter(|r| r.kind == "file") {
                    let orig_data = &payloads_by_orig[Path::new(&row.original_path)];
                    prop_assert_eq!(&fs::read(&row.target_path).unwrap(), orig_data);
                }
                let undone = engine.undo(&exec.operation.id, &noop).unwrap();
                prop_assert_eq!(undone.status, "undone");
                prop_assert!(!recovery.exists());
                prop_assert_eq!(snapshot_tree(&work), original);
            }
        }
    }
}
