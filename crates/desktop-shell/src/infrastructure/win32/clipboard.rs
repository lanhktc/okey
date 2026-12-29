//! The clipboard, as plain text. Only the window that converts text uses this module, in its
//! own process and only when the user pastes or copies there: the program that receives keys
//! never touches the clipboard.

use std::ptr::{null_mut, slice_from_raw_parts};

use windows_sys::Win32::Foundation::{GlobalFree, HANDLE, HWND};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    SetClipboardData,
};
use windows_sys::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};

use super::wide;
use crate::application::text_tools::ClipboardProblem;

/// Plain text; Windows makes it from every other kind of text.
const CF_UNICODETEXT: u32 = 13;
/// How often OKey tries while another application holds the clipboard…
const ATTEMPTS: u32 = 10;
/// …and the time between: 200 ms in total.
const PAUSE_MS: u64 = 20;

/// The open clipboard; closed on drop.
struct Clipboard;

impl Clipboard {
    #[allow(
        clippy::disallowed_methods,
        reason = "waits a moment for another application, in the process of this window only"
    )]
    fn open(owner: HWND) -> Result<Self, ClipboardProblem> {
        for attempt in 0..ATTEMPTS {
            if attempt > 0 {
                std::thread::sleep(std::time::Duration::from_millis(PAUSE_MS));
            }
            // SAFETY: window of this thread; closed by `drop`.
            if unsafe { OpenClipboard(owner) } != 0 {
                return Ok(Self);
            }
        }
        Err(ClipboardProblem::Busy)
    }
}

impl Drop for Clipboard {
    fn drop(&mut self) {
        // SAFETY: opened by `open` on this thread, closed once.
        unsafe { CloseClipboard() };
    }
}

/// The text in the clipboard, of at most `limit` characters.
pub(super) fn read(owner: HWND, limit: usize) -> Result<String, ClipboardProblem> {
    // SAFETY: plain value.
    if unsafe { IsClipboardFormatAvailable(CF_UNICODETEXT) } == 0 {
        return Err(ClipboardProblem::NoText);
    }
    let _open = Clipboard::open(owner)?;
    // SAFETY: the clipboard is open. The block belongs to it and stays valid until it is closed,
    // which happens after the text was copied.
    unsafe { text_of_block(GetClipboardData(CF_UNICODETEXT), limit) }
}

/// The text in a memory block; null: there is none.
///
/// # Safety
///
/// `block` is null or a memory block that stays valid during the call.
unsafe fn text_of_block(block: HANDLE, limit: usize) -> Result<String, ClipboardProblem> {
    if block.is_null() {
        return Err(ClipboardProblem::NoText);
    }
    // SAFETY: a valid memory block, locked only while it is copied.
    let (start, bytes) = unsafe { (GlobalLock(block), GlobalSize(block)) };
    if start.is_null() {
        return Err(ClipboardProblem::NoText);
    }
    // SAFETY: the block is locked and has `bytes` bytes, aligned for every plain type; it is
    // not read after it is unlocked.
    let units = unsafe { &*slice_from_raw_parts(start.cast::<u16>(), bytes / 2) };
    let text = text_of_units(units, limit);
    // SAFETY: locked above, once.
    unsafe { GlobalUnlock(block) };
    text
}

/// The text up to its end, or up to the end of the block when another application forgot it.
fn text_of_units(units: &[u16], limit: usize) -> Result<String, ClipboardProblem> {
    let text = units.split(|u| *u == 0).next().unwrap_or(&[]);
    // Not even turned into a text when it cannot fit: a character has at most two units.
    if text.len() > 2 * limit {
        return Err(ClipboardProblem::TooLong);
    }
    let text = String::from_utf16_lossy(text);
    if text.is_empty() {
        Err(ClipboardProblem::NoText)
    } else if text.chars().nth(limit).is_some() {
        Err(ClipboardProblem::TooLong)
    } else {
        Ok(text)
    }
}

/// Puts `text` into the clipboard, in place of what was there.
pub(super) fn write(owner: HWND, text: &str) -> Result<(), ClipboardProblem> {
    // Prepared first: the old content is only given up when the new one is ready.
    let block = block_of(text)?;
    let given = Clipboard::open(owner).and_then(|_open| {
        // SAFETY: the clipboard is open. A block that is taken belongs to Windows.
        let taken =
            unsafe { EmptyClipboard() != 0 && !SetClipboardData(CF_UNICODETEXT, block).is_null() };
        taken.then_some(()).ok_or(ClipboardProblem::Busy)
    });
    if given.is_err() {
        // SAFETY: allocated by `block_of` and not taken, so it still belongs to OKey.
        unsafe { GlobalFree(block) };
    }
    given
}

/// A memory block with `text`, as the clipboard wants it.
fn block_of(text: &str) -> Result<HANDLE, ClipboardProblem> {
    let units = wide(text);
    // SAFETY: the new block has room for all units; it is unlocked before anybody else gets it.
    unsafe {
        let block = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2);
        let start = if block.is_null() {
            null_mut()
        } else {
            GlobalLock(block)
        };
        if start.is_null() {
            GlobalFree(block);
            return Err(ClipboardProblem::Busy);
        }
        std::ptr::copy_nonoverlapping(units.as_ptr(), start.cast::<u16>(), units.len());
        GlobalUnlock(block);
        Ok(block)
    }
}

#[cfg(test)]
#[path = "clipboard_tests.rs"]
mod tests;
