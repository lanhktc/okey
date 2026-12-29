//! Computes the lunar years of `src/table.rs`; run by a developer, never by OKey.
//!
//! ```text
//! cargo run -p lunar-calendar --example make_table              the table, for UTC+7
//! cargo run -p lunar-calendar --example make_table -- months 8  every month, for UTC+8
//! cargo run -p lunar-calendar --example make_table -- close 7   what happens close to midnight
//! cargo run -p lunar-calendar --example make_table -- sun       how good the short method is
//! cargo run -p lunar-calendar --example make_table -- months 7 20   the same with 8 of the 12
//!                                                                 major terms 20 minutes late
//! ```
//!
//! Source: Jean Meeus, "Astronomical Algorithms", 2nd edition: chapter 25 (longitude of the
//! sun), chapter 27 (solstices), chapter 49 (new moons). The difference between dynamical and
//! universal time follows the polynomials of Espenak and Meeus (NASA). Rules of the calendar:
//! the winter solstice lies in the eleventh month. No code of another calendar program was used or looked at.
#![allow(
    clippy::print_stdout,
    clippy::disallowed_macros,
    clippy::disallowed_methods,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "a tool for developers that prints its result and stops on a surprise"
)]

/// Years of the table: the lunar year 1967 is needed for January 1968.
const YEARS: std::ops::RangeInclusive<i32> = 1967..=2100;
/// What is closer to midnight than this is listed: the formulas and the prediction of the
/// rotation of the earth can be wrong by that much.
const CLOSE_MINUTES: f64 = 5.0;

fn sin(degrees: f64) -> f64 {
    degrees.rem_euclid(360.0).to_radians().sin()
}

fn cos(degrees: f64) -> f64 {
    degrees.rem_euclid(360.0).to_radians().cos()
}

/// Dynamical minus universal time in days, around the year `y`.
fn delta_t(y: f64) -> f64 {
    let t = y - 2000.0;
    let seconds = if y < 1986.0 {
        let t = y - 1975.0;
        45.45 + t * (1.067 + t * (-1.0 / 260.0 - t / 718.0))
    } else if y < 2005.0 {
        63.86
            + t * (0.3345
                + t * (-0.060_374 + t * (0.001_727_5 + t * (0.000_651_814 + t * 0.000_023_735_99))))
    } else if y < 2050.0 {
        62.92 + t * (0.322_17 + t * 0.005_589)
    } else {
        -20.0 + 32.0 * ((y - 1820.0) / 100.0).powi(2) - 0.5628 * (2150.0 - y)
    };
    seconds / 86_400.0
}

fn year_of(jd: f64) -> f64 {
    2000.0 + (jd - 2_451_545.0) / 365.25
}

/// New moon number `k` (0: 6 January 2000), Julian day in universal time. Chapter 49.
fn new_moon(k: f64) -> f64 {
    let t = k / 1236.85;
    let jde = 2_451_550.097_66
        + 29.530_588_861 * k
        + t * t * (0.000_154_37 + t * (-0.000_000_150 + t * 0.000_000_000_73));
    let e = 1.0 - t * (0.002_516 + t * 0.000_007_4);
    let sun = 2.5534 + 29.105_356_70 * k - t * t * (0.000_001_4 + t * 0.000_000_11);
    let moon = 201.5643
        + 385.816_935_28 * k
        + t * t * (0.010_758_2 + t * (0.000_012_38 - t * 0.000_000_058));
    let f = 160.7108 + 390.670_502_84 * k
        - t * t * (0.001_611_8 + t * (0.000_002_27 - t * 0.000_000_011));
    let node = 124.7746 - 1.563_755_88 * k + t * t * (0.002_067_2 + t * 0.000_002_15);
    let terms = [
        (-0.407_20, moon),
        (0.172_41 * e, sun),
        (0.016_08, 2.0 * moon),
        (0.010_39, 2.0 * f),
        (0.007_39 * e, moon - sun),
        (-0.005_14 * e, moon + sun),
        (0.002_08 * e * e, 2.0 * sun),
        (-0.001_11, moon - 2.0 * f),
        (-0.000_57, moon + 2.0 * f),
        (0.000_56 * e, 2.0 * moon + sun),
        (-0.000_42, 3.0 * moon),
        (0.000_42 * e, sun + 2.0 * f),
        (0.000_38 * e, sun - 2.0 * f),
        (-0.000_24 * e, 2.0 * moon - sun),
        (-0.000_17, node),
        (-0.000_07, moon + 2.0 * sun),
        (0.000_04, 2.0 * moon - 2.0 * f),
        (0.000_04, 3.0 * sun),
        (0.000_03, moon + sun - 2.0 * f),
        (0.000_03, 2.0 * moon + 2.0 * f),
        (-0.000_03, moon + sun + 2.0 * f),
        (0.000_03, moon - sun + 2.0 * f),
        (-0.000_02, moon - sun - 2.0 * f),
        (-0.000_02, 3.0 * moon + sun),
        (0.000_02, 4.0 * moon),
    ];
    let planets = [
        (325.0, 299.77 + 0.107_408 * k - 0.009_173 * t * t),
        (165.0, 251.88 + 0.016_321 * k),
        (164.0, 251.83 + 26.651_886 * k),
        (126.0, 349.42 + 36.412_478 * k),
        (110.0, 84.66 + 18.206_239 * k),
        (62.0, 141.74 + 53.303_771 * k),
        (60.0, 207.14 + 2.453_732 * k),
        (56.0, 154.84 + 7.306_860 * k),
        (47.0, 34.52 + 27.261_239 * k),
        (42.0, 207.19 + 0.121_824 * k),
        (40.0, 291.34 + 1.844_379 * k),
        (37.0, 161.72 + 24.198_154 * k),
        (35.0, 239.56 + 25.513_099 * k),
        (23.0, 331.55 + 3.592_518 * k),
    ];
    let terms: f64 = terms.iter().map(|(a, b)| a * sin(*b)).sum();
    let planets: f64 = planets.iter().map(|(a, b)| a * 1e-6 * sin(*b)).sum();
    let jde = jde + terms + planets;
    jde - delta_t(year_of(jde))
}

/// Apparent longitude of the sun in degrees, at a Julian day in dynamical time. Chapter 25, the
/// short method: good to 0.01 degrees, a quarter of an hour.
fn sun_longitude(jde: f64) -> f64 {
    let t = (jde - 2_451_545.0) / 36_525.0;
    let mean = 280.466_46 + t * (36_000.769_83 + t * 0.000_303_2);
    let m = 357.529_11 + t * (35_999.050_29 - t * 0.000_153_7);
    let center = (1.914_602 - t * (0.004_817 + t * 0.000_014)) * sin(m)
        + (0.019_993 - t * 0.000_101) * sin(2.0 * m)
        + 0.000_289 * sin(3.0 * m);
    let node = 125.04 - 1934.136 * t;
    (mean + center - 0.005_69 - 0.004_78 * sin(node)).rem_euclid(360.0)
}

/// Equinoxes and solstices: mean moment in 2000 and how it moves, for a longitude of the sun of
/// 0, 90, 180 and 270 degrees.
const SEASONS: [[f64; 5]; 4] = [
    [
        2_451_623.809_84,
        365_242.374_04,
        0.051_69,
        -0.004_11,
        -0.000_57,
    ],
    [
        2_451_716.567_67,
        365_241.626_03,
        0.003_25,
        0.008_88,
        -0.000_30,
    ],
    [
        2_451_810.217_15,
        365_242.017_67,
        -0.115_75,
        0.003_37,
        0.000_78,
    ],
    [
        2_451_900.059_52,
        365_242.740_49,
        -0.062_23,
        -0.008_23,
        0.000_32,
    ],
];

/// Equinox or solstice number `season` of `year`, Julian day in dynamical time. Chapter 27:
/// good to a minute.
fn season(year: i32, season: usize) -> f64 {
    let y = (f64::from(year) - 2000.0) / 1000.0;
    let mean = SEASONS[season].iter().rev().fold(0.0, |sum, a| sum * y + a);
    let t = (mean - 2_451_545.0) / 36_525.0;
    let w = 35_999.373 * t - 2.47;
    let lambda = 1.0 + 0.0334 * cos(w) + 0.0007 * cos(2.0 * w);
    let terms = [
        (485.0, 324.96, 1934.136),
        (203.0, 337.23, 32_964.467),
        (199.0, 342.08, 20.186),
        (182.0, 27.85, 445_267.112),
        (156.0, 73.14, 45_036.886),
        (136.0, 171.52, 22_518.443),
        (77.0, 222.54, 65_928.934),
        (74.0, 296.72, 3034.906),
        (70.0, 243.58, 9037.513),
        (58.0, 119.81, 33_718.147),
        (52.0, 297.17, 150.678),
        (50.0, 21.02, 2281.226),
        (45.0, 247.54, 29_929.562),
        (44.0, 325.15, 31_555.956),
        (29.0, 60.93, 4443.417),
        (18.0, 155.12, 67_555.328),
        (17.0, 288.79, 4562.452),
        (16.0, 198.04, 62_894.029),
        (14.0, 199.76, 31_436.921),
        (12.0, 95.39, 14_577.848),
        (12.0, 287.11, 31_931.756),
        (12.0, 320.81, 34_777.259),
        (9.0, 227.73, 1222.114),
        (8.0, 15.45, 16_859.074),
    ];
    let s: f64 = terms.iter().map(|(a, b, c)| a * cos(b + c * t)).sum();
    mean + 0.000_01 * s / lambda
}

/// When the sun is `step` times 30 degrees after the December solstice of `year`; Julian day
/// in universal time. `late`: minutes added where only the short method is used, to see what
/// its error can change.
fn major_term(year: i32, step: i32, late: f64) -> f64 {
    let jde = if step % 3 == 0 {
        let quarter = step / 3 + 3;
        season(year + quarter / 4, (quarter % 4) as usize)
    } else {
        let wanted = (270.0 + 30.0 * f64::from(step)).rem_euclid(360.0);
        let mut jde = season(year, 3) + f64::from(step) * 30.436_875;
        for _ in 0..50 {
            let missing = (wanted - sun_longitude(jde) + 540.0).rem_euclid(360.0) - 180.0;
            jde += missing * 365.2422 / 360.0;
        }
        jde + late / 1440.0
    };
    jde - delta_t(year_of(jde))
}

/// Number of the civil day in which a moment falls, `zone` hours east.
fn day(jd: f64, zone: f64) -> i64 {
    (jd + 0.5 + zone / 24.0).floor() as i64
}

/// Minutes from the nearest midnight.
fn from_midnight(jd: f64, zone: f64) -> f64 {
    let part = (jd + 0.5 + zone / 24.0).rem_euclid(1.0);
    part.min(1.0 - part) * 1440.0
}

/// Gregorian date of a day number (Richards' integer method).
fn date(day: i64) -> (i64, i64, i64) {
    let f = day + 1401 + (((4 * day + 274_277) / 146_097) * 3) / 4 - 38;
    let e = 4 * f + 3;
    let h = 5 * ((e % 1461) / 4) + 2;
    let month = (h / 153 + 2) % 12 + 1;
    (
        e / 1461 - 4716 + (14 - month) / 12,
        month,
        (h % 153) / 5 + 1,
    )
}

/// A lunar month.
#[derive(Clone, Copy)]
struct Month {
    start: i64,
    length: i64,
    number: i32,
    is_leap: bool,
    /// Lunar year.
    year: i32,
}

/// The months from the one with the solstice of `year` − 1 up to the one before the solstice of
/// `year`.
fn between_solstices(year: i32, zone: f64, late: f64) -> Vec<Month> {
    // Number of the last new moon not after the day of a solstice.
    let eleventh = |y: i32| {
        let solstice = day(major_term(y, 0, late), zone);
        let mut k = ((f64::from(y) - 2000.0) * 12.3685).round() + 14.0;
        while day(new_moon(k), zone) > solstice {
            k -= 1.0;
        }
        k
    };
    let (first, last) = (eleventh(year - 1), eleventh(year));
    let count = (last - first) as i32;
    let start = |i: i32| day(new_moon(first + f64::from(i)), zone);
    let has_term = |i: i32| {
        (0..=13)
            .any(|s| (start(i)..start(i + 1)).contains(&day(major_term(year - 1, s, late), zone)))
    };
    let leap = (count == 13).then(|| (1..13).find(|i| !has_term(*i)).unwrap());
    let mut number = 10;
    (0..count)
        .map(|i| {
            let is_leap = leap == Some(i);
            number += i32::from(!is_leap);
            let in_year = (number - 1) % 12 + 1;
            Month {
                start: start(i),
                length: start(i + 1) - start(i),
                number: in_year,
                is_leap,
                year: if number > 12 { year } else { year - 1 },
            }
        })
        .collect()
}

fn months(zone: f64, late: f64) -> Vec<Month> {
    let all = (*YEARS.start()..=YEARS.end() + 1).flat_map(|y| between_solstices(y, zone, late));
    all.filter(|m| YEARS.contains(&m.year)).collect()
}

/// One lunar year as `src/table.rs` stores it.
fn packed(year: &[Month]) -> u32 {
    let (y, m, d) = date(year[0].start);
    assert!(y == i64::from(year[0].year) && year[0].number == 1 && !year[0].is_leap);
    let new_year = if m == 1 { d } else { 31 + d } - 21;
    assert!((0..32).contains(&new_year));
    let long = year.iter().enumerate().fold(0, |bits, (i, m)| {
        assert!([29, 30].contains(&m.length));
        bits | u32::from(m.length == 30) << i
    });
    let leap = year.iter().find(|m| m.is_leap).map_or(0, |m| m.number);
    long | (leap as u32) << 13 | (new_year as u32) << 17
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mode = args.next().unwrap_or_default();
    let zone: f64 = args.next().map_or(7.0, |z| z.parse().unwrap());
    let late: f64 = args.next().map_or(0.0, |m| m.parse().unwrap());
    let all = months(zone, late);
    match mode.as_str() {
        "months" => {
            for m in all {
                let (y, mo, d) = date(m.start);
                let leap = if m.is_leap { " leap" } else { "" };
                println!("{y:04}/{mo:02}/{d:02} {} {}{leap}", m.year, m.number);
            }
        }
        "sun" => {
            // The short method against the more exact one, where both can be used.
            let error = |(y, quarter): (i32, u8)| {
                let wrong = sun_longitude(season(y, quarter.into())) - 90.0 * f64::from(quarter);
                ((wrong + 180.0).rem_euclid(360.0) - 180.0) * 365.2422 * 1440.0 / 360.0
            };
            let all = YEARS.flat_map(|y| (0..4).map(move |q| (y, q)));
            let worst = all.map(error).fold(0.0, |a: f64, b| a.max(b.abs()));
            println!("largest difference: {worst:.1} minutes");
        }
        "close" => {
            let show = |what: &str, jd: f64| {
                let minutes = from_midnight(jd, zone);
                let (y, m, d) = date(day(jd, zone));
                println!("{what} {y:04}-{m:02}-{d:02}: {minutes:.1} minutes from midnight");
            };
            for k in -410..1250 {
                let jd = new_moon(f64::from(k));
                if from_midnight(jd, zone) < CLOSE_MINUTES {
                    show("new moon", jd);
                }
            }
            for year in *YEARS.start()..=*YEARS.end() {
                for step in 0..12 {
                    let jd = major_term(year, step, 0.0);
                    // It matters where a month begins on one of the two days.
                    let limit = if step % 3 == 0 {
                        CLOSE_MINUTES
                    } else {
                        4.0 * CLOSE_MINUTES
                    };
                    let near = |m: &&Month| (m.start - day(jd, zone)).abs() <= 1;
                    if from_midnight(jd, zone) < limit && all.iter().find(near).is_some() {
                        show(
                            &format!(
                                "sun at {} degrees, beside a new moon,",
                                (270 + 30 * step) % 360
                            ),
                            jd,
                        );
                    }
                }
            }
        }
        _ => {
            for year in all.chunk_by(|a, b| a.year == b.year) {
                println!("    0x{:06X}, // {}", packed(year), year[0].year);
            }
        }
    }
}
