//! A work proposed as made from another (v0.186, ADR 0106): a short from its
//! clip with the stretches it is cut from, the idea of its cover and its day
//! in the plan, made whole by one click and taken back by one undo.

use super::*;
use crate::actions::proposal::{Overrides, apply as keep};

/// A clip `seconds` long: a stretch past its end is a stretch of nothing.
fn lasting(conn: &Connection, work_id: &str, seconds: f64) {
    crate::actions::work::update(
        conn,
        work_id,
        work::WorkPatch {
            meta: Some(
                json!({ scene::DURATION: seconds })
                    .as_object()
                    .cloned()
                    .unwrap(),
            ),
            ..work::WorkPatch::default()
        },
    )
    .unwrap();
}

fn profile_id(conn: &Connection) -> String {
    profile::active(conn).unwrap().unwrap().id
}

/// A short made from `clip` by hand, as the card's *Make … from this* makes it.
fn short_of(conn: &Connection, clip: &str) -> work::Work {
    crate::actions::work::derive(conn, clip, "short", None, None, None)
        .unwrap()
        .work
}

/// What it was asked for: a short of a clip, proposed whole - the clip it is
/// made from, two stretches of it, the idea of its cover, a day in the plan -
/// and made by one click, as the six hand gestures would have made it.
#[test]
fn a_short_is_proposed_from_its_clip_and_made_whole_by_one_click() {
    let (conn, _) = workspace();
    let clip = video(&conn);
    lasting(&conn, &clip, 95.0);

    let answer = run_tool(
        &conn,
        &claude(),
        "propose_work",
        &args(json!({
            "kind": "short",
            "from": { "work": clip },
            "cuts": [
                { "starts_at": 12, "ends_at": 41.5, "label": "the hook" },
                { "starts_at": 60, "ends_at": 75 }
            ],
            "idea": { "idea": "Low tide", "scene": "a pier at dawn", "angle": "wide" },
            "plan": "2027-01-20",
            "star": true,
        })),
    )
    .unwrap();

    assert!(
        answer.contains("made from “Harbour lights — the clip” as “"),
        "{answer}"
    );
    assert!(answer.contains("2 stretches to cut (0:12-0:41"), "{answer}");
    assert!(answer.contains("1 cover idea"), "{answer}");
    assert!(answer.contains("changes of star, plan"), "{answer}");
    let message = first_message_anywhere(&conn);
    assert!(
        message
            .body
            .starts_with("## Harbour lights — the clip (short"),
        "{}",
        message.body
    );
    assert!(
        message
            .body
            .contains("Made from “Harbour lights — the clip”"),
        "{}",
        message.body
    );
    assert!(
        message
            .body
            .contains("- “Harbour lights — the clip” 0:12-0:41.5 · the hook"),
        "{}",
        message.body
    );
    assert!(message.body.contains("Low tide"), "{}", message.body);
    let made_before = crate::link::derived(&conn, &clip).unwrap().len();
    assert_eq!(made_before, 0, "nothing lands until the person says so");

    let outcome = keep(&conn, &message.id, Overrides::default()).unwrap();

    assert!(outcome.created_work);
    let short = work::get(&conn, outcome.work_id.as_deref().unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(short.kind, "short");
    assert!(
        short.title.starts_with("Harbour lights — the clip (short"),
        "{}",
        short.title
    );
    assert!(short.ordinal.is_some(), "numbered among the clip's shorts");
    assert!(short.bookmarked_at.is_some());
    let links = crate::link::sources(&conn, &short.id).unwrap();
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].source_id, clip);
    assert_eq!(links[0].role, crate::link::DONOR);
    // The release its kind goes out through (a work has one, ADR 0051).
    let release = crate::release::of_work(&conn, &short.id).unwrap().unwrap();
    assert_eq!(release.kind, "short");
    assert!(release.scheduled_at.is_none());
    let cuts = crate::cut::for_work(&conn, &short.id).unwrap();
    assert_eq!(cuts.len(), 2);
    assert_eq!((cuts[0].starts_at, cuts[0].ends_at), (12.0, 41.5));
    assert_eq!(cuts[0].label.as_deref(), Some("the hook"));
    assert_eq!((cuts[1].starts_at, cuts[1].ends_at), (60.0, 75.0));
    let ideas = crate::cover::idea::for_work(&conn, &short.id).unwrap();
    assert_eq!(ideas.len(), 1);
    let slot = crate::work_plan::of_work(&conn, &short.id)
        .unwrap()
        .unwrap();
    assert_eq!(slot.scheduled_at, "2027-01-20");
    assert_eq!(outcome.cuts.len(), 2);
    assert_eq!(outcome.ideas.len(), 1);

    let offer = crate::undo::last(&conn)
        .unwrap()
        .expect("the short is offered back whole");
    crate::undo::undo(&conn, &offer.operation_id).unwrap();
    assert!(work::get(&conn, &short.id).unwrap().is_none());
    assert!(crate::link::derived(&conn, &clip).unwrap().is_empty());
    assert!(crate::cut::for_work(&conn, &short.id).unwrap().is_empty());
    assert!(
        crate::work_plan::of_work(&conn, &short.id)
            .unwrap()
            .is_none()
    );
}

/// A package's release of the door's kind fills the release the short is
/// made with - its day - rather than planning a second; and the day it books
/// leaves the plan's day out, said.
#[test]
fn the_door_is_filled_by_the_packaged_release_and_a_booked_day_leaves_the_plan_out() {
    let (conn, _) = workspace();
    let clip = video(&conn);

    let answer = run_tool(
        &conn,
        &claude(),
        "propose_work",
        &args(json!({
            "kind": "short",
            "title": "Low tide",
            "from": clip,
            "releases": [{ "kind": "short", "scheduled_at": "2027-02-03" }],
            "plan": "2027-02-01",
        })),
    )
    .unwrap();
    assert!(answer.contains("left out: "), "{answer}");
    assert!(answer.contains("2027-02-03"), "{answer}");

    let message = first_message_anywhere(&conn);
    assert!(
        message.body.starts_with("## Low tide · "),
        "{}",
        message.body
    );
    let outcome = keep(&conn, &message.id, Overrides::default()).unwrap();
    let short = work::get(&conn, outcome.work_id.as_deref().unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(short.title, "Low tide");
    let release = crate::release::of_work(&conn, &short.id).unwrap().unwrap();
    assert_eq!(
        release.scheduled_at.as_deref().map(|at| &at[..10]),
        Some("2027-02-03"),
        "the door, filled"
    );
    assert!(
        crate::work_plan::of_work(&conn, &short.id)
            .unwrap()
            .is_none()
    );
}

/// A batch of shorts from one clip, as a month of them is proposed: each is
/// numbered as it is kept, after the ones kept before it.
#[test]
fn shorts_of_one_clip_in_one_card_are_numbered_as_they_are_kept() {
    let (conn, _) = workspace();
    let clip = video(&conn);
    let items: Vec<Value> = [(10, 30), (40, 60), (70, 90)]
        .iter()
        .map(|(from, to)| {
            json!({ "tool": "propose_work", "args": {
                "kind": "short",
                "from": clip,
                "cuts": [{ "starts_at": from, "ends_at": to }],
            } })
        })
        .collect();

    run_tool(
        &conn,
        &claude(),
        "propose_batch",
        &args(json!({ "items": items })),
    )
    .unwrap();
    let card = first_message_anywhere(&conn);
    keep(&conn, &card.id, Overrides::default()).unwrap();

    let made = crate::link::derived(&conn, &clip).unwrap();
    assert_eq!(made.len(), 3);
    let titles: std::collections::BTreeSet<String> = made
        .iter()
        .map(|one| work::get(&conn, &one.work_id).unwrap().unwrap().title)
        .collect();
    assert_eq!(titles.len(), 3, "each its own number: {titles:?}");
    let offer = crate::undo::last(&conn)
        .unwrap()
        .expect("one undo for the card");
    crate::undo::undo(&conn, &offer.operation_id).unwrap();
    assert!(crate::link::derived(&conn, &clip).unwrap().is_empty());
}

/// Planning again moves the slot; none takes it off; each is one undo.
#[test]
fn a_day_in_the_plan_is_moved_and_taken_off_by_proposal() {
    let (conn, work_id) = workspace();
    crate::actions::work_plan::plan(
        &conn,
        crate::work_plan::NewWorkPlan {
            work_id: work_id.clone(),
            scheduled_at: "2027-01-10".into(),
            note: None,
        },
    )
    .unwrap();

    run_tool(
        &conn,
        &claude(),
        "propose_work",
        &args(json!({ "work": work_id, "plan": "2027-01-12" })),
    )
    .unwrap();
    let message = first_message(&conn, &work_id);
    let change = &message.meta["proposal"]["properties"][0];
    assert_eq!(change["property"], "plan");
    assert_eq!(change["was"], "2027-01-10");
    assert_eq!(change["becomes"], "2027-01-12");
    keep(&conn, &message.id, Overrides::default()).unwrap();
    let slots = crate::work_plan::of_work(&conn, &work_id).unwrap().unwrap();
    assert_eq!(slots.scheduled_at, "2027-01-12", "moved, not a second");

    run_tool(
        &conn,
        &claude(),
        "propose_work",
        &args(json!({ "work": work_id, "plan": null })),
    )
    .unwrap();
    let chats = assistant::summaries(&conn, &profile_id(&conn), Some(&work_id)).unwrap();
    let last = assistant::transcript(&conn, &chats[0].id)
        .unwrap()
        .unwrap()
        .messages
        .pop()
        .unwrap();
    keep(&conn, &last.id, Overrides::default()).unwrap();
    assert!(
        crate::work_plan::of_work(&conn, &work_id)
            .unwrap()
            .is_none()
    );

    let offer = crate::undo::last(&conn).unwrap().unwrap();
    crate::undo::undo(&conn, &offer.operation_id).unwrap();
    assert_eq!(
        crate::work_plan::of_work(&conn, &work_id)
            .unwrap()
            .unwrap()
            .scheduled_at,
        "2027-01-12"
    );
}

/// A work with a day of its own has no use for a slot: said, not proposed.
#[test]
fn a_work_with_its_own_day_is_not_planned() {
    let (conn, _) = workspace();
    let clip = video(&conn);
    fixtures::release(&conn, &clip, "youtube", Some("2027-03-01"));

    let refused = run_tool(
        &conn,
        &claude(),
        "propose_work",
        &args(json!({ "work": clip, "plan": "2027-02-20" })),
    )
    .unwrap_err();

    let refusal = refused.refusal().unwrap();
    assert_eq!(refusal.code, "mcp.nothingToChangeLeftOut");
    let said = Value::from(refused.reason()).to_string();
    assert!(said.contains("property.planBooked"), "{said}");
    assert!(said.contains("2027-03-01"), "{said}");
}

/// What a package says it is made from is read before anything is proposed.
#[test]
fn what_it_is_made_from_and_cut_from_is_held_to_the_rules() {
    let (conn, work_id) = workspace();
    let clip = video(&conn);
    lasting(&conn, &clip, 30.0);
    let refused = |said: Value| {
        run_tool(&conn, &claude(), "propose_work", &args(said))
            .unwrap_err()
            .refusal()
            .map(|r| r.code)
            .unwrap()
    };

    // A work is not made from what was made from it (v1.22), nor from itself.
    assert_eq!(
        refused(json!({ "work": clip, "from": clip })),
        "proposal.sourceIsOwn"
    );
    // The lab's link is the experiment's own gesture.
    assert_eq!(
        refused(json!({ "kind": "short", "from": { "work": clip, "role": "lab" } })),
        "mcp.unknownLinkRole"
    );
    // A stretch is of something.
    assert_eq!(
        refused(
            json!({ "kind": "short", "title": "Loose", "cuts": [{ "starts_at": 1, "ends_at": 2 }] })
        ),
        "mcp.cutNeedsFrom"
    );
    assert_eq!(
        refused(json!({ "work": work_id, "cuts": [{ "starts_at": 1, "ends_at": 2 }] })),
        "mcp.cutWithoutSource"
    );
    // ... and within it, as far as its length is known.
    assert_eq!(
        refused(
            json!({ "kind": "short", "from": clip, "cuts": [{ "starts_at": 20, "ends_at": 45 }] })
        ),
        "cut.pastEnd"
    );
    assert_eq!(
        refused(json!({ "kind": "short", "from": clip, "cuts": [{ "starts_at": 5 }] })),
        "mcp.cutSeconds"
    );
    // A new work has no version yet to stand for a role.
    assert_eq!(
        refused(
            json!({ "kind": "song", "title": "Fresh", "current": [{ "role": "lyrics", "version": 1 }] })
        ),
        "mcp.propertyNeedsWork"
    );
}

/// A short of two clips says which one each stretch is of.
#[test]
fn a_work_cut_from_two_sources_names_the_source_of_each_stretch() {
    let (conn, _) = workspace();
    let clip = video(&conn);
    let other = fixtures::video(&conn, &profile_id(&conn), "Night ferry").id;
    let short = short_of(&conn, &clip);
    crate::actions::link::create(
        &conn,
        crate::link::NewLink {
            work_id: short.id.clone(),
            source_id: other.clone(),
            role: None,
            source_version_id: None,
        },
    )
    .unwrap();

    let refused = run_tool(
        &conn,
        &claude(),
        "propose_work",
        &args(json!({ "work": short.id, "cuts": [{ "starts_at": 1, "ends_at": 4 }] })),
    )
    .unwrap_err();
    assert_eq!(
        refused.refusal().map(|r| r.code),
        Some("mcp.cutNeedsSource")
    );

    run_tool(
        &conn,
        &claude(),
        "propose_work",
        &args(json!({ "work": short.id, "cuts": [
            { "starts_at": 1, "ends_at": 4, "source": "Night ferry" },
            { "starts_at": 9, "ends_at": 12, "source": clip }
        ] })),
    )
    .unwrap();
    let message = first_message(&conn, &short.id);
    keep(&conn, &message.id, Overrides::default()).unwrap();
    let cuts = crate::cut::for_work(&conn, &short.id).unwrap();
    assert_eq!(cuts.len(), 2);
    assert_eq!(cuts[0].source_id, other);
    assert_eq!(cuts[1].source_id, clip);
}

/// The source it was proposed from gone by the time it is kept: refused,
/// named, and nothing made.
#[test]
fn a_source_gone_before_keeping_refuses_the_package() {
    let (conn, _) = workspace();
    let clip = video(&conn);
    run_tool(
        &conn,
        &claude(),
        "propose_work",
        &args(json!({ "kind": "short", "from": clip })),
    )
    .unwrap();
    let message = first_message_anywhere(&conn);
    crate::actions::work::discard(&conn, std::slice::from_ref(&clip)).unwrap();

    let refused = keep(&conn, &message.id, Overrides::default()).unwrap_err();

    let said = Value::from(refused.reason()).to_string();
    assert!(said.contains("proposal.sourceGone"), "{said}");
    assert!(said.contains("Harbour lights — the clip"), "{said}");
}

/// A stretch said by the lines sung in it (v1.36): the seconds are the ones
/// `timing` tells of the same work, and an end said in seconds stands.
#[test]
fn a_stretch_is_said_by_the_lines_sung_in_it() {
    let (conn, _) = workspace();
    let profile_id = profile_id(&conn);
    let song = fixtures::song(&conn, &profile_id, "Tide");
    let clip = crate::actions::work::derive(&conn, &song.id, "video", None, None, None)
        .unwrap()
        .work;
    let ask = |tool: &str, said: Value| run_tool(&conn, &claude(), tool, &args(said));
    let refused = |tool: &str, said: Value| ask(tool, said).unwrap_err().refusal().unwrap().code;
    let cut_by = |lines: Value| json!({ "kind": "short", "from": clip.id, "cuts": [lines] });

    assert_eq!(
        refused("timing", json!({ "work": clip.id })),
        "mcp.timingNone"
    );
    let root = tempfile::tempdir().unwrap();
    crate::folder::set_root(
        &conn,
        &profile_id,
        Some(&root.path().to_string_lossy()),
        "2026-10-26T00:00:00.000Z",
    )
    .unwrap();
    let config = profile::config_for(&conn, &profile_id).unwrap();
    let folder = crate::folder::locate(&conn, &config, &song)
        .unwrap()
        .path
        .unwrap();
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        std::path::Path::new(&folder).join("tide.alignment.json"),
        r#"{"offset": 2, "words": [
            {"word": "Low", "start_s": 12, "end_s": 13}, {"word": "water", "start_s": 13, "end_s": 14},
            {"word": "Salt", "start_s": 15, "end_s": 16}, {"word": "Lamps", "start_s": 18, "end_s": 20}]}"#,
    )
    .unwrap();
    fixtures::version(&conn, &song.id, "lyrics", "Low water\nSalt\nLamps\n");

    let told: Value =
        serde_json::from_str(&ask("timing", json!({ "work": clip.id })).unwrap()).unwrap();
    assert_eq!(told["offset"], 2.0);
    assert_eq!(told["lines"][1]["text"], "Salt");
    assert_eq!(told["lines"][1]["starts_at"], 13.0);

    for (lines, code) in [
        (json!({ "lines": [2, 1] }), "mcp.cutLines"),
        (json!({ "lines": 0 }), "mcp.cutLines"),
        (json!({ "lines": [1, 4] }), "mcp.cutNoSuchLine"),
    ] {
        assert_eq!(refused("propose_work", cut_by(lines)), code);
    }

    ask(
        "propose_work",
        cut_by(json!({ "lines": [1, 2], "ends_at": 14.5 })),
    )
    .unwrap();
    let meta: String = conn
        .query_row(
            "SELECT meta FROM chat_message WHERE meta LIKE '%\"cuts\"%' ORDER BY rowid DESC LIMIT 1",
            [],
            |row| row.get(0),
        )
        .unwrap();
    let meta: Value = serde_json::from_str(&meta).unwrap();
    let cut = &meta["proposal"]["cuts"][0];
    assert_eq!(cut["starts_at"], 10.0, "{meta}");
    assert_eq!(cut["ends_at"], 14.5);
}
