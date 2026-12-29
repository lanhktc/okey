//! How `okey.exe` and `okey-net.exe` talk: the arguments
//! say what to fetch, the standard output carries the content and nothing else, the error
//! output names the hosts, one per line, and the exit code says how it ended. Both programs
//! use this module; neither trusts the other more than it has to.

use std::time::Duration;

use super::connection::{ConnectionOutcome, HostName, MAX_HOSTS, ProgramFile, UpdateAim, Version};

/// Name of the signed information about the newest version.
pub const RELEASE_INFO_NAME: &str = "okey-update.txt";
/// Largest release information.
pub const MAX_RELEASE_INFO: u64 = 64 * 1024;
/// Largest file of the program.
pub const MAX_FILE: u64 = 8 * 1024 * 1024;
/// Largest list of hosts on the error output.
pub const MAX_REPORT: u64 = 1024;

const CHECK: &str = "check";
const FILE: &str = "file";
/// First exit code used, away from those Windows and Rust use by themselves.
const FIRST_CODE: i32 = 20;

/// One thing to fetch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fetch {
    /// Release information of the newest version.
    ReleaseInfo,
    /// One file of exactly this version.
    File(Version, ProgramFile),
}

impl Fetch {
    /// What to fetch for an aim; `None` when a download has no file.
    pub fn of(aim: UpdateAim, file: Option<ProgramFile>) -> Option<Self> {
        match (aim, file) {
            (UpdateAim::Check, _) => Some(Self::ReleaseInfo),
            (UpdateAim::Download(version), Some(file)) => Some(Self::File(version, file)),
            (UpdateAim::Download(_), None) => None,
        }
    }

    /// Arguments of `okey-net.exe`.
    pub fn arguments(self) -> Vec<String> {
        match self {
            Self::ReleaseInfo => vec![CHECK.to_owned()],
            Self::File(version, file) => {
                vec![FILE.to_owned(), version.to_string(), file.name().to_owned()]
            }
        }
    }

    /// Reads the arguments; anything else is refused.
    pub fn from_arguments<S: AsRef<str>>(arguments: &[S]) -> Option<Self> {
        let words: Vec<_> = arguments.iter().map(AsRef::as_ref).collect();
        match words.as_slice() {
            [CHECK] => Some(Self::ReleaseInfo),
            [FILE, version, name] => Some(Self::File(
                Version::parse(version)?,
                ProgramFile::from_name(name)?,
            )),
            _ => None,
        }
    }

    /// Most bytes this can have.
    pub fn limit(self) -> u64 {
        match self {
            Self::ReleaseInfo => MAX_RELEASE_INFO,
            Self::File(..) => MAX_FILE,
        }
    }

    /// Longest time this may take; then it is stopped and not tried again.
    pub fn time_limit(self) -> Duration {
        match self {
            Self::ReleaseInfo => Duration::from_secs(30),
            // 8 MB with half a megabit per second.
            Self::File(..) => Duration::from_secs(150),
        }
    }
}

/// Exit code for an outcome; 0 only when everything arrived.
pub fn exit_code(outcome: ConnectionOutcome) -> i32 {
    let position = ConnectionOutcome::ALL.iter().position(|o| *o == outcome);
    match (outcome, position.and_then(|p| i32::try_from(p).ok())) {
        (ConnectionOutcome::Done, _) => 0,
        (_, Some(p)) => FIRST_CODE + p,
        (_, None) => FIRST_CODE,
    }
}

/// Outcome for an exit code; one nobody gave means that the program did not work.
pub fn outcome_of(code: Option<i32>) -> ConnectionOutcome {
    let mut all = ConnectionOutcome::ALL.into_iter();
    all.find(|o| Some(exit_code(*o)) == code)
        .unwrap_or(ConnectionOutcome::NoProgram)
}

/// The report for the error output.
pub fn encode_hosts(hosts: &[HostName]) -> String {
    hosts.iter().map(|h| format!("{}\n", h.as_str())).collect()
}

/// Reads the report: only published hosts, each once, are taken over.
pub fn decode_hosts(report: &[u8]) -> Vec<HostName> {
    let text = String::from_utf8_lossy(report);
    let mut hosts = Vec::new();
    for host in text.lines().filter_map(HostName::published) {
        if hosts.len() < MAX_HOSTS && !hosts.contains(&host) {
            hosts.push(host);
        }
    }
    hosts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_are_read_back_and_nothing_else_is() {
        let version = Version::parse("0.2.0").unwrap();
        let mut all = vec![Fetch::ReleaseInfo];
        all.extend(ProgramFile::ALL.map(|f| Fetch::File(version, f)));
        for fetch in all {
            assert_eq!(Fetch::from_arguments(&fetch.arguments()), Some(fetch));
        }
        for bad in [
            &[][..],
            &["check", "x"],
            &["file"],
            &["file", "0.2.0"],
            &["file", "latest", "okey.exe"],
            &["file", "0.2.0", "../okey.exe"],
            &["file", "0.2.0", "okey.exe", "https://evil.example"],
            &["https://evil.example"],
        ] {
            assert_eq!(Fetch::from_arguments(bad), None, "{bad:?}");
        }
        assert_eq!(Fetch::of(UpdateAim::Download(version), None), None);
        assert_eq!(Fetch::of(UpdateAim::Check, None), Some(Fetch::ReleaseInfo));
        assert!(Fetch::ReleaseInfo.limit() < Fetch::File(version, ProgramFile::Okey).limit());
    }

    #[test]
    fn every_outcome_has_its_own_code_and_an_unknown_code_is_a_failure() {
        for outcome in ConnectionOutcome::ALL {
            assert_eq!(outcome_of(Some(exit_code(outcome))), outcome);
        }
        assert_eq!(exit_code(ConnectionOutcome::Done), 0);
        for strange in [None, Some(1), Some(101), Some(-1_073_741_819)] {
            assert_eq!(outcome_of(strange), ConnectionOutcome::NoProgram);
        }
    }

    #[test]
    fn a_report_only_brings_published_hosts_each_once() {
        let hosts = ["github.com", "x.githubusercontent.com"];
        let hosts = hosts.map(|h| HostName::published(h).unwrap());
        assert_eq!(decode_hosts(encode_hosts(&hosts).as_bytes()), hosts);
        let strange = b"github.com\nmat khau\n\xff\xfe\nevil.example\ngithub.com\n";
        assert_eq!(decode_hosts(strange), hosts[..1]);
        let many: String = (0..50)
            .map(|n| format!("h{n}.githubusercontent.com\n"))
            .collect();
        assert_eq!(decode_hosts(many.as_bytes()).len(), MAX_HOSTS);
    }
}
