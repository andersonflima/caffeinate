use time::{Duration, OffsetDateTime, Time};

/// Pause presets offered in the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PauseOption {
    ThirtyMinutes,
    OneHour,
    UntilTomorrowMorning,
}

impl PauseOption {
    /// Hour of the day "until tomorrow" ends at (local time).
    pub const MORNING_HOUR: u8 = 7;
    pub const ALL: [PauseOption; 3] = [
        Self::ThirtyMinutes,
        Self::OneHour,
        Self::UntilTomorrowMorning,
    ];

    /// End of the pause. `now` must carry the local UTC offset.
    pub fn end(self, now: OffsetDateTime) -> OffsetDateTime {
        match self {
            Self::ThirtyMinutes => now + Duration::minutes(30),
            Self::OneHour => now + Duration::hours(1),
            Self::UntilTomorrowMorning => {
                let morning = Time::from_hms(Self::MORNING_HOUR, 0, 0).unwrap_or(Time::MIDNIGHT);
                (now + Duration::days(1)).replace_time(morning)
            }
        }
    }
}
