//! What the grid of shortcuts reports to the widget: notifications of Windows carry pointers;
//! here they become plain values.

use windows_sys::Win32::Foundation::LPARAM;
use windows_sys::Win32::UI::Controls::{
    LVN_BEGINDRAG, LVN_BEGINLABELEDITW, LVN_ENDLABELEDITW, LVN_ENDSCROLL, LVN_ITEMACTIVATE,
    LVN_KEYDOWN, NM_CLICK, NMHDR, NMITEMACTIVATE, NMLISTVIEW, NMLVDISPINFOW, NMLVKEYDOWN,
};
use windows_sys::Win32::UI::WindowsAndMessaging::InSendMessage;

use super::own_message::read_own;

/// What the grid reports, copied out of the structures of Windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum GridEvent {
    /// The mouse button went down and up again on this item, without a drag; -1: on none. The
    /// second half of a double click is not reported like this.
    Clicked(i32),
    /// What else opens an item for Windows: a double click, and screen readers.
    Activated(i32),
    Key(u16),
    /// The user scrolled.
    Scrolled,
    /// A name is about to be edited.
    RenameStarts,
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
        NM_CLICK => {
            let event = read_own::<NMITEMACTIVATE>(lparam)?;
            Some(GridEvent::Clicked(event.iItem))
        }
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
        LVN_BEGINLABELEDITW => Some(GridEvent::RenameStarts),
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
