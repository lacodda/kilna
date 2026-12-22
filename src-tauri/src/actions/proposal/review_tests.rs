//! A proposal read part by part, and kept by the parts it was read in.

use std::collections::BTreeSet;

use super::review::{Part, ProposalReview, review};
use super::tests::{
    canon_package, chat_on, package, packaged, problems, propose, video, workspace,
};
use super::*;
use crate::assistant::proposal::{BatchedProposal, PackagedVersion, ReplyVariant};
use crate::fixtures;
use crate::minted::Minted;
use crate::speech::Speech;

/// A workspace with one proposal in it, made anew for every part kept.
type Made = (Connection, String);
/// What makes one, under its name.
type Maker = (&'static str, fn() -> Made);

fn read(conn: &Connection, message: &str) -> ProposalReview {
    review(conn, message, Speech::ENGLISH).unwrap()
}

fn keys(review: &ProposalReview) -> Vec<String> {
    review
        .parts
        .iter()
        .filter_map(|part| part.key.clone())
        .collect()
}

fn only(keys: &[&str]) -> Overrides {
    Overrides {
        items: Some(keys.iter().map(|key| (*key).to_owned()).collect()),
        ..Overrides::default()
    }
}

fn part<'a>(review: &'a ProposalReview, label: &str) -> &'a Part {
    review
        .parts
        .iter()
        .find(|part| part.label == label)
        .unwrap_or_else(|| panic!("no part {label} in {:#?}", review.parts))
}

fn new_work() -> Made {
    let (conn, profile_id, _) = workspace();
    let chat = chat_on(&conn, &profile_id, None);
    let message = propose(&conn, &chat, "a song", package());
    (conn, message)
}

fn for_a_work() -> Made {
    let (conn, profile_id, work_id) = workspace();
    let chat = chat_on(&conn, &profile_id, Some(&work_id));
    let message = propose(&conn, &chat, "a package", package());
    (conn, message)
}

fn scenes(change: BoardChange) -> Made {
    let (conn, profile_id, _) = workspace();
    let (video_id, _) = video(&conn, &profile_id, 3);
    let chat = chat_on(&conn, &profile_id, Some(&video_id));
    let numbered = |number: i64, text: &str| PackagedScene {
        position: (change != BoardChange::Add).then_some(number),
        ..packaged(text)
    };
    let message = propose(
        &conn,
        &chat,
        "the board",
        Proposal::Scenes {
            scenes: vec![numbered(1, "new one"), numbered(2, "new two")],
            change,
        },
    );
    (conn, message)
}

fn canon() -> Made {
    let (conn, profile_id, work_id) = workspace();
    let wren = fixtures::card(&conn, &profile_id, "character", "Wren").id;
    let chat = chat_on(&conn, &profile_id, Some(&work_id));
    let proposal = canon_package(&conn, &profile_id, &wren, &work_id);
    let message = propose(&conn, &chat, "the canon", proposal);
    (conn, message)
}

fn month() -> Made {
    let (conn, profile_id, first) = workspace();
    let second = fixtures::song(&conn, &profile_id, "Winter road").id;
    let item = |work_id: &str, title: &str, renamed: &str| MonthItem {
        work_id: work_id.to_owned(),
        work_title: title.into(),
        title: Some(renamed.into()),
        fields: Map::new(),
        versions: vec![PackagedVersion {
            role: "lyrics".into(),
            body: "another line".into(),
            label: None,
            from: None,
        }],
        bank: Vec::new(),
    };
    let message = propose(
        &conn,
        &chat_on(&conn, &profile_id, None),
        "a month",
        Proposal::Month {
            month: Some("2026-03".into()),
            items: vec![
                item(&first, "Harbour lights", "Harbour, at dusk"),
                item(&second, "Winter road", "The long road"),
            ],
            terms: vec![MonthTerm {
                word: "ferry".into(),
                scope: Default::default(),
                note: None,
            }],
            collection_id: None,
        },
    );
    (conn, message)
}

fn batch() -> Made {
    let (conn, profile_id, first) = workspace();
    let second = fixtures::song(&conn, &profile_id, "Winter road").id;
    let item = |work_id: &str, title: &str| BatchedProposal {
        work_id: Some(work_id.to_owned()),
        work_title: Some(title.into()),
        tool: "propose_version".into(),
        proposal: Box::new(Proposal::Version {
            role: "lyrics".into(),
            label: None,
            from: None,
        }),
        body: format!("a line for {title}"),
        note: Some("shorter".into()),
    };
    let message = propose(
        &conn,
        &chat_on(&conn, &profile_id, None),
        "two texts",
        Proposal::Batch {
            items: vec![item(&first, "Harbour lights"), item(&second, "Winter road")],
        },
    );
    (conn, message)
}

fn reply() -> Made {
    let (conn, profile_id, _) = workspace();
    let comment = crate::comment::create_minted(
        &conn,
        &profile_id,
        crate::comment::NewComment {
            channel: "main".into(),
            body: "what is the bridge about?".into(),
            ..Default::default()
        },
        Minted::fresh(),
    )
    .unwrap();
    let variant = |text: &str| ReplyVariant {
        reply: text.into(),
        translation: None,
    };
    let message = propose(
        &conn,
        &chat_on(&conn, &profile_id, None),
        "three ways",
        Proposal::Reply {
            comment_id: comment.id,
            variants: vec![variant("The last light."), variant("The way home.")],
            translation: None,
            context: None,
            language: None,
        },
    );
    (conn, message)
}

/// A row the window ticks is a row the keeping knows: each part of each kind,
/// kept with nothing else.
#[test]
fn every_part_with_a_key_can_be_kept_by_itself() {
    let made: Vec<Maker> = vec![
        ("a new work", new_work),
        ("a package", for_a_work),
        ("scenes added", || scenes(BoardChange::Add)),
        ("scenes revised", || scenes(BoardChange::Revise)),
        ("a month", month),
        ("a batch", batch),
        ("a reply", reply),
    ];
    for (name, make) in made {
        let (conn, message) = make();
        let found = keys(&read(&conn, &message));
        assert!(found.len() > 1, "{name}: {found:?}");
        let distinct: BTreeSet<&String> = found.iter().collect();
        assert_eq!(distinct.len(), found.len(), "{name}: {found:?}");
        for key in &found {
            let (conn, message) = make();
            let before = crate::operation::all(&conn).unwrap().len();
            apply(&conn, &message, only(&[key]))
                .unwrap_or_else(|err| panic!("{name}, {key}: {err}"));
            assert!(
                crate::operation::all(&conn).unwrap().len() > before,
                "{name}, {key}: nothing was written"
            );
        }
    }
}

#[test]
fn a_canon_is_read_by_the_same_keys_it_is_kept_by() {
    let (conn, message) = canon();
    let read = read(&conn, &message);
    assert_eq!(keys(&read), ["card:0", "fact:0", "fact:1", "relation:0"]);
    let relation = read.parts.last().unwrap();
    assert_eq!(relation.now.as_deref(), Some("Alex - Wren: courier"));
    // The fact of a card that is there stands without the new card.
    apply(&conn, &message, only(&["fact:1"])).unwrap();
}

#[test]
fn a_version_is_read_against_the_text_that_stands() {
    let (conn, profile_id, work_id) = workspace();
    let chat = chat_on(&conn, &profile_id, Some(&work_id));
    let message = propose(
        &conn,
        &chat,
        "another line",
        Proposal::Version {
            role: "lyrics".into(),
            label: Some("shorter".into()),
            from: None,
        },
    );
    let read = read(&conn, &message);
    assert_eq!(read.about.as_deref(), Some("Harbour lights"));
    let [text] = read.parts.as_slice() else {
        panic!("one part: {:#?}", read.parts);
    };
    assert_eq!(text.was.as_deref(), Some("one line"));
    assert_eq!(text.now.as_deref(), Some("another line"));
    assert_eq!(text.key, None, "a text is kept whole or not at all");
    assert!(read.problems.is_empty());
}

#[test]
fn a_package_kept_in_part_writes_only_what_was_ticked() {
    let (conn, message) = for_a_work();
    let read = read(&conn, &message);
    assert_eq!(
        part(&read, "Lyrics · first pass").was.as_deref(),
        Some("one line")
    );

    let outcome = apply(&conn, &message, only(&["version:1", "note:0"])).unwrap();

    let work_id = outcome.work_id.unwrap();
    let roles: Vec<String> = version::list(&conn, &work_id)
        .unwrap()
        .into_iter()
        .map(|version| version.role)
        .collect();
    assert_eq!(roles.iter().filter(|role| *role == "lyrics").count(), 1);
    assert_eq!(roles.iter().filter(|role| *role == "style").count(), 1);
    assert!(crate::score::history(&conn, &work_id).unwrap().is_empty());
    let work = work::get(&conn, &work_id).unwrap().unwrap();
    assert!(!work.meta.contains_key("premise"));
}

#[test]
fn a_part_that_cannot_be_kept_does_not_hold_the_others_back() {
    let (conn, profile_id, work_id) = workspace();
    let chat = chat_on(&conn, &profile_id, Some(&work_id));
    let Proposal::Work(mut inside) = package() else {
        unreachable!()
    };
    inside.versions[0].role = "no-such-role".into();
    let message = propose(&conn, &chat, "a package", Proposal::Work(inside));

    assert_eq!(read(&conn, &message).problems.len(), 1);
    assert!(apply(&conn, &message, Overrides::default()).is_err());
    apply(&conn, &message, only(&["version:1"])).unwrap();
}

#[test]
fn nothing_ticked_is_refused() {
    for (conn, message) in [for_a_work(), scenes(BoardChange::Add), month()] {
        let err = apply(&conn, &message, only(&[])).unwrap_err();
        assert_eq!(problems(&err), ["refusal.proposal.nothingTaken"]);
    }
}

/// A scene left out of a board replaced would go to the trash with the old
/// ones, so its scenes are not taken one by one.
#[test]
fn a_board_replaced_is_one_decision_and_names_what_goes() {
    let (conn, message) = scenes(BoardChange::Replace);
    let read = read(&conn, &message);
    assert!(keys(&read).is_empty());
    let said: Vec<(Option<&str>, Option<&str>)> = read
        .parts
        .iter()
        .map(|part| (part.was.as_deref(), part.now.as_deref()))
        .collect();
    assert_eq!(
        said,
        [
            (Some("old scene 1"), Some("new one")),
            (Some("old scene 2"), Some("new two")),
            (Some("old scene 3"), None),
        ]
    );
}

#[test]
fn of_several_replies_the_one_ticked_is_written() {
    let (conn, message) = reply();
    let read = read(&conn, &message);
    assert!(read.one_of);
    assert_eq!(read.about.as_deref(), Some("main"));
    let outcome = apply(&conn, &message, only(&["reply:1"])).unwrap();
    let comment = crate::comment::get(&conn, &outcome.comment.unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(comment.reply.as_deref(), Some("The way home."));
}

#[test]
fn a_batch_shows_what_each_item_does_and_is_kept_by_the_item() {
    let (conn, message) = batch();
    let read = read(&conn, &message);
    let first = part(&read, "Harbour lights");
    assert_eq!(first.key.as_deref(), Some("item:0"));
    assert_eq!(first.note.as_deref(), Some("shorter"));
    assert_eq!(first.parts[0].was.as_deref(), Some("one line"));
    assert!(first.parts.iter().all(|part| part.key.is_none()));
}

#[test]
fn what_was_answered_is_not_read_again() {
    let (conn, message) = for_a_work();
    apply(&conn, &message, Overrides::default()).unwrap();
    let code = |err: Error| err.refusal().unwrap().code.to_owned();
    assert_eq!(
        code(review(&conn, &message, Speech::ENGLISH).unwrap_err()),
        "proposal.alreadyApplied"
    );
    let (conn, message) = for_a_work();
    crate::assistant::apply::dismiss(&conn, &message).unwrap();
    assert_eq!(
        code(review(&conn, &message, Speech::ENGLISH).unwrap_err()),
        "proposal.dismissed"
    );
}

/// Every phrase a review says is there in both languages: a key said by name
/// is the sign of one that is not.
#[test]
fn a_review_is_said_in_the_language_of_the_window() {
    for locale in ["en", "ru"] {
        for make in [new_work, for_a_work, canon, month, batch, reply] {
            let (conn, message) = make();
            let read = review(&conn, &message, Speech::of(locale)).unwrap();
            let said = serde_json::to_string(&read).unwrap();
            assert!(!said.contains("proposalReview."), "{locale}: {said}");
            assert!(!said.contains("proposalBody."), "{locale}: {said}");
            assert!(!read.plain.contains("{{"), "{locale}: {}", read.plain);
        }
    }
}
