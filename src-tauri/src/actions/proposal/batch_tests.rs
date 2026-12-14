//! A batch of proposals over many works (v0.184, ADR 0104): kept whole as one
//! gesture that one undo takes back whole, kept in part, refused by the item
//! that cannot be kept.

use std::collections::BTreeSet;

use super::*;
use crate::assistant::ASSISTANT;
use crate::assistant::apply::proposal_meta;
use crate::assistant::proposal::BatchedProposal;
use crate::note::{self, NoteFilter};
use crate::{fixtures, operation};

fn chat_on_nothing(conn: &Connection, profile_id: &str) -> String {
    assistant::create(
        conn,
        profile_id,
        assistant::NewChat {
            title: Some("Claude Code".into()),
            ..assistant::NewChat::default()
        },
    )
    .unwrap()
    .id
}

fn propose(conn: &Connection, chat_id: &str, items: Vec<BatchedProposal>) -> String {
    let proposal = Proposal::Batch { items };
    let meta = proposal_meta("Claude Code", &proposal, None).unwrap();
    assistant::append(conn, chat_id, ASSISTANT, "A batch", meta)
        .unwrap()
        .id
}

fn item(work: Option<&work::Work>, tool: &str, proposal: Proposal, body: &str) -> BatchedProposal {
    BatchedProposal {
        work_id: work.map(|w| w.id.clone()),
        work_title: work.map(|w| w.title.clone()),
        tool: tool.into(),
        proposal: Box::new(proposal),
        body: body.into(),
        note: None,
    }
}

fn a_note() -> Proposal {
    Proposal::Note {
        title: None,
        note_kind: None,
        attribution: None,
        shelf: None,
    }
}

fn a_version() -> Proposal {
    Proposal::Version {
        role: "lyrics".into(),
        label: None,
        from: None,
    }
}

fn notes_on(conn: &Connection, profile_id: &str, work_id: Option<&str>) -> Vec<note::Note> {
    note::list(
        conn,
        profile_id,
        &NoteFilter {
            work_id: work_id.map(str::to_owned),
            ..NoteFilter::default()
        },
    )
    .unwrap()
}

/// The volume the batch is made for: two hundred notes over fifty works, kept
/// with one click, are one gesture - and one undo takes every one of them
/// back. A batch kept as fifty gestures, or two hundred, would leave the undo
/// taking back the last work's notes and the rest standing.
#[test]
fn two_hundred_notes_over_fifty_works_are_kept_as_one_gesture_one_undo_takes_back() {
    let (conn, profile_id) = fixtures::workspace();
    let works: Vec<work::Work> = (1..=50)
        .map(|n| fixtures::song(&conn, &profile_id, &format!("Song {n}")))
        .collect();
    let items: Vec<BatchedProposal> = works
        .iter()
        .flat_map(|w| {
            (1..=4).map(move |k| {
                item(
                    Some(w),
                    "propose_note",
                    a_note(),
                    &format!("Thought {k} on {}", w.title),
                )
            })
        })
        .collect();
    assert_eq!(items.len(), 200);
    let chat = chat_on_nothing(&conn, &profile_id);
    let message = propose(&conn, &chat, items);
    let before: BTreeSet<String> = operation::all(&conn)
        .unwrap()
        .into_iter()
        .map(|op| op.id)
        .collect();

    let outcome = apply(&conn, &message, Overrides::default()).unwrap();

    assert_eq!(outcome.notes.len(), 200);
    assert_eq!(outcome.batch_items.len(), 200);
    assert_eq!(outcome.works.len(), 50, "each work named once");
    assert_eq!(outcome.chosen, None, "kept whole");
    for w in &works {
        assert_eq!(
            notes_on(&conn, &profile_id, Some(&w.id)).len(),
            4,
            "{}",
            w.title
        );
    }
    let gestures: BTreeSet<Option<String>> = operation::all(&conn)
        .unwrap()
        .into_iter()
        .filter(|op| !before.contains(&op.id))
        .map(|op| op.gesture_id)
        .collect();
    assert_eq!(gestures.len(), 1, "the batch is kept as one gesture");
    assert!(
        gestures.iter().all(Option::is_some),
        "a gesture, not loose operations"
    );

    let offer = crate::undo::last(&conn)
        .unwrap()
        .expect("the batch is offered to be taken back");
    crate::undo::undo(&conn, &offer.operation_id).unwrap();
    for w in &works {
        assert!(
            notes_on(&conn, &profile_id, Some(&w.id)).is_empty(),
            "one undo takes back every note of the batch: {} kept some",
            w.title
        );
    }
}

/// Kept in part: only the ticked items are written - a version on its work, a
/// note on nothing - and the mark says which were chosen and which kept.
#[test]
fn a_batch_kept_in_part_writes_only_the_ticked_items_each_on_its_own_work() {
    let (conn, profile_id) = fixtures::workspace();
    let first = fixtures::song(&conn, &profile_id, "Harbour lights");
    let second = fixtures::song(&conn, &profile_id, "Lighthouse");
    let chat = chat_on_nothing(&conn, &profile_id);
    let message = propose(
        &conn,
        &chat,
        vec![
            item(Some(&first), "propose_note", a_note(), "Left out"),
            item(Some(&second), "propose_version", a_version(), "a new line"),
            item(None, "propose_note", a_note(), "A thought on nothing"),
        ],
    );

    let outcome = apply(
        &conn,
        &message,
        Overrides {
            items: Some(vec!["item:1".into(), "item:2".into()]),
            ..Overrides::default()
        },
    )
    .unwrap();

    assert_eq!(outcome.batch_items, [1, 2]);
    assert_eq!(
        outcome.chosen.as_deref(),
        Some(&["item:1".to_owned(), "item:2".to_owned()][..])
    );
    assert_eq!(outcome.works, [second.id.as_str()]);
    assert!(notes_on(&conn, &profile_id, Some(&first.id)).is_empty());
    let kept = version::get(&conn, &outcome.versions[0]).unwrap().unwrap();
    assert_eq!(kept.work_id, second.id, "the version lands on its own work");
    assert_eq!(kept.body, "a new line");
    assert!(
        !version::list(&conn, &second.id)
            .unwrap()
            .iter()
            .any(|v| v.id == kept.id && v.is_current),
        "not current, as any proposed version"
    );
    assert!(
        notes_on(&conn, &profile_id, None)
            .iter()
            .any(|n| n.body == "A thought on nothing" && n.work_id.is_none())
    );
    let stamped = assistant::message(&conn, &message).unwrap().unwrap();
    assert_eq!(
        stamped.meta["applied"]["batch_items"],
        serde_json::json!([1, 2])
    );
}

/// An item that cannot be kept refuses the batch before anything is written,
/// and says which item it is.
#[test]
fn an_item_that_cannot_be_kept_refuses_the_batch_and_is_named() {
    let (conn, profile_id) = fixtures::workspace();
    let first = fixtures::song(&conn, &profile_id, "Harbour lights");
    let chat = chat_on_nothing(&conn, &profile_id);
    let message = propose(
        &conn,
        &chat,
        vec![
            item(Some(&first), "propose_note", a_note(), "Would be kept"),
            item(None, "propose_version", a_version(), "a version of nothing"),
        ],
    );

    let err = apply(&conn, &message, Overrides::default()).unwrap_err();

    let refusal = err.refusal().expect("refused");
    assert_eq!(refusal.code, "proposal.invalid", "{err}");
    let problem = &refusal.params["problems"][0];
    assert_eq!(problem["key"], "refusal.proposal.inItem");
    assert_eq!(problem["params"]["item"], 2);
    assert_eq!(
        problem["params"]["reason"]["key"],
        "refusal.proposal.needsWork"
    );
    assert!(notes_on(&conn, &profile_id, Some(&first.id)).is_empty());
    assert!(err.to_string().contains("Item 2"), "{err}");
}

/// Ticking nothing keeps nothing, and says so rather than marking the batch
/// kept.
#[test]
fn a_batch_with_nothing_ticked_is_refused() {
    let (conn, profile_id) = fixtures::workspace();
    let first = fixtures::song(&conn, &profile_id, "Harbour lights");
    let chat = chat_on_nothing(&conn, &profile_id);
    let message = propose(
        &conn,
        &chat,
        vec![item(Some(&first), "propose_note", a_note(), "One")],
    );
    let err = apply(
        &conn,
        &message,
        Overrides {
            items: Some(Vec::new()),
            ..Overrides::default()
        },
    )
    .unwrap_err();
    assert_eq!(err.refusal().map(|r| r.code), Some("proposal.invalid"));
    assert!(err.to_string().contains("Nothing was chosen"), "{err}");
}
