//! Feature-Test — what a crash report holds: values of a fixed kind, and no place for a text.
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "test"
)]

use privacy_permissions::domain::connection::Version;
use privacy_permissions::domain::crash::{CrashCause, CrashNote, SourcePlace};
use privacy_permissions::domain::language::Language;
use privacy_permissions::domain::time::LocalTime;
use proptest::prelude::*;

fn note(cause: CrashCause<'_>) -> CrashNote<'_> {
    CrashNote {
        version: Version::parse("0.1.0").unwrap(),
        at: LocalTime::parse("2026-12-28T14:03:22+07:00").unwrap(),
        cause,
    }
}

fn program(path: &str, line: u32) -> CrashCause<'_> {
    CrashCause::Program(SourcePlace::of(path, line))
}

#[test]
fn bao_loi_cho_xem_du_nam_dieu_va_khong_gi_khac() {
    let source = note(program(
        r"crates\desktop-shell\src\application\shell.rs",
        412,
    ));
    assert_eq!(
        source.describe(Some(26_300), Language::Vietnamese),
        "Báo lỗi của OKey\r\n\
         Phiên bản OKey: 0.1.0\r\n\
         Thời điểm: 2026-12-28 14:03:22 +07:00\r\n\
         Loại lỗi: lỗi trong mã chương trình\r\n\
         Chỗ lỗi: desktop-shell/src/application/shell.rs, dòng 412\r\n\
         Bản dựng Windows: 26300\r\n"
    );
    let windows = note(CrashCause::System {
        code: 0xC000_0005,
        offset: Some(0x1A2B),
    });
    assert_eq!(
        windows.describe(None, Language::English),
        "Failure report of OKey\r\n\
         OKey version: 0.1.0\r\n\
         Time: 2026-12-28 14:03:22 +07:00\r\n\
         Kind of failure: stopped by Windows, code C0000005\r\n\
         Place: okey.exe+1A2B\r\n\
         Windows build: unknown\r\n"
    );
    let own = note(program("", 1)).describe(None, Language::English);
    assert!(own.contains("Kind of failure: error in the code of the program\r\n"));
    assert!(own.contains("Place: unknown\r\n"));
    let elsewhere = note(CrashCause::System {
        code: 0xC000_00FD,
        offset: None,
    });
    let text = elsewhere.describe(None, Language::Vietnamese);
    assert!(text.contains("Chỗ lỗi: ngoài okey.exe\r\n"), "{text}");
}

#[test]
fn cho_loi_chi_con_tu_ten_goi_ma_nguon_khong_co_ten_nguoi_dung_cua_may_dung() {
    for (path, shown) in [
        (
            r"C:\Users\Nguyen An\.cargo\registry\src\index.crates.io-1949cf8c6b5b557f\toml-1.2.0\src\de\mod.rs",
            "toml-1.2.0/src/de/mod.rs",
        ),
        (
            r"cargo\registry\src\index.crates.io-1949cf8c6b5b557f\toml_parser-1.1.7+spec-1.1.0\src\lib.rs",
            "toml_parser-1.1.7+spec-1.1.0/src/lib.rs",
        ),
        (
            "/rustc/0123456789abcdef/library\\core\\src\\str\\mod.rs",
            "core/src/str/mod.rs",
        ),
        (
            r"cargo\registry\src\index.crates.io-1949cf8c6b5b557f\windows-core-0.61.2\src\lib.rs",
            "windows-core-0.61.2/src/lib.rs",
        ),
    ] {
        let text = note(program(path, 7)).to_string();
        assert!(text.contains(&format!("cause program {shown}:7\r\n")));
        assert!(!text.contains("Nguyen") && !text.contains("Users"));
    }
    for unknown in [
        r"C:\Users\Nguyen An\main.rs",
        "src/main.rs",
        r"C:\Nguyễn An\src\main.rs",
        r"C:\Nguyen An\src\main.rs",
        r"C:\Users\nguyenan\src\main.rs",
        "/home/nguyenan/src/main.rs",
        r"..\src\main.rs",
        r"x\src\main.txt",
        "",
    ] {
        let text = note(program(unknown, 7)).to_string();
        assert!(text.contains("cause program ?\r\n"), "{unknown}: {text}");
    }
    let long = format!("x/src/{}.rs", "a".repeat(200));
    assert!(note(program(&long, 1)).to_string().contains("program ?"));
}

#[test]
fn ban_ghi_doc_lai_duoc_dung_nhu_da_ghi() {
    for cause in [
        program(r"crates\okey\src\main.rs", u32::MAX),
        program("?", 1),
        CrashCause::System {
            code: 0xC000_0005,
            offset: Some(u32::MAX),
        },
        CrashCause::System {
            code: 1,
            offset: None,
        },
    ] {
        let written = note(cause).to_string();
        assert!(written.len() < 512, "{}", written.len());
        let read = CrashNote::parse(&written).unwrap();
        assert_eq!(read.to_string(), written);
        assert_eq!(
            read.describe(None, Language::Vietnamese),
            note(cause).describe(None, Language::Vietnamese)
        );
    }
}

#[test]
fn file_bi_sua_co_du_lieu_danh_dau_thi_khong_thanh_bao_loi() {
    const CANARY: &str = "bimatcuatoi";
    let good = note(program(r"crates\okey\src\main.rs", 3)).to_string();
    let lines: Vec<_> = good.split_inclusive("\r\n").collect();
    assert_eq!(lines.len(), 4);
    let mut planted = vec![
        format!("{good}{CANARY}\r\n"),
        format!("{CANARY}\r\n{good}"),
        good.replace("0.1.0", CANARY),
        good.replace("+07:00", CANARY),
        good.replace("program", CANARY),
        good.replace("okey/src/main.rs", CANARY),
        good.replace("okey/src/main.rs", &format!("C:/{CANARY}/src/main.rs")),
        good.replace("okey/src/main.rs", &format!("{CANARY} x/src/main.rs")),
        good.replace(":3", &format!(":{CANARY}")),
        good.replace(":3", ":03"),
        good.replace("\r\n", "\n"),
        good.replace("okey-crash 1", "okey-crash 2"),
        good.trim_end().to_owned(),
        String::new(),
    ];
    planted.extend((0..lines.len()).map(|skip| {
        let kept = lines.iter().enumerate().filter(|(i, _)| *i != skip);
        kept.map(|(_, l)| *l).collect()
    }));
    for text in planted {
        assert!(CrashNote::parse(&text).is_none(), "{text:?}");
    }
    let system = "okey-crash 1\r\nversion 0.1.0\r\ntime 2026-12-28T14:03:22+07:00\r\ncause system ";
    for good in ["C0000005 1A2B", "C0000005 -", "00000001 0"] {
        assert!(CrashNote::parse(&format!("{system}{good}\r\n")).is_some());
    }
    for bad in [
        "C0000005",
        "c0000005 -",
        "C0000005 1a",
        "5 -",
        "C0000005 - x",
        CANARY,
    ] {
        let text = format!("{system}{bad}\r\n");
        assert!(CrashNote::parse(&text).is_none(), "{bad}");
    }
}

proptest! {
    #[test]
    fn any_text_is_a_note_okey_would_write_or_nothing(
        version in "\\PC{0,8}|[0-9]\\.[0-9]\\.[0-9]",
        cause in "(program|system)? ?[a-zA-Z0-9 /.:?-]{0,40}|\\PC{0,30}",
    ) {
        let text = format!(
            "okey-crash 1\r\nversion {version}\r\ntime 2026-12-28T14:03:22+07:00\r\ncause {cause}\r\n"
        );
        if let Some(note) = CrashNote::parse(&text) {
            prop_assert_eq!(note.to_string(), text);
        }
    }

    #[test]
    fn a_place_in_the_code_is_shown_as_it_was_noted(
        package in "[a-z][a-z0-9_-]{0,12}",
        file in "[a-z][a-z0-9_]{0,12}",
        line in 1_u32..,
    ) {
        let path = format!("crates\\{package}\\src\\{file}.rs");
        let text = note(program(&path, line)).to_string();
        let read = CrashNote::parse(&text).unwrap();
        let shown = read.describe(None, Language::Vietnamese);
        let expected = format!("Chỗ lỗi: {package}/src/{file}.rs, dòng {line}\r\n");
        prop_assert!(shown.contains(&expected), "{}", shown);
    }

    #[test]
    fn whatever_the_path_only_plain_characters_are_written(path in "\\PC{0,60}(/src/\\PC{0,20}\\.rs)?") {
        let text = note(program(&path, 1)).to_string();
        prop_assert!(text.is_ascii());
        prop_assert!(CrashNote::parse(&text).is_some());
    }
}
