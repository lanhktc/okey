//! The hidden window, the settings window and the input bridge working together, driven by
//! window messages. Nothing appears on the screen, no key is received, no file is written.

use std::cell::RefCell;
use std::ptr::null_mut;
use std::rc::Rc;
use std::sync::{Arc, mpsc};

use ads_licensing::application::service::AdsLicensing;
use ads_licensing::domain::catalog::AdCatalog;
use privacy_permissions::application::ports::{Actual, SystemChanges};
use privacy_permissions::domain::change::SystemChangeKind;
use privacy_permissions::domain::connection::Version;
use privacy_permissions::domain::permission::StoredLedger;
use typing_engine::{InputMethod, InputMode};
use windows_input_integration::application::{
    InputCommand, InputRuntime, InputService, ServiceStopped, StartConfig, StartError, Waker,
};
use windows_input_integration::domain::app_id::AppId;
use windows_input_integration::domain::catalog::RejectedProfile;
use windows_input_integration::domain::events::InputEvent;
use windows_input_integration::domain::mode::ModeSource;
use windows_input_integration::infrastructure::product_profiles::builtin_profiles;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::Threading::GetCurrentProcess;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetActiveWindow, SetFocus};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BM_CLICK, CB_SETCURSEL, CBN_SELCHANGE, DispatchMessageW, EnumChildWindows, FindWindowW,
    GetClassNameW, GetDlgCtrlID, GetDlgItem, GetWindowThreadProcessId, IsWindow, IsWindowVisible,
    LB_SETCURSEL, LBN_SELCHANGE, MSG, PM_REMOVE, PeekMessageW, RegisterWindowMessageW,
    TranslateMessage, WM_COMMAND, WM_QUIT,
};

use super::controls::{is_enabled, send, set_text, text_of};
use super::drop_target::RawItem;
use super::host::{WM_OKEY_TRAY, test_api};
use super::input::Win32InputStarter;
use super::instance::NamedMutexGate;
use super::startup::tests::{TestKey, World};
use super::wide;
use crate::application::errors::SaveError;
use crate::application::launch::InstanceGate;
use crate::application::ports::{
    CrashStore, DataFolder, Deleted, LauncherStore, Loaded, MacroStore, ModeMemory,
    ModeMemoryStore, SettingsStore,
};
use crate::application::shell::{ShellApp, ShellParts, SystemFacts};
use crate::application::updates::Updates;
use crate::application::widget::{DroppedItem, WidgetInput};
use crate::domain::launcher::LauncherBoard;
use crate::domain::macro_catalog::MacroCatalog;
use crate::domain::settings::UserSettings;
use crate::domain::shortcut::ShortcutHealth;
use crate::domain::tray::{TaskbarTheme, TrayGlyph};

#[derive(Default)]
struct Saved {
    settings: UserSettings,
    modes: ModeMemory,
    launcher: LauncherBoard,
    macros: MacroCatalog,
}

struct MemoryStore(Rc<RefCell<Saved>>);

impl SettingsStore for MemoryStore {
    fn load(&mut self) -> Loaded<UserSettings> {
        Loaded {
            value: self.0.borrow().settings.clone(),
            notice: None,
        }
    }
    fn save(&mut self, settings: &UserSettings) -> Result<(), SaveError> {
        self.0.borrow_mut().settings = settings.clone();
        Ok(())
    }
}

/// A data folder without files.
struct NoFolder;

/// Note about a failure; only what a test puts there.
struct Note(Rc<RefCell<Option<String>>>);

impl CrashStore for Note {
    fn load(&mut self) -> Option<String> {
        self.0.borrow().clone()
    }
    fn delete(&mut self) {
        *self.0.borrow_mut() = None;
    }
    fn windows_build(&self) -> Option<u32> {
        None
    }
}

impl DataFolder for NoFolder {
    fn is_writable(&mut self) -> bool {
        true
    }
    fn delete_files(&mut self) -> Deleted {
        Deleted::default()
    }
}

impl LauncherStore for MemoryStore {
    fn load(&mut self) -> Loaded<LauncherBoard> {
        Loaded {
            value: self.0.borrow().launcher.clone(),
            notice: None,
        }
    }
    fn save(&mut self, board: &LauncherBoard) -> Result<(), SaveError> {
        self.0.borrow_mut().launcher = board.clone();
        Ok(())
    }
    fn forget(&mut self, board: &LauncherBoard) -> Result<(), SaveError> {
        LauncherStore::save(self, board)
    }
}

impl MacroStore for MemoryStore {
    fn load(&mut self) -> Loaded<MacroCatalog> {
        Loaded {
            value: self.0.borrow().macros.clone(),
            notice: None,
        }
    }
    fn save(&mut self, catalog: &MacroCatalog) -> Result<(), SaveError> {
        self.0.borrow_mut().macros = catalog.clone();
        Ok(())
    }
    fn forget(&mut self, catalog: &MacroCatalog) -> Result<(), SaveError> {
        MacroStore::save(self, catalog)
    }
}

impl ModeMemoryStore for MemoryStore {
    fn load(&mut self) -> Loaded<ModeMemory> {
        Loaded {
            value: self.0.borrow().modes.clone(),
            notice: None,
        }
    }
    fn save(&mut self, memory: &[(AppId, InputMode)]) -> Result<(), SaveError> {
        self.0.borrow_mut().modes = memory.to_vec();
        Ok(())
    }
    fn forget(&mut self, memory: &[(AppId, InputMode)]) -> Result<(), SaveError> {
        ModeMemoryStore::save(self, memory)
    }
}

#[link(name = "user32")]
unsafe extern "system" {
    fn GetGuiResources(process: *mut core::ffi::c_void, flags: u32) -> u32;
}

/// The input threads: answers a mode command with the event the real ones send.
struct FakeThreads {
    events: mpsc::Sender<InputEvent>,
    waker: Arc<dyn Waker>,
    log: mpsc::Sender<String>,
}

impl InputRuntime for FakeThreads {
    fn send(&mut self, command: InputCommand) -> Result<(), ServiceStopped> {
        if let InputCommand::SetMode(mode) = &command {
            self.events
                .send(InputEvent::ModeChanged {
                    mode: *mode,
                    source: ModeSource::Tray,
                })
                .unwrap();
            self.waker.wake();
        }
        let name = format!("{command:?}");
        self.log
            .send(name.split('(').next().unwrap().to_owned())
            .unwrap();
        Ok(())
    }
    fn shutdown(&mut self) {
        let _closed = self.log.send("stopped".to_owned());
    }
}

thread_local! {
    static LOG: RefCell<Option<mpsc::Sender<String>>> = const { RefCell::new(None) };
    static NOTE: Rc<RefCell<Option<String>>> = Rc::default();
}

fn start_fake(
    _config: StartConfig,
    waker: Option<Arc<dyn Waker>>,
) -> Result<(InputService, Vec<RejectedProfile>), StartError> {
    let (events, received) = mpsc::channel();
    let threads = FakeThreads {
        events,
        waker: waker.unwrap(),
        log: LOG.with(|l| l.borrow().clone()).unwrap(),
    };
    Ok((
        InputService::new(Box::new(threads), received, builtin_profiles(), vec![]),
        vec![],
    ))
}

/// A host whose windows stay hidden.
struct Running {
    window: HWND,
    saved: Rc<RefCell<Saved>>,
    log: mpsc::Receiver<String>,
}

fn running(class: &'static str) -> Running {
    let answered = StoredLedger::Known(Vec::new());
    let list = World::new(&TestKey::new(), r"C:\okey.exe", answered);
    running_with(class, &list)
}

fn running_with(class: &'static str, privacy: &World) -> Running {
    let version = Version::parse("0.1.0").unwrap();
    running_after(class, privacy, Updates::impossible(version))
}

fn running_after(class: &'static str, privacy: &World, updates: Updates) -> Running {
    let saved = Rc::new(RefCell::new(Saved::default()));
    let (tx, log) = mpsc::channel();
    LOG.with(|l| *l.borrow_mut() = Some(tx));
    let crash = NOTE.with(Rc::clone);
    let [settings, modes, launcher, macros] = [(); 4].map(|()| MemoryStore(saved.clone()));
    let window = test_api::start(class, |waker| {
        let parts = ShellParts {
            settings: Box::new(settings),
            modes: Box::new(modes),
            launcher: Box::new(launcher),
            macros: Box::new(macros),
            data: Box::new(NoFolder),
            crash: Box::new(Note(crash.clone())),
            input: Box::new(Win32InputStarter::new(start_fake, waker)),
            ads: AdsLicensing::new(AdCatalog::empty(), 0),
            system: SystemFacts {
                theme: TaskbarTheme::Dark,
                data_dir: None,
                program_dir: Some(r"C:\OKey".to_owned()),
                version: "0.1.0",
                elevated: false,
            },
        };
        ShellApp::start(parts, privacy.parts(), updates)
    });
    Running { window, saved, log }
}

/// Handles every waiting message; `true` when one of them was the request to leave.
fn pump() -> bool {
    let mut message = MSG::default();
    let mut quit = false;
    // SAFETY: standard, non-waiting loop of this thread.
    while unsafe { PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) } != 0 {
        quit |= message.message == WM_QUIT;
        // SAFETY: message read above.
        unsafe { DispatchMessageW(&message) };
    }
    quit
}

/// Identifiers of the fields and lists in the settings window, in order.
fn child_ids(window: HWND) -> Vec<(i32, String)> {
    unsafe extern "system" fn add(child: HWND, list: isize) -> i32 {
        let mut class = [0_u16; 32];
        // SAFETY: `class` is valid for 32 units; `list` is the vector passed below.
        unsafe {
            let n = GetClassNameW(child, class.as_mut_ptr(), 32);
            let name = String::from_utf16_lossy(&class[..usize::try_from(n).unwrap()]);
            (*(list as *mut Vec<(i32, String)>)).push((GetDlgCtrlID(child), name));
        }
        1
    }
    let mut list = Vec::new();
    // SAFETY: the callback only uses `list` during this call.
    unsafe { EnumChildWindows(window, Some(add), (&raw mut list) as isize) };
    list
}

fn item(window: HWND, id: i32) -> HWND {
    // SAFETY: plain values.
    let control = unsafe { GetDlgItem(window, id) };
    assert!(!control.is_null(), "no control {id}");
    control
}

/// What a control reports when the user changes its selection.
fn choose(window: HWND, id: i32, set: u32, index: usize, code: u32) {
    send(item(window, id), set, index, 0);
    let packed = usize::try_from(id).unwrap() | (code as usize) << 16;
    send(window, WM_COMMAND, packed, 0);
    pump();
}

fn click(window: HWND, id: i32) {
    // A button ignores BM_CLICK in a window that is not active (documented); the mouse always
    // activates the window first.
    // SAFETY: window of this thread; only its own message queue is affected.
    unsafe { SetActiveWindow(window) };
    send(item(window, id), BM_CLICK, 0, 0);
    pump();
}

const PAGES: i32 = 10;
const FIRST_FIELD: i32 = 100;
/// Values of the first field of a page, when all of them are visible.
const FIRST_VALUE: i32 = 1000;
const CLOSE: i32 = 2;

fn open_settings(r: &Running) -> HWND {
    assert!(!r.window.is_null());
    test_api::with_app(ShellApp::open_settings);
    let settings = test_api::settings_window().expect("settings window open");
    // SAFETY: valid window.
    assert_eq!(unsafe { IsWindowVisible(settings) }, 0, "hidden in tests");
    settings
}

#[test]
fn a_change_in_the_window_reaches_the_settings_file_and_the_input_threads() {
    let r = running("OkeyHostTest1");
    let settings = open_settings(&r);
    assert_eq!(text_of(settings), "OKey — Cài đặt");
    // Typing method → VNI.
    click(settings, FIRST_VALUE + 1);
    assert_eq!(
        r.saved.borrow().settings.input.typing.input_method,
        InputMethod::Vni
    );
    // Spell check off, then on again.
    click(settings, FIRST_FIELD + 4);
    assert!(!r.saved.borrow().settings.input.typing.spell_check);
    click(settings, FIRST_FIELD + 4);
    assert!(r.saved.borrow().settings.input.typing.spell_check);
    assert_eq!(
        r.log.try_iter().collect::<Vec<_>>(),
        ["SetOptions", "SetOptions", "SetOptions"]
    );
    // Showing the window again keeps the same one.
    assert_eq!(open_settings(&r), settings);
    test_api::finish();
}

#[test]
fn changing_the_language_rebuilds_the_open_window_in_place() {
    let r = running("OkeyHostTest2");
    let settings = open_settings(&r);
    choose(settings, PAGES, LB_SETCURSEL, 3, LBN_SELCHANGE);
    choose(settings, FIRST_FIELD, CB_SETCURSEL, 1, CBN_SELCHANGE);
    assert_eq!(text_of(settings), "OKey — Settings");
    assert_eq!(text_of(item(settings, CLOSE)), "&Close");
    assert_eq!(test_api::settings_window(), Some(settings));
    // Restore defaults: the question is answered yes, the language follows Windows again.
    let fields = child_ids(settings);
    let reset = fields
        .iter()
        .rev()
        .find(|(id, c)| *id >= FIRST_FIELD && c == "Button");
    click(settings, reset.unwrap().0);
    assert_eq!(text_of(settings), "OKey — Cài đặt");
    test_api::finish();
}

#[test]
fn a_name_typed_in_the_box_goes_to_the_list_and_the_box_is_emptied() {
    let r = running("OkeyHostTest3");
    let settings = open_settings(&r);
    choose(settings, PAGES, LB_SETCURSEL, 1, LBN_SELCHANGE);
    let fields = child_ids(settings);
    let edit = fields.iter().find(|(_, c)| c == "Edit").unwrap().0;
    set_text(item(settings, edit), "Racer.exe");
    click(settings, edit + 1);
    let app = AppId::from_image_path("racer.exe").unwrap();
    assert_eq!(r.saved.borrow().settings.input.game_exceptions, [app]);
    assert_eq!(text_of(item(settings, edit)), "");
    // Delete it again: the last button acts on the list.
    click(settings, edit + 2);
    assert!(r.saved.borrow().settings.input.game_exceptions.is_empty());
    test_api::finish();
}

#[test]
fn opening_and_closing_the_window_fifty_times_leaves_nothing_behind() {
    use windows_sys::Win32::System::Threading::GetProcessHandleCount;
    let counts = || {
        let mut handles = 0;
        // SAFETY: pseudo-handle of this process; `handles` is valid for writes.
        unsafe {
            let me = GetCurrentProcess();
            GetProcessHandleCount(me, &mut handles);
            (GetGuiResources(me, 0), GetGuiResources(me, 1), handles)
        }
    };
    let r = running("OkeyHostTest4");
    let cycle = |page| {
        let settings = open_settings(&r);
        choose(settings, PAGES, LB_SETCURSEL, page, LBN_SELCHANGE);
        click(settings, CLOSE);
        assert_eq!(test_api::settings_window(), None);
        // SAFETY: plain value; the window must be gone.
        assert_eq!(unsafe { IsWindow(settings) }, 0);
    };
    (0..5).for_each(|i| cycle(i % 3));
    let before = counts();
    (0..50).for_each(|i| cycle(i % 3));
    let after = counts();
    // A leak would add at least one of something per cycle; Windows itself moves the counts by
    // one or two when the machine is busy.
    for (kind, before, after) in [
        ("GDI objects", before.0, after.0),
        ("windows and menus", before.1, after.1),
        ("handles", before.2, after.2),
    ] {
        assert!(after <= before + 2, "{kind}: {before} → {after}");
    }
    test_api::finish();
}

#[test]
fn a_click_on_the_icon_changes_the_mode_and_the_last_mode_is_saved_later() {
    const NIN_SELECT: isize = 0x400;
    let r = running("OkeyHostTest5");
    assert_eq!(test_api::glyph(), TrayGlyph::Vietnamese);
    send(r.window, WM_OKEY_TRAY, 0, NIN_SELECT);
    pump();
    assert_eq!(test_api::glyph(), TrayGlyph::English);
    // With the keyboard: Enter may be reported twice, which must not change back.
    for _ in 0..2 {
        send(r.window, WM_OKEY_TRAY, 0, NIN_SELECT | 1);
    }
    pump();
    assert_eq!(test_api::glyph(), TrayGlyph::Vietnamese);
    send(r.window, WM_OKEY_TRAY, 0, NIN_SELECT);
    pump();
    assert_eq!(
        r.saved.borrow().settings.input.initial_mode,
        InputMode::Vietnamese,
        "not yet"
    );
    test_api::fire_timers(r.window);
    assert_eq!(
        r.saved.borrow().settings.input.initial_mode,
        InputMode::English
    );
    // A menu is never shown in tests; asking for it must do nothing.
    send(r.window, WM_OKEY_TRAY, 0, 0x7B);
    test_api::finish();
}

#[test]
fn explorer_restart_theme_and_screen_changes_and_unknown_messages_are_harmless() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        WM_DISPLAYCHANGE, WM_DPICHANGED, WM_SETTINGCHANGE,
    };
    let r = running("OkeyHostTest6");
    let name = wide("TaskbarCreated");
    // SAFETY: NUL-terminated name.
    let created = unsafe { RegisterWindowMessageW(name.as_ptr()) };
    for message in [created, WM_SETTINGCHANGE, WM_DISPLAYCHANGE, WM_DPICHANGED] {
        assert_eq!(send(r.window, message, 0, 0), 0);
        pump();
    }
    let settings = open_settings(&r);
    // Forged messages with nonsense: no pointer is followed, no unknown field is used.
    send(settings, WM_DPICHANGED, usize::MAX, 0x1234);
    send(settings, WM_COMMAND, 9_999, 0x1234);
    send(r.window, 0x8000 + 77, usize::MAX, -1);
    pump();
    assert_eq!(test_api::settings_window(), Some(settings));
    test_api::finish();
}

#[test]
fn windows_shutting_down_saves_and_stops_receiving_keys() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{WM_ENDSESSION, WM_QUERYENDSESSION};
    let r = running("OkeyHostTest7");
    test_api::with_app(|app| {
        app.menu_command(crate::application::menu::MenuCommand::SetMode(
            InputMode::English,
        ));
    });
    pump();
    assert_eq!(send(r.window, WM_QUERYENDSESSION, 0, 0), 1);
    assert_eq!(
        r.saved.borrow().settings.input.initial_mode,
        InputMode::English
    );
    send(r.window, WM_ENDSESSION, 0, 0);
    assert!(!r.log.try_iter().any(|l| l == "stopped"), "was cancelled");
    send(r.window, WM_ENDSESSION, 1, 0);
    assert!(r.log.try_iter().any(|l| l == "stopped"));
    // SAFETY: plain value.
    assert_eq!(unsafe { IsWindow(r.window) }, 0, "no icon without typing");
    test_api::finish();
}

#[test]
fn asking_okey_to_close_ends_the_message_loop_cleanly() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};
    let r = running("OkeyHostTest8");
    let settings = open_settings(&r);
    // SAFETY: plain values.
    unsafe { PostMessageW(r.window, WM_CLOSE, 0, 0) };
    test_api::run_message_loop();
    test_api::finish();
    // SAFETY: plain values.
    unsafe {
        assert_eq!(IsWindow(r.window), 0);
        assert_eq!(IsWindow(settings), 0);
    }
    assert!(r.log.try_iter().any(|l| l == "stopped"));
}

#[test]
fn a_second_copy_finds_the_lock_taken_and_wakes_the_first() {
    // Own names: the real OKey of the user is neither found nor disturbed.
    let id = std::process::id();
    let lock = format!(r"Local\okey-test-{id}");
    let mut first = NamedMutexGate::new(&lock, "OkeyHostTest9");
    let mut second = NamedMutexGate::new(&lock, "OkeyHostTest9");
    assert!(first.acquire() && first.acquire());
    assert!(!second.acquire());
    assert!(!second.signal_running(), "the first has no window yet");
    second.pause();
    let r = running("OkeyHostTest9");
    let class = wide("OkeyHostTest9");
    // SAFETY: NUL-terminated name; `owner` is valid for writes.
    unsafe {
        assert_eq!(FindWindowW(class.as_ptr(), std::ptr::null()), r.window);
        let mut owner = 0;
        GetWindowThreadProcessId(r.window, &mut owner);
        assert_eq!(owner, id);
    }
    assert!(second.signal_running());
    pump();
    test_api::with_app(|app| assert!(app.widget_view().is_some()));
    test_api::finish();
    drop(first);
    assert!(second.acquire(), "free once the first is gone");
}

fn focus() -> HWND {
    // SAFETY: no arguments; focus of this thread only.
    unsafe { GetFocus() }
}

fn set_focus(window: HWND) {
    // SAFETY: window of this thread. This thread is not in the foreground, so the window the
    // user works in keeps the keyboard.
    unsafe { SetFocus(window) };
}

/// Runs a scenario about the keyboard focus until nothing on the desktop interferes: another
/// program coming to the front takes the focus away from this thread at any moment. A wrong
/// result (focus on another control) fails at once; only "no focus at all" is tried again.
#[track_caller]
fn undisturbed(mut scenario: impl FnMut() -> HWND, expected: HWND) {
    for _ in 0..20 {
        let got = scenario();
        if !got.is_null() {
            assert_eq!(got, expected);
            return;
        }
    }
    panic!("the focus is always lost");
}

/// The settings window on the page with the lists; also the identifier of the name box.
fn open_lists(r: &Running) -> (HWND, i32) {
    let settings = open_settings(r);
    choose(settings, PAGES, LB_SETCURSEL, 1, LBN_SELCHANGE);
    let edit = child_ids(settings)
        .iter()
        .find(|(_, c)| c == "Edit")
        .unwrap()
        .0;
    (settings, edit)
}

#[test]
fn the_keyboard_moves_on_when_the_button_it_was_on_gets_disabled() {
    let r = running("OkeyHostTest10");
    let (settings, edit) = open_lists(&r);
    let remove = item(settings, edit + 2);
    let scenario = || {
        set_text(item(settings, edit), "racer.exe");
        click(settings, edit + 1);
        assert!(is_enabled(remove));
        set_focus(remove);
        click(settings, edit + 2);
        assert!(!is_enabled(remove));
        focus()
    };
    // The next one that can be used.
    undisturbed(scenario, item(settings, CLOSE));
    test_api::finish();
}

#[test]
fn a_refused_name_stays_in_the_box_so_it_can_be_corrected() {
    let r = running("OkeyHostTest11");
    let (settings, edit) = open_lists(&r);
    set_text(item(settings, edit), "a:b");
    click(settings, edit + 1);
    let note = (edit + 3, String::from("Static"));
    assert!(child_ids(settings).contains(&note), "the reason is shown");
    assert_eq!(text_of(item(settings, edit)), "a:b");
    set_text(item(settings, edit), "ab.exe");
    click(settings, edit + 1);
    assert_eq!(r.saved.borrow().settings.input.game_exceptions.len(), 1);
    assert_eq!(text_of(item(settings, edit)), "");
    test_api::finish();
}

#[test]
fn the_keyboard_stays_in_its_field_when_the_window_is_rebuilt() {
    let r = running("OkeyHostTest15");
    let settings = open_settings(&r);
    choose(settings, PAGES, LB_SETCURSEL, 1, LBN_SELCHANGE);
    // Choosing "Custom" adds a row of fields below the list the keyboard is in.
    let mut custom = 0;
    let scenario = || {
        custom = 2 - custom;
        set_focus(item(settings, FIRST_FIELD));
        choose(settings, FIRST_FIELD, CB_SETCURSEL, custom, CBN_SELCHANGE);
        // The control is a new one with the same number.
        if focus() == item(settings, FIRST_FIELD) {
            settings
        } else {
            focus()
        }
    };
    undisturbed(scenario, settings);
    test_api::finish();
}

#[test]
fn coming_back_to_the_window_returns_to_the_same_field() {
    use windows_sys::Win32::UI::WindowsAndMessaging::WM_ACTIVATE;
    let r = running("OkeyHostTest12");
    let settings = open_settings(&r);
    let check = item(settings, FIRST_FIELD + 4);
    let scenario = || {
        set_focus(check);
        if focus() != check {
            return null_mut();
        }
        send(settings, WM_ACTIVATE, 0, 0);
        set_focus(null_mut());
        // What Windows does when the window becomes active again.
        set_focus(settings);
        focus()
    };
    undisturbed(scenario, check);
    test_api::finish();
}

#[test]
fn coming_back_after_the_value_changed_elsewhere_stops_at_the_new_one() {
    use windows_sys::Win32::UI::WindowsAndMessaging::WM_ACTIVATE;
    let r = running("OkeyHostTest45");
    let settings = open_settings(&r);
    let (telex, vni) = (item(settings, FIRST_VALUE), item(settings, FIRST_VALUE + 1));
    let scenario = || {
        test_api::with_app(|app| {
            app.menu_command(crate::application::menu::MenuCommand::SetInputMethod(
                InputMethod::Telex,
            ))
        });
        set_focus(telex);
        if focus() != telex {
            return null_mut();
        }
        send(settings, WM_ACTIVATE, 0, 0);
        set_focus(null_mut());
        // From the tray.
        test_api::with_app(|app| {
            app.menu_command(crate::application::menu::MenuCommand::SetInputMethod(
                InputMethod::Vni,
            ))
        });
        set_focus(settings);
        focus()
    };
    undisturbed(scenario, vni);
    test_api::finish();
}

#[test]
fn leaving_an_open_list_without_a_choice_changes_nothing() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CB_GETCURSEL, CBN_CLOSEUP, CBN_SELENDCANCEL,
    };
    let r = running("OkeyHostTest13");
    let settings = open_settings(&r);
    // The shortcut that switches modes.
    choose(settings, PAGES, LB_SETCURSEL, 1, LBN_SELCHANGE);
    let list = item(settings, FIRST_FIELD);
    send(list, CB_SETCURSEL, 1, 0);
    for code in [CBN_SELENDCANCEL, CBN_CLOSEUP] {
        let packed = usize::try_from(FIRST_FIELD).unwrap() | (code as usize) << 16;
        send(settings, WM_COMMAND, packed, 0);
    }
    pump();
    assert_eq!(send(list, CB_GETCURSEL, 0, 0), 0);
    assert_eq!(r.saved.borrow().settings, UserSettings::default());
    test_api::finish();
}

#[test]
fn the_name_of_the_page_list_for_screen_readers_follows_the_language() {
    let r = running("OkeyHostTest14");
    let settings = open_settings(&r);
    // The unnumbered label created first.
    let label = item(settings, 0);
    assert_eq!(text_of(label), "Nhóm cài đặt");
    choose(settings, PAGES, LB_SETCURSEL, 3, LBN_SELCHANGE);
    choose(settings, FIRST_FIELD, CB_SETCURSEL, 1, CBN_SELCHANGE);
    assert_eq!(text_of(label), "Settings groups");
    test_api::finish();
}

#[test]
fn no_input_method_editor_is_loaded_for_the_windows_of_okey() {
    use windows_sys::Win32::System::Threading::GetProcessHandleCount;
    use windows_sys::Win32::UI::Input::Ime::ImmGetDefaultIMEWnd;
    let handles = || {
        let mut count = 0;
        // SAFETY: pseudo-handle of this process; `count` is valid for writes.
        unsafe { GetProcessHandleCount(GetCurrentProcess(), &mut count) };
        count
    };
    let r = running("OkeyHostTest16");
    let before = handles();
    let settings = open_settings(&r);
    for page in [2, 0, 1] {
        choose(settings, PAGES, LB_SETCURSEL, page, LBN_SELCHANGE);
        set_focus(item(settings, PAGES));
        let first = if page == 0 { FIRST_VALUE } else { FIRST_FIELD };
        set_focus(item(settings, first));
        pump();
    }
    let list = item(settings, FIRST_FIELD);
    // SAFETY: plain value.
    let ime_window = unsafe { ImmGetDefaultIMEWnd(list) };
    assert!(ime_window.is_null(), "typing goes through OKey itself");
    // Known limit, not covered here: a text box that gets the keyboard loads the Text Input
    // Framework by itself, about 23 handles more.
    let after = handles();
    assert!(after <= before + 15, "handles kept: {before} → {after}");
    test_api::finish();
}

#[path = "sheet_host_tests.rs"]
mod sheet_host_tests;
#[path = "update_host_tests.rs"]
mod update_host_tests;
#[path = "widget_host_tests.rs"]
mod widget_host_tests;

#[path = "macro_host_tests.rs"]
mod macro_host_tests;
