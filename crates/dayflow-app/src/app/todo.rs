//! TODO-3/4/5: tasks (VTODO) in the main screen: tick, create, edit, delete.
//!
//! A task write is optimistic: the patched copy (`PreparedTodo::after`) is
//! drawn at once and kept in [`TodoState::overlay`] until the server answers.
//! On failure the overlay is dropped (the row snaps back) and a notice says why.

use std::collections::{HashMap, HashSet};

use chrono::{NaiveDateTime, NaiveTime, Utc};
use dayflow_caldav::{
    EditError, ErrorKind, PreparedTodo, SaveCtx, TodoOp, TodoSaveError, TodoSaved,
};
use dayflow_core::{OccKey, TodoChange, TodoDue, TodoResource};
use iced::Task;
use url::Url;

use super::edit::{Modal, delay, write_blocker};
use super::{Dayflow, MainState, Message, Screen};
use crate::ui::form::next_quarter;
use crate::ui::grid::SAVING;
use crate::ui::kit::banner::Severity;
use crate::ui::todo_form::{self, Action, Submission, TodoForm};

/// The copy of a task the view shows while its write runs.
#[derive(Debug, Clone)]
pub enum Overlay {
    Upsert(Box<TodoResource>),
    Deleted,
}

#[derive(Default)]
pub struct TodoState {
    pub overlay: HashMap<Url, Overlay>,
    /// Ticked while "Hiện đã xong" is off: the row stays until the page changes.
    pub recent_done: HashSet<Url>,
    pub form: Option<Box<TodoForm>>,
}

#[derive(Debug, Clone)]
pub struct Saved {
    pub(super) href: Option<Url>,
    pub(super) calendar: Url,
    pub(super) from_form: bool,
    pub(super) result: Result<TodoSaved, TodoSaveError>,
}

#[derive(Debug, Clone)]
pub enum TodoMsg {
    /// The tick of a row (grid click, `Space`, popover button).
    Tick(Url),
    TickSelected,
    /// "Tạo" > "Tác vụ", key `R`.
    Create,
    EditSelected,
    DeleteSelected,
    Form(todo_form::Msg),
    Saved(Box<Saved>),
    /// Sidebar: show / hide the tasks of a calendar.
    ToggleCalendar(Url),
    /// Sidebar: "Hiện tác vụ đã xong".
    ToggleShowDone,
    /// Sidebar: fold / unfold the "Lịch" (`false`) or "Tác vụ" (`true`) list.
    ToggleSection(bool),
    /// The "Tạo" menu (Sự kiện / Tác vụ) opens or closes.
    CreateMenu,
}

impl MainState {
    /// The task as the view shows it (a running write included).
    pub fn todo(&self, href: &Url) -> Option<TodoResource> {
        match self.todo.overlay.get(href) {
            Some(Overlay::Upsert(t)) => Some((**t).clone()),
            Some(Overlay::Deleted) => None,
            None => self.sync.todos().find(|t| &t.href == href).cloned(),
        }
    }

    pub fn is_todo(&self, key: &OccKey) -> bool {
        self.sync.todos().any(|t| t.href == key.href)
            || matches!(self.todo.overlay.get(&key.href), Some(Overlay::Upsert(_)))
    }

    /// Why a task cannot be dragged / edited now.
    pub fn todo_blocker(&self, href: &Url) -> Option<&'static str> {
        if let Some(r) = write_blocker(self) {
            return Some(r);
        }
        if self.todo.overlay.contains_key(href) {
            return Some(SAVING);
        }
        match self.todo(href) {
            Some(t) if t.data.is_recurring() => Some("Tác vụ lặp lại: đánh dấu xong trên iPhone"),
            Some(_) => None,
            None => Some(SAVING),
        }
    }

    /// Calendars that can hold tasks.
    pub fn task_calendars(&self) -> Vec<&dayflow_core::Calendar> {
        self.sync
            .calendars
            .iter()
            .filter(|c| c.components.todos)
            .collect()
    }
}

fn describe(e: &TodoSaveError) -> String {
    match e {
        TodoSaveError::Conflict { .. } => "Tác vụ vừa đổi ở nơi khác, đã tải bản mới.".into(),
        TodoSaveError::Edit(EditError::WholeSeries) => "Tác vụ lặp lại: sửa trên iPhone.".into(),
        TodoSaveError::Edit(e) => format!("Không lưu được tác vụ: {e}"),
        TodoSaveError::Dav(e) => match e.kind() {
            ErrorKind::Offline => "Đang ngoại tuyến, chưa lưu được tác vụ.".into(),
            ErrorKind::Auth => "Server từ chối mật khẩu, chưa lưu được tác vụ.".into(),
            ErrorKind::Rejected => "Server từ chối lưu tác vụ (lịch chỉ đọc?).".into(),
            _ => format!("Không lưu được tác vụ: {e}"),
        },
    }
}

impl Dayflow {
    fn main_todo(&mut self) -> Option<&mut MainState> {
        match &mut self.screen {
            Screen::Main(m) => Some(m),
            Screen::Setup(_) => None,
        }
    }

    pub(super) fn update_todo(&mut self, msg: TodoMsg) -> Task<Message> {
        match msg {
            TodoMsg::Tick(href) => self.todo_tick(&href),
            TodoMsg::TickSelected => {
                let href = match &self.screen {
                    Screen::Main(m) => m.selected.as_ref().map(|k| k.href.clone()),
                    Screen::Setup(_) => None,
                };
                match href {
                    Some(h) => self.todo_tick(&h),
                    None => Task::none(),
                }
            }
            TodoMsg::Create => self.open_todo_create(None),
            TodoMsg::EditSelected => self.open_todo_edit(),
            TodoMsg::DeleteSelected => self.ask_todo_delete(),
            TodoMsg::Form(msg) => self.update_todo_form(msg),
            TodoMsg::Saved(s) => self.on_todo_saved(*s),
            TodoMsg::ToggleCalendar(url) => {
                let hidden = &mut self.config.ui.hidden_task_calendars;
                if let Some(i) = hidden.iter().position(|u| *u == url) {
                    hidden.remove(i);
                } else {
                    hidden.push(url);
                }
                self.rebuild();
                self.save_config()
            }
            TodoMsg::ToggleShowDone => {
                self.config.ui.show_completed_todos = !self.config.ui.show_completed_todos;
                self.rebuild();
                self.save_config()
            }
            TodoMsg::ToggleSection(tasks) => {
                let ui = &mut self.config.ui;
                if tasks {
                    ui.tasks_collapsed = !ui.tasks_collapsed;
                } else {
                    ui.calendars_collapsed = !ui.calendars_collapsed;
                }
                self.save_config()
            }
            TodoMsg::CreateMenu => {
                if let Some(m) = self.main_todo() {
                    m.create_menu = !m.create_menu;
                }
                Task::none()
            }
        }
    }

    fn todo_notice(&mut self, severity: Severity, text: &str) -> Task<Message> {
        let Some(m) = self.main_todo() else {
            return Task::none();
        };
        let id = m.notices.push(severity, text, None);
        delay(id)
    }

    /// Tick or untick (click, Space, popover).
    pub(super) fn todo_tick(&mut self, href: &Url) -> Task<Message> {
        let show_done = self.config.ui.show_completed_todos;
        let Some(m) = self.main_todo() else {
            return Task::none();
        };
        if m.modal_open() {
            return Task::none();
        }
        if let Some(why) = m.todo_blocker(href) {
            let text = why.to_owned();
            // "Đang lưu…" is a busy cursor, not news.
            return if why == SAVING {
                Task::none()
            } else {
                self.todo_notice(Severity::Warning, &text)
            };
        }
        let Some(current) = m.todo(href) else {
            return Task::none();
        };
        let done = !current.data.is_done();
        if done && !show_done {
            m.todo.recent_done.insert(href.clone());
        }
        let change = TodoChange {
            done: Some(done),
            ..TodoChange::default()
        };
        self.start_todo(TodoOp::Edit(change), Some(current), false)
    }

    /// Patch, show at once, and send.
    fn start_todo(
        &mut self,
        op: TodoOp,
        current: Option<TodoResource>,
        from_form: bool,
    ) -> Task<Message> {
        let local_tz = self.zone.tz;
        let Some(m) = self.main_todo() else {
            return Task::none();
        };
        let ctx = SaveCtx {
            now: Utc::now(),
            local_tz,
        };
        let prepared: PreparedTodo = match dayflow_caldav::prepare_todo(current.as_ref(), &op, &ctx)
        {
            Ok(p) => p,
            Err(e) => {
                let text = describe(&e);
                if let Some(f) = m.todo.form.as_mut() {
                    f.saving = false;
                }
                return self.todo_notice(Severity::Warning, &text);
            }
        };
        if let Some(href) = &prepared.href {
            let overlay = match (&op, &prepared.after) {
                (TodoOp::Delete, _) => Some(Overlay::Deleted),
                (_, Some(after)) => Some(Overlay::Upsert(Box::new(after.clone()))),
                _ => None,
            };
            if let Some(o) = overlay {
                m.todo.overlay.insert(href.clone(), o);
            }
        }
        if let Some(f) = m.todo.form.as_mut() {
            f.saving = true;
        }
        let (href, calendar) = (prepared.href.clone(), prepared.calendar.clone());
        let client = m.client.clone();
        self.rebuild();
        Task::perform(
            async move { client.save_todo(&prepared).await },
            move |result| {
                Message::Todo(TodoMsg::Saved(Box::new(Saved {
                    href: href.clone(),
                    calendar: calendar.clone(),
                    from_form,
                    result,
                })))
            },
        )
    }

    fn on_todo_saved(&mut self, s: Saved) -> Task<Message> {
        let Some(m) = self.main_todo() else {
            return Task::none();
        };
        if let Some(h) = &s.href {
            m.todo.overlay.remove(h);
        }
        let mut notice = None;
        let mut reload = false;
        match s.result {
            Ok(saved) => {
                match saved.fresh {
                    Some(fresh) => {
                        m.todo
                            .recent_done
                            .retain(|h| *h != fresh.href || fresh.data.is_done());
                        m.sync.upsert_todo(fresh);
                    }
                    None => {
                        if let Some(h) = &s.href {
                            m.sync.remove_todo(&s.calendar, h);
                            if m.selected.as_ref().is_some_and(|k| &k.href == h) {
                                m.selected = None;
                                m.popover = None;
                            }
                        }
                    }
                }
                reload = saved.needs_reload;
                if s.from_form {
                    m.todo.form = None;
                    m.focus.close_dialog();
                }
            }
            Err(e) => {
                if let TodoSaveError::Conflict { fresh } = &e {
                    match fresh {
                        Some(f) => m.sync.upsert_todo((**f).clone()),
                        None => {
                            if let Some(h) = &s.href {
                                m.sync.remove_todo(&s.calendar, h);
                            }
                        }
                    }
                }
                if let Some(h) = &s.href {
                    m.todo.recent_done.remove(h);
                }
                if let Some(f) = m.todo.form.as_mut() {
                    f.saving = false;
                }
                notice = Some(describe(&e));
            }
        }
        self.rebuild();
        let mut tasks = Vec::new();
        if let Some(text) = notice {
            tasks.push(self.todo_notice(Severity::Critical, &text));
        }
        if reload {
            tasks.push(self.update(Message::Refresh));
        }
        Task::batch(tasks)
    }

    /// "Tạo" > "Tác vụ", key `R`. `due`: the grid slot when there is one.
    pub(super) fn open_todo_create(&mut self, due: Option<NaiveDateTime>) -> Task<Message> {
        let tz = self.zone.tz;
        let today = self.today;
        let last = self.config.ui.last_calendar.clone();
        let hidden = self.config.ui.hidden_task_calendars.clone();
        let Some(m) = self.main_todo() else {
            return Task::none();
        };
        m.create_menu = false;
        if m.modal_open() || write_blocker(m).is_some() {
            return Task::none();
        }
        let cals = m.task_calendars();
        let Some(calendar) = last
            .filter(|u| cals.iter().any(|c| &c.url == u))
            .or_else(|| {
                cals.iter()
                    .find(|c| !hidden.contains(&c.url))
                    .or(cals.first())
                    .map(|c| c.url.clone())
            })
        else {
            return self.todo_notice(
                Severity::Warning,
                "Chưa có lịch nào hỗ trợ tác vụ trên server.",
            );
        };
        let due = due.unwrap_or_else(|| {
            let day = if let Some(p) = &m.plan {
                p.tomorrow()
            } else if m.days.contains(&today) {
                today
            } else {
                m.days.first().copied().unwrap_or(today)
            };
            if day == today {
                next_quarter(Utc::now().with_timezone(&tz).naive_local())
            } else {
                day.and_time(NaiveTime::from_hms_opt(9, 0, 0).expect("valid time"))
            }
        });
        self.show_todo_form(TodoForm::create(due, calendar))
    }

    pub(super) fn open_todo_edit(&mut self) -> Task<Message> {
        let tz = self.zone.tz;
        let Some(m) = self.main_todo() else {
            return Task::none();
        };
        let Some(key) = m.selected.clone() else {
            return Task::none();
        };
        if m.modal_open() || m.todo_blocker(&key.href).is_some() {
            return Task::none();
        }
        let Some(t) = m.todo(&key.href) else {
            return Task::none();
        };
        self.show_todo_form(TodoForm::edit(&t, &tz))
    }

    fn show_todo_form(&mut self, f: TodoForm) -> Task<Message> {
        let Some(m) = self.main_todo() else {
            return Task::none();
        };
        m.popover = None;
        m.focus.open_dialog(&f.focus_items());
        m.todo.form = Some(Box::new(f));
        iced::widget::operation::focus(todo_form::ids::TITLE)
    }

    pub(super) fn close_todo_form(&mut self) {
        if let Some(m) = self.main_todo()
            && m.todo.form.take().is_some()
        {
            m.focus.close_dialog();
        }
    }

    fn ask_todo_delete(&mut self) -> Task<Message> {
        let Some(m) = self.main_todo() else {
            return Task::none();
        };
        let href = if let Some(f) = &m.todo.form {
            f.editing.as_ref().map(|e| e.href.clone())
        } else {
            m.selected.as_ref().map(|k| k.href.clone())
        };
        let Some(href) = href else {
            return Task::none();
        };
        if m.todo_blocker(&href).is_some() {
            return Task::none();
        }
        let Some(t) = m.todo(&href) else {
            return Task::none();
        };
        let title = crate::ui::dialogs::delete_title(&t.data.summary, false);
        let from_form = m.todo.form.is_some();
        self.open_modal(Modal::DeleteTodo {
            title,
            href,
            from_form,
        })
    }

    /// "Xoá" confirmed.
    pub(super) fn confirm_todo_delete(&mut self, href: Url, from_form: bool) -> Task<Message> {
        let Some(m) = self.main_todo() else {
            return Task::none();
        };
        let Some(current) = m.todo(&href) else {
            return Task::none();
        };
        m.selected = None;
        m.popover = None;
        self.start_todo(TodoOp::Delete, Some(current), from_form)
    }

    pub(super) fn update_todo_form(&mut self, msg: todo_form::Msg) -> Task<Message> {
        let Some(m) = self.main_todo() else {
            return Task::none();
        };
        let Some(f) = m.todo.form.as_mut() else {
            return Task::none();
        };
        let action = f.update(msg);
        let items = f.focus_items();
        m.focus.set_items(&items);
        match action {
            Action::None => Task::none(),
            Action::Focus(id) => iced_focus_todo(id),
            Action::Save => self.save_todo_form(),
            Action::Cancel => {
                if m.todo.form.as_ref().is_some_and(|f| f.saving) {
                    Task::none()
                } else if m.todo.form.as_ref().is_some_and(|f| f.is_dirty()) {
                    self.open_modal(Modal::Discard)
                } else {
                    self.close_todo_form();
                    Task::none()
                }
            }
            Action::Delete => self.ask_todo_delete(),
        }
    }

    fn save_todo_form(&mut self) -> Task<Message> {
        let tz = self.zone.tz;
        let Some(m) = self.main_todo() else {
            return Task::none();
        };
        let Some(f) = m.todo.form.as_mut() else {
            return Task::none();
        };
        if f.saving {
            return Task::none();
        }
        f.open = None;
        let Some(sub) = f.submit(&tz) else {
            let first = if f.errors.title.is_some() {
                todo_form::ids::TITLE
            } else if f.errors.date.is_some() {
                todo_form::ids::DATE
            } else {
                todo_form::ids::TIME
            };
            m.focus.refocus_visible(first);
            return iced_focus_todo(first);
        };
        let editing = f.editing.clone();
        match (sub, editing) {
            (Submission::Unchanged, _) => {
                self.close_todo_form();
                Task::none()
            }
            (Submission::Create { calendar, todo }, _) => {
                self.config.ui.last_calendar = Some(calendar.clone());
                let saved = self.save_config();
                Task::batch([
                    saved,
                    self.start_todo(TodoOp::Create { calendar, todo }, None, true),
                ])
            }
            (Submission::Edit(change), Some(e)) => {
                let Some(current) = self.main_todo().and_then(|m| m.todo(&e.href)) else {
                    return Task::none();
                };
                self.start_todo(TodoOp::Edit(change), Some(current), true)
            }
            (Submission::Edit(_), None) => Task::none(),
        }
    }

    /// Esc inside the task form: menu first, then the form.
    pub(super) fn todo_escape(&mut self) -> Option<Task<Message>> {
        let m = self.main_todo()?;
        let f = m.todo.form.as_ref()?;
        if f.open.is_some() {
            return Some(self.update_todo_form(todo_form::Msg::CloseMenu));
        }
        Some(self.update_todo_form(todo_form::Msg::Cancel))
    }

    /// Enter / Space on the focused stop of the task form.
    pub(super) fn todo_activate(&mut self) -> Option<Task<Message>> {
        use todo_form::{Menu, Msg, ids};
        let m = self.main_todo()?;
        m.todo.form.as_ref()?;
        let current = m.focus.current().filter(|id| m.focus.ring(id))?;
        let msg = match current {
            ids::HAS_TIME => Msg::HasTime,
            ids::CALENDAR => Msg::Toggle(Menu::Calendar),
            ids::REMINDER => Msg::Toggle(Menu::Reminder),
            ids::DELETE => Msg::Delete,
            ids::CANCEL => Msg::Cancel,
            ids::SAVE => Msg::Save,
            _ => return Some(Task::none()),
        };
        Some(self.update_todo_form(msg))
    }

    /// Ctrl+Enter.
    pub(super) fn todo_ctrl_enter(&mut self) -> Option<Task<Message>> {
        let m = self.main_todo()?;
        m.todo.form.as_ref()?;
        Some(self.update_todo_form(todo_form::Msg::Save))
    }

    /// Moves a task's due time (drag in the grid, Alt+arrows).
    pub(super) fn move_todo(
        &mut self,
        href: &Url,
        start: NaiveDateTime,
        all_day: bool,
    ) -> Task<Message> {
        let tz = self.zone.tz;
        let Some(m) = self.main_todo() else {
            return Task::none();
        };
        if m.todo_blocker(href).is_some() {
            return Task::none();
        }
        let Some(current) = m.todo(href) else {
            return Task::none();
        };
        let due = if all_day {
            TodoDue::Date(start.date())
        } else {
            use chrono::TimeZone;
            match tz.from_local_datetime(&start).earliest() {
                Some(t) => TodoDue::At(t.with_timezone(&Utc)),
                None => {
                    return self.todo_notice(
                        Severity::Warning,
                        "Giờ này không tồn tại do đổi giờ mùa hè.",
                    );
                }
            }
        };
        let change = TodoChange {
            due: Some(due),
            ..TodoChange::default()
        };
        m.selected = Some(OccKey {
            href: href.clone(),
            recurrence_id: None,
        });
        m.popover = None;
        self.start_todo(TodoOp::Edit(change), Some(current), false)
    }
}

fn iced_focus_todo(id: &'static str) -> Task<Message> {
    let target = if todo_form::ids::is_text(id) {
        id
    } else {
        todo_form::ids::NONE
    };
    iced::widget::operation::focus(target)
}
