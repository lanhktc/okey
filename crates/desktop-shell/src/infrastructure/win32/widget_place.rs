//! Where the widget opens.

use windows_sys::Win32::Foundation::RECT;

/// Place for a window of `size` next to the button, inside `work`; without a button, in the
/// corner near the tray.
pub(super) fn beside(button: Option<RECT>, size: (i32, i32), work: RECT, gap: i32) -> (i32, i32) {
    let (x, y) = match button {
        Some(b) => {
            let above = b.top - gap - size.1;
            let y = if above >= work.top {
                above
            } else {
                b.bottom + gap
            };
            (b.right - size.0, y)
        }
        None => (work.right - gap - size.0, work.bottom - gap - size.1),
    };
    let inside = |v: i32, low: i32, high: i32| v.min(high).max(low);
    (
        inside(x, work.left, work.right - size.0),
        inside(y, work.top, work.bottom - size.1),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: RECT = RECT {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1040,
    };

    fn button(left: i32, top: i32) -> Option<RECT> {
        Some(RECT {
            left,
            top,
            right: left + 44,
            bottom: top + 44,
        })
    }

    #[test]
    fn the_widget_opens_beside_the_button_and_inside_the_screen() {
        let size = (440, 440);
        // Lower right corner: above the button, aligned with its right edge.
        assert_eq!(beside(button(1852, 972), size, WORK, 8), (1456, 524));
        // Top left corner: below the button, pushed inside.
        assert_eq!(beside(button(0, 0), size, WORK, 8), (0, 52));
        assert_eq!(beside(None, size, WORK, 8), (1472, 592));
        for (x, y) in [(0, 500), (1876, 0), (900, 996), (900, 430)] {
            let (left, top) = beside(button(x, y), size, WORK, 8);
            assert!(left >= 0 && top >= 0 && left + 440 <= 1920 && top + 440 <= 1040);
        }
    }
}
