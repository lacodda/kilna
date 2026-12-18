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
//! * **The stack lives for the session.** Closing the application empties it.
//!   Undoing arbitrarily far back would need an answer to "what about the work
//!   done on top of this since", and the answer is never simple; a promise that
//!   holds for the last thing you did is one a person can rely on. Deletion is
//!   safe regardless — it goes to the trash, which forgets nothing.
//! * **An undo is itself an operation.** It is recorded like any other change,
//!   so the log stays a complete account of how the database got here. What it
//!   is not is undoable in turn: pressing undo twice takes back the two things
//!   before it, not its own effect.

use rusqlite::Connection;
use serde_json::{Map, Value};

use crate::error::{Error, Result};
use crate::operation::{self, Intent, Operation};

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
}

/// The last operation that can be taken back, if there is one.
///
/// Reads the log rather than a stack in memory, so a second window — or a
/// command run while the panel was open — cannot leave the offer pointing at
/// something that is no longer last.
pub fn last(conn: &Connection) -> Result<Option<Undoable>> {
    let gesture = last_gesture(conn)?;
    let Some(entry) = gesture.first() else {
        return Ok(None);
    };

    // Only the newest gesture is ever offered. Looking further back for
    // something reversible would offer to take back an edit with later work
    // sitting on top of it, which is the question the session-deep stack exists
    // to avoid asking — see the module note.
    //
    // An undo is not itself undoable either: offering that would be a redo
    // wearing the same button, and pressing undo twice would oscillate instead
    // of walking back.
    //
    // And a gesture is taken back whole or not at all (v0.114): one operation
    // of it that cannot be reversed withdraws the offer, rather than leaving
    // half of what was asked for standing.
    if gesture.iter().any(|one| {
        one.kind.starts_with(UNDO_PREFIX) || !reversible(&one.kind) || !carries_before(one)
    }) {
        return Ok(None);
    }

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
        None => (format!("undo.{}", entry.kind), describing(entry), false),
    };
    Ok(Some(Undoable {
        operation_id: entry.id.clone(),
        action,
        params,
        also: gesture.len() - 1,
        whole,
    }))
}

/// The operations of the newest gesture, newest first: the last operation,
/// and whatever was recorded in the same unit of work with it.
fn last_gesture(conn: &Connection) -> Result<Vec<Operation>> {
    let Some(entry) = operation::latest(conn, 1)?.into_iter().next() else {
        return Ok(Vec::new());
    };
    match entry.gesture_id.as_deref() {
        Some(gesture_id) => operation::of_gesture(conn, gesture_id),
        None => Ok(vec![entry]),
    }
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
            | "entity.discard"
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
            | "file.moveAll"
            | "asset.markCandidates"
            | "media.move"
            | "file.merge"
            | "term.create"
            | "term.update"
            | "term.link"
            | "term.unlink"
            | "shelf.create"
            | "shelf.rename"
            | "shelf.move"
            | "shelf.add"
            | "shelf.remove"
            | "repeat.keep"
            | "repeat.unkeep"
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
            | "workPlan.create"
            | "workPlan.update"
            | "workPlan.delete"
            | "take.dismiss"
            | "release.pinRange"
            | "layout.apply"
            | "layout.shift"
    )
}

/// Whether an operation carries what its undo puts back. Letting a status or
/// a tier go is taken back since v0.185, when it began to record what it let
/// go of; one logged before cannot be.
fn carries_before(entry: &Operation) -> bool {
    match entry.kind.as_str() {
        "work.unpinStatus" => entry.params.contains_key("beforeStatus"),
        "work.unpinTier" => entry.params.contains_key("beforeTier"),
        _ => true,
    }
}

/// Values the sentence about this operation interpolates.
fn describing(entry: &Operation) -> Map<String, Value> {
    let mut params = Map::new();
    for key in ["title", "entity"] {
        if let Some(value) = entry.params.get(key) {
            params.insert(key.to_owned(), value.clone());
        }
    }
    params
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
        let gesture = last_gesture(conn)?;
        let whole = gesture.len() > 1;

        // The undo is stamped with a moment of its own rather than the one
        // it takes back: it is a thing that happens now, and a row claiming
        // it was last touched before the edit it reverses would be lying
        // about its own history.
        let at = crate::time::now();

        // Newest first: what was made last is unmade first, as it was built
        // on what came before it.
        for entry in &gesture {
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
        }
        Ok(offer)
    })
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
        // A shelf goes back to the name it had and the place it stood.
        "shelf.rename" => {
            let id = required(params, "id")?;
            let before = required(params, "before")?;
            apply(conn, |tx| {
                crate::shelf::rename_at(tx, &id, &before, &at).map(|_| ())
            })?;
        }
        "shelf.move" => {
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
        "shelf.add" => {
            let shelf_id = required(params, "shelfId")?;
            let note_id = required(params, "noteId")?;
            apply(conn, |tx| {
                crate::shelf::remove(tx, &shelf_id, &note_id).map(|_| ())
            })?;
        }
        "shelf.remove" => {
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
                crate::actions::file::rename_back(tx, &from, &to, &names)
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
        "file.renameAll" | "file.moveAll" => {
            let renamed: Vec<crate::actions::file::Renamed> = from_params(params, "renamed")?;
            apply(conn, |tx| {
                crate::actions::file::rename_all_back(tx, &renamed)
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
        "work.create" | "work.clone" | "work.bring" | "note.create" | "collection.create"
        | "release.create" | "version.create" | "scene.create" | "cut.create"
        | "comment.create" | "style.create" | "fact.create" | "term.create" | "idea.create"
        | "shelf.create" | "trial.create" | "card.create" => {
            let (entity, id) = created(entry)?;
            crate::trash::discard_minted(
                conn,
                entity,
                &id,
                crate::minted::Minted::of(minted_ids.next(), at.clone()),
            )?;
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

        // Undoing a deletion is the restore the trash already knows how to do.
        // The entry it names is the one the discard minted.
        "entity.discard" => {
            let entry_id = required(params, "id")?;
            crate::trash::restore(conn, &entry_id)?;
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

/// Carry out one step of a reversal. A seam rather than a call inline, so
/// every branch above reads the same way whether its domain function returns
/// the row or nothing.
fn apply(conn: &Connection, change: impl FnOnce(&Connection) -> Result<()>) -> Result<()> {
    change(conn)
}

/// What a creation created: which table, and under which id.
///
/// The id is the one the operation minted — the whole reason `Minted` exists —
/// so undoing a creation reaches exactly the row it made, even in a workspace
/// rebuilt from the log.
fn created(entry: &Operation) -> Result<(crate::trash::Entity, String)> {
    let entity = match entry.kind.as_str() {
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
        "shelf.create" => crate::trash::Entity::Shelf,
        "trial.create" => crate::trash::Entity::Trial,
        "card.create" => crate::trash::Entity::Card,
        other => return Err(Error::Internal(format!("`{other}` creates nothing"))),
    };
    Ok((entity, required(&entry.params, "id")?))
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
