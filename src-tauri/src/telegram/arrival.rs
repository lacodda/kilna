//! What was sent from the phone, kept as a note (ADR 0305).

use std::path::Path;

use kilna_bot::api::FileKind;
use kilna_bot::desk::{Arrival, Card};
use kilna_bot::words::Word;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use super::feed::About;
use super::proposal::{UNDO, revocably};
use super::words::{Says, lines};
use crate::actions;
use crate::actions::note::{Enclosed, TakenIn};
use crate::error::{Error, Result};
use crate::note::{Note, Promotion};
use crate::trash::Entity;

/// The words of the buttons, as they are kept with the message.
pub const MAKE: &str = "make";
pub const MOVE: &str = "move";
pub const LEAVE: &str = "leave";
/// Before the id of the space a note is to go to.
pub const TO: &str = "to:";

/// The longest title a work is given by the first line of a note, in
/// characters: the window's own (`titleOf`).
const TITLE: usize = 80;

/// A space to keep things in, by its id and by the name it is told with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub id: String,
    pub name: String,
}

/// Something sent from the phone, and what became of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    /// The space it is in.
    pub space: String,
    pub note: String,
    /// The space it was moved from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// The operation the work it became is taken back by.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work: Option<String>,
    /// It was a picture: it is told of as a file.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_picture: bool,
    /// Nobody wrote a word of it: there is nothing to call a work by.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_wordless: bool,
}

/// The note a thing sent becomes: made of its key, so it is the same note when
/// the thing is given again. Pictures sent together are one thing.
pub fn note_id(arrival: &Arrival) -> String {
    let key = arrival.album.as_deref().unwrap_or(&arrival.key);
    uuid::Uuid::new_v5(
        &uuid::Uuid::NAMESPACE_OID,
        format!("telegram:{key}").as_bytes(),
    )
    .to_string()
}

/// Keep what was sent, and say where it is; nothing when it joined what was
/// said of already.
pub fn take_in(
    conn: &Connection,
    media: &Path,
    arrival: &Arrival,
    says: &Says<'_>,
    space: &Place,
    others: &[Place],
) -> Result<Option<Card>> {
    let voice = arrival.file.as_ref().and_then(|file| match file.kind {
        FileKind::Voice { seconds } => Some(seconds),
        _ => None,
    });
    let unheard = voice.map(|seconds| {
        let length = format!("{}:{:02}", seconds / 60, seconds % 60);
        says.bot.say_with(Word::VoiceNote, &[("length", &length)])
    });
    let text: Vec<&str> = [arrival.text.as_deref(), unheard.as_deref()]
        .into_iter()
        .flatten()
        .collect();
    let recording = says.bot.say(Word::Recording);
    let enclosed = arrival.file.as_ref().map(|file| Enclosed {
        name: &file.name,
        bytes: &file.bytes,
        label: voice.map(|_| recording.as_str()),
    });
    let note = note_id(arrival);
    match actions::note::take_in(conn, media, &note, &text.join("\n\n"), enclosed)? {
        TakenIn::Joined | TakenIn::Trashed => return Ok(None),
        TakenIn::Note => {}
    }
    let kept = Kept {
        space: space.id.clone(),
        note,
        from: None,
        work: None,
        is_picture: arrival
            .file
            .as_ref()
            .is_some_and(|file| file.kind == FileKind::Picture),
        is_wordless: arrival
            .text
            .as_deref()
            .is_none_or(|text| text.trim().is_empty()),
    };
    let there = there(&kept, &space.name, says);
    let unheard = voice.map(|_| says.bot.say(Word::KeptUnheard));
    // It is kept as a note whatever it is: nothing here guesses at questions.
    // Whoever wrote one is told where they are asked.
    let questions = arrival
        .text
        .as_deref()
        .is_some_and(|text| text.trim_end().ends_with('?'))
        .then(|| says.bot.say(Word::QuestionsBelow));
    let card = Card::text(lines([
        Some(&there),
        unheard.as_deref(),
        questions.as_deref(),
    ]))
    .about(About::Arrival(kept.clone()).value());
    Ok(Some(if kept.is_picture && !others.is_empty() {
        where_to(&card, &others[..1], others.len() > 1, Word::MoveIt, says)
    } else {
        offered(conn, card, &kept, !others.is_empty(), says)?
    }))
}

/// Where it is, in a line.
fn there(kept: &Kept, space: &str, says: &Says<'_>) -> String {
    let word = match (&kept.from, kept.is_picture) {
        (None, false) => Word::KeptIn,
        (None, true) => Word::PictureIn,
        (Some(_), false) => Word::MovedTo,
        (Some(_), true) => Word::FileMovedTo,
    };
    says.bot.say_with(word, &[("space", space)])
}

/// The card with what can be done with a note under it. `has_others`: whether
/// there is another space to move it to.
fn offered(
    conn: &Connection,
    card: Card,
    kept: &Kept,
    has_others: bool,
    says: &Says<'_>,
) -> Result<Card> {
    let mut card = Card { note: None, ..card }.done();
    if becomes(conn, kept)?.is_some() {
        card = card.button(says.bot.say(Word::MakeWork), MAKE);
    }
    if has_others && kept.from.is_none() {
        card = card.button(says.bot.say(Word::ToAnotherSpace), MOVE);
    }
    Ok(card.button(says.bot.say(Word::Undo), UNDO))
}

/// How it reads now: where it is, and what can be done with it.
pub fn card(
    conn: &Connection,
    kept: &Kept,
    space: &str,
    has_others: bool,
    says: &Says<'_>,
) -> Result<Card> {
    let card = Card::text(there(kept, space, says)).about(About::Arrival(kept.clone()).value());
    offered(conn, card, kept, has_others, says)
}

/// The same card, asking which space it is for. `has_more`: there are others
/// than those `shown`.
pub fn where_to(card: &Card, shown: &[Place], has_more: bool, asks: Word, says: &Says<'_>) -> Card {
    let mut card = card
        .clone()
        .done()
        .noted(says.bot.say(asks))
        .button(says.bot.say(Word::LeaveIt), LEAVE);
    for space in shown {
        card = card.button(space.name.clone(), format!("{TO}{}", space.id));
    }
    if has_more {
        card = card.button(says.bot.say(Word::OtherSpace), MOVE);
    }
    card
}

/// What work a note could become: the craft's first kind, as the window
/// offers it, by the note's own title. None when there is nothing to call it
/// by, or it is about a work already.
fn becomes(conn: &Connection, kept: &Kept) -> Result<Option<Promotion>> {
    let Some(note) = crate::note::get(conn, &kept.note)?
        .filter(|note| note.work_id.is_none() && !kept.is_wordless)
    else {
        return Ok(None);
    };
    let profile = crate::profile::config_for(conn, &note.profile_id)?;
    Ok(profile
        .work_kinds
        .first()
        .zip(title_of(&note))
        .map(|(kind, title)| Promotion {
            kind: kind.key.clone(),
            title,
        }))
}

/// What a note is called: its title, or the first line that says anything, as
/// the window calls it.
fn title_of(note: &Note) -> Option<String> {
    let named = note.title.as_deref().map(str::trim).unwrap_or_default();
    if !named.is_empty() {
        return Some(named.to_owned());
    }
    note.body
        .lines()
        .filter(|line| !line.trim_start().starts_with("!["))
        .map(|line| {
            line.trim_start_matches(|c: char| c.is_whitespace() || "#>*+-".contains(c))
                .trim_end()
        })
        .find(|line| !line.is_empty())
        .map(|line| match line.char_indices().nth(TITLE) {
            Some(_) => {
                let cut: String = line.chars().take(TITLE - 1).collect();
                format!("{cut}…")
            }
            None => line.to_owned(),
        })
}

/// Make a work of the note, by the window's own action: what the message says
/// then.
pub fn make_work(conn: &Connection, kept: Kept, space: &str, says: &Says<'_>) -> Result<Card> {
    let work = becomes(conn, &kept)?.ok_or_else(|| Error::refused("note.promoteNeedsTitle"))?;
    let title = work.title.clone();
    let (_, operation) = crate::db::unit::named(conn, "promoteNote", |conn| {
        revocably(conn, |conn| actions::note::promote(conn, &kept.note, work))
    })?;
    let told = says
        .bot
        .say_with(Word::BecameWork, &[("space", space), ("title", &title)]);
    let kept = Kept {
        work: Some(operation),
        ..kept
    };
    Ok(Card::text(told)
        .button(says.bot.say(Word::Undo), UNDO)
        .about(About::Arrival(kept).value()))
}

/// Take it back: the note goes to the trash, with whatever became of it since.
pub fn undo(conn: &Connection, note: &str, says: &Says<'_>, space: &str) -> Result<Card> {
    if crate::note::get(conn, note)?.is_some() {
        actions::trash::discard(conn, Entity::Note, note)?;
    }
    let told = says.bot.say_with(Word::IntoTrash, &[("space", space)]);
    Ok(Card::text(told))
}

#[cfg(test)]
mod tests {
    use super::*;
    use kilna_bot::desk::Brought;

    fn here() -> Place {
        Place {
            id: "here".into(),
            name: "Harbour".into(),
        }
    }

    /// A space on the disk, for the files.
    fn space() -> (tempfile::TempDir, Connection) {
        let (conn, _, dir) = crate::fixtures::workspace_on_disk();
        (dir, conn)
    }

    fn sent(key: &str, text: Option<&str>) -> Arrival {
        Arrival {
            key: key.into(),
            album: None,
            text: text.map(str::to_owned),
            file: None,
        }
    }

    fn picture(key: &str, text: Option<&str>) -> Arrival {
        Arrival {
            album: Some("album".into()),
            file: Some(Brought {
                name: format!("picture-{key}.jpg"),
                kind: FileKind::Picture,
                bytes: format!("the picture {key}").into_bytes(),
            }),
            ..sent(key, text)
        }
    }

    fn keep(conn: &Connection, arrival: &Arrival) -> Option<Card> {
        let media = crate::state::media_dir_of(conn).unwrap();
        take_in(conn, &media, arrival, &Says::of("en"), &here(), &[]).unwrap()
    }

    fn bodies(conn: &Connection) -> Vec<String> {
        conn.prepare("SELECT body FROM note WHERE kind = 'note' ORDER BY created_at, rowid")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    }

    #[test]
    fn a_text_is_a_note_once_and_goes_to_the_trash_on_undo() {
        let (_dir, conn) = space();
        let before = bodies(&conn);
        let arrival = sent("7:41:12", Some("Boats leave without lights"));
        let card = keep(&conn, &arrival).unwrap();
        assert_eq!(card.text, "Kept in the notes of “Harbour”.");
        // The bot died before it said so, and is given the message again.
        assert_eq!(keep(&conn, &arrival), Some(card.clone()));
        let after = bodies(&conn);
        assert_eq!(after.len(), before.len() + 1);
        assert_eq!(after.last().unwrap(), "Boats leave without lights");

        let Some(About::Arrival(Kept { note, .. })) = About::read(&card.about) else {
            panic!("{:?}", card.about);
        };
        for _ in 0..2 {
            let back = undo(&conn, &note, &Says::of("en"), "Harbour").unwrap();
            assert_eq!(back.text, "It is in the trash of “Harbour”.");
        }
        assert_eq!(bodies(&conn), before);
        assert_eq!(keep(&conn, &arrival), None, "it was thrown away");
        assert_eq!(bodies(&conn), before);
    }

    #[test]
    fn a_question_is_a_note_too_and_is_told_where_to_ask() {
        let (_dir, conn) = space();
        let card = keep(&conn, &sent("1", Some("How many views?"))).unwrap();
        assert_eq!(bodies(&conn).pop().unwrap(), "How many views?");
        assert!(card.text.contains("two buttons below"), "{}", card.text);
    }

    #[test]
    fn pictures_sent_together_are_one_note() {
        let (_dir, conn) = space();
        let before = bodies(&conn).len();
        let first = picture("1", Some("The pier at night"));
        assert!(keep(&conn, &first).is_some());
        let second = picture("2", None);
        assert_eq!(keep(&conn, &second), None);
        // Given again, neither is kept twice.
        keep(&conn, &first);
        keep(&conn, &second);
        let bodies = bodies(&conn);
        assert_eq!(bodies.len(), before + 1);
        let body = bodies.last().unwrap();
        assert!(
            body.starts_with("The pier at night\n\n![](media/"),
            "{body}"
        );
        let linked = crate::asset::linked_from(body);
        assert_eq!(linked.len(), 2);
        let media = crate::state::media_dir_of(&conn).unwrap();
        for (name, says) in linked.iter().zip(["the picture 1", "the picture 2"]) {
            assert_eq!(std::fs::read_to_string(media.join(name)).unwrap(), says);
        }
    }

    #[test]
    fn a_voice_message_is_a_note_that_says_nobody_wrote_it_down() {
        let (_dir, conn) = space();
        let arrival = Arrival {
            file: Some(Brought {
                name: "voice-3.ogg".into(),
                kind: FileKind::Voice { seconds: 74 },
                bytes: b"OggS".to_vec(),
            }),
            ..sent("3", None)
        };
        let card = keep(&conn, &arrival).unwrap();
        assert!(
            card.text.contains("I do not write speech down"),
            "{}",
            card.text
        );
        let body = bodies(&conn).pop().unwrap();
        assert!(
            body.starts_with("Voice message, 1:14. Not transcribed.\n\n[Recording](media/"),
            "{body}"
        );
        assert!(body.ends_with(".ogg)"), "{body}");
    }

    fn labels(card: &Card) -> Vec<&str> {
        card.buttons.iter().map(|one| one.label.as_str()).collect()
    }

    fn sorted(conn: &Connection, card: &Card) -> Kept {
        let Some(About::Arrival(kept)) = About::read(&card.about) else {
            panic!("{:?}", card.about);
        };
        assert!(crate::note::get(conn, &kept.note).unwrap().is_some());
        kept
    }

    #[test]
    fn a_note_becomes_a_work_and_is_a_note_again() {
        let (_dir, conn) = space();
        let works = || -> i64 {
            conn.query_row("SELECT count(*) FROM work", [], |row| row.get(0))
                .unwrap()
        };
        let before = works();
        let text = "- Boats leave without lights\nand nobody waves";
        let card = keep(&conn, &sent("1", Some(text))).unwrap();
        assert_eq!(labels(&card), ["Make it a work", "Undo"]);
        let kept = sorted(&conn, &card);
        let made = make_work(&conn, kept, "Harbour", &Says::of("en")).unwrap();
        assert_eq!(
            made.text,
            "The note of “Harbour” became the work “Boats leave without lights”."
        );
        assert_eq!(labels(&made), ["Undo"]);
        assert_eq!(works(), before + 1);

        let kept = sorted(&conn, &made);
        let again = make_work(&conn, kept.clone(), "Harbour", &Says::of("en"));
        assert!(again.is_err(), "it is a work already");
        assert_eq!(works(), before + 1);
        actions::trash::undo_change(&conn, kept.work.as_deref().unwrap()).unwrap();
        assert_eq!(works(), before);
        assert_eq!(bodies(&conn).last().unwrap(), text);
    }

    /// A work is called by words, and a recording or a picture has none.
    #[test]
    fn what_has_no_words_is_not_offered_as_a_work() {
        let (_dir, conn) = space();
        assert_eq!(labels(&keep(&conn, &picture("1", None)).unwrap()), ["Undo"]);
        let voice = Arrival {
            file: Some(Brought {
                name: "voice.ogg".into(),
                kind: FileKind::Voice { seconds: 12 },
                bytes: b"waves".to_vec(),
            }),
            ..sent("4", None)
        };
        assert_eq!(labels(&keep(&conn, &voice).unwrap()), ["Undo"]);
        let captioned = picture("2", Some("The pier"));
        let captioned = Arrival {
            album: None,
            ..captioned
        };
        let card = keep(&conn, &captioned).unwrap();
        assert_eq!(card.text, "The picture is in “Harbour”.");
        assert_eq!(labels(&card), ["Make it a work", "Undo"]);
        let long = "word ".repeat(40);
        let card = keep(&conn, &sent("3", Some(&long))).unwrap();
        let named = becomes(&conn, &sorted(&conn, &card)).unwrap().unwrap();
        assert_eq!(named.title.chars().count(), TITLE);
    }

    #[test]
    fn a_picture_is_asked_about_when_there_is_another_space() {
        let (_dir, conn) = space();
        let media = crate::state::media_dir_of(&conn).unwrap();
        let place = |name: &str| Place {
            id: name.to_lowercase(),
            name: name.into(),
        };
        let says = Says::of("en");
        let take = |arrival: &Arrival, others: &[Place]| {
            take_in(&conn, &media, arrival, &says, &here(), others)
                .unwrap()
                .unwrap()
        };
        let two = [place("Paper"), place("Lamps")];
        let card = take(&picture("1", None), &two);
        assert_eq!(card.note.as_deref(), Some("Move it?"));
        assert_eq!(labels(&card), ["Leave it", "Paper", "Another"]);
        let all = where_to(&card, &two, false, Word::MoveWhere, &says);
        assert_eq!(labels(&all), ["Leave it", "Paper", "Lamps"]);
        let one = Arrival {
            album: None,
            ..picture("2", None)
        };
        assert_eq!(labels(&take(&one, &two[..1])), ["Leave it", "Paper"]);
        let text = take(&sent("3", Some("The pier")), &two);
        assert_eq!(text.note, None);
        assert_eq!(
            labels(&text),
            ["Make it a work", "To another space", "Undo"]
        );
    }

    #[test]
    fn a_note_goes_to_another_space_with_its_files_and_back() {
        let (_dir, conn) = space();
        let (_other_dir, other) = space();
        let files = |conn: &Connection| -> Vec<String> {
            let media = crate::state::media_dir_of(conn).unwrap();
            crate::asset::linked_from(bodies(conn).last().unwrap())
                .iter()
                .map(|name| std::fs::read_to_string(media.join(name)).unwrap())
                .collect()
        };
        let here_before = bodies(&conn);
        let there_before = bodies(&other).len();
        let card = keep(&conn, &picture("1", Some("The pier at night"))).unwrap();
        keep(&conn, &picture("2", None));
        let note = sorted(&conn, &card).note;
        let carry = |from: &Connection, to: &Connection| {
            let lifted = actions::note::lift(from, &note).unwrap();
            let media = crate::state::media_dir_of(to).unwrap();
            actions::note::set_down(to, &media, &lifted).unwrap();
            // Cut off here, it is done again from the start.
            actions::note::set_down(to, &media, &lifted).unwrap();
            actions::trash::discard(from, Entity::Note, &note).unwrap();
        };
        carry(&conn, &other);
        assert_eq!(bodies(&conn), here_before);
        assert_eq!(bodies(&other).len(), there_before + 1);
        assert!(
            bodies(&other)
                .last()
                .unwrap()
                .starts_with("The pier at night")
        );
        assert_eq!(files(&other), ["the picture 1", "the picture 2"]);

        // Written on there, it comes back as it is and not as it left.
        let longer = format!("{}\n\nNobody waves.", bodies(&other).last().unwrap());
        let patch = crate::note::NotePatch {
            body: Some(longer),
            ..crate::note::NotePatch::default()
        };
        actions::note::update(&other, &note, patch).unwrap();
        carry(&other, &conn);
        assert_eq!(bodies(&other).len(), there_before);
        assert_eq!(bodies(&conn).len(), here_before.len() + 1);
        assert!(bodies(&conn).last().unwrap().ends_with("Nobody waves."));
        assert_eq!(files(&conn), ["the picture 1", "the picture 2"]);
    }

    #[test]
    fn a_note_about_a_work_stays_with_it() {
        let (_dir, conn) = space();
        let card = keep(&conn, &sent("1", Some("The pier"))).unwrap();
        let kept = sorted(&conn, &card);
        make_work(&conn, kept.clone(), "Harbour", &Says::of("en")).unwrap();
        let refused = actions::note::lift(&conn, &kept.note).unwrap_err();
        assert_eq!(
            refused.refusal().map(|refusal| refusal.code),
            Some("telegram.noteTied")
        );
    }
}
