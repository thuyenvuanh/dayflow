//! M3: every write of the app goes through here (`prepare` + `save`, or
//! `save_op` when the cached copy lacks an ETag). The state is pure: the app
//! turns [`Send`] into an `iced::Task` and feeds the result back to
//! [`Writes::finish`], which updates the optimistic layer and the cache and
//! tells the UI what happened ([`Reaction`]).

use std::collections::HashMap;

use chrono::Utc;
use chrono_tz::Tz;
use dayflow_caldav::{
    CalDavClient, EditError, Error, ErrorKind, Prepared, SaveCtx, SaveError, SaveOp, Saved,
    SyncAction, SyncState, prepare,
};
use dayflow_core::change::Target;
use dayflow_core::pending::PendingWrites;
use dayflow_core::{EventResource, OccKey};
use url::Url;

/// Who waits for the result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// The form stays open ("Đang lưu…") until the result arrives.
    Form,
    /// No form (delete from the popover): errors become a floating notice.
    Quick,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Create,
    Edit,
    Move,
    Delete,
}

impl Kind {
    pub fn of(op: &SaveOp) -> Self {
        match op {
            SaveOp::Create { .. } | SaveOp::Duplicate { .. } => Self::Create,
            SaveOp::Edit { .. } => Self::Edit,
            SaveOp::Move { .. } => Self::Move,
            SaveOp::Delete | SaveOp::DeleteOccurrence(_) => Self::Delete,
        }
    }
}

/// One write in flight.
#[derive(Debug, Clone)]
pub struct Job {
    pub origin: Origin,
    pub kind: Kind,
    /// The resource before the write (`None` for a create, even a duplicate).
    pub before: Option<EventResource>,
    /// The resource `op` was prepared from (the source of a duplicate), for "Thử lại".
    pub source: Option<EventResource>,
    /// What was asked, kept for "Thử lại".
    pub op: SaveOp,
    /// V9: move to this calendar once the edit succeeded.
    pub then_move: Option<Url>,
}

/// The request to run for a started job.
#[derive(Debug, Clone)]
pub enum Send {
    /// Patched already; the view shows `after` meanwhile.
    Prepared(Box<Prepared>),
    /// No ETag in the cache (V10): `save_op` reads it first; no optimistic layer.
    SaveOp {
        current: Option<Box<EventResource>>,
        op: Box<SaveOp>,
    },
}

/// Why a write did not go through, as the owner reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// `403` on a write.
    ReadOnly,
    /// `MOVE` answered `412`: the destination already has this file.
    MoveExists,
    /// Another refusal (`400`, `409`, missing ETag...).
    Rejected(Option<u16>),
    /// Network, server or setup problem; worth a retry.
    Unreachable(ErrorKind),
    /// `401`.
    Auth,
    /// The series has a "this and following" change (V5).
    UnsupportedRange,
    /// The cached copy no longer matches what the form locked (alarms, a
    /// vanished occurrence): reload and reopen.
    Stale,
    /// Should not happen when the form locks correctly; logged.
    Bug,
}

impl Failure {
    pub fn retryable(&self) -> bool {
        matches!(self, Self::Unreachable(_))
    }

    /// Banner text. `dest` names the calendar of a move.
    pub fn message(&self, dest: Option<&str>) -> String {
        match self {
            Self::ReadOnly => "Lịch này chỉ đọc. Chọn lịch khác.".into(),
            Self::MoveExists => format!("Lịch “{}” đã có event này.", dest.unwrap_or("đích")),
            Self::Rejected(Some(s)) => format!("Server không nhận bản ghi (HTTP {s})."),
            Self::Rejected(None) => "Server không nhận bản ghi (thiếu ETag).".into(),
            Self::Unreachable(kind) => format!(
                "Không lưu được: {}.",
                match kind {
                    ErrorKind::Offline => "không kết nối được server",
                    ErrorKind::Config => "không tìm thấy event hoặc lịch trên server",
                    _ => "server trả lỗi",
                }
            ),
            Self::Auth => "Server từ chối mật khẩu".into(),
            Self::UnsupportedRange => {
                "Chuỗi này được sửa theo kiểu 'các lần sau' trên iPhone, hãy sửa trên iPhone."
                    .into()
            }
            Self::Stale => "Event vừa đổi trên server. Đã tải lại; đóng form và mở lại.".into(),
            Self::Bug => "Không lưu được. Đã ghi log.".into(),
        }
    }
}

/// What a result means, before touching any state. Pure.
#[derive(Debug, Clone)]
pub enum Outcome {
    Saved(Box<Saved>),
    /// `fresh: None` = deleted on the server.
    Conflict(Option<Box<EventResource>>),
    Failed(Failure),
}

pub fn classify(kind: Kind, result: Result<Saved, SaveError>) -> Outcome {
    let err = match result {
        Ok(s) => return Outcome::Saved(Box::new(s)),
        Err(e) => e,
    };
    match err {
        SaveError::Conflict { fresh } => Outcome::Conflict(fresh),
        SaveError::Dav(Error::Forbidden) => Outcome::Failed(Failure::ReadOnly),
        SaveError::Dav(Error::Rejected { status: 412 }) if kind == Kind::Move => {
            Outcome::Failed(Failure::MoveExists)
        }
        SaveError::Dav(Error::Rejected { status }) => {
            Outcome::Failed(Failure::Rejected(Some(status)))
        }
        SaveError::Dav(Error::NoEtag) => Outcome::Failed(Failure::Rejected(None)),
        // V13: the resource is gone: same as a conflict with a deleted event.
        SaveError::Dav(Error::NotFound { .. }) if matches!(kind, Kind::Edit | Kind::Move) => {
            Outcome::Conflict(None)
        }
        SaveError::Dav(Error::Unauthorized) => Outcome::Failed(Failure::Auth),
        SaveError::Dav(e) => Outcome::Failed(Failure::Unreachable(e.kind())),
        SaveError::Edit(EditError::UnsupportedRange) => Outcome::Failed(Failure::UnsupportedRange),
        SaveError::Edit(
            EditError::MultipleAlarms | EditError::UnsupportedAlarm | EditError::OccurrenceGone,
        ) => Outcome::Failed(Failure::Stale),
        SaveError::Edit(e) => {
            tracing::error!("write refused by the patcher (bug): {e}");
            Outcome::Failed(Failure::Bug)
        }
    }
}

/// What the UI should do after a result.
#[derive(Debug, Clone)]
pub enum Reaction {
    /// The write is on the server. `key` selects the saved event.
    Done {
        origin: Origin,
        key: Option<OccKey>,
        /// V9: the edit is saved, the move is still to do (with this copy).
        then_move: Option<(Url, Box<EventResource>)>,
    },
    Conflict {
        origin: Origin,
        fresh: Option<Box<EventResource>>,
    },
    Failed {
        origin: Origin,
        kind: Kind,
        failure: Failure,
        /// For "Thử lại" without a form.
        retry: Option<(SaveOp, Option<Box<EventResource>>)>,
    },
}

#[derive(Debug, Default)]
pub struct Writes {
    pub pending: PendingWrites,
    jobs: HashMap<u64, Job>,
}

impl Writes {
    /// Start `op` on `current` (V2: the form's snapshot, not the cache).
    /// `Err` = the patch itself failed; nothing was started.
    pub fn begin(
        &mut self,
        op: SaveOp,
        current: Option<&EventResource>,
        origin: Origin,
        then_move: Option<Url>,
        local_tz: Tz,
    ) -> Result<(u64, Send), SaveError> {
        let ctx = SaveCtx {
            now: Utc::now(),
            local_tz,
        };
        let kind = Kind::of(&op);
        let id = self.pending.next_op();
        // A duplicate only reads its source: it needs no ETag, and the source
        // is not replaced, hidden or removed by the write (X5).
        let before = if kind == Kind::Create { None } else { current };
        let no_etag = before.is_some_and(|c| c.etag.as_deref().is_none_or(|e| e.trim().is_empty()));
        let send = if no_etag {
            Send::SaveOp {
                current: current.cloned().map(Box::new),
                op: Box::new(op.clone()),
            }
        } else {
            let prepared = prepare(current, &op, &ctx)?;
            self.pending.begin(id, before, prepared.after.clone());
            Send::Prepared(Box::new(prepared))
        };
        self.jobs.insert(
            id,
            Job {
                origin,
                kind,
                before: before.cloned(),
                source: current.cloned(),
                op,
                then_move,
            },
        );
        Ok((id, send))
    }

    /// A write on `href` is running (its Sửa/Xoá buttons are off).
    pub fn is_pending(&self, href: &Url) -> bool {
        self.pending.is_pending(href)
            || self
                .jobs
                .values()
                .any(|j| j.before.as_ref().is_some_and(|b| &b.href == href))
    }

    /// Apply the result of job `id` to the layer and the cache. `None` for a
    /// job that is not known (a stale result). Returned sync actions must run.
    pub fn finish(
        &mut self,
        id: u64,
        result: Result<Saved, SaveError>,
        sync: &mut SyncState,
    ) -> Option<(Reaction, Vec<SyncAction>)> {
        let job = self.jobs.remove(&id)?;
        let mut actions = Vec::new();
        let outcome = classify(job.kind, result);
        let reaction = match outcome {
            Outcome::Saved(saved) => {
                let saved = *saved;
                self.pending.commit(id);
                if let Some(b) = &job.before {
                    let gone = match job.kind {
                        Kind::Move => true,
                        Kind::Delete => saved.fresh.is_none(),
                        _ => false,
                    };
                    if gone {
                        sync.remove(&b.calendar, &b.href);
                    }
                }
                let mut key = None;
                let mut then_move = None;
                if let Some(fresh) = saved.fresh {
                    key = saved_key(&job, &fresh);
                    then_move = job.then_move.clone().map(|d| (d, Box::new(fresh.clone())));
                    sync.upsert(fresh);
                }
                if saved.needs_reload {
                    actions = sync.refresh(false);
                }
                Reaction::Done {
                    origin: job.origin,
                    key,
                    then_move,
                }
            }
            Outcome::Conflict(fresh) => {
                self.pending.rollback(id);
                match (&fresh, &job.before) {
                    (Some(f), _) => sync.upsert((**f).clone()),
                    (None, Some(b)) => sync.remove(&b.calendar, &b.href),
                    (None, None) => {}
                }
                Reaction::Conflict {
                    origin: job.origin,
                    fresh,
                }
            }
            Outcome::Failed(failure) => {
                self.pending.rollback(id);
                match failure {
                    Failure::Auth => sync.on_write_auth_failed(),
                    Failure::Stale => actions = sync.refresh(false),
                    _ => {}
                }
                Reaction::Failed {
                    origin: job.origin,
                    kind: job.kind,
                    retry: failure
                        .retryable()
                        .then(|| (job.op.clone(), job.source.clone().map(Box::new))),
                    failure,
                }
            }
        };
        Some((reaction, actions))
    }
}

/// Which occurrence to select after a successful write.
fn saved_key(job: &Job, fresh: &EventResource) -> Option<OccKey> {
    match (&job.op, job.kind) {
        (SaveOp::Edit { target, .. }, _) => Some(OccKey {
            href: fresh.href.clone(),
            recurrence_id: match target {
                Target::Master => None,
                Target::Occurrence(r) => Some(r.clone()),
            },
        }),
        (_, Kind::Create | Kind::Move) if !fresh.is_recurring() => Some(OccKey {
            href: fresh.href.clone(),
            recurrence_id: None,
        }),
        _ => None,
    }
}

/// The network part of a job, for `Task::perform`.
pub async fn run(client: CalDavClient, send: Send, local_tz: Tz) -> Result<Saved, SaveError> {
    match send {
        Send::Prepared(p) => client.save(&p).await,
        Send::SaveOp { current, op } => {
            let ctx = SaveCtx {
                now: Utc::now(),
                local_tz,
            };
            client.save_op(current.as_deref(), &op, &ctx).await
        }
    }
}

#[cfg(test)]
mod tests;
