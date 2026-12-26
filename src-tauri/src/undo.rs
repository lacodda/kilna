//! Taking back the last thing you did.
//!
//! An operation says what was asked for; undoing it means asking for the
//! opposite. That is only possible because the log carries what a field held
//! *before* the change as well as after — see ADR 0014 and the `before` param
//! on every editing operation. Without it an edit could only be undone by
//! replaying the whole history, which on a real catalogue costs seconds per
//! keystroke.
//!
//! Two rules shape the rest:
//!
//! * **It walks back one gesture at a time, newest first** (v0.232). What an
//!   undo took back is stepped over, so a second press takes back the thing
//!   before it - until v0.232 the newest line of the log was the only one
//!   looked at, and it was the undo itself. Nothing is ever taken back from
//!   under later work: a gesture that cannot be reversed stops the walk, and
//!   is named, rather than being stepped over to what it stands on.
//! * **An undo is itself an operation.** It is recorded like any other change,
//!   so the log stays a complete account of how the database got here. What it
//!   is not is undoable in turn: pressing undo twice takes back the two things
//!   before it, not its own effect. Putting a thing back from the trash is the
//!   same act by another door: the deletion it answers is stepped over too.

use std::collections::{HashMap, HashSet};

use rusqlite::Connection;
use serde_json::{Map, Value};

use crate::error::{Error, Result};
use crate::operation::{self, Intent, Operation};

pub mod again;
pub mod aside;

/// What undoing the last operation would take back, in words a person reads.
///
/// Built from the operation's own params rather than from the journal: the
/// journal entry is a sentence about what happened, and this has to name what
/// *unhappening* it would mean. They usually agree; when they do not, the
/// journal is the one that can be reworded.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct Undoable {
    /// The operation that would be taken back.
    pub operation_id: String,
    /// The i18n key naming it, e.g. `undo.work.update` - or, for a gesture
    /// that named itself, `undo.gesture.keepProposal` (v0.230).
    pub action: String,
    /// Values the sentence interpolates — usually the title of the thing.
    pub params: Map<String, Value>,
    /// How many more operations of the same gesture go back with it: a
    /// package kept is a work, its versions and its board, and one undo
    /// takes them all (v0.114).
    pub also: usize,
    /// Whether `action` names the whole gesture rather than its newest
    /// operation (v0.230): then the sentence already says what went, and
    /// "and N more" would count the parts of one thing.
    pub whole: bool,
    /// When it was done. What a window has just written is offered back where
    /// it was written; an older change is not mistaken for it (v1.9.1).
    pub at: String,
}

/// How many lines of the log the walk reads. A person steps back a handful of
/// times; this is far past that, and keeps a keystroke from reading years.
const REACH: i64 = 400;

/// And how many a look at one work's past reads: months, once, on a press.
const FAR: i64 = 4000;

/// What pressing undo meets.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct UndoOffer {
    /// What would be taken back; none when nothing is left, or when the walk
    /// is stopped.
    pub undoable: Option<Undoable>,
    /// The gesture that stops the walk: it cannot be taken back, and what came
    /// before it stays under it. Named, so "nothing to undo" is never said of
    /// a workspace that has just been changed (v0.232).
    pub stopped_by: Option<Undoable>,
}

/// The last gesture that can be taken back, if there is one.
pub fn last(conn: &Connection) -> Result<Option<Undoable>> {
    Ok(offer(conn)?.undoable)
}

/// What pressing undo would do now.
///
/// Reads the log rather than a stack in memory, so a second window — or a
/// command run while the panel was open — cannot leave the offer pointing at
/// something that is no longer last.
pub fn offer(conn: &Connection) -> Result<UndoOffer> {
    let gesture = last_standing(conn)?;
    if gesture.is_empty() {
        return Ok(UndoOffer {
            undoable: None,
            stopped_by: None,
        });
    }

    // Nor is one that cannot be taken back stepped over: what came before it
    // has this standing on top.
    let stops = stops(conn, &gesture)?;
    let said = say(conn, &gesture)?;
    Ok(if stops {
        UndoOffer {
            undoable: None,
            stopped_by: Some(said),
        }
    } else {
        UndoOffer {
            undoable: Some(said),
            stopped_by: None,
        }
    })
}

/// Whether a gesture cannot be taken back.
///
/// It goes whole or not at all (v0.114): one operation of it that cannot be
/// reversed withdraws the offer, rather than leaving half of what was asked
/// for standing.
fn stops(conn: &Connection, gesture: &[Operation]) -> Result<bool> {
    for one in gesture.iter().filter(|one| !stepped_over(&one.kind)) {
        if !reversible(&one.kind) || !carries_before(one) || !still_buried(conn, one)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// A gesture as a person is told of it. `gesture` is newest first, not empty.
pub(crate) fn say(conn: &Connection, gesture: &[Operation]) -> Result<Undoable> {
    let entry = &gesture[0];
    // A gesture that named itself is said by its name: keeping a package is
    // "keeping the assistant's proposal", not the last scene it added.
    let named = match entry.gesture_id.as_deref() {
        Some(gesture_id) => crate::db::unit::name_of(conn, gesture_id)?,
        None => None,
    };
    let (action, params, whole) = match named {
        // A name that is an operation's kind - `file.moveAll` - is a gesture
        // whose whole that operation already says; its sentence is the
        // kind's.
        Some((name, params)) if name.contains('.') => (format!("undo.{name}"), params, true),
        Some((name, params)) => (format!("undo.gesture.{name}"), params, true),
        None => (
            format!("undo.{}", entry.kind),
            describing(conn, entry),
            false,
        ),
    };
    Ok(Undoable {
        operation_id: entry.id.clone(),
        action,
        params,
        also: gesture.len() - 1,
        whole,
        at: entry.recorded_at.clone(),
    })
}

/// The operations of the newest gesture still standing, newest first.
fn last_standing(conn: &Connection) -> Result<Vec<Operation>> {
    let entries = operation::latest(conn, REACH)?;
    let log = Log::read(&entries);
    let newest = entries
        .iter()
        .find(|entry| !stepped_over(&entry.kind) && log.stands(entry));
    match newest {
        None => Ok(Vec::new()),
        Some(entry) => match entry.gesture_id.as_deref() {
            Some(gesture_id) => operation::of_gesture(conn, gesture_id),
            None => Ok(vec![entry.clone()]),
        },
    }
}

/// The gestures nothing has taken back, newest first, as far back as a work's
/// own past is read.
pub(crate) fn standing(conn: &Connection) -> Result<Vec<Vec<Operation>>> {
    let entries = operation::latest(conn, FAR)?;
    let gestures = Log::read(&entries).gestures();
    Ok(gestures
        .into_iter()
        .map(|gesture| gesture.into_iter().cloned().collect())
        .collect())
}

/// The newest lines of the log, and which of them nothing has taken back.
///
/// Standing means no undo names one of the gesture's operations - or it was
/// done again since - and what it deleted has not come back from the trash. A
/// gesture is judged whole: an undo writes no line for a step that had already
/// gone with another, so one operation taken back says they all were.
struct Log<'a> {
    /// Newest first.
    entries: &'a [Operation],
    undone: HashSet<&'a str>,
    restored: HashSet<&'a str>,
    /// The gestures of the two above.
    gone: HashSet<&'a str>,
}

impl<'a> Log<'a> {
    fn read(entries: &'a [Operation]) -> Self {
        // An operation is taken back, done again, taken back: the newest line
        // that names it says how it stands.
        let mut said: HashMap<&str, bool> = HashMap::new();
        let mut restored: HashSet<&str> = HashSet::new();
        for entry in entries {
            if let Some(operation) = named_in(entry) {
                said.entry(operation)
                    .or_insert_with(|| entry.kind.starts_with(UNDO_PREFIX));
            } else if entry.kind == RESTORE {
                restored.extend(entry.params.get("id").and_then(Value::as_str));
            }
        }
        let undone: HashSet<&str> = said
            .into_iter()
            .filter_map(|(operation, taken)| taken.then_some(operation))
            .collect();
        let gone = entries
            .iter()
            .filter(|entry| undone.contains(entry.id.as_str()) || came_back(entry, &restored))
            .filter_map(|entry| entry.gesture_id.as_deref())
            .collect();
        Self {
            entries,
            undone,
            restored,
            gone,
        }
    }

    fn stands(&self, entry: &Operation) -> bool {
        !entry.kind.starts_with(UNDO_PREFIX)
            && !entry.kind.starts_with(REDO_PREFIX)
            && !self.undone.contains(entry.id.as_str())
            && !came_back(entry, &self.restored)
            && !entry
                .gesture_id
                .as_deref()
                .is_some_and(|gesture| self.gone.contains(gesture))
            && !(entry.kind == RESTORE && answers_the_log(entry, self.entries))
    }

    /// The gestures that stand, newest first, each with its lines in reach.
    /// What the walk steps over is no gesture of a person's.
    fn gestures(&self) -> Vec<Vec<&'a Operation>> {
        let mut gestures: Vec<Vec<&Operation>> = Vec::new();
        let mut places: HashMap<&str, usize> = HashMap::new();
        for entry in self.entries {
            if stepped_over(&entry.kind) || !self.stands(entry) {
                continue;
            }
            let place = entry
                .gesture_id
                .as_deref()
                .and_then(|gesture| places.get(gesture));
            if let Some(place) = place {
                gestures[*place].push(entry);
            } else {
                if let Some(gesture) = entry.gesture_id.as_deref() {
                    places.insert(gesture, gestures.len());
                }
                gestures.push(vec![entry]);
            }
        }
        gestures
    }
}

/// The operation an undo took back, or a redo did again.
fn named_in(entry: &Operation) -> Option<&str> {
    let answers = entry.kind.starts_with(UNDO_PREFIX) || entry.kind.starts_with(REDO_PREFIX);
    let named = entry.params.get("operation").and_then(Value::as_str);
    named.filter(|_| answers)
}

/// The trash entries a deletion made, by the ids its operation carries.
fn buried(entry: &Operation) -> Vec<&str> {
    match entry.kind.as_str() {
        "entity.discard" => entry
            .params
            .get("id")
            .and_then(Value::as_str)
            .into_iter()
            .collect(),
        "work.discardBatch" => entry
            .params
            .get("entryIds")
            .and_then(Value::as_array)
            .map(|ids| ids.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// Whether everything this operation deleted has been put back since.
fn came_back(entry: &Operation, restored: &HashSet<&str>) -> bool {
    let entries = buried(entry);
    !entries.is_empty() && entries.iter().all(|id| restored.contains(id))
}

/// Whether a restore answers a deletion the walk can still see: the two cancel
/// out, and neither is a step back. One that brings back something deleted
/// long ago stands on its own.
fn answers_the_log(restore: &Operation, log: &[Operation]) -> bool {
    let Some(id) = restore.params.get("id").and_then(Value::as_str) else {
        return false;
    };
    log.iter().any(|entry| buried(entry).contains(&id))
}

/// The ids a reversal mints - a trash entry for what it buries - drawn from
/// one seed in the order they are asked for.
///
/// The seed is recorded with the undo, so a replay buries the same rows under
/// the same entries, and a restore logged later still finds the one it names
/// (ADR 0014).
pub struct Ids {
    seed: uuid::Uuid,
    drawn: u32,
}

impl Ids {
    pub fn from_seed(seed: &str) -> Self {
        Self {
            // A seed that is no uuid is still a seed: hashed into one.
            seed: uuid::Uuid::parse_str(seed).unwrap_or_else(|_| {
                uuid::Uuid::new_v5(&uuid::Uuid::NAMESPACE_OID, seed.as_bytes())
            }),
            drawn: 0,
        }
    }

    fn next(&mut self) -> String {
        self.drawn += 1;
        uuid::Uuid::new_v5(&self.seed, self.drawn.to_string().as_bytes()).to_string()
    }
}

/// Operations recorded by an undo carry this prefix, so they can be told apart
/// from the ones a person asked for directly.
pub const UNDO_PREFIX: &str = "undo.";

/// And what an undo took back and was then done again carries this one
/// (v1.9.3).
pub const REDO_PREFIX: &str = "redo.";

/// A thing put back from the trash.
const RESTORE: &str = "trash.restore";

/// Whether this kind of operation can be taken back at all.
///
/// Said out loud, and tested, rather than left to whatever the match below
/// happens to cover: a person pressing undo deserves to know the answer before
/// they press, and the offer is only shown for kinds named here.
///
/// Creating a style brick is taken back like every other creation - into the
/// trash - since v0.76.1, when the trash learned to hold bricks. Before that it
/// was the one creation undone by deleting the row outright.
pub fn reversible(kind: &str) -> bool {
    matches!(
        kind,
        "work.create"
            | "work.clone"
            | "work.bring"
            | "work.update"
            | "work.number"
            | "work.markBatch"
            | "work.setStatusBatch"
            | "work.discardBatch"
            | "work.pinTier"
            | "work.unpinStatus"
            | "work.unpinTier"
            | "note.create"
            | "note.update"
            | "note.promote"
            | "note.retag"
            | "comment.create"
            | "comment.update"
            | "style.update"
            | "profile.update"
            | "profile.rebase"
            | "profile.renew"
            | "version.create"
            | "version.edit"
            | "version.setMain"
            | "collection.create"
            | "collection.update"
            | "collection.setContents"
            | "collection.add"
            | "release.create"
            | "release.update"
            | "release.markReleased"
            | "release.markReleasedBatch"
            | "release.unmarkReleased"
            | "release.schedule"
            | "release.unschedule"
            | "release.unscheduleBatch"
            | "release.setSlotPin"
            | "score.create"
            | "finding.dismiss"
            | "finding.restore"
            | "phrase.setAside"
            | "phrase.bringBack"
            | "phrase.dnaOut"
            | "phrase.dnaBack"
            | "entity.discard"
            | "trash.restore"
            | "link.create"
            | "link.delete"
            | "style.create"
            | "style.describe"
            | "scene.create"
            | "scene.update"
            | "scene.time"
            | "scene.renumber"
            | "scene.frame"
            | "scene.attachNote"
            | "scene.detachNote"
            | "scene.selectFrame"
            | "scene.clearFrame"
            | "scene.reorderFrames"
            | "cut.create"
            | "cut.update"
            | "cut.reorder"
            | "fact.create"
            | "fact.update"
            | "fact.reorder"
            | "fact.settle"
            | "canonLink.create"
            | "canonLink.update"
            | "canonLink.delete"
            | "asset.setRole"
            | "asset.chooseCover"
            | "asset.rename"
            | "asset.moveToFolder"
            | "asset.relink"
            | "file.rename"
            | "file.renameAll"
            | "file.renameChosen"
            | "file.moveAll"
            | "asset.markCandidates"
            | "media.move"
            | "file.merge"
            | "term.create"
            | "term.update"
            | "term.link"
            | "term.unlink"
            | "playlist.create"
            | "playlist.update"
            | "playlist.move"
            | "playlist.add"
            | "playlist.remove"
            | "playlist.moveItem"
            | "playlist.arrange"
            | "shelf.create"
            | "shelf.rename"
            | "shelf.move"
            | "shelf.add"
            | "shelf.remove"
            | "group.create"
            | "group.rename"
            | "group.move"
            | "group.add"
            | "group.remove"
            | "repeat.keep"
            | "repeat.unkeep"
            | "gathered.dismiss"
            | "gathered.restore"
            | "idea.create"
            | "idea.update"
            | "trial.create"
            | "trial.update"
            | "card.create"
            | "card.update"
            | "card.arrange"
            | "timeOff.create"
            | "timeOff.update"
            | "timeOff.delete"
            | "mixtape.create"
            | "mixtape.update"
            | "mixtape.delete"
            | "pairing.answer"
            | "marginNote.create"
            | "marginNote.update"
            | "marginNote.delete"
            | "workPlan.create"
            | "workPlan.update"
            | "workPlan.delete"
            | "take.dismiss"
            | "take.keep"
            | "asset.attach"
            | "scene.attachFrame"
            | "style.attachReference"
            | "status.resync"
            | "focusNote.create"
            | "focusNote.update"
            | "focusNote.reorder"
            | "release.pinRange"
            | "layout.apply"
            | "layout.shift"
    )
}

/// Whether the walk steps over this kind (ADR 0175): it cannot be taken back,
/// and nothing done before it stands on it. A plugin's offer is nobody's
/// gesture and hangs on its work alone; what a purge let go of was in the
/// trash already. Stopping at them closed the undo of a day's work.
pub fn stepped_over(kind: &str) -> bool {
    matches!(kind, "take.offer" | "trash.purge" | "trash.empty")
}

/// Whether a deletion can still come back: what a purge let go of cannot, and
/// the walk stops there, by name.
fn still_buried(conn: &Connection, entry: &Operation) -> Result<bool> {
    if entry.kind != "entity.discard" {
        return Ok(true);
    }
    for id in buried(entry) {
        if !crate::trash::entry_exists(conn, id)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Whether an operation carries what its undo puts back. Letting a status or
/// a tier go is taken back since v0.185, when it began to record what it let
/// go of; one logged before cannot be.
fn carries_before(entry: &Operation) -> bool {
    match entry.kind.as_str() {
        "work.unpinStatus" => entry.params.contains_key("beforeStatus"),
        "work.unpinTier" => entry.params.contains_key("beforeTier"),
        // The file that arrived, the statuses replaced, the files a take
        // brought and the order lines stood in, since v1.9.2.
        "asset.attach" | "scene.attachFrame" | "style.attachReference" => {
            entry.params.contains_key("assetId")
        }
        "take.keep" => entry.params.contains_key("files"),
        "status.resync" | "focusNote.reorder" => entry.params.contains_key("before"),
        // What came back from the trash, since v0.239.
        "trash.restore" => entry.params.contains_key("entityId"),
        // The day a release held, and the statuses a batch moved, since
        // v0.232.
        "work.setStatusBatch"
        | "release.schedule"
        | "release.unschedule"
        | "release.unscheduleBatch"
        | "release.setSlotPin"
        | "release.unmarkReleased" => entry.params.contains_key("before"),
        _ => true,
    }
}

/// Values the sentence about this operation interpolates.
///
/// `name` is what the operation was about, as it is called now (v0.232):
/// "Taken back: an edit" left a person to find out which of their works had
/// just changed. Empty when it is about nothing with a name, or about a thing
/// that is gone; the sentence stands without it.
fn describing(conn: &Connection, entry: &Operation) -> Map<String, Value> {
    let mut params = Map::new();
    for key in ["title", "entity"] {
        if let Some(value) = entry.params.get(key) {
            params.insert(key.to_owned(), value.clone());
        }
    }
    params.insert("name".to_owned(), name_of(conn, entry).into());
    params
}

/// The work an operation was about, by its title now, or an empty string.
///
/// A name that cannot be read is no reason to refuse the undo.
fn name_of(conn: &Connection, entry: &Operation) -> String {
    let named = |key: &str| entry.params.get(key).and_then(Value::as_str);
    // A deletion names what it took: nothing is left to ask.
    if let Some(name) = named("name") {
        return name.to_owned();
    }
    let domain = entry.kind.split('.').next().unwrap_or_default();
    let work_id = match domain {
        "work" => named("id").map(str::to_owned),
        "release" => match named("id") {
            Some(id) => crate::release::get(conn, id)
                .ok()
                .flatten()
                .map(|release| release.work_id),
            None => None,
        },
        _ => named("workId").map(str::to_owned),
    };
    work_id
        .and_then(|id| crate::journal::work_title(conn, &id))
        .unwrap_or_default()
}

/// Take back the operation named, and record having done so.
///
/// Refuses rather than guesses when the operation is not the last one, or is
/// not reversible: an undo that silently takes back something else is worse
/// than one that does nothing.
///
/// One unit: the reversal and the undo's own line in the log land together -
/// an undo whose log entry survived a failed change would replay into a
/// workspace where the undo happened and the change it takes back did not.
pub fn undo(conn: &Connection, operation_id: &str) -> Result<Undoable> {
    crate::db::unit::atomically(conn, |conn| {
        let offer = last(conn)?.ok_or_else(|| Error::refused("undo.nothing"))?;
        if offer.operation_id != operation_id {
            return Err(Error::refused("undo.stale"));
        }
        take_back(conn, &last_standing(conn)?)?;
        Ok(offer)
    })
}

/// Reverse a gesture and write the undo of each of its operations. Called
/// inside a unit.
fn take_back(conn: &Connection, gesture: &[Operation]) -> Result<()> {
    let whole = gesture.len() > 1;

    // The undo is stamped with a moment of its own rather than the one
    // it takes back: it is a thing that happens now, and a row claiming
    // it was last touched before the edit it reverses would be lying
    // about its own history.
    let at = crate::time::now();

    // Newest first: what was made last is unmade first, as it was built
    // on what came before it.
    for entry in gesture.iter().filter(|one| !stepped_over(&one.kind)) {
        let seed = uuid::Uuid::new_v4().to_string();
        let reversed = crate::db::unit::atomically(conn, |conn| {
            reverse(conn, entry, &at, &mut Ids::from_seed(&seed))
        });
        match reversed {
            Ok(()) => {}
            // What an earlier step of this undo already took with it: a
            // work sent to the trash takes its release and its links,
            // and there is nothing left of them to take back. No line in
            // the log either - nothing was done.
            Err(Error::NotFound { .. }) if whole => continue,
            Err(cause) => return Err(cause),
        }

        let mut logged = Intent::new(format!("{UNDO_PREFIX}{}", entry.kind))
            .param("operation", entry.id.clone())
            .param("at", at.clone())
            .param("id", seed);
        // The profile by its key, as every operation names it: a replay
        // lands in a workspace that minted its own ids.
        if let Some(profile) = entry.params.get("profile") {
            logged = logged.param("profile", profile.clone());
        }
        if let Some(profile_id) = entry.profile_id.as_deref() {
            logged = logged.in_profile(profile_id);
        }
        operation::record(conn, logged)?;
        settle(conn, entry, &at)?;
    }
    Ok(())
}

/// What a work says of itself follows the facts, and an undo moves them as a
/// gesture does: a release back on its day makes its work scheduled again. The
/// replay settles it after every line the same way.
///
/// Not after a recount is taken back: settling again is the very thing that
/// was undone.
fn settle(conn: &Connection, entry: &Operation, at: &str) -> Result<()> {
    if entry.kind != "status.resync"
        && let Some(profile_id) = entry.profile_id.as_deref()
    {
        let config = crate::profile::config_for(conn, profile_id)?;
        crate::work::status::resync_at(conn, &config, profile_id, at)?;
    }
    Ok(())
}

/// Apply the opposite of one operation, at the undo's moment.
///
/// Public to the crate for the replay, which takes an undo back the way it
/// was taken the first time: the same operation, the same moment, the same
/// ids.
pub(crate) fn reverse(
    conn: &Connection,
    entry: &Operation,
    at: &str,
    minted_ids: &mut Ids,
) -> Result<()> {
    let params = &entry.params;
    let at = at.to_owned();

    match entry.kind.as_str() {
        // An edit is put back by applying what its fields held before. Only
        // those fields — see `crate::reversal` for why that matters.
        "work.update" => {
            let id = required(params, "id")?;
            let mut patch: crate::work::WorkPatch = from_params(params, "before")?;
            // The fields merge by key, so the undo sends back only the ones
            // the edit sent; an entry from before that held them all is
            // spelled out as the merge it meant.
            if let Some(fields) = patch.meta.as_mut() {
                let sent = params.get("patch").and_then(|patch| patch.get("meta"));
                crate::work::spell_out_removals(fields, sent);
            }
            // A status set by hand pinned it; the undo puts back the pin it
            // replaced, none included (v0.185).
            let pin = params
                .get("beforePin")
                .map(|pin| pin.as_str().map(str::to_owned));
            apply(conn, |tx| {
                crate::work::update_at(tx, &id, patch, &at)?;
                if let Some(pin) = &pin {
                    crate::work::status::put_pin_at(tx, &id, None, pin.as_deref(), &at)?;
                }
                Ok(())
            })?;
        }
        // A status handed back to the facts is pinned again where it stood
        // (v0.185).
        "work.unpinStatus" => {
            let id = required(params, "id")?;
            let status = required(params, "beforeStatus")?;
            let pin = params
                .get("beforePin")
                .and_then(Value::as_str)
                .map(str::to_owned);
            apply(conn, |tx| {
                crate::work::status::put_pin_at(tx, &id, Some(&status), pin.as_deref(), &at)
            })?;
        }
        // A tier let go is held again, with the reason it was held for.
        "work.unpinTier" => {
            let id = required(params, "id")?;
            let tier = params
                .get("beforeTier")
                .and_then(Value::as_str)
                .map(str::to_owned);
            let reason = params
                .get("beforeReason")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            apply(conn, |tx| match tier {
                Some(tier) => crate::work::pin_tier_at(tx, &id, &tier, &reason, &at).map(|_| ()),
                None => Ok(()),
            })?;
        }
        // A mark raised or taken off many works goes back on each as it was,
        // in one change: one gesture moved them (v0.139).
        "work.markBatch" => {
            let changes: Vec<crate::actions::work::MarkChange> = from_params(params, "changes")?;
            apply(conn, |tx| {
                for change in &changes {
                    let patch = crate::work::WorkPatch {
                        marks: Some(change.before.clone()),
                        ..crate::work::WorkPatch::default()
                    };
                    crate::work::update_at(tx, &change.id, patch, &at)?;
                }
                Ok(())
            })?;
        }
        // Every work a batch moved goes back to the status it had, and to the
        // pin that held it there, none included (v0.232).
        "work.setStatusBatch" | "status.resync" => {
            let before: Vec<crate::actions::work::StatusBefore> = from_params(params, "before")?;
            apply(conn, |tx| {
                for one in &before {
                    crate::work::status::put_pin_at(
                        tx,
                        &one.id,
                        Some(&one.status),
                        one.pinned_at.as_deref(),
                        &at,
                    )?;
                }
                Ok(())
            })?;
        }
        // A batch thrown away comes back work by work, the last one first. An
        // entry that is not there was never made - the batch passed that work
        // over - or has been restored by hand already.
        "work.discardBatch" => {
            let entries: Vec<String> = from_params(params, "entryIds")?;
            for entry_id in entries.iter().rev() {
                if crate::trash::entry_exists(conn, entry_id)? {
                    crate::trash::restore(conn, entry_id)?;
                }
            }
        }
        // The codes a batch gave come off the works it gave them to, in one
        // change: one gesture gave them (ADR 0059).
        "work.number" => {
            let field = required(params, "field")?;
            let given: Vec<crate::work::numbering::Given> = from_params(params, "given")?;
            apply(conn, |tx| {
                crate::work::numbering::take_back_at(tx, &field, &given, &at)
            })?;
        }
        "note.update" => {
            let id = required(params, "id")?;
            let patch: crate::note::NotePatch = from_params(params, "before")?;
            apply(conn, |tx| {
                crate::note::update_at(tx, &id, patch, &at).map(|_| ())
            })?;
        }
        // A tag renamed on many notes goes back on each of them, as each held
        // its tags before.
        "note.retag" => {
            let before = params
                .get("before")
                .and_then(Value::as_array)
                .ok_or_else(|| Error::Internal("the retag carries no `before`".into()))?
                .clone();
            apply(conn, |tx| {
                for one in &before {
                    let id = one["id"].as_str().unwrap_or_default();
                    let tags: Vec<String> = serde_json::from_value(one["tags"].clone())?;
                    crate::note::update_at(
                        tx,
                        id,
                        crate::note::NotePatch {
                            tags: Some(tags),
                            ..crate::note::NotePatch::default()
                        },
                        &at,
                    )?;
                }
                Ok(())
            })?;
        }
        "comment.update" => {
            let id = required(params, "id")?;
            let patch: crate::comment::CommentPatch = from_params(params, "before")?;
            apply(conn, |tx| {
                crate::comment::update_at(tx, &id, patch, &at).map(|_| ())
            })?;
        }
        // A star or a "not that" goes back to what the idea had: none, or
        // the other one.
        "idea.update" => {
            let id = required(params, "id")?;
            let patch: crate::cover::idea::IdeaPatch = from_params(params, "before")?;
            apply(conn, |tx| {
                crate::cover::idea::update_at(tx, &id, patch, &at).map(|_| ())
            })?;
        }
        // A card goes back to what the fields its edit named held: the
        // verdict, the kind, one field's words without another's.
        "card.update" => {
            let id = required(params, "id")?;
            let patch: crate::board::CardPatch = from_params(params, "before")?;
            apply(conn, |tx| {
                crate::board::update_at(tx, &id, patch, &at).map(|_| ())
            })?;
        }
        // A board goes back to the order it stood in, every card under the
        // topic it had: a drag, a rename and a merge are each one move back.
        "card.arrange" => {
            let work_id = required(params, "workId")?;
            let board = required(params, "board")?;
            let before: Vec<crate::board::Placed> = from_params(params, "before")?;
            apply(conn, |tx| {
                crate::board::arrange(tx, &work_id, &board, &before, &at)
            })?;
        }
        // A trial goes back to what the fields its edit named held: the
        // verdict, the words, the place on the board.
        "trial.update" => {
            let id = required(params, "id")?;
            let patch: crate::lab::TrialPatch = from_params(params, "before")?;
            apply(conn, |tx| {
                crate::lab::trial::update_at(tx, &id, patch, &at).map(|_| ())
            })?;
        }
        // The written description goes back to what stood there, blank
        // included: the brick was a draft before it was described, and the
        // `before` carries both the text and the status it had.
        "style.update" | "style.describe" => {
            let id = required(params, "id")?;
            let patch: crate::style_brick::StyleBrickPatch = from_params(params, "before")?;
            apply(conn, |tx| {
                crate::style_brick::update_at(tx, &id, patch, &at).map(|_| ())
            })?;
        }
        // The whole document goes back to what it said: a profile edit is
        // saved as one document, so it is taken back as one.
        "profile.update" => {
            let id = required(params, "id")?;
            let before: crate::profile::config::ProfileConfig = from_params(params, "before")?;
            apply(conn, |tx| {
                crate::profile::update_config_at(tx, &id, &before, &at).map(|_| ())
            })?;
        }
        "profile.rebase" | "profile.renew" => {
            let id = required(params, "id")?;
            let before: crate::profile::Footing = from_params(params, "before")?;
            apply(conn, |tx| before.write_at(tx, &id, &at).map(|_| ()))?;
        }
        "scene.update" => {
            let id = required(params, "id")?;
            let patch: crate::scene::ScenePatch = from_params(params, "before")?;
            apply(conn, |tx| {
                crate::scene::update_at(tx, &id, patch, &at).map(|_| ())
            })?;
        }
        "cut.update" => {
            let id = required(params, "id")?;
            let patch: crate::cut::CutPatch = from_params(params, "before")?;
            apply(conn, |tx| crate::cut::update(tx, &id, patch).map(|_| ()))?;
        }
        // A fact goes back to what the fields its edit named held - its
        // section and place among them too, when the edit moved it.
        "fact.update" => {
            let id = required(params, "id")?;
            let patch: crate::canon::FactPatch = from_params(params, "before")?;
            apply(conn, |tx| {
                crate::canon::fact::update_at(tx, &id, patch, &at).map(|_| ())
            })?;
        }
        "fact.reorder" => {
            let note_id = required(params, "noteId")?;
            let section = required(params, "section")?;
            let before: Vec<String> = from_params(params, "before")?;
            apply(conn, |tx| {
                crate::canon::fact::reorder(tx, &note_id, &section, &before, &at)
            })?;
        }
        // A section settled at once goes back to the drafts it settled - only
        // those: a fact that was canon before stays canon.
        "fact.settle" => {
            let ids: Vec<String> = from_params(params, "ids")?;
            apply(conn, |tx| {
                crate::canon::fact::settle(tx, &ids, crate::canon::FactStatus::Draft, &at)
            })?;
        }
        // A relation has no drawer in the trash, like a link between works:
        // undoing its drawing removes it, undoing its removal puts the same
        // row back from the copy the log kept.
        "canonLink.create" => {
            let id = crate::minted::Minted::from_params(params)?.id().to_owned();
            apply(conn, |tx| crate::canon::link::delete(tx, &id))?;
        }
        "canonLink.update" => {
            let id = required(params, "id")?;
            let patch: crate::canon::CanonLinkPatch = from_params(params, "before")?;
            apply(conn, |tx| {
                crate::canon::link::update_at(tx, &id, patch, &at).map(|_| ())
            })?;
        }
        // A term of the register goes back to what the fields its edit named
        // held (ADR 0044).
        "term.update" => {
            let id = required(params, "id")?;
            let patch: crate::register::TermPatch = from_params(params, "before")?;
            apply(conn, |tx| {
                crate::register::update_at(tx, &id, patch, &at).map(|_| ())
            })?;
        }
        // A work named as carrying a term has no drawer in the trash, like a
        // link between works: undoing the naming removes the row, undoing its
        // removal puts the same row back under the same id and moment.
        "term.link" => {
            let term_id = required(params, "termId")?;
            let work_id = required(params, "workId")?;
            apply(conn, |tx| {
                crate::register::unlink(tx, &term_id, &work_id).map(|_| ())
            })?;
        }
        "term.unlink" => {
            let term_id = required(params, "termId")?;
            let work_id = required(params, "workId")?;
            let minted =
                crate::minted::Minted::of(required(params, "id")?, required(params, "createdAt")?);
            apply(conn, |tx| {
                crate::register::link_minted(tx, &term_id, &work_id, minted)
            })?;
        }
        // A playlist goes back to what it said, the place it stood and the
        // order it held (ADR 0146).
        "playlist.update" => {
            let id = required(params, "id")?;
            let patch = from_params(params, "before")?;
            apply(conn, |tx| {
                crate::playlist::update_at(tx, &id, patch, &at).map(|_| ())
            })?;
        }
        "playlist.move" => {
            let id = required(params, "id")?;
            let from = place(params, "from")?;
            apply(conn, |tx| crate::playlist::move_to_at(tx, &id, from, &at))?;
        }
        "playlist.add" => {
            let playlist_id = required(params, "playlistId")?;
            let release_id = required(params, "releaseId")?;
            apply(conn, |tx| {
                crate::playlist::remove(tx, &playlist_id, &release_id)
            })?;
        }
        "playlist.remove" => {
            let playlist_id = required(params, "playlistId")?;
            let release_id = required(params, "releaseId")?;
            let position = params.get("position").and_then(Value::as_i64);
            let minted =
                crate::minted::Minted::of(required(params, "id")?, required(params, "createdAt")?);
            apply(conn, |tx| {
                crate::playlist::add_minted(tx, &playlist_id, &release_id, position, minted)
            })?;
        }
        "playlist.moveItem" => {
            let playlist_id = required(params, "playlistId")?;
            let release_id = required(params, "releaseId")?;
            let from = place(params, "from")?;
            apply(conn, |tx| {
                crate::playlist::move_item(tx, &playlist_id, &release_id, from)
            })?;
        }
        "playlist.arrange" => {
            let playlist_id = required(params, "playlistId")?;
            let before: Vec<String> = from_params(params, "before")?;
            apply(conn, |tx| {
                crate::playlist::arrange(tx, &playlist_id, &before)
            })?;
        }
        // A shelf goes back to the name it had and the place it stood.
        "shelf.rename" | "group.rename" => {
            let id = required(params, "id")?;
            let before = required(params, "before")?;
            apply(conn, |tx| {
                crate::shelf::rename_at(tx, &id, &before, &at).map(|_| ())
            })?;
        }
        "shelf.move" | "group.move" => {
            let id = required(params, "id")?;
            let from = params
                .get("from")
                .and_then(Value::as_u64)
                .ok_or_else(|| Error::Internal("the operation carries no `from`".into()))?;
            apply(conn, |tx| {
                crate::shelf::move_to_at(tx, &id, usize::try_from(from).unwrap_or(0), &at)
                    .map(|_| ())
            })?;
        }
        // A phrase put on a shelf has no drawer in the trash, like a work named
        // for a term: undoing it takes the row out, undoing its removal puts
        // the same row back under the same id and moment.
        "shelf.add" | "group.add" => {
            let shelf_id = required(params, "shelfId")?;
            let note_id = required(params, "noteId")?;
            apply(conn, |tx| {
                crate::shelf::remove(tx, &shelf_id, &note_id).map(|_| ())
            })?;
        }
        "shelf.remove" | "group.remove" => {
            let shelf_id = required(params, "shelfId")?;
            let note_id = required(params, "noteId")?;
            let minted =
                crate::minted::Minted::of(required(params, "id")?, required(params, "createdAt")?);
            apply(conn, |tx| {
                crate::shelf::add_minted(tx, &shelf_id, &note_id, minted)
            })?;
        }
        // A word kept in a song is a decision, not a thing: undoing it takes
        // the row out, undoing its taking back puts the same row back.
        "repeat.keep" => {
            let work_id = required(params, "workId")?;
            let word = required(params, "word")?;
            apply(conn, |tx| {
                crate::register::guard::unkeep(tx, &work_id, &word).map(|_| ())
            })?;
        }
        "repeat.unkeep" => {
            let work_id = required(params, "workId")?;
            let word = required(params, "word")?;
            let minted =
                crate::minted::Minted::of(required(params, "id")?, required(params, "createdAt")?);
            let profile_id = entry
                .profile_id
                .clone()
                .ok_or_else(|| Error::Internal("the operation names no profile".into()))?;
            apply(conn, |tx| {
                crate::register::guard::keep_minted(tx, &profile_id, &work_id, &word, minted)
            })?;
        }
        // A picture's role goes back to the one it had; the file is not
        // touched either way. Nothing to give back where the log was played
        // into a workspace without its files (see `asset.rename` below).
        "asset.setRole" => {
            let id = required(params, "id")?;
            let before = required(params, "before")?;
            apply(conn, |tx| {
                if crate::asset::get(tx, &id)?.is_none() {
                    return Ok(());
                }
                crate::asset::set_role(tx, &id, &before).map(|_| ())
            })?;
        }
        // The pictures of the work go back to the kinds they had: the cover
        // that was set aside is the cover again. A picture of the work's
        // folder recorded for the choice (v0.189) is not recorded any more -
        // its file, the person's, stays where it lies - unless a scene has
        // taken it as material since.
        // Pictures marked as candidates are let go of as records; the files
        // stay where they lie, as they lay before.
        "asset.markCandidates" => {
            let attached: Vec<String> = from_params(params, "attached")?;
            apply(conn, |tx| {
                for id in &attached {
                    if crate::scene_frame::scene_of(tx, id)?.is_none() {
                        crate::asset::delete(tx, id)?;
                    }
                }
                Ok(())
            })?;
        }
        "asset.chooseCover" => {
            let before: Vec<(String, String)> = from_params(params, "before")?;
            let attached: Option<String> = params
                .get("attached")
                .and_then(Value::as_str)
                .map(str::to_owned);
            apply(conn, |tx| {
                crate::asset::restore_kinds(tx, &before)?;
                if let Some(id) = attached.as_deref()
                    && crate::scene_frame::scene_of(tx, id)?.is_none()
                {
                    crate::asset::delete(tx, id)?;
                }
                Ok(())
            })?;
        }
        // A record found again points at the place it named before - a
        // file that is not there, as it was.
        "asset.relink" => {
            let id = required(params, "id")?;
            let from = required(params, "from")?;
            apply(conn, |tx| {
                if crate::asset::get(tx, &id)?.is_none() {
                    return Ok(());
                }
                crate::asset::set_path(tx, &id, std::path::Path::new(&from)).map(|_| ())
            })?;
        }
        // A file renamed on disk gets its name back, and its rows theirs.
        "file.rename" => {
            let from = required(params, "from")?;
            let to = required(params, "to")?;
            let names: crate::actions::file::Names = from_params(params, "names")?;
            apply(conn, |tx| {
                crate::actions::file::rename_back(
                    tx,
                    entry.profile_id.as_deref(),
                    &from,
                    &to,
                    &names,
                )
            })?;
        }
        // The rows a merge pointed at the file kept name the files they
        // named again - once those are back from the recycle bin.
        "file.merge" => {
            let dropped: Vec<crate::actions::file::Dropped> = from_params(params, "dropped")?;
            apply(conn, |tx| crate::actions::file::merge_back(tx, &dropped))?;
        }
        // The media folder goes back, the works' folders with it, and the
        // space has its old root and templates again (v0.192).
        "media.move" => {
            let id = required(params, "id")?;
            let root_before = required(params, "rootBefore")?;
            let root_after = required(params, "rootAfter")?;
            let shifts: Vec<(String, String)> = from_params(params, "shifts")?;
            let before: Option<crate::profile::config::ProfileConfig> = params
                .get("before")
                .map(|raw| serde_json::from_value(raw.clone()))
                .transpose()?;
            apply(conn, |tx| {
                crate::folder::relocate::back(
                    tx,
                    &id,
                    (&root_before, &root_after),
                    before.as_ref(),
                    &at,
                    &shifts,
                )
            })?;
        }
        // Files named by the template get the names they had, and their
        // rows follow them back.
        "file.renameAll" | "file.renameChosen" | "file.moveAll" => {
            let renamed: Vec<crate::actions::file::Renamed> = from_params(params, "renamed")?;
            apply(conn, |tx| {
                crate::actions::file::rename_all_back(tx, entry.profile_id.as_deref(), &renamed)
            })?;
        }
        // A file is called what it was called before, or shown by the name
        // it arrived under again when it had no label. The bytes were never
        // touched. A workspace rebuilt from the log has no asset rows (see
        // `replay.rs`), so there is nothing there to call anything.
        "asset.rename" => {
            let id = required(params, "id")?;
            let before: Option<String> = from_params(params, "before")?;
            apply(conn, |tx| {
                if crate::asset::get(tx, &id)?.is_none() {
                    return Ok(());
                }
                crate::asset::set_label(tx, &id, before.as_deref()).map(|_| ())
            })?;
        }
        // A file sent to its work's folder goes back to the place in
        // `media/` it left - refused rather than forced when that place is
        // taken or the file is no longer where the row says.
        "asset.moveToFolder" => {
            let id = required(params, "id")?;
            let from = required(params, "from")?;
            let copied = params
                .get("copied")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            apply(conn, |tx| {
                crate::asset::put_back(tx, &id, std::path::Path::new(&from), copied)
            })?;
        }
        "canonLink.delete" => {
            let before: crate::canon::CanonLink = from_params(params, "before")?;
            let new = crate::canon::NewCanonLink {
                from_id: before.from_id,
                to_id: before.to_id,
                kind: before.kind,
                label: before.label,
                back_label: before.back_label,
                layer: Some(before.layer),
            };
            apply(conn, |tx| {
                crate::canon::link::create_minted(
                    tx,
                    new,
                    crate::minted::Minted::of(before.id.clone(), before.created_at.clone()),
                )
                .map(|_| ())
            })?;
        }
        // The splice goes back to the order it held. The list travelled in
        // the operation, so this is the same call with the earlier order.
        "cut.reorder" => {
            let work_id = required(params, "workId")?;
            let ids: Vec<String> = from_params(params, "before")?;
            apply(conn, |tx| {
                crate::cut::reorder(tx, &work_id, &ids).map(|_| ())
            })?;
        }
        // Saying a scene is about someone is taken back by saying it is not,
        // and the other way round. There is nothing to keep: the row holds a
        // scene, a note and the moment, and the moment is the undo's own.
        "scene.attachNote" => {
            let scene_id = required(params, "sceneId")?;
            let note_id = required(params, "noteId")?;
            apply(conn, |tx| {
                crate::scene_note::detach(tx, &scene_id, &note_id)
            })?;
        }
        "scene.detachNote" => {
            let scene_id = required(params, "sceneId")?;
            let note_id = required(params, "noteId")?;
            apply(conn, |tx| {
                crate::scene_note::attach(tx, &scene_id, &note_id).map(|_| ())
            })?;
        }

        // Choosing which frame the video is cut from is taken back to the
        // frame it was cut from before — not to "undecided", which is a
        // different state and not the one the person left.
        "scene.selectFrame" | "scene.clearFrame" => {
            let scene_id = required(params, "sceneId")?;
            let before: Option<String> = from_params(params, "before").unwrap_or(None);
            // Absent on anything logged before 0022, when a still was all a
            // scene could hold.
            let kind = params
                .get("kind")
                .and_then(|value| value.as_str())
                .unwrap_or(crate::scene_frame::FRAME)
                .to_owned();
            apply(conn, |tx| match before.as_deref() {
                Some(id) => crate::scene_frame::select(tx, id).map(|_| ()),
                None => crate::scene_frame::clear_selection(tx, &scene_id, &kind),
            })?;
        }

        // The order is put back as a whole list, the way it was rewritten.
        "scene.reorderFrames" => {
            let scene_id = required(params, "sceneId")?;
            let before: Vec<String> = from_params(params, "before")?;
            let kind = params
                .get("kind")
                .and_then(|value| value.as_str())
                .unwrap_or(crate::scene_frame::FRAME)
                .to_owned();
            apply(conn, |tx| {
                crate::scene_frame::reorder(tx, &scene_id, &kind, &before).map(|_| ())
            })?;
        }

        // A framed board goes to the trash whole: the frame made every scene
        // in one gesture, and taking it back leaves none of them behind. They
        // are in the trash, not destroyed, so a person who undid by mistake
        // has them back.
        "scene.frame" => {
            let ids: Vec<String> = from_params(params, "ids")?;
            let minted: Vec<crate::minted::Minted> = ids
                .iter()
                .map(|_| crate::minted::Minted::of(minted_ids.next(), at.clone()))
                .collect();
            let discarded =
                crate::trash::discard_batch(conn, crate::trash::Entity::Scene, &ids, &minted)?;
            for (id, cause) in discarded.failed {
                crate::log::warn("undo", &format!("scene {id} stayed on the board: {cause}"));
            }
        }

        // A renumbered board goes back to the numbers it held, one row each.
        //
        // The numbers travel, not just the order, because the board a
        // renumbering is called on is often crooked — that is what it is FOR
        // — and putting it back as a tidy 1..N would leave it somewhere it
        // has never been. An undo owes the person the board they had.
        "scene.renumber" => {
            #[derive(serde::Deserialize)]
            struct Place {
                id: String,
                position: i64,
            }
            let before: Vec<Place> = from_params(params, "before")?;
            let places: Vec<(String, i64)> = before
                .into_iter()
                .map(|place| (place.id, place.position))
                .collect();
            apply(conn, |tx| {
                crate::scene::restore_numbers_in(tx, &places, &at)
            })?;
        }

        // A timed board goes back span by span, in one change: the timing was
        // one gesture, and so is taking it back. `before` carries the spans
        // the scenes held, including the ones that held none.
        "scene.time" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct Span {
                id: String,
                starts_at: Option<f64>,
                ends_at: Option<f64>,
            }
            let before: Vec<Span> = from_params(params, "before")?;
            let spans: Vec<(String, Option<f64>, Option<f64>)> = before
                .into_iter()
                .map(|span| (span.id, span.starts_at, span.ends_at))
                .collect();
            apply(conn, |tx| crate::scene::restore_spans_in(tx, &spans, &at))?;
        }
        "release.update" => {
            let id = required(params, "id")?;
            let patch: crate::release::ReleasePatch = from_params(params, "before")?;
            apply(conn, |tx| {
                crate::release::update_at(tx, &id, patch, &at).map(|_| ())
            })?;
        }
        "collection.update" => {
            let id = required(params, "id")?;
            let mut patch: crate::collection::CollectionPatch = from_params(params, "before")?;
            // Its fields merge by key since v0.179, as a work's do; an entry
            // from before replaced them whole, and is spelled out as that.
            if let Some(fields) = patch.meta.as_mut() {
                let sent = params.get("patch").and_then(|patch| patch.get("meta"));
                crate::work::spell_out_removals(fields, sent);
            }
            apply(conn, |tx| {
                crate::collection::update_at(tx, &id, patch, &at).map(|_| ())
            })?;
        }
        // Every work the change touched goes back where it stood: into the
        // collection it was taken from, at its old place, or out of any.
        "collection.setContents" | "collection.add" => {
            let before: Vec<crate::collection::Placement> = from_params(params, "before")?;
            apply(conn, |tx| crate::collection::restore_at(tx, &before, &at))?;
        }
        // A body goes back to what it was, whole. Refused the same way the
        // edit would be if the version has been scored since: the score read
        // this text, and an undo may no more rewrite it than a keystroke may.
        "version.edit" => {
            let id = required(params, "id")?;
            let before = required(params, "before")?;
            apply(conn, |tx| {
                crate::work::version::update_body_at(tx, &id, &before, &at).map(|_| ())
            })?;
        }
        // The role's main version goes back to the one marked before - or to
        // none, and the role reads its newest again.
        "version.setMain" => {
            let work_id = required(params, "workId")?;
            let id = required(params, "id")?;
            let before: Option<String> = from_params(params, "before")?;
            apply(conn, |tx| {
                let Some(role) = crate::work::version::get(tx, &id)?.map(|found| found.role) else {
                    return Ok(());
                };
                crate::work::version::put_main_at(tx, &work_id, &role, before.as_deref(), &at)
            })?;
        }

        // A tier pin goes back to whatever it was, including to no pin at all.
        "work.pinTier" => {
            let id = required(params, "id")?;
            let tier = params
                .get("beforeTier")
                .and_then(Value::as_str)
                .map(str::to_owned);
            let reason = params
                .get("beforeReason")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            apply(conn, |tx| match tier {
                Some(tier) => crate::work::pin_tier_at(tx, &id, &tier, &reason, &at).map(|_| ()),
                None => crate::work::unpin_tier_at(tx, &id, &at).map(|_| ()),
            })?;
        }

        // Undoing a creation throws the thing away — into the trash, never
        // outright. Someone can change their mind twice, and a row destroyed by
        // an undo would be gone in a way nothing else in kilna is.
        kind if makes(kind) => {
            let (entity, id) = created(entry)?;
            crate::trash::discard_minted(
                conn,
                entity,
                &id,
                crate::minted::Minted::of(minted_ids.next(), at.clone()),
            )?;
            // The text the work stood on before the new one took its place
            // (v0.232): the work is left with the version it had, not with the
            // newest of those remaining.
            if let Some(stood) = params.get("currentBefore").and_then(Value::as_str) {
                let work_id = required(params, "workId")?;
                crate::work::version::stand_on_at(conn, &work_id, stood, &at)?;
            }
        }

        // A promotion is taken back whole: the note goes back to what it was -
        // its work, and its state where the work spent it - before the work it
        // made goes to the trash; a note still tied to a work in the trash
        // would go with it (ADR 0064).
        //
        // A promotion logged before v0.98 moved a plain note's text into the
        // work and the note into the trash: that one comes back out of it.
        "note.promote" => {
            let work_id = required(params, "workId")?;
            // The note stayed when the operation says what it was before.
            let stayed = params.get("before").is_some();
            if stayed {
                let id = required(params, "id")?;
                let before = params
                    .get("before")
                    .ok_or_else(|| Error::Internal("the promotion carries no `before`".into()))?;
                let patch = crate::note::NotePatch {
                    state: Some(serde_json::from_value(before["state"].clone())?),
                    work_id: Some(before["work_id"].as_str().map(str::to_owned)),
                    ..crate::note::NotePatch::default()
                };
                crate::note::update_at(conn, &id, patch, &at)?;
            }
            let minted = crate::minted::Minted::of(minted_ids.next(), at.clone());
            crate::trash::discard_minted(conn, crate::trash::Entity::Work, &work_id, minted)?;
            if !stayed {
                crate::trash::restore(conn, &required(params, "entryId")?)?;
            }
        }

        // A file that arrived goes to the trash, its bytes kept with the entry
        // (v1.9.2): what a hand does when it takes the file off.
        "asset.attach" | "scene.attachFrame" | "style.attachReference" => {
            crate::trash::discard_minted(
                conn,
                crate::trash::Entity::File,
                &required(params, "assetId")?,
                crate::minted::Minted::of(minted_ids.next(), at.clone()),
            )?;
        }
        // A take kept waits again, its files at hand.
        "take.keep" => {
            let files: Vec<String> = from_params(params, "files")?;
            let fetched: Map<String, Value> = from_params(params, "fetched")?;
            crate::take::wait_again(conn, &required(params, "id")?, &files, &fetched)?;
        }
        "focusNote.update" => {
            let id = required(params, "id")?;
            let patch: crate::focus::FocusNotePatch = from_params(params, "before")?;
            crate::focus::update_note_at(conn, &id, patch, &at)?;
        }
        "focusNote.reorder" => {
            let before: Vec<String> = from_params(params, "before")?;
            if let Some(profile_id) = entry.profile_id.as_deref() {
                crate::focus::reorder_notes(conn, profile_id, &before)?;
            }
        }

        // Undoing a deletion is the restore the trash already knows how to do.
        // The entry it names is the one the discard minted.
        "entity.discard" => {
            let entry_id = required(params, "id")?;
            crate::trash::restore(conn, &entry_id)?;
        }

        // And undoing a restore throws the thing away again, under an entry of
        // its own (v0.239): the one it came back from is spent. A file a replay
        // never made again has nothing to take.
        "trash.restore" => {
            let entity = crate::trash::Entity::parse(&required(params, "entity")?)?;
            let id = required(params, "entityId")?;
            let minted = crate::minted::Minted::of(minted_ids.next(), at.clone());
            if entity != crate::trash::Entity::File || crate::asset::get(conn, &id)?.is_some() {
                crate::trash::discard_minted(conn, entity, &id, minted)?;
            }
        }

        // A link is a fact about two works with no body of its own: undoing
        // its making removes it outright, and undoing its removal puts the
        // same row back under the same id and moment, from the copy the
        // deletion recorded.
        "link.create" => {
            let id = crate::minted::Minted::from_params(params)?.id().to_owned();
            apply(conn, |tx| crate::link::delete(tx, &id))?;
        }
        "link.delete" => {
            let id = required(params, "id")?;
            let before = params
                .get("before")
                .and_then(Value::as_object)
                .ok_or_else(|| {
                    Error::Internal("the deletion recorded no link to put back".into())
                })?;
            let profile_id = entry
                .profile_id
                .clone()
                .ok_or_else(|| Error::Internal("the deletion names no profile".into()))?;
            let new: crate::link::NewLink = serde_json::from_value(Value::Object(before.clone()))?;
            let created_at = before
                .get("created_at")
                .and_then(Value::as_str)
                .unwrap_or(at.as_str())
                .to_owned();
            apply(conn, |tx| {
                crate::link::create_minted(
                    tx,
                    &profile_id,
                    new,
                    crate::minted::Minted::of(id.clone(), created_at.clone()),
                )
                .map(|_| ())
            })?;
        }

        // A release that went out is taken back out of the world. The link it
        // gained is kept, deliberately — see `release::unmark_released`.
        // A mark that also moved the release to the door its link named
        // (v0.97) puts the door back too, with the fields its tails touched.
        "release.markReleased" => {
            let id = required(params, "id")?;
            let door_before: Option<crate::release::ReleasePatch> = params
                .get("before")
                .map(|_| from_params(params, "before"))
                .transpose()?;
            let slotted = params.get("slotted").and_then(Value::as_bool) == Some(true);
            apply(conn, |tx| {
                crate::release::unmark_released_at(tx, &id, &at)?;
                if slotted {
                    crate::release::unschedule_at(tx, &id, &at)?;
                }
                if let Some(patch) = door_before {
                    crate::release::update_at(tx, &id, patch, &at)?;
                }
                Ok(())
            })?;
        }
        "release.markReleasedBatch" => {
            let ids: Vec<String> = from_params(params, "releaseIds")?;
            apply(conn, |tx| {
                for id in &ids {
                    crate::release::unmark_released_at(tx, id, &at)?;
                }
                Ok(())
            })?;
        }
        // Out again, on the day it had gone out (v0.232).
        "release.unmarkReleased" => {
            let id = required(params, "id")?;
            let out: Option<String> = from_params(params, "before")?;
            let closed: Option<crate::release::Availability> = params
                .get("availability")
                .map(|_| from_params(params, "availability"))
                .transpose()?;
            apply(conn, |tx| {
                crate::release::put_out_at(tx, &id, out.as_deref(), closed.as_ref(), &at)
            })?;
        }
        // A release goes back to the day it held, with the pin that settled
        // it - or off the calendar, when it held none (v0.232).
        "release.schedule" | "release.unschedule" => {
            let before: crate::release::SlotBefore = from_params(params, "before")?;
            apply(conn, |tx| crate::release::put_slot_at(tx, &before, &at))?;
        }
        "release.unscheduleBatch" => {
            let before: Vec<crate::release::SlotBefore> = from_params(params, "before")?;
            apply(conn, |tx| {
                for one in &before {
                    crate::release::put_slot_at(tx, one, &at)?;
                }
                Ok(())
            })?;
        }
        "release.setSlotPin" => {
            let before: crate::release::SlotBefore = from_params(params, "before")?;
            apply(conn, |tx| crate::release::put_slot_at(tx, &before, &at))?;
        }
        // A finding put away counts again, and one brought back is put away
        // again.
        "finding.dismiss" => {
            let profile_id = profile_of(entry)?;
            let key: crate::focus::DismissalKey = from_params(params, "key")?;
            apply(conn, |tx| crate::focus::restore(tx, &profile_id, &key))?;
        }
        "finding.restore" => {
            let profile_id = profile_of(entry)?;
            let key: crate::focus::DismissalKey = from_params(params, "key")?;
            apply(conn, |tx| {
                crate::focus::dismiss_at(tx, &profile_id, &key, &at).map(|_| ())
            })?;
        }
        // So does a word said not to be a repeat.
        "gathered.dismiss" => {
            let profile_id = profile_of(entry)?;
            let word = required(params, "word")?;
            apply(conn, |tx| {
                crate::register::gathered::restore(tx, &profile_id, &word)
            })?;
        }
        "gathered.restore" => {
            let profile_id = profile_of(entry)?;
            let word = required(params, "word")?;
            apply(conn, |tx| {
                crate::register::gathered::dismiss_at(tx, &profile_id, &word, &at)
            })?;
        }
        // Phrases set aside are unknown again, and ones brought back are set
        // aside again.
        "phrase.setAside" => {
            let profile_id = profile_of(entry)?;
            let composition = required(params, "composition")?;
            let phrases: Vec<String> = from_params(params, "phrases")?;
            apply(conn, |tx| {
                crate::phrase::aside::bring_back(tx, &profile_id, &composition, &phrases)
            })?;
        }
        "phrase.bringBack" => {
            let profile_id = profile_of(entry)?;
            let composition = required(params, "composition")?;
            let phrases: Vec<String> = from_params(params, "phrases")?;
            apply(conn, |tx| {
                crate::phrase::aside::set_at(tx, &profile_id, &composition, &phrases, &at)
            })?;
        }
        // Phrases taken out of the channel's sound are its own again, and ones
        // brought back are out.
        "phrase.dnaOut" => {
            let profile_id = profile_of(entry)?;
            let composition = required(params, "composition")?;
            let phrases: Vec<String> = from_params(params, "phrases")?;
            apply(conn, |tx| {
                crate::phrase::dna::bring_back(tx, &profile_id, &composition, &phrases).map(|_| ())
            })?;
        }
        "phrase.dnaBack" => {
            let profile_id = profile_of(entry)?;
            let composition = required(params, "composition")?;
            let phrases: Vec<String> = from_params(params, "phrases")?;
            apply(conn, |tx| {
                crate::phrase::dna::take_out_at(tx, &profile_id, &composition, &phrases, &at)
                    .map(|_| ())
            })?;
        }
        // A span of closed days has no drawer in the trash, like a relation
        // between cards: undoing its closing removes it, undoing its opening
        // puts the same row back from the copy the log kept.
        "timeOff.create" => {
            let id = crate::minted::Minted::from_params(params)?.id().to_owned();
            apply(conn, |tx| crate::time_off::delete(tx, &id))?;
        }
        "timeOff.update" => {
            let id = required(params, "id")?;
            let patch: crate::time_off::TimeOffPatch = from_params(params, "before")?;
            apply(conn, |tx| {
                crate::time_off::update_at(tx, &id, patch, &at).map(|_| ())
            })?;
        }
        // An answer about two works is taken back whole: every place follows.
        "pairing.answer" => {
            let id = crate::minted::Minted::from_params(params)?.id().to_owned();
            apply(conn, |tx| crate::pairing::delete(tx, &id))?;
        }
        // And a note in the margin, whose row goes back as it was.
        "marginNote.create" => {
            let id = crate::minted::Minted::from_params(params)?.id().to_owned();
            apply(conn, |tx| crate::margin::delete(tx, &id))?;
        }
        "marginNote.update" => {
            let id = required(params, "id")?;
            let patch: crate::margin::MarginNotePatch = from_params(params, "before")?;
            apply(conn, |tx| {
                crate::margin::update_at(tx, &id, &patch, &at).map(|_| ())
            })?;
        }
        "marginNote.delete" => {
            let before: crate::margin::MarginNote = from_params(params, "before")?;
            apply(conn, |tx| crate::margin::put_back(tx, &before))?;
        }
        // So does a mixtape.
        "mixtape.create" => {
            let id = crate::minted::Minted::from_params(params)?.id().to_owned();
            apply(conn, |tx| crate::mixtape::delete(tx, &id))?;
        }
        "mixtape.update" => {
            let id = required(params, "id")?;
            let patch: crate::mixtape::MixtapePatch = from_params(params, "before")?;
            apply(conn, |tx| {
                crate::mixtape::update_at(tx, &id, patch, &at).map(|_| ())
            })?;
        }
        "mixtape.delete" => {
            let before: crate::mixtape::Mixtape = from_params(params, "before")?;
            let new = crate::mixtape::NewMixtape {
                name: before.name,
                items: before.items,
            };
            apply(conn, |tx| {
                crate::mixtape::create_minted(
                    tx,
                    &before.profile_id,
                    new,
                    crate::minted::Minted::of(before.id.clone(), before.created_at.clone()),
                )
                .map(|_| ())
            })?;
        }
        // A planned slot comes and goes as a span of closed days does.
        "workPlan.create" => {
            let id = crate::minted::Minted::from_params(params)?.id().to_owned();
            apply(conn, |tx| crate::work_plan::delete(tx, &id))?;
        }
        "workPlan.update" => {
            let id = required(params, "id")?;
            let patch: crate::work_plan::WorkPlanPatch = from_params(params, "before")?;
            apply(conn, |tx| {
                crate::work_plan::update_at(tx, &id, patch, &at).map(|_| ())
            })?;
        }
        // A take let go comes back as it was, under its id and moment.
        "take.dismiss" => {
            let mut before: crate::take::Take = from_params(params, "before")?;
            // In the profile as this workspace knows it: a replay's log
            // names the workspace it came from.
            if let Some(profile_id) = entry.profile_id.clone() {
                before.profile_id = profile_id;
            }
            apply(conn, |tx| crate::take::put_back(tx, &before))?;
        }
        "workPlan.delete" => {
            let before: crate::work_plan::WorkPlan = from_params(params, "before")?;
            let new = crate::work_plan::NewWorkPlan {
                work_id: before.work_id,
                scheduled_at: before.scheduled_at,
                note: before.note,
            };
            apply(conn, |tx| {
                crate::work_plan::create_minted(
                    tx,
                    new,
                    crate::minted::Minted::of(before.id.clone(), before.created_at.clone()),
                )
                .map(|_| ())
            })?;
        }
        "timeOff.delete" => {
            let before: crate::time_off::TimeOff = from_params(params, "before")?;
            let new = crate::time_off::NewTimeOff {
                starts_on: before.starts_on,
                ends_on: before.ends_on,
                label: before.label,
            };
            apply(conn, |tx| {
                crate::time_off::create_minted(
                    tx,
                    &before.profile_id,
                    new,
                    crate::minted::Minted::of(before.id.clone(), before.created_at.clone()),
                )
                .map(|_| ())
            })?;
        }
        // The batch gestures of the calendar carry what each release held
        // before (v0.96), so one undo walks all of them back: the pins a
        // range changed, the days a shift moved, the slots a layout booked.
        "release.pinRange" => {
            let changes: Vec<crate::release::PinChange> = from_params(params, "changes")?;
            apply(conn, |tx| {
                crate::release::restore_pins_at(tx, &changes, &at)
            })?;
        }
        "layout.shift" => {
            let moves: Vec<crate::layout::Move> = from_params(params, "moves")?;
            apply(conn, |tx| crate::layout::shift_back_at(tx, &moves, &at))?;
        }
        "layout.apply" => {
            let placements: Vec<crate::layout::Placement> = from_params(params, "placements")?;
            apply(conn, |tx| {
                crate::layout::take_back_at(tx, &placements, &at)?;
                // The works the plan booked said "scheduled"; back in the
                // queue they say what they said before, derived from the
                // facts as the layout's own resync derived it.
                if let Some(profile_id) = entry.profile_id.as_deref() {
                    let config = crate::profile::config_for(tx, profile_id)?;
                    crate::work::status::resync(tx, &config, profile_id)?;
                }
                Ok(())
            })?;
        }

        other => {
            return Err(Error::Internal(format!(
                "`{other}` says it can be undone but nothing here knows how"
            )));
        }
    }

    Ok(())
}

/// The profile an operation was recorded in.
fn profile_of(entry: &Operation) -> Result<String> {
    entry
        .profile_id
        .clone()
        .ok_or_else(|| Error::Internal(format!("`{}` names no profile", entry.kind)))
}

/// Carry out one step of a reversal. A seam rather than a call inline, so
/// every branch above reads the same way whether its domain function returns
/// the row or nothing.
fn apply(conn: &Connection, change: impl FnOnce(&Connection) -> Result<()>) -> Result<()> {
    change(conn)
}

/// Whether this kind makes a row its undo throws into the trash.
fn makes(kind: &str) -> bool {
    made_by(kind).is_some()
}

/// What a creation created: which table, and under which id.
///
/// The id is the one the operation minted — the whole reason `Minted` exists —
/// so undoing a creation reaches exactly the row it made, even in a workspace
/// rebuilt from the log.
fn created(entry: &Operation) -> Result<(crate::trash::Entity, String)> {
    let kind = entry.kind.as_str();
    let entity =
        made_by(kind).ok_or_else(|| Error::Internal(format!("`{kind}` creates nothing")))?;
    Ok((entity, required(&entry.params, "id")?))
}

/// What kind of thing a creation makes.
fn made_by(kind: &str) -> Option<crate::trash::Entity> {
    Some(match kind {
        "work.create" | "work.clone" | "work.bring" => crate::trash::Entity::Work,
        "note.create" => crate::trash::Entity::Note,
        "collection.create" => crate::trash::Entity::Collection,
        "release.create" => crate::trash::Entity::Release,
        "version.create" => crate::trash::Entity::Version,
        "scene.create" => crate::trash::Entity::Scene,
        "cut.create" => crate::trash::Entity::Cut,
        "comment.create" => crate::trash::Entity::Comment,
        "style.create" => crate::trash::Entity::Style,
        "fact.create" => crate::trash::Entity::Fact,
        "term.create" => crate::trash::Entity::Term,
        "idea.create" => crate::trash::Entity::Idea,
        "shelf.create" | "group.create" => crate::trash::Entity::Shelf,
        "playlist.create" => crate::trash::Entity::Playlist,
        "trial.create" => crate::trash::Entity::Trial,
        "card.create" => crate::trash::Entity::Card,
        "score.create" => crate::trash::Entity::Score,
        "focusNote.create" => crate::trash::Entity::FocusNote,
        _ => return None,
    })
}

/// A place in an order the operation must carry.
fn place(params: &Map<String, Value>, key: &str) -> Result<usize> {
    params
        .get(key)
        .and_then(Value::as_u64)
        .and_then(|place| usize::try_from(place).ok())
        .ok_or_else(|| Error::Internal(format!("the operation carries no `{key}`")))
}

/// A string the operation must carry for its kind to mean anything.
fn required(params: &Map<String, Value>, key: &str) -> Result<String> {
    params
        .get(key)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| Error::Internal(format!("the operation carries no `{key}`")))
}

/// The operation's payload, read back into the type the domain function takes.
fn from_params<T: serde::de::DeserializeOwned>(
    params: &Map<String, Value>,
    key: &str,
) -> Result<T> {
    let raw = params
        .get(key)
        .ok_or_else(|| Error::Internal(format!("the operation carries no `{key}`")))?;
    Ok(serde_json::from_value(raw.clone())?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn logged(kind: &str, params: Value) -> Operation {
        Operation {
            seq: 1,
            id: "op".into(),
            device_id: None,
            profile_id: None,
            kind: kind.into(),
            params: params.as_object().cloned().unwrap_or_default(),
            recorded_at: "2026-12-14T00:00:00Z".into(),
            gesture_id: None,
        }
    }

    /// A status or a tier let go before v0.185 did not record what it let
    /// go of: its undo would have nothing to put back, so it is not offered.
    #[test]
    fn a_release_logged_without_what_it_released_is_not_offered() {
        let old_status = logged("work.unpinStatus", serde_json::json!({ "id": "w" }));
        let old_tier = logged("work.unpinTier", serde_json::json!({ "id": "w" }));
        assert!(!carries_before(&old_status));
        assert!(!carries_before(&old_tier));
        let status = logged(
            "work.unpinStatus",
            serde_json::json!({ "id": "w", "beforeStatus": "shelved", "beforePin": null }),
        );
        let tier = logged(
            "work.unpinTier",
            serde_json::json!({ "id": "w", "beforeTier": "hold", "beforeReason": "why" }),
        );
        assert!(carries_before(&status));
        assert!(carries_before(&tier));
        assert!(carries_before(&logged(
            "work.update",
            serde_json::json!({ "id": "w" })
        )));
    }
}
