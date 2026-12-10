//! Vietnamese duration labels, shared by the grid, the popover and later the forms.

use chrono::TimeDelta;

/// `5 phút`, `1 giờ`, `1 giờ 30`, `2 giờ 15`, `1 ngày`.
pub fn format_duration_vi(d: TimeDelta) -> String {
    let minutes = d.num_minutes().max(0);
    if minutes >= 24 * 60 && minutes % (24 * 60) == 0 {
        return format!("{} ngày", minutes / (24 * 60));
    }
    let (h, m) = (minutes / 60, minutes % 60);
    match (h, m) {
        (0, m) => format!("{m} phút"),
        (h, 0) => format!("{h} giờ"),
        (h, m) => format!("{h} giờ {m}"),
    }
}

/// Alarm offset as in the popover: `15 phút trước`, `Lúc bắt đầu`.
pub fn format_before_vi(before: TimeDelta) -> String {
    if before <= TimeDelta::zero() {
        "Lúc bắt đầu".into()
    } else {
        format!("{} trước", format_duration_vi(before))
    }
}

/// Popover reminder (DE002): `Trước 15 phút`, or with travel time
/// `Trước 15p khi di chuyển` (minutes abbreviated to fit the line), `Lúc bắt đầu`
/// / `Lúc bắt đầu di chuyển` for a zero offset.
pub fn format_reminder_vi(before: TimeDelta, has_travel: bool) -> String {
    match (before <= TimeDelta::zero(), has_travel) {
        (true, false) => "Lúc bắt đầu".into(),
        (true, true) => "Lúc bắt đầu di chuyển".into(),
        (false, false) => format!("Trước {}", format_duration_vi(before)),
        (false, true) => {
            let minutes = before.num_minutes();
            let d = if minutes < 60 {
                format!("{minutes}p")
            } else {
                format_duration_vi(before)
            };
            format!("Trước {d} khi di chuyển")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats() {
        let m = TimeDelta::minutes;
        assert_eq!(format_duration_vi(m(5)), "5 phút");
        assert_eq!(format_duration_vi(m(15)), "15 phút");
        assert_eq!(format_duration_vi(m(60)), "1 giờ");
        assert_eq!(format_duration_vi(m(90)), "1 giờ 30");
        assert_eq!(format_duration_vi(m(135)), "2 giờ 15");
        assert_eq!(format_duration_vi(m(2 * 24 * 60)), "2 ngày");
        assert_eq!(format_duration_vi(m(0)), "0 phút");
        assert_eq!(format_before_vi(m(15)), "15 phút trước");
        assert_eq!(format_before_vi(m(0)), "Lúc bắt đầu");
    }

    #[test]
    fn reminder_wording_depends_on_travel() {
        let m = TimeDelta::minutes;
        assert_eq!(format_reminder_vi(m(15), false), "Trước 15 phút");
        assert_eq!(format_reminder_vi(m(15), true), "Trước 15p khi di chuyển");
        assert_eq!(format_reminder_vi(m(60), true), "Trước 1 giờ khi di chuyển");
        assert_eq!(format_reminder_vi(m(90), false), "Trước 1 giờ 30");
        assert_eq!(format_reminder_vi(m(0), false), "Lúc bắt đầu");
        assert_eq!(format_reminder_vi(m(0), true), "Lúc bắt đầu di chuyển");
    }
}
