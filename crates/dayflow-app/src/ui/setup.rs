//! CFG-1: first-run setup and "change account".
//!
//! Pure state + view. The app runs the connection check as a `Task` and feeds
//! the result back; nothing here touches the network or the credential store.

use std::fmt;

use dayflow_caldav::{CalDavClient, Credentials, Error};
use dayflow_core::{Calendar, ServerConfig};
use iced::widget::{column, container, row};
use iced::{Element, Fill, Theme};
use url::{Host, Url};

use super::kit::action_list::{self, Leading};
use super::kit::banner::{Severity, banner};
use super::kit::button::button_with;
use super::kit::calendar::resolve_color;
use super::kit::focus::FocusChain;
use super::kit::icon::{Icon, tinted};
use super::kit::input::{SecureToggle, form_control, text_field};
use super::kit::logo::logo;
use super::kit::metrics::{self, DIALOG_WIDTH};
use super::kit::theme::tokens;
use super::kit::{surface, typography as ty};

pub const STOPS: [&str; 7] = ["url", "user", "pass", "eye", "check", "continue", "cancel"];

#[derive(Debug, Clone)]
pub enum Msg {
    Url(String),
    User(String),
    Pass(String),
    ToggleShow,
    Check,
    Checked(u64, Result<Vec<Calendar>, Error>),
    ToggleCalendar(usize),
    Continue,
    Cancel,
}

/// What the app must do after a [`SetupState::update`].
#[derive(Debug)]
pub enum Action {
    None,
    /// Run [`check_connection`] and answer with `Msg::Checked(attempt, ..)`.
    Check {
        attempt: u64,
        server: ServerConfig,
        password: String,
    },
    /// Save and enter the main screen.
    Finish(Outcome),
    Cancel,
}

#[derive(Debug)]
pub struct Outcome {
    pub server: ServerConfig,
    pub password: String,
    pub hidden: Vec<Url>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Url,
    Password,
    Banner,
}

/// A failed check, ready to show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub place: Place,
    pub title: String,
    pub detail: Option<String>,
    pub retry: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Check {
    Idle,
    Running,
    Passed,
    Failed(Failure),
}

struct Choice {
    calendar: Calendar,
    visible: bool,
}

pub struct SetupState {
    pub url: String,
    pub username: String,
    password: String,
    show_password: bool,
    check: Check,
    attempt: u64,
    /// The three inputs as they were when the last check started.
    snapshot: Option<(String, String, String)>,
    choices: Vec<Choice>,
    /// Calendars already hidden when Setup opened; kept unticked after the check.
    initial_hidden: Vec<Url>,
    /// Opened from the gear or the auth banner: show "Huỷ".
    pub can_cancel: bool,
    /// Shown above the form (for example "cannot read the saved password").
    pub notice: Option<String>,
    pub focus: FocusChain,
}

// The password must never reach a log, even through `{:?}`.
impl fmt::Debug for SetupState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SetupState")
            .field("url", &self.url)
            .field("username", &self.username)
            .field("password", &"***")
            .field("check", &self.check)
            .finish()
    }
}

impl SetupState {
    pub fn new(
        server: Option<&ServerConfig>,
        can_cancel: bool,
        notice: Option<String>,
        hidden: Vec<Url>,
    ) -> Self {
        Self {
            url: server.map(|s| s.url.to_string()).unwrap_or_default(),
            username: server.map(|s| s.username.clone()).unwrap_or_default(),
            password: String::new(),
            show_password: false,
            check: Check::Idle,
            attempt: 0,
            snapshot: None,
            choices: Vec::new(),
            initial_hidden: hidden,
            can_cancel,
            notice,
            focus: FocusChain::new(&STOPS),
        }
    }

    fn inputs(&self) -> (String, String, String) {
        (
            self.url.clone(),
            self.username.clone(),
            self.password.clone(),
        )
    }

    /// "Tiếp tục" is allowed after a passing check with unchanged inputs.
    pub fn can_continue(&self) -> bool {
        self.check == Check::Passed && self.snapshot.as_ref() == Some(&self.inputs())
    }

    fn can_check(&self) -> bool {
        self.check != Check::Running
            && !self.url.trim().is_empty()
            && !self.username.trim().is_empty()
            && !self.password.is_empty()
    }

    pub fn is_checking(&self) -> bool {
        self.check == Check::Running
    }

    pub fn update(&mut self, msg: Msg) -> Action {
        match msg {
            Msg::Url(v) => self.url = v,
            Msg::User(v) => self.username = v,
            Msg::Pass(v) => self.password = v,
            Msg::ToggleShow => self.show_password = !self.show_password,
            Msg::Check => return self.start_check(),
            Msg::Checked(attempt, result) => {
                if attempt != self.attempt {
                    return Action::None; // superseded by a newer click
                }
                match result {
                    Ok(calendars) => {
                        // Keep the user's unticked choices when re-checking.
                        let hidden: Vec<Url> = if self.choices.is_empty() {
                            self.initial_hidden.clone()
                        } else {
                            self.choices
                                .iter()
                                .filter(|c| !c.visible)
                                .map(|c| c.calendar.url.clone())
                                .collect()
                        };
                        self.choices = calendars
                            .into_iter()
                            .map(|calendar| Choice {
                                visible: !hidden.contains(&calendar.url),
                                calendar,
                            })
                            .collect();
                        self.check = Check::Passed;
                    }
                    Err(e) => {
                        self.choices.clear();
                        let host = self.host_label();
                        self.check = Check::Failed(describe_error(&e, &host));
                    }
                }
            }
            Msg::ToggleCalendar(i) => {
                if let Some(c) = self.choices.get_mut(i) {
                    c.visible = !c.visible;
                }
            }
            Msg::Continue => {
                if self.can_continue()
                    && let Ok(server) = self.server()
                {
                    return Action::Finish(Outcome {
                        server,
                        password: self.password.clone(),
                        hidden: self
                            .choices
                            .iter()
                            .filter(|c| !c.visible)
                            .map(|c| c.calendar.url.clone())
                            .collect(),
                    });
                }
            }
            Msg::Cancel => return Action::Cancel,
        }
        Action::None
    }

    fn host_label(&self) -> String {
        normalize_url(&self.url)
            .ok()
            .and_then(|u| u.host_str().map(str::to_owned))
            .unwrap_or_else(|| "server".into())
    }

    fn server(&self) -> Result<ServerConfig, UrlError> {
        Ok(ServerConfig {
            url: normalize_url(&self.url)?,
            username: self.username.trim().to_owned(),
        })
    }

    fn start_check(&mut self) -> Action {
        if !self.can_check() {
            return Action::None;
        }
        let server = match self.server() {
            Ok(s) => s,
            Err(e) => {
                self.check = Check::Failed(Failure {
                    place: Place::Url,
                    title: e.to_string(),
                    detail: None,
                    retry: false,
                });
                return Action::None;
            }
        };
        self.attempt += 1;
        self.check = Check::Running;
        self.snapshot = Some(self.inputs());
        Action::Check {
            attempt: self.attempt,
            server,
            password: self.password.clone(),
        }
    }

    pub fn view(&self) -> Element<'_, Msg> {
        let ring = |id| self.focus.ring(id);
        let failure = match &self.check {
            Check::Failed(f) => Some(f),
            _ => None,
        };
        let url_error = failure
            .filter(|f| f.place == Place::Url)
            .map(|f| f.title.as_str());
        let pass_error = failure
            .filter(|f| f.place == Place::Password)
            .map(|f| f.title.as_str());

        let url_input = text_field("https://cal.example.com/", &self.url)
            .on_input(Msg::Url)
            .on_submit(Msg::Check)
            .error(url_error.is_some())
            .id("setup-url");
        let user_input = text_field("tên đăng nhập", &self.username)
            .on_input(Msg::User)
            .on_submit(Msg::Check)
            .id("setup-user");
        let pass_input = text_field("", &self.password)
            .on_input(Msg::Pass)
            .on_submit(Msg::Check)
            .error(pass_error.is_some())
            .secure(SecureToggle {
                hidden: !self.show_password,
                on_toggle: Msg::ToggleShow,
            })
            .id("setup-pass");

        let mut card = column![
            column![
                row![logo(32.0), ty::title_medium("Dayflow")]
                    .spacing(metrics::SPACE_2)
                    .align_y(iced::Center),
                ty::body("Kết nối server CalDAV để xem và xếp lịch mỗi tối.").style(surface::muted),
            ]
            .spacing(metrics::SPACE_HALF),
        ]
        .spacing(metrics::SPACE_4);

        if let Some(n) = &self.notice {
            card = card.push(banner::<Msg>(Severity::Warning, n.clone()));
        }
        if let Some(f) = failure.filter(|f| f.place == Place::Banner) {
            let mut b = banner::<Msg>(Severity::Critical, f.title.clone());
            if let Some(d) = &f.detail {
                b = b.description(d.clone());
            }
            if f.retry {
                b = b.action("Thử lại", Msg::Check);
            }
            card = card.push(b);
        }

        card = card
            .push(form_control("URL server", true, url_input, None, url_error))
            .push(form_control("Tên đăng nhập", true, user_input, None, None))
            .push(form_control("Mật khẩu", true, pass_input, None, pass_error))
            .push(
                row![
                    tinted(Icon::Lock, 12.0, |t| t.fg_muted),
                    ty::caption("Mật khẩu lưu trong Windows Credential Manager.")
                        .style(surface::muted),
                ]
                .spacing(metrics::SPACE_1)
                .align_y(iced::Center),
            );

        if self.check == Check::Passed {
            card = card.push(self.calendar_box());
        }

        let mut check_btn = button_with::<Msg>("Kiểm tra kết nối")
            .focused(ring("check"))
            .on_press_maybe(self.can_check().then_some(Msg::Check));
        if self.is_checking() {
            check_btn = check_btn.loading(Some(0.0));
        }
        let mut actions = row![].spacing(metrics::SPACE_2).align_y(iced::Center);
        if self.can_cancel {
            actions = actions.push(
                button_with::<Msg>("Huỷ")
                    .focused(ring("cancel"))
                    .on_press(Msg::Cancel),
            );
        }
        actions = actions.push(check_btn).push(
            button_with::<Msg>("Tiếp tục")
                .primary()
                .focused(ring("continue"))
                .on_press_maybe(self.can_continue().then_some(Msg::Continue)),
        );
        card = card.push(container(actions).width(Fill).align_right(Fill));

        container(
            container(card.spacing(metrics::SPACE_4))
                .padding(metrics::SPACE_6)
                .width(DIALOG_WIDTH)
                .style(|t: &Theme| {
                    let k = tokens(t);
                    container::Style {
                        background: Some(k.bg_muted.into()),
                        border: iced::Border {
                            color: k.border_default,
                            width: 1.0,
                            radius: metrics::RADIUS_LARGE.into(),
                        },
                        ..container::Style::default()
                    }
                }),
        )
        .center(Fill)
        .style(surface::page)
        .into()
    }

    fn calendar_box(&self) -> Element<'_, Msg> {
        let t_ok = |t: &Theme| iced::widget::text::Style {
            color: Some(tokens(t).fg_success),
        };
        let head = row![
            tinted(Icon::CheckCircle, 16.0, |t| t.fg_success),
            ty::body(format!("Đã kết nối · tìm thấy {} lịch", self.choices.len())).style(t_ok),
        ]
        .spacing(metrics::SPACE_2)
        .align_y(iced::Center);
        let items = self
            .choices
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let color = resolve_color(c.calendar.color.as_deref(), c.calendar.url.as_str());
                action_list::item(c.calendar.display_name.clone())
                    .leading(Leading::CheckboxDot(c.visible, color))
                    .on_press(Msg::ToggleCalendar(i))
                    .into()
            })
            .collect();
        container(column![head, action_list::action_list(items)].spacing(metrics::SPACE_2))
            .padding(metrics::SPACE_3)
            .width(Fill)
            .style(|t: &Theme| {
                let k = tokens(t);
                container::Style {
                    background: Some(k.bg_default.into()),
                    border: iced::Border {
                        color: k.border_default,
                        width: 1.0,
                        radius: metrics::RADIUS_MEDIUM.into(),
                    },
                    ..container::Style::default()
                }
            })
            .into()
    }
}

/// Runs discovery with the typed credentials; nothing is stored.
pub async fn check_connection(
    server: ServerConfig,
    password: String,
) -> Result<Vec<Calendar>, Error> {
    let client = CalDavClient::new(
        server.url,
        Credentials {
            username: server.username,
            password,
        },
    )?;
    Ok(client.discover().await?.calendars)
}

// ------------------------------------------------------------------ URL rules

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UrlError {
    #[error("Nhập URL server")]
    Empty,
    #[error("URL không hợp lệ")]
    Invalid,
    #[error("Chỉ hỗ trợ https://")]
    InsecureHttp,
}

/// Trim, add `https://` when there is no scheme, refuse plain HTTP unless the
/// host is loopback, drop any `user:pass@`, and end the path with `/`.
pub fn normalize_url(input: &str) -> Result<Url, UrlError> {
    let s = input.trim();
    if s.is_empty() {
        return Err(UrlError::Empty);
    }
    let with_scheme = if s.contains("://") {
        s.to_owned()
    } else {
        format!("https://{s}")
    };
    let mut url = Url::parse(&with_scheme).map_err(|_| UrlError::Invalid)?;
    let loopback = match url.host() {
        Some(Host::Domain(d)) => d.eq_ignore_ascii_case("localhost"),
        Some(Host::Ipv4(ip)) => ip.is_loopback(),
        Some(Host::Ipv6(ip)) => ip.is_loopback(),
        None => return Err(UrlError::Invalid),
    };
    match url.scheme() {
        "https" => {}
        "http" if loopback => {}
        "http" => return Err(UrlError::InsecureHttp),
        _ => return Err(UrlError::Invalid),
    }
    let _ = url.set_username("");
    let _ = url.set_password(None);
    url.set_fragment(None);
    if !url.path().ends_with('/') {
        let p = format!("{}/", url.path());
        url.set_path(&p);
    }
    Ok(url)
}

/// Maps a CalDAV error to where and how Setup shows it.
pub fn describe_error(e: &Error, host: &str) -> Failure {
    let field = |place, title: String| Failure {
        place,
        title,
        detail: None,
        retry: false,
    };
    let banner = |title: String, detail: Option<String>, retry| Failure {
        place: Place::Banner,
        title,
        detail,
        retry,
    };
    match e {
        Error::Unauthorized => field(
            Place::Password,
            "Server từ chối tên đăng nhập hoặc mật khẩu (401). Nhập lại rồi kiểm tra kết nối."
                .into(),
        ),
        Error::NotFound { .. } => field(
            Place::Url,
            "Không tìm thấy CalDAV ở địa chỉ này (404). Kiểm tra lại URL, ví dụ https://cal.example.com/"
                .into(),
        ),
        Error::NotCalDav(_) | Error::Redirect(_) | Error::Url(_) => field(
            Place::Url,
            "Không tìm thấy CalDAV ở địa chỉ này. Kiểm tra lại URL, ví dụ https://cal.example.com/"
                .into(),
        ),
        Error::InsecureUrl => field(Place::Url, "Chỉ hỗ trợ https://".into()),
        Error::Tls(_) => banner(
            format!(
                "Windows không tin cậy chứng chỉ của {host}. Cài chứng chỉ vào Windows hoặc dùng địa chỉ có chứng chỉ hợp lệ."
            ),
            None,
            false,
        ),
        Error::Network(_) | Error::Timeout => banner(
            "Không có mạng".into(),
            Some(format!("Không kết nối được tới {host}. Kiểm tra mạng rồi thử lại.")),
            true,
        ),
        Error::Server { status } => banner(format!("Server trả lỗi (HTTP {status})."), None, true),
        // Write-side errors cannot come out of discovery; handled by `event-form`.
        Error::Conflict | Error::Forbidden | Error::Rejected { .. } | Error::NoEtag => {
            banner("Server từ chối thao tác.".into(), None, false)
        }
        Error::Xml(_) => banner(
            "Server trả lỗi".into(),
            Some("Phản hồi của server không đọc được.".into()),
            true,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(s: &str) -> Result<String, UrlError> {
        normalize_url(s).map(|u| u.to_string())
    }

    #[test]
    fn adds_scheme_and_trailing_slash() {
        assert_eq!(n("cal.example.com").unwrap(), "https://cal.example.com/");
        assert_eq!(
            n("  https://cal.example.com/dav ").unwrap(),
            "https://cal.example.com/dav/"
        );
    }

    #[test]
    fn http_only_for_loopback() {
        assert_eq!(n("http://cal.example.com/"), Err(UrlError::InsecureHttp));
        assert_eq!(
            n("http://localhost:5232").unwrap(),
            "http://localhost:5232/"
        );
        assert_eq!(
            n("http://127.0.0.1:5232/").unwrap(),
            "http://127.0.0.1:5232/"
        );
        assert_eq!(n("http://[::1]:5232/").unwrap(), "http://[::1]:5232/");
    }

    #[test]
    fn rejects_empty_and_junk_and_strips_userinfo() {
        assert_eq!(n("   "), Err(UrlError::Empty));
        assert_eq!(n("ftp://x.example.com/"), Err(UrlError::Invalid));
        assert_eq!(
            n("https://bob:secret@cal.example.com/").unwrap(),
            "https://cal.example.com/"
        );
    }

    #[test]
    fn error_placement() {
        let p = |e: Error| describe_error(&e, "cal.example.com");
        assert_eq!(p(Error::Unauthorized).place, Place::Password);
        assert!(p(Error::Unauthorized).title.contains("401"));
        let nf = p(Error::NotFound { url: "x".into() });
        assert_eq!(nf.place, Place::Url);
        assert!(nf.title.contains("404"));
        assert!(!p(Error::NotCalDav("x".into())).title.contains("404"));
        let tls = p(Error::Tls("x".into()));
        assert_eq!(tls.place, Place::Banner);
        assert!(tls.title.contains("cal.example.com"));
        assert!(p(Error::Timeout).retry);
        assert!(p(Error::Server { status: 503 }).title.contains("503"));
    }

    fn state() -> SetupState {
        let mut s = SetupState::new(None, false, None, Vec::new());
        s.update(Msg::Url("cal.example.com".into()));
        s.update(Msg::User("alice".into()));
        s.update(Msg::Pass("hunter2".into()));
        s
    }

    #[test]
    fn debug_hides_password() {
        assert!(!format!("{:?}", state()).contains("hunter2"));
    }

    #[test]
    fn continue_needs_passing_check_with_unchanged_inputs() {
        let mut s = state();
        assert!(!s.can_continue());
        let Action::Check { attempt, .. } = s.update(Msg::Check) else {
            panic!("expected a check");
        };
        s.update(Msg::Checked(attempt, Ok(vec![])));
        assert!(s.can_continue());
        s.update(Msg::Pass("other".into()));
        assert!(!s.can_continue());
    }

    #[test]
    fn stale_check_result_is_ignored() {
        let mut s = state();
        let Action::Check { attempt: first, .. } = s.update(Msg::Check) else {
            panic!()
        };
        // Check again (e.g. after Network error, user clicks again).
        s.check = Check::Idle;
        let Action::Check {
            attempt: second, ..
        } = s.update(Msg::Check)
        else {
            panic!()
        };
        assert_ne!(first, second);
        s.update(Msg::Checked(first, Err(Error::Unauthorized)));
        assert!(s.is_checking(), "old result must not end the newer check");
    }

    #[test]
    fn insecure_url_never_starts_a_check() {
        let mut s = state();
        s.update(Msg::Url("http://cal.example.com/".into()));
        assert!(matches!(s.update(Msg::Check), Action::None));
        assert!(matches!(
            s.check,
            Check::Failed(Failure {
                place: Place::Url,
                ..
            })
        ));
    }

    #[test]
    fn reopening_setup_keeps_hidden_calendars() {
        let cal = |n: &str| Calendar {
            url: Url::parse(&format!("https://cal.example.com/a/{n}/")).unwrap(),
            display_name: n.into(),
            color: None,
            ctag: None,
            components: dayflow_core::Components::EVENTS_ONLY,
        };
        let hidden = vec![cal("holidays").url];
        let mut s = SetupState::new(None, true, None, hidden);
        s.update(Msg::Url("cal.example.com".into()));
        s.update(Msg::User("alice".into()));
        s.update(Msg::Pass("pw".into()));
        let Action::Check { attempt, .. } = s.update(Msg::Check) else {
            panic!()
        };
        s.update(Msg::Checked(
            attempt,
            Ok(vec![cal("work"), cal("holidays")]),
        ));
        let Action::Finish(out) = s.update(Msg::Continue) else {
            panic!("expected finish");
        };
        assert_eq!(out.hidden, vec![cal("holidays").url]);
    }

    #[test]
    fn unticked_calendars_become_hidden() {
        use chrono::Utc;
        let _ = Utc::now();
        let cal = |n: &str| Calendar {
            url: Url::parse(&format!("https://cal.example.com/a/{n}/")).unwrap(),
            display_name: n.into(),
            color: None,
            components: dayflow_core::Components::EVENTS_ONLY,
            ctag: None,
        };
        let mut s = state();
        let Action::Check { attempt, .. } = s.update(Msg::Check) else {
            panic!()
        };
        s.update(Msg::Checked(
            attempt,
            Ok(vec![cal("work"), cal("holidays")]),
        ));
        s.update(Msg::ToggleCalendar(1));
        let Action::Finish(out) = s.update(Msg::Continue) else {
            panic!("expected finish");
        };
        assert_eq!(out.hidden.len(), 1);
        assert!(out.hidden[0].as_str().contains("holidays"));
        assert_eq!(out.server.url.as_str(), "https://cal.example.com/");
    }
}
