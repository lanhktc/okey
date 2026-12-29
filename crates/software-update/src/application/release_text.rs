//! The signed text about a version ↔ [`ReleaseInfo`].
//! Only read after its signature was checked.

use privacy_permissions::domain::connection::{ProgramFile, Version};
use privacy_permissions::domain::net_protocol::MAX_FILE;
use toml::{Table, Value};

use crate::domain::release::{FileDescriptor, Notes, ReleaseDate, ReleaseInfo, Sha256};

const FORMAT: i64 = 1;
const PRODUCT: &str = "OKey";

fn text<'a>(table: &'a Table, key: &str) -> Option<&'a str> {
    table.get(key)?.as_str()
}

fn notes(table: &Table, key: &str) -> Option<Notes> {
    let table = table.get(key)?.as_table()?;
    Notes::new(text(table, "vi")?, text(table, "en")?)
}

fn file(value: &Value) -> Option<FileDescriptor> {
    let table = value.as_table()?;
    let size = u64::try_from(table.get("size")?.as_integer()?).ok()?;
    ((1..=MAX_FILE).contains(&size)).then_some(FileDescriptor {
        file: ProgramFile::from_name(text(table, "name")?)?,
        size,
        sha256: Sha256::parse(text(table, "sha256")?)?,
    })
}

/// Reads the text. Anything missing, unknown among the files, or out of range refuses all of
/// it. Further entries are ignored: a later version may tell more.
pub fn decode(content: &[u8]) -> Option<ReleaseInfo> {
    let table: Table = std::str::from_utf8(content).ok()?.parse().ok()?;
    let is_ours =
        table.get("format")?.as_integer()? == FORMAT && text(&table, "product")? == PRODUCT;
    let files = table.get("file")?.as_array()?;
    let files = files.iter().map(file).collect::<Option<_>>()?;
    let release = ReleaseInfo::new(
        Version::parse(text(&table, "version")?)?,
        ReleaseDate::parse(text(&table, "date")?)?,
        notes(&table, "changes")?,
        notes(&table, "privacy")?,
        files,
    )?;
    is_ours.then_some(release)
}
