//! The calendar of a month in the widget: every day with its lunar date. Nothing is stored.

use std::fmt;

use lunar_calendar::{LunarDate, SolarDate, days_in_month, days_in_solar_month, lunar_date};

use super::clock::{ClockTime, long_date, lunar_day, month_title};
use super::text::{TextKey, text};
use crate::domain::language::UiLanguage;

/// Days of a week.
pub const WEEK: usize = 7;
/// Most days on the page: a month can touch six weeks.
pub const MOST_DAYS: usize = 6 * WEEK;

/// What the user did. The window brings the time: the state has no clock.
#[derive(Clone, PartialEq, Eq)]
pub enum MonthInput {
    /// Asked for the calendar, or once more to close it.
    Open(ClockTime),
    /// Closed it.
    Close,
    /// Went some months on, or back.
    Step(i32),
    /// Chose the day in this place.
    Pick(usize),
    /// Went some days on, or back.
    Move(i32),
    /// Asked for today.
    Today(ClockTime),
    /// Did nothing, but midnight has passed.
    NewDay(ClockTime),
}

impl fmt::Debug for MonthInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Without the date.
        f.write_str(match self {
            Self::Open(_) => "Open",
            Self::Close => "Close",
            Self::Step(_) => "Step",
            Self::Pick(_) => "Pick",
            Self::Move(_) => "Move",
            Self::Today(_) => "Today",
            Self::NewDay(_) => "NewDay",
        })
    }
}

/// A day on the page.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools, reason = "independent facts of a day")]
pub struct DayView {
    /// Day of the month.
    pub solar: u8,
    /// Day of the lunar month; with the month where one begins.
    pub lunar: String,
    /// Both dates in words, for screen readers.
    pub name: String,
    /// It belongs to the month shown, not to the one before or after.
    pub in_month: bool,
    /// Today.
    pub is_today: bool,
    /// Sunday.
    pub is_sunday: bool,
    /// The first or the fifteenth of a lunar month.
    pub is_marked: bool,
}

/// Fixed labels, access keys included.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonthLabels {
    /// Name of the page.
    pub page: &'static str,
    /// Back to the shortcuts.
    pub back: &'static str,
    /// The month before.
    pub earlier: &'static str,
    /// The month after.
    pub later: &'static str,
    /// Back to today.
    pub today: &'static str,
    /// Monday to Sunday.
    pub weekdays: [&'static str; WEEK],
}

/// The page as shown.
#[derive(Clone, PartialEq, Eq)]
pub struct MonthView {
    /// Labels.
    pub labels: MonthLabels,
    /// Month and year.
    pub title: String,
    /// Whole weeks from a Monday on; `None`: outside the range of the calendar.
    pub days: Vec<Option<DayView>>,
    /// Place of the chosen day.
    pub selected: usize,
    /// Whether there is a month before.
    pub has_earlier: bool,
    /// Whether there is a month after.
    pub has_later: bool,
    /// The chosen day: name and value of the solar date, then of the lunar one.
    pub details: [(String, String); 2],
}

impl fmt::Debug for MonthView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Without the date.
        f.write_str("MonthView")
    }
}

/// State of the page (`MonthPage` of the domain model): the month shown is the one of the
/// chosen day.
pub(crate) struct MonthPage {
    selected: SolarDate,
    today: SolarDate,
}

impl MonthPage {
    /// The month of `day`, or of today. `None` when neither is in the calendar.
    pub(crate) fn new(time: &ClockTime, day: Option<SolarDate>) -> Option<Self> {
        let today = time.date()?;
        let selected = day.unwrap_or(today);
        lunar_date(selected).map(|_| Self { selected, today })
    }

    /// The chosen day.
    pub(crate) fn day(&self) -> SolarDate {
        self.selected
    }

    /// The user did something; opening and closing is up to the widget.
    pub(crate) fn used(&mut self, input: &MonthInput) {
        let wanted = match input {
            MonthInput::Open(_) | MonthInput::Close => None,
            MonthInput::Step(months) => self.months_on(*months),
            MonthInput::Pick(place) => {
                let place = i32::try_from(*place).ok().filter(|p| *p < 42);
                place.map(|p| self.first_place().plus(p))
            }
            MonthInput::Move(days) => Some(self.selected.plus(*days)),
            MonthInput::Today(time) => {
                self.today = time.date().unwrap_or(self.today);
                Some(self.today)
            }
            MonthInput::NewDay(time) => {
                self.today = time.date().unwrap_or(self.today);
                None
            }
        };
        if let Some(day) = wanted.filter(|d| lunar_date(*d).is_some()) {
            self.selected = day;
        }
    }

    /// The same day some months later, or the last one of a shorter month.
    fn months_on(&self, months: i32) -> Option<SolarDate> {
        let count = self.selected.year() * 12 + i32::from(self.selected.month()) - 1 + months;
        let (year, month) = (count.div_euclid(12), count.rem_euclid(12) + 1);
        let month = u8::try_from(month).ok()?;
        let day = self.selected.day().min(days_in_solar_month(year, month)?);
        SolarDate::new(year, month, day)
    }

    fn first_day(&self) -> SolarDate {
        self.selected.plus(1 - i32::from(self.selected.day()))
    }

    /// Days of the week before the first day of the month.
    fn days_before(&self) -> usize {
        // Weeks begin on Monday; Sunday is 0.
        usize::from(self.first_day().weekday() + 6) % WEEK
    }

    /// The Monday the page begins with.
    fn first_place(&self) -> SolarDate {
        let before = i32::try_from(self.days_before()).unwrap_or_default();
        self.first_day().plus(-before)
    }

    pub(crate) fn view(&self, language: UiLanguage) -> MonthView {
        let t = |key| text(key, language);
        let (year, month) = (self.selected.year(), self.selected.month());
        let length = days_in_solar_month(year, month).unwrap_or_default();
        let places = (self.days_before() + usize::from(length)).next_multiple_of(WEEK);
        let first = self.first_place();
        let days = (0..).take(places).map(|p| {
            let day = first.plus(p);
            let lunar = lunar_date(day)?;
            let begins = lunar.day == 1 || day.day() == 1;
            Some(DayView {
                solar: day.day(),
                lunar: match (begins, lunar.is_leap, language) {
                    (false, ..) => lunar.day.to_string(),
                    (true, false, _) => format!("{}/{}", lunar.day, lunar.month),
                    // As printed calendars do: there is no room for the word.
                    (true, true, UiLanguage::Vietnamese) => {
                        format!("{}/{}N", lunar.day, lunar.month)
                    }
                    (true, true, UiLanguage::English) => format!("{}/{}L", lunar.day, lunar.month),
                },
                name: {
                    let word = t(TextKey::DatesLunar);
                    let (solar, lunar) = (long_date(day, language), lunar_day(lunar, language));
                    format!("{solar}, {word} {lunar}")
                },
                in_month: day.month() == month,
                is_today: day == self.today,
                is_sunday: day.weekday() == 0,
                is_marked: lunar.day == 1 || lunar.day == 15,
            })
        });
        let is_there = |months| {
            let day = self.months_on(months);
            day.and_then(lunar_date).is_some()
        };
        let details = lunar_date(self.selected).map(|lunar| self.details(lunar, language));
        MonthView {
            labels: MonthLabels {
                page: t(TextKey::MonthPage),
                back: t(TextKey::PageBack),
                earlier: t(TextKey::MonthEarlier),
                later: t(TextKey::MonthLater),
                today: t(TextKey::PageToday),
                weekdays: match language {
                    UiLanguage::Vietnamese => ["T2", "T3", "T4", "T5", "T6", "T7", "CN"],
                    UiLanguage::English => ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"],
                },
            },
            title: month_title(year, month, language),
            days: days.collect(),
            selected: self.days_before() + usize::from(self.selected.day()) - 1,
            has_earlier: is_there(-1),
            has_later: is_there(1),
            details: details.unwrap_or_default(),
        }
    }

    fn details(&self, lunar: LunarDate, language: UiLanguage) -> [(String, String); 2] {
        let mut solar = text(TextKey::DatesSolar, language).to_owned();
        if self.selected == self.today {
            solar.push_str(match language {
                UiLanguage::Vietnamese => " · hôm nay",
                UiLanguage::English => " · today",
            });
        }
        let name = text(TextKey::DatesLunar, language);
        let days = days_in_month(lunar.year, lunar.month, lunar.is_leap).unwrap_or_default();
        let (date, year) = (lunar_day(lunar, language), lunar.year_name());
        let lunar = match language {
            UiLanguage::Vietnamese => (
                format!("{name} · tháng {days} ngày"),
                format!("{date} năm {year}"),
            ),
            UiLanguage::English => (
                format!("{name} · month of {days} days"),
                format!("{date}, {year}"),
            ),
        };
        [(solar, long_date(self.selected, language)), lunar]
    }
}
