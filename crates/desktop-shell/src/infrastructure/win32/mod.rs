//! Win32 adapters (Windows only) — the only module allowed to use `unsafe`. Every `unsafe` block states its invariant in a
//! `SAFETY:` comment. Everything here runs on the UI thread; keys are handled by the threads of
//! `windows-input-integration`, so a slow window never delays typing.

#![allow(unsafe_code, reason = "FFI boundary of the crate")]

mod card_part;
mod carry;
mod clipboard;
mod controls;
mod crash_note;
mod drop_target;
mod fields;
mod file_dialog;
pub mod files;
mod floating_button;
mod fullscreen_watch;
mod grid_drag;
mod grid_events;
mod group_box;
mod host;
#[cfg(test)]
mod host_tests;
mod hotkey;
mod icon;
mod input;
pub mod instance;
mod item_menu;
mod jobs;
mod launcher_grid;
mod layered;
mod link_reader;
mod mark;
mod message;
mod net_process;
mod opener;
mod own_message;
mod paint;
mod pencil;
mod privacy_system;
mod quiet_crash;
mod settings_layout;
mod settings_window;
mod sheet_window;
mod site_mark;
mod startup;
mod surface;
mod system;
#[cfg(test)]
mod test_picture;
mod text_tools_window;
mod theme;
mod tray;
mod update_place;
mod update_run;
mod widget_board;
mod widget_clock;
mod widget_dates;
mod widget_keys;
mod widget_month;
mod widget_page;
mod widget_place;
mod widget_stopwatch;
mod widget_timer;
mod widget_window;

use std::path::{Path, PathBuf};

use ads_licensing::application::service::AdsLicensing;
use privacy_permissions::application::center::Parts as PrivacyParts;
use privacy_permissions::domain::connection::Version;
use software_update::application::change_over::{After, Opening};

use self::host::{HostOptions, Leaving, run_host};
pub use self::input::StartInput;
use self::instance::NamedMutexGate;
use self::privacy_system::PrivacySystem;
use self::update_place::Place;
use crate::application::launch::{Launch, decide_start, keep_others_away};
use crate::application::ports::{LauncherStore, MacroStore, ModeMemoryStore, SettingsStore};
use crate::application::shell::{ShellApp, ShellParts, SystemFacts};
use crate::application::text::{TextKey, text};
use crate::application::updates::Updates;
use crate::domain::installation::{PORTABLE_MARKER, resolve_data_location, runs_from_archive};
use crate::domain::language::UiLanguage;
use crate::infrastructure::storage::crash_file::CrashFile;
use crate::infrastructure::storage::data_folder::FolderOnDisk;
use crate::infrastructure::storage::file_ops::DiskOps;
use crate::infrastructure::storage::file_store::FileStore;
use crate::infrastructure::storage::privacy_store::{ChangesFile, LedgerFile, LogFile};

/// What the composition root puts together.
pub struct Product {
    /// Product version.
    pub version: &'static str,
    /// Sponsor content of this release.
    pub ads: AdsLicensing,
    /// Starts the input integration.
    pub start_input: StartInput,
}

/// Number of the logo among the resources of `okey.exe` (`crates/okey/build/resources.rs`).
const LOGO: windows_sys::core::PCWSTR = std::ptr::without_provenance(1);

/// NUL-terminated UTF-16.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Tells why OKey does not start.
fn tell(key: TextKey) {
    // The settings are not read yet: the default language.
    let message = text(key, UiLanguage::default());
    message::message_box(std::ptr::null_mut(), message, message::Buttons::Ok);
}

/// Whether the program folder says that the data is kept there.
fn is_portable(exe_dir: Option<&Path>) -> bool {
    exe_dir.is_some_and(|d| system::file_exists(&d.join(PORTABLE_MARKER)))
}

/// Folder with the files of the user.
fn data_dir(exe_dir: Option<&Path>, is_portable: bool) -> Option<PathBuf> {
    let local = system::local_app_data();
    resolve_data_location(exe_dir, is_portable, local.as_deref()).map(|l| l.dir)
}

/// Ends the helper process with its answer.
#[allow(
    clippy::disallowed_methods,
    reason = "the helper answers with its exit code; it holds nothing to clean up"
)]
fn leave(code: i32) -> ! {
    std::process::exit(code)
}

/// Runs OKey until the user leaves. Started as a helper (`opener`), it only does that one thing,
/// such as opening a shortcut or showing the window that converts text: no key handling, no
/// tray icon. When another copy is already
/// running, asks it to show itself and returns at once.
pub fn run(product: Product) {
    // First of all: from here on nothing of the memory reaches the disk.
    quiet_crash::keep_memory_private();
    crash_note::be_silent();
    if let Some(helper) = opener::helper() {
        leave(opener::run_helper(helper, product.version));
    }
    let exe_dir = system::exe_dir();
    let is_portable = is_portable(exe_dir.as_deref());
    let temporary = system::temporary_folder();
    if let (Some(dir), Some(temporary)) = (&exe_dir, &temporary)
        && runs_from_archive(dir, is_portable, temporary)
    {
        tell(TextKey::ExtractFirst);
        return;
    }
    let is_watched = update_run::is_watched();
    let mut gate = NamedMutexGate::product();
    match decide_start(&mut gate, &mut NamedMutexGate::watching(), is_watched) {
        Launch::Run => {}
        Launch::HandedOver => return,
        Launch::Stuck => {
            tell(TextKey::AlreadyRunningStuck);
            return;
        }
    }
    let dir = data_dir(exe_dir.as_deref(), is_portable);
    // A version Cargo accepts but OKey does not is a mistake a test finds; it is never offered
    // anything then.
    let version = Version::parse(product.version);
    let place = exe_dir.clone().filter(|_| version.is_some());
    let place = place.map(|program| Place::new(program, dir.clone()));
    let version = version.unwrap_or(Version::NONE);
    if let Some(dir) = &dir {
        crash_note::note_failures(dir, version);
    }
    let opening = place.as_ref().map(|p| p.open(version, is_watched));
    let opening = opening.unwrap_or(Opening::Usual(None));
    if opening == Opening::StartAgain {
        drop(gate);
        restart(place.as_ref());
        return;
    }
    let facts = SystemFacts {
        theme: system::taskbar_theme(),
        data_dir: dir.as_ref().map(|d| d.display().to_string()),
        program_dir: exe_dir.map(|d| d.display().to_string()),
        version: product.version,
        elevated: system::is_elevated(),
    };
    let settings: Box<dyn SettingsStore> = Box::new(FileStore::new(DiskOps, dir.clone()));
    let modes: Box<dyn ModeMemoryStore> = Box::new(FileStore::new(DiskOps, dir.clone()));
    let macros: Box<dyn MacroStore> = Box::new(FileStore::new(DiskOps, dir.clone()));
    let data = Box::new(FolderOnDisk::new(DiskOps, dir.clone()));
    let crash = CrashFile::new(DiskOps, dir.clone(), crash_note::windows_build);
    let launcher: Box<dyn LauncherStore> = Box::new(FileStore::new(DiskOps, dir.clone()));
    let privacy = PrivacyParts {
        ledger: Box::new(LedgerFile::new(DiskOps, dir.clone())),
        changes: Box::new(ChangesFile::new(DiskOps, dir.clone())),
        log: Box::new(LogFile::new(DiskOps, dir)),
        system: Box::new(PrivacySystem::new(system::exe_path(), facts.elevated)),
    };
    let updates = place.as_ref().map_or_else(
        || Updates::impossible(version),
        |p| p.updates(version, opening, facts.elevated),
    );
    let Product {
        ads, start_input, ..
    } = product;
    let leaving = run_host(HostOptions::PRODUCT, move |waker| {
        let parts = ShellParts {
            settings,
            modes,
            launcher,
            macros,
            data,
            crash: Box::new(crash),
            input: Box::new(input::Win32InputStarter::new(start_input, waker)),
            ads,
            system: facts,
        };
        ShellApp::start(parts, privacy, updates)
    });
    // Taken before the other lock is released: nobody else gets in between.
    let mut watch = NamedMutexGate::watching();
    let changes = leaving == Leaving::ChangeOver && keep_others_away(&mut watch);
    // Released last: a new copy may start only when this one handles no key any more.
    drop(gate);
    if changes && let Some(place) = &place {
        if place.change_over(watch) == After::NothingRuns {
            tell(TextKey::NotStartedAgain);
        }
    } else if leaving != Leaving::ForGood {
        // Without that lock too: what was downloaded is dropped, and the user is told.
        restart(place.as_ref());
    }
}

/// Starts OKey again; says so when Windows refuses, because nothing of OKey is left then.
fn restart(place: Option<&Place>) {
    if !place.is_some_and(Place::start) {
        tell(TextKey::NotStartedAgain);
    }
}
