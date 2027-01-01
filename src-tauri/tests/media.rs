mod common;

use chrono::{DateTime, Local};
use renamer_lib::{
    engine::Engine,
    media::{format_duration, read_metadata},
    model::*,
};
use std::{fs, path::PathBuf};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/media")
        .join(name)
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

fn noop(_: Progress) {}

#[test]
fn photo_exif_and_missing_exif_fixtures() {
    let mut parser = nom_exif::MediaParser::new();
    let meta = read_metadata(&fixture("photo.jpg"), true, false, false, &mut parser);
    let expected = DateTime::parse_from_rfc3339("2024-07-15T14:30:45+08:00")
        .unwrap()
        .with_timezone(&Local)
        .fixed_offset();
    assert_eq!(meta.taken, Some(expected));
    assert_eq!(meta.camera.as_deref(), Some("Apple iPhone 15 Pro"));
    assert_eq!(meta.width, Some(4032));
    assert_eq!(meta.height, Some(3024));

    let empty = read_metadata(
        &fixture("photo_no_exif.jpg"),
        true,
        false,
        false,
        &mut parser,
    );
    assert!(empty.taken.is_none());
    assert!(empty.camera.is_none());
    assert!(empty.width.is_none());
    assert!(empty.height.is_none());
}

#[test]
fn video_mp4_mov_and_zero_epoch_fixtures() {
    let mut parser = nom_exif::MediaParser::new();

    // MP4 mvhd UTC vs local reinterpretation
    let utc_meta = read_metadata(&fixture("video.mp4"), true, false, false, &mut parser);
    let expected_utc = DateTime::parse_from_rfc3339("2024-07-15T12:30:45+00:00")
        .unwrap()
        .with_timezone(&Local)
        .fixed_offset();
    assert_eq!(utc_meta.taken, Some(expected_utc));
    assert_eq!(utc_meta.duration_secs, Some(125));
    assert_eq!(format_duration(125), "02-05");
    assert_eq!(utc_meta.width, Some(1920));
    assert_eq!(utc_meta.height, Some(1080));

    let local_meta = read_metadata(&fixture("video.mp4"), true, false, true, &mut parser);
    assert_eq!(
        local_meta
            .taken
            .unwrap()
            .format("%Y-%m-%d %H:%M:%S")
            .to_string(),
        "2024-07-15 12:30:45"
    );

    // mvhd creation_time == 0 must be ignored
    let zero = read_metadata(
        &fixture("video_zero_time.mp4"),
        true,
        false,
        false,
        &mut parser,
    );
    assert!(zero.taken.is_none());
    assert_eq!(zero.duration_secs, Some(12));
    assert_eq!(zero.width, Some(1280));
    assert_eq!(zero.height, Some(720));

    // MOV QuickTime creationdate carries explicit timezone, unaffected by video_time_local
    let expected_mov = DateTime::parse_from_rfc3339("2024-07-15T14:30:45+08:00")
        .unwrap()
        .with_timezone(&Local)
        .fixed_offset();
    for local_flag in [false, true] {
        let mov = read_metadata(&fixture("video.mov"), true, false, local_flag, &mut parser);
        assert_eq!(mov.taken, Some(expected_mov));
        assert_eq!(mov.camera.as_deref(), Some("Apple iPhone 15 Pro"));
        assert_eq!(mov.width, Some(3840));
        assert_eq!(mov.height, Some(2160));
        assert_eq!(mov.duration_secs, Some(3661));
        assert_eq!(format_duration(3661), "01-01-01");
    }
}

#[test]
fn audio_mp3_flac_and_corrupt_files() {
    let mut parser = nom_exif::MediaParser::new();

    let mp3 = read_metadata(&fixture("audio.mp3"), false, true, false, &mut parser);
    assert_eq!(mp3.title.as_deref(), Some("Yesterday"));
    assert_eq!(mp3.artist.as_deref(), Some("The Beatles"));
    assert_eq!(mp3.album.as_deref(), Some("Help!"));
    assert_eq!(mp3.album_artist.as_deref(), Some("The Beatles"));
    assert_eq!(mp3.genre.as_deref(), Some("Rock"));
    assert_eq!(mp3.track, Some(3));
    assert_eq!(mp3.disc, Some(1));
    assert_eq!(mp3.release_year, Some(1965));
    assert!(mp3.duration_secs.is_some_and(|s| s >= 1));

    let flac = read_metadata(&fixture("audio.flac"), false, true, false, &mut parser);
    assert_eq!(flac.title.as_deref(), Some("Live: Rock/Roll?"));
    assert_eq!(flac.artist.as_deref(), Some("AC/DC"));
    assert_eq!(flac.album.as_deref(), Some("Highway*Test"));
    assert_eq!(flac.album_artist.as_deref(), Some("AC/DC"));
    assert_eq!(flac.genre.as_deref(), Some("Rock|Blues"));
    assert_eq!(flac.track, Some(7));
    assert_eq!(flac.disc, Some(2));
    assert_eq!(flac.release_year, Some(1979));
    assert_eq!(flac.duration_secs, Some(225));
    assert_eq!(format_duration(225), "03-45");

    for corrupt in ["corrupt.jpg", "corrupt.mp4", "corrupt.mp3"] {
        let meta = read_metadata(&fixture(corrupt), true, true, false, &mut parser);
        assert!(meta.taken.is_none(), "{corrupt}");
        assert!(meta.title.is_none(), "{corrupt}");
    }
}

#[test]
fn taken_or_modified_notice_and_end_to_end_rename_and_undo() {
    let temp = common::tempdir().unwrap();
    let photo = temp.path().join("photo.jpg");
    let no_exif = temp.path().join("photo_no_exif.jpg");
    let song = temp.path().join("audio.mp3");
    let flac = temp.path().join("audio.flac");
    fs::copy(fixture("photo.jpg"), &photo).unwrap();
    fs::copy(fixture("photo_no_exif.jpg"), &no_exif).unwrap();
    fs::copy(fixture("audio.mp3"), &song).unwrap();
    fs::copy(fixture("audio.flac"), &flac).unwrap();

    let recovery = temp.path().join("rename-recovery.jsonl");
    let mut engine = Engine::open(&recovery);

    // 1. TakenOrModified notice on missing EXIF
    let entries = engine
        .scan(
            vec![
                photo.to_str().unwrap().into(),
                no_exif.to_str().unwrap().into(),
            ],
            false,
            false,
            &noop,
        )
        .unwrap();
    let ids: Vec<_> = entries.iter().map(|e| e.id.clone()).collect();
    let plan = engine
        .preview(
            ids.clone(),
            ids,
            vec![add("<TakenOrModified:YYYYMMDD>_")],
            1,
        )
        .unwrap();
    assert_eq!(plan.conflicts, 0);
    let photo_row = plan
        .rows
        .iter()
        .find(|r| r.original_name == "photo.jpg")
        .unwrap();
    let fallback_row = plan
        .rows
        .iter()
        .find(|r| r.original_name == "photo_no_exif.jpg")
        .unwrap();
    assert!(photo_row.notice.is_none());
    assert!(photo_row.new_name.starts_with("20240715_"));
    assert_eq!(
        fallback_row.notice.as_deref(),
        Some("takenFallbackModified")
    );

    // 2. End-to-end rename + undo with photo metadata
    let p_id = vec![photo.to_str().unwrap().to_string()];
    let plan = engine
        .preview(
            p_id.clone(),
            p_id,
            vec![add("<Taken:YYYYMMDD>_<Camera>_")],
            2,
        )
        .unwrap();
    assert_eq!(plan.conflicts, 0);
    let target = temp.path().join("20240715_Apple iPhone 15 Pro_photo.jpg");
    assert_eq!(plan.rows[0].target_path, target.to_str().unwrap());
    let op = engine.execute(&plan.id, &noop).unwrap().operation;
    assert!(target.exists());
    assert!(!photo.exists());
    engine.undo(&op.id, &noop).unwrap();
    assert!(photo.exists());
    assert!(!target.exists());

    // 3. End-to-end rename + undo with audio metadata (including sanitization)
    let songs = engine
        .scan(
            vec![song.to_str().unwrap().into(), flac.to_str().unwrap().into()],
            false,
            false,
            &noop,
        )
        .unwrap();
    let ids: Vec<_> = songs.iter().map(|e| e.id.clone()).collect();
    let clear = RenameRule {
        id: "clear".into(),
        enabled: true,
        scope: "stem".into(),
        config: RuleConfig::Remove {
            mode: "clear".into(),
            keep: false,
            selection: Default::default(),
            text: String::new(),
            category: "digits".into(),
        },
    };
    let plan = engine
        .preview(
            ids.clone(),
            ids,
            vec![clear, add("<Track:2>_<Artist>_<Title>")],
            3,
        )
        .unwrap();
    assert_eq!(plan.conflicts, 0);
    let mp3_row = plan
        .rows
        .iter()
        .find(|r| r.original_name == "audio.mp3")
        .unwrap();
    let flac_row = plan
        .rows
        .iter()
        .find(|r| r.original_name == "audio.flac")
        .unwrap();
    assert_eq!(mp3_row.new_name, "03_The Beatles_Yesterday.mp3");
    assert_eq!(flac_row.new_name, "07_AC_DC_Live_ Rock_Roll_.flac");
    let op = engine.execute(&plan.id, &noop).unwrap().operation;
    assert!(temp.path().join("03_The Beatles_Yesterday.mp3").exists());
    assert!(temp.path().join("07_AC_DC_Live_ Rock_Roll_.flac").exists());
    engine.undo(&op.id, &noop).unwrap();
    assert!(song.exists());
    assert!(flac.exists());
}
