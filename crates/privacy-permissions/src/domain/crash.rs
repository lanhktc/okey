//! What OKey notes about itself when it fails and stops, and how the user sees it. Every value
//! has a fixed kind, so OKey has no way to put anything typed, a name or a path of the computer
//! into it. Like every file in the data folder, another program of the user can change it. The message of a failure is
//! not one of them: Rust quotes the text it was working on there.

use std::fmt;

use super::connection::Version;
use super::language::{Language, Text};
use super::time::LocalTime;

/// Longest note, in bytes.
pub const MAX_NOTE_BYTES: usize = 512;
/// Longest name of a source file that is noted.
const MAX_SOURCE_BYTES: usize = 120;
/// First line: number of the format.
const FIRST_LINE: &str = "okey-crash 1";

/// A line in the source code of OKey or of a library it is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourcePlace<'a> {
    /// From the name of the package on, as the compiler wrote it.
    file: &'a str,
    line: u32,
}

impl<'a> SourcePlace<'a> {
    /// The place without the folders above the package: they are those of the computer OKey was
    /// built on. `None` for a path that does not look like the source code of a package.
    pub fn of(path: &'a str, line: u32) -> Option<Self> {
        let is_separator = |c| matches!(c, '/' | '\\');
        // Folders of others are fine only where packages of others are kept.
        let is_absolute = path.starts_with(is_separator) || path.contains(':');
        let is_library = |part| matches!(part, "registry" | "library");
        if is_absolute && !path.split(is_separator).any(is_library) {
            return None;
        }
        let mut from = None;
        let (mut start, mut previous) = (0, None);
        for part in path.split(is_separator) {
            if part == "src" {
                from = previous.or(from);
            }
            previous = Some(start);
            start += part.len() + 1;
        }
        let file = path.get(from?..)?;
        let is_plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '+');
        let is_name = |part: &str| !part.starts_with('.') && part.chars().all(is_plain);
        let is_source = file.len() <= MAX_SOURCE_BYTES
            && file.ends_with(".rs")
            && file
                .split(is_separator)
                .all(|p| !p.is_empty() && is_name(p));
        is_source.then_some(Self { file, line })
    }

    fn parse(text: &'a str) -> Option<Self> {
        let (file, line) = text.rsplit_once(':')?;
        Self::of(file, line.parse().ok()?)
    }

    fn write_file(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, part) in self.file.split(['/', '\\']).enumerate() {
            if i > 0 {
                f.write_str("/")?;
            }
            f.write_str(part)?;
        }
        Ok(())
    }
}

/// Only the name of the file.
struct FileOf<'a>(SourcePlace<'a>);

impl fmt::Display for FileOf<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.write_file(f)
    }
}

impl fmt::Display for SourcePlace<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.write_file(f)?;
        write!(f, ":{}", self.line)
    }
}

/// Why OKey stopped, and where.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrashCause<'a> {
    /// The code of OKey found that something is wrong; `None`: a place that is not told.
    Program(Option<SourcePlace<'a>>),
    /// Windows stopped it.
    System {
        /// Number of the failure.
        code: u32,
        /// Where in `okey.exe`; `None`: somewhere else, without telling where.
        offset: Option<u32>,
    },
}

impl fmt::Display for CrashCause<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Program(Some(place)) => write!(f, "program {place}"),
            Self::Program(None) => f.write_str("program ?"),
            Self::System {
                code,
                offset: Some(offset),
            } => write!(f, "system {code:08X} {offset:X}"),
            Self::System { code, offset: None } => write!(f, "system {code:08X} -"),
        }
    }
}

impl<'a> CrashCause<'a> {
    fn parse(text: &'a str) -> Option<Self> {
        let hex = |text| u32::from_str_radix(text, 16).ok();
        let (kind, rest) = text.split_once(' ')?;
        match (kind, rest) {
            ("program", "?") => Some(Self::Program(None)),
            ("program", place) => SourcePlace::parse(place).map(|p| Self::Program(Some(p))),
            ("system", numbers) => {
                let (code, offset) = numbers.split_once(' ')?;
                Some(Self::System {
                    code: hex(code)?,
                    offset: match offset {
                        "-" => None,
                        number => Some(hex(number)?),
                    },
                })
            }
            _ => None,
        }
    }
}

/// The note about one failure. [`fmt::Display`] is the content of the file; writing it needs no
/// memory, for a program that has just failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrashNote<'a> {
    /// The OKey that failed; after an update not always the one that shows the note.
    pub version: Version,
    /// When.
    pub at: LocalTime,
    /// Why and where.
    pub cause: CrashCause<'a>,
}

impl fmt::Display for CrashNote<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{FIRST_LINE}\r\nversion {}\r\ntime {}\r\ncause {}\r\n",
            self.version, self.at, self.cause
        )
    }
}

impl<'a> CrashNote<'a> {
    /// Reads what [`fmt::Display`] writes; anything else is `None` as a whole.
    pub fn parse(text: &'a str) -> Option<Self> {
        let mut lines = text.split("\r\n");
        let mut value = |name: &str| lines.next()?.strip_prefix(name);
        value(FIRST_LINE)?;
        let note = Self {
            version: Version::parse(value("version ")?)?,
            at: LocalTime::parse(value("time ")?)?,
            cause: CrashCause::parse(value("cause ")?)?,
        };
        // Written again it must be the same text: this checks everything else.
        (note.to_string() == text).then_some(note)
    }

    /// The report as the user reads it and saves it. `build`: of Windows, now.
    pub fn describe(&self, build: Option<u32>, language: Language) -> String {
        let t = |vi, en| Text { vi, en }.get(language);
        let (kind, place) = match self.cause {
            CrashCause::Program(place) => (
                t(
                    "lỗi trong mã chương trình",
                    "error in the code of the program",
                )
                .to_owned(),
                place.map_or_else(
                    || t("không rõ", "unknown").to_owned(),
                    |p| format!("{}, {} {}", FileOf(p), t("dòng", "line"), p.line),
                ),
            ),
            CrashCause::System { code, offset } => (
                format!(
                    "{} {code:08X}",
                    t("bị Windows dừng, mã", "stopped by Windows, code")
                ),
                offset.map_or_else(
                    || t("ngoài okey.exe", "outside okey.exe").to_owned(),
                    |o| format!("okey.exe+{o:X}"),
                ),
            ),
        };
        let at = self.at.to_string().replace('T', " ");
        let (clock, zone) = at.split_at_checked(19).unwrap_or((&at, ""));
        let build = build.map_or_else(|| t("không rõ", "unknown").to_owned(), |b| b.to_string());
        format!(
            "{}\r\n{}: {}\r\n{}: {clock} {zone}\r\n{}: {kind}\r\n{}: {place}\r\n{}: {build}\r\n",
            t("Báo lỗi của OKey", "Failure report of OKey"),
            t("Phiên bản OKey", "OKey version"),
            self.version,
            t("Thời điểm", "Time"),
            t("Loại lỗi", "Kind of failure"),
            t("Chỗ lỗi", "Place"),
            t("Bản dựng Windows", "Windows build"),
        )
    }
}
