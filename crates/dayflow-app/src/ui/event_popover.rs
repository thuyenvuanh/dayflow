//! UI-4: read-only event details, shown as a popover next to the chip.

use chrono::{Datelike, TimeDelta};
use dayflow_core::duration::{format_before_vi, format_duration_vi};
use dayflow_core::{AlarmTrigger, Calendar};
use iced::widget::{column, container, row, space};
use iced::{Color, Element, Size, Theme};

use super::grid::paint::weekday_label;
use super::kit::button::button_with;
use super::kit::icon::{Icon, tinted};
use super::kit::label::{Tone, label};
use super::kit::metrics::{self, SPACE_1, SPACE_2};
use super::kit::theme::tokens;
use super::kit::{surface, typography as ty};
use crate::display::DisplayEvent;

pub const WIDTH: f32 = 320.0;

/// "T3, 8/12 · 14:00 – 15:30", "Cả ngày", or "T3, 8/12 – T5, 10/12 · Cả ngày".
pub fn when_label(e: &DisplayEvent) -> String {
    let day = |d: chrono::NaiveDate| format!("{}, {}/{}", weekday_label(d), d.day(), d.month());
    if e.all_day {
        let last = e.end.date() - chrono::Days::new(1);
        return if last > e.start.date() {
            format!("{} – {} · Cả ngày", day(e.start.date()), day(last))
        } else {
            format!("{} · Cả ngày", day(e.start.date()))
        };
    }
    format!(
        "{} · {}",
        day(e.start.date()),
        super::grid::paint::time_range_label(e)
    )
}

/// Visible alarms as "15 phút trước".
pub fn alarm_labels(e: &DisplayEvent) -> Vec<String> {
    e.data
        .alarms
        .iter()
        .filter(|a| a.is_user_visible())
        .filter_map(|a| match &a.trigger {
            AlarmTrigger::Relative {
                offset,
                from_end: false,
            } => Some(format_before_vi(-*offset)),
            _ => None,
        })
        .collect()
}

/// "Sửa" / "Xoá" row. `None` messages draw the button disabled; `reason`
/// says why (offline, saving, edited as "this and following" on the iPhone).
pub struct Actions<M> {
    pub edit: Option<M>,
    pub delete: Option<M>,
    /// "Nhân bản" (INT-4, `Ctrl D`).
    pub duplicate: Option<M>,
    /// "Nhân bản", or "Nhân bản sang mai" in Plan mode's "Hôm nay".
    pub duplicate_label: &'static str,
    /// Plan mode's "Hôm nay": only the copy button is shown.
    pub read_only: bool,
    pub reason: Option<&'static str>,
}

/// Content and its fixed size (height is estimated from the number of lines).
pub fn view<'a, M: 'a + Clone>(
    e: &'a DisplayEvent,
    calendar: Option<&'a Calendar>,
    color: Color,
    actions: Option<Actions<M>>,
) -> (Element<'a, M>, Size) {
    let muted = |t: &Theme| iced::widget::text::Style {
        color: Some(tokens(t).fg_muted),
    };
    let glyph = |i: Icon| tinted(i, 16.0, |t| t.fg_muted);
    let line = |i: Icon, s: String| {
        row![glyph(i), ty::body(s)]
            .spacing(SPACE_2)
            .align_y(iced::Center)
    };

    let title = if e.data.summary.is_empty() {
        "(Không tiêu đề)".to_owned()
    } else {
        e.data.summary.clone()
    };
    let mut lines = 2.0;
    let mut col =
        column![ty::title_small(title), ty::body(when_label(e)).style(muted)].spacing(SPACE_1);
    if let Some(c) = calendar {
        lines += 1.0;
        col = col.push(
            row![
                container(space())
                    .width(10)
                    .height(10)
                    .style(move |_: &Theme| container::Style {
                        background: Some(color.into()),
                        border: iced::Border {
                            radius: 5.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }),
                ty::body(c.display_name.clone()),
            ]
            .spacing(SPACE_2)
            .align_y(iced::Center),
        );
    }
    if let Some(l) = e.data.location.as_deref().filter(|l| !l.trim().is_empty()) {
        lines += 1.0;
        col = col.push(line(
            Icon::Location,
            l.lines().next().unwrap_or_default().to_owned(),
        ));
    }
    if let Some(t) = e.data.travel_time.filter(|t| *t > TimeDelta::zero()) {
        lines += 1.0;
        col = col.push(line(
            Icon::Clock,
            format!("Di chuyển {}", format_duration_vi(t)),
        ));
    }
    for a in alarm_labels(e) {
        lines += 1.0;
        col = col.push(line(Icon::Bell, a));
    }
    if let Some(n) = e
        .data
        .description
        .as_deref()
        .filter(|n| !n.trim().is_empty())
    {
        let shown: Vec<&str> = n.lines().take(4).collect();
        lines += shown.len() as f32;
        col = col.push(line(Icon::Note, shown.join("\n")));
    }
    if e.recurring {
        lines += 2.0;
        col = col.push(
            column![
                label("lặp", Tone::Default),
                ty::small("Thuộc chuỗi lặp · thay đổi chỉ áp dụng cho lần này")
                    .style(surface::muted),
            ]
            .spacing(SPACE_1),
        );
    }
    let mut extra = 0.0;
    if let Some(a) = actions {
        let delete = if e.key.recurrence_id.is_some() {
            "Xoá lần này"
        } else {
            "Xoá"
        };
        extra += metrics::CONTROL_MEDIUM + metrics::SPACE_3;
        let copy = button_with(a.duplicate_label)
            .icon(Icon::Copy)
            .on_press_maybe(a.duplicate);
        let buttons = if a.read_only {
            row![copy]
        } else {
            row![
                button_with("Sửa").icon(Icon::Pencil).on_press_maybe(a.edit),
                copy,
                button_with(delete)
                    .invisible_danger()
                    .icon(Icon::Trash)
                    .on_press_maybe(a.delete),
            ]
        };
        col = col
            .push(space().height(metrics::SPACE_2))
            .push(buttons.spacing(SPACE_2));
        if let Some(r) = a.reason {
            extra += 20.0;
            col = col.push(ty::small(r).style(surface::muted));
        }
    }
    let height = metrics::SPACE_3 * 2.0 + lines * 24.0 + extra;
    (col.into(), Size::new(WIDTH, height))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{NaiveDate, NaiveTime};
    use dayflow_core::{Alarm, AlarmAction, EndSource, EventData, EventTime, OccKey};
    use url::Url;

    fn ev(all_day: bool, s: (u32, u32), e: (u32, u32)) -> DisplayEvent {
        let d = |day, (h, m)| {
            NaiveDate::from_ymd_opt(2026, 12, day)
                .unwrap()
                .and_time(NaiveTime::from_hms_opt(h, m, 0).unwrap())
        };
        let url = Url::parse("https://example.invalid/c/e.ics").unwrap();
        DisplayEvent {
            key: OccKey {
                href: url.clone(),
                recurrence_id: None,
            },
            calendar: url,
            data: EventData {
                recurrence_id: None,
                range_this_and_future: false,
                summary: "X".into(),
                description: None,
                location: None,
                start: EventTime::Date(d(8, (0, 0)).date()),
                end: EventTime::Date(d(8, (0, 0)).date()),
                end_source: EndSource::Implicit,
                travel_time: None,
                alarms: vec![
                    Alarm {
                        trigger: AlarmTrigger::Relative {
                            offset: TimeDelta::minutes(-15),
                            from_end: false,
                        },
                        action: AlarmAction::Display,
                    },
                    Alarm {
                        trigger: AlarmTrigger::Relative {
                            offset: TimeDelta::zero(),
                            from_end: false,
                        },
                        action: AlarmAction::None,
                    },
                ],
                broken_alarms: 0,
                rrule: None,
                rdates: vec![],
                exdates: vec![],
                sequence: 0,
                cancelled: false,
            },
            recurring: false,
            all_day,
            start: d(8, s),
            end: d(if all_day { 9 } else { 8 }, e),
        }
    }

    #[test]
    fn labels() {
        assert_eq!(
            when_label(&ev(false, (14, 0), (15, 30))),
            "T3, 8/12 · 14:00 – 15:30"
        );
        assert_eq!(when_label(&ev(true, (0, 0), (0, 0))), "T3, 8/12 · Cả ngày");
        assert_eq!(
            alarm_labels(&ev(false, (14, 0), (15, 0))),
            vec!["15 phút trước"]
        );
    }
}
