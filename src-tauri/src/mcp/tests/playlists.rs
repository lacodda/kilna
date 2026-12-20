//! The playlists an agent reads and proposes (v0.252, ADR 0147).

use super::*;
use crate::actions;
use crate::playlist::{NewPlaylist, PlaylistKind};

fn playlist(conn: &Connection, title: &str, aside: bool) -> String {
    let new = NewPlaylist {
        title: title.into(),
        topic: Some("Mood".into()),
        rule: Some("No voice.".into()),
        aside: Some(aside),
        ..NewPlaylist::default()
    };
    actions::playlist::create(conn, new).unwrap().id
}

fn clip(conn: &Connection, space: &str, title: &str, day: &str) -> String {
    let work = fixtures::video(conn, space, title);
    fixtures::release(conn, &work.id, "youtube", Some(day)).id
}

#[test]
fn the_playlists_are_read_with_what_is_in_them_and_what_is_left_to_sort() {
    let (conn, space) = fixtures::workspace();
    let quiet = playlist(&conn, "Deep Work", false);
    playlist(&conn, "Old Days", true);
    let one = clip(&conn, &space, "One", "2026-01-05");
    clip(&conn, &space, "Two", "2026-02-05");
    actions::playlist::add(&conn, &quiet, &one).unwrap();

    let all = read(&conn, "playlists", json!({}));
    assert_eq!(
        all["playlists"],
        json!([{
            "id": quiet, "title": "Deep Work", "kind": "theme", "topic": "Mood",
            "rule": "No voice.", "order": "oldest", "releases": 1
        }])
    );
    assert_eq!(
        (&all["set_aside"], &all["unsorted"]),
        (&json!(1), &json!(1))
    );
    let aside = read(&conn, "playlists", json!({ "aside": true }));
    assert_eq!(aside["playlists"][0]["title"], "Old Days");
    assert_eq!(aside["playlists"][0]["aside"], true);

    let whole = read(&conn, "playlists", json!({ "playlist": "deep work" }));
    assert_eq!(whole["playlist"]["id"], json!(quiet));
    assert_eq!(whole["releases"][0]["release"], json!(one));
    assert_eq!(whole["releases"][0]["day"], "2026-01-05");
    let left = read(&conn, "playlists", json!({ "unsorted": true }));
    assert_eq!(left["total"], 1);
    assert_eq!(left["releases"][0]["title"], "Two");

    let refused = run_tool(
        &conn,
        &claude(),
        "playlists",
        &args(json!({ "playlist": "No such" })),
    )
    .unwrap_err();
    assert!(refused.to_string().contains("Deep Work"), "{refused}");
}

/// Ninety songs over eight playlists are one card, and what cannot be read of
/// it is told to the agent that wrote it.
#[test]
fn playlists_are_proposed_as_one_card_and_kept_from_it() {
    let (conn, space) = fixtures::workspace();
    playlist(&conn, "Deep Work", false);
    clip(&conn, &space, "One", "2026-01-05");
    let propose = |entries: Value| {
        run_tool(
            &conn,
            &claude(),
            "propose_playlists",
            &args(json!({ "playlists": entries, "note": "Sorted by mood." })),
        )
    };
    let answer = propose(json!([
        { "title": "Everything here", "kind": "everything", "add": ["One"] },
        { "playlist": "Deep Work", "add": ["One", "Nobody"] },
    ]))
    .unwrap();
    let answer: Value = serde_json::from_str(&answer).unwrap();
    assert_eq!(answer["proposed"], 2);
    assert_eq!(answer["new"], 1);
    assert_eq!(answer["put_in"], 2);
    assert_eq!(
        answer["left_out"],
        json!(["“Deep Work”: There is no release “Nobody”."])
    );
    assert_eq!(crate::playlist::list(&conn, &space).unwrap().len(), 1);

    let message = first_message_anywhere(&conn);
    assert!(
        message.body.contains("### Everything here (new)"),
        "{}",
        message.body
    );
    assert!(
        message.body.contains("- What it is for: Everything"),
        "{}",
        message.body
    );
    assert!(
        message.body.contains("- Goes in (1): One"),
        "{}",
        message.body
    );
    let outcome =
        actions::proposal::apply(&conn, &message.id, actions::proposal::Overrides::default())
            .unwrap();
    assert_eq!(outcome.playlists.len(), 2);
    let kept = crate::playlist::views(&conn, &space).unwrap();
    assert_eq!(kept[1].playlist.kind, PlaylistKind::Everything);
    assert!(kept.iter().all(|one| one.items.len() == 1));

    // Said again, there is nothing to change; nonsense is refused with why.
    let code = |entries: Value| propose(entries).unwrap_err().refusal().unwrap().code;
    assert_eq!(
        code(json!([{ "playlist": "Deep Work", "add": ["One"] }])),
        "mcp.nothingToChange"
    );
    assert_eq!(
        code(json!([{ "playlist": "No such" }])),
        "mcp.playlistsNothing"
    );
    assert_eq!(code(json!("Deep Work")), "playlist.noPlaylists");
}

/// An agent reads where the space and the channel differ, from the last
/// reading the person made.
#[test]
fn where_the_channel_differs_is_read_from_the_last_reading() {
    use crate::playlist::channel::{Reading, keep_reading};
    let (conn, space) = fixtures::workspace();
    let quiet = playlist(&conn, "Deep Work", false);
    playlist(&conn, "Night Roads", false);
    let one = clip(&conn, &space, "One", "2026-01-05");
    let ask = || {
        run_tool(
            &conn,
            &claude(),
            "playlists",
            &args(json!({ "channel": true })),
        )
    };
    assert!(ask().unwrap_err().to_string().contains("Read the channel"));

    let there = json!([{
        "id": "PLw", "url": "https://video.example/list/PLw", "title": "Deep Work",
        "description": "", "state": "open",
        "items": [{ "url": "https://video.example/one", "title": "One", "release": one }]
    }]);
    let reading = Reading {
        plugin: "kilna-plugin-test".into(),
        read_at: "2026-12-20T10:00:00Z".into(),
        playlists: serde_json::from_value(there).unwrap(),
        prices: std::collections::BTreeMap::new(),
    };
    keep_reading(&conn, &space, &reading).unwrap();

    let answer: Value = serde_json::from_str(&ask().unwrap()).unwrap();
    let channel = &answer["channels"][0];
    assert_eq!(channel["plugin"], "kilna-plugin-test");
    assert_eq!(
        channel["differ"][0],
        json!({
            "playlist": quiet, "title": "Deep Work", "url": "https://video.example/list/PLw",
            "only_there": ["One"]
        })
    );
    assert_eq!(channel["differ"][1]["only_in"], "kilna");
}
