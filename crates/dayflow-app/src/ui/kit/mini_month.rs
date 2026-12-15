//! UI-12: month grid in the sidebar, only to jump to a day (no events).
//! Pure view: the app owns the month, the cursor and the focus ring.

use chrono::{Datelike, NaiveDate};
use iced::widget::{Column, Row, button, container, row, text};
use iced::{Background, Border, Element, Length, Theme, border};

use super::button::{Variant, icon_button_sized};
use super::focus::ring;
use super::icon::{Icon, icon};
use super::metrics::{RADIUS_MEDIUM, mini as m};
use super::theme::tokens;
use super::typography::{self, BODY_SMALL, CAPTION, TITLE_SMALL};

const WEEKDAYS: [&str; 7] = ["T2", "T3", "T4", "T5", "T6", "T7", "CN"];

/// Which stops show the keyboard ring.
#[derive(Debug, Clone, Copy, Default)]
pub struct Rings {
    pub prev: bool,
    pub next: bool,
    pub grid: bool,
    pub toggle: bool,
}

pub struct MiniMonth<'a, M> {
    /// Any day of the month shown.
    pub month: NaiveDate,
    /// The 42 days of the grid, Monday first.
    pub days: Vec<NaiveDate>,
    pub today: NaiveDate,
    /// First and last day on the main grid (equal in day view).
    pub viewed: (NaiveDate, NaiveDate),
    /// Keyboard cursor.
    pub cursor: NaiveDate,
    pub rings: Rings,
    pub collapsed: bool,
    /// Plan mode: shown faded and not clickable.
    pub dimmed: bool,
    /// Width of the block (sidebar minus padding).
    pub width: f32,
    pub on_pick: Box<dyn Fn(NaiveDate) -> M + 'a>,
    pub on_prev: M,
    pub on_next: M,
    pub on_toggle: M,
}

/// Total height of the block: constant, whatever the month.
pub fn block_height(collapsed: bool) -> f32 {
    if collapsed {
        m::HEAD + m::TOGGLE
    } else {
        m::HEAD + m::WEEKDAYS + 6.0 * m::CELL + m::TOGGLE + 4.0
    }
}

impl<'a, M: Clone + 'a> From<MiniMonth<'a, M>> for Element<'a, M> {
    fn from(p: MiniMonth<'a, M>) -> Self {
        let dimmed = p.dimmed;
        let title_style = if p.width < m::NARROW {
            typography::Style {
                size: m::NARROW_TITLE,
                line_height: m::NARROW_TITLE_LINE,
                ..TITLE_SMALL
            }
        } else {
            TITLE_SMALL
        };
        let title = title_style
            .text(format!("Tháng {}, {}", p.month.month(), p.month.year()))
            .width(Length::Fill)
            .style(move |theme: &Theme| text::Style {
                color: Some(if dimmed {
                    tokens(theme).fg_muted
                } else {
                    tokens(theme).fg_default
                }),
            });
        let nav = |ic, label, msg: M, focused| {
            icon_button_sized(
                ic,
                label,
                (!dimmed).then_some(msg),
                focused && !dimmed,
                Variant::Invisible,
                None,
                m::BUTTON,
            )
        };
        let head = row![
            title,
            nav(
                Icon::ChevronLeft,
                "Tháng trước (PageUp)",
                p.on_prev,
                p.rings.prev
            ),
            nav(
                Icon::ChevronRight,
                "Tháng sau (PageDown)",
                p.on_next,
                p.rings.next
            ),
        ]
        .spacing(0)
        .align_y(iced::Center)
        .height(m::HEAD);

        let toggle = toggle_button(p.collapsed, p.rings.toggle && !dimmed, dimmed, p.on_toggle);

        let mut body = Column::new().width(Length::Fill);
        body = body.push(head);
        if !p.collapsed {
            body = body.push(
                row(WEEKDAYS.iter().map(|w| {
                    container(CAPTION.text(*w).style(|theme: &Theme| text::Style {
                        color: Some(tokens(theme).fg_muted),
                    }))
                    .center_x(Length::FillPortion(1))
                    .center_y(Length::Fill)
                    .into()
                }))
                .height(m::WEEKDAYS),
            );
            let in_view = |d: NaiveDate| d >= p.viewed.0 && d <= p.viewed.1;
            for week in p.days.chunks(7) {
                let mut r = Row::new().height(m::CELL);
                for (i, d) in week.iter().enumerate() {
                    let d = *d;
                    let viewed = in_view(d);
                    let left = viewed && (i == 0 || !in_view(week[i - 1]));
                    let right = viewed && (i == 6 || !in_view(week[i + 1]));
                    let msg = (!dimmed).then(|| (p.on_pick)(d));
                    r = r.push(cell(Cell {
                        day: d,
                        in_month: d.month() == p.month.month() && d.year() == p.month.year(),
                        viewed,
                        left,
                        right,
                        today: d == p.today,
                        focused: p.rings.grid && d == p.cursor && !dimmed,
                        dimmed,
                        on_press: msg,
                    }));
                }
                body = body.push(r);
            }
        }
        body = body.push(toggle);
        container(body)
            .width(Length::Fill)
            .height(block_height(p.collapsed))
            .into()
    }
}

fn toggle_button<'a, M: Clone + 'a>(
    collapsed: bool,
    focused: bool,
    dimmed: bool,
    on_press: M,
) -> Element<'a, M> {
    let glyph = icon(
        if collapsed {
            Icon::ChevronDown
        } else {
            Icon::ChevronUp
        },
        16.0,
        iced::Color::BLACK,
    )
    .style(move |theme: &Theme, _| iced::widget::svg::Style {
        color: Some(tokens(theme).fg_muted),
    });
    let b = button(container(glyph).center(Length::Fill))
        .width(Length::Fill)
        .height(m::TOGGLE)
        .padding(0)
        .on_press_maybe((!dimmed).then_some(on_press))
        .style(move |theme: &Theme, status| {
            let t = tokens(theme);
            button::Style {
                background: matches!(status, button::Status::Hovered | button::Status::Pressed)
                    .then_some(Background::Color(t.bg_neutral_muted)),
                border: Border {
                    radius: RADIUS_MEDIUM.into(),
                    ..Border::default()
                },
                ..button::Style::default()
            }
        });
    let label = if collapsed {
        "Mở lịch tháng"
    } else {
        "Thu gọn lịch tháng"
    };
    super::tooltip::tip(ring(b, focused, RADIUS_MEDIUM), label)
}

struct Cell<M> {
    day: NaiveDate,
    in_month: bool,
    viewed: bool,
    /// Rounded left / right end of the viewed block.
    left: bool,
    right: bool,
    today: bool,
    focused: bool,
    dimmed: bool,
    on_press: Option<M>,
}

fn cell<'a, M: Clone + 'a>(c: Cell<M>) -> Element<'a, M> {
    let Cell {
        day,
        in_month,
        viewed,
        left,
        right,
        today,
        focused,
        dimmed,
        on_press,
    } = c;
    let label = BODY_SMALL
        .text(day.day().to_string())
        .style(move |theme: &Theme| {
            let t = tokens(theme);
            text::Style {
                color: Some(if today && !dimmed {
                    t.fg_on_emphasis
                } else if dimmed || !in_month {
                    t.fg_muted
                } else {
                    t.fg_default
                }),
            }
        });
    let label: Element<'a, M> = if today {
        let label = if dimmed {
            label
        } else {
            BODY_SMALL
                .semibold()
                .text(day.day().to_string())
                .style(|theme: &Theme| text::Style {
                    color: Some(tokens(theme).fg_on_emphasis),
                })
        };
        container(label)
            .center(m::TODAY_DOT)
            .style(move |theme: &Theme| container::Style {
                background: (!dimmed).then(|| Background::Color(tokens(theme).bg_accent_emphasis)),
                border: Border {
                    radius: (m::TODAY_DOT / 2.0).into(),
                    ..Border::default()
                },
                ..container::Style::default()
            })
            .into()
    } else {
        label.into()
    };
    let r = RADIUS_MEDIUM;
    let tint_radius = border::Radius {
        top_left: if left { r } else { 0.0 },
        bottom_left: if left { r } else { 0.0 },
        top_right: if right { r } else { 0.0 },
        bottom_right: if right { r } else { 0.0 },
    };
    let b = button(container(label).center(Length::Fill))
        .width(Length::FillPortion(1))
        .height(m::CELL)
        .padding(0)
        .on_press_maybe(on_press)
        .style(move |theme: &Theme, status| {
            let t = tokens(theme);
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            let (bg, radius) = if viewed {
                (Some(t.bg_accent_muted), tint_radius)
            } else if hovered && !dimmed {
                (Some(t.bg_neutral_muted), r.into())
            } else {
                (None, r.into())
            };
            button::Style {
                background: bg.map(Background::Color),
                border: Border {
                    radius,
                    ..Border::default()
                },
                ..button::Style::default()
            }
        });
    ring(b, focused, r)
}
