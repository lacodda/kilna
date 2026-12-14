//! What this machine knows to be in a space's cloud (v0.193, ADR 0113): a
//! record of the machine, read again from the cloud whenever it is in doubt.

use rusqlite::{Connection, OptionalExtension, params};

use super::{Placed, Standing};
use crate::error::Result;
use crate::file_index::Stand;

/// One file the cloud holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudFile {
    pub key: String,
    pub written: String,
    pub remote: String,
    pub size: u64,
    /// When the file on this disk was last written as it went up; none for
    /// a file found only in the cloud.
    pub modified: Option<i64>,
    /// Whether this disk has it too.
    pub here: bool,
    /// The picture kept of it when its place was freed: a file name in the
    /// space's own files.
    pub preview: Option<String>,
}

const COLUMNS: &str = "path, written, remote, size, modified, here, preview";

fn of_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<CloudFile> {
    Ok(CloudFile {
        key: row.get(0)?,
        written: row.get(1)?,
        remote: row.get(2)?,
        size: u64::try_from(row.get::<_, i64>(3)?).unwrap_or(0),
        modified: row.get(4)?,
        here: row.get(5)?,
        preview: row.get(6)?,
    })
}

fn size_of(size: u64) -> i64 {
    i64::try_from(size).unwrap_or(i64::MAX)
}

/// The record of the file `key`, when the cloud is known to hold it.
pub fn get(conn: &Connection, profile_id: &str, key: &str) -> Result<Option<CloudFile>> {
    Ok(conn
        .query_row(
            &format!("SELECT {COLUMNS} FROM cloud_file WHERE profile_id = ?1 AND path = ?2"),
            params![profile_id, key],
            of_row,
        )
        .optional()?)
}

/// Every file the cloud is known to hold below the folder `key` - its
/// steps below the media folder - at any depth.
pub fn under(conn: &Connection, profile_id: &str, key: &str) -> Result<Vec<CloudFile>> {
    let prefix = format!("{}/", key.trim_end_matches('/'));
    let mut statement = conn.prepare(&format!(
        "SELECT {COLUMNS} FROM cloud_file
          WHERE profile_id = ?1 AND substr(path, 1, length(?2)) = ?2
          ORDER BY path"
    ))?;
    let rows = statement.query_map(params![profile_id, prefix], of_row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Every file the cloud is known to hold for the space.
pub fn all(conn: &Connection, profile_id: &str) -> Result<Vec<CloudFile>> {
    let mut statement = conn.prepare(&format!(
        "SELECT {COLUMNS} FROM cloud_file WHERE profile_id = ?1 ORDER BY path"
    ))?;
    let rows = statement.query_map(params![profile_id], of_row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The file went up as it stands here, and is here too.
pub fn up(
    conn: &Connection,
    profile_id: &str,
    placed: &Placed,
    stand: Stand,
    at: &str,
) -> Result<()> {
    conn.execute(
        "INSERT INTO cloud_file (profile_id, path, written, remote, size, modified, here, up_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7)
         ON CONFLICT (profile_id, path) DO UPDATE SET
           written = excluded.written, remote = excluded.remote, size = excluded.size,
           modified = excluded.modified, here = 1, up_at = excluded.up_at",
        params![
            profile_id,
            placed.key,
            placed.written,
            placed.remote,
            size_of(stand.size),
            stand.modified,
            at
        ],
    )?;
    Ok(())
}

/// The cloud holds a file this machine did not send: found there. `here`
/// when the disk has a file in its place - of another size, or it would
/// have been taken as up.
pub fn found(
    conn: &Connection,
    profile_id: &str,
    placed: &Placed,
    size: u64,
    here: bool,
    at: &str,
) -> Result<()> {
    conn.execute(
        "INSERT INTO cloud_file (profile_id, path, written, remote, size, modified, here, up_at)
         VALUES (?1, ?2, ?3, ?4, ?5, NULL, ?6, ?7)
         ON CONFLICT (profile_id, path) DO UPDATE SET
           written = excluded.written, remote = excluded.remote, size = excluded.size,
           modified = NULL, here = excluded.here",
        params![
            profile_id,
            placed.key,
            placed.written,
            placed.remote,
            size_of(size),
            here,
            at
        ],
    )?;
    Ok(())
}

/// Its place here was freed; `preview` is the picture kept of it.
pub fn freed(conn: &Connection, profile_id: &str, key: &str, preview: Option<&str>) -> Result<()> {
    conn.execute(
        "UPDATE cloud_file SET here = 0, preview = COALESCE(?3, preview)
          WHERE profile_id = ?1 AND path = ?2",
        params![profile_id, key, preview],
    )?;
    Ok(())
}

/// It came back to the disk as it stands.
pub fn back(conn: &Connection, profile_id: &str, key: &str, stand: Stand) -> Result<()> {
    conn.execute(
        "UPDATE cloud_file SET here = 1, modified = ?3 WHERE profile_id = ?1 AND path = ?2",
        params![profile_id, key, stand.modified],
    )?;
    Ok(())
}

/// The cloud no longer holds it.
pub fn forget(conn: &Connection, profile_id: &str, key: &str) -> Result<()> {
    conn.execute(
        "DELETE FROM cloud_file WHERE profile_id = ?1 AND path = ?2",
        params![profile_id, key],
    )?;
    Ok(())
}

/// How a file stands with the cloud, from its record and from how it stands
/// on the disk now - none when the cloud does not hold it.
///
/// A file is up while it stands here as it stood when it went up. One the
/// disk no longer has is only there, whoever took it away; one back on the
/// disk by other ways than a download - out of the recycle bin - is up again
/// when its size is the size sent.
pub fn standing(record: Option<&CloudFile>, stand: Option<Stand>) -> Option<Standing> {
    let record = record?;
    Some(match stand {
        None => Standing::OnlyThere,
        Some(stand) if stand.size != record.size => Standing::Changed,
        Some(stand) if record.here && record.modified.is_some_and(|at| at != stand.modified) => {
            Standing::Changed
        }
        Some(_) => Standing::Up,
    })
}
