//! Dev-only gallery (`cargo run -- --gallery`): every component in every state,
//! the calendar palette, the type scale and all icons. Hover/focus are drawn
//! fixed (via flags) so screenshots show them.

use std::time::Instant;

use iced::widget::{column, container, row, scrollable, space, text_editor};
use iced::{Color, Element, Length, Subscription, Task, Theme};

use super::action_list::{self, Leading};
use super::banner::{Severity, banner};
use super::blankslate::{blankslate, keybinding_hint};
use super::button::{self, Force, GroupItem, button_with, icon_button, icon_button_with};
use super::calendar::{CalendarPaint, contrast};
use super::checkbox::checkbox;
use super::dialog::dialog;
use super::focus::FocusChain;
use super::icon::{Icon, icon};
use super::input::{SecureToggle, form_control, text_field, textarea};
use super::label::{Tone, label};
use super::notice::{self, Notices};
use super::segmented::{Segment, segmented};
use super::select::{Select, SelectOption};
use super::spinner::{SpinnerClock, spinner};
use super::theme::{Mode, theme, tokens};
use super::tokens::CALENDAR_PALETTE;
use super::typography as ty;

#[derive(Debug, Clone)]
pub enum Msg {
    ToggleMode,
    ToggleSpin,
    NoticeHover(bool),
    Frame(Instant),
    Noop,
    Text(String),
    ToggleSecret,
    Editor(text_editor::Action),
    SegPick(usize),
    Check(usize),
    SelectToggle,
    SelectDismiss,
    SelectPick(usize),
    OpenDialog,
    CloseDialog,
    PushNotice,
    DismissNotice,
    Tab(bool),
    Escape,
    Activate,
}

pub struct Gallery {
    mode: Mode,
    clock: SpinnerClock,
    angle: f32,
    spin: bool,
    text: String,
    hidden: bool,
    editor: text_editor::Content,
    seg: usize,
    checks: [bool; 3],
    select_open: bool,
    select_pick: usize,
    dialog: bool,
    notices: Notices<Msg>,
    focus: FocusChain,
}

const TAB_ORDER: [&str; 4] = ["btn", "seg", "select", "open-dialog"];
const DIALOG_ORDER: [&str; 3] = ["dlg-close", "dlg-cancel", "dlg-ok"];

impl Gallery {
    pub fn new() -> (Self, Task<Msg>) {
        let mode = if std::env::var("DAYFLOW_GALLERY_DARK").is_ok() {
            Mode::Dark
        } else {
            Mode::Light
        };
        let mut notices = Notices::default();
        notices.push(
            Severity::Critical,
            "Không lưu được thay đổi",
            Some(("Thử lại".into(), Msg::Noop)),
        );
        let mut focus = FocusChain::new(&TAB_ORDER);
        // Show a focus ring on the first control for the screenshot.
        focus.next();
        // Dev switches so screenshots can show overlays without clicking.
        let dialog = std::env::var("DAYFLOW_GALLERY_DIALOG").is_ok();
        if dialog {
            focus.open_dialog(&DIALOG_ORDER);
        }
        (
            Self {
                mode,
                clock: SpinnerClock::new(),
                angle: 0.0,
                spin: true,
                text: "Họp nhóm".into(),
                hidden: true,
                editor: text_editor::Content::with_text("Ghi chú nhiều dòng"),
                seg: 1,
                checks: [true, false, true],
                select_open: std::env::var("DAYFLOW_GALLERY_MENU").is_ok(),
                select_pick: 0,
                dialog,
                notices,
                focus,
            },
            Task::none(),
        )
    }

    pub fn title(&self) -> String {
        "Dayflow · UI kit gallery".into()
    }

    pub fn theme(&self) -> Theme {
        theme(self.mode)
    }

    pub fn subscription(&self) -> Subscription<Msg> {
        // Frames only while a spinner is shown: redraw (and CPU) stop otherwise.
        let frames = if self.needs_frames() {
            iced::window::frames().map(Msg::Frame)
        } else {
            Subscription::none()
        };
        Subscription::batch([
            frames,
            iced::keyboard::listen().filter_map(|e| match e {
                iced::keyboard::Event::KeyPressed { key, modifiers, .. } => match key.as_ref() {
                    iced::keyboard::Key::Named(iced::keyboard::key::Named::Tab) => {
                        Some(Msg::Tab(modifiers.shift()))
                    }
                    iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape) => {
                        Some(Msg::Escape)
                    }
                    iced::keyboard::Key::Named(
                        iced::keyboard::key::Named::Enter | iced::keyboard::key::Named::Space,
                    ) => Some(Msg::Activate),
                    _ => None,
                },
                _ => None,
            }),
        ])
    }

    /// Spinners are on screen only while `spin` is set.
    fn needs_frames(&self) -> bool {
        self.spin
    }

    pub fn update(&mut self, msg: Msg) -> Task<Msg> {
        match msg {
            Msg::ToggleMode => self.mode = self.mode.toggled(),
            Msg::ToggleSpin => self.spin = !self.spin,
            Msg::NoticeHover(h) => self.notices.set_hovered(h),
            Msg::Frame(now) => self.angle = self.clock.angle(now),
            Msg::Noop => {}
            Msg::Text(s) => self.text = s,
            Msg::ToggleSecret => self.hidden = !self.hidden,
            Msg::Editor(a) => self.editor.perform(a),
            Msg::SegPick(i) => self.seg = i,
            Msg::Check(i) => self.checks[i] = !self.checks[i],
            Msg::SelectToggle => self.select_open = !self.select_open,
            Msg::SelectDismiss => self.select_open = false,
            Msg::SelectPick(i) => {
                self.select_pick = i;
                self.select_open = false;
            }
            Msg::OpenDialog => {
                self.dialog = true;
                self.focus.open_dialog(&DIALOG_ORDER);
            }
            Msg::CloseDialog => self.close_dialog(),
            Msg::PushNotice => {
                self.notices.push(Severity::Info, "Đã lưu", None);
            }
            Msg::DismissNotice => self.notices.dismiss(),
            Msg::Tab(back) => {
                if back {
                    self.focus.prev();
                } else {
                    self.focus.next();
                }
            }
            Msg::Escape => {
                if self.select_open {
                    self.select_open = false;
                } else if self.dialog {
                    self.close_dialog();
                }
            }
            Msg::Activate => match self.focus.current() {
                Some("seg") => self.seg = (self.seg + 1) % 2,
                Some("select") => self.select_open = !self.select_open,
                Some("open-dialog") => return self.update(Msg::OpenDialog),
                Some("dlg-close" | "dlg-cancel" | "dlg-ok") => self.close_dialog(),
                _ => {}
            },
        }
        Task::none()
    }

    fn close_dialog(&mut self) {
        if self.dialog {
            self.dialog = false;
            self.focus.close_dialog();
        }
    }

    pub fn view(&self) -> Element<'_, Msg> {
        let t = tokens(&self.theme());
        let page = scrollable(
            container(
                column![
                    row![
                        ty::title_medium("UI kit · Primer trên iced"),
                        space::horizontal(),
                        button_with("Bật/tắt spinner").on_press(Msg::ToggleSpin),
                        button_with("Đổi light / dark").on_press(Msg::ToggleMode),
                    ]
                    .align_y(iced::Center),
                    self.buttons(),
                    self.inputs(),
                    self.selection(),
                    self.feedback(),
                    self.calendars(t),
                    self.typography(),
                    self.icons(t.fg_default),
                ]
                .spacing(28),
            )
            .padding(24),
        )
        .width(Length::Fill)
        .height(Length::Fill);

        let page: Element<'_, Msg> = container(page)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|theme: &Theme| container::Style {
                background: Some(tokens(theme).bg_default.into()),
                text_color: Some(tokens(theme).fg_default),
                ..container::Style::default()
            })
            .into();
        let page = notice::view(page, &self.notices, Msg::DismissNotice, Msg::NoticeHover);
        if self.dialog {
            let body = column![form_control(
                "Tiêu đề",
                true,
                text_field("Thêm tiêu đề", &self.text).on_input(Msg::Text),
                Some("Hiện trên lịch"),
                None
            )]
            .spacing(16);
            let footer = row![
                space::horizontal(),
                button_with("Huỷ")
                    .on_press(Msg::CloseDialog)
                    .focused(self.focus.ring("dlg-cancel")),
                button_with("Lưu")
                    .primary()
                    .on_press(Msg::CloseDialog)
                    .focused(self.focus.ring("dlg-ok")),
            ]
            .spacing(8);
            dialog(
                page,
                "Sự kiện mới",
                body,
                footer,
                Msg::CloseDialog,
                self.focus.ring("dlg-close"),
            )
        } else {
            page
        }
    }

    fn section<'a>(&self, title: &'a str, body: impl Into<Element<'a, Msg>>) -> Element<'a, Msg> {
        column![ty::title_small(title), body.into()]
            .spacing(12)
            .into()
    }

    fn buttons(&self) -> Element<'_, Msg> {
        let a = self.angle;
        let states = |name: &'static str,
                      mk: &dyn Fn() -> button::Button<'static, Msg>|
         -> Element<'_, Msg> {
            row![
                container(ty::caption(name)).width(70),
                mk().on_press(Msg::Noop),
                mk().on_press(Msg::Noop).force(Some(Force::Hover)),
                mk().on_press(Msg::Noop).force(Some(Force::Pressed)),
                mk().on_press(Msg::Noop).focused(true),
                mk(),
                mk().on_press(Msg::Noop).loading(Some(a)),
            ]
            .spacing(12)
            .align_y(iced::Center)
            .into()
        };
        let group = button::button_group(vec![
            GroupItem {
                label: "Trước".into(),
                icon: Some(Icon::ChevronLeft),
                on_press: Msg::Noop,
                focused: false,
                icon_only: true,
            },
            GroupItem {
                label: "Hôm nay".into(),
                icon: None,
                on_press: Msg::Noop,
                focused: true,
                icon_only: false,
            },
            GroupItem {
                label: "Sau".into(),
                icon: Some(Icon::ChevronRight),
                on_press: Msg::Noop,
                focused: false,
                icon_only: true,
            },
        ]);
        let seg = segmented(
            vec![
                Segment {
                    label: "Ngày",
                    on_press: Msg::SegPick(0),
                    focused: false,
                },
                Segment {
                    label: "Tuần",
                    on_press: Msg::SegPick(1),
                    focused: self.focus.ring("seg"),
                },
            ],
            self.seg,
        );
        self.section(
            "Button · rest / hover / pressed / focus / disabled / loading",
            column![
                states("Default", &|| button_with("Kiểm tra kết nối")),
                states("Primary", &|| button_with("Lưu")
                    .primary()
                    .icon(Icon::Check)),
                states("Danger", &|| button_with("Xoá").danger().icon(Icon::Trash)),
                states("Invisible", &|| button_with("Huỷ").invisible()),
                row![
                    container(ty::caption("IconButton")).width(70),
                    icon_button(Icon::Plus, "Thêm", Msg::Noop, false),
                    icon_button_with(
                        Icon::Gear,
                        "Cài đặt",
                        Some(Msg::Noop),
                        false,
                        button::Variant::Default,
                        None
                    ),
                    icon_button_with(
                        Icon::Gear,
                        "Cài đặt",
                        Some(Msg::Noop),
                        true,
                        button::Variant::Default,
                        None
                    ),
                    icon_button_with::<Msg>(
                        Icon::Gear,
                        "Cài đặt",
                        None,
                        false,
                        button::Variant::Default,
                        None
                    ),
                    group,
                    seg,
                ]
                .spacing(12)
                .align_y(iced::Center),
            ]
            .spacing(10),
        )
    }

    fn inputs(&self) -> Element<'_, Msg> {
        let normal = form_control(
            "Địa chỉ server",
            true,
            text_field("https://", &self.text).on_input(Msg::Text),
            Some("Địa chỉ gốc CalDAV"),
            None,
        );
        let error = form_control(
            "Mật khẩu",
            false,
            text_field("", "sai-mat-khau")
                .on_input(|_| Msg::Noop)
                .error(true)
                .secure(SecureToggle {
                    hidden: self.hidden,
                    on_toggle: Msg::ToggleSecret,
                }),
            None,
            Some("Sai tên đăng nhập hoặc mật khẩu"),
        );
        let disabled = form_control(
            "Bị khoá",
            false,
            text_field("Không sửa được", ""),
            None,
            None,
        );
        let area = form_control(
            "Mô tả",
            false,
            textarea(&self.editor, "Thêm mô tả", Msg::Editor, false),
            None,
            None,
        );
        self.section(
            "TextInput · Textarea · FormControl",
            row![
                container(normal).width(260),
                container(error).width(260),
                container(disabled).width(200),
                container(area).width(260)
            ]
            .spacing(24),
        )
    }

    fn selection(&self) -> Element<'_, Msg> {
        let list = action_list::action_list(vec![
            action_list::item("Công việc")
                .leading(Leading::Checkbox(self.checks[0]))
                .trailing(dot(CALENDAR_PALETTE[0]))
                .on_press(Msg::Check(0))
                .into(),
            action_list::item("Cá nhân")
                .leading(Leading::Checkbox(self.checks[1]))
                .trailing(dot(CALENDAR_PALETTE[1]))
                .focused(true)
                .on_press(Msg::Check(1))
                .into(),
            action_list::item("Lịch ẩn")
                .leading(Leading::Checkbox(false))
                .disabled(true)
                .into(),
            action_list::separator(),
            action_list::item("Có icon")
                .leading(Leading::Icon(Icon::Calendar))
                .selected(true)
                .on_press(Msg::Noop)
                .into(),
        ]);
        let select = Select {
            current: ["Công việc", "Cá nhân", "Gia đình"][self.select_pick].into(),
            dot: Some(CALENDAR_PALETTE[self.select_pick]),
            icon: None,
            disabled: false,
            options: ["Công việc", "Cá nhân", "Gia đình"]
                .iter()
                .enumerate()
                .map(|(i, l)| SelectOption {
                    label: (*l).into(),
                    dot: Some(CALENDAR_PALETTE[i]),
                    on_select: Msg::SelectPick(i),
                })
                .collect(),
            selected: Some(self.select_pick),
            open: self.select_open,
            on_toggle: Msg::SelectToggle,
            on_dismiss: Msg::SelectDismiss,
            focused: self.focus.ring("select"),
        };
        let boxes = column![
            ty::caption("Checkbox"),
            row![
                checkbox(true, Some("Cả ngày"), Some(Msg::Check(2)), false),
                checkbox(false, Some("Lặp lại"), Some(Msg::Check(2)), true),
                checkbox(false, Some("Khoá"), None, false),
                checkbox(true, Some("Khoá"), None, false),
            ]
            .spacing(16),
            ty::caption("Label · KeybindingHint"),
            row![
                label("lặp", Tone::Default),
                label("sắp tới", Tone::Accent),
                label("xung đột", Tone::Attention),
                keybinding_hint(&["Ctrl", "D"]),
                keybinding_hint(&["N"]),
            ]
            .spacing(12)
            .align_y(iced::Center),
        ]
        .spacing(8);
        self.section(
            "ActionList · Select · Checkbox",
            row![
                container(list).width(240),
                column![
                    ty::caption("Select (bấm để mở menu)"),
                    container(select).width(220),
                    boxes
                ]
                .spacing(8),
            ]
            .spacing(32),
        )
    }

    fn feedback(&self) -> Element<'_, Msg> {
        let a = self.angle;
        self.section(
            "Banner · Spinner · Blankslate · Notice · Dialog · Tooltip",
            column![
                banner::<Msg>(Severity::Info, "Đang đồng bộ")
                    .description("Lần cập nhật cuối 2 phút trước.")
                    .action("Làm mới", Msg::Noop)
                    .dismiss(Msg::Noop),
                banner::<Msg>(Severity::Warning, "Mất kết nối")
                    .description("Đang hiển thị dữ liệu đã lưu.")
                    .action("Thử lại", Msg::Noop),
                banner::<Msg>(Severity::Critical, "Sai mật khẩu")
                    .description("Kiểm tra lại tên đăng nhập và mật khẩu."),
                row![
                    spinner(a, 16.0),
                    spinner(a, 32.0),
                    blankslate(
                        Icon::Calendar,
                        "Tuần này chưa có sự kiện",
                        "Bấm vào ô trống để tạo.",
                        Some(("Tạo sự kiện", Msg::Noop))
                    ),
                    column![
                        button_with("Mở dialog")
                            .on_press(Msg::OpenDialog)
                            .focused(self.focus.ring("open-dialog")),
                        button_with("Hiện notice").on_press(Msg::PushNotice),
                        icon_button(
                            Icon::Pencil,
                            "Sửa (tooltip khi rê chuột)",
                            Msg::Noop,
                            self.focus.ring("btn")
                        ),
                    ]
                    .spacing(8),
                ]
                .spacing(24)
                .align_y(iced::Center),
            ]
            .spacing(12),
        )
    }

    fn calendars(&self, t: &'static super::tokens::Tokens) -> Element<'_, Msg> {
        let mut colors: Vec<(&str, Color)> = vec![
            ("blue", CALENDAR_PALETTE[0]),
            ("green", CALENDAR_PALETTE[1]),
            ("orange", CALENDAR_PALETTE[2]),
            ("purple", CALENDAR_PALETTE[3]),
            ("yellow", CALENDAR_PALETTE[4]),
            ("gray", CALENDAR_PALETTE[5]),
        ];
        colors.extend([
            ("navy", Color::from_rgb8(0, 0, 0x80)),
            ("black", Color::BLACK),
            ("vàng nhạt", Color::from_rgb8(0xff, 0xf1, 0x76)),
        ]);
        let chips = colors.into_iter().map(|(name, c)| {
            let p = CalendarPaint::new(c, t);
            let ratio = contrast(t.fg_muted, p.flattened(t));
            let chip = container(
                row![
                    container(space())
                        .width(3)
                        .height(Length::Fill)
                        .style(move |_: &Theme| container::Style {
                            background: Some(p.bar.into()),
                            ..container::Style::default()
                        }),
                    column![
                        ty::small(name).font(ty::font(iced::font::Weight::Semibold)),
                        ty::small(format!("{ratio:.1}:1")).style(|theme: &Theme| {
                            iced::widget::text::Style {
                                color: Some(tokens(theme).fg_muted),
                            }
                        })
                    ]
                    .padding([2, 6]),
                ]
                .spacing(6),
            )
            .width(112)
            .height(44)
            .style(move |theme: &Theme| container::Style {
                background: Some(
                    super::calendar::composite(p.tint, tokens(theme).bg_default).into(),
                ),
                border: iced::Border {
                    radius: 6.0.into(),
                    ..iced::Border::default()
                },
                ..container::Style::default()
            })
            .clip(true);
            Element::from(chip)
        });
        self.section(
            "Màu lịch (tint + tương phản chữ phụ)",
            iced::widget::Row::with_children(chips).spacing(8),
        )
    }

    fn typography(&self) -> Element<'_, Msg> {
        self.section(
            "Chữ",
            column![
                ty::title_medium("title-medium 20/28 · Tháng 12 2026"),
                ty::title_small("title-small 16/24 · Tuần này chưa có sự kiện"),
                ty::body("body-medium 14/20 · Họp nhóm sản phẩm, văn phòng Quận 1"),
                ty::small("body-small 12/16 · 09:00 – 10:30 · 11:11"),
                ty::caption("caption 12/16 · Địa chỉ gốc CalDAV"),
            ]
            .spacing(4),
        )
    }

    fn icons(&self, color: Color) -> Element<'_, Msg> {
        let items = Icon::ALL.iter().map(|i| {
            column![icon(*i, 16.0, color), ty::caption(i.name())]
                .spacing(4)
                .align_x(iced::Center)
                .width(96)
                .into()
        });
        self.section("Octicons", iced::widget::row(items).spacing(8).wrap())
    }
}

fn dot<'a>(c: Color) -> Element<'a, Msg> {
    container(space())
        .width(10)
        .height(10)
        .style(move |_: &Theme| container::Style {
            background: Some(c.into()),
            border: iced::Border {
                radius: 5.0.into(),
                ..iced::Border::default()
            },
            ..container::Style::default()
        })
        .into()
}
