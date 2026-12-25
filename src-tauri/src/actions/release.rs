//! Gestures on releases: planning one, booking it a day, writing what it goes
//! out as, and marking that it went.

use std::collections::BTreeMap;

use rusqlite::Connection;
use serde_json::{Map, Value};

use super::{BulkOutcome, Skipped, count, gesture};
use crate::db::unit::atomically;
use crate::error::{Error, Reason, Result};
use crate::journal::Record;
use crate::layout;
use crate::profile::config::Label;
use crate::release::{self, Availability, Closed, NewRelease, Release, ReleasePatch, Scheduling};
use crate::release_meta;

/// Plan a release.
///
/// Refused when the kind of release is not one this kind of work ships: a
/// release nobody could have planned from its card is not one a package may
/// plan either.
///
/// The playlists it is said to stand in are rows of theirs (v0.251, ADR
/// 0146), written once it is there to be put in them, in the same unit.
pub fn create(conn: &Connection, mut new: NewRelease) -> Result<Release> {
    let said = match &mut new.meta {
        Some(meta) => said_playlists(conn, &new.work_id, &new.kind, meta)?,
        None => None,
    };
    let Some(said) = said else {
        return plan(conn, new);
    };
    crate::db::unit::named(conn, "release.create", |conn| {
        let created = plan(conn, new)?;
        super::playlist::place(conn, &created.id, &said)?;
        Ok(created)
    })
}

/// The playlists `meta` names under the field of them the door `kind` has,
/// taken out of it: they are no words of the release.
fn said_playlists(
    conn: &Connection,
    work_id: &str,
    kind: &str,
    meta: &mut Map<String, Value>,
) -> Result<Option<Value>> {
    if meta.is_empty() {
        return Ok(None);
    }
    let Some(work) = crate::work::get(conn, work_id)? else {
        return Ok(None);
    };
    let config = crate::profile::config_for(conn, &work.profile_id)?;
    Ok(config
        .vocabulary(&work.kind)
        .release_kinds
        .iter()
        .filter(|door| door.key == kind)
        .flat_map(|door| &door.fields)
        .find(|field| field.is_playlists())
        .and_then(|field| meta.remove(&field.key)))
}

fn plan(conn: &Connection, new: NewRelease) -> Result<Release> {
    gesture(conn, "release.create", |act| {
        let work = crate::work::get(act, &new.work_id)?
            .ok_or_else(|| Error::not_found("work", &new.work_id))?;
        crate::profile::config_for(act, act.profile_id())?
            .require_release_kind(&work.kind, &new.kind)?;
        act.json("release", &new)?;
        let minted = act.mint();
        let created = release::create_minted(act, new, minted)?;
        act.journal(
            Record::new("release.created")
                .param("title", act.title_of(&created.work_id))
                .param("kind", created.kind.clone())
                .about("work", created.work_id.clone()),
        );
        Ok(created)
    })
}

/// Edit a release: its kind, its date, the link it went out on, its fields.
///
/// Moving a date here changes the same fact `schedule` changes, so it has to
/// leave the same trail. Without this the calendar could quietly take a work
/// out of its slot while the work still called itself scheduled.
///
/// It does not compete for a slot the way claiming one does: this is editing a
/// booking you already hold, and a date typed into a form is not a bid.
///
/// The day a release that is out went out on is set right here too (v0.250,
/// ADR 0145): its day on the calendar moves with it, and what its work took
/// from the space's banks is used on the day said, in the same unit.
///
/// So are the playlists its fields name (v0.251): they are written as rows of
/// the playlists, beside whatever else the patch says.
pub fn update(conn: &Connection, id: &str, mut patch: ReleasePatch) -> Result<Release> {
    let before = release::get(conn, id)?;
    let said = match (&mut patch.meta, &before) {
        (Some(meta), Some(before)) => {
            let door = patch.kind.as_deref().unwrap_or(&before.kind);
            said_playlists(conn, &before.work_id, door, meta)?
        }
        _ => None,
    };
    let Some(said) = said else {
        return write(conn, id, patch);
    };
    if patch.meta == before.map(|before| before.meta) {
        patch.meta = None;
    }
    crate::db::unit::named(conn, "release.update", |conn| {
        let says_more = serde_json::to_value(&patch)? != serde_json::json!({});
        let written = if says_more {
            Some(write(conn, id, patch)?)
        } else {
            None
        };
        super::playlist::place(conn, id, &said)?;
        match written {
            Some(written) => Ok(written),
            None => release::get(conn, id)?.ok_or_else(|| Error::not_found("release", id)),
        }
    })
}

fn write(conn: &Connection, id: &str, patch: ReleasePatch) -> Result<Release> {
    if patch.released_at.is_none() {
        return edit(conn, id, patch);
    }
    crate::db::unit::named(conn, "release.update", |conn| {
        let from = release::get(conn, id)?.map(|before| out_on(&before));
        let updated = edit(conn, id, patch)?;
        let to = out_on(&updated);
        if let Some(from) = from.filter(|from| *from != to) {
            super::canon::move_bound_uses(conn, &updated.work_id, &from, &to)?;
        }
        Ok(updated)
    })
}

/// Set right the day a release that is out went out on.
pub fn set_out_day(conn: &Connection, id: &str, day: &str) -> Result<Release> {
    update(
        conn,
        id,
        ReleasePatch {
            released_at: Some(Some(day.to_owned())),
            ..ReleasePatch::default()
        },
    )
}

fn edit(conn: &Connection, id: &str, patch: ReleasePatch) -> Result<Release> {
    gesture(conn, "release.update", |act| {
        let mut patch = patch;
        let before = release::get(act, id)?;
        // A day out is set right, never cleared - taking the mark back is its
        // own gesture - and only where there is one. The calendar shows a
        // release on the day it holds, so that day goes with it.
        if let (Some(before), Some(out)) = (before.as_ref(), patch.released_at.clone()) {
            let day = out.unwrap_or_default();
            if !crate::time::is_date(&day) {
                return Err(Error::refused("release.badDay").param("value", day));
            }
            if before.status != release::RELEASED {
                return Err(Error::refused("release.outDayBeforeOut")
                    .param("title", act.title_of(&before.work_id)));
            }
            if before.out_day() == Some(day.as_str()) {
                patch.released_at = None;
                if serde_json::to_value(&patch)? == serde_json::json!({}) {
                    act.unchanged();
                    return release::get(act, id)?.ok_or_else(|| Error::not_found("release", id));
                }
            } else if patch.scheduled_at.is_none() {
                patch.scheduled_at = Some(Some(day));
            }
        }
        // The place is chosen when the publication is made and may change
        // until it goes out (v0.90): to a door its kind has, and never once
        // it went - what went out on YouTube did not go out anywhere else.
        if let (Some(before), Some(door)) = (before.as_ref(), patch.kind.as_deref())
            && door != before.kind
        {
            let work = crate::work::get(act, &before.work_id)?
                .ok_or_else(|| Error::not_found("work", &before.work_id))?;
            crate::profile::config_for(act, act.profile_id())?
                .require_release_kind(&work.kind, door)?;
            if before.status == release::RELEASED {
                return Err(Error::refused("release.placeAfterOut")
                    .param("title", act.title_of(&before.work_id)));
            }
        }
        // Who can still see it is said of what went out (v0.249, ADR 0144):
        // a release booked private until its day is planned, not closed.
        if matches!(patch.availability, Some(Some(_)))
            && let Some(before) = before.as_ref()
            && before.status != release::RELEASED
        {
            return Err(Error::refused("release.closedBeforeOut")
                .param("title", act.title_of(&before.work_id)));
        }
        act.param("id", id);
        act.json("patch", &patch)?;
        act.before(before.as_ref(), &patch)?;
        act.stamped();

        let updated = release::update_at(act, id, patch, act.at())?;

        let redated = before
            .as_ref()
            .is_some_and(|before| before.out_day() != updated.out_day());
        let moved = before
            .as_ref()
            .is_some_and(|before| before.scheduled_at != updated.scheduled_at);
        if redated {
            act.journal(
                Record::new("release.redated")
                    .param("title", act.title_of(&updated.work_id))
                    .param("kind", updated.kind.clone())
                    .param("slot", out_on(&updated))
                    .about("work", updated.work_id.clone()),
            );
            act.restate_told(&updated.work_id);
        } else if moved {
            act.journal(
                Record::new("release.moved")
                    .param("title", act.title_of(&updated.work_id))
                    .param("slot", updated.scheduled_at.clone().unwrap_or_default())
                    .about("work", updated.work_id.clone()),
            );
            act.restate_told(&updated.work_id);
        }
        let state = |release: &Release| release.availability.as_ref().map(|held| held.state);
        if let Some(before) = &before
            && state(before) != state(&updated)
        {
            // Written out literally, as `set_slot_pin` does: the gate that
            // checks every recorded action has a sentence reads the source.
            let entry = match state(&updated) {
                None => Record::new("release.opened"),
                Some(Closed::Unlisted) => Record::new("release.unlisted"),
                Some(Closed::Private) => Record::new("release.closed"),
                Some(Closed::Deleted) => Record::new("release.takenDown"),
            };
            act.journal(
                entry
                    .param("title", act.title_of(&updated.work_id))
                    .param("kind", updated.kind.clone())
                    .about("work", updated.work_id.clone()),
            );
        }
        Ok(updated)
    })
}

/// Say who can still see a release that went out: none is everyone (v0.249,
/// ADR 0144).
pub fn set_availability(
    conn: &Connection,
    id: &str,
    availability: Option<Availability>,
) -> Result<Release> {
    update(
        conn,
        id,
        ReleasePatch {
            availability: Some(availability),
            ..ReleasePatch::default()
        },
    )
}

/// Write a release's fields.
///
/// Goes through the same patch the rest of the tab writes through, which is
/// what gives it undo and the operations log without a line of its own: `meta`
/// is a column of the release, and editing it is editing the release.
///
/// Keys the profile does not declare are refused rather than stored. The map
/// is open on purpose -- an agent's package and an older profile may both
/// have left things in it, and those are kept -- but a *typed* key that no
/// field names could only come from a bug, and storing it would leave a value
/// no screen can ever show again.
pub fn set_fields(
    conn: &Connection,
    id: &str,
    values: &BTreeMap<String, String>,
) -> Result<Release> {
    let before = release::get(conn, id)?.ok_or_else(|| Error::not_found("release", id))?;
    let known = release_meta::fields(conn, id)?;
    for key in values.keys() {
        if !known.iter().any(|field| &field.key == key) {
            return Err(Error::refused("release.unknownField").param("field", key.as_str()));
        }
    }
    let mut meta = before.meta.clone();
    for (key, value) in values {
        meta.insert(key.clone(), Value::String(value.clone()));
    }
    update(
        conn,
        id,
        ReleasePatch {
            meta: Some(meta),
            ..ReleasePatch::default()
        },
    )
}

/// Write what a release's own action answered into the fields still empty,
/// and leave the rest waiting (v0.86).
///
/// The person started the action, so the fields nobody has written yet are
/// the application's to fill - that is what they asked for. A field someone
/// already started is theirs: what the answer says about it waits beside it
/// as a proposal, to take or leave. When nothing is left to decide the
/// message is marked applied, as a proposal kept by hand is; otherwise it
/// records what was written (`filled`), and taking the rest later does not
/// write those twice. Returns the keys written now.
pub fn fill_from_proposal(conn: &Connection, message_id: &str) -> Result<Vec<String>> {
    crate::db::unit::named(conn, "fillRelease", |conn| {
        let message = crate::assistant::message(conn, message_id)?
            .ok_or_else(|| Error::not_found("message", message_id))?;
        if message.meta.contains_key("applied")
            || message.meta.contains_key(super::proposal::FILLED)
        {
            return Ok(Vec::new());
        }
        let Ok(crate::assistant::proposal::Proposal::Release {
            release_id, fields, ..
        }) = super::proposal::stored_proposal(&message.meta)
        else {
            return Ok(Vec::new());
        };
        let current = release_meta::fields(conn, &release_id)?;
        let now_of = |key: &str| {
            current
                .iter()
                .find(|field| field.key == key)
                .map(|field| field.value.trim().to_owned())
        };
        let mut empty: BTreeMap<String, String> = BTreeMap::new();
        let mut waiting = 0usize;
        for (key, value) in &fields {
            let Some(proposed) = value.as_str() else {
                continue;
            };
            match now_of(key) {
                Some(written) if written.is_empty() => {
                    empty.insert(key.clone(), proposed.to_owned());
                }
                Some(written) if written != proposed.trim() => waiting += 1,
                _ => {}
            }
        }

        let mut work_id = None;
        if !empty.is_empty() {
            let written = set_fields(conn, &release_id, &empty)?;
            let profile_id = super::active_profile_id(conn)?;
            crate::journal::record(
                conn,
                &profile_id,
                Record::new("release.metaWritten")
                    .param(
                        "title",
                        crate::journal::work_title(conn, &written.work_id).unwrap_or_default(),
                    )
                    .param("count", count(empty.len()))
                    .about("work", written.work_id.clone()),
            );
            work_id = Some(written.work_id);
        }

        let keys: Vec<String> = empty.into_keys().collect();
        let mut meta = message.meta;
        if waiting == 0 {
            let outcome = super::proposal::Outcome {
                message_id: message_id.to_owned(),
                at: crate::time::now(),
                work_id,
                releases: vec![release_id],
                release_fields: keys.clone(),
                ..super::proposal::Outcome::default()
            };
            meta.insert("applied".into(), serde_json::to_value(&outcome)?);
        } else {
            meta.insert(super::proposal::FILLED.into(), serde_json::json!(keys));
        }
        crate::assistant::set_meta(conn, message_id, &meta)?;
        Ok(keys)
    })
}

/// Fill a release's fields from the profile's templates.
///
/// Only templated fields are touched; what has no template stays as it was
/// typed. Fields the renderer refused are reported back rather than written
/// blank -- see [`release_meta::generate`]. Nothing rendered leaves the release
/// exactly as it was, with no operation logged.
pub fn generate_fields(conn: &Connection, id: &str) -> Result<release_meta::Generated> {
    let before = release::get(conn, id)?.ok_or_else(|| Error::not_found("release", id))?;
    let generated = release_meta::generate(conn, id)?;
    if !generated.values.is_empty() {
        update(
            conn,
            id,
            ReleasePatch {
                meta: Some(release_meta::merged(&before.meta, &generated.values)),
                ..ReleasePatch::default()
            },
        )?;
    }
    Ok(generated)
}

/// What a batch generation did, and to what.
#[derive(serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct GeneratedBatch {
    /// Releases that gained at least one field.
    pub filled: usize,
    /// Releases passed over, with the reason: a kind with no templated field
    /// asks nothing of them, and one that failed says why.
    pub skipped: Vec<Skipped>,
    /// Fields that could not be rendered, with the release they belong to.
    /// Carried out of the batch rather than counted, because "seven releases
    /// are waiting for lyrics" is only useful if you can see which seven.
    pub refused: Vec<BatchRefusal>,
}

/// A field a batch could not fill, named by the work it is on.
#[derive(serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct BatchRefusal {
    pub release_id: String,
    pub work_title: String,
    pub label: Label,
    pub reason: String,
}

/// Fill the fields of several releases at once.
///
/// The point of the batch is a week of the calendar: a person who has planned
/// six videos writes their metadata in one go or not at all. Each release is
/// generated exactly as it would be alone - its own operation, its own undo
/// step - and one release failing does not take the rest with it. One journal
/// line for the whole batch, not one per release.
pub fn generate_fields_batch(conn: &Connection, ids: &[String]) -> Result<GeneratedBatch> {
    crate::db::unit::named(conn, "writeReleaseFields", |conn| {
        let profile_id = super::active_profile_id(conn)?;
        let mut filled = 0usize;
        let mut skipped: Vec<Skipped> = Vec::new();
        let mut refused: Vec<BatchRefusal> = Vec::new();

        for id in ids {
            let title = release::get(conn, id)?
                .map(|found| crate::journal::work_title(conn, &found.work_id).unwrap_or_default());
            match generate_fields(conn, id) {
                Ok(generated) => {
                    for refusal in &generated.refused {
                        refused.push(BatchRefusal {
                            release_id: id.clone(),
                            work_title: title.clone().unwrap_or_default(),
                            label: refusal.label.clone(),
                            reason: refusal.reason.clone(),
                        });
                    }
                    if generated.values.is_empty() {
                        skipped.push(Skipped {
                            id: id.clone(),
                            title,
                            reason: Reason::of("skip.nothingToFill"),
                        });
                    } else {
                        filled += 1;
                    }
                }
                Err(cause) => skipped.push(Skipped {
                    id: id.clone(),
                    title,
                    reason: cause.reason(),
                }),
            }
        }

        if filled > 0 {
            crate::journal::record(
                conn,
                &profile_id,
                Record::new("release.fieldsBatch").param("count", count(filled)),
            );
        }
        Ok(GeneratedBatch {
            filled,
            skipped,
            refused,
        })
    })
}

/// Claim a calendar slot. Displacing a weaker release is reported back rather
/// than done silently — the person should see what moved.
pub fn schedule(conn: &Connection, id: &str, slot: &str) -> Result<Scheduling> {
    gesture(conn, "release.schedule", |act| {
        act.param("id", id);
        act.param("slot", slot);
        act.json("before", &release::slot_of(act, id)?)?;
        act.stamped();
        let outcome = release::schedule_at(act, id, slot, act.at())?;
        act.journal(
            Record::new("release.scheduled")
                .param("title", act.title_of(&outcome.release.work_id))
                .param("slot", slot)
                .about("work", outcome.release.work_id.clone()),
        );
        act.restate_told(&outcome.release.work_id);
        Ok(outcome)
    })
}

/// Settle a date so the contest leaves it alone, or hand it back.
pub fn set_slot_pin(conn: &Connection, id: &str, pinned: bool) -> Result<Release> {
    gesture(conn, "release.setSlotPin", |act| {
        act.param("id", id);
        act.param("pinned", pinned);
        act.json("before", &release::slot_of(act, id)?)?;
        act.stamped();
        let updated = release::set_slot_pin_at(act, id, pinned, act.at())?;

        // Both keys are written out literally rather than chosen inside the
        // call: the gate that checks every recorded action has a sentence
        // reads the source for literal keys, and one computed in the argument
        // is invisible to it.
        let entry = if pinned {
            Record::new("release.pinned")
        } else {
            Record::new("release.unpinned")
        };
        act.journal(
            entry
                .param("title", act.title_of(&updated.work_id))
                .param("slot", updated.scheduled_at.clone().unwrap_or_default())
                .about("work", updated.work_id.clone()),
        );
        Ok(updated)
    })
}

/// Settle every date in a span at once - a week, a month - or hand them all
/// back (v0.96).
///
/// One gesture, one line in the history and one undo step, however many
/// releases it touched. Nothing to change is no gesture at all.
pub fn pin_range(conn: &Connection, from: &str, to: &str, pinned: bool) -> Result<usize> {
    gesture(conn, "release.pinRange", |act| {
        act.param("from", from);
        act.param("to", to);
        act.param("pinned", pinned);
        act.stamped();
        let changes = release::pin_range_at(act, act.profile_id(), from, to, pinned, act.at())?;
        if changes.is_empty() {
            act.unchanged();
            return Ok(0);
        }
        act.json("changes", &changes)?;
        // Both keys written out literally, as `set_slot_pin` does: the gate
        // that checks every recorded action has a sentence reads the source
        // for them.
        let entry = if pinned {
            Record::new("release.pinnedRange")
        } else {
            Record::new("release.unpinnedRange")
        };
        act.journal(
            entry
                .param("count", count(changes.len()))
                .param("from", from)
                .param("to", to),
        );
        Ok(changes.len())
    })
}

/// Take a release off the calendar, back into the queue.
pub fn unschedule(conn: &Connection, id: &str) -> Result<Release> {
    gesture(conn, "release.unschedule", |act| {
        act.param("id", id);
        act.json("before", &release::slot_of(act, id)?)?;
        act.stamped();
        let release = release::unschedule_at(act, id, act.at())?;
        act.restate(&release.work_id);
        Ok(release)
    })
}

/// Take several works off the calendar at once.
///
/// Only planned releases holding a slot are touched; anything already out
/// stays where it is. Each work is restated afterwards, so a work that has
/// nothing booked any more goes back to saying so on its own.
pub fn unschedule_works(conn: &Connection, work_ids: &[String]) -> Result<BulkOutcome> {
    gesture(conn, "release.unscheduleBatch", |act| {
        let mut released: Vec<String> = Vec::new();
        let mut before: Vec<release::SlotBefore> = Vec::new();
        let mut skipped: Vec<Skipped> = Vec::new();

        for work_id in work_ids {
            let title = crate::journal::work_title(act, work_id);
            let scheduled = release::scheduled_for(act, work_id)?;
            if scheduled.is_empty() {
                skipped.push(Skipped {
                    id: work_id.clone(),
                    title,
                    reason: Reason::of("skip.nothingBooked"),
                });
                continue;
            }
            for release_id in scheduled {
                let stood = release::slot_of(act, &release_id)?;
                match atomically(act, |tx| release::unschedule_at(tx, &release_id, act.at())) {
                    Ok(_) => {
                        released.push(release_id);
                        before.push(stood);
                    }
                    Err(cause) => skipped.push(Skipped {
                        id: work_id.clone(),
                        title: title.clone(),
                        reason: cause.reason(),
                    }),
                }
            }
        }

        // The batch line stands for the works taken off the calendar.
        for work_id in work_ids {
            act.restate_told(work_id);
        }

        // Only the releases actually taken off the calendar go in the log: a
        // work with nothing booked was skipped, and recording it would replay
        // an unschedule onto a release a repeat run never touched.
        if released.is_empty() {
            act.unchanged();
        } else {
            act.json("releaseIds", &released)?;
            act.json("before", &before)?;
            act.stamped();
            act.journal(
                Record::new("release.unscheduledBatch").param("count", count(released.len())),
            );
        }

        Ok(BulkOutcome {
            changed: released.len(),
            skipped,
        })
    })
}

/// The end of the circle: something actually went out.
///
/// `on_day` is the day it shipped, when that is not today — a release marked
/// late, or one whose real date is known from elsewhere. It is the person's
/// own data, separate from the gesture's moment, which is when the mark was
/// recorded. See [`release::mark_released_at`].
///
/// `door` is the place it went out through, when that is not the one planned:
/// the link pasted with the mark named another door of the same work's kind
/// (v0.97). Changed inside the mark rather than as an edit before it, so one
/// undo takes back both - a mark that went somewhere else is one thing that
/// happened.
///
/// What the work takes from the space's banks is marked used by it on the
/// day it went out (v0.151, FR-20 20.2), in the same unit: one undo takes
/// back the mark and the bank's record of it.
pub fn mark_released(
    conn: &Connection,
    id: &str,
    url: Option<String>,
    on_day: Option<String>,
    door: Option<String>,
) -> Result<Release> {
    crate::db::unit::named(conn, "release.markReleased", |tx| {
        let released = mark_alone(tx, id, url, on_day, door)?;
        let day = out_on(&released);
        super::canon::use_bound_items(tx, &released.work_id, &day)?;
        Ok(released)
    })
}

/// The day a release went out on, `YYYY-MM-DD`.
fn out_on(release: &Release) -> String {
    let stamp = release
        .released_at
        .as_deref()
        .or(release.scheduled_at.as_deref())
        .unwrap_or_default();
    stamp.get(..10).unwrap_or(stamp).to_owned()
}

fn mark_alone(
    conn: &Connection,
    id: &str,
    url: Option<String>,
    on_day: Option<String>,
    door: Option<String>,
) -> Result<Release> {
    gesture(conn, "release.markReleased", |act| {
        act.param("id", id);
        act.param("url", url.clone());
        act.param("on_day", on_day.clone());
        let before = release::get(act, id)?.ok_or_else(|| Error::not_found("release", id))?;
        // Marked out of the queue, it takes its day as a slot; the undo takes
        // the slot back with the mark.
        if before.scheduled_at.is_none() {
            act.param("slotted", true);
        }
        let moving = door.filter(|door| *door != before.kind);
        if let Some(door) = &moving {
            let work = crate::work::get(act, &before.work_id)?
                .ok_or_else(|| Error::not_found("work", &before.work_id))?;
            crate::profile::config_for(act, act.profile_id())?
                .require_release_kind(&work.kind, door)?;
            if before.status == release::RELEASED {
                return Err(Error::refused("release.placeAfterOut")
                    .param("title", act.title_of(&before.work_id)));
            }
            act.param("kind", door.clone());
            // What the door change touches - the kind, and the fields whose
            // tails follow their door - as it stood, for the undo.
            act.before(
                Some(&before),
                &ReleasePatch {
                    kind: Some(door.clone()),
                    meta: Some(serde_json::Map::new()),
                    ..ReleasePatch::default()
                },
            )?;
        }
        act.stamped();
        if let Some(door) = moving {
            release::update_at(
                act,
                id,
                ReleasePatch {
                    kind: Some(door),
                    ..ReleasePatch::default()
                },
                act.at(),
            )?;
        }
        let released = release::mark_released_at(act, id, url, on_day, act.at())?;
        act.journal(
            Record::new("release.released")
                .param("title", act.title_of(&released.work_id))
                .param("kind", released.kind.clone())
                .about("work", released.work_id.clone()),
        );
        act.restate_told(&released.work_id);
        Ok(released)
    })
}

/// Mark several planned releases as out, each on the day it was booked for.
///
/// For the plans whose day passed with nobody marking them (v0.111): the
/// dashboard listed fifty-eight of the owner's, each to be opened and marked
/// by hand. One gesture and one line in the history, as a batch taken off the
/// calendar is one - fifty-eight "went out" lines dated today would be a
/// history of the bookkeeping, not of what went out.
///
/// Only a planned release holding a day is touched: the day is what it is
/// marked with, and one with none has no day to have gone out on. No link is
/// asked for; the finding about a release out with no address says so after.
///
/// Each work's bank items are marked as a single mark marks them.
pub fn mark_released_batch(conn: &Connection, ids: &[String]) -> Result<BulkOutcome> {
    crate::db::unit::named(conn, "markReleasedBatch", |tx| {
        let (outcome, out) = mark_batch(tx, ids)?;
        for (work_id, day) in out {
            super::canon::use_bound_items(tx, &work_id, &day)?;
        }
        Ok(outcome)
    })
}

/// [`mark_released_batch`] without the banks: the outcome, and each work
/// marked with the day it went out.
fn mark_batch(conn: &Connection, ids: &[String]) -> Result<(BulkOutcome, Vec<(String, String)>)> {
    gesture(conn, "release.markReleasedBatch", |act| {
        let mut marked: Vec<String> = Vec::new();
        let mut works: Vec<String> = Vec::new();
        let mut out: Vec<(String, String)> = Vec::new();
        let mut skipped: Vec<Skipped> = Vec::new();

        for id in ids {
            let Some(found) = release::get(act, id)? else {
                return Err(Error::not_found("release", id));
            };
            let title = crate::journal::work_title(act, &found.work_id);
            let day = match (&found.scheduled_at, found.status.as_str()) {
                (Some(day), release::PLANNED) => day.get(..10).unwrap_or(day).to_owned(),
                (_, release::RELEASED) => {
                    skipped.push(Skipped {
                        id: id.clone(),
                        title,
                        reason: Reason::of("skip.alreadyThere"),
                    });
                    continue;
                }
                _ => {
                    skipped.push(Skipped {
                        id: id.clone(),
                        title,
                        reason: Reason::of("skip.nothingBooked"),
                    });
                    continue;
                }
            };
            match atomically(act, |tx| {
                release::mark_released_at(tx, id, None, Some(day.clone()), act.at())
            }) {
                Ok(released) => {
                    marked.push(id.clone());
                    out.push((found.work_id.clone(), out_on(&released)));
                    works.push(found.work_id);
                }
                Err(cause) => skipped.push(Skipped {
                    id: id.clone(),
                    title,
                    reason: cause.reason(),
                }),
            }
        }

        // The batch line stands for the works it marked out.
        for work_id in &works {
            act.restate_told(work_id);
        }

        // Only the releases actually marked go in the log, as only the ones
        // taken off the calendar do: a repeat run must not mark one this run
        // passed over.
        if marked.is_empty() {
            act.unchanged();
        } else {
            act.json("releaseIds", &marked)?;
            act.stamped();
            act.journal(Record::new("release.releasedBatch").param("count", count(marked.len())));
        }

        Ok((
            BulkOutcome {
                changed: marked.len(),
                skipped,
            },
            out,
        ))
    })
}

/// Mark out what went out by itself: the releases booked on their platforms,
/// their links kept, whose moment has come (v0.180, ADR 0099).
///
/// Each is marked as a person marks one - a line of its own in the history,
/// its bank items used on its day - and all in one unit, so one undo takes
/// the sweep back whole. Put back by hand or by that undo, a release is not
/// marked by a sweep again: see [`crate::studio::due`].
pub fn mark_due(conn: &Connection, now: &str, today: &str) -> Result<Vec<Release>> {
    let profile_id = super::active_profile_id(conn)?;
    let due = crate::studio::due(conn, &profile_id, now, today)?;
    if due.is_empty() {
        return Ok(due);
    }
    crate::db::unit::named(conn, "markDue", |tx| {
        due.iter()
            .map(|one| {
                let day = one
                    .scheduled_at
                    .as_deref()
                    .and_then(|at| at.get(..10))
                    .map(str::to_owned);
                mark_released(tx, &one.id, None, day, None)
            })
            .collect()
    })
}

/// Undoing the mark: it did not go out after all.
///
/// The work's status follows on its own — it is derived from the facts. The
/// link is deliberately kept; see [`release::unmark_released`].
pub fn unmark_released(conn: &Connection, id: &str) -> Result<Release> {
    gesture(conn, "release.unmarkReleased", |act| {
        act.param("id", id);
        let before = release::get(act, id)?.ok_or_else(|| Error::not_found("release", id))?;
        act.json("before", &before.released_at)?;
        if before.availability.is_some() {
            act.json("availability", &before.availability)?;
        }
        act.stamped();
        let planned = release::unmark_released_at(act, id, act.at())?;
        act.journal(
            Record::new("release.unreleased")
                .param("title", act.title_of(&planned.work_id))
                .param("kind", planned.kind.clone())
                .about("work", planned.work_id.clone()),
        );
        act.restate_told(&planned.work_id);
        Ok(planned)
    })
}

/// Book exactly the plan the person approved — all of it or none of it.
///
/// One journal line for the whole batch rather than one per release: fifty
/// placements telling the story fifty times is how a history stops being
/// read. Statuses are brought in line the way the resync does it — silently,
/// with the batch line standing for all of them.
pub fn apply_layout(conn: &Connection, placements: &[layout::Placement]) -> Result<usize> {
    gesture(conn, "layout.apply", |act| {
        act.json("placements", &placements)?;
        act.stamped();
        let applied = layout::apply_at(act, placements, act.at())?;

        if applied > 0 {
            // The plan arrives in date order, but the journal line should not
            // depend on that holding.
            let from = placements.iter().map(|p| p.date.as_str()).min();
            let to = placements.iter().map(|p| p.date.as_str()).max();
            act.journal(
                Record::new("layout.applied")
                    .param("count", count(applied))
                    .param("from", from.unwrap_or_default())
                    .param("to", to.unwrap_or_default()),
            );
            let config = crate::profile::config_for(act, act.profile_id())?;
            if let Err(cause) = crate::work::status::resync(act, &config, act.profile_id()) {
                crate::log::error("layout", &format!("could not restate the works: {cause}"));
            }
        }
        Ok(applied)
    })
}

/// Move everything planned from a day onward by the days a person approved
/// (v0.96) — all of it or none of it, as a layout is booked.
///
/// One journal line for the shift, not one per release, and one undo step
/// that puts every release back on the day it left.
pub fn shift(conn: &Connection, moves: &[layout::Move]) -> Result<usize> {
    gesture(conn, "layout.shift", |act| {
        act.json("moves", &moves)?;
        act.stamped();
        let moved = layout::apply_shift_at(act, moves, act.at())?;
        let Some(first) = moves.first() else {
            act.unchanged();
            return Ok(0);
        };
        let days = layout::days_between(&first.from, &first.to)?;
        let entry = if days > 0 {
            Record::new("layout.shiftedLater")
        } else {
            Record::new("layout.shiftedEarlier")
        };
        // Counted in days, so the sentence can say "1 day" and "7 days":
        // how many releases moved is a number beside it, not the plural.
        act.journal(
            entry
                .param("count", days.abs())
                .param("moved", count(moved))
                .param("from", first.from.clone()),
        );
        Ok(moved)
    })
}

/// Warn about every release inside the coming week that could not go out
/// today — once per release and date.
///
/// The background calls this for every space once a day (v1.13), the window
/// after calendar changes, passing the person's local date: UTC at a negative
/// offset is already tomorrow. The entry uses once-semantics — a warning the person
/// already dismissed is not re-lit by the same sweep noticing the same gap,
/// but the release moving to a new date is a new situation and warns afresh.
///
/// Journal lines only: nothing in the workspace changes, so no operation.
///
/// The day before the slot an unready release is warned about again, as its
/// own line (v0.107): a week ahead is a note, tomorrow is the last day to do
/// something. It takes the place of the earlier one, which is marked seen: the
/// bell named one release twice (v1.37). The releases warned about for
/// tomorrow *by this call* come back, for the window to say outside itself - a
/// sweep that finds the same gap at the next start writes nothing, and so says
/// nothing.
pub fn warn_unready(conn: &Connection, today: &str) -> Result<UnreadyWarnings> {
    let profile_id = super::active_profile_id(conn)?;
    let releases = release::calendar(conn, &profile_id)?;
    let unready = crate::readiness::unready_upcoming(
        &releases,
        today,
        crate::readiness::WARNING_HORIZON_DAYS,
    )?;
    let tomorrow = crate::layout::shift_date(today, 1)?;

    let mut news = Vec::new();
    for entry in &unready {
        let date = entry.release.scheduled_at.clone().unwrap_or_default();
        // What it lacks, as the checklist's own needs (v0.111): the line used
        // to say "not ready" and leave the reader to open the work to learn
        // of what. Keys, not words (ADR 0007): the window names a role, a
        // field and a cover in the language it is showing - by the work's
        // kind and the door, which ride with them.
        let needs = serde_json::to_value(entry.readiness.missing().collect::<Vec<_>>())?;
        let ahead = format!("ready:{}:{date}", entry.release.id);
        crate::journal::record(
            conn,
            &profile_id,
            Record::new("release.notReady")
                .param("title", entry.work_title.clone())
                .param("date", date.clone())
                .param("needs", needs.clone())
                .param("kind", entry.work_kind.clone())
                .param("door", entry.release.kind.clone())
                .about("work", entry.release.work_id.clone())
                .once(ahead.clone())
                .warn(),
        );
        if date == tomorrow
            && crate::journal::record_news(
                conn,
                &profile_id,
                Record::new("release.notReadyTomorrow")
                    .param("title", entry.work_title.clone())
                    .param("date", date.clone())
                    .param("needs", needs)
                    .param("kind", entry.work_kind.clone())
                    .param("door", entry.release.kind.clone())
                    .about("work", entry.release.work_id.clone())
                    .once(format!("tomorrow:{}:{date}", entry.release.id))
                    .warn(),
            )
        {
            crate::journal::settle(conn, &profile_id, &ahead)?;
            news.push((*entry).clone());
        }
    }
    // The planned slots whose time has come (v0.138, FR-11 11.4): one
    // warning when the lead days begin and one when the day is past, each
    // once for its slot and day - a slot moved to another day is warned
    // about again there. Only open slots: the rule that closes one is the
    // rule that silences it.
    let config = crate::profile::config_for(conn, &profile_id)?;
    let lead = i64::from(config.plan_lead_days());
    let mut planned = 0;
    for plan in crate::work_plan::open(conn, &profile_id, config.plan_window())? {
        let starts = crate::layout::shift_date(&plan.scheduled_at, -lead)?;
        if starts.as_str() > today {
            continue;
        }
        planned += 1;
        let title = crate::work::get(conn, &plan.work_id)?
            .map(|work| work.title)
            .unwrap_or_default();
        // Each key written out, so the journal's gate can see it.
        let record = if plan.scheduled_at.as_str() < today {
            Record::new("workPlan.overdue")
                .once(format!("plan-overdue:{}:{}", plan.id, plan.scheduled_at))
        } else {
            Record::new("workPlan.due").once(format!("plan-due:{}:{}", plan.id, plan.scheduled_at))
        };
        crate::journal::record(
            conn,
            &profile_id,
            record
                .param("title", title)
                .param("date", plan.scheduled_at.clone())
                .about("work", plan.work_id.clone())
                .warn(),
        );
    }
    Ok(UnreadyWarnings {
        standing: unready.len() + planned,
        tomorrow: news,
    })
}

/// What a sweep of the coming week found.
#[derive(Debug, Clone, serde::Serialize, ts_rs::TS)]
pub struct UnreadyWarnings {
    /// Releases inside the week that could not go out today.
    pub standing: usize,
    /// Those due tomorrow that this sweep warned about for the first time -
    /// with what each still lacks, for the window to say.
    pub tomorrow: Vec<release::ScheduledRelease>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{fixtures, journal, work};

    /// The batch speaks once: applying a layout writes one line with the count
    /// and the range, not one per release — and the statuses still catch up,
    /// silently, the way the resync does it.
    #[test]
    fn an_applied_layout_is_one_journal_line_and_the_statuses_follow() {
        let (conn, profile_id) = fixtures::workspace();

        let mut work_ids = Vec::new();
        for title in ["First", "Second"] {
            let work = fixtures::song(&conn, &profile_id, title);
            fixtures::score(&conn, &work.id, serde_json::json!({ "hook": 7.0 }));
            fixtures::release(&conn, &work.id, "clip", None);
            work_ids.push(work.id);
        }

        let plan = layout::plan(&conn, &profile_id, "2026-09-01").unwrap();
        apply_layout(&conn, &plan).unwrap();

        let entries = journal::list(&conn, &profile_id).unwrap();
        let batch: Vec<_> = entries
            .iter()
            .filter(|entry| entry.action == "layout.applied")
            .collect();
        assert_eq!(batch.len(), 1);
        assert_eq!(batch[0].params["count"], 2);
        assert_eq!(
            entries
                .iter()
                .filter(|entry| entry.action == "work.restated")
                .count(),
            0,
            "the batch line stands for the status changes"
        );

        for work_id in &work_ids {
            let restated = work::get(&conn, work_id).unwrap().unwrap();
            assert_eq!(restated.status, "scheduled");
        }
    }

    /// The whole warning path: an unready release inside the window writes one
    /// warning, and the same sweep running again — every startup does — leaves
    /// it exactly as the person left it.
    #[test]
    fn unready_warnings_are_written_once_and_stay_dismissed() {
        let (conn, profile_id) = fixtures::workspace();
        let work = fixtures::song(&conn, &profile_id, "Subject");
        fixtures::release(&conn, &work.id, "clip", Some("2026-09-03"));

        assert_eq!(warn_unready(&conn, "2026-09-01").unwrap().standing, 1);
        let entries = journal::list(&conn, &profile_id).unwrap();
        let warning = entries
            .iter()
            .find(|entry| entry.action == "release.notReady")
            .expect("the gap inside the window is worth a line");
        assert_eq!(warning.params["title"], "Subject");
        assert_eq!(warning.params["date"], "2026-09-03");
        // What it lacks rides with the line, as the checklist names it: the
        // window says each need in its own language.
        let needs = warning.params["needs"]
            .as_array()
            .expect("the line carries the gaps");
        let missing: Vec<_> = release::calendar(&conn, &profile_id).unwrap()[0]
            .readiness
            .missing()
            .map(|need| serde_json::to_value(need).unwrap())
            .collect();
        assert!(!needs.is_empty(), "an unready release lacks something");
        assert_eq!(needs, &missing);
        assert_eq!(warning.params["kind"], "song");
        assert_eq!(warning.params["door"], "clip");
        assert_eq!(journal::unread_count(&conn, &profile_id).unwrap(), 1);

        journal::mark_read(&conn, &profile_id).unwrap();
        warn_unready(&conn, "2026-09-01").unwrap();

        let entries = journal::list(&conn, &profile_id).unwrap();
        assert_eq!(
            entries
                .iter()
                .filter(|entry| entry.action == "release.notReady")
                .count(),
            1,
            "the same standing gap is one line, not one per startup"
        );
        assert_eq!(
            journal::unread_count(&conn, &profile_id).unwrap(),
            0,
            "a dismissed warning stays dismissed"
        );
    }

    /// Plans whose day passed are marked in one gesture, each on its own day,
    /// with one line in the history; what is already out or holds no day is
    /// passed over and said.
    #[test]
    fn overdue_plans_are_marked_out_on_their_own_days_in_one_gesture() {
        let (conn, profile_id) = fixtures::workspace();
        let first = fixtures::song(&conn, &profile_id, "First");
        let second = fixtures::song(&conn, &profile_id, "Second");
        let queued = fixtures::song(&conn, &profile_id, "Queued");
        let a = fixtures::release(&conn, &first.id, "clip", Some("2026-08-03"));
        let b = fixtures::release(&conn, &second.id, "clip", Some("2026-08-10"));
        let c = fixtures::release(&conn, &queued.id, "clip", None);
        let before = crate::operation::count(&conn).unwrap();

        let ids = vec![a.id.clone(), b.id.clone(), c.id.clone()];
        let outcome = mark_released_batch(&conn, &ids).unwrap();
        assert_eq!(outcome.changed, 2);
        assert_eq!(outcome.skipped.len(), 1, "{:?}", outcome.skipped);
        assert_eq!(outcome.skipped[0].id, c.id);

        let out = release::get(&conn, &a.id).unwrap().unwrap();
        assert_eq!(out.status, release::RELEASED);
        assert_eq!(
            out.released_at.as_deref().map(|at| &at[..10]),
            Some("2026-08-03"),
            "the day it was booked for, not the day of the mark"
        );
        assert_eq!(out.scheduled_at.as_deref(), Some("2026-08-03"));
        let other = release::get(&conn, &b.id).unwrap().unwrap();
        assert_eq!(
            other.released_at.as_deref().map(|at| &at[..10]),
            Some("2026-08-10")
        );
        let waiting = release::get(&conn, &c.id).unwrap().unwrap();
        assert_eq!(waiting.status, release::PLANNED, "no day, no mark");

        assert_eq!(crate::operation::count(&conn).unwrap(), before + 1);
        let lines: Vec<_> = journal::list(&conn, &profile_id)
            .unwrap()
            .into_iter()
            .filter(|entry| entry.action == "release.releasedBatch")
            .collect();
        assert_eq!(lines.len(), 1, "one line for the batch");
        assert_eq!(lines[0].params["count"], 2);
        assert_eq!(
            restated(&conn, &first.id) + restated(&conn, &second.id),
            0,
            "the batch line stands for the works it marked out"
        );

        // Said again, there is nothing left to mark - and nothing is logged.
        let again = mark_released_batch(&conn, &ids).unwrap();
        assert_eq!(again.changed, 0);
        assert_eq!(again.skipped.len(), 3);
        assert_eq!(crate::operation::count(&conn).unwrap(), before + 1);
    }

    fn restated(conn: &Connection, work_id: &str) -> usize {
        journal::for_entity(conn, "work", work_id)
            .unwrap()
            .iter()
            .filter(|entry| entry.action == "work.restated")
            .count()
    }

    /// A release going out is one line in the history (v0.197): "went out"
    /// already says the work is out, so its status following is not a second
    /// line about it. A song with no door of its own follows the clip made
    /// from it, and no line names the song: that change is still said.
    #[test]
    fn a_release_going_out_is_said_once_and_the_song_it_came_from_is_said_too() {
        let (conn, profile_id) = fixtures::workspace();
        let config = crate::profile::config_for(&conn, &profile_id).unwrap();
        assert!(
            !config.vocabulary("song").has_doors() && config.vocabulary("video").has_doors(),
            "the shipped profile sends a song out through what is made from it"
        );
        let song = fixtures::song(&conn, &profile_id, "Harbour lights");
        let clip = fixtures::video(&conn, &profile_id, "Harbour lights - the clip");
        crate::link::create(
            &conn,
            &profile_id,
            crate::link::NewLink {
                work_id: clip.id.clone(),
                source_id: song.id.clone(),
                role: None,
                source_version_id: None,
            },
        )
        .unwrap();
        let door = config.vocabulary("video").release_kinds[0].key.clone();
        let booked = fixtures::release(&conn, &clip.id, &door, Some("2026-10-01"));
        let clip_before = work::get(&conn, &clip.id).unwrap().unwrap().status;
        let song_before = work::get(&conn, &song.id).unwrap().unwrap().status;

        mark_released(&conn, &booked.id, None, Some("2026-10-01".into()), None).unwrap();

        assert_ne!(
            work::get(&conn, &clip.id).unwrap().unwrap().status,
            clip_before,
            "the clip follows the fact"
        );
        let about_clip = journal::for_entity(&conn, "work", &clip.id).unwrap();
        assert_eq!(
            about_clip
                .iter()
                .filter(|entry| entry.action == "release.released")
                .count(),
            1
        );
        assert_eq!(restated(&conn, &clip.id), 0, "said once, by the release");

        assert_ne!(
            work::get(&conn, &song.id).unwrap().unwrap().status,
            song_before,
            "the song follows its clip"
        );
        assert_eq!(restated(&conn, &song.id), 1, "no other line names the song");
    }

    /// The day before the slot is said again, once (v0.107): the sweep that
    /// first finds the gap tomorrow hands the release back for the window to
    /// say, and the sweep at the next start - the same day - says nothing.
    #[test]
    fn an_unready_release_due_tomorrow_is_news_once() {
        let (conn, profile_id) = fixtures::workspace();
        let work = fixtures::song(&conn, &profile_id, "Subject");
        fixtures::release(&conn, &work.id, "clip", Some("2026-09-02"));
        let later = fixtures::song(&conn, &profile_id, "Later");
        fixtures::release(&conn, &later.id, "clip", Some("2026-09-05"));

        // A week ahead: the note, and nothing for tomorrow yet.
        let early = warn_unready(&conn, "2026-08-30").unwrap();
        assert_eq!(early.standing, 2);
        assert!(early.tomorrow.is_empty(), "{:?}", early.tomorrow);

        let first = warn_unready(&conn, "2026-09-01").unwrap();
        assert_eq!(first.tomorrow.len(), 1, "only the one due on the 2nd");
        assert_eq!(first.tomorrow[0].work_title, "Subject");
        assert!(!first.tomorrow[0].readiness.ready);

        let again = warn_unready(&conn, "2026-09-01").unwrap();
        assert!(again.tomorrow.is_empty(), "a standing gap is said once");

        let entries = journal::list(&conn, &profile_id).unwrap();
        let tomorrow: Vec<_> = entries
            .iter()
            .filter(|entry| entry.action == "release.notReadyTomorrow")
            .collect();
        assert_eq!(tomorrow.len(), 1);
        assert_eq!(tomorrow[0].params["date"], "2026-09-02");
        assert_eq!(tomorrow[0].entity_id.as_deref(), Some(work.id.as_str()));

        // One line of the bell for it, not the week's note beside it. The
        // other release keeps its own.
        let unread: Vec<_> = entries
            .iter()
            .filter(|entry| entry.read_at.is_none())
            .map(|entry| (entry.action.as_str(), entry.entity_id.as_deref()))
            .filter(|(action, _)| action.starts_with("release.notReady"))
            .collect();
        assert_eq!(unread.len(), 2, "{unread:?}");
        assert!(unread.contains(&("release.notReadyTomorrow", Some(work.id.as_str()))));
        assert!(unread.contains(&("release.notReady", Some(later.id.as_str()))));
    }

    /// A release a package plans leaves the same line in the history a hand
    /// planning it leaves. The package's copy of this gesture used to have
    /// none.
    #[test]
    fn a_planned_release_is_in_the_history() {
        let (conn, profile_id) = fixtures::workspace();
        let work = fixtures::video(&conn, &profile_id, "Harbour lights");

        let kind = crate::profile::config_for(&conn, &profile_id)
            .unwrap()
            .vocabulary("video")
            .release_kinds[0]
            .key
            .clone();
        create(
            &conn,
            NewRelease {
                work_id: work.id.clone(),
                kind,
                scheduled_at: None,
                meta: None,
                scheduled_time: None,
                time_zone: None,
            },
        )
        .unwrap();

        assert!(
            journal::for_entity(&conn, "work", &work.id)
                .unwrap()
                .iter()
                .any(|entry| entry.action == "release.created")
        );
    }

    #[test]
    fn a_release_of_a_kind_the_work_does_not_ship_is_refused() {
        let (conn, profile_id) = fixtures::workspace();
        let work = fixtures::video(&conn, &profile_id, "Harbour lights");

        let refused = create(
            &conn,
            NewRelease {
                work_id: work.id,
                kind: "podcast-episode".into(),
                scheduled_at: None,
                meta: None,
                scheduled_time: None,
                time_zone: None,
            },
        )
        .unwrap_err();

        assert_eq!(
            refused.refusal().map(|refusal| refusal.code),
            Some("release.unknownKind")
        );
    }

    /// A release with its action's answer waiting in a chat on its work.
    fn answered(
        conn: &Connection,
        profile_id: &str,
        release_id: &str,
        fields: serde_json::Value,
    ) -> String {
        let release = release::get(conn, release_id).unwrap().unwrap();
        let chat = crate::assistant::create(
            conn,
            profile_id,
            crate::assistant::NewChat {
                work_id: Some(release.work_id),
                ..crate::assistant::NewChat::default()
            },
        )
        .unwrap();
        let proposal = crate::assistant::proposal::Proposal::Release {
            release_id: release_id.to_owned(),
            fields: fields.as_object().cloned().unwrap(),
            unknown: Vec::new(),
            unknown_playlists: Vec::new(),
            slot: None,
        };
        let mut meta = serde_json::Map::new();
        meta.insert("proposal".into(), serde_json::to_value(&proposal).unwrap());
        crate::assistant::append(
            conn,
            &chat.id,
            crate::assistant::ASSISTANT,
            "the answer",
            meta,
        )
        .unwrap()
        .id
    }

    fn written(conn: &Connection, release_id: &str, key: &str) -> String {
        release_meta::fields(conn, release_id)
            .unwrap()
            .into_iter()
            .find(|field| field.key == key)
            .map(|field| field.value)
            .unwrap_or_default()
    }

    /// The person asked for it, so what nobody has written yet is written at
    /// once; what they started waits beside the answer, and taking it later
    /// writes only that.
    #[test]
    fn an_answer_fills_the_empty_fields_and_the_started_ones_wait() {
        let (conn, profile_id) = fixtures::workspace();
        let clip = fixtures::video(&conn, &profile_id, "Harbour lights — clip");
        let release = fixtures::release(&conn, &clip.id, "youtube", None);
        set_fields(
            &conn,
            &release.id,
            &BTreeMap::from([("description".to_owned(), "mine".to_owned())]),
        )
        .unwrap();
        let message = answered(
            &conn,
            &profile_id,
            &release.id,
            serde_json::json!({
                "title": "Harbour lights",
                "description": "theirs",
                "tags": "sea, night",
            }),
        );

        let filled = fill_from_proposal(&conn, &message).unwrap();

        assert_eq!(filled, vec!["tags".to_owned(), "title".to_owned()]);
        assert_eq!(written(&conn, &release.id, "title"), "Harbour lights");
        assert_eq!(written(&conn, &release.id, "description"), "mine");
        let waiting = release_meta::pending(&conn, &release.id).unwrap();
        assert_eq!(waiting.len(), 1);
        assert_eq!(
            waiting[0]
                .fields
                .iter()
                .map(|field| (
                    field.key.as_str(),
                    field.proposed.as_str(),
                    field.current.as_str()
                ))
                .collect::<Vec<_>>(),
            vec![("description", "theirs", "mine")],
            "only what would change is offered"
        );
        assert!(
            fill_from_proposal(&conn, &message).unwrap().is_empty(),
            "an answer is filled from once"
        );

        let outcome = crate::actions::proposal::apply(
            &conn,
            &message,
            crate::actions::proposal::Overrides::default(),
        )
        .unwrap();
        assert_eq!(outcome.release_fields, vec!["description".to_owned()]);
        assert_eq!(written(&conn, &release.id, "description"), "theirs");
        assert!(
            release_meta::pending(&conn, &release.id)
                .unwrap()
                .is_empty()
        );
    }

    /// An answer with nothing left to decide is marked kept as it lands; one
    /// taken a field at a time writes only the fields taken.
    #[test]
    fn an_answer_is_kept_whole_or_a_field_at_a_time() {
        let (conn, profile_id) = fixtures::workspace();
        let clip = fixtures::video(&conn, &profile_id, "Harbour lights — clip");
        let empty = fixtures::release(&conn, &clip.id, "youtube", None);
        let whole = answered(
            &conn,
            &profile_id,
            &empty.id,
            serde_json::json!({ "title": "Harbour lights" }),
        );
        fill_from_proposal(&conn, &whole).unwrap();
        let message = crate::assistant::message(&conn, &whole).unwrap().unwrap();
        assert!(message.meta.contains_key("applied"));

        let premiere = fixtures::video(&conn, &profile_id, "Harbour lights (premiere)");
        let started = fixtures::release(&conn, &premiere.id, "premiere", None);
        set_fields(
            &conn,
            &started.id,
            &BTreeMap::from([
                ("title".to_owned(), "a".to_owned()),
                ("description".to_owned(), "b".to_owned()),
            ]),
        )
        .unwrap();
        let offered = answered(
            &conn,
            &profile_id,
            &started.id,
            serde_json::json!({ "title": "A", "description": "B" }),
        );
        fill_from_proposal(&conn, &offered).unwrap();
        crate::actions::proposal::apply(
            &conn,
            &offered,
            crate::actions::proposal::Overrides {
                items: Some(vec!["title".into()]),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(written(&conn, &started.id, "title"), "A");
        assert_eq!(written(&conn, &started.id, "description"), "b");
    }

    /// A song has no door of its own: it goes out as the works made from it,
    /// and saying so beats listing the doors it does not have (v0.86).
    #[test]
    fn a_release_on_a_work_that_never_goes_out_itself_is_refused_as_such() {
        let (conn, profile_id) = fixtures::workspace();
        let song = fixtures::song(&conn, &profile_id, "Harbour lights");

        let refused = create(
            &conn,
            NewRelease {
                work_id: song.id,
                kind: "youtube".into(),
                scheduled_at: None,
                meta: None,
                scheduled_time: None,
                time_zone: None,
            },
        )
        .unwrap_err();

        assert_eq!(refused.refusal().map(|r| r.code), Some("release.noDoors"));
    }

    /// The place is the publication's until it goes out: changed to a door
    /// its kind has, refused for one it has not, and refused once it went.
    #[test]
    fn the_place_changes_until_it_goes_out() {
        let (conn, profile_id) = fixtures::workspace();
        let audio = fixtures::work(&conn, &profile_id, "audio", "Tide (audio)");
        let planned = fixtures::release(&conn, &audio.id, "youtube", None);
        let to = |door: &str| {
            update(
                &conn,
                &planned.id,
                ReleasePatch {
                    kind: Some(door.into()),
                    ..ReleasePatch::default()
                },
            )
        };

        assert_eq!(to("streaming").unwrap().kind, "streaming");
        assert_eq!(
            to("premiere").unwrap_err().refusal().map(|r| r.code),
            Some("release.unknownKind")
        );
        mark_released(&conn, &planned.id, None, None, None).unwrap();
        assert_eq!(
            to("youtube").unwrap_err().refusal().map(|r| r.code),
            Some("release.placeAfterOut")
        );
    }

    /// The link pasted with the mark said it went out through another door
    /// of the same work (v0.97): the mark moves it there, the title takes the
    /// new door's tail, and one undo puts back the door, the title and the
    /// plan together. A door the work's kind has not got is refused, and
    /// nothing is marked.
    #[test]
    fn a_mark_can_name_the_door_it_went_out_through_and_one_undo_takes_both_back() {
        let (conn, profile_id) = fixtures::workspace();
        fixtures::with_audio_tails(&conn, &profile_id);
        let audio = fixtures::audio_after_its_clip(&conn, &profile_id, "Tide (audio)");
        let planned = fixtures::release(&conn, &audio.id, "youtube", Some("2026-10-01"));
        let titled = set_fields(
            &conn,
            &planned.id,
            &BTreeMap::from([("title".to_owned(), "Tide".to_owned())]),
        )
        .unwrap();
        assert_eq!(
            titled.meta["title"], "Tide (audio)",
            "the youtube door's tail"
        );

        let refused =
            mark_released(&conn, &planned.id, None, None, Some("premiere".into())).unwrap_err();
        assert_eq!(
            refused.refusal().map(|r| r.code),
            Some("release.unknownKind")
        );
        assert_eq!(
            release::get(&conn, &planned.id).unwrap().unwrap().status,
            release::PLANNED
        );

        let out = mark_released(
            &conn,
            &planned.id,
            Some("https://open.spotify.com/track/1".into()),
            None,
            Some("streaming".into()),
        )
        .unwrap();
        assert_eq!(out.kind, "streaming");
        assert_eq!(out.status, release::RELEASED);
        assert_eq!(
            out.meta["title"], "Tide",
            "the streaming door keeps no tail"
        );

        let offer = crate::undo::last(&conn).unwrap().unwrap();
        crate::undo::undo(&conn, &offer.operation_id).unwrap();
        let back = release::get(&conn, &planned.id).unwrap().unwrap();
        assert_eq!(back.status, release::PLANNED);
        assert_eq!(back.kind, "youtube");
        assert_eq!(back.meta["title"], "Tide (audio)");
    }

    /// The premiere's year follows the day the release is moved to, and an
    /// undo of the move puts the year back with the day: the tail is settled
    /// by the same write the undo goes through (ADR 0067).
    #[test]
    fn an_undo_of_a_move_puts_the_premieres_year_back() {
        let (conn, profile_id) = fixtures::workspace();
        fixtures::with_audio_tails(&conn, &profile_id);
        let audio = fixtures::work(&conn, &profile_id, "audio", "Tide (audio)");
        let planned = fixtures::release(&conn, &audio.id, "youtube", Some("2026-12-30"));
        set_fields(
            &conn,
            &planned.id,
            &BTreeMap::from([("title".to_owned(), "Tide".to_owned())]),
        )
        .unwrap();
        let title = || {
            release::get(&conn, &planned.id).unwrap().unwrap().meta["title"]
                .as_str()
                .unwrap()
                .to_owned()
        };
        assert_eq!(title(), "Tide (Song premiere 2026)");

        update(
            &conn,
            &planned.id,
            ReleasePatch {
                scheduled_at: Some(Some("2027-01-06".into())),
                ..ReleasePatch::default()
            },
        )
        .unwrap();
        assert_eq!(title(), "Tide (Song premiere 2027)");

        let offer = crate::undo::last(&conn).unwrap().unwrap();
        crate::undo::undo(&conn, &offer.operation_id).unwrap();
        assert_eq!(title(), "Tide (Song premiere 2026)");
    }

    /// A release taken back as not out has nobody to be closed to: the mark
    /// takes its availability with it, and the undo of it brings both back
    /// (v0.249).
    #[test]
    fn a_mark_taken_back_takes_the_closing_with_it_and_undo_restores_both() {
        let (conn, profile_id) = fixtures::workspace();
        let clip = fixtures::video(&conn, &profile_id, "Dawn");
        let made = fixtures::release(&conn, &clip.id, "youtube", Some("2026-10-01"));
        mark_released(&conn, &made.id, None, Some("2026-10-01".into()), None).unwrap();
        let closed = Availability {
            state: release::Closed::Private,
            since: "2026-10-09".into(),
            reason: Some("Mixed anew.".into()),
        };
        set_availability(&conn, &made.id, Some(closed.clone())).unwrap();

        assert_eq!(unmark_released(&conn, &made.id).unwrap().availability, None);

        let offer = crate::undo::last(&conn).unwrap().unwrap();
        crate::undo::undo(&conn, &offer.operation_id).unwrap();
        let back = release::get(&conn, &made.id).unwrap().unwrap();
        assert_eq!(back.status, release::RELEASED);
        assert_eq!(back.availability, Some(closed));
    }
}
