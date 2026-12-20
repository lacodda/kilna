//! Gestures on the library: two entries about one work of culture made one
//! (v0.244, ADR 0066).
//!
//! An entry is found again by its names, and a work of culture named in two
//! scripts by two authors' spellings is found by neither: the library holds
//! it twice, each with its own cards and its own "already worked in". Only a
//! person can say the two are one.

use rusqlite::Connection;

use crate::board::{self, CardPatch};
use crate::error::{Error, Result};
use crate::library;
use crate::note::{self, Note, NoteFilter, NotePatch};

/// Make two entries of the library one: `id` goes into `into_id`.
///
/// The cards that named it name the other, on every board. What the one that
/// stays did not say - its author, its year, its medium - is taken from the
/// one that goes; what it did say stands. The other's names become its other
/// titles, so the next answer that says either finds it; the tags and the
/// body are added, and a link to the entry that goes, in any note, leads to
/// the one that stays. The entry itself goes to the trash.
///
/// Every step is the gesture a hand would make, in one unit: one undo takes
/// the whole merge back.
pub fn merge(conn: &Connection, id: &str, into_id: &str) -> Result<Note> {
    if id == into_id {
        return Err(Error::refused("library.mergeItself"));
    }
    crate::db::unit::named(conn, "mergeEntries", |conn| {
        let profile_id = super::active_profile_id(conn)?;
        let gone = entry_note(conn, &profile_id, id)?;
        let kept = entry_note(conn, &profile_id, into_id)?;

        let patch = united(&kept, &gone);
        if let Some(patch) = patch {
            super::note::update(conn, into_id, patch)?;
        }
        for card in board::linked_to(conn, id)? {
            super::board::update(
                conn,
                &card,
                CardPatch {
                    note_id: Some(Some(into_id.to_owned())),
                    ..CardPatch::default()
                },
            )?;
        }
        relead(conn, &profile_id, id, into_id)?;
        super::trash::discard(conn, crate::trash::Entity::Note, id)?;
        entry_note(conn, &profile_id, into_id)
    })
}

/// The note an entry of the library is, or the refusal that says it is not
/// one.
fn entry_note(conn: &Connection, profile_id: &str, id: &str) -> Result<Note> {
    library::require(conn, profile_id, id)?;
    note::get(conn, id)?.ok_or_else(|| Error::not_found("note", id))
}

/// What the entry that stays takes from the one that goes; none when it
/// already says all of it.
fn united(kept: &Note, gone: &Note) -> Option<NotePatch> {
    let entry = library::Entry::of(kept);
    let mut aliases = kept.aliases.clone();
    for name in gone.title.iter().chain(&gone.aliases) {
        let known = entry.knows(name)
            || aliases
                .iter()
                .any(|alias| crate::words::plain(alias) == crate::words::plain(name));
        if !name.trim().is_empty() && !known {
            aliases.push(name.clone());
        }
    }
    let mut tags = kept.tags.clone();
    for tag in &gone.tags {
        if !tags.contains(tag) {
            tags.push(tag.clone());
        }
    }
    let body = match (kept.body.trim(), gone.body.trim()) {
        (_, "") => kept.body.clone(),
        ("", _) => gone.body.clone(),
        (one, other) if one.contains(other) => kept.body.clone(),
        (one, other) => format!("{one}\n\n{other}"),
    };
    let blank = |kept: &Option<String>, gone: &Option<String>| {
        (kept.is_none() && gone.is_some()).then(|| gone.clone())
    };
    let patch = NotePatch {
        attribution: blank(&kept.attribution, &gone.attribution),
        year: blank(&kept.year, &gone.year),
        medium: blank(&kept.medium, &gone.medium),
        aliases: Some(aliases).filter(|aliases| *aliases != kept.aliases),
        tags: Some(tags).filter(|tags| *tags != kept.tags),
        body: Some(body).filter(|body| *body != kept.body),
        ..NotePatch::default()
    };
    let says = patch.attribution.is_some()
        || patch.year.is_some()
        || patch.medium.is_some()
        || patch.aliases.is_some()
        || patch.tags.is_some()
        || patch.body.is_some();
    says.then_some(patch)
}

/// Every link to a note in the bodies of the others, led to another note:
/// `kilna://note/<id>`, the address a link moved in from a vault became
/// ([`crate::wikilinks`]).
fn relead(conn: &Connection, profile_id: &str, from: &str, to: &str) -> Result<()> {
    let old = format!("kilna://note/{from}");
    let new = format!("kilna://note/{to}");
    for one in note::list(conn, profile_id, &NoteFilter::default())? {
        if one.id != from && one.body.contains(&old) {
            super::note::update(
                conn,
                &one.id,
                NotePatch {
                    body: Some(one.body.replace(&old, &new)),
                    ..NotePatch::default()
                },
            )?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::answer::Packaged;
    use crate::board::{BoardCard, Source};
    use crate::fixtures;
    use crate::library::Asked;
    use crate::note::NewNote;

    fn undo_last(conn: &Connection) {
        let offer = crate::undo::last(conn).unwrap().unwrap();
        crate::undo::undo(conn, &offer.operation_id).unwrap();
    }

    fn card(conn: &Connection, work_id: &str, entry: Asked) -> BoardCard {
        super::super::board::put(
            conn,
            work_id,
            "research",
            Packaged {
                kind: "work".into(),
                topic: String::new(),
                source: Source::Ai,
                fields: [("why".to_owned(), "two friends".to_owned())]
                    .into_iter()
                    .collect(),
                entry: Some(entry),
                starred: false,
            },
        )
        .unwrap()
    }

    fn film(title: &str, author: &str, year: Option<&str>) -> Asked {
        Asked {
            title: title.into(),
            author: Some(author.into()),
            year: year.map(str::to_owned),
            ..Asked::default()
        }
    }

    /// Two entries about one film become one: its cards name the one that
    /// stays, which takes what it did not say, the other's names, and the
    /// links that led to the other - and one undo puts all of it back.
    #[test]
    fn two_entries_about_one_work_become_one() {
        let (conn, profile_id) = fixtures::workspace();
        let first = fixtures::song(&conn, &profile_id, "A Song").id;
        let second = fixtures::song(&conn, &profile_id, "Another Song").id;
        let stays = card(
            &conn,
            &first,
            film("Старая радость", "Келли Райхардт", None),
        );
        let goes = card(
            &conn,
            &second,
            film("Old Joy", "Kelly Reichardt", Some("2006")),
        );
        let (into, gone) = (stays.note_id.unwrap(), goes.note_id.clone().unwrap());
        assert_ne!(into, gone, "two scripts, two entries");
        super::super::note::update(
            &conn,
            &gone,
            NotePatch {
                body: Some("Two friends in the woods.".into()),
                tags: Some(vec!["road".into()]),
                ..NotePatch::default()
            },
        )
        .unwrap();
        let page = super::super::note::create(
            &conn,
            NewNote {
                body: format!("See [the film](kilna://note/{gone})."),
                ..NewNote::default()
            },
        )
        .unwrap();

        let one = merge(&conn, &gone, &into).unwrap();

        assert_eq!(one.title.as_deref(), Some("Старая радость"));
        assert_eq!(one.attribution.as_deref(), Some("Келли Райхардт"));
        assert_eq!(one.year.as_deref(), Some("2006"), "a blank is filled");
        assert_eq!(one.aliases, ["Old Joy"]);
        assert_eq!(one.tags, ["road"]);
        assert_eq!(one.body, "Two friends in the woods.");
        assert!(note::get(&conn, &gone).unwrap().is_none());
        let worked: Vec<String> = library::worked_in(&conn, &into)
            .unwrap()
            .into_iter()
            .map(|work| work.title)
            .collect();
        assert_eq!(worked, ["A Song", "Another Song"]);
        let led = note::get(&conn, &page.id).unwrap().unwrap().body;
        assert_eq!(led, format!("See [the film](kilna://note/{into})."));

        undo_last(&conn);

        let back = board::get(&conn, &goes.id).unwrap().unwrap();
        assert_eq!(back.note_id.as_deref(), Some(gone.as_str()));
        assert_eq!(back.entry.unwrap().title, "Old Joy");
        let kept = note::get(&conn, &into).unwrap().unwrap();
        assert_eq!((kept.year, kept.aliases.len()), (None, 0));
        let led = note::get(&conn, &page.id).unwrap().unwrap().body;
        assert_eq!(led, format!("See [the film](kilna://note/{gone})."));
    }

    /// Neither an entry with itself, nor an entry with a note that is not
    /// one.
    #[test]
    fn only_two_entries_become_one() {
        let (conn, profile_id) = fixtures::workspace();
        let song = fixtures::song(&conn, &profile_id, "A Song").id;
        let entry = card(&conn, &song, film("Old Joy", "Kelly Reichardt", None))
            .note_id
            .unwrap();
        let page = super::super::note::create(
            &conn,
            NewNote {
                body: "a page".into(),
                ..NewNote::default()
            },
        )
        .unwrap();
        let code = |result: Result<Note>| result.unwrap_err().refusal().unwrap().code;
        assert_eq!(code(merge(&conn, &entry, &entry)), "library.mergeItself");
        assert_eq!(code(merge(&conn, &entry, &page.id)), "library.notAnEntry");
        assert!(note::get(&conn, &entry).unwrap().is_some());
    }
}
