use std::collections::BTreeSet;

use rusqlite::Connection;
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

/// A video out on `day` through the plugin, its link kept.
fn out(conn: &Connection, profile_id: &str, title: &str, day: &str) -> Release {
    let work = fixtures::video(conn, profile_id, title);
    let made = fixtures::release(conn, &work.id, "youtube", Some(day));
    record::releases(
        conn,
        PLUGIN,
        &[ReleaseFact {
            release_id: made.id.clone(),
            url: Some(format!("https://youtu.be/{}", title.to_lowercase())),
            out_on: Some(day.to_owned()),
            ..ReleaseFact::default()
        }],
    )
    .unwrap();
    release::get(conn, &made.id).unwrap().unwrap()
}

fn items(conn: &Connection) -> Vec<StudioItem> {
    through(conn, PLUGIN, TODAY)
        .unwrap()
        .into_iter()
        .filter(is_counted)
        .collect()
}

fn outcome(value: serde_json::Value) -> Outcome {
    serde_json::from_value(value).unwrap()
}

fn gestures_since(conn: &Connection, before: &BTreeSet<String>) -> BTreeSet<Option<String>> {
    crate::operation::all(conn)
        .unwrap()
        .into_iter()
        .filter(|op| !before.contains(&op.id))
        .map(|op| op.gesture_id)
        .collect()
}

fn operations(conn: &Connection) -> BTreeSet<String> {
    crate::operation::all(conn)
        .unwrap()
        .into_iter()
        .map(|op| op.id)
        .collect()
}

#[test]
fn a_look_keeps_what_the_plugin_found_and_shows_the_rest_by_title() {
    let (conn, profile_id) = space();
    let dawn = out(&conn, &profile_id, "Dawn", "2027-01-10");
    let dusk = out(&conn, &profile_id, "Dusk", "2027-01-11");
    let items = items(&conn);
    let before = operations(&conn);

    let run = kept(
        &conn,
        &items,
        PLUGIN,
        &LOOKED,
        outcome(json!({
            "pins": [
                { "release": dawn.id, "how": "post", "text": "Listen loud." },
                { "release": dusk.id, "how": "found", "text": "Thank you.", "comment": "C1",
                  "meta": { "video": "dusk", "pin": { "id": "C1", "text": "Thank you." } } },
                { "release": "elsewhere", "how": "post", "text": "Not handed" },
                { "release": dawn.id, "how": "posted", "text": "Not a look's word" }
            ],
            "left": [{ "title": "Noon", "why": "Not public yet" }],
            "message": "To post: 1."
        })),
    )
    .unwrap();

    assert_eq!(run.releases, 2);
    let said: Vec<(&str, &str, &str)> = run
        .pins
        .iter()
        .map(|pin| (pin.release.as_str(), pin.title.as_str(), pin.how.as_str()))
        .collect();
    assert_eq!(
        said,
        [
            (dawn.id.as_str(), "Dawn", "post"),
            (dusk.id.as_str(), "Dusk", "found")
        ],
        "one under a release not handed, or said wrong, is passed over"
    );
    assert_eq!(run.kept, 1);
    let dusk = release::get(&conn, &dusk.id).unwrap().unwrap();
    assert_eq!(
        dusk.meta[PLUGIN]["pin"],
        json!({ "id": "C1", "text": "Thank you." })
    );
    let dawn = release::get(&conn, &dawn.id).unwrap().unwrap();
    assert!(
        dawn.meta
            .get(PLUGIN)
            .is_none_or(|own| own.get("pin").is_none()),
        "one only looked at keeps nothing"
    );
    assert_eq!(run.left.len(), 1);
    assert_eq!(run.message.as_deref(), Some("To post: 1."));
    assert_eq!(gestures_since(&conn, &before).len(), 1);
}

#[test]
fn what_went_up_is_kept_as_one_gesture() {
    let (conn, profile_id) = space();
    let dawn = out(&conn, &profile_id, "Dawn", "2027-01-10");
    let dusk = out(&conn, &profile_id, "Dusk", "2027-01-11");
    let items = items(&conn);
    let before = operations(&conn);

    let run = kept(
        &conn,
        &items,
        PLUGIN,
        &PUT,
        outcome(json!({
            "pins": [
                { "release": dawn.id, "how": "posted", "text": "Listen loud.", "comment": "Cnew",
                  "url": "https://example.com/Cnew",
                  "meta": { "pin": { "id": "Cnew", "text": "Listen loud." } } },
                { "release": dusk.id, "how": "changed", "text": "New words.", "comment": "C1",
                  "meta": { "pin": { "id": "C1", "text": "New words." } } }
            ]
        })),
    )
    .unwrap();

    assert_eq!(run.kept, 2);
    assert_eq!(run.pins[0].url.as_deref(), Some("https://example.com/Cnew"));
    let gestures = gestures_since(&conn, &before);
    assert_eq!(gestures.len(), 1, "one undo takes them back");
    assert!(gestures.iter().all(Option::is_some));
    assert_eq!(
        release::get(&conn, &dusk.id).unwrap().unwrap().meta[PLUGIN]["pin"]["text"],
        "New words."
    );
}
