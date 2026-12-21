//! The transfers waiting to carry a space's files to its cloud and back
//! (v0.193, ADR 0113): one at a time, in the order asked, kept in the space
//! so that a quit, a crash or a lost connection leaves them waiting.
//!
//! A move (v0.257, ADR 0152) brings the copy in the cloud to the steps its
//! file has on the disk now, with no bytes carried. Moves go before the
//! rest: each is a moment's work for the cloud, and a file sent or fetched
//! at its new steps needs its copy there first.

use std::sync::{Condvar, Mutex, OnceLock};
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::Result;

/// Raised to have the transfer runner look at the queue now, not at the end
/// of its rest. Kept here rather than with the runner: a move is asked by a
/// gesture on the disk - a rename, an undo, a folder moved - far from the
/// commands that send and fetch, and must not wait its rest out.
static ASKED: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());

/// Have the runner look at the queue now. Safe inside a unit of work: the
/// runner reads the queue through the space's one connection, so it sees
/// what was asked only once the unit holding it is over.
pub fn call_runner() {
    let (asked, woken) = &ASKED;
    if let Ok(mut asked) = asked.lock() {
        *asked = true;
        woken.notify_one();
    }
}

/// What tells the window the queue changed, set once the runner starts.
/// The window refreshes what it shows of the queue after the gestures of
/// the cloud's own; a move is asked by a gesture of the disk's, which knows
/// nothing of the cloud.
static TELL: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

/// Name what tells the window the queue changed. The first one named stays.
pub fn tell_with(tell: impl Fn() + Send + Sync + 'static) {
    let _ = TELL.set(Box::new(tell));
}

/// The queue changed outside the cloud's own gestures: the runner looks at
/// it now, and the window reads it again. Safe inside a unit of work, as
/// [`call_runner`] is: the window reads through the same connection.
pub fn changed() {
    call_runner();
    if let Some(tell) = TELL.get() {
        tell();
    }
}

/// Rest until [`call_runner`] is called, or for `longest` at most.
pub fn rest(longest: Duration) {
    let (asked, woken) = &ASKED;
    let Ok(guard) = asked.lock() else {
        std::thread::sleep(longest);
        return;
    };
    let mut guard = woken
        .wait_timeout_while(guard, longest, |asked| !*asked)
        .map_or_else(|poisoned| poisoned.into_inner().0, |(guard, _)| guard);
    *guard = false;
}

/// Which way a file goes: up, down, across the cloud to its new steps, or
/// up in place of another's copy (v0.260): a picture written again as WebP
/// replacing the copy of the picture it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum Direction {
    Up,
    Down,
    Move,
    Replace,
}

impl Direction {
    fn as_str(self) -> &'static str {
        match self {
            Self::Up => "up",
            Self::Down => "down",
            Self::Move => "move",
            Self::Replace => "replace",
        }
    }

    fn of(text: &str) -> Self {
        match text {
            "down" => Self::Down,
            "move" => Self::Move,
            "replace" => Self::Replace,
            _ => Self::Up,
        }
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
    /// A move: the steps its copy in the cloud is at, as the disk wrote
    /// them (v0.257).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub moved_from: Option<String>,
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

const COLUMNS: &str =
    "id, written, direction, free, size, state, share, error, language, moved_from";

fn of_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Transfer> {
    let error: Option<String> = row.get(7)?;
    Ok(Transfer {
        id: row.get(0)?,
        written: row.get(1)?,
        direction: Direction::of(&row.get::<_, String>(2)?),
        moved_from: row.get(9)?,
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
    debug_assert!(
        !matches!(direction, Direction::Move | Direction::Replace),
        "a move is asked by ask_move, a replacement by ask_replace"
    );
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

/// Ask for the copy in the cloud of a file moved on the disk from `from`
/// to `to` to follow it (v0.257). A move still waiting for the file goes on
/// from where its copy is, to the new steps - and, back where the copy is,
/// is asked for no longer. One under way is left to finish, and this one
/// waits behind it. Gives the move's id, or none when there is nothing
/// left to move. The queue has [`changed`] for one: the copy follows its
/// file at once rather than at the runner's next round, and the window shows
/// it waiting even while another transfer is under way.
#[allow(clippy::too_many_arguments)]
pub fn ask_move(
    conn: &Connection,
    profile_id: &str,
    from: &str,
    to: &str,
    size: u64,
    language: Option<&str>,
    at: &str,
) -> Result<Option<String>> {
    let pending: Option<(String, String)> = conn
        .query_row(
            "SELECT id, moved_from FROM transfer
              WHERE profile_id = ?1 AND written = ?2 AND direction = 'move'
                AND state <> 'running'",
            params![profile_id, from],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    if let Some((id, origin)) = pending {
        if origin == to {
            conn.execute("DELETE FROM transfer WHERE id = ?1", params![id])?;
            return Ok(None);
        }
        conn.execute(
            "UPDATE transfer SET written = ?2, state = 'waiting', error = NULL, updated_at = ?3
              WHERE id = ?1",
            params![id, to, at],
        )?;
        changed();
        return Ok(Some(id));
    }
    if from == to {
        return Ok(None);
    }
    let id = uuid::Uuid::new_v4().to_string();
    conn.execute(
        "INSERT INTO transfer (id, profile_id, written, direction, moved_from, free, size, state,
                               language, created_at, updated_at)
         VALUES (?1, ?2, ?3, 'move', ?4, 0, ?5, 'waiting', ?6, ?7, ?7)",
        params![
            id,
            profile_id,
            to,
            from,
            i64::try_from(size).unwrap_or(i64::MAX),
            language,
            at
        ],
    )?;
    changed();
    Ok(Some(id))
}

/// Ask for the file at `written` to go up in place of the copy of the file
/// that was at `replaced` (v0.260, ADR 0155): a picture written again as
/// WebP, its copy taking the place of the picture's. The copy at `replaced`
/// is taken away only once the new one is there. A replacement asked again
/// is asked once. Gives its id.
pub fn ask_replace(
    conn: &Connection,
    profile_id: &str,
    written: &str,
    replaced: &str,
    size: u64,
    language: Option<&str>,
    at: &str,
) -> Result<String> {
    let there: Option<String> = conn
        .query_row(
            "SELECT id FROM transfer
              WHERE profile_id = ?1 AND written = ?2 AND direction = 'replace'",
            params![profile_id, written],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(id) = there {
        conn.execute(
            "UPDATE transfer SET moved_from = ?2, size = ?3,
                    state = CASE WHEN state = 'failed' THEN 'waiting' ELSE state END,
                    error = CASE WHEN state = 'failed' THEN NULL ELSE error END,
                    updated_at = ?4
              WHERE id = ?1",
            params![id, replaced, i64::try_from(size).unwrap_or(i64::MAX), at],
        )?;
        changed();
        return Ok(id);
    }
    let id = uuid::Uuid::new_v4().to_string();
    conn.execute(
        "INSERT INTO transfer (id, profile_id, written, direction, moved_from, free, size, state,
                               language, created_at, updated_at)
         VALUES (?1, ?2, ?3, 'replace', ?4, 0, ?5, 'waiting', ?6, ?7, ?7)",
        params![
            id,
            profile_id,
            written,
            replaced,
            i64::try_from(size).unwrap_or(i64::MAX),
            language,
            at
        ],
    )?;
    changed();
    Ok(id)
}

/// The transfers waiting to send or fetch the file at `from` follow it to
/// `to` (v0.257): what was asked of the file is asked of it where it is now.
/// One asked of `to` the same way already stands, and the one of `from` is
/// let go.
pub fn repoint(conn: &Connection, profile_id: &str, from: &str, to: &str) -> Result<()> {
    conn.execute(
        "DELETE FROM transfer
          WHERE profile_id = ?1 AND written = ?2 AND direction <> 'move' AND state <> 'running'
            AND EXISTS (SELECT 1 FROM transfer AS there
                         WHERE there.profile_id = ?1 AND there.written = ?3
                           AND there.direction = transfer.direction)",
        params![profile_id, from, to],
    )?;
    conn.execute(
        "UPDATE transfer SET written = ?3
          WHERE profile_id = ?1 AND written = ?2 AND direction <> 'move' AND state <> 'running'",
        params![profile_id, from, to],
    )?;
    Ok(())
}

/// Whether a transfer of the file at `written` is being carried right now:
/// a file under way stays where it is until it is there.
pub fn under_way(conn: &Connection, profile_id: &str, written: &str) -> Result<bool> {
    Ok(conn
        .query_row(
            "SELECT 1 FROM transfer
              WHERE profile_id = ?1 AND state = 'running' AND (written = ?2 OR moved_from = ?2)",
            params![profile_id, written],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

/// The transfer to carry next: the oldest waiting move, else the oldest
/// waiting.
pub fn next(conn: &Connection, profile_id: &str) -> Result<Option<Transfer>> {
    Ok(conn
        .query_row(
            &format!(
                "SELECT {COLUMNS} FROM transfer
                  WHERE profile_id = ?1 AND state = 'waiting'
                  ORDER BY direction <> 'move', created_at, rowid LIMIT 1"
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
                   direction <> 'move', created_at, rowid"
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

/// A transfer stopped under way by a pause waits again, from the start.
pub fn put_back(conn: &Connection, id: &str) -> Result<()> {
    conn.execute(
        "UPDATE transfer SET state = 'waiting', share = NULL
          WHERE id = ?1 AND state = 'running'",
        params![id],
    )?;
    Ok(())
}

/// Whether the space's queue is held still on this machine (v0.261).
pub fn paused(conn: &Connection, profile_id: &str) -> Result<bool> {
    Ok(conn
        .prepare_cached("SELECT 1 FROM cloud_pause WHERE profile_id = ?1")?
        .exists(params![profile_id])?)
}

/// Hold the space's queue still, or let it go on. Kept across restarts.
pub fn pause(conn: &Connection, profile_id: &str, paused: bool, at: &str) -> Result<()> {
    if paused {
        conn.execute(
            "INSERT INTO cloud_pause (profile_id, paused_at) VALUES (?1, ?2)
             ON CONFLICT (profile_id) DO NOTHING",
            params![profile_id, at],
        )?;
    } else {
        conn.execute(
            "DELETE FROM cloud_pause WHERE profile_id = ?1",
            params![profile_id],
        )?;
    }
    Ok(())
}

/// How the space's queue stands, counted: what the title bar says of it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counted {
    /// Waiting or under way.
    pub waiting: usize,
    pub bytes: u64,
    pub failed: usize,
}

/// The space's queue, counted.
pub fn counted(conn: &Connection, profile_id: &str) -> Result<Counted> {
    Ok(conn.query_row(
        "SELECT coalesce(sum(state <> 'failed'), 0),
                coalesce(sum(CASE WHEN state <> 'failed' THEN size ELSE 0 END), 0),
                coalesce(sum(state = 'failed'), 0)
           FROM transfer WHERE profile_id = ?1",
        params![profile_id],
        |row| {
            Ok(Counted {
                waiting: usize::try_from(row.get::<_, i64>(0)?).unwrap_or(0),
                bytes: u64::try_from(row.get::<_, i64>(1)?).unwrap_or(0),
                failed: usize::try_from(row.get::<_, i64>(2)?).unwrap_or(0),
            })
        },
    )?)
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
