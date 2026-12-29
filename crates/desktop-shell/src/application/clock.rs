//! The first line of the widget: time, date and lunar date of this computer.

use lunar_calendar::{LunarDate, SolarDate, lunar_date};

use crate::domain::language::UiLanguage;

/// Milliseconds of a minute.
const MINUTE_MS: u32 = 60_000;

/// What the clock of this computer shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockTime {
    /// Year.
    pub year: i32,
    /// 1 to 12.
    pub month: u8,
    /// 1 to 31.
    pub day: u8,
    /// 0 (Sunday) to 6.
    pub weekday: u8,
    /// 0 to 23.
    pub hour: u8,
    /// 0 to 59.
    pub minute: u8,
    /// Second.
    pub second: u8,
    /// Millisecond.
    pub millisecond: u16,
}

impl ClockTime {
    /// Its day; `None` when there is no such day.
    pub fn date(&self) -> Option<SolarDate> {
        SolarDate::new(self.year, self.month, self.day)
    }
}

/// The time and the dates, in the pieces the widget shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockWords {
    /// "09:46".
    pub time: String,
    /// Weekday and date without the year: "T3, 29/12".
    pub date: String,
    /// The date alone, for a line with little room.
    pub day: String,
    /// Lunar date with its year; `None` outside the range of the calendar.
    pub lunar: Option<String>,
    /// Lunar date without its year.
    pub lunar_day: Option<String>,
}

/// The pieces for `time`.
pub fn clock_words(time: &ClockTime, language: UiLanguage) -> ClockWords {
    let lunar = time.date().and_then(lunar_date);
    let day = match language {
        UiLanguage::Vietnamese => format!("{:02}/{:02}", time.day, time.month),
        UiLanguage::English => {
            let month = name(MONTHS, time.month.saturating_sub(1));
            format!("{} {month}", time.day)
        }
    };
    // Sunday is 0 there, and the last one here.
    let weekday = name(short_weekdays(language), (time.weekday + 6) % 7);
    let lunar_day = lunar.map(|d| format!("{} {}", lunar_word(language), lunar_day(d, language)));
    ClockWords {
        time: format!("{:02}:{:02}", time.hour, time.minute),
        date: format!("{weekday}, {day}"),
        day,
        lunar: lunar
            .zip(lunar_day.as_ref())
            .map(|(date, day)| format!("{day} · {}", date.year_name())),
        lunar_day,
    }
}

/// All of it in one line, for screen readers.
pub fn clock_line(time: &ClockTime, language: UiLanguage) -> String {
    let words = clock_words(time, language);
    let lunar = words.lunar.map(|l| format!(" · {}", l.replace(" · ", " ")));
    format!(
        "{} · {}{}",
        words.time,
        date_words(time.weekday, (time.year, time.month, time.day), language),
        lunar.unwrap_or_default()
    )
}

/// Weekday and date of a day.
pub(crate) fn long_date(day: SolarDate, language: UiLanguage) -> String {
    date_words(
        day.weekday(),
        (day.year(), day.month(), day.day()),
        language,
    )
}

/// Weekday of a day.
pub(crate) fn weekday_name(day: SolarDate, language: UiLanguage) -> &'static str {
    name(weekdays(language), day.weekday())
}

/// "Tháng 12 năm 2026".
pub(crate) fn month_title(year: i32, month: u8, language: UiLanguage) -> String {
    match language {
        UiLanguage::Vietnamese => format!("Tháng {month} năm {year}"),
        UiLanguage::English => format!("{} {year}", name(MONTHS, month.saturating_sub(1))),
    }
}

/// Day and month of a lunar date; a leap month is always named.
pub(crate) fn lunar_day(date: LunarDate, language: UiLanguage) -> String {
    let leap = match (date.is_leap, language) {
        (false, _) => "",
        (true, UiLanguage::Vietnamese) => " nhuận",
        (true, UiLanguage::English) => " (leap)",
    };
    format!("{}/{}{leap}", date.day, date.month)
}

fn lunar_word(language: UiLanguage) -> &'static str {
    match language {
        UiLanguage::Vietnamese => "Âm lịch",
        UiLanguage::English => "Lunar",
    }
}

fn date_words(weekday: u8, (year, month, day): (i32, u8, u8), language: UiLanguage) -> String {
    let weekday = name(weekdays(language), weekday);
    match language {
        UiLanguage::Vietnamese => format!("{weekday}, {day:02}/{month:02}/{year}"),
        UiLanguage::English => {
            // Not 12/28 or 28/12: readers of English differ about the order.
            let month = name(MONTHS, month.saturating_sub(1));
            format!("{weekday}, {day} {month} {year}")
        }
    }
}

/// How long the line for `time` stays right: 1 to 60,000 milliseconds.
pub fn ms_to_next_minute(time: &ClockTime) -> u32 {
    let gone = u32::from(time.second) * 1000 + u32::from(time.millisecond);
    MINUTE_MS - gone % MINUTE_MS
}

/// Weekdays in a line with little room, from Monday on.
fn short_weekdays(language: UiLanguage) -> [&'static str; 7] {
    match language {
        UiLanguage::Vietnamese => ["T2", "T3", "T4", "T5", "T6", "T7", "CN"],
        UiLanguage::English => ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
    }
}

fn weekdays(language: UiLanguage) -> [&'static str; 7] {
    match language {
        UiLanguage::Vietnamese => [
            "Chủ Nhật",
            "Thứ Hai",
            "Thứ Ba",
            "Thứ Tư",
            "Thứ Năm",
            "Thứ Sáu",
            "Thứ Bảy",
        ],
        UiLanguage::English => [
            "Sunday",
            "Monday",
            "Tuesday",
            "Wednesday",
            "Thursday",
            "Friday",
            "Saturday",
        ],
    }
}

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

fn name<const N: usize>(names: [&'static str; N], index: u8) -> &'static str {
    names.get(usize::from(index)).copied().unwrap_or_default()
}
