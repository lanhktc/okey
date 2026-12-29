//! What Windows shows about `okey.exe`: the logo, name and version are inside the file.
#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::disallowed_methods,
    reason = "test: reads the program as a file"
)]

fn number(bytes: &[u8], at: usize) -> usize {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize
}

fn contains(all: &[u8], part: &[u8]) -> bool {
    let first = part[0];
    let mut starts = all.iter().enumerate().filter(|(_, b)| **b == first);
    starts.any(|(at, _)| all[at..].starts_with(part))
}

#[test]
fn the_logo_and_the_version_are_inside_the_program() {
    let program = std::fs::read(env!("CARGO_BIN_EXE_okey")).unwrap();
    let logo = include_bytes!("../okey.ico");
    let count = usize::from(logo[4]);
    assert_eq!(count, 8);
    // The group as a program holds it: the offset of a picture is replaced by its number.
    let mut group = logo[..6].to_vec();
    for i in 0..count {
        let entry = &logo[6 + 16 * i..][..16];
        let picture = &logo[number(entry, 12)..][..number(entry, 8)];
        assert!(contains(&program, picture), "picture {i}");
        group.extend(&entry[..12]);
        group.extend(u16::try_from(i + 1).unwrap().to_le_bytes());
    }
    assert!(contains(&program, &group));
    for text in [
        "ProductVersion",
        env!("CARGO_PKG_VERSION"),
        "OKey - Bộ gõ tiếng Việt",
    ] {
        let text: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert!(contains(&program, &text));
    }
}
