//! Rebuilding a workspace by replaying its operations log.
//!
//! The property this exists to make testable: a database is the sum of the
//! operations that made it, so playing them into an empty workspace produces
//! the same rows. It is the one check that tells a complete log from a
//! plausible one — a missing operation is invisible at the moment it is not
//! written, and shows up only as data that disagrees with itself, much later.
//!
//! Replaying is not an ordinary path through the application. It supplies the
//! ids and timestamps the first run generated (see [`crate::minted`]) instead
//! of minting new ones, and it does not journal, because the journal is a feed
//! a person has already read.
//!
//! Two things it must get right, and both were found by running it rather than
//! by reasoning about it:
//!
//! * **A moment belongs to the gesture, not to the replay.** Every operation
//!   carries the instant its first run used, and the domain functions take it
//!   through the seams. A batch shares one instant across all the rows it
//!   touched, because one gesture happened once — minting a timestamp per row
//!   would put values in the database that the log has no field to hold.
//! * **A derived column is recomputed, not replayed.** `work.status` is a
//!   conclusion drawn from a work's releases and scores, so it is not in the
//!   log and must not be: the same fact stored twice is two facts that can
//!   disagree. [`restate`] recomputes it after each operation, exactly as the
//!   commands do — without it, a rebuild is right in every table and wrong in
//!   the one column a person reads.
//!
//! What a replay refuses to do is guess. A missing value is an error naming the
//! operation, never a fresh one invented in its place: a row rebuilt under an
//! id nothing else names would look original and be wrong, which is the failure
//! this whole scheme exists to prevent. A kind this build does not know is the
//! one soft case — reported as `unknown`, because meeting a newer log is not a
//! fault, and saying so beats a database quietly missing what those operations
//! did.
//!
use rusqlite::Connection;
use serde_json::{Map, Value};

use crate::error::{Error, Result};
use crate::minted::Minted;
use crate::operation::{self, Operation};
use crate::work::version;
use crate::{collection, focus, link, note, profile, release, scene, score, trash, work};

/// What a replay did, and what it could not do.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// Operations played back into the database.
    pub applied: usize,
    /// Operations whose kind this build does not know how to replay, with the
    /// kind named. A log written by a newer build reaches an older one this
    /// way, and saying so is better than silently producing a database that is
    /// missing whatever those operations did.
    pub unknown: Vec<String>,
}

/// Play every operation in `from` into `into`, in the order they happened.
///
/// `into` must be an empty workspace at the current schema version — the point
/// is to rebuild, not to merge, and replaying onto existing rows would collide
/// on ids that are supposed to collide.
pub fn rebuild(from: &Connection, into: &mut Connection) -> Result<Report> {
    let operations = operation::all(from)?;
    let mut report = Report::default();
    // An undo names the operation it took back by id, and reverses it from
    // what that operation recorded.
    let by_id: std::collections::HashMap<&str, &Operation> = operations
        .iter()
        .map(|entry| (entry.id.as_str(), entry))
        .collect();

    for entry in &operations {
        let applied = if entry.kind.starts_with(crate::undo::UNDO_PREFIX) {
            take_back(into, entry, &by_id)
        } else if entry.kind.starts_with(crate::undo::REDO_PREFIX) {
            do_again(into, entry, &by_id)
        } else {
            apply(into, entry)
        };
        match applied {
            Ok(true) => {
                report.applied += 1;
                restate(into, entry)?;
            }
            Ok(false) => {
                if !report.unknown.contains(&entry.kind) {
                    report.unknown.push(entry.kind.clone());
                }
            }
            Err(cause) => {
                return Err(Error::Internal(format!(
                    "operation `{}` ({}) could not be replayed: {cause}",
                    entry.kind, entry.id
                )));
            }
        }
    }

    Ok(report)
}

/// Replay an undo: reverse the operation it names, at the moment and under
/// the ids the undo recorded (v0.114).
///
/// `false` - reported as unknown - when the log does not hold the operation
/// it took back, which no complete log does.
fn take_back(
    conn: &Connection,
    entry: &Operation,
    by_id: &std::collections::HashMap<&str, &Operation>,
) -> Result<bool> {
    let Some(taken) = entry
        .params
        .get("operation")
        .and_then(Value::as_str)
        .and_then(|id| by_id.get(id))
    else {
        return Ok(false);
    };
    let at = required(&entry.params, "at")?;
    // An undo logged before v0.114 recorded no seed: its trash entries are
    // minted afresh, as they were then, and a restore of one by id will not
    // find it - the hole that version closed for every undo since.
    let seed = entry
        .params
        .get("id")
        .and_then(Value::as_str)
        .map_or_else(|| uuid::Uuid::new_v4().to_string(), str::to_owned);
    // A profile that was moved onto another base answers to the new one's key
    // now, not to the one the move was logged under.
    if matches!(taken.kind.as_str(), "profile.rebase" | "profile.renew") {
        let footing = |name: &str| -> Result<profile::Footing> {
            let raw = taken.params.get(name).cloned().unwrap_or_default();
            Ok(serde_json::from_value(raw)?)
        };
        let moved = footing("footing")?.key;
        let id = named_profile(conn, &moved)?;
        footing("before")?.write_at(conn, &id, &at)?;
        return Ok(true);
    }
    // The profile as this workspace knows it: the id in the log belongs to
    // the workspace the log came from.
    let mut taken = (*taken).clone();
    if taken.params.contains_key("profile") {
        taken.profile_id = Some(workspace_profile(conn, &taken.params)?);
    }
    // What was done on the disk was undone there: the log holds nothing of
    // it to take back, and the disk it was done on is not this one (v0.192
    // - an undone rename of a file stopped the whole rebuild before).
    if PAST_THE_LOG.contains(&taken.kind.as_str()) {
        return Ok(true);
    }
    // A profile's edit is taken back in the profile this workspace knows
    // by its key; a move of the media folder only as far as its templates.
    if matches!(taken.kind.as_str(), "profile.update" | "media.move") {
        if let Some(raw) = taken.params.get("before") {
            let id = profile_of(conn, &taken.params)?;
            let before: crate::profile::config::ProfileConfig =
                serde_json::from_value(raw.clone())?;
            crate::profile::update_config_at(conn, &id, &before, &at)?;
        }
        return Ok(true);
    }
    crate::undo::reverse(conn, &taken, &at, &mut crate::undo::Ids::from_seed(&seed))?;
    Ok(true)
}

/// Replay a redo: do again the operation it names, out of the trash entry the
/// undo it answers made (v1.9.3). `false` when the log does not hold the two.
fn do_again(
    conn: &Connection,
    entry: &Operation,
    by_id: &std::collections::HashMap<&str, &Operation>,
) -> Result<bool> {
    let find = |key: &str| {
        let id = entry.params.get(key).and_then(Value::as_str)?;
        by_id.get(id)
    };
    let (Some(taken), Some(undo)) = (find("operation"), find("undo")) else {
        return Ok(false);
    };
    crate::undo::again::repeat(conn, taken, undo, &required(&entry.params, "at")?)?;
    Ok(true)
}

/// Operations whose whole effect lies with the files - their names, their
/// places, the rows that point at them - which the log does not carry: a
/// replay plays them, and their undos, as nothing.
pub(crate) const PAST_THE_LOG: &[&str] = &[
    "asset.attach",
    "scene.attachFrame",
    "style.attachReference",
    "asset.setRole",
    "asset.chooseCover",
    "asset.rename",
    "asset.moveToFolder",
    "asset.relink",
    "file.rename",
    "file.merge",
    "file.renameAll",
    "file.renameChosen",
    "file.moveAll",
    "asset.markCandidates",
];

/// Bring derived statuses back in line, the way the command that recorded this
/// operation did.
///
/// `work.status` is a conclusion drawn from a work's releases and scores, not a
/// decision anyone made, so the log does not carry it — and must not, or the
/// same fact would be stored in two places that can disagree. Every command that
/// changes one of those facts calls `restate` afterwards; a replay that skipped
/// it rebuilds every table correctly and leaves the one column a person actually
/// reads showing what the work was before its release went out.
///
/// The moment comes from the operation, never from the clock — both a stamping
/// operation and a minting one carry it under `at`. A status recomputed at the
/// hour of the rebuild would stamp `updated_at` with a time that never happened.
///
/// Recomputing the whole profile rather than the works this operation touched is
/// deliberate. `resync_at` writes only where the derivation disagrees with the
/// stored word, so the result matches calling `refresh` on each affected work —
/// without this module keeping its own copy of which command touches which work,
/// a copy that would go quietly stale.
fn restate(conn: &Connection, entry: &Operation) -> Result<()> {
    let Some(at) = entry.params.get("at").and_then(Value::as_str) else {
        // No moment: an operation that changed no fact a status is derived from.
        return Ok(());
    };
    // Resolved through the key, not through `entry.profile_id`: that id belongs
    // to the workspace the log came from, and this one mints its own.
    // A profile moved onto another base answers to the new one's key.
    let moved = matches!(entry.kind.as_str(), "profile.rebase" | "profile.renew")
        .then(|| entry.params.get("footing").and_then(|to| to.get("key")))
        .flatten()
        .and_then(Value::as_str);
    let profile_id = match moved {
        Some(key) => named_profile(conn, key)?,
        None => workspace_profile(conn, &entry.params)?,
    };

    let config = crate::profile::config_for(conn, &profile_id)?;
    crate::work::status::resync_at(conn, &config, &profile_id, at)?;
    Ok(())
}

/// Apply one operation. `false` means this build does not know the kind.
///
/// Two kinds are deliberately absent from the match below rather than made to
/// look replayable: see the module-level list of what a replay cannot yet
/// rebuild byte-for-byte, in the doc comment on [`rebuild`].
pub(crate) fn apply(conn: &Connection, entry: &Operation) -> Result<bool> {
    let params = &entry.params;

    match entry.kind.as_str() {
        "work.create" => {
            let profile_id = workspace_profile(conn, params)?;
            let new = from_params(params, "work")?;
            work::create_minted(conn, &profile_id, new, minted(params)?)?;
        }

        // A clone makes its rows under ids drawn from the work's since
        // v0.230; one logged before minted its own, and a replay that made
        // new ones would look rebuilt and be wrong - so it is not replayed.
        "work.clone" => {
            if params.get("ids").and_then(Value::as_str) != Some(crate::clone::DRAWN) {
                return Ok(false);
            }
            let source = required(params, "workId")?;
            let title = required(params, "title")?;
            crate::clone::clone_work_minted(conn, &source, &title, minted(params)?)?;
        }

        // A work brought in carries its parcel since v0.230, as it landed;
        // one logged before carried only its id, and the file it came from
        // is not the log's. Its files are left out, as every file is.
        "work.bring" => {
            let Some(parcel) = params.get("parcel") else {
                return Ok(false);
            };
            let parcel: crate::exchange::parcel::Parcel = serde_json::from_value(parcel.clone())?;
            let profile_id = workspace_profile(conn, params)?;
            crate::exchange::parcel::land(
                conn,
                &profile_id,
                None,
                &parcel,
                &mut crate::exchange::parcel::NoFiles,
            )?;
        }

        "work.update" => {
            let id = required(params, "id")?;
            let mut patch: work::WorkPatch = from_params(params, "patch")?;
            // A work's fields merge by key since v0.82. An entry logged
            // before replaced them whole, and replays as it did live only
            // with the fields it dropped spelled out - see
            // `work::spell_out_removals`.
            if let Some(fields) = patch.meta.as_mut() {
                let held = params.get("before").and_then(|before| before.get("meta"));
                work::spell_out_removals(fields, held);
            }
            let at = required(params, "at")?;
            work::update_at(conn, &id, patch, &at)?;
        }

        "work.pinTier" => {
            let id = required(params, "id")?;
            let tier = required(params, "tier")?;
            let reason = required(params, "reason")?;
            let at = required(params, "at")?;
            work::pin_tier_at(conn, &id, &tier, &reason, &at)?;
        }

        "work.unpinTier" => {
            let id = required(params, "id")?;
            let at = required(params, "at")?;
            work::unpin_tier_at(conn, &id, &at)?;
        }

        "work.unpinStatus" => {
            let profile_id = workspace_profile(conn, params)?;
            let config = profile::config_for(conn, &profile_id)?;
            let id = required(params, "id")?;
            let at = required(params, "at")?;
            work::status::unpin_at(conn, &config, &id, &at)?;
        }

        "work.setStatusBatch" => {
            let work_ids: Vec<String> = from_params(params, "workIds")?;
            let status = required(params, "status")?;
            let at = required(params, "at")?;
            // One gesture moved every listed work at once — replayed the same
            // way, in a loop, so the batch lands on the same rows it did live.
            for work_id in &work_ids {
                let patch = work::WorkPatch {
                    status: Some(status.clone()),
                    ..work::WorkPatch::default()
                };
                work::update_at(conn, work_id, patch, &at)?;
            }
        }

        // Each work's marks as the batch left them (v0.139).
        "work.markBatch" => {
            let changes: Vec<crate::actions::work::MarkChange> = from_params(params, "changes")?;
            let at = required(params, "at")?;
            for change in changes {
                let patch = work::WorkPatch {
                    marks: Some(change.after),
                    ..work::WorkPatch::default()
                };
                work::update_at(conn, &change.id, patch, &at)?;
            }
        }

        // The codes the batch gave, given again: counting again over a
        // workspace that has moved on would hand out others (ADR 0059).
        "work.number" => {
            let field = required(params, "field")?;
            let given: Vec<work::numbering::Given> = from_params(params, "given")?;
            let at = required(params, "at")?;
            work::numbering::give_at(conn, &field, &given, &at)?;
        }

        "status.resync" => {
            let profile_id = workspace_profile(conn, params)?;
            let config = profile::config_for(conn, &profile_id)?;
            let at = required(params, "at")?;
            work::status::resync_at(conn, &config, &profile_id, &at)?;
        }

        "version.create" => {
            let work_id = required(params, "workId")?;
            let new = from_params(params, "version")?;
            version::create_minted(conn, &work_id, new, minted(params)?)?;
        }

        "note.create" => {
            let profile_id = workspace_profile(conn, params)?;
            let new = from_params(params, "note")?;
            note::create_minted(conn, &profile_id, new, minted(params)?)?;
        }

        "note.update" => {
            let id = required(params, "id")?;
            let patch = from_params(params, "patch")?;
            let at = required(params, "at")?;
            note::update_at(conn, &id, patch, &at)?;
        }

        "note.retag" => {
            let profile_id = workspace_profile(conn, params)?;
            let from = required(params, "from")?;
            let to = params.get("to").and_then(Value::as_str);
            let at = required(params, "at")?;
            note::retag_at(conn, &profile_id, &from, to, &at)?;
        }

        "comment.create" => {
            let profile_id = workspace_profile(conn, params)?;
            let new = from_params(params, "comment")?;
            crate::comment::create_minted(conn, &profile_id, new, minted(params)?)?;
        }

        "comment.update" => {
            let id = required(params, "id")?;
            let patch = from_params(params, "patch")?;
            let at = required(params, "at")?;
            crate::comment::update_at(conn, &id, patch, &at)?;
        }

        "idea.create" => {
            let profile_id = workspace_profile(conn, params)?;
            let new = from_params(params, "idea")?;
            crate::cover::idea::create_minted(conn, &profile_id, new, minted(params)?)?;
        }

        "idea.update" => {
            let id = required(params, "id")?;
            let patch = from_params(params, "patch")?;
            let at = required(params, "at")?;
            crate::cover::idea::update_at(conn, &id, patch, &at)?;
        }

        "trial.create" => {
            let profile_id = workspace_profile(conn, params)?;
            let new = from_params(params, "trial")?;
            crate::lab::trial::create_minted(conn, &profile_id, new, minted(params)?)?;
        }

        "trial.update" => {
            let id = required(params, "id")?;
            let patch = from_params(params, "patch")?;
            let at = required(params, "at")?;
            crate::lab::trial::update_at(conn, &id, patch, &at)?;
        }

        "card.create" => {
            let profile_id = workspace_profile(conn, params)?;
            let new = from_params(params, "card")?;
            crate::board::create_minted(conn, &profile_id, new, minted(params)?)?;
        }

        "card.update" => {
            let id = required(params, "id")?;
            let patch = from_params(params, "patch")?;
            let at = required(params, "at")?;
            crate::board::update_at(conn, &id, patch, &at)?;
        }

        "card.arrange" => {
            let work_id = required(params, "workId")?;
            let board = required(params, "board")?;
            let order: Vec<crate::board::Placed> = from_params(params, "order")?;
            let at = required(params, "at")?;
            crate::board::arrange(conn, &work_id, &board, &order, &at)?;
        }

        "note.promote" => {
            let profile_id = workspace_profile(conn, params)?;
            let id = required(params, "id")?;
            let promotion = from_params(params, "promotion")?;
            let at = required(params, "at")?;
            let work = Minted::of(required(params, "workId")?, at);
            note::promote(conn, &profile_id, &id, promotion, work)?;
        }

        "style.create" => {
            let profile_id = workspace_profile(conn, params)?;
            let new = from_params(params, "brick")?;
            crate::style_brick::create_minted(conn, &profile_id, new, minted(params)?)?;
        }

        "profile.update" => {
            let id = profile_of(conn, params)?;
            let config: crate::profile::config::ProfileConfig = from_params(params, "config")?;
            let at = required(params, "at")?;
            crate::profile::update_config_at(conn, &id, &config, &at)?;
        }

        "profile.rebase" | "profile.renew" => {
            let id = profile_of(conn, params)?;
            let footing: crate::profile::Footing = from_params(params, "footing")?;
            footing.write_at(conn, &id, &required(params, "at")?)?;
        }

        "style.update" => {
            let id = required(params, "id")?;
            let patch = from_params(params, "patch")?;
            let at = required(params, "at")?;
            crate::style_brick::update_at(conn, &id, patch, &at)?;
        }

        "version.edit" => {
            let id = required(params, "id")?;
            let body = required(params, "body")?;
            let at = required(params, "at")?;
            version::update_body_at(conn, &id, &body, &at)?;
        }

        "version.setMain" => {
            let work_id = required(params, "workId")?;
            let id = required(params, "id")?;
            let at = required(params, "at")?;
            version::set_main_at(conn, &work_id, &id, &at)?;
        }

        "finding.dismiss" => {
            let profile_id = workspace_profile(conn, params)?;
            let key = from_params(params, "key")?;
            let at = required(params, "at")?;
            focus::dismiss_at(conn, &profile_id, &key, &at)?;
        }

        "finding.restore" => {
            let profile_id = workspace_profile(conn, params)?;
            let key = from_params(params, "key")?;
            focus::restore(conn, &profile_id, &key)?;
        }

        "phrase.setAside" => {
            let profile_id = workspace_profile(conn, params)?;
            let composition = required(params, "composition")?;
            let phrases: Vec<String> = from_params(params, "phrases")?;
            let at = required(params, "at")?;
            crate::phrase::aside::set_at(conn, &profile_id, &composition, &phrases, &at)?;
        }

        "phrase.bringBack" => {
            let profile_id = workspace_profile(conn, params)?;
            let composition = required(params, "composition")?;
            let phrases: Vec<String> = from_params(params, "phrases")?;
            crate::phrase::aside::bring_back(conn, &profile_id, &composition, &phrases)?;
        }

        "phrase.dnaOut" => {
            let profile_id = workspace_profile(conn, params)?;
            let composition = required(params, "composition")?;
            let phrases: Vec<String> = from_params(params, "phrases")?;
            let at = required(params, "at")?;
            crate::phrase::dna::take_out_at(conn, &profile_id, &composition, &phrases, &at)?;
        }

        "phrase.dnaBack" => {
            let profile_id = workspace_profile(conn, params)?;
            let composition = required(params, "composition")?;
            let phrases: Vec<String> = from_params(params, "phrases")?;
            crate::phrase::dna::bring_back(conn, &profile_id, &composition, &phrases)?;
        }

        "focusNote.create" => {
            let profile_id = workspace_profile(conn, params)?;
            let new = from_params(params, "note")?;
            focus::add_note_minted(conn, &profile_id, new, minted(params)?)?;
        }

        "focusNote.update" => {
            let id = required(params, "id")?;
            let patch = from_params(params, "patch")?;
            let at = required(params, "at")?;
            focus::update_note_at(conn, &id, patch, &at)?;
        }

        "focusNote.reorder" => {
            let profile_id = workspace_profile(conn, params)?;
            let order: Vec<String> = from_params(params, "order")?;
            focus::reorder_notes(conn, &profile_id, &order)?;
        }

        "focusNote.delete" => {
            let id = required(params, "id")?;
            focus::delete_note(conn, &id)?;
        }

        "score.create" => {
            let work_id = required(params, "workId")?;
            let new = from_params(params, "score")?;
            score::create_minted(conn, &work_id, new, minted(params)?)?;
        }

        "release.create" => {
            let new = from_params(params, "release")?;
            release::create_minted(conn, new, minted(params)?)?;
        }

        "release.update" => {
            let id = required(params, "id")?;
            let patch = from_params(params, "patch")?;
            let at = required(params, "at")?;
            release::update_at(conn, &id, patch, &at)?;
        }

        "release.schedule" => {
            let id = required(params, "id")?;
            let slot = required(params, "slot")?;
            let at = required(params, "at")?;
            release::schedule_at(conn, &id, &slot, &at)?;
        }

        "release.setSlotPin" => {
            let id = required(params, "id")?;
            let pinned = params
                .get("pinned")
                .and_then(Value::as_bool)
                .ok_or_else(|| Error::Internal("the operation carries no `pinned`".into()))?;
            let at = required(params, "at")?;
            release::set_slot_pin_at(conn, &id, pinned, &at)?;
        }

        "release.unschedule" => {
            let id = required(params, "id")?;
            let at = required(params, "at")?;
            release::unschedule_at(conn, &id, &at)?;
        }

        "release.unscheduleBatch" => {
            let release_ids: Vec<String> = from_params(params, "releaseIds")?;
            let at = required(params, "at")?;
            // One gesture took every listed release off the calendar at once —
            // replayed the same way, in a loop.
            for release_id in &release_ids {
                release::unschedule_at(conn, release_id, &at)?;
            }
        }

        "release.markReleasedBatch" => {
            let release_ids: Vec<String> = from_params(params, "releaseIds")?;
            let at = required(params, "at")?;
            // Each on the day it was booked for, which the row still holds
            // when the batch is replayed: the mark does not move the day.
            for release_id in &release_ids {
                let day: Option<String> = conn.query_row(
                    "SELECT scheduled_at FROM release WHERE id = ?1",
                    rusqlite::params![release_id],
                    |row| row.get(0),
                )?;
                let day = day.map(|day| day.get(..10).unwrap_or(&day).to_owned());
                release::mark_released_at(conn, release_id, None, day, &at)?;
            }
        }

        "release.markReleased" => {
            let id = required(params, "id")?;
            let url = params.get("url").and_then(Value::as_str).map(str::to_owned);
            let on_day = params
                .get("on_day")
                .and_then(Value::as_str)
                .map(str::to_owned);
            let at = required(params, "at")?;
            // The door its link named, when the mark moved it (v0.97).
            if let Some(door) = params.get("kind").and_then(Value::as_str) {
                release::update_at(
                    conn,
                    &id,
                    release::ReleasePatch {
                        kind: Some(door.to_owned()),
                        ..release::ReleasePatch::default()
                    },
                    &at,
                )?;
            }
            release::mark_released_at(conn, &id, url, on_day, &at)?;
        }

        "release.unmarkReleased" => {
            let id = required(params, "id")?;
            let at = required(params, "at")?;
            release::unmark_released_at(conn, &id, &at)?;
        }

        "collection.create" => {
            let profile_id = workspace_profile(conn, params)?;
            let new = from_params(params, "collection")?;
            collection::create_minted(conn, &profile_id, new, minted(params)?)?;
        }

        "collection.update" => {
            let id = required(params, "id")?;
            let mut patch: collection::CollectionPatch = from_params(params, "patch")?;
            // Merged by key since v0.179; an entry from before replaced the
            // fields whole, and replays as it did live - see `work.update`.
            if let Some(fields) = patch.meta.as_mut() {
                let held = params.get("before").and_then(|before| before.get("meta"));
                work::spell_out_removals(fields, held);
            }
            let at = required(params, "at")?;
            collection::update_at(conn, &id, patch, &at)?;
        }

        "collection.setContents" => {
            let id = required(params, "id")?;
            let work_ids: Vec<String> = from_params(params, "workIds")?;
            let at = required(params, "at")?;
            collection::set_contents_at(conn, &id, &work_ids, &at)?;
        }

        // The log carries only the works that went in: those already there
        // were passed over, and appending them again would reorder the album.
        "collection.add" => {
            let id = required(params, "id")?;
            let work_ids: Vec<String> = from_params(params, "workIds")?;
            let at = required(params, "at")?;
            collection::append_at(conn, &id, &work_ids, &at)?;
        }

        "link.create" => {
            let profile_id = workspace_profile(conn, params)?;
            let new = from_params(params, "link")?;
            let created = link::create_minted(conn, &profile_id, new, minted(params)?)?;
            if let Some(number) = params.get("ordinal").and_then(serde_json::Value::as_i64) {
                crate::ordinal::write(conn, &created.work_id, number)?;
            }
        }

        "link.delete" => {
            let id = required(params, "id")?;
            link::delete(conn, &id)?;
        }

        "scene.create" => {
            let profile_id = workspace_profile(conn, params)?;
            let new = from_params(params, "scene")?;
            scene::create_minted(conn, &profile_id, new, minted(params)?)?;
        }

        "scene.update" => {
            let id = required(params, "id")?;
            let patch = from_params(params, "patch")?;
            let at = required(params, "at")?;
            scene::update_at(conn, &id, patch, &at)?;
        }

        "cut.create" => {
            let profile_id = workspace_profile(conn, params)?;
            let new = from_params(params, "cut")?;
            crate::cut::create_minted(conn, &profile_id, new, minted(params)?)?;
        }

        "cut.update" => {
            let id = required(params, "id")?;
            let patch = from_params(params, "patch")?;
            crate::cut::update(conn, &id, patch)?;
        }

        // The order is replayed against the splice that is there, for the
        // reason `scene.renumber` gives: a workspace rebuilt from the log has
        // every stretch the log made, and one that has since lost a stretch is
        // not reordered against a list naming it — `reorder` refuses that
        // rather than numbering half of the splice.
        "cut.reorder" => {
            let work_id = required(params, "workId")?;
            let ids: Vec<String> = from_params(params, "ids")?;
            let present: Vec<String> = crate::cut::for_work(conn, &work_id)?
                .into_iter()
                .map(|cut| cut.id)
                .collect();
            if ids.len() == present.len() && present.iter().all(|id| ids.contains(id)) {
                crate::cut::reorder(conn, &work_id, &ids)?;
            }
        }

        "scene.time" => {
            let work_id = required(params, "workId")?;
            let at = required(params, "at")?;
            scene::time_board_at(conn, &work_id, &at)?;
        }

        // The order is replayed against the board that is there. A workspace
        // rebuilt from the log has every scene the log made, so the list will
        // name them all; a board that has since lost one is not renumbered
        // against a list that names a scene it no longer has, because
        // `renumber` refuses that rather than numbering half of it.
        "scene.renumber" => {
            let work_id = required(params, "workId")?;
            let ids: Vec<String> = from_params(params, "ids")?;
            let at = required(params, "at")?;
            let present: Vec<String> = scene::for_work(conn, &work_id)?
                .into_iter()
                .map(|scene| scene.id)
                .collect();
            let kept: Vec<String> = ids.into_iter().filter(|id| present.contains(id)).collect();
            if kept.len() == present.len() {
                scene::renumber(conn, &work_id, &kept, &at)?;
            }
        }

        // An asset is not replayed: the row names a file in the workspace's
        // own directory, and a rebuild from the log has the log, not the
        // bytes. Replaying the copy would need the source path to still hold
        // what it held then — see the module note on what is left out.
        //
        // Hanging a frame on a scene carries a file, so it is left out for
        // the same reason. What it decides about frames already there is
        // not: an order and a verdict are the person's judgement, and a
        // board rebuilt without them would come back shuffled and undecided.
        "asset.attach" | "asset.detach" | "scene.attachFrame" | "scene.detachFrame" => {}

        "scene.selectFrame" => {
            let id = required(params, "id")?;
            // The frame is gone when its file was never replayed; the
            // verdict it carried has nothing left to sit on.
            if crate::scene_frame::get(conn, &id)?.is_some() {
                crate::scene_frame::select(conn, &id)?;
            }
        }

        "scene.clearFrame" => {
            let scene_id = required(params, "sceneId")?;
            crate::scene_frame::clear_selection(conn, &scene_id, &material_kind(params))?;
        }

        "scene.reorderFrames" => {
            let scene_id = required(params, "sceneId")?;
            let ids: Vec<String> = from_params(params, "ids")?;
            // Frames whose files were not replayed are not there to order;
            // ordering what remains keeps the rest in the sequence chosen.
            let kind = material_kind(params);
            let present: Vec<String> = crate::scene_frame::of_kind(conn, &scene_id, &kind)?
                .into_iter()
                .map(|frame| frame.id)
                .collect();
            let kept: Vec<String> = ids.into_iter().filter(|id| present.contains(id)).collect();
            if kept.len() == present.len() {
                crate::scene_frame::reorder(conn, &scene_id, &kind, &kept)?;
            }
        }

        "scene.attachNote" => {
            let scene_id = required(params, "sceneId")?;
            let note_id = required(params, "noteId")?;
            crate::scene_note::attach_minted(conn, &scene_id, &note_id, minted(params)?)?;
        }

        "scene.detachNote" => {
            let scene_id = required(params, "sceneId")?;
            let note_id = required(params, "noteId")?;
            crate::scene_note::detach(conn, &scene_id, &note_id)?;
        }

        "scene.frame" => {
            let work_id = required(params, "workId")?;
            let role = required(params, "role")?;
            let at = required(params, "at")?;
            let ids: Vec<String> = from_params(params, "ids")?;
            // The ids the first run minted, so the rebuilt board is the same
            // board — see `Minted` on why a replacement is refused instead.
            let minted: Vec<crate::minted::Minted> = ids
                .into_iter()
                .map(|id| crate::minted::Minted::of(id, at.clone()))
                .collect();
            scene::frame_from_text(conn, &work_id, &role, &minted)?;
        }

        // The register of repeats (ADR 0044): terms, and the works named as
        // carrying them.
        "term.create" => {
            let profile_id = workspace_profile(conn, params)?;
            let new = from_params(params, "term")?;
            crate::register::create_minted(conn, &profile_id, new, minted(params)?)?;
        }

        "term.update" => {
            let id = required(params, "id")?;
            let patch = from_params(params, "patch")?;
            let at = required(params, "at")?;
            crate::register::update_at(conn, &id, patch, &at)?;
        }

        "term.link" => {
            let term_id = required(params, "termId")?;
            let work_id = required(params, "workId")?;
            crate::register::link_minted(conn, &term_id, &work_id, minted(params)?)?;
        }

        "term.unlink" => {
            let term_id = required(params, "termId")?;
            let work_id = required(params, "workId")?;
            crate::register::unlink(conn, &term_id, &work_id)?;
        }

        // The playlists (ADR 0146): made, edited, put in order, and the
        // releases put in them, taken out and arranged.
        "playlist.create" => {
            let profile_id = workspace_profile(conn, params)?;
            let new = from_params(params, "playlist")?;
            crate::playlist::create_minted(conn, &profile_id, new, minted(params)?)?;
        }

        "playlist.update" => {
            let id = required(params, "id")?;
            let patch = from_params(params, "patch")?;
            let at = required(params, "at")?;
            crate::playlist::update_at(conn, &id, patch, &at)?;
        }

        "playlist.move" => {
            let id = required(params, "id")?;
            let at = required(params, "at")?;
            crate::playlist::move_to_at(conn, &id, place(params, "index")?, &at)?;
        }

        "playlist.add" => {
            let playlist_id = required(params, "playlistId")?;
            let release_id = required(params, "releaseId")?;
            let minted = minted(params)?;
            crate::playlist::add_minted(conn, &playlist_id, &release_id, None, minted)?;
        }

        "playlist.remove" => {
            let playlist_id = required(params, "playlistId")?;
            let release_id = required(params, "releaseId")?;
            crate::playlist::remove(conn, &playlist_id, &release_id)?;
        }

        "playlist.moveItem" => {
            let playlist_id = required(params, "playlistId")?;
            let release_id = required(params, "releaseId")?;
            let index = place(params, "index")?;
            crate::playlist::move_item(conn, &playlist_id, &release_id, index)?;
        }

        "playlist.arrange" => {
            let playlist_id = required(params, "playlistId")?;
            let order: Vec<String> = from_params(params, "order")?;
            crate::playlist::arrange(conn, &playlist_id, &order)?;
        }

        // The shelves of phrases (ADR 0064): made, renamed, moved, and the
        // phrases put on them and taken off.
        kind @ ("shelf.create" | "group.create") => {
            let profile_id = workspace_profile(conn, params)?;
            let name = required(params, "name")?;
            let holds = match kind {
                "group.create" => crate::shelf::Holds::Characters,
                _ => crate::shelf::Holds::Phrases,
            };
            crate::shelf::create_minted(conn, &profile_id, holds, &name, minted(params)?)?;
        }

        "shelf.rename" | "group.rename" => {
            let id = required(params, "id")?;
            let name = required(params, "name")?;
            let at = required(params, "at")?;
            crate::shelf::rename_at(conn, &id, &name, &at)?;
        }

        "shelf.move" | "group.move" => {
            let id = required(params, "id")?;
            let index = params
                .get("index")
                .and_then(Value::as_u64)
                .ok_or_else(|| Error::Internal("the operation carries no `index`".into()))?;
            let at = required(params, "at")?;
            crate::shelf::move_to_at(conn, &id, usize::try_from(index).unwrap_or(usize::MAX), &at)?;
        }

        "shelf.add" | "group.add" => {
            let shelf_id = required(params, "shelfId")?;
            let note_id = required(params, "noteId")?;
            crate::shelf::add_minted(conn, &shelf_id, &note_id, minted(params)?)?;
        }

        "shelf.remove" | "group.remove" => {
            let shelf_id = required(params, "shelfId")?;
            let note_id = required(params, "noteId")?;
            crate::shelf::remove(conn, &shelf_id, &note_id)?;
        }

        // What the person said about a finding of the guard (ADR 0054).
        "repeat.keep" => {
            let profile_id = workspace_profile(conn, params)?;
            let work_id = required(params, "workId")?;
            let word = required(params, "word")?;
            crate::register::guard::keep_minted(
                conn,
                &profile_id,
                &work_id,
                &word,
                minted(params)?,
            )?;
        }

        "repeat.unkeep" => {
            let work_id = required(params, "workId")?;
            let word = required(params, "word")?;
            crate::register::guard::unkeep(conn, &work_id, &word)?;
        }

        // What the person said of a word the register gathered (ADR 0196).
        // What it gathered is read off the texts and is not in the log.
        "gathered.dismiss" => {
            let profile_id = workspace_profile(conn, params)?;
            let word = required(params, "word")?;
            let at = required(params, "at")?;
            crate::register::gathered::dismiss_at(conn, &profile_id, &word, &at)?;
        }

        "gathered.restore" => {
            let profile_id = workspace_profile(conn, params)?;
            let word = required(params, "word")?;
            crate::register::gathered::restore(conn, &profile_id, &word)?;
        }

        // The canon (ADR 0043): facts, their order, and the relations
        // between cards. A card itself is a note and replays as one.
        "fact.create" => {
            let new = from_params(params, "fact")?;
            crate::canon::fact::create_minted(conn, new, minted(params)?)?;
        }

        "fact.update" => {
            let id = required(params, "id")?;
            let patch = from_params(params, "patch")?;
            let at = required(params, "at")?;
            crate::canon::fact::update_at(conn, &id, patch, &at)?;
        }

        "fact.reorder" => {
            let note_id = required(params, "noteId")?;
            let section = required(params, "section")?;
            let order: Vec<String> = from_params(params, "order")?;
            let at = required(params, "at")?;
            crate::canon::fact::reorder(conn, &note_id, &section, &order, &at)?;
        }

        "fact.settle" => {
            let ids: Vec<String> = from_params(params, "ids")?;
            let at = required(params, "at")?;
            crate::canon::fact::settle(conn, &ids, crate::canon::FactStatus::Canon, &at)?;
        }

        "canonLink.create" => {
            let new = from_params(params, "link")?;
            crate::canon::link::create_minted(conn, new, minted(params)?)?;
        }

        "canonLink.update" => {
            let id = required(params, "id")?;
            let patch = from_params(params, "patch")?;
            let at = required(params, "at")?;
            crate::canon::link::update_at(conn, &id, patch, &at)?;
        }

        "canonLink.delete" => {
            let id = required(params, "id")?;
            crate::canon::link::delete(conn, &id)?;
        }

        // A picture's role, a file's label and the place its bytes were sent
        // to, like the file itself, live with the files the log does not
        // carry: see `asset.attach` below.
        kind if PAST_THE_LOG.contains(&kind) => {}

        // A media folder moved: the root and the rows are this machine's,
        // the templates changed with it are the space's (v0.192).
        "media.move" => {
            if params.contains_key("config") {
                let id = profile_of(conn, params)?;
                let config: crate::profile::config::ProfileConfig = from_params(params, "config")?;
                let at = required(params, "at")?;
                crate::profile::update_config_at(conn, &id, &config, &at)?;
            }
        }

        "entity.discard" => {
            let entity = trash::Entity::parse(&required(params, "entity")?)?;
            let id = required(params, "entityId")?;
            // A file - a work's, a scene's frame - came with bytes the log
            // does not carry, so it was never made again; taking it off
            // again has nothing to take (see `asset.attach` above).
            if entity == trash::Entity::File && crate::asset::get(conn, &id)?.is_none() {
                return Ok(true);
            }
            trash::discard_minted(conn, entity, &id, minted(params)?)?;
        }

        // An entry a discard passed over above - a file never made again -
        // is not there to restore or delete for good; any other entry is,
        // under the id the discard was minted with.
        "trash.restore" => {
            let id = required(params, "id")?;
            if trash::entry_exists(conn, &id)? {
                trash::restore(conn, &id)?;
            }
        }

        "trash.purge" => {
            let id = required(params, "id")?;
            if trash::entry_exists(conn, &id)? {
                trash::purge(conn, &id)?;
            }
        }

        "trash.empty" => {
            let profile_id = workspace_profile(conn, params)?;
            trash::empty(conn, &profile_id)?;
        }

        // "work.discardBatch" and "layout.apply" are not replayed: see the
        // module doc comment above for what their params are missing. Both
        // fall through to the `unknown` arm below rather than being played
        // with a guessed value.
        //
        // "style.describe" and "style.attachReference" fall through for a
        // different reason: the first reads the text out of a chat message and
        // the second carries no bytes, so neither can be played into a
        // workspace rebuilt from the log alone. Reported rather than guessed.
        "work.discardBatch" => {
            // The entry ids are paired with the work ids by position, and every
            // entry of one gesture shares its moment — see the command.
            let work_ids: Vec<String> = from_params(params, "workIds")?;
            let entry_ids: Vec<String> = from_params(params, "entryIds")?;
            let at = required(params, "at")?;
            if work_ids.len() != entry_ids.len() {
                return Err(Error::Internal(
                    "the batch names a different number of works and trash entries".into(),
                ));
            }
            let minted: Vec<Minted> = entry_ids
                .iter()
                .map(|id| Minted::of(id.clone(), at.clone()))
                .collect();
            crate::trash::discard_batch(conn, crate::trash::Entity::Work, &work_ids, &minted)?;
        }

        "layout.apply" => {
            let placements: Vec<crate::layout::Placement> = from_params(params, "placements")?;
            let at = required(params, "at")?;
            crate::layout::apply_at(conn, &placements, &at)?;
        }

        "layout.shift" => {
            let moves: Vec<crate::layout::Move> = from_params(params, "moves")?;
            let at = required(params, "at")?;
            crate::layout::apply_shift_at(conn, &moves, &at)?;
        }

        // What the range changed is carried, not the range: the same span
        // read on a rebuilt workspace could name releases the first run did
        // not touch.
        "release.pinRange" => {
            let changes: Vec<release::PinChange> = from_params(params, "changes")?;
            let pinned = params
                .get("pinned")
                .and_then(Value::as_bool)
                .ok_or_else(|| Error::Internal("the operation carries no `pinned`".into()))?;
            let at = required(params, "at")?;
            release::set_pins_at(conn, &changes, pinned, &at)?;
        }

        "marginNote.create" => {
            let new: crate::margin::NewMarginNote = from_params(params, "note")?;
            crate::margin::create_minted(conn, &new, &minted(params)?)?;
        }

        "marginNote.update" => {
            let id = required(params, "id")?;
            let patch: crate::margin::MarginNotePatch = from_params(params, "patch")?;
            let at = required(params, "at")?;
            crate::margin::update_at(conn, &id, &patch, &at)?;
        }

        "marginNote.delete" => {
            let id = required(params, "id")?;
            crate::margin::delete(conn, &id)?;
        }

        "pairing.answer" => {
            let new: crate::pairing::NewPairing = from_params(params, "pairing")?;
            crate::pairing::answer_minted(conn, &new, &minted(params)?)?;
        }

        "mixtape.create" => {
            let profile_id = workspace_profile(conn, params)?;
            let new = from_params(params, "mixtape")?;
            crate::mixtape::create_minted(conn, &profile_id, new, minted(params)?)?;
        }

        "mixtape.update" => {
            let id = required(params, "id")?;
            let patch = from_params(params, "patch")?;
            let at = required(params, "at")?;
            crate::mixtape::update_at(conn, &id, patch, &at)?;
        }

        "mixtape.delete" => {
            let id = required(params, "id")?;
            crate::mixtape::delete(conn, &id)?;
        }

        "timeOff.create" => {
            let profile_id = workspace_profile(conn, params)?;
            let new = from_params(params, "timeOff")?;
            crate::time_off::create_minted(conn, &profile_id, new, minted(params)?)?;
        }

        "timeOff.update" => {
            let id = required(params, "id")?;
            let patch = from_params(params, "patch")?;
            let at = required(params, "at")?;
            crate::time_off::update_at(conn, &id, patch, &at)?;
        }

        "timeOff.delete" => {
            let id = required(params, "id")?;
            crate::time_off::delete(conn, &id)?;
        }

        "workPlan.create" => {
            let new = from_params(params, "workPlan")?;
            crate::work_plan::create_minted(conn, new, minted(params)?)?;
        }

        "workPlan.update" => {
            let id = required(params, "id")?;
            let patch = from_params(params, "patch")?;
            let at = required(params, "at")?;
            crate::work_plan::update_at(conn, &id, patch, &at)?;
        }

        "workPlan.delete" => {
            let id = required(params, "id")?;
            crate::work_plan::delete(conn, &id)?;
        }

        // The takes a plugin offered (v0.231, ADR 0130), each under the id
        // the offer gave it, at its moment.
        "take.offer" => {
            let profile_id = workspace_profile(conn, params)?;
            let offered: Vec<crate::take::Offered> = from_params(params, "takes")?;
            let at = required(params, "at")?;
            crate::take::put_offered(conn, &profile_id, &offered, &at)?;
        }

        // Kept: the files it brought are the operations beside it in its
        // gesture - the work's fields and its finished file, or the trial's
        // takes - so only the mark is this one's.
        "take.keep" => {
            let id = required(params, "id")?;
            let at = required(params, "at")?;
            crate::take::mark_kept(conn, &id, &at)?;
        }

        "take.dismiss" => {
            let id = required(params, "id")?;
            crate::take::delete(conn, &id)?;
        }

        _ => return Ok(false),
    }

    Ok(true)
}

/// The id this workspace gives the profile the operation names.
///
/// The log carries the key, because ids are minted per workspace — see ADR
/// 0014. A key this workspace does not have is an error rather than a skip: the
/// operations under it would all land in the wrong place or nowhere.
fn workspace_profile(conn: &Connection, params: &Map<String, Value>) -> Result<String> {
    named_profile(conn, &required(params, "profile")?)
}

fn named_profile(conn: &Connection, key: &str) -> Result<String> {
    profile::id_for_key(conn, key)?
        .ok_or_else(|| Error::Internal(format!("this workspace has no profile `{key}`")))
}

/// The profile an operation on one is about, as this workspace knows it: by
/// the key every gesture logs - the id it also carries was minted in the
/// workspace the log came from (v0.192) - or by that id, for a log written
/// before profiles were named by key.
fn profile_of(conn: &Connection, params: &Map<String, Value>) -> Result<String> {
    if params.contains_key("profile") {
        workspace_profile(conn, params)
    } else {
        required(params, "id")
    }
}

/// The generated values this operation recorded.
fn minted(params: &Map<String, Value>) -> Result<Minted> {
    Minted::from_params(params)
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

/// Which kind of a scene's material an operation is about.
///
/// Operations logged before 0022 carry no `kind`, and every one of them was
/// about a still — the only thing a scene could hold. Reading them as frames
/// is what makes a log written by v0.68 replay correctly under v0.69, rather
/// than failing on a key that did not exist when it was written.
fn material_kind(params: &Map<String, Value>) -> String {
    params
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or(crate::scene_frame::FRAME)
        .to_owned()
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
