//! Looks at a dropped item once: folder or file, what a `.lnk` or `.url` holds, where its
//! picture is. Runs on a short-lived thread, because a path may lead to a slow network.
//!
//! What a `.lnk` holds and which picture a type of file has is read by the helper process
//! (`opener`): the parts of Windows needed for that would stay in OKey until it ends — 41
//! handles measured.

#![allow(
    clippy::disallowed_types,
    reason = "reads the .url file the user dropped, nothing else"
)]

use std::io::Read;
use std::path::Path;

use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoUninitialize, IPersistFile, STGM_READ,
};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
use windows_core::{HSTRING, Interface};
use windows_sys::Win32::UI::Shell::{
    ASSOCF_NONE, ASSOCSTR_DEFAULTICON, AssocQueryStringW, DoEnvironmentSubstW,
};

use super::drop_target::RawItem;
use super::{system, wide};
use crate::application::widget::DroppedItem;
use crate::domain::shortcut::{IconSource, address_in_url_file, classify_path};

/// Largest `.url` file read.
const MAX_URL_FILE: u64 = 64 * 1024;
/// Room for a path returned by Windows.
const PATH_UNITS: usize = 1_024;

/// Looks at dropped items. `pictures` finds the pictures of links and documents, one answer
/// for each path, in the same order.
pub(super) fn look_at(
    items: Vec<RawItem>,
    pictures: impl FnOnce(&[String]) -> Vec<Option<IconSource>>,
) -> Vec<DroppedItem> {
    let mut found: Vec<_> = items.into_iter().map(look_at_one).collect();
    let wanted: Vec<_> = found.iter().filter_map(without_picture).collect();
    if !wanted.is_empty() {
        let missing = found.iter_mut().filter(|i| without_picture(i).is_some());
        for (item, picture) in missing.zip(pictures(&wanted)) {
            if let DroppedItem::Path { icon, .. } = item {
                *icon = picture;
            }
        }
    }
    found
}

/// Path of a link or a document: its picture has to be found.
fn without_picture(item: &DroppedItem) -> Option<String> {
    match item {
        DroppedItem::Path {
            path,
            is_folder: false,
            icon: None,
        } => classify_path(path, false).is_ok().then(|| path.clone()),
        _ => None,
    }
}

/// Picture of a link or a document. Only called in the helper process.
pub(super) fn picture_of(path: &str) -> Option<IconSource> {
    match extension_of(Path::new(path)).as_str() {
        "lnk" => icon_of_link(path),
        other => icon_of_type(other),
    }
}

fn extension_of(file: &Path) -> String {
    let extension = file.extension().map(|e| e.to_string_lossy().to_lowercase());
    extension.unwrap_or_default()
}

fn look_at_one(item: RawItem) -> DroppedItem {
    match item {
        RawItem::Unsupported => DroppedItem::Unsupported,
        RawItem::Address { url, title } => DroppedItem::Address { url, title },
        RawItem::Path(path) => look_at_path(path),
    }
}

fn look_at_path(path: String) -> DroppedItem {
    // By its form first: a pipe or a device is not even looked at. An item on a network drive
    // is: the user is dragging it from there right now.
    if classify_path(&path, true).is_err() {
        return DroppedItem::Unsupported;
    }
    let file = Path::new(&path);
    let Ok(facts) = file.metadata() else {
        return DroppedItem::Unreadable;
    };
    let extension = extension_of(file);
    if facts.is_file() && extension == "url" {
        let title = file.file_stem().map(|s| s.to_string_lossy().into_owned());
        return match read_url_file(file) {
            Some(url) => DroppedItem::Address { url, title },
            None => DroppedItem::Unreadable,
        };
    }
    // A program has its picture inside; the others are asked for together, later.
    let icon = (facts.is_file() && extension == "exe")
        .then(|| IconSource::new(&path, 0))
        .flatten();
    DroppedItem::Path {
        path,
        is_folder: facts.is_dir(),
        icon,
    }
}

fn read_url_file(file: &Path) -> Option<String> {
    let mut bytes = Vec::new();
    std::fs::File::open(file)
        .ok()?
        .take(MAX_URL_FILE)
        .read_to_end(&mut bytes)
        .ok()?;
    address_in_url_file(&String::from_utf8_lossy(&bytes)).map(str::to_owned)
}

/// Text up to the terminator.
fn until_end(units: &[u16]) -> String {
    let text: Vec<u16> = units.iter().copied().take_while(|c| *c != 0).collect();
    String::from_utf16_lossy(&text)
}

/// Replaces `%SystemRoot%` and the like.
fn expand(text: &str) -> String {
    if !text.contains('%') {
        return text.to_owned();
    }
    let mut buffer = vec![0_u16; PATH_UNITS];
    for (slot, unit) in buffer
        .iter_mut()
        .zip(text.encode_utf16())
        .take(PATH_UNITS - 1)
    {
        *slot = unit;
    }
    // SAFETY: the buffer is NUL-terminated and valid for the size given; the text is replaced
    // in place, and left alone when the result does not fit.
    unsafe { DoEnvironmentSubstW(buffer.as_mut_ptr(), u32::try_from(PATH_UNITS).unwrap_or(0)) };
    until_end(&buffer)
}

/// Balances `CoInitializeEx` on this thread.
struct Com;

impl Com {
    fn start() -> Option<Self> {
        // SAFETY: balanced in `drop`, on the same thread.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
            .is_ok()
            .then_some(Self)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: balances the successful call in `start`.
        unsafe { CoUninitialize() };
    }
}

/// Picture of a `.lnk`: its own, or the one of its target. The target is not searched for
/// when it is missing.
fn icon_of_link(path: &str) -> Option<IconSource> {
    let _com = Com::start()?;
    // SAFETY: standard in-process object, used and released on this thread before COM is
    // closed; the buffers are passed with their size.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let file: IPersistFile = link.cast().ok()?;
        file.Load(&HSTRING::from(path), STGM_READ).ok()?;
        let mut buffer = vec![0_u16; PATH_UNITS];
        let mut index = 0;
        if link.GetIconLocation(&mut buffer, &mut index).is_ok() {
            let icon = IconSource::new(&expand(&until_end(&buffer)), index);
            if icon.is_some() {
                return icon;
            }
        }
        buffer.fill(0);
        link.GetPath(&mut buffer, std::ptr::null_mut(), 0).ok()?;
        icon_of_target(&until_end(&buffer))
    }
}

/// Picture for what a link points to. A target on another computer is not looked at.
fn icon_of_target(target: &str) -> Option<IconSource> {
    let own = IconSource::new(target, 0).filter(|_| !system::leads_elsewhere(target))?;
    let path = Path::new(target);
    if path.is_dir() {
        // Number of the folder picture in this file of Windows.
        let file = system::system_folder()?.join("shell32.dll");
        return IconSource::new(&file.display().to_string(), 3);
    }
    let extension = path.extension()?.to_string_lossy().to_lowercase();
    match extension.as_str() {
        "exe" | "dll" | "ico" => Some(own),
        other => icon_of_type(other),
    }
}

/// Picture registered for a type of file.
fn icon_of_type(extension: &str) -> Option<IconSource> {
    if extension.is_empty() {
        return None;
    }
    let extension = wide(&format!(".{extension}"));
    let mut buffer = vec![0_u16; PATH_UNITS];
    let mut length = u32::try_from(PATH_UNITS).unwrap_or(0);
    // SAFETY: NUL-terminated extension; the buffer is valid for `length` units.
    let result = unsafe {
        AssocQueryStringW(
            ASSOCF_NONE,
            ASSOCSTR_DEFAULTICON,
            extension.as_ptr(),
            std::ptr::null(),
            buffer.as_mut_ptr(),
            &mut length,
        )
    };
    (result == 0)
        .then(|| IconSource::from_registry(&expand(&until_end(&buffer))))
        .flatten()
}

#[cfg(test)]
#[path = "link_reader_tests.rs"]
pub(super) mod tests;
