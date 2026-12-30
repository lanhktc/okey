//! What a shortcut may point to: classification of dropped items (`DropClassifier`) and the
//! resulting values. The same rules run when an item is
//! dropped, when the board is read from its file, and again before opening.

use std::fmt;

use super::settings::is_disguising;

/// Longest path or address accepted, in characters.
pub const MAX_LOCATION: usize = 2_048;
/// Longest name shown under a shortcut, in characters.
pub const MAX_LABEL: usize = 100;

/// Files that run code or install something when opened: easy to pin by mistake, never needed
/// for a shortcut. `url` files are read when dropped and stored as a web address instead.
/// Not a security boundary: a `.lnk` can point to anything.
const REFUSED_EXTENSIONS: &[&str] = &[
    "appinstaller",
    "application",
    "appref-ms",
    "appx",
    "appxbundle",
    "bat",
    "chm",
    "cmd",
    "com",
    "cpl",
    "hta",
    "inf",
    "jar",
    "jnlp",
    "js",
    "jse",
    "msc",
    "msi",
    "msix",
    "msixbundle",
    "msp",
    "pif",
    "ps1",
    "ps1xml",
    "psd1",
    "psm1",
    "py",
    "pyw",
    "reg",
    "scf",
    "scr",
    "sct",
    "settingcontent-ms",
    "url",
    "vb",
    "vbe",
    "vbs",
    "ws",
    "wsc",
    "wsf",
    "wsh",
];

/// Names Windows reserves for devices, with any extension.
const DEVICE_NAMES: &[&str] = &["con", "prn", "aux", "nul", "conin$", "conout$"];

/// Kind of a shortcut target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TargetKind {
    /// A `.lnk` file.
    AppLink,
    /// An `.exe` file.
    Executable,
    /// A folder.
    Folder,
    /// Any other file, opened by the program registered for it.
    Document,
    /// An `http` or `https` address.
    WebUrl,
}

/// Why an item did not become a shortcut.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DropRejection {
    /// Not a file, folder or web address OKey can point to.
    Unsupported,
    /// A script or an installer.
    ScriptOrInstaller,
    /// Not a plain `http`/`https` address.
    BadAddress,
    /// The item could not be read.
    Unreadable,
    /// The board is full.
    BoardFull,
}

/// What a shortcut opens. Only [`classify_path`] and [`classify_address`] create one.
#[derive(Clone, PartialEq, Eq)]
pub struct ShortcutTarget {
    kind: TargetKind,
    location: String,
}

impl fmt::Debug for ShortcutTarget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // WHY: a path can hold names of people and projects; it never reaches a message by
        // accident.
        f.debug_struct("ShortcutTarget")
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

/// Last part of a path, without trailing separators.
fn file_name(path: &str) -> &str {
    let path = path.trim_end_matches(['\\', '/']);
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

/// Extension in lower case, as Windows sees it: trailing dots and spaces do not count.
fn extension(name: &str) -> Option<String> {
    let name = name.trim_end_matches(['.', ' ']);
    name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase())
}

/// Whether a part of a path is a device (`CON`, `NUL.txt`, `LPT1`).
fn is_device(part: &str) -> bool {
    let stem = part.split('.').next().unwrap_or(part);
    let stem = stem.trim_end().to_lowercase();
    let port = stem
        .strip_prefix("com")
        .or_else(|| stem.strip_prefix("lpt"));
    let mut number = port.unwrap_or("").chars();
    let numbered = matches!(
        (number.next(), number.next()),
        (Some('0'..='9' | '¹' | '²' | '³'), None)
    );
    numbered || DEVICE_NAMES.contains(&stem.as_str())
}

/// Whether a path names another computer (`\\server\share`).
fn is_unc(path: &str) -> bool {
    path.starts_with("\\\\")
}

/// `X:\…` or `\\server\share…`; no device path, no alternate stream, no control character.
fn is_absolute_path(path: &str) -> bool {
    if path.chars().count() > MAX_LOCATION
        || path.contains(is_disguising)
        || path.split('\\').any(is_device)
    {
        return false;
    }
    let mut chars = path.chars();
    let drive = matches!(
        (chars.next(), chars.next(), chars.next()),
        (Some(d), Some(':'), Some('\\')) if d.is_ascii_alphabetic()
    );
    if drive {
        return !chars.any(|c| c == ':');
    }
    let Some(rest) = path.strip_prefix("\\\\") else {
        return false;
    };
    let mut parts = rest.split('\\');
    let server = parts.next().unwrap_or("");
    let share = parts.next().unwrap_or("");
    !matches!(server, "" | "." | "?") && !share.is_empty() && !rest.contains(':')
}

/// Classifies a dropped file or folder.
///
/// # Errors
///
/// [`DropRejection`] when OKey does not point to such items.
pub fn classify_path(path: &str, is_folder: bool) -> Result<ShortcutTarget, DropRejection> {
    // Windows takes both separators; the checks below know one.
    let path = &path.replace('/', "\\");
    if !is_absolute_path(path) {
        return Err(DropRejection::Unsupported);
    }
    let kind = if is_folder {
        TargetKind::Folder
    } else {
        let name = file_name(path);
        if path.ends_with(['\\', '/', '.', ' ']) {
            return Err(DropRejection::Unsupported);
        }
        match extension(name).as_deref() {
            Some(e) if REFUSED_EXTENSIONS.contains(&e) => {
                return Err(DropRejection::ScriptOrInstaller);
            }
            // WHY: asked to open `Tool`, Windows would also try `Tool.bat` and `Tool.exe`.
            None | Some("") => return Err(DropRejection::Unsupported),
            Some("exe") => TargetKind::Executable,
            Some("lnk") => TargetKind::AppLink,
            _ => TargetKind::Document,
        }
    };
    Ok(ShortcutTarget {
        kind,
        location: path.to_owned(),
    })
}

/// Classifies a web address: `http`/`https` with a host, without a user name, spaces, quotes
/// or control characters.
///
/// # Errors
///
/// [`DropRejection::BadAddress`].
pub fn classify_address(address: &str) -> Result<ShortcutTarget, DropRejection> {
    let address = address.trim();
    let bad =
        |c: char| c.is_whitespace() || is_disguising(c) || matches!(c, '"' | '\\' | '<' | '>');
    let host = web_host(address);
    let plain = address.chars().count() <= MAX_LOCATION && !address.contains(bad);
    if !plain || host.is_none_or(|h| h.is_empty() || h.contains('@')) {
        return Err(DropRejection::BadAddress);
    }
    Ok(ShortcutTarget {
        kind: TargetKind::WebUrl,
        location: address.to_owned(),
    })
}

/// The part between `://` and the path, for `http` and `https` only.
fn web_host(address: &str) -> Option<&str> {
    let (scheme, rest) = address.split_once("://")?;
    let known = scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https");
    let host = rest.split(['/', '?', '#']).next()?;
    known.then_some(host)
}

/// A page title without the number of news before it, as in "(3) Facebook". Longer numbers
/// belong to the name: "(500) Days of Summer".
fn without_count(title: &str) -> &str {
    let count = title.strip_prefix('(').and_then(|t| t.split_once(')'));
    let Some((count, rest)) = count else {
        return title;
    };
    let digits = count.strip_suffix('+').unwrap_or(count);
    let is_count = matches!(digits.len(), 1..=2) && digits.bytes().all(|b| b.is_ascii_digit());
    let rest = rest.trim_start();
    if is_count && !rest.is_empty() {
        rest
    } else {
        title
    }
}

/// Whether dropped text looks like a web address at all (any other text is not a shortcut).
pub fn looks_like_address(text: &str) -> bool {
    web_host(text.trim()).is_some()
}

/// The address inside a `.url` file.
pub fn address_in_url_file(content: &str) -> Option<&str> {
    let mut inside = false;
    content.lines().map(str::trim).find_map(|line| {
        if line.starts_with('[') {
            inside = line.eq_ignore_ascii_case("[InternetShortcut]");
        }
        let (key, value) = line.split_once('=')?;
        (inside && key.trim().eq_ignore_ascii_case("URL")).then(|| value.trim())
    })
}

impl ShortcutTarget {
    /// Classifies again a target of a known kind (from the file, or before opening).
    ///
    /// # Errors
    ///
    /// [`DropRejection`] when it is not, or no longer, acceptable as that kind.
    pub fn of_kind(kind: TargetKind, location: &str) -> Result<Self, DropRejection> {
        let target = match kind {
            TargetKind::WebUrl => classify_address(location)?,
            TargetKind::Folder => classify_path(location, true)?,
            TargetKind::AppLink | TargetKind::Executable | TargetKind::Document => {
                classify_path(location, false)?
            }
        };
        if target.kind == kind {
            Ok(target)
        } else {
            Err(DropRejection::Unsupported)
        }
    }

    /// Kind.
    pub fn kind(&self) -> TargetKind {
        self.kind
    }

    /// Path or address. Only for opening, checking and storing — not for messages.
    pub fn location(&self) -> &str {
        &self.location
    }

    /// Whether even looking at the target would contact another computer. A mapped drive is
    /// recognized by the Windows layer.
    pub fn is_network_path(&self) -> bool {
        self.kind != TargetKind::WebUrl && is_unc(&self.location)
    }

    /// Name from the title of the page a browser sent along; `None` when it says nothing.
    pub fn page_label(&self, title: &str) -> Option<ShortcutLabel> {
        let title = without_count(title.trim());
        let label = ShortcutLabel::new(title)?;
        // Without a title of its own a page has its address as title, often without `https://`.
        let bare = |text: &str| {
            let rest = text.split_once("://").map_or(text, |(_, rest)| rest);
            rest.trim_end_matches('/').to_lowercase()
        };
        // The whole title: a label is shorter than a long address.
        let is_address = looks_like_address(title) || bare(title) == bare(&self.location);
        (!is_address).then_some(label)
    }

    /// The picture of a web shortcut.
    pub fn site_mark(&self) -> Option<SiteMark> {
        let host = web_host(&self.location).filter(|_| self.kind == TargetKind::WebUrl)?;
        let host = host.to_lowercase();
        let host = host.split(':').next().unwrap_or_default();
        let host = host.strip_prefix("www.").unwrap_or(host);
        let letter = host.chars().find(|c| c.is_alphanumeric()).unwrap_or('?');
        // FNV-1a: the same color after every start, unlike the hashes of the standard library.
        let hash = host.bytes().fold(0x811C_9DC5_u32, |hash, byte| {
            (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
        });
        let tone = (hash ^ (hash >> 16)) % u32::from(SITE_TONES);
        Some(SiteMark {
            letter: letter.to_uppercase().next().unwrap_or(letter),
            tone: u8::try_from(tone).unwrap_or(0),
        })
    }

    /// Name shown until the user picks another one: file name without extension, or host.
    pub fn default_label(&self) -> ShortcutLabel {
        let name = match self.kind {
            TargetKind::WebUrl => {
                let host = web_host(&self.location).unwrap_or("");
                host.strip_prefix("www.").unwrap_or(host)
            }
            TargetKind::Folder => file_name(&self.location),
            TargetKind::AppLink | TargetKind::Executable | TargetKind::Document => {
                let name = file_name(&self.location);
                name.rsplit_once('.')
                    .map_or(name, |(stem, _)| if stem.is_empty() { name } else { stem })
            }
        };
        ShortcutLabel::new(name).unwrap_or_else(|| ShortcutLabel(String::from("?")))
    }
}

/// The picture of a web shortcut: a letter on a color. Both follow from the host, so nothing is
/// asked for on the network and nothing is stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SiteMark {
    /// First letter or digit of the host, as a capital.
    pub letter: char,
    /// Which color, below [`SITE_TONES`].
    pub tone: u8,
}

/// Number of colors of a [`SiteMark`].
pub const SITE_TONES: u8 = 8;

/// Name of a shortcut: not empty, at most [`MAX_LABEL`] characters, nothing invisible.
#[derive(Clone, PartialEq, Eq)]
pub struct ShortcutLabel(String);

impl fmt::Debug for ShortcutLabel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // A name can tell as much as a path.
        f.write_str("ShortcutLabel(..)")
    }
}

impl ShortcutLabel {
    /// A label from any text; `None` when nothing visible is left.
    pub fn new(text: &str) -> Option<Self> {
        let clean: String = text
            .chars()
            .filter(|c| !is_disguising(*c))
            .take(MAX_LABEL)
            .collect();
        let clean = clean.trim();
        (!clean.is_empty()).then(|| Self(clean.to_owned()))
    }

    /// Text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Where the picture of a shortcut comes from: a file on this computer and an index in it.
/// Found once, when the item is dropped; the picture itself is not stored.
#[derive(Clone, PartialEq, Eq)]
pub struct IconSource {
    file: String,
    index: i32,
}

impl fmt::Debug for IconSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IconSource")
            .field("index", &self.index)
            .finish_non_exhaustive()
    }
}

impl IconSource {
    /// A source; `None` for a file on another computer (drawing the widget must not contact
    /// it) or a path that is not absolute.
    pub fn new(file: &str, index: i32) -> Option<Self> {
        (is_absolute_path(file) && !is_unc(file)).then(|| Self {
            file: file.to_owned(),
            index,
        })
    }

    /// Reads the `path,index` form used by the Windows registry.
    pub fn from_registry(text: &str) -> Option<Self> {
        let text = text.trim().trim_matches('"');
        match text.rsplit_once(',') {
            Some((file, index)) => match index.trim().parse() {
                Ok(index) => Self::new(file.trim().trim_matches('"'), index),
                Err(_) => Self::new(text, 0),
            },
            None => Self::new(text, 0),
        }
    }

    /// File.
    pub fn file(&self) -> &str {
        &self.file
    }

    /// Index as Windows counts it (negative: resource number).
    pub fn index(&self) -> i32 {
        self.index
    }
}

/// Whether the target is there. Never stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShortcutHealth {
    /// It exists.
    Ok,
    /// It is gone.
    Broken,
    /// On another computer: only looked at when the user opens it.
    NotChecked,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(path: &str) -> Result<TargetKind, DropRejection> {
        classify_path(path, false).map(|t| t.kind())
    }

    #[test]
    fn files_are_classified_by_the_extension_windows_would_use() {
        assert_eq!(kind(r"C:\Apps\Zalo.EXE"), Ok(TargetKind::Executable));
        assert_eq!(kind(r"C:\Users\a\Zalo.lnk"), Ok(TargetKind::AppLink));
        assert_eq!(kind(r"D:\báo cáo.docx"), Ok(TargetKind::Document));
        for ext in REFUSED_EXTENSIONS {
            for name in [
                format!(r"C:\x.{ext}"),
                format!(r"C:\x.TXT.{}", ext.to_uppercase()),
            ] {
                assert_eq!(kind(&name), Err(DropRejection::ScriptOrInstaller), "{name}");
            }
        }
        // Windows ignores trailing dots and spaces, so these would run as scripts.
        for trick in [r"C:\x.bat.", r"C:\x.bat ", r"C:\x.bat . ."] {
            assert!(kind(trick).is_err(), "{trick:?}");
        }
    }

    #[test]
    fn a_file_windows_would_complete_or_run_by_itself_is_refused() {
        // Without an extension Windows looks for `Tool.bat` and `Tool.exe` beside it.
        assert_eq!(kind(r"D:\Tool"), Err(DropRejection::Unsupported));
        assert_eq!(kind(r"D:\Tool."), Err(DropRejection::Unsupported));
        for ext in [
            "url",
            "msc",
            "appinstaller",
            "application",
            "py",
            "scf",
            "inf",
            "chm",
        ] {
            let path = format!(r"C:\x.{ext}");
            assert_eq!(kind(&path), Err(DropRejection::ScriptOrInstaller), "{ext}");
        }
        for device in [r"C:\x\CON", r"C:\nul.txt", r"C:\LPT1\x.txt", r"C:\com¹.txt"] {
            assert_eq!(kind(device), Err(DropRejection::Unsupported), "{device}");
        }
        for device in [r"\\./pipe\x.txt", r"\\?/UNC\a\b.txt", "//./pipe/x.txt"] {
            assert_eq!(kind(device), Err(DropRejection::Unsupported), "{device}");
        }
        let forward = classify_path("C:/a/b.txt", false).unwrap();
        assert_eq!(forward.location(), r"C:\a\b.txt");
        assert!(
            classify_path("//nas/x/a.txt", false)
                .unwrap()
                .is_network_path()
        );
    }

    #[test]
    fn only_plain_absolute_paths_are_accepted() {
        for bad in [
            "",
            "x.exe",
            r"..\x.exe",
            r"\x.exe",
            "C:x.exe",
            r"\\.\PhysicalDrive0",
            r"\\?\C:\x.exe",
            r"\\server",
            r"\\server\",
            r"C:\a.txt:hidden.exe",
            "C:\\a\u{202E}exe.txt",
            "C:\\a\0.exe",
            "https://example.com/x.exe",
            r"C:\",
        ] {
            assert_eq!(kind(bad), Err(DropRejection::Unsupported), "{bad:?}");
        }
        let long = format!(r"C:\{}", "a".repeat(MAX_LOCATION));
        assert_eq!(kind(&long), Err(DropRejection::Unsupported));
        assert_eq!(kind(r"\\server\share\x.exe"), Ok(TargetKind::Executable));
        let folder = classify_path(r"C:\", true).unwrap();
        assert_eq!(folder.kind(), TargetKind::Folder);
        assert_eq!(folder.default_label().as_str(), "C:");
    }

    #[test]
    fn web_addresses_must_be_plain_http() {
        for good in [
            "https://vi.wikipedia.org/wiki/Tiếng_Việt?x=1#a",
            "HTTP://localhost:8080",
            " https://example.com ",
        ] {
            assert!(classify_address(good).is_ok(), "{good}");
        }
        for bad in [
            "",
            "example.com",
            "ftp://example.com",
            "file:///C:/x.exe",
            "javascript:alert(1)",
            "https://",
            "https:///path",
            "https://user:pw@example.com",
            "https://bank.com@evil.com/",
            "https://a.com/\" --flag",
            "https://a.com/a b",
            "https://a.com\\@b.com",
            "https://a.com/\u{202E}",
        ] {
            assert_eq!(
                classify_address(bad),
                Err(DropRejection::BadAddress),
                "{bad:?}"
            );
        }
        assert!(looks_like_address(" https://a.com") && !looks_like_address("ghi chú"));
    }

    #[test]
    fn the_address_of_a_url_file_is_found_in_its_own_section() {
        let text = "[Other]\r\nURL=https://no.example\r\n[internetshortcut]\r\nIconIndex=0\r\nurl = https://a.com/x=1 \r\n";
        assert_eq!(address_in_url_file(text), Some("https://a.com/x=1"));
        assert_eq!(address_in_url_file("URL=https://a.com"), None);
        assert_eq!(address_in_url_file(""), None);
    }

    #[test]
    fn a_target_of_another_kind_than_stored_is_refused() {
        assert!(ShortcutTarget::of_kind(TargetKind::Folder, r"C:\x").is_ok());
        assert!(ShortcutTarget::of_kind(TargetKind::WebUrl, "https://a.com").is_ok());
        assert!(ShortcutTarget::of_kind(TargetKind::AppLink, r"C:\x.lnk").is_ok());
        for (kind, location) in [
            (TargetKind::Document, r"C:\x.exe"),
            (TargetKind::Document, r"C:\x.bat"),
            (TargetKind::Executable, "https://a.com/x.exe"),
            (TargetKind::WebUrl, r"C:\x.exe"),
        ] {
            assert!(
                ShortcutTarget::of_kind(kind, location).is_err(),
                "{location}"
            );
        }
    }

    #[test]
    fn labels_come_from_the_name_and_paths_stay_out_of_debug_output() {
        let label = |t: ShortcutTarget| t.default_label().as_str().to_owned();
        assert_eq!(
            label(classify_path(r"C:\a\Zalo PC.lnk", false).unwrap()),
            "Zalo PC"
        );
        assert_eq!(
            label(classify_path(r"C:\a\.gitignore", false).unwrap()),
            ".gitignore"
        );
        assert_eq!(
            label(classify_path(r"C:\a\Tài liệu\", true).unwrap()),
            "Tài liệu"
        );
        assert_eq!(
            label(classify_address("https://www.example.com/x").unwrap()),
            "example.com"
        );
        let secret = classify_path(r"C:\Users\someone\x.exe", false).unwrap();
        let icon = IconSource::new(r"C:\Users\someone\x.exe", 0).unwrap();
        assert!(!format!("{secret:?}{icon:?}").contains("someone"));
        assert!(ShortcutLabel::new(" \u{200B}\n ").is_none());
        let long = ShortcutLabel::new(&"ă".repeat(300)).unwrap();
        assert_eq!(long.as_str().chars().count(), MAX_LABEL);
        assert!(!format!("{long:?}").contains('ă'), "names stay out as well");
    }

    #[test]
    fn pictures_are_only_read_from_this_computer() {
        assert!(
            classify_path(r"\\nas\x\a.exe", false)
                .unwrap()
                .is_network_path()
        );
        assert!(!classify_path(r"C:\a.exe", false).unwrap().is_network_path());
        assert!(!classify_address("https://a.com").unwrap().is_network_path());
        assert!(IconSource::new(r"\\nas\x\a.exe", 0).is_none());
        let icon = IconSource::from_registry(r#""C:\a,b\x.dll",-12"#).unwrap();
        assert_eq!((icon.file(), icon.index()), (r"C:\a,b\x.dll", -12));
        assert_eq!(IconSource::from_registry(r"C:\x.ico").unwrap().index(), 0);
        assert_eq!(IconSource::from_registry("%1"), None);
    }
}
