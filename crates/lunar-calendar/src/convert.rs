//! From a Gregorian day to the lunar date, by adding up the months of the table.

use super::names::YearName;
use super::table::{FIRST_YEAR, YEARS};

/// A day of the Gregorian calendar that exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SolarDate {
    year: i32,
    /// Days since 1 January of the year.
    in_year: i32,
}

/// Last year of the table that is answered for.
const LAST_YEAR: i32 = 2100;

impl SolarDate {
    /// `None` when there is no such day.
    pub fn new(year: i32, month: u8, day: u8) -> Option<Self> {
        let length = days_in_solar_month(year, month)?;
        let before = lengths(year).into_iter().take(usize::from(month) - 1);
        (1..=length).contains(&day).then(|| Self {
            year,
            in_year: before.map(i32::from).sum::<i32>() + i32::from(day) - 1,
        })
    }

    /// Year.
    pub fn year(self) -> i32 {
        self.year
    }

    /// 1 to 12.
    pub fn month(self) -> u8 {
        self.month_and_day().0
    }

    /// 1 to 31.
    pub fn day(self) -> u8 {
        self.month_and_day().1
    }

    /// 0 (Sunday) to 6.
    pub fn weekday(self) -> u8 {
        // 1 January of the year 1 was a Monday.
        let years = self.year - 1;
        let leap_days = years.div_euclid(4) - years.div_euclid(100) + years.div_euclid(400);
        let days = years * 365 + leap_days + self.in_year + 1;
        u8::try_from(days.rem_euclid(7)).unwrap_or_default()
    }

    /// The day `days` later, or earlier when negative; meant for a few months at most.
    pub fn plus(self, days: i32) -> Self {
        let Self { mut year, in_year } = self;
        let mut in_year = in_year.saturating_add(days);
        while in_year < 0 {
            year -= 1;
            in_year += 365 + leap_day(year);
        }
        while in_year >= 365 + leap_day(year) {
            in_year -= 365 + leap_day(year);
            year += 1;
        }
        Self { year, in_year }
    }

    fn month_and_day(self) -> (u8, u8) {
        let mut left = self.in_year;
        for (month, length) in (1..).zip(lengths(self.year)) {
            if left < i32::from(length) {
                return (month, u8::try_from(left + 1).unwrap_or_default());
            }
            left -= i32::from(length);
        }
        // Not reached: the day is in its year.
        (12, 31)
    }

    /// Whether the calendar answers for this day.
    fn is_in_range(self) -> bool {
        (FIRST_YEAR + 1..=LAST_YEAR).contains(&self.year)
    }
}

fn lengths(year: i32) -> [u8; 12] {
    let february = 28 + u8::from(leap_day(year) == 1);
    [31, february, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
}

/// Days of a month of the Gregorian calendar; `None` when there is no such month.
pub fn days_in_solar_month(year: i32, month: u8) -> Option<u8> {
    let index = usize::from(month).checked_sub(1)?;
    lengths(year).get(index).copied()
}

/// 1 in a year with a 29 February.
fn leap_day(year: i32) -> i32 {
    i32::from(year % 4 == 0 && (year % 100 != 0 || year % 400 == 0))
}

/// A day of the lunar calendar of Vietnam.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LunarDate {
    /// 1 to 30.
    pub day: u8,
    /// 1 to 12; a leap month has the number of the month before it.
    pub month: u8,
    /// Whether this is the leap month.
    pub is_leap: bool,
    /// Lunar year: it changes on the first day of the first month, not on 1 January.
    pub year: i32,
}

impl LunarDate {
    /// Name of the year.
    pub fn year_name(&self) -> YearName {
        YearName::of(self.year)
    }
}

/// The lunar date of a day from 1 January 1968 to 31 December 2100; `None` outside.
pub fn lunar_date(date: SolarDate) -> Option<LunarDate> {
    if !date.is_in_range() {
        return None;
    }
    // Before the new year of this Gregorian year, the day belongs to the lunar year before.
    in_lunar_year(date.year, date.in_year)
        .or_else(|| in_lunar_year(date.year - 1, date.in_year + 365 + leap_day(date.year - 1)))
}

/// The day of a lunar date. `None` when there is no such date (day 30 of a month of 29, a leap
/// month the year does not have) or the day is outside 1 January 1968 to 31 December 2100.
pub fn solar_date(date: LunarDate) -> Option<SolarDate> {
    let year = LunarYear::of(date.year)?;
    let mut in_year = year.first_day;
    for month in year.months() {
        if (month.number, month.is_leap) == (date.month, date.is_leap) {
            if !(1..=month.length).contains(&date.day) {
                return None;
            }
            in_year += i32::from(date.day) - 1;
            let length = 365 + leap_day(date.year);
            let day = if in_year < length {
                SolarDate {
                    year: date.year,
                    in_year,
                }
            } else {
                SolarDate {
                    year: date.year + 1,
                    in_year: in_year - length,
                }
            };
            return Some(day).filter(|d| d.is_in_range());
        }
        in_year += i32::from(month.length);
    }
    None
}

/// The month of the lunar year `year` that comes twice, or `None`.
pub fn leap_month(year: i32) -> Option<u8> {
    LunarYear::of(year)?.leap
}

/// 29 or 30; `None` when the year has no such month.
pub fn days_in_month(year: i32, month: u8, is_leap: bool) -> Option<u8> {
    let mut months = LunarYear::of(year)?.months();
    let found = months.find(|m| (m.number, m.is_leap) == (month, is_leap));
    found.map(|m| m.length)
}

/// The lunar date in the lunar year `year`, `in_year` days after 1 January of the Gregorian
/// year of the same number.
fn in_lunar_year(year: i32, in_year: i32) -> Option<LunarDate> {
    let lunar = LunarYear::of(year)?;
    let mut left = in_year - lunar.first_day;
    if left < 0 {
        return None;
    }
    for month in lunar.months() {
        if left < i32::from(month.length) {
            return Some(LunarDate {
                day: u8::try_from(left + 1).ok()?,
                month: month.number,
                is_leap: month.is_leap,
                year,
            });
        }
        left -= i32::from(month.length);
    }
    None
}

/// One year of the table, whose layout is described there.
struct LunarYear {
    packed: u32,
    /// Days from 1 January to its first day.
    first_day: i32,
    leap: Option<u8>,
}

struct LunarMonth {
    number: u8,
    is_leap: bool,
    length: u8,
}

impl LunarYear {
    fn of(year: i32) -> Option<Self> {
        let packed = *YEARS.get(usize::try_from(year - FIRST_YEAR).ok()?)?;
        let leap = field(packed, 13, 0xF);
        Some(Self {
            packed,
            // Counted from 21 January, the earliest new year.
            first_day: 20 + i32::from(field(packed, 17, 0x3F)),
            leap: (leap != 0).then_some(leap),
        })
    }

    /// Its months in order.
    fn months(&self) -> impl Iterator<Item = LunarMonth> + use<> {
        let (packed, leap) = (self.packed, self.leap);
        (0..12 + u8::from(leap.is_some())).map(move |index| {
            // The leap month comes right after the month of the same number.
            let after_leap = leap.is_some_and(|leap| index >= leap);
            LunarMonth {
                number: index + 1 - u8::from(after_leap),
                is_leap: leap == Some(index),
                length: 29 + field(packed, u32::from(index), 1),
            }
        })
    }
}

/// Some bits of a year of the table.
fn field(packed: u32, from: u32, mask: u8) -> u8 {
    // At most six bits are kept.
    (packed >> from) as u8 & mask
}
