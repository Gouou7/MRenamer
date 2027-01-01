mod common;
use chrono::DateTime;
use renamer_lib::{
    engine::{calculate_with_context, Engine},
    model::*,
    template::*,
};
use std::{collections::HashMap, fs, path::Path};

fn snapshot(time: &str) -> TemplateSnapshot {
    TemplateSnapshot {
        now: DateTime::parse_from_rfc3339(time).unwrap(),
        files: HashMap::new(),
        media: HashMap::new(),
    }
}
fn entry(name: &str) -> FileEntry {
    FileEntry {
        id: name.into(),
        path: Path::new("root")
            .join("data/work/archive/projects/photos")
            .join(name)
            .to_str()
            .unwrap()
            .into(),
        name: name.into(),
        kind: "file".into(),
        fingerprint: None,
        error: None,
    }
}
fn add(text: &str) -> RenameRule {
    RenameRule {
        id: "template".into(),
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
fn render(
    input: &str,
    entry: &FileEntry,
    current_name: &str,
    snapshot: &TemplateSnapshot,
) -> Result<String> {
    Template::parse(input)?
        .expand(&Context {
            entry,
            current_name,
            snapshot,
        })
        .map(|v| v.render(None))
}

#[test]
fn catalog_and_parser_cover_every_variable_and_escape_once() {
    let e = entry("report.tar.gz");
    let mut context = snapshot("2000-01-02T03:04:05+08:00");
    context.files.insert(
        e.id.clone(),
        FileTimes {
            created: Some(context.now),
            modified: Some(context.now),
        },
    );
    context.media.insert(
        e.id.clone(),
        renamer_lib::media::MediaMetadata {
            taken: Some(context.now),
            camera: Some("Apple iPhone 15 Pro".into()),
            width: Some(4032),
            height: Some(3024),
            duration_secs: Some(225),
            title: Some("Yesterday".into()),
            artist: Some("The Beatles".into()),
            album: Some("Help!".into()),
            album_artist: Some("The Beatles".into()),
            genre: Some("Rock".into()),
            track: Some(3),
            disc: Some(1),
            release_year: Some(1965),
        },
    );
    assert_eq!(variables().len(), 30);
    let mut unique = std::collections::HashSet::new();
    for variable in variables() {
        assert!(unique.insert(variable.name.to_lowercase()));
        assert!(!render(
            &format!("<{}>", variable.name.to_lowercase()),
            &e,
            "CURRENT.TXT",
            &context
        )
        .unwrap()
        .is_empty());
    }
    assert_eq!(
        render("<dAtE><TIME>_<<Date>>_<<<<", &e, "CURRENT.TXT", &context).unwrap(),
        "2000-01-0203-04-05_<Date>_<<"
    );
    assert_eq!(
        render("<DateTime>_<Year><Month><Day>", &e, "", &context).unwrap(),
        "2000-01-02_03-04-05_20000102"
    );
    let mut named = entry("<Date>$1.txt");
    named.kind = "directory".into();
    assert_eq!(
        render("<Name>", &named, "", &context).unwrap(),
        "<Date>$1.txt"
    );
    for value in ["<", ">", "<Date", "<Date<Time>>", "<>", "<Date Time>"] {
        assert_eq!(
            Template::parse(value).unwrap_err().detail,
            "templateSyntax",
            "{value}"
        );
    }
    let error = Template::parse("<NotAVariable>").unwrap_err();
    assert_eq!(error.detail, "unknownVariable");
    assert_eq!(error.params.unwrap()["variable"], "NotAVariable");
}

#[test]
fn names_have_original_and_per_rule_current_values_across_scopes() {
    let e = entry("photo.tar.jpg");
    let context = snapshot("2000-01-01T00:00:00+08:00");
    let upper = RenameRule {
        id: "upper".into(),
        enabled: true,
        scope: "full".into(),
        config: RuleConfig::Case {
            mode: "upper".into(),
            delimiters: "".into(),
        },
    };
    let replace = RenameRule {
        id: "replace".into(),
        enabled: true,
        scope: "full".into(),
        config: RuleConfig::Replace {
            find: "^.*$".into(),
            replacement: "<Name>_<CName>_<Stem>_<CStem>_<Ext>_<CExt>".into(),
            regex: true,
            sensitive: true,
            occurrence: 0,
        },
    };
    let plan = calculate_with_context(
        &[e.clone()],
        std::slice::from_ref(&e.id),
        &[upper, replace],
        1,
        &context,
    )
    .unwrap();
    assert_eq!(
        plan.rows[0].new_name,
        "photo.tar.jpg_PHOTO.TAR.JPG_photo.tar_PHOTO.TAR_jpg_JPG"
    );
    let mut rule = add("<CName>_<CName>_");
    rule.scope = "extension".into();
    let plan = calculate_with_context(
        &[e.clone()],
        std::slice::from_ref(&e.id),
        &[rule],
        1,
        &context,
    )
    .unwrap();
    assert_eq!(
        plan.rows[0].new_name,
        "photo.tar.photo.tar.jpg_photo.tar.jpg_jpg"
    );
    for (name, stem, ext) in [
        (".env", ".env", ""),
        ("plain", "plain", ""),
        ("a.tar.gz", "a.tar", "gz"),
        ("name.", "name", ""),
    ] {
        let e = entry(name);
        assert_eq!(
            render("<Stem>_<Ext>", &e, name, &context).unwrap(),
            format!("{stem}_{ext}")
        );
    }
    let mut dir = entry("folder.with.dot");
    dir.kind = "directory".into();
    assert_eq!(
        render("<Stem>_<Ext>_<CStem>_<CExt>", &dir, "current.dir", &context).unwrap(),
        "folder.with.dot__current.dir_"
    );
}

#[test]
fn parents_come_from_original_path_and_root_is_not_a_directory_name() {
    let e = entry("image.png");
    let context = snapshot("2000-01-01T00:00:00+08:00");
    assert_eq!(
        render(
            "<ParentDir>_<ParentDir2>_<ParentDir3>_<ParentDir4>_<ParentDir5>",
            &e,
            "",
            &context
        )
        .unwrap(),
        "photos_projects_archive_work_data"
    );
    let mut root = entry("a");
    root.path = if cfg!(windows) {
        "C:\\a".into()
    } else {
        "/a".into()
    };
    let error = render("<ParentDir>", &root, "", &context).unwrap_err();
    assert_eq!(error.code, "variableUnavailable");
    assert_eq!(error.params.unwrap()["reason"], "parentMissing");
}

#[test]
fn missing_file_times_are_row_errors_only_when_used_and_selected() {
    let entries = [entry("missing.txt"), entry("present.txt")];
    let mut context = snapshot("2000-01-01T00:00:00+08:00");
    context.files.insert(
        entries[1].id.clone(),
        FileTimes {
            created: Some(context.now),
            modified: Some(context.now),
        },
    );
    let ids = entries.iter().map(|e| e.id.clone()).collect::<Vec<_>>();
    let mut after = add("after_");
    after.id = "after".into();
    let plan = calculate_with_context(&entries, &ids, &[add("<CreatedDate>_"), after], 0, &context)
        .unwrap();
    assert_eq!(plan.conflicts, 1);
    assert_eq!(plan.rows[0].new_name, "missing.txt");
    assert_eq!(
        plan.rows[0].error_params.as_ref().unwrap()["variable"],
        "CreatedDate"
    );
    assert_eq!(plan.rows[1].new_name, "after_2000-01-01_present.txt");
    let plan =
        calculate_with_context(&entries, &ids[1..], &[add("<CreatedDate>_")], 0, &context).unwrap();
    assert_eq!(plan.conflicts, 0);
    assert!(plan.rows[0].error.is_none());
    let mut directory = entry("folder");
    directory.kind = "directory".into();
    let mut rule = add("<CreatedDate>");
    rule.scope = "extension".into();
    let plan = calculate_with_context(&[directory.clone()], &[directory.id], &[rule], 0, &context)
        .unwrap();
    assert_eq!(plan.conflicts, 0);
}

#[test]
fn variables_expand_before_padding_and_regex_values_stay_literal() {
    let mut e = entry("a");
    e.kind = "directory".into();
    let context = snapshot("2000-01-01T00:00:00+08:00");
    let mut rule = add("<CName>");
    if let RuleConfig::Add { pad, width, .. } = &mut rule.config {
        *pad = true;
        *width = 4;
    }
    let plan = calculate_with_context(&[e.clone()], &[e.id], &[rule], 0, &context).unwrap();
    assert_eq!(plan.rows[0].new_name, "aaaa");
    let mut e = entry("$1$tag.txt");
    e.kind = "directory".into();
    let rule = RenameRule {
        id: "replace".into(),
        enabled: true,
        scope: "full".into(),
        config: RuleConfig::Replace {
            find: "(.*)".into(),
            replacement: "${1}_<Name>_$$".into(),
            regex: true,
            sensitive: true,
            occurrence: 1,
        },
    };
    let plan = calculate_with_context(&[e.clone()], &[e.id], &[rule], 0, &context).unwrap();
    assert_eq!(plan.rows[0].new_name, "$1$tag.txt_$1$tag.txt_$");
    let e = entry("abc.txt");
    let rule = RenameRule {
        id: "find".into(),
        enabled: true,
        scope: "stem".into(),
        config: RuleConfig::Replace {
            find: "<Date>".into(),
            replacement: "_".into(),
            regex: false,
            sensitive: true,
            occurrence: 0,
        },
    };
    let plan = calculate_with_context(&[e.clone()], &[e.id], &[rule], 0, &context).unwrap();
    assert_eq!(plan.rows[0].new_name, "abc.txt");
}

#[test]
fn dates_are_one_snapshot_and_new_previews_get_a_new_snapshot() {
    let entries = [entry("a.txt"), entry("b.txt")];
    let ids = entries.iter().map(|e| e.id.clone()).collect::<Vec<_>>();
    let rules = [add("<Date>_<Time>_")];
    let before = snapshot("2000-12-31T23:59:59+08:00");
    let after = snapshot("2001-01-01T00:00:00+08:00");
    let plan = calculate_with_context(&entries, &ids, &rules, 0, &before).unwrap();
    assert_eq!(plan.rows[0].new_name, "2000-12-31_23-59-59_a.txt");
    assert_eq!(plan.rows[1].new_name, "2000-12-31_23-59-59_b.txt");
    let new_plan = calculate_with_context(&entries, &ids, &rules, 1, &after).unwrap();
    assert_eq!(new_plan.rows[0].new_name, "2001-01-01_00-00-00_a.txt");
    let rechecked = calculate_with_context(&entries, &ids, &rules, 0, &before).unwrap();
    assert_eq!(plan.rows[0].new_name, rechecked.rows[0].new_name);
}

#[test]
fn filesystem_preview_matches_execution_and_undo() {
    let temp = common::tempdir().unwrap();
    let folder = temp.path().join("parent");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("a.txt"), "payload").unwrap();
    let recovery = temp.path().join("rename-recovery.jsonl");
    let mut engine = Engine::open(&recovery);
    let entries = engine
        .scan(vec![folder.to_str().unwrap().into()], true, true, &|_| {})
        .unwrap();
    let ids = entries.iter().map(|e| e.id.clone()).collect::<Vec<_>>();
    let plan = engine
        .preview(ids.clone(), ids, vec![add("<Time>_<ParentDir>_")], 0)
        .unwrap();
    assert_eq!(plan.conflicts, 0);
    let file = plan.rows.iter().find(|r| r.kind == "file").unwrap().clone();
    assert!(file.new_name.ends_with("_parent_a.txt"));
    // Actual execution crosses a whole-second boundary, but retains the previewed time.
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let op = engine.execute(&plan.id, &|_| {}).unwrap().operation;
    assert_eq!(fs::read_to_string(&file.target_path).unwrap(), "payload");
    engine.undo(&op.id, &|_| {}).unwrap();
    assert_eq!(fs::read_to_string(folder.join("a.txt")).unwrap(), "payload");
}

#[test]
fn file_metadata_variables_are_read_without_fallback() {
    let temp = common::tempdir().unwrap();
    let file = temp.path().join("a.txt");
    fs::write(&file, "payload").unwrap();
    let mut engine = Engine::open(&temp.path().join("rename-recovery.jsonl"));
    let entries = engine
        .scan(vec![file.to_str().unwrap().into()], false, false, &|_| {})
        .unwrap();
    let ids = entries.iter().map(|e| e.id.clone()).collect::<Vec<_>>();
    let expected = chrono::DateTime::<chrono::Local>::from(
        fs::symlink_metadata(&file).unwrap().modified().unwrap(),
    )
    .format("%Y-%m-%d_%H-%M-%S")
    .to_string();
    let plan = engine
        .preview(ids.clone(), ids, vec![add("<ModifiedDateTime>_")], 0)
        .unwrap();
    assert_eq!(plan.rows[0].new_name, format!("{expected}_a.txt"));
    assert_eq!(plan.conflicts, 0);
}

#[test]
fn variable_names_keep_conflict_and_identity_checks_when_some_files_fail() {
    let temp = common::tempdir().unwrap();
    let a = temp.path().join("a.txt");
    let b = temp.path().join("b.txt");
    fs::write(&a, "A").unwrap();
    fs::write(&b, "B").unwrap();
    let mut engine = Engine::open(&temp.path().join("rename-recovery.jsonl"));
    let entries = engine
        .scan(
            vec![a.to_str().unwrap().into(), b.to_str().unwrap().into()],
            false,
            false,
            &|_| {},
        )
        .unwrap();
    let ids = entries.iter().map(|e| e.id.clone()).collect::<Vec<_>>();
    let plan = engine
        .preview(ids.clone(), ids.clone(), vec![add("<Date>_")], 0)
        .unwrap();
    let occupied = plan
        .rows
        .iter()
        .find(|row| row.original_name == "b.txt")
        .unwrap()
        .target_path
        .clone();
    let created = std::cell::Cell::new(false);
    let result = engine
        .execute(&plan.id, &|progress| {
            if progress.done == 1 && !created.replace(true) {
                fs::write(&occupied, "external").unwrap();
            }
        })
        .unwrap();
    assert_eq!(result.operation.count, 1);
    engine.undo(&result.operation.id, &|_| {}).unwrap();
    assert_eq!(fs::read_to_string(&a).unwrap(), "A");
    assert_eq!(fs::read_to_string(&b).unwrap(), "B");
    assert_eq!(fs::read_to_string(&occupied).unwrap(), "external");
    let plan = engine
        .preview(ids.clone(), ids.clone(), vec![add("<Date>_")], 1)
        .unwrap();
    assert_eq!(plan.conflicts, 1);
    assert_eq!(
        engine.execute(&plan.id, &|_| {}).unwrap_err().code,
        "conflicts"
    );
    let plan = engine
        .preview(ids.clone(), ids, vec![add("<Time>_")], 2)
        .unwrap();
    fs::write(&a, "changed").unwrap();
    assert_eq!(
        engine.execute(&plan.id, &|_| {}).unwrap_err().code,
        "stalePlan"
    );
    assert_eq!(fs::read_to_string(&a).unwrap(), "changed");
}

#[test]
fn ten_thousand_variable_names_share_one_time_snapshot() {
    let temp = common::tempdir().unwrap();
    let entries = (0..10000)
        .map(|i| {
            let mut entry = entry(&format!("image{i}.png"));
            entry.path = temp.path().join(&entry.name).to_str().unwrap().into();
            entry
        })
        .collect::<Vec<_>>();
    let ids = entries.iter().map(|e| e.id.clone()).collect::<Vec<_>>();
    let context = snapshot("2000-01-01T12:34:56+08:00");
    let started = std::time::Instant::now();
    let plan =
        calculate_with_context(&entries, &ids, &[add("<DateTime>_<Ext>_")], 0, &context).unwrap();
    assert_eq!(plan.changes, 10000);
    assert_eq!(plan.conflicts, 0);
    assert_eq!(
        plan.rows[9999].new_name,
        "2000-01-01_12-34-56_png_image9999.png"
    );
    println!("10000-row template preview: {:?}", started.elapsed());
}

#[test]
fn variables_json_matches_rust_catalog() {
    let json_text = include_str!("../../src/lib/variables.json");
    let from_json: serde_json::Value = serde_json::from_str(json_text).unwrap();
    let from_rust = serde_json::to_value(variables()).unwrap();
    assert_eq!(from_json, from_rust);
}

#[test]
fn legacy_aliases_expand_identically_and_stay_hidden() {
    let names: std::collections::HashSet<_> =
        variables().iter().map(|v| v.name.to_lowercase()).collect();
    let e = entry("image.png");
    let mut ctx = snapshot("2024-07-15T09:05:07+08:00");
    ctx.files.insert(
        e.id.clone(),
        FileTimes {
            created: Some(ctx.now),
            modified: Some(ctx.now),
        },
    );
    for (alias, canonical) in [
        ("ParentDir", "Parent:1"),
        ("ParentDir2", "Parent:2"),
        ("ParentDir3", "Parent:3"),
        ("ParentDir4", "Parent:4"),
        ("ParentDir5", "Parent:5"),
        ("CreatedDate", "Created:YYYY-MM-DD"),
        ("CreatedTime", "Created:HH-mm-ss"),
        ("CreatedDateTime", "Created:YYYY-MM-DD_HH-mm-ss"),
        ("ModifiedDate", "Modified:YYYY-MM-DD"),
        ("ModifiedTime", "Modified:HH-mm-ss"),
        ("ModifiedDateTime", "Modified:YYYY-MM-DD_HH-mm-ss"),
    ] {
        assert!(
            !names.contains(&alias.to_lowercase()),
            "{alias} should stay hidden"
        );
        assert_eq!(
            render(&format!("<{alias}>"), &e, "", &ctx).unwrap(),
            render(&format!("<{canonical}>"), &e, "", &ctx).unwrap(),
            "{alias}"
        );
        // Legacy aliases reject extra params.
        assert_eq!(
            Template::parse(&format!("<{alias}:2>")).unwrap_err().detail,
            "invalidVariableParam"
        );
    }
}

#[test]
fn parameterized_variables_date_tokens_and_utf16_error_spans() {
    let e = entry("clip.mp4");
    let mut ctx = snapshot("2026-01-05T09:03:07+08:00");
    ctx.files.insert(
        e.id.clone(),
        FileTimes {
            created: Some(ctx.now),
            modified: Some(ctx.now),
        },
    );
    ctx.media.insert(
        e.id.clone(),
        renamer_lib::media::MediaMetadata {
            track: Some(7),
            disc: Some(2),
            ..Default::default()
        },
    );
    assert_eq!(
        render("<Now:YYYYMMDD_HHmmss>", &e, "", &ctx).unwrap(),
        "20260105_090307"
    );
    assert_eq!(
        render("<Now:YY年M月D日 H点m分s秒>", &e, "", &ctx).unwrap(),
        "26年1月5日 9点3分7秒"
    );
    // Colon in date format is sanitized for filename safety.
    assert_eq!(
        render("<Now:YYYY-MM-DD HH:mm>", &e, "", &ctx).unwrap(),
        "2026-01-05 09_03"
    );
    assert_eq!(render("<Parent:2>", &e, "", &ctx).unwrap(), "projects");
    assert_eq!(
        render("<Track:3>_<Disc:2>", &e, "", &ctx).unwrap(),
        "007_02"
    );
    assert_eq!(render("<Track>_<Disc>", &e, "", &ctx).unwrap(), "07_2");

    // Invalid params
    for bad in [
        "<Date:YYYY>",
        "<Now:>",
        "<Now:xyz>",
        "<Parent:0>",
        "<Parent:65>",
        "<Parent:abc>",
        "<Track:0>",
        "<Track:17>",
    ] {
        assert_eq!(
            Template::parse(bad).unwrap_err().detail,
            "invalidVariableParam",
            "{bad}"
        );
    }

    // UTF-16 span check with surrogate pair emoji prefix (len_utf16 == 2).
    let input = "😀_<Unknown>";
    let err = Template::parse(input).unwrap_err();
    let params = err.params.unwrap();
    assert_eq!(err.detail, "unknownVariable");
    assert_eq!(params["variable"], "Unknown");
    assert_eq!(params["start"], "3");
    assert_eq!(params["end"], "12");
}

#[test]
fn metadata_sanitization_replaces_illegal_filename_characters() {
    assert_eq!(
        sanitize_filename_fragment("  AC/DC: Live?*\"<>|\\..  "),
        "AC_DC_ Live_______"
    );
    let e = entry("song.flac");
    let mut ctx = snapshot("2026-01-01T00:00:00+08:00");
    ctx.media.insert(
        e.id.clone(),
        renamer_lib::media::MediaMetadata {
            artist: Some("AC/DC".into()),
            title: Some("   /...  ".into()),
            camera: Some("///".into()),
            ..Default::default()
        },
    );
    assert_eq!(render("<Artist>", &e, "", &ctx).unwrap(), "AC_DC");
    // Only illegal chars turned into '_' stays non-empty; whitespace-only becomes unavailable.
    ctx.media.get_mut(&e.id).unwrap().camera = Some("   ...".into());
    assert_eq!(
        render("<Camera>", &e, "", &ctx).unwrap_err().code,
        "variableUnavailable"
    );
}

#[test]
fn validate_template_returns_utf16_tokens_and_errors() {
    let valid = validate_template("😀_<<_<Date>_<Modified:YYYYMMDD>");
    assert!(valid.valid);
    assert!(valid.error.is_none());
    assert_eq!(
        valid.tokens,
        vec![
            TemplateToken {
                start: 3,
                end: 5,
                kind: "escape".into()
            },
            TemplateToken {
                start: 6,
                end: 12,
                kind: "variable".into()
            },
            TemplateToken {
                start: 13,
                end: 32,
                kind: "variable".into()
            },
        ]
    );

    let unknown = validate_template("😀_<TYPO>_<Date>");
    assert!(!unknown.valid);
    let err = unknown.error.unwrap();
    assert_eq!(err.detail, "unknownVariable");
    assert_eq!(err.params.unwrap()["start"], "3");
    assert_eq!(unknown.tokens.len(), 2);
    assert_eq!(unknown.tokens[0].kind, "error");
    assert_eq!(unknown.tokens[1].kind, "variable");

    let bad_param = validate_template("<Parent:0>");
    assert!(!bad_param.valid);
    assert_eq!(bad_param.error.unwrap().detail, "invalidVariableParam");
    assert_eq!(bad_param.tokens[0].kind, "error");

    let unclosed = validate_template("a_<Date");
    assert!(!unclosed.valid);
    assert_eq!(unclosed.error.unwrap().detail, "templateSyntax");
    assert_eq!(unclosed.tokens[0].start, 2);
    assert_eq!(unclosed.tokens[0].end, 7);

    let stray = validate_template("a>b");
    assert!(!stray.valid);
    assert_eq!(stray.tokens[0].kind, "error");
    assert_eq!(stray.tokens[0].start, 1);
    assert_eq!(stray.tokens[0].end, 2);
}
