//! Reading for putting things out (v0.188, ADR 0108): what goes out over a
//! span of days, and the texts of many works in one call - what a script
//! that uploads or reads a corpus otherwise works out over the database.

use super::*;
use crate::release::ReleasePatch;

fn code(refused: &crate::error::Error) -> &'static str {
    refused.refusal().map(|r| r.code).unwrap()
}

fn refused(conn: &Connection, tool: &str, with: Value) -> crate::error::Error {
    run_tool(conn, &claude(), tool, &args(with)).unwrap_err()
}

/// A video booked for `day`, its clip attached, with its time and zone
/// when given.
fn booked(
    conn: &Connection,
    title: &str,
    day: &str,
    clock: Option<(&str, &str)>,
) -> (String, String) {
    let profile_id = profile::active(conn).unwrap().unwrap().id;
    let work = fixtures::video(conn, &profile_id, title);
    let made = fixtures::release(conn, &work.id, "youtube", Some(day));
    crate::actions::release::update(
        conn,
        &made.id,
        ReleasePatch {
            scheduled_time: clock.map(|(time, _)| Some(time.to_owned())),
            time_zone: clock.map(|(_, zone)| Some(zone.to_owned())),
            ..ReleasePatch::default()
        },
    )
    .unwrap();
    conn.execute(
        "INSERT INTO asset (id, profile_id, work_id, kind, path, created_at)
         VALUES (?1, ?2, ?3, 'attachment', ?4, ?5)",
        rusqlite::params![
            uuid::Uuid::new_v4().to_string(),
            profile_id,
            work.id,
            format!("C:/nowhere/{title}.mp4"),
            crate::time::now()
        ],
    )
    .unwrap();
    (work.id, made.id)
}

#[test]
fn a_month_is_read_as_what_goes_out_with_its_file_and_moment() {
    let (conn, _) = workspace();
    let (_, first) = booked(
        &conn,
        "Harbour - the clip",
        "2027-07-15",
        Some(("18:00", "America/New_York")),
    );
    booked(&conn, "Lanterns - the clip", "2027-07-28", None);
    booked(&conn, "August - the clip", "2027-08-02", None);
    for title in ["Clips", "Harbour songs"] {
        crate::actions::playlist::create(
            &conn,
            crate::playlist::NewPlaylist {
                title: title.into(),
                ..Default::default()
            },
        )
        .unwrap();
    }
    crate::actions::release::update(
        &conn,
        &first,
        ReleasePatch {
            meta: Some(
                json!({ "title": "Harbour (official video)", "playlists": ["clips", "Harbour Songs"] })
                    .as_object()
                    .cloned()
                    .unwrap(),
            ),
            ..ReleasePatch::default()
        },
    )
    .unwrap();

    let month = read(&conn, "outgoing", json!({ "month": "2027-07" }));

    assert_eq!(
        (month["from"].as_str(), month["to"].as_str()),
        (Some("2027-07-01"), Some("2027-07-31"))
    );
    assert_eq!(month["total"], 2);
    let item = &month["items"][0];
    assert_eq!(item["work_title"], "Harbour - the clip");
    assert_eq!(item["work_kind"], "video");
    assert_eq!(item["at"], "2027-07-15T22:00:00Z");
    assert_eq!(item["offset"], "-04:00");
    assert_eq!(item["takes"], "video");
    assert_eq!(item["file"], "C:/nowhere/Harbour - the clip.mp4");
    assert_eq!(
        item["release"]["meta"]["playlists"],
        json!(["Clips", "Harbour songs"]),
        "named as the playlists are called, and as a list: a name may hold a comma"
    );
    let title = item["fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|field| field["key"] == "title")
        .unwrap();
    assert_eq!(title["value"], "Harbour (official video)");
    assert!(
        item["links"]
            .as_array()
            .unwrap()
            .contains(&json!("youtube.com/watch"))
    );

    let narrowed = read(
        &conn,
        "outgoing",
        json!({ "from": "2027-07-01", "to": "2027-08-31", "works": ["August - the clip"] }),
    );
    assert_eq!(narrowed["total"], 1);
    assert_eq!(narrowed["items"][0]["work_title"], "August - the clip");
    let shorts = read(
        &conn,
        "outgoing",
        json!({ "month": "2027-07", "door": "short" }),
    );
    assert_eq!(shorts["total"], 0);
}

#[test]
fn a_span_that_says_no_days_is_refused() {
    let (conn, _) = workspace();

    for (with, expected) in [
        (json!({ "from": "2027-13-01" }), "mcp.badDay"),
        (
            json!({ "from": "2027-07-10", "to": "2027-07-01" }),
            "mcp.backwardsSpan",
        ),
        (
            json!({ "month": "2027-07", "from": "2027-07-01" }),
            "mcp.monthOrSpan",
        ),
        (json!({ "month": "July" }), "mcp.badMonth"),
        (
            json!({ "every": true, "month": "2027-07" }),
            "mcp.everyOrSpan",
        ),
        (json!({ "door": "radio" }), "mcp.unknownDoor"),
        (json!({ "works": "Harbour lights" }), "mcp.worksNotArray"),
    ] {
        assert_eq!(
            code(&refused(&conn, "outgoing", with.clone())),
            expected,
            "{with}"
        );
    }
}

#[test]
fn the_texts_of_many_works_come_in_one_call() {
    let (conn, harbour) = workspace();
    let profile_id = profile::active(&conn).unwrap().unwrap().id;
    fixtures::version(&conn, &harbour, "lyrics", "one line\ntwo lines, rewritten");
    let lanterns = fixtures::song(&conn, &profile_id, "Paper lanterns").id;
    fixtures::version(&conn, &lanterns, "lyrics", "lanterns on the water");

    let named = read(
        &conn,
        "texts",
        json!({ "works": ["Harbour lights", lanterns], "roles": ["lyrics"] }),
    );

    assert_eq!(named["total"], 2);
    let first = &named["works"][0];
    assert_eq!(first["title"], "Harbour lights");
    assert_eq!(
        first["texts"].as_array().unwrap().len(),
        1,
        "the version that stands"
    );
    assert_eq!(first["texts"][0]["body"], "one line\ntwo lines, rewritten");
    assert_eq!(first["texts"][0]["revision"], 2);
    assert_eq!(
        named["works"][1]["texts"][0]["body"],
        "lanterns on the water"
    );

    let every = read(
        &conn,
        "texts",
        json!({ "kind": "song", "roles": ["lyrics"], "revisions": true }),
    );
    let revisions: Vec<i64> = every["works"][0]["texts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|text| text["revision"].as_i64().unwrap())
        .collect();
    assert_eq!(revisions, [2, 1], "every version, newest first");
    assert_eq!(
        every["works"][0]["title"], "Harbour lights",
        "the oldest work first"
    );
    let newest = read(
        &conn,
        "texts",
        json!({ "kind": "song", "roles": ["lyrics"], "newest": true }),
    );
    assert_eq!(
        newest["works"][0]["title"], "Paper lanterns",
        "the newest work first, asked for"
    );

    let paged = read(
        &conn,
        "texts",
        json!({ "kind": "song", "limit": 1, "offset": 1 }),
    );
    assert_eq!(
        (paged["total"].as_u64(), paged["has_more"].as_bool()),
        (Some(2), Some(false))
    );
    assert_eq!(paged["works"][0]["title"], "Paper lanterns");
    assert!(
        paged["works"][0]["missing"]
            .as_array()
            .unwrap()
            .contains(&json!("style")),
        "a role with no version yet is named: {paged}"
    );
}

#[test]
fn texts_name_their_works_and_roles() {
    let (conn, _) = workspace();

    for (with, expected) in [
        (json!({}), "mcp.textsNeedWorks"),
        (
            json!({ "works": ["Harbour lights"], "kind": "song" }),
            "mcp.worksOrKind",
        ),
        (json!({ "kind": "radio play" }), "mcp.unknownKind"),
        (
            json!({ "works": ["Harbour lights"], "roles": ["chorus"] }),
            "mcp.unknownTextRole",
        ),
        (
            json!({ "works": ["Harbour lights"], "roles": "lyrics" }),
            "mcp.rolesNotArray",
        ),
        (json!({ "works": ["Nobody's song"] }), "mcp.unknownWork"),
    ] {
        assert_eq!(
            code(&refused(&conn, "texts", with.clone())),
            expected,
            "{with}"
        );
    }
}

/// A version's id names its work: a script that kept the id of the text it
/// built from reads it again by that alone.
#[test]
fn a_text_is_read_by_its_version_alone() {
    let (conn, harbour) = workspace();
    let first = crate::work::version::for_role(&conn, &harbour, "lyrics")
        .unwrap()
        .unwrap();

    let read_back = read(&conn, "text", json!({ "version": first.id }));

    assert_eq!(read_back["body"], "one line\ntwo lines");
    assert!(matches!(
        refused(&conn, "text", json!({ "version": "no-such-version" })),
        crate::error::Error::NotFound {
            entity: "version",
            ..
        }
    ));
    assert_eq!(code(&refused(&conn, "text", json!({}))), "mcp.missingArg");
}

/// Asked by a song's name, what is made from it answers too (v1.23): a clip
/// and a short carry titles of their own.
#[test]
fn a_title_keeps_what_is_called_so_and_what_is_made_from_it() {
    let (conn, _) = workspace();
    let (clip, _) = booked(&conn, "Harbour - the clip", "2027-07-15", None);
    booked(&conn, "Lanterns - the clip", "2027-07-16", None);
    let short = crate::actions::work::derive(&conn, &clip, "short", None, None, None)
        .unwrap()
        .work;
    crate::actions::work::update(
        &conn,
        &short.id,
        work::WorkPatch {
            title: Some("Three seconds of fog".into()),
            ..work::WorkPatch::default()
        },
    )
    .unwrap();
    let out = crate::release::of_work(&conn, &short.id).unwrap().unwrap();
    crate::actions::release::update(
        &conn,
        &out.id,
        ReleasePatch {
            scheduled_at: Some(Some("2027-07-17".into())),
            ..ReleasePatch::default()
        },
    )
    .unwrap();

    let named = |said: &str| {
        let told = read(&conn, "outgoing", json!({ "every": true, "title": said }));
        told["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["work_title"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        named("harbour"),
        ["Harbour - the clip", "Three seconds of fog"]
    );
    assert_eq!(named("FOG"), ["Three seconds of fog"]);
    assert!(named("no such").is_empty());
}
