//! Permission ledger and system changes ↔ TOML. Unlike settings, an entry that is not
//! understood makes the whole ledger unusable: guessing about a permission is not allowed.

use privacy_permissions::domain::change::{
    ChangeId, ChangeState, SystemChange, SystemChangeKind, SystemChangeRegistry,
};
use privacy_permissions::domain::permission::{ConsentBasis, Decision, PermissionKind};
use privacy_permissions::domain::time::LocalTime;
use toml::{Table, Value};

use super::codec::{DecodeError, Decoded, SCHEMA, parse};

/// Most changes read.
const MAX_CHANGES: usize = 200;

/// Answers of the user.
pub type Decisions = Vec<(PermissionKind, Decision)>;

fn text<'a>(table: &'a Table, key: &str) -> Option<&'a str> {
    table.get(key)?.as_str()
}

fn number(table: &Table, key: &str) -> Option<u32> {
    u32::try_from(table.get(key)?.as_integer()?).ok()
}

fn decision(table: &Table) -> Option<Decision> {
    Some(Decision {
        granted: table.get("granted")?.as_bool()?,
        basis: ConsentBasis::from_word(text(table, "basis")?)?,
        version: number(table, "version")?,
        at: LocalTime::parse(text(table, "at")?)?,
    })
}

/// Reads the ledger.
///
/// # Errors
///
/// [`DecodeError`]; also when a single entry is not understood.
pub fn decode_ledger(bytes: &[u8]) -> Result<Decoded<Decisions>, DecodeError> {
    let table = parse(bytes)?;
    let entries = table.iter().filter(|(key, _)| key.as_str() != "schema");
    let value = entries
        .map(|(key, value)| {
            let kind = PermissionKind::from_word(key)?;
            Some((kind, decision(value.as_table()?)?))
        })
        .collect::<Option<_>>()
        .ok_or(DecodeError::Damaged)?;
    Ok(Decoded {
        value,
        some_reset: false,
    })
}

/// Writes the ledger.
pub fn encode_ledger(decisions: &[(PermissionKind, Decision)]) -> String {
    let mut out = format!(
        "# What you allowed OKey to do. Change it in Settings, not here: a damaged file\n\
         # switches every permission off.\nschema = {SCHEMA}\n"
    );
    for (kind, d) in decisions {
        out.push_str(&format!(
            "\n[{}]\ngranted = {}\nbasis = \"{}\"\nversion = {}\nat = \"{}\"\n",
            kind.word(),
            d.granted,
            d.basis.word(),
            d.version,
            d.at
        ));
    }
    out
}

fn change(value: &Value) -> Option<SystemChange> {
    let table = value.as_table()?;
    Some(SystemChange {
        id: ChangeId(number(table, "id")?),
        kind: SystemChangeKind::from_word(text(table, "kind")?)?,
        basis: ConsentBasis::from_word(text(table, "basis")?)?,
        state: ChangeState::from_word(text(table, "state")?)?,
        at: LocalTime::parse(text(table, "at")?)?,
    })
}

/// Reads the changes; an entry that is not understood is left out.
///
/// # Errors
///
/// [`DecodeError`].
pub fn decode_changes(bytes: &[u8]) -> Result<Decoded<SystemChangeRegistry>, DecodeError> {
    let table = parse(bytes)?;
    let entries = table.get("change").and_then(Value::as_array);
    let entries = entries.map_or(&[][..], Vec::as_slice);
    // OKey itself never keeps more; the newest are at the end.
    let newest = entries.len().saturating_sub(MAX_CHANGES);
    let all: Vec<_> = entries.iter().skip(newest).map(change).collect();
    let some_reset = all.iter().any(Option::is_none);
    Ok(Decoded {
        value: SystemChangeRegistry::from_changes(all.into_iter().flatten().collect()),
        some_reset,
    })
}

/// Writes the changes.
pub fn encode_changes(changes: &[SystemChange]) -> String {
    let mut out = format!(
        "# What OKey changed in Windows, so that it can be taken back.\nschema = {SCHEMA}\n"
    );
    for c in changes {
        out.push_str(&format!(
            "\n[[change]]\nid = {}\nkind = \"{}\"\nbasis = \"{}\"\nstate = \"{}\"\nat = \"{}\"\n",
            c.id.0,
            c.kind.word(),
            c.basis.word(),
            c.state.word(),
            c.at
        ));
    }
    out
}
