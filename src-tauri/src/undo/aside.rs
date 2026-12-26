//! Taking back one change from the middle (v1.9.3, ADR 0176).
//!
//! Undo walks from the newest. A person who finds on Friday that Tuesday's
//! rename was a mistake has to walk back through three days to reach it. Here
//! one change is taken back where it lies, and what was done since stays.
//!
//! That is safe only while nothing stands on it, and the log says so: a later
//! change stands on this one when it touched the same field, or the thing this
//! one made. Where the log cannot tell the fields apart the answer is that it
//! does: refusing costs a look, and overwriting costs the work.

use std::collections::{BTreeSet, HashSet};

use rusqlite::{Connection, params};
use serde_json::{Map, Value};

use super::{FAR, Log, REDO_PREFIX, UNDO_PREFIX, Undoable, say, stepped_over, stops, take_back};
use crate::error::{Error, Result};
use crate::operation::{self, Operation};

/// How many changes are listed.
const MOST: usize = 200;

/// A change of a work that still stands.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct WorkChange {
    pub change: Undoable,
    /// Whether it can be taken back at all: an entry older than the undo of
    /// its kind cannot, nor a deletion that was purged.
    pub possible: bool,
    /// The later change that stands on it: that one goes back first.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub under: Option<Undoable>,
}

/// The changes of a work that still stand, newest first.
pub fn of_work(conn: &Connection, work_id: &str) -> Result<Vec<WorkChange>> {
    let entries = operation::latest(conn, FAR)?;
    let log = Log::read(&entries);
    let family = family(conn, work_id, &entries)?;

    let mut listed = Vec::new();
    for gesture in log.gestures() {
        if listed.len() == MOST {
            break;
        }
        if !gesture.iter().any(|one| concerns(one, &family)) {
            continue;
        }
        let whole = whole(conn, gesture[0])?;
        listed.push(WorkChange {
            change: say(conn, &whole)?,
            possible: !stops(conn, &whole)?,
            under: match standing_on(&log, &whole) {
                Some(later) => Some(say(conn, &self::whole(conn, later)?)?),
                None => None,
            },
        });
    }
    Ok(listed)
}

/// Take back the change `operation_id` names, and leave what came after.
pub fn undo(conn: &Connection, operation_id: &str) -> Result<Undoable> {
    crate::db::unit::atomically(conn, |conn| {
        let entries = operation::latest(conn, FAR)?;
        let log = Log::read(&entries);
        let entry = entries
            .iter()
            .find(|entry| entry.id == operation_id && log.stands(entry))
            .ok_or_else(|| Error::refused("undo.stale"))?;
        let gesture = whole(conn, entry)?;
        if stops(conn, &gesture)? {
            return Err(Error::refused("undo.nothing"));
        }
        if standing_on(&log, &gesture).is_some() {
            return Err(Error::refused("undo.stoodOn"));
        }
        let said = say(conn, &gesture)?;
        take_back(conn, &gesture)?;
        Ok(said)
    })
}

/// The operation the gesture under way could be taken back by, as it stands so
/// far; none when it did nothing, or a thing there is no way back from. For
/// whoever must know that before the gesture is closed (ADR 0304).
pub fn way_back(conn: &Connection) -> Result<Option<String>> {
    let Some(gesture) = crate::db::unit::gesture_id(conn) else {
        return Ok(None);
    };
    let gesture = operation::of_gesture(conn, &gesture)?;
    if stops(conn, &gesture)? {
        return Ok(None);
    }
    Ok(gesture.first().map(|newest| newest.id.clone()))
}

/// Every operation of the gesture `entry` belongs to, newest first.
fn whole(conn: &Connection, entry: &Operation) -> Result<Vec<Operation>> {
    match entry.gesture_id.as_deref() {
        Some(gesture) => operation::of_gesture(conn, gesture),
        None => Ok(vec![entry.clone()]),
    }
}

/// The newest change made after `gesture` that stands on it.
fn standing_on<'a>(log: &Log<'a>, gesture: &[Operation]) -> Option<&'a Operation> {
    let first = gesture.last()?;
    log.entries
        .iter()
        .take_while(|later| later.id != first.id)
        .filter(|later| !gesture.iter().any(|one| one.id == later.id))
        .filter(|later| !stepped_over(&later.kind) && log.stands(later))
        .find(|later| gesture.iter().any(|one| stands_on(one, later)))
}

/// Whether `later` stands on `earlier`: takes for given what it did.
fn stands_on(earlier: &Operation, later: &Operation) -> bool {
    if let Some(mine) = edits(earlier) {
        if let Some(theirs) = edits(later) {
            return mine.iter().any(|(id, fields)| {
                theirs
                    .iter()
                    .any(|(other, touched)| id == other && meet(earlier, fields, later, touched))
            });
        }
        let ids: HashSet<&str> = mine.iter().map(|(id, _)| id.as_str()).collect();
        // A new order moves its rows and leaves their other fields.
        if later.kind.ends_with(".reorder")
            && !mine.iter().any(|(_, fields)| fields.contains("position"))
        {
            return false;
        }
        return acted_on(later).iter().any(|id| ids.contains(id.as_str()));
    }
    let made = own_ids(earlier);
    if !made.is_empty() {
        let named = mentions(later);
        return named.iter().any(|(_, id)| made.contains(id.as_str()));
    }
    // An order, a batch, a link: whatever names the same rows, and whatever
    // of the same kind of thing was done in the same place.
    let (mine, theirs) = (mentions(earlier), mentions(later));
    let same_area = area(earlier) == area(later)
        || later.params.get("entity").and_then(Value::as_str) == Some(area(earlier));
    mine.iter().any(|(key, id)| {
        theirs
            .iter()
            .any(|(other, named)| id == named && (same_area || !(is_place(key) || is_place(other))))
    })
}

/// The fields of each row an edit changed, when the operation says which.
fn edits(entry: &Operation) -> Option<Vec<(String, BTreeSet<String>)>> {
    let rows = |key: &str, field: &str| {
        let rows = entry.params.get(key)?.as_array()?;
        Some(
            rows.iter()
                .filter_map(|row| row.get("id").and_then(Value::as_str))
                .map(|id| (id.to_owned(), BTreeSet::from([field.to_owned()])))
                .collect(),
        )
    };
    match entry.kind.as_str() {
        "work.setStatusBatch" | "status.resync" => return rows("before", "status"),
        "work.markBatch" => return rows("changes", "marks"),
        "note.retag" => return rows("before", "tags"),
        _ => {}
    }
    let id = entry.params.get("id").and_then(Value::as_str)?;
    let before = entry.params.get("before")?.as_object()?;
    if before.is_empty() || !entry.kind.ends_with(".update") {
        return None;
    }
    Some(vec![(id.to_owned(), fields_of(before))])
}

/// The names of the fields an edit held, the ones of a row's own words one by
/// one: a tempo and a key are two edits.
fn fields_of(before: &Map<String, Value>) -> BTreeSet<String> {
    let mut fields = BTreeSet::new();
    for (key, held) in before {
        match held.as_object() {
            Some(words) if key == "meta" => {
                fields.extend(words.keys().map(|word| format!("meta.{word}")));
            }
            _ => {
                fields.insert(key.clone());
            }
        }
    }
    fields
}

/// Whether two edits of one row touched a field in common. Two kinds of edit
/// that may call one column two names are taken to have.
fn meet(
    one: &Operation,
    fields: &BTreeSet<String>,
    other: &Operation,
    touched: &BTreeSet<String>,
) -> bool {
    const TOLD_APART: [&str; 5] = [
        "work.update",
        "work.setStatusBatch",
        "status.resync",
        "work.markBatch",
        "note.retag",
    ];
    let comparable = one.kind == other.kind
        || (TOLD_APART.contains(&one.kind.as_str()) && TOLD_APART.contains(&other.kind.as_str()))
        || (area(one) == "note" && area(other) == "note");
    !comparable || !fields.is_disjoint(touched)
}

/// The rows an operation made, buried or attached: what is there, or is not,
/// because of it.
fn own_ids(entry: &Operation) -> HashSet<&str> {
    let named = |key: &str| entry.params.get(key).and_then(Value::as_str);
    let kind = entry.kind.as_str();
    let keys: &[&str] = if super::makes(kind) || kind.ends_with(".create") {
        &["id"]
    } else {
        match kind {
            "entity.discard" | "trash.restore" => &["id", "entityId"],
            "asset.attach" | "scene.attachFrame" | "style.attachReference" => &["assetId"],
            "note.promote" => &["workId"],
            _ => &[],
        }
    };
    keys.iter().filter_map(|key| named(key)).collect()
}

/// The rows an operation acted on, leaving out the ones it only stood in: a
/// version written for a work does not change the work's title.
fn acted_on(entry: &Operation) -> Vec<String> {
    let own = own_ids(entry);
    if !own.is_empty() {
        return own.into_iter().map(str::to_owned).collect();
    }
    mentions(entry)
        .into_iter()
        .filter(|(key, _)| !is_place(key))
        .map(|(_, id)| id)
        .collect()
}

/// Whether a parameter names where a thing stands rather than the thing.
fn is_place(key: &str) -> bool {
    matches!(
        key,
        "workId"
            | "work_id"
            | "noteId"
            | "note_id"
            | "sceneId"
            | "scene_id"
            | "sourceId"
            | "source_id"
            | "collectionId"
            | "collection_id"
            | "playlistId"
            | "playlist_id"
            | "shelfId"
            | "termId"
    )
}

fn area(entry: &Operation) -> &str {
    entry.kind.split('.').next().unwrap_or_default()
}

/// Every id an operation names, with the parameter it stands under.
fn mentions(entry: &Operation) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for (key, value) in &entry.params {
        // The space it was done in is under everything.
        if key != "profile" {
            gather(key, value, &mut found);
        }
    }
    found
}

fn gather(key: &str, value: &Value, found: &mut Vec<(String, String)>) {
    match value {
        Value::String(said) if is_id(said) => found.push((key.to_owned(), said.clone())),
        Value::Array(many) => many.iter().for_each(|one| gather(key, one, found)),
        Value::Object(fields) => fields
            .iter()
            .filter(|(key, _)| *key != "profile_id" && *key != "profileId")
            .for_each(|(key, one)| gather(key, one, found)),
        _ => {}
    }
}

fn is_id(said: &str) -> bool {
    said.len() == 36 && uuid::Uuid::parse_str(said).is_ok()
}

/// A work and what hangs on it: the rows there now, and the ones the log made
/// under them that are gone.
fn family(conn: &Connection, work_id: &str, entries: &[Operation]) -> Result<HashSet<String>> {
    const HANGS_ON_IT: [&str; 12] = [
        "work_version",
        "work_score",
        "release",
        "scene",
        "cut",
        "asset",
        "note",
        "comment",
        "cover_idea",
        "trial",
        "board_card",
        "margin_note",
    ];
    let mut family = HashSet::from([work_id.to_owned()]);
    for table in HANGS_ON_IT {
        let mut rows = conn.prepare(&format!("SELECT id FROM {table} WHERE work_id = ?1"))?;
        for id in rows.query_map(params![work_id], |row| row.get::<_, String>(0))? {
            family.insert(id?);
        }
    }
    for entry in entries.iter().rev() {
        if concerns(entry, &family) {
            family.extend(own_ids(entry).into_iter().map(str::to_owned));
        }
    }
    Ok(family)
}

/// Whether an operation was about the work or what hangs on it. One that only
/// took from it is not: a stretch cut out of a video is the short's.
fn concerns(entry: &Operation, family: &HashSet<String>) -> bool {
    !entry.kind.starts_with(UNDO_PREFIX)
        && !entry.kind.starts_with(REDO_PREFIX)
        && mentions(entry)
            .iter()
            .any(|(key, id)| key != "source_id" && key != "sourceId" && family.contains(id))
}
