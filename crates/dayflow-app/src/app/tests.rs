//! `planning-interactions` wiring: gestures, shortcuts and Tab on a Main
//! screen built from fixtures (no network: writes are only started, never run).

use chrono::{NaiveDate, NaiveDateTime, TimeZone};
use chrono_tz::Asia::Ho_Chi_Minh;
use dayflow_caldav::{Credentials, SyncAction};
use dayflow_core::Calendar;
use iced::keyboard::Modifiers;

use super::*;
use crate::ui::grid::interaction::{Grabbed, PressTarget};

const SIMPLE: &str = include_str!("../../../dayflow-ical/tests/fixtures/apple-simple.ics");
const RECURRING: &str = include_str!("../../../dayflow-ical/tests/fixtures/apple-recurring.ics");

fn cal() -> Url {
    Url::parse("https://example.invalid/c/").expect("url")
}

fn res(raw: &str, name: &str) -> EventResource {
    dayflow_ical::parse_resource(
        raw,
        cal(),
        cal().join(name).expect("url"),
        Some("\"e1\"".into()),
    )
    .expect("parses")
    .expect("event")
}

fn day(d: u32) -> NaiveDate {
    if d >= 28 {
        NaiveDate::from_ymd_opt(2026, 9, d).expect("date")
    } else {
        NaiveDate::from_ymd_opt(2026, 10, d).expect("date")
    }
}

fn at(d: u32, h: u32, m: u32) -> NaiveDateTime {
    day(d).and_hms_opt(h, m, 0).expect("time")
}

/// Week of Mon 28/9: "Dentist" Thu 1/10 15:00-16:00 and a weekday standup 09:00.
fn app() -> Dayflow {
    let zone = LocalZone {
        tz: Ho_Chi_Minh,
        fallback: false,
    };
    let days = view::visible_days(ViewKind::Week, day(1));
    let range = time_range(&days, &zone.tz);
    let mut sync = SyncState::new(range);
    sync.start();
    let now = Utc.with_ymd_and_hms(2026, 9, 1, 0, 0, 0).unwrap();
    let calendars = vec![Calendar {
        url: cal(),
        display_name: "c".into(),
        color: None,
        ctag: Some("1".into()),
        components: dayflow_core::Components::EVENTS_ONLY,
    }];
    for a in sync.on_calendars(calendars, sync.list_generation(), now) {
        if let SyncAction::Fetch {
            calendar,
            range,
            generation,
            ..
        } = a
        {
            let r = vec![res(SIMPLE, "simple.ics"), res(RECURRING, "standup.ics")];
            sync.on_events(&calendar, range, generation, r, now);
        }
    }
    let client = CalDavClient::new(
        cal(),
        Credentials {
            username: "a".into(),
            password: "b".into(),
        },
    )
    .expect("client");
    let mut config = AppConfig::default();
    config.ui.view = ViewKind::Week;
    let mut app = Dayflow {
        notify: crate::notify::NotifyEngine::default(),
        notifier: std::sync::Arc::new(crate::notify::NullNotifier),
        tray_ok: false,
        window_open: true,
        window_hidden: false,
        background_id: 0,
        in_background: false,
        config,
        config_path: None,
        secrets: None,
        zone,
        today: day(1),
        system: Mode::Light,
        screen: Screen::Main(Box::new(MainState {
            todo: Default::default(),
            create_menu: false,
            client,
            sync,
            anchor: day(1),
            events: Vec::new(),
            days,
            layout: layout::layout(&[], &[]),
            colors: HashMap::new(),
            selected: None,
            popover: None,
            expanded: false,
            scrolled: true,
            scroll_y: 0.0,
            cache: canvas::Cache::new(),
            focus: FocusChain::new(&FocusStop::MAIN.map(FocusStop::id)),
            writes: Writes::default(),
            form: None,
            modal: None,
            notices: Notices::default(),
            retry: None,
            gesture: Gesture::Idle,
            last_point: None,
            modifiers: Modifiers::default(),
            viewport_h: 600.0,
            locks: Vec::new(),
            warnings: HashMap::new(),
            pending_create: None,
            plan: None,
            theme_menu: None,
            sidebar_drag: None,
            settings: None,
            mini: MiniState::new(day(1), day(1)),
        })),
        spinner: kit::spinner::SpinnerClock::new(),
        tz_label: String::new(),
        window: iced::Size::new(1200.0, 800.0),
        win: Default::default(),
        window_pos: None,
        bounds: None,
        bounds_dirty: false,
        suspended: None,
        reminder: None,
        reminder_day: None,
        autostart: Box::new(crate::autostart::fake::Memory::default()),
    };
    app.rebuild();
    app
}

fn main(app: &Dayflow) -> &MainState {
    match &app.screen {
        Screen::Main(m) => m,
        Screen::Setup(_) => panic!("main screen"),
    }
}

fn main_mut(app: &mut Dayflow) -> &mut MainState {
    match &mut app.screen {
        Screen::Main(m) => m,
        Screen::Setup(_) => panic!("main screen"),
    }
}

fn event<'a>(app: &'a Dayflow, summary: &str, d: u32) -> &'a DisplayEvent {
    main(app)
        .events
        .iter()
        .find(|e| e.data.summary == summary && e.start.date() == day(d))
        .unwrap_or_else(|| panic!("{summary} on {d}"))
}

fn point(d: u32, minute: f32) -> GridPoint {
    GridPoint {
        date: day(d),
        editable: true,
        minute,
        x: f32::from(d as u16) * 100.0,
        y: minute * 0.8,
    }
}

fn grab(e: &DisplayEvent) -> Grabbed {
    Grabbed {
        key: e.key.clone(),
        start: e.start,
        end: e.end,
    }
}

/// Press on `e`, drag to `to`, release there.
fn drag(app: &mut Dayflow, e: &DisplayEvent, from: GridPoint, to: GridPoint) -> Task<Message> {
    let _ = app.update(Message::Grid(GridMsg::Press {
        target: PressTarget::Chip(grab(e)),
        at: from,
        anchor: None,
        double: false,
    }));
    let _ = app.update(Message::Grid(GridMsg::Drag(to)));
    app.update(Message::Grid(GridMsg::Release(to)))
}

fn titles_on(app: &Dayflow, summary: &str) -> Vec<NaiveDateTime> {
    main(app)
        .events
        .iter()
        .filter(|e| e.data.summary == summary)
        .map(|e| e.start)
        .collect()
}

#[test]
fn drag_moves_optimistically_and_keeps_the_selection() {
    let mut app = app();
    let e = event(&app, "Dentist", 1).clone();
    assert_eq!(e.start, at(1, 15, 0));
    // Grabbed 30 minutes into the event, released at 17:00 the next day.
    let _ = drag(&mut app, &e, point(1, 930.0), point(2, 1020.0));
    assert_eq!(titles_on(&app, "Dentist"), vec![at(2, 16, 30)]);
    let m = main(&app);
    assert_eq!(m.selected.as_ref(), Some(&e.key));
    assert!(m.gesture.is_idle());
    assert!(m.writes.is_pending(&e.key.href));
    // Saving: the chip is locked for another drag (PRP Q6).
    let i = m.events.iter().position(|x| x.key == e.key).unwrap();
    assert_eq!(m.locks[i], Some(crate::ui::grid::SAVING));
}

#[test]
fn dragging_one_occurrence_changes_only_it_and_says_so() {
    let mut app = app();
    let e = event(&app, "Team standup", 29).clone();
    assert!(e.key.recurrence_id.is_some());
    let _ = drag(&mut app, &e, point(29, 545.0), point(29, 665.0));
    assert!(titles_on(&app, "Team standup").contains(&at(29, 11, 0)));
    assert!(titles_on(&app, "Team standup").contains(&at(30, 9, 0)));
    let m = main(&app);
    let n = m.notices.current().expect("notice");
    assert_eq!(n.title, "Đã dời lần này. Các lần khác giữ nguyên.");
}

#[test]
fn ctrl_d_duplicates_and_selects_the_copy() {
    let mut app = app();
    let e = event(&app, "Dentist", 1).clone();
    main_mut(&mut app).selected = Some(e.key.clone());
    let _ = app.update(Message::DuplicateSelected);
    assert_eq!(titles_on(&app, "Dentist"), vec![at(1, 15, 0), at(1, 15, 0)]);
    let m = main(&app);
    let sel = m.selected.as_ref().expect("copy selected");
    assert_ne!(sel.href, e.key.href);
    // The source stays editable while the copy saves.
    assert_eq!(m.edit_blocker(&e.key), None);
}

#[test]
fn alt_drag_copies_and_leaves_the_original() {
    let mut app = app();
    let e = event(&app, "Dentist", 1).clone();
    let _ = app.update(Message::Modifiers(Modifiers::ALT));
    let _ = drag(&mut app, &e, point(1, 930.0), point(3, 930.0));
    assert_eq!(titles_on(&app, "Dentist"), vec![at(1, 15, 0), at(3, 15, 0)]);
    let sel = main(&app).selected.clone().expect("copy selected");
    assert_ne!(sel.href, e.key.href);
}

#[test]
fn offline_refuses_the_drag_but_still_selects_on_click() {
    let mut app = app();
    main_mut(&mut app).sync.status = SyncStatus::Offline {
        last_sync: None,
        error: "down".into(),
    };
    let e = event(&app, "Dentist", 1).clone();
    let _ = drag(&mut app, &e, point(1, 930.0), point(2, 1020.0));
    assert_eq!(titles_on(&app, "Dentist"), vec![at(1, 15, 0)]);
    assert!(main(&app).writes.pending.is_empty());
    let _ = app.update(Message::Grid(GridMsg::Press {
        target: PressTarget::Chip(grab(&e)),
        at: point(1, 930.0),
        anchor: None,
        double: false,
    }));
    let _ = app.update(Message::Grid(GridMsg::Release(point(1, 930.0))));
    assert_eq!(main(&app).selected.as_ref(), Some(&e.key));
}

#[test]
fn escape_cancels_a_drag_then_closes_popover_then_deselects() {
    let mut app = app();
    let e = event(&app, "Dentist", 1).clone();
    let _ = app.update(Message::Grid(GridMsg::Press {
        target: PressTarget::Chip(grab(&e)),
        at: point(1, 930.0),
        anchor: None,
        double: false,
    }));
    let _ = app.update(Message::Grid(GridMsg::Drag(point(2, 1020.0))));
    let _ = app.update(Message::Escape);
    let _ = app.update(Message::Grid(GridMsg::Release(point(2, 1020.0))));
    assert!(main(&app).writes.pending.is_empty(), "nothing written");

    let m = main_mut(&mut app);
    m.selected = Some(e.key.clone());
    m.popover = Some(Rectangle::default());
    let _ = app.update(Message::Escape);
    assert!(main(&app).popover.is_none());
    assert!(main(&app).selected.is_some());
    let _ = app.update(Message::Escape);
    assert!(main(&app).selected.is_none());
}

#[test]
fn click_drag_on_empty_space_opens_the_form_on_that_range() {
    let mut app = app();
    let _ = app.update(Message::Grid(GridMsg::Press {
        target: PressTarget::Empty,
        at: point(30, 600.0),
        anchor: None,
        double: false,
    }));
    let _ = app.update(Message::Grid(GridMsg::Drag(point(30, 690.0))));
    let _ = app.update(Message::Grid(GridMsg::Release(point(30, 690.0))));
    let m = main(&app);
    assert!(m.form.is_some());
    assert_eq!(m.pending_create, Some((at(30, 10, 0), at(30, 11, 30))));
    // Esc on an untouched form closes it and the region.
    let _ = app.update(Message::Escape);
    assert!(main(&app).form.is_none());
    assert!(main(&app).pending_create.is_none());
}

#[test]
fn keys_do_nothing_without_a_selection_or_behind_a_form() {
    let mut app = app();
    let _ = app.update(Message::DeleteSelected);
    let _ = app.update(Message::DuplicateSelected);
    assert!(main(&app).modal.is_none());
    assert!(main(&app).writes.pending.is_empty());
    let e = event(&app, "Dentist", 1).clone();
    main_mut(&mut app).selected = Some(e.key.clone());
    // Enter opens the form; behind it Delete / Ctrl+D / N are ignored.
    let _ = app.update(Message::Activate);
    assert!(main(&app).form.is_some());
    let _ = app.update(Message::DeleteSelected);
    let _ = app.update(Message::DuplicateSelected);
    assert!(main(&app).modal.is_none());
    assert!(main(&app).writes.pending.is_empty());
}

#[test]
fn delete_key_asks_before_deleting() {
    let mut app = app();
    let e = event(&app, "Dentist", 1).clone();
    main_mut(&mut app).selected = Some(e.key.clone());
    let _ = app.update(Message::DeleteSelected);
    assert!(matches!(main(&app).modal, Some(Modal::Delete { .. })));
    assert!(main(&app).writes.pending.is_empty());
}

#[test]
fn tab_walks_the_events_then_leaves_the_grid() {
    let mut app = app();
    main_mut(&mut app)
        .focus
        .refocus_visible(FocusStop::Refresh.id());
    let _ = app.update(Message::Tab(false));
    let first = main(&app).events[0].key.clone();
    assert_eq!(main(&app).selected.as_ref(), Some(&first));
    assert!(main(&app).focus.ring(FocusStop::Grid.id()));
    let n = main(&app).events.len();
    for _ in 1..n {
        let _ = app.update(Message::Tab(false));
    }
    assert_eq!(
        main(&app).selected.as_ref(),
        main(&app).events.last().map(|e| &e.key)
    );
    // Past the last event focus goes on (wraps to the sidebar), no trap.
    let _ = app.update(Message::Tab(false));
    assert!(main(&app).selected.is_none());
    assert!(main(&app).focus.ring(FocusStop::MiniPrev.id()));
    // Shift+Tab from the sidebar comes back to the last event.
    let _ = app.update(Message::Tab(true));
    assert_eq!(
        main(&app).selected.as_ref(),
        main(&app).events.last().map(|e| &e.key)
    );
}

#[test]
fn autoscroll_only_near_the_edges_while_dragging() {
    let mut app = app();
    let e = event(&app, "Dentist", 1).clone();
    let m = main_mut(&mut app);
    m.scroll_y = 300.0;
    m.gesture = Gesture::press(
        PressTarget::Chip(grab(&e)),
        point(1, 930.0),
        None,
        None,
        false,
    );
    m.last_point = Some(GridPoint {
        y: 300.0 + 590.0,
        ..point(1, 930.0)
    });
    assert_eq!(m.autoscroll_dir(), 0, "not dragging yet");
    m.gesture.drag(point(1, 1000.0), false);
    m.last_point = Some(GridPoint {
        y: 300.0 + 590.0,
        ..point(1, 930.0)
    });
    assert_eq!(m.autoscroll_dir(), 1);
    m.last_point = Some(GridPoint {
        y: 310.0,
        ..point(1, 930.0)
    });
    assert_eq!(m.autoscroll_dir(), -1);
    let _ = app.update(Message::AutoScroll);
    assert_eq!(main(&app).scroll_y, 292.0);
}

// ---------------------------------------------------------------- plan-mode

/// Plan mode with Thu 1/10 as "today" ("Dentist" 15:00 is a today event).
fn planning() -> Dayflow {
    let mut app = app();
    let _ = app.enter_plan_at(day(1));
    app
}

fn read_only_point(minute: f32) -> GridPoint {
    GridPoint {
        editable: false,
        ..point(1, minute)
    }
}

#[test]
fn plan_mode_shows_today_and_tomorrow_and_esc_restores_the_week() {
    let mut app = planning();
    assert_eq!(main(&app).days, vec![day(1), day(2)]);
    let _ = app.update(Message::Tab(false));
    assert_eq!(main(&app).focus.current(), Some("plan-today"));
    // No week navigation while planning.
    let _ = app.update(Message::Next);
    let _ = app.update(Message::SetView(ViewKind::Day));
    assert_eq!(main(&app).days, vec![day(1), day(2)]);
    assert_eq!(app.config.ui.view, ViewKind::Week);
    let _ = app.update(Message::Escape);
    let m = main(&app);
    assert!(m.plan.is_none());
    assert_eq!(m.days, view::visible_days(ViewKind::Week, day(1)));
}

#[test]
fn plan_keys_switch_three_days_and_collapse_today() {
    let mut app = planning();
    let _ = app.update(Message::Plan(PlanMsg::Days(3)));
    assert_eq!(main(&app).days, vec![day(1), day(2), day(3), day(4)]);
    assert_eq!(app.config.ui.plan_days, 3);
    let _ = app.update(Message::Plan(PlanMsg::ToggleToday));
    assert!(app.config.ui.plan_today_collapsed);
    assert_eq!(main(&app).days, vec![day(2), day(3), day(4)]);
    // Outside Plan mode the keys do nothing.
    let _ = app.update(Message::Plan(PlanMsg::Exit));
    let _ = app.update(Message::Plan(PlanMsg::Days(1)));
    assert_eq!(app.config.ui.plan_days, 3);
}

#[test]
fn today_events_are_read_only_and_ctrl_d_copies_them_to_tomorrow() {
    let mut app = planning();
    let e = event(&app, "Dentist", 1).clone();
    main_mut(&mut app).selected = Some(e.key.clone());
    assert!(main(&app).plan_read_only(&e.key));
    let _ = app.update(Message::EditSelected);
    let _ = app.update(Message::DeleteSelected);
    assert!(main(&app).form.is_none() && main(&app).modal.is_none());
    let _ = app.update(Message::DuplicateSelected);
    assert_eq!(titles_on(&app, "Dentist"), vec![at(1, 15, 0), at(2, 15, 0)]);
}

#[test]
fn dragging_out_of_today_copies_without_alt() {
    let mut app = planning();
    let e = event(&app, "Dentist", 1).clone();
    let _ = drag(&mut app, &e, read_only_point(930.0), point(2, 990.0));
    assert_eq!(titles_on(&app, "Dentist"), vec![at(1, 15, 0), at(2, 16, 0)]);
    // Dropped back on today: nothing happens.
    let _ = drag(
        &mut app,
        &e,
        read_only_point(930.0),
        read_only_point(1000.0),
    );
    assert_eq!(titles_on(&app, "Dentist"), vec![at(1, 15, 0), at(2, 16, 0)]);
}

#[test]
fn plan_summary_follows_the_drag_preview() {
    let mut app = planning();
    let e = event(&app, "Dentist", 1).clone();
    let before = plan::summary(&main(&app).events, &main(&app).gesture, day(2));
    let _ = app.update(Message::Grid(GridMsg::Press {
        target: PressTarget::Chip(grab(&e)),
        at: read_only_point(930.0),
        anchor: None,
        double: false,
    }));
    let _ = app.update(Message::Grid(GridMsg::Drag(point(2, 1200.0))));
    let during = plan::summary(&main(&app).events, &main(&app).gesture, day(2));
    assert_eq!(
        during.scheduled - before.scheduled,
        chrono::TimeDelta::hours(1)
    );
}

#[test]
fn system_theme_changes_mode_only_for_system_pref() {
    use iced::theme::Mode as Os;
    let mut app = app();
    assert_eq!(app.mode(), Mode::Light);
    let _ = app.update(Message::SystemTheme(Os::Dark));
    assert_eq!(app.mode(), Mode::Dark, "follows Windows");
    let _ = app.update(Message::SystemTheme(Os::None));
    assert_eq!(app.mode(), Mode::Dark, "unknown keeps the last one");
    let _ = app.update(Message::SetTheme(dayflow_core::ThemePref::Light));
    assert_eq!(app.config.ui.theme, dayflow_core::ThemePref::Light);
    let _ = app.update(Message::SystemTheme(Os::Dark));
    assert_eq!(app.mode(), Mode::Light, "an explicit choice wins");
    let _ = app.update(Message::SetTheme(dayflow_core::ThemePref::System));
    assert_eq!(app.mode(), Mode::Dark, "back to Windows' mode");
}

#[test]
fn theme_menu_opens_navigates_and_applies_with_the_keyboard() {
    use dayflow_core::ThemePref;
    let mut app = app();
    let _ = app.update(Message::ThemeMenu);
    assert_eq!(
        main(&app).theme_menu,
        Some(0),
        "starts on the current choice"
    );
    let _ = app.update(Message::Arrow(0, 1));
    let _ = app.update(Message::Arrow(0, 1));
    let _ = app.update(Message::Arrow(0, 1));
    assert_eq!(main(&app).theme_menu, Some(2), "clamped at the last row");
    let _ = app.update(Message::Activate);
    assert_eq!(app.config.ui.theme, ThemePref::Dark);
    assert_eq!(main(&app).theme_menu, None);
    let _ = app.update(Message::ThemeMenu);
    assert_eq!(main(&app).theme_menu, Some(2));
    let _ = app.update(Message::Escape);
    assert_eq!(main(&app).theme_menu, None);
    assert_eq!(app.config.ui.theme, ThemePref::Dark, "Esc keeps the choice");
}

#[test]
fn sidebar_drag_resizes_within_limits_and_double_click_resets() {
    let mut app = app();
    let w0 = app.sidebar_width();
    assert_eq!(w0, 240.0);
    let _ = app.update(Message::SidebarDragMove(500.0));
    assert_eq!(
        app.sidebar_width(),
        240.0,
        "moves without a drag are ignored"
    );
    let _ = app.update(Message::SidebarDragStart);
    let _ = app.update(Message::SidebarDragMove(w0)); // grab exactly on the edge
    let _ = app.update(Message::SidebarDragMove(w0 + 50.0));
    assert_eq!(app.sidebar_width(), 290.0);
    let _ = app.update(Message::SidebarDragMove(5000.0));
    assert_eq!(app.sidebar_width(), 360.0);
    let _ = app.update(Message::SidebarDragEnd);
    assert!(main(&app).sidebar_drag.is_none());
    assert_eq!(app.config.ui.sidebar_width, Some(360));
    let _ = app.update(Message::SidebarReset);
    assert_eq!(app.sidebar_width(), 240.0);
    assert_eq!(app.config.ui.sidebar_width, None);
}

#[test]
fn clicking_a_toast_goes_to_the_day_and_selects_the_event() {
    let mut app = app();
    let e = event(&app, "Dentist", 1).clone();
    // Far away in time: the click must navigate back.
    main_mut(&mut app).anchor = day(20);
    let _ = app.update(Message::NotificationClicked(crate::notify::Click {
        occ: e.key.clone(),
        day: day(1),
    }));
    let m = main(&app);
    assert_eq!(m.anchor, day(1));
    assert_eq!(m.selected.as_ref(), Some(&e.key));
}

#[test]
fn closing_with_a_tray_asks_once_then_remembers() {
    let mut app = app();
    app.tray_ok = true;
    // No tray: close just quits (nothing to ask).
    let mut no_tray = crate::app::tests::app();
    let _ = no_tray.update(Message::CloseRequested);
    assert!(main(&no_tray).modal.is_none());
    // With a tray and the default "ask": the dialog opens.
    let _ = app.update(Message::CloseRequested);
    assert!(matches!(main(&app).modal, Some(Modal::CloseAsk)));
    // A second close while it is open is ignored.
    let _ = app.update(Message::CloseRequested);
    assert!(matches!(main(&app).modal, Some(Modal::CloseAsk)));
    // "Chạy nền" is remembered and the dialog closes.
    let _ = app.update(Message::Modal(ModalMsg::Confirm));
    assert!(main(&app).modal.is_none());
    assert_eq!(
        app.config.notify.close_behavior,
        dayflow_core::CloseBehavior::Background
    );
    // The answer hid the window in the tray (kept, so it comes back at once).
    assert!(app.window_open && app.window_hidden);
    // The tray shows it again.
    let _ = app.update(Message::Tray(crate::notify::TrayCmd::Open));
    assert!(app.window_open && !app.window_hidden);
    // Remembered: the next close goes to the tray without a dialog.
    let _ = app.update(Message::CloseRequested);
    assert!(main(&app).modal.is_none());
    assert!(app.window_hidden);
}

#[test]
fn quitting_from_the_dialog_is_remembered() {
    let mut app = app();
    app.tray_ok = true;
    let _ = app.update(Message::CloseRequested);
    let _ = app.update(Message::Modal(ModalMsg::Quit));
    assert_eq!(
        app.config.notify.close_behavior,
        dayflow_core::CloseBehavior::Quit
    );
}

#[test]
fn tray_pause_silences_the_engine_for_an_hour() {
    let mut app = app();
    let _ = app.update(Message::Tray(crate::notify::TrayCmd::Pause));
    assert!(
        app.notify
            .paused_until
            .is_some_and(|t| t > chrono::Utc::now())
    );
}

#[test]
fn window_bounds_are_remembered_and_kept_while_maximized() {
    let mut app = app();
    let size = iced::Size::new(1100.0, 700.0);
    let _ = app.update(Message::Resized(size));
    let _ = app.update(Message::WindowProbe(
        false,
        Some(iced::Point::new(40.0, 30.0)),
    ));
    let normal = dayflow_core::WindowGeometry {
        x: 40,
        y: 30,
        width: 1100,
        height: 700,
        maximized: false,
    };
    assert_eq!(app.bounds, Some(normal));
    assert!(app.bounds_dirty);

    // Maximizing resizes the window first; the normal rectangle must survive.
    let _ = app.update(Message::Resized(iced::Size::new(1920.0, 1040.0)));
    let _ = app.update(Message::WindowProbe(
        true,
        Some(iced::Point::new(-8.0, -8.0)),
    ));
    assert_eq!(
        app.bounds,
        Some(dayflow_core::WindowGeometry {
            maximized: true,
            ..normal
        })
    );

    // The debounce tick writes it to the config.
    let _ = app.update(Message::SaveWindowBounds);
    assert!(!app.bounds_dirty);
    assert_eq!(app.config.ui.window, app.bounds);
}

#[test]
fn minimized_window_does_not_overwrite_bounds() {
    let mut app = app();
    let _ = app.update(Message::Resized(iced::Size::new(1100.0, 700.0)));
    let _ = app.update(Message::WindowProbe(
        false,
        Some(iced::Point::new(40.0, 30.0)),
    ));
    let before = app.bounds;
    let _ = app.update(Message::Resized(iced::Size::new(0.0, 0.0)));
    let _ = app.update(Message::WindowProbe(
        false,
        Some(iced::Point::new(-32000.0, -32000.0)),
    ));
    assert_eq!(app.bounds, before);
}

// ---- UI-11 Settings ----------------------------------------------------------

use super::settings::{Msg as S, Section, ids as sid};

fn open_settings(app: &mut Dayflow) {
    let _ = app.update(Message::SettingsShortcut);
    assert!(app.settings_open(), "Ctrl+, opens the dialog");
}

fn st(app: &Dayflow) -> &settings::SettingsState {
    main(app).settings.as_deref().expect("settings open")
}

#[test]
fn ctrl_comma_toggles_the_dialog_and_focus_returns_to_the_gear() {
    let mut app = app();
    open_settings(&mut app);
    assert!(
        st(&app).focus.ring(sid::NAV),
        "first stop is the section list"
    );
    let _ = app.update(Message::SettingsShortcut);
    assert!(!app.settings_open());
    assert!(main(&app).focus.current() == Some(FocusStop::Gear.id()));
    // The gear does the same without the ring.
    let _ = app.update(Message::OpenSettings);
    assert!(app.settings_open() && !st(&app).focus.ring(sid::NAV));
    let _ = app.update(Message::Escape);
    assert!(!app.settings_open());
}

#[test]
fn the_page_behind_the_dialog_does_not_move() {
    let mut app = app();
    let anchor = main(&app).anchor;
    open_settings(&mut app);
    for m in [
        Message::Next,
        Message::Prev,
        Message::Today,
        Message::Create,
    ] {
        let _ = app.update(m);
    }
    assert_eq!(main(&app).anchor, anchor);
    assert!(main(&app).form.is_none(), "N does not open the form");
}

#[test]
fn arrows_change_section_and_tab_cycles_inside_the_dialog() {
    let mut app = app();
    open_settings(&mut app);
    let _ = app.update(Message::Arrow(0, 1));
    assert_eq!(st(&app).section, Section::Plan);
    let _ = app.update(Message::Arrow(0, 1));
    let _ = app.update(Message::Arrow(0, 1));
    let _ = app.update(Message::Arrow(0, 1));
    assert_eq!(st(&app).section, Section::Account, "stops at the last one");
    // Account: nav -> edit -> close -> x -> nav (no saved password in this fixture).
    let mut seen = Vec::new();
    for _ in 0..4 {
        let _ = app.update(Message::Tab(false));
        seen.push(st(&app).focus.current().expect("focus"));
    }
    assert_eq!(
        seen,
        [sid::EDIT_ACCOUNT, sid::CLOSE, sid::X, sid::NAV],
        "Shift+Tab walks back the same way"
    );
}

#[test]
fn colour_mode_changes_at_once_with_left_and_right() {
    let mut app = app();
    open_settings(&mut app);
    let _ = app.update(Message::Tab(false));
    assert_eq!(st(&app).focus.current(), Some(sid::THEME));
    let _ = app.update(Message::Arrow(1, 0));
    assert_eq!(app.config.ui.theme, ThemePref::Light);
    let _ = app.update(Message::Arrow(1, 0));
    assert_eq!(app.config.ui.theme, ThemePref::Dark);
    let _ = app.update(Message::Arrow(1, 0));
    assert_eq!(app.config.ui.theme, ThemePref::Dark, "stops at the end");
}

#[test]
fn the_timezone_applies_without_a_restart_and_follows_the_pc_again() {
    let mut app = app();
    open_settings(&mut app);
    let _ = app.update(Message::Settings(S::TzPick(Some(chrono_tz::Asia::Tokyo))));
    assert_eq!(app.config.ui.timezone.as_deref(), Some("Asia/Tokyo"));
    assert_eq!(app.zone.tz, chrono_tz::Asia::Tokyo);
    assert!(!app.tz_label.is_empty());
    let _ = app.update(Message::Settings(S::TzPick(None)));
    assert_eq!(app.config.ui.timezone, None);
}

#[test]
fn the_reminder_applies_only_valid_times() {
    let mut app = app();
    open_settings(&mut app);
    let _ = app.update(Message::Arrow(0, 1)); // Lên kế hoạch
    let _ = app.update(Message::Settings(S::ReminderToggle));
    assert_eq!(app.config.plan.reminder.as_deref(), Some("21:00"));
    let _ = app.update(Message::Settings(S::ReminderInput("9:30".into())));
    assert_eq!(app.config.plan.reminder.as_deref(), Some("09:30"));
    let _ = app.update(Message::Settings(S::ReminderInput("25:00".into())));
    assert_eq!(
        app.config.plan.reminder.as_deref(),
        Some("09:30"),
        "a wrong time keeps the last good one"
    );
    assert!(!st(&app).reminder_error, "no error while still typing");
    let seq = st(&app).reminder_seq();
    let _ = app.update(Message::Settings(S::ReminderIdle(seq - 1)));
    assert!(!st(&app).reminder_error, "a stale timer is ignored");
    let _ = app.update(Message::Settings(S::ReminderIdle(seq)));
    assert!(st(&app).reminder_error, "idle judges the field");
    let _ = app.update(Message::Settings(S::ReminderInput("21:15".into())));
    assert!(!st(&app).reminder_error);
    let _ = app.update(Message::Settings(S::ReminderToggle));
    assert_eq!(app.config.plan.reminder, None);
    let _ = app.update(Message::Settings(S::ReminderToggle));
    assert_eq!(
        app.config.plan.reminder.as_deref(),
        Some("21:15"),
        "text is kept"
    );
}

#[test]
fn autostart_writes_the_run_entry_and_reads_it_back() {
    let mut app = app();
    open_settings(&mut app);
    assert_eq!(st(&app).autostart, Some(false));
    let _ = app.update(Message::Settings(S::AutostartToggle));
    assert_eq!(st(&app).autostart, Some(true));
    let cmd = app.autostart.command().expect("read").expect("entry");
    assert!(cmd.ends_with("--minimized"), "{cmd}");
    let _ = app.update(Message::Settings(S::AutostartToggle));
    assert_eq!(st(&app).autostart, Some(false));
    assert_eq!(app.autostart.command().expect("read"), None);
}

#[test]
fn autostart_failure_shows_the_real_state_and_a_message() {
    let mut app = app();
    app.autostart = Box::new(crate::autostart::fake::Memory {
        fail_writes: true,
        ..Default::default()
    });
    open_settings(&mut app);
    let _ = app.update(Message::Settings(S::AutostartToggle));
    assert_eq!(st(&app).autostart, Some(false));
    assert!(st(&app).autostart_error.is_some());
}

#[test]
fn notify_toggle_flips_the_config_and_closing_follows() {
    let mut app = app();
    open_settings(&mut app);
    assert!(app.config.notify.enabled);
    app.tray_ok = true;
    let _ = app.update(Message::Settings(S::NotifyToggle));
    assert!(!app.config.notify.enabled);
    assert!(!app.tray_ok, "tray is removed with the notifications");
    // Off: closing the window quits instead of asking about the tray.
    let _ = app.update(Message::Settings(S::NotifyToggle));
    assert!(app.config.notify.enabled);
}

fn with_server(app: &mut Dayflow) {
    let server = ServerConfig {
        url: Url::parse("https://cal.example.com/alice/").expect("url"),
        username: "alice".into(),
    };
    let store = secrets::MemoryStore::default();
    store.set(&account_key(&server), "pw").expect("store");
    app.config.server = Some(server);
    app.secrets = Some(Box::new(store));
}

fn password_saved(app: &Dayflow) -> bool {
    let server = app.config.server.clone().expect("server");
    app.secrets
        .as_ref()
        .expect("store")
        .get(&account_key(&server))
        .expect("get")
        .is_some()
}

#[test]
fn forgetting_the_password_asks_first_and_then_returns_to_setup() {
    let mut app = app();
    with_server(&mut app);
    open_settings(&mut app);
    assert!(st(&app).password_saved);
    let _ = app.update(Message::Settings(S::AskForget));
    assert!(st(&app).confirm_forget);
    // Esc closes only the confirmation.
    let _ = app.update(Message::Escape);
    assert!(app.settings_open() && !st(&app).confirm_forget);
    assert!(password_saved(&app));
    let _ = app.update(Message::Settings(S::AskForget));
    let _ = app.update(Message::Settings(S::ForgetConfirm));
    assert!(
        matches!(app.screen, Screen::Setup(_)),
        "asks for the password again"
    );
    assert!(!password_saved(&app));
}

#[test]
fn edit_connection_opens_setup_and_cancel_restores_main() {
    let mut app = app();
    open_settings(&mut app);
    let _ = app.update(Message::Settings(S::EditAccount));
    assert!(matches!(app.screen, Screen::Setup(_)));
    assert!(app.suspended.is_some());
    let _ = app.update(Message::Setup(setup::Msg::Cancel));
    assert!(matches!(app.screen, Screen::Main(_)));
    assert!(!app.settings_open(), "the dialog does not come back");
}

#[test]
fn reset_sidebar_works_from_inside_the_dialog() {
    let mut app = app();
    app.config.ui.sidebar_width = Some(300);
    open_settings(&mut app);
    let _ = app.update(Message::SidebarReset);
    assert_eq!(app.config.ui.sidebar_width, None);
}

#[test]
fn the_dialog_cannot_open_over_a_form_or_in_plan_mode() {
    let mut app = app();
    main_mut(&mut app).plan = None;
    let _ = app.update(Message::Create);
    assert!(main(&app).form.is_some());
    let _ = app.update(Message::SettingsShortcut);
    assert!(!app.settings_open());
}

// UI-12 mini month

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).expect("date")
}

#[test]
fn mini_pick_jumps_and_keeps_the_view() {
    let mut app = app();
    let _ = app.update(Message::Mini(MiniMsg::Pick(d(2026, 10, 21))));
    let m = main(&app);
    assert_eq!(m.anchor, d(2026, 10, 21));
    assert_eq!(app.config.ui.view, ViewKind::Week);
    assert_eq!(m.days.first(), Some(&d(2026, 10, 19)));
    assert_eq!(m.mini.month, d(2026, 10, 1));
    // A day of the next month shown in the grid: the month follows.
    let _ = app.update(Message::Mini(MiniMsg::Pick(d(2026, 11, 2))));
    assert_eq!(main(&app).mini.month, d(2026, 11, 1));
}

#[test]
fn mini_month_buttons_do_not_move_the_main_grid() {
    let mut app = app();
    let before = (main(&app).anchor, main(&app).days.clone());
    let _ = app.update(Message::Mini(MiniMsg::Month(true)));
    assert_eq!(main(&app).mini.month, d(2026, 11, 1));
    assert_eq!((main(&app).anchor, main(&app).days.clone()), before);
    // The anchor moving pulls the month back.
    let _ = app.update(Message::Next);
    assert_eq!(main(&app).mini.month, d(2026, 10, 1));
}

#[test]
fn mini_arrows_move_the_cursor_and_enter_picks_it() {
    let mut app = app();
    main_mut(&mut app).focus.refocus_visible("mini-grid");
    let anchor = main(&app).anchor;
    let _ = app.update(Message::Arrow(1, 0));
    let _ = app.update(Message::Arrow(0, 1));
    assert_eq!(main(&app).mini.cursor, anchor + chrono::Days::new(8));
    assert_eq!(main(&app).anchor, anchor, "arrows only browse");
    let _ = app.update(Message::Activate);
    assert_eq!(main(&app).anchor, anchor + chrono::Days::new(8));
}

#[test]
fn mini_page_keys_change_month_from_any_mini_stop() {
    let mut app = app();
    main_mut(&mut app).focus.refocus_visible("mini-next");
    let _ = app.update(Message::Page(true));
    assert_eq!(main(&app).mini.month, d(2026, 11, 1));
    let _ = app.update(Message::Page(false));
    assert_eq!(main(&app).mini.month, d(2026, 10, 1));
}

#[test]
fn mini_month_is_inert_in_plan_mode() {
    let mut app = app();
    let _ = app.update(Message::Plan(PlanMsg::Toggle));
    let (anchor, days, month) = (
        main(&app).anchor,
        main(&app).days.clone(),
        main(&app).mini.month,
    );
    let _ = app.update(Message::Mini(MiniMsg::Pick(d(2026, 10, 21))));
    let _ = app.update(Message::Mini(MiniMsg::Month(true)));
    assert_eq!(main(&app).anchor, anchor);
    assert_eq!(main(&app).days, days);
    assert_eq!(main(&app).mini.month, month);
}

#[test]
fn mini_collapse_is_saved_and_drops_the_grid_from_tab() {
    let mut app = app();
    let _ = app.update(Message::Mini(MiniMsg::Toggle));
    assert!(app.config.ui.mini_month_collapsed);
    assert!(!FocusStop::main_ids(true).contains(&"mini-grid"));
    // Tab from the toggle skips the (hidden) grid on the way back.
    main_mut(&mut app).focus.refocus_visible("mini-next");
    let _ = app.update(Message::Tab(false));
    assert_eq!(main(&app).focus.current(), Some("mini-toggle"));
    let _ = app.update(Message::Mini(MiniMsg::Toggle));
    assert!(!app.config.ui.mini_month_collapsed);
}

#[test]
fn autostart_minimized_toggle_rewrites_the_entry() {
    let mut app = app();
    open_settings(&mut app);
    // Off: toggling the sub-option writes nothing.
    let _ = app.update(Message::Settings(S::AutostartMinimizedToggle));
    assert_eq!(app.autostart.command().expect("read"), None);
    let _ = app.update(Message::Settings(S::AutostartToggle));
    let cmd = app.autostart.command().expect("read").expect("entry");
    assert!(!cmd.ends_with("--minimized"), "{cmd}");
    let _ = app.update(Message::Settings(S::AutostartMinimizedToggle));
    assert!(st(&app).autostart_minimized);
    let cmd = app.autostart.command().expect("read").expect("entry");
    assert!(cmd.ends_with("--minimized"), "{cmd}");
}

#[test]
fn background_mode_starts_only_while_the_window_stays_hidden() {
    let mut app = app();
    // Hidden in the tray: background mode once the delay passes.
    let _ = app.hide_to_tray();
    let first = app.background_id;
    let _ = app.update(Message::BackgroundIdle(first));
    assert!(app.in_background);
    // A tray click shows the window: priorities back, old ids ignored.
    let _ = app.update(Message::Tray(crate::notify::TrayCmd::Open));
    assert!(!app.window_hidden && !app.in_background);
    let _ = app.update(Message::BackgroundIdle(first));
    assert!(!app.in_background);
    // Hidden and shown again within the delay: the pending trim is dropped.
    let _ = app.hide_to_tray();
    let pending = app.background_id;
    let _ = app.update(Message::Tray(crate::notify::TrayCmd::Open));
    let _ = app.update(Message::BackgroundIdle(pending));
    assert!(!app.window_hidden && !app.in_background);
}

#[test]
fn autostart_in_the_tray_keeps_background_mode_when_the_hidden_window_opens() {
    let mut app = app();
    app.tray_ok = true;
    app.config.notify.enabled = true;
    assert!(app.start_in_tray());
    let _ = app.schedule_background();
    let id = app.background_id;
    // The hidden window reports itself open: still in the tray.
    let _ = app.update(Message::WindowOpened);
    let _ = app.update(Message::BackgroundIdle(id));
    assert!(app.window_open && app.window_hidden && app.in_background);
}

// ----------------------------------------------------------------- tasks

const TODO_TIMED: &str = include_str!("../../../dayflow-ical/tests/fixtures/todo-timed.ics");

/// A task due Thu 1/10 10:30 in the test week.
fn todo_raw(status: &str) -> String {
    TODO_TIMED
        .replace("20261209T223000", "20261001T103000")
        .replace("STATUS:NEEDS-ACTION", &format!("STATUS:{status}"))
}

fn todo_res(status: &str, etag: &str) -> dayflow_core::TodoResource {
    dayflow_ical::parse_todo_resource(
        &todo_raw(status),
        cal(),
        cal().join("t.ics").expect("url"),
        Some(etag.into()),
    )
    .expect("parses")
    .expect("task")
}

fn with_task(app: &mut Dayflow, status: &str) -> Url {
    let t = todo_res(status, "\"t1\"");
    let href = t.href.clone();
    let m = main_mut(app);
    let generation = m.sync.generation();
    m.sync.on_todos(&cal(), generation, vec![t]);
    app.rebuild();
    href
}

fn row(app: &Dayflow) -> Option<&DisplayEvent> {
    main(app).events.iter().find(|e| e.todo.is_some())
}

#[test]
fn a_task_is_a_row_at_its_due_time() {
    let mut app = app();
    assert!(row(&app).is_none());
    with_task(&mut app, "NEEDS-ACTION");
    let r = row(&app).expect("row");
    assert_eq!(r.start, at(1, 10, 30));
    assert!(!r.all_day);
    assert!(!r.todo.expect("task").done);
    // Hidden task calendars drop it; completed ones hide by default.
    app.config.ui.hidden_task_calendars.push(cal());
    app.rebuild();
    assert!(row(&app).is_none());
    app.config.ui.hidden_task_calendars.clear();
    let mut app2 = self::app();
    with_task(&mut app2, "COMPLETED");
    assert!(row(&app2).is_none());
    app2.config.ui.show_completed_todos = true;
    app2.rebuild();
    assert!(row(&app2).is_some_and(|r| r.todo.is_some_and(|t| t.done)));
}

#[test]
fn ticking_shows_done_at_once_and_a_failed_write_snaps_back() {
    let mut app = app();
    let href = with_task(&mut app, "NEEDS-ACTION");
    let _ = app.update(Message::Todo(todo::TodoMsg::Tick(href.clone())));
    // Optimistic: done now, kept visible although "show done" is off.
    assert!(row(&app).expect("kept").todo.expect("task").done);
    assert!(main(&app).locks.contains(&Some(crate::ui::grid::SAVING)));
    // A second tick while it saves does nothing.
    let _ = app.update(Message::Todo(todo::TodoMsg::Tick(href.clone())));
    assert!(row(&app).expect("kept").todo.expect("task").done);

    let _ = app.update(Message::Todo(todo::TodoMsg::Saved(Box::new(todo::Saved {
        href: Some(href),
        calendar: cal(),
        from_form: false,
        result: Err(dayflow_caldav::TodoSaveError::Dav(
            dayflow_caldav::Error::Timeout,
        )),
    }))));
    assert!(!row(&app).expect("back").todo.expect("task").done);
    assert!(main(&app).todo.overlay.is_empty());
    assert!(main(&app).notices.current().is_some());
}

#[test]
fn a_saved_tick_replaces_the_cached_task() {
    let mut app = app();
    let href = with_task(&mut app, "NEEDS-ACTION");
    let _ = app.update(Message::Todo(todo::TodoMsg::Tick(href.clone())));
    let fresh = todo_res("COMPLETED", "\"t2\"");
    let _ = app.update(Message::Todo(todo::TodoMsg::Saved(Box::new(todo::Saved {
        href: Some(href.clone()),
        calendar: cal(),
        from_form: false,
        result: Ok(dayflow_caldav::TodoSaved {
            fresh: Some(fresh),
            needs_reload: false,
        }),
    }))));
    let m = main(&app);
    assert!(m.todo.overlay.is_empty());
    let cached = m.sync.todos().find(|t| t.href == href).expect("cached");
    assert!(cached.data.is_done());
    assert_eq!(cached.etag.as_deref(), Some("\"t2\""));
}

#[test]
fn dragging_a_task_moves_its_due_time_not_a_copy() {
    let mut app = app();
    let href = with_task(&mut app, "NEEDS-ACTION");
    let r = row(&app).expect("row").clone();
    let _ = drag(&mut app, &r, point(1, 630.0), point(2, 750.0));
    // The write started: the row shows the new due time before the server answers.
    let moved = row(&app).expect("row");
    assert_eq!(moved.key.href, href);
    assert_eq!(moved.start.date(), day(2));
    assert_eq!(
        main(&app)
            .events
            .iter()
            .filter(|e| e.todo.is_some())
            .count(),
        1
    );
}

#[test]
fn a_task_is_not_busy_time_for_travel_warnings() {
    let mut app = app();
    with_task(&mut app, "NEEDS-ACTION");
    assert!(main(&app).warnings.is_empty());
}

#[test]
fn a_calendar_that_can_hold_tasks_is_listed_even_without_tasks() {
    let mut app = app();
    let m = main_mut(&mut app);
    assert!(m.task_calendars().is_empty(), "events-only calendar");
    m.sync.calendars[0].components = dayflow_core::Components::default();
    assert_eq!(m.sync.todos().count(), 0);
    let listed: Vec<_> = m.task_calendars().iter().map(|c| c.url.clone()).collect();
    assert_eq!(listed, vec![cal()]);
}
