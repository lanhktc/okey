//! # lunar-calendar
//!
//! The lunar date in Vietnam of a day from 1968 to 2100 and the way back, from a table made
//! during development (`examples/make_table.rs`).
//!
//! - No I/O, no clock: the caller says which day it asks about.
//! - Months begin on the day of the new moon at UTC+7, so some days
//!   differ from the Chinese calendar. That is the rule in Vietnam since 1 January 1968.
//! - Outside the range the answer is "none", never a guess.
//!
//! ```
//! use lunar_calendar::{SolarDate, lunar_date};
//!
//! let day = SolarDate::new(2026, 12, 28).unwrap();
//! let lunar = lunar_date(day).unwrap();
//! assert_eq!((lunar.day, lunar.month, lunar.is_leap), (20, 11, false));
//! assert_eq!(lunar.year_name().to_string(), "Bính Ngọ");
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod convert;
mod names;
mod table;

pub use convert::{
    LunarDate, SolarDate, days_in_month, days_in_solar_month, leap_month, lunar_date, solar_date,
};
pub use names::YearName;
