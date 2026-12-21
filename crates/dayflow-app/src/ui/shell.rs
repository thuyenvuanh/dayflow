//! UI-1 / UI-5: sidebar, header and status banners around the grid.

use std::time::Instant;

use chrono::{DateTime, Datelike, NaiveDate, Utc};
use chrono_tz::Tz;
use dayflow_caldav::SyncStatus;
use dayflow_core::ThemePref;
use dayflow_core::view::{self, ViewKind};
use iced::widget::{column, container, mouse_area, row, scrollable, space, stack};
use iced::{Element, Fill, Theme};

use super::kit::Mode;
use super::kit::action_list::{self, Leading};
use super::kit::anchored::Anchored;
use super::kit::banner::{Severity, banner};
use super::kit::button::{
    GroupItem, Variant, button_group, button_with, icon_button, menu_icon_button,
};
use super::kit::calendar::resolve_color;
use super::kit::icon::{Icon, tinted};
use super::kit::metrics::{self, grid as g};
use super::kit::mini_month::{MiniMonth, Rings};
use super::kit::segmented::{Segment, segmented};
use super::kit::spinner::spinner;
use super::kit::theme::tokens;
use super::kit::window_controls::{Action, app_mark, drag_area, window_controls};
use super::kit::{surface, tooltip, typography as ty};
use crate::app::todo::TodoMsg;
use crate::app::{Dayflow, FocusStop, MainState, Message, MiniMsg};

/// "Tháng 12, 2026"; a week over two months: "Th 12 – Th 1, 2027"; a day: "T3, 8 Tháng 12, 2026".
pub fn title_label(view: ViewKind, days: &[NaiveDate]) -> String {
    let (Some(first), Some(last)) = (days.first(), days.last()) else {
        return String::new();
    };
    match view {
        ViewKind::Day => format!(
            "{}, {} Tháng {}, {}",
            super::grid::paint::weekday_label(*first),
            first.day(),
            first.month(),
            first.year()
        ),
        ViewKind::Week if first.month() == last.month() => {
            format!("Tháng {}, {}", first.month(), first.year())
        }
        ViewKind::Week => format!(
            "Th {} – Th {}, {}",
            first.month(),
            last.month(),
            last.year()
        ),
    }
}

/// Short title for narrow headers: "T12, 2026", a day as "T3, 8/12/2026".
pub fn short_title_label(view: ViewKind, days: &[NaiveDate]) -> String {
    let (Some(first), Some(last)) = (days.first(), days.last()) else {
        return String::new();
    };
    match view {
        ViewKind::Day => format!(
            "{}, {}/{}/{}",
            super::grid::paint::weekday_label(*first),
            first.day(),
            first.month(),
            first.year()
        ),
        ViewKind::Week if first.month() == last.month() => {
            format!("T{}, {}", first.month(), first.year())
        }
        ViewKind::Week => format!("T{} – T{}, {}", first.month(), last.month(), last.year()),
    }
}

/// Characters of the usual full title ("Tháng 12, 2026"); the header steps are tuned to it.
const STANDARD_TITLE_CHARS: usize = 14;
/// Rough width of one title character (title_medium).
const TITLE_CHAR_PX: f32 = 10.0;

/// DE009: extra header width a long full title takes (week over two months,
/// a day) compared with the standard one; 0 for the standard title.
pub fn title_extra(view: ViewKind, days: &[NaiveDate]) -> f32 {
    let chars = title_label(view, days).chars().count();
    chars.saturating_sub(STANDARD_TITLE_CHARS) as f32 * TITLE_CHAR_PX
}

/// UI-9: which header controls fit at a window width (steps from the design).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeaderLayout {
    /// "Lên kế hoạch" with its text (else an icon with a tooltip).
    pub plan_label: bool,
    /// `[Ngày | Tuần]` as a segmented control (else one toggle button).
    pub view_segmented: bool,
    /// Refresh button (else F5 / the sidebar status).
    pub refresh: bool,
    /// "T12, 2026" instead of "Tháng 12, 2026".
    pub short_title: bool,
}

/// `title_extra` widens the steps so a long title folds controls earlier
/// instead of squeezing "Tạo" (DE009).
/// The arrow next to "Tạo" (32 + 1 px) pushes the folding points right.
const SPLIT_CREATE_EXTRA: f32 = 33.0;

pub fn header_layout(width: f32, title_extra: f32) -> HeaderLayout {
    use super::kit::metrics::window as w;
    let width = width - title_extra - SPLIT_CREATE_EXTRA;
    HeaderLayout {
        plan_label: width >= w::FULL_HEADER,
        view_segmented: width >= w::SHORT_PLAN_BUTTON,
        refresh: width >= w::SHORT_VIEW_SWITCH,
        short_title: width < w::SHORT_VIEW_SWITCH,
    }
}

fn local_hm(at: DateTime<Utc>, tz: &Tz) -> String {
    at.with_timezone(tz).format("%H:%M").to_string()
}

fn muted(t: &Theme) -> iced::widget::text::Style {
    iced::widget::text::Style {
        color: Some(tokens(t).fg_muted),
    }
}

/// UI-10: sidebar + `main`, with the draggable edge laid over their seam.
pub fn with_sidebar<'a>(
    app: &'a Dayflow,
    m: &'a MainState,
    main: Element<'a, Message>,
) -> Element<'a, Message> {
    let width = app.sidebar_width();
    let dragging = m.sidebar_drag.is_some();
    let line = container(space())
        .width(1)
        .height(Fill)
        .style(move |theme: &Theme| {
            let t = tokens(theme);
            container::Style {
                background: Some(iced::Background::Color(if dragging {
                    t.border_accent_emphasis
                } else {
                    t.border_default
                })),
                ..container::Style::default()
            }
        });
    let handle = mouse_area(
        container(line)
            .width(g::SIDEBAR_HANDLE)
            .center_x(g::SIDEBAR_HANDLE),
    )
    .interaction(iced::mouse::Interaction::ResizingHorizontally)
    .on_press(Message::SidebarDragStart)
    .on_double_click(Message::SidebarReset);
    let grab = container(handle)
        .padding(iced::Padding {
            left: width - g::SIDEBAR_HANDLE / 2.0,
            ..iced::Padding::ZERO
        })
        .height(Fill);
    stack![row![sidebar(app, m), main].height(Fill), grab].into()
}

pub fn sidebar<'a>(app: &'a Dayflow, m: &'a MainState) -> Element<'a, Message> {
    let server = app.config.server.as_ref();
    let who = server.map(|s| s.username.clone()).unwrap_or_default();

    let items = m
        .sync
        .calendars
        .iter()
        .filter(|c| c.components.events)
        .map(|c| {
            let hidden = app.config.ui.hidden_calendars.contains(&c.url);
            action_list::item(c.display_name.clone())
                .leading(Leading::CheckboxDot(
                    !hidden,
                    resolve_color(c.color.as_deref(), c.url.as_str()),
                ))
                .dimmed(hidden)
                .on_press(Message::ToggleCalendar(c.url.clone()))
                .into()
        })
        .collect();

    let brand = drag_area(
        container(
            row![
                app_mark(metrics::ICON_APP),
                column![
                    ty::BODY_MEDIUM.semibold().text("Dayflow"),
                    ty::small(who).style(muted),
                ],
            ]
            .spacing(metrics::SPACE_2)
            .align_y(iced::Center),
        )
        .padding([0.0, metrics::SPACE_4])
        .center_y(g::HEADER_HEIGHT)
        .width(Fill),
        Message::WindowDrag,
        Message::Caption(Action::ToggleMaximize),
    );
    // TODO-6: every calendar that can hold tasks gets a row in its own filter
    // list, tasks or not (owner, 2026-12-21: the list stays like "Lịch").
    let task_items: Vec<Element<'a, Message>> = m
        .task_calendars()
        .into_iter()
        .map(|c| {
            let hidden = app.config.ui.hidden_task_calendars.contains(&c.url);
            action_list::item(c.display_name.clone())
                .leading(Leading::CheckboxDot(
                    !hidden,
                    resolve_color(c.color.as_deref(), c.url.as_str()),
                ))
                .dimmed(hidden)
                .on_press(Message::Todo(TodoMsg::ToggleCalendar(c.url.clone())))
                .into()
        })
        .collect();
    // Design v6 `df-sidetoggle`: label on the left, a switch on the right, under a muted rule.
    let show_done: Element<'a, Message> = column![
        surface::divider_muted_h(),
        mouse_area(
            row![
                container(ty::body("Hiện tác vụ đã xong")).width(Fill),
                super::kit::toggle::switch(app.config.ui.show_completed_todos, false),
            ]
            .spacing(metrics::SPACE_2)
            .align_y(iced::Center)
            .padding([0.0, metrics::SPACE_2])
            .height(metrics::CONTROL_MEDIUM),
        )
        .on_press(Message::Todo(TodoMsg::ToggleShowDone))
        .interaction(iced::mouse::Interaction::Pointer),
    ]
    .spacing(metrics::SPACE_1)
    .into();
    let section = |label: &'static str, collapsed: bool, tasks: bool| -> Element<'a, Message> {
        let chevron = if collapsed {
            Icon::ChevronRight
        } else {
            Icon::ChevronDown
        };
        mouse_area(
            row![
                tinted(chevron, 16.0, |t| t.fg_muted),
                ty::small(label).style(muted)
            ]
            .spacing(metrics::SPACE_1)
            .align_y(iced::Center),
        )
        .on_press(Message::Todo(TodoMsg::ToggleSection(tasks)))
        .interaction(iced::mouse::Interaction::Pointer)
        .into()
    };
    let ui = &app.config.ui;
    let mut calendars = column![section("Lịch", ui.calendars_collapsed, false)];
    if !ui.calendars_collapsed {
        calendars = calendars.push(action_list::action_list(items));
    }
    // The "Tác vụ" section is always there, even with no task at all.
    calendars = calendars.push(surface::divider_muted_h()).push(section(
        "Tác vụ",
        ui.tasks_collapsed,
        true,
    ));
    if !ui.tasks_collapsed {
        let list: Element<'a, Message> = if task_items.is_empty() {
            container(ty::small("Chưa có lịch nào chứa tác vụ").style(muted))
                .padding([0.0, metrics::SPACE_2])
                .into()
        } else {
            action_list::action_list(task_items)
        };
        calendars = calendars.push(list).push(show_done);
    }
    let calendars = calendars.spacing(metrics::SPACE_3).padding(iced::Padding {
        top: metrics::SPACE_3,
        bottom: metrics::SPACE_4,
        ..iced::Padding::from(metrics::SPACE_4)
    });
    let top = column![
        brand,
        mini_month(app, m),
        surface::divider_muted_h(),
        scrollable(calendars).height(Fill),
    ];

    let status = status_line(app, m);
    let bottom = container(
        row![
            status,
            space::horizontal(),
            menu_icon_button(
                match app.mode() {
                    Mode::Light => Icon::Sun,
                    Mode::Dark => Icon::Moon,
                },
                "Giao diện",
                Some(Message::ThemeMenu),
                app.main_ring(FocusStop::Theme),
                Variant::Invisible,
                m.theme_menu.is_some(),
            ),
            icon_button(
                Icon::Gear,
                "Cài đặt (Ctrl+,)",
                Message::OpenSettings,
                app.main_ring(FocusStop::Gear)
            ),
        ]
        .align_y(iced::Center),
    )
    .padding(metrics::SPACE_3)
    .width(Fill);

    container(column![container(top).height(Fill), bottom])
        .width(app.sidebar_width())
        .height(Fill)
        .style(surface::panel)
        .into()
}

/// UI-12: the month under the app name; faded in Plan mode.
fn mini_month<'a>(app: &'a Dayflow, m: &'a MainState) -> Element<'a, Message> {
    let collapsed = app.config.ui.mini_month_collapsed;
    let days = view::visible_days(app.config.ui.view, m.anchor);
    let viewed = (
        days.first().copied().unwrap_or(m.anchor),
        days.last().copied().unwrap_or(m.anchor),
    );
    let block = MiniMonth {
        month: m.mini.month,
        days: view::month_grid(m.mini.month),
        today: app.today,
        viewed,
        cursor: m.mini.cursor,
        rings: Rings {
            prev: app.main_ring(FocusStop::MiniPrev),
            next: app.main_ring(FocusStop::MiniNext),
            grid: app.main_ring(FocusStop::MiniGrid),
            toggle: app.main_ring(FocusStop::MiniToggle),
        },
        collapsed,
        dimmed: m.plan.is_some(),
        width: app.sidebar_width() - 2.0 * metrics::SPACE_4,
        on_pick: Box::new(|d| Message::Mini(MiniMsg::Pick(d))),
        on_prev: Message::Mini(MiniMsg::Month(false)),
        on_next: Message::Mini(MiniMsg::Month(true)),
        on_toggle: Message::Mini(MiniMsg::Toggle),
    };
    container(Element::from(block))
        .padding(iced::Padding {
            top: 0.0,
            bottom: metrics::SPACE_1,
            ..iced::Padding::from(metrics::SPACE_4)
        })
        .into()
}

/// P1-DARK: the "Giao diện" menu (content, fixed size) with `row` highlighted.
pub fn theme_menu<'a>(current: ThemePref, row: usize) -> (Element<'a, Message>, iced::Size) {
    let rows = [
        ("Theo hệ thống", Icon::DeviceDesktop),
        ("Sáng", Icon::Sun),
        ("Tối", Icon::Moon),
    ];
    let items = rows
        .into_iter()
        .zip(crate::app::THEME_ROWS)
        .enumerate()
        .map(|(i, ((label, glyph), pref))| {
            action_list::item(label)
                .leading(Leading::Icon(glyph))
                .selected(pref == current)
                .focused(i == row)
                .on_press(Message::SetTheme(pref))
                .into()
        })
        .collect();
    let size = iced::Size::new(
        200.0,
        3.0 * metrics::CONTROL_MEDIUM + 2.0 * metrics::SPACE_3,
    );
    (action_list::action_list(items), size)
}

fn status_line<'a>(app: &'a Dayflow, m: &'a MainState) -> Element<'a, Message> {
    let angle = app.spinner.angle(Instant::now());
    let (glyph, text): (Element<'a, Message>, String) = match &m.sync.status {
        SyncStatus::Synced { at } => (
            tinted(Icon::Check, 16.0, |t| t.fg_success).into(),
            format!("Đã đồng bộ {}", local_hm(*at, &app.zone.tz)),
        ),
        SyncStatus::Connecting | SyncStatus::Loading => {
            (spinner(angle, 16.0).into(), "Đang đồng bộ…".into())
        }
        SyncStatus::Offline { .. } => (
            tinted(Icon::Alert, 16.0, |t| t.fg_attention).into(),
            "Ngoại tuyến".into(),
        ),
        SyncStatus::AuthFailed => (
            tinted(Icon::XCircle, 16.0, |t| t.fg_danger).into(),
            "Lỗi đăng nhập".into(),
        ),
        SyncStatus::ConfigError(_) | SyncStatus::ServerError(_) => (
            tinted(Icon::Alert, 16.0, |t| t.fg_danger).into(),
            "Lỗi server".into(),
        ),
        SyncStatus::NotConfigured => (space().into(), String::new()),
    };
    row![glyph, ty::small(text).style(muted)]
        .spacing(metrics::SPACE_2)
        .align_y(iced::Center)
        .into()
}

pub fn header<'a>(app: &'a Dayflow, m: &'a MainState) -> Element<'a, Message> {
    let view = app.config.ui.view;
    // "Trước"/"Sau" are icon-only (tooltip carries the name) so the header fits at 960 px.
    let item = |label: &str, icon: Option<Icon>, on_press, stop| GroupItem {
        label: label.into(),
        icon,
        on_press,
        focused: app.main_ring(stop),
        icon_only: icon.is_some(),
    };
    let loading = matches!(m.sync.status, SyncStatus::Connecting | SyncStatus::Loading);
    let refresh: Element<'a, Message> = if loading {
        container(spinner(app.spinner.angle(Instant::now()), 16.0))
            .center(metrics::CONTROL_MEDIUM)
            .into()
    } else {
        icon_button(
            Icon::Sync,
            "Làm mới",
            Message::Refresh,
            app.main_ring(FocusStop::Refresh),
        )
    };
    let blocked = crate::app::write_blocker(m).or_else(|| {
        app.zone
            .fallback
            .then_some("Chưa xác định được múi giờ của máy")
    });
    let button = button_with::<Message>("Tạo")
        .primary()
        .icon(Icon::Plus)
        .on_press_maybe(blocked.is_none().then_some(Message::Create))
        .focused(app.main_ring(FocusStop::Create));
    let create: Element<'a, Message> = match blocked {
        Some(why) => tooltip::tip(button, why),
        None => button.into(),
    };
    // TODO-4: "Tạo" is a split button: the arrow picks Sự kiện or Tác vụ.
    let arrow = menu_icon_button(
        Icon::ChevronDown,
        "Tạo sự kiện hoặc tác vụ",
        blocked
            .is_none()
            .then_some(Message::Todo(TodoMsg::CreateMenu)),
        false,
        Variant::Primary,
        m.create_menu,
    );
    let menu = action_list::action_list(vec![
        action_list::item("Sự kiện")
            .leading(Leading::Icon(Icon::Calendar))
            .on_press(Message::Create)
            .into(),
        action_list::item("Tác vụ")
            .leading(Leading::Icon(Icon::CheckCircle))
            .on_press(Message::Todo(TodoMsg::Create))
            .into(),
    ]);
    let create: Element<'a, Message> = row![
        create,
        Anchored::new(
            arrow,
            container(menu)
                .width(176)
                .padding(4)
                .style(super::kit::dialog::overlay_style),
        )
        .open(m.create_menu)
        .on_dismiss(Message::Todo(TodoMsg::CreateMenu)),
    ]
    .spacing(1)
    .into();
    let lay = header_layout(app.header_width(), title_extra(view, &m.days));
    let title = if lay.short_title {
        short_title_label(view, &m.days)
    } else {
        title_label(view, &m.days)
    };
    let view_switch: Element<'a, Message> = if lay.view_segmented {
        segmented(
            vec![
                Segment {
                    label: "Ngày",
                    on_press: Message::SetView(ViewKind::Day),
                    focused: app.main_ring(FocusStop::Day),
                },
                Segment {
                    label: "Tuần",
                    on_press: Message::SetView(ViewKind::Week),
                    focused: app.main_ring(FocusStop::Week),
                },
            ],
            usize::from(view == ViewKind::Week),
        )
    } else {
        // Narrow: one button showing the current view; pressing it switches.
        let (now, other, tip) = match view {
            ViewKind::Week => ("Tuần", ViewKind::Day, "Chuyển sang xem Ngày (D)"),
            ViewKind::Day => ("Ngày", ViewKind::Week, "Chuyển sang xem Tuần (W)"),
        };
        tooltip::tip(
            button_with::<Message>(now)
                .on_press(Message::SetView(other))
                .focused(app.main_ring(FocusStop::Week)),
            tip,
        )
    };
    let plan: Element<'a, Message> = if lay.plan_label {
        button_with::<Message>("Lên kế hoạch")
            .icon(Icon::Calendar)
            .on_press(Message::Plan(crate::app::PlanMsg::Toggle))
            .focused(app.main_ring(FocusStop::PlanOpen))
            .into()
    } else {
        icon_button(
            Icon::Calendar,
            "Lên kế hoạch (P)",
            Message::Plan(crate::app::PlanMsg::Toggle),
            app.main_ring(FocusStop::PlanOpen),
        )
    };
    let spacing = if lay.refresh {
        metrics::SPACE_4
    } else {
        metrics::SPACE_2
    };
    let mut bar = row![
        ty::title_medium(title),
        button_group(vec![
            item(
                "Trước",
                Some(Icon::ChevronLeft),
                Message::Prev,
                FocusStop::Prev
            ),
            item("Hôm nay", None, Message::Today, FocusStop::Today),
            item(
                "Sau",
                Some(Icon::ChevronRight),
                Message::Next,
                FocusStop::Next
            ),
        ]),
        view_switch,
        space::horizontal(),
        plan,
        create,
    ]
    .spacing(spacing)
    .align_y(iced::Center);
    if lay.refresh {
        bar = bar.push(refresh);
    }
    caption_header(app, bar)
}

/// UI-9: header chrome shared by the week/day and Plan headers: the whole row
/// drags the window (controls capture their own clicks), then a short divider
/// and the caption buttons flush with the top-right corner.
pub fn caption_header<'a>(
    app: &'a Dayflow,
    bar: iced::widget::Row<'a, Message>,
) -> Element<'a, Message> {
    let controls = window_controls(app.win, g::HEADER_HEIGHT, Message::Caption);
    let full = row![
        container(bar.width(Fill))
            .padding(iced::Padding {
                left: metrics::SPACE_4,
                ..iced::Padding::ZERO
            })
            .center_y(g::HEADER_HEIGHT)
            .width(Fill),
        space().width(metrics::SPACE_3),
        surface::divider_short(24.0),
        space().width(metrics::SPACE_2),
        controls,
    ]
    .align_y(iced::Center)
    .height(g::HEADER_HEIGHT);
    drag_area(
        full,
        Message::WindowDrag,
        Message::Caption(Action::ToggleMaximize),
    )
}

/// Banner under the header for the sync states that need the user's attention.
pub fn status_banner<'a>(app: &'a Dayflow, m: &'a MainState) -> Option<Element<'a, Message>> {
    let b = match &m.sync.status {
        SyncStatus::Offline { last_sync, .. } => {
            banner(Severity::Warning, "Không kết nối được server")
                .description(match last_sync {
                    Some(at) => format!(
                        "Đang xem dữ liệu đã tải lúc {}.",
                        local_hm(*at, &app.zone.tz)
                    ),
                    None => "Chưa có dữ liệu đã tải.".into(),
                })
                .action("Thử lại", Message::Refresh)
        }
        SyncStatus::AuthFailed => banner(Severity::Critical, "Server từ chối mật khẩu")
            .description("Đồng bộ đã dừng. Nhập lại mật khẩu để tiếp tục.")
            .action("Nhập lại mật khẩu", Message::OpenSettings),
        SyncStatus::ConfigError(_) => {
            banner(Severity::Critical, "Không tìm thấy CalDAV ở địa chỉ đã lưu")
                .description("Kiểm tra lại URL trong cài đặt tài khoản.")
                .action("Thử lại", Message::Refresh)
        }
        SyncStatus::ServerError(_) => banner(Severity::Critical, "Server trả lỗi")
            .description("Dữ liệu đã tải vẫn được giữ.")
            .action("Thử lại", Message::Refresh),
        _ => return None,
    };
    Some(
        container(Element::from(b))
            .padding([0.0, metrics::SPACE_4])
            .padding(iced::Padding {
                bottom: metrics::SPACE_2,
                left: metrics::SPACE_4,
                right: metrics::SPACE_4,
                top: 0.0,
            })
            .into(),
    )
}

/// INT-1: shortcuts for the selected event, bottom-left of the grid.
/// `read_only`: Plan mode's "Hôm nay" (only the copy to tomorrow).
pub fn shortcut_hint<'a>(read_only: bool) -> Element<'a, Message> {
    use super::kit::blankslate::keybinding_hint;
    let item = |keys: &'a [&'a str], label: &'a str| {
        row![
            keybinding_hint(keys),
            ty::small(label).style(surface::muted)
        ]
        .spacing(metrics::SPACE_1)
        .align_y(iced::Center)
    };
    let items = if read_only {
        row![
            item(&["Ctrl", "D"], "Nhân bản sang mai"),
            item(&["Esc"], "Bỏ chọn"),
        ]
    } else {
        row![
            item(&["Enter"], "Sửa"),
            item(&["Delete"], "Xoá"),
            item(&["Ctrl", "D"], "Nhân bản"),
            item(&["Esc"], "Bỏ chọn"),
        ]
    };
    container(items.spacing(metrics::SPACE_4).align_y(iced::Center))
        .padding([metrics::SPACE_1, metrics::SPACE_2])
        .style(surface::floating)
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).expect("date")
    }

    #[test]
    fn header_steps_follow_the_design() {
        let at = |w| header_layout(w + SPLIT_CREATE_EXTRA, 0.0);
        let full = at(1440.0);
        assert!(full.plan_label && full.view_segmented && full.refresh && !full.short_title);
        assert!(at(1244.0).plan_label && !at(1243.0).plan_label);
        assert!(at(1137.0).view_segmented && !at(1136.0).view_segmented);
        assert!(at(1100.0).refresh && !at(1099.0).refresh);
        let min = at(960.0);
        assert!(!min.plan_label && !min.view_segmented && !min.refresh && min.short_title);
        assert!(at(1100.0).refresh && !at(1100.0).short_title);
    }

    #[test]
    fn long_titles_fold_earlier() {
        let across = dayflow_core::view::visible_days(ViewKind::Week, d(2026, 12, 30));
        let extra = title_extra(ViewKind::Week, &across);
        assert!(extra > 0.0);
        assert_eq!(title_extra(ViewKind::Week, &[d(2026, 12, 9)]), 0.0);
        // Wide enough for the standard title but not for the long one.
        let w = 1244.0 + SPLIT_CREATE_EXTRA;
        assert!(header_layout(w, 0.0).plan_label);
        assert!(!header_layout(w, extra).plan_label);
        // Smallest window with the longest title stays on the short title.
        let min = header_layout(960.0 + SPLIT_CREATE_EXTRA, extra);
        assert!(min.short_title && !min.refresh);
    }

    #[test]
    fn short_titles() {
        let week = dayflow_core::view::visible_days(ViewKind::Week, d(2026, 12, 9));
        assert_eq!(short_title_label(ViewKind::Week, &week), "T12, 2026");
        let across = dayflow_core::view::visible_days(ViewKind::Week, d(2026, 12, 30));
        assert_eq!(short_title_label(ViewKind::Week, &across), "T12 – T1, 2027");
        assert_eq!(
            short_title_label(ViewKind::Day, &[d(2026, 12, 8)]),
            "T3, 8/12/2026"
        );
    }

    #[test]
    fn titles() {
        let week = dayflow_core::view::visible_days(ViewKind::Week, d(2026, 12, 9));
        assert_eq!(title_label(ViewKind::Week, &week), "Tháng 12, 2026");
        let across = dayflow_core::view::visible_days(ViewKind::Week, d(2026, 12, 30));
        assert_eq!(title_label(ViewKind::Week, &across), "Th 12 – Th 1, 2027");
        assert_eq!(
            title_label(ViewKind::Day, &[d(2026, 12, 8)]),
            "T3, 8 Tháng 12, 2026"
        );
    }
}
