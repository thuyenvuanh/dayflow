//! UI-7 layout (`Form · tạo mới.png`): fields of [`FormState`] built from kit
//! components. The app puts `body` and `footer` into a dialog layer.

use std::collections::HashMap;

use chrono::{NaiveDate, TimeDelta};
use dayflow_core::Calendar;
use dayflow_core::change::LockReason;
use iced::widget::{Space, column, container, mouse_area, row, space, stack};
use iced::{Color, Element, Fill, Length};
use url::Url;

use super::date_field::month_grid;
use super::travel::{TravelChoice, departure_label};
use super::{
    FormState, Menu, Msg, Reminder, ids, occurrence_label, reminder_label, reminder_options,
};
use crate::ui::kit::anchored::Anchored;
use crate::ui::kit::banner::{Severity, banner};
use crate::ui::kit::button::button_with;
use crate::ui::kit::calendar::resolve_color;
use crate::ui::kit::checkbox::checkbox;
use crate::ui::kit::date_picker::DatePicker;
use crate::ui::kit::focus::FocusChain;
use crate::ui::kit::icon::{Icon, tinted};
use crate::ui::kit::input::{field_error, field_label, form_control, text_field, textarea_with};
use crate::ui::kit::metrics::{CONTROL_MEDIUM, SPACE_1, SPACE_2, SPACE_4, form};
use crate::ui::kit::select::{Select, SelectOption};
use crate::ui::kit::{surface, typography as ty};

/// What the form view needs from the app.
pub struct Ctx<'a> {
    pub calendars: &'a [Calendar],
    pub colors: &'a HashMap<Url, Color>,
    pub focus: &'a FocusChain,
    pub today: NaiveDate,
    /// Spinner angle for "Đang lưu…".
    pub spinner: f32,
}

pub fn title(f: &FormState) -> &'static str {
    match f.edit_target() {
        Some(_) => "Sửa event",
        None => "Tạo event",
    }
}

fn color_of(ctx: &Ctx<'_>, url: &Url) -> Color {
    ctx.colors
        .get(url)
        .copied()
        .unwrap_or_else(|| resolve_color(None, url.as_str()))
}

pub fn body<'a>(f: &'a FormState, ctx: &Ctx<'a>) -> Element<'a, Msg> {
    let editable = !f.saving;
    let ring = |id| ctx.focus.ring(id);
    let mut col = column![].spacing(SPACE_4);

    // Banners: save error first, then context.
    if let Some(b) = &f.banner {
        let mut el = banner(b.severity, b.title.clone()).dismiss(Msg::DismissBanner);
        if b.retry {
            el = el.action("Thử lại", Msg::Retry);
        }
        col = col.push(el);
    }
    if let Some(day) = f.occurrence_day {
        col = col.push(
            banner::<Msg>(Severity::Info, "Bạn đang sửa một lần trong chuỗi lặp").description(
                format!(
                    "Thay đổi chỉ áp dụng cho lần {}. Các lần khác giữ nguyên.",
                    occurrence_label(day)
                ),
            ),
        );
    }
    if f.time_locked {
        col = col.push(
            banner::<Msg>(Severity::Warning, "Chưa xác định được múi giờ của máy")
                .description("Đặt [ui] timezone trong cài đặt để đổi giờ."),
        );
    }

    // Title
    let mut title = text_field("Thêm tiêu đề", &f.title)
        .id(ids::TITLE)
        .error(f.errors.title.is_some());
    if editable {
        title = title.on_input(Msg::Title);
    }
    col = col.push(form_control(
        "Tiêu đề",
        false,
        title,
        None,
        f.errors.title.as_deref(),
    ));

    // Time
    col = col.push(time_section(f, ctx));

    // Calendar + travel
    let calendar = calendar_select(f, ctx);
    col = col.push(
        row![
            container(form_control("Lịch", false, calendar, None, None)).width(Fill),
            container(travel_section(f, ctx)).width(Fill),
        ]
        .spacing(SPACE_4),
    );

    // Location
    let mut loc = text_field("Thêm địa điểm", &f.location).id(ids::LOCATION);
    if editable {
        loc = loc.on_input(Msg::Location);
    }
    col = col.push(form_control("Địa điểm", false, loc, None, None));

    // Reminder
    let (rem, caption) = reminder_select(f, ring(ids::REMINDER));
    col = col.push(
        row![
            container(form_control("Nhắc nhở", false, rem, caption, None)).width(Fill),
            Space::new().width(Fill),
        ]
        .spacing(SPACE_4),
    );

    // Notes
    let notes = textarea_with(
        &f.notes,
        "Thêm ghi chú",
        editable.then_some(Msg::Notes),
        false,
        Some(Msg::Save),
        Some(ids::NOTES),
    );
    col = col.push(form_control("Ghi chú", false, notes, None, None));
    col.into()
}

fn time_section<'a>(f: &'a FormState, ctx: &Ctx<'a>) -> Element<'a, Msg> {
    let editable = !f.saving && !f.time_locked;
    let row_label = |s: &'a str| {
        container(ty::body(s).style(surface::muted))
            .width(form::ROW_LABEL)
            .center_y(CONTROL_MEDIUM)
    };
    let date = |value: &'a str, id: &'static str, menu: Menu, on: fn(String) -> Msg, err| {
        let mut input = text_field("11/12/2026", value)
            .id(id)
            .leading(Icon::Calendar)
            .error(err);
        if editable {
            input = input.on_input(on);
        }
        // The glyph on the left opens the month calendar.
        let hit: Element<'a, Msg> = if editable {
            mouse_area(space().width(form::ROW_LABEL / 2.0).height(CONTROL_MEDIUM))
                .on_press(Msg::Toggle(menu))
                .interaction(iced::mouse::Interaction::Pointer)
                .into()
        } else {
            space().into()
        };
        let base = stack![Element::from(input), hit];
        let open = f.open == Some(menu);
        let picker: Element<'a, Msg> = if open {
            DatePicker {
                month: f.picker_month,
                days: month_grid(f.picker_month),
                selected: f.picker_cursor,
                today: ctx.today,
                cursor: f.picker_cursor,
                on_pick: Box::new(Msg::Pick),
                on_prev: Msg::PickerMonth(false),
                on_next: Msg::PickerMonth(true),
            }
            .into()
        } else {
            space().into()
        };
        Element::from(
            Anchored::new(base, picker)
                .open(open)
                .on_dismiss(Msg::CloseMenu),
        )
    };
    let time = |value: &'a str, id: &'static str, on: fn(String) -> Msg, err| {
        let mut input = text_field("09:30", value).id(id).error(err);
        if editable {
            input = input.on_input(on);
        }
        container(input).width(form::TIME_FIELD)
    };
    let (s_err, e_err) = (f.errors.start.is_some(), f.errors.end.is_some());

    let mut start = row![
        row_label("Bắt đầu"),
        date(
            &f.start_date,
            ids::START_DATE,
            Menu::StartDate,
            Msg::StartDate,
            s_err
        )
    ]
    .spacing(SPACE_2)
    .align_y(iced::Center);
    let mut end = row![
        row_label("Kết thúc"),
        date(
            &f.end_date,
            ids::END_DATE,
            Menu::EndDate,
            Msg::EndDate,
            e_err
        )
    ]
    .spacing(SPACE_2)
    .align_y(iced::Center);
    if !f.all_day {
        start = start.push(time(&f.start_time, ids::START_TIME, Msg::StartTime, s_err));
        end = end.push(time(&f.end_time, ids::END_TIME, Msg::EndTime, e_err));
    }
    let indent =
        |e: Element<'a, Msg>| row![Space::new().width(form::ROW_LABEL), e].spacing(SPACE_2);
    let mut col = column![field_label("Thời gian"), start].spacing(SPACE_2);
    if let Some(e) = &f.errors.start {
        col = col.push(indent(field_error(e)));
    }
    col = col.push(end);
    if let Some(e) = &f.errors.end {
        col = col.push(indent(field_error(e)));
    }
    col = col.push(checkbox(
        f.all_day,
        Some("Cả ngày"),
        editable.then_some(Msg::AllDay),
        ctx.focus.ring(ids::ALL_DAY),
    ));
    col.into()
}

fn calendar_select<'a>(f: &'a FormState, ctx: &Ctx<'a>) -> Element<'a, Msg> {
    let current = ctx.calendars.iter().find(|c| c.url == f.calendar);
    let options = ctx
        .calendars
        .iter()
        .map(|c| SelectOption {
            label: c.display_name.clone(),
            dot: Some(color_of(ctx, &c.url)),
            on_select: Msg::Calendar(c.url.clone()),
        })
        .collect();
    Select {
        current: current.map_or_else(|| "—".to_owned(), |c| c.display_name.clone()),
        dot: Some(color_of(ctx, &f.calendar)),
        icon: None,
        disabled: f.saving || f.calendar_locked(),
        options,
        selected: ctx.calendars.iter().position(|c| c.url == f.calendar),
        open: f.open == Some(Menu::Calendar),
        on_toggle: Msg::Toggle(Menu::Calendar),
        on_dismiss: Msg::CloseMenu,
        focused: ctx.focus.ring(ids::CALENDAR),
    }
    .into()
}

fn travel_section<'a>(f: &'a FormState, ctx: &Ctx<'a>) -> Element<'a, Msg> {
    let menu = TravelChoice::menu();
    let options = menu
        .iter()
        .enumerate()
        .map(|(i, c)| SelectOption {
            label: c.label(),
            dot: None,
            on_select: Msg::Travel(i),
        })
        .collect();
    let shown = if f.all_day {
        TravelChoice::None
    } else {
        f.travel.clone()
    };
    let select = Select {
        current: shown.label(),
        dot: None,
        icon: Some(Icon::Clock),
        disabled: f.saving || f.all_day,
        options,
        selected: Some(shown.menu_index()),
        open: f.open == Some(Menu::Travel),
        on_toggle: Msg::Toggle(Menu::Travel),
        on_dismiss: Msg::CloseMenu,
        focused: ctx.focus.ring(ids::TRAVEL),
    };
    let mut col =
        column![field_label("Thời gian di chuyển"), Element::from(select)].spacing(SPACE_1);
    if f.all_day {
        return col.into();
    }
    if let TravelChoice::Custom(text) = &f.travel {
        let mut input = text_field("45", text)
            .id(ids::MINUTES)
            .error(f.errors.travel.is_some());
        if !f.saving {
            input = input.on_input(Msg::Minutes);
        }
        col = col.push(
            row![
                container(input).width(form::MINUTES_FIELD),
                ty::body("phút").style(surface::muted)
            ]
            .spacing(SPACE_2)
            .align_y(iced::Center),
        );
        if let Some(e) = &f.errors.travel {
            col = col.push(field_error(e));
        }
    }
    if let (Ok(Some(t)), Some(start)) = (f.travel.to_delta(), f.start())
        && t > TimeDelta::zero()
    {
        col = col.push(
            row![
                tinted(Icon::ArrowUpRight, 16.0, |t| t.fg_muted),
                ty::small(departure_label(start, t)).style(surface::muted),
            ]
            .spacing(SPACE_1)
            .align_y(iced::Center),
        );
    }
    col.into()
}

fn reminder_select<'a>(f: &'a FormState, focused: bool) -> (Element<'a, Msg>, Option<&'a str>) {
    match f.reminder {
        Reminder::Locked(why) => {
            let (label, caption) = match why {
                LockReason::Multiple => ("Nhiều nhắc nhở", "Nhiều nhắc nhở, sửa trên iPhone"),
                LockReason::Unsupported => (
                    "Đặt trên iPhone",
                    "Nhắc nhở đặt trên iPhone, sửa trên iPhone",
                ),
            };
            let s = Select {
                current: label.into(),
                dot: None,
                icon: Some(Icon::Bell),
                disabled: true,
                options: vec![],
                selected: None,
                open: false,
                on_toggle: Msg::CloseMenu,
                on_dismiss: Msg::CloseMenu,
                focused: false,
            };
            (s.into(), Some(caption))
        }
        Reminder::Editable(r) => {
            let opts = reminder_options(f.all_day, f.reminder);
            let options = opts
                .iter()
                .map(|o| SelectOption {
                    label: reminder_label(*o),
                    dot: None,
                    on_select: Msg::Reminder(*o),
                })
                .collect();
            let s = Select {
                current: reminder_label(r),
                dot: None,
                icon: Some(Icon::Bell),
                disabled: f.saving,
                options,
                selected: opts.iter().position(|o| *o == r),
                open: f.open == Some(Menu::Reminder),
                on_toggle: Msg::Toggle(Menu::Reminder),
                on_dismiss: Msg::CloseMenu,
                focused,
            };
            (s.into(), None)
        }
    }
}

pub fn footer<'a>(f: &'a FormState, ctx: &Ctx<'a>) -> Element<'a, Msg> {
    let ring = |id| ctx.focus.ring(id);
    let mut r = row![].spacing(SPACE_2).align_y(iced::Center);
    if f.edit_target().is_some() {
        let label = if f.is_occurrence() {
            "Xoá lần này"
        } else {
            "Xoá"
        };
        r = r.push(
            button_with(label)
                .invisible_danger()
                .icon(Icon::Trash)
                .on_press_maybe((!f.saving).then_some(Msg::Delete))
                .focused(ring(ids::DELETE)),
        );
    }
    r = r.push(space::horizontal());
    r = r.push(
        button_with("Huỷ")
            .on_press_maybe((!f.saving).then_some(Msg::Cancel))
            .focused(ring(ids::CANCEL)),
    );
    let save = if f.saving {
        button_with("Đang lưu…")
            .primary()
            .loading(Some(ctx.spinner))
    } else {
        button_with("Lưu").primary().on_press(Msg::Save)
    };
    r = r.push(save.focused(ring(ids::SAVE)));
    container(r).width(Length::Fill).into()
}
