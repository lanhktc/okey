//! Structures that come with a message as a pointer: notifications of the standard controls
//! and requests to draw. They are copied out only when they lie on the stack of this thread.

use windows_sys::Win32::Foundation::LPARAM;
use windows_sys::Win32::System::Threading::GetCurrentThreadStackLimits;
use windows_sys::Win32::UI::Controls::{
    DRAWITEMSTRUCT, NMCUSTOMDRAW, NMHDR, NMITEMACTIVATE, NMLISTVIEW, NMLVDISPINFOW, NMLVKEYDOWN,
};

/// Structures of Windows made of plain numbers and pointers that are not followed: every
/// content of the memory is a valid value.
pub(super) trait Plain: Copy {}

impl Plain for DRAWITEMSTRUCT {}
impl Plain for NMCUSTOMDRAW {}
impl Plain for NMHDR {}
impl Plain for NMITEMACTIVATE {}
impl Plain for NMLISTVIEW {}
impl Plain for NMLVDISPINFOW {}
impl Plain for NMLVKEYDOWN {}

/// Copies the structure a message points to.
///
/// WHY the check: the message carries a bare pointer. Windows refuses to deliver these messages
/// from other processes, or copies the structure first, but OKey does not depend on that: a
/// real one comes from a control of this thread, so its structure lies on this thread's stack,
/// above this call.
pub(super) fn read_own<T: Plain>(lparam: LPARAM) -> Option<T> {
    let (mut low, mut high) = (0_usize, 0_usize);
    // SAFETY: both are valid for writes.
    unsafe { GetCurrentThreadStackLimits(&mut low, &mut high) };
    // The part of the stack in use: what lies below may not even be memory yet.
    let here = 0_u8;
    low = low.max((&raw const here) as usize);
    let start = usize::try_from(lparam).ok()?;
    let end = start.checked_add(size_of::<T>())?;
    if start < low || end > high || !start.is_multiple_of(align_of::<T>()) {
        return None;
    }
    // SAFETY: `start` is aligned, and everything between it and `end` is part of this thread's
    // stack in use by the callers of this function, so the read stays in readable memory; any
    // content is a valid `T` (see `Plain`).
    Some(unsafe { *(start as *const T) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_structures_on_this_stack_are_read() {
        let own = NMCUSTOMDRAW {
            dwItemSpec: 7,
            ..NMCUSTOMDRAW::default()
        };
        let read = read_own::<NMCUSTOMDRAW>((&raw const own) as LPARAM);
        assert_eq!(read.map(|d| d.dwItemSpec), Some(7));
        let heap = Box::new(NMCUSTOMDRAW::default());
        for forged in [
            (&raw const *heap) as LPARAM,
            (&raw const own) as LPARAM + 1,
            0,
            0x1234,
            -1,
            isize::MAX,
            isize::MIN,
        ] {
            assert!(read_own::<NMCUSTOMDRAW>(forged).is_none());
        }
    }
}
