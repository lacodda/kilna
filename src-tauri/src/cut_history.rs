//! How a short's stretches stood before (v1.9.3, ADR 0176).
//!
//! Nothing keeps these states: they are read off the log. Every change of the
//! stretches carries what it replaced, so walking them back - inside a unit
//! that is then rolled back - shows each composition as it was. A copy kept
//! beside the log would be a second account of the same thing.

use rusqlite::Connection;
use serde::Serialize;
use serde_json::Value;

use crate::cut::{self, Cut};
use crate::error::{Error, Result};
use crate::operation::Operation;
use crate::undo::Undoable;

/// How many states are shown: far enough back for an evening of trying.
const MOST: usize = 30;

/// The stretches as they stood before a change.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct CutsBefore {
    /// The change they stood so until.
    pub until: Undoable,
    pub cuts: Vec<Cut>,
}

/// The compositions a short had, newest first: each until the change it names.
pub fn of_work(conn: &Connection, work_id: &str) -> Result<Vec<CutsBefore>> {
    let gestures = crate::undo::standing(conn)?;
    let mut states: Vec<CutsBefore> = Vec::new();
    // Rolled back whatever came of it: this is a look, not a change.
    let _ = crate::db::unit::atomically(conn, |conn| -> Result<()> {
        walk(conn, work_id, &gestures, &mut states)?;
        Err(Error::Internal("a look back is rolled back".into()))
    });
    Ok(states)
}

/// Take the changes of the stretches back one gesture at a time, noting how
/// they stood after each. What cannot be walked back ends the line: further on
/// the states would be guesses.
fn walk(
    conn: &Connection,
    work_id: &str,
    gestures: &[Vec<Operation>],
    states: &mut Vec<CutsBefore>,
) -> Result<()> {
    let mut shown = cut::for_work(conn, work_id)?;
    for gesture in gestures {
        if states.len() == MOST {
            break;
        }
        let mut moved = false;
        for entry in gesture {
            moved |= step_back(conn, work_id, entry)?;
        }
        if !moved {
            continue;
        }
        let cuts = cut::for_work(conn, work_id)?;
        if !same(&cuts, &shown) {
            states.push(CutsBefore {
                until: crate::undo::say(conn, gesture)?,
                cuts: cuts.clone(),
            });
            shown = cuts;
        }
    }
    Ok(())
}

/// Take one operation back when it moved the stretches of `work_id`.
fn step_back(conn: &Connection, work_id: &str, entry: &Operation) -> Result<bool> {
    let named = |key: &str| entry.params.get(key).and_then(Value::as_str);
    let of_this = |key: &str| -> Result<bool> {
        let Some(id) = named(key) else {
            return Ok(false);
        };
        Ok(cut::get(conn, id)?.is_some_and(|cut| cut.work_id == work_id))
    };
    let a_cut = named("entity") == Some("cut");
    let about = match entry.kind.as_str() {
        "cut.create" | "cut.update" => of_this("id")?,
        "cut.reorder" => named("workId") == Some(work_id),
        "entity.discard" => a_cut,
        "trash.restore" => a_cut && of_this("entityId")?,
        _ => false,
    };
    if !about {
        return Ok(false);
    }
    let mut ids = crate::undo::Ids::from_seed(&uuid::Uuid::new_v4().to_string());
    crate::undo::reverse(conn, entry, &crate::time::now(), &mut ids)?;
    // A stretch taken off says whose it was only once it is back; another
    // short's does not count as a move of this one.
    if entry.kind == "entity.discard" {
        return of_this("entityId");
    }
    Ok(true)
}

/// Whether two compositions play the same: the same stretches, in one order.
#[allow(clippy::float_cmp)] // Compared as they were written, not as computed.
fn same(one: &[Cut], other: &[Cut]) -> bool {
    one.len() == other.len()
        && one.iter().zip(other).all(|(a, b)| {
            a.source_id == b.source_id
                && a.starts_at == b.starts_at
                && a.ends_at == b.ends_at
                && a.label == b.label
        })
}
