//! The transfers waiting to carry a space's files to its cloud and back
//! (v0.193, ADR 0113): one at a time, in the order asked, kept in the space
//! so that a quit, a crash or a lost connection leaves them waiting.

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::Result;

/// Which way a file goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum Direction {
    Up,
    Down,
}

impl Direction {
    fn as_str(self) -> &'static str {
        match self {
            Self::Up => "up",
            Self::Down => "down",
        }
    }

    fn of(text: &str) -> Self {
        if text == "down" { Self::Down } else { Self::Up }
    }
}

/// Where a transfer is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum TransferState {
    Waiting,
    Running,
    Failed,
}

impl TransferState {
    fn of(text: &str) -> Self {
        match text {
            "running" => Self::Running,
            "failed" => Self::Failed,
            _ => Self::Waiting,
        }
    }
}

/// A file on its way up or down.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct Transfer {
    pub id: String,
    /// Its steps below the media folder, as the disk writes them.
    pub written: String,
    pub direction: Direction,
    /// Up, and its place freed once it is there.
    pub free: bool,
    #[ts(type = "number")]
    pub size: u64,
    pub state: TransferState,
    /// How far along, from 0 to 1, as the plugin last said.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub share: Option<f64>,
    /// Why it failed: a refusal, as the window says one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "unknown")]
    pub error: Option<Value>,
    #[serde(skip)]
    pub language: Option<String>,
    /// Where it is on the disk, or will be - what the window matches its
    /// tiles by. Filled in for the window, never kept.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub path: Option<String>,
}

const COLUMNS: &str = "id, written, direction, free, size, state, share, error, language";

fn of_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Transfer> {
    let error: Option<String> = row.get(7)?;
    Ok(Transfer {
        id: row.get(0)?,
        written: row.get(1)?,
        direction: Direction::of(&row.get::<_, String>(2)?),
        free: row.get(3)?,
        size: u64::try_from(row.get::<_, i64>(4)?).unwrap_or(0),
        state: TransferState::of(&row.get::<_, String>(5)?),
        share: row.get(6)?,
        error: error.and_then(|text| serde_json::from_str(&text).ok()),
        language: row.get(8)?,
        path: None,
    })
}

/// Ask for `written` to go `direction`. A file already asked for the same
/// way is asked for once: its place freed when either asking said so, and
/// waiting again when it had failed. Gives the transfer's id.
#[allow(clippy::too_many_arguments)]
pub fn ask(
    conn: &Connection,
    profile_id: &str,
    written: &str,
    direction: Direction,
    free: bool,
    size: u64,
    language: Option<&str>,
    at: &str,
) -> Result<String> {
    let there: Option<String> = conn
        .query_row(
            "SELECT id FROM transfer
              WHERE profile_id = ?1 AND written = ?2 AND direction = ?3",
            params![profile_id, written, direction.as_str()],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(id) = there {
        conn.execute(
            "UPDATE transfer SET free = max(free, ?2), size = ?3,
                    state = CASE WHEN state = 'failed' THEN 'waiting' ELSE state END,
                    error = CASE WHEN state = 'failed' THEN NULL ELSE error END,
                    created_at = CASE WHEN state = 'failed' THEN ?4 ELSE created_at END,
                    updated_at = ?4
              WHERE id = ?1",
            params![id, free, i64::try_from(size).unwrap_or(i64::MAX), at],
        )?;
        return Ok(id);
    }
    let id = uuid::Uuid::new_v4().to_string();
    conn.execute(
        "INSERT INTO transfer (id, profile_id, written, direction, free, size, state, language,
                               created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'waiting', ?7, ?8, ?8)",
        params![
            id,
            profile_id,
            written,
            direction.as_str(),
            free,
            i64::try_from(size).unwrap_or(i64::MAX),
            language,
            at
        ],
    )?;
    Ok(id)
}

/// The transfer to carry next: the oldest waiting.
pub fn next(conn: &Connection, profile_id: &str) -> Result<Option<Transfer>> {
    Ok(conn
        .query_row(
            &format!(
                "SELECT {COLUMNS} FROM transfer
                  WHERE profile_id = ?1 AND state = 'waiting'
                  ORDER BY created_at, rowid LIMIT 1"
            ),
            params![profile_id],
            of_row,
        )
        .optional()?)
}

/// One transfer, when it is still asked for.
pub fn get(conn: &Connection, id: &str) -> Result<Option<Transfer>> {
    Ok(conn
        .query_row(
            &format!("SELECT {COLUMNS} FROM transfer WHERE id = ?1"),
            params![id],
            of_row,
        )
        .optional()?)
}

/// Every transfer of the space, in the order they go.
pub fn list(conn: &Connection, profile_id: &str) -> Result<Vec<Transfer>> {
    let mut statement = conn.prepare(&format!(
        "SELECT {COLUMNS} FROM transfer WHERE profile_id = ?1
          ORDER BY CASE state WHEN 'running' THEN 0 WHEN 'waiting' THEN 1 ELSE 2 END,
                   created_at, rowid"
    ))?;
    let rows = statement.query_map(params![profile_id], of_row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// It is being carried now.
pub fn start(conn: &Connection, id: &str, at: &str) -> Result<()> {
    conn.execute(
        "UPDATE transfer SET state = 'running', share = NULL, error = NULL, updated_at = ?2
          WHERE id = ?1",
        params![id, at],
    )?;
    Ok(())
}

/// How far along it is.
pub fn share(conn: &Connection, id: &str, share: f64) -> Result<()> {
    conn.execute(
        "UPDATE transfer SET share = ?2 WHERE id = ?1",
        params![id, share],
    )?;
    Ok(())
}

/// It could not be carried, and why: kept, to be asked again.
pub fn fail(conn: &Connection, id: &str, error: &Value, at: &str) -> Result<()> {
    conn.execute(
        "UPDATE transfer SET state = 'failed', share = NULL, error = ?2, updated_at = ?3
          WHERE id = ?1",
        params![id, error.to_string(), at],
    )?;
    Ok(())
}

/// It is carried: off the list.
pub fn done(conn: &Connection, id: &str) -> Result<()> {
    conn.execute("DELETE FROM transfer WHERE id = ?1", params![id])?;
    Ok(())
}

/// Asked for no longer. A transfer under way is stopped by its runner.
pub fn drop(conn: &Connection, profile_id: &str, id: &str) -> Result<bool> {
    Ok(conn.execute(
        "DELETE FROM transfer WHERE profile_id = ?1 AND id = ?2",
        params![profile_id, id],
    )? > 0)
}

/// Every failed transfer waits again, in the order it was first asked.
pub fn retry(conn: &Connection, profile_id: &str, at: &str) -> Result<usize> {
    Ok(conn.execute(
        "UPDATE transfer SET state = 'waiting', error = NULL, updated_at = ?2
          WHERE profile_id = ?1 AND state = 'failed'",
        params![profile_id, at],
    )?)
}

/// What was under way when kilna stopped waits again: it is carried from
/// the start, and the cloud is asked first what it already has.
pub fn wake(conn: &Connection) -> Result<usize> {
    Ok(conn.execute(
        "UPDATE transfer SET state = 'waiting', share = NULL WHERE state = 'running'",
        [],
    )?)
}
