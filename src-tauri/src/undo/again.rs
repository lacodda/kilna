//! Doing again what an undo took back (v1.9.3, ADR 0176).
//!
//! The log is the whole of the memory, as it is for undo. What may be done
//! again is the newest undo with nothing done since: a new change starts a new
//! line, and an undo from before it is not offered any more.
//!
//! What a creation made was thrown into the trash by its undo, so it is done
//! again by coming back out, with everything that hung on it. The rest is the
//! operation itself, played as a replay plays it.

use rusqlite::Connection;
use serde_json::Value;

use super::{Ids, REACH, REDO_PREFIX, UNDO_PREFIX, Undoable, named_in, settle, stepped_over};
use crate::error::{Error, Result};
use crate::minted::Minted;
use crate::operation::{self, Intent, Operation};

/// Kinds an undo takes back and nothing here can do a second time: what they
/// did lies with files, and the log does not carry how.
const ONCE: &[&str] = &["media.move", "note.promote"];

/// Whether this kind can be done again once it was taken back.
pub fn repeatable(kind: &str) -> bool {
    super::reversible(kind)
        && !ONCE.contains(&kind)
        && (buries(kind) || !crate::replay::PAST_THE_LOG.contains(&kind))
}

/// Whether taking this kind back throws what it made into the trash.
fn buries(kind: &str) -> bool {
    super::makes(kind)
        || matches!(
            kind,
            "asset.attach" | "scene.attachFrame" | "style.attachReference" | "trash.restore"
        )
}

/// What doing again would do now, if there is anything.
pub fn offer(conn: &Connection) -> Result<Option<Undoable>> {
    let undos = last_undone(conn)?;
    let mut taken = Vec::with_capacity(undos.len());
    for undo in &undos {
        let original = original_of(conn, undo)?;
        if !repeatable(&original.kind) || !still_buried(conn, undo, &original)? {
            return Ok(None);
        }
        taken.push(original);
    }
    // Said as the undo said it: by the newest operation of the gesture, which
    // is the first an undo takes back and the last line here.
    taken.reverse();
    if taken.is_empty() {
        return Ok(None);
    }
    super::say(conn, &taken).map(Some)
}

/// Do it again, and record having done so.
pub fn again(conn: &Connection, operation_id: &str) -> Result<Undoable> {
    crate::db::unit::atomically(conn, |conn| {
        let offer = offer(conn)?.ok_or_else(|| Error::refused("undo.nothing"))?;
        if offer.operation_id != operation_id {
            return Err(Error::refused("undo.stale"));
        }
        let at = crate::time::now();
        // Oldest first, as it was done the first time.
        for undo in last_undone(conn)? {
            let original = original_of(conn, &undo)?;
            repeat(conn, &original, &undo, &at)?;
            let mut logged = Intent::new(format!("{REDO_PREFIX}{}", original.kind))
                .param("operation", original.id.clone())
                .param("undo", undo.id.clone())
                .param("at", at.clone());
            if let Some(profile) = original.params.get("profile") {
                logged = logged.param("profile", profile.clone());
            }
            if let Some(profile_id) = original.profile_id.as_deref() {
                logged = logged.in_profile(profile_id);
            }
            operation::record(conn, logged)?;
            settle(conn, &original, &at)?;
        }
        Ok(offer)
    })
}

/// Do one operation again, after `undo` took it back. The replay comes through
/// here too, with the same undo and the same moment.
pub(crate) fn repeat(
    conn: &Connection,
    original: &Operation,
    undo: &Operation,
    at: &str,
) -> Result<()> {
    if buries(&original.kind) {
        let entry = entry_of(undo)?;
        // A file a replay never made again was never buried by it either.
        if crate::trash::entry_exists(conn, &entry)? {
            crate::trash::restore(conn, &entry)?;
        }
        return Ok(());
    }
    if original.kind == "entity.discard" {
        // Under the entry it had: an undo of it looks for that one.
        let entity = crate::trash::Entity::parse(&super::required(&original.params, "entity")?)?;
        let id = super::required(&original.params, "entityId")?;
        let entry = super::required(&original.params, "id")?;
        if entity != crate::trash::Entity::File || crate::asset::get(conn, &id)?.is_some() {
            crate::trash::discard_minted(conn, entity, &id, Minted::of(entry, at.to_owned()))?;
        }
        return Ok(());
    }
    // An edit happens now. A row that is made again keeps the moment it was
    // made at first.
    let mut played = original.clone();
    if played.params.contains_key("before") && played.params.contains_key("at") {
        played.params.insert("at".into(), at.into());
    }
    if crate::replay::apply(conn, &played)? {
        Ok(())
    } else {
        Err(Error::Internal(format!(
            "`{}` says it can be done again and the replay does not know it",
            original.kind
        )))
    }
}

/// The trash entry an undo made of what it threw away.
fn entry_of(undo: &Operation) -> Result<String> {
    Ok(Ids::from_seed(&super::required(&undo.params, "id")?).next())
}

/// Whether what an undo threw away is in the trash still.
fn still_buried(conn: &Connection, undo: &Operation, original: &Operation) -> Result<bool> {
    if !buries(&original.kind) {
        return Ok(true);
    }
    crate::trash::entry_exists(conn, &entry_of(undo)?)
}

fn original_of(conn: &Connection, undo: &Operation) -> Result<Operation> {
    let id = super::required(&undo.params, "operation")?;
    operation::by_id(conn, &id)?.ok_or_else(|| Error::not_found("operation", id))
}

/// The lines of the newest undo with nothing done since, in the order the
/// gesture it took back was done. Empty when a change came after it.
fn last_undone(conn: &Connection) -> Result<Vec<Operation>> {
    let log = operation::latest(conn, REACH)?;
    let mut redone = std::collections::HashSet::new();
    for entry in &log {
        if entry.kind.starts_with(REDO_PREFIX) {
            redone.extend(entry.params.get("undo").and_then(Value::as_str));
        } else if entry.kind.starts_with(UNDO_PREFIX) {
            // One whose line names nothing is no undo this build wrote.
            if redone.contains(entry.id.as_str()) || named_in(entry).is_none() {
                continue;
            }
            // Written newest first; `latest` reads that backwards, and that
            // is the order it is done again in.
            return Ok(match entry.gesture_id.as_deref() {
                Some(gesture) => operation::of_gesture(conn, gesture)?
                    .into_iter()
                    .filter(|one| one.kind.starts_with(UNDO_PREFIX))
                    .collect(),
                None => vec![entry.clone()],
            });
        } else if !stepped_over(&entry.kind) {
            return Ok(Vec::new());
        }
    }
    Ok(Vec::new())
}
