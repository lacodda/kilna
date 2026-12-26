use std::sync::atomic::Ordering;
use std::time::Duration;

use super::*;
use crate::api::Heard;
use crate::fake::{NOW, OWNER, Stand, data, message};

const JPEG: &[u8] = &[0xff, 0xd8, 0xff, 0xe0, 1, 2, 3];
const OGG: &[u8] = b"OggS and what was said";

fn with(kind: FileKind, size: Option<u64>) -> Message {
    Message {
        id: 12,
        text: None,
        file: Some(Sent {
            id: "f".into(),
            kind,
            size,
        }),
        ..message(OWNER, "")
    }
}

fn said(stand: &Stand) -> Vec<String> {
    stand.api.said().into_iter().map(|(_, said)| said).collect()
}

#[test]
fn a_text_is_kept_and_said_to_be() {
    let stand = Stand::bound();
    stand.writes(OWNER, "Boats leave without lights\n\nChorus");
    let kept = stand.desk.kept.lock().unwrap().clone();
    assert_eq!(kept.len(), 1);
    assert_eq!(
        kept[0].text.as_deref(),
        Some("Boats leave without lights\n\nChorus")
    );
    assert_eq!(kept[0].key, "7:41:1");
    let sent = stand.api.sent.lock().unwrap()[0].1.clone();
    assert_eq!(sent.text, "Kept.");
    data(&sent, "Undo");
}

#[test]
fn nobody_else_puts_anything_on_the_desk() {
    let stand = Stand::bound();
    stand.writes(OWNER + 1, "Read this");
    stand.sends(Message {
        chat: -5,
        private: false,
        ..message(OWNER, "said in a group")
    });
    let free = Stand::new();
    free.writes(OWNER, "Is anybody here?");
    for stand in [stand, free] {
        assert!(stand.desk.kept.lock().unwrap().is_empty());
        assert_eq!(said(&stand), Vec::<String>::new());
    }
}

#[test]
fn a_picture_and_a_voice_message_come_with_their_bytes() {
    let stand = Stand::bound();
    *stand.api.file.lock().unwrap() = Some(Ok(JPEG.to_vec()));
    stand.sends(Message {
        text: Some("The pier at night".into()),
        album: Some("a".into()),
        ..with(FileKind::Picture, Some(7))
    });
    *stand.api.file.lock().unwrap() = Some(Ok(OGG.to_vec()));
    stand.sends(with(FileKind::Voice { seconds: 14 }, None));
    let kept = stand.desk.kept.lock().unwrap();
    let files: Vec<_> = kept.iter().map(|one| one.file.clone().unwrap()).collect();
    assert_eq!(files[0].name, "picture-12.jpg");
    assert_eq!(files[0].bytes, JPEG);
    assert_eq!(files[1].name, "voice-12.ogg");
    assert_eq!(files[1].kind, FileKind::Voice { seconds: 14 });
    assert_eq!(kept[0].text.as_deref(), Some("The pier at night"));
    assert_eq!(kept[0].album.as_deref(), Some("7:41:album:a"));
}

/// What is not kept is said not to be: the person would look for it later.
#[test]
fn what_cannot_be_kept_is_said_to_be_so() {
    let stand = Stand::bound();
    stand.sends(with(FileKind::Other, Some(7)));
    stand.sends(Message {
        file: None,
        ..with(FileKind::Other, None)
    });
    *stand.api.file.lock().unwrap() = Some(Ok(b"%PDF-1.7".to_vec()));
    stand.sends(with(FileKind::Picture, Some(7)));
    let only = "I take text, voice messages and pictures. This I cannot keep.";
    assert_eq!(said(&stand), [only; 3]);

    stand.sends(with(FileKind::Picture, Some(LARGEST + 1)));
    *stand.api.file.lock().unwrap() = Some(Err(Fault::TooLarge));
    stand.sends(with(FileKind::Picture, None));
    let large = "This is over 20 MB: Telegram does not give a bot a file so large.";
    assert_eq!(said(&stand), [large; 2]);
    assert!(stand.desk.kept.lock().unwrap().is_empty());
}

#[test]
fn a_file_that_did_not_come_is_asked_for_again() {
    let stand = Stand::bound();
    *stand.api.file.lock().unwrap() = Some(Err(Fault::Unreachable("no network")));
    stand
        .api
        .happens(5, Some(Heard::Message(with(FileKind::Picture, None))));
    assert!(stand.bot.read(Duration::ZERO).is_err());
    *stand.api.file.lock().unwrap() = Some(Ok(JPEG.to_vec()));
    stand.bot.read(Duration::ZERO).unwrap();
    stand.speaks();
    assert_eq!(stand.desk.kept.lock().unwrap().len(), 1);
    assert_eq!(said(&stand), ["Kept."]);
}

/// Telegram will say the same however often it is asked.
#[test]
fn a_file_telegram_does_not_give_is_said_to_be_lost_at_once() {
    let stand = Stand::bound();
    *stand.api.file.lock().unwrap() = Some(Err(Fault::Refused {
        code: 400,
        said: "wrong file_id".into(),
    }));
    stand.sends(with(FileKind::Picture, None));
    assert_eq!(
        said(&stand),
        ["I could not take this in. Send it once more, please."]
    );
}

/// What a person sent goes into no log, not even by way of a debug line.
#[test]
fn a_file_is_not_printed() {
    let file = Brought {
        name: "voice-1.ogg".into(),
        kind: FileKind::Picture,
        bytes: b"secret".to_vec(),
    };
    assert_eq!(format!("{file:?}"), "voice-1.ogg (6 bytes)");
}

#[test]
fn what_is_let_go_is_said_to_be_lost() {
    let stand = Stand::bound();
    stand.desk.refuses.store(true, Ordering::SeqCst);
    stand
        .api
        .happens(5, Some(Heard::Message(message(OWNER, "A line"))));
    let tries = (0..10)
        .take_while(|_| stand.bot.read(Duration::ZERO).is_err())
        .count();
    assert!((2..10).contains(&tries), "{tries}");
    stand.speaks();
    assert_eq!(
        said(&stand),
        ["I could not take this in. Send it once more, please."]
    );
    assert_eq!(stand.desk.now.load(Ordering::SeqCst), NOW);
}

/// The second picture of several sent together joins the first in silence.
#[test]
fn a_desk_with_nothing_to_say_says_nothing() {
    let stand = Stand::bound();
    stand.writes(OWNER, "quietly");
    assert_eq!(stand.desk.kept.lock().unwrap().len(), 1);
    assert_eq!(said(&stand), Vec::<String>::new());
}
