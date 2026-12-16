//! UI-11: the Settings dialog (design v3): a section list on the left and the
//! rows of the chosen section on the right. Pure view; state in `app::settings`.

use chrono::{Offset, Utc};
use chrono_tz::Tz;
use iced::widget::{column, container, row, scrollable, space};
use iced::{Element, Length, Theme};

use super::dialogs;
use super::kit::action_list::{self, separator};
use super::kit::button::button_with;
use super::kit::focus::FocusChain;
use super::kit::icon::Icon;
use super::kit::input::{field_error, text_field};
use super::kit::metrics::settings as sm;
use super::kit::nav_list::{NavItem, nav_list};
use super::kit::segmented::{Segment, segmented};
use super::kit::select::combo;
use super::kit::theme::tokens;
use super::kit::toggle::toggle;
use super::kit::typography as ty;
use crate::app::settings::{Msg, Section, SettingsState, ids};
use crate::app::{Dayflow, Message, THEME_ROWS};

fn msg(m: Msg) -> Message {
    Message::Settings(m)
}

fn icon_of(s: Section) -> Icon {
    match s {
        Section::Appearance => Icon::Sun,
        Section::Plan => Icon::Calendar,
        Section::Startup => Icon::Bell,
        Section::Account => Icon::Person,
    }
}

/// The dialog layer for the root stack.
pub fn view<'a>(app: &'a Dayflow, s: &'a SettingsState) -> Element<'a, Message> {
    let items = Section::ALL
        .into_iter()
        .map(|sec| NavItem {
            icon: icon_of(sec),
            label: sec.label(),
            selected: sec == s.section,
            focused: sec == s.section && s.focus.ring(ids::NAV),
            on_press: msg(Msg::Section(sec)),
        })
        .collect();
    let body = match s.section {
        Section::Appearance => appearance(app, s),
        Section::Plan => plan(app, s),
        Section::Startup => startup(app, s),
        Section::Account => account(app, s),
    };
    let footer = row![
        space::horizontal(),
        button_with("Đóng")
            .on_press(msg(Msg::Close))
            .focused(s.focus.ring(ids::CLOSE))
    ]
    .width(Length::Fill);
    super::kit::dialog::split_dialog_layer(
        "Cài đặt",
        nav_list(items),
        body,
        footer,
        msg(Msg::Close),
        s.focus.ring(ids::X),
        app.window_size(),
    )
}

/// "Quên mật khẩu đã lưu?" over the dialog.
pub fn confirm_forget<'a>(focus: &FocusChain, window_height: f32) -> Element<'a, Message> {
    let d = dialogs::forget_password(focus, msg(Msg::ForgetCancel), msg(Msg::ForgetConfirm));
    super::kit::dialog::dialog_layer(
        d.title,
        d.body,
        d.footer,
        Some(msg(Msg::ForgetCancel)),
        false,
        super::kit::metrics::DIALOG_WIDTH,
        window_height,
    )
}

// ---- layout helpers -------------------------------------------------------

fn group<'a>(title: &'a str, rows: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    let mut col = column![
        ty::title_small(title),
        container(separator()).padding(iced::Padding {
            top: 8.0,
            ..iced::Padding::ZERO
        })
    ]
    .width(Length::Fill);
    let n = rows.len();
    for (i, r) in rows.into_iter().enumerate() {
        col = col.push(r);
        if i + 1 < n {
            col = col.push(separator());
        }
    }
    col.into()
}

fn muted<'a>(text: impl iced::widget::text::IntoFragment<'a>) -> iced::widget::Text<'a> {
    ty::small(text).style(|theme: &Theme| iced::widget::text::Style {
        color: Some(tokens(theme).fg_muted),
    })
}

/// A setting: label and hint on the left, the control on the right.
fn setting<'a>(
    name: &'a str,
    hint: impl Into<Element<'a, Message>>,
    control: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    container(
        row![
            // Gives the row its minimum height.
            space().width(0).height(sm::ROW_MIN),
            column![ty::body(name), hint.into()]
                .spacing(2)
                .width(Length::Fill),
            control.into()
        ]
        .spacing(24)
        .align_y(iced::Center),
    )
    .padding(iced::Padding::from([10.0, 0.0]))
    .into()
}

fn hint<'a>(text: &'a str) -> Element<'a, Message> {
    muted(text).into()
}

fn sections<'a>(groups: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    column(groups).spacing(24).width(Length::Fill).into()
}

// ---- Giao diện ------------------------------------------------------------

fn appearance<'a>(app: &'a Dayflow, s: &'a SettingsState) -> Element<'a, Message> {
    let theme_idx = THEME_ROWS
        .iter()
        .position(|p| *p == app.config.ui.theme)
        .unwrap_or(0);
    let names = ["Theo Windows", "Sáng", "Tối"];
    let segs = THEME_ROWS
        .iter()
        .enumerate()
        .map(|(i, pref)| Segment {
            label: names[i],
            on_press: Message::SetTheme(*pref),
            focused: i == theme_idx && s.focus.ring(ids::THEME),
        })
        .collect();
    let width = app.sidebar_width();
    let reset = button_with("Đặt lại")
        .small()
        .on_press_maybe(
            app.config
                .ui
                .sidebar_width
                .is_some()
                .then_some(Message::SidebarReset),
        )
        .focused(s.focus.ring(ids::SIDEBAR));
    let display = group(
        "Hiển thị",
        vec![
            setting(
                "Chế độ màu",
                hint("“Theo Windows” đổi theo chế độ Sáng/Tối của hệ thống."),
                segmented(segs, theme_idx),
            ),
            setting(
                "Độ rộng sidebar",
                hint("Kéo mép sidebar để đổi."),
                row![ty::body(format!("{} px", width.round() as i32)), reset]
                    .spacing(12)
                    .align_y(iced::Center),
            ),
        ],
    );

    let overridden = app.config.ui.timezone.is_some();
    let tz_hint: Element<'a, Message> = if overridden {
        column![
            muted("Đang ghi đè múi giờ của máy"),
            button_with("Dùng múi giờ của máy")
                .invisible()
                .small()
                .on_press(msg(Msg::TzPick(None)))
                .focused(s.focus.ring(ids::TZ_SYSTEM)),
        ]
        .into()
    } else {
        hint("Lịch và giờ nhắc hiển thị theo múi giờ này.")
    };
    let time = group(
        "Thời gian",
        vec![setting("Múi giờ", tz_hint, tz_select(app, s))],
    );
    sections(vec![display, time])
}

/// "UTC+09:00" at this moment.
pub fn offset_label(tz: Tz) -> String {
    let secs = Utc::now()
        .with_timezone(&tz)
        .offset()
        .fix()
        .local_minus_utc();
    let sign = if secs < 0 { '-' } else { '+' };
    let secs = secs.abs();
    format!("UTC{sign}{:02}:{:02}", secs / 3600, secs % 3600 / 60)
}

fn tz_select<'a>(app: &'a Dayflow, s: &'a SettingsState) -> Element<'a, Message> {
    let current = match app
        .config
        .ui
        .timezone
        .as_deref()
        .and_then(|n| n.parse::<Tz>().ok())
    {
        Some(tz) => format!("{} ({})", tz.name(), offset_label(tz)),
        None => format!("Theo máy ({})", s.system_zone),
    };
    let open = s.tz.is_some();
    let menu: Element<'a, Message> = match &s.tz {
        None => space().into(),
        Some(t) => {
            let chosen: Option<Tz> = app
                .config
                .ui
                .timezone
                .as_deref()
                .and_then(|n| n.parse().ok());
            let rows = s
                .tz_options()
                .into_iter()
                .enumerate()
                .map(|(i, tz)| {
                    let it = match tz {
                        None => action_list::item(format!("Theo máy ({})", s.system_zone)),
                        Some(z) => action_list::item(z.name()).trailing(muted(offset_label(z))),
                    };
                    it.selected(tz == chosen)
                        .focused(i == t.row)
                        .on_press(msg(Msg::TzPick(tz)))
                        .into()
                })
                .collect();
            column![
                text_field("Gõ để lọc múi giờ", &t.query)
                    .id(ids::TZ_FIELD)
                    .on_input(|q| msg(Msg::TzQuery(q)))
                    .on_submit(msg(Msg::TzSubmit)),
                container(
                    scrollable(
                        container(action_list::action_list(rows)).padding(iced::Padding {
                            right: 12.0,
                            ..iced::Padding::ZERO
                        })
                    )
                    .id(ids::TZ_LIST)
                )
                .max_height(sm::TZ_LIST_HEIGHT),
            ]
            .spacing(6)
            .into()
        }
    };
    container(combo(
        current,
        open,
        s.focus.ring(ids::TZ),
        msg(Msg::TzToggle),
        msg(Msg::TzDismiss),
        menu,
    ))
    .width(sm::SELECT_WIDTH)
    .into()
}

// ---- Lên kế hoạch ---------------------------------------------------------

fn plan<'a>(app: &'a Dayflow, s: &'a SettingsState) -> Element<'a, Message> {
    let on = app.config.plan.reminder.is_some();
    let field = text_field("21:00", &s.reminder_text)
        .id(ids::TIME_FIELD)
        .error(s.reminder_error);
    let field = if on {
        field
            .on_input(|t| msg(Msg::ReminderInput(t)))
            .on_submit(msg(Msg::ReminderSubmit))
    } else {
        field
    };
    let mut control = column![
        row![
            container(Element::from(field)).width(sm::TIME_WIDTH),
            toggle(
                on,
                Some(msg(Msg::ReminderToggle)),
                s.focus.ring(ids::REMINDER)
            ),
        ]
        .spacing(12)
        .align_y(iced::Center)
    ]
    .spacing(4)
    .align_x(iced::Right);
    if s.reminder_error {
        control = control.push(field_error("Nhập giờ dạng 21:00"));
    }
    sections(vec![group(
        "Nhắc buổi tối",
        vec![setting(
            "Nhắc lên kế hoạch mỗi tối",
            hint("Hiện thanh nhắc khi mở Dayflow sau giờ này."),
            control,
        )],
    )])
}

// ---- Thông báo và khởi động -----------------------------------------------

fn startup<'a>(app: &'a Dayflow, s: &'a SettingsState) -> Element<'a, Message> {
    let on = s.autostart.unwrap_or(false);
    let mut control = column![toggle(
        on,
        s.autostart.map(|_| msg(Msg::AutostartToggle)),
        s.focus.ring(ids::AUTOSTART),
    )]
    .spacing(4)
    .align_x(iced::Right);
    let error = match (&s.autostart, &s.autostart_error) {
        (None, _) => Some("Không đọc được cài đặt khởi động của Windows."),
        (_, Some(e)) => Some(e.as_str()),
        _ => None,
    };
    if let Some(e) = error {
        control = control.push(field_error(e));
    }
    let startup = group(
        "Khởi động",
        vec![
            setting(
                "Tự chạy cùng Windows",
                hint("Mở Dayflow khi bạn đăng nhập Windows."),
                control,
            ),
            setting(
                "Khởi động thu nhỏ",
                hint("Chạy ngầm trong khay hệ thống, không hiện cửa sổ."),
                toggle(
                    s.autostart_minimized,
                    (s.autostart == Some(true)).then(|| msg(Msg::AutostartMinimizedToggle)),
                    s.focus.ring(ids::AUTOSTART_MIN),
                ),
            ),
        ],
    );
    let notify = group(
        "Thông báo",
        vec![setting(
            "Thông báo nhắc nhở",
            hint("Hiện thông báo Windows trước giờ hẹn."),
            toggle(
                app.config.notify.enabled,
                Some(msg(Msg::NotifyToggle)),
                s.focus.ring(ids::NOTIFY),
            ),
        )],
    );
    sections(vec![startup, notify])
}

// ---- Tài khoản ------------------------------------------------------------

/// `https://host/…/tail/` when `text` is longer than `max` chars.
pub fn middle_ellipsis(text: &str, max: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= max || max < 4 {
        return text.to_owned();
    }
    let keep = max - 1;
    let head = keep / 2 + keep % 2;
    let tail = keep / 2;
    let h: String = chars[..head].iter().collect();
    let t: String = chars[chars.len() - tail..].iter().collect();
    format!("{h}…{t}")
}

fn value<'a>(text: String) -> Element<'a, Message> {
    ty::body(text).into()
}

fn account<'a>(app: &'a Dayflow, s: &'a SettingsState) -> Element<'a, Message> {
    let (url, user) = match &app.config.server {
        Some(sv) => (middle_ellipsis(sv.url.as_str(), 44), sv.username.clone()),
        None => ("—".to_owned(), "—".to_owned()),
    };
    let password = if s.password_saved {
        "Đã lưu trong Windows Credential Manager"
    } else {
        "Chưa lưu trên máy này"
    };
    let connection = group(
        "Kết nối CalDAV",
        vec![
            setting("Máy chủ", space(), value(url)),
            setting("Tên đăng nhập", space(), value(user)),
            setting("Mật khẩu", space(), value(password.to_owned())),
            setting(
                "Đổi máy chủ hoặc tài khoản",
                hint("Mở lại màn Thiết lập kết nối."),
                button_with("Sửa kết nối…")
                    .on_press(msg(Msg::EditAccount))
                    .focused(s.focus.ring(ids::EDIT_ACCOUNT)),
            ),
        ],
    );
    let mut forget = column![
        button_with("Quên mật khẩu đã lưu")
            .danger()
            .on_press_maybe(s.password_saved.then(|| msg(Msg::AskForget)))
            .focused(s.focus.ring(ids::FORGET))
    ]
    .spacing(4)
    .align_x(iced::Right);
    if let Some(e) = &s.forget_error {
        forget = forget.push(field_error(e));
    }
    let saved = group(
        "Mật khẩu đã lưu",
        vec![setting(
            "Mật khẩu trên máy này",
            hint("Xoá khỏi Windows Credential Manager. Dayflow sẽ hỏi lại mật khẩu ở lần mở sau."),
            forget,
        )],
    );
    sections(vec![connection, saved])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_text_is_cut_in_the_middle() {
        assert_eq!(middle_ellipsis("short", 10), "short");
        let cut = middle_ellipsis("https://cal.example.com/user/calendars/minh/", 20);
        assert_eq!(cut.chars().count(), 20);
        assert!(cut.starts_with("https://") && cut.ends_with("minh/") && cut.contains('…'));
    }

    #[test]
    fn offsets_read_like_utc_plus_hh_mm() {
        assert_eq!(offset_label(chrono_tz::Asia::Ho_Chi_Minh), "UTC+07:00");
        assert_eq!(offset_label(chrono_tz::Asia::Kolkata), "UTC+05:30");
        assert_eq!(offset_label(chrono_tz::UTC), "UTC+00:00");
    }

    #[test]
    fn theme_rows_match_the_three_segments() {
        assert_eq!(THEME_ROWS.len(), 3);
        assert_eq!(THEME_ROWS[0], dayflow_core::ThemePref::System);
    }
}
