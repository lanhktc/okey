//! Writes a Windows resource file (`.res`) with the logo and the version information. The
//! linker takes it as it is, so no resource compiler and no further crate is needed.

const TYPE_ICON: u16 = 3;
const TYPE_ICON_GROUP: u16 = 14;
const TYPE_VERSION: u16 = 16;
/// Name of the logo; the smallest number is the icon Explorer shows.
const LOGO: u16 = 1;
/// English (United States), and the Unicode code page: the usual pair for a text table.
const LANGUAGE: u16 = 0x0409;
const TEXT_TABLE: &str = "040904B0";

fn pad(out: &mut Vec<u8>) {
    while !out.len().is_multiple_of(4) {
        out.push(0);
    }
}

fn length(bytes: usize) -> Option<u32> {
    u32::try_from(bytes).ok()
}

/// One resource with its header.
fn resource(out: &mut Vec<u8>, kind: u16, name: u16, data: &[u8]) -> Option<()> {
    out.extend(length(data.len())?.to_le_bytes());
    out.extend(32_u32.to_le_bytes());
    for number in [kind, name] {
        out.extend(0xFFFF_u16.to_le_bytes());
        out.extend(number.to_le_bytes());
    }
    // Data version; flags "movable, pure"; language; version and characteristics.
    out.extend(0_u32.to_le_bytes());
    out.extend(0x0030_u16.to_le_bytes());
    out.extend(LANGUAGE.to_le_bytes());
    out.extend([0_u8; 8]);
    out.extend(data);
    pad(out);
    Some(())
}

fn utf16(text: &str) -> Vec<u8> {
    let units = text.encode_utf16().chain([0]);
    units.flat_map(u16::to_le_bytes).collect()
}

/// A node of the version information: length, length of the value, kind, name, value,
/// children.
fn node(name: &str, is_text: bool, value: &[u8], children: &[Vec<u8>]) -> Option<Vec<u8>> {
    // The length of a text counts characters.
    let units = if is_text {
        value.len() / 2
    } else {
        value.len()
    };
    let mut out = vec![0_u8; 2];
    out.extend(u16::try_from(units).ok()?.to_le_bytes());
    out.extend(u16::from(is_text).to_le_bytes());
    out.extend(utf16(name));
    pad(&mut out);
    out.extend(value);
    for child in children {
        pad(&mut out);
        out.extend(child);
    }
    let total = u16::try_from(out.len()).ok()?.to_le_bytes();
    out.splice(..2, total);
    Some(out)
}

fn version_information(version: [u16; 4], text: &str, names: Names) -> Option<Vec<u8>> {
    let [major, minor, patch, build] = version.map(u32::from);
    let (high, low) = (major << 16 | minor, patch << 16 | build);
    // Signature, structure version, file and product version, no flags, Windows program.
    let fixed = [
        0xFEEF_04BD,
        0x0001_0000,
        high,
        low,
        high,
        low,
        0x3F,
        0,
        0x0004_0004,
        1,
        0,
        0,
        0,
    ];
    let fixed: Vec<u8> = fixed.into_iter().flat_map(u32::to_le_bytes).collect();
    let texts = [
        ("CompanyName", "OKey"),
        ("FileDescription", names.description),
        ("FileVersion", text),
        ("InternalName", names.internal),
        (
            "LegalCopyright",
            "Copyright (C) 2026 Các tác giả OKey. GPL-3.0-or-later",
        ),
        ("OriginalFilename", names.file),
        ("ProductName", "OKey"),
        ("ProductVersion", text),
    ];
    let texts = texts
        .iter()
        .map(|(name, value)| node(name, true, &utf16(value), &[]));
    let table = node(TEXT_TABLE, true, &[], &texts.collect::<Option<Vec<_>>>()?)?;
    let table = node("StringFileInfo", true, &[], &[table])?;
    let language = [LANGUAGE.to_le_bytes(), 1200_u16.to_le_bytes()].concat();
    let language = node("Translation", false, &language, &[])?;
    let language = node("VarFileInfo", true, &[], &[language])?;
    node("VS_VERSION_INFO", false, &fixed, &[table, language])
}

/// What a program is called in its version information.
#[derive(Clone, Copy)]
pub struct Names {
    /// What people see, for example in the Task Manager.
    pub description: &'static str,
    /// Name without its ending.
    pub internal: &'static str,
    /// File name.
    pub file: &'static str,
}

/// The resource file for a version and, when there is one, a logo (content of an `.ico` file);
/// `None` when the logo is not a complete `.ico` file.
pub fn resource_file(
    logo: Option<&[u8]>,
    version: [u16; 4],
    version_text: &str,
    names: Names,
) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    // Every 32-bit resource file starts with an empty resource.
    out.extend([0, 0, 0, 0, 32, 0, 0, 0, 0xFF, 0xFF, 0, 0, 0xFF, 0xFF, 0, 0]);
    out.extend([0_u8; 16]);
    if let Some(logo) = logo {
        logo_resources(&mut out, logo)?;
    }
    let information = version_information(version, version_text, names)?;
    resource(&mut out, TYPE_VERSION, 1, &information)?;
    Some(out)
}

fn logo_resources(out: &mut Vec<u8>, logo: &[u8]) -> Option<()> {
    let count = u16::from_le_bytes(logo.get(4..6)?.try_into().ok()?);
    let mut group = logo.get(..6)?.to_vec();
    for number in 1..=count {
        let start = 6 + 16 * usize::from(number - 1);
        let entry = logo.get(start..start + 16)?;
        let field = |at: usize| {
            let bytes = entry.get(at..at + 4)?.try_into().ok()?;
            usize::try_from(u32::from_le_bytes(bytes)).ok()
        };
        let (size, offset) = (field(8)?, field(12)?);
        let picture = logo.get(offset..offset.checked_add(size)?)?;
        resource(out, TYPE_ICON, number, picture)?;
        // In a program the offset of the picture is replaced by its number.
        group.extend(entry.get(..12)?);
        group.extend(number.to_le_bytes());
    }
    resource(out, TYPE_ICON_GROUP, LOGO, &group)
}
