//! For the person who releases OKey; not part of the product. Uses the very code OKey checks
//! an update with, so what passes here passes there. Reads files, writes and connects nowhere.
//!
//! - `check_release ready`: is there a place of release, and are both keys in the program?
//! - `check_release text <okey-update.toml>`: is the text complete, before it is signed?
//! - `check_release folder <folder> <version> [public key]`: is `okey-update.txt` rightly
//!   signed, does it describe this version, and are the files next to it the ones it means?
//!   With a public key only that one counts: for trying the scripts.
//! - `check_release signature <file> [public key]`: is `<file>.minisig` a right signature of
//!   the file? For the list of checksums that goes with the ZIP.
#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_macros,
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "a command line tool: reads the files it is given and prints the result"
)]

use std::path::Path;
use std::process::ExitCode;

use privacy_permissions::domain::connection::Version;
use privacy_permissions::domain::net_protocol::{MAX_RELEASE_INFO, RELEASE_INFO_NAME};
use privacy_permissions::domain::policy::SOURCE_ADDRESS;
use software_update::application::release_text::decode;
use software_update::application::verify::{check_signature, is_as_signed, verify};
use software_update::domain::keys::{KeyState, TrustedKey, TrustedKeySet};

fn ready() -> Result<String, String> {
    let keys = TrustedKeySet::product().active();
    let address = SOURCE_ADDRESS.ok_or("there is no public address yet (SOURCE_ADDRESS)")?;
    if keys < 2 {
        return Err(format!("{keys} of 2 keys are in domain/keys.rs"));
    }
    Ok(format!("{address}, {keys} keys"))
}

fn text(path: &str) -> Result<String, String> {
    let content = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let release = decode(&content).ok_or("the text is not complete")?;
    let files = release.files().len();
    Ok(format!("{} with {files} files", release.version))
}

fn keys(only: Option<&String>) -> TrustedKeySet {
    match only {
        Some(key) => TrustedKeySet::new(vec![TrustedKey {
            public: key.clone(),
            state: KeyState::Active,
        }]),
        None => TrustedKeySet::product(),
    }
}

fn signature(path: &str, key: Option<&String>) -> Result<String, String> {
    let content = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let name = format!("{path}.minisig");
    let signature = std::fs::read_to_string(&name).map_err(|e| format!("{name}: {e}"))?;
    check_signature(&content, &signature, &keys(key)).map_err(|e| format!("{path}: {e}"))?;
    Ok(format!("{path} is rightly signed"))
}

fn folder(folder: &str, version: &str, key: Option<&String>) -> Result<String, String> {
    let read = |name: &str| {
        let path = Path::new(folder).join(name);
        std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))
    };
    let keys = keys(key);
    let raw = read(RELEASE_INFO_NAME)?;
    if u64::try_from(raw.len()).is_ok_and(|n| n > MAX_RELEASE_INFO) {
        return Err(format!("{RELEASE_INFO_NAME} is too large"));
    }
    let release = verify(&raw, &keys).map_err(|e| format!("{RELEASE_INFO_NAME}: {e}"))?;
    let release = release.info();
    if Some(release.version) != Version::parse(version) {
        return Err(format!("it is about {}, not {version}", release.version));
    }
    for file in release.files() {
        let name = file.file.name();
        if !is_as_signed(file, &read(name)?) {
            return Err(format!("{name} is not the file that was signed"));
        }
    }
    Ok(format!("{version} is rightly signed and complete"))
}

fn main() -> ExitCode {
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    let words: Vec<_> = arguments.iter().map(String::as_str).collect();
    let result = match words.as_slice() {
        ["ready"] => ready(),
        ["text", path] => text(path),
        ["signature", path] => signature(path, None),
        ["signature", path, _] => signature(path, arguments.get(2)),
        ["folder", path, version] => folder(path, version, None),
        ["folder", path, version, _] => folder(path, version, arguments.get(3)),
        _ => Err(
            "ready | text <file> | signature <file> [key] | folder <folder> <version> [key]"
                .to_owned(),
        ),
    };
    match result {
        Ok(message) => {
            println!("{message}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
