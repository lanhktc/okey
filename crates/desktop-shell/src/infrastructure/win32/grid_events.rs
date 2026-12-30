//! What the grid of shortcuts reports to the widget: notifications of Windows carry pointers;
//! here they become plain values.

use windows_sys::Win32::Foundation::LPARAM;
use windows_sys::Win32::UI::Controls::{
    LVN_BEGINDRAG, LVN_BEGINLABELEDITW, LVN_ENDLABELEDITW, LVN_ENDSCROLL, LVN_ITEMACTIVATE,
    LVN_KEYDOWN, NMHDR, NMITEMACTIVATE, NMLISTVIEW, NMLVDISPINFOW, NMLVKEYDOWN,
};
use windows_sys::Win32::UI::WindowsAndMessaging::InSendMessage;

use super::own_message::read_own;

/// What the grid reports, copied out of the structures of Windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum GridEvent {
    Activated(i32),
    Key(u16),
    /// The user scrolled.
    Scrolled,
    RenameStarts(i32),
    RenameEnds {
        item: i32,
        accepted: bool,
    },
    /// The mouse button went down on `item`, at this point of the grid, and the mouse moved.
    DragStarts {
        item: i32,
        at: (i32, i32),
    },
}

/// Reads a notification. A real one comes from the grid in this thread; what another thread or
/// program sends is not even looked at, because some of these open or delete a shortcut.
pub(super) fn read_notification(lparam: LPARAM) -> Option<GridEvent> {
    // SAFETY: no arguments.
    if unsafe { InSendMessage() } != 0 {
        return None;
    }
    match read_own::<NMHDR>(lparam)?.code {
        LVN_ITEMACTIVATE => {
            let event = read_own::<NMITEMACTIVATE>(lparam)?;
            Some(GridEvent::Activated(event.iItem))
        }
        LVN_ENDSCROLL => Some(GridEvent::Scrolled),
        LVN_KEYDOWN => Some(GridEvent::Key(read_own::<NMLVKEYDOWN>(lparam)?.wVKey)),
        LVN_BEGINDRAG => {
            let event = read_own::<NMLISTVIEW>(lparam)?;
            Some(GridEvent::DragStarts {
                item: event.iItem,
                at: (event.ptAction.x, event.ptAction.y),
            })
        }
        LVN_BEGINLABELEDITW => {
            let event = read_own::<NMLVDISPINFOW>(lparam)?;
            Some(GridEvent::RenameStarts(event.item.iItem))
        }
        LVN_ENDLABELEDITW => {
            let item = read_own::<NMLVDISPINFOW>(lparam)?.item;
            Some(GridEvent::RenameEnds {
                item: item.iItem,
                accepted: !item.pszText.is_null(),
            })
        }
        _ => None,
    }
}
