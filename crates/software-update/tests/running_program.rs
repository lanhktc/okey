//! Feature-Test — a program that is really running is replaced, and the previous one is put
//! back while the new one runs. The program is a copy of the command interpreter of Windows
//! that waits for input; nothing is typed and no window opens.
#![cfg(windows)]
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "test; starts programs in a folder of its own"
)]

mod common;

use std::process::{Child, Command, Stdio};

use common::*;
use privacy_permissions::domain::connection::ProgramFile;
use software_update::application::ports::ProgramFiles;
use software_update::infrastructure::disk::RealDisk;
use software_update::infrastructure::program_folder::ProgramFolder;

struct Program(Child);

impl Drop for Program {
    fn drop(&mut self) {
        let _ended_already = self.0.kill();
        let _reaped = self.0.wait();
    }
}

fn run(computer: &Computer, name: &str) -> Program {
    let mut command = Command::new(computer.folder.join(name));
    command.stdin(Stdio::piped()).stdout(Stdio::null());
    Program(command.spawn().unwrap())
}

/// `okey.exe` is a program of version "old", `okey.exe.new` one of version "new".
fn with_programs() -> (Computer, ProgramFolder<RealDisk>, [Vec<u8>; 2]) {
    let computer = Computer::new();
    let shell = std::fs::read(std::env::var("ComSpec").unwrap()).unwrap();
    // Bytes behind the end of a program change nothing about it.
    let versions = ["old", "new"].map(|v| [&shell[..], v.as_bytes()].concat());
    std::fs::write(computer.folder.join("okey.exe"), &versions[0]).unwrap();
    std::fs::write(computer.folder.join("okey.exe.new"), &versions[1]).unwrap();
    let files = ProgramFolder::new(RealDisk, computer.folder.clone(), None);
    (computer, files, versions)
}

#[test]
fn thay_okey_exe_dang_chay_roi_dat_lai_trong_luc_ban_moi_dang_chay() {
    let (computer, mut files, [old, new]) = with_programs();
    let read = |name: &str| std::fs::read(computer.folder.join(name)).ok();
    let previous = run(&computer, "okey.exe");
    files.swap_in(ProgramFile::Okey).unwrap();
    assert!(read("okey.exe") == Some(new) && read("okey.old.exe") == Some(old.clone()));
    assert_eq!(read("okey.exe.new"), None);

    let next = run(&computer, "okey.exe");
    files.put_back(ProgramFile::Okey).unwrap();
    assert!(read("okey.exe") == Some(old.clone()) && read("okey.old.exe").is_none());
    let again = run(&computer, "okey.exe");
    assert!(
        files.clean_up().is_err(),
        "the new one still runs under its second name"
    );
    drop((previous, next, again));
    files.clean_up().unwrap();
    let left = computer.program_and_data();
    let names: Vec<_> = left.keys().collect();
    assert_eq!(names.len(), 8, "{names:?}");
    assert!(read("okey.exe") == Some(old));
}

#[test]
fn ban_cu_duoc_giu_khong_xoa_duoc_khi_con_chay_va_xoa_duoc_khi_da_thoat() {
    let (computer, mut files, _) = with_programs();
    let previous = run(&computer, "okey.exe");
    files.swap_in(ProgramFile::Okey).unwrap();
    assert!(files.clean_up().is_err());
    drop(previous);
    files.clean_up().unwrap();
    assert_eq!(computer.read("okey.old.exe"), "-");
}

#[test]
fn ngat_ngay_sau_khi_them_ten_phu_thi_dat_lai_van_an_toan_khi_okey_dang_chay() {
    let (computer, mut files, [old, _]) = with_programs();
    let previous = run(&computer, "okey.exe");
    let path = |name: &str| computer.folder.join(name);
    std::fs::hard_link(path("okey.exe"), path("okey.old.exe")).unwrap();
    files.put_back(ProgramFile::Okey).unwrap();
    assert!(std::fs::read(path("okey.exe")).unwrap() == old);
    drop(previous);
    files.clean_up().unwrap();
    assert!(std::fs::read(path("okey.exe")).unwrap() == old);
    assert_eq!(computer.program_and_data_names().len(), 8);
}

#[test]
fn thu_muc_binh_thuong_thi_cap_nhat_duoc_va_viec_xem_thu_khong_de_lai_gi() {
    let computer = Computer::new();
    let before = computer.everything();
    let mut files = ProgramFolder::new(RealDisk, computer.folder.clone(), None);
    assert_eq!(files.check_folder(), Ok(()));
    assert_eq!(computer.everything(), before);
}
