//! Local time of the user with its distance to UTC, as written into the records.

use std::fmt;

/// A moment in local time. The caller reads the clock; this crate never does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LocalTime {
    /// Year.
    pub year: u16,
    /// Month, 1–12.
    pub month: u8,
    /// Day, 1–31.
    pub day: u8,
    /// Hour, 0–23.
    pub hour: u8,
    /// Minute.
    pub minute: u8,
    /// Second.
    pub second: u8,
    /// Minutes east of UTC.
    pub offset: i16,
}

impl fmt::Display for LocalTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.offset < 0 { '-' } else { '+' };
        let distance = self.offset.unsigned_abs();
        write!(
            f,
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}{sign}{:02}:{:02}",
            self.year,
            self.month,
            self.day,
            self.hour,
            self.minute,
            self.second,
            distance / 60,
            distance % 60
        )
    }
}

impl LocalTime {
    /// Reads what [`fmt::Display`] writes; anything else is `None`.
    pub fn parse(text: &str) -> Option<Self> {
        let number = |from: usize, to: usize| -> Option<u16> {
            let digits = text.get(from..to)?;
            let plain = digits.bytes().all(|b| b.is_ascii_digit());
            plain.then(|| digits.parse().ok()).flatten()
        };
        let small = |from: usize| number(from, from + 2).and_then(|n| u8::try_from(n).ok());
        let distance = i16::try_from(number(20, 22)? * 60 + number(23, 25)?).ok()?;
        let time = Self {
            year: number(0, 4)?,
            month: small(5)?,
            day: small(8)?,
            hour: small(11)?,
            minute: small(14)?,
            second: small(17)?,
            offset: if text.get(19..20)? == "-" {
                -distance
            } else {
                distance
            },
        };
        let in_range = (1..=12).contains(&time.month)
            && (1..=31).contains(&time.day)
            && time.hour < 24
            && time.minute < 60
            && time.second < 61
            && distance <= 14 * 60;
        // Written again it must be the same text: this checks every separator.
        (in_range && time.to_string() == text).then_some(time)
    }

    /// Date and time as people read them.
    pub fn short(&self) -> String {
        format!(
            "{:02}/{:02}/{:04} {:02}:{:02}",
            self.day, self.month, self.year, self.hour, self.minute
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_is_read_back_and_nothing_else_is() {
        for (offset, text) in [
            (420, "2026-12-25T09:05:07+07:00"),
            (-210, "2026-12-25T09:05:07-03:30"),
            (0, "2026-12-25T09:05:07+00:00"),
        ] {
            let time = LocalTime {
                year: 2026,
                month: 12,
                day: 25,
                hour: 9,
                minute: 5,
                second: 7,
                offset,
            };
            assert_eq!(time.to_string(), text);
            assert_eq!(LocalTime::parse(text), Some(time));
            assert_eq!(time.short(), "25/12/2026 09:05");
        }
        for bad in [
            "",
            "2026-12-25",
            "2026-13-25T09:05:07+07:00",
            "2026-12-25 09:05:07+07:00",
            "2026-12-25T09:05:07-00:00",
            "2026-12-25T09:05:07+07:00 ",
            "2026-12-25T+9:05:07+07:00",
            "2026-12-25T09:05:07+99:00",
            "20đ6-12-25T09:05:07+07:00",
        ] {
            assert_eq!(LocalTime::parse(bad), None, "{bad}");
        }
    }
}
