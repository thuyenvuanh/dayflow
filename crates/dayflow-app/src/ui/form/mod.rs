//! UI-7: create / edit form (shown in a 480px dialog).
//!
//! Everything here except [`view`] is plain state and pure functions: typing,
//! keeping the duration when the start moves, validation, and turning the
//! form into a `SaveOp` input (`EventChange` or `NewEvent`).

pub mod date_field;
pub mod time_field;
pub mod travel;
pub mod view;

use chrono::{Datelike, NaiveDate, NaiveDateTime, NaiveTime, TimeDelta, Timelike};
use chrono_tz::Tz;
use dayflow_caldav::NewEvent;
use dayflow_core::change::{
    EditableFields, EventChange, FormWhen, LockReason, ReminderState, reminder_state,
};
use dayflow_core::{EventData, EventResource, OccKey};
use iced::widget::text_editor;
use url::Url;

use self::date_field::{format_date, parse_date};
use self::time_field::{format_time, parse_time, step_time};
use self::travel::TravelChoice;
use super::kit::banner::Severity;
use super::kit::focus::FocusId;

/// Tab stops (also the iced widget ids of the text fields).
pub mod ids {
    pub const TITLE: &str = "f-title";
    pub const START_DATE: &str = "f-start-date";
    pub const START_TIME: &str = "f-start-time";
    pub const END_DATE: &str = "f-end-date";
    pub const END_TIME: &str = "f-end-time";
    pub const ALL_DAY: &str = "f-all-day";
    pub const CALENDAR: &str = "f-calendar";
    pub const TRAVEL: &str = "f-travel";
    pub const MINUTES: &str = "f-minutes";
    pub const LOCATION: &str = "f-location";
    pub const REMINDER: &str = "f-reminder";
    pub const NOTES: &str = "f-notes";
    pub const DELETE: &str = "f-delete";
    pub const CANCEL: &str = "f-cancel";
    pub const SAVE: &str = "f-save";
    /// Not a widget: focusing it blurs every text field.
    pub const NONE: &str = "f-none";

    /// Stops backed by a text widget (get real iced focus).
    pub fn is_text(id: &str) -> bool {
        [
            TITLE, START_DATE, START_TIME, END_DATE, END_TIME, MINUTES, LOCATION, NOTES,
        ]
        .contains(&id)
    }
}

/// An occurrence being edited: what the form saves against (V2: the snapshot
/// taken when the form opened, not the newest cache entry).
#[derive(Debug, Clone)]
pub struct EditTarget {
    pub key: OccKey,
    pub snapshot: EventResource,
    /// `EventData` of this occurrence (V3).
    pub base: EventData,
}

impl EditTarget {
    pub fn is_occurrence(&self) -> bool {
        self.key.recurrence_id.is_some()
    }
}

#[derive(Debug, Clone)]
pub enum FormMode {
    Create,
    Edit(Box<EditTarget>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    Calendar,
    Travel,
    Reminder,
    StartDate,
    EndDate,
}

impl Menu {
    pub fn is_picker(self) -> bool {
        matches!(self, Self::StartDate | Self::EndDate)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reminder {
    Editable(Option<TimeDelta>),
    Locked(LockReason),
}

/// Inline banner at the top of the form (save errors).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormBanner {
    pub severity: Severity,
    pub title: String,
    /// "Thử lại" re-sends the save.
    pub retry: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FormErrors {
    pub title: Option<String>,
    pub start: Option<String>,
    pub end: Option<String>,
    pub travel: Option<String>,
}

impl FormErrors {
    pub fn any(&self) -> bool {
        *self != Self::default()
    }

    /// Tab stop of the first error, for "focus the first error" on save.
    pub fn first_stop(&self, start_field: FocusId, end_field: FocusId) -> Option<FocusId> {
        if self.title.is_some() {
            Some(ids::TITLE)
        } else if self.start.is_some() {
            Some(start_field)
        } else if self.end.is_some() {
            Some(end_field)
        } else if self.travel.is_some() {
            Some(ids::MINUTES)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone)]
pub enum Msg {
    Title(String),
    StartDate(String),
    StartTime(String),
    EndDate(String),
    EndTime(String),
    AllDay,
    Toggle(Menu),
    CloseMenu,
    Calendar(Url),
    Travel(usize),
    Minutes(String),
    Location(String),
    Reminder(Option<TimeDelta>),
    Notes(text_editor::Action),
    Pick(NaiveDate),
    PickerMonth(bool),
    Save,
    Cancel,
    Delete,
    Retry,
    DismissBanner,
}

/// What the app must do after [`FormState::update`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    None,
    Save,
    Cancel,
    Delete,
    /// Give this stop keyboard focus (a text field gets iced focus).
    Focus(FocusId),
}

/// Values the owner can see, to tell whether anything was changed.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Values {
    title: String,
    start_date: String,
    start_time: String,
    end_date: String,
    end_time: String,
    all_day: bool,
    calendar: Url,
    travel: TravelChoice,
    location: String,
    reminder: Reminder,
    notes: String,
}

/// What a valid form asks the app to write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Submission {
    Create {
        calendar: Url,
        event: NewEvent,
    },
    /// `change` may be empty when only the calendar changes.
    Edit {
        change: EventChange,
        move_to: Option<Url>,
    },
    /// Nothing changed: close the form, send nothing (V8).
    Unchanged,
}

pub struct FormState {
    pub mode: FormMode,
    pub title: String,
    pub start_date: String,
    pub start_time: String,
    pub end_date: String,
    pub end_time: String,
    pub all_day: bool,
    pub calendar: Url,
    pub travel: TravelChoice,
    pub location: String,
    pub reminder: Reminder,
    pub notes: text_editor::Content,
    pub errors: FormErrors,
    pub banner: Option<FormBanner>,
    pub saving: bool,
    pub open: Option<Menu>,
    /// Month shown by the date picker, and its keyboard cursor.
    pub picker_month: NaiveDate,
    pub picker_cursor: NaiveDate,
    /// The PC zone is unknown (V17): date, time and all-day are read-only.
    pub time_locked: bool,
    /// Local day of the occurrence being edited ("lần Thứ Năm 10/12").
    pub occurrence_day: Option<NaiveDate>,
    /// V9: the edit is saved and the move to another calendar is running.
    pub moving_after_edit: bool,
    initial: Values,
}

/// Monday-based weekday name for "lần Thứ Năm 10/12".
pub fn weekday_long(d: NaiveDate) -> &'static str {
    [
        "Thứ Hai",
        "Thứ Ba",
        "Thứ Tư",
        "Thứ Năm",
        "Thứ Sáu",
        "Thứ Bảy",
        "Chủ nhật",
    ][d.weekday().num_days_from_monday() as usize]
}

fn occurrence_day_of(t: &EditTarget, tz: &Tz) -> Option<NaiveDate> {
    match t.key.recurrence_id.as_ref()? {
        dayflow_core::EventTime::Date(d) => Some(*d),
        other => other.to_utc(tz).map(|u| u.with_timezone(tz).date_naive()),
    }
}

/// "Thứ Năm 10/12".
pub fn occurrence_label(d: NaiveDate) -> String {
    format!("{} {}/{}", weekday_long(d), d.day(), d.month())
}

/// Next quarter hour after `now` (10:07 -> 10:15, 10:15 -> 10:30).
pub fn next_quarter(now: NaiveDateTime) -> NaiveDateTime {
    let t = now.time();
    let mins = i64::from(t.hour() * 60 + t.minute());
    let next = (mins / 15 + 1) * 15;
    now.date().and_time(NaiveTime::MIN) + TimeDelta::minutes(next)
}

/// Reminder menu entries (`None` = "Không").
pub fn reminder_options(all_day: bool, current: Reminder) -> Vec<Option<TimeDelta>> {
    let m = TimeDelta::minutes;
    let mut v: Vec<Option<TimeDelta>> = if all_day {
        vec![None, Some(m(0)), Some(TimeDelta::days(1))]
    } else {
        vec![
            None,
            Some(m(0)),
            Some(m(5)),
            Some(m(15)),
            Some(m(30)),
            Some(m(60)),
            Some(TimeDelta::days(1)),
        ]
    };
    if let Reminder::Editable(r) = current
        && !v.contains(&r)
    {
        // A value set on the iPhone (10 minutes) stays selectable.
        let at = v
            .iter()
            .position(|x| x.is_some_and(|x| r.is_some_and(|r| x > r)))
            .unwrap_or(v.len());
        v.insert(at, r);
    }
    v
}

pub fn reminder_label(r: Option<TimeDelta>) -> String {
    match r {
        None => "Không".into(),
        Some(d) => dayflow_core::duration::format_before_vi(d),
    }
}

impl FormState {
    /// "Tạo": `start` (already on a quarter hour), one hour long.
    pub fn create(start: NaiveDateTime, calendar: Url, time_locked: bool) -> Self {
        Self::create_range(start, start + TimeDelta::hours(1), calendar, time_locked)
    }

    /// "Tạo" on a range picked in the grid (INT-6).
    pub fn create_range(
        start: NaiveDateTime,
        end: NaiveDateTime,
        calendar: Url,
        time_locked: bool,
    ) -> Self {
        Self::build(
            FormMode::Create,
            String::new(),
            FormWhen::Timed { start, end },
            calendar,
            TravelChoice::None,
            String::new(),
            Reminder::Editable(None),
            String::new(),
            time_locked,
        )
    }

    /// "Sửa": fields of `target.base`, times in `tz`.
    pub fn edit(target: EditTarget, tz: &Tz, time_locked: bool) -> Self {
        let fields = EditableFields::from_data(&target.base, tz);
        let calendar = target.snapshot.calendar.clone();
        let reminder = match reminder_state(&target.base) {
            ReminderState::Editable(r) => Reminder::Editable(r),
            ReminderState::Locked(why) => Reminder::Locked(why),
        };
        let day = occurrence_day_of(&target, tz);
        let mut f = Self::from_fields(
            FormMode::Edit(Box::new(target)),
            &fields,
            calendar,
            reminder,
            time_locked,
        );
        f.occurrence_day = day;
        f
    }

    fn from_fields(
        mode: FormMode,
        f: &EditableFields,
        calendar: Url,
        reminder: Reminder,
        time_locked: bool,
    ) -> Self {
        let reminder = match reminder {
            Reminder::Editable(_) => Reminder::Editable(f.reminder),
            locked => locked,
        };
        Self::build(
            mode,
            f.summary.clone(),
            f.when,
            calendar,
            TravelChoice::from_delta(f.travel),
            f.location.clone(),
            reminder,
            f.description.clone(),
            time_locked,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn build(
        mode: FormMode,
        title: String,
        when: FormWhen,
        calendar: Url,
        travel: TravelChoice,
        location: String,
        reminder: Reminder,
        notes: String,
        time_locked: bool,
    ) -> Self {
        let nine = NaiveTime::from_hms_opt(9, 0, 0).expect("valid time");
        let ten = NaiveTime::from_hms_opt(10, 0, 0).expect("valid time");
        let (all_day, s_date, s_time, e_date, e_time) = match when {
            FormWhen::Timed { start, end } => {
                (false, start.date(), start.time(), end.date(), end.time())
            }
            FormWhen::AllDay { first, last } => (true, first, nine, last, ten),
        };
        let mut f = Self {
            mode,
            title,
            start_date: format_date(s_date),
            start_time: format_time(s_time),
            end_date: format_date(e_date),
            end_time: format_time(e_time),
            all_day,
            calendar,
            travel,
            location,
            reminder,
            notes: text_editor::Content::with_text(&notes),
            errors: FormErrors::default(),
            banner: None,
            saving: false,
            open: None,
            picker_month: s_date,
            picker_cursor: s_date,
            time_locked,
            occurrence_day: None,
            moving_after_edit: false,
            initial: Values::placeholder(),
        };
        f.initial = f.values();
        f
    }

    fn values(&self) -> Values {
        Values {
            title: self.title.clone(),
            start_date: self.start_date.clone(),
            start_time: self.start_time.clone(),
            end_date: self.end_date.clone(),
            end_time: self.end_time.clone(),
            all_day: self.all_day,
            calendar: self.calendar.clone(),
            travel: self.travel.clone(),
            location: self.location.clone(),
            reminder: self.reminder,
            notes: self.notes.text(),
        }
    }

    /// The owner typed or picked something since the form opened.
    pub fn is_dirty(&self) -> bool {
        self.values() != self.initial
    }

    pub fn edit_target(&self) -> Option<&EditTarget> {
        match &self.mode {
            FormMode::Edit(t) => Some(t),
            FormMode::Create => None,
        }
    }

    pub fn is_occurrence(&self) -> bool {
        self.edit_target().is_some_and(EditTarget::is_occurrence)
    }

    /// The calendar select is off for one occurrence of a series.
    pub fn calendar_locked(&self) -> bool {
        self.is_occurrence()
    }

    fn default_year(&self) -> i32 {
        self.picker_month.year()
    }

    fn date_of(&self, text: &str) -> Option<NaiveDate> {
        parse_date(text, self.default_year())
    }

    /// Start as typed (time ignored for all-day).
    pub fn start(&self) -> Option<NaiveDateTime> {
        let d = self.date_of(&self.start_date)?;
        if self.all_day {
            return Some(d.and_time(NaiveTime::MIN));
        }
        Some(d.and_time(parse_time(&self.start_time)?))
    }

    pub fn end(&self) -> Option<NaiveDateTime> {
        let d = self.date_of(&self.end_date)?;
        if self.all_day {
            return Some(d.and_time(NaiveTime::MIN));
        }
        Some(d.and_time(parse_time(&self.end_time)?))
    }

    fn set_end(&mut self, end: NaiveDateTime) {
        self.end_date = format_date(end.date());
        if !self.all_day {
            self.end_time = format_time(end.time());
        }
    }

    /// Moving the start keeps the duration (the end follows), like Apple and Google.
    fn start_edited(&mut self, before: Option<NaiveDateTime>) {
        if let (Some(old), Some(new), Some(end)) = (before, self.start(), self.end())
            && old != new
        {
            self.set_end(end + (new - old));
        }
    }

    /// Tab stops in order, for the visible controls only.
    pub fn focus_items(&self) -> Vec<FocusId> {
        let mut v = vec![ids::TITLE];
        if !self.time_locked {
            v.push(ids::START_DATE);
            if !self.all_day {
                v.push(ids::START_TIME);
            }
            v.push(ids::END_DATE);
            if !self.all_day {
                v.push(ids::END_TIME);
            }
            v.push(ids::ALL_DAY);
        }
        if !self.calendar_locked() {
            v.push(ids::CALENDAR);
        }
        if !self.all_day {
            v.push(ids::TRAVEL);
            if matches!(self.travel, TravelChoice::Custom(_)) {
                v.push(ids::MINUTES);
            }
        }
        v.push(ids::LOCATION);
        if matches!(self.reminder, Reminder::Editable(_)) {
            v.push(ids::REMINDER);
        }
        v.push(ids::NOTES);
        if self.edit_target().is_some() {
            v.push(ids::DELETE);
        }
        v.extend([ids::CANCEL, ids::SAVE]);
        v
    }

    pub fn update(&mut self, msg: Msg) -> Action {
        if self.saving && !matches!(msg, Msg::Notes(text_editor::Action::Scroll { .. })) {
            // Fields are disabled while saving; ignore stray input.
            return Action::None;
        }
        match msg {
            Msg::Title(s) => self.title = s,
            Msg::StartDate(s) => {
                let before = self.start();
                self.start_date = s;
                self.start_edited(before);
                if let Some(d) = self.date_of(&self.start_date) {
                    self.picker_month = d;
                    self.picker_cursor = d;
                }
            }
            Msg::StartTime(s) => {
                let before = self.start();
                self.start_time = s;
                self.start_edited(before);
            }
            Msg::EndDate(s) => self.end_date = s,
            Msg::EndTime(s) => self.end_time = s,
            Msg::AllDay => {
                if !self.time_locked {
                    self.all_day = !self.all_day;
                    if self.all_day {
                        if !matches!(self.reminder, Reminder::Locked(_)) {
                            // Only reminders that make sense for a whole day stay.
                            let options = reminder_options(true, Reminder::Editable(None));
                            if let Reminder::Editable(r) = self.reminder
                                && !options.contains(&r)
                            {
                                self.reminder = Reminder::Editable(None);
                            }
                        }
                        // Both days count: an end before the start becomes the start.
                        if let (Some(s), Some(e)) = (self.start(), self.end())
                            && e < s
                        {
                            self.set_end(s);
                        }
                    }
                    self.open = None;
                }
            }
            Msg::Toggle(menu) => {
                self.open = if self.open == Some(menu) {
                    None
                } else {
                    Some(menu)
                };
                if menu.is_picker() && self.open == Some(menu) {
                    let text = if menu == Menu::StartDate {
                        &self.start_date
                    } else {
                        &self.end_date
                    };
                    if let Some(d) = self.date_of(text) {
                        self.picker_month = d;
                        self.picker_cursor = d;
                    }
                    return Action::Focus(ids::NONE);
                }
            }
            Msg::CloseMenu => {
                let was = self.open.take();
                return match was {
                    Some(Menu::StartDate) => Action::Focus(ids::START_DATE),
                    Some(Menu::EndDate) => Action::Focus(ids::END_DATE),
                    _ => Action::None,
                };
            }
            Msg::Calendar(url) => {
                self.calendar = url;
                self.open = None;
            }
            Msg::Travel(i) => {
                let choice = TravelChoice::menu().into_iter().nth(i);
                self.open = None;
                if let Some(choice) = choice {
                    let custom = matches!(choice, TravelChoice::Custom(_));
                    if custom && !matches!(self.travel, TravelChoice::Custom(_)) {
                        self.travel = TravelChoice::Custom(String::new());
                        return Action::Focus(ids::MINUTES);
                    }
                    if !custom {
                        self.travel = choice;
                        self.errors.travel = None;
                    }
                }
            }
            Msg::Minutes(s) => {
                // Digits only, like a number field.
                let s: String = s.chars().filter(char::is_ascii_digit).take(3).collect();
                self.travel = TravelChoice::Custom(s);
            }
            Msg::Location(s) => self.location = s,
            Msg::Reminder(r) => {
                if matches!(self.reminder, Reminder::Editable(_)) {
                    self.reminder = Reminder::Editable(r);
                }
                self.open = None;
            }
            Msg::Notes(a) => self.notes.perform(a),
            Msg::Pick(d) => {
                let which = self.open.take();
                match which {
                    Some(Menu::EndDate) => {
                        self.end_date = format_date(d);
                        return Action::Focus(ids::END_DATE);
                    }
                    _ => {
                        let before = self.start();
                        self.start_date = format_date(d);
                        self.start_edited(before);
                        return Action::Focus(ids::START_DATE);
                    }
                }
            }
            Msg::PickerMonth(forward) => {
                self.picker_month = date_field::shift_month(self.picker_month, forward);
                self.picker_cursor = self.picker_month;
            }
            Msg::Save => return Action::Save,
            Msg::Cancel => return Action::Cancel,
            Msg::Delete => return Action::Delete,
            Msg::Retry => {
                self.banner = None;
                return Action::Save;
            }
            Msg::DismissBanner => self.banner = None,
        }
        Action::None
    }

    /// ↑/↓ on the focused stop: step a time field, move inside an open menu
    /// or the date picker. `true` when the key was used.
    pub fn arrow(&mut self, focused: Option<FocusId>, dx: i64, dy: i64) -> bool {
        if self.saving {
            return false;
        }
        match self.open {
            Some(m) if m.is_picker() => {
                if let Some(d) = self
                    .picker_cursor
                    .checked_add_signed(TimeDelta::days(dx + 7 * dy))
                {
                    self.picker_cursor = d;
                    self.picker_month = d;
                }
                return true;
            }
            Some(Menu::Calendar) => return false, // the app knows the calendar list
            Some(Menu::Travel) if dy != 0 => {
                let menu = TravelChoice::menu();
                let i = super::kit::select::step_menu(
                    Some(self.travel.menu_index()),
                    menu.len(),
                    dy as isize,
                )
                .unwrap_or(0);
                if let Some(c) = menu.into_iter().nth(i) {
                    self.travel = match c {
                        TravelChoice::Custom(_) => match &self.travel {
                            TravelChoice::Custom(t) => TravelChoice::Custom(t.clone()),
                            _ => TravelChoice::Custom(String::new()),
                        },
                        other => other,
                    };
                }
                return true;
            }
            Some(Menu::Reminder) if dy != 0 => {
                if let Reminder::Editable(r) = self.reminder {
                    let opts = reminder_options(self.all_day, self.reminder);
                    let at = opts.iter().position(|o| *o == r);
                    if let Some(i) = super::kit::select::step_menu(at, opts.len(), dy as isize) {
                        self.reminder = Reminder::Editable(opts[i]);
                    }
                }
                return true;
            }
            _ => {}
        }
        if dy == 0 {
            return false;
        }
        let up = dy < 0;
        let step = |text: &str| parse_time(text).map(|t| format_time(step_time(t, up)));
        match focused {
            Some(ids::START_TIME) if !self.all_day => {
                if let Some(s) = step(&self.start_time) {
                    self.update(Msg::StartTime(s));
                }
                true
            }
            Some(ids::END_TIME) if !self.all_day => {
                if let Some(s) = step(&self.end_time) {
                    self.end_time = s;
                }
                true
            }
            _ => false,
        }
    }

    /// PageUp/PageDown in the open date picker.
    pub fn page(&mut self, forward: bool) -> bool {
        if self.open.is_some_and(Menu::is_picker) {
            self.picker_cursor = date_field::shift_day_by_month(self.picker_cursor, forward);
            self.picker_month = self.picker_cursor;
            return true;
        }
        false
    }

    /// Normalise the typed times on blur-like moments (Tab away): `930` -> `09:30`.
    pub fn normalise(&mut self) {
        let fix_t = |s: &mut String| {
            if let Some(t) = parse_time(s) {
                *s = format_time(t);
            }
        };
        fix_t(&mut self.start_time);
        fix_t(&mut self.end_time);
        let year = self.default_year();
        for s in [&mut self.start_date, &mut self.end_date] {
            if let Some(d) = parse_date(s, year) {
                *s = format_date(d);
            }
        }
    }

    /// Check every field; on success the parsed values. Errors are stored in
    /// `self.errors` (shown under each field).
    pub fn validate(&mut self, tz: &Tz) -> Option<EditableFields> {
        let mut e = FormErrors::default();
        if self.title.trim().is_empty() {
            e.title = Some("Nhập tiêu đề".into());
        }
        let year = self.default_year();
        let date = |s: &str| parse_date(s, year);
        let when = if self.time_locked {
            // V17: the times are not editable; keep the event's own.
            self.edit_target()
                .map(|t| EditableFields::from_data(&t.base, tz).when)
        } else if self.all_day {
            match (date(&self.start_date), date(&self.end_date)) {
                (None, _) => {
                    e.start = Some("Nhập ngày dạng 11/12/2026".into());
                    None
                }
                (_, None) => {
                    e.end = Some("Nhập ngày dạng 11/12/2026".into());
                    None
                }
                (Some(first), Some(last)) if last < first => {
                    e.end = Some("Ngày kết thúc phải từ ngày bắt đầu trở đi.".into());
                    None
                }
                (Some(first), Some(last)) => Some(FormWhen::AllDay { first, last }),
            }
        } else {
            let start = match (date(&self.start_date), parse_time(&self.start_time)) {
                (None, _) => {
                    e.start = Some("Nhập ngày dạng 11/12/2026".into());
                    None
                }
                (_, None) => {
                    e.start = Some("Nhập giờ dạng 09:30".into());
                    None
                }
                (Some(d), Some(t)) => Some(d.and_time(t)),
            };
            let end = match (date(&self.end_date), parse_time(&self.end_time)) {
                (None, _) => {
                    e.end = Some("Nhập ngày dạng 11/12/2026".into());
                    None
                }
                (_, None) => {
                    e.end = Some("Nhập giờ dạng 09:30".into());
                    None
                }
                (Some(d), Some(t)) => Some(d.and_time(t)),
            };
            match (start, end) {
                (Some(s), Some(en)) if en <= s => {
                    e.end = Some(format!(
                        "Giờ kết thúc phải sau giờ bắt đầu ({}).",
                        format_time(s.time())
                    ));
                    None
                }
                (Some(start), Some(end)) => {
                    let w = FormWhen::Timed { start, end };
                    if w.to_timing(tz).is_none() {
                        let gap = "Giờ này không tồn tại do đổi giờ mùa hè".to_owned();
                        if (FormWhen::Timed { start, end: start })
                            .to_timing(tz)
                            .is_none()
                        {
                            e.start = Some(gap);
                        } else {
                            e.end = Some(gap);
                        }
                        None
                    } else {
                        Some(w)
                    }
                }
                _ => None,
            }
        };
        let travel = if self.all_day {
            Some(None)
        } else {
            match self.travel.to_delta() {
                Ok(t) => Some(t),
                Err(()) => {
                    e.travel = Some("Nhập số phút từ 1 đến 720".into());
                    None
                }
            }
        };
        self.errors = e;
        if self.errors.any() {
            return None;
        }
        let reminder = match self.reminder {
            Reminder::Editable(r) => r,
            Reminder::Locked(_) => None,
        };
        Some(EditableFields {
            summary: self.title.trim().to_owned(),
            location: self.location.trim().to_owned(),
            description: self.notes.text().trim_end().to_owned(),
            when: when?,
            travel: travel?,
            reminder,
        })
    }

    /// What to write for valid `fields`.
    pub fn submission(&self, fields: &EditableFields, tz: &Tz) -> Option<Submission> {
        match &self.mode {
            FormMode::Create => {
                let opt = |s: &str| (!s.is_empty()).then(|| s.to_owned());
                Some(Submission::Create {
                    calendar: self.calendar.clone(),
                    event: NewEvent {
                        summary: fields.summary.clone(),
                        location: opt(&fields.location),
                        description: opt(&fields.description),
                        timing: fields.when.to_timing(tz)?,
                        travel: fields.travel,
                        reminder: fields.reminder,
                    },
                })
            }
            FormMode::Edit(t) => {
                let change = EventChange::diff(&t.base, fields, tz);
                let move_to = (!t.is_occurrence() && self.calendar != t.snapshot.calendar)
                    .then(|| self.calendar.clone());
                if change.is_empty() && move_to.is_none() {
                    Some(Submission::Unchanged)
                } else {
                    Some(Submission::Edit { change, move_to })
                }
            }
        }
    }

    /// "Áp lại chỉnh sửa của tôi": the server's newer copy becomes the base,
    /// and the owner's change is put on top of it for review (DAV-5).
    pub fn reapply(&mut self, fresh: EventResource, base: EventData, mine: &EventChange, tz: &Tz) {
        let FormMode::Edit(old) = &self.mode else {
            return;
        };
        let key = old.key.clone();
        let mut fields = EditableFields::from_data(&base, tz);
        mine.apply_to_fields(&mut fields, tz);
        let reminder = match reminder_state(&base) {
            ReminderState::Editable(_) => Reminder::Editable(fields.reminder),
            ReminderState::Locked(why) => Reminder::Locked(why),
        };
        let calendar = self.calendar.clone();
        let target = EditTarget {
            key,
            snapshot: fresh,
            base,
        };
        let time_locked = self.time_locked;
        let day = occurrence_day_of(&target, tz);
        let mut next = Self::from_fields(
            FormMode::Edit(Box::new(target)),
            &fields,
            calendar,
            reminder,
            time_locked,
        );
        // Dirty is measured against the fresh copy, so the re-applied edit counts.
        if let FormMode::Edit(t) = &next.mode {
            let plain = EditableFields::from_data(&t.base, tz);
            let cal = t.snapshot.calendar.clone();
            next.initial =
                Self::from_fields(FormMode::Create, &plain, cal, reminder, time_locked).values();
        }
        next.occurrence_day = day;
        *self = next;
    }

    /// The edit part of an edit + move was saved: later saves start from the
    /// server's copy (V9). Typed values stay as they are.
    pub fn rebase(&mut self, fresh: EventResource, base: EventData) {
        if let FormMode::Edit(t) = &mut self.mode {
            t.snapshot = fresh;
            t.base = base;
        }
    }

    /// The event vanished on the server: keep the typed values in a create form.
    pub fn into_create(mut self) -> Self {
        self.mode = FormMode::Create;
        self.saving = false;
        self.banner = None;
        if let Reminder::Locked(_) = self.reminder {
            self.reminder = Reminder::Editable(None);
        }
        self.time_locked = false;
        self.occurrence_day = None;
        self
    }
}

impl Values {
    fn placeholder() -> Self {
        Self {
            title: String::new(),
            start_date: String::new(),
            start_time: String::new(),
            end_date: String::new(),
            end_time: String::new(),
            all_day: false,
            calendar: Url::parse("about:blank").expect("static URL"),
            travel: TravelChoice::None,
            location: String::new(),
            reminder: Reminder::Editable(None),
            notes: String::new(),
        }
    }
}

#[cfg(test)]
mod tests;
