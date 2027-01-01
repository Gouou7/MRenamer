use crate::template::{self, FileTimes, TemplateSnapshot};
use crate::{
    model::*,
    platform, rules,
    storage::{Journal, Outcome, PathChange, Step, StepState},
};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::{Path, PathBuf},
};
use uuid::Uuid;

#[derive(Debug, serde::Serialize)]
pub struct ExecutionResult {
    pub operation: HistoryEntry,
    pub paths: Vec<String>,
}

enum RenameStep {
    Move(usize, Option<usize>),
    Exchange(usize, usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct MetadataStamp {
    size: u64,
    modified: Option<std::time::SystemTime>,
    #[cfg(windows)]
    attributes: u32,
    #[cfg(windows)]
    creation_time: u64,
    #[cfg(windows)]
    last_write_time: u64,
}

impl MetadataStamp {
    fn from_metadata(m: &std::fs::Metadata) -> Self {
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            Self {
                size: m.len(),
                modified: m.modified().ok(),
                attributes: m.file_attributes(),
                creation_time: m.creation_time(),
                last_write_time: m.last_write_time(),
            }
        }
        #[cfg(not(windows))]
        Self {
            size: m.len(),
            modified: m.modified().ok(),
        }
    }
}

pub struct Engine {
    pub entries: HashMap<String, FileEntry>,
    stamps: HashMap<String, (MetadataStamp, Fingerprint)>,
    media_cache: HashMap<String, (Fingerprint, bool, bool, bool, crate::media::MediaMetadata)>,
    video_time_local: bool,
    plan: Option<(StoredPlan, Vec<RenameStep>)>,
    pub journal: Journal,
}
impl Engine {
    pub fn open(recovery_path: &Path) -> Self {
        Self {
            entries: HashMap::new(),
            stamps: HashMap::new(),
            media_cache: HashMap::new(),
            video_time_local: false,
            plan: None,
            journal: Journal::open(recovery_path),
        }
    }

    pub fn set_video_time_local(&mut self, value: bool) {
        self.video_time_local = value;
    }
    pub fn scan(
        &mut self,
        paths: Vec<String>,
        contents: bool,
        recursive: bool,
        progress: &dyn Fn(Progress),
    ) -> Result<Vec<FileEntry>> {
        self.plan = None;
        let paths = paths
            .into_iter()
            .map(|raw| {
                let path = PathBuf::from(raw);
                let path = if path.is_absolute() {
                    path
                } else {
                    std::env::current_dir()?.join(path)
                };
                // Resolve the selected entry's ancestors while leaving the entry itself
                // available for link detection in scan_paths.
                if let Some((parent, name)) = path.parent().zip(path.file_name()) {
                    Ok(dunce::canonicalize(parent)?.join(name))
                } else {
                    dunce::canonicalize(path)
                }
            })
            .collect::<std::io::Result<Vec<_>>>()?;
        self.scan_paths(paths, contents, recursive, progress)
    }
    fn scan_paths(
        &mut self,
        paths: Vec<PathBuf>,
        contents: bool,
        recursive: bool,
        progress: &dyn Fn(Progress),
    ) -> Result<Vec<FileEntry>> {
        let mut result = Vec::new();
        let mut seen = HashSet::new();
        let mut stack: Vec<(PathBuf, bool)> = paths.into_iter().map(|path| (path, true)).collect();
        while let Some((lexical, root)) = stack.pop() {
            let link = platform::check_ancestors(&lexical).is_err();
            let path = if link {
                lexical
            } else {
                dunce::canonicalize(&lexical)?
            };
            let key = path
                .to_str()
                .ok_or_else(|| AppError::new("unsupportedName", path.display()))?
                .to_string();
            if !seen.insert(key.clone()) {
                continue;
            }
            let metadata = std::fs::symlink_metadata(&path)?;
            let unsafe_parent = platform::check_ancestors(&path).is_err();
            let kind = if link || unsafe_parent {
                "link"
            } else if metadata.is_dir() {
                "directory"
            } else if metadata.is_file() {
                "file"
            } else {
                "unsupported"
            };
            let identity = if kind == "file" || kind == "directory" {
                let fp = fingerprint_with_metadata(&path, &metadata)?;
                self.stamps.insert(
                    key.clone(),
                    (MetadataStamp::from_metadata(&metadata), fp.clone()),
                );
                Some(fp)
            } else {
                self.stamps.remove(&key);
                None
            };
            let id = key.clone();
            let entry = FileEntry {
                id: id.clone(),
                path: key,
                name: path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
                kind: kind.into(),
                fingerprint: identity,
                error: if kind == "link" {
                    Some("unsupportedLink".into())
                } else if kind == "unsupported" {
                    Some("unsupportedName".into())
                } else {
                    None
                },
            };
            self.entries.insert(id, entry.clone());
            result.push(entry);
            if result.len() % 100 == 0 {
                progress(Progress {
                    phase: "scan".into(),
                    done: result.len(),
                    total: 0,
                });
            }
            if kind == "directory" && contents && (root || recursive) {
                let mut children = std::fs::read_dir(&path)?
                    .map(|r| r.map(|e| e.path()))
                    .collect::<std::io::Result<Vec<_>>>()?;
                children.sort();
                for child in children.into_iter().rev() {
                    stack.push((child, false));
                }
            }
        }
        result.sort_by(|a, b| a.path.cmp(&b.path));
        progress(Progress {
            phase: "scan".into(),
            done: result.len(),
            total: result.len(),
        });
        Ok(result)
    }
    pub fn scan_folder_contents(
        &mut self,
        paths: Vec<String>,
        include_files: bool,
        include_folders: bool,
        recursive: bool,
        progress: &dyn Fn(Progress),
    ) -> Result<Vec<FileEntry>> {
        self.plan = None;
        let mut children = Vec::new();
        for path in paths {
            let path = dunce::canonicalize(path)?;
            platform::check_ancestors(&path)?;
            for child in std::fs::read_dir(&path)? {
                children.push(child?.path());
            }
        }
        let mut entries = self.scan_paths(children, recursive, recursive, progress)?;
        entries.retain(|entry| match entry.kind.as_str() {
            "file" => include_files,
            "directory" => include_folders,
            _ => true,
        });
        Ok(entries)
    }
    pub fn preview(
        &mut self,
        ids: Vec<String>,
        selected: Vec<String>,
        rule_list: Vec<RenameRule>,
        revision: u64,
    ) -> Result<RenamePlan> {
        self.preview_cancellable(ids, selected, rule_list, revision, &|| false)
    }

    pub fn preview_cancellable(
        &mut self,
        ids: Vec<String>,
        selected: Vec<String>,
        rule_list: Vec<RenameRule>,
        revision: u64,
        cancelled: &(dyn Fn() -> bool + Sync),
    ) -> Result<RenamePlan> {
        self.plan = None;
        let compiled = rules::compile(&rule_list)?;
        let mut sources = template::DataSources::default();
        for rule in compiled.iter().filter(|r| r.rule.enabled) {
            if let Some(template) = rule.template.as_ref() {
                sources.merge(template.required_sources());
            }
        }
        let mut snapshot = TemplateSnapshot::default();
        let chosen: HashSet<&str> = selected.iter().map(String::as_str).collect();
        let mut ancestors = platform::AncestorChecker::default();
        let mut entries = Vec::with_capacity(ids.len());
        for (idx, id) in ids.iter().enumerate() {
            if idx % 256 == 0 && cancelled() {
                return Err(AppError::new("cancelled", ""));
            }
            let mut entry = self
                .entries
                .get(id)
                .cloned()
                .ok_or_else(|| AppError::new("stalePlan", id))?;
            if entry.error.is_none() {
                let path = Path::new(&entry.path);
                let refresh = (|| -> Result<()> {
                    ancestors.check_parents(path)?;
                    let metadata = std::fs::symlink_metadata(path)?;
                    if platform::is_link_metadata(&metadata) {
                        return Err(AppError::new("unsupportedLink", &entry.path));
                    }
                    if metadata.is_dir() != (entry.kind == "directory")
                        || metadata.is_file() != (entry.kind == "file")
                    {
                        return Err(AppError::new("stalePlan", &entry.path));
                    }
                    let stamp = MetadataStamp::from_metadata(&metadata);
                    let fp = if cfg!(windows) {
                        if let Some((_, cached)) = self
                            .stamps
                            .get(&entry.id)
                            .filter(|(prev, _)| prev == &stamp)
                        {
                            cached.clone()
                        } else {
                            let fresh = fingerprint_with_metadata(path, &metadata)?;
                            self.stamps.insert(entry.id.clone(), (stamp, fresh.clone()));
                            fresh
                        }
                    } else {
                        let fresh = fingerprint_with_metadata(path, &metadata)?;
                        self.stamps.insert(entry.id.clone(), (stamp, fresh.clone()));
                        fresh
                    };
                    entry.fingerprint = Some(fp.clone());
                    if let Some(stored) = self.entries.get_mut(id) {
                        stored.fingerprint = Some(fp);
                    }
                    if chosen.contains(entry.id.as_str())
                        && (sources.created_time || sources.modified_time)
                    {
                        let local =
                            |time| chrono::DateTime::<chrono::Local>::from(time).fixed_offset();
                        snapshot.files.insert(
                            entry.id.clone(),
                            FileTimes {
                                created: sources
                                    .created_time
                                    .then(|| metadata.created().ok().map(local))
                                    .flatten(),
                                modified: sources
                                    .modified_time
                                    .then(|| metadata.modified().ok().map(local))
                                    .flatten(),
                            },
                        );
                    }
                    Ok(())
                })();
                if let Err(error) = refresh {
                    entry.error = Some(error.code);
                    entry.fingerprint = None;
                }
            }
            entries.push(entry);
        }
        if sources.any_media() {
            let video_local = self.video_time_local;
            let mut missing: Vec<(String, PathBuf, Fingerprint, bool, bool)> = Vec::new();
            for entry in &entries {
                if !chosen.contains(entry.id.as_str())
                    || entry.kind != "file"
                    || entry.error.is_some()
                {
                    continue;
                }
                let Some(fp) = entry.fingerprint.as_ref() else {
                    continue;
                };
                if let Some((cached_fp, cached_local, has_media, has_audio, meta)) =
                    self.media_cache.get(&entry.id)
                {
                    if cached_fp == fp
                        && *cached_local == video_local
                        && (!sources.media || *has_media)
                        && (!sources.audio || *has_audio)
                    {
                        snapshot.media.insert(entry.id.clone(), meta.clone());
                        continue;
                    }
                    let need_media = sources.media
                        || (*has_media && cached_fp == fp && *cached_local == video_local);
                    let need_audio = sources.audio
                        || (*has_audio && cached_fp == fp && *cached_local == video_local);
                    missing.push((
                        entry.id.clone(),
                        PathBuf::from(&entry.path),
                        fp.clone(),
                        need_media,
                        need_audio,
                    ));
                } else {
                    missing.push((
                        entry.id.clone(),
                        PathBuf::from(&entry.path),
                        fp.clone(),
                        sources.media,
                        sources.audio,
                    ));
                }
            }
            if !missing.is_empty() {
                use std::sync::atomic::{AtomicUsize, Ordering};
                let next_idx = AtomicUsize::new(0);
                let workers = missing.len().min(4);
                let missing_ref = &missing;
                let fetched: Vec<_> = std::thread::scope(|scope| {
                    let handles: Vec<_> = (0..workers)
                        .map(|_| {
                            scope.spawn(|| {
                                let mut parser = nom_exif::MediaParser::new();
                                let mut out = Vec::new();
                                loop {
                                    if cancelled() {
                                        break;
                                    }
                                    let idx = next_idx.fetch_add(1, Ordering::Relaxed);
                                    if idx >= missing_ref.len() {
                                        break;
                                    }
                                    let (id, path, fp, need_media, need_audio) = &missing_ref[idx];
                                    let meta = crate::media::read_metadata(
                                        path,
                                        *need_media,
                                        *need_audio,
                                        video_local,
                                        &mut parser,
                                    );
                                    out.push((
                                        id.clone(),
                                        fp.clone(),
                                        *need_media,
                                        *need_audio,
                                        meta,
                                    ));
                                }
                                out
                            })
                        })
                        .collect();
                    handles
                        .into_iter()
                        .flat_map(|handle| handle.join().unwrap_or_default())
                        .collect()
                });
                if cancelled() {
                    return Err(AppError::new("cancelled", ""));
                }
                for (id, fp, has_media, has_audio, meta) in fetched {
                    snapshot.media.insert(id.clone(), meta.clone());
                    self.media_cache
                        .insert(id, (fp, video_local, has_media, has_audio, meta));
                }
            }
        }
        let (preview, steps) = calculate_compiled(
            &entries, &selected, &compiled, revision, &snapshot, cancelled,
        )?;
        self.plan = Some((
            StoredPlan {
                preview: preview.clone(),
                entries,
                rules: compiled,
                selected,
                snapshot,
            },
            steps,
        ));
        Ok(preview)
    }
    pub fn execute(&mut self, id: &str, progress: &dyn Fn(Progress)) -> Result<ExecutionResult> {
        if let Some(issue) = self.journal.issue() {
            return Err(issue.clone());
        }
        if self.journal.has_active() {
            return Err(AppError::new("recoveryRequired", ""));
        }
        let (plan, steps) = self
            .plan
            .take()
            .filter(|(plan, _)| plan.preview.id == id)
            .ok_or_else(|| AppError::new("stalePlan", ""))?;
        if plan.preview.conflicts > 0 || plan.preview.changes == 0 {
            return Err(AppError::new("conflicts", ""));
        }
        let chosen: HashSet<&str> = plan.selected.iter().map(String::as_str).collect();
        let parents: HashSet<&Path> = plan
            .entries
            .iter()
            .filter(|e| chosen.contains(e.id.as_str()))
            .flat_map(|e| Path::new(&e.path).ancestors().skip(1))
            .collect();
        let mut unavailable = HashMap::new();
        for (index, e) in plan.entries.iter().enumerate() {
            let selected = chosen.contains(e.id.as_str());
            let dependency = e.kind == "directory" && parents.contains(Path::new(&e.path));
            if !selected && !dependency {
                continue;
            }
            if let Some(old) = &e.fingerprint {
                platform::check_ancestors(Path::new(&e.path))?;
                let current = match fingerprint(Path::new(&e.path)) {
                    Ok(current) => current,
                    Err(error) if selected && e.kind == "file" => {
                        unavailable.insert(index, error);
                        continue;
                    }
                    Err(error) => return Err(error),
                };
                if (selected && current != *old) || current.identity != old.identity {
                    return Err(AppError::new("stalePlan", &e.path));
                }
            }
        }
        let (rechecked, _) = calculate_compiled(
            &plan.entries,
            &plan.selected,
            &plan.rules,
            plan.preview.revision,
            &plan.snapshot,
            &|| false,
        )?;
        let op = Uuid::new_v4().to_string();
        let rows = &plan.preview.rows;
        self.journal.create(
            &op,
            rows.iter()
                .filter(|row| row.selected && row.original_name != row.new_name)
                .map(|row| PathChange {
                    from: row.original_path.clone(),
                    to: row.target_path.clone(),
                })
                .collect(),
        )?;
        let mut seq = 0;
        let result = (|| -> Result<ExecutionResult> {
            let mut renamed = HashMap::new();
            let mut failures = Vec::new();
            let mut done = 0;
            for step in steps {
                let (first, second, dependency) = match step {
                    RenameStep::Move(index, dependency) => (index, None, dependency),
                    RenameStep::Exchange(a, b) => (a, Some(b), None),
                };
                let row = &rows[first];
                let from = Path::new(&row.original_path);
                let to = from.with_file_name(&row.new_name);
                let identity = |index: usize| {
                    plan.entries[index]
                        .fingerprint
                        .as_ref()
                        .unwrap()
                        .identity
                        .as_str()
                };
                let recheck_error = std::iter::once(first)
                    .chain(second)
                    .find_map(|index| rechecked.rows[index].error.as_deref());
                let unavailable = std::iter::once(first)
                    .chain(second)
                    .find_map(|index| unavailable.get(&index));
                let error = if let Some(error) = unavailable {
                    Some(error.clone())
                } else if let Some(code) = recheck_error {
                    Some(AppError::new(code, to.display()))
                } else if let Some(blocker) = dependency
                    .filter(|&index| !renamed.contains_key(Path::new(&rows[index].original_path)))
                {
                    Some(AppError::new("targetExists", &rows[blocker].original_path))
                } else {
                    self.move_step(&mut seq, from, &to, identity(first), second.map(identity))?
                };
                for index in std::iter::once(first).chain(second) {
                    let row = &rows[index];
                    if let Some(error) = &error {
                        failures.push(format!(
                            "{} → {}: {}",
                            row.original_path, row.new_name, error.detail
                        ));
                    } else {
                        renamed.insert(PathBuf::from(&row.original_path), row.new_name.clone());
                    }
                    done += 1;
                }
                progress(Progress {
                    phase: "execute".into(),
                    done,
                    total: plan.preview.changes,
                });
            }
            let detail = failures.join("\n");
            let mut paths = Vec::with_capacity(rows.len());
            let mut changes = Vec::new();
            for row in rows.iter().filter(|row| row.error.is_none()) {
                let original = Path::new(&row.original_path);
                let actual = projected(original, &renamed).to_string_lossy().into_owned();
                if renamed.contains_key(original) {
                    changes.push(PathChange {
                        from: row.original_path.clone(),
                        to: actual.clone(),
                    });
                }
                paths.push(actual);
            }
            let operation = if changes.is_empty() {
                self.journal
                    .finish_with_changes(Outcome::RolledBack, &detail, Some(changes))?
            } else {
                self.journal
                    .finish_with_changes(Outcome::Completed, &detail, Some(changes))?
            };
            Ok(ExecutionResult { operation, paths })
        })();
        match result {
            Ok(entry) if entry.operation.count == 0 => {
                Err(AppError::new("renameFailed", entry.operation.detail))
            }
            Ok(entry) => Ok(entry),
            Err(error) => {
                let rollback = self
                    .restore(progress)
                    .and_then(|()| self.journal.finish(Outcome::RolledBack, &error.detail));
                if let Err(rollback) = rollback {
                    let detail = format!("{}\n{}", error.detail, rollback.detail);
                    self.journal.mark_recovery_needed(&detail);
                    return Err(AppError::new("recoveryRequired", detail));
                }
                Err(AppError::new("rolledBack", error.detail))
            }
        }
    }
    fn move_step(
        &mut self,
        seq: &mut usize,
        from: &Path,
        to: &Path,
        identity: &str,
        exchanged_identity: Option<&str>,
    ) -> Result<Option<AppError>> {
        let check = |path: &Path, expected: &str| -> Result<()> {
            platform::check_ancestors(path)?;
            if fingerprint(path)?.identity != expected {
                return Err(AppError::new("stalePlan", path.display()));
            }
            Ok(())
        };
        if let Err(error) = check(from, identity)
            .and_then(|()| exchanged_identity.map_or(Ok(()), |expected| check(to, expected)))
        {
            return Ok(Some(error));
        }
        if exchanged_identity == Some(identity) {
            return Ok(Some(AppError::new("atomicRenameUnavailable", to.display())));
        }
        let pinned = match platform::RenameIdentity::pin(from, identity) {
            Ok(pinned) => pinned,
            Err(error) => return Ok(Some(error)),
        };
        let case_alias = exchanged_identity.is_none() && has_identity(Some(to), identity);
        let index = *seq;
        self.journal.prepare_move(
            from.to_str().unwrap(),
            to.to_str().unwrap(),
            identity,
            exchanged_identity,
        )?;
        fault_point!("move_step.after_prepare");
        *seq += 1;
        let moved = if exchanged_identity.is_some() {
            platform::exchange(from, to)
        } else {
            platform::rename_no_replace(from, to)
        };
        fault_point!("move_step.after_fs_move");
        let error = match moved {
            Ok(()) if case_alias && !platform::has_exact_name(to)? => {
                Some(AppError::new("atomicRenameUnavailable", to.display()))
            }
            Ok(()) => None,
            Err(error) => Some(error),
        };
        if let Some(error) = error {
            self.journal.skipped(index)?;
            return Ok(Some(error));
        }
        self.journal
            .applied_move(index, pinned.identity_at(to, identity)?)?;
        fault_point!("move_step.after_applied");
        Ok(None)
    }
    fn restore(&mut self, progress: &dyn Fn(Progress)) -> Result<()> {
        let steps = self
            .journal
            .active_steps()
            .rev()
            .map(|(seq, step)| (seq, step.clone()))
            .collect::<Vec<_>>();
        // Simulate the reverse directory moves first so a conflict blocks undo
        // before any object is touched, even when children currently live under renamed parents.
        let mut moves: Vec<&Step> = Vec::new();
        let virtual_path = |path: &Path, moves: &[&Step]| -> Option<PathBuf> {
            let mut value = path.to_path_buf();
            for step in moves.iter().rev() {
                let from = Path::new(&step.from);
                let to = Path::new(&step.to);
                if let Some(rest) = strip_prefix_fs(&value, from) {
                    value = if rest.as_os_str().is_empty() {
                        to.to_path_buf()
                    } else {
                        to.join(rest)
                    };
                } else if let Some(rest) = strip_prefix_fs(&value, to) {
                    step.exchanged_identity.as_ref()?;
                    value = if rest.as_os_str().is_empty() {
                        from.to_path_buf()
                    } else {
                        from.join(rest)
                    };
                }
            }
            Some(value)
        };
        for (_, s) in &steps {
            if s.state == StepState::Restored {
                continue;
            }
            let a = virtual_path(Path::new(&s.from), &moves);
            let b = virtual_path(Path::new(&s.to), &moves);
            if needs_restore(s, a.as_deref(), b.as_deref())? {
                moves.push(s);
            }
        }
        for (i, (seq, s)) in steps.iter().enumerate() {
            if s.state == StepState::Restored {
                continue;
            }
            let source = Path::new(&s.from);
            let target = Path::new(&s.to);
            let moved = needs_restore(s, Some(source), Some(target))?;
            self.journal.restore_intent(*seq)?;
            fault_point!("restore.after_intent");
            if moved {
                if s.exchanged_identity.is_some() {
                    platform::exchange(target, source)?;
                    fault_point!("restore.after_fs_move");
                } else {
                    let target_identity = s.target_identity();
                    let case_alias = has_identity(Some(source), target_identity);
                    let pinned = platform::RenameIdentity::pin(target, target_identity)?;
                    platform::rename_no_replace(target, source)?;
                    fault_point!("restore.after_fs_move");
                    let restored_identity = pinned.identity_at(source, target_identity)?;
                    if (case_alias && !platform::has_exact_name(source)?)
                        || (restored_identity.is_none()
                            && !has_identity(Some(source), target_identity))
                    {
                        return Err(AppError::new("undoConflict", source.display()));
                    }
                }
            }
            self.journal.restored(*seq)?;
            fault_point!("restore.after_restored");
            progress(Progress {
                phase: "undo".into(),
                done: i + 1,
                total: steps.len(),
            });
        }
        Ok(())
    }
    pub fn undo(&mut self, id: &str, progress: &dyn Fn(Progress)) -> Result<HistoryEntry> {
        self.plan = None;
        self.journal.start_undo(id)?;
        let outcome = if self.journal.undo_in_progress() {
            Outcome::Undone
        } else {
            Outcome::RolledBack
        };
        let result = self
            .restore(progress)
            .and_then(|()| self.journal.finish(outcome, ""));
        if let Err(error) = &result {
            self.journal.mark_recovery_needed(&error.detail);
        }
        result
    }
}

fn has_identity(path: Option<&Path>, identity: &str) -> bool {
    path.and_then(|path| fingerprint(path).ok())
        .is_some_and(|file| file.identity == identity)
}

fn needs_restore(step: &Step, from: Option<&Path>, to: Option<&Path>) -> Result<bool> {
    let at_source = has_identity(from, &step.identity);
    let at_target = has_identity(to, step.target_identity());
    if let Some(other) = &step.exchanged_identity {
        if at_target && has_identity(from, other) {
            return Ok(true);
        }
        if at_source && has_identity(to, other) {
            return Ok(false);
        }
    } else if (at_source && has_identity(to, &step.identity))
        || (at_target && has_identity(from, step.target_identity()))
    {
        // Case-insensitive lookup can resolve both spellings to the same entry.
        // Two actual directory entries with the same identity are hard links.
        match (
            platform::has_exact_name(from.unwrap())?,
            platform::has_exact_name(to.unwrap())?,
        ) {
            (false, true) => return Ok(true),
            (true, false) => return Ok(false),
            _ => (),
        }
    } else if at_source {
        return Ok(false);
    } else if at_target {
        if from.is_some_and(|path| std::fs::symlink_metadata(path).is_ok()) {
            return Err(AppError::new("undoConflict", &step.from));
        }
        return Ok(true);
    }
    Err(AppError::new("undoConflict", &step.to))
}

fn projected(path: &Path, names: &HashMap<PathBuf, String>) -> PathBuf {
    let mut original = PathBuf::new();
    let mut result = PathBuf::new();
    for c in path.components() {
        original.push(c.as_os_str());
        result.push(
            names
                .get(&original)
                .map(std::ffi::OsStr::new)
                .unwrap_or(c.as_os_str()),
        );
    }
    result
}

pub fn calculate(
    entries: &[FileEntry],
    selected: &[String],
    rule_list: &[RenameRule],
    revision: u64,
) -> Result<RenamePlan> {
    calculate_with_context(
        entries,
        selected,
        rule_list,
        revision,
        &TemplateSnapshot::default(),
    )
}

pub fn calculate_with_context(
    entries: &[FileEntry],
    selected: &[String],
    rule_list: &[RenameRule],
    revision: u64,
    snapshot: &TemplateSnapshot,
) -> Result<RenamePlan> {
    let compiled = rules::compile(rule_list)?;
    calculate_compiled(entries, selected, &compiled, revision, snapshot, &|| false)
        .map(|(preview, _)| preview)
}

fn calculate_compiled(
    entries: &[FileEntry],
    selected: &[String],
    rule_list: &[rules::CompiledRule],
    revision: u64,
    snapshot: &TemplateSnapshot,
    cancelled: &dyn Fn() -> bool,
) -> Result<(RenamePlan, Vec<RenameStep>)> {
    let chosen: HashSet<&str> = selected.iter().map(String::as_str).collect();
    let mut counters: HashMap<(String, String), usize> = HashMap::new();
    let mut names = HashMap::new();
    let mut rows = Vec::new();
    for (idx, e) in entries.iter().enumerate() {
        if idx % 256 == 0 && cancelled() {
            return Err(AppError::new("cancelled", ""));
        }
        let selected =
            chosen.contains(e.id.as_str()) && matches!(e.kind.as_str(), "file" | "directory");
        let active = selected && e.error.is_none();
        let mut name = e.name.clone();
        let mut variable_error = None;
        let mut notice = None;
        if active {
            for compiled in rule_list.iter().filter(|r| r.rule.enabled) {
                let rule = &compiled.rule;
                let template = &compiled.template;
                // Resolve current-name variables before splitting the configured scope.
                let has_scope = rule.scope != "extension"
                    || (e.kind != "directory" && name.rfind('.').is_some_and(|i| i > 0));
                let expansion = if has_scope {
                    match template
                        .as_ref()
                        .map(|template| {
                            template.expand(&template::Context {
                                entry: e,
                                current_name: &name,
                                snapshot,
                            })
                        })
                        .transpose()
                    {
                        Ok(expansion) => expansion,
                        Err(error) => {
                            variable_error = Some(error);
                            break;
                        }
                    }
                } else {
                    None
                };
                if notice.is_none() {
                    if let Some(part_notice) = expansion.as_ref().and_then(|x| x.notice.as_ref()) {
                        notice = Some(part_notice.clone());
                    }
                }
                let group = if matches!(
                    &rule.config,
                    RuleConfig::Number {
                        per_directory: true,
                        ..
                    }
                ) {
                    Path::new(&e.path)
                        .parent()
                        .unwrap()
                        .to_string_lossy()
                        .into_owned()
                } else {
                    String::new()
                };
                let counter = counters.entry((rule.id.clone(), group)).or_default();
                name =
                    compiled.apply(&name, e.kind == "directory", *counter, expansion.as_ref())?;
                *counter += 1;
            }
        }
        let error_params = variable_error
            .as_ref()
            .and_then(|error| error.params.clone());
        let error = if let Some(error) = variable_error {
            name = e.name.clone();
            Some(error.code)
        } else if active && !platform::valid_name(&name) {
            Some("invalidName".into())
        } else {
            e.error.clone()
        };
        if active && name != e.name && error.is_none() {
            names.insert(PathBuf::from(&e.path), name.clone());
        }
        rows.push(PreviewRow {
            id: e.id.clone(),
            original_path: e.path.clone(),
            target_path: e.path.clone(),
            original_name: e.name.clone(),
            new_name: name,
            kind: e.kind.clone(),
            selected,
            status: "unchanged".into(),
            notice: if error.is_none() { notice } else { None },
            error,
            error_params,
        });
    }
    let mut changing: HashMap<&str, Vec<usize>> = HashMap::new();
    for (index, entry) in entries.iter().enumerate() {
        if let Some(file) = entry
            .fingerprint
            .as_ref()
            .filter(|_| names.contains_key(Path::new(&entry.path)))
        {
            changing.entry(&file.identity).or_default().push(index);
        }
    }
    let mut destinations: HashMap<PathBuf, usize> = HashMap::new();
    let mut dependencies = vec![None; rows.len()];
    // Detect aliasing on the actual filesystem, including case-insensitive volumes.
    for i in 0..rows.len() {
        let original_path = rows[i].original_path.clone();
        let original = Path::new(&original_path);
        let target_local = original.with_file_name(&rows[i].new_name);
        // projected expects original components: avoid mapping a swapped new basename twice.
        rows[i].target_path = projected(original.parent().unwrap_or(Path::new("")), &names)
            .join(&rows[i].new_name)
            .to_string_lossy()
            .into_owned();
        if !rows[i].selected {
            rows[i].new_name = rows[i].original_name.clone();
            continue;
        }
        if rows[i].error.is_some() {
            continue;
        }
        if let Some(other) = destinations.insert(target_local.clone(), i) {
            rows[i].error = Some("duplicateTarget".into());
            rows[other].error = Some("duplicateTarget".into());
        }
        if rows[i].original_name != rows[i].new_name
            && std::fs::symlink_metadata(&target_local).is_ok()
        {
            let occupant = fingerprint(&target_local).ok();
            let owner = occupant.as_ref().and_then(|file| {
                changing
                    .get(file.identity.as_str())?
                    .iter()
                    .copied()
                    .find(|&index| {
                        strip_prefix_fs(&target_local, Path::new(&entries[index].path))
                            .is_some_and(|rest| rest.as_os_str().is_empty())
                    })
            });
            if let Some(owner) = owner {
                dependencies[i] = (owner != i).then_some(owner);
            } else {
                rows[i].error = Some("targetExists".into());
            }
        }
    }
    // Non-existing destinations differing only in case require volume-aware validation.
    // Windows per-directory case sensitivity is queried rather than assumed globally.
    let mut folded: HashMap<(PathBuf, String), usize> = HashMap::new();
    let mut sensitivity: HashMap<PathBuf, bool> = HashMap::new();
    for i in 0..rows.len() {
        if !rows[i].selected || rows[i].error.is_some() {
            continue;
        }
        let parent = Path::new(&rows[i].original_path)
            .parent()
            .unwrap()
            .to_path_buf();
        if !*sensitivity
            .entry(parent.clone())
            .or_insert_with(|| case_sensitive(&parent))
        {
            let key = (parent, rows[i].new_name.to_lowercase());
            if let Some(other) = folded.insert(key, i) {
                rows[i].error = Some("duplicateTarget".into());
                rows[other].error = Some("duplicateTarget".into());
            }
        }
    }
    let steps = if rows.iter().any(|row| row.selected && row.error.is_some()) {
        Vec::new()
    } else {
        schedule_renames(entries, &mut rows, &dependencies)
    };
    for row in &mut rows {
        row.status = if row.error.is_some() {
            "error"
        } else if row.original_path != row.target_path {
            "changed"
        } else {
            "unchanged"
        }
        .into();
    }
    let changes = rows
        .iter()
        .filter(|r| r.selected && r.error.is_none() && r.original_name != r.new_name)
        .count();
    let conflicts = rows
        .iter()
        .filter(|r| r.selected && r.error.is_some())
        .count();
    Ok((
        RenamePlan {
            id: Uuid::new_v4().to_string(),
            revision,
            rows,
            changes,
            conflicts,
        },
        steps,
    ))
}

fn schedule_renames(
    entries: &[FileEntry],
    rows: &mut [PreviewRow],
    dependencies: &[Option<usize>],
) -> Vec<RenameStep> {
    let mut groups = BTreeMap::new();
    for (index, row) in rows.iter().enumerate() {
        if row.selected && row.original_name != row.new_name {
            let parent = Path::new(&row.original_path)
                .parent()
                .unwrap()
                .to_path_buf();
            groups
                .entry((std::cmp::Reverse(parent.components().count()), parent))
                .or_insert_with(Vec::new)
                .push(index);
        }
    }
    let mut steps = Vec::new();
    let mut visited = vec![false; rows.len()];
    let mut exchange_support: HashMap<PathBuf, bool> = HashMap::new();
    for ((_, parent), group_indices) in groups {
        for start in group_indices {
            let mut chain = Vec::new();
            let mut next = Some(start);
            while let Some(index) = next.filter(|&index| !visited[index]) {
                visited[index] = true;
                chain.push(index);
                next = dependencies[index];
            }
            if let Some(cycle_start) = next.and_then(|index| chain.iter().position(|&i| i == index))
            {
                let cycle = &chain[cycle_start..];
                let can_exchange = *exchange_support
                    .entry(parent.clone())
                    .or_insert_with(|| platform::supports_exchange(&parent));
                match cycle {
                    &[a, b]
                        if can_exchange
                            && rows[a].new_name == rows[b].original_name
                            && rows[b].new_name == rows[a].original_name
                            && !matches!(
                                (&entries[a].fingerprint, &entries[b].fingerprint),
                                (Some(fa), Some(fb)) if fa.identity == fb.identity
                            ) =>
                    {
                        steps.push(RenameStep::Exchange(a, b));
                    }
                    _ => {
                        for &index in cycle {
                            rows[index].error = Some("atomicRenameUnavailable".into());
                        }
                    }
                }
                chain.truncate(cycle_start);
            }
            steps.extend(
                chain
                    .into_iter()
                    .rev()
                    .map(|index| RenameStep::Move(index, dependencies[index])),
            );
        }
    }
    steps
}

fn case_sensitive(parent: &Path) -> bool {
    if let Some(value) = platform::case_sensitivity(parent) {
        return value;
    }
    // Query using an existing entry with a letter, without writing probe files.
    if let Ok(entries) = std::fs::read_dir(parent) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let altered: String = name
                .chars()
                .map(|c| {
                    if c.is_lowercase() {
                        c.to_uppercase().to_string()
                    } else {
                        c.to_lowercase().to_string()
                    }
                })
                .collect();
            if altered == name {
                continue;
            }
            let alternate = parent.join(altered);
            if let (Ok(a), Ok(b)) = (fingerprint(&entry.path()), fingerprint(&alternate)) {
                if a.identity == b.identity {
                    return false;
                }
            }
            return true;
        }
    }
    // Empty Windows directories default to insensitive; macOS defaults to insensitive.
    !cfg!(any(windows, target_os = "macos"))
}

fn strip_prefix_fs(path: &Path, prefix: &Path) -> Option<PathBuf> {
    if let Ok(rest) = path.strip_prefix(prefix) {
        return Some(rest.to_path_buf());
    }
    if case_sensitive(prefix.parent().unwrap_or(prefix)) {
        return None;
    }
    let a = path.components().collect::<Vec<_>>();
    let b = prefix.components().collect::<Vec<_>>();
    if a.len() < b.len()
        || !a.iter().zip(&b).all(|(x, y)| {
            x.as_os_str().to_string_lossy().to_lowercase()
                == y.as_os_str().to_string_lossy().to_lowercase()
        })
    {
        return None;
    }
    Some(a[b.len()..].iter().map(|c| c.as_os_str()).collect())
}
