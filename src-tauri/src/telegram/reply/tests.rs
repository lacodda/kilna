use rusqlite::params;

use super::*;
use crate::actions::proposal::tests::{chat_on, propose, workspace};

/// A comment that waits, of a made-up viewer.
fn commented(conn: &Connection, profile: &str, id: &str) {
    conn.execute(
        "INSERT INTO comment (id, profile_id, channel, author, body, state, source, remote_id,
                              created_at, updated_at)
         VALUES (?1, ?2, 'Harbour', 'Mara', 'Where are the words?', 'open',
                 'kilna-plugin-test', ?1, '2027-01-10', '2027-01-10')",
        params![id, profile],
    )
    .unwrap();
}

fn drafted(conn: &Connection, profile: &str, comment: &str, ways: &[&str]) -> String {
    let chat = chat_on(conn, profile, None);
    let proposal = Proposal::Reply {
        comment_id: comment.into(),
        variants: ways
            .iter()
            .map(|reply| ReplyVariant {
                reply: (*reply).into(),
                translation: None,
            })
            .collect(),
        translation: None,
        context: None,
        language: None,
    };
    propose(conn, &chat, "Under the clip.", proposal)
}

fn labels(card: &Card) -> Vec<&str> {
    card.buttons.iter().map(|one| one.label.as_str()).collect()
}

fn answer(comment: &str, text: &str, proposal: Option<&str>) -> Answer {
    Answer {
        space: "here".into(),
        comment: comment.into(),
        text: text.into(),
        service: "YouTube".into(),
        proposal: proposal.map(str::to_owned),
        draft: None,
    }
}

fn reply_of(conn: &Connection, id: &str) -> Option<String> {
    comment::get(conn, id).unwrap().unwrap().reply
}

#[test]
fn a_draft_is_read_whole_one_way_after_another() {
    let (conn, profile, _) = workspace();
    commented(&conn, &profile, "c1");
    let message = drafted(&conn, &profile, "c1", &["Under the clip.", "In the notes."]);
    let drafts = Drafts::of(&conn, &message).unwrap().unwrap();
    let says = Says::of("en");
    let first = card(&drafts, 0, Some("YouTube"), &says, Some("Second"));
    assert_eq!(
        first.title.as_deref(),
        Some("Draft of a reply · variant 1 of 2")
    );
    assert_eq!(
        first.text,
        "Second\nMara: “Where are the words?”\n\nUnder the clip."
    );
    assert_eq!(
        labels(&first),
        [
            "Reply on YouTube",
            "Another variant",
            "Reject",
            "In an hour"
        ]
    );
    assert_eq!((drafts.after(0), drafts.after(1)), (1, 0));
    let second = card(&drafts, 1, None, &says, None);
    assert!(second.text.ends_with("In the notes."), "{}", second.text);
    assert_eq!(
        labels(&second),
        ["Accept", "Another variant", "Reject", "In an hour"],
        "there is nowhere to publish it, and it can be kept"
    );

    // An answer in one piece, as drafts were before there were three.
    let message = drafted(&conn, &profile, "c1", &[]);
    let drafts = Drafts::of(&conn, &message).unwrap().unwrap();
    let only = card(&drafts, 0, Some("YouTube"), &says, None);
    assert_eq!(only.title.as_deref(), Some("Draft of a reply"));
    assert_eq!(labels(&only), ["Reply on YouTube", "Reject", "In an hour"]);
}

/// A message is cut where it gets too long, and nobody publishes what they
/// could not read.
#[test]
fn what_is_too_long_to_read_does_not_go_out() {
    let (conn, profile, _) = workspace();
    commented(&conn, &profile, "c1");
    let long = "word ".repeat(500);
    let message = drafted(&conn, &profile, "c1", &[&long]);
    let drafts = Drafts::of(&conn, &message).unwrap().unwrap();
    let says = Says::of("en");
    let draft = card(&drafts, 0, Some("YouTube"), &says, None);
    assert_eq!(labels(&draft), ["Reject", "In an hour"]);
    assert!(draft.note.is_some());
    let written = written_card(&drafts.comment, &long, "YouTube", &says, None);
    assert!(written.buttons.is_empty());
}

#[test]
fn the_second_question_says_what_goes_out_and_that_it_stays() {
    let says = Says::of("en");
    let asks = question(&answer("c1", "Under the clip.", None), &says);
    assert_eq!(asks.title.as_deref(), Some("Publish the reply on YouTube?"));
    assert_eq!(
        asks.text,
        "Under the clip.\n\nEveryone will see it, and kilna cannot take it back."
    );
    assert_eq!(labels(&asks), ["Publish", "Cancel"]);
}

#[test]
fn the_answer_that_was_read_is_kept_once() {
    let (conn, profile, _) = workspace();
    commented(&conn, &profile, "c1");
    let message = drafted(&conn, &profile, "c1", &["Under the clip.", "In the notes."]);
    let chosen = answer("c1", "In the notes.", Some(&message));
    assert!(keep(&conn, &chosen).unwrap());
    assert_eq!(reply_of(&conn, "c1").as_deref(), Some("In the notes."));
    assert!(!waits(&conn, &message).unwrap());
    // The platform did not take it, and it is asked for again.
    assert!(keep(&conn, &chosen).unwrap());

    // Written over at the desk since: these are not the words any more.
    crate::actions::comment::reply(&conn, "c1", "Thank you!").unwrap();
    assert!(!keep(&conn, &chosen).unwrap());
    assert_eq!(reply_of(&conn, "c1").as_deref(), Some("Thank you!"));
}

#[test]
fn a_comment_dealt_with_at_the_desk_is_not_answered() {
    let (conn, profile, _) = workspace();
    commented(&conn, &profile, "c1");
    let message = drafted(&conn, &profile, "c1", &["Under the clip."]);
    conn.execute("UPDATE comment SET state = 'archived'", [])
        .unwrap();
    assert!(!keep(&conn, &answer("c1", "Under the clip.", Some(&message))).unwrap());
    assert_eq!(reply_of(&conn, "c1"), None);
    assert!(waits(&conn, &message).unwrap());
    assert!(!super::super::proposal::stands(&conn, &message).unwrap());
    assert!(!keep(&conn, &answer("gone", "Under the clip.", None)).unwrap());
}

#[test]
fn reply_is_offered_where_it_leads_somewhere() {
    let (conn, profile, _) = workspace();
    commented(&conn, &profile, "c1");
    commented(&conn, &profile, "c2");
    let leads = |id: &str, drafts: bool| {
        let comment = comment::get(&conn, id).unwrap().unwrap();
        is_answerable(&conn, &comment, drafts).unwrap()
    };
    assert!(!leads("c1", false));
    assert!(leads("c1", true), "the assistant can draft one");
    let old = drafted(&conn, &profile, "c1", &["One."]);
    let new = drafted(&conn, &profile, "c1", &["Two."]);
    assert!(leads("c1", false));
    assert!(!leads("c2", false), "the draft is to another comment");
    assert_eq!(waiting(&conn, "c1").unwrap(), Some(new.clone()));
    assistant::apply::dismiss(&conn, &new).unwrap();
    assert_eq!(waiting(&conn, "c1").unwrap(), Some(old));
    crate::actions::comment::reply(&conn, "c2", "Thank you!").unwrap();
    assert!(leads("c2", false), "it was written at the desk");
}
