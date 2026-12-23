//! A queue no file can leave (v0.261, ADR 0156).
//!
//! Some failures are not a file's. With the plugin missing, turned off or
//! unusable, its account signed out, the cloud full, or no place named,
//! every file in the queue would meet the same failure, one after another.
//! Before v0.261 each was marked failed: a space that sends its new files
//! by itself filled its queue with a hundred failures the person then had
//! to ask again one by one, after fixing the one thing that was wrong.
//!
//! Now a failure of the carrier stalls the queue instead. The transfer goes
//! back to wait, nothing is marked failed, the title bar says why, and the
//! runner tries again by itself after [`RETRY`] or at once on the person's
//! word. The stall is this machine's and this run's: kept in memory, by
//! space, and forgotten on restart, when the runner simply tries again.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::error::{Error, Reason};

/// How long a stalled queue rests before it tries one transfer again: a
/// plugin put beside kilna, or a cloud with room again, is found then.
pub const RETRY: Duration = Duration::from_secs(5 * 60);

/// The refusals no file of the queue could pass: they say the carrier is
/// missing or cannot work, not that one file cannot go.
const THE_CARRIERS: [&str; 9] = [
    "plugin.notInstalled",
    "plugin.turnedOff",
    "plugin.unusable",
    "plugin.spawnFailed",
    "plugin.signedOut",
    "plugin.quotaSpent",
    "plugin.unreachable",
    "cloud.noPlace",
    "folder.noRoot",
];

/// Whether `error` is the carrier's failure rather than the file's.
pub fn the_carriers(error: &Error) -> bool {
    error
        .refusal()
        .is_some_and(|refusal| THE_CARRIERS.contains(&refusal.code))
}

/// A stalled queue: the space it is in, why, and since when.
#[derive(Debug, Clone)]
pub struct Stall {
    pub space: PathBuf,
    pub reason: Reason,
    pub since: Instant,
}

impl Stall {
    /// Whether the queue of `space` still rests at `now`.
    pub fn holds(&self, space: &Path, now: Instant) -> bool {
        self.space == space && now.saturating_duration_since(self.since) < RETRY
    }
}

static STALLED: Mutex<Option<Stall>> = Mutex::new(None);

/// Stall the queue of `space` for `error`.
pub fn stall(space: &Path, error: &Error) {
    if let Ok(mut stalled) = STALLED.lock() {
        *stalled = Some(Stall {
            space: space.to_path_buf(),
            reason: error.reason(),
            since: Instant::now(),
        });
    }
}

/// Whether the queue of `space` rests now, stalled.
pub fn holds(space: &Path) -> bool {
    STALLED.lock().is_ok_and(|stalled| {
        stalled
            .as_ref()
            .is_some_and(|stall| stall.holds(space, Instant::now()))
    })
}

/// Why the queue of `space` stalled, while it is: said until a transfer
/// goes or the stall is lifted, through the rests between tries.
pub fn reason(space: &Path) -> Option<Reason> {
    STALLED.lock().ok().and_then(|stalled| {
        stalled
            .as_ref()
            .filter(|stall| stall.space == space)
            .map(|stall| stall.reason.clone())
    })
}

/// Lift the stall: a transfer went, or the person asked to try now.
pub fn lift() {
    if let Ok(mut stalled) = STALLED.lock() {
        *stalled = None;
    }
}
