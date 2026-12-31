//! Keys of the widget: what it does with them before the standard controls see them.

use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetFocus, VK_ESCAPE, VK_LEFT, VK_RETURN, VK_RIGHT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    IsChild, IsDialogMessageW, MSG, WM_KEYDOWN, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_MOUSEWHEEL,
    WM_RBUTTONDOWN, WM_SYSKEYDOWN,
};

use super::widget_window::WidgetWindow;
use super::{carry, host};

/// Keyboard handling before a message is dispatched. Holds no borrow: the controls report back
/// while the message is handled.
#[derive(Clone, Copy)]
pub(super) struct WidgetKeys {
    pub(super) window: HWND,
    pub(super) grid: HWND,
    pub(super) typing_a_name: bool,
    pub(super) dragging: bool,
    /// A page is open.
    pub(super) page: bool,
}

impl WidgetKeys {
    /// `true` when the message was used.
    pub(super) fn translate(self, message: &MSG) -> bool {
        if carry::is_dragging() && matches!(message.message, WM_KEYDOWN | WM_SYSKEYDOWN) {
            // As with a shortcut below: Esc ends the drag, not the widget.
            if message.wParam == usize::from(VK_ESCAPE) {
                carry::cancel();
            }
            return true;
        }
        if self.dragging && matches!(message.message, WM_KEYDOWN | WM_SYSKEYDOWN) {
            // WHY: Esc would otherwise collapse the widget. No other key means anything until
            // the shortcut is dropped.
            if message.wParam == usize::from(VK_ESCAPE) {
                host::with_widget(WidgetWindow::cancel_drag);
            }
            return true;
        }
        if self.dragging && message.message == WM_MOUSEWHEEL {
            // The places would move away below the mouse.
            return true;
        }
        let is_action = matches!(
            message.message,
            WM_KEYDOWN
                | WM_SYSKEYDOWN
                | WM_LBUTTONDOWN
                | WM_LBUTTONDBLCLK
                | WM_RBUTTONDOWN
                | WM_MOUSEWHEEL
        );
        if is_action {
            // WHY: a shortcut dropped a moment ago is still on its way, and until it arrives
            // the grid counts the shortcuts in the old order. The key or click has to find the
            // order the user sees.
            host::with_widget(WidgetWindow::finish_moving);
        }
        if message.hwnd == self.grid && message.message == WM_LBUTTONDOWN {
            host::with_widget(|w| w.press_on_grid(self.typing_a_name));
        }
        if self.typing_a_name {
            // Enter and Esc belong to the text box.
            return false;
        }
        // Messages of the other windows of OKey come by here too.
        // SAFETY: plain values.
        let is_here =
            message.hwnd == self.window || unsafe { IsChild(self.window, message.hwnd) } != 0;
        let is_esc = message.wParam == usize::from(VK_ESCAPE);
        if is_here && message.message == WM_KEYDOWN && is_esc {
            // Bit 30: the key was already down. One press closes one thing: first what lies in
            // the widget, then the widget.
            let repeated = message.lParam & (1 << 30) != 0;
            if self.page && !repeated {
                host::with_widget(|w| w.close_page());
            }
            if self.page || repeated {
                return true;
            }
        }
        if is_here && self.page && message.message == WM_KEYDOWN {
            let key = u16::try_from(message.wParam).unwrap_or(0);
            let repeated = message.lParam & (1 << 30) != 0;
            if host::with_widget(|w| w.page_key(key, repeated)) == Some(true) {
                return true;
            }
        }
        let is_press = matches!(message.message, WM_LBUTTONDOWN | WM_LBUTTONDBLCLK);
        if is_here && self.page && is_press {
            let (x, y) = host::point(message.lParam.cast_unsigned());
            let point = POINT { x, y };
            if host::with_widget(|w| w.page_press(message.hwnd, point)) == Some(true) {
                return true;
            }
        }
        // SAFETY: no arguments.
        let on_grid = unsafe { GetFocus() } == self.grid;
        let key = u16::try_from(message.wParam).unwrap_or(0);
        // Bit 30: the key was already down. Holding Enter opens a shortcut once, and an Enter
        // that answered a question or ended a rename opens nothing.
        let repeated = message.lParam & (1 << 30) != 0;
        let own = match message.message {
            WM_KEYDOWN => key == VK_RETURN,
            // With Alt.
            WM_SYSKEYDOWN => key == VK_LEFT || key == VK_RIGHT,
            _ => false,
        };
        if on_grid && own {
            // Handled here and not through a message: no message opens a shortcut.
            if !(repeated && key == VK_RETURN) {
                host::with_widget(|w| w.key(key));
            }
            return true;
        }
        // SAFETY: valid message; window of this thread.
        unsafe { IsDialogMessageW(self.window, message) != 0 }
    }
}
