//! What happened outside kilna, recorded by an agent as kilna's own gestures
//! (v0.183, ADR 0103).
//!
//! An agent proposes what a person makes (ADR 0016). What happened elsewhere -
//! a video put up on its platform, the numbers the platform counted - is not
//! made by anyone in kilna, and kilna can check it itself: a link is held to
//! the patterns of its place, a day is a day, a row of numbers is matched to
//! its release by the video's id in the release's link. Such a fact is written
//! at once, as the gesture a person's own mark or import is - the bank's items
//! used on the day, the premiere's tails settled, the work and what it was
//! made from restated - with no click. One call is one gesture, which one undo
//! takes back whole, and one line in the history naming who recorded it.

use rusqlite::Connection;
use serde::Serialize;

use super::count;
use crate::analytics::AnalyticsImport;
use crate::db::unit::atomically;
use crate::error::{Error, Result};
use crate::journal::Record;
use crate::profile::config::{ProfileConfig, door_of_link, is_link_at, web_address};
use crate::release::{self, Availability, Closed, Release, ReleasePatch};

/// A release as it stands elsewhere: the link its platform gave back, the
/// day it went out when it did, the place, when it is not the one planned,
/// and who can still see it there.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReleaseFact {
    pub release_id: String,
    /// Absent, the link kept stands.
    pub url: Option<String>,
    /// `YYYY-MM-DD`. Absent, the release is booked there and not out yet:
    /// only its link is kept, and the window marks it out when its moment
    /// comes (ADR 0099). Of one that is out already, the day it truly went
    /// out: another day than the one kept sets it right (v0.250, ADR 0145).
    pub out_on: Option<String>,
    /// A door of the work's kind. Absent, the release's own, or the one door
    /// the link names when it is not of the release's own place.
    pub door: Option<String>,
    /// Who can see it there now (v0.249, ADR 0144). Absent, what is kept
    /// stands.
    pub openness: Option<Openness>,
}

/// Who can see a release on its platform, as the platform or a person says
/// it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Openness {
    /// None for one open to everyone.
    pub closed: Option<Closed>,
    /// Since when, `YYYY-MM-DD`, when it is said.
    pub since: Option<String>,
    /// The day it was seen so: the day kept when none is said.
    pub seen: String,
    pub reason: Option<String>,
}

/// What a recorded fact did to its release.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
#[ts(rename = "RecordedAs")]
pub enum Done {
    /// Marked out on its day, with its link.
    Out,
    /// Its link kept: booked and not out yet, or out under another link.
    Linked,
    /// Out as it was, and the day it went out set right.
    Redated,
    /// Out as it was, and who can see it there changed: closed, opened, or
    /// taken down.
    Availability,
    /// Already so: the link is the one kept, and it is out if it was said to
    /// be.
    Unchanged,
}

/// One release a call recorded, as it stands after.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RecordedRelease {
    pub release: String,
    /// The work it is the release of.
    pub title: String,
    /// The place it went out at.
    pub door: String,
    pub done: Done,
    /// The link as kept.
    pub url: String,
    /// The day it went out, when it is out.
    pub out_on: Option<String>,
    /// Who can still see it there, when that is not everyone.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub availability: Option<Availability>,
}

/// One fact a call could not record, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RefusedFact {
    /// Where it stood among the facts given, counted from 0.
    pub index: usize,
    pub release: String,
    /// Why, in English: what an agent reads.
    pub reason: String,
    /// Why, as the window says it in its own language (v0.224).
    #[serde(skip)]
    pub cause: crate::error::Reason,
}

/// What a call recorded, and what it left.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct RecordedReleases {
    pub recorded: Vec<RecordedRelease>,
    pub refused: Vec<RefusedFact>,
}

/// How many releases a call did each thing to.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    /// Marked out.
    pub out: usize,
    /// Only kept a link.
    pub linked: usize,
    /// Given the day they truly went out on.
    pub redated: usize,
    /// Closed or opened there.
    pub stood: usize,
    /// Already so.
    pub unchanged: usize,
}

impl Counts {
    /// How many changed at all.
    pub fn changed(self) -> usize {
        self.out + self.linked + self.redated + self.stood
    }
}

impl RecordedReleases {
    /// What the call did, counted.
    pub fn counts(&self) -> Counts {
        let of = |done: Done| self.recorded.iter().filter(|one| one.done == done).count();
        Counts {
            out: of(Done::Out),
            linked: of(Done::Linked),
            redated: of(Done::Redated),
            stood: of(Done::Availability),
            unchanged: of(Done::Unchanged),
        }
    }
}

/// Record releases as they went out on their platforms, `client` naming who
/// says so.
///
/// Every fact is checked on its own: one the space cannot take - a link of
/// another place, a day that is none, a release that is not there - is passed
/// over with the reason, and the rest is recorded. What is recorded is one
/// gesture with one line in the history, and nothing at all when every fact
/// was already so.
pub fn releases(
    conn: &Connection,
    client: &str,
    facts: &[ReleaseFact],
) -> Result<RecordedReleases> {
    crate::db::unit::named(conn, "recordReleases", |conn| {
        let profile_id = super::active_profile_id(conn)?;
        let config = crate::profile::config_for(conn, &profile_id)?;
        let mut out = RecordedReleases::default();
        for (index, fact) in facts.iter().enumerate() {
            match atomically(conn, |conn| one(conn, &profile_id, &config, fact)) {
                Ok(done) => out.recorded.push(done),
                Err(cause) if is_the_facts(&cause) => out.refused.push(RefusedFact {
                    index,
                    release: fact.release_id.clone(),
                    reason: cause.to_string(),
                    cause: cause.reason(),
                }),
                Err(cause) => return Err(cause),
            }
        }
        let counts = out.counts();
        if counts.changed() > 0 {
            crate::journal::record(
                conn,
                &profile_id,
                Record::new("release.recorded")
                    .param("client", client)
                    .param("count", count(counts.changed()))
                    .param("out", count(counts.out))
                    .param("linked", count(counts.linked)),
            );
        }
        Ok(out)
    })
}

/// Whether a failure is the fact's own - what it named, or what it said -
/// rather than the space's: a space another machine holds refuses every
/// fact, and is said once.
fn is_the_facts(cause: &Error) -> bool {
    match cause {
        Error::NotFound { .. } => true,
        Error::Refused(refusal) => refusal.code != "space.readOnly",
        _ => false,
    }
}

/// Record one fact, as the mark, or the edit of the link, a person would
/// make. For a caller with a gesture of its own; the rest go through
/// [`releases`].
pub(crate) fn one(
    conn: &Connection,
    profile_id: &str,
    config: &ProfileConfig,
    fact: &ReleaseFact,
) -> Result<RecordedRelease> {
    let missing = || Error::not_found("release", fact.release_id.clone());
    let found = release::get(conn, &fact.release_id)?.ok_or_else(missing)?;
    // A release of another profile in the same file is not this space's: it
    // is as missing here as one that is not there at all.
    let work = crate::work::get(conn, &found.work_id)?
        .filter(|work| work.profile_id == profile_id)
        .ok_or_else(missing)?;
    if let Some(day) = fact.out_on.as_deref()
        && !crate::time::is_date(day)
    {
        return Err(Error::refused("release.badDay").param("value", day));
    }
    let door = place_of(
        config,
        &work.kind,
        &found,
        fact.url.as_deref(),
        fact.door.as_deref(),
    )?;
    let moving = (door != found.kind).then(|| door.clone());
    // The link said, when it is not the one kept already.
    let kept = found.url.as_deref().map(web_address);
    let fresh = fact
        .url
        .as_deref()
        .map(web_address)
        .filter(|url| kept.as_deref() != Some(url.as_str()));

    let (done, after) = if found.status == release::RELEASED {
        if moving.is_some() {
            return Err(Error::refused("release.placeAfterOut").param("title", work.title));
        }
        // The day it truly went out, when another was kept (v0.250): what is
        // recorded is what the platform says, and the mark was a guess.
        let day = fact
            .out_on
            .as_deref()
            .filter(|day| found.out_day() != Some(*day));
        match (fresh, day) {
            (None, None) => (Done::Unchanged, found),
            (url, None) => (Done::Linked, link(conn, &found.id, url, None)?),
            (url, Some(day)) => {
                if url.is_some() {
                    link(conn, &found.id, url, None)?;
                }
                let redated = super::release::set_out_day(conn, &found.id, day)?;
                (Done::Redated, redated)
            }
        }
    } else if let Some(day) = &fact.out_on {
        // A link is what kilna holds a fact to: one that says only a day, of
        // a release kilna neither has out nor has a link of, says nothing it
        // could check.
        if fact.url.is_none() && found.url.is_none() && fact.openness.is_none() {
            return Err(Error::refused("release.outNeedsLink").param("title", work.title));
        }
        // The link is kept as an edit of its own before the mark: a mark
        // taken back keeps the link it was made with, as a person's does,
        // but a recorded fact taken back is taken back whole - a wrong link
        // left behind would match the next export's numbers to it.
        if fresh.is_some() {
            link(conn, &found.id, fresh, None)?;
        }
        let out = super::release::mark_released(conn, &found.id, None, Some(day.clone()), moving)?;
        (Done::Out, out)
    } else if fresh.is_none() && moving.is_none() {
        (Done::Unchanged, found)
    } else {
        (Done::Linked, link(conn, &found.id, fresh, moving)?)
    };
    let stood = match &fact.openness {
        Some(said) => stand(conn, &after, said)?,
        None => None,
    };
    let (done, after) = match stood {
        Some(stood) if done == Done::Unchanged => (Done::Availability, stood),
        Some(stood) => (done, stood),
        None => (done, after),
    };

    Ok(RecordedRelease {
        release: after.id.clone(),
        title: work.title,
        door: after.kind.clone(),
        done,
        url: after.url.clone().unwrap_or_default(),
        out_on: (after.status == release::RELEASED)
            .then(|| after.released_at.as_deref().and_then(|at| at.get(..10)))
            .flatten()
            .map(str::to_owned),
        availability: after.availability,
    })
}

/// Keep who can see a release there now, or nothing when it is kept so
/// already. The same state seen again keeps the day and the reason it was
/// given: a platform says neither.
fn stand(conn: &Connection, found: &Release, said: &Openness) -> Result<Option<Release>> {
    let held = found.availability.as_ref();
    let next = said.closed.map(|state| {
        let same = held.filter(|held| held.state == state);
        Availability {
            state,
            since: said
                .since
                .clone()
                .or_else(|| same.map(|held| held.since.clone()))
                .unwrap_or_else(|| said.seen.clone()),
            reason: said
                .reason
                .clone()
                .or_else(|| same.and_then(|held| held.reason.clone())),
        }
    });
    if next.as_ref() == held {
        return Ok(None);
    }
    super::release::set_availability(conn, &found.id, next).map(Some)
}

/// A release whose platform says another thing of who can see it than was
/// kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(rename = "AvailabilityChange")]
pub struct Stood {
    pub release: String,
    /// The work it is the release of.
    pub title: String,
    /// What was kept before; none for open to everyone.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub was: Option<Closed>,
    /// What stands now; none for open to everyone.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub now: Option<Availability>,
}

/// Keep who can see each release, as its platform was read, as one gesture.
/// Only what changed is written, and only that comes back. A release gone
/// since it was read is passed over.
pub fn openness(conn: &Connection, readings: &[(String, Openness)]) -> Result<Vec<Stood>> {
    crate::db::unit::named(conn, "recordAvailability", |conn| {
        let mut changed = Vec::new();
        for (id, said) in readings {
            let Some(found) = release::get(conn, id)? else {
                continue;
            };
            if let Some(after) = stand(conn, &found, said)? {
                changed.push(Stood {
                    release: found.id,
                    title: crate::journal::work_title(conn, &found.work_id).unwrap_or_default(),
                    was: found.availability.map(|held| held.state),
                    now: after.availability,
                });
            }
        }
        Ok(changed)
    })
}

/// Keep a release's link, and move it to the door the link went out
/// through: the edit the release's form makes.
fn link(conn: &Connection, id: &str, url: Option<String>, door: Option<String>) -> Result<Release> {
    super::release::update(
        conn,
        id,
        ReleasePatch {
            url: url.map(Some),
            kind: door,
            ..ReleasePatch::default()
        },
    )
}

/// The door a recorded link went out through: the one named, when the link
/// is of its place; the release's own, when the link is of that; else the one
/// door of the work's kind the link names, as the window reads a link pasted
/// into its mark (v0.97). A link of no door it could be is refused. With no
/// link said, the door named, else the release's own.
fn place_of(
    config: &ProfileConfig,
    work_kind: &str,
    found: &Release,
    url: Option<&str>,
    named: Option<&str>,
) -> Result<String> {
    let Some(url) = url else {
        return match named {
            Some(door) => config
                .require_release_kind(work_kind, door)
                .map(|_| door.to_owned()),
            None => Ok(found.kind.clone()),
        };
    };
    let links_of = |key: &str| {
        config
            .all_release_kinds()
            .iter()
            .find(|door| door.key == key)
            .map(|door| config.place_links(door))
            .unwrap_or_default()
    };
    let not_of = |door: &str| {
        Error::refused("studio.notALink")
            .param("url", url.trim())
            .param("door", config.door_named(work_kind, door))
    };
    if let Some(door) = named {
        config.require_release_kind(work_kind, door)?;
        return if is_link_at(url, &links_of(door)) {
            Ok(door.to_owned())
        } else {
            Err(not_of(door))
        };
    }
    if is_link_at(url, &links_of(&found.kind)) {
        return Ok(found.kind.clone());
    }
    door_of_link(url, &config.vocabulary(work_kind).release_kinds)
        .map(|door| door.key.clone())
        .ok_or_else(|| not_of(&found.kind))
}

/// Keep the numbers of a platform's export on the releases its rows were
/// matched to, `client` naming who brought them: the import of v0.160 as one
/// gesture, with a line in the history. How many releases were given
/// numbers.
pub fn analytics(conn: &Connection, client: &str, import: &AnalyticsImport) -> Result<u32> {
    crate::db::unit::named(conn, "importNumbers", |conn| {
        let kept = super::analytics::keep(conn, import)?;
        if kept > 0 {
            let profile_id = super::active_profile_id(conn)?;
            crate::journal::record(
                conn,
                &profile_id,
                Record::new("release.numbersRecorded")
                    .param("client", client)
                    .param("count", kept),
            );
        }
        Ok(kept)
    })
}

#[cfg(test)]
mod tests;
