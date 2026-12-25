//! Notes in the margin of a version: a remark about these very lines (v1.38,
//! ADR 0195).
//!
//! A note is written on one version and read on every one that follows, for as
//! long as its lines are there. It keeps what the lines said, and where it
//! stands in a later text is found from that each time it is read: nothing is
//! copied when a version is written, and a line that moved or was reworded
//! takes its note along. When none of its lines is left the note says so
//! instead of pointing at a line it is not about.

use std::collections::HashSet;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::minted::Minted;
use crate::work::version::{self, Version};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct MarginNote {
    pub id: String,
    pub profile_id: String,
    pub work_id: String,
    /// The version it was written on, which may be gone since.
    pub version_id: String,
    pub role: String,
    pub revision: i64,
    /// The first of its lines in that version, from 0.
    pub line: i64,
    /// What the lines said there.
    pub quote: String,
    pub body: String,
    /// When it was dealt with. Open until then.
    pub done_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

/// A note as one version shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct PlacedNote {
    #[serde(flatten)]
    #[ts(flatten)]
    pub note: MarginNote,
    /// The lines of this version it stands at; none when they are gone.
    pub at: Option<LineRun>,
    /// Whether those lines read otherwise than when it was written.
    pub changed: bool,
}

/// A run of lines, both ends in it, from 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct LineRun {
    pub from: usize,
    pub to: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct NewMarginNote {
    pub version_id: String,
    pub lines: LineRun,
    pub body: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(optional_fields)]
pub struct MarginNotePatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    /// Dealt with, or open again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub done: Option<bool>,
}

const SELECT: &str = "SELECT id, profile_id, work_id, version_id, role, revision, line, quote, \
     body, done_at, created_at, updated_at FROM margin_note";

/// Write a note at lines of a version. Blank lines at either end are not what
/// it is about and are left out.
pub fn create_minted(
    conn: &Connection,
    new: &NewMarginNote,
    minted: &Minted,
) -> Result<MarginNote> {
    let on = version::get(conn, &new.version_id)?
        .ok_or_else(|| Error::not_found("version", &new.version_id))?;
    let body = said(&new.body)?;
    let text: Vec<&str> = on.body.lines().collect();
    let marked = (new.lines.from..=new.lines.to.min(text.len().saturating_sub(1)))
        .filter(|&at| text.get(at).is_some_and(|line| !line.trim().is_empty()));
    let (Some(first), Some(last)) = (marked.clone().min(), marked.max()) else {
        return Err(Error::refused("margin.noLines"));
    };
    conn.execute(
        "INSERT INTO margin_note (id, profile_id, work_id, version_id, role, revision, line, \
                                  quote, body, created_at, updated_at)
         SELECT ?1, profile_id, id, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9 FROM work WHERE id = ?2",
        params![
            minted.id(),
            on.work_id,
            on.id,
            on.role,
            on.revision,
            first as i64,
            text[first..=last].join("\n"),
            body,
            minted.at(),
        ],
    )?;
    get(conn, minted.id())?.ok_or_else(|| Error::Internal("the note vanished after insert".into()))
}

/// Put a note back as it was: what an undo has, and what a parcel carries.
/// Its space is its work's, whatever the copy says: a log replayed into
/// another database names the space it was written in.
pub fn put_back(conn: &Connection, note: &MarginNote) -> Result<()> {
    let written = conn.execute(
        "INSERT INTO margin_note (id, profile_id, work_id, version_id, role, revision, line, \
                                  quote, body, done_at, created_at, updated_at)
         SELECT ?1, profile_id, id, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11 FROM work WHERE id = ?2
         ON CONFLICT (id) DO NOTHING",
        params![
            note.id,
            note.work_id,
            note.version_id,
            note.role,
            note.revision,
            note.line,
            note.quote,
            note.body,
            note.done_at,
            note.created_at,
            note.updated_at,
        ],
    )?;
    if written == 0 && get(conn, &note.id)?.is_none() {
        return Err(Error::not_found("work", &note.work_id));
    }
    Ok(())
}

/// Say it otherwise, deal with it, or open it again. A patch that changes
/// nothing writes nothing.
pub fn update_at(
    conn: &Connection,
    id: &str,
    patch: &MarginNotePatch,
    at: &str,
) -> Result<MarginNote> {
    let found = get(conn, id)?.ok_or_else(|| unknown(id))?;
    let body = match &patch.body {
        Some(body) => said(body)?,
        None => found.body.clone(),
    };
    let done_at = match patch.done {
        Some(true) => found.done_at.clone().or_else(|| Some(at.to_owned())),
        Some(false) => None,
        None => found.done_at.clone(),
    };
    if body == found.body && done_at == found.done_at {
        return Ok(found);
    }
    conn.execute(
        "UPDATE margin_note SET body = ?2, done_at = ?3, updated_at = ?4 WHERE id = ?1",
        params![id, body, done_at, at],
    )?;
    get(conn, id)?.ok_or_else(|| unknown(id))
}

pub fn delete(conn: &Connection, id: &str) -> Result<()> {
    if conn.execute("DELETE FROM margin_note WHERE id = ?1", params![id])? == 0 {
        return Err(unknown(id));
    }
    Ok(())
}

pub fn get(conn: &Connection, id: &str) -> Result<Option<MarginNote>> {
    Ok(conn
        .query_row(&format!("{SELECT} WHERE id = ?1"), params![id], read)
        .optional()?)
}

/// Every note of a work, in the order written.
pub fn for_work(conn: &Connection, work_id: &str) -> Result<Vec<MarginNote>> {
    let mut statement = conn.prepare(&format!(
        "{SELECT} WHERE work_id = ?1 ORDER BY created_at, rowid"
    ))?;
    Ok(statement
        .query_map(params![work_id], read)?
        .collect::<rusqlite::Result<_>>()?)
}

/// The notes a version shows: its own and those of the versions it follows,
/// each at its lines here. In the order of the text, the ones whose lines are
/// gone after it.
///
/// Those of a version it does not follow are not its business: a draft begun
/// again from v2 has no lines of v5 to have lost.
pub fn for_version(conn: &Connection, version: &Version) -> Result<Vec<PlacedNote>> {
    let mut follows = HashSet::from([version.id.clone()]);
    let mut earliest = version.clone();
    while let Some(before) = version::before(conn, &earliest)? {
        if !follows.insert(before.id.clone()) {
            break;
        }
        earliest = before;
    }
    let mut placed = Vec::new();
    for note in for_work(conn, &version.work_id)? {
        if note.role != version.role || note.revision > version.revision {
            continue;
        }
        // A version that was thrown away stood somewhere on the way here.
        if !follows.contains(&note.version_id) && version::get(conn, &note.version_id)?.is_some() {
            continue;
        }
        let at = if note.version_id == version.id {
            let lines = note.quote.lines().count().max(1);
            Some(LineRun {
                from: note.line as usize,
                to: note.line as usize + lines - 1,
            })
            // The version being written changes under its notes (ADR 0015).
            .filter(|at| said_at(&version.body, *at) == note.quote)
            .or_else(|| place(&note.quote, note.line as usize, &version.body))
        } else {
            place(&note.quote, note.line as usize, &version.body)
        };
        let changed = at.is_some_and(|at| key(&said_at(&version.body, at)) != key(&note.quote));
        placed.push(PlacedNote { note, at, changed });
    }
    placed.sort_by_key(|one| one.at.map_or((usize::MAX, 0), |at| (at.from, at.to)));
    Ok(placed)
}

/// What an action reads as `{margin}`: the open notes of a version, each with
/// the lines it is about.
pub fn sheet(conn: &Connection, version: Option<&Version>) -> Result<String> {
    let mut out = Vec::new();
    if let Some(version) = version {
        for one in for_version(conn, version)? {
            let (Some(at), None) = (one.at, &one.note.done_at) else {
                continue;
            };
            let quoted: Vec<String> = said_at(&version.body, at)
                .lines()
                .map(|line| format!("> {line}"))
                .collect();
            out.push(format!("{}\n{}", quoted.join("\n"), one.note.body));
        }
    }
    if out.is_empty() {
        return Ok("(nothing is noted in the margin)".to_owned());
    }
    Ok(format!(
        "What the author noted in the margin, each under the lines it is about:\n\n{}",
        out.join("\n\n")
    ))
}

fn said_at(body: &str, at: LineRun) -> String {
    body.lines()
        .skip(at.from)
        .take(at.to + 1 - at.from)
        .collect::<Vec<_>>()
        .join("\n")
}

/// What two lines are the same by: their words. A comma or a capital changed
/// is no change. A line without a word is its own signs.
fn key(line: &str) -> String {
    let words = crate::words::folded(line);
    if words.is_empty() {
        line.trim().to_owned()
    } else {
        words
    }
}

/// Whether a line names a part of the text rather than being of it.
fn is_name(line: &str) -> bool {
    let line = line.trim();
    line.starts_with('[') && line.ends_with(']')
}

/// The lines of a text with something in them, each with its place.
fn filled(text: &str) -> Vec<(usize, &str)> {
    text.lines()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty())
        .collect()
}

/// Where the quoted lines stand in another text: the longest run of them that
/// is still there word for word, the nearest to where they stood - or, with
/// none left as it was, the line most like one of them, by more than half its
/// words. The name of a part is not enough to go by, unless the note is about
/// that name.
fn place(quote: &str, line: usize, body: &str) -> Option<LineRun> {
    let quoted = filled(quote);
    let text = filled(body);
    let nearest = |found: &mut dyn Iterator<Item = (usize, LineRun)>| {
        found
            .min_by_key(|(away, at)| (*away, at.from))
            .map(|(_, at)| at)
    };

    for length in (1..=quoted.len()).rev() {
        let mut runs = quoted
            .windows(length)
            .filter(|run| length == quoted.len() || !run.iter().all(|(_, one)| is_name(one)))
            .flat_map(|run| {
                text.windows(length)
                    .filter(|found| run.iter().zip(*found).all(|(a, b)| key(a.1) == key(b.1)))
                    .map(|found| {
                        let at = LineRun {
                            from: found[0].0,
                            to: found[length - 1].0,
                        };
                        (at.from.abs_diff(line + run[0].0), at)
                    })
            });
        if let Some(at) = nearest(&mut runs) {
            return Some(at);
        }
    }

    quoted
        .iter()
        .filter(|(_, one)| !is_name(one))
        .flat_map(|&(was, one)| {
            text.iter()
                .filter(|(_, other)| !is_name(other))
                .map(move |&(at, other)| (alike(one, other), at.abs_diff(line + was), at))
        })
        .filter(|&(alike, _, _)| alike > 50)
        .min_by_key(|&(alike, away, at)| (std::cmp::Reverse(alike), away, at))
        .map(|(_, _, at)| LineRun { from: at, to: at })
}

/// How much of the longer of two lines the other has, word by word, in
/// hundredths.
fn alike(one: &str, other: &str) -> usize {
    let (one, other) = (key(one), key(other));
    let one: Vec<&str> = one.split(' ').collect();
    let mut rest: Vec<&str> = other.split(' ').collect();
    let longest = one.len().max(rest.len());
    let shared = one
        .iter()
        .filter(|word| match rest.iter().position(|left| left == *word) {
            Some(at) => {
                rest.swap_remove(at);
                true
            }
            None => false,
        })
        .count();
    shared * 100 / longest
}

fn said(body: &str) -> Result<String> {
    let body = body.trim();
    if body.is_empty() {
        return Err(Error::refused("margin.empty"));
    }
    Ok(body.to_owned())
}

fn unknown(id: &str) -> Error {
    Error::not_found("margin_note", id)
}

fn read(row: &rusqlite::Row<'_>) -> rusqlite::Result<MarginNote> {
    Ok(MarginNote {
        id: row.get(0)?,
        profile_id: row.get(1)?,
        work_id: row.get(2)?,
        version_id: row.get(3)?,
        role: row.get(4)?,
        revision: row.get(5)?,
        line: row.get(6)?,
        quote: row.get(7)?,
        body: row.get(8)?,
        done_at: row.get(9)?,
        created_at: row.get(10)?,
        updated_at: row.get(11)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;

    const FIRST: &str = "[Verse 1]\nthe lamp is low\nthe tide is out\n\n[Chorus]\nburn on\nburn on";

    fn note(
        conn: &Connection,
        version: &Version,
        from: usize,
        to: usize,
        body: &str,
    ) -> MarginNote {
        let new = NewMarginNote {
            version_id: version.id.clone(),
            lines: LineRun { from, to },
            body: body.into(),
        };
        create_minted(conn, &new, &Minted::fresh()).unwrap()
    }

    fn shown(conn: &Connection, version: &Version) -> Vec<(String, Option<(usize, usize)>)> {
        for_version(conn, version)
            .unwrap()
            .into_iter()
            .map(|one| (one.note.body, one.at.map(|at| (at.from, at.to))))
            .collect()
    }

    #[test]
    fn a_note_goes_with_its_lines_into_the_versions_that_follow() {
        let (conn, profile_id) = fixtures::workspace();
        let song = fixtures::song(&conn, &profile_id, "Kiln");
        let first = fixtures::version(&conn, &song.id, "lyrics", FIRST);
        note(&conn, &first, 1, 2, "two pictures at once");
        note(&conn, &first, 4, 5, "shout it");

        let moved =
            "[Intro]\n\n[Verse 1]\nThe lamp is low -\nthe tide is out.\n\n[Chorus]\nglow on";
        let second = fixtures::version(&conn, &song.id, "lyrics", moved);
        assert_eq!(
            shown(&conn, &second),
            [
                ("two pictures at once".to_owned(), Some((3, 4))),
                // The chorus is still called one, and is another chorus.
                ("shout it".to_owned(), None),
            ]
        );
        let read = for_version(&conn, &second).unwrap();
        assert!(!read[0].changed, "a comma is no change");
        let half = fixtures::version(&conn, &song.id, "lyrics", "a sea so dark\nthe tide is out");
        assert_eq!(
            shown(&conn, &half)[0].1,
            Some((1, 1)),
            "one line of the two is left"
        );
        // The first still shows them where they were written.
        assert_eq!(shown(&conn, &first)[1].1, Some((4, 5)));
    }

    #[test]
    fn a_note_is_not_shown_before_its_version_or_beside_its_line() {
        let (conn, profile_id) = fixtures::workspace();
        let song = fixtures::song(&conn, &profile_id, "Kiln");
        let first = fixtures::version(&conn, &song.id, "lyrics", FIRST);
        let second = fixtures::version(&conn, &song.id, "lyrics", FIRST);
        note(&conn, &second, 1, 1, "worn out");
        assert_eq!(shown(&conn, &first), []);

        let again = version::create(
            &conn,
            &song.id,
            version::NewVersion {
                role: "lyrics".into(),
                body: FIRST.into(),
                make_current: true,
                parent_version_id: Some(first.id.clone()),
                ..version::NewVersion::default()
            },
        )
        .unwrap();
        assert_eq!(shown(&conn, &again), [], "begun again from the first");
    }

    /// The line a note asks to change is changed: the note stays with it
    /// until it is dealt with.
    #[test]
    fn a_reworded_line_keeps_its_note_and_says_it_changed() {
        let (conn, profile_id) = fixtures::workspace();
        let song = fixtures::song(&conn, &profile_id, "Kiln");
        let first = fixtures::version(&conn, &song.id, "lyrics", FIRST);
        note(&conn, &first, 1, 1, "not low - out");
        let second = fixtures::version(
            &conn,
            &song.id,
            "lyrics",
            "[Verse 1]\nburn on\nthe lamp is out\nthe street",
        );
        let read = for_version(&conn, &second).unwrap();
        assert_eq!(read[0].at, Some(LineRun { from: 2, to: 2 }));
        assert!(read[0].changed);
    }

    #[test]
    fn of_two_like_places_the_nearer_is_meant() {
        let song = "burn on\nthe lamp\nburn on\nthe tide\nburn on";
        assert_eq!(place("burn on", 3, song), Some(LineRun { from: 2, to: 2 }));
        assert_eq!(
            place("[Chorus]", 0, "[Verse]\n[Chorus]"),
            Some(LineRun { from: 1, to: 1 })
        );
        assert_eq!(place("[Chorus]\nglow", 0, "[Chorus]\nburn"), None);
        assert_eq!(
            place("— — —", 0, "a\n— — —"),
            Some(LineRun { from: 1, to: 1 })
        );
    }

    #[test]
    fn a_note_is_about_lines_with_something_in_them() {
        let (conn, profile_id) = fixtures::workspace();
        let song = fixtures::song(&conn, &profile_id, "Kiln");
        let first = fixtures::version(&conn, &song.id, "lyrics", FIRST);
        let edge = note(&conn, &first, 2, 3, "end on the sea");
        assert_eq!((edge.line, edge.quote.as_str()), (2, "the tide is out"));
        let nothing = NewMarginNote {
            version_id: first.id.clone(),
            lines: LineRun { from: 3, to: 3 },
            body: "here".into(),
        };
        assert!(create_minted(&conn, &nothing, &Minted::fresh()).is_err());
    }

    #[test]
    fn an_action_reads_the_open_notes_under_their_lines() {
        let (conn, profile_id) = fixtures::workspace();
        let song = fixtures::song(&conn, &profile_id, "Kiln");
        let first = fixtures::version(&conn, &song.id, "lyrics", FIRST);
        let open = note(&conn, &first, 1, 1, "worn out");
        let said = sheet(&conn, Some(&first)).unwrap();
        assert!(said.ends_with("> the lamp is low\nworn out"), "{said}");

        let done = MarginNotePatch {
            done: Some(true),
            ..MarginNotePatch::default()
        };
        let after = update_at(&conn, &open.id, &done, "2026-12-25T10:00:00Z").unwrap();
        assert!(after.done_at.is_some());
        assert!(sheet(&conn, Some(&first)).unwrap().starts_with('('));
    }
}
