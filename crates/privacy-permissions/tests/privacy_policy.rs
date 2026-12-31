//! Feature-Test — complete, in two languages, and true.
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "test"
)]

use privacy_permissions::domain::connection::{Destination, PUBLISHED_DESTINATIONS};
use privacy_permissions::domain::language::Language;
use privacy_permissions::domain::policy::{
    ABSENT, POLICY_VERSION, SOURCE_ADDRESS, STORED_FILES, policy, policy_text,
};

const BOTH: [Language; 2] = [Language::Vietnamese, Language::English];

#[test]
fn chinh_sach_co_du_du_lieu_luu_ket_noi_va_nhung_gi_khong_lam() {
    // Raised only when the meaning changes after it was published.
    assert_eq!(POLICY_VERSION, 1);
    for language in BOTH {
        let text = policy_text(language);
        for file in STORED_FILES {
            assert!(text.contains(file.name) && text.contains(file.content.get(language)));
        }
        for absent in ABSENT {
            assert!(text.contains(absent.get(language)));
        }
        let version = match language {
            Language::Vietnamese => format!("Đây là phiên bản chính sách {POLICY_VERSION}. Khi"),
            Language::English => format!("This is version {POLICY_VERSION} of this policy. When"),
        };
        assert!(text.contains(&version));
        assert!(text.contains("GPL-3.0-or-later") && text.contains("Remote Desktop"));
    }
    let [vi, en] = BOTH.map(policy);
    assert_eq!(vi.len(), en.len());
    for (v, e) in vi.iter().zip(&en) {
        assert_ne!(v.heading, e.heading);
        assert_eq!(v.paragraphs.len(), e.paragraphs.len(), "{}", v.heading);
    }
}

#[test]
fn chinh_sach_neu_dung_nhung_noi_okey_co_the_ket_noi_va_ai_thay_gi() {
    for language in BOTH {
        let text = policy_text(language);
        for destination in PUBLISHED_DESTINATIONS {
            let (Destination::Host(name) | Destination::HostsBelow(name)) = destination;
            assert!(text.contains(name));
        }
        assert!(text.contains("okey-net.exe") && text.contains(" IP"));
        let source = SOURCE_ADDRESS.unwrap();
        assert!(text.contains(source), "where the source code is");
        assert_eq!(text.matches("http").count(), 1, "and no other address");
    }
    let text = policy_text(Language::Vietnamese);
    assert!(
        !text.contains("không kết nối mạng và"),
        "okey-net.exe does connect"
    );
    assert!(text.contains("okey.exe, chương trình nhận phím bạn gõ, không có mã nào để ra mạng"));
}

#[test]
fn chinh_sach_noi_ro_okey_ghi_gi_khi_bi_loi_va_khong_gui_di_dau() {
    for (language, heading, parts) in [
        (
            Language::Vietnamese,
            "Khi OKey bị lỗi",
            [
                "ngăn Windows lưu bộ nhớ",
                "crash.txt",
                "không có phím bạn gõ",
                "cho bạn xem toàn bộ",
                "không gửi báo lỗi đi đâu",
                "hết bộ nhớ",
                "số bản dựng Windows",
            ],
        ),
        (
            Language::English,
            "When OKey fails",
            [
                "keeps Windows from saving its memory",
                "crash.txt",
                "nothing you typed",
                "shows you all of it",
                "sends failure reports nowhere",
                "memory has run out",
                "build number of Windows",
            ],
        ),
    ] {
        let sections = policy(language);
        let section = sections.iter().find(|s| s.heading == heading).unwrap();
        let text = section.paragraphs.join("\n");
        for part in parts {
            assert!(text.contains(part), "{part}: {text}");
        }
    }
}

#[test]
fn chinh_sach_noi_ro_khi_nao_okey_doc_ghi_clipboard_va_khong_luu_noi_dung() {
    for (language, heading, parts) in [
        (
            Language::Vietnamese,
            "Dán và chép",
            [
                "không theo dõi clipboard",
                "chỉ đọc clipboard khi bạn dán",
                "chỉ ghi vào đó khi bạn chép",
                "cửa sổ Chuyển mã",
                "OKey không ghi ra đĩa",
                "không gửi đi đâu",
                "Tiến trình nhận phím bạn gõ không dùng mã đó",
                // True for the other boxes too: there Windows pastes and copies.
                "nội dung gõ tắt",
                "lịch sử clipboard",
            ],
        ),
        (
            Language::English,
            "Paste and copy",
            [
                "does not watch the clipboard",
                "reads the clipboard only when you paste",
                "writes to it only when you copy",
                "window that converts text",
                "does not write it to the disk",
                "sends it nowhere",
                "The process that receives your keys does not use it",
                "content of a macro",
                "clipboard history",
            ],
        ),
    ] {
        let sections = policy(language);
        let section = sections.iter().find(|s| s.heading == heading).unwrap();
        let text = section.paragraphs.join("\n");
        for part in parts {
            assert!(text.contains(part), "{part}: {text}");
        }
        assert!(ABSENT.iter().any(|a| a.get(language).contains("clipboard")));
        // What was never checked is not promised.
        let limits = ["buộc đóng một cửa sổ", "force a window"];
        let all = policy_text(language);
        assert!(limits.iter().any(|l| all.contains(l)));
    }
}

#[test]
fn truoc_khi_phat_hanh_chinh_sach_phai_co_dia_chi_ma_nguon() {
    assert!(SOURCE_ADDRESS.is_some_and(|a| a.starts_with("https://")));
}
