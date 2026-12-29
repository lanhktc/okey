//! Feature-Test — a copy that runs from a folder: everything stays in it, and a folder that
//! cannot be written is told once. Starting inside a ZIP file is decided in
//! `domain::installation`.
#![allow(clippy::unwrap_used, clippy::panic, reason = "tests")]

mod common;

use std::path::{Path, PathBuf};

use common::disk::{Disk, dir};
use common::privacy::Computer;
use common::*;
use desktop_shell::application::ports::{DataFolder, Deleted};
use desktop_shell::domain::installation::{resolve_data_location, runs_from_archive};
use desktop_shell::infrastructure::storage::data_folder::FolderOnDisk;
use desktop_shell::infrastructure::storage::file_ops::DiskOps;

fn told_about_the_folder(w: &mut World) -> usize {
    let told = w.notifications();
    told.iter().filter(|n| n.contains("không ghi được")).count()
}

#[test]
fn thu_muc_khong_ghi_duoc_thi_bao_mot_lan_van_go_duoc_va_khong_hoi_cua_so_gioi_thieu() {
    let computer = Computer::new();
    let mut w = World::after(Before {
        computer: computer.clone(),
        locked: true,
        ..Before::default()
    });
    assert_eq!(w.input.borrow().starts, 1);
    assert!(
        w.app.consent_view().is_none(),
        "the answer could not be kept"
    );
    assert_eq!(told_about_the_folder(&mut w), 1);
    w.app.started();
    w.app.started();
    assert_eq!(told_about_the_folder(&mut w), 0, "once");
    // Writable again the next time: now it asks.
    let next = World::after(Before {
        computer,
        ..Before::default()
    });
    assert!(next.app.consent_view().is_some());
}

#[test]
fn nguoi_dung_cu_mo_tu_o_dia_khoa_ghi_thi_cung_duoc_bao() {
    let mut w = World::after(Before {
        locked: true,
        ..Before::default()
    });
    assert_eq!(told_about_the_folder(&mut w), 0);
    w.app.started();
    assert_eq!(told_about_the_folder(&mut w), 1);
}

#[test]
fn thu_ghi_thi_khong_de_lai_gi_trong_thu_muc() {
    let disk = Disk::default();
    let mut folder = FolderOnDisk::new(disk.clone(), Some(dir()));
    assert!(folder.is_writable());
    assert!(disk.names().is_empty());
    disk.left.set(Some(0));
    assert!(!folder.is_writable());
    assert!(
        !FolderOnDisk::new(disk, None).is_writable(),
        "no folder at all"
    );
    let mut nowhere = FolderOnDisk::new(Disk::default(), None);
    assert!(nowhere.delete_files() == Deleted::default());
}

#[test]
fn ban_portable_giu_du_lieu_canh_file_chay_chay_tu_file_zip_thi_bi_nhan_ra() {
    let exe = PathBuf::from("D:/OKey");
    let local = Path::new("C:/Users/x/AppData/Local");
    let place = resolve_data_location(Some(&exe), true, Some(local)).unwrap();
    assert!(place.dir.starts_with(&exe));
    let temporary = local.join("Temp");
    assert!(!runs_from_archive(&exe, true, &temporary));
    let unpacked = temporary.join("Temp1_OKey-0.1.0-x64.zip");
    assert!(runs_from_archive(&unpacked, false, &temporary));
}

#[test]
#[allow(clippy::disallowed_methods, reason = "a temporary folder of this run")]
fn thu_ghi_va_xoa_that_tren_dia_chi_dung_toi_file_cua_okey() {
    use std::hash::{BuildHasher, Hasher};
    let unique = std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish();
    let place = std::env::temp_dir().join(format!("okey-test-{unique:016x}"));
    let mut folder = FolderOnDisk::new(DiskOps, Some(place.clone()));
    assert!(folder.is_writable());
    for name in [
        "settings.toml",
        "settings.toml.bak",
        "macros.toml.corrupt2",
        "okey-write-test.tmp",
        "cua-toi.txt",
    ] {
        std::fs::write(place.join(name), "x").unwrap();
    }
    assert!(folder.delete_files().has_others);
    let left: Vec<_> = std::fs::read_dir(&place).unwrap().collect();
    assert_eq!(left.len(), 1, "the file of the user stays");
    std::fs::remove_file(place.join("cua-toi.txt")).unwrap();
    assert_eq!(folder.delete_files(), Deleted::default());
    assert!(!place.exists(), "an empty folder goes");
}
