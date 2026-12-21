//! M3 wiring: the event form, delete / conflict / discard dialogs, and the
//! write results (`write_driver`) inside the main screen.

use chrono::{NaiveDateTime, NaiveTime, Utc};
use dayflow_caldav::{SaveError, SaveOp, Saved, SyncStatus};
use dayflow_core::change::{ConflictRow, EventChange, Target, conflict_rows};
use dayflow_core::{EventResource, OccKey};
use iced::Task;
use url::Url;

use super::{Dayflow, MainState, Message, Screen};
use crate::sync_driver;
use crate::ui::dialogs;
use crate::ui::form::{self, EditTarget, FormBanner, FormState, Menu, Submission, next_quarter};
use crate::ui::grid::SAVING;
use crate::ui::kit::banner::Severity;
use crate::ui::kit::focus::FocusId;
use crate::ui::kit::notice::TTL;
use crate::write_driver::{self, Failure, Kind, Origin, Reaction, classify};

/// A dialog over the main screen (or over the form).
#[derive(Debug, Clone)]
pub enum Modal {
    Delete {
        title: String,
        /// "Thứ Năm 10/12" for one occurrence.
        day: Option<String>,
        op: SaveOp,
        current: Box<EventResource>,
        from_form: bool,
    },
    /// A task (VTODO) is being deleted.
    DeleteTodo {
        title: String,
        href: Url,
        from_form: bool,
    },
    Discard,
    Conflict {
        summary: String,
        rows: Vec<ConflictRow>,
        fresh: Box<EventResource>,
        mine: EventChange,
    },
    /// The event was deleted elsewhere while the form was open.
    Deleted,
    /// First time the window is closed with reminders on (P1-NOTIF).
    CloseAsk,
}

#[derive(Debug, Clone)]
pub enum ModalMsg {
    Cancel,
    Confirm,
    /// "Thoát hẳn" of the close dialog.
    Quit,
}

/// Why "Sửa"/"Xoá"/"Tạo" are off right now, if they are.
pub fn write_blocker(m: &MainState) -> Option<&'static str> {
    match m.sync.status {
        SyncStatus::Offline { .. } => Some("Đang ngoại tuyến"),
        SyncStatus::AuthFailed => Some("Server từ chối mật khẩu"),
        SyncStatus::NotConfigured => Some("Chưa kết nối server"),
        _ if m.sync.calendars.is_empty() => Some("Đang tải lịch…"),
        _ => None,
    }
}

impl MainState {
    pub fn resource(&self, href: &Url) -> Option<&EventResource> {
        self.sync.resources().find(|r| &r.href == href)
    }

    /// Reason the Sửa/Xoá buttons of `key` are off (V5, V14, offline).
    pub fn edit_blocker(&self, key: &OccKey) -> Option<&'static str> {
        if self.is_todo(key) {
            return self.todo_blocker(&key.href);
        }
        if let Some(r) = write_blocker(self) {
            return Some(r);
        }
        if self.writes.is_pending(&key.href) {
            return Some(SAVING);
        }
        match self.resource(&key.href) {
            None => Some(SAVING),
            Some(r) if r.overrides.iter().any(|o| o.range_this_and_future) => {
                Some("Chuỗi này được sửa kiểu 'các lần sau' trên iPhone, hãy sửa trên iPhone")
            }
            Some(_) => None,
        }
    }

    pub fn modal_open(&self) -> bool {
        self.form.is_some() || self.modal.is_some() || self.todo.form.is_some()
    }
}

pub(super) fn delay(id: u64) -> Task<Message> {
    Task::perform(
        async move {
            tokio::time::sleep(TTL).await;
        },
        move |_| Message::NoticeExpired(id),
    )
}

impl Dayflow {
    fn main_mut(&mut self) -> Option<&mut MainState> {
        match &mut self.screen {
            Screen::Main(m) => Some(m),
            Screen::Setup(_) => None,
        }
    }

    /// Move keyboard focus to `id` (ring visible) and give text fields real focus.
    pub(super) fn focus_form(&mut self, id: FocusId) -> Task<Message> {
        if let Some(m) = self.main_mut() {
            m.focus.refocus_visible(id);
        }
        iced_focus(id)
    }

    pub(super) fn open_create(&mut self) -> Task<Message> {
        self.open_create_at(None)
    }

    /// The create form, on `range` when the owner picked one in the grid (INT-6).
    pub(super) fn open_create_at(
        &mut self,
        range: Option<(NaiveDateTime, NaiveDateTime)>,
    ) -> Task<Message> {
        let tz = self.zone.tz;
        let today = self.today;
        let fallback = self.zone.fallback;
        let last = self.config.ui.last_calendar.clone();
        let hidden = self.config.ui.hidden_calendars.clone();
        let Some(m) = self.main_mut() else {
            return Task::none();
        };
        if m.modal_open() || write_blocker(m).is_some() || fallback {
            return Task::none();
        }
        // Plan mode creates on tomorrow (PRP section 7).
        let day = if let Some(p) = &m.plan {
            p.tomorrow()
        } else if m.days.contains(&today) {
            today
        } else {
            m.days.first().copied().unwrap_or(today)
        };
        let start = if day == today {
            next_quarter(Utc::now().with_timezone(&tz).naive_local())
        } else {
            day.and_time(NaiveTime::from_hms_opt(9, 0, 0).expect("valid time"))
        };
        let cals = &m.sync.calendars;
        let calendar = last
            .filter(|u| cals.iter().any(|c| &c.url == u))
            .or_else(|| {
                cals.iter()
                    .find(|c| !hidden.contains(&c.url))
                    .or(cals.first())
                    .map(|c| c.url.clone())
            });
        let Some(calendar) = calendar else {
            return Task::none();
        };
        let f = match range {
            Some((s, e)) => FormState::create_range(s, e, calendar, false),
            None => FormState::create(start, calendar, false),
        };
        m.pending_create = range;
        self.show_form(f)
    }

    pub(super) fn open_edit(&mut self) -> Task<Message> {
        let tz = self.zone.tz;
        let fallback = self.zone.fallback;
        let Some(m) = self.main_mut() else {
            return Task::none();
        };
        let Some(key) = m.selected.clone() else {
            return Task::none();
        };
        if m.modal_open() || m.edit_blocker(&key).is_some() || m.plan_read_only(&key) {
            return Task::none();
        }
        let Some(res) = m.resource(&key.href).cloned() else {
            return Task::none();
        };
        let Some(base) = res.occurrence_data(&key, &tz) else {
            tracing::warn!("occurrence not found in its resource; refreshing");
            return Task::none();
        };
        let f = FormState::edit(
            EditTarget {
                key,
                snapshot: res,
                base,
            },
            &tz,
            fallback,
        );
        self.show_form(f)
    }

    fn show_form(&mut self, f: FormState) -> Task<Message> {
        let Some(m) = self.main_mut() else {
            return Task::none();
        };
        m.popover = None;
        m.focus.open_dialog(&f.focus_items());
        m.form = Some(Box::new(f));
        iced_focus(form::ids::TITLE)
    }

    fn close_form(&mut self) {
        if let Some(m) = self.main_mut()
            && m.form.take().is_some()
        {
            m.focus.close_dialog();
            m.pending_create = None;
        }
    }

    pub(super) fn open_modal(&mut self, modal: Modal) -> Task<Message> {
        let Some(m) = self.main_mut() else {
            return Task::none();
        };
        m.focus
            .open_dialog(&[dialogs::ids::CANCEL, dialogs::ids::CONFIRM]);
        m.modal = Some(modal);
        iced_focus(form::ids::NONE)
    }

    fn close_modal(&mut self) -> Task<Message> {
        let Some(m) = self.main_mut() else {
            return Task::none();
        };
        if m.modal.take().is_some() {
            m.focus.close_dialog();
        }
        match m.focus.current() {
            Some(id) if form::ids::is_text(id) || crate::ui::todo_form::ids::is_text(id) => {
                iced_focus(id)
            }
            _ => Task::none(),
        }
    }

    /// "Xoá" in the popover (`from_form = false`) or the form footer.
    pub(super) fn ask_delete(&mut self, from_form: bool) -> Task<Message> {
        let tz = self.zone.tz;
        let Some(m) = self.main_mut() else {
            return Task::none();
        };
        let (key, current) = if from_form {
            match m.form.as_ref().and_then(|f| f.edit_target()) {
                Some(t) => (t.key.clone(), t.snapshot.clone()),
                None => return Task::none(),
            }
        } else {
            let Some(key) = m.selected.clone() else {
                return Task::none();
            };
            if m.modal_open() || m.edit_blocker(&key).is_some() || m.plan_read_only(&key) {
                return Task::none();
            }
            match m.resource(&key.href) {
                Some(r) => (key, r.clone()),
                None => return Task::none(),
            }
        };
        let summary = current
            .occurrence_data(&key, &tz)
            .map(|d| d.summary)
            .unwrap_or_default();
        let (op, day) = match &key.recurrence_id {
            Some(rid) => {
                let day = match rid {
                    dayflow_core::EventTime::Date(d) => Some(*d),
                    other => other.to_utc(&tz).map(|u| u.with_timezone(&tz).date_naive()),
                };
                (
                    SaveOp::DeleteOccurrence(rid.clone()),
                    day.map(form::occurrence_label),
                )
            }
            None => (SaveOp::Delete, None),
        };
        m.popover = None;
        self.open_modal(Modal::Delete {
            title: dialogs::delete_title(&summary, key.recurrence_id.is_some()),
            day,
            op,
            current: Box::new(current),
            from_form,
        })
    }

    pub(super) fn update_modal(&mut self, msg: ModalMsg) -> Task<Message> {
        let modal = self.main_mut().and_then(|m| m.modal.clone());
        let Some(modal) = modal else {
            return Task::none();
        };
        let close = self.close_modal();
        match (modal, msg) {
            (_, ModalMsg::Cancel) => close,
            (Modal::CloseAsk, ModalMsg::Confirm) => Task::batch([close, self.close_answered(true)]),
            (Modal::CloseAsk, ModalMsg::Quit) => Task::batch([close, self.close_answered(false)]),
            (_, ModalMsg::Quit) => close,
            (
                Modal::DeleteTodo {
                    href, from_form, ..
                },
                ModalMsg::Confirm,
            ) => self.confirm_todo_delete(href, from_form),
            (Modal::Discard, ModalMsg::Confirm) => {
                self.close_form();
                self.close_todo_form();
                Task::none()
            }
            (
                Modal::Delete {
                    op,
                    current,
                    from_form,
                    ..
                },
                ModalMsg::Confirm,
            ) => {
                if from_form {
                    self.close_form();
                }
                if let Some(m) = self.main_mut() {
                    m.selected = None;
                }
                self.start_write(op, Some(*current), Origin::Quick, None)
            }
            (Modal::Conflict { fresh, mine, .. }, ModalMsg::Confirm) => {
                // "Áp lại và lưu": the owner saw the differences in the table,
                // so the re-applied edit is saved right away (owner, PR #27).
                let tz = self.zone.tz;
                let items = self.main_mut().and_then(|m| {
                    let f = m.form.as_mut()?;
                    let key = f.edit_target()?.key.clone();
                    let base = fresh.occurrence_data(&key, &tz)?;
                    f.reapply(*fresh, base, &mine, &tz);
                    Some(f.focus_items())
                });
                match (items, self.main_mut()) {
                    (Some(items), Some(m)) => {
                        m.focus.set_items(&items);
                        self.save_form()
                    }
                    _ => Task::none(),
                }
            }
            (Modal::Deleted, ModalMsg::Confirm) => {
                // "Tạo lại từ chỉnh sửa của tôi".
                if let Some(m) = self.main_mut()
                    && let Some(f) = m.form.take()
                {
                    let f = f.into_create();
                    m.focus.set_items(&f.focus_items());
                    m.form = Some(Box::new(f));
                }
                Task::none()
            }
        }
    }

    /// Conflict dialog: "Xem bản mới" closes everything and selects the event.
    pub(super) fn view_fresh(&mut self) -> Task<Message> {
        let key = self
            .main_mut()
            .and_then(|m| m.form.as_ref()?.edit_target().map(|t| t.key.clone()));
        let t = self.close_modal();
        self.close_form();
        if let Some(m) = self.main_mut() {
            m.selected = key;
            m.popover = None;
        }
        self.rebuild();
        t
    }

    pub(super) fn update_form(&mut self, msg: form::Msg) -> Task<Message> {
        let Some(m) = self.main_mut() else {
            return Task::none();
        };
        let Some(f) = m.form.as_mut() else {
            return Task::none();
        };
        let action = f.update(msg);
        let items = f.focus_items();
        m.focus.set_items(&items);
        match action {
            form::Action::None => Task::none(),
            form::Action::Focus(id) => self.focus_form(id),
            form::Action::Save => self.save_form(),
            form::Action::Cancel => {
                let dirty = m.form.as_ref().is_some_and(|f| f.is_dirty());
                if m.form.as_ref().is_some_and(|f| f.saving) {
                    Task::none()
                } else if dirty {
                    self.open_modal(Modal::Discard)
                } else {
                    self.close_form();
                    Task::none()
                }
            }
            form::Action::Delete => self.ask_delete(true),
        }
    }

    fn save_form(&mut self) -> Task<Message> {
        let tz = self.zone.tz;
        let Some(m) = self.main_mut() else {
            return Task::none();
        };
        let Some(f) = m.form.as_mut() else {
            return Task::none();
        };
        if f.saving {
            return Task::none();
        }
        f.normalise();
        f.open = None;
        let Some(fields) = f.validate(&tz) else {
            let (s, e) = if f.all_day {
                (form::ids::START_DATE, form::ids::END_DATE)
            } else {
                (form::ids::START_TIME, form::ids::END_TIME)
            };
            let first = f.errors.first_stop(s, e);
            let first = match first {
                Some(form::ids::START_TIME)
                    if f.errors
                        .start
                        .as_deref()
                        .is_some_and(|x| x.contains("ngày")) =>
                {
                    Some(form::ids::START_DATE)
                }
                Some(form::ids::END_TIME)
                    if f.errors.end.as_deref().is_some_and(|x| x.contains("ngày")) =>
                {
                    Some(form::ids::END_DATE)
                }
                other => other,
            };
            return first.map_or_else(Task::none, |id| self.focus_form(id));
        };
        let Some(sub) = f.submission(&fields, &tz) else {
            return Task::none();
        };
        let (op, current, then_move) = match sub {
            Submission::Unchanged => {
                self.close_form();
                return Task::none();
            }
            Submission::Create { calendar, event } => {
                self.config.ui.last_calendar = Some(calendar.clone());
                (SaveOp::Create { calendar, event }, None, None)
            }
            Submission::Edit { change, move_to } => {
                let Some(t) = f.edit_target() else {
                    return Task::none();
                };
                let current = t.snapshot.clone();
                if change.is_empty() {
                    let dest = move_to.clone().unwrap_or_else(|| current.calendar.clone());
                    (SaveOp::Move { dest }, Some(current), None)
                } else {
                    (
                        SaveOp::Edit {
                            target: Target::from(&t.key),
                            change,
                        },
                        Some(current),
                        move_to,
                    )
                }
            }
        };
        if let SaveOp::Move { dest } = &op {
            self.config.ui.last_calendar = Some(dest.clone());
        }
        let save_cfg = self.save_config();
        let write = self.start_write(op, current, Origin::Form, then_move);
        Task::batch([write, save_cfg])
    }

    /// Prepare + send one write; the result comes back as `Message::Saved`.
    pub(super) fn start_write(
        &mut self,
        op: SaveOp,
        current: Option<EventResource>,
        origin: Origin,
        then_move: Option<Url>,
    ) -> Task<Message> {
        let tz = self.zone.tz;
        let Some(m) = self.main_mut() else {
            return Task::none();
        };
        let kind = Kind::of(&op);
        match m.writes.begin(op, current.as_ref(), origin, then_move, tz) {
            Ok((id, send)) => {
                // INT-4/5: the copy is selected right away, ready to drag.
                if origin == Origin::Quick
                    && kind == Kind::Create
                    && let write_driver::Send::Prepared(p) = &send
                    && let Some(href) = p.after_href()
                {
                    m.selected = Some(OccKey {
                        href: href.clone(),
                        recurrence_id: None,
                    });
                    m.popover = None;
                }
                if origin == Origin::Form
                    && let Some(f) = m.form.as_mut()
                {
                    f.saving = true;
                    f.banner = None;
                    f.open = None;
                }
                let client = m.client.clone();
                self.rebuild();
                Task::perform(write_driver::run(client, send, tz), move |result| {
                    Message::Saved(id, Box::new(result))
                })
            }
            Err(e) => {
                // The patch failed locally: nothing was sent.
                let failure = match classify(kind, Err(e)) {
                    write_driver::Outcome::Failed(f) => f,
                    _ => Failure::Bug,
                };
                self.report_failure(origin, kind, failure, None)
            }
        }
    }

    fn report_failure(
        &mut self,
        origin: Origin,
        kind: Kind,
        failure: Failure,
        retry: Option<(SaveOp, Option<Box<EventResource>>)>,
    ) -> Task<Message> {
        let Some(m) = self.main_mut() else {
            return Task::none();
        };
        match origin {
            Origin::Form => {
                let dest_name = m.form.as_ref().and_then(|f| {
                    m.sync
                        .calendars
                        .iter()
                        .find(|c| c.url == f.calendar)
                        .map(|c| c.display_name.clone())
                });
                if let Some(f) = m.form.as_mut() {
                    f.saving = false;
                    let after_edit = kind == Kind::Move && f.moving_after_edit;
                    f.moving_after_edit = false;
                    let title = if after_edit {
                        format!(
                            "Đã lưu thay đổi nhưng chưa chuyển được sang lịch “{}”.",
                            dest_name.as_deref().unwrap_or("đích")
                        )
                    } else {
                        failure.message(dest_name.as_deref())
                    };
                    f.banner = Some(FormBanner {
                        severity: Severity::Critical,
                        title,
                        retry: after_edit || failure.retryable(),
                    });
                }
                Task::none()
            }
            Origin::Quick => {
                let (title, action) = if failure.retryable() {
                    m.retry = retry;
                    let title = if kind == Kind::Create {
                        "Không tạo được bản sao."
                    } else {
                        "Không lưu được. Đã hoàn tác."
                    };
                    (
                        title.to_owned(),
                        Some(("Thử lại".to_owned(), Message::RetryWrite)),
                    )
                } else {
                    (failure.message(None), None)
                };
                let id = m.notices.push(Severity::Critical, title, action);
                delay(id)
            }
        }
    }

    pub(super) fn on_saved(&mut self, id: u64, result: Result<Saved, SaveError>) -> Task<Message> {
        let tz = self.zone.tz;
        let Some(m) = self.main_mut() else {
            return Task::none();
        };
        let Some((reaction, actions)) = m.writes.finish(id, result, &mut m.sync) else {
            return Task::none(); // stale result
        };
        let sync_task = sync_driver::run(actions, &m.client, Message::Sync);
        let ui = match reaction {
            Reaction::Done {
                origin: Origin::Form,
                key,
                then_move: Some((dest, fresh)),
            } => {
                // V9: the edit is saved; now move it with the fresh ETag.
                if let Some(f) = m.form.as_mut() {
                    let k = key.unwrap_or_else(|| OccKey {
                        href: fresh.href.clone(),
                        recurrence_id: None,
                    });
                    if let Some(base) = fresh.occurrence_data(&k, &tz) {
                        f.rebase(*fresh.clone(), base);
                    }
                    f.moving_after_edit = true;
                }
                self.start_write(SaveOp::Move { dest }, Some(*fresh), Origin::Form, None)
            }
            Reaction::Done {
                origin: Origin::Form,
                key,
                ..
            } => {
                self.close_form();
                if let Some(m) = self.main_mut() {
                    m.selected = key;
                    m.popover = None;
                }
                Task::none()
            }
            Reaction::Done { .. } => Task::none(),
            Reaction::Conflict {
                origin: Origin::Form,
                fresh,
                ..
            } => self.open_conflict(fresh),
            Reaction::Conflict { fresh, .. } => {
                let text = if fresh.is_some() {
                    "Event vừa đổi trên thiết bị khác. Đã tải bản mới."
                } else {
                    "Event đã bị xoá trên thiết bị khác."
                };
                let nid = m.notices.push(Severity::Warning, text, None);
                delay(nid)
            }
            Reaction::Failed {
                origin,
                kind,
                failure,
                retry,
            } => self.report_failure(origin, kind, failure, retry),
        };
        self.rebuild();
        Task::batch([sync_task, ui])
    }

    fn open_conflict(&mut self, fresh: Option<Box<EventResource>>) -> Task<Message> {
        let tz = self.zone.tz;
        let Some(m) = self.main_mut() else {
            return Task::none();
        };
        let Some(f) = m.form.as_mut() else {
            return Task::none();
        };
        f.saving = false;
        f.moving_after_edit = false;
        let fields = f.validate(&tz);
        let modal = match (fresh, f.edit_target(), fields) {
            (Some(fresh), Some(t), Some(fields)) => {
                match fresh.occurrence_data(&t.key, &tz) {
                    Some(new_base) => {
                        let mine = EventChange::diff(&t.base, &fields, &tz);
                        Modal::Conflict {
                            summary: new_base.summary.clone(),
                            rows: conflict_rows(&mine, &t.base, &new_base, &tz),
                            fresh,
                            mine,
                        }
                    }
                    // The occurrence was deleted on the phone.
                    None => Modal::Deleted,
                }
            }
            _ => Modal::Deleted,
        };
        self.open_modal(modal)
    }

    pub(super) fn retry_write(&mut self) -> Task<Message> {
        let Some(m) = self.main_mut() else {
            return Task::none();
        };
        m.notices.dismiss();
        let Some((op, current)) = m.retry.take() else {
            return Task::none();
        };
        self.start_write(op, current.map(|c| *c), Origin::Quick, None)
    }

    /// ↑/↓/←/→ while the form is open. Menus and the picker take them
    /// directly; a time field needs to know which text field has focus.
    pub(super) fn form_arrow(&mut self, dx: i64, dy: i64) -> Task<Message> {
        let Some(m) = self.main_mut() else {
            return Task::none();
        };
        if m.modal.is_some() {
            return Task::none();
        }
        let calendars: Vec<Url> = m.sync.calendars.iter().map(|c| c.url.clone()).collect();
        let Some(f) = m.form.as_mut() else {
            return Task::none();
        };
        if f.open == Some(Menu::Calendar) {
            if dy != 0 {
                let at = calendars.iter().position(|u| *u == f.calendar);
                if let Some(i) = crate::ui::kit::select::step_menu(at, calendars.len(), dy as isize)
                {
                    f.calendar = calendars[i].clone();
                }
            }
            return Task::none();
        }
        if f.open.is_some() {
            f.arrow(None, dx, dy);
            return Task::none();
        }
        if dy == 0 {
            return Task::none();
        }
        find_focused().map(move |id| Message::FocusedArrow(id, dy))
    }

    pub(super) fn form_focused_arrow(&mut self, id: iced::widget::Id, dy: i64) -> Task<Message> {
        let Some(m) = self.main_mut() else {
            return Task::none();
        };
        let Some(f) = m.form.as_mut() else {
            return Task::none();
        };
        let fid = [form::ids::START_TIME, form::ids::END_TIME]
            .into_iter()
            .find(|s| iced::widget::Id::new(s) == id);
        f.arrow(fid, 0, dy);
        Task::none()
    }

    /// Alt+↓ on a date field opens its month calendar.
    pub(super) fn form_alt_down(&mut self) -> Task<Message> {
        find_focused().map(Message::FocusedAltDown)
    }

    pub(super) fn form_focused_alt_down(&mut self, id: iced::widget::Id) -> Task<Message> {
        let menu = if id == iced::widget::Id::new(form::ids::START_DATE) {
            Menu::StartDate
        } else if id == iced::widget::Id::new(form::ids::END_DATE) {
            Menu::EndDate
        } else {
            return Task::none();
        };
        self.update_form(form::Msg::Toggle(menu))
    }

    /// Enter on the focused stop of the form or of a dialog.
    pub(super) fn form_activate(&mut self) -> Option<Task<Message>> {
        let m = self.main_mut()?;
        let current = m.focus.current().filter(|id| m.focus.ring(id));
        if m.modal.is_some() {
            return match current {
                Some(dialogs::ids::CANCEL) => Some(self.modal_cancel()),
                Some(dialogs::ids::CONFIRM) => Some(self.modal_confirm()),
                _ => Some(Task::none()),
            };
        }
        if m.todo.form.is_some() {
            return self.todo_activate();
        }
        let f = m.form.as_ref()?;
        let open = f.open;
        let id = match open {
            Some(menu) if menu.is_picker() => {
                let d = f.picker_cursor;
                return Some(self.update_form(form::Msg::Pick(d)));
            }
            Some(_) => return Some(self.update_form(form::Msg::CloseMenu)),
            None => current,
        };
        use form::ids::*;
        let msg = match id {
            Some(ALL_DAY) => form::Msg::AllDay,
            Some(CALENDAR) => form::Msg::Toggle(Menu::Calendar),
            Some(TRAVEL) => form::Msg::Toggle(Menu::Travel),
            Some(REMINDER) => form::Msg::Toggle(Menu::Reminder),
            Some(DELETE) => form::Msg::Delete,
            Some(CANCEL) => form::Msg::Cancel,
            Some(SAVE) => form::Msg::Save,
            _ => return Some(Task::none()),
        };
        let task = self.update_form(msg);
        if let (Some(id), Some(m)) = (id, self.main_mut()) {
            m.focus.refocus_visible(id);
        }
        Some(task)
    }

    /// The dialog's left button (also Esc).
    pub(super) fn modal_cancel(&mut self) -> Task<Message> {
        match self.main_mut().and_then(|m| m.modal.as_ref()) {
            // Closing the conflict dialog leaves the form as the owner typed it.
            Some(Modal::Conflict { .. }) => self.view_fresh(),
            Some(Modal::Deleted) => {
                let t = self.close_modal();
                self.close_form();
                t
            }
            _ => self.update_modal(ModalMsg::Cancel),
        }
    }

    pub(super) fn modal_confirm(&mut self) -> Task<Message> {
        self.update_modal(ModalMsg::Confirm)
    }

    /// Esc: innermost first (menu, dialog, form).
    pub(super) fn form_escape(&mut self) -> Option<Task<Message>> {
        let m = self.main_mut()?;
        if m.modal.is_some() {
            // Esc never confirms; on the conflict dialog it just closes it.
            let t = self.close_modal();
            return Some(t);
        }
        if m.todo.form.is_some() {
            return self.todo_escape();
        }
        let f = m.form.as_ref()?;
        if f.open.is_some() {
            return Some(self.update_form(form::Msg::CloseMenu));
        }
        Some(self.update_form(form::Msg::Cancel))
    }

    pub(super) fn form_tab(&mut self, back: bool) -> Option<Task<Message>> {
        let m = self.main_mut()?;
        if !m.modal_open() {
            return None;
        }
        if let Some(f) = m.form.as_mut() {
            f.normalise();
            f.open = None;
        }
        let id = if back { m.focus.prev() } else { m.focus.next() };
        Some(id.map_or_else(Task::none, iced_focus))
    }
}

/// iced focus for text stops; any other stop blurs the text fields.
fn iced_focus(id: FocusId) -> Task<Message> {
    let target = if form::ids::is_text(id) || crate::ui::todo_form::ids::is_text(id) {
        id
    } else {
        form::ids::NONE
    };
    iced::widget::operation::focus(target)
}

fn find_focused() -> Task<iced::widget::Id> {
    iced::advanced::widget::operate(iced::advanced::widget::operation::focusable::find_focused())
}
