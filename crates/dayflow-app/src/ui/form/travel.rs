//! TRV-2: travel time choice in the form.

use chrono::{NaiveDateTime, TimeDelta};
use dayflow_core::duration::format_duration_vi;

/// Menu presets, in minutes.
pub const PRESETS: [i64; 6] = [5, 15, 30, 60, 90, 120];
/// Upper bound of a custom value (12 hours).
pub const MAX_CUSTOM: i64 = 720;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TravelChoice {
    None,
    Preset(i64),
    /// "Tuỳ chỉnh…": the minutes field holds the typed text.
    Custom(String),
}

impl TravelChoice {
    /// What an event read from the server shows: a preset when it matches one,
    /// otherwise "Tuỳ chỉnh" with its minutes (45 min from the iPhone).
    pub fn from_delta(d: Option<TimeDelta>) -> Self {
        match d.map(|d| d.num_minutes()) {
            None | Some(..=0) => Self::None,
            Some(m) if PRESETS.contains(&m) => Self::Preset(m),
            Some(m) => Self::Custom(m.to_string()),
        }
    }

    /// `Ok(None)` = no travel; `Err` = the custom text is not 1..=720.
    pub fn to_delta(&self) -> Result<Option<TimeDelta>, ()> {
        match self {
            Self::None => Ok(None),
            Self::Preset(m) => Ok(Some(TimeDelta::minutes(*m))),
            Self::Custom(text) => match text.trim().parse::<i64>() {
                Ok(m) if (1..=MAX_CUSTOM).contains(&m) => Ok(Some(TimeDelta::minutes(m))),
                _ => Err(()),
            },
        }
    }

    pub fn label(&self) -> String {
        match self {
            Self::None => "Không".into(),
            Self::Preset(m) => format_duration_vi(TimeDelta::minutes(*m)),
            Self::Custom(_) => "Tuỳ chỉnh…".into(),
        }
    }

    /// Menu entries in order: Không, presets, Tuỳ chỉnh.
    pub fn menu() -> Vec<TravelChoice> {
        let mut v = vec![Self::None];
        v.extend(PRESETS.iter().map(|m| Self::Preset(*m)));
        v.push(Self::Custom(String::new()));
        v
    }

    /// Index of this choice in [`menu`](Self::menu).
    pub fn menu_index(&self) -> usize {
        match self {
            Self::None => 0,
            Self::Preset(m) => PRESETS.iter().position(|p| p == m).map_or(0, |i| i + 1),
            Self::Custom(_) => PRESETS.len() + 1,
        }
    }
}

/// "Xuất phát lúc 13:15" (start minus travel).
pub fn departure_label(start: NaiveDateTime, travel: TimeDelta) -> String {
    format!("Xuất phát lúc {}", (start - travel).format("%H:%M"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    #[test]
    fn server_value_maps_to_preset_or_custom() {
        let m = |x| Some(TimeDelta::minutes(x));
        assert_eq!(TravelChoice::from_delta(None), TravelChoice::None);
        assert_eq!(TravelChoice::from_delta(m(30)), TravelChoice::Preset(30));
        assert_eq!(
            TravelChoice::from_delta(m(45)),
            TravelChoice::Custom("45".into())
        );
        assert_eq!(TravelChoice::from_delta(m(0)), TravelChoice::None);
    }

    #[test]
    fn custom_bounds() {
        let c = |s: &str| TravelChoice::Custom(s.into()).to_delta();
        assert_eq!(c("1"), Ok(Some(TimeDelta::minutes(1))));
        assert_eq!(c(" 720 "), Ok(Some(TimeDelta::minutes(720))));
        assert_eq!(c("0"), Err(()));
        assert_eq!(c("721"), Err(()));
        assert_eq!(c("abc"), Err(()));
        assert_eq!(c(""), Err(()));
        assert_eq!(TravelChoice::None.to_delta(), Ok(None));
        assert_eq!(
            TravelChoice::Preset(90).to_delta(),
            Ok(Some(TimeDelta::minutes(90)))
        );
    }

    #[test]
    fn menu_round_trip() {
        for (i, c) in TravelChoice::menu().iter().enumerate() {
            assert_eq!(c.menu_index(), i);
        }
        assert_eq!(TravelChoice::Preset(90).label(), "1 giờ 30");
    }

    #[test]
    fn departure() {
        let start = NaiveDate::from_ymd_opt(2026, 12, 11)
            .and_then(|d| d.and_hms_opt(13, 45, 0))
            .expect("t");
        assert_eq!(
            departure_label(start, TimeDelta::minutes(30)),
            "Xuất phát lúc 13:15"
        );
    }
}
