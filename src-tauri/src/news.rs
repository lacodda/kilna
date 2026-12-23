//! What was found by looking, kept with the moment it was first found (v1.12,
//! ADR 0169).
//!
//! Most notices are read off the rows they are about ([`crate::notices`]).
//! These cannot be: a newer pack is known by reading a registry, a newer
//! kilna by asking its releases, and a playlist that fell apart from its
//! channel by comparing the two - slow, and with no moment of its own to say
//! what is new since the person looked. So a look leaves its findings here,
//! whole: [`set`] keeps when each was first found and lets go of what is no
//! longer so.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use rusqlite::{Connection, params};

use crate::error::Result;
use crate::notices::{Notice, Place, Source};
use crate::profile::config::Label;

/// The space of what is the whole machine's.
pub const MACHINE: &str = "";

/// One thing found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// What it is about, by key: a pack, a plugin, a work.
    pub thing: String,
    pub name: Option<Label>,
    pub url: Option<String>,
}

impl Found {
    pub fn new(thing: impl Into<String>, name: Option<Label>) -> Self {
        Self {
            thing: thing.into(),
            name,
            url: None,
        }
    }
}

/// A list of findings, by what looks for them: one line of the bell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shelf<'a> {
    pub source: Source,
    pub space: &'a str,
    pub kind: &'a str,
}

/// Put `found` in place of what the shelf held. What was there already keeps
/// the moment it was first found. Whether anything came or went.
pub fn set(app: &Connection, shelf: Shelf<'_>, found: &[Found]) -> Result<bool> {
    let held: BTreeSet<String> = on(app, shelf)?.into_iter().map(|one| one.thing).collect();
    let now: BTreeSet<&str> = found.iter().map(|one| one.thing.as_str()).collect();
    let mut changed = false;
    for gone in held.iter().filter(|thing| !now.contains(thing.as_str())) {
        changed |= drop_one(app, shelf, gone)?;
    }
    for one in found {
        changed |= add(app, shelf, one)?;
    }
    Ok(changed)
}

/// A name as it is kept: with every language it is said in.
fn written(name: Option<&Label>) -> Result<Option<String>> {
    Ok(name.map(serde_json::to_string).transpose()?)
}

fn read(name: Option<String>) -> Option<Label> {
    name.and_then(|name| serde_json::from_str(&name).ok())
}

/// Put one more on the shelf. Whether it was not there.
pub fn add(app: &Connection, shelf: Shelf<'_>, one: &Found) -> Result<bool> {
    let name = written(one.name.as_ref())?;
    let fresh = app.execute(
        "INSERT OR IGNORE INTO news (source, space_id, kind, thing, name, url, at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            shelf.source.as_str(),
            shelf.space,
            shelf.kind,
            one.thing,
            name,
            one.url,
            crate::time::now()
        ],
    )?;
    if fresh == 0 {
        app.execute(
            "UPDATE news SET name = ?5, url = ?6
              WHERE source = ?1 AND space_id = ?2 AND kind = ?3 AND thing = ?4",
            params![
                shelf.source.as_str(),
                shelf.space,
                shelf.kind,
                one.thing,
                name,
                one.url
            ],
        )?;
    }
    Ok(fresh > 0)
}

/// Say it again: what happened once more is news once more.
pub fn renew(app: &Connection, shelf: Shelf<'_>, one: &Found) -> Result<()> {
    drop_one(app, shelf, &one.thing)?;
    add(app, shelf, one)?;
    Ok(())
}

/// Take one off the shelf. Whether it was there.
pub fn drop_one(app: &Connection, shelf: Shelf<'_>, thing: &str) -> Result<bool> {
    Ok(app.execute(
        "DELETE FROM news WHERE source = ?1 AND space_id = ?2 AND kind = ?3 AND thing = ?4",
        params![shelf.source.as_str(), shelf.space, shelf.kind, thing],
    )? > 0)
}

/// What the shelf holds, the newest first.
pub fn on(app: &Connection, shelf: Shelf<'_>) -> Result<Vec<Found>> {
    let mut statement = app.prepare(
        "SELECT thing, name, url FROM news WHERE source = ?1 AND space_id = ?2 AND kind = ?3
          ORDER BY at DESC, rowid DESC",
    )?;
    let rows = statement.query_map(
        params![shelf.source.as_str(), shelf.space, shelf.kind],
        |row| {
            Ok(Found {
                thing: row.get(0)?,
                name: read(row.get(1)?),
                url: row.get(2)?,
            })
        },
    )?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The screen a line of a source leads to, by the key the menu knows it by.
fn screen_of(source: Source) -> &'static str {
    match source {
        Source::Packs => "styles",
        Source::Playlists => "playlists",
        Source::Builds => "catalogue",
        _ => "settings",
    }
}

/// The findings as notices: a line for each shelf of the whole machine and
/// of the spaces `places` names. What is of a space nobody names - put in
/// the trash, taken off the machine - is not said.
pub fn notices(app: &Connection, places: &[Place<'_>]) -> Result<Vec<Notice>> {
    let known: HashMap<&str, Place<'_>> = places
        .iter()
        .map(|place| (place.id, *place))
        .chain([(
            MACHINE,
            // The machine's own is dealt with wherever the person is.
            Place {
                id: MACHINE,
                name: "",
                here: true,
            },
        )])
        .collect();
    let mut statement = app.prepare(
        "SELECT source, space_id, kind, thing, name, at FROM news ORDER BY at DESC, rowid DESC",
    )?;
    let mut rows = statement.query([])?;
    let mut lines: BTreeMap<(String, String, String), Notice> = BTreeMap::new();
    while let Some(row) = rows.next()? {
        let (source, space, kind): (String, String, String) =
            (row.get(0)?, row.get(1)?, row.get(2)?);
        // A newer build's source, or a space not in reach.
        let (Some(from), Some(place)) = (Source::parse(&source), known.get(space.as_str())) else {
            continue;
        };
        let thing: String = row.get(3)?;
        let name: Option<String> = row.get(4)?;
        let at: String = row.get(5)?;
        let line = lines
            .entry((source, space, kind.clone()))
            .or_insert_with(|| {
                let mut line = Notice::new(*place, from, Some(&kind), screen_of(from));
                line.kind = Some(kind.clone());
                line.told_by_kind(&kind);
                line
            });
        line.hold_named(&at, read(name));
        // One build leads to its work; several, to the list of them.
        line.work_id = (from == Source::Builds && line.count == 1).then_some(thing);
    }
    Ok(lines.into_values().collect())
}

/// Which of `packs` of a registry were never met before, all of them met from
/// now on. A registry met for the first time has nothing new: its packs are
/// what the person added it for.
pub fn met(app: &Connection, registry: &str, packs: &[&str]) -> Result<Vec<String>> {
    let known = {
        let mut statement = app.prepare("SELECT pack FROM pack_known WHERE registry = ?1")?;
        statement
            .query_map([registry], |row| row.get::<_, String>(0))?
            .collect::<rusqlite::Result<BTreeSet<_>>>()?
    };
    let mut fresh = Vec::new();
    for pack in packs.iter().filter(|pack| !known.contains(**pack)) {
        app.execute(
            "INSERT OR IGNORE INTO pack_known (registry, pack) VALUES (?1, ?2)",
            [registry, *pack],
        )?;
        fresh.push((*pack).to_owned());
    }
    Ok(if known.is_empty() { Vec::new() } else { fresh })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notices::{self, Group, Seen};

    const HERE: Place<'_> = Place {
        id: "here",
        name: "",
        here: true,
    };
    const UPDATES: Shelf<'_> = Shelf {
        source: Source::Packs,
        space: "here",
        kind: "update",
    };

    fn found(thing: &str) -> Found {
        Found::new(thing, Some(Label::One(thing.to_uppercase())))
    }

    #[test]
    fn a_look_keeps_when_a_thing_was_first_found_and_lets_go_of_what_is_settled() {
        let app = crate::db::open_app_in_memory().unwrap();
        assert!(set(&app, UPDATES, &[found("neon"), found("ink")]).unwrap());
        app.execute("UPDATE news SET at = '2026-05-01T10:00:00.000Z'", [])
            .unwrap();
        assert!(!set(&app, UPDATES, &[found("ink"), found("neon")]).unwrap());

        let line = &notices(&app, &[HERE]).unwrap()[0];
        assert_eq!(
            (line.count, line.at.as_str()),
            (2, "2026-05-01T10:00:00.000Z")
        );
        assert_eq!((line.screen.as_str(), line.group), ("styles", Group::News));
        notices::see(
            &app,
            &[Seen {
                id: line.id.clone(),
                at: line.at.clone(),
            }],
        )
        .unwrap();

        // One settled and another found: only the other is new.
        assert!(set(&app, UPDATES, &[found("ink"), found("chrome")]).unwrap());
        let told = notices::told(&app, notices(&app, &[HERE]).unwrap()).unwrap();
        assert_eq!((told[0].count, told[0].fresh), (2, 1));
        assert_eq!(
            told[0].names,
            [
                Label::One("CHROME".to_owned()),
                Label::One("INK".to_owned())
            ]
        );

        assert!(set(&app, UPDATES, &[]).unwrap());
        assert!(notices(&app, &[HERE]).unwrap().is_empty());
    }

    #[test]
    fn a_space_out_of_reach_is_not_told_of_and_the_machine_always_is() {
        let app = crate::db::open_app_in_memory().unwrap();
        set(&app, UPDATES, &[found("ink")]).unwrap();
        let machine = Shelf {
            source: Source::Updates,
            space: MACHINE,
            kind: "app",
        };
        set(&app, machine, &[found("kilna")]).unwrap();
        let told = notices(&app, &[]).unwrap();
        assert_eq!(told.len(), 1);
        assert_eq!(told[0].source, Source::Updates);
        assert!(told[0].here);
    }

    #[test]
    fn what_there_is_nothing_to_do_about_goes_once_it_is_seen() {
        let app = crate::db::open_app_in_memory().unwrap();
        let built = Shelf {
            source: Source::Builds,
            space: "here",
            kind: "made",
        };
        add(&app, built, &found("w1")).unwrap();
        // Built a while ago: seen and built again within one millisecond would
        // read as seen.
        app.execute("UPDATE news SET at = '2026-05-01T10:00:00.000Z'", [])
            .unwrap();
        let read = || notices::told(&app, notices(&app, &[HERE]).unwrap()).unwrap();
        let line = &read()[0];
        assert_eq!(line.work_id.as_deref(), Some("w1"));
        notices::see(
            &app,
            &[Seen {
                id: line.id.clone(),
                at: line.at.clone(),
            }],
        )
        .unwrap();
        assert!(read().is_empty());

        renew(&app, built, &found("w1")).unwrap();
        assert_eq!(read().len(), 1, "built again, it is news again");
    }

    #[test]
    fn a_registry_just_added_has_no_new_packs_and_one_known_has() {
        let app = crate::db::open_app_in_memory().unwrap();
        assert!(met(&app, "builtin", &["ink", "neon"]).unwrap().is_empty());
        assert_eq!(
            met(&app, "builtin", &["ink", "chrome", "neon"]).unwrap(),
            ["chrome"]
        );
        assert!(met(&app, "builtin", &["chrome"]).unwrap().is_empty());
        assert!(met(&app, "https://a.example", &["fog"]).unwrap().is_empty());
    }
}
