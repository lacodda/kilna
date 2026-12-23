//! Which cloud the records speak of (v1.26, ADR 0184).
//!
//! What is known to be in the cloud is known of one storage and one folder in
//! it. A space set to another is not in it yet: what was known is put aside
//! under the place it was known of, and what was known of the new place, if
//! the space was there before, is put back. Whatever changes the profile - a
//! save, an undo, a document taken - the records are settled before anything
//! is asked of the cloud.

use std::path::Path;

use rusqlite::{Connection, OptionalExtension, params};

use crate::error::Result;
use crate::profile::config::ProfileConfig;

const COLUMNS: &str = "path, written, remote, size, modified, here, preview, up_at, pictured_at";

/// The name of the place the profile keeps its files in; empty when it has
/// none.
pub fn name_of(config: &ProfileConfig) -> String {
    config
        .files()
        .cloud
        .place()
        .map(|(plugin, folder)| format!("{plugin}:{folder}"))
        .unwrap_or_default()
}

/// Make the records speak of the place the profile names. Whether they spoke
/// of another.
///
/// What waits to come down, or to move, waited on the place left: it is asked
/// for no longer. What waits to go up goes to the new one.
pub fn settle(conn: &Connection, profile_id: &str, config: &ProfileConfig) -> Result<bool> {
    let now = name_of(config);
    let before: Option<String> = conn
        .query_row(
            "SELECT place FROM cloud_place WHERE profile_id = ?1",
            [profile_id],
            |row| row.get(0),
        )
        .optional()?;
    if before.as_deref() == Some(&now) {
        return Ok(false);
    }
    crate::db::unit::atomically(conn, |conn| {
        conn.execute(
            "INSERT INTO cloud_place (profile_id, place) VALUES (?1, ?2)
             ON CONFLICT (profile_id) DO UPDATE SET place = excluded.place",
            params![profile_id, now],
        )?;
        // Known from before the place was written down: of the one set now.
        let Some(before) = before.as_deref() else {
            return Ok(());
        };
        conn.execute(
            "DELETE FROM cloud_file_elsewhere WHERE profile_id = ?1 AND place = ?2",
            params![profile_id, before],
        )?;
        conn.execute(
            &format!(
                "INSERT INTO cloud_file_elsewhere (profile_id, place, {COLUMNS})
                 SELECT profile_id, ?2, {COLUMNS} FROM cloud_file WHERE profile_id = ?1"
            ),
            params![profile_id, before],
        )?;
        conn.execute("DELETE FROM cloud_file WHERE profile_id = ?1", [profile_id])?;
        conn.execute(
            &format!(
                "INSERT INTO cloud_file (profile_id, {COLUMNS})
                 SELECT profile_id, {COLUMNS} FROM cloud_file_elsewhere
                  WHERE profile_id = ?1 AND place = ?2"
            ),
            params![profile_id, now],
        )?;
        conn.execute(
            "DELETE FROM cloud_file_elsewhere WHERE profile_id = ?1 AND place = ?2",
            params![profile_id, now],
        )?;
        conn.execute(
            "DELETE FROM transfer WHERE profile_id = ?1 AND direction IN ('down', 'move')",
            [profile_id],
        )?;
        // A replacement took the place of a copy the new place never had.
        conn.execute(
            "UPDATE transfer SET direction = 'up', moved_from = NULL
              WHERE profile_id = ?1 AND direction = 'replace'",
            [profile_id],
        )?;
        Ok(())
    })?;
    if let (Some(before), Some(space)) = (
        before.as_deref(),
        conn.path().and_then(|path| Path::new(path).parent()),
    ) {
        super::copies::settle(space, before, &now);
    }
    Ok(before.is_some())
}

/// How many files only the cloud set now holds: what a space leaves behind
/// when it is set to another.
pub fn only_there(conn: &Connection, profile_id: &str) -> Result<usize> {
    let count: i64 = conn.query_row(
        "SELECT count(*) FROM cloud_file WHERE profile_id = ?1 AND here = 0",
        [profile_id],
        |row| row.get(0),
    )?;
    Ok(usize::try_from(count).unwrap_or(0))
}
