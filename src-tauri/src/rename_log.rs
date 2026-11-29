use crate::{model::*, platform, storage::PathChange};
use chrono::{DateTime, Local, Months, SecondsFormat, TimeDelta, Utc};
use serde::Serialize;
use std::{
    fs::{self, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};

pub const RETENTION_KEY: &str = "renamer.logRetention";
pub const LOG_FILE: &str = "renamed.log";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Retention {
    Day,
    #[default]
    Week,
    ThirtyDays,
    ThreeMonths,
    Year,
    Forever,
    Off,
}

impl Retention {
    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "1d" => Self::Day,
            "7d" => Self::Week,
            "30d" => Self::ThirtyDays,
            "3mo" => Self::ThreeMonths,
            "1y" => Self::Year,
            "forever" => Self::Forever,
            "off" => Self::Off,
            _ => return None,
        })
    }

    fn cutoff(self, now: DateTime<Utc>) -> Option<DateTime<Utc>> {
        match self {
            Self::Day => now.checked_sub_signed(TimeDelta::days(1)),
            Self::Week => now.checked_sub_signed(TimeDelta::days(7)),
            Self::ThirtyDays => now.checked_sub_signed(TimeDelta::days(30)),
            Self::ThreeMonths => now.checked_sub_months(Months::new(3)),
            Self::Year => now.checked_sub_months(Months::new(12)),
            Self::Forever | Self::Off => None,
        }
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogStatus {
    pub available: bool,
    pub issue: Option<AppError>,
}

pub struct RenameLog {
    path: PathBuf,
    // Wait for the native configuration before reading or modifying the log.
    retention: Option<Retention>,
    write_issue: Option<AppError>,
    cleanup_issue: Option<AppError>,
}

impl RenameLog {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            retention: None,
            write_issue: None,
            cleanup_issue: None,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn error(&self, code: &str, detail: impl std::fmt::Display) -> AppError {
        AppError::new(code, format!("{}: {detail}", self.path.display()))
    }

    pub fn status(&self) -> LogStatus {
        let exists = platform::regular_file_exists(&self.path);
        LogStatus {
            available: matches!(exists, Ok(true)),
            issue: self
                .cleanup_issue
                .clone()
                .or_else(|| self.write_issue.clone())
                .or_else(|| exists.err().map(|e| self.error("renameLogRead", e.detail))),
        }
    }

    pub fn set_retention(&mut self, retention: Retention, now: DateTime<Utc>) {
        if self.retention != Some(retention) {
            self.retention = Some(retention);
            if retention == Retention::Off {
                self.write_issue = None;
            }
            self.cleanup(now);
        }
    }

    pub fn cleanup(&mut self, now: DateTime<Utc>) {
        self.cleanup_issue = self
            .prune(now)
            .err()
            .map(|e| self.error("renameLogCleanup", e.detail));
    }

    fn prune(&self, now: DateTime<Utc>) -> Result<()> {
        let Some(retention) = self.retention else {
            return Ok(());
        };
        if retention == Retention::Forever || !platform::regular_file_exists(&self.path)? {
            return Ok(());
        }
        if retention == Retention::Off {
            return fs::remove_file(&self.path)
                .or_else(ignore_missing)
                .map_err(Into::into);
        }
        let Some(cutoff) = retention.cutoff(now) else {
            return Ok(());
        };
        let bytes = fs::read(&self.path)?;
        let mut kept = Vec::with_capacity(bytes.len());
        for line in bytes.split_inclusive(|&byte| byte == b'\n') {
            let timestamp = line
                .split(|&byte| byte == b' ')
                .next()
                .and_then(|value| std::str::from_utf8(value).ok())
                .and_then(|value| DateTime::parse_from_rfc3339(value).ok());
            if timestamp.is_none_or(|time| time > cutoff) {
                kept.extend_from_slice(line);
            }
        }
        if kept.is_empty() {
            fs::remove_file(&self.path).or_else(ignore_missing)?;
        } else if kept.len() != bytes.len() {
            platform::write_atomic(&self.path, &kept, true)?;
        }
        Ok(())
    }

    pub fn record(&mut self, created: DateTime<Local>, undo: bool, changes: &[PathChange]) {
        if self.retention == Some(Retention::Off) || changes.is_empty() {
            return;
        }
        if self.retention.is_none() {
            self.write_issue = Some(self.error("renameLogWrite", "settings are unavailable"));
            return;
        }
        self.write_issue = self
            .append(created, undo, changes)
            .err()
            .map(|e| self.error("renameLogWrite", e.detail));
    }

    fn append(&self, created: DateTime<Local>, undo: bool, changes: &[PathChange]) -> Result<()> {
        platform::regular_file_exists(&self.path)?;
        fs::create_dir_all(
            self.path
                .parent()
                .ok_or_else(|| self.error("renameLogWrite", "missing parent"))?,
        )?;
        let timestamp = created.to_rfc3339_opts(SecondsFormat::Secs, false);
        let action = if undo { "UNDO" } else { "RENAME" };
        let mut bytes = Vec::new();
        for change in changes {
            let (from, to) = if undo {
                (&change.to, &change.from)
            } else {
                (&change.from, &change.to)
            };
            let quote = |path: &str| {
                serde_json::to_string(path).map_err(|e| self.error("renameLogWrite", e))
            };
            writeln!(
                bytes,
                "{timestamp} {action} {} -> {}",
                quote(from)?,
                quote(to)?
            )?;
        }
        let mut file = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .truncate(false)
            .open(&self.path)?;
        let original_len = file.metadata()?.len();
        if original_len > 0 {
            // Keep subsequent records on a separate line if a previous write was interrupted.
            file.seek(SeekFrom::End(-1))?;
            let mut last = [0u8; 1];
            file.read_exact(&mut last)?;
            if last[0] != b'\n' {
                bytes.insert(0, b'\n');
            }
        }
        if let Err(error) = file.write_all(&bytes).and_then(|()| file.sync_all()) {
            let _ = file.set_len(original_len).and_then(|()| file.sync_all());
            return Err(error.into());
        }
        Ok(())
    }
}

fn ignore_missing(error: std::io::Error) -> std::io::Result<()> {
    if error.kind() == std::io::ErrorKind::NotFound {
        Ok(())
    } else {
        Err(error)
    }
}
