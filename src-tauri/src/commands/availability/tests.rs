use rusqlite::Connection;
use serde_json::json;

use super::*;
use crate::actions::record::ReleaseFact;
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

/// A video out on `day` with its link.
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
    get(conn, &made.id)
}

fn get(conn: &Connection, id: &str) -> Release {
    release::get(conn, id).unwrap().unwrap()
}

fn handed(conn: &Connection) -> Vec<StudioItem> {
    through(conn, PLUGIN, TODAY)
        .unwrap()
        .into_iter()
        .filter(is_linked)
        .collect()
}

fn said(answer: serde_json::Value) -> Outcome {
    serde_json::from_value(json!({ "availability": answer })).unwrap()
}

#[test]
fn what_a_platform_says_is_kept_with_the_day_it_was_seen() {
    let (conn, profile_id) = space();
    let dawn = out(&conn, &profile_id, "Dawn", "2027-01-05");
    let dusk = out(&conn, &profile_id, "Dusk", "2027-01-06");

    let read = kept(
        &conn,
        &handed(&conn),
        PLUGIN,
        said(json!([
            { "release": dawn.id, "state": "private", "reason": "Goes public there on 2027-02-01." },
            { "release": dusk.id, "state": "open" },
            { "release": dusk.id, "state": "members_only" },
            { "release": "elsewhere", "state": "deleted" },
        ])),
        TODAY,
        None,
    )
    .unwrap();

    assert_eq!((read.releases, read.read), (2, 2));
    assert_eq!(read.changed.len(), 1);
    assert_eq!(read.changed[0].title, "Dawn");
    let closed = get(&conn, &dawn.id).availability.unwrap();
    assert_eq!(closed.state, ReleaseClosed::Private);
    assert_eq!(closed.since, TODAY);
    assert_eq!(
        closed.reason.as_deref(),
        Some("Goes public there on 2027-02-01.")
    );
    assert_eq!(get(&conn, &dusk.id).availability, None);
}

#[test]
fn the_reason_a_person_gave_for_closing_is_the_one_kept() {
    let (conn, profile_id) = space();
    let dawn = out(&conn, &profile_id, "Dawn", "2027-01-05");

    kept(
        &conn,
        &handed(&conn),
        PLUGIN,
        said(json!([{ "release": dawn.id, "state": "private", "reason": "Closed by its owner." }])),
        TODAY,
        Some(" Mixed anew. ".into()),
    )
    .unwrap();

    let closed = get(&conn, &dawn.id).availability.unwrap();
    assert_eq!(closed.reason.as_deref(), Some("Mixed anew."));
}

/// One taken down is still asked of - it may have been marked so by mistake -
/// but its numbers and comments are not read: nothing is there to read.
#[test]
fn one_taken_down_is_looked_for_and_not_counted() {
    let (conn, profile_id) = space();
    let dawn = out(&conn, &profile_id, "Dawn", "2027-01-05");
    kept(
        &conn,
        &handed(&conn),
        PLUGIN,
        said(json!([{ "release": dawn.id, "state": "deleted" }])),
        TODAY,
        None,
    )
    .unwrap();

    let items = handed(&conn);
    assert_eq!(items.len(), 1);
    assert!(!super::super::numbers::is_counted(&items[0]));
}
