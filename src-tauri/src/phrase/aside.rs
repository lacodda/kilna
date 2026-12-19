//! The phrases set aside: tags of the owner's texts that are not ones for the
//! dictionary (v0.241). One is neither known nor unknown from then on, in
//! the text it was read in and in every other.

use std::collections::BTreeSet;

use rusqlite::{Connection, params};

use super::key_of;
use crate::error::Result;

/// What is set aside for a composition, as phrases are compared.
pub fn keys(conn: &Connection, profile_id: &str, composition: &str) -> Result<BTreeSet<String>> {
    let mut statement =
        conn.prepare("SELECT phrase FROM phrase_aside WHERE profile_id = ?1 AND composition = ?2")?;
    let keys = statement
        .query_map(params![profile_id, composition], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(keys)
}

/// Set phrases aside, at a recorded moment.
pub fn set_at(
    conn: &Connection,
    profile_id: &str,
    composition: &str,
    phrases: &[String],
    at: &str,
) -> Result<()> {
    let mut statement = conn.prepare(
        "INSERT INTO phrase_aside (profile_id, composition, phrase, said, aside_at)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT (profile_id, composition, phrase) DO NOTHING",
    )?;
    for said in phrases {
        let key = key_of(said);
        if !key.is_empty() {
            statement.execute(params![profile_id, composition, key, said.trim(), at])?;
        }
    }
    Ok(())
}

/// Bring phrases back: they are unknown again wherever a text says them.
pub fn bring_back(
    conn: &Connection,
    profile_id: &str,
    composition: &str,
    phrases: &[String],
) -> Result<()> {
    let mut statement = conn.prepare(
        "DELETE FROM phrase_aside
         WHERE profile_id = ?1 AND composition = ?2 AND phrase = ?3",
    )?;
    for said in phrases {
        statement.execute(params![profile_id, composition, key_of(said)])?;
    }
    Ok(())
}
