//! TODO-4/5: create / edit form of a task (design v6 "RemForm"): title, due
//! date, optional time ("Có giờ" off = all-day), calendar, notes, reminder.
//! State and validation are plain code (tested); [`body`]/[`footer`] build
//! the view from kit components.

use std::collections::HashMap;

use chrono::{NaiveDate, NaiveDateTime, NaiveTime, TimeDelta, TimeZone, Utc};
use chrono_tz::Tz;
use dayflow_core::{Calendar, NewTodo, TodoChange, TodoDue, TodoResource};
use iced::widget::{column, container, mouse_area, row, space, stack};
use iced::{Color, Element, Fill, Length};
use url::Url;

use super::form::date_field::{format_date, month_grid, parse_date};
use super::form::time_field::{format_time, parse_time};
use super::form::{reminder_label, reminder_options};
use super::kit::anchored::Anchored;
use super::kit::button::button_with;
use super::kit::calendar::resolve_color;
use super::kit::checkbox::checkbox;
use super::kit::date_picker::DatePicker;
use super::kit::focus::{FocusChain, FocusId};
use super::kit::icon::Icon;
use super::kit::input::{field_label, form_control, text_field, textarea_with};
use super::kit::metrics::{CONTROL_MEDIUM, SPACE_2, SPACE_4, form};
use super::kit::select::{Select, SelectOption};
use super::kit::{surface, typography as ty};

pub mod ids {
    pub const TITLE: &str = "t-title";
    pub const DATE: &str = "t-date";
    pub const TIME: &str = "t-time";
    pub const HAS_TIME: &str = "t-has-time";
    pub const CALENDAR: &str = "t-calendar";
    pub const REMINDER: &str = "t-reminder";
    pub const NOTES: &str = "t-notes";
    pub const DELETE: &str = "t-delete";
    pub const CANCEL: &str = "t-cancel";
    pub const SAVE: &str = "t-save";
    pub const NONE: &str = "f-none";

    pub fn is_text(id: &str) -> bool {
        [TITLE, DATE, TIME, NOTES].contains(&id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    Date,
    Calendar,
    Reminder,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Title(String),
    Date(String),
    Time(String),
    HasTime,
    Toggle(Menu),
    CloseMenu,
    Calendar(Url),
    Reminder(Option<TimeDelta>),
    Notes(iced::widget::text_editor::Action),
    Pick(NaiveDate),
    PickerMonth(bool),
    Save,
    Cancel,
    Delete,
}

/// What the app must do after an update.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    None,
    Save,
    Cancel,
    Delete,
    Focus(FocusId),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Errors {
    pub title: Option<String>,
    pub date: Option<String>,
    pub time: Option<String>,
}

impl Errors {
    pub fn any(&self) -> bool {
        self.title.is_some() || self.date.is_some() || self.time.is_some()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Values {
    title: String,
    date: String,
    time: String,
    has_time: bool,
    reminder: Option<TimeDelta>,
    notes: String,
}

/// The task being edited.
#[derive(Debug, Clone)]
pub struct Editing {
    pub href: Url,
    pub recurring: bool,
}

pub struct TodoForm {
    pub editing: Option<Editing>,
    pub title: String,
    pub date: String,
    pub time: String,
    pub has_time: bool,
    pub calendar: Url,
    pub reminder: Option<TimeDelta>,
    /// The reminder cannot be edited without losing data (set on another device).
    pub reminder_locked: bool,
    pub notes: iced::widget::text_editor::Content,
    pub errors: Errors,
    pub saving: bool,
    pub open: Option<Menu>,
    pub picker_month: NaiveDate,
    pub picker_cursor: NaiveDate,
    initial: Values,
}

/// What a valid form asks the app to write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Submission {
    Create { calendar: Url, todo: NewTodo },
    Edit(TodoChange),
    Unchanged,
}

fn first_of_month(d: NaiveDate) -> NaiveDate {
    d.with_day0(0).unwrap_or(d)
}

use chrono::Datelike;

impl TodoForm {
    /// "Tạo" a task due at `due` (timed), in `calendar`.
    pub fn create(due: NaiveDateTime, calendar: Url) -> Self {
        let mut f = Self::blank(due.date(), calendar);
        f.has_time = true;
        f.time = format_time(due.time());
        f.initial = f.values();
        f
    }

    fn blank(date: NaiveDate, calendar: Url) -> Self {
        let mut f = Self {
            editing: None,
            title: String::new(),
            date: format_date(date),
            time: String::new(),
            has_time: false,
            calendar,
            reminder: None,
            reminder_locked: false,
            notes: iced::widget::text_editor::Content::new(),
            errors: Errors::default(),
            saving: false,
            open: None,
            picker_month: first_of_month(date),
            picker_cursor: date,
            initial: Values {
                title: String::new(),
                date: String::new(),
                time: String::new(),
                has_time: false,
                reminder: None,
                notes: String::new(),
            },
        };
        f.initial = f.values();
        f
    }

    pub fn edit(t: &TodoResource, tz: &Tz) -> Self {
        let (when, all_day) = t.data.local_when(tz).unwrap_or_else(|| {
            let now = Utc::now().with_timezone(tz).naive_local();
            (now, true)
        });
        let mut f = Self::blank(when.date(), t.calendar.clone());
        f.editing = Some(Editing {
            href: t.href.clone(),
            recurring: t.data.is_recurring(),
        });
        f.title = t.data.summary.clone();
        f.has_time = !all_day;
        f.time = if all_day {
            String::new()
        } else {
            format_time(when.time())
        };
        f.reminder_locked = !dayflow_core::todo::reminder_editable(&t.data);
        f.reminder = dayflow_core::todo::reminder_before(&t.data);
        f.notes = iced::widget::text_editor::Content::with_text(
            t.data.description.as_deref().unwrap_or(""),
        );
        f.initial = f.values();
        f
    }

    fn values(&self) -> Values {
        Values {
            title: self.title.clone(),
            date: self.date.clone(),
            time: self.time.clone(),
            has_time: self.has_time,
            reminder: self.reminder,
            notes: self.notes.text(),
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.values() != self.initial
    }

    pub fn focus_items(&self) -> Vec<FocusId> {
        let mut v = vec![ids::TITLE, ids::DATE];
        if self.has_time {
            v.push(ids::TIME);
        }
        v.push(ids::HAS_TIME);
        v.push(ids::CALENDAR);
        v.push(ids::REMINDER);
        v.push(ids::NOTES);
        if self.editing.is_some() {
            v.push(ids::DELETE);
        }
        v.push(ids::CANCEL);
        v.push(ids::SAVE);
        v
    }

    pub fn update(&mut self, msg: Msg) -> Action {
        if self.saving && !matches!(msg, Msg::CloseMenu) {
            return Action::None;
        }
        match msg {
            Msg::Title(s) => {
                self.title = s;
                self.errors.title = None;
            }
            Msg::Date(s) => {
                self.date = s;
                self.errors.date = None;
            }
            Msg::Time(s) => {
                self.time = s;
                self.errors.time = None;
            }
            Msg::HasTime => {
                self.has_time = !self.has_time;
                self.errors.time = None;
                if self.has_time && self.time.trim().is_empty() {
                    self.time = "09:00".into();
                }
                if !self.has_time {
                    // "Nhắc trước" needs a time.
                    self.reminder = None;
                }
            }
            Msg::Toggle(menu) => {
                self.open = if self.open == Some(menu) {
                    None
                } else {
                    Some(menu)
                };
                if menu == Menu::Date
                    && self.open.is_some()
                    && let Some(d) = parse_date(&self.date, self.picker_cursor.year())
                {
                    self.picker_cursor = d;
                    self.picker_month = first_of_month(d);
                }
            }
            Msg::CloseMenu => self.open = None,
            Msg::Calendar(url) => {
                if self.editing.is_none() {
                    self.calendar = url;
                }
                self.open = None;
            }
            Msg::Reminder(r) => {
                self.reminder = r;
                self.open = None;
            }
            Msg::Notes(a) => self.notes.perform(a),
            Msg::Pick(d) => {
                self.date = format_date(d);
                self.errors.date = None;
                self.picker_cursor = d;
                self.open = None;
                return Action::Focus(ids::DATE);
            }
            Msg::PickerMonth(forward) => {
                self.picker_month = dayflow_core::view::shift_month(self.picker_month, forward);
            }
            Msg::Save => return Action::Save,
            Msg::Cancel => return Action::Cancel,
            Msg::Delete => return Action::Delete,
        }
        Action::None
    }

    /// Validate, and turn the form into what to write.
    pub fn submit(&mut self, tz: &Tz) -> Option<Submission> {
        self.errors = Errors::default();
        let title = self.title.trim().to_owned();
        if title.is_empty() {
            self.errors.title = Some("Nhập tiêu đề".into());
        }
        let year = Utc::now().with_timezone(tz).year();
        let date = parse_date(&self.date, year);
        if date.is_none() {
            self.errors.date = Some("Ngày không hợp lệ".into());
        }
        let time = if self.has_time {
            let t = parse_time(&self.time);
            if t.is_none() {
                self.errors.time = Some("Giờ không hợp lệ".into());
            }
            t
        } else {
            Some(NaiveTime::MIN)
        };
        if self.errors.any() {
            return None;
        }
        let (date, time) = (date?, time?);
        let due = if self.has_time {
            let local = date.and_time(time);
            match tz.from_local_datetime(&local).earliest() {
                Some(t) => TodoDue::At(t.with_timezone(&Utc)),
                None => {
                    self.errors.time = Some("Giờ này không tồn tại do đổi giờ mùa hè".into());
                    return None;
                }
            }
        } else {
            TodoDue::Date(date)
        };
        let notes = self.notes.text().trim_end().to_owned();
        let notes = (!notes.is_empty()).then_some(notes);
        let reminder = if self.has_time { self.reminder } else { None };
        let Some(_) = &self.editing else {
            return Some(Submission::Create {
                calendar: self.calendar.clone(),
                todo: NewTodo {
                    summary: title,
                    description: notes,
                    due,
                    reminder,
                },
            });
        };
        let init = &self.initial;
        let mut change = TodoChange::default();
        if title != init.title.trim() {
            change.summary = Some(title);
        }
        if notes != Some(init.notes.trim_end().to_owned()).filter(|s| !s.is_empty()) {
            change.description = Some(notes);
        }
        if self.date != init.date || self.time != init.time || self.has_time != init.has_time {
            change.due = Some(due);
        }
        if !self.reminder_locked
            && (self.reminder != init.reminder || self.has_time != init.has_time)
        {
            change.reminder = Some(reminder);
        }
        Some(if change.is_empty() {
            Submission::Unchanged
        } else {
            Submission::Edit(change)
        })
    }
}

/// What the view needs from the app.
pub struct Ctx<'a> {
    /// Calendars that can hold tasks.
    pub calendars: Vec<&'a Calendar>,
    pub colors: &'a HashMap<Url, Color>,
    pub focus: &'a FocusChain,
    pub today: NaiveDate,
    pub spinner: f32,
}

pub fn title(f: &TodoForm) -> &'static str {
    if f.editing.is_some() {
        "Sửa tác vụ"
    } else {
        "Tạo tác vụ"
    }
}

fn color_of(ctx: &Ctx<'_>, url: &Url) -> Color {
    ctx.colors
        .get(url)
        .copied()
        .unwrap_or_else(|| resolve_color(None, url.as_str()))
}

pub fn body<'a>(f: &'a TodoForm, ctx: &Ctx<'a>) -> Element<'a, Msg> {
    let editable = !f.saving;
    let ring = |id| ctx.focus.ring(id);
    let mut col = column![].spacing(SPACE_4);

    if f.editing.as_ref().is_some_and(|e| e.recurring) {
        col =
            col.push(ty::small("Tác vụ lặp lại: đánh dấu xong trên iPhone.").style(surface::muted));
    }

    let mut title = text_field("Thêm tiêu đề", &f.title)
        .id(ids::TITLE)
        .error(f.errors.title.is_some());
    if editable {
        title = title.on_input(Msg::Title);
    }
    col = col.push(form_control(
        "Tiêu đề",
        false,
        title,
        None,
        f.errors.title.as_deref(),
    ));

    // Due date + time.
    let mut date = text_field("11/12/2026", &f.date)
        .id(ids::DATE)
        .leading(Icon::Calendar)
        .error(f.errors.date.is_some());
    if editable {
        date = date.on_input(Msg::Date);
    }
    let hit: Element<'a, Msg> = if editable {
        mouse_area(space().width(form::ROW_LABEL / 2.0).height(CONTROL_MEDIUM))
            .on_press(Msg::Toggle(Menu::Date))
            .interaction(iced::mouse::Interaction::Pointer)
            .into()
    } else {
        space().into()
    };
    let open = f.open == Some(Menu::Date);
    let picker: Element<'a, Msg> = if open {
        DatePicker {
            month: f.picker_month,
            days: month_grid(f.picker_month),
            selected: f.picker_cursor,
            today: ctx.today,
            cursor: f.picker_cursor,
            on_pick: Box::new(Msg::Pick),
            on_prev: Msg::PickerMonth(false),
            on_next: Msg::PickerMonth(true),
        }
        .into()
    } else {
        space().into()
    };
    let date_el = Element::from(
        Anchored::new(stack![Element::from(date), hit], picker)
            .open(open)
            .on_dismiss(Msg::CloseMenu),
    );
    let mut due_row = row![container(date_el).width(Fill)]
        .spacing(SPACE_2)
        .align_y(iced::Center);
    if f.has_time {
        let mut t = text_field("09:30", &f.time)
            .id(ids::TIME)
            .error(f.errors.time.is_some());
        if editable {
            t = t.on_input(Msg::Time);
        }
        due_row = due_row.push(container(t).width(form::TIME_FIELD));
    }
    let mut due = column![field_label("Hạn"), due_row].spacing(SPACE_2);
    if let Some(e) = f.errors.date.as_ref().or(f.errors.time.as_ref()) {
        due = due.push(super::kit::input::field_error(e));
    }
    due = due.push(checkbox(
        f.has_time,
        Some("Có giờ"),
        editable.then_some(Msg::HasTime),
        ring(ids::HAS_TIME),
    ));
    col = col.push(due);

    // Calendar + reminder.
    let options = ctx
        .calendars
        .iter()
        .map(|c| SelectOption {
            label: c.display_name.clone(),
            dot: Some(color_of(ctx, &c.url)),
            on_select: Msg::Calendar(c.url.clone()),
        })
        .collect();
    let current = ctx.calendars.iter().find(|c| c.url == f.calendar);
    let calendar = Select {
        current: current.map_or_else(|| "—".to_owned(), |c| c.display_name.clone()),
        dot: Some(color_of(ctx, &f.calendar)),
        icon: None,
        disabled: f.saving || f.editing.is_some(),
        options,
        selected: ctx.calendars.iter().position(|c| c.url == f.calendar),
        open: f.open == Some(Menu::Calendar),
        on_toggle: Msg::Toggle(Menu::Calendar),
        on_dismiss: Msg::CloseMenu,
        focused: ring(ids::CALENDAR),
    };
    let opts = reminder_options_for(f);
    let reminder = Select {
        current: if f.reminder_locked {
            "Đặt trên iPhone".into()
        } else if f.has_time {
            reminder_label(f.reminder)
        } else {
            "Không".into()
        },
        dot: None,
        icon: Some(Icon::Bell),
        disabled: f.saving || f.reminder_locked || !f.has_time,
        options: opts
            .iter()
            .map(|o| SelectOption {
                label: reminder_label(*o),
                dot: None,
                on_select: Msg::Reminder(*o),
            })
            .collect(),
        selected: opts.iter().position(|o| *o == f.reminder),
        open: f.open == Some(Menu::Reminder),
        on_toggle: Msg::Toggle(Menu::Reminder),
        on_dismiss: Msg::CloseMenu,
        focused: ring(ids::REMINDER),
    };
    col = col.push(
        row![
            container(form_control(
                "Lịch",
                false,
                Element::from(calendar),
                None,
                None
            ))
            .width(Fill),
            container(form_control(
                "Nhắc trước",
                false,
                Element::from(reminder),
                None,
                None
            ))
            .width(Fill),
        ]
        .spacing(SPACE_4),
    );

    let notes = textarea_with(
        &f.notes,
        "Thêm ghi chú",
        editable.then_some(Msg::Notes),
        false,
        Some(Msg::Save),
        Some(ids::NOTES),
    );
    col = col.push(form_control("Ghi chú", false, notes, None, None));
    col.into()
}

/// Menu entries; a value set on another device stays selectable.
fn reminder_options_for(f: &TodoForm) -> Vec<Option<TimeDelta>> {
    reminder_options(false, super::form::Reminder::Editable(f.reminder))
}

pub fn footer<'a>(f: &'a TodoForm, ctx: &Ctx<'a>) -> Element<'a, Msg> {
    let ring = |id| ctx.focus.ring(id);
    let mut r = row![].spacing(SPACE_2).align_y(iced::Center);
    if f.editing.as_ref().is_some_and(|e| !e.recurring) {
        r = r.push(
            button_with("Xoá")
                .invisible_danger()
                .icon(Icon::Trash)
                .on_press_maybe((!f.saving).then_some(Msg::Delete))
                .focused(ring(ids::DELETE)),
        );
    }
    r = r.push(space::horizontal());
    r = r.push(
        button_with("Huỷ")
            .on_press_maybe((!f.saving).then_some(Msg::Cancel))
            .focused(ring(ids::CANCEL)),
    );
    let save = if f.saving {
        button_with("Đang lưu…")
            .primary()
            .loading(Some(ctx.spinner))
    } else {
        button_with("Lưu").primary().on_press(Msg::Save)
    };
    r = r.push(save.focused(ring(ids::SAVE)));
    container(r).width(Length::Fill).into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono_tz::Asia::Ho_Chi_Minh;

    fn cal() -> Url {
        Url::parse("https://example.invalid/c/").unwrap()
    }

    fn at(h: u32, m: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, 18)
            .unwrap()
            .and_hms_opt(h, m, 0)
            .unwrap()
    }

    #[test]
    fn empty_title_is_refused() {
        let mut f = TodoForm::create(at(9, 0), cal());
        assert!(f.submit(&Ho_Chi_Minh).is_none());
        assert!(f.errors.title.is_some());
    }

    #[test]
    fn create_timed_task() {
        let mut f = TodoForm::create(at(9, 30), cal());
        f.update(Msg::Title("Đọc sách".into()));
        let Some(Submission::Create { todo, .. }) = f.submit(&Ho_Chi_Minh) else {
            panic!("create");
        };
        let expect = Ho_Chi_Minh
            .from_local_datetime(&at(9, 30))
            .unwrap()
            .with_timezone(&Utc);
        assert_eq!(todo.due, TodoDue::At(expect));
        assert_eq!(todo.summary, "Đọc sách");
    }

    #[test]
    fn all_day_task_drops_time_and_reminder() {
        let mut f = TodoForm::create(at(9, 30), cal());
        f.update(Msg::Title("A".into()));
        f.update(Msg::Reminder(Some(TimeDelta::minutes(15))));
        f.update(Msg::HasTime);
        let Some(Submission::Create { todo, .. }) = f.submit(&Ho_Chi_Minh) else {
            panic!("create");
        };
        assert_eq!(todo.due, TodoDue::Date(at(9, 30).date()));
        assert_eq!(todo.reminder, None);
    }

    #[test]
    fn bad_time_is_reported() {
        let mut f = TodoForm::create(at(9, 30), cal());
        f.update(Msg::Title("A".into()));
        f.update(Msg::Time("zz".into()));
        assert!(f.submit(&Ho_Chi_Minh).is_none());
        assert!(f.errors.time.is_some());
    }
}
