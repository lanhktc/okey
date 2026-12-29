//! Feature-Test — a text between Unicode, TCVN3 and VNI Windows. The expected codes come from
//! the published lists the typing engine is tested with, not from the code under test.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "test")]

#[path = "../../typing-engine/tests/common/charsets.rs"]
mod charsets;

use charsets::{expected_text, letters};
use text_tools::{Conversion, MAX_CHARS, SourceCharset, TooLong, convert, guess};
use typing_engine::OutputCharset;

const TEXT: &str = "Cộng hòa xã hội chủ nghĩa Việt Nam, năm 2026: OKey (version 1.0) gõ được \
    \"tiếng Việt\" & English; giá 50.000 đ/tháng.\r\nĐường Nguyễn Huệ, quận Ước Lễ — ừ!";

const LEGACY: [(SourceCharset, OutputCharset); 2] = [
    (SourceCharset::Tcvn3, OutputCharset::Tcvn3),
    (SourceCharset::VniWindows, OutputCharset::VniWindows),
];

fn converted(text: &str, from: SourceCharset, to: OutputCharset) -> (String, usize) {
    let result = convert(text, &Conversion::new(from, to)).unwrap();
    (result.text, result.kept)
}

fn to_unicode(text: &str, from: SourceCharset) -> String {
    converted(text, from, OutputCharset::UnicodePrecomposed).0
}

#[test]
fn van_ban_bang_ma_cu_doi_sang_unicode_dung_tung_chu() {
    for (from, charset) in LEGACY {
        assert_eq!(to_unicode(&expected_text(charset, TEXT), from), TEXT);
        for letter in letters() {
            let read = to_unicode(&expected_text(charset, &letter.to_string()), from);
            let small = letter.to_lowercase().to_string();
            // TCVN3 has the same code for a capital with a tone and its small letter.
            let is_shared = charset == OutputCharset::Tcvn3 && !"ĂÂÊÔƠƯĐ".contains(letter);
            assert_eq!(read, if is_shared { small } else { letter.to_string() });
        }
    }
}

#[test]
fn van_ban_unicode_doi_sang_bang_ma_cu_dung_tung_chu_va_doi_nguoc_lai_ra_nhu_cu() {
    for (from, charset) in LEGACY {
        let (legacy, _) = converted(TEXT, SourceCharset::Unicode, charset);
        assert_eq!(legacy, expected_text(charset, TEXT));
        assert_eq!(to_unicode(&legacy, from), TEXT);
        for letter in letters() {
            let letter = letter.to_string();
            let (out, kept) = converted(&letter, SourceCharset::Unicode, charset);
            assert_eq!((out, kept), (expected_text(charset, &letter), 0));
        }
    }
}

#[test]
fn chu_hoa_co_dau_thanh_sang_tcvn3_thanh_chu_thuong_vi_bang_ma_khong_co() {
    let (legacy, kept) = converted(
        "ĐƯỜNG LỚN Ở HUẾ",
        SourceCharset::Unicode,
        OutputCharset::Tcvn3,
    );
    assert_eq!(kept, 0);
    assert_eq!(to_unicode(&legacy, SourceCharset::Tcvn3), "ĐƯờNG LớN ở HUế");
}

#[test]
fn doi_giua_hai_bang_ma_cu_ra_dung_nhu_di_qua_unicode() {
    let [tcvn3, vni] = LEGACY.map(|(_, charset)| expected_text(charset, "Trường học ở Huế"));
    let (out, _) = converted(&tcvn3, SourceCharset::Tcvn3, OutputCharset::VniWindows);
    assert_eq!(out, vni);
    let (out, _) = converted(&vni, SourceCharset::VniWindows, OutputCharset::Tcvn3);
    assert_eq!(out, tcvn3);
}

#[test]
fn unicode_to_hop_doc_duoc_va_ra_unicode_dung_san() {
    let loose = "Tie\u{302}\u{301}ng Vie\u{323}\u{302}t, đu\u{31B}o\u{31B}\u{300}ng";
    assert_eq!(
        to_unicode(loose, SourceCharset::Unicode),
        "Tiếng Việt, đường"
    );
    let (vni, _) = converted(loose, SourceCharset::Unicode, OutputCharset::VniWindows);
    assert_eq!(
        vni,
        expected_text(OutputCharset::VniWindows, "Tiếng Việt, đường")
    );
}

#[test]
fn y_nang_cua_vni_windows_doc_duoc_ca_hai_cach_viet() {
    for written in ["ky\u{EF} thua\u{E4}t", "k\u{EE} thua\u{E4}t"] {
        assert_eq!(to_unicode(written, SourceCharset::VniWindows), "kỵ thuật");
    }
    for written in ["KY\u{CF}", "K\u{CE}"] {
        assert_eq!(to_unicode(written, SourceCharset::VniWindows), "KỴ");
    }
}

#[test]
fn ky_tu_khong_co_trong_bang_ma_dich_thi_giu_nguyen_va_duoc_dem() {
    let text = "Giá “€5” – ổn 😀";
    for (_, charset) in LEGACY {
        let (out, kept) = converted(text, SourceCharset::Unicode, charset);
        assert_eq!(kept, 5);
        for c in ['“', '€', '”', '–', '😀'] {
            assert!(out.contains(c));
        }
    }
    let (_, kept) = converted(
        text,
        SourceCharset::Unicode,
        OutputCharset::UnicodePrecomposed,
    );
    assert_eq!(kept, 0);
}

#[test]
fn cung_bang_ma_va_khong_doi_chu_thi_van_ban_giu_nguyen() {
    // 0xE0 has no letter in TCVN3 and is a letter in Unicode: it must not get another code.
    let text = "ti\u{D5}ng \u{E0} \u{A0}\u{B0} a\u{F9}";
    for (from, charset) in LEGACY {
        assert_eq!(converted(text, from, charset), (text.to_owned(), 0));
    }
}

fn guessed(text: &str) -> (SourceCharset, bool) {
    let guess = guess(text);
    (guess.charset, guess.is_certain)
}

/// Ordinary sentences; every window of whole words of at least 20 characters is tried.
const SENTENCES: [&str; 8] = [
    "Hôm nay trời đẹp quá, chúng tôi đi dạo quanh hồ rồi về nhà ăn cơm với bố mẹ.",
    "Căn cứ Quyết định số 15 của Bộ trưởng, công ty báo cáo kết quả kinh doanh quý ba.",
    "Kính gửi: Ông Nguyễn Văn Đức, giám đốc Sở Giáo dục và Đào tạo thành phố Hải Phòng.",
    "Muốn sang thì bắc cầu kiều, muốn con hay chữ thì yêu lấy thầy.",
    "Giá vé 250.000 đ mỗi người, trẻ em dưới sáu tuổi được miễn phí khi đi cùng bố mẹ.",
    "Những người nông dân ở đồng bằng sông Cửu Long đang thu hoạch lúa mùa thu đông.",
    "Bạn mở file báo cáo bằng Word, chọn phông chữ rồi bấm Print để in ra giấy.",
    "Quỳnh thích uống nước mía, ăn bánh cuốn và nghe nhạc trữ tình mỗi buổi tối.",
];

fn is_marked(c: char) -> bool {
    letters().contains(&c)
}

#[test]
fn doan_tieng_viet_tu_hai_muoi_ky_tu_tro_len_duoc_doan_dung_bang_ma() {
    let charsets = [
        (SourceCharset::Unicode, OutputCharset::UnicodePrecomposed),
        LEGACY[0],
        LEGACY[1],
    ];
    let mut tried = 0;
    for sentence in SENTENCES {
        for text in [sentence.to_owned(), sentence.to_uppercase()] {
            let words: Vec<_> = text.split(' ').collect();
            for start in 0..words.len() {
                // The shortest passage from here that is long enough and mostly accented.
                let passage = (start + 1..=words.len()).map(|end| words[start..end].join(" "));
                let mut passage = passage.skip_while(|p| p.chars().count() < 20);
                let Some(passage) = passage.next() else {
                    continue;
                };
                if passage.split(' ').filter(|w| w.contains(is_marked)).count() < 3 {
                    continue;
                }
                tried += 1;
                for (from, charset) in charsets {
                    let source = expected_text(charset, &passage);
                    assert_eq!(guessed(&source), (from, true), "{passage}");
                }
            }
        }
    }
    assert!(tried > 100, "{tried}");
}

#[test]
fn khong_chac_thi_chon_unicode() {
    for text in [
        "",
        "The quick brown fox jumps over the lazy dog, 5 µm ± 2 µm at 20 °C.",
        "Tong cong 1.250.000 dong, giao hang ngay 28/12/2026.",
        "Où étiez-vous l'été dernier ? Nous étions à la plage, près d'une forêt très âgée, où le \
         garçon a mangé des crêpes et une pâtisserie glacée.",
        "Die Bücher über Österreich sind größtenteils schön, für Mädchen und Jungen gemäß Prüfung.",
        "El niño comió más jamón ayer; mañana irá a la estación con su mamá, él también.",
        "São Paulo não é a capital do país, mas é a maior cidade da América do Sul.",
        "Привет, мир! Как дела?",
        "日本語のテキストです。",
    ] {
        assert_eq!(guess(text).charset, SourceCharset::Unicode, "{text}");
        assert!(!guess(text).is_certain, "{text}");
    }
}

#[test]
fn danh_sach_co_dau_cham_dau_dong_hay_ky_hieu_van_duoc_doan_dung() {
    let list = "·\tCá hồi\r\n·\tThịt bò\r\n·\tSữa tươi\r\n";
    let signs = "« Quán ăn » § 5: giá 50.000 đ ± 5 %, đường 2 × 3 m²";
    for text in [list, signs] {
        assert_eq!(guessed(text), (SourceCharset::Unicode, true), "{text}");
        // The same text in the old character sets, with the signs as Windows copies them.
        for (from, charset) in LEGACY {
            assert_eq!(
                guessed(&expected_text(charset, text)),
                (from, true),
                "{text}"
            );
        }
    }
}

#[test]
fn ky_hieu_trung_ma_voi_mot_chu_thi_duoc_dem_va_khong_doi_nguoc_lai_duoc() {
    // The number of `µ` is the code of `à` in TCVN3: no conversion can tell them apart.
    let (old, kept) = converted("5 µm", SourceCharset::Unicode, OutputCharset::Tcvn3);
    assert_eq!((old.as_str(), kept), ("5 µm", 1));
    assert_eq!(to_unicode(&old, SourceCharset::Tcvn3), "5 àm");
}

#[test]
fn unicode_to_hop_duoc_doan_la_unicode() {
    let loose = "Co\u{323}\u{302}ng ho\u{300}a xa\u{303} ho\u{323}\u{302}i chu\u{309} nghi\u{303}a";
    assert_eq!(guessed(loose), (SourceCharset::Unicode, true));
}

#[test]
fn qua_mot_trieu_ky_tu_thi_bao_gioi_han_khong_cat_bot() {
    let to = Conversion::new(SourceCharset::Unicode, OutputCharset::VniWindows);
    // Characters, not bytes: `ệ` has three.
    let most = "ệ".repeat(MAX_CHARS);
    assert_eq!(MAX_CHARS, 1_000_000);
    assert_eq!(
        convert(&most, &to).unwrap().text.chars().count(),
        2 * MAX_CHARS
    );
    assert_eq!(convert(&(most + "a"), &to).err(), Some(TooLong));
}
