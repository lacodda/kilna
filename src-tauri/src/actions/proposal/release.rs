//! What a release goes out under and when, and the releases a package plans.

use super::*;
use crate::actions;

/// What is wrong with the words and the day proposed for a release.
pub(super) fn check(
    on: &On<'_>,
    release_id: &str,
    fields: &Map<String, Value>,
    slot: Option<&ProposedSlot>,
) -> Result<Vec<Reason>> {
    let On {
        conn, overrides, ..
    } = *on;
    let mut problems = Problems::default();
    let mut note = |outcome: Result<()>| problems.note(outcome);

    match crate::release::get(conn, release_id)? {
        None => note(Err(Error::not_found("release", release_id))),
        Some(found) => {
            // A release that went out since has no slot to move: the day
            // it went out is a fact, and set right as one.
            let taken = |key: &str| overrides.takes_key(key);
            if let Some(slot) = slot.filter(|_| taken(SLOT)) {
                note(slot.becomes.check());
                if found.status == crate::release::RELEASED {
                    note(Err(Error::refused("release.slotAfterOut").param(
                        "title",
                        crate::journal::work_title(conn, &found.work_id).unwrap_or_default(),
                    )));
                }
            }
            let known = crate::release_meta::fields(conn, release_id)?;
            for key in fields.keys() {
                if !known.iter().any(|field| field.key == *key) {
                    note(Err(
                        Error::refused("release.unknownField").param("field", key.as_str())
                    ));
                }
            }
            if let Some(items) = &overrides.items {
                if items.is_empty() {
                    note(Err(Error::refused("proposal.nothingTaken")));
                }
                for key in items {
                    if !fields.contains_key(key) && !(key == SLOT && slot.is_some()) {
                        note(Err(
                            Error::refused("release.unknownField").param("field", key.as_str())
                        ));
                    }
                }
            }
        }
    }
    Ok(problems.0)
}

/// Write what the person took of a release: its fields, and when it goes out.
pub(super) fn keep(
    on: &On<'_>,
    release_id: String,
    fields: Map<String, Value>,
    slot: Option<ProposedSlot>,
    outcome: &mut Outcome,
) -> Result<()> {
    let On {
        conn, overrides, ..
    } = *on;
    let slot = slot.filter(|_| overrides.takes_key(SLOT));
    let taken: std::collections::BTreeMap<String, String> = fields
        .into_iter()
        .filter(|(key, _)| overrides.takes_key(key))
        .filter_map(|(key, value)| Some((key, value.as_str()?.to_owned())))
        .collect();
    if !taken.is_empty() {
        let written = actions::release::set_fields(conn, &release_id, &taken)?;
        outcome.work_id = Some(written.work_id);
    }
    outcome.release_fields = taken.into_keys().collect();
    // Only what it says of the slot: a day moved on the calendar
    // since the proposal was made stays where the person put it.
    if let Some(slot) = slot {
        let moved = slot.becomes.over(&slot.was);
        let booked = actions::release::update(conn, &release_id, moved)?;
        outcome.work_id = Some(booked.work_id);
        outcome.release_fields.push(SLOT.to_owned());
    }
    outcome.releases.push(release_id);
    Ok(())
}

/// A packaged release written into the one a work made from another was
/// planned: its day and what it goes out as (v0.186).
pub(super) fn fill(conn: &Connection, release_id: &str, packaged: PackagedRelease) -> Result<()> {
    if packaged.scheduled_at.is_none()
        && packaged.scheduled_time.is_none()
        && packaged.time_zone.is_none()
        && packaged.fields.is_empty()
    {
        return Ok(());
    }
    actions::release::update(
        conn,
        release_id,
        crate::release::ReleasePatch {
            scheduled_at: packaged.scheduled_at.map(Some),
            scheduled_time: packaged.scheduled_time.map(Some),
            time_zone: packaged.time_zone.map(Some),
            meta: (!packaged.fields.is_empty()).then_some(packaged.fields),
            ..crate::release::ReleasePatch::default()
        },
    )?;
    Ok(())
}

/// What is wrong with the releases a package plans. A publication goes out
/// once (ADR 0051): one that has its release takes only what was said of that
/// one, and nothing takes two.
pub(super) fn check_planned(
    on: &On<'_>,
    title: Option<&str>,
    releases: &[PackagedRelease],
    note: &mut impl FnMut(Result<()>),
) -> Result<()> {
    let named = |title: Option<&str>| {
        Error::refused("release.onePerPublication").param("title", title.unwrap_or_default())
    };
    if releases.len() > 1 {
        note(Err(named(title)));
    }
    for packaged in releases {
        note(packaged.slot().check());
    }
    let (Some(work_id), Some(packaged)) = (&on.chat.work_id, releases.first()) else {
        return Ok(());
    };
    let Some(standing) = crate::release::of_work(on.conn, work_id)? else {
        return Ok(());
    };
    let of = crate::journal::work_title(on.conn, work_id);
    if packaged.was.is_none() || packaged.kind != standing.kind {
        note(Err(named(of.as_deref())));
    } else if standing.status == crate::release::RELEASED && moves(packaged) {
        note(Err(
            Error::refused("release.slotAfterOut").param("title", of.unwrap_or_default())
        ));
    }
    Ok(())
}

/// Whether what is said of a release the work has books it anew.
fn moves(packaged: &PackagedRelease) -> bool {
    packaged
        .was
        .as_ref()
        .is_some_and(|was| *was != packaged.slot())
}

/// Write what a package says of a work's release: into the one it has, when
/// it was proposed over that one (v1.22), else as a release planned.
pub(super) fn put(conn: &Connection, work_id: &str, packaged: PackagedRelease) -> Result<String> {
    let standing = match &packaged.was {
        Some(_) => crate::release::of_work(conn, work_id)?,
        None => None,
    };
    let Some(standing) = standing else {
        return plan(conn, work_id, packaged);
    };
    if let Some(was) = packaged.was.as_ref().filter(|_| moves(&packaged)) {
        actions::release::update(conn, &standing.id, packaged.slot().over(was))?;
    }
    let fields: std::collections::BTreeMap<String, String> = packaged
        .fields
        .into_iter()
        .filter_map(|(key, value)| Some((key, value.as_str()?.to_owned())))
        .collect();
    if !fields.is_empty() {
        actions::release::set_fields(conn, &standing.id, &fields)?;
    }
    Ok(standing.id)
}

/// Plan a release, with what it goes out as.
fn plan(conn: &Connection, work_id: &str, packaged: PackagedRelease) -> Result<String> {
    let created = actions::release::create(
        conn,
        crate::release::NewRelease {
            work_id: work_id.to_owned(),
            kind: packaged.kind,
            scheduled_at: packaged.scheduled_at,
            meta: Some(packaged.fields),
            scheduled_time: packaged.scheduled_time,
            time_zone: packaged.time_zone,
        },
    )?;
    Ok(created.id)
}
