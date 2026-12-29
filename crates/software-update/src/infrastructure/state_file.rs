//! `update.toml`: readable text, always replaced as a whole.

use std::io::ErrorKind;
use std::path::PathBuf;

use privacy_permissions::domain::connection::{ProgramFile, Version};
use toml::{Table, Value};

use super::disk::Disk;
use crate::application::ports::{NotSaved, UpdateStore};
use crate::domain::state::UpdateState;
use crate::domain::transaction::{Step, UpdateTransaction};

/// Version of the layout. It must not go up before an update is completed: the previous
/// version has to read the file when it comes back.
const SCHEMA: i64 = 1;
/// OKey itself writes less than 2 KB. The limit also keeps the recursive TOML reader safe.
const MAX_BYTES: u64 = 8 * 1024;
const NAME: &str = "update.toml";

/// The file in the data folder.
pub struct StateFile<D> {
    disk: D,
    dir: Option<PathBuf>,
    /// There is a file that could not be read just now: it is not overwritten.
    unreadable: bool,
}

impl<D: Disk> StateFile<D> {
    /// The file in `dir`; without a folder nothing can be written.
    pub fn new(disk: D, dir: Option<PathBuf>) -> Self {
        Self {
            disk,
            dir,
            unreadable: false,
        }
    }
}

impl<D: Disk> UpdateStore for StateFile<D> {
    fn load(&mut self) -> UpdateState {
        let Some(dir) = &self.dir else {
            return UpdateState::default();
        };
        let path = dir.join(NAME);
        let bytes = self.disk.read(&path, MAX_BYTES);
        self.unreadable = matches!(&bytes, Err(e) if e.kind() != ErrorKind::NotFound);
        let Ok(bytes) = bytes else {
            return UpdateState::default();
        };
        decode(&bytes).unwrap_or_else(|| {
            // Like every damaged file of OKey: set aside, not deleted.
            let aside = dir.join(format!("{NAME}.corrupt"));
            let _replaced_by_the_next_save = self.disk.put_in_place(&path, &aside);
            UpdateState::default()
        })
    }

    fn save(&mut self, state: &UpdateState) -> Result<(), NotSaved> {
        let dir = self.dir.as_ref().filter(|_| !self.unreadable);
        let dir = dir.ok_or(NotSaved)?;
        let (path, new) = (dir.join(NAME), dir.join(format!("{NAME}.tmp")));
        self.disk
            .create_dir_all(dir)
            .and_then(|()| self.disk.write_new(&new, encode(state).as_bytes()))
            .and_then(|()| self.disk.put_in_place(&new, &path))
            .map_err(|_| NotSaved)
    }
}

fn step_words(step: Step) -> (&'static str, u32, bool) {
    match step {
        Step::Downloading => ("downloading", 0, false),
        Step::Verified => ("verified", 0, false),
        Step::Swapping => ("swapping", 0, false),
        Step::Awaiting { starts } => ("awaiting", starts, false),
        Step::GoingBack { blocks } => ("going-back", 0, blocks),
        Step::Completed => ("completed", 0, false),
        Step::RolledBack => ("rolled-back", 0, true),
        Step::Failed => ("failed", 0, false),
    }
}

fn step(word: &str, starts: u32, blocks: bool) -> Option<Step> {
    Some(match word {
        "downloading" => Step::Downloading,
        "verified" => Step::Verified,
        "swapping" => Step::Swapping,
        "awaiting" => Step::Awaiting { starts },
        "going-back" => Step::GoingBack { blocks },
        "completed" => Step::Completed,
        "rolled-back" => Step::RolledBack,
        "failed" => Step::Failed,
        _ => return None,
    })
}

fn quoted<T: ToString>(items: impl IntoIterator<Item = T>) -> String {
    let items = items.into_iter().map(|i| format!("\"{}\"", i.to_string()));
    items.collect::<Vec<_>>().join(", ")
}

fn encode(state: &UpdateState) -> String {
    let mut out = format!(
        "# What OKey remembers about updates. Do not change it while an update is going on.\n\
         schema = {SCHEMA}\n"
    );
    if let Some(last) = state.last_check.and_then(|l| i64::try_from(l).ok()) {
        out.push_str(&format!("last-check = {last}\n"));
    }
    out.push_str(&format!(
        "skipped = [{}]\nblocked = [{}]\n",
        quoted(state.skipped()),
        quoted(state.blocked())
    ));
    if let Some(seen) = state.seen() {
        out.push_str(&format!("seen = \"{seen}\"\n"));
    }
    if let Some(tx) = &state.transaction {
        let (word, starts, blocks) = step_words(tx.step);
        out.push_str(&format!(
            "\n[update]\ntarget = \"{}\"\nprevious = \"{}\"\nplace = \"{}\"\nstep = \"{word}\"\nstarts = {starts}\n\
             blocks = {blocks}\ntold = {}\nfiles = [{}]\n",
            tx.target,
            tx.previous,
            tx.place,
            tx.told,
            quoted(tx.files.iter().map(|f| f.name()))
        ));
    }
    out
}

fn versions(table: &Table, key: &str) -> Option<Vec<Version>> {
    let items = table.get(key)?.as_array()?.iter();
    items.map(|v| Version::parse(v.as_str()?)).collect()
}

/// Letters and digits, as OKey writes it.
fn place(text: &str) -> Option<String> {
    let plain = text.bytes().all(|b| b.is_ascii_alphanumeric());
    (plain && !text.is_empty()).then(|| text.to_owned())
}

fn transaction(value: &Value) -> Option<UpdateTransaction> {
    let table = value.as_table()?;
    let version = |key: &str| Version::parse(table.get(key)?.as_str()?);
    let files = table.get("files")?.as_array()?.iter();
    let files = files
        .map(|f| ProgramFile::from_name(f.as_str()?))
        .collect::<Option<_>>()?;
    let mut tx = UpdateTransaction::begin(
        version("target")?,
        version("previous")?,
        place(table.get("place")?.as_str()?)?,
        files,
    )?;
    tx.step = step(
        table.get("step")?.as_str()?,
        u32::try_from(table.get("starts")?.as_integer()?).ok()?,
        table.get("blocks")?.as_bool()?,
    )?;
    tx.told = table.get("told")?.as_bool()?;
    Some(tx)
}

/// Reads the file; `None` for anything OKey would not have written.
fn decode(bytes: &[u8]) -> Option<UpdateState> {
    if u64::try_from(bytes.len()).ok()? > MAX_BYTES {
        return None;
    }
    let table: Table = std::str::from_utf8(bytes).ok()?.parse().ok()?;
    if table.get("schema")?.as_integer()? != SCHEMA {
        return None;
    }
    let last = table.get("last-check");
    let last = match last {
        Some(value) => Some(u64::try_from(value.as_integer()?).ok()?),
        None => None,
    };
    let seen = match table.get("seen") {
        Some(value) => Some(Version::parse(value.as_str()?)?),
        None => None,
    };
    let tx = match table.get("update") {
        Some(value) => Some(transaction(value)?),
        None => None,
    };
    Some(UpdateState::new(
        last,
        versions(&table, "skipped")?,
        versions(&table, "blocked")?,
        seen,
        tx,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn v(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    #[test]
    fn every_state_is_read_back() {
        let files = vec![ProgramFile::OkeyNet, ProgramFile::Okey];
        for step in [
            Step::Downloading,
            Step::Verified,
            Step::Swapping,
            Step::Awaiting { starts: 0 },
            Step::Awaiting { starts: 3 },
            Step::GoingBack { blocks: true },
            Step::GoingBack { blocks: false },
            Step::Completed,
            Step::RolledBack,
            Step::Failed,
        ] {
            let mut tx =
                UpdateTransaction::begin(v("0.2.0"), v("0.1.0"), "portable".into(), files.clone())
                    .unwrap();
            (tx.step, tx.told) = (step, step == Step::Completed);
            let state = UpdateState::new(
                Some(7),
                vec![v("0.1.1")],
                vec![v("0.1.2")],
                Some(v("0.3.0")),
                Some(tx),
            );
            assert_eq!(decode(encode(&state).as_bytes()), Some(state));
        }
        let empty = UpdateState::default();
        assert_eq!(decode(encode(&empty).as_bytes()), Some(empty));
    }

    #[test]
    fn a_file_okey_would_not_have_written_is_not_used() {
        let good = "schema = 1\nskipped = []\nblocked = []\n";
        assert!(decode(good.as_bytes()).is_some());
        let update = "[update]\ntarget = \"0.2.0\"\nprevious = \"0.1.0\"\nplace = \"portable\"\nstep = \"swapping\"\nstarts = 0\nblocks = false\ntold = false\nfiles = [\"okey.exe\"]\n";
        assert!(decode(format!("{good}{update}").as_bytes()).is_some());
        for (from, to) in [
            ("schema = 1", "schema = 2"),
            ("skipped = []", "skipped = [\"mới\"]"),
            ("blocked = []", ""),
            ("portable", "a b"),
            ("okey.exe", "../okey.exe"),
            ("okey.exe", "LICENSE.txt"),
            ("0.2.0", "0.1.0"),
            ("swapping", "flying"),
            ("starts = 0", "starts = -1"),
        ] {
            let bad = format!("{good}{update}").replacen(from, to, 1);
            assert_eq!(decode(bad.as_bytes()), None, "{to}");
        }
        assert_eq!(decode(&vec![b'#'; 9000]), None);
        assert_eq!(decode(b"\xff"), None);
        assert_eq!(decode(format!("last-check = -5\n{good}").as_bytes()), None);
    }

    proptest! {
        #[test]
        fn any_bytes_are_read_without_a_crash(bytes in proptest::collection::vec(any::<u8>(), 0..300)) {
            let _nothing_breaks = decode(&bytes);
        }
    }
}
