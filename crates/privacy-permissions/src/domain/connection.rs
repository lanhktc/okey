//! Connections: what they may be for, where they may go, and the permit each of them needs. Nothing here connects; the program that
//! does is `okey-net.exe`, and starting it takes a permit by value.
//!
//! ```compile_fail
//! use privacy_permissions::domain::connection::ConnectionPermit;
//! // The fields are private and only the gate creates a permit.
//! let permit = ConnectionPermit {};
//! ```
//!
//! ```compile_fail
//! use privacy_permissions::domain::connection::ConnectionPermit;
//! fn twice(permit: ConnectionPermit) {
//!     let first = permit.finished(Vec::new());
//!     let second = permit.finished(Vec::new());
//! }
//! ```
//!
//! ```compile_fail
//! use privacy_permissions::domain::connection::{ConnectionBasis, UpdateAim, UserActionToken};
//! let click = UserActionToken::from_click(UpdateAim::Check);
//! let once = ConnectionBasis::UserAction(click);
//! let twice = ConnectionBasis::UserAction(click);
//! ```

use std::fmt;

/// Longest number in a version; more digits are no version of OKey.
const MAX_DIGITS: usize = 5;
/// Longest host name taken over.
const MAX_HOST: usize = 100;
/// Hosts of one download: the first one and at most five redirects.
pub const MAX_HOSTS: usize = 6;

/// Version of OKey: three numbers, the larger is the newer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Version {
    major: u32,
    minor: u32,
    patch: u32,
}

impl Version {
    /// Smaller than every released version.
    pub const NONE: Self = Self {
        major: 0,
        minor: 0,
        patch: 0,
    };

    /// Reads `1.2.3`: exactly three plain numbers without leading zeros.
    pub fn parse(text: &str) -> Option<Self> {
        let number = |part: &str| -> Option<u32> {
            let plain = part.len() <= MAX_DIGITS && part.bytes().all(|b| b.is_ascii_digit());
            let shortest = part.len() == 1 || !part.starts_with('0');
            (plain && shortest).then(|| part.parse().ok()).flatten()
        };
        let mut parts = text.split('.');
        let version = Self {
            major: number(parts.next()?)?,
            minor: number(parts.next()?)?,
            patch: number(parts.next()?)?,
        };
        parts.next().is_none().then_some(version)
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// The files OKey consists of. An update replaces these and nothing else; no other name is
/// ever asked for or written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ProgramFile {
    /// License of OKey.
    License,
    /// Licenses of the libraries.
    ThirdParty,
    /// Guide for the user.
    Guide,
    /// The program that connects.
    OkeyNet,
    /// OKey itself.
    Okey,
}

impl ProgramFile {
    /// Every file, in the order they are replaced: OKey itself last.
    pub const ALL: [Self; 5] = [
        Self::License,
        Self::ThirdParty,
        Self::Guide,
        Self::OkeyNet,
        Self::Okey,
    ];

    /// Name in the folder of OKey and at the place of release.
    pub fn name(self) -> &'static str {
        match self {
            Self::License => "LICENSE.txt",
            Self::ThirdParty => "THIRD-PARTY.txt",
            Self::Guide => "HUONG-DAN.txt",
            Self::OkeyNet => "okey-net.exe",
            Self::Okey => "okey.exe",
        }
    }

    /// File for a name.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.name() == name)
    }
}

/// A place OKey may connect to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Destination {
    /// Exactly this host.
    Host(&'static str),
    /// Every host below this domain, not the domain itself.
    HostsBelow(&'static str),
}

/// Every place OKey may connect to. The privacy policy shows this list, and `okey-net.exe`
/// checks every hop against it.
pub const PUBLISHED_DESTINATIONS: &[Destination] = &[
    Destination::Host("github.com"),
    Destination::HostsBelow("githubusercontent.com"),
];

/// Name of a host that is on the list. Nothing else can become one, so nothing else can get
/// into the activity log.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct HostName(String);

impl HostName {
    /// The host, when it is published. Compared at the dots: `evilgithubusercontent.com` is
    /// not below `githubusercontent.com`.
    pub fn published(name: &str) -> Option<Self> {
        let name = name.to_ascii_lowercase();
        let is_label = |l: &str| {
            let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
            !l.is_empty() && l.bytes().all(plain)
        };
        let is_name = name.len() <= MAX_HOST && name.split('.').all(is_label);
        let known = PUBLISHED_DESTINATIONS.iter().any(|d| match d {
            Destination::Host(host) => name == *host,
            Destination::HostsBelow(domain) => name
                .strip_suffix(domain)
                .is_some_and(|front| front.ends_with('.')),
        });
        (is_name && known).then_some(Self(name))
    }

    /// The name.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What a connection is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UpdateAim {
    /// Read what the newest version is.
    Check,
    /// Download files of exactly this version.
    Download(Version),
}

/// One click of the user on something that connects; serves once.
///
/// WHY a type of its own: only code that handles a command of the user may create one, which
/// a test checks in the sources of `desktop-shell`.
#[derive(Debug, PartialEq, Eq)]
#[must_use = "a click that is not used allows nothing"]
pub struct UserActionToken {
    aim: UpdateAim,
}

impl UserActionToken {
    /// The user has just clicked on this.
    pub fn from_click(aim: UpdateAim) -> Self {
        Self { aim }
    }

    /// What was clicked.
    pub fn aim(&self) -> UpdateAim {
        self.aim
    }
}

/// Why a connection may be made. The permission covers checking only, never a download.
#[derive(Debug, PartialEq, Eq)]
pub enum ConnectionBasis {
    /// The permission to check for updates.
    Permission,
    /// The user clicked.
    UserAction(UserActionToken),
}

impl ConnectionBasis {
    /// What it is for.
    pub fn aim(&self) -> UpdateAim {
        match self {
            Self::Permission => UpdateAim::Check,
            Self::UserAction(click) => click.aim,
        }
    }
}

/// Permission to connect once for a check, or once for each file of a download. Created by the
/// gate only, after every connection was written to the log.
#[derive(Debug, PartialEq, Eq)]
#[must_use = "a permit allows a connection that then has to be made and reported"]
pub struct ConnectionPermit {
    aim: UpdateAim,
    files: Vec<ProgramFile>,
}

impl ConnectionPermit {
    pub(crate) fn new(aim: UpdateAim, files: Vec<ProgramFile>) -> Self {
        Self { aim, files }
    }

    /// What it is for.
    pub fn aim(&self) -> UpdateAim {
        self.aim
    }

    /// Files that may be downloaded, in this order; none for a check.
    pub fn files(&self) -> &[ProgramFile] {
        &self.files
    }

    /// Uses the permit up. `reports`: how each connection ended, in order; those missing were
    /// not made.
    pub fn finished(self, reports: Vec<ConnectionReport>) -> ConnectionReceipt {
        ConnectionReceipt {
            permit: self,
            reports,
        }
    }
}

/// How a connection ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConnectionOutcome {
    /// Everything arrived.
    Done,
    /// No connection, or it broke.
    NoConnection,
    /// The place of release has no such file.
    NotThere,
    /// It wanted to lead somewhere that is not published; stopped there.
    Blocked,
    /// More arrived than allowed; stopped.
    TooLarge,
    /// It took too long; stopped.
    TimedOut,
    /// The user stopped it.
    Cancelled,
    /// `okey-net.exe` is not there or did not start.
    NoProgram,
    /// Not made: one before it failed.
    NotMade,
}

impl ConnectionOutcome {
    /// Every value.
    pub const ALL: [Self; 9] = [
        Self::Done,
        Self::NoConnection,
        Self::NotThere,
        Self::Blocked,
        Self::TooLarge,
        Self::TimedOut,
        Self::Cancelled,
        Self::NoProgram,
        Self::NotMade,
    ];

    /// Word in the records.
    pub fn word(self) -> &'static str {
        match self {
            Self::Done => "done",
            Self::NoConnection => "no-connection",
            Self::NotThere => "not-there",
            Self::Blocked => "blocked",
            Self::TooLarge => "too-large",
            Self::TimedOut => "timed-out",
            Self::Cancelled => "cancelled",
            Self::NoProgram => "no-program",
            Self::NotMade => "not-made",
        }
    }

    /// Value for a word.
    pub fn from_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|o| o.word() == word)
    }
}

/// What is known about one connection afterwards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectionReport {
    /// How it ended.
    pub outcome: ConnectionOutcome,
    /// Hosts it was connected to, each once.
    pub hosts: Vec<HostName>,
    /// Bytes of content that arrived.
    pub received: u64,
}

impl ConnectionReport {
    /// A connection that never came about.
    pub fn without_connection(outcome: ConnectionOutcome) -> Self {
        Self {
            outcome,
            hosts: Vec::new(),
            received: 0,
        }
    }
}

/// Report about a used permit. Only [`ConnectionPermit::finished`] creates it.
#[derive(Debug, PartialEq, Eq)]
#[must_use = "the result has to be recorded"]
pub struct ConnectionReceipt {
    permit: ConnectionPermit,
    reports: Vec<ConnectionReport>,
}

impl ConnectionReceipt {
    /// What the permit was for.
    pub fn aim(&self) -> UpdateAim {
        self.permit.aim
    }

    /// How it ended as a whole: the first thing that went wrong, or [`ConnectionOutcome::Done`].
    pub fn outcome(&self) -> ConnectionOutcome {
        let expected = match self.permit.aim {
            UpdateAim::Check => 1,
            UpdateAim::Download(_) => self.permit.files.len(),
        };
        let mut outcomes = self.reports.iter().map(|r| r.outcome);
        let failed = outcomes.find(|o| *o != ConnectionOutcome::Done);
        match failed {
            Some(outcome) => outcome,
            None if self.reports.len() < expected => ConnectionOutcome::NotMade,
            None => ConnectionOutcome::Done,
        }
    }

    /// Each allowed connection with its report.
    pub(crate) fn into_parts(self) -> Vec<(UpdateAim, Option<ProgramFile>, ConnectionReport)> {
        let aim = self.permit.aim;
        let files: Vec<_> = match aim {
            UpdateAim::Check => vec![None],
            UpdateAim::Download(_) => self.permit.files.into_iter().map(Some).collect(),
        };
        let missing = || ConnectionReport::without_connection(ConnectionOutcome::NotMade);
        let reports = self
            .reports
            .into_iter()
            .chain(std::iter::repeat_with(missing));
        files
            .into_iter()
            .zip(reports)
            .map(|(file, report)| (aim, file, report))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_is_three_plain_numbers_and_ordered_by_them() {
        let v = |t| Version::parse(t).unwrap();
        assert!(v("0.10.0") > v("0.9.9") && v("1.0.0") > v("0.99.99") && v("1.0.1") > v("1.0.0"));
        assert_eq!(v("12.0.345").to_string(), "12.0.345");
        for bad in [
            "",
            "1",
            "1.2",
            "1.2.3.4",
            "1.2.x",
            "1.2.-3",
            "+1.2.3",
            "01.2.3",
            "1.2.3 ",
            "1..3",
            "1.2.123456",
            "1.2.٣",
        ] {
            assert_eq!(Version::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn only_published_hosts_become_a_host_name() {
        for good in [
            "github.com",
            "GitHub.com",
            "release-assets.githubusercontent.com",
            "a.b.githubusercontent.com",
        ] {
            let name = HostName::published(good).unwrap();
            assert_eq!(name.as_str(), good.to_ascii_lowercase());
        }
        for bad in [
            "",
            "evilgithubusercontent.com",
            "githubusercontent.com",
            ".githubusercontent.com",
            "github.com.evil.example",
            "evil.github.com",
            "github.com.",
            "github.com:443",
            "user@github.com",
            "a b.githubusercontent.com",
            "a\t.githubusercontent.com",
            "ă.githubusercontent.com",
        ] {
            assert_eq!(HostName::published(bad), None, "{bad}");
        }
        let long = format!("{}.githubusercontent.com", "a".repeat(MAX_HOST));
        assert_eq!(HostName::published(&long), None);
    }

    #[test]
    fn a_file_is_one_of_five_names() {
        for file in ProgramFile::ALL {
            assert_eq!(ProgramFile::from_name(file.name()), Some(file));
        }
        for bad in ["", "OKEY.EXE", "../okey.exe", "okey.portable", "data"] {
            assert_eq!(ProgramFile::from_name(bad), None, "{bad}");
        }
        assert_eq!(ProgramFile::ALL.last(), Some(&ProgramFile::Okey));
    }
}
