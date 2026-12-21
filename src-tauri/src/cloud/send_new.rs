//! New files sent to the cloud by themselves (v0.261, ADR 0156).
//!
//! With the space's `send_new` on, every file under the media folder the
//! cloud does not hold as it stands is asked up, while the window is open:
//! once the space is opened, a little after kilna brings a file in, and
//! every few hours for what came by other ways. Nothing is freed on the
//! disk by it: that is the rules' to do.
//!
//! A file still being written is left for the next look: one written in
//! the last [`QUIET`], or one whose name a download or an editor gives a
//! file it has not finished. One the queue holds already, in any state, is
//! not asked again: a failed transfer waits for the person's word, not for
//! the next look to try it once more.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, params};

use super::queue::{self, Direction};
use super::{Standing, place_of, record};
use crate::error::Result;
use crate::file_index::Stand;

/// How long a file must have lain unwritten before it is sent: a render or
/// a download still writing it is left for the next look.
pub const QUIET: Duration = Duration::from_secs(120);

/// What downloads and editors name a file they have not finished.
const UNFINISHED: [&str; 9] = [
    ".part",
    ".partial",
    ".crdownload",
    ".download",
    ".opdownload",
    ".tmp",
    ".temp",
    ".!ut",
    ".kilna-part",
];

/// Whether `name` is one a file is given while it is being written: a
/// browser's download, an editor's own copy, a temporary file.
pub fn unfinished(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.starts_with("~$")
        || lower.starts_with(".~")
        || lower.ends_with('~')
        || UNFINISHED.iter().any(|ending| lower.ends_with(ending))
}

/// Whether a file of this stand was written within [`QUIET`] of `now`.
pub fn fresh(stand: Stand, now: SystemTime) -> bool {
    let Ok(now) = now.duration_since(UNIX_EPOCH) else {
        return false;
    };
    let now = i64::try_from(now.as_nanos()).unwrap_or(i64::MAX);
    let quiet = i64::try_from(QUIET.as_nanos()).unwrap_or(i64::MAX);
    now.saturating_sub(stand.modified) < quiet
}

/// What one look asked for, and what it left for the next.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Asked {
    pub count: usize,
    pub bytes: u64,
    /// Files left because they were written a moment ago.
    pub fresh: usize,
}

/// Ask up every file of `files` the cloud does not hold as it stands, of
/// the space `profile_id` whose media folder is `root` and cloud folder
/// `folder`. `checked` says whether a file written a moment ago is left:
/// one kilna brought in itself is whole when it is named.
#[allow(clippy::too_many_arguments)]
pub fn ask(
    conn: &Connection,
    profile_id: &str,
    root: &Path,
    folder: &str,
    files: &[(PathBuf, Stand)],
    checked: bool,
    now: SystemTime,
    at: &str,
) -> Result<Asked> {
    let mut asked = Asked::default();
    let language = crate::naming::window_language();
    for (path, stand) in files {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy())
            .unwrap_or_default();
        if unfinished(&name) {
            continue;
        }
        if checked && fresh(*stand, now) {
            asked.fresh += 1;
            continue;
        }
        let Some(placed) = place_of(root, folder, path) else {
            continue;
        };
        let known = record::get(conn, profile_id, &placed.key)?;
        if record::standing(known.as_ref(), Some(*stand)) == Some(Standing::Up)
            || queued(conn, profile_id, &placed.written)?
        {
            continue;
        }
        queue::ask(
            conn,
            profile_id,
            &placed.written,
            Direction::Up,
            false,
            stand.size,
            language.as_deref(),
            at,
        )?;
        asked.count += 1;
        asked.bytes += stand.size;
    }
    Ok(asked)
}

/// Whether the queue holds a transfer of the file at `written` already,
/// whichever way and in whatever state.
fn queued(conn: &Connection, profile_id: &str, written: &str) -> Result<bool> {
    Ok(conn
        .prepare_cached(
            "SELECT 1 FROM transfer
              WHERE profile_id = ?1 AND (written = ?2 OR moved_from = ?2) LIMIT 1",
        )?
        .exists(params![profile_id, written])?)
}

/// The files kilna brought in since the last look, and when the last came.
static BROUGHT: Mutex<(Vec<PathBuf>, Option<std::time::Instant>)> = Mutex::new((Vec::new(), None));

/// A file kilna has just brought into the space: looked at a little after
/// the last of a batch comes, rather than at the next round. Cheap, and safe
/// inside a unit of work - only a name is kept.
pub fn brought(path: &Path) {
    if let Ok(mut brought) = BROUGHT.lock() {
        brought.0.push(path.to_path_buf());
        brought.1 = Some(std::time::Instant::now());
    }
    queue::call_runner();
}

/// The files brought in, once `settle` has passed since the last of them:
/// taken, so each is looked at once.
pub fn take_brought(settle: Duration) -> Vec<PathBuf> {
    let Ok(mut brought) = BROUGHT.lock() else {
        return Vec::new();
    };
    match brought.1 {
        Some(last) if last.elapsed() >= settle => {
            brought.1 = None;
            std::mem::take(&mut brought.0)
        }
        _ => Vec::new(),
    }
}
