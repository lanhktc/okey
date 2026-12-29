//! Names of the lunar years.

use std::fmt;

const STEMS: [&str; 10] = [
    "Giáp", "Ất", "Bính", "Đinh", "Mậu", "Kỷ", "Canh", "Tân", "Nhâm", "Quý",
];
const BRANCHES: [&str; 12] = [
    "Tý", "Sửu", "Dần", "Mão", "Thìn", "Tỵ", "Ngọ", "Mùi", "Thân", "Dậu", "Tuất", "Hợi",
];

/// Name of a lunar year, one of 60: "Bính Ngọ".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct YearName {
    stem: &'static str,
    branch: &'static str,
}

impl YearName {
    /// Name of the lunar year `year`.
    pub fn of(year: i32) -> Self {
        // The year 4 was Giáp Tý.
        Self {
            stem: pick(&STEMS, year - 4),
            branch: pick(&BRANCHES, year - 4),
        }
    }
}

/// The names repeat for ever, in both directions.
fn pick<const N: usize>(names: &[&'static str; N], number: i32) -> &'static str {
    let number = usize::try_from(number.rem_euclid(N as i32)).unwrap_or_default();
    names.get(number).copied().unwrap_or_default()
}

impl fmt::Display for YearName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.stem, self.branch)
    }
}
