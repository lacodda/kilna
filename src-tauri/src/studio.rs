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
//! The same steps are what an agent outside the window reads of the days to
//! come (v0.188, ADR 0108): `outgoing` over a span of days, with the moment
//! each goes out as an instant, so a script that uploads does not work out
//! the folder, the file, the cover and the hour again over the database.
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
use crate::profile::config::{DoorFile, Label, ProfileConfig, Rhythm, is_link_at};
use crate::release::{self, Release};
use crate::work::Work;

/// One release of a pack, as its step shows it.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct StudioItem {
    pub release: Release,
    pub work_title: String,
    /// The kind of the work that goes out, by key (v0.188).
    pub work_kind: String,
    /// The place it goes out at, as the profile calls it.
    pub door: Label,
    /// What a link to something put out there looks like, as the profile's
    /// patterns say it; empty when the place names no address, and any link
    /// is taken.
    pub links: Vec<String>,
    /// The patterns of its own door alone (v0.188), its usual form first:
    /// `links` adds the sibling doors at the same address, whose links a
    /// platform hands back as readily - a script that writes a link out
    /// writes it in its door's form.
    pub door_links: Vec<String>,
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
    /// The moment it goes out, as an instant in UTC - `2027-07-15T22:00:00Z`
    /// - when its day, its time and its zone are all known (v0.188).
    pub at: Option<String>,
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
    /// The plugin it goes out through, as its door names it (v0.224, ADR
    /// 0124); none for a place put out by hand.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub publisher: Option<String>,
    /// The playlists it goes in, of the ones the space keeps (v0.253).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<StudioPlaylist>>")]
    pub playlists: Vec<StudioPlaylist>,
}

/// A playlist a release goes in, as the place it goes out at is told it
/// (v0.253, ADR 0148): enough to find it there, or to make it.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct StudioPlaylist {
    pub id: String,
    pub title: String,
    /// Its page there, when kilna knows it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub url: Option<String>,
    /// The text it stands under, its hashtags at the end.
    #[serde(skip_serializing_if = "String::is_empty")]
    #[ts(optional, as = "Option<String>")]
    pub description: String,
    /// Whether the newest release goes first in it, rather than last.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub first: bool,
}

/// A work of the batch that has no step, and why.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct StudioSkip {
    pub work_id: String,
    pub title: String,
    /// The release that has no step, when there is one (v0.188).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub release_id: Option<String>,
    /// Its kind, by key, and the day it is planned for (v0.188): what a
    /// script says of it without reading it again.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub release_kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub date: Option<String>,
    /// What an address of its place looks like, as an item's `links` (v0.188):
    /// which platform it was to go out on.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<String>>")]
    pub links: Vec<String>,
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

/// The step the release `release_id` is put out by - or why it has none
/// (v0.224): what a publishing plugin is handed.
pub fn step_of(
    conn: &Connection,
    release_id: &str,
    today: &str,
) -> Result<std::result::Result<StudioItem, StudioSkip>> {
    let missing = || crate::error::Error::not_found("release", release_id.to_owned());
    let found = release::get(conn, release_id)?.ok_or_else(missing)?;
    let work = crate::work::get(conn, &found.work_id)?.ok_or_else(missing)?;
    let config = crate::profile::config_for(conn, &work.profile_id)?;
    step(conn, &config, &work, found, today, false, false)
}

/// The pack of these works' releases: one step for each that is still to go
/// out and has what its place is handed, in the order they go out.
pub fn pack(conn: &Connection, work_ids: &[String], today: &str) -> Result<StudioPack> {
    let mut pack = StudioPack {
        items: Vec::new(),
        skipped: Vec::new(),
    };
    for work_id in work_ids {
        let Some(work) = crate::work::get(conn, work_id)? else {
            continue;
        };
        let Some(found) = release::of_work(conn, &work.id)? else {
            pack.skipped.push(StudioSkip {
                work_id: work.id.clone(),
                title: work.title.clone(),
                release_id: None,
                release_kind: None,
                date: None,
                links: Vec::new(),
                reason: "noRelease".into(),
            });
            continue;
        };
        let config = crate::profile::config_for(conn, &work.profile_id)?;
        pack.take(step(conn, &config, &work, found, today, false, false)?);
    }
    pack.sort();
    Ok(pack)
}

/// Which releases [`outgoing`] reads (v0.188).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reach {
    /// The days, `YYYY-MM-DD`, first and last inside; none for every day.
    pub span: Option<(String, String)>,
    /// The releases that are out already, read as steps too - their link,
    /// their texts, their cover - rather than set apart.
    pub out: bool,
    /// The releases with no day yet, after the ones with a day.
    pub undated: bool,
    /// Every release a step whether or not its file is made: what is read
    /// to link, sync or check what is on a platform needs no file, and a
    /// video the person put up from elsewhere has none here.
    pub fileless: bool,
}

/// What goes out over the days `reach` names (v0.188, ADR 0108): every
/// release of the space planned for one of them, as the steps of a pack -
/// in the order they go out, each with its file, its cover, its fields and
/// its moment - and the ones that cannot go out yet, or are out already,
/// with why.
pub fn outgoing(
    conn: &Connection,
    profile_id: &str,
    reach: &Reach,
    today: &str,
) -> Result<StudioPack> {
    let mut statement = conn.prepare(
        "SELECT r.id, r.scheduled_at FROM release r JOIN work w ON w.id = r.work_id
          WHERE w.profile_id = ?1
          ORDER BY r.scheduled_at IS NULL, r.scheduled_at, r.rowid",
    )?;
    let found = statement
        .query_map(rusqlite::params![profile_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let config = crate::profile::config_for(conn, profile_id)?;
    let mut pack = StudioPack {
        items: Vec::new(),
        skipped: Vec::new(),
    };
    for (id, day) in found {
        let wanted = match (day.as_deref().and_then(|at| at.get(..10)), &reach.span) {
            (None, _) => reach.undated,
            (Some(_), None) => true,
            (Some(day), Some((from, to))) => from.as_str() <= day && day <= to.as_str(),
        };
        if !wanted {
            continue;
        }
        let Some(found) = release::get(conn, &id)? else {
            continue;
        };
        let Some(work) = crate::work::get(conn, &found.work_id)? else {
            continue;
        };
        pack.take(step(
            conn,
            &config,
            &work,
            found,
            today,
            reach.out,
            reach.fileless,
        )?);
    }
    // In the order they go out; what has no day yet after all of it.
    pack.items.sort_by(|a, b| {
        a.date
            .is_none()
            .cmp(&b.date.is_none())
            .then_with(|| a.date.cmp(&b.date))
            .then_with(|| a.time.cmp(&b.time))
            .then_with(|| a.work_title.cmp(&b.work_title))
    });
    Ok(pack)
}

impl StudioPack {
    fn take(&mut self, step: std::result::Result<StudioItem, StudioSkip>) {
        match step {
            Ok(item) => self.items.push(item),
            Err(skip) => self.skipped.push(skip),
        }
    }

    fn sort(&mut self) {
        self.items.sort_by(|a, b| {
            a.date
                .cmp(&b.date)
                .then_with(|| a.time.cmp(&b.time))
                .then_with(|| a.work_title.cmp(&b.work_title))
        });
    }
}

/// The step `found`, a release of `work`, is put out by - or why it has
/// none: it is out, or what its place is handed is not made yet. With
/// `out_too`, a release that is out is a step as well, whether or not its
/// file is still there: what it went out with is read, not put out again.
/// With `fileless`, every release is a step whether or not its file is
/// made: it is read, not put out.
fn step(
    conn: &Connection,
    config: &ProfileConfig,
    work: &Work,
    found: Release,
    today: &str,
    out_too: bool,
    fileless: bool,
) -> Result<std::result::Result<StudioItem, StudioSkip>> {
    let skip = |reason: &str| StudioSkip {
        work_id: work.id.clone(),
        title: work.title.clone(),
        release_id: Some(found.id.clone()),
        release_kind: Some(found.kind.clone()),
        date: found
            .scheduled_at
            .as_deref()
            .and_then(|at| at.get(..10))
            .map(str::to_owned),
        links: links_of(config, &found),
        reason: reason.to_owned(),
    };
    let is_out = found.status == release::RELEASED;
    if is_out && !out_too {
        return Ok(Err(skip("released")));
    }
    let kind = config.vocabulary(&work.kind);
    let door = kind.release_kinds.iter().find(|one| one.key == found.kind);
    let place = crate::folder::locate(conn, config, work)?;
    let takes = door.and_then(|door| door.file_for(kind.file.as_deref()));
    let file = match takes {
        Some(takes) => file_of(conn, config, work, &place, takes)?,
        None => None,
    };
    if let (Some(takes), None, false, false) = (takes, &file, is_out, fileless) {
        return Ok(Err(skip(match takes {
            DoorFile::Video => "noVideo",
            DoorFile::Audio => "noAudio",
        })));
    }
    let Slot {
        date,
        time,
        time_zone,
    } = Slot::of(&found, &work.kind, config.rhythm.as_ref());
    let offset = |day: &str| {
        time_zone
            .as_deref()
            .zip(time.as_deref())
            .and_then(|(zone, clock)| offset_at(zone, day, clock))
    };
    let at = date
        .as_deref()
        .zip(time_zone.as_deref())
        .zip(time.as_deref())
        .and_then(|((day, zone), clock)| moment(zone, day, clock))
        .map(|moment| moment.timestamp().to_string());
    let fields = crate::release_meta::fields_of(conn, config, &work.kind, &found)?;
    let mut found = found;
    let playlists: Vec<StudioPlaylist> = crate::playlist::of_release(conn, &found.id)?
        .into_iter()
        .filter(|one| !one.aside)
        .map(|one| StudioPlaylist {
            description: crate::playlist::channel::text_of(&one),
            first: one.ordering == crate::playlist::PlaylistOrder::Newest,
            id: one.id,
            title: one.title,
            url: one.url,
        })
        .collect();
    let standing: Vec<String> = playlists.iter().map(|one| one.title.clone()).collect();
    crate::release_meta::tell(
        &mut found,
        Some(&standing).filter(|names| !names.is_empty()),
    );
    Ok(Ok(StudioItem {
        door: door.map_or_else(
            || Label::from(found.kind.as_str()),
            |door| door.label.clone(),
        ),
        links: links_of(config, &found),
        door_links: door.map(|door| door.links.clone()).unwrap_or_default(),
        offset: date.as_deref().and_then(offset),
        offset_now: offset(today),
        at,
        date,
        time,
        time_zone,
        takes,
        file,
        cover: crate::asset::cover_of(conn, &work.id)?.map(|asset| asset.path),
        folder: place.path.clone(),
        fields,
        publisher: door.and_then(|door| door.publisher.clone()),
        playlists,
        work_title: work.title.clone(),
        work_kind: work.kind.clone(),
        release: found,
    }))
}

#[cfg(test)]
mod tests;
