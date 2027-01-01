use chrono::{DateTime, Datelike, FixedOffset, Local, NaiveDateTime, TimeZone};
use lofty::{
    config::ParseOptions,
    file::{AudioFile, TaggedFileExt},
    probe::Probe,
    tag::{Accessor, ItemKey},
};
use nom_exif::{
    EntryValue, Exif, ExifDateTime, ExifTag, MediaKind, MediaParser, MediaSource, TrackInfoTag,
};
use std::path::Path;

#[derive(Debug, Clone, Default)]
pub struct MediaMetadata {
    pub taken: Option<DateTime<FixedOffset>>,
    pub camera: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub duration_secs: Option<u64>,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub genre: Option<String>,
    pub track: Option<u32>,
    pub disc: Option<u32>,
    pub release_year: Option<u32>,
}

pub fn format_duration(secs: u64) -> String {
    if secs < 3600 {
        format!("{:02}-{:02}", secs / 60, secs % 60)
    } else {
        format!(
            "{:02}-{:02}-{:02}",
            secs / 3600,
            (secs % 3600) / 60,
            secs % 60
        )
    }
}

fn non_empty(raw: Option<&str>) -> Option<String> {
    raw.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

fn combine_camera(make: Option<&str>, model: Option<&str>) -> Option<String> {
    let make = make.map(str::trim).filter(|s| !s.is_empty());
    let model = model.map(str::trim).filter(|s| !s.is_empty());
    match (make, model) {
        (Some(make), Some(model)) => {
            if model.len() >= make.len() && model[..make.len()].eq_ignore_ascii_case(make) {
                Some(model.to_owned())
            } else {
                Some(format!("{make} {model}"))
            }
        }
        (Some(make), None) => Some(make.to_owned()),
        (None, Some(model)) => Some(model.to_owned()),
        (None, None) => None,
    }
}

fn naive_to_local(naive: NaiveDateTime) -> Option<DateTime<FixedOffset>> {
    Local
        .from_local_datetime(&naive)
        .earliest()
        .or_else(|| Local.from_local_datetime(&naive).latest())
        .map(|dt| dt.fixed_offset())
}

fn exif_datetime_to_local(
    dt: ExifDateTime,
    video_track: bool,
    video_time_local: bool,
) -> Option<DateTime<FixedOffset>> {
    match dt {
        ExifDateTime::Aware(aware) => {
            if video_track && aware.year() <= 1904 {
                return None;
            }
            if video_track && video_time_local && aware.offset().local_minus_utc() == 0 {
                naive_to_local(aware.naive_utc())
            } else {
                Some(aware.with_timezone(&Local).fixed_offset())
            }
        }
        ExifDateTime::Naive(naive) => {
            if video_track && naive.year() <= 1904 {
                return None;
            }
            naive_to_local(naive)
        }
    }
}

fn entry_u32(value: Option<&EntryValue>) -> Option<u32> {
    value
        .and_then(EntryValue::try_as_integer)
        .and_then(|v| u32::try_from(v).ok())
        .filter(|&v| v > 0)
}

fn read_exif_or_track(
    path: &Path,
    video_time_local: bool,
    parser: &mut MediaParser,
    out: &mut MediaMetadata,
) {
    let Ok(ms) = MediaSource::open(path) else {
        return;
    };
    match ms.kind() {
        MediaKind::Image => {
            let Ok(iter) = parser.parse_exif(ms) else {
                return;
            };
            let exif: Exif = iter.into();
            out.taken = exif
                .get(ExifTag::DateTimeOriginal)
                .or_else(|| exif.get(ExifTag::CreateDate))
                .and_then(EntryValue::as_datetime)
                .and_then(|dt| exif_datetime_to_local(dt, false, false));
            out.camera = combine_camera(
                exif.get(ExifTag::Make).and_then(EntryValue::as_str),
                exif.get(ExifTag::Model).and_then(EntryValue::as_str),
            );
            out.width = entry_u32(
                exif.get(ExifTag::ExifImageWidth)
                    .or_else(|| exif.get(ExifTag::ImageWidth)),
            );
            out.height = entry_u32(
                exif.get(ExifTag::ExifImageHeight)
                    .or_else(|| exif.get(ExifTag::ImageHeight)),
            );
        }
        MediaKind::Track => {
            let Ok(track) = parser.parse_track(ms) else {
                return;
            };
            out.taken = track
                .get(TrackInfoTag::CreateDate)
                .and_then(EntryValue::as_datetime)
                .and_then(|dt| exif_datetime_to_local(dt, true, video_time_local));
            out.camera = combine_camera(
                track.get(TrackInfoTag::Make).and_then(EntryValue::as_str),
                track.get(TrackInfoTag::Model).and_then(EntryValue::as_str),
            );
            out.width = entry_u32(track.get(TrackInfoTag::Width));
            out.height = entry_u32(track.get(TrackInfoTag::Height));
            out.duration_secs = track
                .get(TrackInfoTag::DurationMs)
                .and_then(EntryValue::try_as_integer)
                .and_then(|ms| u64::try_from(ms).ok())
                .filter(|&ms| ms > 0)
                .map(|ms| ms / 1000);
        }
    }
}

fn parse_four_digit_year(raw: Option<&str>) -> Option<u32> {
    let s = raw?.trim();
    if s.len() < 4 || !s.as_bytes()[..4].iter().all(u8::is_ascii_digit) {
        return None;
    }
    s[..4].parse::<u32>().ok().filter(|&y| y > 0)
}

fn read_audio(path: &Path, out: &mut MediaMetadata) {
    let Ok(probe) = Probe::open(path) else {
        return;
    };
    let Ok(probe) = probe.guess_file_type() else {
        return;
    };
    let Ok(tagged_file) = probe
        .options(ParseOptions::new().read_cover_art(false))
        .read()
    else {
        return;
    };
    if out.duration_secs.is_none() {
        let secs = tagged_file.properties().duration().as_secs();
        if secs > 0 {
            out.duration_secs = Some(secs);
        }
    }
    let Some(tag) = tagged_file
        .primary_tag()
        .or_else(|| tagged_file.first_tag())
    else {
        return;
    };
    out.title = non_empty(tag.title().as_deref());
    out.artist = non_empty(tag.artist().as_deref());
    out.album = non_empty(tag.album().as_deref());
    out.album_artist = non_empty(tag.get_string(ItemKey::AlbumArtist));
    out.genre = non_empty(tag.genre().as_deref());
    out.track = tag.track().filter(|&n| n > 0);
    out.disc = tag.disk().filter(|&n| n > 0);
    out.release_year = tag
        .date()
        .map(|ts| u32::from(ts.year))
        .filter(|&y| y > 0)
        .or_else(|| parse_four_digit_year(tag.get_string(ItemKey::RecordingDate)))
        .or_else(|| parse_four_digit_year(tag.get_string(ItemKey::ReleaseDate)))
        .or_else(|| parse_four_digit_year(tag.get_string(ItemKey::OriginalReleaseDate)));
}

pub fn read_metadata(
    path: &Path,
    need_media: bool,
    need_audio: bool,
    video_time_local: bool,
    parser: &mut MediaParser,
) -> MediaMetadata {
    let mut out = MediaMetadata::default();
    if need_media {
        read_exif_or_track(path, video_time_local, parser, &mut out);
    }
    if need_audio {
        read_audio(path, &mut out);
    }
    out
}
