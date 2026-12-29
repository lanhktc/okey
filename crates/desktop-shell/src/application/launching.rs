//! Opening a shortcut: the request that only a user action creates, what can go wrong, and the
//! protocol with the short-lived helper process that does it.

use std::fmt;

use crate::domain::launcher::{BOARD_CAPACITY, ShortcutId};
use crate::domain::shortcut::{
    IconSource, ShortcutTarget, TargetKind, classify_address, classify_path,
};

/// Longest request the helper reads, in bytes.
pub const MAX_REQUEST_BYTES: u64 = 16 * 1024;
/// Most pictures asked for at once: more items than a drop ever adds.
pub const MAX_PICTURES: usize = 2 * BOARD_CAPACITY;
/// Longest request for pictures, and longest answer, in bytes.
pub const MAX_PICTURE_BYTES: u64 = 1024 * 1024;

/// Where OKey is published.
const HOME_PAGE: &str = "https://github.com/lanhktc/okey";

/// The page of OKey, for the browser of the user: OKey itself never connects to it.
pub fn home_page() -> Option<ShortcutTarget> {
    classify_address(HOME_PAGE).ok()
}

/// Proof that the user opened a shortcut in the widget. Only this layer creates it, and only
/// while handling that action.
#[derive(Debug)]
pub(super) struct UserClick(pub(super) ());

/// A shortcut the user asked to open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenRequest {
    id: ShortcutId,
    target: ShortcutTarget,
}

impl OpenRequest {
    pub(super) fn new(id: ShortcutId, target: ShortcutTarget, _click: UserClick) -> Self {
        Self { id, target }
    }

    /// Shortcut.
    pub fn id(&self) -> ShortcutId {
        self.id
    }

    /// Target.
    pub fn target(&self) -> &ShortcutTarget {
        &self.target
    }
}

/// Why a shortcut did not open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, thiserror::Error)]
pub enum OpenFailure {
    /// The target is gone.
    #[error("the target does not exist")]
    NotFound,
    /// No program is registered for this kind of file.
    #[error("no program opens this kind of file")]
    NoProgram,
    /// Access denied or blocked by a policy.
    #[error("access denied")]
    Denied,
    /// The user cancelled a question of Windows.
    #[error("cancelled by the user")]
    Cancelled,
    /// Anything else.
    #[error("the target could not be opened")]
    Other,
}

const FAILURES: [(i32, OpenFailure); 5] = [
    (10, OpenFailure::NotFound),
    (11, OpenFailure::NoProgram),
    (12, OpenFailure::Denied),
    (13, OpenFailure::Cancelled),
    (14, OpenFailure::Other),
];

/// Exit code of the helper for a result.
pub fn exit_code(result: Result<(), OpenFailure>) -> i32 {
    match result {
        Ok(()) => 0,
        Err(failure) => FAILURES
            .iter()
            .find(|(_, f)| *f == failure)
            .map_or(14, |(code, _)| *code),
    }
}

/// Result for an exit code; an unknown one (the helper crashed) is a failure.
///
/// # Errors
///
/// The [`OpenFailure`] the helper reported.
pub fn result_of_exit_code(code: i32) -> Result<(), OpenFailure> {
    if code == 0 {
        return Ok(());
    }
    Err(FAILURES
        .iter()
        .find(|(c, _)| *c == code)
        .map_or(OpenFailure::Other, |(_, f)| *f))
}

const KINDS: [(TargetKind, &str); 5] = [
    (TargetKind::AppLink, "link"),
    (TargetKind::Executable, "program"),
    (TargetKind::Folder, "folder"),
    (TargetKind::Document, "document"),
    (TargetKind::WebUrl, "web"),
];

/// Word for a kind, in the shortcut file and in requests.
pub fn kind_word(kind: TargetKind) -> &'static str {
    KINDS
        .iter()
        .find(|(k, _)| *k == kind)
        .map_or("", |(_, w)| *w)
}

/// Kind for a word.
pub fn kind_from_word(word: &str) -> Option<TargetKind> {
    KINDS.iter().find(|(_, w)| *w == word).map(|(k, _)| *k)
}

/// Request for the helper process: kind, line break, path or address. It travels through a
/// private pipe, never on the command line.
pub fn encode_request(target: &ShortcutTarget) -> String {
    format!("{}\n{}", kind_word(target.kind()), target.location())
}

/// Reads a request, classifying the target again; `None` when it is not acceptable.
pub fn decode_request(bytes: &[u8]) -> Option<ShortcutTarget> {
    let (word, location) = std::str::from_utf8(bytes).ok()?.split_once('\n')?;
    ShortcutTarget::of_kind(kind_from_word(word)?, location).ok()
}

/// Request for the pictures of dropped items: one path per line. A path holds no line break
/// (`classify_path` refuses control characters).
pub fn encode_picture_request(paths: &[String]) -> String {
    paths.join("\n")
}

/// The paths of a request, in order; a refused one keeps its place as `None`.
pub fn decode_picture_request(bytes: &[u8]) -> Vec<Option<&str>> {
    let text = std::str::from_utf8(bytes).unwrap_or_default();
    let acceptable = |path: &&str| classify_path(path, false).is_ok();
    let lines = text.split('\n').take(MAX_PICTURES);
    lines.map(|path| Some(path).filter(acceptable)).collect()
}

/// Answer of the helper: one line per path, number and file of the picture, or nothing.
pub fn encode_pictures(pictures: &[Option<IconSource>]) -> String {
    let line = |p: &Option<IconSource>| {
        let picture = p.as_ref();
        picture.map_or_else(String::new, |i| format!("{} {}", i.index(), i.file()))
    };
    pictures.iter().map(line).collect::<Vec<_>>().join("\n")
}

/// Reads the answer for `count` paths. It comes from another process: every picture is
/// checked like one from a file, and what is missing or odd is no picture.
pub fn decode_pictures(bytes: &[u8], count: usize) -> Vec<Option<IconSource>> {
    let text = std::str::from_utf8(bytes).unwrap_or_default();
    let mut pictures: Vec<_> = text
        .split('\n')
        .take(count)
        .map(|line| {
            let (index, file) = line.split_once(' ')?;
            IconSource::new(file, index.parse().ok()?)
        })
        .collect();
    pictures.resize(count, None);
    pictures
}

impl fmt::Display for ShortcutId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::shortcut::classify_address;

    #[test]
    fn requests_survive_the_pipe_and_are_checked_again() {
        for target in [
            classify_path(r"C:\Dự án\Zalo.lnk", false).unwrap(),
            classify_path(r"C:\x.exe", false).unwrap(),
            classify_path(r"C:\x", true).unwrap(),
            classify_path(r"C:\x.docx", false).unwrap(),
            classify_address("https://a.com/ă?b=1").unwrap(),
        ] {
            let bytes = encode_request(&target);
            assert_eq!(decode_request(bytes.as_bytes()), Some(target));
        }
        for bad in [
            &b""[..],
            b"program",
            b"program\nx.exe",
            b"document\nC:\\x.bat",
            b"document\nC:\\x.exe",
            b"web\nfile:///C:/x.exe",
            b"shell\nC:\\x.exe",
            b"program\nC:\\x.exe\n/flag",
            b"program\n\xFF\xFE",
        ] {
            assert_eq!(decode_request(bad), None);
        }
    }

    #[test]
    fn pictures_keep_their_order_and_odd_answers_are_no_pictures() {
        let paths = [r"C:\Dự án\a.lnk".to_owned(), r"C:\b.docx".to_owned()];
        let request = encode_picture_request(&paths);
        assert_eq!(
            decode_picture_request(request.as_bytes()),
            [Some(paths[0].as_str()), Some(paths[1].as_str())]
        );
        assert_eq!(
            decode_picture_request(b"C:\\a.lnk\nx.exe\n\\\\.\\pipe\\x"),
            [Some(r"C:\a.lnk"), None, None]
        );
        assert_eq!(decode_picture_request(b"\xFF"), [None]);
        let many = "C:\\a.lnk\n".repeat(1_000);
        assert_eq!(decode_picture_request(many.as_bytes()).len(), MAX_PICTURES);

        let pictures = [IconSource::new(r"C:\có dấu\a.dll", -7), None];
        let answer = encode_pictures(&pictures);
        assert_eq!(decode_pictures(answer.as_bytes(), 2), pictures);
        assert_eq!(decode_pictures(b"", 2), [None, None]);
        assert_eq!(
            decode_pictures(b"x C:\\a.dll\n0 relative.dll\n\n0 C:\\a.dll", 3),
            [None, None, None],
            "more lines than asked for are dropped"
        );
        assert_eq!(decode_pictures(b"0 C:\\a\xFF.dll", 1), [None]);
    }

    #[test]
    fn every_failure_has_its_own_exit_code() {
        assert_eq!(result_of_exit_code(exit_code(Ok(()))), Ok(()));
        for (_, failure) in FAILURES {
            assert_eq!(result_of_exit_code(exit_code(Err(failure))), Err(failure));
            assert!(!failure.to_string().is_empty());
        }
        for crashed in [1, -1, -1_073_741_819] {
            assert_eq!(result_of_exit_code(crashed), Err(OpenFailure::Other));
        }
        assert_eq!(ShortcutId(7).to_string(), "7");
    }
}
