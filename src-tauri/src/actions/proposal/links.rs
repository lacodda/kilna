//! The links of a proposal of words, answered one by one (v1.39, ADR 0208).
//!
//! A proposal is answered once, whole or in part. Links are read one at a time -
//! this image is in that song, the line says so - and each is a yes or a no of
//! its own, so what was said of each stands on the message until all have been
//! answered. Then the proposal is answered as any other is.

use std::collections::BTreeMap;

use rusqlite::Connection;
use serde_json::{Map, Value};

use super::{Outcome, stored_proposal};
use crate::assistant::apply::DISMISSED;
use crate::assistant::{self, proposal::Proposal};
use crate::error::{Error, Result};
use crate::register::proposal::{WordsPackage, item, keep, link_item};

/// Where a message keeps what was said of each link, by its item key: the entry
/// it was linked to, or nothing for one that was turned down.
pub const LINKS: &str = "links";

type Said = BTreeMap<String, Option<String>>;

fn said_of(meta: &Map<String, Value>) -> Said {
    meta.get(LINKS)
        .and_then(|links| serde_json::from_value(links.clone()).ok())
        .unwrap_or_default()
}

/// Every link of a package, by its item key.
fn all(package: &WordsPackage) -> impl Iterator<Item = String> + '_ {
    package
        .words
        .iter()
        .enumerate()
        .flat_map(|(index, word)| (0..word.works.len()).map(move |work| link_item(index, work)))
}

/// What is left to keep of a package some links of which were answered, as the
/// items an apply takes: a word whole when nothing was said of it, the links left
/// of one there was. None when nothing was said at all.
pub(super) fn left(meta: &Map<String, Value>, package: &WordsPackage) -> Option<Vec<String>> {
    let said = said_of(meta);
    if said.is_empty() {
        return None;
    }
    let mut items = Vec::new();
    for (index, word) in package.words.iter().enumerate() {
        let links: Vec<String> = (0..word.works.len())
            .map(|work| link_item(index, work))
            .collect();
        if links.iter().any(|link| said.contains_key(link)) {
            items.extend(links.into_iter().filter(|link| !said.contains_key(link)));
        } else {
            items.push(item(index));
        }
    }
    Some(items)
}

/// The proposal's outcome when some of its links were kept one by one and there
/// is nothing more to ask; none when all of them were turned down.
pub(crate) fn kept(message_id: &str, meta: &Map<String, Value>) -> Option<Outcome> {
    let linked: Vec<(String, String)> = said_of(meta)
        .into_iter()
        .filter_map(|(item, term)| Some((item, term?)))
        .collect();
    if linked.is_empty() {
        return None;
    }
    let mut outcome = Outcome {
        message_id: message_id.to_owned(),
        at: crate::time::now(),
        ..Outcome::default()
    };
    let mut chosen = Vec::new();
    for (item, term) in linked {
        chosen.push(item);
        if !outcome.terms.contains(&term) {
            outcome.terms.push(term);
        }
    }
    outcome.chosen = Some(chosen);
    Some(outcome)
}

/// Say yes or no to one link, `item` being its key. The last one answered
/// answers the proposal: kept when any was, turned down when none was.
pub fn answer_link(conn: &Connection, message_id: &str, item: &str, yes: bool) -> Result<()> {
    crate::db::unit::named(conn, "keepLink", |conn| {
        let message = assistant::message(conn, message_id)?
            .ok_or_else(|| Error::not_found("message", message_id))?;
        let mut meta = message.meta;
        if meta.contains_key("applied") {
            return Err(Error::refused("proposal.alreadyApplied"));
        }
        if meta.contains_key(DISMISSED) {
            return Err(Error::refused("proposal.dismissed"));
        }
        let Proposal::Words { package } = stored_proposal(&meta)? else {
            return Err(Error::refused("proposal.nothing"));
        };
        let links: Vec<String> = all(&package).collect();
        let mut said = said_of(&meta);
        // Twice is not a failure: two windows can show the same row.
        if said.contains_key(item) {
            return Ok(());
        }
        if !links.iter().any(|link| link == item) {
            return Err(Error::not_found("link", item));
        }
        let term = if yes {
            let items = [item.to_owned()];
            let problems = crate::register::proposal::check(conn, &package, Some(&items))?;
            if !problems.is_empty() {
                let problems: Vec<Value> = problems.into_iter().map(Value::from).collect();
                return Err(Error::refused("proposal.invalid").param("problems", problems));
            }
            keep(conn, package, Some(&items))?.terms.into_iter().next()
        } else {
            None
        };
        said.insert(item.to_owned(), term);
        let answered = links.iter().all(|link| said.contains_key(link));
        meta.insert(LINKS.into(), serde_json::to_value(said)?);
        if answered {
            match kept(message_id, &meta) {
                Some(outcome) => meta.insert("applied".into(), serde_json::to_value(outcome)?),
                None => meta.insert(DISMISSED.into(), crate::time::now().into()),
            };
        }
        assistant::set_meta(conn, message_id, &meta)
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::super::tests::{chat_on, propose, workspace};
    use super::super::{Overrides, apply};
    use super::*;
    use crate::fixtures;
    use crate::register::{self, uses};

    /// A song read against two others: an image the register has, in this song
    /// and in the first, and one it does not have yet, in the second.
    fn proposed() -> (Connection, String, String, [String; 3]) {
        let (conn, profile_id, song) = workspace();
        let one = fixtures::song(&conn, &profile_id, "Ice drift").id;
        let two = fixtures::song(&conn, &profile_id, "Salt").id;
        let known = crate::actions::register::create(
            &conn,
            register::NewTerm {
                word: "gone for good".into(),
                kind: Some(register::TermKind::Image),
                note: Some("the author's own note".into()),
                ..register::NewTerm::default()
            },
        )
        .unwrap()
        .id;
        let named = |id: &str| json!({ "id": id, "title": "a song" });
        let package = serde_json::from_value(json!({ "words": [
            { "word": "gone for good", "known": true, "works": [named(&song), named(&one)] },
            { "word": "a letter unanswered", "kind": "image", "strictness": "limit",
              "works": [named(&two)] },
        ]}))
        .unwrap();
        let chat = chat_on(&conn, &profile_id, Some(&song));
        let message = propose(&conn, &chat, "Two images.", Proposal::Words { package });
        (conn, message, known, [song, one, two])
    }

    fn named_for(conn: &Connection, term: &str) -> Vec<String> {
        let mut works: Vec<String> = uses(conn, term)
            .unwrap()
            .into_iter()
            .filter(|one| one.named)
            .map(|one| one.work_id)
            .collect();
        works.sort();
        works
    }

    fn meta(conn: &Connection, message: &str) -> Map<String, Value> {
        assistant::message(conn, message).unwrap().unwrap().meta
    }

    #[test]
    fn a_link_is_kept_by_itself_and_the_rest_goes_on_waiting() {
        let (conn, message, known, [_, one, _]) = proposed();
        answer_link(&conn, &message, "word:0:work:1", true).unwrap();
        assert_eq!(named_for(&conn, &known), [one]);
        assert!(assistant::apply::is_pending(
            &assistant::message(&conn, &message).unwrap().unwrap()
        ));
        // Said twice, it is said once.
        answer_link(&conn, &message, "word:0:work:1", false).unwrap();
        assert_eq!(meta(&conn, &message)[LINKS]["word:0:work:1"], json!(known));
        assert_eq!(
            answer_link(&conn, &message, "word:0:work:9", true)
                .unwrap_err()
                .to_string(),
            Error::not_found("link", "word:0:work:9").to_string()
        );
    }

    #[test]
    fn keeping_the_rest_leaves_out_what_was_turned_down() {
        let (conn, message, known, [song, _, two]) = proposed();
        answer_link(&conn, &message, "word:0:work:1", false).unwrap();
        let outcome = apply(&conn, &message, Overrides::default()).unwrap();
        assert_eq!(named_for(&conn, &known), [song]);
        assert_eq!(outcome.terms.len(), 2);
        assert_eq!(named_for(&conn, &outcome.terms[1]), [two]);
    }

    #[test]
    fn the_last_answer_answers_the_proposal() {
        let (conn, message, known, _) = proposed();
        answer_link(&conn, &message, "word:0:work:0", false).unwrap();
        answer_link(&conn, &message, "word:0:work:1", false).unwrap();
        answer_link(&conn, &message, "word:1:work:0", true).unwrap();
        let after = meta(&conn, &message);
        assert_eq!(after["applied"]["chosen"], json!(["word:1:work:0"]));
        assert!(!after.contains_key(DISMISSED));
        assert!(named_for(&conn, &known).is_empty());

        let (conn, message, ..) = proposed();
        for item in ["word:0:work:0", "word:0:work:1", "word:1:work:0"] {
            answer_link(&conn, &message, item, false).unwrap();
        }
        let after = meta(&conn, &message);
        assert!(after.contains_key(DISMISSED) && !after.contains_key("applied"));
    }

    #[test]
    fn turning_the_rest_down_keeps_what_was_linked() {
        let (conn, message, known, _) = proposed();
        answer_link(&conn, &message, "word:0:work:0", true).unwrap();
        assistant::apply::dismiss(&conn, &message).unwrap();
        let after = meta(&conn, &message);
        assert_eq!(after["applied"]["terms"], json!([known]));
        assert!(!after.contains_key(DISMISSED));
    }

    #[test]
    fn a_link_leaves_the_entry_as_the_author_wrote_it() {
        let (conn, message, known, _) = proposed();
        answer_link(&conn, &message, "word:0:work:0", true).unwrap();
        let term = register::get(&conn, &known).unwrap().unwrap();
        assert_eq!(term.note.as_deref(), Some("the author's own note"));
    }
}
