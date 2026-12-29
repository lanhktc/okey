//! `AppId` — normalized executable file name of the target application.

use std::fmt;

/// Maximum length (in characters) of an application identifier.
const MAX_LEN: usize = 260;

/// Identifier of a target application: the executable file name, lower case, without any
/// directory (a path may contain the Windows user name). Never a window
/// title.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AppId(Box<str>);

impl AppId {
    /// Builds an identifier from an executable name or full image path.
    ///
    /// Keeps only the last path component (`\` or `/`), trims it, lower-cases it. Returns
    /// `None` when nothing usable remains or the name is too long.
    pub fn from_image_path(raw: &str) -> Option<Self> {
        let name = raw.rsplit(['\\', '/']).next().unwrap_or(raw).trim();
        if name.is_empty() || name.chars().count() > MAX_LEN || name.contains(':') {
            return None;
        }
        Some(Self(name.to_lowercase().into_boxed_str()))
    }

    /// The normalized file name.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for AppId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "AppId({})", self.0)
    }
}

impl fmt::Display for AppId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_the_lowercase_file_name() {
        let id = AppId::from_image_path(r"C:\Users\Lan\AppData\Local\Zalo\Zalo.exe").unwrap();
        assert_eq!(id.as_str(), "zalo.exe");
        assert_eq!(
            AppId::from_image_path("/opt/Code/CODE.EXE")
                .unwrap()
                .as_str(),
            "code.exe"
        );
        assert_eq!(
            AppId::from_image_path("  notepad.exe ").unwrap().as_str(),
            "notepad.exe"
        );
    }

    #[test]
    fn rejects_empty_or_unusable_names() {
        assert!(AppId::from_image_path("").is_none());
        assert!(AppId::from_image_path(r"C:\dir\").is_none());
        assert!(AppId::from_image_path("C:").is_none());
        assert!(AppId::from_image_path(&"a".repeat(MAX_LEN + 1)).is_none());
    }

    #[test]
    fn debug_and_display_show_only_the_file_name() {
        let id = AppId::from_image_path(r"D:\Games\Game.exe").unwrap();
        assert_eq!(format!("{id:?}"), "AppId(game.exe)");
        assert_eq!(id.to_string(), "game.exe");
    }
}
