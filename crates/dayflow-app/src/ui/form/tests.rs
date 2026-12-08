use chrono::{NaiveDate, NaiveDateTime, TimeDelta};
use chrono_tz::{Asia::Ho_Chi_Minh, Europe::Berlin};
use dayflow_core::change::{EventChange, LockReason, Timing};
use dayflow_core::{EventResource, EventTime, OccKey, TzRef};
use url::Url;

use super::*;

const SIMPLE: &str = include_str!("../../../../dayflow-ical/tests/fixtures/apple-simple.ics");
const FULL: &str = include_str!("../../../../dayflow-ical/tests/fixtures/apple-full.ics");
const RECURRING: &str = include_str!("../../../../dayflow-ical/tests/fixtures/apple-recurring.ics");
const MULTI_ALARM: &str = include_str!("../../../../dayflow-ical/tests/fixtures/multi-alarm.ics");
const ALLDAY_ALARM: &str =
    include_str!("../../../../dayflow-ical/tests/fixtures/apple-allday-alarm.ics");

fn cal(name: &str) -> Url {
    Url::parse(&format!("https://example.invalid/{name}/")).expect("url")
}

fn res(raw: &str) -> EventResource {
    let c = cal("work");
    dayflow_ical::parse_resource(
        raw,
        c.clone(),
        c.join("e.ics").expect("url"),
        Some("\"1\"".into()),
    )
    .expect("parses")
    .expect("event")
}

fn dt(y: i32, m: u32, d: u32, h: u32, mi: u32) -> NaiveDateTime {
    NaiveDate::from_ymd_opt(y, m, d)
        .and_then(|x| x.and_hms_opt(h, mi, 0))
        .expect("datetime")
}

fn edit_form(r: EventResource, rid: Option<EventTime>) -> FormState {
    let key = OccKey {
        href: r.href.clone(),
        recurrence_id: rid,
    };
    let base = r.occurrence_data(&key, &Ho_Chi_Minh).expect("occurrence");
    FormState::edit(
        EditTarget {
            key,
            snapshot: r,
            base,
        },
        &Ho_Chi_Minh,
        false,
    )
}

fn submit(f: &mut FormState) -> Submission {
    let fields = f.validate(&Ho_Chi_Minh).expect("valid form");
    f.submission(&fields, &Ho_Chi_Minh).expect("submission")
}

fn created() -> FormState {
    FormState::create(dt(2026, 12, 11, 10, 0), cal("work"), false)
}

#[test]
fn create_defaults_one_hour_at_start() {
    let f = created();
    assert_eq!(f.start_date, "Th 6, 11/12/2026");
    assert_eq!(
        (f.start_time.as_str(), f.end_time.as_str()),
        ("10:00", "11:00")
    );
    assert_eq!(f.travel, TravelChoice::None);
    assert_eq!(f.reminder, Reminder::Editable(None));
    assert!(!f.is_dirty());
}

#[test]
fn next_quarter_rounds_up() {
    assert_eq!(
        next_quarter(dt(2026, 12, 7, 10, 7)),
        dt(2026, 12, 7, 10, 15)
    );
    assert_eq!(
        next_quarter(dt(2026, 12, 7, 10, 15)),
        dt(2026, 12, 7, 10, 30)
    );
    assert_eq!(next_quarter(dt(2026, 12, 7, 23, 50)), dt(2026, 12, 8, 0, 0));
}

#[test]
fn empty_title_is_refused() {
    let mut f = created();
    assert!(f.validate(&Ho_Chi_Minh).is_none());
    assert_eq!(f.errors.title.as_deref(), Some("Nhập tiêu đề"));
    assert_eq!(f.errors.first_stop("s", "e"), Some(ids::TITLE));
}

#[test]
fn create_builds_new_event_with_travel_and_reminder() {
    let mut f = created();
    f.update(Msg::Title(" Khám răng ".into()));
    f.update(Msg::Travel(3)); // 30 phút
    f.update(Msg::Reminder(Some(TimeDelta::minutes(15))));
    f.update(Msg::Location("Nha khoa".into()));
    match submit(&mut f) {
        Submission::Create { calendar, event } => {
            assert_eq!(calendar, cal("work"));
            assert_eq!(event.summary, "Khám răng");
            assert_eq!(event.location.as_deref(), Some("Nha khoa"));
            assert_eq!(event.description, None);
            assert_eq!(event.travel, Some(TimeDelta::minutes(30)));
            assert_eq!(event.reminder, Some(TimeDelta::minutes(15)));
            assert_eq!(
                event.timing,
                Timing::Timed {
                    start: dt(2026, 12, 11, 3, 0).and_utc(),
                    end: dt(2026, 12, 11, 4, 0).and_utc(),
                }
            );
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn moving_the_start_keeps_the_duration() {
    let mut f = created();
    f.update(Msg::EndTime("11:30".into()));
    f.update(Msg::StartTime("14:00".into()));
    assert_eq!(f.end_time, "15:30");
    f.update(Msg::StartDate("12/12".into()));
    assert_eq!(f.end_date, "Th 7, 12/12/2026");
    // Changing the end only changes the end.
    f.update(Msg::EndTime("16:00".into()));
    assert_eq!(f.start_time, "14:00");
}

#[test]
fn end_before_start_is_an_error_on_the_end_row() {
    let mut f = created();
    f.update(Msg::Title("x".into()));
    f.update(Msg::StartTime("14:00".into()));
    f.update(Msg::EndTime("13:00".into()));
    assert!(f.validate(&Ho_Chi_Minh).is_none());
    assert_eq!(
        f.errors.end.as_deref(),
        Some("Giờ kết thúc phải sau giờ bắt đầu (14:00).")
    );
    f.update(Msg::EndTime("abc".into()));
    f.validate(&Ho_Chi_Minh);
    assert_eq!(f.errors.end.as_deref(), Some("Nhập giờ dạng 09:30"));
    f.update(Msg::StartDate("31/2".into()));
    f.validate(&Ho_Chi_Minh);
    assert_eq!(f.errors.start.as_deref(), Some("Nhập ngày dạng 11/12/2026"));
}

#[test]
fn all_day_same_day_is_valid() {
    let mut f = created();
    f.update(Msg::Title("Sinh nhật".into()));
    f.update(Msg::AllDay);
    match submit(&mut f) {
        Submission::Create { event, .. } => {
            let d = NaiveDate::from_ymd_opt(2026, 12, 11).expect("date");
            assert_eq!(event.timing, Timing::AllDay { first: d, last: d });
            assert_eq!(event.travel, None, "no travel on all-day events");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn all_day_drops_reminders_that_need_a_time() {
    let mut f = created();
    f.update(Msg::Reminder(Some(TimeDelta::minutes(15))));
    f.update(Msg::AllDay);
    assert_eq!(f.reminder, Reminder::Editable(None));
    assert_eq!(
        reminder_options(true, f.reminder),
        vec![None, Some(TimeDelta::zero()), Some(TimeDelta::days(1))]
    );
}

#[test]
fn custom_travel_must_be_1_to_720() {
    let mut f = created();
    f.update(Msg::Title("x".into()));
    assert_eq!(f.update(Msg::Travel(7)), Action::Focus(ids::MINUTES));
    f.update(Msg::Minutes("0".into()));
    assert!(f.validate(&Ho_Chi_Minh).is_none());
    assert_eq!(
        f.errors.travel.as_deref(),
        Some("Nhập số phút từ 1 đến 720")
    );
    f.update(Msg::Minutes("4a5".into()));
    assert_eq!(f.travel, TravelChoice::Custom("45".into()), "digits only");
    assert!(f.validate(&Ho_Chi_Minh).is_some());
}

#[test]
fn dst_gap_time_is_reported() {
    let mut f = FormState::create(dt(2026, 3, 29, 1, 0), cal("work"), false);
    f.update(Msg::Title("x".into()));
    f.update(Msg::StartTime("02:30".into()));
    assert!(f.validate(&Berlin).is_none());
    assert_eq!(
        f.errors.start.as_deref(),
        Some("Giờ này không tồn tại do đổi giờ mùa hè")
    );
}

#[test]
fn untouched_edit_is_unchanged() {
    let mut f = edit_form(res(FULL), None);
    assert!(!f.is_dirty());
    assert_eq!(submit(&mut f), Submission::Unchanged);
}

#[test]
fn title_only_edit_changes_only_the_title() {
    let mut f = edit_form(res(SIMPLE), None);
    f.update(Msg::Title("Nha sĩ".into()));
    assert!(f.is_dirty());
    assert_eq!(
        submit(&mut f),
        Submission::Edit {
            change: EventChange {
                summary: Some("Nha sĩ".into()),
                ..Default::default()
            },
            move_to: None,
        }
    );
}

#[test]
fn calendar_change_is_a_move() {
    let mut f = edit_form(res(SIMPLE), None);
    f.update(Msg::Calendar(cal("home")));
    assert_eq!(
        submit(&mut f),
        Submission::Edit {
            change: EventChange::default(),
            move_to: Some(cal("home")),
        }
    );
}

fn rid(d: u32) -> EventTime {
    EventTime::Zoned {
        local: dt(2026, 9, d, 9, 0),
        tzid: "Asia/Ho_Chi_Minh".into(),
        tz: TzRef::Iana(Ho_Chi_Minh),
    }
}

#[test]
fn occurrence_title_edit_has_no_timing_and_no_move() {
    let mut f = edit_form(res(RECURRING), Some(rid(17)));
    assert!(f.is_occurrence());
    assert!(f.calendar_locked());
    assert_eq!(f.start_time, "09:00");
    assert_eq!(f.start_date, "Th 5, 17/9/2026");
    assert_eq!(
        f.occurrence_day.map(occurrence_label).as_deref(),
        Some("Thứ Năm 17/9")
    );
    f.update(Msg::Title("Retro".into()));
    f.calendar = cal("home"); // even if set somehow, an occurrence never moves
    match submit(&mut f) {
        Submission::Edit { change, move_to } => {
            assert_eq!(change.summary.as_deref(), Some("Retro"));
            assert_eq!(change.timing, None);
            assert_eq!(move_to, None);
        }
        other => panic!("{other:?}"),
    }
    assert!(!f.focus_items().contains(&ids::CALENDAR));
}

#[test]
fn reading_travel_and_alarms_from_the_server() {
    // apple-full: 15-minute reminder, travel from the iPhone.
    let f = edit_form(res(FULL), None);
    assert!(matches!(f.reminder, Reminder::Editable(Some(_))));
    let f = edit_form(res(MULTI_ALARM), None);
    assert_eq!(f.reminder, Reminder::Locked(LockReason::Multiple));
    assert!(!f.focus_items().contains(&ids::REMINDER));
    let f = edit_form(res(ALLDAY_ALARM), None);
    assert_eq!(f.reminder, Reminder::Locked(LockReason::Unsupported));
    assert_eq!(
        TravelChoice::from_delta(Some(TimeDelta::minutes(45))),
        TravelChoice::Custom("45".into())
    );
}

#[test]
fn locked_reminder_is_never_written() {
    let mut f = edit_form(res(MULTI_ALARM), None);
    f.update(Msg::Reminder(Some(TimeDelta::minutes(5))));
    f.update(Msg::Title("x".into()));
    match submit(&mut f) {
        Submission::Edit { change, .. } => assert_eq!(change.reminder, None),
        other => panic!("{other:?}"),
    }
}

#[test]
fn focus_order_follows_visible_fields() {
    let mut f = created();
    assert_eq!(
        f.focus_items(),
        vec![
            ids::TITLE,
            ids::START_DATE,
            ids::START_TIME,
            ids::END_DATE,
            ids::END_TIME,
            ids::ALL_DAY,
            ids::CALENDAR,
            ids::TRAVEL,
            ids::LOCATION,
            ids::REMINDER,
            ids::NOTES,
            ids::CANCEL,
            ids::SAVE,
        ]
    );
    f.update(Msg::AllDay);
    let items = f.focus_items();
    assert!(!items.contains(&ids::START_TIME) && !items.contains(&ids::TRAVEL));
    let e = edit_form(res(SIMPLE), None);
    assert!(e.focus_items().contains(&ids::DELETE));
    // V17: unknown PC zone hides date and time stops.
    let key = OccKey {
        href: res(SIMPLE).href,
        recurrence_id: None,
    };
    let r = res(SIMPLE);
    let base = r.occurrence_data(&key, &Ho_Chi_Minh).expect("base");
    let locked = FormState::edit(
        EditTarget {
            key,
            snapshot: r,
            base,
        },
        &Ho_Chi_Minh,
        true,
    );
    assert!(!locked.focus_items().contains(&ids::START_DATE));
}

#[test]
fn time_locked_form_never_changes_the_time() {
    let r = res(SIMPLE);
    let key = OccKey {
        href: r.href.clone(),
        recurrence_id: None,
    };
    let base = r.occurrence_data(&key, &Ho_Chi_Minh).expect("base");
    let mut f = FormState::edit(
        EditTarget {
            key,
            snapshot: r,
            base,
        },
        &Ho_Chi_Minh,
        true,
    );
    f.start_time = "23:00".into(); // cannot happen through the UI
    f.update(Msg::AllDay); // ignored
    assert!(!f.all_day);
    f.update(Msg::Title("x".into()));
    match submit(&mut f) {
        Submission::Edit { change, .. } => assert_eq!(change.timing, None),
        other => panic!("{other:?}"),
    }
}

#[test]
fn arrows_step_the_focused_time_and_menus() {
    let mut f = created();
    assert!(f.arrow(Some(ids::START_TIME), 0, -1));
    assert_eq!(
        (f.start_time.as_str(), f.end_time.as_str()),
        ("10:15", "11:15")
    );
    assert!(f.arrow(Some(ids::END_TIME), 0, 1));
    assert_eq!(f.end_time, "11:00");
    assert!(!f.arrow(Some(ids::TITLE), 0, 1));
    f.update(Msg::Toggle(Menu::Travel));
    f.arrow(None, 0, 1);
    assert_eq!(f.travel, TravelChoice::Preset(5));
    f.update(Msg::CloseMenu);
    f.update(Msg::Toggle(Menu::StartDate));
    f.arrow(None, 1, 0);
    assert_eq!(
        f.picker_cursor,
        NaiveDate::from_ymd_opt(2026, 12, 12).expect("d")
    );
    assert!(f.page(true));
    assert_eq!(
        f.picker_cursor,
        NaiveDate::from_ymd_opt(2027, 1, 12).expect("d")
    );
    let cursor = f.picker_cursor;
    assert_eq!(f.update(Msg::Pick(cursor)), Action::Focus(ids::START_DATE));
    assert_eq!(f.start_date, "Th 3, 12/1/2027");
    assert_eq!(f.end_date, "Th 3, 12/1/2027", "end follows the start");
}

#[test]
fn normalise_formats_typed_values() {
    let mut f = created();
    f.update(Msg::StartTime("930".into()));
    f.update(Msg::StartDate("1/1".into()));
    f.normalise();
    assert_eq!(f.start_time, "09:30");
    assert_eq!(f.start_date, "Th 5, 1/1/2026");
}

#[test]
fn reapply_puts_my_change_on_the_fresh_copy() {
    let r = res(SIMPLE);
    let mut f = edit_form(r.clone(), None);
    f.update(Msg::Title("Mine".into()));
    let fields = f.validate(&Ho_Chi_Minh).expect("valid");
    let t = f.edit_target().expect("edit").clone();
    let mine = EventChange::diff(&t.base, &fields, &Ho_Chi_Minh);

    let mut fresh = r;
    fresh.etag = Some("\"2\"".into());
    let mut base = fresh.master.clone().expect("master");
    base.location = Some("Room 2".into());
    f.reapply(fresh, base, &mine, &Ho_Chi_Minh);
    assert_eq!(f.title, "Mine");
    assert_eq!(f.location, "Room 2");
    assert_eq!(
        f.edit_target()
            .and_then(|t| t.snapshot.etag.clone())
            .as_deref(),
        Some("\"2\"")
    );
    assert!(f.is_dirty(), "the re-applied edit still needs saving");
}

#[test]
fn deleted_elsewhere_becomes_a_create_form() {
    let mut f = edit_form(res(SIMPLE), None);
    f.update(Msg::Title("Mine".into()));
    let mut c = f.into_create();
    assert!(c.edit_target().is_none());
    assert!(matches!(submit(&mut c), Submission::Create { .. }));
}

#[test]
fn saving_freezes_the_form() {
    let mut f = created();
    f.saving = true;
    f.update(Msg::Title("x".into()));
    assert_eq!(f.title, "");
    assert!(!f.arrow(Some(ids::START_TIME), 0, 1));
}
