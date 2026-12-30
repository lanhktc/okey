//! Receives items dragged from other windows, through OLE because web addresses dragged from
//! a browser come no other way. Loaded with the widget, after it appeared: OLE leaves threads
//! and handles behind, which somebody who never opens the widget does not pay for.

use std::mem::ManuallyDrop;
use std::ptr::null_mut;

use windows::Win32::Foundation::{HWND as ComHwnd, POINTL, S_OK};
use windows::Win32::System::Com::{
    DVASPECT_CONTENT, FORMATETC, IDataObject, STGMEDIUM, TYMED_HGLOBAL,
};
use windows::Win32::System::Ole::{
    DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_NONE, IDropTarget, IDropTarget_Impl,
    OleInitialize, OleUninitialize, RegisterDragDrop, ReleaseStgMedium, RevokeDragDrop,
};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows_core::{Ref, implement};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};

use super::{host, wide};
use crate::domain::launcher::BOARD_CAPACITY;
use crate::domain::shortcut::{MAX_LOCATION, looks_like_address};

/// Standard clipboard formats.
const CF_UNICODETEXT: u16 = 13;
const CF_HDROP: u16 = 15;
/// Most items looked at in one drop: more than fit on the board.
const MAX_ITEMS: usize = 2 * BOARD_CAPACITY;
/// Most of the title of a page that is read; its shortcut shows less.
const MAX_TITLE_UNITS: usize = 1_024;
/// Header of a CF_HDROP block.
const HDROP_HEADER_BYTES: u32 = 20;
/// Most of a CF_HDROP block that is read.
const MAX_HDROP_UNITS: usize = MAX_ITEMS * (MAX_LOCATION + 1);

/// A dropped item as it arrived; it is looked at on another thread.
#[derive(Clone, PartialEq, Eq)]
pub(super) enum RawItem {
    Path(String),
    Address { url: String, title: Option<String> },
    Unsupported,
}

/// The registration of a window; withdrawn on drop, before the window is destroyed.
pub(super) struct DropArea {
    window: HWND,
}

impl DropArea {
    /// Starts accepting drops on `window`.
    pub(super) fn open(window: HWND) -> Option<Self> {
        // SAFETY: single-threaded use on the UI thread, balanced in `drop`.
        if unsafe { OleInitialize(None) }.is_err() {
            return None;
        }
        let target: IDropTarget = Target.into();
        // SAFETY: valid window of this thread; OLE keeps its own reference to the target.
        if unsafe { RegisterDragDrop(ComHwnd(window), &target) }.is_err() {
            // SAFETY: balances the call above.
            unsafe { OleUninitialize() };
            return None;
        }
        Some(Self { window })
    }
}

impl Drop for DropArea {
    fn drop(&mut self) {
        // SAFETY: registered by `open` on this thread; both calls are balanced.
        unsafe {
            let _gone = RevokeDragDrop(ComHwnd(self.window));
            OleUninitialize();
        }
    }
}

#[implement(IDropTarget)]
struct Target;

/// What to answer: OKey only points to the item, it never moves or copies it.
fn answer(allowed: DROPEFFECT) -> DROPEFFECT {
    if allowed.0 & DROPEFFECT_LINK.0 != 0 {
        DROPEFFECT_LINK
    } else if allowed.0 & DROPEFFECT_COPY.0 != 0 {
        DROPEFFECT_COPY
    } else {
        DROPEFFECT_NONE
    }
}

/// Replaces the effects the source allows by the answer.
fn reply(effect: *mut DROPEFFECT) {
    if !effect.is_null() {
        // SAFETY: OLE passes a pointer valid for reads and writes during the call.
        unsafe { *effect = answer(*effect) };
    }
}

impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(
        &self,
        data: Ref<'_, IDataObject>,
        _keys: MODIFIERKEYS_FLAGS,
        _point: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> windows_core::Result<()> {
        reply(effect);
        let may_fit = data.as_ref().is_some_and(may_fit);
        host::with_widget(|w| w.item_over(may_fit));
        Ok(())
    }

    fn DragOver(
        &self,
        _keys: MODIFIERKEYS_FLAGS,
        _point: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> windows_core::Result<()> {
        reply(effect);
        Ok(())
    }

    fn DragLeave(&self) -> windows_core::Result<()> {
        host::with_widget(|w| w.item_over(false));
        Ok(())
    }

    fn Drop(
        &self,
        data: Ref<'_, IDataObject>,
        _keys: MODIFIERKEYS_FLAGS,
        _point: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> windows_core::Result<()> {
        reply(effect);
        host::with_widget(|w| w.item_over(false));
        if let Some(data) = data.as_ref() {
            host::dropped(read(data));
        }
        Ok(())
    }
}

/// Format of a web address dragged from a browser; 0 when Windows does not know it.
fn address_format() -> u16 {
    format_named("UniformResourceLocatorW")
}

/// The same with the title of the page: address, line feed, title. Firefox and the browsers
/// made of Chromium send it.
fn page_format() -> u16 {
    format_named("text/x-moz-url")
}

fn format_named(name: &str) -> u16 {
    let name = wide(name);
    // SAFETY: NUL-terminated name that outlives the call.
    u16::try_from(unsafe { RegisterClipboardFormatW(name.as_ptr()) }).unwrap_or(0)
}

/// One format as a memory block.
fn as_block(format: u16) -> FORMATETC {
    FORMATETC {
        cfFormat: format,
        ptd: null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        #[allow(clippy::cast_sign_loss, reason = "small positive constant")]
        tymed: TYMED_HGLOBAL.0 as u32,
    }
}

/// Whether the item offers something a shortcut can be made of. Only the kinds of data are
/// asked for: nothing of the content is read before the user drops it.
fn may_fit(data: &IDataObject) -> bool {
    [CF_HDROP, address_format(), page_format(), CF_UNICODETEXT]
        .into_iter()
        .filter(|format| *format != 0)
        // SAFETY: complete description, read during the call.
        .any(|format| unsafe { data.QueryGetData(&as_block(format)) } == S_OK)
}

/// Files first, then a web address with the title of its page, then text that is a web address.
pub(super) fn read(data: &IDataObject) -> Vec<RawItem> {
    let files = with_format(data, CF_HDROP, file_names).unwrap_or_default();
    if !files.is_empty() {
        return files.into_iter().map(RawItem::Path).collect();
    }
    let page = with_format(data, page_format(), page_in).flatten();
    let (page_url, title) = page.unzip();
    let title = title.flatten();
    let address = with_format(data, address_format(), text_in)
        .flatten()
        .or(page_url)
        .or_else(|| with_format(data, CF_UNICODETEXT, text_in).flatten())
        .filter(|t| looks_like_address(t));
    let item = address.map(|url| RawItem::Address { url, title });
    vec![item.unwrap_or(RawItem::Unsupported)]
}

/// Asks for one format as a memory block and hands the block to `f`.
fn with_format<R>(
    data: &IDataObject,
    format: u16,
    f: impl FnOnce(*mut core::ffi::c_void) -> R,
) -> Option<R> {
    if format == 0 {
        return None;
    }
    let wanted = as_block(format);
    // SAFETY: complete description; the source fills a medium that is released below.
    let medium: STGMEDIUM = unsafe { data.GetData(&wanted) }.ok()?;
    let mut medium = ManuallyDrop::new(medium);
    #[allow(clippy::cast_sign_loss, reason = "small positive constant")]
    let is_block = medium.tymed == TYMED_HGLOBAL.0 as u32;
    // SAFETY: the active field of the union for this kind of medium; the block is valid until
    // the medium is released, once, after `f`.
    unsafe {
        let block = medium.u.hGlobal.0;
        let result = (is_block && !block.is_null()).then(|| f(block));
        ReleaseStgMedium(&mut *medium);
        result
    }
}

/// The 16-bit units of a memory block, at most `limit`. The size Windows knows is respected,
/// whatever the program that filled the block wrote into it.
fn units_of(block: *mut core::ffi::c_void, limit: usize) -> Option<Vec<u16>> {
    // SAFETY: valid memory block; it stays locked while read, and never more units are read
    // than it holds. The block may start at any address, hence the unaligned reads.
    unsafe {
        let count = (GlobalSize(block) / 2).min(limit);
        let start = GlobalLock(block).cast::<u16>();
        if start.is_null() {
            return None;
        }
        let units = (0..count).map(|i| start.add(i).read_unaligned()).collect();
        GlobalUnlock(block);
        Some(units)
    }
}

/// Names in a CF_HDROP block (`DROPFILES`: offset of the names, point, flag, wide flag; then
/// the names, each with its terminator, and an empty one).
///
/// WHY not `DragQueryFileW`: it follows the offset without checking it, and the block comes
/// from another program; a wrong one ends OKey.
fn file_names(block: *mut core::ffi::c_void) -> Vec<String> {
    let units = units_of(block, MAX_HDROP_UNITS).unwrap_or_default();
    let number = |at: usize| {
        let low = units.get(at).copied().map(u32::from);
        let high = units.get(at + 1).copied().map(u32::from);
        Some(low? | high? << 16)
    };
    let (Some(offset), Some(wide_names)) = (number(0), number(8)) else {
        return Vec::new();
    };
    // Names in the old one-byte encoding: no program of today sends them.
    if wide_names == 0 || offset < HDROP_HEADER_BYTES || !offset.is_multiple_of(2) {
        return Vec::new();
    }
    let start = usize::try_from(offset / 2).unwrap_or(usize::MAX);
    let names = units.get(start..).unwrap_or(&[]);
    names
        .split(|unit| *unit == 0)
        .take_while(|name| !name.is_empty())
        .take(MAX_ITEMS)
        // An invalid name keeps its place, so that it is reported.
        .map(|name| String::from_utf16(name).unwrap_or_default())
        .collect()
}

/// Address and title in a block of [`page_format`]. A broken title does not cost the address.
fn page_in(block: *mut core::ffi::c_void) -> Option<(String, Option<String>)> {
    let units = units_of(block, MAX_LOCATION + MAX_TITLE_UNITS)?;
    let mut lines = units
        .split(|unit| *unit == 0)
        .next()?
        .split(|unit| *unit == u16::from(b'\n'));
    let address = String::from_utf16(lines.next()?).ok()?.trim().to_owned();
    let title = lines.next().map(String::from_utf16_lossy);
    let title = title.map(|t| t.trim().to_owned()).filter(|t| !t.is_empty());
    Some((address, title))
}

/// UTF-16 text in a memory block, up to its terminator.
fn text_in(block: *mut core::ffi::c_void) -> Option<String> {
    let mut units = units_of(block, MAX_LOCATION + 1)?;
    let end = units.iter().position(|unit| *unit == 0);
    units.truncate(end.unwrap_or(units.len()));
    String::from_utf16(&units).ok()
}

#[cfg(test)]
#[path = "drop_target_tests.rs"]
mod tests;
