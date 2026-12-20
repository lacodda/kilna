//! What happened outside kilna, recorded by an agent (v0.183, ADR 0103):
//! named as an agent names it, from a list or a file, refused in a space
//! another machine holds.

use super::*;
use crate::release;

/// A video of the workspace's profile with its release booked on a day.
fn booked(conn: &Connection, title: &str, day: &str) -> (String, release::Release) {
    let profile_id = profile::active(conn).unwrap().unwrap().id;
    let clip = fixtures::video(conn, &profile_id, title);
    let out = fixtures::release(conn, &clip.id, "youtube", Some(day));
    (clip.id, out)
}

/// The facts an agent says, by the work's title or the release's id, mixed:
/// each is recorded as it was named, one it cannot be is said by its place in
/// the list, and the history names the client.
#[test]
fn releases_named_by_work_or_by_id_are_recorded_and_the_rest_said_by_place() {
    let (conn, _) = workspace();
    let (_, first) = booked(&conn, "Harbour lights - the clip", "2026-10-01");
    let (_, second) = booked(&conn, "Lighthouse - the clip", "2026-10-08");

    let answer = read(
        &conn,
        "record_release",
        json!({ "releases": [
            { "work": "Harbour lights - the clip", "url": "youtu.be/aaaaaaaaaaa", "out_on": "2026-10-01" },
            { "work": "Harbour lights", "url": "https://youtu.be/ccccccccccc" },
            { "release": second.id, "url": "https://www.youtube.com/watch?v=bbbbbbbbbbb" },
            { "url": "https://youtu.be/ddddddddddd" },
        ] }),
    );

    let recorded = answer["recorded"].as_array().unwrap();
    assert_eq!(recorded.len(), 2, "{answer}");
    assert_eq!(recorded[0]["done"], "out");
    assert_eq!(recorded[0]["out_on"], "2026-10-01");
    assert_eq!(recorded[1]["done"], "linked");
    let refused = answer["refused"].as_array().unwrap();
    let places: Vec<u64> = refused
        .iter()
        .map(|one| one["index"].as_u64().unwrap())
        .collect();
    assert_eq!(places, [1, 3], "{answer}");
    assert!(
        refused[0]["reason"]
            .as_str()
            .unwrap()
            .contains("no release to record"),
        "a song goes out as what is made from it: {answer}"
    );
    assert_eq!(
        release::get(&conn, &first.id).unwrap().unwrap().status,
        release::RELEASED
    );
    let profile_id = profile::active(&conn).unwrap().unwrap().id;
    let said: Vec<crate::journal::Entry> = crate::journal::list(&conn, &profile_id)
        .unwrap()
        .into_iter()
        .filter(|entry| entry.action == "release.recorded")
        .collect();
    assert_eq!(said.len(), 1);
    assert_eq!(said[0].params["client"], "Claude Code");
}

/// A script that put the videos up writes what it put up to a file, and the
/// agent hands kilna the path: no link passes through the agent's hands to
/// be retyped. A file that is not such a list is said as one.
#[test]
fn releases_are_read_from_a_facts_file() {
    let (conn, _) = workspace();
    let (_, out) = booked(&conn, "Harbour lights - the clip", "2026-10-01");
    let dir = tempfile::tempdir().unwrap();
    let facts = dir.path().join("facts.json");
    std::fs::write(
        &facts,
        json!([{ "release": out.id, "url": "https://youtu.be/aaaaaaaaaaa", "out_on": "2026-10-01" }])
            .to_string(),
    )
    .unwrap();

    let answer = read(
        &conn,
        "record_release",
        json!({ "file": facts.display().to_string() }),
    );
    assert_eq!(answer["recorded"][0]["done"], "out", "{answer}");

    std::fs::write(&facts, "{ \"not\": \"a list\" }").unwrap();
    let wrong = run_tool(
        &conn,
        &claude(),
        "record_release",
        &args(json!({ "file": facts.display().to_string() })),
    )
    .unwrap_err();
    assert_eq!(wrong.refusal().map(|r| r.code), Some("mcp.factsUnread"));
    let missing = run_tool(
        &conn,
        &claude(),
        "record_release",
        &args(json!({ "file": dir.path().join("none.json").display().to_string() })),
    )
    .unwrap_err();
    assert_eq!(missing.refusal().map(|r| r.code), Some("mcp.fileUnread"));
    let empty = run_tool(
        &conn,
        &claude(),
        "record_release",
        &args(json!({ "releases": [] })),
    )
    .unwrap_err();
    assert_eq!(empty.refusal().map(|r| r.code), Some("mcp.factsNotArray"));
}

/// A space another machine holds is served for reading: a record there, and
/// a proposal, are refused before anything is tried, saying where it is held.
/// What only reads is served as before.
#[test]
fn a_space_held_elsewhere_refuses_what_writes_and_serves_what_reads() {
    let (conn, work_id) = workspace();
    let (_, out) = booked(&conn, "Harbour lights - the clip", "2026-10-01");
    let held = Session {
        client: Some("Claude Code".into()),
        space: Some(SpaceInfo {
            name: "Harbour".into(),
            kind: "music".into(),
            read_only_held_by: Some("the studio laptop".into()),
            others: Vec::new(),
            neighbours: Vec::new(),
        }),
        ..Session::default()
    };

    for (name, with) in [
        (
            "record_release",
            json!({ "releases": [{ "release": out.id, "url": "https://youtu.be/aaaaaaaaaaa" }] }),
        ),
        (
            "propose_note",
            json!({ "work": work_id, "body": "A thought." }),
        ),
    ] {
        let refused = run_tool(&conn, &held, name, &args(with)).unwrap_err();
        assert_eq!(refused.refusal().map(|r| r.code), Some("mcp.spaceHeld"));
        assert!(
            refused.to_string().contains("the studio laptop"),
            "{refused}"
        );
    }
    assert_eq!(release::get(&conn, &out.id).unwrap().unwrap().url, None);
    assert!(run_tool(&conn, &held, "catalogue", &args(json!({}))).is_ok());
}

/// A platform's export is read from its path, kept on the releases it
/// matches, and the answer says how each row was found and which were not.
#[test]
fn a_platforms_export_is_kept_and_its_unmatched_rows_listed() {
    let (conn, _) = workspace();
    let (_, out) = booked(&conn, "Harbour lights - the clip", "2026-10-01");
    read(
        &conn,
        "record_release",
        json!({ "releases": [{ "release": out.id, "url": "https://youtu.be/aaaaaaaaaaa", "out_on": "2026-10-01" }] }),
    );
    let dir = tempfile::tempdir().unwrap();
    let export = dir.path().join("Table data.csv");
    std::fs::write(
        &export,
        "Content,Video title,Views,Likes\n\
         aaaaaaaaaaa,Harbour lights - the clip,120,7\n\
         zzzzzzzzzzz,Somewhere else,5,0\n",
    )
    .unwrap();

    let answer = read(
        &conn,
        "record_analytics",
        json!({ "file": export.display().to_string() }),
    );
    assert_eq!(answer["kept"], 1, "{answer}");
    assert_eq!(answer["matched_by_id"], 1);
    assert_eq!(answer["unmatched_total"], 1);
    assert_eq!(answer["unmatched"][0]["video"], "zzzzzzzzzzz");
    let kept = release::get(&conn, &out.id).unwrap().unwrap();
    assert_eq!(kept.meta["analytics"]["likes"], 7.0);
}

/// A video closed on its platform after it went out: said without its link
/// again, and read back by the two tools that tell a release (v0.249).
#[test]
fn a_release_closed_since_is_recorded_and_told() {
    let (conn, _) = workspace();
    let (work_id, out) = booked(&conn, "Harbour lights - the clip", "2026-10-01");
    read(
        &conn,
        "record_release",
        json!({ "releases": [{ "release": out.id, "url": "https://youtu.be/aaaaaaaaaaa", "out_on": "2026-10-01" }] }),
    );

    let answer = read(
        &conn,
        "record_release",
        json!({ "releases": [{
            "work": work_id, "availability": "private", "since": "2026-10-20", "reason": "Mixed anew.",
        }] }),
    );
    assert_eq!(answer["recorded"][0]["done"], "availability", "{answer}");
    let told = json!({ "state": "private", "since": "2026-10-20", "reason": "Mixed anew." });
    assert_eq!(answer["recorded"][0]["availability"], told);

    let calendar = read(&conn, "calendar", json!({ "month": "2026-10" }));
    assert_eq!(calendar["releases"][0]["availability"], told, "{calendar}");
    let work = read(&conn, "work", json!({ "work": work_id }));
    assert!(
        work.to_string().contains(&told["since"].to_string()),
        "{work}"
    );

    let refused = read(
        &conn,
        "record_release",
        json!({ "releases": [{ "release": out.id, "availability": "hidden" }, { "release": out.id }] }),
    );
    assert_eq!(refused["refused"].as_array().unwrap().len(), 2, "{refused}");
}
