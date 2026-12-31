//! The window that converts text, driven by window messages. It never appears, and the real
//! clipboard is neither read nor written: that belongs to the person at this computer.

use windows_sys::Win32::UI::Controls::{EM_GETSEL, WB_RIGHT};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BM_CLICK, FindWindowExW, GetWindowThreadProcessId, IsWindowVisible, PM_REMOVE, PeekMessageW,
    SendMessageW, WM_CHAR, WM_CLOSE,
};

use super::*;
use crate::application::launch::InstanceGate;
use crate::domain::ui_style::UiStyle;
use crate::infrastructure::win32::controls::{is_enabled, text_of};
use crate::infrastructure::win32::paint::{Colors, is_high_contrast};
use crate::infrastructure::win32::test_picture::{
    Picture, are_blocks, area_in, is_hand_on, picture_of, use_current_controls,
};

const TCVN3: &str = "Céng hßa x· héi chñ nghÜa ViÖt Nam\r\n§éc lËp - Tù do - H¹nh phóc";
const UNICODE: &str = "Cộng hòa xã hội chủ nghĩa Việt Nam\r\nĐộc lập - Tự do - Hạnh phúc";

fn pump() {
    let mut message = MSG::default();
    // SAFETY: `message` is valid for writes; messages of this thread only.
    unsafe {
        while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
            DispatchMessageW(&message);
        }
    }
}

/// The open window of this thread.
struct Open;

impl Open {
    fn new(language: UiLanguage) -> Self {
        WINDOW.set(Some(TextToolsWindow::open(language, "0.1.0").unwrap()));
        Self
    }

    fn get<R>(&self, f: impl FnOnce(&mut TextToolsWindow) -> R) -> R {
        let mut out = None;
        with_window(|w| out = Some(f(w)));
        out.unwrap()
    }

    /// As if the user had typed or pasted this.
    fn source_is(&self, text: &str, pasted: bool) {
        let source = self.get(|w| w.source);
        send(source, EM_SETSEL, 0, -1);
        IS_PASTED.set(pasted);
        send_units(source, EM_REPLACESEL, 1, &wide(text));
        pump();
    }

    fn click(&self, id: usize) {
        let window = self.get(|w| w.window);
        // SAFETY: plain values.
        let button = unsafe { GetDlgItem(window, i32::try_from(id).unwrap()) };
        assert!(!button.is_null());
        send(button, BM_CLICK, 0, 0);
        pump();
    }

    fn result(&self) -> String {
        long_text_of(self.get(|w| w.result))
    }

    fn can_copy(&self) -> bool {
        is_enabled(self.get(|w| w.copy))
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        drop(WINDOW.take());
        pump();
    }
}

#[test]
fn a_pasted_text_is_converted_at_once_and_every_button_does_what_it_says() {
    let w = Open::new(UiLanguage::Vietnamese);
    // SAFETY: valid window.
    assert_eq!(unsafe { IsWindowVisible(w.get(|w| w.window)) }, 0);
    assert!(!w.can_copy(), "nothing to copy yet");
    w.source_is(TCVN3, true);
    assert_eq!(w.result(), UNICODE);
    assert!(w.can_copy());
    assert!(text_of(w.get(|w| w.message)).contains("TCVN3"));
    w.click(ID_UPPER);
    assert_eq!(w.result(), UNICODE.to_uppercase());
    w.click(ID_LOWER);
    assert_eq!(w.result(), UNICODE.to_lowercase());
    w.click(ID_REMOVE_MARKS);
    assert!(w.result().starts_with("cong hoa xa hoi"));
    w.click(ID_REMOVE_MARKS);
    w.click(ID_LOWER);
    w.click(ID_TO + 1);
    assert_eq!(w.result(), TCVN3);
    w.click(ID_FROM);
    assert_ne!(w.result(), TCVN3, "read as Unicode now");
    w.source_is("", false);
    assert_eq!((w.result().as_str(), w.can_copy()), ("", false));
}

#[test]
fn long_texts_are_neither_cut_by_the_boxes_nor_by_okey() {
    let w = Open::new(UiLanguage::Vietnamese);
    // Longer than a box takes by itself (32,767).
    let long = "Tiếng Việt có dấu\r\n".repeat(6_000);
    w.source_is(&long, true);
    assert_eq!(w.result(), long);
    // Too many characters: no result, and it is said.
    let line = "một dòng bình thường của một tài liệu rất dài\r\n";
    w.source_is(&line.repeat(MAX_CHARS / 47 + 1), true);
    assert_eq!((w.result().as_str(), w.can_copy()), ("", false));
    assert!(text_of(w.get(|w| w.message)).contains("1 triệu"));
}

#[test]
fn words_are_found_as_usual_and_a_text_without_blanks_is_not_searched_to_its_beginning() {
    let units = wide("một  hai\r\nba");
    let units = &units[..units.len() - 1];
    let left = |i| word_place(units, i, WB_LEFT);
    assert_eq!([7, 5, 4, 1, 0].map(left), [5, 0, 0, 0, 0]);
    assert_eq!(left(12), 10);
    let right = |i| word_place(units, i, WB_RIGHT);
    assert_eq!([0, 3, 5, 10].map(right), [5, 5, 10, 12]);
    let blank = |i| word_place(units, i, WB_ISDELIMITER);
    assert_eq!([0, 3, 9, 12, 99].map(blank), [0, 1, 1, 1, 1]);
    let endless = vec![0x61; 10 * MAX_WORD];
    assert_eq!(word_place(&endless, 5 * MAX_WORD, WB_LEFT), 4 * MAX_WORD);
    assert_eq!(word_place(&endless, 5 * MAX_WORD, WB_RIGHT), 6 * MAX_WORD);
    // SAFETY: a valid text with its length; without a text nothing is read.
    unsafe {
        let mut text = endless.clone();
        assert_eq!(word_break(text.as_mut_ptr(), 10, 20, WB_LEFT), 0);
        assert_eq!(word_break(null_mut(), 10, 20, WB_LEFT), 0);
    }
}

#[test]
fn line_ends_of_other_systems_become_those_of_windows() {
    for text in ["a\nb\n", "a\r\nb\r\n", "a\rb\r", "a\r\nb\n"] {
        assert_eq!(with_windows_line_ends(text), "a\r\nb\r\n", "{text:?}");
    }
}

#[test]
fn nothing_overlaps_or_leaves_the_window_in_both_languages_and_at_every_scale() {
    for language in UiLanguage::ALL {
        let mut window = TextToolsWindow::open(language, "0.1.0").unwrap();
        for dpi in [96, 120, 144, 168, 192, 96] {
            window.use_dpi(dpi);
            let mut client = RECT::default();
            // SAFETY: `client` is valid for writes.
            unsafe { GetClientRect(window.window, &mut client) };
            let parts: Vec<_> = window
                .controls()
                .map(|w| (text_of(w), area_in(window.window, w)))
                .collect();
            // Screen readers look for the name of a value around it.
            for charsets in [&window.from, &window.to] {
                let group = area_in(window.window, charsets.group);
                for value in charsets.values {
                    let value = area_in(window.window, value);
                    let middle = (value.top + value.bottom) / 2;
                    assert!((group.top..group.bottom).contains(&middle), "{dpi} dpi");
                    assert!(group.left <= value.left && value.right <= group.right);
                }
            }
            for (i, (name, a)) in parts.iter().enumerate() {
                let context = format!("{name:?} at {dpi} dpi, {language:?}");
                assert!(a.left >= 0 && a.top >= 0 && a.bottom > a.top, "{context}");
                assert!(
                    a.right <= client.right && a.bottom <= client.bottom,
                    "{context}"
                );
                for (other, b) in parts.iter().skip(i + 1) {
                    let apart = a.right <= b.left
                        || b.right <= a.left
                        || a.bottom <= b.top
                        || b.bottom <= a.top;
                    assert!(apart, "{context} covers {other:?}");
                }
            }
        }
    }
}

#[test]
fn made_very_small_or_minimized_the_window_keeps_its_order() {
    let w = Open::new(UiLanguage::Vietnamese);
    let window = w.get(|w| w.window);
    let areas = || {
        let area = |w: &TextToolsWindow, c| {
            let a = area_in(w.window, c);
            (a.left, a.top, a.right, a.bottom)
        };
        w.get(|w| w.controls().map(|c| area(w, c)).collect::<Vec<_>>())
    };
    for (width, height) in [(200, 120), (500, 200), (300, 900)] {
        let size = Area {
            width,
            height,
            ..Area::default()
        };
        place(window, size);
        pump();
        let parts = areas();
        for (i, a) in parts.iter().enumerate() {
            assert!(
                a.3 > a.1 && a.2 > a.0 && a.1 >= 0,
                "{width} x {height}: {i}"
            );
            for b in parts.iter().skip(i + 1) {
                let apart = a.2 <= b.0 || b.2 <= a.0 || a.3 <= b.1 || b.3 <= a.1;
                assert!(apart, "{width} x {height}: {i}");
            }
        }
    }
    let before = areas();
    send(window, WM_SIZE, usize::try_from(SIZE_MINIMIZED).unwrap(), 0);
    assert_eq!(areas(), before, "kept until the window is back");
}

#[test]
fn a_paste_that_fails_leaves_the_text_and_its_selection_alone() {
    let w = Open::new(UiLanguage::Vietnamese);
    w.source_is("còn đây", false);
    let source = w.get(|w| w.source);
    send(source, EM_SETSEL, 2, 2);
    pasted(source, Err(ClipboardProblem::NoText), true);
    assert_eq!(long_text_of(source), "còn đây");
    assert_eq!(send(source, EM_GETSEL, 0, 0), 0x0002_0002);
    assert!(text_of(w.get(|w| w.message)).contains("clipboard"));
    pasted(source, Ok("mới\n".into()), true);
    pump();
    assert_eq!(w.result(), "mới\r\n", "in place of everything");
    send(source, EM_SETSEL, 0, 0);
    pasted(source, Ok("a".into()), false);
    pump();
    assert_eq!(w.result(), "amới\r\n", "at the cursor");
}

#[test]
fn the_scale_of_the_screen_is_taken_over() {
    let mut window = TextToolsWindow::open(UiLanguage::Vietnamese, "0.1.0").unwrap();
    // SAFETY: valid window.
    let here = unsafe { GetDpiForWindow(window.window) };
    window.use_dpi(here * 2);
    window.dpi_changed();
    assert_eq!(window.theme.font.dpi(), here);
}

#[test]
fn ctrl_a_selects_the_whole_text() {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetKeyboardState;
    let w = Open::new(UiLanguage::Vietnamese);
    let (window, source) = w.get(|w| (w.window, w.source));
    w.source_is("còn đây", false);
    let press = |ctrl: bool, key: u8| {
        let mut keys = [0_u8; 256];
        keys[usize::from(VK_CONTROL)] = if ctrl { 0x80 } else { 0 };
        // SAFETY: a state of every key, for this thread only.
        unsafe { SetKeyboardState(keys.as_ptr()) };
        let message = MSG {
            hwnd: source,
            message: WM_KEYDOWN,
            wParam: usize::from(key),
            ..MSG::default()
        };
        translated(window, &message)
    };
    send(source, EM_SETSEL, 1, 1);
    assert!(press(true, b'A'));
    assert_eq!(send(source, EM_GETSEL, 0, 0), 7 << 16);
    press(false, b'B');
}

#[test]
fn the_data_folder_is_found_as_by_okey_itself() {
    use crate::infrastructure::win32::link_reader::tests::Folder;
    let folder = Folder::new();
    assert!(!is_portable(Some(&folder.0)) && !is_portable(None));
    #[allow(clippy::disallowed_methods, reason = "test folder")]
    std::fs::write(folder.0.join("okey.portable"), "").unwrap();
    assert!(is_portable(Some(&folder.0)));
    assert_eq!(data_dir(Some(&folder.0), true), Some(folder.0.join("data")));
    assert_ne!(
        data_dir(Some(&folder.0), false),
        Some(folder.0.join("data"))
    );
}

#[test]
fn the_longest_message_has_room_in_both_languages() {
    use crate::application::text::{TextKey, kept_characters, text};
    for language in UiLanguage::ALL {
        let window = TextToolsWindow::open(language, "0.1.0").unwrap();
        let t = |key| text(key, language);
        let kept = kept_characters(1_000_000, "VNI Windows", language);
        let mut client = RECT::default();
        // SAFETY: `client` is valid for writes.
        unsafe { GetClientRect(window.window, &mut client) };
        let s = |length| window.theme.font.scale(length);
        let width = client.right - 2 * s(MARGIN);
        for message in [
            format!("{kept} {}", t(TextKey::TextToolsToTcvn3)),
            format!(
                "{} {}",
                t(TextKey::TextToolsUnsure),
                t(TextKey::TextToolsToTcvn3)
            ),
        ] {
            let height = window.theme.wrapped_height(&message, width);
            assert!(height <= s(MESSAGE), "{height}: {message}");
        }
    }
}

#[test]
fn a_second_start_reaches_the_open_window() {
    // A class of its own: a real window of the user must not come to the front.
    const TEST_CLASS: &str = "OkeyTextToolsTest";
    unsafe extern "system" fn test_proc(w: HWND, m: u32, a: WPARAM, b: LPARAM) -> LRESULT {
        if m == WM_OKEY_SHOW {
            return 0;
        }
        // SAFETY: default handling with the arguments received.
        unsafe { DefWindowProcW(w, m, a, b) }
    }
    let class = wide(TEST_CLASS);
    // SAFETY: complete structure and NUL-terminated texts that outlive the calls.
    let window = unsafe {
        RegisterClassExW(&WNDCLASSEXW {
            cbSize: u32::try_from(size_of::<WNDCLASSEXW>()).unwrap(),
            lpfnWndProc: Some(test_proc),
            hInstance: GetModuleHandleW(null()),
            lpszClassName: class.as_ptr(),
            ..WNDCLASSEXW::default()
        });
        let (parent, menu, data) = (null_mut(), null_mut(), null());
        let instance = GetModuleHandleW(null());
        CreateWindowExW(
            0,
            class.as_ptr(),
            null(),
            0,
            0,
            0,
            0,
            0,
            parent,
            menu,
            instance,
            data,
        )
    };
    let gate = || NamedMutexGate::new(r"Local\okey-text-tools-test", TEST_CLASS);
    let (mut first, mut second) = (gate(), gate());
    assert_eq!(decide_launch(&mut first), Launch::Run);
    assert_eq!(decide_launch(&mut second), Launch::HandedOver);
    let mut message = MSG::default();
    // SAFETY: `message` is valid for writes; window created above, destroyed once.
    unsafe {
        assert_ne!(
            PeekMessageW(&mut message, window, WM_OKEY_SHOW, WM_OKEY_SHOW, PM_REMOVE),
            0
        );
        assert_eq!(SendMessageW(window, message.message, 0, 0), 0);
        DestroyWindow(window);
    }
    first.release();
    assert_eq!(decide_launch(&mut second), Launch::Run, "closed meanwhile");
}

/// Waits until `done`; the window belongs to another thread.
#[allow(
    clippy::disallowed_methods,
    reason = "waits for the window of another thread"
)]
fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    for _ in 0..500 {
        if done() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("never: {what}");
}

/// The open window of this very process; the user may have one too.
fn own_window() -> Option<HWND> {
    let class = wide(CLASS);
    let mut window = null_mut();
    loop {
        // SAFETY: NUL-terminated name that outlives the call; `pid` is valid for writes.
        let pid = unsafe {
            window = FindWindowExW(null_mut(), window, class.as_ptr(), null());
            let mut pid = 0;
            GetWindowThreadProcessId(window, &mut pid);
            pid
        };
        if window.is_null() {
            return None;
        }
        if pid == std::process::id() {
            return Some(window);
        }
    }
}

#[test]
#[allow(
    clippy::disallowed_methods,
    reason = "the window runs on a thread of its own"
)]
fn the_process_ends_with_its_window_and_every_message_is_survived() {
    let lock = format!(r"Local\okey-text-tools-test-{}", std::process::id());
    let process =
        std::thread::spawn(move || run_with(&lock, UiLanguage::Vietnamese, "0.1.0", false));
    let mut found = None;
    wait_until("open", || {
        found = own_window();
        found.is_some()
    });
    let window = found.unwrap();
    // SAFETY: plain values.
    let control = |id| unsafe { GetDlgItem(window, i32::try_from(id).unwrap()) };
    wait_until("complete", || !control(ID_COPY).is_null());
    let source = control(ID_SOURCE);
    send_units(source, EM_REPLACESEL, 1, &wide("Đường Huế"));
    wait_until("converted", || {
        long_text_of(control(ID_RESULT)) == "Đường Huế"
    });
    send(control(ID_REMOVE_MARKS), BM_CLICK, 0, 0);
    wait_until("changed", || {
        long_text_of(control(ID_RESULT)) == "Duong Hue"
    });
    // Through the loop: letters are typed, Esc and Tab are not. The letter first: Tab selects
    // the whole text of a box it comes to, and the letter would replace it.
    post(source, WM_CHAR, usize::from(b'x'));
    for key in [VK_ESCAPE, VK_TAB] {
        post(source, WM_KEYDOWN, usize::from(key));
    }
    wait_until("typed", || long_text_of(source) == "Đường Huếx");
    for (message, wparam) in [
        (WM_ACTIVATE, 0),
        (WM_ACTIVATE, 1),
        (WM_SETFOCUS, 0),
        (WM_DPICHANGED, 0),
        (WM_SIZE, 0),
        (WM_OKEY_SHOW, 0),
        (WM_OKEY_USED, 9_999),
        (WM_COMMAND, 9_999),
    ] {
        send(window, message, wparam, 0);
    }
    assert_eq!(long_text_of(control(ID_RESULT)), "Duong Huex");
    // SAFETY: valid window.
    assert_eq!(unsafe { IsWindowVisible(window) }, 0);
    assert!(!process.is_finished());
    post(window, WM_CLOSE, 0);
    assert_eq!(process.join().unwrap(), 0);
    assert_eq!(own_window(), None);
}

#[test]
fn keys_the_boxes_would_take_the_wrong_way_are_handled_before() {
    let w = Open::new(UiLanguage::Vietnamese);
    let (window, source) = w.get(|w| (w.window, w.source));
    let key = |vk: u16| MSG {
        hwnd: source,
        message: WM_KEYDOWN,
        wParam: usize::from(vk),
        ..MSG::default()
    };
    w.source_is("còn đây", false);
    assert!(translated(window, &key(VK_ESCAPE)));
    pump();
    assert_eq!(w.result(), "còn đây", "Esc does not close the window");
    assert!(translated(window, &key(VK_TAB)));
    pump();
    assert_eq!(long_text_of(source), "còn đây", "no tab in the text");
    // Enter on a button does what the button says, however the keyboard came there. The
    // buttons themselves touch the clipboard, so only the decision is looked at.
    let (upper, paste, copy) = w.get(|w| (w.upper, w.paste, w.copy));
    assert!(is_push_button(window, paste) && is_push_button(window, copy));
    assert!(!is_push_button(window, upper));
    assert!(!is_push_button(window, source), "a new line there");
}

/// The window at rest. Buttons fade from their last look into the new one: the first picture
/// starts that, the second one is taken when it is over.
#[allow(
    clippy::disallowed_methods,
    reason = "waits for the end of the movement"
)]
fn settled(w: &Open) -> Picture {
    let window = w.get(|w| w.window);
    picture_of(window);
    std::thread::sleep(std::time::Duration::from_millis(500));
    pump();
    picture_of(window)
}

#[test]
fn the_window_drawn_with_a_pencil() {
    use_current_controls();
    use_style(UiStyle::Pencil);
    let w = Open::new(UiLanguage::Vietnamese);
    w.source_is(TCVN3, true);
    let picture = settled(&w);
    picture.keep("but-chi-chuyen-ma");
    if is_high_contrast() {
        return;
    }
    let colors = Colors::now();
    let (chosen, source) = w.get(|w| {
        let area = |control| area_in(w.window, control);
        (area(w.from.values[1]), area(w.source))
    });
    assert_eq!(picture.at(3, 3), colors.face);
    assert!(picture.share(chosen, colors.paper) < 5, "stands out");
    // The box to type into, which Windows paints, lies on the same paper.
    assert!(picture.share(source, colors.paper) > 60);
}

#[test]
fn how_the_window_looks() {
    use_current_controls();
    let w = Open::new(UiLanguage::Vietnamese);
    let picture = settled(&w);
    picture.keep("chuyen-ma-trong");
    if !is_high_contrast() {
        let window = w.get(|w| w.window);
        for values in w.get(|w| [w.from.values, w.to.values]) {
            assert!(are_blocks(window, &picture, &values));
        }
    }
    w.source_is(TCVN3, true);
    let chosen = w.get(|w| area_in(w.window, w.from.values[1]));
    let picture = settled(&w);
    picture.keep("chuyen-ma-tcvn3");
    if !is_high_contrast() {
        assert!(
            picture.share(chosen, Colors::now().chosen) > 30,
            "stands out"
        );
    }
    let text = "Đường “Nguyễn Huệ”, giá 5 €. ";
    w.source_is(&text.repeat(6), false);
    w.click(ID_TO + 1);
    w.click(ID_UPPER);
    let picture = settled(&w);
    picture.keep("chuyen-ma-sang-tcvn3");
    if !is_high_contrast() {
        assert!(
            picture.share(chosen, Colors::now().chosen) < 5,
            "no longer chosen"
        );
    }
}

#[test]
fn the_mouse_becomes_a_hand_on_everything_to_press() {
    let w = Open::new(UiLanguage::Vietnamese);
    w.source_is("còn đây", false);
    let window = w.get(|w| w.window);
    let (from, to) = w.get(|w| (w.from.values, w.to.values));
    let others = w.get(|w| [w.paste, w.remove_marks, w.upper, w.lower, w.copy]);
    for button in from.into_iter().chain(to).chain(others) {
        assert!(is_hand_on(window, button), "{}", text_of(button));
    }
    let rest = w.get(|w| [w.source, w.result, w.message, w.from.name]);
    assert!(rest.iter().all(|c| !is_hand_on(window, *c)));
    assert!(!is_hand_on(window, window));
}

#[test]
fn how_the_window_looks_in_english() {
    use_current_controls();
    let w = Open::new(UiLanguage::English);
    w.source_is("Tiếng Việt", false);
    w.click(ID_TO + 2);
    settled(&w).keep("chuyen-ma-tieng-anh");
}
