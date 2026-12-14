//! A work's properties changed by proposal (v0.185, ADR 0105): read against
//! the work as it stands, named when left out, and over many works at once
//! as one card.

use super::*;
use crate::actions::proposal::{Overrides, apply as keep};

/// The proposal of the one message in the client's chat on the work.
fn proposed(conn: &Connection, work_id: &str) -> (assistant::Message, Value) {
    let message = first_message(conn, work_id);
    let proposal = message.meta["proposal"].clone();
    (message, proposal)
}

fn marked(conn: &Connection, work_id: &str, marks: &[&str]) {
    crate::actions::work::update(
        conn,
        work_id,
        work::WorkPatch {
            marks: Some(marks.iter().map(|m| (*m).to_owned()).collect()),
            ..work::WorkPatch::default()
        },
    )
    .unwrap();
}

/// Each property said is read against the work: a change shown as it is and
/// as it would become; what already stands is dropped; what the space does
/// not have is left out, and the answer says what and why.
#[test]
fn a_package_proposes_changes_of_the_work_and_names_what_it_left_out() {
    let (conn, work_id) = workspace();
    marked(&conn, &work_id, &["favourite"]);

    let answer = run_tool(
        &conn,
        &claude(),
        "propose_work",
        &args(json!({
            "work": work_id,
            "marks": ["favourite", "for-shorts", "no-such-mark"],
            "stage": "almost",
            "star": true,
            "tags": { "add": ["night"] },
        })),
    )
    .unwrap();

    assert!(
        answer.contains("changes of marks, tags, stage, star"),
        "{answer}"
    );
    assert!(answer.contains("change by change"), "{answer}");
    assert!(!answer.contains(".."), "{answer}");
    assert!(answer.contains("left out:"), "{answer}");
    assert!(answer.contains("no-such-mark"), "{answer}");
    let (message, proposal) = proposed(&conn, &work_id);
    let changes = proposal["properties"].as_array().unwrap();
    assert_eq!(changes.len(), 4);
    assert_eq!(changes[0]["property"], "marks");
    assert_eq!(
        changes[0]["add"],
        json!(["for-shorts"]),
        "favourite is already raised"
    );
    assert_eq!(changes[1]["add"], json!(["night"]));
    assert_eq!(changes[2]["was"], 0);
    assert_eq!(changes[2]["becomes"], 75);
    assert_eq!(
        proposal["properties_left_out"][0]["key"],
        "refusal.property.unknownMark"
    );
    // The message reads each change in words.
    assert!(message.body.contains("### Changes"), "{}", message.body);
    assert!(message.body.contains("+ For shorts"), "{}", message.body);
    assert!(
        message
            .body
            .contains("**Stage:** idea / untouched → almost ready / polishing"),
        "{}",
        message.body
    );
    assert!(message.body.contains("Left out:"), "{}", message.body);

    keep(&conn, &message.id, Overrides::default()).unwrap();
    let after = work::get(&conn, &work_id).unwrap().unwrap();
    assert_eq!(after.marks, ["favourite", "for-shorts"]);
    assert_eq!(after.stage, 75);
    assert!(after.bookmarked_at.is_some());
    assert_eq!(after.tags, ["night"]);
}

/// Said, but nothing to change: refused, so the agent knows nothing waits -
/// and, when something was left out, it is told what.
#[test]
fn a_work_already_as_said_is_nothing_to_propose() {
    let (conn, work_id) = workspace();
    marked(&conn, &work_id, &["for-shorts"]);

    let refused = run_tool(
        &conn,
        &claude(),
        "propose_work",
        &args(json!({ "work": work_id, "marks": ["for-shorts"], "stage": 0 })),
    )
    .unwrap_err();
    assert_eq!(
        refused.refusal().map(|r| r.code),
        Some("mcp.nothingToChange")
    );

    let refused = run_tool(
        &conn,
        &claude(),
        "propose_work",
        &args(json!({ "work": work_id, "status": "released" })),
    )
    .unwrap_err();
    assert_eq!(
        refused.refusal().map(|r| r.code),
        Some("mcp.nothingToChangeLeftOut")
    );
    let said = refused.reason().english();
    assert!(
        said.contains("kilna sets the status “released” itself"),
        "{said}"
    );
}

/// A new work is proposed with its properties (v0.186): read against the
/// work as it will stand - what a new work already is drops out - except a
/// version to stand for a role, which it has none of yet.
#[test]
fn a_new_work_is_proposed_with_its_properties() {
    let (conn, _) = workspace();
    let answer = run_tool(
        &conn,
        &claude(),
        "propose_work",
        &args(json!({
            "title": "Tidewater",
            "kind": "song",
            "marks": ["for-shorts"],
            "stage": "idea",
            "vibe": { "mood": "warm" },
        })),
    )
    .unwrap();
    assert!(answer.contains("changes of marks"), "{answer}");
    assert!(
        !answer.contains("stage"),
        "the first stage is no change: {answer}"
    );
    let message = first_message_anywhere(&conn);
    let changes = message.meta["proposal"]["properties"].as_array().unwrap();
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0]["property"], "marks");

    let refused = run_tool(
        &conn,
        &claude(),
        "propose_work",
        &args(json!({ "title": "Tidewater", "kind": "song", "current": [{ "role": "lyrics", "version": 1 }] })),
    )
    .unwrap_err();
    assert_eq!(
        refused.refusal().map(|r| r.code),
        Some("mcp.propertyNeedsWork")
    );
    assert_eq!(refused.refusal().unwrap().params["key"], "current");
}

/// What it was asked for: twelve songs marked for shorts in one card. Three
/// already carry the mark: they are passed over and named, the nine are one
/// card, one click and one undo.
#[test]
fn twelve_songs_are_marked_in_one_card_and_the_marked_ones_passed_over() {
    let (conn, _) = workspace();
    let profile_id = profile::active(&conn).unwrap().unwrap().id;
    let songs: Vec<work::Work> = (1..=12)
        .map(|n| fixtures::song(&conn, &profile_id, &format!("Track {n}")))
        .collect();
    for song in &songs[..3] {
        marked(&conn, &song.id, &["for-shorts"]);
    }
    let items: Vec<Value> = songs
        .iter()
        .map(|song| json!({ "tool": "propose_work", "args": { "work": song.id, "marks": ["for-shorts"] } }))
        .collect();

    let answer = run_tool(
        &conn,
        &claude(),
        "propose_batch",
        &args(json!({ "items": items })),
    )
    .unwrap();

    assert!(answer.contains("Proposed 9 things in one card"), "{answer}");
    assert!(answer.contains("3 items were passed over"), "{answer}");
    let card = first_message_anywhere(&conn);
    let Proposal::Batch { items } =
        serde_json::from_value::<Proposal>(card.meta["proposal"].clone()).unwrap()
    else {
        panic!("a batch");
    };
    assert_eq!(items.len(), 9);
    // The card's text says what each item changes, not a heading.
    assert!(
        card.body.contains("Marks: + For shorts") || card.body.contains("**Marks:** + For shorts"),
        "{}",
        card.body
    );

    keep(&conn, &card.id, Overrides::default()).unwrap();
    for song in &songs {
        let after = work::get(&conn, &song.id).unwrap().unwrap();
        assert_eq!(after.marks, ["for-shorts"], "{}", song.title);
    }
    let offer = crate::undo::last(&conn)
        .unwrap()
        .expect("one undo for the card");
    crate::undo::undo(&conn, &offer.operation_id).unwrap();
    let still: Vec<bool> = songs
        .iter()
        .map(|song| {
            !work::get(&conn, &song.id)
                .unwrap()
                .unwrap()
                .marks
                .is_empty()
        })
        .collect();
    assert_eq!(
        still,
        [[true; 3].as_slice(), [false; 9].as_slice()].concat()
    );
}

/// Every work already as said: nothing proposed, and each item named.
#[test]
fn a_batch_with_nothing_to_change_is_refused_with_each_item_named() {
    let (conn, work_id) = workspace();
    marked(&conn, &work_id, &["for-shorts"]);
    let refused = run_tool(
        &conn,
        &claude(),
        "propose_batch",
        &args(json!({ "items": [
            { "tool": "propose_work", "args": { "work": work_id, "marks": ["for-shorts"] } },
        ] })),
    )
    .unwrap_err();
    assert_eq!(refused.refusal().map(|r| r.code), Some("mcp.batchNothing"));
    let said = refused.reason().english();
    assert!(said.contains("item 1:"), "{said}");
}

/// The agent reads back which changes were kept.
#[test]
fn the_agent_reads_which_changes_were_kept() {
    let (conn, work_id) = workspace();
    run_tool(
        &conn,
        &claude(),
        "propose_work",
        &args(json!({ "work": work_id, "marks": ["for-shorts"], "star": true })),
    )
    .unwrap();
    let (message, _) = proposed(&conn, &work_id);
    keep(
        &conn,
        &message.id,
        Overrides {
            items: Some(vec!["property:1".into()]),
            ..Overrides::default()
        },
    )
    .unwrap();

    let said = read(&conn, "proposals", json!({}));
    let entry = &said["proposals"][0];
    assert_eq!(entry["status"], "kept_in_part");
    assert_eq!(
        entry["properties"],
        json!([
            { "property": "marks", "kept": false },
            { "property": "star", "kept": true },
        ])
    );
}
