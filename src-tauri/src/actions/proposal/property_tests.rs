//! A package that changes a work's properties (v0.185, ADR 0105; a new
//! work's too since v0.186, ADR 0106): read
//! against the work as it stands, kept each as the edit a hand makes, kept in
//! part, refused by the change the profile no longer allows, and taken back
//! with one undo.

use std::collections::BTreeSet;

use serde_json::json;

use super::*;
use crate::assistant::ASSISTANT;
use crate::assistant::apply::proposal_meta;
use crate::assistant::property::{self, PropertyChange};
use crate::{fixtures, operation, profile};

/// A chat on the work, as `propose_work` with `work` puts its card in.
fn chat_on(conn: &Connection, profile_id: &str, work_id: &str) -> String {
    assistant::create(
        conn,
        profile_id,
        assistant::NewChat {
            title: Some("Claude Code".into()),
            work_id: Some(work_id.to_owned()),
            ..assistant::NewChat::default()
        },
    )
    .unwrap()
    .id
}

/// A package holding only `properties`, and `notes` when given.
fn package(properties: Vec<PropertyChange>, notes: Vec<PackagedNote>) -> Proposal {
    Proposal::Work(Box::new(WorkPackage {
        notes,
        properties,
        ..WorkPackage::default()
    }))
}

fn propose(conn: &Connection, chat_id: &str, proposal: &Proposal) -> String {
    let meta = proposal_meta("Claude Code", proposal, None).unwrap();
    assistant::append(conn, chat_id, ASSISTANT, "Changes", meta)
        .unwrap()
        .id
}

/// What an agent said, read as `propose_work` reads it.
fn read(
    conn: &Connection,
    profile_id: &str,
    work_id: &str,
    said: Value,
) -> (Vec<PropertyChange>, Vec<crate::error::Reason>) {
    let config = profile::config_for(conn, profile_id).unwrap();
    let found = work::get(conn, work_id).unwrap().unwrap();
    property::read(conn, &config, &found, said.as_object().unwrap(), false).unwrap()
}

fn album(conn: &Connection, profile_id: &str, title: &str) -> crate::collection::Collection {
    crate::collection::create(
        conn,
        profile_id,
        crate::collection::NewCollection {
            kind: "album".into(),
            title: title.into(),
            description: None,
            meta: None,
            target_size: None,
            due_on: None,
        },
    )
    .unwrap()
}

/// Every property at once, each written as the card's own edit writes it -
/// and one undo takes every one of them back, because the package is kept as
/// one gesture.
#[test]
fn every_property_is_kept_as_a_hand_keeps_it_and_one_undo_takes_all_back() {
    let (conn, profile_id) = fixtures::workspace();
    let song = fixtures::song(&conn, &profile_id, "Harbour lights");
    let first = fixtures::version(&conn, &song.id, "lyrics", "first words");
    let second = fixtures::version(&conn, &song.id, "lyrics", "second words");
    let style_one = fixtures::version(&conn, &song.id, "style", "dark synth");
    let style_two = fixtures::version(&conn, &song.id, "style", "bright synth");
    let shelf = album(&conn, &profile_id, "Night drives");
    let before = work::get(&conn, &song.id).unwrap().unwrap();
    // Whichever lyrics stand now, the other is proposed; the same for the
    // style's main one.
    let lyrics = if before.current_version_id.as_deref() == Some(first.id.as_str()) {
        &second
    } else {
        &first
    };
    let mains = version::list(&conn, &song.id).unwrap();
    let style = if mains.iter().any(|v| v.id == style_one.id && v.is_main) {
        &style_two
    } else {
        &style_one
    };

    let (changes, left_out) = read(
        &conn,
        &profile_id,
        &song.id,
        json!({
            "title": "Harbour lights at dawn",
            "marks": ["for-shorts", "priority"],
            "tags": ["night", "sea"],
            "stage": "half",
            "vibe": { "mood": "warm", "character": "calm" },
            "star": true,
            "status": "shelved",
            "tier": { "tier": "audio", "reason": "the hook carries it alone" },
            "collection": "Night drives",
            "current": [
                { "role": "lyrics", "version": lyrics.revision },
                { "role": "style", "version": style.id }
            ]
        }),
    );
    assert!(left_out.is_empty(), "{left_out:?}");
    let keys: Vec<&str> = changes.iter().map(PropertyChange::key).collect();
    assert_eq!(
        keys,
        [
            "title",
            "marks",
            "tags",
            "stage",
            "vibe",
            "star",
            "status",
            "tier",
            "collection",
            "current",
            "current"
        ]
    );

    let chat = chat_on(&conn, &profile_id, &song.id);
    let message = propose(&conn, &chat, &package(changes, Vec::new()));
    let ops_before: BTreeSet<String> = operation::all(&conn)
        .unwrap()
        .into_iter()
        .map(|op| op.id)
        .collect();

    let outcome = apply(&conn, &message, Overrides::default()).unwrap();

    assert_eq!(outcome.properties, (0..11).collect::<Vec<u32>>());
    let after = work::get(&conn, &song.id).unwrap().unwrap();
    assert_eq!(after.title, "Harbour lights at dawn");
    assert_eq!(after.marks, ["for-shorts", "priority"]);
    assert_eq!(after.tags, ["night", "sea"]);
    assert_eq!(after.stage, 50);
    let vibe = after.vibe.clone().unwrap();
    assert_eq!(vibe.mood.as_deref(), Some("warm"));
    assert_eq!(vibe.character.as_deref(), Some("calm"));
    assert!(after.bookmarked_at.is_some());
    assert_eq!(after.status, "shelved");
    assert!(
        after.status_pinned_at.is_some(),
        "a status set by hand is held"
    );
    assert_eq!(after.tier_pinned.as_deref(), Some("audio"));
    assert_eq!(
        after.tier_pin_reason.as_deref(),
        Some("the hook carries it alone")
    );
    assert_eq!(after.collection_id.as_deref(), Some(shelf.id.as_str()));
    assert_eq!(
        after.current_version_id.as_deref(),
        Some(lyrics.id.as_str())
    );
    assert!(
        version::list(&conn, &song.id)
            .unwrap()
            .iter()
            .any(|v| v.id == style.id && v.is_main),
        "a style is made the role's main one, never the work's current"
    );

    let gestures: BTreeSet<Option<String>> = operation::all(&conn)
        .unwrap()
        .into_iter()
        .filter(|op| !ops_before.contains(&op.id))
        .map(|op| op.gesture_id)
        .collect();
    assert_eq!(gestures.len(), 1, "kept as one gesture");

    let offer = crate::undo::last(&conn)
        .unwrap()
        .expect("the package is offered back");
    crate::undo::undo(&conn, &offer.operation_id).unwrap();
    let undone = work::get(&conn, &song.id).unwrap().unwrap();
    assert_eq!(undone.title, before.title);
    assert_eq!(undone.marks, before.marks);
    assert_eq!(undone.tags, before.tags);
    assert_eq!(undone.stage, before.stage);
    assert_eq!(undone.vibe, before.vibe);
    assert_eq!(undone.bookmarked_at, before.bookmarked_at);
    assert_eq!(undone.status, before.status);
    assert_eq!(undone.status_pinned_at, before.status_pinned_at);
    assert_eq!(undone.tier_pinned, before.tier_pinned);
    assert_eq!(undone.collection_id, before.collection_id);
    assert_eq!(undone.current_version_id, before.current_version_id);
    assert_eq!(
        version::list(&conn, &song.id)
            .unwrap()
            .iter()
            .filter(|v| v.is_main)
            .map(|v| v.id.clone())
            .collect::<Vec<_>>(),
        mains
            .iter()
            .filter(|v| v.is_main)
            .map(|v| v.id.clone())
            .collect::<Vec<_>>(),
        "the main style is the one it was"
    );
}

/// Kept in part: the ticked properties are written, the others are not, and
/// the rest of the package - a note - is kept whole.
#[test]
fn kept_in_part_writes_only_the_ticked_properties_and_the_rest_of_the_package() {
    let (conn, profile_id) = fixtures::workspace();
    let song = fixtures::song(&conn, &profile_id, "Lighthouse");
    let (changes, _) = read(
        &conn,
        &profile_id,
        &song.id,
        json!({ "marks": ["for-shorts"], "stage": 75 }),
    );
    let note = PackagedNote {
        title: Some("Why".into()),
        body: "the bridge lifts".into(),
        kind: None,
        attribution: None,
    };
    let chat = chat_on(&conn, &profile_id, &song.id);
    let message = propose(&conn, &chat, &package(changes, vec![note]));

    let outcome = apply(
        &conn,
        &message,
        Overrides {
            items: Some(vec!["property:1".into(), "note:0".into()]),
            ..Overrides::default()
        },
    )
    .unwrap();

    assert_eq!(outcome.properties, [1], "the stage, second in the list");
    assert_eq!(
        outcome.notes.len(),
        1,
        "the rest of the package is kept whole"
    );
    let after = work::get(&conn, &song.id).unwrap().unwrap();
    assert_eq!(after.stage, 75);
    assert!(after.marks.is_empty(), "the unticked mark is not raised");
}

/// Marks and tags are changed against the work as it stands when kept: a
/// mark the person raised since the card came is not taken back with it.
#[test]
fn marks_are_changed_against_the_work_as_it_stands_when_kept() {
    let (conn, profile_id) = fixtures::workspace();
    let song = fixtures::song(&conn, &profile_id, "Tidewater");
    let (changes, _) = read(
        &conn,
        &profile_id,
        &song.id,
        json!({ "marks": ["for-shorts"] }),
    );
    let chat = chat_on(&conn, &profile_id, &song.id);
    let message = propose(&conn, &chat, &package(changes, Vec::new()));
    crate::actions::work::update(
        &conn,
        &song.id,
        WorkPatch {
            marks: Some(vec!["favourite".into()]),
            ..WorkPatch::default()
        },
    )
    .unwrap();

    apply(&conn, &message, Overrides::default()).unwrap();

    let after = work::get(&conn, &song.id).unwrap().unwrap();
    assert_eq!(after.marks, ["favourite", "for-shorts"]);
}

/// What the profile does not have is left out and named, what already
/// stands is no change, and nothing is guessed: a stage, a mark, a status
/// kilna derives, a tier without a reason, a collection nobody has.
#[test]
fn reading_leaves_out_unknown_words_names_them_and_drops_what_already_stands() {
    let (conn, profile_id) = fixtures::workspace();
    let song = fixtures::song(&conn, &profile_id, "Saltmarsh");
    crate::actions::work::update(
        &conn,
        &song.id,
        WorkPatch {
            marks: Some(vec!["favourite".into()]),
            ..WorkPatch::default()
        },
    )
    .unwrap();
    let (changes, left_out) = read(
        &conn,
        &profile_id,
        &song.id,
        json!({
            "title": "Saltmarsh",
            "marks": { "add": ["favourite", "no-such-mark"], "remove": ["never-raised"] },
            "stage": "nowhere",
            "status": "scored",
            "tier": { "tier": "audio" },
            "collection": "No such album",
            "current": [{ "role": "lyrics", "version": 9 }],
            "star": false
        }),
    );
    assert!(changes.is_empty(), "{changes:?}");
    let codes: Vec<&str> = left_out.iter().map(|r| r.key.as_str()).collect();
    assert_eq!(
        codes,
        [
            "refusal.property.unknownMark",
            "refusal.property.unknownStage",
            "refusal.property.derivedStatus",
            "refusal.property.tierNeedsReason",
            "refusal.property.unknownCollection",
            "refusal.property.unknownVersion",
        ]
    );
}

/// A shape kilna cannot read at all refuses the call rather than being left
/// out: the agent sent something else than it meant.
#[test]
fn a_shape_kilna_cannot_read_refuses() {
    let (conn, profile_id) = fixtures::workspace();
    let song = fixtures::song(&conn, &profile_id, "Fogbank");
    let config = profile::config_for(&conn, &profile_id).unwrap();
    for said in [
        json!({ "star": "yes" }),
        json!({ "marks": 3 }),
        json!({ "tier": "audio" }),
        json!({ "current": "lyrics" }),
    ] {
        let refused =
            property::read(&conn, &config, &song, said.as_object().unwrap(), false).unwrap_err();
        assert_eq!(
            refused.refusal().map(|r| r.code),
            Some("mcp.badProperty"),
            "{said}"
        );
    }
}

/// A change the profile stopped allowing between the card and the keep
/// refuses the package, and names why; nothing is written.
#[test]
fn a_change_the_profile_no_longer_allows_refuses_the_package() {
    let (conn, profile_id) = fixtures::workspace();
    let song = fixtures::song(&conn, &profile_id, "Undertow");
    let chat = chat_on(&conn, &profile_id, &song.id);
    let message = propose(
        &conn,
        &chat,
        &package(
            vec![
                PropertyChange::Stage {
                    was: 0,
                    becomes: 50,
                },
                PropertyChange::Status {
                    was: "draft".into(),
                    becomes: Some("scored".into()),
                },
            ],
            Vec::new(),
        ),
    );

    let refused = apply(&conn, &message, Overrides::default()).unwrap_err();

    let reason = refused.reason();
    let problems = serde_json::to_string(&Value::from(reason)).unwrap();
    assert!(
        problems.contains("refusal.property.derivedStatus"),
        "{problems}"
    );
    assert_eq!(
        work::get(&conn, &song.id).unwrap().unwrap().stage,
        0,
        "nothing is written"
    );
}

/// Handing the status back, letting the score speak and taking the work out
/// of its collection are changes too - and the undo puts each back.
#[test]
fn a_status_a_tier_and_a_collection_are_handed_back() {
    let (conn, profile_id) = fixtures::workspace();
    let song = fixtures::song(&conn, &profile_id, "Breakwater");
    let shelf = album(&conn, &profile_id, "Coastline");
    crate::actions::collection::add(&conn, &shelf.id, std::slice::from_ref(&song.id)).unwrap();
    crate::actions::work::update(
        &conn,
        &song.id,
        WorkPatch {
            status: Some("shelved".into()),
            ..WorkPatch::default()
        },
    )
    .unwrap();
    crate::actions::work::pin_tier(&conn, &song.id, "hold", "waits for a better mix").unwrap();
    let (changes, left_out) = read(
        &conn,
        &profile_id,
        &song.id,
        json!({ "status": null, "tier": null, "collection": null }),
    );
    assert!(left_out.is_empty());
    assert_eq!(changes.len(), 3);
    let chat = chat_on(&conn, &profile_id, &song.id);
    let message = propose(&conn, &chat, &package(changes, Vec::new()));

    apply(&conn, &message, Overrides::default()).unwrap();

    let after = work::get(&conn, &song.id).unwrap().unwrap();
    assert!(
        after.status_pinned_at.is_none(),
        "the status is kilna's again"
    );
    assert!(after.tier_pinned.is_none(), "the score speaks");
    assert!(after.collection_id.is_none());
    assert!(
        crate::collection::members(&conn, &shelf.id)
            .unwrap()
            .is_empty()
    );

    let offer = crate::undo::last(&conn).unwrap().unwrap();
    crate::undo::undo(&conn, &offer.operation_id).unwrap();
    let undone = work::get(&conn, &song.id).unwrap().unwrap();
    assert!(undone.status_pinned_at.is_some());
    assert_eq!(undone.tier_pinned.as_deref(), Some("hold"));
    assert_eq!(undone.collection_id.as_deref(), Some(shelf.id.as_str()));
}

/// A package on nothing makes a work with its properties (v0.186): read
/// against the work as it will stand, and kept on it in the same click.
#[test]
fn a_new_work_is_made_with_its_properties() {
    let (conn, profile_id) = fixtures::workspace();
    let chat = assistant::create(
        &conn,
        &profile_id,
        assistant::NewChat {
            title: Some("Claude Code".into()),
            ..assistant::NewChat::default()
        },
    )
    .unwrap()
    .id;
    let mut proposal = package(
        vec![
            PropertyChange::Star {
                was: false,
                becomes: true,
            },
            PropertyChange::Plan {
                was: None,
                becomes: Some("2027-02-01".into()),
            },
        ],
        Vec::new(),
    );
    if let Proposal::Work(package) = &mut proposal {
        package.title = Some("New song".into());
        package.work_kind = Some("song".into());
    }
    let message = propose(&conn, &chat, &proposal);

    let outcome = apply(&conn, &message, Overrides::default()).unwrap();

    assert!(outcome.created_work);
    assert_eq!(outcome.properties, [0, 1]);
    let made = work::get(&conn, outcome.work_id.as_deref().unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(made.title, "New song");
    assert!(made.bookmarked_at.is_some());
    let slot = crate::work_plan::of_work(&conn, &made.id).unwrap().unwrap();
    assert_eq!(slot.scheduled_at, "2027-02-01");
}
