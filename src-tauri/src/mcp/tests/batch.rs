//! Many proposals as one card (v0.184, ADR 0104): run through the tools they
//! name, gathered, landed whole or not at all; and what became of them, read
//! back by the agent that made them.

use super::*;
use crate::actions::proposal::{Overrides, apply as keep};

/// The one chat of the client on nothing, and every message in it.
fn messages_on_nothing(conn: &Connection) -> Vec<assistant::Message> {
    let profile_id = profile::active(conn).unwrap().unwrap().id;
    let mut out = Vec::new();
    for chat in assistant::summaries(conn, &profile_id, None).unwrap() {
        if chat.work_id.is_none() {
            out.extend(
                assistant::transcript(conn, &chat.id)
                    .unwrap()
                    .unwrap()
                    .messages,
            );
        }
    }
    out
}

fn chats_on(conn: &Connection, work_id: &str) -> usize {
    let profile_id = profile::active(conn).unwrap().unwrap().id;
    assistant::summaries(conn, &profile_id, Some(work_id))
        .unwrap()
        .into_iter()
        .filter(|chat| chat.work_id.as_deref() == Some(work_id))
        .count()
}

/// Three tools over two works and none: one card in the chat named after the
/// client, on nothing, carrying each item as its own tool read it - and no
/// chat on either work, where the items would have gone one by one.
#[test]
fn a_batch_lands_as_one_card_in_the_agents_chat_and_nowhere_else() {
    let (conn, song) = workspace();
    let profile_id = profile::active(&conn).unwrap().unwrap().id;
    let other = fixtures::song(&conn, &profile_id, "Lighthouse").id;

    let answer = run_tool(
        &conn,
        &claude(),
        "propose_batch",
        &args(json!({
            "items": [
                { "tool": "propose_note", "args": { "work": "Harbour lights", "body": "The gull is the second voice." } },
                { "tool": "propose_version", "args": { "work": other, "role": "lyrics", "body": "a line\nanother" } },
                { "tool": "propose_note", "args": { "body": "A thought on nothing" } },
            ],
            "note": "One pass over the month",
        })),
    )
    .unwrap();

    assert!(answer.contains("Proposed 3 things in one card"), "{answer}");
    assert!(answer.contains("over 2 works"), "{answer}");
    assert_eq!(
        chats_on(&conn, &song),
        0,
        "nothing lands on the work by itself"
    );
    assert_eq!(chats_on(&conn, &other), 0);
    let messages = messages_on_nothing(&conn);
    assert_eq!(messages.len(), 1, "one card");
    let message = &messages[0];
    assert_eq!(message.meta["note"], "One pass over the month");
    let Proposal::Batch { items } =
        serde_json::from_value::<Proposal>(message.meta["proposal"].clone()).unwrap()
    else {
        panic!("a batch: {:?}", message.meta["proposal"]);
    };
    assert_eq!(items.len(), 3);
    assert_eq!(items[0].tool, "propose_note");
    assert_eq!(items[0].work_id.as_deref(), Some(song.as_str()));
    assert_eq!(items[0].body, "The gull is the second voice.");
    assert_eq!(items[1].work_title.as_deref(), Some("Lighthouse"));
    assert!(matches!(*items[1].proposal, Proposal::Version { .. }));
    assert_eq!(items[2].work_id, None);
    assert!(
        message.body.contains("1. propose_note - Harbour lights"),
        "{}",
        message.body
    );

    // The bell counts one thing to answer, and the history says one line.
    let lines: Vec<String> = crate::journal::list(&conn, &profile_id)
        .unwrap()
        .into_iter()
        .map(|entry| entry.action)
        .filter(|action| action.starts_with("proposal."))
        .collect();
    assert_eq!(lines, ["proposal.batch"]);
}

/// Every item is read as its own call would be, and any refused refuses the
/// batch: nothing lands, and each refused item is named by its place.
#[test]
fn a_refused_item_refuses_the_whole_batch_and_every_one_is_named() {
    let (conn, _) = workspace();
    let err = run_tool(
        &conn,
        &claude(),
        "propose_batch",
        &args(json!({ "items": [
            { "tool": "propose_note", "args": { "work": "Harbour lights", "body": "Fine" } },
            { "tool": "propose_note", "args": { "work": "No such song", "body": "Lost" } },
            { "tool": "propose_version", "args": { "work": "Harbour lights", "role": "lyrics" } },
        ] })),
    )
    .unwrap_err();

    let refusal = err.refusal().expect("refused");
    assert_eq!(refusal.code, "mcp.batchRefused", "{err}");
    assert_eq!(refusal.params["count"], 2);
    let said = err.to_string();
    assert!(said.contains("item 2:"), "{said}");
    assert!(said.contains("No such song"), "{said}");
    assert!(said.contains("item 3:"), "{said}");
    assert!(!said.contains("item 1:"), "{said}");
    assert!(messages_on_nothing(&conn).is_empty(), "nothing lands");
}

/// A batch carries proposals only: no read, no record, no batch in a batch -
/// and an item that names another space is not quietly read in this one.
#[test]
fn a_batch_carries_proposals_of_its_own_space_only() {
    let (conn, _) = workspace();
    for tool in ["catalogue", "record_release", "propose_batch"] {
        let err = run_tool(
            &conn,
            &claude(),
            "propose_batch",
            &args(json!({ "items": [ { "tool": tool, "args": {} } ] })),
        )
        .unwrap_err();
        assert!(
            err.to_string().contains("only propose_* tools"),
            "{tool}: {err}"
        );
    }
    for (items, code) in [
        (json!([]), "mcp.batchEmpty"),
        (json!("propose_note"), "mcp.batchNotArray"),
    ] {
        let err = run_tool(
            &conn,
            &claude(),
            "propose_batch",
            &args(json!({ "items": items })),
        )
        .unwrap_err();
        assert_eq!(err.refusal().map(|r| r.code), Some(code), "{err}");
    }
    // Past the most a batch carries, 500.
    let too_many: Vec<Value> = (0..=500)
        .map(|_| json!({ "tool": "propose_note", "args": { "body": "x" } }))
        .collect();
    let err = run_tool(
        &conn,
        &claude(),
        "propose_batch",
        &args(json!({ "items": too_many })),
    )
    .unwrap_err();
    assert_eq!(err.refusal().map(|r| r.code), Some("mcp.batchTooLarge"));

    let mut session = claude();
    session.space = Some(SpaceInfo {
        name: "Here".into(),
        kind: "music".into(),
        read_only_held_by: None,
        others: Vec::new(),
        neighbours: Vec::new(),
    });
    let err = run_tool(
        &conn,
        &session,
        "propose_batch",
        &args(json!({ "items": [
            { "tool": "propose_note", "args": { "body": "x", "space": "There" } },
        ] })),
    )
    .unwrap_err();
    assert!(err.to_string().contains("one batch, one space"), "{err}");
}

/// What became of an agent's proposals, newest first: waiting, kept, kept in
/// part with the items kept, turned down - another agent's left out.
#[test]
fn proposals_say_what_became_of_each_and_only_the_agents_own() {
    let (conn, song) = workspace();
    let claude = claude();
    let note = |body: &str| {
        run_tool(
            &conn,
            &claude,
            "propose_note",
            &args(json!({ "work": "Harbour lights", "body": body })),
        )
        .unwrap();
    };
    note("Turned down");
    note("Kept");
    run_tool(
        &conn,
        &claude,
        "propose_batch",
        &args(json!({ "items": [
            { "tool": "propose_note", "args": { "work": "Harbour lights", "body": "Kept of the batch" } },
            { "tool": "propose_note", "args": { "body": "Left out of the batch" } },
        ] })),
    )
    .unwrap();
    note("Waiting");
    let other = Session {
        client: Some("Another agent".into()),
        ..Session::default()
    };
    run_tool(
        &conn,
        &other,
        "propose_note",
        &args(json!({ "body": "Not Claude's" })),
    )
    .unwrap();

    let profile_id = profile::active(&conn).unwrap().unwrap().id;
    let chats = assistant::summaries(&conn, &profile_id, Some(&song)).unwrap();
    let on_song = assistant::transcript(&conn, &chats[0].id)
        .unwrap()
        .unwrap()
        .messages;
    apply::dismiss(&conn, &on_song[0].id).unwrap();
    keep(&conn, &on_song[1].id, Overrides::default()).unwrap();
    let batch = messages_on_nothing(&conn)
        .into_iter()
        .find(|m| m.meta["proposal"]["kind"] == "batch")
        .unwrap();
    keep(
        &conn,
        &batch.id,
        Overrides {
            items: Some(vec!["item:0".into()]),
            ..Overrides::default()
        },
    )
    .unwrap();

    let answer = read(&conn, "proposals", json!({}));
    assert_eq!(answer["client"], "Claude Code");
    let listed = answer["proposals"].as_array().unwrap();
    let states: Vec<&str> = listed
        .iter()
        .map(|one| one["status"].as_str().unwrap())
        .collect();
    assert_eq!(
        states,
        ["waiting", "kept_in_part", "kept", "turned_down"],
        "{answer}"
    );
    let in_part = &listed[1];
    assert_eq!(in_part["kind"], "batch");
    assert_eq!(in_part["items"][0]["kept"], true);
    assert_eq!(in_part["items"][1]["kept"], false);
    assert_eq!(in_part["items"][0]["work"], "Harbour lights");
    assert_eq!(listed[3]["work"]["title"], "Harbour lights");
    assert!(listed[3]["answered"].is_string());

    let waiting = read(&conn, "proposals", json!({ "status": "waiting" }));
    assert_eq!(waiting["total"], 1);
    let on_work = read(&conn, "proposals", json!({ "work": "Harbour lights" }));
    assert_eq!(on_work["total"], 4, "the batch is on the work by its item");
    let err = run_tool(
        &conn,
        &claude,
        "proposals",
        &args(json!({ "status": "lost" })),
    )
    .unwrap_err();
    assert!(
        err.to_string()
            .contains("waiting, kept, kept_in_part, turned_down"),
        "{err}"
    );
}
