//! Finding the lunar date of a day, and the way back, in the widget: two rows, and what the
//! user types into one decides the other. Nothing of it is stored.

use std::fmt;

use lunar_calendar::{
    LunarDate, SolarDate, days_in_month, days_in_solar_month, leap_month, lunar_date, solar_date,
};

use super::clock::{ClockTime, long_date, lunar_day, weekday_name};
use super::text::{TextKey, text};
use crate::domain::language::UiLanguage;

/// One of the two rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateRow {
    /// The day.
    Solar,
    /// The lunar date.
    Lunar,
}

/// One of the boxes of a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DatePart {
    /// Day.
    Day,
    /// Month.
    Month,
    /// Year.
    Year,
}

/// What the user did. The window brings the time: the state has no clock.
#[derive(Clone, PartialEq, Eq)]
pub enum DateInput {
    /// Asked for this page, or once more to close it.
    Open(ClockTime),
    /// Closed it.
    Close,
    /// Typed into a box; its whole text.
    Typed(DateRow, DatePart, String),
    /// Chose the leap month or the regular one.
    Leap(bool),
    /// Asked for today.
    Today(ClockTime),
}

impl fmt::Debug for DateInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Without the date.
        f.write_str(match self {
            Self::Open(_) => "Open",
            Self::Close => "Close",
            Self::Typed(..) => "Typed",
            Self::Leap(_) => "Leap",
            Self::Today(_) => "Today",
        })
    }
}

/// The choice of the leap month.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeapChoice {
    /// Whether the year has the month twice.
    pub enabled: bool,
    /// Whether the leap month is meant.
    pub on: bool,
}

/// What came out.
#[derive(Clone, PartialEq, Eq)]
pub enum DateAnswer {
    /// Both dates in full, and what else there is to know.
    Found([String; 2]),
    /// Why there is none.
    Missing(String),
}

impl DateAnswer {
    /// Its lines, for the window and for screen readers.
    pub fn lines(&self) -> String {
        match self {
            Self::Found(lines) => lines.join("\n"),
            Self::Missing(why) => why.clone(),
        }
    }
}

/// A row as shown.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct RowView {
    /// Day, month and year in the boxes.
    pub fields: [String; 3],
    /// Changes when OKey and not the user wrote into the boxes: only then the window touches
    /// them.
    pub filled: u32,
}

/// The page as shown.
#[derive(Clone, PartialEq, Eq)]
pub struct DateView {
    /// Labels.
    pub labels: DateLabels,
    /// The day.
    pub solar: RowView,
    /// The lunar date.
    pub lunar: RowView,
    /// Weekday, empty while there is no day.
    pub weekday: &'static str,
    /// The leap month.
    pub leap: LeapChoice,
    /// The answer.
    pub answer: DateAnswer,
}

impl fmt::Debug for DateView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Without the date.
        f.write_str("DateView")
    }
}

/// Fixed labels, access keys included.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DateLabels {
    /// Name of the page.
    pub title: &'static str,
    /// Back to the shortcuts.
    pub back: &'static str,
    /// To the calendar.
    pub month: &'static str,
    /// Back to today.
    pub today: &'static str,
    /// Names of the rows: day and lunar date.
    pub rows: [&'static str; 2],
    /// Names of the boxes for screen readers, row by row.
    pub parts: [[&'static str; 3]; 2],
    /// The leap month.
    pub leap: &'static str,
    /// How it works.
    pub hint: &'static str,
}

impl DateLabels {
    fn new(language: UiLanguage) -> Self {
        let t = |key| text(key, language);
        Self {
            title: t(TextKey::DatesTitle),
            back: t(TextKey::PageBack),
            month: t(TextKey::DatesMonthPage),
            today: t(TextKey::PageToday),
            rows: [t(TextKey::DatesSolar), t(TextKey::DatesLunar)],
            parts: [
                [
                    t(TextKey::DatesSolarDay),
                    t(TextKey::DatesSolarMonth),
                    t(TextKey::DatesSolarYear),
                ],
                [
                    t(TextKey::DatesLunarDay),
                    t(TextKey::DatesLunarMonth),
                    t(TextKey::DatesLunarYear),
                ],
            ],
            leap: t(TextKey::DatesLeap),
            hint: t(TextKey::DatesHint),
        }
    }
}

/// Text of a row while it is typed.
#[derive(Default)]
struct Row {
    fields: [String; 3],
    filled: u32,
}

impl Row {
    fn fill(&mut self, fields: [String; 3]) {
        if self.fields != fields {
            self.fields = fields;
            self.filled = self.filled.wrapping_add(1);
        }
    }

    /// Day, month and year; the year is `None` until it has four digits.
    fn numbers(&self) -> (Option<u8>, Option<u8>, Option<i32>) {
        let [day, month, year] = &self.fields;
        let year = Some(year).filter(|y| y.len() == 4);
        (
            day.parse().ok(),
            month.parse().ok(),
            year.and_then(|y| y.parse().ok()),
        )
    }

    fn view(&self) -> RowView {
        RowView {
            fields: self.fields.clone(),
            filled: self.filled,
        }
    }
}

/// The question while it is typed (`DateQuestion` of the domain model).
pub(crate) struct DateForm {
    solar: Row,
    lunar: Row,
    leap: bool,
    /// The row that decides: the one typed into last.
    leads: DateRow,
}

impl DateForm {
    /// Asks about a day.
    pub(crate) fn new(day: SolarDate) -> Self {
        let mut form = Self {
            solar: Row::default(),
            lunar: Row::default(),
            leap: false,
            leads: DateRow::Solar,
        };
        form.ask_about(day);
        form
    }

    /// The user did something; opening and closing is up to the widget.
    pub(crate) fn used(&mut self, input: DateInput) {
        match input {
            DateInput::Open(_) | DateInput::Close => {}
            DateInput::Typed(row, part, text) => self.typed(row, part, text),
            DateInput::Leap(on) => {
                self.leap = on;
                self.leads = DateRow::Lunar;
                self.follow();
            }
            DateInput::Today(time) => {
                if let Some(day) = time.date() {
                    self.ask_about(day);
                }
            }
        }
    }

    fn typed(&mut self, row: DateRow, part: DatePart, text: String) {
        let (index, longest) = match part {
            DatePart::Day => (0, 2),
            DatePart::Month => (1, 2),
            DatePart::Year => (2, 4),
        };
        let is_number = text.chars().all(|c| c.is_ascii_digit());
        // Pasting can bring anything: then nothing was typed yet.
        let text = if is_number && text.len() <= longest {
            text
        } else {
            String::new()
        };
        let fields = match row {
            DateRow::Solar => &mut self.solar.fields,
            DateRow::Lunar => &mut self.lunar.fields,
        };
        let Some(field) = fields.get_mut(index).filter(|f| **f != text) else {
            // The window reports its own writing, too.
            return;
        };
        *field = text;
        if row == DateRow::Lunar && part != DatePart::Day {
            // The leap month was chosen for the month that was there.
            self.leap = false;
        }
        self.leads = row;
        self.follow();
    }

    fn ask_about(&mut self, day: SolarDate) {
        self.leads = DateRow::Solar;
        self.solar.fill(solar_fields(day));
        self.follow();
    }

    /// Writes into the row that does not decide.
    fn follow(&mut self) {
        let found = self.found();
        match (self.leads, found) {
            (DateRow::Solar, Ok((_, lunar))) => {
                self.leap = lunar.is_leap;
                self.lunar.fill([
                    lunar.day.to_string(),
                    lunar.month.to_string(),
                    lunar.year.to_string(),
                ]);
            }
            (DateRow::Lunar, Ok((day, _))) => self.solar.fill(solar_fields(day)),
            // Nothing there that could be taken for the answer.
            (DateRow::Solar, Err(_)) => self.lunar.fill(Default::default()),
            (DateRow::Lunar, Err(_)) => self.solar.fill(Default::default()),
        }
    }

    /// The day in both calendars.
    pub(crate) fn day(&self) -> Option<SolarDate> {
        self.found().ok().map(|(day, _)| day)
    }

    fn leap_choice(&self) -> LeapChoice {
        let (_, month, year) = self.lunar.numbers();
        let enabled = month.is_some() && year.and_then(leap_month) == month;
        LeapChoice {
            enabled,
            on: enabled && self.leap,
        }
    }

    fn found(&self) -> Result<(SolarDate, LunarDate), Problem> {
        let row = match self.leads {
            DateRow::Solar => &self.solar,
            DateRow::Lunar => &self.lunar,
        };
        let (Some(day), Some(month), Some(year)) = row.numbers() else {
            return Err(Problem::Incomplete);
        };
        if !(1..=12).contains(&month) {
            return Err(Problem::Month);
        }
        if day == 0 {
            return Err(Problem::DayZero);
        }
        let is_leap = self.leads == DateRow::Lunar && self.leap_choice().on;
        let days = match self.leads {
            DateRow::Solar => days_in_solar_month(year, month),
            DateRow::Lunar => days_in_month(year, month, is_leap),
        };
        let days = days.ok_or(Problem::Range)?;
        if day > days {
            return Err(Problem::Day {
                month,
                is_leap,
                year,
                days,
            });
        }
        let day = match self.leads {
            DateRow::Solar => SolarDate::new(year, month, day),
            DateRow::Lunar => solar_date(LunarDate {
                day,
                month,
                is_leap,
                year,
            }),
        };
        let day = day.ok_or(Problem::Range)?;
        Ok((day, lunar_date(day).ok_or(Problem::Range)?))
    }

    pub(crate) fn view(&self, language: UiLanguage) -> DateView {
        let found = self.found();
        DateView {
            labels: DateLabels::new(language),
            solar: self.solar.view(),
            lunar: self.lunar.view(),
            weekday: match &found {
                Ok((day, _)) => weekday_name(*day, language),
                Err(_) => "",
            },
            leap: self.leap_choice(),
            answer: match found {
                Ok((day, lunar)) => DateAnswer::Found([
                    both_dates(day, lunar, language),
                    about_the_month(lunar, language),
                ]),
                Err(problem) => DateAnswer::Missing(problem.told(self.leads, language)),
            },
        }
    }
}

fn solar_fields(day: SolarDate) -> [String; 3] {
    [
        day.day().to_string(),
        day.month().to_string(),
        day.year().to_string(),
    ]
}

/// Why there is no answer.
enum Problem {
    Incomplete,
    Month,
    DayZero,
    Day {
        month: u8,
        is_leap: bool,
        year: i32,
        days: u8,
    },
    Range,
}

impl Problem {
    fn told(&self, row: DateRow, language: UiLanguage) -> String {
        let key = match self {
            Self::Incomplete => TextKey::DatesIncomplete,
            Self::Month => TextKey::DatesWrongMonth,
            Self::DayZero => TextKey::DatesDayZero,
            Self::Range => TextKey::DatesRange,
            Self::Day {
                month,
                is_leap,
                year,
                days,
            } => {
                let lunar = lunar_month(*month, *is_leap, language);
                return match (language, row) {
                    (UiLanguage::Vietnamese, DateRow::Solar) => {
                        format!("Tháng {month}/{year} chỉ có {days} ngày.")
                    }
                    (UiLanguage::Vietnamese, DateRow::Lunar) => {
                        format!("{lunar} năm {year} chỉ có {days} ngày.")
                    }
                    (UiLanguage::English, DateRow::Solar) => {
                        format!("Month {month} of {year} has only {days} days.")
                    }
                    (UiLanguage::English, DateRow::Lunar) => {
                        format!("{lunar} of {year} has only {days} days.")
                    }
                };
            }
        };
        text(key, language).to_owned()
    }
}

/// "Thứ Ba, 29/12/2026 · 21/11 năm Bính Ngọ".
pub(crate) fn both_dates(day: SolarDate, lunar: LunarDate, language: UiLanguage) -> String {
    let (solar, date) = (long_date(day, language), lunar_day(lunar, language));
    let year = lunar.year_name();
    match language {
        UiLanguage::Vietnamese => format!("{solar} · {date} năm {year}"),
        UiLanguage::English => format!("{solar} · Lunar {date}, {year}"),
    }
}

/// "Tháng 6 nhuận âm lịch".
fn lunar_month(month: u8, is_leap: bool, language: UiLanguage) -> String {
    match (language, is_leap) {
        (UiLanguage::Vietnamese, false) => format!("Tháng {month} âm lịch"),
        (UiLanguage::Vietnamese, true) => format!("Tháng {month} nhuận âm lịch"),
        (UiLanguage::English, false) => format!("Lunar month {month}"),
        (UiLanguage::English, true) => format!("Lunar month {month} (leap)"),
    }
}

/// "Tháng 11 âm lịch có 30 ngày".
pub(crate) fn month_length(date: LunarDate, language: UiLanguage) -> String {
    let name = lunar_month(date.month, date.is_leap, language);
    let days = days_in_month(date.year, date.month, date.is_leap).unwrap_or_default();
    match language {
        UiLanguage::Vietnamese => format!("{name} có {days} ngày"),
        UiLanguage::English => format!("{name} has {days} days"),
    }
}

/// Length of the month; when the year has it twice, the same day of the other one instead:
/// people often do not know that there are two.
fn about_the_month(date: LunarDate, language: UiLanguage) -> String {
    let LunarDate {
        day, month, year, ..
    } = date;
    if leap_month(year) != Some(month) {
        return month_length(date, language);
    }
    let is_leap = !date.is_leap;
    let vietnamese = language == UiLanguage::Vietnamese;
    let Some(other) = solar_date(LunarDate { is_leap, ..date }) else {
        let name = lunar_month(month, is_leap, language);
        let days = days_in_month(year, month, is_leap).unwrap_or_default();
        return if vietnamese {
            format!("{name} chỉ có {days} ngày")
        } else {
            format!("{name} has only {days} days")
        };
    };
    let other = long_date(other, language);
    match (vietnamese, is_leap) {
        (true, true) => format!("{day}/{month} nhuận là {other}"),
        (true, false) => format!("{day}/{month} thường là {other}"),
        (false, true) => format!("{day}/{month} (leap) is {other}"),
        (false, false) => format!("{day}/{month} (regular) is {other}"),
    }
}
