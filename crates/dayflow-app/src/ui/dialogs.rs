//! Small dialogs of the write flow: delete confirmation (UI-8), conflict
//! (DAV-5), "discard changes?" (Q5). Each returns (title, body, footer); the
//! app puts them in its dialog layer.

use dayflow_core::change::ConflictRow;
use iced::widget::{column, row, space};
use iced::{Element, Length};

use super::kit::button::button_with;
use super::kit::focus::FocusChain;
use super::kit::metrics::{SPACE_2, SPACE_3};
use super::kit::table::{CompareRow, compare_table};
use super::kit::{surface, typography as ty};

pub mod ids {
    pub const CANCEL: &str = "d-cancel";
    pub const CONFIRM: &str = "d-confirm";
}

pub struct Dialog<'a, M> {
    pub title: String,
    pub body: Element<'a, M>,
    pub footer: Element<'a, M>,
}

fn footer<'a, M: Clone + 'a>(
    focus: &FocusChain,
    cancel: (&'a str, M),
    confirm: (&'a str, M),
    danger: bool,
) -> Element<'a, M> {
    let ok = button_with(confirm.0)
        .on_press(confirm.1)
        .focused(focus.ring(ids::CONFIRM));
    let ok = if danger { ok.danger() } else { ok.primary() };
    row![
        space::horizontal(),
        button_with(cancel.0)
            .on_press(cancel.1)
            .focused(focus.ring(ids::CANCEL)),
        ok,
    ]
    .spacing(SPACE_2)
    .width(Length::Fill)
    .into()
}

/// "Xoá “Chạy bộ”?" / "Xoá lần này của “Chạy bộ”?"
pub fn delete_title(summary: &str, occurrence: bool) -> String {
    let s = if summary.trim().is_empty() {
        "(Không tiêu đề)"
    } else {
        summary.trim()
    };
    if occurrence {
        format!("Xoá lần này của “{s}”?")
    } else {
        format!("Xoá “{s}”?")
    }
}

/// `occurrence_day`: "Thứ Năm 10/12" for one occurrence of a series.
pub fn confirm_delete<'a, M: Clone + 'a>(
    title: String,
    occurrence_day: Option<&'a str>,
    focus: &FocusChain,
    cancel: M,
    confirm: M,
) -> Dialog<'a, M> {
    let (text, ok): (String, &'a str) = match occurrence_day {
        Some(day) => (
            format!("Chỉ lần {day} bị xoá. Các lần khác giữ nguyên."),
            "Xoá lần này",
        ),
        None => ("Event sẽ bị xoá trên mọi thiết bị.".into(), "Xoá"),
    };
    Dialog {
        title,
        body: ty::body(text).into(),
        footer: footer(focus, ("Huỷ", cancel), (ok, confirm), true),
    }
}

/// "Xoá “Đọc sách”?" for a task.
pub fn confirm_delete_todo<'a, M: Clone + 'a>(
    title: String,
    focus: &FocusChain,
    cancel: M,
    confirm: M,
) -> Dialog<'a, M> {
    Dialog {
        title,
        body: ty::body("Tác vụ sẽ bị xoá trên mọi thiết bị.").into(),
        footer: footer(focus, ("Huỷ", cancel), ("Xoá", confirm), true),
    }
}

/// UI-11: "Quên mật khẩu đã lưu?" over the Settings dialog.
pub fn forget_password<'a, M: Clone + 'a>(
    focus: &FocusChain,
    cancel: M,
    confirm: M,
) -> Dialog<'a, M> {
    Dialog {
        title: "Quên mật khẩu đã lưu?".into(),
        body: ty::body("Dayflow sẽ hỏi lại mật khẩu ở lần mở sau.").into(),
        footer: footer(focus, ("Huỷ", cancel), ("Quên mật khẩu", confirm), true),
    }
}

pub fn discard<'a, M: Clone + 'a>(focus: &FocusChain, keep: M, discard: M) -> Dialog<'a, M> {
    Dialog {
        title: "Bỏ thay đổi?".into(),
        body: ty::body("Những gì bạn vừa nhập trong form sẽ mất.").into(),
        footer: footer(
            focus,
            ("Tiếp tục sửa", keep),
            ("Bỏ thay đổi", discard),
            true,
        ),
    }
}

/// First close with reminders on: keep running in the tray, or quit.
/// Esc / backdrop (the `cancel` of the layer) leaves the window open.
pub fn close_ask<'a, M: Clone + 'a>(focus: &FocusChain, quit: M, background: M) -> Dialog<'a, M> {
    Dialog {
        title: "Dayflow tiếp tục chạy nền?".into(),
        body: ty::body(
            "Để nhắc bạn đúng giờ, Dayflow chạy ở khay hệ thống khi đóng cửa sổ. \
             Dayflow nhớ lựa chọn này; đổi lại bằng close_behavior trong config.toml.",
        )
        .into(),
        footer: footer(focus, ("Thoát hẳn", quit), ("Chạy nền", background), false),
    }
}

/// The server changed the event while the form was open.
pub fn conflict<'a, M: Clone + 'a>(
    summary: &str,
    rows: &[ConflictRow],
    focus: &FocusChain,
    view_fresh: M,
    reapply: M,
) -> Dialog<'a, M> {
    let table = compare_table(
        "Bản mới trên server",
        "Chỉnh sửa của bạn",
        rows.iter()
            .map(|r| CompareRow {
                field: r.field.label_vi().to_owned(),
                left: r.server.clone(),
                right: r.mine.clone(),
                left_marked: r.differs && r.server_changed,
                right_marked: r.differs && r.mine_changed,
            })
            .collect(),
    );
    let body = column![
        ty::body(format!(
            "“{}” đã đổi trên server sau khi bạn mở form. Chỉnh sửa của bạn vẫn còn nguyên trong form.",
            summary.trim()
        )),
        table,
        ty::small(
            "Ô vàng là chỗ khác nhau. “Áp lại và lưu” đặt chỉnh sửa của bạn lên bản mới nhất rồi lưu."
        )
        .style(surface::muted),
    ]
    .spacing(SPACE_3);
    Dialog {
        title: "Event vừa được sửa trên thiết bị khác".into(),
        body: body.into(),
        footer: footer(
            focus,
            ("Xem bản mới", view_fresh),
            ("Áp lại và lưu", reapply),
            false,
        ),
    }
}

/// The event was deleted on another device while the form was open (Q7).
pub fn conflict_deleted<'a, M: Clone + 'a>(
    focus: &FocusChain,
    close: M,
    recreate: M,
) -> Dialog<'a, M> {
    Dialog {
        title: "Event đã bị xoá trên thiết bị khác".into(),
        body: ty::body(
            "Không còn gì để lưu vào. Bạn có thể tạo lại event từ những gì đã nhập trong form.",
        )
        .into(),
        footer: footer(
            focus,
            ("Đóng", close),
            ("Tạo lại từ chỉnh sửa của tôi", recreate),
            false,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delete_titles() {
        assert_eq!(delete_title("Chạy bộ", true), "Xoá lần này của “Chạy bộ”?");
        assert_eq!(delete_title(" Khám ", false), "Xoá “Khám”?");
        assert_eq!(delete_title("", false), "Xoá “(Không tiêu đề)”?");
    }
}
