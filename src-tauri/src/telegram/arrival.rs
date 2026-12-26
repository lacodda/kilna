//! What was sent from the phone, kept as a note (ADR 0305).

use std::path::Path;

use kilna_bot::api::FileKind;
use kilna_bot::desk::{Arrival, Card};
use kilna_bot::words::Word;
use rusqlite::Connection;

use super::feed::About;
use super::proposal::UNDO;
use super::words::{Says, lines};
use crate::actions;
use crate::actions::note::{Enclosed, TakenIn};
use crate::error::Result;
use crate::trash::Entity;

/// A space to keep things in, by its id and by the name it is told with.
#[derive(Debug, Clone, Copy)]
pub struct Into<'a> {
    pub id: &'a str,
    pub name: &'a str,
}

/// The note a thing sent becomes: made of its key, so it is the same note when
/// the thing is given again. Pictures sent together are one thing.
fn note_id(arrival: &Arrival) -> String {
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
    space: Into<'_>,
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
    let kept = says.bot.say_with(Word::KeptIn, &[("space", space.name)]);
    let unheard = voice.map(|_| says.bot.say(Word::KeptUnheard));
    // It is kept as a note whatever it is: nothing here guesses at questions.
    // Whoever wrote one is told where they are asked.
    let questions = arrival
        .text
        .as_deref()
        .is_some_and(|text| text.trim_end().ends_with('?'))
        .then(|| says.bot.say(Word::QuestionsBelow));
    Ok(Some(
        Card::text(lines([
            Some(&kept),
            unheard.as_deref(),
            questions.as_deref(),
        ]))
        .button(says.bot.say(Word::Undo), UNDO)
        .about(
            About::Arrival {
                space: space.id.to_owned(),
                note,
            }
            .value(),
        ),
    ))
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

    const HERE: Into<'_> = Into {
        id: "here",
        name: "Harbour",
    };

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
        take_in(conn, &media, arrival, &Says::of("en"), HERE).unwrap()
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

        let Some(About::Arrival { note, .. }) = About::read(&card.about) else {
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
}
