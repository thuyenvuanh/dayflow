//! PRP `plan-mode`: the chrome around the grid in Plan mode (header, column
//! titles with PLAN-3 totals, collapsed "Hôm nay" strip) and the PLAN-4
//! reminder banner. The grid itself is `ui::grid` with `GridData.plan`.

use chrono::{Datelike, NaiveDate};
use iced::widget::{Canvas, button, canvas, column, container, row, space};
use iced::{Element, Fill, Length, Point, Rectangle, Renderer, Theme, Vector, mouse};

use super::form::weekday_long;
use super::grid::paint;
use super::kit::banner::{Severity, banner};
use super::kit::blankslate::keybinding_hint;
use super::kit::button::{button_with, icon_button};
use super::kit::icon::{Icon, tinted};
use super::kit::metrics::{self, grid as g};
use super::kit::segmented::{Segment, segmented};
use super::kit::theme::tokens;
use super::kit::{surface, typography as ty};
use crate::app::{Dayflow, FocusStop, MainState, Message, PlanMsg, PlanState, plan};

/// "Thứ Tư 9/12 → Thứ Năm 10/12".
pub fn range_label(first: NaiveDate, last: NaiveDate) -> String {
    let one = |d: NaiveDate| format!("{} {}/{}", weekday_long(d), d.day(), d.month());
    format!("{} → {}", one(first), one(last))
}

/// "Hôm nay · Thứ Tư 9", "Ngày mai · Thứ Năm 10", "Thứ Sáu 11".
pub fn column_title(day: NaiveDate, today: NaiveDate) -> String {
    let base = format!("{} {}", weekday_long(day), day.day());
    match (day - today).num_days() {
        0 => format!("Hôm nay · {base}"),
        1 => format!("Ngày mai · {base}"),
        _ => base,
    }
}

pub fn header<'a>(app: &'a Dayflow, m: &'a MainState, p: &'a PlanState) -> Element<'a, Message> {
    let last = m.days.last().copied().unwrap_or(p.tomorrow());
    let hint = if app.plan_collapsed() {
        "Nhấn [ để mở cột Hôm nay"
    } else {
        "Kéo từ Hôm nay sang Ngày mai để nhân bản"
    };
    let three = app.config.ui.plan_days() == 3;
    container(
        row![
            ty::title_medium("Lên kế hoạch"),
            ty::small(range_label(p.today, last)).style(surface::muted),
            space::horizontal(),
            ty::small(hint).style(surface::muted),
            segmented(
                vec![
                    Segment {
                        label: "Ngày mai",
                        on_press: Message::Plan(PlanMsg::Days(1)),
                        focused: app.main_ring(FocusStop::PlanTomorrow),
                    },
                    Segment {
                        label: "3 ngày tới",
                        on_press: Message::Plan(PlanMsg::Days(3)),
                        focused: app.main_ring(FocusStop::PlanThree),
                    },
                ],
                usize::from(three),
            ),
            row![
                button_with::<Message>("Xong")
                    .on_press(Message::Plan(PlanMsg::Exit))
                    .focused(app.main_ring(FocusStop::PlanDone)),
                keybinding_hint(&["Esc"]),
            ]
            .spacing(metrics::SPACE_2)
            .align_y(iced::Center),
        ]
        .spacing(metrics::SPACE_4)
        .align_y(iced::Center),
    )
    .padding([0.0, metrics::SPACE_4])
    .height(g::HEADER_HEIGHT)
    .center_y(g::HEADER_HEIGHT)
    .into()
}

/// Row of column titles, aligned with the canvas columns (`Cols::plan`).
pub fn titles<'a>(app: &'a Dayflow, m: &'a MainState, p: &'a PlanState) -> Element<'a, Message> {
    let collapsed = app.plan_collapsed();
    let planned: Vec<NaiveDate> = m.days.iter().copied().filter(|d| *d != p.today).collect();
    let mut r = row![];
    if !collapsed {
        let today = container(
            row![
                column![
                    ty::title_small(column_title(p.today, p.today)),
                    ty::small("Chỉ xem").style(surface::muted),
                ],
                space::horizontal(),
                icon_button(
                    Icon::ChevronLeft,
                    "Thu gọn Hôm nay  [",
                    Message::Plan(PlanMsg::ToggleToday),
                    app.main_ring(FocusStop::PlanToday),
                ),
            ]
            .align_y(iced::Center),
        )
        .padding([0.0, metrics::SPACE_3])
        .width(g::PLAN_TODAY_WIDTH - 1.0)
        .center_y(g::PLAN_TITLE_HEIGHT);
        r = r.push(today).push(surface::divider_v());
    }
    if planned.len() == 1 {
        r = r.push(
            container(day_title(m, p, planned[0], false))
                .padding([0.0, metrics::SPACE_4])
                .width(Fill)
                .center_y(g::PLAN_TITLE_HEIGHT),
        );
    } else {
        r = r.push(space().width(g::TIME_COLUMN));
        for d in planned {
            r = r.push(
                container(day_title(m, p, d, true))
                    .padding([0.0, metrics::SPACE_2])
                    .width(Fill)
                    .center_y(g::PLAN_TITLE_HEIGHT),
            );
        }
    }
    container(r.height(g::PLAN_TITLE_HEIGHT)).width(Fill).into()
}

/// Title + "Đã xếp …" (+ travel warnings) of one planned day. `compact`:
/// two lines, for "3 ngày tới".
fn day_title<'a>(
    m: &'a MainState,
    p: &'a PlanState,
    day: NaiveDate,
    compact: bool,
) -> Element<'a, Message> {
    let s = plan::summary(&m.events, &m.gesture, day);
    let total = row![
        tinted(Icon::Calendar, 16.0, |t| t.fg_muted),
        ty::small(s.label()).style(surface::muted),
    ]
    .spacing(metrics::SPACE_1)
    .align_y(iced::Center);
    let warning: Element<'a, Message> = match s.warning_label() {
        Some(w) => {
            let text = if compact {
                s.travel_warnings.to_string()
            } else {
                w.clone()
            };
            let b = button(
                row![
                    tinted(Icon::Alert, 16.0, |t| t.fg_attention),
                    ty::small(text).style(surface::attention),
                ]
                .spacing(metrics::SPACE_1)
                .align_y(iced::Center),
            )
            .padding(0)
            .style(|_: &Theme, _| button::Style::default())
            .on_press(Message::Plan(PlanMsg::JumpWarning(day)));
            b.into()
        }
        None => space().into(),
    };
    let title = ty::title_small(column_title(day, p.today));
    if compact {
        column![
            title,
            row![total, space::horizontal(), warning].align_y(iced::Center)
        ]
        .spacing(metrics::SPACE_HALF)
        .into()
    } else {
        row![title, total, space::horizontal(), warning]
            .spacing(metrics::SPACE_3)
            .align_y(iced::Center)
            .into()
    }
}

/// "Hôm nay" collapsed: a narrow strip with a chevron and a vertical label.
pub fn collapsed_strip<'a>(app: &'a Dayflow, p: &'a PlanState) -> Element<'a, Message> {
    let label = column_title(p.today, p.today);
    row![
        container(
            column![
                icon_button(
                    Icon::ChevronRight,
                    "Mở Hôm nay  [",
                    Message::Plan(PlanMsg::ToggleToday),
                    app.main_ring(FocusStop::PlanToday),
                ),
                Canvas::new(Vertical(label)).width(Fill).height(Fill),
            ]
            .spacing(metrics::SPACE_2)
            .align_x(iced::Center),
        )
        .padding([metrics::SPACE_3, 0.0])
        .width(g::PLAN_COLLAPSED_WIDTH - 1.0)
        .height(Fill)
        .style(surface::panel),
        surface::divider_v(),
    ]
    .into()
}

/// Text read bottom-to-top, its end at the top of the canvas.
struct Vertical(String);

impl canvas::Program<Message, Theme, Renderer> for Vertical {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut f = canvas::Frame::new(renderer, bounds.size());
        let t = tokens(theme);
        f.with_save(|f| {
            f.translate(Vector::new(bounds.width / 2.0, 0.0));
            f.rotate(-std::f32::consts::FRAC_PI_2);
            paint::text(
                f,
                &self.0,
                Point::new(0.0, -g::CHIP_TEXT / 2.0 - 1.0),
                t.fg_muted,
                g::CHIP_TEXT,
                false,
                bounds.height,
                iced::Alignment::End,
            );
        });
        vec![f.into_geometry()]
    }
}

/// PLAN-4: "Đến giờ lên kế hoạch cho ngày mai", until "Mở" or closed (Q7).
pub fn reminder_banner<'a>() -> Element<'a, Message> {
    container(Element::from(
        banner(Severity::Info, "Đến giờ lên kế hoạch cho ngày mai")
            .description("Kéo việc từ hôm nay sang ngày mai, xem tổng giờ đã xếp.")
            .action("Mở", Message::Plan(PlanMsg::ReminderOpen))
            .dismiss(Message::Plan(PlanMsg::ReminderDismiss)),
    ))
    .padding(iced::Padding {
        bottom: metrics::SPACE_2,
        left: metrics::SPACE_4,
        right: metrics::SPACE_4,
        top: 0.0,
    })
    .width(Length::Fill)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, day).expect("date")
    }

    #[test]
    fn labels() {
        assert_eq!(range_label(d(9), d(10)), "Thứ Tư 9/12 → Thứ Năm 10/12");
        assert_eq!(column_title(d(9), d(9)), "Hôm nay · Thứ Tư 9");
        assert_eq!(column_title(d(10), d(9)), "Ngày mai · Thứ Năm 10");
        assert_eq!(column_title(d(11), d(9)), "Thứ Sáu 11");
    }
}
