//! The profile read and changed a piece at a time (v0.187, ADR 0107): a
//! skill's method, the rhythm's hours, a mark - each shown as it is and as it
//! would become, checked as the editor checks the profile, kept as one edit
//! of it that one undo takes back.

use super::*;
use crate::actions::proposal::{Overrides, apply as keep};

fn config(conn: &Connection) -> profile::config::ProfileConfig {
    let id = profile::active(conn).unwrap().unwrap().id;
    profile::config_for(conn, &id).unwrap()
}

fn piece(conn: &Connection, path: &str) -> Value {
    read(conn, "profile", json!({ "path": path }))["value"].clone()
}

fn code(refused: &crate::error::Error) -> &'static str {
    refused.refusal().map(|r| r.code).unwrap()
}

#[test]
fn the_profile_is_read_as_an_outline_and_a_piece_at_a_time() {
    let (conn, _) = workspace();

    let outline = read(&conn, "profile", json!({}));
    let marks = outline["outline"]["marks"].as_array().unwrap();
    assert!(marks.contains(&json!("for-shorts")), "{outline}");
    let rhythm = outline["outline"]["rhythm"].as_array().unwrap();
    assert!(rhythm.contains(&json!("hours")), "{outline}");

    assert_eq!(piece(&conn, "/marks/for-shorts")["key"], "for-shorts");
    assert!(
        piece(&conn, "prompts/critique/method")
            .as_str()
            .unwrap()
            .starts_with('#')
    );

    let refused = run_tool(
        &conn,
        &claude(),
        "profile",
        &args(json!({ "path": "marks/nothing" })),
    )
    .unwrap_err();
    assert_eq!(code(&refused), "profile.noSuchPath");
    assert!(
        refused.refusal().unwrap().params["known"]
            .as_str()
            .unwrap()
            .contains("for-shorts")
    );
}

/// What it was asked for: a skill's method and the rhythm's hours changed by
/// proposal - seen as it is and as it becomes, kept as one edit, taken back
/// by one undo.
#[test]
fn a_method_and_the_hours_are_proposed_kept_and_taken_back() {
    let (conn, _) = workspace();
    let method_before = piece(&conn, "prompts/critique/method");

    let answer = run_tool(
        &conn,
        &claude(),
        "propose_profile",
        &args(json!({
            "changes": [
                { "path": "prompts/critique/method", "value": "# Lyrics critic\n\nRead every line aloud first." },
                { "path": "rhythm/hours", "value": [{ "time": "10:00" }, { "days": ["sat"], "time": "08:00" }] },
            ],
            "note": "a tighter critic, Saturdays earlier",
        })),
    )
    .unwrap();

    assert!(
        answer.contains("Proposed 2 changes of the profile"),
        "{answer}"
    );
    assert!(
        answer.contains("`prompts/critique/method`, `rhythm/hours`"),
        "{answer}"
    );
    let card = first_message_anywhere(&conn);
    assert_eq!(card.meta["proposal"]["kind"], "profile");
    assert!(card.body.contains("### `rhythm/hours`"), "{}", card.body);
    assert!(
        card.body.contains("Read every line aloud first."),
        "{}",
        card.body
    );
    let changes = card.meta["proposal"]["changes"].as_array().unwrap();
    assert_eq!(changes[0]["was"], method_before);
    assert_eq!(changes[1]["was"], json!([{ "time": "12:00" }]));
    assert_eq!(
        piece(&conn, "rhythm/hours"),
        json!([{ "time": "12:00" }]),
        "nothing lands until the person says so"
    );

    let outcome = keep(&conn, &card.id, Overrides::default()).unwrap();

    assert_eq!(outcome.profile_changes, [0, 1]);
    let kept = config(&conn);
    let hours = serde_json::to_value(&kept).unwrap()["rhythm"]["hours"].clone();
    assert_eq!(
        hours,
        json!([{ "time": "10:00" }, { "days": ["sat"], "time": "08:00" }])
    );
    assert_eq!(
        piece(&conn, "prompts/critique/method"),
        "# Lyrics critic\n\nRead every line aloud first."
    );

    let offer = crate::undo::last(&conn)
        .unwrap()
        .expect("the profile's edit is offered back");
    crate::undo::undo(&conn, &offer.operation_id).unwrap();
    assert_eq!(piece(&conn, "rhythm/hours"), json!([{ "time": "12:00" }]));
    assert_eq!(piece(&conn, "prompts/critique/method"), method_before);
}

/// Kept change by change: the ticked ones, as one edit.
#[test]
fn a_profile_card_is_kept_in_part() {
    let (conn, _) = workspace();
    run_tool(
        &conn,
        &claude(),
        "propose_profile",
        &args(json!({ "changes": [
            { "path": "marks/for-shorts/label/en", "value": "Shorts next" },
            { "path": "rhythm/every_days", "value": 2 },
        ] })),
    )
    .unwrap();
    let card = first_message_anywhere(&conn);

    let outcome = keep(
        &conn,
        &card.id,
        Overrides {
            items: Some(vec!["change:1".into()]),
            ..Overrides::default()
        },
    )
    .unwrap();

    assert_eq!(outcome.profile_changes, [1]);
    assert_eq!(piece(&conn, "rhythm/every_days"), 2);
    assert_ne!(piece(&conn, "marks/for-shorts/label/en"), "Shorts next");
    let listed = read(&conn, "proposals", json!({}));
    let entry = &listed["proposals"][0];
    assert_eq!(entry["status"], "kept_in_part");
    assert_eq!(
        entry["changes"][0],
        json!({ "path": "marks/for-shorts/label/en", "kept": false })
    );
    assert_eq!(
        entry["changes"][1],
        json!({ "path": "rhythm/every_days", "kept": true })
    );
}

/// A new entry goes at the end of its list with the key its path names; an
/// entry is taken out by `null`.
#[test]
fn a_mark_is_added_and_one_taken_out() {
    let (conn, _) = workspace();
    run_tool(
        &conn,
        &claude(),
        "propose_profile",
        &args(json!({ "changes": [
            { "path": "marks/live-take", "value": { "label": { "en": "Live take" }, "colour": "info", "icon": "mic" } },
            { "path": "marks/redraw-cover", "value": null },
        ] })),
    )
    .unwrap();
    let card = first_message_anywhere(&conn);
    assert!(card.body.contains("_taken out_"), "{}", card.body);
    assert!(card.body.contains("_not there yet_"), "{}", card.body);

    keep(&conn, &card.id, Overrides::default()).unwrap();

    let keys: Vec<String> = config(&conn).marks.iter().map(|m| m.key.clone()).collect();
    assert_eq!(keys.last().map(String::as_str), Some("live-take"));
    assert!(!keys.contains(&"redraw-cover".to_owned()));
}

/// The document the changes make is held to the editor's rules, and to
/// what the profile can hold; the call is refused and says why.
#[test]
fn what_breaks_the_profile_is_refused_and_named() {
    let (conn, _) = workspace();
    let refused =
        |said: Value| run_tool(&conn, &claude(), "propose_profile", &args(said)).unwrap_err();

    // Two stages on one stop: the editor's rule.
    let broken = refused(json!({ "path": "stages/start/percent", "value": 50 }));
    assert_eq!(code(&broken), "profile.invalid");
    assert!(
        Value::from(broken.reason())
            .to_string()
            .contains("problem."),
        "the problems are named"
    );
    // A field the profile has no place for.
    let lost = refused(
        json!({ "path": "marks/priority", "value": { "key": "priority", "label": { "en": "P" }, "colour": "warn", "icon": "flag", "sparkle": true } }),
    );
    assert_eq!(code(&lost), "profile.notKept");
    assert_eq!(
        lost.refusal().unwrap().params["at"],
        "marks/priority/sparkle"
    );
    // Not a profile at all.
    assert_eq!(
        code(&refused(
            json!({ "path": "rhythm/every_days", "value": "often" })
        )),
        "profile.badShape"
    );
    // A place that is not there, a key that disagrees with its path, a
    // path given twice, and nothing to change.
    assert_eq!(
        code(&refused(
            json!({ "path": "rhythm/nowhere/hours", "value": [] })
        )),
        "profile.noSuchPath"
    );
    assert_eq!(
        code(&refused(
            json!({ "path": "marks/one", "value": { "key": "two", "label": { "en": "x" } } })
        )),
        "profile.keyNotPath"
    );
    assert_eq!(
        code(&refused(json!({ "changes": [
            { "path": "rhythm/every_days", "value": 2 },
            { "path": "/rhythm/every_days", "value": 4 },
        ] }))),
        "mcp.profileSamePath"
    );
    assert_eq!(
        code(&refused(json!({ "changes": [
            { "path": "marks/priority/label/en", "value": "Urgent" },
            { "path": "marks/priority", "value": null },
        ] }))),
        "mcp.profileOverlap"
    );
    assert_eq!(
        code(&refused(
            json!({ "path": "rhythm/hours", "value": [{ "time": "12:00" }] })
        )),
        "mcp.profileNoChange"
    );
    assert_eq!(
        code(&refused(json!({ "value": 1 }))),
        "mcp.profileChangeShape"
    );
}

/// A piece changed in the window after the card arrived: keeping it would
/// quietly undo that change, so the card is refused and names the piece.
#[test]
fn a_piece_moved_since_the_card_refuses_it() {
    let (conn, _) = workspace();
    run_tool(
        &conn,
        &claude(),
        "propose_profile",
        &args(json!({ "path": "rhythm/every_days", "value": 2 })),
    )
    .unwrap();
    let card = first_message_anywhere(&conn);
    let id = profile::active(&conn).unwrap().unwrap().id;
    let mut moved = config(&conn);
    moved.rhythm.as_mut().unwrap().every_days = 5;
    crate::actions::profile::update_config(&conn, &id, &moved).unwrap();

    let refused = keep(&conn, &card.id, Overrides::default()).unwrap_err();

    let said = Value::from(refused.reason()).to_string();
    assert!(said.contains("proposal.profileMoved"), "{said}");
    assert!(said.contains("rhythm/every_days"), "{said}");
    assert_eq!(piece(&conn, "rhythm/every_days"), 5);
}
