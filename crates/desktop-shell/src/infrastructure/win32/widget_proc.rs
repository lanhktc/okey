//! The window class of the widget and its messages.

use super::*;

pub(super) fn register_class() {
    let class = wide(CLASS);
    // SAFETY: complete structure and a class name that outlive the call. Registering twice
    // only fails.
    unsafe {
        RegisterClassExW(&WNDCLASSEXW {
            cbSize: u32::try_from(size_of::<WNDCLASSEXW>()).unwrap_or(0),
            lpfnWndProc: Some(window_proc),
            hInstance: GetModuleHandleW(null()),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            #[allow(clippy::cast_sign_loss, reason = "documented form: color index + 1")]
            hbrBackground: (COLOR_3DFACE + 1) as usize as HBRUSH,
            lpszClassName: class.as_ptr(),
            ..WNDCLASSEXW::default()
        })
    };
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if widget_clock::handles(window, message, wparam) {
        return 0;
    }
    match message {
        WM_COMMAND => {
            // SAFETY: plain values; `lparam` (the control) is not used.
            unsafe { PostMessageW(window, WM_OKEY_USED, wparam, 0) };
            return 0;
        }
        WM_NOTIFY => {
            if let Some(answer) = theme::paints(window, lparam) {
                return answer;
            }
            if wparam == ID_GRID
                && let Some(event) = read_notification(lparam)
            {
                return host::with_widget(|w| w.notified(event)).unwrap_or(0);
            }
            return 0;
        }
        WM_ERASEBKGND if theme::draws_ground(window, wparam) => return 1,
        WM_DRAWITEM => return LRESULT::from(theme::draws_item(window, lparam)),
        WM_CTLCOLORSTATIC => {
            if let Some(brush) = theme::colors_text(window, wparam, lparam) {
                return brush;
            }
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            if let Some(brush) = theme::colors_field(window, wparam) {
                return brush;
            }
        }
        WM_OKEY_USED => {
            host::with_widget(|w| w.used(wparam & 0xFFFF, ((wparam >> 16) & 0xFFFF) as u32));
            return 0;
        }
        WM_OKEY_INPUTS => {
            host::widget_inputs();
            return 0;
        }
        WM_OKEY_ICONS => {
            host::with_widget(WidgetWindow::load_pictures);
            return 0;
        }
        WM_CONTEXTMENU => {
            host::widget_menu(window, wparam, lparam);
            return 0;
        }
        WM_OKEY_ACCEPT => {
            host::with_widget(WidgetWindow::accept_drops);
            return 0;
        }
        WM_TIMER if wparam == TIMER_MOVE => {
            host::with_widget(WidgetWindow::step);
            return 0;
        }
        WM_ACTIVATE if wparam & 0xFFFF == WA_INACTIVE as usize => {
            host::with_widget(WidgetWindow::leaves);
        }
        WM_SETFOCUS => {
            host::with_widget(|w| w.take_focus());
            return 0;
        }
        WM_SETCURSOR if theme::sets_cursor(window, wparam) => return 1,
        WM_SETCURSOR => {
            if host::with_widget(|w| w.is_clickable(wparam as HWND)) == Some(true) {
                theme::show_hand();
                return 1;
            }
        }
        // On the ground or a text; the controls get their own clicks.
        WM_LBUTTONDOWN => {
            if !theme::frame_clicked(window, lparam) {
                carry::press(window, cursor());
            }
            return 0;
        }
        WM_MOUSEMOVE => {
            if !carry::moves(cursor()) {
                host::with_widget(|w| w.drag_moves(cursor()));
            }
            return 0;
        }
        WM_LBUTTONUP => {
            match carry::release(cursor()) {
                Release::Nothing => {
                    host::with_widget(|w| w.drag_ends(cursor()));
                }
                Release::Click => {
                    if let Some(Some(part)) = host::with_widget(|w| w.part_at(cursor())) {
                        // A name that is being typed ends here, as after a click on a button.
                        // SAFETY: window of this thread.
                        unsafe { SetFocus(window) };
                        host::with_widget(|w| w.part_clicked(part));
                    }
                }
                Release::Dragged => {}
            }
            return 0;
        }
        WM_CAPTURECHANGED => {
            if carry::lost(cursor()) == Release::Nothing {
                host::with_widget(WidgetWindow::cancel_drag);
            }
            return 0;
        }
        WM_DPICHANGED => {
            host::with_widget(WidgetWindow::dpi_changed);
            return 0;
        }
        WM_SYSCOLORCHANGE | WM_THEMECHANGED => {
            host::with_widget(WidgetWindow::colors_changed);
        }
        WM_CLOSE => {
            queue(window, WidgetInput::Collapse);
            return 0;
        }
        _ => {}
    }
    // SAFETY: default handling with the arguments received.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}
