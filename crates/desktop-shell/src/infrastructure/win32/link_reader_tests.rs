//! Looking at real items in a temporary folder of this run.

use std::path::PathBuf;

use super::*;
use crate::domain::shortcut::classify_path;

pub(crate) struct Folder(pub(crate) PathBuf);

impl Folder {
    #[allow(clippy::disallowed_methods, reason = "test folder")]
    pub(crate) fn new() -> Self {
        use std::hash::{BuildHasher, Hasher};
        let unique = std::collections::hash_map::RandomState::new()
            .build_hasher()
            .finish();
        let dir = std::env::temp_dir().join(format!("okey-test-{unique:016x}"));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
    #[allow(clippy::disallowed_methods, reason = "test folder")]
    fn file(&self, name: &str, content: &[u8]) -> String {
        let path = self.0.join(name);
        std::fs::write(&path, content).unwrap();
        path.display().to_string()
    }
}

impl Drop for Folder {
    #[allow(clippy::disallowed_methods, reason = "removes what this test created")]
    fn drop(&mut self) {
        let _gone = std::fs::remove_dir_all(&self.0);
    }
}

/// Writes a `.lnk` the way Windows does.
pub(crate) fn write_link(path: &str, target: &str, icon: Option<(&str, i32)>) {
    let _com = Com::start().unwrap();
    // SAFETY: standard in-process object used on this thread.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
        link.SetPath(&HSTRING::from(target)).unwrap();
        if let Some((file, index)) = icon {
            link.SetIconLocation(&HSTRING::from(file), index).unwrap();
        }
        let file: IPersistFile = link.cast().unwrap();
        file.Save(&HSTRING::from(path), true).unwrap();
    }
}

/// Looks at one item; the pictures are read here instead of in a helper process.
fn look(item: RawItem) -> DroppedItem {
    let here = |paths: &[String]| paths.iter().map(|p| picture_of(p)).collect();
    look_at(vec![item], here).remove(0)
}

fn icon_of(item: DroppedItem) -> Option<IconSource> {
    match item {
        DroppedItem::Path { icon, .. } => icon,
        other => panic!("{other:?}"),
    }
}

#[test]
fn programs_folders_and_missing_files() {
    let folder = Folder::new();
    let exe = folder.file("Công cụ.exe", b"MZ");
    let icon = icon_of(look(RawItem::Path(exe.clone()))).unwrap();
    assert_eq!((icon.file(), icon.index()), (exe.as_str(), 0));
    let dir = folder.0.display().to_string();
    assert!(matches!(
        look(RawItem::Path(dir)),
        DroppedItem::Path {
            is_folder: true,
            icon: None,
            ..
        }
    ));
    let missing = folder.0.join("no.exe").display().to_string();
    assert_eq!(look(RawItem::Path(missing)), DroppedItem::Unreadable);
    for path in ["", r"\\.\pipe\x", "x.exe"] {
        let item = look(RawItem::Path(path.to_owned()));
        assert_eq!(item, DroppedItem::Unsupported, "{path}");
    }
    assert_eq!(look(RawItem::Unsupported), DroppedItem::Unsupported);
}

#[test]
fn a_link_gives_its_own_picture_or_the_one_of_its_target() {
    let folder = Folder::new();
    let target = folder.file("a.exe", b"MZ");
    let link = folder.0.join("A.lnk").display().to_string();
    write_link(&link, &target, None);
    let icon = icon_of(look(RawItem::Path(link.clone()))).unwrap();
    assert!(icon.file().to_lowercase().ends_with("a.exe"));
    write_link(
        &link,
        &target,
        Some((r"%SystemRoot%\System32\shell32.dll", 3)),
    );
    let icon = icon_of(look(RawItem::Path(link.clone()))).unwrap();
    assert!(!icon.file().contains('%'), "{}", icon.file());
    assert!(
        icon.file()
            .to_lowercase()
            .ends_with(r"\system32\shell32.dll")
    );
    assert_eq!(icon.index(), 3);
    assert!(classify_path(&link, false).is_ok());
    // A link to a folder shows a folder; one to a document the picture of its type.
    let dir = folder.0.display().to_string();
    write_link(&link, &dir, None);
    let icon = icon_of(look(RawItem::Path(link.clone()))).unwrap();
    assert!(icon.file().to_lowercase().ends_with("shell32.dll"));
    assert!(icon_of_target(r"\\nas\x\a.exe").is_none());
    let text = icon_of_target(&folder.file("a.txt", b"x"));
    assert!(text.is_none_or(|i| !i.file().ends_with(".txt")));
    let broken = folder.file("broken.lnk", b"not a link");
    assert_eq!(icon_of(look(RawItem::Path(broken))), None);
}

#[test]
fn a_url_file_becomes_a_web_address_with_its_name() {
    let folder = Folder::new();
    let good = folder.file(
        "Trang tôi.url",
        b"[InternetShortcut]\r\nURL=https://a.com/x\r\n",
    );
    assert_eq!(
        look(RawItem::Path(good)),
        DroppedItem::Address {
            url: "https://a.com/x".into(),
            title: Some("Trang tôi".into())
        }
    );
    let empty = folder.file("empty.url", b"");
    assert_eq!(look(RawItem::Path(empty)), DroppedItem::Unreadable);
}

#[test]
fn documents_use_the_picture_registered_for_their_type() {
    let folder = Folder::new();
    let text = folder.file("a.txt", b"x");
    if let Some(icon) = icon_of(look(RawItem::Path(text))) {
        assert!(!icon.file().contains('%'));
    }
    let unknown = folder.file("a.khongcoloainay", b"x");
    let _generic_or_none = icon_of(look(RawItem::Path(unknown)));
    let bare = folder.file("README", b"x");
    assert_eq!(icon_of(look(RawItem::Path(bare))), None);
    assert_eq!(expand("a%khong_co_bien_nay%b"), "a%khong_co_bien_nay%b");
}

#[test]
fn only_links_and_documents_are_asked_about_and_answers_stay_with_their_item() {
    let folder = Folder::new();
    let items = ["a.exe", "b.lnk", "c.txt", "d.bat"].map(|n| folder.file(n, b"MZ"));
    let (link, text) = (items[1].clone(), items[2].clone());
    let mut raw: Vec<_> = items.into_iter().map(RawItem::Path).collect();
    raw.push(RawItem::Path(folder.0.display().to_string()));
    let answer = IconSource::new(r"C:\c.dll", 4);
    let found = look_at(raw, |paths| {
        assert_eq!(paths, [link, text]);
        vec![None, answer.clone()]
    });
    let icons: Vec<_> = found.into_iter().map(icon_of).collect();
    assert!(icons[0].is_some(), "a program brings its own");
    assert_eq!(icons[1..], [None, answer, None, None]);
    // Nothing to ask: no helper is started.
    look_at(vec![RawItem::Unsupported], |_| panic!("not needed"));
}
