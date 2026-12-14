//! Putting out a batch of ready releases by hand, with no API (v0.159,
//! FR-22 22.1 p.1) - the platform's quota is gone and a browser driven by a
//! robot is how a channel gets banned. Each release of the batch comes as one
//! step: its file and cover to drag into the browser, every field a press
//! from the clipboard, the day and the time in the channel's zone - said when
//! summer time makes the offset another than today's - and a place for the
//! link the platform gave back.
//!
//! Where a release goes is its own door's business, read from the profile
//! (ADR 0001, v0.180): the door says what it is handed - the video or the
//! track - and what its addresses look like, and one batch may hold releases
//! of several doors. Nothing here knows the name of a platform.
//!
//! This module reads; the steps write through the release's own actions:
//! the link kept, or the release marked out. A release booked on the platform
//! with its link kept goes out there by itself, so here it is marked out by
//! itself too, once its moment has come ([`due`], ADR 0099).

use std::path::Path;

use rusqlite::Connection;
use serde::Serialize;

use crate::error::Result;
use crate::media_kind::{self, MediaKind};
use crate::profile::config::{DoorFile, Label, ProfileConfig, Rhythm, link_fits};
use crate::release::{self, Release};
use crate::work::Work;

/// One release of a pack, as its step shows it.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct StudioItem {
    pub release: Release,
    pub work_title: String,
    /// The place it goes out at, as the profile calls it.
    pub door: Label,
    /// What a link to something put out there looks like, as the profile's
    /// patterns say it; empty when the place names no address, and any link
    /// is taken.
    pub links: Vec<String>,
    /// The day it goes out, `YYYY-MM-DD`.
    pub date: Option<String>,
    /// The time it goes out, `HH:MM`: the release's own, else the usual hour
    /// of its kind on its day (v0.182).
    pub time: Option<String>,
    /// Whose day: the release's zone, else the rhythm's.
    pub time_zone: Option<String>,
    /// The zone's offset at that day and time, `-03:00`.
    pub offset: Option<String>,
    /// The zone's offset today at that time: another than `offset` when
    /// summer time lies between.
    pub offset_now: Option<String>,
    /// What the place is handed: the video, or the track. None for a place
    /// handed no media - a post is its text.
    pub takes: Option<DoorFile>,
    /// The file to drag into the platform, whole.
    pub file: Option<String>,
    /// The chosen cover, whole.
    pub cover: Option<String>,
    /// The work's folder, whole.
    pub folder: Option<String>,
    /// Every field of the release with what it holds.
    pub fields: Vec<crate::release_meta::Field>,
}

/// A work of the batch that has no step, and why.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct StudioSkip {
    pub work_id: String,
    pub title: String,
    /// `noRelease` (nothing of it goes out), `released` (it is out),
    /// `noVideo` or `noAudio` (what its place is handed is not made yet).
    pub reason: String,
}

/// A batch put out by hand.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct StudioPack {
    pub items: Vec<StudioItem>,
    pub skipped: Vec<StudioSkip>,
}

/// The day `YYYY-MM-DD` and the clock `HH:MM` of `zone`, as a moment.
fn moment(zone: &str, date: &str, clock: &str) -> Option<jiff::ZonedDateTime> {
    let zone = jiff::tz::TimeZone::get(zone).ok()?;
    let day: jiff::civil::Date = date.parse().ok()?;
    let (hour, minute) = clock.split_once(':')?;
    day.at(hour.parse().ok()?, minute.parse().ok()?, 0, 0)
        .to_zoned_datetime(zone)
        .ok()
}

/// The offset of `zone` on `date` at `clock`, `-03:00`.
pub fn offset_at(zone: &str, date: &str, clock: &str) -> Option<String> {
    let seconds = moment(zone, date, clock)?.offset().seconds();
    let sign = if seconds < 0 { '-' } else { '+' };
    let minutes = seconds.unsigned_abs() / 60;
    Some(format!("{sign}{:02}:{:02}", minutes / 60, minutes % 60))
}

/// When a release goes out: its day, and the time and the zone of it - its
/// own, else the usual hour of its kind on its day ([`release::hour_of`]).
struct Slot {
    date: Option<String>,
    time: Option<String>,
    time_zone: Option<String>,
}

impl Slot {
    fn of(release: &Release, work_kind: &str, rhythm: Option<&Rhythm>) -> Self {
        let hour = release::hour_of(release, work_kind, rhythm);
        Self {
            date: release
                .scheduled_at
                .as_deref()
                .and_then(|at| at.get(..10))
                .map(str::to_owned),
            time: hour.as_ref().map(|hour| hour.time.clone()),
            // A zone named with no hour still says whose day it is.
            time_zone: hour.and_then(|hour| hour.time_zone).or_else(|| {
                release
                    .time_zone
                    .clone()
                    .or_else(|| rhythm.and_then(|one| one.timezone.clone()))
            }),
        }
    }

    /// Whether the moment is past at `now`. A slot with a clock but no zone,
    /// or with no clock at all, comes with its day as the person's own
    /// calendar shows it - `today`: the backend knows only UTC.
    fn has_come(&self, now: &str, today: &str) -> bool {
        let Some(date) = self.date.as_deref() else {
            return false;
        };
        let at = self
            .time_zone
            .as_deref()
            .zip(self.time.as_deref())
            .and_then(|(zone, clock)| moment(zone, date, clock));
        match (at, now.parse::<jiff::Timestamp>()) {
            (Some(at), Ok(now)) => at.timestamp() <= now,
            _ => date <= today,
        }
    }
}

/// Whether a release of a work of `work_kind` has its moment past, or has
/// none to wait for.
pub fn is_out_by(
    release: &Release,
    work_kind: &str,
    rhythm: Option<&Rhythm>,
    now: &str,
    today: &str,
) -> bool {
    let slot = Slot::of(release, work_kind, rhythm);
    slot.date.is_none() || slot.has_come(now, today)
}

/// What a link has to look like to be one of something put out by `release`:
/// the patterns of its door, as [`ProfileConfig::place_links`] gathers them.
pub fn links_of(config: &ProfileConfig, release: &Release) -> Vec<String> {
    config
        .all_release_kinds()
        .iter()
        .find(|door| door.key == release.kind)
        .map(|door| config.place_links(door))
        .unwrap_or_default()
}

/// Whether `url` is a link to something at a place known by `links`: any
/// address at all, for a place that names none.
pub fn is_link_at(url: &str, links: &[String]) -> bool {
    if links.is_empty() {
        return crate::profile::config::is_web_link(url);
    }
    links.iter().any(|pattern| link_fits(url, pattern))
}

/// The planned releases that went out by themselves (ADR 0099): booked on the
/// platform - the link it gave back is kept on the release and is a link of
/// its place - and their moment has come.
///
/// A release that was marked out once and put back is left alone: the person
/// said it did not go out, and a sweep marking it again a minute later would
/// be arguing with them.
pub fn due(conn: &Connection, profile_id: &str, now: &str, today: &str) -> Result<Vec<Release>> {
    let config = crate::profile::config_for(conn, profile_id)?;
    let mut statement = conn.prepare(
        "SELECT r.id, w.kind FROM release r JOIN work w ON w.id = r.work_id
          WHERE w.profile_id = ?1 AND r.status = ?2
            AND r.scheduled_at IS NOT NULL AND trim(coalesce(r.url, '')) <> ''
          ORDER BY r.scheduled_at, r.rowid",
    )?;
    let ids = statement
        .query_map(rusqlite::params![profile_id, release::PLANNED], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut out = Vec::new();
    for (id, work_kind) in ids {
        let Some(found) = release::get(conn, &id)? else {
            continue;
        };
        let at_its_place = found
            .url
            .as_deref()
            .is_some_and(|url| is_link_at(url, &links_of(&config, &found)));
        if at_its_place
            && Slot::of(&found, &work_kind, config.rhythm.as_ref()).has_come(now, today)
            && !was_marked(conn, &found.id)?
        {
            out.push(found);
        }
    }
    Ok(out)
}

/// Whether the log holds a mark of this release: alone, or among others.
fn was_marked(conn: &Connection, release_id: &str) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM operation
          WHERE kind IN ('release.markReleased', 'release.markReleasedBatch')
            AND instr(params, ?1) > 0)",
        [release_id],
        |row| row.get(0),
    )?)
}

/// The file a place is handed for a work: its finished file when that is what
/// the place takes, else one attached to it, else one in its folder - the
/// track of an audio release stands beside the video it was made into.
fn file_of(
    conn: &Connection,
    config: &ProfileConfig,
    work: &Work,
    place: &crate::folder::WorkFolder,
    takes: DoorFile,
) -> Result<Option<String>> {
    let wanted = match takes {
        DoorFile::Video => MediaKind::Video,
        DoorFile::Audio => MediaKind::Audio,
    };
    let is = |path: &String| media_kind::of_file(Path::new(path)) == wanted;
    if let Some(finished) = place.file.path.clone().filter(is) {
        return Ok(Some(finished));
    }
    if let Some(attached) = crate::asset::for_work(conn, &work.id)?
        .into_iter()
        .map(|asset| asset.path)
        .find(is)
    {
        return Ok(Some(attached));
    }
    // A video lying in the folder that the kind's rule does not take is a
    // take or a draft, and not guessed at; a track is looked for, as the
    // rule speaks of the video.
    if takes == DoorFile::Video {
        return Ok(None);
    }
    Ok(crate::folder::of_work(conn, config, work)?
        .files
        .into_iter()
        .map(|file| file.path)
        .find(is))
}

/// The pack of these works' releases: one step for each that is still to go
/// out and has what its place is handed, in the order they go out.
pub fn pack(conn: &Connection, work_ids: &[String], today: &str) -> Result<StudioPack> {
    let mut items = Vec::new();
    let mut skipped = Vec::new();
    for work_id in work_ids {
        let Some(work) = crate::work::get(conn, work_id)? else {
            continue;
        };
        let skip = |reason: &str| StudioSkip {
            work_id: work.id.clone(),
            title: work.title.clone(),
            reason: reason.to_owned(),
        };
        let Some(found) = release::of_work(conn, &work.id)? else {
            skipped.push(skip("noRelease"));
            continue;
        };
        if found.status == release::RELEASED {
            skipped.push(skip("released"));
            continue;
        }
        let config = crate::profile::config_for(conn, &work.profile_id)?;
        let kind = config.vocabulary(&work.kind);
        let door = kind.release_kinds.iter().find(|one| one.key == found.kind);
        let place = crate::folder::locate(conn, &config, &work)?;
        let takes = door.and_then(|door| door.file_for(kind.file.as_deref()));
        let file = match takes {
            Some(takes) => file_of(conn, &config, &work, &place, takes)?,
            None => None,
        };
        if let (Some(takes), None) = (takes, &file) {
            skipped.push(skip(match takes {
                DoorFile::Video => "noVideo",
                DoorFile::Audio => "noAudio",
            }));
            continue;
        }
        let Slot {
            date,
            time,
            time_zone,
        } = Slot::of(&found, &work.kind, config.rhythm.as_ref());
        let at = |day: &str| {
            time_zone
                .as_deref()
                .zip(time.as_deref())
                .and_then(|(zone, clock)| offset_at(zone, day, clock))
        };
        items.push(StudioItem {
            door: door.map_or_else(
                || Label::from(found.kind.as_str()),
                |door| door.label.clone(),
            ),
            links: links_of(&config, &found),
            offset: date.as_deref().and_then(at),
            offset_now: at(today),
            date,
            time,
            time_zone,
            takes,
            file,
            cover: crate::asset::cover_of(conn, &work.id)?.map(|asset| asset.path),
            folder: place.path.clone(),
            fields: crate::release_meta::fields(conn, &found.id)?,
            work_title: work.title.clone(),
            release: found,
        });
    }
    items.sort_by(|a, b| {
        a.date
            .cmp(&b.date)
            .then_with(|| a.time.cmp(&b.time))
            .then_with(|| a.work_title.cmp(&b.work_title))
    });
    Ok(StudioPack { items, skipped })
}

#[cfg(test)]
mod tests;
