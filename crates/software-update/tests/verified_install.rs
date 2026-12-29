//! Feature-Test — only what the makers of OKey signed is installed, and nothing of the user
//! changes.
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::disallowed_methods,
    reason = "test"
)]

mod common;

use common::*;
use privacy_permissions::domain::connection::{ConnectionOutcome, ProgramFile, UpdateAim};
use privacy_permissions::domain::net_protocol::Fetch;
use software_update::application::center::{CheckResult, Refused, UpdateProblem};
use software_update::application::change_over::{After, End, Opening};
use software_update::application::ports::FolderProblem;
use software_update::application::verify::{InvalidRelease, verify};
use software_update::domain::keys::{KeyState, TrustedKeySet};
use software_update::domain::state::NotOffered;

fn download(version: &str) -> UpdateAim {
    UpdateAim::Download(v(version))
}

#[test]
fn cap_nhat_xong_thi_du_nam_file_moi_du_lieu_nguyen_ven_va_khong_ghi_gi_them() {
    let mut computer = Computer::with_release("0.2.0", "good");
    computer.allow_checks();
    let before = computer.everything();
    computer.download();
    assert_eq!(computer.change_over(), After::NewRuns);
    let mut center = computer.center(Opening::UnderWatch);
    assert_eq!(center.works(), Some(End::Installed(v("0.2.0"))));
    center.clean_up();
    let mut expected = before;
    for file in ProgramFile::ALL {
        let new = String::from_utf8(content("0.2.0", file, "good")).unwrap();
        expected.insert(file.name().into(), new);
    }
    assert_eq!(computer.program_and_data(), expected);
    assert!(
        computer.privacy().may_check_by_itself(),
        "the permission stays"
    );
    let next = computer.open("okey.exe");
    assert_eq!(next, (v("0.2.0"), Opening::Usual(None)), "told once");
}

#[test]
fn thong_tin_phat_hanh_bi_sua_bat_ky_byte_nao_thi_khong_duoc_dung() {
    let raw = Release::new("0.2.0", "good").signed();
    let keys = trusted(&[KeyState::Active]);
    let good = verify(&raw, &keys).unwrap();
    // Nobody signs the first line, so OKey uses nothing of it.
    let first_line = raw.iter().position(|b| *b == b'\n').unwrap();
    for at in 0..raw.len() {
        let mut changed = raw.clone();
        changed[at] ^= 1;
        match verify(&changed, &keys) {
            Err(_) => {}
            Ok(same) => assert!(at < first_line && same == good, "byte {at}"),
        }
    }
    for end in [0, 1, first_line + 1, raw.len() - 1] {
        assert!(verify(&raw[..end], &keys).is_err(), "cut at {end}");
    }
}

#[test]
fn khoa_la_hoac_khoa_da_thu_hoi_thi_khong_duoc_chap_nhan_khoa_du_phong_thi_duoc() {
    let mut release = Release::new("0.2.0", "good");
    let both = trusted(&[KeyState::Active, KeyState::Active]);
    let only_first = trusted(&[KeyState::Active]);
    let second_only = trusted(&[KeyState::Revoked, KeyState::Active]);
    assert!(verify(&release.signed(), &both).is_ok());
    let revoked = verify(&release.signed(), &second_only);
    assert_eq!(revoked, Err(InvalidRelease::RevokedKey));
    release.key = 1;
    assert!(verify(&release.signed(), &both).is_ok(), "the spare key");
    assert!(verify(&release.signed(), &second_only).is_ok());
    let unknown = verify(&release.signed(), &only_first);
    assert_eq!(unknown, Err(InvalidRelease::UnknownKey));
}

#[test]
fn chu_ky_sai_thi_bao_ghi_nhat_ky_va_khong_de_nghi_gi() {
    let mut computer = Computer::with_release("0.2.0", "good");
    let last = computer.server.info.len() - 3;
    computer.server.info[last] ^= 1;
    let (mut center, mut privacy) = (computer.center(Opening::Usual(None)), computer.privacy());
    let found = computer.check(&mut center, &mut privacy).unwrap();
    assert_eq!(found, CheckResult::Invalid(InvalidRelease::BadSignature));
    assert!(center.offer().is_none());
    let told = computer.log().pop().unwrap();
    assert_eq!(
        told,
        "Thông tin phát hành: chữ ký hoặc nội dung không đúng, đã bỏ"
    );
}

#[test]
fn file_tai_ve_bi_sua_mot_byte_thieu_hoac_thua_thi_khong_cai_va_ban_cu_nguyen_ven() {
    for file in ProgramFile::ALL {
        for change in ["one byte", "one more", "one less", "nothing"] {
            let mut computer = Computer::with_release("0.2.0", "good");
            let content = computer.server.files.get_mut(&file).unwrap();
            match change {
                "one byte" => content[3] ^= 1,
                "one more" => content.push(b'x'),
                "one less" => content.truncate(content.len() - 1),
                _ => content.clear(),
            }
            let before = computer.program_and_data();
            let (mut center, mut privacy) =
                (computer.center(Opening::Usual(None)), computer.privacy());
            computer.check(&mut center, &mut privacy).unwrap();
            let permit = center.begin_update(&mut privacy, click(download("0.2.0")));
            let (receipt, contents) = computer.fetch(permit.unwrap());
            let result = center.update_ended(&mut privacy, receipt, &contents);
            assert_eq!(result, Err(UpdateProblem::Rejected), "{file:?} {change}");
            assert_eq!(computer.program_and_data(), before);
            assert!(
                computer
                    .log()
                    .pop()
                    .unwrap()
                    .starts_with("OKey 0.2.0: chữ ký hoặc")
            );
            assert_eq!(computer.open("okey.exe").1, Opening::Usual(None));
        }
    }
}

#[test]
fn tai_do_dang_thi_khong_cai_khong_tu_thu_lai_va_bam_lai_duoc() {
    let mut computer = Computer::with_release("0.2.0", "good");
    let before = computer.program_and_data();
    let (mut center, mut privacy) = (computer.center(Opening::Usual(None)), computer.privacy());
    computer.check(&mut center, &mut privacy).unwrap();
    computer.server.fails = Some(ConnectionOutcome::Cancelled);
    let permit = center.begin_update(&mut privacy, click(download("0.2.0")));
    let (receipt, contents) = computer.fetch(permit.unwrap());
    let result = center.update_ended(&mut privacy, receipt, &contents);
    let cancelled = UpdateProblem::Connection(ConnectionOutcome::Cancelled);
    assert_eq!(result, Err(cancelled));
    assert_eq!(
        computer.server.asked.len(),
        2,
        "one check, one file, no more"
    );
    assert_eq!(computer.program_and_data(), before);
    computer.server.fails = None;
    let permit = center.begin_update(&mut privacy, click(download("0.2.0")));
    let (receipt, contents) = computer.fetch(permit.unwrap());
    assert_eq!(
        center.update_ended(&mut privacy, receipt, &contents),
        Ok(())
    );
    assert!(center.is_busy(), "the change follows at once");
}

#[test]
fn chi_tai_nhung_file_khac_voi_file_dang_co_va_moi_file_mot_dong_nhat_ky() {
    let mut computer = Computer::new();
    let mut release = Release::new("0.2.0", "good");
    for file in [ProgramFile::License, ProgramFile::Guide] {
        release.files.insert(file, content("0.1.0", file, "good"));
    }
    computer.publish(&release);
    computer.download();
    let version = v("0.2.0");
    let expected = [
        Fetch::ReleaseInfo,
        Fetch::File(version, ProgramFile::ThirdParty),
        Fetch::File(version, ProgramFile::OkeyNet),
        Fetch::File(version, ProgramFile::Okey),
    ];
    assert_eq!(computer.server.asked, expected);
    let allowed = computer
        .log()
        .into_iter()
        .filter(|l| l.starts_with("Cho phép"));
    assert_eq!(allowed.count(), expected.len());
}

#[test]
fn bam_cap_nhat_cho_phien_ban_khac_voi_ban_da_xem_thi_khong_tai() {
    let mut computer = Computer::with_release("0.2.0", "good");
    let (mut center, mut privacy) = (computer.center(Opening::Usual(None)), computer.privacy());
    let nothing_seen = center.begin_update(&mut privacy, click(download("0.2.0")));
    assert_eq!(nothing_seen.unwrap_err(), Refused::NotOffered);
    computer.check(&mut center, &mut privacy).unwrap();
    for aim in [download("0.3.0"), UpdateAim::Check] {
        let refused = center.begin_update(&mut privacy, click(aim));
        assert_eq!(refused.unwrap_err(), Refused::NotOffered);
    }
    let wrong = center.begin_check(&mut privacy, Some(click(download("0.2.0"))), NOW);
    assert_eq!(wrong.unwrap_err(), Refused::NotOffered);
    assert_eq!(computer.server.asked.len(), 1);
}

#[test]
fn khong_the_cap_nhat_thi_bao_truoc_khi_tai_va_khong_dung_toi_gi() {
    type Change = fn(&mut Computer);
    let cases: [(Change, Refused); 4] = [
        (|c| c.facts.elevated = true, Refused::Elevated),
        (|c| c.facts.is_okey_exe = false, Refused::Renamed),
        (
            |c| std::fs::write(c.folder.join("okey.old.exe"), "of the user").unwrap(),
            Refused::Folder(FolderProblem::NameTaken),
        ),
        (
            |c| c.disk.left.set(Some(0)),
            Refused::Folder(FolderProblem::NotWritable),
        ),
    ];
    for (change, expected) in cases {
        let mut computer = Computer::with_release("0.2.0", "good");
        change(&mut computer);
        let before = computer.program_and_data();
        let (mut center, mut privacy) = (computer.center(Opening::Usual(None)), computer.privacy());
        computer.check(&mut center, &mut privacy).unwrap();
        let refused = center.begin_update(&mut privacy, click(download("0.2.0")));
        assert_eq!(refused.unwrap_err(), expected);
        assert_eq!(computer.server.asked.len(), 1, "{expected:?}");
        assert_eq!(computer.program_and_data(), before, "{expected:?}");
    }
}

#[test]
fn da_thay_ban_moi_hon_thi_khong_nhan_ban_trung_gian_du_chu_ky_dung() {
    let mut computer = Computer::with_release("0.3.0", "good");
    let (mut center, mut privacy) = (computer.center(Opening::Usual(None)), computer.privacy());
    computer.check(&mut center, &mut privacy).unwrap();
    // Somebody in between repeats what was signed before 0.3.0.
    computer.publish(&Release::new("0.2.0", "good"));
    let mut center = computer.center(Opening::Usual(None));
    let found = computer.check(&mut center, &mut privacy).unwrap();
    let CheckResult::NotOffered { newest, why, .. } = found else {
        panic!("{found:?}");
    };
    assert_eq!((newest, why), (v("0.2.0"), NotOffered::Outdated));
    assert!(center.offer().is_none());
}

#[test]
fn mot_khoa_viet_hai_lan_van_chi_la_mot_khoa() {
    let key = trusted(&[KeyState::Active]).keys()[0].clone();
    let twice = TrustedKeySet::new(vec![key.clone(), key]);
    assert_eq!(twice.active(), 1);
    assert_eq!(trusted(&[KeyState::Active, KeyState::Active]).active(), 2);
}

#[test]
#[ignore = "chưa có khoá ký: người dùng tự tạo hai khoá trong Terminal của mình, điền phần công khai vào domain/keys.rs, rồi bỏ dòng này và đạt trước khi phát hành"]
fn truoc_khi_phat_hanh_phai_co_hai_khoa_that() {
    assert!(TrustedKeySet::product().active() >= 2);
}

#[test]
fn tap_khoa_cua_san_pham_khong_chua_khoa_test_va_moi_khoa_deu_doc_duoc() {
    let product = TrustedKeySet::product();
    for key in product.keys() {
        assert!(keys().iter().all(|pair| pair.pk.to_base64() != key.public));
        assert!(minisign::PublicKey::from_base64(&key.public).is_ok());
        let text = key.public.to_lowercase();
        assert!(!text.contains("test"));
    }
    let raw = Release::new("9.9.9", "good").signed();
    assert!(verify(&raw, &product).is_err());
}
