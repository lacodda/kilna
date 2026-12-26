//! What an importing plugin found, read against the space and brought into it
//! (v1.40, ADR 0217).
//!
//! The plugin only reads: a table of numbers, a service's library, a folder of
//! texts. It says what each row is called, where it is heard and what is known
//! of it ([`Found`]), and nothing about this space, which it was never shown.
//! kilna finds whose row it is, shows that before anything is written, and
//! writes what the person chose as one gesture, with a line in the history,
//! which one undo takes back whole.
//!
//! A row is of a work when its link is the link of the work's release - by the
//! video's id, when it has one - or its title is the title of one work and no
//! other. A title that only looks like some is asked about and never guessed.
//! Nothing merges: a row of a work that is here gives its release the numbers
//! and leaves the rest of it alone, as bringing works in does everywhere else.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::intake::text_role;
use super::parcel::{self, Parcel};
use crate::actions::record::{self, ReleaseFact};
use crate::error::{Error, Reason, Result};
use crate::plugin::Found;
use crate::profile::config::{ProfileConfig, doors_of_link, web_address};
use crate::release::{self, NewRelease};

/// How many works a row that names none exactly is offered to choose from.
const OFFERED: usize = 5;

/// A row as it stands to the space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
pub enum FindStanding {
    /// Numbers for the release of a work that is here.
    Numbers,
    /// Its work is here and goes out nowhere yet: it is given the release the
    /// row tells of, with its link and its numbers.
    Release,
    /// Its title looks like that of some works and is none of theirs.
    Choose,
    /// No work of it here: it becomes one.
    New,
    /// Here already, with nothing in the row that is not.
    Here,
    /// Its work is here and goes out nowhere, and the row does not say one
    /// place it went out at: there is nothing to keep the numbers on.
    NoRelease,
    /// Was here and was thrown away.
    Deleted,
}

/// A work a row may be of, with what tells it from another of its name: a
/// song and the video of it, or two recordings that went out a year apart.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct FindWork {
    pub id: String,
    pub title: String,
    pub kind: String,
    /// The day it went out, or is to.
    pub day: Option<String>,
}

/// One row the plugin found, and what it is to this space.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct Find {
    /// The row as the plugin said it, handed back when it is brought in.
    pub found: Found,
    pub standing: FindStanding,
    /// The work it is of, when that is known.
    pub work: Option<FindWork>,
    /// What to choose from, nearest first.
    pub offered: Vec<FindWork>,
    /// The day the same numbers stand from, when they stand already.
    pub since: Option<String>,
    /// Numbers of a new work that would have nowhere to be kept: neither its
    /// link nor its kind says one place it went out at.
    pub placeless: bool,
}

/// A row the person ticked: what it is, and the work they said it is of -
/// none for a new one.
#[derive(Debug, Clone, Deserialize, ts_rs::TS)]
pub struct ChosenFind {
    pub found: Found,
    #[serde(default)]
    #[ts(optional = nullable)]
    pub work_id: Option<String>,
}

/// What bringing the chosen rows in did.
#[derive(Debug, Clone, Default, PartialEq, Serialize, ts_rs::TS)]
pub struct FindsKept {
    /// Works that were here, whose release was given numbers.
    pub numbers: usize,
    /// Works made, by id.
    pub works: Vec<String>,
    /// Passed over: here already, or thrown away.
    pub passed: usize,
    /// Rows that could not be brought in, by title, and why.
    pub refused: Vec<FindRefused>,
}

#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct FindRefused {
    pub title: String,
    pub reason: Reason,
}

/// The works of a space as a row is held against them.
struct Shelf {
    /// By folded title, each work of it once.
    by_title: BTreeMap<String, Vec<FindWork>>,
    /// By what its release's link comes to.
    by_link: BTreeMap<String, FindWork>,
    titles: BTreeMap<String, FindWork>,
}

/// What a link is known by: a video's id, wherever the link to it leads, or
/// the address itself.
fn link_key(url: &str) -> Option<String> {
    let url = url.trim();
    if url.is_empty() {
        return None;
    }
    Some(
        crate::analytics::video_id(url)
            .unwrap_or_else(|| web_address(url).trim_end_matches('/').to_owned()),
    )
}

fn folded(title: &str) -> String {
    title
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// The words of a title, without the marks between them.
fn words(title: &str) -> Vec<String> {
    title
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// Whether all of `inner` stands in `outer`, word after word.
fn stands_in(inner: &[String], outer: &[String]) -> bool {
    !inner.is_empty()
        && inner.len() <= outer.len()
        && outer.windows(inner.len()).any(|run| run == inner)
}

impl Shelf {
    fn of(conn: &Connection, profile_id: &str) -> Result<Self> {
        let mut shelf = Self {
            by_title: BTreeMap::new(),
            by_link: BTreeMap::new(),
            titles: BTreeMap::new(),
        };
        let mut statement = conn.prepare(
            "SELECT w.id, w.title, r.url, json_extract(r.meta, '$.title'),
                    w.kind, substr(coalesce(r.released_at, r.scheduled_at), 1, 10)
               FROM work w LEFT JOIN release r ON r.work_id = w.id
              WHERE w.profile_id = ?1
              ORDER BY w.created_at, w.rowid",
        )?;
        let rows = statement.query_map([profile_id], |row| {
            Ok((
                FindWork {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    kind: row.get(4)?,
                    day: row.get(5)?,
                },
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<String>>(3)?,
            ))
        })?;
        for row in rows {
            let (work, url, out_as) = row?;
            if let Some(key) = url.as_deref().and_then(link_key) {
                shelf.by_link.entry(key).or_insert_with(|| work.clone());
            }
            // What it went out as is a name of the work too: a platform's
            // table knows no other.
            let names: BTreeSet<String> = [Some(work.title.clone()), out_as]
                .into_iter()
                .flatten()
                .map(|name| folded(&name))
                .filter(|name| !name.is_empty())
                .collect();
            for name in names {
                shelf.by_title.entry(name).or_default().push(work.clone());
            }
            shelf.titles.insert(work.id.clone(), work);
        }
        Ok(shelf)
    }

    /// The work a row is of, or the works it may be of.
    fn whose(&self, found: &Found) -> std::result::Result<FindWork, Vec<FindWork>> {
        if let Some(work) = found
            .url
            .as_deref()
            .and_then(link_key)
            .and_then(|key| self.by_link.get(&key))
        {
            return Ok(work.clone());
        }
        match self.by_title.get(&folded(&found.title)).map(Vec::as_slice) {
            Some([one]) => Ok(one.clone()),
            Some(several) => Err(several.iter().take(OFFERED).cloned().collect()),
            None => Err(self.like(&found.title)),
        }
    }

    /// The works whose title stands in this one whole, or this one in theirs:
    /// `Harbour lights (live)` for `Harbour lights`. The nearest in length
    /// first. A title of one short word stands in half the space and says
    /// nothing.
    fn like(&self, title: &str) -> Vec<FindWork> {
        let asked = words(title);
        let says = |words: &[String]| words.iter().map(|word| word.chars().count()).sum::<usize>();
        let mut near: Vec<(usize, &FindWork)> = self
            .titles
            .values()
            .filter_map(|work| {
                let own = words(&work.title);
                let (inner, outer) = if own.len() <= asked.len() {
                    (&own, &asked)
                } else {
                    (&asked, &own)
                };
                (says(inner) >= 4 && stands_in(inner, outer))
                    .then(|| (says(outer) - says(inner), work))
            })
            .collect();
        near.sort_by(|a, b| (a.0, &a.1.title, &a.1.id).cmp(&(b.0, &b.1.title, &b.1.id)));
        near.into_iter()
            .take(OFFERED)
            .map(|(_, work)| work.clone())
            .collect()
    }
}

/// The numbers of a row that a release keeps: the ones every reader of a
/// release's numbers knows.
fn numbers_of(found: &Found) -> BTreeMap<String, f64> {
    found
        .numbers
        .iter()
        .filter(|(key, value)| crate::analytics::is_number(key) && value.is_finite())
        .map(|(key, value)| (key.clone(), *value))
        .collect()
}

/// The day the release's numbers were read, when every number given is the
/// one it has.
fn same_since(kept: &Map<String, Value>, numbers: &BTreeMap<String, f64>) -> Option<String> {
    let kept = kept.get("analytics")?.as_object()?;
    let same = numbers.iter().all(|(key, value)| {
        kept.get(key)
            .and_then(Value::as_f64)
            .is_some_and(|held| (held - value).abs() <= f64::EPSILON * value.abs().max(1.0))
    });
    if !same {
        return None;
    }
    Some(
        kept.get("read_at")
            .and_then(Value::as_str)
            .and_then(|at| at.get(..10))
            .unwrap_or_default()
            .to_owned(),
    )
}

/// What the numbers of a row are to the work it is of.
fn on_the_work(
    conn: &Connection,
    config: &ProfileConfig,
    work: &FindWork,
    url: Option<&str>,
    numbers: &BTreeMap<String, f64>,
) -> Result<(FindStanding, Option<String>)> {
    if numbers.is_empty() {
        return Ok((FindStanding::Here, None));
    }
    Ok(match release::of_work(conn, &work.id)? {
        None => {
            let placed = crate::work::get(conn, &work.id)?
                .is_some_and(|work| door_for(config, &work.kind, url).is_some());
            let standing = if placed {
                FindStanding::Release
            } else {
                FindStanding::NoRelease
            };
            (standing, None)
        }
        Some(out) => match same_since(&out.meta, numbers) {
            Some(since) => (
                FindStanding::Here,
                Some(since).filter(|day| !day.is_empty()),
            ),
            None => (FindStanding::Numbers, None),
        },
    })
}

/// The kind a row becomes a work of: its own, when the craft has it, or the
/// one the person named.
fn kind_of<'a>(
    config: &ProfileConfig,
    found: &'a Found,
    named: Option<&'a str>,
) -> Option<&'a str> {
    found
        .kind
        .as_deref()
        .filter(|kind| config.kind(kind).is_some())
        .or(named)
}

/// The door a new work went out through: the one its link names, or the only
/// one its kind has. Where a link names two alike - a video and a premiere
/// of one place - it is the first of them, the plain one: a table does not
/// say how the thing was shown.
fn door_for(config: &ProfileConfig, kind: &str, url: Option<&str>) -> Option<String> {
    let doors = &config.vocabulary(kind).release_kinds;
    match said(url) {
        Some(url) => doors_of_link(url, doors)
            .first()
            .map(|door| door.key.clone()),
        None => match doors.as_slice() {
            [only] => Some(only.key.clone()),
            _ => None,
        },
    }
}

/// The kind the rows that name none most likely become: the one whose places
/// take the most of them, and the first of the craft where none stands out.
/// A table of a channel is of videos, however the craft begins with songs.
pub fn kind_for(conn: &Connection, profile_id: &str, found: &[Found]) -> Result<Option<String>> {
    let config = crate::profile::config_for(conn, profile_id)?;
    let takes = |kind: &str| {
        found
            .iter()
            .filter(|one| kind_of(&config, one, None).is_none())
            .filter(|one| said(one.url.as_deref()).is_some() || !numbers_of(one).is_empty())
            .filter(|one| door_for(&config, kind, one.url.as_deref()).is_some())
            .count()
    };
    let mut best: Option<(usize, &str)> = None;
    for kind in &config.work_kinds {
        let taken = takes(&kind.key);
        if best.is_none_or(|(most, _)| taken > most) {
            best = Some((taken, &kind.key));
        }
    }
    Ok(best.map(|(_, kind)| kind.to_owned()))
}

/// Hold what a plugin found against the space, each row in the order it was
/// found. `kind` is what a row that names no kind of its own becomes. Writes
/// nothing.
pub fn read(
    conn: &Connection,
    profile_id: &str,
    kind: Option<&str>,
    found: Vec<Found>,
) -> Result<Vec<Find>> {
    let config = crate::profile::config_for(conn, profile_id)?;
    let shelf = Shelf::of(conn, profile_id)?;
    // A work is given numbers by one row: the second that comes to it by its
    // title alone is another thing of the same name.
    let mut given: HashSet<String> = HashSet::new();
    let mut made: HashSet<String> = HashSet::new();
    let mut out = Vec::with_capacity(found.len());
    for mut one in found {
        // A row of no title is called by its link, and one of neither is
        // nothing a person could choose.
        if one.title.trim().is_empty() {
            match said(one.url.as_deref()) {
                Some(url) => one.title = url.to_owned(),
                None => continue,
            }
        }
        let numbers = numbers_of(&one);
        let mut find = Find {
            standing: FindStanding::New,
            work: None,
            offered: Vec::new(),
            since: None,
            placeless: false,
            found: one,
        };
        match shelf.whose(&find.found) {
            Ok(work) if numbers.is_empty() || given.insert(work.id.clone()) => {
                (find.standing, find.since) =
                    on_the_work(conn, &config, &work, find.found.url.as_deref(), &numbers)?;
                find.work = Some(work);
            }
            Ok(work) => {
                find.standing = FindStanding::Choose;
                find.offered = vec![work];
            }
            // Numbers are of something that is out, and most likely here
            // under another name. A text is not: it is new unless its title
            // stands, as a text brought in from a file is.
            Err(offered) if !offered.is_empty() && !numbers.is_empty() => {
                find.standing = FindStanding::Choose;
                find.offered = offered;
            }
            Err(offered) if !offered.is_empty() && self_titled(&find.found, &offered) => {
                find.standing = FindStanding::Here;
            }
            Err(_) => {
                let title = find.found.title.trim();
                if crate::tombstone::buried_work_title(conn, profile_id, title)? {
                    find.standing = FindStanding::Deleted;
                } else if !made.insert(folded(title)) {
                    find.standing = FindStanding::Here;
                }
            }
        }
        if find.standing == FindStanding::New {
            find.placeless = !numbers.is_empty()
                && kind_of(&config, &find.found, kind)
                    .and_then(|kind| door_for(&config, kind, find.found.url.as_deref()))
                    .is_none();
        }
        out.push(find);
    }
    Ok(out)
}

/// Whether a title several works share is this row's own.
fn self_titled(found: &Found, offered: &[FindWork]) -> bool {
    let title = folded(&found.title);
    offered.iter().any(|work| folded(&work.title) == title)
}

/// Bring the chosen rows in, `client` naming the plugin that found them, as
/// one gesture. A row that cannot be brought in is said with its reason, and
/// the rest still are.
pub fn bring(
    conn: &Connection,
    client: &str,
    kind: Option<&str>,
    chosen: &[ChosenFind],
) -> Result<FindsKept> {
    crate::db::unit::named(conn, "bringFinds", |conn| {
        let profile_id = crate::actions::active_profile_id(conn)?;
        let config = crate::profile::config_for(conn, &profile_id)?;
        let mut kept = FindsKept::default();
        let mut counted = 0;
        for one in chosen {
            let landed = crate::db::unit::atomically(conn, |conn| match &one.work_id {
                Some(work_id) => {
                    numbers_on(conn, client, &profile_id, &config, work_id, &one.found)
                }
                None => made_of(conn, client, &profile_id, &config, kind, &one.found),
            });
            match landed {
                Ok(Landed::Numbers) => {
                    kept.numbers += 1;
                    counted += 1;
                }
                Ok(Landed::Work { id, numbers }) => {
                    kept.works.push(id);
                    counted += usize::from(numbers);
                }
                Ok(Landed::Nothing) => kept.passed += 1,
                Err(cause @ (Error::Refused(_) | Error::NotFound { .. })) => {
                    kept.refused.push(FindRefused {
                        title: one.found.title.clone(),
                        reason: cause.reason(),
                    });
                }
                Err(cause) => return Err(cause),
            }
        }
        // A work made says so in a line of its own (`work.brought`); the
        // numbers are said as any reading of a platform is, which is also
        // what the reminder to read them again goes by.
        if counted > 0 {
            crate::journal::record(
                conn,
                &profile_id,
                crate::journal::Record::new("release.numbersRecorded")
                    .param("client", client)
                    .param("count", crate::actions::count(counted)),
            );
        }
        Ok(kept)
    })
}

/// What one row came to.
enum Landed {
    Numbers,
    /// A work made, and whether it was given numbers.
    Work {
        id: String,
        numbers: bool,
    },
    Nothing,
}

/// Give a work's release the numbers of a row, and a work that goes out
/// nowhere yet the release the row tells of.
fn numbers_on(
    conn: &Connection,
    client: &str,
    profile_id: &str,
    config: &ProfileConfig,
    work_id: &str,
    found: &Found,
) -> Result<Landed> {
    let work = crate::work::get(conn, work_id)?
        .filter(|work| work.profile_id == profile_id)
        .ok_or_else(|| Error::not_found("work", work_id))?;
    let numbers = numbers_of(found);
    if numbers.is_empty() {
        return Ok(Landed::Nothing);
    }
    let Some(out) = release::of_work(conn, work_id)? else {
        return if out_there(
            conn,
            (client, profile_id),
            config,
            (work_id, &work.kind),
            found,
            &numbers,
        )? {
            Ok(Landed::Numbers)
        } else {
            Err(Error::refused("finds.noRelease").param("title", work.title))
        };
    };
    if same_since(&out.meta, &numbers).is_some() {
        return Ok(Landed::Nothing);
    }
    crate::actions::analytics::keep_readings(conn, &[(out.id.as_str(), &numbers)], client)?;
    Ok(Landed::Numbers)
}

/// Make a work of a row: its text the first version, and, when it is known
/// where it went out, a release out there with its link and its numbers.
fn made_of(
    conn: &Connection,
    client: &str,
    profile_id: &str,
    config: &ProfileConfig,
    named: Option<&str>,
    found: &Found,
) -> Result<Landed> {
    let kind = kind_of(config, found, named).ok_or_else(|| Error::refused("finds.needsKind"))?;
    let text = found.text.as_deref().unwrap_or_default();
    let role = if text.trim().is_empty() {
        ""
    } else {
        text_role(config, kind)?
    };
    let mut parcel = Parcel::of_text(kind, role, found.title.trim(), text, found.tags.clone());
    // Only what the kind has a field for: a plugin's own words for things are
    // no fields of this craft.
    let fields = config.fields_of(kind);
    parcel.work.meta = found
        .meta
        .iter()
        .filter(|(key, value)| !value.is_null() && fields.iter().any(|field| field.key == **key))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    parcel::check(config, &parcel)?;
    if parcel::standing(conn, profile_id, &parcel, true)? != parcel::ParcelStanding::New {
        return Ok(Landed::Nothing);
    }
    let work = crate::actions::work::bring(conn, None, &parcel, &mut parcel::NoFiles, true)?;

    let numbers = numbers_of(found);
    let placed = out_there(
        conn,
        (client, profile_id),
        config,
        (&work.id, kind),
        found,
        &numbers,
    )?;
    Ok(Landed::Work {
        id: work.id,
        numbers: placed && !numbers.is_empty(),
    })
}

/// Give a work the release a row tells of: at the place its link names, or
/// the only one its kind has, marked out on the day the row says, with its
/// numbers. A row that says no day leaves it waiting - a day made up would
/// stand in the calendar as a fact. Nothing, and `false`, when the row tells
/// of no release or not of its place.
fn out_there(
    conn: &Connection,
    (client, profile_id): (&str, &str),
    config: &ProfileConfig,
    (work_id, kind): (&str, &str),
    found: &Found,
    numbers: &BTreeMap<String, f64>,
) -> Result<bool> {
    let url = said(found.url.as_deref());
    if url.is_none() && numbers.is_empty() {
        return Ok(false);
    }
    let Some(door) = door_for(config, kind, url) else {
        return Ok(false);
    };
    let planned = crate::actions::release::create(
        conn,
        NewRelease {
            work_id: work_id.to_owned(),
            kind: door,
            scheduled_at: None,
            meta: None,
            scheduled_time: None,
            time_zone: None,
        },
    )?;
    let day = said(found.date.as_deref());
    if url.is_some() {
        let fact = ReleaseFact {
            release_id: planned.id.clone(),
            url: url.map(str::to_owned),
            out_on: day.map(str::to_owned),
            ..ReleaseFact::default()
        };
        record::one(conn, profile_id, config, &fact)?;
    } else if let Some(day) = day {
        if !crate::time::is_date(day) {
            return Err(Error::refused("release.badDay").param("value", day));
        }
        crate::actions::release::mark_released(
            conn,
            &planned.id,
            None,
            Some(day.to_owned()),
            None,
        )?;
    }
    if !numbers.is_empty() {
        crate::actions::analytics::keep_readings(conn, &[(planned.id.as_str(), numbers)], client)?;
    }
    Ok(true)
}

/// A word that says something, trimmed.
fn said(word: Option<&str>) -> Option<&str> {
    word.map(str::trim).filter(|word| !word.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{fixtures, undo, work};
    use serde_json::json;

    const PLUGIN: &str = "kilna-plugin-table";

    fn row(title: &str, views: f64) -> Found {
        Found {
            title: title.into(),
            numbers: BTreeMap::from([("views".into(), views), ("avg_view_pct".into(), 41.0)]),
            ..Found::default()
        }
    }

    fn chosen(found: Found, work_id: Option<&str>) -> ChosenFind {
        ChosenFind {
            found,
            work_id: work_id.map(str::to_owned),
        }
    }

    /// A clip out on YouTube, at `video`.
    fn out(conn: &Connection, profile_id: &str, title: &str, video: &str) -> (String, String) {
        let clip = fixtures::work(conn, profile_id, "video", title);
        let planned = fixtures::release(conn, &clip.id, "youtube", None);
        record::releases(
            conn,
            "test",
            &[ReleaseFact {
                release_id: planned.id.clone(),
                url: Some(format!("https://youtu.be/{video}")),
                out_on: Some("2026-11-02".into()),
                ..ReleaseFact::default()
            }],
        )
        .unwrap();
        (clip.id, planned.id)
    }

    fn standings(found: &[Find]) -> Vec<FindStanding> {
        found.iter().map(|one| one.standing).collect()
    }

    #[test]
    fn a_row_is_of_the_work_its_link_or_its_whole_title_names() {
        let (conn, profile_id) = fixtures::workspace();
        let (ferry, _) = out(&conn, &profile_id, "The night ferry", "aaaaaaaaaaa");
        let (pier, _) = out(&conn, &profile_id, "The old pier", "bbbbbbbbbbb");
        out(&conn, &profile_id, "Lighthouse and fog", "ccccccccccc");
        out(&conn, &profile_id, "Lighthouse", "ddddddddddd");

        let by_link = Found {
            url: Some("https://www.youtube.com/watch?v=aaaaaaaaaaa&t=3".into()),
            ..row("Ferry (official video)", 1204.0)
        };
        let found = read(
            &conn,
            &profile_id,
            Some("video"),
            vec![
                by_link,
                row("the  OLD pier", 386.0),
                row("Lighthouse and fog (live)", 57.0),
                row("Sand and salt", 12.0),
            ],
        )
        .unwrap();

        assert_eq!(
            standings(&found),
            [
                FindStanding::Numbers,
                FindStanding::Numbers,
                FindStanding::Choose,
                FindStanding::New,
            ]
        );
        assert_eq!(found[0].work.as_ref().unwrap().id, ferry);
        assert_eq!(found[1].work.as_ref().unwrap().id, pier);
        let offered: Vec<&str> = found[2]
            .offered
            .iter()
            .map(|one| one.title.as_str())
            .collect();
        assert_eq!(
            offered,
            ["Lighthouse and fog", "Lighthouse"],
            "nearest first"
        );
    }

    #[test]
    fn works_of_one_name_are_told_apart_and_a_channels_rows_become_videos() {
        let (conn, profile_id) = fixtures::workspace();
        out(&conn, &profile_id, "Lighthouse", "aaaaaaaaaaa");
        fixtures::work(&conn, &profile_id, "song", "Lighthouse");

        let found = read(&conn, &profile_id, None, vec![row("Lighthouse", 5.0)]).unwrap();
        assert_eq!(standings(&found), [FindStanding::Choose]);
        let told: Vec<(&str, Option<&str>)> = found[0]
            .offered
            .iter()
            .map(|one| (one.kind.as_str(), one.day.as_deref()))
            .collect();
        assert_eq!(told, [("video", Some("2026-11-02")), ("song", None)]);

        let seen = |title: &str, video: &str| Found {
            url: Some(format!("https://youtu.be/{video}")),
            ..row(title, 1.0)
        };
        let of_a_channel = [
            seen("Sand and salt", "bbbbbbbbbbb"),
            seen("Tide tables", "ccccccccccc"),
        ];
        let kind = |found: &[Found]| kind_for(&conn, &profile_id, found).unwrap();
        assert_eq!(kind(&of_a_channel).as_deref(), Some("video"));
        let first = crate::profile::config_for(&conn, &profile_id)
            .unwrap()
            .work_kinds[0]
            .key
            .clone();
        assert_eq!(kind(&[]), Some(first), "the first where nothing says");
    }

    #[test]
    fn numbers_that_stand_already_and_a_second_row_of_one_title_are_said() {
        let (conn, profile_id) = fixtures::workspace();
        let (still, _) = out(&conn, &profile_id, "Still water", "aaaaaaaaaaa");
        bring(
            &conn,
            PLUGIN,
            None,
            &[chosen(row("Still water", 90.0), Some(&still))],
        )
        .unwrap();

        let found = read(
            &conn,
            &profile_id,
            None,
            vec![row("Still water", 90.0), row("Still water", 7.0)],
        )
        .unwrap();

        assert_eq!(
            standings(&found),
            [FindStanding::Here, FindStanding::Choose]
        );
        assert_eq!(
            found[0].since.as_deref(),
            crate::time::now().get(..10),
            "the day they stand from"
        );
        assert_eq!(found[1].offered[0].id, still, "another thing of that name");
    }

    #[test]
    fn what_was_chosen_is_brought_in_as_one_gesture() {
        let (conn, profile_id) = fixtures::workspace();
        let (ferry, release_id) = out(&conn, &profile_id, "The night ferry", "aaaaaaaaaaa");
        let before = release::get(&conn, &release_id).unwrap().unwrap();
        let new = Found {
            url: Some("https://youtu.be/eeeeeeeeeee".into()),
            date: Some("2026-12-01".into()),
            text: Some("Salt on the stairs".into()),
            tags: vec!["sea".into()],
            ..row("Sand and salt", 12.0)
        };

        let kept = bring(
            &conn,
            PLUGIN,
            Some("video"),
            &[
                chosen(row("The night ferry", 1204.0), Some(&ferry)),
                chosen(new, None),
            ],
        )
        .unwrap();

        assert_eq!((kept.numbers, kept.works.len()), (1, 1));
        assert_eq!(kept.refused, Vec::new());
        let told = release::get(&conn, &release_id).unwrap().unwrap();
        assert_eq!(told.meta["analytics"]["views"], json!(1204.0));
        assert_eq!(told.meta["analytics"]["from"], json!(PLUGIN));
        let made = work::get(&conn, &kept.works[0]).unwrap().unwrap();
        assert_eq!(
            (made.title.as_str(), made.kind.as_str()),
            ("Sand and salt", "video")
        );
        let went = release::of_work(&conn, &made.id).unwrap().unwrap();
        assert_eq!(went.kind, "youtube");
        assert_eq!(went.out_day(), Some("2026-12-01"));
        assert_eq!(went.meta["analytics"]["views"], json!(12.0));

        let offer = undo::last(&conn).unwrap().unwrap();
        undo::undo(&conn, &offer.operation_id).unwrap();
        assert!(
            work::get(&conn, &made.id).unwrap().is_none(),
            "the new work with it"
        );
        let back = release::get(&conn, &release_id).unwrap().unwrap();
        assert_eq!(back.meta, before.meta, "and the numbers");
    }

    #[test]
    fn a_work_that_went_out_nowhere_is_given_the_release_a_row_tells_of() {
        let (conn, profile_id) = fixtures::workspace();
        let clip = fixtures::work(&conn, &profile_id, "video", "Tide tables");
        let seen = Found {
            url: Some("https://youtu.be/fffffffffff".into()),
            ..row("Tide tables", 5.0)
        };
        let found = read(&conn, &profile_id, None, vec![seen.clone()]).unwrap();
        assert_eq!(standings(&found), [FindStanding::Release]);

        let kept = bring(&conn, PLUGIN, None, &[chosen(seen, Some(&clip.id))]).unwrap();

        assert_eq!(kept.numbers, 1);
        let went = release::of_work(&conn, &clip.id).unwrap().unwrap();
        assert_ne!(went.status, release::RELEASED, "no day said, none made up");
        assert_eq!(went.url.as_deref(), Some("https://youtu.be/fffffffffff"));
    }

    #[test]
    fn a_text_is_a_new_work_unless_its_title_stands_and_nothing_is_merged() {
        let (conn, profile_id) = fixtures::workspace();
        let here = fixtures::work(&conn, &profile_id, "song", "Harbour lights");
        let text = |title: &str| Found {
            title: title.into(),
            text: Some("one line".into()),
            meta: json!({ "bpm": 96, "suno_id": "x" })
                .as_object()
                .cloned()
                .unwrap(),
            ..Found::default()
        };

        let found = read(
            &conn,
            &profile_id,
            Some("song"),
            vec![
                text("Harbour lights"),
                text("Harbour lights II"),
                text("Harbour lights II"),
            ],
        )
        .unwrap();
        assert_eq!(
            standings(&found),
            [FindStanding::Here, FindStanding::New, FindStanding::Here]
        );

        let kept = bring(
            &conn,
            PLUGIN,
            Some("song"),
            &[
                chosen(text("Harbour lights"), Some(&here.id)),
                chosen(text("Harbour lights"), None),
                chosen(text("Harbour lights II"), None),
            ],
        )
        .unwrap();
        assert_eq!((kept.works.len(), kept.passed), (1, 2));
        let made = work::get(&conn, &kept.works[0]).unwrap().unwrap();
        assert_eq!(made.meta.get("bpm"), Some(&json!(96)));
        assert!(!made.meta.contains_key("suno_id"), "no field of a song");
    }

    #[test]
    fn a_row_that_cannot_land_says_why_and_the_rest_still_do() {
        let (conn, profile_id) = fixtures::workspace();
        let kept = bring(
            &conn,
            PLUGIN,
            Some("song"),
            &[
                chosen(
                    Found {
                        kind: Some("sculpture".into()),
                        title: "  ".into(),
                        ..Found::default()
                    },
                    None,
                ),
                chosen(row("Buoys", 3.0), Some("nobody")),
                chosen(
                    Found {
                        title: "Buoys".into(),
                        ..Found::default()
                    },
                    None,
                ),
            ],
        )
        .unwrap();

        assert_eq!(kept.refused.len(), 2, "{:?}", kept.refused);
        assert_eq!(kept.works.len(), 1);
        assert_eq!(
            crate::work::list(&conn, &profile_id, &crate::work::WorkFilter::default())
                .unwrap()
                .len(),
            1
        );
    }
}
