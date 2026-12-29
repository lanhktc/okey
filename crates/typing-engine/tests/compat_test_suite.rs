//! Feature-Test: golden corpus runner. One runner for every case, grouped by file; runs
//! without Windows. Every case carries a source (`ac:<feature>` or `chinh-ta`) — clean-room:
//! no case is copied from another engine's source code.
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test support: a broken expectation must abort the test"
)]

mod common;
use common::Field;
use typing_engine::{FieldContext, InputMethod, InputMode, ToneStyle, TypingOptions};
use unicode_normalization::UnicodeNormalization;

const MACROS: &[(&str, &str)] = &[("vn", "Việt Nam"), ("hn", "Hà Nội"), ("đt", "điện thoại")];

const GROUPS: &[(&str, &str)] = &[
    ("telex", include_str!("corpus/telex.tsv")),
    ("vni", include_str!("corpus/vni.tsv")),
    ("tone_style", include_str!("corpus/tone_style.tsv")),
    ("spelling", include_str!("corpus/spelling.tsv")),
    ("restore", include_str!("corpus/restore.tsv")),
    ("macro", include_str!("corpus/macro.tsv")),
    ("capitalize", include_str!("corpus/capitalize.tsv")),
    ("backspace", include_str!("corpus/backspace.tsv")),
];
const SYLLABLES: &str = include_str!("corpus/syllables.tsv");

struct Case<'a> {
    id: &'a str,
    method: &'a str,
    style: &'a str,
    options: &'a str,
    keys: &'a str,
    expected: String,
    source: &'a str,
}

fn rows(file: &str) -> impl Iterator<Item = Vec<&str>> {
    file.lines()
        .map(|l| l.trim_end_matches('\r'))
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .skip(1)
        .map(|l| l.split('\t').collect())
}

fn cases(file: &str) -> Vec<Case<'_>> {
    rows(file)
        .map(|c| {
            assert_eq!(c.len(), 8, "malformed row {c:?}");
            Case {
                id: c[0],
                method: c[1],
                style: c[2],
                options: c[3],
                keys: c[4],
                expected: c[5].replace("\\n", "\n"),
                source: c[6],
            }
        })
        .collect()
}

fn options(case: &Case<'_>) -> (TypingOptions, FieldContext) {
    let mut o = TypingOptions {
        input_method: if case.method == "vni" {
            InputMethod::Vni
        } else {
            InputMethod::Telex
        },
        tone_style: if case.style == "new" {
            ToneStyle::New
        } else {
            ToneStyle::Old
        },
        ..TypingOptions::default()
    };
    let mut context = FieldContext::Normal;
    for flag in case.options.split(',').filter(|f| *f != "-") {
        match flag {
            "spell=off" => o.spell_check = false,
            "restore=off" => o.auto_restore = false,
            "cap=on" => o.auto_capitalize = true,
            "macro=on" => o.macros = true,
            "macro_en=on" => o.macros_in_english = true,
            "mode=en" => o.mode = InputMode::English,
            "ctx=excluded" => context = FieldContext::CapitalizationExcluded,
            other => panic!("unknown option `{other}` in case {}", case.id),
        }
    }
    (o, context)
}

fn run_group(name: &str) {
    let file = GROUPS
        .iter()
        .find(|(n, _)| *n == name)
        .expect("known group")
        .1;
    let mut failures = Vec::new();
    let all = cases(file);
    assert!(!all.is_empty(), "group {name} is empty");
    for case in &all {
        let (o, context) = options(case);
        let mut field = Field::with_macros(o, MACROS);
        field.context = context;
        let got = field.type_keys(case.keys).text();
        if got != case.expected {
            failures.push(format!(
                "{}: `{}` → `{got}` (expected `{}`)",
                case.id, case.keys, case.expected
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "group {name}: {} / {} failed\n{}",
        failures.len(),
        all.len(),
        failures.join("\n")
    );
}

#[test]
fn bộ_ca_telex_đạt_toàn_bộ() {
    run_group("telex");
}

#[test]
fn bộ_ca_vni_đạt_toàn_bộ() {
    run_group("vni");
}

#[test]
fn bộ_ca_kiểu_đặt_dấu_đạt_toàn_bộ() {
    run_group("tone_style");
}

#[test]
fn bộ_ca_chính_tả_đạt_toàn_bộ() {
    run_group("spelling");
}

#[test]
fn bộ_ca_tự_khôi_phục_đạt_toàn_bộ() {
    run_group("restore");
}

#[test]
fn bộ_ca_gõ_tắt_đạt_toàn_bộ() {
    run_group("macro");
}

#[test]
fn bộ_ca_viết_hoa_đầu_câu_đạt_toàn_bộ() {
    run_group("capitalize");
}

#[test]
fn bộ_ca_backspace_đạt_toàn_bộ() {
    run_group("backspace");
}

fn valid_source(source: &str) -> bool {
    source == "chinh-ta"
        || source
            .strip_prefix("ac:")
            .is_some_and(|feature| !feature.is_empty())
}

#[test]
fn mọi_ca_có_mã_duy_nhất_và_ghi_nguồn_hợp_lệ() {
    let mut ids = std::collections::HashSet::new();
    for (name, file) in GROUPS {
        for case in cases(file) {
            assert!(ids.insert(case.id), "duplicate case id {}", case.id);
            assert!(
                valid_source(case.source),
                "case {} in {name} has source `{}`",
                case.id,
                case.source
            );
        }
    }
    for row in rows(SYLLABLES) {
        assert_eq!(row.len(), 3);
        assert!(
            valid_source(row[2]),
            "syllable {} has source `{}`",
            row[0],
            row[2]
        );
    }
}

/// Telex / VNI keys for a written word: each diacritic right after its letter, the tone
/// key at the end of the word.
fn encode(word: &str, method: InputMethod) -> String {
    let telex = method == InputMethod::Telex;
    let mut keys = String::new();
    let mut tone = None;
    for c in word.chars() {
        if c == 'đ' {
            keys.push_str(if telex { "dd" } else { "d9" });
            continue;
        }
        let parts: Vec<char> = c.to_string().nfd().collect();
        let base = parts[0];
        keys.push(base);
        for mark in &parts[1..] {
            match mark {
                '\u{302}' => keys.push(if telex { base } else { '6' }),
                '\u{306}' => keys.push(if telex { 'w' } else { '8' }),
                '\u{31B}' => keys.push(if telex { 'w' } else { '7' }),
                '\u{301}' => tone = Some(if telex { 's' } else { '1' }),
                '\u{300}' => tone = Some(if telex { 'f' } else { '2' }),
                '\u{309}' => tone = Some(if telex { 'r' } else { '3' }),
                '\u{303}' => tone = Some(if telex { 'x' } else { '4' }),
                '\u{323}' => tone = Some(if telex { 'j' } else { '5' }),
                other => panic!("unexpected mark {other:?} in {word}"),
            }
        }
    }
    keys.extend(tone);
    keys
}

#[test]
fn âm_tiết_thông_dụng_gõ_đúng_với_hai_kiểu_gõ_và_hai_kiểu_đặt_dấu() {
    let mut failures = Vec::new();
    let mut total = 0;
    for row in rows(SYLLABLES) {
        let (new, old) = (row[0], if row[1] == "-" { row[0] } else { row[1] });
        for method in [InputMethod::Telex, InputMethod::Vni] {
            for (tone_style, expected) in [(ToneStyle::New, new), (ToneStyle::Old, old)] {
                total += 1;
                let keys = encode(expected, method);
                let o = TypingOptions {
                    input_method: method,
                    tone_style,
                    ..TypingOptions::default()
                };
                let got = Field::new(o).type_keys(&format!("{keys} ")).text();
                if got != format!("{expected} ") {
                    failures.push(format!(
                        "{method:?}/{tone_style:?}: `{keys}` → `{got}` (expected `{expected}`)"
                    ));
                }
            }
        }
    }
    assert!(total >= 700, "syllable matrix too small: {total}");
    assert!(
        failures.is_empty(),
        "{} / {total} failed\n{}",
        failures.len(),
        failures.join("\n")
    );
}
