//! Finding anything, from one box.
//!
//! Seven kinds of thing are searched — works, version bodies, notes, chat
//! messages, the audience's comments, the canon's facts and the register's
//! terms — and each answers a different question: *where is that song*,
//! *where did I write that line*, *what did I note about it*, *what did the
//! assistant say*, *who asked about the bridge*, *what is true of her*, *is
//! that word spent*.
//!
//! ## Why FTS5, and why it replaced a loop in Rust
//!
//! This module used to read every version body of the profile into memory on
//! each keystroke and fold it with Rust's `to_lowercase`, because SQLite's
//! `LIKE` folds ASCII only: `лето` did not match `Лето`, and half of this
//! app's text is Russian. That was the right call while the alternative was
//! `LIKE`.
//!
//! FTS5's `unicode61` tokenizer folds the whole of Unicode, so the reason for
//! the loop is gone — and with it the cost of reading a catalogue's worth of
//! text per keystroke. The index is `search_index`, filled and maintained by
//! the triggers of migration 0023.
//!
//! Since 0041 a row of the index is found by key: `search_key` gives every
//! indexed thing an id, and its row is written under that rowid. The columns
//! that say whose a row is are UNINDEXED in FTS5, so a trigger that looked a
//! row up by them read the whole index - 16 ms a write on a real workspace,
//! and seconds for a gesture that rewrites hundreds of notes at once.
//!
//! ## The one thing FTS5 does not do for Russian
//!
//! There is no stemmer. A bare `холодильник` matches only that exact word, so
//! *в холодильнике* is missed — which is precisely the search a person means.
//! Every term is therefore turned into a prefix term (`холодильник*`), which
//! finds both. `query_of` is where that happens, and it is also where the
//! query syntax of FTS5 is defused: what the person typed is words to search
//! for, never an expression to run.

use rusqlite::{Connection, params};
use serde::Serialize;

use crate::error::Result;
use crate::register::{Strictness, TermKind};
use crate::words::folded;

/// What a hit points at, and what opening it should do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
// Renamed on the TypeScript side only: `profile::config::Kind` already holds
// the generated name `Kind`, and the two would otherwise collide in
// `generated/`.
#[ts(rename = "HitKind")]
pub enum Kind {
    Work,
    Version,
    Note,
    Message,
    Comment,
    /// A fact of a card of the canon; it opens the card.
    Fact,
    /// A word of the register (v0.244); it opens the register on it.
    Term,
}

impl Kind {
    /// The tag the index stores, and the one a query asks for.
    fn as_entity(self) -> &'static str {
        match self {
            Kind::Work => "work",
            Kind::Version => "version",
            Kind::Note => "note",
            Kind::Message => "message",
            Kind::Comment => "comment",
            Kind::Fact => "fact",
            Kind::Term => "term",
        }
    }
}

/// One thing found.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct Hit {
    pub kind: Kind,
    /// The row that matched: a work, a version, a note, a message. A note
    /// opens on the notes screen by it, which is why it travels.
    pub entity_id: String,
    /// The work it belongs to. Absent only for a note on nothing in
    /// particular, which has a screen of its own to open on; a chat without a
    /// work is skipped rather than offered with nowhere to go.
    pub work_id: Option<String>,
    /// The work's title, or empty with no work.
    pub work_title: String,
    /// What to show as the hit's own line: a title, or the matching text.
    pub title: String,
    /// Where it came from, in the record's own terms: a role and a revision,
    /// a kind and a status. The window says it in the profile's words and its
    /// own language (v0.198) - the palette read "song · scored" and
    /// "lyrics · v2" where every other screen says what the profile calls them.
    pub about: About,
    /// Rank within its kind — lower sorts first.
    pub rank: i64,
    /// The card a fact belongs to: what opening the hit shows.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub card_id: Option<String>,
    /// For a work found by something other than its title - a field, a tag,
    /// its cover's prompt - the words around what matched (v0.197). Three of
    /// six works found for a word in the owner's palette did not have it in
    /// their titles, and the row did not say why it was there. A term found
    /// by a form or its topic says the same.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub excerpt: Option<String>,
}

/// Where a hit came from: the keys the profile and the record name it by, for
/// the window to put into words.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[serde(tag = "type", rename_all = "lowercase")]
#[ts(rename = "HitAbout")]
pub enum About {
    /// A work: its kind and its status, as the profile keys them.
    Work { kind: String, status: String },
    /// A draft: its role, its revision, and the name a person gave it.
    Version {
        role: String,
        revision: i64,
        label: Option<String>,
    },
    /// A note of the profile's kind `kind`.
    Note { kind: String },
    /// A line of a chat: `user` or `assistant`.
    Message { role: String },
    /// A comment: the channel, free text, and who wrote it.
    Comment {
        channel: String,
        author: Option<String>,
    },
    /// A fact of a card: the card's kind and its title.
    Fact {
        card_kind: String,
        card_title: String,
    },
    /// A term of the register: what it is, and how strictly it is spent - or
    /// not at all.
    Term {
        kind: TermKind,
        strictness: Option<Strictness>,
    },
}

/// How many hits of each kind are worth showing.
///
/// A palette is for recognising something, not for browsing everything: past
/// half a dozen per kind the list stops being scannable and the answer is a
/// narrower query.
const PER_KIND: usize = 6;

/// Case-folded form used for comparison.
///
/// `to_lowercase` rather than `to_ascii_lowercase`, which is the entire point:
/// it knows that `Л` is `л`. Kept although the search itself now folds in
/// SQLite, because the catalogue's own field filters still compare in Rust.
pub fn fold(text: &str) -> String {
    text.to_lowercase()
}

/// Does `haystack` contain `needle`, ignoring case in any language?
pub fn matches(haystack: &str, needle_folded: &str) -> bool {
    fold(haystack).contains(needle_folded)
}

/// The FTS5 expression for what a person typed, or `None` if it held no words.
///
/// Two jobs, and the second is the one that bites. The first is prefixes: with
/// no Russian stemmer, `холодильник` alone misses *в холодильнике*, so every
/// term becomes `холодильник*`.
///
/// The second is that FTS5's query syntax is a language — `AND`, `NEAR`, `-`,
/// `"`, `*`, `(` all mean something in it. A person typing `don't` or `rock —
/// ballad` is not writing an expression, and a syntax error in a search box
/// reads as "the search is broken". Every term is therefore wrapped in double
/// quotes, with the quote character itself doubled, which makes it a literal
/// string to FTS5; the `*` is appended outside the quotes, where it still
/// means "prefix".
pub fn query_of(query: &str) -> Option<String> {
    let terms: Vec<String> = query
        // Punctuation is never part of a term: `unicode61` splits on it too, so
        // keeping it would only produce terms that cannot match.
        .split(|c: char| !c.is_alphanumeric())
        .filter(|term| !term.is_empty())
        .map(|term| format!("\"{}\"*", term.replace('"', "\"\"")))
        .collect();

    if terms.is_empty() {
        return None;
    }
    // Every word has to appear: typing a second word narrows a search, it does
    // not widen it.
    Some(terms.join(" AND "))
}

/// Everything matching `query` in one profile, grouped by kind.
pub fn find(conn: &Connection, profile_id: &str, query: &str) -> Result<Vec<Hit>> {
    let Some(expression) = query_of(query) else {
        return Ok(Vec::new());
    };

    let mut hits = Vec::new();
    for kind in [
        Kind::Work,
        Kind::Version,
        Kind::Note,
        Kind::Message,
        Kind::Comment,
        Kind::Fact,
        Kind::Term,
    ] {
        hits.extend(of_kind(conn, profile_id, &expression, kind, query)?);
    }
    Ok(hits)
}

/// Which works answer `query`, anywhere in them, best first.
///
/// The palette's question is "show me the thing I am thinking of"; the
/// catalogue's is "which of my works mention a fridge", and that is a different
/// answer — one row per work, however many lines inside it matched, and no cap,
/// because the catalogue is a list to read down rather than a menu to pick
/// from.
///
/// Returned as ids rather than as rows: the catalogue already holds its rows,
/// with their scores, tiers and columns, and a second shape of the same work
/// would be a second truth about it.
pub fn works_matching(conn: &Connection, profile_id: &str, query: &str) -> Result<Vec<String>> {
    let Some(expression) = query_of(query) else {
        return Ok(Vec::new());
    };

    // `min(rank)` is the best line found in the work: a song whose chorus is
    // about the fridge should outrank one that mentions it once in a note.
    let mut statement = conn.prepare(
        "SELECT s.work_id
           FROM search_index s
          WHERE search_index MATCH ?1
            AND s.profile_id = ?2
            AND s.work_id IS NOT NULL
          GROUP BY s.work_id
          ORDER BY min(rank)",
    )?;

    let ids = statement
        .query_map(params![expression, profile_id], |row| {
            row.get::<_, String>(0)
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(ids)
}

/// The hits of one kind, best first.
///
/// One query per kind rather than one query sorted afterwards: the cap is per
/// kind, and asking for six of each is what lets a single well-matched note
/// survive a thousand matching lyric lines.
fn of_kind(
    conn: &Connection,
    profile_id: &str,
    expression: &str,
    kind: Kind,
    query: &str,
) -> Result<Vec<Hit>> {
    let named = match kind {
        Kind::Work => Some(called(
            conn,
            profile_id,
            expression,
            query,
            "SELECT w.id, w.title
               FROM search_index s JOIN work w ON w.id = s.entity_id
              WHERE search_index MATCH ?1 AND s.profile_id = ?2 AND s.entity = 'work'
              ORDER BY rank",
        )?),
        Kind::Term => Some(called(
            conn,
            profile_id,
            expression,
            query,
            "SELECT t.id, t.word
               FROM search_index s JOIN term t ON t.id = s.entity_id
              WHERE search_index MATCH ?1 AND s.profile_id = ?2 AND s.entity = 'term'
              ORDER BY rank",
        )?),
        _ => None,
    };
    let among = named.as_ref().map(serde_json::to_string).transpose()?;
    // `snippet` is the index's own excerpt: the window around the match, with
    // the match itself marked. Rust cannot do better here without reading the
    // body back, and it is what made the old search read every body.
    let mut statement = conn.prepare(
        "SELECT s.entity_id, s.work_id, snippet(search_index, 4, '', '', '…', 12),
                CASE WHEN s.entity IN ('work', 'term')
                     THEN highlight(search_index, 4, char(1), char(2)) END
           FROM search_index s
          WHERE search_index MATCH ?1
            AND s.profile_id = ?2
            AND s.entity = ?3
            AND (?5 IS NULL OR s.entity_id IN (SELECT value FROM json_each(?5)))
          ORDER BY rank
          LIMIT ?4",
    )?;

    let mut rows = statement
        .query_map(
            params![
                expression,
                profile_id,
                kind.as_entity(),
                PER_KIND as i64,
                among
            ],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Option<String>>(3)?,
                ))
            },
        )?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if let Some(order) = named {
        rows.sort_by_key(|(id, ..)| order.iter().position(|one| one == id));
    }

    let mut hits = Vec::with_capacity(rows.len());
    for (index, (entity_id, work_id, snippet, marked)) in rows.into_iter().enumerate() {
        // A hit with nowhere to open is worse than no hit: a chat on nothing is
        // skipped rather than offered. A note or a comment on nothing opens on
        // its own screen, so it stays.
        if work_id.is_none()
            && !matches!(kind, Kind::Note | Kind::Comment | Kind::Fact | Kind::Term)
        {
            continue;
        }
        let Some(described) = describe(conn, kind, &entity_id, work_id.as_deref(), &snippet)?
        else {
            continue;
        };
        let excerpt = match (&described.kind, marked) {
            (Kind::Work | Kind::Term, Some(marked))
                if !matched_in_title(&marked, &described.title) =>
            {
                Some(one_line(&snippet))
            }
            _ => None,
        };
        hits.push(Hit {
            rank: index as i64,
            excerpt,
            ..described
        });
    }
    Ok(hits)
}

/// The things with a name of their own that answer - the works, the terms -
/// those called what was typed first (v0.239): the same name, then names that
/// begin with it, then names that hold it, then what was found by something
/// else. `sql` reads each one's id and name, best first.
///
/// The index weighs a work's whole text - its fields, its tags, its cover's
/// words - so "Harbour lights (short 2)", with less written about it, stood
/// above "Harbour lights", and Enter opened the short.
fn called(
    conn: &Connection,
    profile_id: &str,
    expression: &str,
    query: &str,
    sql: &str,
) -> Result<Vec<String>> {
    let wanted = folded(query);
    let mut statement = conn.prepare(sql)?;
    let mut found = statement
        .query_map(params![expression, profile_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    found.sort_by_cached_key(|(_, title)| {
        let title = folded(title);
        if title == wanted {
            0
        } else if title.starts_with(&wanted) {
            1
        } else if title.contains(&wanted) {
            2
        } else {
            3
        }
    });
    Ok(found.into_iter().take(PER_KIND).map(|(id, _)| id).collect())
}

/// Dress one indexed row as a hit: what it is called, and where it came from.
///
/// The index holds only the text that was searched, so the line and the label
/// are read from the row itself. One small query per hit, and there are at
/// most `PER_KIND` of them per kind.
fn describe(
    conn: &Connection,
    kind: Kind,
    entity_id: &str,
    work_id: Option<&str>,
    snippet: &str,
) -> Result<Option<Hit>> {
    let entity = entity_id.to_owned();
    let work = work_id.map(str::to_owned);
    let found = match kind {
        Kind::Work => conn
            .query_row(
                "SELECT title, kind, status FROM work WHERE id = ?1",
                params![entity_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                    ))
                },
            )
            .map(|(title, kind_key, status)| Hit {
                kind: Kind::Work,
                entity_id: entity.clone(),
                work_id: work.clone(),
                work_title: title.clone(),
                // A work's own line is its title, not the snippet: the point of
                // finding a work is recognising it.
                title,
                about: About::Work {
                    kind: kind_key,
                    status,
                },
                rank: 0,
                card_id: None,
                excerpt: None,
            }),
        Kind::Version => conn
            .query_row(
                "SELECT w.title, v.role, v.revision, v.label
                   FROM work_version v JOIN work w ON w.id = v.work_id
                  WHERE v.id = ?1",
                params![entity_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, i64>(2)?,
                        row.get::<_, Option<String>>(3)?,
                    ))
                },
            )
            .map(|(work_title, role, revision, label)| Hit {
                kind: Kind::Version,
                entity_id: entity.clone(),
                work_id: work.clone(),
                work_title,
                // The line it was found in, not the version's name: the name is
                // in `about`, and what was searched for is the text.
                title: one_line(snippet),
                about: About::Version {
                    role,
                    revision,
                    label,
                },
                rank: 0,
                card_id: None,
                excerpt: None,
            }),
        Kind::Note => conn
            .query_row(
                "SELECT coalesce(w.title, ''), n.title, n.kind
                   FROM note n LEFT JOIN work w ON w.id = n.work_id
                  WHERE n.id = ?1",
                params![entity_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, Option<String>>(1)?,
                        row.get::<_, String>(2)?,
                    ))
                },
            )
            .map(|(work_title, title, note_kind)| Hit {
                kind: Kind::Note,
                entity_id: entity.clone(),
                work_id: work.clone(),
                work_title,
                title: title.unwrap_or_else(|| one_line(snippet)),
                about: About::Note { kind: note_kind },
                rank: 0,
                card_id: None,
                excerpt: None,
            }),
        Kind::Message => conn
            .query_row(
                "SELECT w.title, m.role
                   FROM chat_message m
                   JOIN chat c ON c.id = m.chat_id
                   JOIN work w ON w.id = c.work_id
                  WHERE m.id = ?1",
                params![entity_id],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
            )
            .map(|(work_title, role)| Hit {
                kind: Kind::Message,
                entity_id: entity.clone(),
                work_id: work.clone(),
                work_title,
                title: one_line(snippet),
                about: About::Message { role },
                rank: 0,
                card_id: None,
                excerpt: None,
            }),
        // Named by who said it and where: the words are the snippet already.
        Kind::Comment => conn
            .query_row(
                "SELECT coalesce(w.title, ''), c.channel, c.author
                   FROM comment c LEFT JOIN work w ON w.id = c.work_id
                  WHERE c.id = ?1",
                params![entity_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, Option<String>>(2)?,
                    ))
                },
            )
            .map(|(work_title, channel, author)| Hit {
                kind: Kind::Comment,
                entity_id: entity.clone(),
                work_id: work.clone(),
                work_title,
                title: one_line(snippet),
                about: About::Comment { channel, author },
                rank: 0,
                card_id: None,
                excerpt: None,
            }),
        // Named by what it says, placed by the card it is a fact of - which
        // is what opening it shows.
        Kind::Fact => conn
            .query_row(
                "SELECT f.note_id, coalesce(n.title, ''), n.kind
                   FROM canon_fact f JOIN note n ON n.id = f.note_id
                  WHERE f.id = ?1",
                params![entity_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                    ))
                },
            )
            .map(|(card_id, card_title, card_kind)| Hit {
                kind: Kind::Fact,
                entity_id: entity.clone(),
                work_id: None,
                work_title: String::new(),
                title: one_line(snippet),
                about: About::Fact {
                    card_kind,
                    card_title,
                },
                rank: 0,
                card_id: Some(card_id),
                excerpt: None,
            }),
        // Named by its word, and by what the register holds it as.
        Kind::Term => conn
            .query_row(
                "SELECT word, kind, strictness FROM term WHERE id = ?1",
                params![entity_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, Option<String>>(2)?,
                    ))
                },
            )
            .map(|(word, kind, strictness)| Hit {
                kind: Kind::Term,
                entity_id: entity.clone(),
                work_id: None,
                work_title: String::new(),
                title: word,
                about: About::Term {
                    // The table holds nothing else (its CHECK); a word it
                    // would not know reads as the plainest kind there is.
                    kind: TermKind::from_word(&kind).unwrap_or(TermKind::Noun),
                    strictness: strictness
                        .as_deref()
                        .and_then(|word| Strictness::ALL.into_iter().find(|s| s.as_str() == word)),
                },
                rank: 0,
                card_id: None,
                excerpt: None,
            }),
    };

    match found {
        Ok(hit) => Ok(Some(hit)),
        // The row went away between the index and this query — a deletion mid
        // search. Dropping it beats failing the whole search for one stale row.
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

/// A body is many lines; a hit is one line of interface.
/// Whether a work's body, its matches marked with `\u{1}`, matched within
/// the title it opens with: the index holds the title first, then the
/// fields, the tags and the cover's words.
fn matched_in_title(marked: &str, title: &str) -> bool {
    let title_chars = title.chars().count();
    marked
        .chars()
        .position(|c| c == '\u{1}')
        .is_some_and(|at| at < title_chars)
}

/// A line of a body for a list: one line, without the marks of markdown that
/// dress it - an excerpt read "# Critique - v1 **Verdict**" (v0.239).
fn one_line(text: &str) -> String {
    text.split_whitespace()
        .map(|word| word.trim_matches(['*', '_', '`', '#', '>', '|']))
        .filter(|word| !word.is_empty() && !word.chars().all(|c| c == '-' || c == ':'))
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistant::{self, NewChat};
    use crate::fixtures;
    use crate::note::{self, NewNote};
    use crate::work;
    use crate::work::version::{self, NewVersion};

    /// The work called what was typed comes first, however much more the index
    /// makes of the others, and is not cut off by them.
    #[test]
    fn the_work_called_what_was_typed_comes_first() {
        let (conn, profile_id) = fixtures::workspace();
        for n in 1..=8 {
            song(&conn, &profile_id, &format!("Harbour lights (short {n})"));
        }
        song(&conn, &profile_id, "On Harbour lights");
        let exact = song(&conn, &profile_id, "Harbour Lights");
        let found = find(&conn, &profile_id, "harbour lights").unwrap();
        let works: Vec<&Hit> = found.iter().filter(|hit| hit.kind == Kind::Work).collect();
        assert_eq!(works.len(), PER_KIND);
        assert_eq!(works[0].entity_id, exact);
        assert!(works[1..].iter().all(|hit| hit.title.contains("(short")));
    }

    /// A term of the register is found by its word, a form of it, how it is
    /// sung and its topic - the word itself first, and what it was found by
    /// said when that is not the word - and the index follows it.
    #[test]
    fn a_term_of_the_register_is_found() {
        let (conn, profile_id) = fixtures::workspace();
        let term = |word: &str, forms: &[&str], topic: Option<&str>| {
            crate::actions::register::create(
                &conn,
                crate::register::NewTerm {
                    word: word.into(),
                    forms: forms.iter().map(|form| (*form).to_owned()).collect(),
                    topic: topic.map(str::to_owned),
                    note: Some("reach for a beacon".into()),
                    ..Default::default()
                },
            )
            .unwrap()
        };
        let lighthouse = term("Маяки у моря", &[], None);
        let light = term("Маяк", &["фонарь"], Some("берег"));
        let terms = |query: &str| -> Vec<Hit> {
            find(&conn, &profile_id, query)
                .unwrap()
                .into_iter()
                .filter(|hit| hit.kind == Kind::Term)
                .collect()
        };

        let found = terms("маяк");
        assert_eq!(
            found.iter().map(|hit| &hit.entity_id).collect::<Vec<_>>(),
            [&light.id, &lighthouse.id],
            "the word itself first"
        );
        assert_eq!(found[0].title, "Маяк");
        assert_eq!(found[0].excerpt, None, "found by its word");
        assert_eq!(
            found[0].about,
            About::Term {
                kind: TermKind::Noun,
                strictness: Some(Strictness::Limit)
            }
        );
        assert_eq!(found[0].work_id, None);

        let by_form = terms("фонарь");
        assert_eq!(by_form.len(), 1);
        assert!(by_form[0].excerpt.as_deref().unwrap().contains("фонарь"));
        assert_eq!(terms("берег").len(), 1, "by its topic");
        assert!(
            terms("beacon").is_empty(),
            "its note names what to write instead"
        );
        assert!(
            works_matching(&conn, &profile_id, "маяк")
                .unwrap()
                .is_empty(),
            "a term is not a work's"
        );

        crate::actions::register::update(
            &conn,
            &light.id,
            crate::register::TermPatch {
                word: Some("Огонь".into()),
                forms: Some(Vec::new()),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(terms("фонарь").is_empty(), "the index follows an edit");
        assert_eq!(terms("огонь").len(), 1);
        let entry =
            crate::actions::trash::discard(&conn, crate::trash::Entity::Term, &light.id).unwrap();
        assert!(terms("огонь").is_empty(), "and a deletion");
        crate::actions::trash::restore(&conn, &entry).unwrap();
        assert_eq!(terms("огонь").len(), 1, "and its way back");
    }

    #[test]
    fn an_excerpt_is_read_without_its_markdown() {
        assert_eq!(
            one_line("# Critique - v1\n\n**Verdict:** a `good` *line* | 7"),
            "Critique v1 Verdict: a good line 7"
        );
    }

    fn song(conn: &Connection, profile_id: &str, title: &str) -> String {
        fixtures::song(conn, profile_id, title).id
    }

    #[test]
    fn a_work_is_found_by_part_of_its_title() {
        let (conn, profile_id) = fixtures::workspace();
        song(&conn, &profile_id, "Harbour lights");
        song(&conn, &profile_id, "Winter shift");

        let hits = find(&conn, &profile_id, "harbour").unwrap();

        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].kind, Kind::Work);
        assert_eq!(hits[0].title, "Harbour lights");
    }

    // The reason this module was written by hand for a year. SQLite's own
    // `lower()` and `LIKE` ignore case for ASCII only, so a Russian workspace
    // would find nothing typed in the wrong case — which is most of the time.
    // FTS5's `unicode61` is what now makes this pass.
    #[test]
    fn case_is_ignored_in_russian_too() {
        let (conn, profile_id) = fixtures::workspace();
        song(&conn, &profile_id, "Гавань огней");

        for query in ["гавань", "ГАВАНЬ", "ГаВаНь", "огней"] {
            let hits = find(&conn, &profile_id, query).unwrap();
            assert_eq!(hits.len(), 1, "`{query}` should have found the work");
        }
    }

    // Russian has no stemmer here, so the word as typed is rarely the word as
    // written: a person looking for a fridge types `холодильник` and the line
    // says `в холодильнике`. Without prefix terms this finds nothing at all,
    // which is the whole feature failing quietly.
    #[test]
    fn a_word_matches_its_russian_inflections() {
        let (conn, profile_id) = fixtures::workspace();
        let work = song(&conn, &profile_id, "Кухня");
        let conn = conn;
        version::create(
            &conn,
            &work,
            NewVersion {
                role: "lyrics".into(),
                body: "Тихо гудит в холодильнике свет, и кофейня закрыта".into(),
                label: None,
                meta: None,
                make_current: true,
                parent_version_id: None,
                trial_id: None,
            },
        )
        .unwrap();

        for query in ["холодильник", "кофе", "ХОЛОДИЛЬНИК"] {
            let hits = find(&conn, &profile_id, query).unwrap();
            assert!(
                hits.iter().any(|hit| hit.kind == Kind::Version),
                "`{query}` should have found the line"
            );
        }
    }

    // Two words narrow, they do not widen: a work matching only one of them is
    // not what the person asked for.
    #[test]
    fn every_word_has_to_appear() {
        let (conn, profile_id) = fixtures::workspace();
        song(&conn, &profile_id, "Harbour lights");
        song(&conn, &profile_id, "Harbour bells");

        let hits = find(&conn, &profile_id, "harbour lights").unwrap();

        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].title, "Harbour lights");
    }

    // FTS5's query language is a language, and a search box is not a place to
    // write one. Anything typed is words, never syntax — a stray quote or a
    // dash must not turn into a syntax error the person cannot read.
    #[test]
    fn punctuation_is_searched_for_not_executed() {
        let (conn, profile_id) = fixtures::workspace();
        song(&conn, &profile_id, "Harbour lights");

        for query in ["\"", "harbour OR", "-harbour", "harbour AND (", "NEAR("] {
            let hits = find(&conn, &profile_id, query);
            assert!(hits.is_ok(), "`{query}` should not have failed: {hits:?}");
        }
        // And the words inside the noise still work.
        assert_eq!(find(&conn, &profile_id, "\"harbour\"").unwrap().len(), 1);
    }

    // The craft fields are where half of a song's description lives, and they
    // were not searched at all before: `meta` was never even selected.
    #[test]
    fn a_work_is_found_by_its_craft_fields_and_tags() {
        let (conn, profile_id) = fixtures::workspace();
        let work = song(&conn, &profile_id, "Harbour lights");
        work::update(
            &conn,
            &work,
            work::WorkPatch {
                meta: Some(
                    serde_json::json!({ "mood": "melancholy surrealism" })
                        .as_object()
                        .unwrap()
                        .clone(),
                ),
                tags: Some(vec!["winter".into()]),
                ..Default::default()
            },
        )
        .unwrap();

        for query in ["surrealism", "winter"] {
            let hits = find(&conn, &profile_id, query).unwrap();
            let hit = hits
                .iter()
                .find(|hit| hit.kind == Kind::Work && hit.entity_id == work)
                .unwrap_or_else(|| panic!("`{query}` should have found the work"));
            // Found by a field, the row says by what (v0.197).
            assert!(
                hit.excerpt
                    .as_deref()
                    .is_some_and(|said| said.contains(query)),
                "`{query}`: {:?}",
                hit.excerpt
            );
        }

        // Found by its title, the title says it all.
        let hits = find(&conn, &profile_id, "harbour").unwrap();
        let by_title = hits
            .iter()
            .find(|hit| hit.kind == Kind::Work && hit.entity_id == work)
            .expect("found by its title");
        assert_eq!(by_title.excerpt, None);
    }

    #[test]
    fn a_line_inside_a_version_is_found_and_quoted() {
        let (conn, profile_id) = fixtures::workspace();
        let work = song(&conn, &profile_id, "Harbour lights");
        let conn = conn;
        version::create(
            &conn,
            &work,
            NewVersion {
                role: "lyrics".into(),
                body: "The cranes go still at seven.\nI count the lights across the bay.".into(),
                label: None,
                meta: None,
                make_current: true,
                parent_version_id: None,
                trial_id: None,
            },
        )
        .unwrap();

        let hits = find(&conn, &profile_id, "cranes").unwrap();
        let version = hits.iter().find(|hit| hit.kind == Kind::Version).unwrap();

        assert!(version.title.contains("cranes"), "got: {}", version.title);
        assert_eq!(version.work_id.as_deref(), Some(work.as_str()));
        // One line of interface, whatever the body's line breaks were.
        assert!(!version.title.contains('\n'));
    }

    // An edited body is a different body. The index is kept by triggers, and a
    // trigger that fires only on insert would answer with last week's text.
    #[test]
    fn an_edited_body_is_searched_as_it_now_reads() {
        let (conn, profile_id) = fixtures::workspace();
        let work = song(&conn, &profile_id, "Harbour lights");
        let conn = conn;
        let version = version::create(
            &conn,
            &work,
            NewVersion {
                role: "lyrics".into(),
                body: "The cranes go still at seven".into(),
                label: None,
                meta: None,
                make_current: true,
                parent_version_id: None,
                trial_id: None,
            },
        )
        .unwrap();

        conn.execute(
            "UPDATE work_version SET body = ?1 WHERE id = ?2",
            params!["The gulls go quiet at seven", version.id],
        )
        .unwrap();

        assert!(
            find(&conn, &profile_id, "cranes").unwrap().is_empty(),
            "the old text should be gone from the index"
        );
        assert!(
            find(&conn, &profile_id, "gulls")
                .unwrap()
                .iter()
                .any(|hit| hit.kind == Kind::Version),
            "the new text should be in it"
        );
    }

    /// Every indexed thing has one row in the index, under the id its key
    /// gives it (0041): a write finds the old text by rowid rather than by
    /// reading the whole index, and a delete takes the key with the row.
    #[test]
    fn every_indexed_thing_has_one_row_under_its_key() {
        let (conn, profile_id) = fixtures::workspace();
        let work = song(&conn, &profile_id, "Harbour lights");
        let kept = note::create(
            &conn,
            &profile_id,
            NewNote {
                body: "the cranes go still".into(),
                tags: vec!["idea".into()],
                ..Default::default()
            },
        )
        .unwrap();
        let gone = note::create(
            &conn,
            &profile_id,
            NewNote {
                body: "a line that goes".into(),
                ..Default::default()
            },
        )
        .unwrap();
        conn.execute(
            "UPDATE note SET tags = '[\"seed\"]', body = 'the gulls go quiet' WHERE id = ?1",
            params![kept.id],
        )
        .unwrap();
        conn.execute(
            "UPDATE work SET title = 'Harbour nights' WHERE id = ?1",
            params![work],
        )
        .unwrap();
        conn.execute("DELETE FROM note WHERE id = ?1", params![gone.id])
            .unwrap();

        let rows: i64 = conn
            .query_row("SELECT count(*) FROM search_index", [], |row| row.get(0))
            .unwrap();
        let keyed: i64 = conn
            .query_row(
                "SELECT count(*) FROM search_index s
                   JOIN search_key k ON k.id = s.rowid
                  WHERE k.entity = s.entity AND k.entity_id = s.entity_id",
                [],
                |row| row.get(0),
            )
            .unwrap();
        let keys: i64 = conn
            .query_row("SELECT count(*) FROM search_key", [], |row| row.get(0))
            .unwrap();
        assert_eq!(
            (rows, keyed, keys),
            (rows, rows, rows),
            "one row per key, under it"
        );
        assert!(rows >= 2, "the work and the kept note are indexed");
        assert_eq!(
            conn.query_row(
                "SELECT count(*) FROM search_key WHERE entity_id = ?1",
                params![gone.id],
                |row| row.get::<_, i64>(0)
            )
            .unwrap(),
            0,
            "a deleted note takes its key with it"
        );
        assert!(find(&conn, &profile_id, "cranes").unwrap().is_empty());
        assert!(
            find(&conn, &profile_id, "gulls")
                .unwrap()
                .iter()
                .any(|hit| hit.entity_id == kept.id)
        );
        assert!(
            find(&conn, &profile_id, "nights")
                .unwrap()
                .iter()
                .any(|hit| hit.kind == Kind::Work)
        );
    }

    // A deleted work must not leave hits pointing at nothing.
    #[test]
    fn a_deleted_work_leaves_the_index() {
        let (conn, profile_id) = fixtures::workspace();
        let work = song(&conn, &profile_id, "Harbour lights");
        conn.execute("DELETE FROM work WHERE id = ?1", params![work])
            .unwrap();

        assert!(find(&conn, &profile_id, "harbour").unwrap().is_empty());
    }

    #[test]
    fn a_note_is_found_by_its_body() {
        let (conn, profile_id) = fixtures::workspace();
        let work = song(&conn, &profile_id, "Harbour lights");
        note::create(
            &conn,
            &profile_id,
            NewNote {
                body: "the second verse still explains itself".into(),
                kind: None,
                title: None,
                work_id: Some(work.clone()),
                tags: vec![],
                ..Default::default()
            },
        )
        .unwrap();

        let hits = find(&conn, &profile_id, "explains").unwrap();
        let note = hits.iter().find(|hit| hit.kind == Kind::Note).unwrap();

        assert_eq!(note.work_id.as_deref(), Some(work.as_str()));
    }

    #[test]
    fn a_note_on_nothing_is_found_and_names_itself() {
        let (conn, profile_id) = fixtures::workspace();
        let loose = note::create(
            &conn,
            &profile_id,
            NewNote {
                body: "graphite marks the layer".into(),
                kind: None,
                title: None,
                work_id: None,
                tags: vec![],
                ..Default::default()
            },
        )
        .unwrap();

        let hits = find(&conn, &profile_id, "graphite").unwrap();
        let note = hits
            .iter()
            .find(|hit| hit.kind == Kind::Note)
            .expect("a note on no work has the notes screen to open on");

        assert_eq!(note.work_id, None);
        assert_eq!(note.entity_id, loose.id);
    }

    #[test]
    fn a_comment_is_found_by_its_words_and_by_who_wrote_it() {
        let (conn, profile_id) = fixtures::workspace();
        let kept = crate::comment::create_minted(
            &conn,
            &profile_id,
            crate::comment::NewComment {
                channel: "main".into(),
                body: "the bridge gave me chills".into(),
                author: Some("harbourwatcher".into()),
                ..Default::default()
            },
            crate::minted::Minted::fresh(),
        )
        .unwrap();

        for query in ["chills", "harbourwatcher"] {
            let hits = find(&conn, &profile_id, query).unwrap();
            let hit = hits
                .iter()
                .find(|hit| hit.kind == Kind::Comment)
                .unwrap_or_else(|| panic!("`{query}` should find the comment"));
            assert_eq!(hit.entity_id, kept.id);
            assert_eq!(
                hit.about,
                About::Comment {
                    channel: "main".into(),
                    author: Some("harbourwatcher".into()),
                }
            );
        }
    }

    #[test]
    fn a_chat_message_is_found_and_carries_its_work() {
        let (conn, profile_id) = fixtures::workspace();
        let work = song(&conn, &profile_id, "Harbour lights");
        let chat = assistant::create(
            &conn,
            &profile_id,
            NewChat {
                work_id: Some(work.clone()),
                title: None,
                ..Default::default()
            },
        )
        .unwrap();
        assistant::append(
            &conn,
            &chat.id,
            "user",
            "what rhymes with harbour",
            serde_json::Map::new(),
        )
        .unwrap();

        let hits = find(&conn, &profile_id, "rhymes").unwrap();
        let message = hits.iter().find(|hit| hit.kind == Kind::Message).unwrap();

        assert_eq!(message.work_id.as_deref(), Some(work.as_str()));
        assert_eq!(message.work_title, "Harbour lights");
    }

    #[test]
    fn nothing_is_searched_for_when_the_query_is_blank() {
        let (conn, profile_id) = fixtures::workspace();
        song(&conn, &profile_id, "Harbour lights");

        assert!(find(&conn, &profile_id, "").unwrap().is_empty());
        assert!(find(&conn, &profile_id, "   ").unwrap().is_empty());
        // Punctuation alone holds no words either.
        assert!(find(&conn, &profile_id, " -- ").unwrap().is_empty());
    }

    #[test]
    fn the_search_stays_inside_its_profile() {
        let (conn, profile_id) = fixtures::workspace();
        conn.execute(
            "INSERT INTO profile (id, key, name, config, is_active, is_builtin, created_at, updated_at)
             SELECT 'other', 'other', 'Other', config, 0, 0, created_at, updated_at FROM profile LIMIT 1",
            [],
        )
        .unwrap();
        song(&conn, &profile_id, "Harbour lights");
        song(&conn, "other", "Harbour bells");

        let hits = find(&conn, &profile_id, "harbour").unwrap();

        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].title, "Harbour lights");
    }

    #[test]
    fn each_kind_is_capped_so_one_kind_cannot_bury_the_rest() {
        let (conn, profile_id) = fixtures::workspace();
        for index in 0..PER_KIND + 4 {
            song(&conn, &profile_id, &format!("Harbour {index}"));
        }

        let hits = find(&conn, &profile_id, "harbour").unwrap();

        assert_eq!(hits.len(), PER_KIND);
    }

    // The catalogue's question, and the whole point of the release: a work is
    // found by a word inside its lyric, with nothing of the sort in its title.
    #[test]
    fn a_work_is_listed_for_a_word_only_its_body_holds() {
        let (conn, profile_id) = fixtures::workspace();
        let kitchen = song(&conn, &profile_id, "Кухня");
        let harbour = song(&conn, &profile_id, "Гавань огней");
        let conn = conn;
        version::create(
            &conn,
            &kitchen,
            NewVersion {
                role: "lyrics".into(),
                body: "Тихо гудит в холодильнике свет".into(),
                label: None,
                meta: None,
                make_current: true,
                parent_version_id: None,
                trial_id: None,
            },
        )
        .unwrap();

        let found = works_matching(&conn, &profile_id, "холодильник").unwrap();

        assert_eq!(found, vec![kitchen]);
        assert!(!found.contains(&harbour));
    }

    // One row per work, however many lines inside it matched: a catalogue that
    // listed a song four times because four verses mention the sea would be
    // worse than one that could not search at all.
    #[test]
    fn a_work_is_listed_once_however_often_it_matches() {
        let (conn, profile_id) = fixtures::workspace();
        let work = song(&conn, &profile_id, "Sea songs");
        let conn = conn;
        for index in 0..3 {
            version::create(
                &conn,
                &work,
                NewVersion {
                    role: "lyrics".into(),
                    body: format!("the sea again, take {index}"),
                    label: None,
                    meta: None,
                    make_current: false,
                    parent_version_id: None,
                    trial_id: None,
                },
            )
            .unwrap();
        }

        let found = works_matching(&conn, &profile_id, "sea").unwrap();

        assert_eq!(found, vec![work]);
    }

    // Unlike the palette, the catalogue is a list to read down: capping it at
    // six would quietly hide the rest of the answer.
    #[test]
    fn the_catalogue_answer_is_not_capped() {
        let (conn, profile_id) = fixtures::workspace();
        for index in 0..PER_KIND + 4 {
            song(&conn, &profile_id, &format!("Harbour {index}"));
        }

        let found = works_matching(&conn, &profile_id, "harbour").unwrap();

        assert_eq!(found.len(), PER_KIND + 4);
    }

    #[test]
    fn the_catalogue_answer_stays_inside_its_profile() {
        let (conn, profile_id) = fixtures::workspace();
        conn.execute(
            "INSERT INTO profile (id, key, name, config, is_active, is_builtin, created_at, updated_at)
             SELECT 'other', 'other', 'Other', config, 0, 0, created_at, updated_at FROM profile LIMIT 1",
            [],
        )
        .unwrap();
        let mine = song(&conn, &profile_id, "Harbour lights");
        song(&conn, "other", "Harbour bells");

        assert_eq!(
            works_matching(&conn, &profile_id, "harbour").unwrap(),
            vec![mine]
        );
    }
}
