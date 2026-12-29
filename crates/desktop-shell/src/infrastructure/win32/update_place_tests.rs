//! A real folder of this test only; the "program" in it is played by a few bytes Windows
//! refuses to start.

#![allow(
    clippy::disallowed_methods,
    reason = "works in a temporary folder that it deletes"
)]

use software_update::application::change_over::End;

use super::*;

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _nothing_else_is_in_it = std::fs::remove_dir_all(&self.0);
    }
}

fn v(text: &str) -> Version {
    Version::parse(text).unwrap()
}

/// A portable copy with an update at this step.
fn with_update(name: &str, step: &str) -> (Folder, Place) {
    let name = format!("okey-place-test-{}-{name}", std::process::id());
    let folder = Folder(std::env::temp_dir().join(name));
    let data = folder.0.join("data");
    std::fs::create_dir_all(&data).unwrap();
    let state = format!(
        "schema = 1\nskipped = []\nblocked = []\n[update]\ntarget = \"0.2.0\"\nprevious = \"0.1.0\"\n\
         place = \"portable\"\nstep = \"{step}\"\nstarts = 0\nblocks = false\ntold = false\nfiles = [\"okey.exe\"]\n"
    );
    std::fs::write(data.join("update.toml"), state).unwrap();
    std::fs::write(folder.0.join("okey.exe"), "old").unwrap();
    std::fs::write(folder.0.join("okey.exe.new"), "new").unwrap();
    let place = Place::new(folder.0.clone(), Some(data));
    (folder, place)
}

#[test]
fn an_unfinished_download_is_dropped_before_anything_else_starts() {
    let (folder, place) = with_update("open", "verified");
    let opening = place.open(v("0.1.0"), false);
    let told = Opening::Usual(Some(End::NotInstalled(v("0.2.0"))));
    assert_eq!(opening, told);
    assert!(!folder.0.join("okey.exe.new").exists());
    assert_eq!(place.open(v("0.1.0"), false), Opening::Usual(None));
    let updates = place.updates(v("0.1.0"), opening, true);
    assert!(
        updates.facts.elevated && !updates.facts.is_okey_exe,
        "a test program"
    );
    assert!((updates.clock)() > 1_700_000_000);
}

#[test]
fn a_new_version_windows_does_not_start_is_taken_back() {
    let (folder, place) = with_update("change", "verified");
    let watch = NamedMutexGate::new("Local\\okey-place-test", "OkeyPlaceTest");
    // Neither of the two is a program, so nothing runs in the end, and the caller says so.
    assert_eq!(place.change_over(watch), After::NothingRuns);
    assert_eq!(std::fs::read(folder.0.join("okey.exe")).unwrap(), b"old");
    assert!(!place.start());
    let told = Opening::Usual(Some(End::RolledBack(v("0.2.0"))));
    assert_eq!(place.open(v("0.1.0"), false), told);
}

#[test]
fn the_new_version_is_left_to_the_one_that_watches() {
    let (_folder, place) = with_update("watch", "awaiting");
    assert_eq!(place.open(v("0.2.0"), true), Opening::UnderWatch);
    assert_eq!(place.open(v("0.2.0"), false), Opening::WatchItself);
}
