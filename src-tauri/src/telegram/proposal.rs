//! A proposal on the phone: read in a few lines, accepted or turned down, and
//! either taken back (ADR 0304).
//!
//! It is the window's own proposal, answered by the window's own actions. The
//! phone shows a piece of what changes and never the whole text, and takes no
//! answer there is no way back from.

use kilna_bot::desk::Card;
use kilna_bot::words::Word;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use super::reply::{self, Drafts};
use super::words::{Says, lines};
use crate::actions::proposal::{self, Outcome, Overrides, Part, ProposalReview};
use crate::error::{Error, Result};
use crate::{assistant, undo};

/// The words of the buttons, as they are kept with the message.
pub const ACCEPT: &str = "accept";
pub const REJECT: &str = "reject";
pub const UNDO: &str = "undo";

/// How many of its parts are shown, and how much of each side of one.
const PARTS: usize = 3;
const SIDE: usize = 160;

/// How a proposal was answered from the phone: what taking it back needs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "how", rename_all = "camelCase")]
pub enum Answered {
    /// The operation the acceptance is taken back by.
    Accepted {
        operation: String,
    },
    Rejected,
}

/// A proposal under `title`, or none when it was answered meanwhile.
pub fn card(
    conn: &Connection,
    message_id: &str,
    title: &str,
    says: &Says<'_>,
    space: Option<&str>,
) -> Result<Option<Card>> {
    if !waits(conn, message_id)? {
        return Ok(None);
    }
    if let Some(drafts) = Drafts::of(conn, message_id)? {
        return Ok(is_open(&drafts).then(|| reply::card(&drafts, 0, None, says, space)));
    }
    let review = proposal::review(conn, message_id, says.speech())?;
    Ok(Some(offered(
        Card::titled(title, told(&review, says, space)),
        &review,
        says,
    )))
}

/// A draft of an answer to a comment that was answered meanwhile is no news.
fn is_open(drafts: &Drafts) -> bool {
    drafts.comment.state == crate::comment::OPEN
}

/// The card of a proposal turned down and taken up again: asked as it was.
fn again(conn: &Connection, message_id: &str, card: Card, says: &Says<'_>) -> Result<Card> {
    let review = proposal::review(conn, message_id, says.speech())?;
    Ok(offered(card, &review, says))
}

/// The card with what can be answered under it, and nothing else.
fn offered(card: Card, review: &ProposalReview, says: &Says<'_>) -> Card {
    let mut card = Card { note: None, ..card }.done();
    // Of several ways to say a thing one is to be chosen, and that takes
    // reading them whole.
    if review.problems.is_empty() && !review.one_of {
        card = card.button(says.bot.say(Word::Accept), ACCEPT);
    } else {
        card = card.noted(says.bot.say(Word::OnlyAtTheDesk));
    }
    card.button(says.bot.say(Word::Reject), REJECT)
        .later(says.bot)
}

/// What a proposal changes, short enough for a message.
fn told(review: &ProposalReview, says: &Says<'_>, space: Option<&str>) -> String {
    let mut parts: Vec<String> = review
        .parts
        .iter()
        .take(PARTS)
        .map(|part| self::part(part, says))
        .collect();
    if review.parts.len() > PARTS {
        let more = review.parts.len() - PARTS;
        parts.push(says.bot.count(Word::AndMore, more, &[]));
    }
    let head = lines([
        review.about.as_deref(),
        space,
        review.why.as_deref().map(short).as_deref(),
    ]);
    let mut said = vec![head, review.plain.clone()];
    said.extend(parts);
    said.retain(|one| !one.is_empty());
    said.join("\n\n")
}

/// One thing that changes: what it is, and the place where the two sides part.
fn part(part: &Part, says: &Says<'_>) -> String {
    let (was, now) = apart(
        part.was.as_deref().unwrap_or_default(),
        part.now.as_deref().unwrap_or_default(),
    );
    let side = |word, text: &str| {
        (!text.is_empty()).then(|| says.bot.say_with(word, &[("text", &short(text))]))
    };
    // What was not there before is shown as it is: "becomes" says there was
    // something.
    let now = if was.is_empty() {
        (!now.is_empty()).then(|| short(now))
    } else {
        side(Word::Becomes, now)
    };
    let inside: Vec<&str> = part
        .parts
        .iter()
        .take(PARTS)
        .map(|one| one.label.as_str())
        .collect();
    lines([
        Some(&part.label),
        side(Word::Was, was).as_deref(),
        now.as_deref(),
        Some(&short(&inside.join(", "))),
    ])
}

/// The two texts from the first line they differ in.
fn apart<'a>(was: &'a str, now: &'a str) -> (&'a str, &'a str) {
    let same: usize = was
        .split_inclusive('\n')
        .zip(now.split_inclusive('\n'))
        .take_while(|(was, now)| was == now)
        .map(|(was, _)| was.len())
        .sum();
    (was[same..].trim(), now[same..].trim())
}

/// A text in one line, cut where it gets long.
fn short(text: &str) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match line.char_indices().nth(SIDE) {
        Some((end, _)) => format!("{}…", line[..end].trim_end()),
        None => line,
    }
}

/// Whether a proposal still is anything to be told of.
pub fn stands(conn: &Connection, message_id: &str) -> Result<bool> {
    Ok(waits(conn, message_id)?
        && Drafts::of(conn, message_id)?.is_none_or(|drafts| is_open(&drafts)))
}

/// Whether a proposal still waits for an answer.
pub fn waits(conn: &Connection, message_id: &str) -> Result<bool> {
    Ok(assistant::message(conn, message_id)?
        .is_some_and(|message| assistant::apply::is_pending(&message)))
}

/// Keep a proposal whole, when it can be taken back; of the ways to answer a
/// comment, the one that was read.
pub fn accept(conn: &Connection, message_id: &str, variant: usize) -> Result<(Outcome, String)> {
    let chosen = Overrides {
        reply: Drafts::of(conn, message_id)?.map(|drafts| drafts.text(variant).to_owned()),
        ..Overrides::default()
    };
    crate::db::unit::named(conn, "keepProposal", |conn| {
        revocably(conn, |conn| proposal::apply(conn, message_id, chosen))
    })
}

/// Do a thing there is a way back from, in a gesture under way: the operation
/// it is taken back by comes with what it made. One there is none from ends
/// the gesture, and is not done at all.
pub fn revocably<T>(
    conn: &Connection,
    keep: impl FnOnce(&Connection) -> Result<T>,
) -> Result<(T, String)> {
    let made = keep(conn)?;
    let back = undo::aside::way_back(conn)?.ok_or_else(|| Error::refused("telegram.noWayBack"))?;
    Ok((made, back))
}

/// What came of a press under a proposal.
pub struct Answer {
    pub card: Card,
    pub answered: Option<Answered>,
    /// What an acceptance made.
    pub kept: Option<Outcome>,
    /// Whether folders of files moved with it, as they may on an undo.
    pub moved: bool,
}

/// Which proposal is answered, and how it was so far.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asked {
    pub space: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answered: Option<Answered>,
    /// Of several ways to answer a comment, the one that is shown.
    #[serde(default, skip_serializing_if = "is_first")]
    pub variant: usize,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde hands it by reference.
fn is_first(variant: &usize) -> bool {
    *variant == 0
}

/// Answer a proposal, or take the answer back. A press that comes too late, or
/// comes twice, changes nothing and leaves the message saying how things are.
pub fn press(
    conn: &Connection,
    card: &Card,
    asked: &Asked,
    key: &str,
    says: &Says<'_>,
) -> Result<Answer> {
    let message_id = asked.message.as_str();
    let bare = |word| card.clone().done().noted(says.bot.say(word));
    let undo = |card: Card| card.button(says.bot.say(Word::Undo), UNDO);
    let plain = |card, answered| Answer {
        card,
        answered,
        kept: None,
        moved: false,
    };
    match (key, asked.answered.clone()) {
        (ACCEPT | REJECT, None) if !waits(conn, message_id)? => {
            Ok(plain(bare(Word::AnsweredAtTheDesk), None))
        }
        (ACCEPT, None) => {
            let (kept, operation) = accept(conn, message_id, asked.variant)?;
            Ok(Answer {
                card: undo(bare(Word::Accepted)),
                answered: Some(Answered::Accepted { operation }),
                kept: Some(kept),
                moved: false,
            })
        }
        (REJECT, None) => {
            assistant::apply::dismiss(conn, message_id)?;
            Ok(plain(undo(bare(Word::Rejected)), Some(Answered::Rejected)))
        }
        (UNDO, Some(Answered::Accepted { operation })) => {
            crate::actions::trash::undo_change(conn, &operation)?;
            Ok(Answer {
                moved: crate::asset::home::follow_all_quietly(conn),
                ..plain(bare(Word::TakenBack), None)
            })
        }
        (UNDO, Some(Answered::Rejected)) => {
            assistant::apply::take_up_again(conn, message_id)?;
            Ok(plain(again(conn, message_id, card.clone(), says)?, None))
        }
        _ => Err(Error::refused("undo.stale")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::proposal::tests::{chat_on, package, propose, workspace};
    use crate::assistant::proposal::Proposal;

    fn version() -> Proposal {
        Proposal::Version {
            role: "lyrics".into(),
            label: None,
            from: None,
        }
    }

    fn labels(card: &Card) -> Vec<&str> {
        card.buttons.iter().map(|one| one.label.as_str()).collect()
    }

    fn versions(conn: &Connection) -> i64 {
        conn.query_row("SELECT count(*) FROM work_version", [], |row| row.get(0))
            .unwrap()
    }

    #[test]
    fn a_proposal_is_read_in_a_few_lines_and_never_whole() {
        let (conn, profile, work) = workspace();
        let chat = chat_on(&conn, &profile, Some(&work));
        let text = format!("The light is out\n{}", "and the ferry goes on ".repeat(100));
        let message = propose(&conn, &chat, &text, version());
        let says = Says::of("en");
        let card = card(
            &conn,
            &message,
            "A version was proposed",
            &says,
            Some("Harbour"),
        )
        .unwrap()
        .unwrap();
        assert_eq!(labels(&card), ["Accept", "Reject", "In an hour"]);
        assert!(card.text.contains("Harbour"), "{}", card.text);
        assert!(card.text.contains("The light is out"), "{}", card.text);
        assert!(card.text.len() < 900, "{}", card.text);
    }

    #[test]
    fn the_two_sides_are_shown_from_where_they_part() {
        let was = "One\nTwo\nThree\n";
        let now = "One\nTwo, again\nThree\n";
        assert_eq!(apart(was, now), ("Two\nThree", "Two, again\nThree"));
        assert_eq!(apart("", "New"), ("", "New"));
        assert_eq!(apart("One\n", "One\nTwo"), ("", "Two"));
        let says = Says::of("en");
        let told = |was: &str, now: &str| {
            part(
                &Part {
                    label: "Chorus".into(),
                    was: Some(was.into()),
                    now: Some(now.into()),
                    ..Part::default()
                },
                &says,
            )
        };
        assert_eq!(
            told(was, now),
            "Chorus\nwas: Two Three\nbecomes: Two, again Three"
        );
        assert_eq!(told("", "New"), "Chorus\nNew");
    }

    #[test]
    fn an_acceptance_is_taken_back_whole() {
        let (conn, profile, work) = workspace();
        let chat = chat_on(&conn, &profile, Some(&work));
        let before = versions(&conn);
        let message = propose(&conn, &chat, "a package", package());
        let (_, back) = accept(&conn, &message, 0).unwrap();
        assert!(versions(&conn) > before);
        assert!(!waits(&conn, &message).unwrap());
        assert!(accept(&conn, &message, 0).is_err(), "once");
        undo::aside::undo(&conn, &back).unwrap();
        assert_eq!(versions(&conn), before);
    }

    /// Nothing an assistant proposes today is of this kind. The day something
    /// is, one press on a phone does not do it.
    #[test]
    fn what_there_is_no_way_back_from_is_not_done() {
        let (conn, profile, work) = workspace();
        let chat = chat_on(&conn, &profile, Some(&work));
        let before = versions(&conn);
        let message = propose(&conn, &chat, "The light is out", version());
        let done = crate::db::unit::named(&conn, "keepProposal", |conn| {
            revocably(conn, |conn| {
                proposal::apply(conn, &message, Overrides::default())?;
                assert!(versions(conn) > before);
                let made_up = crate::operation::Intent::new("made.up").in_profile(&profile);
                crate::operation::record(conn, made_up)
            })
        });
        assert_eq!(
            done.unwrap_err().refusal().map(|refusal| refusal.code),
            Some("telegram.noWayBack")
        );
        assert_eq!(versions(&conn), before);
        assert!(
            waits(&conn, &message).unwrap(),
            "it can be kept at the desk"
        );
    }
}
