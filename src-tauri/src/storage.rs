use crate::{model::*, platform};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, OpenOptions},
    io::{Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};

pub const APP_SUBDIRECTORY: &str = "dev.govo/mrenamer";
pub const RECOVERY_FILE: &str = "rename-recovery.jsonl";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PathChange {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Step {
    pub from: String,
    pub to: String,
    pub identity: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    target_identity: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exchanged_identity: Option<String>,
    pub state: StepState,
}

impl Step {
    pub(crate) fn target_identity(&self) -> &str {
        self.target_identity.as_deref().unwrap_or(&self.identity)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StepState {
    Pending,
    Applied,
    Restoring,
    Restored,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    Completed,
    Undone,
    RolledBack,
}

impl Outcome {
    fn status(self) -> &'static str {
        match self {
            Self::Completed => "completed",
            Self::Undone => "undone",
            Self::RolledBack => "rolledBack",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Operation {
    entry: HistoryEntry,
    undo: bool,
    #[serde(default)]
    direct: bool,
    changes: Vec<PathChange>,
    steps: Vec<Step>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "camelCase")]
enum Record {
    Begin {
        operation: Operation,
    },
    Prepare {
        step: Step,
    },
    Applied {
        seq: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target_identity: Option<String>,
    },
    Skipped {
        seq: usize,
    },
    RestoreIntent {
        seq: usize,
    },
    Restored {
        seq: usize,
    },
    RecoveryNeeded {
        detail: String,
    },
    Finish {
        outcome: Outcome,
    },
}

pub struct Journal {
    path: PathBuf,
    session: Vec<Operation>,
    active: Option<Operation>,
    length: u64,
    finished_on_disk: bool,
    issue: Option<AppError>,
}

impl Journal {
    pub fn open(path: &Path) -> Self {
        let mut journal = Self {
            path: path.to_owned(),
            session: Vec::new(),
            active: None,
            length: 0,
            finished_on_disk: false,
            issue: None,
        };
        if let Err(error) = journal.load() {
            journal.issue = Some(error);
            journal.active = None;
        }
        journal
    }

    fn error(&self, detail: impl std::fmt::Display) -> AppError {
        AppError::new(
            "recoveryJournal",
            format!("{}: {detail}", self.path.display()),
        )
    }

    fn load(&mut self) -> Result<()> {
        if !platform::regular_file_exists(&self.path).map_err(|e| self.error(e.detail))? {
            return Ok(());
        }
        let bytes = fs::read(&self.path).map_err(|e| self.error(e))?;
        let mut lines = bytes.split_inclusive(|&byte| byte == b'\n');
        let Some(first) = lines.next() else {
            return Err(self.error("empty recovery journal"));
        };
        let Record::Begin { mut operation } =
            serde_json::from_slice(first).map_err(|e| self.error(e))?
        else {
            return Err(self.error("missing recovery header"));
        };
        if !first.ends_with(b"\n")
            || operation.entry.status != if operation.undo { "undoing" } else { "running" }
            || (!operation.undo && !operation.steps.is_empty())
            || operation
                .steps
                .iter()
                .any(|s| s.state != StepState::Applied || !valid_step(s))
        {
            return Err(self.error("invalid recovery header"));
        }
        let mut length = first.len() as u64;
        for line in lines {
            if !line.ends_with(b"\n") {
                // A write interrupted before its newline was never committed.
                break;
            }
            if self.finished_on_disk {
                return Err(self.error("unexpected record after completion"));
            }
            let record: Record = serde_json::from_slice(line).map_err(|e| self.error(e))?;
            length += line.len() as u64;
            if let Record::Finish { outcome } = record {
                if !operation.can_finish(outcome) {
                    return Err(self.error("invalid recovery completion"));
                }
                self.finished_on_disk = true;
            } else if !operation.apply(record) {
                return Err(self.error("invalid recovery step sequence"));
            }
        }
        if self.finished_on_disk {
            let _ = self.remove_finished();
        } else {
            operation.entry.status = "recoveryNeeded".into();
            self.active = Some(operation);
            self.length = length;
        }
        Ok(())
    }

    pub fn issue(&self) -> Option<&AppError> {
        self.issue.as_ref()
    }

    fn ensure_writable(&self) -> Result<()> {
        self.issue.clone().map_or(Ok(()), Err)
    }

    fn remove_finished(&mut self) -> Result<()> {
        if self.finished_on_disk {
            match fs::remove_file(&self.path) {
                Ok(()) => (),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
                Err(e) => return Err(self.error(e)),
            }
            self.finished_on_disk = false;
        }
        Ok(())
    }

    fn begin(&mut self, operation: Operation) -> Result<()> {
        self.ensure_writable()?;
        if self.active.is_some() {
            return Err(AppError::new("recoveryRequired", ""));
        }
        self.remove_finished()?;
        let record = Record::Begin { operation };
        let bytes = encode(&record).map_err(|e| self.error(e))?;
        platform::write_atomic(&self.path, &bytes, false).map_err(|e| self.error(e.detail))?;
        fault_point!("journal.after_begin_write");
        let Record::Begin { operation } = record else {
            unreachable!()
        };
        self.active = Some(operation);
        self.length = bytes.len() as u64;
        // Persist the directory entry before the first filesystem move.
        #[cfg(unix)]
        if let Err(error) = self.sync_parent() {
            self.mark_recovery_needed(&error.detail);
            return Err(error);
        }
        Ok(())
    }

    #[cfg(unix)]
    fn sync_parent(&self) -> Result<()> {
        let parent = self.path.parent().unwrap();
        fs::File::open(parent)
            .and_then(|directory| directory.sync_all())
            .map_err(|error| self.error(error))
    }

    pub fn create(&mut self, id: &str, changes: Vec<PathChange>) -> Result<()> {
        self.begin(Operation {
            entry: HistoryEntry {
                id: id.into(),
                created: chrono::Utc::now().timestamp(),
                status: "running".into(),
                count: changes.len(),
                detail: String::new(),
                pending_paths: Vec::new(),
            },
            undo: false,
            direct: true,
            changes,
            steps: Vec::new(),
        })
    }

    pub fn start_undo(&mut self, id: &str) -> Result<()> {
        self.ensure_writable()?;
        if let Some(operation) = &self.active {
            return if operation.entry.id == id {
                #[cfg(unix)]
                self.sync_parent()?;
                Ok(())
            } else {
                Err(AppError::new("undoOrder", ""))
            };
        }
        let mut operation = self
            .session
            .iter()
            .rev()
            .find(|op| op.entry.status == "completed")
            .cloned()
            .ok_or_else(|| AppError::new("nothingToUndo", ""))?;
        if operation.entry.id != id {
            return Err(AppError::new("undoOrder", ""));
        }
        operation.undo = true;
        operation.entry.status = "undoing".into();
        self.begin(operation)
    }

    fn append(&mut self, record: &Record) -> Result<()> {
        self.ensure_writable()?;
        let bytes = encode(record).map_err(|e| self.error(e))?;
        if !platform::regular_file_exists(&self.path).map_err(|e| self.error(e.detail))? {
            return Err(self.error("missing active recovery journal"));
        }
        let mut file = OpenOptions::new()
            .write(true)
            .open(&self.path)
            .map_err(|e| self.error(e))?;
        let actual = file.metadata().map_err(|e| self.error(e))?.len();
        if actual < self.length {
            let error = self.error("recovery journal was truncated");
            self.issue = Some(error.clone());
            return Err(error);
        }
        if actual > self.length {
            // Discard the incomplete tail left by a previous process.
            file.set_len(self.length).map_err(|e| self.error(e))?;
        }
        file.seek(SeekFrom::Start(self.length))
            .map_err(|e| self.error(e))?;
        if let Err(e) = file.write_all(&bytes).and_then(|()| file.sync_all()) {
            if let Err(repair) = file.set_len(self.length).and_then(|()| file.sync_all()) {
                self.issue = Some(self.error(format!("{e}; {repair}")));
            }
            return Err(self.error(e));
        }
        self.length += bytes.len() as u64;
        fault_point!("journal.after_append");
        Ok(())
    }

    fn record(&mut self, record: Record) -> Result<()> {
        if !self.active.as_ref().is_some_and(|op| op.accepts(&record)) {
            return Err(self.error("invalid recovery step sequence"));
        }
        self.append(&record)?;
        self.active.as_mut().unwrap().apply(record);
        Ok(())
    }

    pub fn prepare(&mut self, from: &str, to: &str, identity: &str) -> Result<()> {
        self.prepare_move(from, to, identity, None)
    }

    pub(crate) fn prepare_move(
        &mut self,
        from: &str,
        to: &str,
        identity: &str,
        exchanged_identity: Option<&str>,
    ) -> Result<()> {
        self.record(Record::Prepare {
            step: Step {
                from: from.into(),
                to: to.into(),
                identity: identity.into(),
                target_identity: None,
                exchanged_identity: exchanged_identity.map(str::to_owned),
                state: StepState::Pending,
            },
        })
    }

    pub fn applied(&mut self, seq: usize) -> Result<()> {
        self.applied_move(seq, None)
    }

    pub(crate) fn applied_move(
        &mut self,
        seq: usize,
        target_identity: Option<String>,
    ) -> Result<()> {
        self.record(Record::Applied {
            seq,
            target_identity,
        })
    }

    pub(crate) fn skipped(&mut self, seq: usize) -> Result<()> {
        self.record(Record::Skipped { seq })
    }

    pub fn restore_intent(&mut self, seq: usize) -> Result<()> {
        self.record(Record::RestoreIntent { seq })
    }

    pub fn restored(&mut self, seq: usize) -> Result<()> {
        self.record(Record::Restored { seq })
    }

    pub fn mark_recovery_needed(&mut self, detail: &str) {
        if self
            .record(Record::RecoveryNeeded {
                detail: detail.into(),
            })
            .is_err()
        {
            if let Some(op) = &mut self.active {
                op.entry.status = "recoveryNeeded".into();
                op.entry.detail = detail.into();
            }
        }
    }

    pub fn finish(&mut self, outcome: Outcome, detail: &str) -> Result<HistoryEntry> {
        self.finish_with_changes(outcome, detail, None)
    }

    pub(crate) fn finish_with_changes(
        &mut self,
        outcome: Outcome,
        detail: &str,
        changes: Option<Vec<PathChange>>,
    ) -> Result<HistoryEntry> {
        if !self
            .active
            .as_ref()
            .is_some_and(|op| op.can_finish(outcome))
        {
            return Err(self.error("invalid recovery completion"));
        }
        self.append(&Record::Finish { outcome })?;
        let mut operation = self.active.take().unwrap();
        operation.entry.status = outcome.status().into();
        operation.entry.detail = detail.into();
        if let Some(changes) = changes {
            operation.entry.count = changes.len();
            operation.changes = changes;
        }
        if matches!(outcome, Outcome::Completed) {
            operation
                .steps
                .retain(|step| step.state == StepState::Applied);
        } else {
            operation.steps.clear();
        }
        let entry = operation.entry.clone();
        if let Some(previous) = self.session.iter_mut().find(|op| op.entry.id == entry.id) {
            *previous = operation;
        } else {
            self.session.push(operation);
        }
        self.finished_on_disk = true;
        fault_point!("journal.before_remove_finished");
        let _ = self.remove_finished();
        Ok(entry)
    }

    pub fn active_steps(&self) -> impl DoubleEndedIterator<Item = (usize, &Step)> {
        self.active
            .iter()
            .flat_map(|op| op.steps.iter().enumerate())
    }

    pub fn undo_in_progress(&self) -> bool {
        self.active.as_ref().is_some_and(|op| op.undo)
    }

    pub fn has_active(&self) -> bool {
        self.active.is_some()
    }

    pub fn changes(&self, id: &str) -> &[PathChange] {
        self.session
            .iter()
            .find(|op| op.entry.id == id)
            .map_or(&[], |op| &op.changes)
    }

    pub fn clear_history(&mut self, operation_id: Option<&str>) -> Result<()> {
        let active = self.active.as_ref().map(|op| op.entry.id.as_str());
        if operation_id.is_some() && operation_id == active {
            return Err(AppError::new("historyProtected", ""));
        }
        self.session.retain(|op| {
            let id = op.entry.id.as_str();
            active == Some(id) || operation_id.is_some_and(|requested| requested != id)
        });
        Ok(())
    }

    pub fn history(&self) -> Vec<HistoryEntry> {
        let active = self.active.as_ref();
        active
            .into_iter()
            .map(|op| {
                let mut entry = op.entry.clone();
                if entry.status == "recoveryNeeded" {
                    entry.pending_paths = op.pending_paths();
                }
                entry
            })
            .chain(
                self.session
                    .iter()
                    .rev()
                    .filter(|op| !active.is_some_and(|active| active.entry.id == op.entry.id))
                    .map(|op| op.entry.clone()),
            )
            .collect()
    }
}

fn encode(record: &Record) -> serde_json::Result<Vec<u8>> {
    let mut bytes = serde_json::to_vec(record)?;
    bytes.push(b'\n');
    Ok(bytes)
}

fn valid_step(step: &Step) -> bool {
    let from = Path::new(&step.from);
    let to = Path::new(&step.to);
    from.is_absolute()
        && to.is_absolute()
        && from.parent() == to.parent()
        && from != to
        && !step.identity.is_empty()
        && step
            .target_identity
            .as_ref()
            .is_none_or(|identity| !identity.is_empty() && step.exchanged_identity.is_none())
        && step
            .exchanged_identity
            .as_ref()
            .is_none_or(|identity| !identity.is_empty() && *identity != step.identity)
}

impl Operation {
    fn can_finish(&self, outcome: Outcome) -> bool {
        match outcome {
            Outcome::Completed if self.direct => {
                !self.undo
                    && self.steps.iter().any(|s| s.state == StepState::Applied)
                    && self
                        .steps
                        .iter()
                        .all(|s| matches!(s.state, StepState::Applied | StepState::Restored))
            }
            Outcome::Completed => {
                !self.undo
                    && self.steps.len() / 2 == self.changes.len()
                    && self.steps.len().is_multiple_of(2)
                    && self.steps.iter().all(|s| s.state == StepState::Applied)
            }
            Outcome::Undone => {
                self.undo && self.steps.iter().all(|s| s.state == StepState::Restored)
            }
            Outcome::RolledBack => {
                !self.undo && self.steps.iter().all(|s| s.state == StepState::Restored)
            }
        }
    }

    fn accepts(&self, record: &Record) -> bool {
        match record {
            Record::Prepare { step } => {
                !self.undo
                    && self.entry.status == "running"
                    && valid_step(step)
                    && (self.direct || step.exchanged_identity.is_none())
                    && step.target_identity.is_none()
                    && step.state == StepState::Pending
                    && self.steps.last().is_none_or(|s| {
                        s.state == StepState::Applied
                            || (self.direct && s.state == StepState::Restored)
                    })
            }
            Record::Applied {
                seq,
                target_identity,
            } => self.steps.get(*seq).is_some_and(|step| {
                step.state == StepState::Pending
                    && target_identity.as_ref().is_none_or(|identity| {
                        self.direct && step.exchanged_identity.is_none() && !identity.is_empty()
                    })
            }),
            Record::Skipped { seq } => {
                self.direct
                    && !self.undo
                    && self
                        .steps
                        .get(*seq)
                        .is_some_and(|s| s.state == StepState::Pending)
            }
            Record::RestoreIntent { seq } => {
                self.steps
                    .get(*seq)
                    .is_some_and(|s| s.state != StepState::Restored)
                    && self
                        .steps
                        .get(seq + 1)
                        .is_none_or(|s| s.state == StepState::Restored)
            }
            Record::Restored { seq } => self
                .steps
                .get(*seq)
                .is_some_and(|s| s.state == StepState::Restoring),
            Record::RecoveryNeeded { .. } => true,
            Record::Begin { .. } | Record::Finish { .. } => false,
        }
    }

    fn apply(&mut self, record: Record) -> bool {
        if !self.accepts(&record) {
            return false;
        }
        match record {
            Record::Prepare { step } => self.steps.push(step),
            Record::Applied {
                seq,
                target_identity,
            } => {
                self.steps[seq].state = StepState::Applied;
                self.steps[seq].target_identity = target_identity;
            }
            Record::Skipped { seq } => self.steps[seq].state = StepState::Restored,
            Record::RestoreIntent { seq } => self.steps[seq].state = StepState::Restoring,
            Record::Restored { seq } => self.steps[seq].state = StepState::Restored,
            Record::RecoveryNeeded { detail } => {
                self.entry.status = "recoveryNeeded".into();
                self.entry.detail = detail;
            }
            Record::Begin { .. } | Record::Finish { .. } => unreachable!(),
        }
        true
    }

    fn pending_paths(&self) -> Vec<String> {
        let mut paths: Vec<PathBuf> = Vec::new();
        for step in &self.steps {
            if step.state == StepState::Restored {
                continue;
            }
            let from = Path::new(&step.from);
            let to = Path::new(&step.to);
            if matches!(step.state, StepState::Pending | StepState::Restoring)
                && (!fingerprint(to).is_ok_and(|f| f.identity == step.target_identity())
                    || (fingerprint(from).is_ok_and(|f| f.identity == step.target_identity())
                        && !platform::has_exact_name(to).unwrap_or(false)))
            {
                continue;
            }
            if !paths.iter().any(|path| path == from) {
                paths.push(from.to_owned());
            }
            if step.exchanged_identity.is_some() && !paths.iter().any(|path| path == to) {
                paths.push(to.to_owned());
            }
            for path in &mut paths {
                if let Ok(rest) = path.strip_prefix(from) {
                    *path = if rest.as_os_str().is_empty() {
                        to.to_owned()
                    } else {
                        to.join(rest)
                    };
                } else if let Some(rest) = path
                    .strip_prefix(to)
                    .ok()
                    .filter(|_| step.exchanged_identity.is_some())
                {
                    *path = if rest.as_os_str().is_empty() {
                        from.to_owned()
                    } else {
                        from.join(rest)
                    };
                }
            }
        }
        paths.sort();
        paths.dedup();
        paths
            .into_iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect()
    }
}
