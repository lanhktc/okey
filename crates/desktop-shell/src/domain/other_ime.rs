//! Other Vietnamese input methods running at the same time: two of
//! them transform the same key twice. By process name only, shown only on this machine;
//! OKey never stops another program.

/// Executable name (lower case) → product name shown to the user.
///
/// Provenance (2026-12-25, file names only, no source code read): UniKey measured on the
/// reference machine; EVKey and OpenKey from their download pages; GoTiengViet from a published
/// installation guide. Laban Key is left out: no source confirms a Windows executable name.
const KNOWN: &[(&str, &str)] = &[
    ("unikeynt.exe", "UniKey"),
    ("evkey64.exe", "EVKey"),
    ("evkey32.exe", "EVKey"),
    ("evkeyarm64.exe", "EVKey"),
    ("openkey64.exe", "OpenKey"),
    ("gotiengviet.exe", "GoTiengViet"),
];

/// Names of the other input methods among the running processes, each once.
pub fn detect_other_imes<S: AsRef<str>>(
    processes: impl IntoIterator<Item = S>,
) -> Vec<&'static str> {
    let mut found = Vec::new();
    for process in processes {
        let name = process.as_ref().to_ascii_lowercase();
        if let Some((_, product)) = KNOWN.iter().find(|(exe, _)| *exe == name)
            && !found.contains(product)
        {
            found.push(*product);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_names_are_matched_whole_and_reported_once() {
        assert_eq!(
            detect_other_imes(["explorer.exe", "UniKeyNT.exe", "EVKey64.exe", "evkey32.exe"]),
            ["UniKey", "EVKey"]
        );
        assert!(detect_other_imes(["okey.exe", "myunikeynt.exe", ""]).is_empty());
    }
}
