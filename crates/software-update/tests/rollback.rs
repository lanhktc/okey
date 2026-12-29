//! Feature-Test — whatever goes wrong, and whenever the power is cut, there is an OKey that
//! works.
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::disallowed_methods,
    reason = "test"
)]

mod common;

use common::*;
use privacy_permissions::domain::connection::{ProgramFile, UpdateAim};
use software_update::application::center::CheckResult;
use software_update::application::change_over::{After, End, Opening};
use software_update::domain::state::NotOffered;

const OLD: &str = "okey.exe 0.1.0 good";

#[test]
fn ban_moi_khong_chay_duoc_thi_ban_cu_tro_lai_nguoi_dung_duoc_bao_va_khong_bi_de_nghi_lai() {
    for manner in ["broken", "crashes", "hangs", "crashes-later"] {
        let mut computer = Computer::with_release("0.2.0", manner);
        let before = computer.program_and_data();
        computer.download();
        assert_eq!(computer.change_over(), After::PreviousRuns, "{manner}");
        let started = computer.started.borrow().clone();
        assert_eq!(started, [&format!("okey.exe 0.2.0 {manner}"), OLD]);
        let told = Opening::Usual(Some(End::RolledBack(v("0.2.0"))));
        assert_eq!(computer.open("okey.exe"), (v("0.1.0"), told));
        assert_eq!(computer.program_and_data(), before, "{manner}");
        assert_eq!(
            computer.open("okey.exe").1,
            Opening::Usual(None),
            "told once"
        );

        let (mut center, mut privacy) = (computer.center(Opening::Usual(None)), computer.privacy());
        let found = computer.check(&mut center, &mut privacy).unwrap();
        assert!(matches!(
            found,
            CheckResult::NotOffered {
                why: NotOffered::Blocked,
                ..
            }
        ));
        computer.publish(&Release::new("0.2.1", "good"));
        let found = computer.check(&mut center, &mut privacy).unwrap();
        assert_eq!(found, CheckResult::Available(v("0.2.1")));
    }
}

/// Every file is of one version, nothing an update added is left, the data is as before.
fn assert_consistent(computer: &Computer, version: &str, manner: &str, context: &str) {
    for file in ProgramFile::ALL {
        let expected = String::from_utf8(content(version, file, manner)).unwrap();
        assert_eq!(computer.read(file.name()), expected, "{context}");
    }
    let all = computer.program_and_data();
    let names: Vec<_> = all.keys().collect();
    assert_eq!(all.len(), 8, "{context}: {names:?}");
    assert_eq!(all["data/settings.toml"], "of the user");
}

/// OKey is started after a power cut, and used until the update is over. `first`: the file
/// the user opens.
fn use_okey_again(computer: &Computer, first: &str, manner: &str, context: &str) {
    let okey = computer.read("okey.exe");
    let whole = [OLD.to_owned(), format!("okey.exe 0.2.0 {manner}")];
    assert!(whole.contains(&okey), "{context}: {okey}");
    let (mut version, mut opening) = computer.open_until_it_runs(first);
    if opening == Opening::WatchItself {
        assert_eq!(version, v("0.2.0"), "{context}");
        if manner == "good" {
            let mut center = computer.center(opening);
            assert_eq!(center.works(), Some(End::Installed(version)));
            center.clean_up();
        } else {
            // It ends or hangs again: the next start goes back.
            (version, opening) = computer.open_until_it_runs("okey.exe");
            let told = Opening::Usual(Some(End::RolledBack(v("0.2.0"))));
            assert_eq!((version, opening), (v("0.1.0"), told), "{context}");
        }
    }
    let version = version.to_string();
    let manner = if version == "0.1.0" { "good" } else { manner };
    assert_consistent(computer, &version, manner, context);
    let center = computer.center(Opening::Usual(None));
    assert!(!center.is_busy(), "{context}");
    let again = computer.open("okey.exe").1;
    assert_eq!(again, Opening::Usual(None), "{context}");
}

/// Cuts the power before the first change of the disk, the second, … until nothing is cut.
fn cut_everywhere(manner: &str, first: &str) -> u32 {
    for cut in 0.. {
        let mut computer = Computer::with_release("0.2.0", manner);
        computer.download();
        computer.disk.left.set(Some(cut));
        let after = computer.change_over();
        let is_cut = computer.disk.is_off();
        computer.disk.left.set(None);
        if !is_cut {
            let good = manner == "good";
            assert_eq!(after == After::NewRuns, good);
            return cut;
        }
        let exists = computer.read(first) != "-";
        let first = if exists { first } else { "okey.exe" };
        use_okey_again(
            &computer,
            first,
            manner,
            &format!("{manner}, cut {cut}, {first}"),
        );
    }
    0
}

#[test]
fn mat_dien_sau_bat_ky_buoc_doi_ban_nao_thi_mo_lai_van_co_okey_chay_duoc() {
    let steps = cut_everywhere("good", "okey.exe");
    assert!(steps > 15, "{steps} changes of the disk");
}

#[test]
fn mat_dien_sau_bat_ky_buoc_quay_ve_nao_thi_mo_lai_van_co_okey_chay_duoc() {
    let steps = cut_everywhere("crashes", "okey.exe");
    assert!(steps > 25, "{steps} changes of the disk");
}

#[test]
fn mo_okey_old_exe_khi_cap_nhat_con_do_dang_thi_ban_cu_duoc_khoi_phuc() {
    cut_everywhere("good", "okey.old.exe");
    cut_everywhere("crashes", "okey.old.exe");
}

#[test]
fn mat_dien_lan_nua_ngay_luc_dang_khoi_phuc_thi_van_con_okey_chay_duoc() {
    // The first cut: right after everything was replaced, and in the middle of going back.
    for (manner, first_cut) in [("good", 14), ("crashes", 14), ("crashes", 20)] {
        for second in 0.. {
            let mut computer = Computer::with_release("0.2.0", manner);
            computer.download();
            computer.disk.left.set(Some(first_cut));
            computer.change_over();
            assert!(computer.disk.is_off());
            computer.disk.left.set(Some(second));
            // Whatever it says with a disk that fails: nothing more is changed.
            computer.open("okey.exe");
            let is_cut = computer.disk.is_off();
            computer.disk.left.set(None);
            let context = format!("{manner}, cuts {first_cut} and {second}");
            use_okey_again(&computer, "okey.exe", manner, &context);
            if !is_cut {
                break;
            }
        }
    }
}

#[test]
fn mot_file_khong_thay_duoc_thi_nhung_file_da_doi_duoc_dat_lai_va_phien_ban_khong_bi_chan() {
    let mut computer = Computer::with_release("0.2.0", "good");
    let before = computer.program_and_data();
    computer.download();
    // Somebody took the new program away, as security software does.
    std::fs::remove_file(computer.folder.join("okey.exe.new")).unwrap();
    assert_eq!(computer.change_over(), After::PreviousRuns);
    assert_eq!(*computer.started.borrow(), [OLD], "the new one never ran");
    let told = Opening::Usual(Some(End::NotInstalled(v("0.2.0"))));
    assert_eq!(computer.open("okey.exe").1, told);
    assert_eq!(computer.program_and_data(), before);
    let (mut center, mut privacy) = (computer.center(Opening::Usual(None)), computer.privacy());
    let found = computer.check(&mut center, &mut privacy).unwrap();
    assert_eq!(
        found,
        CheckResult::Available(v("0.2.0")),
        "not the fault of the version"
    );
}

#[test]
fn ban_cu_dung_giua_luc_canh_thi_ban_moi_tu_canh_minh() {
    let mut computer = Computer::with_release("0.2.0", "good");
    computer.download();
    computer.change_over();
    // As if the previous version had been ended before it could agree.
    let mut store = computer.store();
    use software_update::application::ports::UpdateStore;
    use software_update::domain::transaction::Step;
    let mut state = store.load();
    state.transaction.as_mut().unwrap().step = Step::Awaiting { starts: 0 };
    store.save(&state).unwrap();
    let mut center = computer.center(Opening::UnderWatch);
    center.watcher_is_gone();
    let step = store.load().transaction.unwrap().step;
    assert_eq!(step, Step::Awaiting { starts: 1 });
    assert_eq!(center.works(), Some(End::Installed(v("0.2.0"))));
    center.clean_up();
    assert_consistent(&computer, "0.2.0", "good", "watched itself");
    assert_eq!(center.works(), None, "once");
}

#[test]
fn chi_con_file_da_tai_khi_mo_lai_thi_xoa_di_giu_ban_cu_va_bao() {
    let mut computer = Computer::with_release("0.2.0", "good");
    let before = computer.program_and_data();
    computer.download();
    assert!(computer.program_and_data().len() > before.len());
    let told = Opening::Usual(Some(End::NotInstalled(v("0.2.0"))));
    assert_eq!(computer.open("okey.exe").1, told);
    assert_eq!(computer.program_and_data(), before);
}

#[test]
fn file_trang_thai_hong_thi_khong_tu_doi_hay_xoa_file_chuong_trinh_nao() {
    let mut computer = Computer::with_release("0.2.0", "good");
    computer.download();
    computer.change_over();
    std::fs::write(computer.folder.join("data/update.toml"), "schema = 9").unwrap();
    let before = computer.program_and_data();
    assert_eq!(
        computer.open("okey.exe"),
        (v("0.2.0"), Opening::Usual(None))
    );
    assert_eq!(computer.program_and_data(), before);
    let aside = computer.read("data/update.toml.corrupt");
    assert_eq!(aside, "schema = 9", "set aside");
}

#[test]
fn ban_okey_o_thu_muc_khac_khong_dung_toi_lan_cap_nhat_do_dang_cua_ban_nay() {
    use software_update::application::center::{Refused, UpdateCenter};
    use software_update::application::change_over::recover;
    use software_update::domain::recovery::Started;
    use software_update::infrastructure::state_file::StateFile;
    let (mut first, mut second) = (
        Computer::with_release("0.2.0", "good"),
        Computer::with_release("0.2.0", "good"),
    );
    // Two copies that are not portable keep their data in one folder.
    let shared = Computer::new();
    let data = shared.folder.join("data");
    let store = |c: &Computer| StateFile::new(c.disk.clone(), Some(data.clone()));
    let center = |c: &Computer| {
        let files = Box::new(c.files_with_state_in(&data));
        UpdateCenter::new(
            Box::new(store(c)),
            files,
            c.facts.clone(),
            Opening::Usual(None),
        )
    };
    let (mut one, mut privacy) = (center(&first), first.privacy());
    first.check(&mut one, &mut privacy).unwrap();
    let aim = UpdateAim::Download(v("0.2.0"));
    let _unused = one.begin_update(&mut privacy, click(aim)).unwrap();

    std::fs::write(second.folder.join("okey.old.exe"), "of the user").unwrap();
    let before = second.program_and_data();
    let started = Started {
        version: v("0.1.0"),
        as_old_file: false,
        watched: false,
    };
    let opening = recover(
        &mut store(&second),
        &mut second.files_with_state_in(&data),
        started,
    );
    assert_eq!(opening, Opening::Usual(None));
    let (mut two, mut privacy) = (center(&second), second.privacy());
    second.check(&mut two, &mut privacy).unwrap();
    let refused = two.begin_update(&mut privacy, click(aim));
    assert_eq!(refused.unwrap_err(), Refused::OtherCopy);
    two.removed();
    assert_eq!(second.program_and_data(), before);
    // The first copy finishes its own.
    let opening = recover(
        &mut store(&first),
        &mut first.files_with_state_in(&data),
        started,
    );
    let told = Opening::Usual(Some(End::NotInstalled(v("0.2.0"))));
    assert_eq!(opening, told);
}

#[test]
fn go_okey_thi_xoa_file_cap_nhat_de_lai_nhung_khong_xoa_file_cung_ten_cua_nguoi_dung() {
    let mut computer = Computer::with_release("0.2.0", "good");
    computer.download().removed();
    assert_eq!(computer.read("okey.exe.new"), "-");
    let other = Computer::new();
    std::fs::write(other.folder.join("okey.old.exe"), "of the user").unwrap();
    other.center(Opening::Usual(None)).removed();
    assert_eq!(other.read("okey.old.exe"), "of the user");
}
