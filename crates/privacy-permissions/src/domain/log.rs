//! The activity log. An entry is one of a fixed set of events, so nothing typed, no path and
//! no name can get into it. What differs
//! from entry to entry is a version (three numbers), a number of bytes, and the names of hosts
//! on the published list.

use std::borrow::Cow;

use super::change::SystemChangeKind;
use super::connection::{
    ConnectionBasis, ConnectionOutcome, HostName, MAX_HOSTS, ProgramFile, UpdateAim, Version,
};
use super::gate::{Action, Outcome};
use super::language::{Language, Text};
use super::permission::{ConsentBasis, PermissionKind};
use super::time::LocalTime;

/// Who allowed a connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AllowedBy {
    /// The permission to check for updates.
    Permission,
    /// A click of the user.
    User,
}

impl AllowedBy {
    const ALL: [Self; 2] = [Self::Permission, Self::User];

    fn word(self) -> &'static str {
        match self {
            Self::Permission => "auto-update-check",
            Self::User => "user",
        }
    }
}

impl From<&ConnectionBasis> for AllowedBy {
    fn from(basis: &ConnectionBasis) -> Self {
        match basis {
            ConnectionBasis::Permission => Self::Permission,
            ConnectionBasis::UserAction(_) => Self::User,
        }
    }
}

/// Why a connection was not allowed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Refusal {
    /// The administrator forbids updates.
    ByAdministrator,
    /// The permission is off.
    NotPermitted,
}

impl Refusal {
    const ALL: [Self; 2] = [Self::ByAdministrator, Self::NotPermitted];

    fn word(self) -> &'static str {
        match self {
            Self::ByAdministrator => "administrator",
            Self::NotPermitted => "not-permitted",
        }
    }
}

/// What became of an update.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UpdateNews {
    /// What arrived was not what the makers of OKey signed; nothing was used.
    Rejected,
    /// The new version is in place and works.
    Installed,
    /// The new version did not work; the previous one is back.
    RolledBack,
    /// It could not be put in place; the previous version stayed.
    Failed,
}

impl UpdateNews {
    const ALL: [Self; 4] = [
        Self::Rejected,
        Self::Installed,
        Self::RolledBack,
        Self::Failed,
    ];

    fn word(self) -> &'static str {
        match self {
            Self::Rejected => "rejected",
            Self::Installed => "installed",
            Self::RolledBack => "rolled-back",
            Self::Failed => "failed",
        }
    }
}

/// Something worth telling the user.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum LogEvent {
    /// The gate allowed a change; written before it is made.
    ChangeAllowed(SystemChangeKind, Action, ConsentBasis),
    /// How it ended.
    ChangeEnded(SystemChangeKind, Action, Outcome),
    /// A permission was granted or not.
    PermissionSet(PermissionKind, bool, ConsentBasis),
    /// The user opened a request for a permission.
    RequestOpened(PermissionKind),
    /// The user closed it without allowing anything.
    RequestCancelled(PermissionKind),
    /// Entries are gone: deleted by the user, or the oldest ones for lack of room.
    Cleared {
        /// By the user.
        by_user: bool,
    },
    /// The user removes OKey from this computer; written before anything is taken back.
    RemovalStarted,
    /// The gate allowed one connection; written before it is made.
    ConnectionAllowed(UpdateAim, Option<ProgramFile>, AllowedBy),
    /// The gate did not allow a connection.
    ConnectionRefused(UpdateAim, Refusal),
    /// How one connection ended.
    ConnectionEnded {
        /// What it was for.
        aim: UpdateAim,
        /// The file of a download.
        file: Option<ProgramFile>,
        /// How it ended.
        outcome: ConnectionOutcome,
        /// Where it went.
        hosts: Vec<HostName>,
        /// Bytes that arrived.
        received: u64,
    },
    /// What became of an update; no version when not even that could be trusted.
    Update(Option<Version>, UpdateNews),
}

/// Group of events, for the filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LogGroup {
    /// Changes in the system.
    SystemChanges,
    /// Permissions and requests.
    Permissions,
    /// The log itself.
    Log,
    /// Connections and updates.
    Connections,
}

impl LogGroup {
    /// Every group.
    pub const ALL: [Self; 4] = [
        Self::SystemChanges,
        Self::Permissions,
        Self::Log,
        Self::Connections,
    ];

    /// Name.
    pub fn title(self) -> Text {
        match self {
            Self::SystemChanges => Text {
                vi: "Thay đổi hệ thống",
                en: "System changes",
            },
            Self::Permissions => Text {
                vi: "Quyền",
                en: "Permissions",
            },
            Self::Log => Text {
                vi: "Nhật ký",
                en: "Log",
            },
            Self::Connections => Text {
                vi: "Kết nối và cập nhật",
                en: "Connections and updates",
            },
        }
    }
}

/// Fixed columns: kind, subject, basis or hosts, result, bytes sent, bytes received. "Sent" is
/// always empty: Windows does not tell a number OKey could vouch for.
type Columns = [Cow<'static, str>; 6];

const NOTHING: Cow<'static, str> = Cow::Borrowed("");

/// Columns of an event without numbers.
fn plain([kind, subject, basis, result]: [&'static str; 4]) -> Columns {
    let [kind, subject, basis, result] = [kind, subject, basis, result].map(Cow::Borrowed);
    [kind, subject, basis, result, NOTHING, NOTHING]
}

const CHECK: &str = "check";
/// Subject of news about information that could not be trusted.
const NO_VERSION: &str = "release-info";

/// `check`, `0.2.0`, or `0.2.0/okey.exe`.
fn subject(aim: UpdateAim, file: Option<ProgramFile>) -> Cow<'static, str> {
    match (aim, file) {
        (UpdateAim::Check, _) => CHECK.into(),
        (UpdateAim::Download(version), None) => version.to_string().into(),
        (UpdateAim::Download(version), Some(f)) => format!("{version}/{}", f.name()).into(),
    }
}

/// Reads what [`subject`] writes.
fn parse_subject(text: &str) -> Option<(UpdateAim, Option<ProgramFile>)> {
    if text == CHECK {
        return Some((UpdateAim::Check, None));
    }
    let (version, file) = match text.split_once('/') {
        Some((version, name)) => (version, Some(ProgramFile::from_name(name)?)),
        None => (text, None),
    };
    Some((UpdateAim::Download(Version::parse(version)?), file))
}

/// The value with this word.
fn by_word<T: Copy>(all: &[T], word: impl Fn(T) -> &'static str, text: &str) -> Option<T> {
    all.iter().copied().find(|v| word(*v) == text)
}

impl LogEvent {
    /// Every event without a version, a host or a number of bytes.
    pub fn all() -> impl Iterator<Item = Self> {
        let actions = [Action::Apply, Action::Undo];
        let outcomes = [Outcome::Done, Outcome::Failed, Outcome::NotOurs];
        let changes = SystemChangeKind::ALL
            .into_iter()
            .flat_map(move |k| actions.map(|a| (k, a)));
        let allowed = changes
            .clone()
            .flat_map(|(k, a)| ConsentBasis::ALL.map(|b| Self::ChangeAllowed(k, a, b)));
        let ended = changes.flat_map(move |(k, a)| outcomes.map(|o| Self::ChangeEnded(k, a, o)));
        let set = PermissionKind::ALL.into_iter().flat_map(|k| {
            let both = move |b| {
                [
                    Self::PermissionSet(k, true, b),
                    Self::PermissionSet(k, false, b),
                ]
            };
            ConsentBasis::ALL.into_iter().flat_map(both)
        });
        let requests = PermissionKind::ALL
            .into_iter()
            .flat_map(|k| [Self::RequestOpened(k), Self::RequestCancelled(k)]);
        let cleared = [true, false].map(|by_user| Self::Cleared { by_user });
        allowed
            .chain(ended)
            .chain(set)
            .chain(requests)
            .chain(cleared)
            .chain([Self::RemovalStarted])
    }

    fn columns(&self) -> Columns {
        match self {
            Self::ConnectionAllowed(aim, file, by) => [
                "connection-allowed".into(),
                subject(*aim, *file),
                by.word().into(),
                "allowed".into(),
                NOTHING,
                NOTHING,
            ],
            Self::ConnectionRefused(aim, why) => [
                "connection-refused".into(),
                subject(*aim, None),
                why.word().into(),
                "refused".into(),
                NOTHING,
                NOTHING,
            ],
            Self::ConnectionEnded {
                aim,
                file,
                outcome,
                hosts,
                received,
            } => {
                let hosts: Vec<_> = hosts.iter().map(HostName::as_str).collect();
                [
                    "connection-ended".into(),
                    subject(*aim, *file),
                    hosts.join(",").into(),
                    outcome.word().into(),
                    NOTHING,
                    received.to_string().into(),
                ]
            }
            Self::Update(version, news) => [
                "update".into(),
                version.map_or(NO_VERSION.into(), |v| v.to_string().into()),
                NOTHING,
                news.word().into(),
                NOTHING,
                NOTHING,
            ],
            _ => plain(self.plain_columns()),
        }
    }

    /// The event the columns tell about, when it has a version, a host or a number.
    fn from_columns(columns: &[&str]) -> Option<Self> {
        let [kind, about, third, result, _, received] = columns else {
            return None;
        };
        match *kind {
            "connection-allowed" => {
                let (aim, file) = parse_subject(about)?;
                let by = by_word(&AllowedBy::ALL, AllowedBy::word, third)?;
                Some(Self::ConnectionAllowed(aim, file, by))
            }
            "connection-refused" => {
                let (aim, _) = parse_subject(about)?;
                let why = by_word(&Refusal::ALL, Refusal::word, third)?;
                Some(Self::ConnectionRefused(aim, why))
            }
            "connection-ended" => {
                let (aim, file) = parse_subject(about)?;
                let names = third.split(',').filter(|_| !third.is_empty());
                let hosts: Vec<_> = names.map(HostName::published).collect::<Option<_>>()?;
                (hosts.len() <= MAX_HOSTS).then_some(Self::ConnectionEnded {
                    aim,
                    file,
                    outcome: ConnectionOutcome::from_word(result)?,
                    hosts,
                    received: received.parse().ok()?,
                })
            }
            "update" => {
                let version = match *about {
                    NO_VERSION => None,
                    text => Some(Version::parse(text)?),
                };
                let news = by_word(&UpdateNews::ALL, UpdateNews::word, result)?;
                Some(Self::Update(version, news))
            }
            _ => None,
        }
    }

    fn plain_columns(&self) -> [&'static str; 4] {
        let action = |a: &Action| match a {
            Action::Apply => "apply",
            Action::Undo => "undo",
        };
        match self {
            Self::ChangeAllowed(kind, a, basis) => match a {
                Action::Apply => ["change-allowed", kind.word(), basis.word(), "apply"],
                Action::Undo => ["change-allowed", kind.word(), basis.word(), "undo"],
            },
            Self::ChangeEnded(kind, a, outcome) => {
                let result = match outcome {
                    Outcome::Done => "done",
                    Outcome::Failed => "failed",
                    Outcome::NotOurs => "not-ours",
                };
                ["change-ended", kind.word(), action(a), result]
            }
            Self::PermissionSet(kind, granted, basis) => {
                let state = if *granted { "granted" } else { "denied" };
                ["permission", kind.word(), basis.word(), state]
            }
            Self::RequestOpened(kind) => ["request", kind.word(), "", "opened"],
            Self::RequestCancelled(kind) => ["request", kind.word(), "", "cancelled"],
            Self::Cleared { by_user } => {
                let why = if *by_user { "user" } else { "size-limit" };
                ["log-cleared", "", why, "done"]
            }
            Self::RemovalStarted => ["removal", "", "user", "started"],
            // Have their own columns.
            Self::ConnectionAllowed(..)
            | Self::ConnectionRefused(..)
            | Self::ConnectionEnded { .. }
            | Self::Update(..) => [""; 4],
        }
    }

    /// Group of the event.
    pub fn group(&self) -> LogGroup {
        match self {
            Self::ChangeAllowed(..) | Self::ChangeEnded(..) | Self::RemovalStarted => {
                LogGroup::SystemChanges
            }
            Self::PermissionSet(..) | Self::RequestOpened(_) | Self::RequestCancelled(_) => {
                LogGroup::Permissions
            }
            Self::Cleared { .. } => LogGroup::Log,
            Self::ConnectionAllowed(..)
            | Self::ConnectionRefused(..)
            | Self::ConnectionEnded { .. }
            | Self::Update(..) => LogGroup::Connections,
        }
    }

    /// What happened, for people.
    pub fn describe(&self, language: Language) -> String {
        match self {
            Self::ConnectionAllowed(..)
            | Self::ConnectionRefused(..)
            | Self::ConnectionEnded { .. }
            | Self::Update(..) => self.describe_connection(language),
            _ => self.describe_change(language),
        }
    }

    fn describe_connection(&self, language: Language) -> String {
        let t = |vi, en| Text { vi, en }.get(language);
        let purpose = |aim: &UpdateAim, file: &Option<ProgramFile>| match (aim, file) {
            (UpdateAim::Check, _) => t("kiểm tra cập nhật", "check for updates").to_owned(),
            (UpdateAim::Download(v), None) => format!("{} {v}", t("tải OKey", "download OKey")),
            (UpdateAim::Download(v), Some(f)) => {
                format!("{} {} ({v})", t("tải", "download"), f.name())
            }
        };
        match self {
            Self::ConnectionAllowed(aim, file, by) => {
                let by = match by {
                    AllowedBy::User => t("do bạn", "by you"),
                    AllowedBy::Permission => t("theo quyền bạn đã bật", "by your permission"),
                };
                let what = t("Cho phép kết nối để", "Allowed to connect to");
                format!("{what} {} ({by})", purpose(aim, file))
            }
            Self::ConnectionRefused(aim, why) => {
                let why = match why {
                    Refusal::ByAdministrator => t(
                        "quản trị viên không cho phép",
                        "forbidden by the administrator",
                    ),
                    Refusal::NotPermitted => t("quyền đang tắt", "the permission is off"),
                };
                let what = t("Không kết nối để", "Did not connect to");
                format!("{what} {}: {why}", purpose(aim, &None))
            }
            Self::ConnectionEnded {
                aim,
                file,
                outcome,
                hosts,
                received,
            } => {
                let end = outcome_text(*outcome).get(language);
                let mut out = format!("{}: {end}", capitalized(&purpose(aim, file)));
                if !hosts.is_empty() {
                    let hosts: Vec<_> = hosts.iter().map(HostName::as_str).collect();
                    let received = t("nhận", "received").to_owned() + &format!(" {received} byte");
                    out.push_str(&format!(" ({}; {received})", hosts.join(", ")));
                }
                out
            }
            Self::Update(version, news) => {
                let about = version.map_or_else(
                    || t("Thông tin phát hành", "Release information").to_owned(),
                    |v| format!("OKey {v}"),
                );
                let news = match news {
                    UpdateNews::Rejected => t(
                        "chữ ký hoặc nội dung không đúng, đã bỏ",
                        "wrong signature or content, thrown away",
                    ),
                    UpdateNews::Installed => t("đã cập nhật xong", "installed"),
                    UpdateNews::RolledBack => t(
                        "không chạy ổn, đã quay về bản trước",
                        "did not work, went back to the previous version",
                    ),
                    UpdateNews::Failed => t(
                        "chưa cập nhật được, bản đang dùng giữ nguyên",
                        "not installed, the version in use stayed",
                    ),
                };
                format!("{about}: {news}")
            }
            _ => String::new(),
        }
    }

    fn describe_change(&self, language: Language) -> String {
        let name = |k: &PermissionKind| k.descriptor().title.get(language);
        let by = |b: &ConsentBasis| match b {
            ConsentBasis::Administrator => Text {
                vi: "do quản trị viên",
                en: "by the administrator",
            },
            ConsentBasis::FirstRun | ConsentBasis::PermissionsPage => Text {
                vi: "do bạn",
                en: "by you",
            },
        };
        let entry = Text {
            vi: "mục khởi động cùng Windows",
            en: "the start-up entry",
        }
        .get(language);
        let t = |vi, en| Text { vi, en }.get(language);
        match self {
            Self::ChangeAllowed(_, Action::Apply, b) => format!(
                "{} {entry} ({})",
                t("Cho phép thêm", "Allowed to add"),
                by(b).get(language)
            ),
            Self::ChangeAllowed(_, Action::Undo, b) => format!(
                "{} {entry} ({})",
                t("Cho phép gỡ", "Allowed to remove"),
                by(b).get(language)
            ),
            Self::ChangeEnded(_, action, outcome) => {
                let what = match (action, outcome) {
                    (Action::Apply, Outcome::Done) => t("Đã thêm", "Added"),
                    (Action::Undo, Outcome::Done) => t("Đã gỡ", "Removed"),
                    (Action::Apply, _) => t("Không thêm được", "Could not add"),
                    (Action::Undo, Outcome::Failed) => t("Không gỡ được", "Could not remove"),
                    (Action::Undo, Outcome::NotOurs) => t(
                        "Để nguyên của bản OKey khác:",
                        "Left as set by another OKey:",
                    ),
                };
                format!("{what} {entry}")
            }
            Self::PermissionSet(kind, granted, b) => {
                let state = if *granted {
                    t("Bật quyền", "Permission on")
                } else {
                    t("Tắt quyền", "Permission off")
                };
                format!("{state}: {} ({})", name(kind), by(b).get(language))
            }
            Self::RequestOpened(kind) => {
                format!(
                    "{}: {}",
                    t("Mở hộp xin quyền", "Request opened"),
                    name(kind)
                )
            }
            Self::RequestCancelled(kind) => format!(
                "{}: {}",
                t(
                    "Đóng hộp xin quyền, không đổi gì",
                    "Request closed, nothing changed"
                ),
                name(kind)
            ),
            Self::RemovalStarted => t(
                "Bạn gỡ OKey khỏi máy này",
                "You removed OKey from this computer",
            )
            .to_owned(),
            Self::Cleared { by_user: true } => {
                t("Bạn đã xoá nhật ký", "You deleted the log").to_owned()
            }
            Self::Cleared { by_user: false } => t(
                "Bỏ các mục cũ nhất vì nhật ký đầy",
                "Dropped the oldest entries: the log was full",
            )
            .to_owned(),
            // Told by `describe_connection`.
            Self::ConnectionAllowed(..)
            | Self::ConnectionRefused(..)
            | Self::ConnectionEnded { .. }
            | Self::Update(..) => String::new(),
        }
    }
}

/// The text with a capital first letter.
fn capitalized(text: &str) -> String {
    let mut letters = text.chars();
    let first = letters.next().map(char::to_uppercase);
    first.into_iter().flatten().chain(letters).collect()
}

/// How a connection ended, for people.
fn outcome_text(outcome: ConnectionOutcome) -> Text {
    let (vi, en) = match outcome {
        ConnectionOutcome::Done => ("xong", "done"),
        ConnectionOutcome::NoConnection => ("không kết nối được", "no connection"),
        ConnectionOutcome::NotThere => ("nơi phát hành không có file này", "the file is not there"),
        ConnectionOutcome::Blocked => (
            "bị chuyển tới nơi không có trong danh sách, đã chặn",
            "led to a place that is not on the list, blocked",
        ),
        ConnectionOutcome::TooLarge => (
            "dữ liệu lớn hơn cho phép, đã dừng",
            "too much data, stopped",
        ),
        ConnectionOutcome::TimedOut => ("quá lâu, đã dừng", "took too long, stopped"),
        ConnectionOutcome::Cancelled => ("bạn đã huỷ", "cancelled by you"),
        ConnectionOutcome::NoProgram => {
            ("không chạy được okey-net.exe", "okey-net.exe did not start")
        }
        ConnectionOutcome::NotMade => ("không thực hiện", "not made"),
    };
    Text { vi, en }
}

/// One line of the log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEntry {
    /// Number, increasing.
    pub seq: u64,
    /// When.
    pub at: LocalTime,
    /// What.
    pub event: LogEvent,
}

impl LogEntry {
    /// The line in the file, without its end.
    pub fn to_line(&self) -> String {
        let Self { seq, at, .. } = self;
        format!("{seq}\t{at}\t{}", self.event.columns().join("\t"))
    }

    /// Reads a line; `None` for anything OKey would not have written.
    pub fn parse(line: &str) -> Option<Self> {
        let mut parts = line.split('\t');
        let seq = parts.next()?.parse().ok()?;
        let at = LocalTime::parse(parts.next()?)?;
        let rest: Vec<_> = parts.collect();
        let event = LogEvent::from_columns(&rest)
            .or_else(|| LogEvent::all().find(|e| rest == e.columns()))?;
        let entry = Self { seq, at, event };
        // Written again it must be the same text: no other way to write a number or a name.
        (entry.to_line() == line).then_some(entry)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at() -> LocalTime {
        LocalTime::parse("2026-12-25T09:05:07+07:00").unwrap()
    }

    /// Events with a version, a host or a number: every kind of value once.
    fn with_numbers() -> Vec<LogEvent> {
        let version = Version::parse("0.2.0").unwrap();
        let hosts = ["github.com", "release-assets.githubusercontent.com"];
        let hosts = hosts.map(|h| HostName::published(h).unwrap()).to_vec();
        let mut out = Vec::new();
        for (aim, file) in [
            (UpdateAim::Check, None),
            (UpdateAim::Download(version), Some(ProgramFile::Okey)),
        ] {
            out.extend(AllowedBy::ALL.map(|by| LogEvent::ConnectionAllowed(aim, file, by)));
            out.extend(Refusal::ALL.map(|why| LogEvent::ConnectionRefused(aim, why)));
            out.extend(
                ConnectionOutcome::ALL.map(|outcome| LogEvent::ConnectionEnded {
                    aim,
                    file,
                    outcome,
                    hosts: hosts.clone(),
                    received: 1234,
                }),
            );
        }
        for version in [None, Some(version)] {
            out.extend(UpdateNews::ALL.map(|news| LogEvent::Update(version, news)));
        }
        out
    }

    #[test]
    fn a_connection_with_a_strange_host_version_or_number_is_not_an_entry() {
        let line = |subject: &str, host: &str, received: &str| {
            format!(
                "7\t2026-12-25T09:05:07+07:00\tconnection-ended\t{subject}\t{host}\tdone\t\t{received}"
            )
        };
        assert!(LogEntry::parse(&line("0.2.0/okey.exe", "github.com", "12")).is_some());
        assert!(LogEntry::parse(&line("check", "", "0")).is_some());
        for (subject, host, received) in [
            ("0.2.0/mat-khau", "github.com", "12"),
            ("mat-khau", "github.com", "12"),
            ("check", "mat-khau.example", "12"),
            ("check", "github.com,", "12"),
            ("check", "GitHub.com", "12"),
            ("check", "github.com", "+12"),
            ("check", "github.com", "012"),
            ("check", "github.com", ""),
        ] {
            let line = line(subject, host, received);
            assert_eq!(LogEntry::parse(&line), None, "{line}");
        }
        let many = ["github.com"; MAX_HOSTS + 1].join(",");
        assert_eq!(LogEntry::parse(&line("check", &many, "1")), None);
    }

    #[test]
    fn every_event_has_its_own_line_and_is_read_back() {
        let mut lines = Vec::new();
        for (seq, event) in (1..).zip(LogEvent::all().chain(with_numbers())) {
            let entry = LogEntry {
                seq,
                at: at(),
                event: event.clone(),
            };
            let line = entry.to_line();
            assert_eq!(LogEntry::parse(&line), Some(entry), "{line}");
            assert_eq!(line.matches('\t').count(), 7);
            let words = line.split_once('+').unwrap().1.to_owned();
            assert!(!lines.contains(&words), "{line}");
            lines.push(words);
            for language in [Language::Vietnamese, Language::English] {
                assert!(event.describe(language).chars().count() > 5);
            }
            assert!(!event.group().title().vi.is_empty());
        }
        assert!(lines.len() > 15);
    }

    #[test]
    fn a_line_with_anything_else_is_not_an_entry() {
        let good = "7\t2026-12-25T09:05:07+07:00\tlog-cleared\t\tuser\tdone\t\t";
        assert!(LogEntry::parse(good).is_some());
        for bad in [
            "",
            "7",
            "x\t2026-12-25T09:05:07+07:00\tlog-cleared\t\tuser\tdone\t\t",
            "7\tyesterday\tlog-cleared\t\tuser\tdone\t\t",
            "7\t2026-12-25T09:05:07+07:00\tlog-cleared\t\tuser\tdone\t\tbí mật",
            "7\t2026-12-25T09:05:07+07:00\tlog-cleared\t\tuser\tdone\t",
            "7\t2026-12-25T09:05:07+07:00\tlog-cleared\tmật khẩu\tuser\tdone\t\t",
        ] {
            assert_eq!(LogEntry::parse(bad), None, "{bad}");
        }
    }
}
