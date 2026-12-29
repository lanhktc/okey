//! Feature-Test — the user reads what changes before anything is downloaded.
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "test"
)]

mod common;

use common::*;
use privacy_permissions::domain::net_protocol::Fetch;
use software_update::application::center::CheckResult;
use software_update::application::change_over::Opening;
use software_update::application::verify::InvalidRelease;

#[test]
fn doc_duoc_thay_doi_hai_ngon_ngu_va_muc_quyen_rieng_tu_truoc_khi_tai() {
    let mut computer = Computer::with_release("0.2.0", "good");
    let (mut center, mut privacy) = (computer.center(Opening::Usual(None)), computer.privacy());
    computer.check(&mut center, &mut privacy).unwrap();
    let offer = center.offer().unwrap();
    assert_eq!(offer.date.short(), "15/01/2027");
    assert_eq!(offer.changes.vi, "Sửa lỗi gõ trong Word");
    assert_eq!(offer.changes.en, "Fixes typing in Word");
    assert_eq!(offer.privacy.vi, "Không có thay đổi");
    assert_eq!(offer.privacy.en, "Nothing changed");
    assert_eq!(computer.server.asked, [Fetch::ReleaseInfo]);
}

#[test]
fn thieu_muc_quyen_rieng_tu_hoac_bat_ky_muc_bat_buoc_nao_thi_tu_choi_ca_thong_tin() {
    let text = Release::new("0.2.0", "good").text();
    for (from, to) in [
        ("[privacy]", "[other]"),
        ("vi = \"Không có thay đổi\"", "vi = \" \""),
        ("en = \"Nothing changed\"", ""),
        ("[changes]", "[news]"),
        ("en = \"Fixes typing in Word\"", ""),
        ("format = 1", "format = 2"),
        ("product = \"OKey\"", "product = \"Khac\""),
        ("version = \"0.2.0\"", "version = \"moi\""),
        ("date = \"2027-01-15\"", ""),
        ("name = \"LICENSE.txt\"", "name = \"..\\\\LICENSE.txt\""),
        ("name = \"LICENSE.txt\"", "name = \"okey.exe\""),
        ("name = \"LICENSE.txt\"", "name = \"them.dll\""),
        ("size = ", "size = 99999999"),
    ] {
        let changed = text.replacen(from, to, 1);
        assert_ne!(changed, text, "{from}");
        let mut computer = Computer::new();
        // Signed all the same: a mistake of the makers of OKey.
        computer.server.info = sign(&changed, 0);
        let (mut center, mut privacy) = (computer.center(Opening::Usual(None)), computer.privacy());
        let found = computer.check(&mut center, &mut privacy).unwrap();
        assert_eq!(
            found,
            CheckResult::Invalid(InvalidRelease::Incomplete),
            "{to}"
        );
        assert!(center.offer().is_none());
    }
}

#[test]
fn muc_la_trong_thong_tin_cua_ban_sau_nay_khong_lam_hong_viec_kiem_tra() {
    let text = Release::new("0.2.0", "good").text();
    let mut computer = Computer::new();
    computer.server.info = sign(&format!("{text}[extra]\nsome = \"thing\"\n"), 0);
    let (mut center, mut privacy) = (computer.center(Opening::Usual(None)), computer.privacy());
    let found = computer.check(&mut center, &mut privacy).unwrap();
    assert_eq!(found, CheckResult::Available(v("0.2.0")));
}
