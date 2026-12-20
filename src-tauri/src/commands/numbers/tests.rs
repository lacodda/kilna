use std::collections::BTreeSet;

use serde_json::json;

use super::*;
use crate::actions::record::{self, ReleaseFact};
use crate::fixtures;
use crate::release::{self, Release};

const TODAY: &str = "2027-01-15";
const PLUGIN: &str = "kilna-plugin-test";

/// A space whose video door goes out through the test plugin.
fn space() -> (Connection, String) {
    let (conn, profile_id) = fixtures::workspace();
    let mut config = crate::profile::config_for(&conn, &profile_id).unwrap();
    for kind in &mut config.work_kinds {
        for door in &mut kind.release_kinds {
            if door.key == "youtube" {
                door.publisher = Some(PLUGIN.to_owned());
            }
        }
    }
    crate::profile::update_config(&conn, &profile_id, &config).unwrap();
    (conn, profile_id)
}

/// A video planned for `day`, its link kept: out on that day, or booked.
fn linked(conn: &Connection, profile_id: &str, title: &str, day: &str, out: bool) -> Release {
    let work = fixtures::video(conn, profile_id, title);
    let made = fixtures::release(conn, &work.id, "youtube", Some(day));
    record::releases(
        conn,
        PLUGIN,
        &[ReleaseFact {
            release_id: made.id.clone(),
            url: Some(format!("https://youtu.be/{}", title.to_lowercase())),
            out_on: out.then(|| day.to_owned()),
            ..ReleaseFact::default()
        }],
    )
    .unwrap();
    release::get(conn, &made.id).unwrap().unwrap()
}

#[test]
fn only_releases_out_with_their_link_are_read() {
    let (conn, profile_id) = space();
    let out = linked(&conn, &profile_id, "Dawn", "2027-01-10", true);
    let booked = linked(&conn, &profile_id, "Dusk", "2027-02-10", false);
    let work = fixtures::video(&conn, &profile_id, "Noon");
    let unlinked = fixtures::release(&conn, &work.id, "youtube", Some("2027-01-05"));
    release::update(
        &conn,
        &unlinked.id,
        release::ReleasePatch {
            status: Some(release::RELEASED.to_owned()),
            ..Default::default()
        },
    )
    .unwrap();

    let counted: Vec<String> = through(&conn, PLUGIN, TODAY)
        .unwrap()
        .into_iter()
        .filter(is_counted)
        .map(|item| item.release.id)
        .collect();

    assert_eq!(
        counted,
        vec![out.id],
        "{} is booked, Noon has no link",
        booked.id
    );
}

#[test]
fn numbers_read_are_kept_beside_the_reading_before_and_say_where_from() {
    let (conn, profile_id) = space();
    let dawn = linked(&conn, &profile_id, "Dawn", "2027-01-10", true);
    let earlier = crate::analytics::with_numbers(
        &dawn.meta,
        &BTreeMap::from([("views".to_owned(), 900.0), ("ctr".to_owned(), 4.5)]),
        "2027-01-01T10:00:00.000Z",
        crate::analytics::FROM_EXPORT,
    );
    release::update(
        &conn,
        &dawn.id,
        release::ReleasePatch {
            meta: Some(earlier),
            ..Default::default()
        },
    )
    .unwrap();
    let items: Vec<StudioItem> = through(&conn, PLUGIN, TODAY)
        .unwrap()
        .into_iter()
        .filter(is_counted)
        .collect();
    let before: BTreeSet<String> = crate::operation::all(&conn)
        .unwrap()
        .into_iter()
        .map(|op| op.id)
        .collect();

    let outcome: Outcome = serde_json::from_value(json!({
        "numbers": [
            { "release": dawn.id, "values": {
                "views": 1500, "likes": 30, "watch_hours": 12.5, "shares": 4
            } },
            { "release": "elsewhere", "values": { "views": 1 } }
        ],
        "left": [{ "title": "Dusk", "why": "not on the channel", "release": "r9" }],
        "message": "Read 1 video."
    }))
    .unwrap();
    let read = kept(&conn, &items, PLUGIN, outcome, TODAY).unwrap();

    assert_eq!(read.releases, 1);
    assert_eq!(read.kept, 1, "a release it was not handed is passed over");
    assert_eq!(read.left[0].why, "not on the channel");
    assert_eq!(read.message.as_deref(), Some("Read 1 video."));
    let after = release::get(&conn, &dawn.id).unwrap().unwrap();
    let numbers = &after.meta["analytics"];
    assert_eq!(numbers["views"], json!(1500.0));
    assert_eq!(numbers["watch_hours"], json!(12.5));
    assert_eq!(numbers["from"], json!(PLUGIN));
    assert!(numbers.get("shares").is_none(), "a key kilna does not keep");
    assert!(
        numbers.get("ctr").is_none(),
        "a number this reading did not read stays with the reading that did"
    );
    assert_eq!(numbers["history"][0]["views"], json!(900.0));
    assert_eq!(numbers["history"][0]["ctr"], json!(4.5));
    let gestures: BTreeSet<Option<String>> = crate::operation::all(&conn)
        .unwrap()
        .into_iter()
        .filter(|op| !before.contains(&op.id))
        .map(|op| op.gesture_id)
        .collect();
    assert_eq!(gestures.len(), 1, "one undo takes the reading back");
}
