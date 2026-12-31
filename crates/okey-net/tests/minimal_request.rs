//! Feature-Test — only the public file is asked for, only at published places, wherever a
//! redirect wants to lead. The raw request is compared in `src/winhttp_tests.rs`.
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "test"
)]

use okey_net::address::Address;
use okey_net::fetch::{Answer, MAX_REDIRECTS, Transport, fetch};
use privacy_permissions::domain::connection::{ConnectionOutcome, ProgramFile, Version};
use privacy_permissions::domain::net_protocol::Fetch;
use privacy_permissions::domain::policy::SOURCE_ADDRESS;

const SOURCE: &str = "https://github.com/someone/okey";
const FILES: &str = "https://release-assets.githubusercontent.com/x/y?sig=a%2Fb&se=1";

/// Answers in this order, and remembers what was asked for.
struct Script {
    answers: Vec<Result<Answer, ConnectionOutcome>>,
    asked: Vec<String>,
}

impl Transport for Script {
    fn get(&mut self, address: &Address, _limit: u64) -> Result<Answer, ConnectionOutcome> {
        self.asked
            .push(format!("{}{}", address.host().as_str(), address.path()));
        self.answers.remove(0)
    }
}

fn start() -> Address {
    Address::of_release(SOURCE, Fetch::ReleaseInfo).unwrap()
}

fn to(location: &str) -> Result<Answer, ConnectionOutcome> {
    Ok(Answer::Redirect(location.into()))
}

#[test]
fn dia_chi_chi_gom_kho_cong_khai_phien_ban_va_ten_file() {
    let info = start();
    assert_eq!(info.host().as_str(), "github.com");
    let path = "/someone/okey/releases/latest/download/okey-update.txt";
    assert_eq!(
        info.path(),
        path,
        "no version of this computer, no question mark"
    );
    let file = Fetch::File(Version::parse("0.2.0").unwrap(), ProgramFile::Okey);
    let file = Address::of_release(SOURCE, file).unwrap();
    assert_eq!(
        file.path(),
        "/someone/okey/releases/download/v0.2.0/okey.exe"
    );
}

#[test]
fn ban_phat_hanh_hoi_dung_kho_cua_okey_va_tag_co_chu_v() {
    // Copies people have keep asking here: another place or another form of the tag would leave
    // them without updates.
    let of = |fetch| Address::of_release(SOURCE_ADDRESS.unwrap(), fetch).unwrap();
    let info = of(Fetch::ReleaseInfo);
    assert_eq!(info.host().as_str(), "github.com");
    assert_eq!(
        info.path(),
        "/lanhktc/okey/releases/latest/download/okey-update.txt"
    );
    let file = Fetch::File(Version::parse("0.4.0").unwrap(), ProgramFile::Okey);
    assert_eq!(
        of(file).path(),
        "/lanhktc/okey/releases/download/v0.4.0/okey.exe"
    );
}

#[test]
fn dia_chi_kho_viet_sai_thi_khong_co_dia_chi_nao() {
    for bad in [
        "",
        "http://github.com/someone/okey",
        "https://evil.example/someone/okey",
        "https://x.githubusercontent.com/someone/okey",
        "https://github.com",
        "https://github.com/someone",
        "https://github.com/someone/okey/",
        "https://github.com/someone/okey/tree",
        "https://github.com/../okey",
        "https://github.com/someone/okey?x=1",
        "https://github.com//okey",
    ] {
        assert_eq!(Address::of_release(bad, Fetch::ReleaseInfo), None, "{bad}");
    }
}

#[test]
fn di_theo_chuyen_huong_trong_danh_sach_va_ke_ten_moi_may_chu_mot_lan() {
    let mut script = Script {
        answers: vec![
            to("https://github.com/someone/okey/releases/download/v0.2.0/okey-update.txt"),
            to("/someone/other"),
            to(FILES),
            Ok(Answer::Content(b"abc".to_vec())),
        ],
        asked: Vec::new(),
    };
    let fetched = fetch(&mut script, start(), 100);
    assert_eq!(fetched.content, Ok(b"abc".to_vec()));
    let hosts: Vec<_> = fetched.hosts.iter().map(|h| h.as_str()).collect();
    assert_eq!(
        hosts,
        ["github.com", "release-assets.githubusercontent.com"]
    );
    assert_eq!(script.asked.len(), 4);
    assert_eq!(script.asked[2], "github.com/someone/other");
    assert_eq!(format!("https://{}", script.asked[3]), FILES);
}

#[test]
fn chuyen_huong_ra_ngoai_danh_sach_ve_http_hay_cong_khac_thi_dung_truoc_khi_ket_noi() {
    for bad in [
        "https://evil.example/x",
        "https://evilgithubusercontent.com/x",
        "https://githubusercontent.com/x",
        "https://github.com.evil.example/x",
        "https://github.com@evil.example/x",
        "https://evil.example\\@github.com/x",
        "http://github.com/x",
        "HTTP://github.com/x",
        "https://github.com:8443/x",
        "https://github.com:/x",
        "//evil.example/x",
        "\\\\evil.example\\x",
        "file:///C:/Windows",
        "ftp://github.com/x",
        "",
        "x",
        "https://github.com/a b",
        "https://github.com/a\r\nX: y",
        "/a\r\nX: y",
    ] {
        let mut script = Script {
            answers: vec![to(bad)],
            asked: Vec::new(),
        };
        let fetched = fetch(&mut script, start(), 100);
        assert_eq!(fetched.content, Err(ConnectionOutcome::Blocked), "{bad}");
        assert_eq!((script.asked.len(), fetched.hosts.len()), (1, 1), "{bad}");
    }
}

#[test]
fn chuyen_huong_qua_nam_lan_thi_dung() {
    let mut script = Script {
        answers: vec![to("/again"); 20],
        asked: Vec::new(),
    };
    let fetched = fetch(&mut script, start(), 100);
    assert_eq!(fetched.content, Err(ConnectionOutcome::Blocked));
    assert_eq!(script.asked.len(), MAX_REDIRECTS + 1);
}

#[test]
fn khong_co_file_hay_mat_mang_thi_noi_dung_ly_do_va_khong_thu_lai() {
    for (answer, expected) in [
        (Ok(Answer::Nothing), ConnectionOutcome::NotThere),
        (
            Err(ConnectionOutcome::NoConnection),
            ConnectionOutcome::NoConnection,
        ),
        (
            Err(ConnectionOutcome::TimedOut),
            ConnectionOutcome::TimedOut,
        ),
        (
            Err(ConnectionOutcome::TooLarge),
            ConnectionOutcome::TooLarge,
        ),
    ] {
        let mut script = Script {
            answers: vec![answer],
            asked: Vec::new(),
        };
        let fetched = fetch(&mut script, start(), 100);
        assert_eq!(fetched.content, Err(expected));
        assert_eq!(script.asked.len(), 1);
    }
}

#[test]
fn phan_sau_dau_thang_khong_duoc_gui_va_cong_443_viet_ro_cung_duoc() {
    let address = Address::parse("https://GitHub.com:443/x#part").unwrap();
    assert_eq!(
        (address.host().as_str(), address.path()),
        ("github.com", "/x")
    );
    assert_eq!(Address::parse("https://github.com").unwrap().path(), "/");
    assert_eq!(Address::parse("https://github.com?x=1"), None);
}
