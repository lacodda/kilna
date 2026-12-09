//! The bank as a work is offered it (v0.179, FR-20 20.2).

use rusqlite::Connection;
use serde_json::{Value, json};

use super::*;
use crate::canon::NewFact;
use crate::fixtures;
use crate::minted::Minted;
use crate::work::{self, NewWork};

fn channel() -> (Connection, String, String) {
    let conn = crate::db::open_in_memory().unwrap();
    crate::profile::seed(&conn, "track-channel").unwrap();
    let profile_id = crate::profile::active(&conn).unwrap().unwrap().id;
    let card = fixtures::card(&conn, &profile_id, "channel", "The channel").id;
    (conn, profile_id, card)
}

fn item(conn: &Connection, card: &str, name: &str, data: Value) -> String {
    crate::canon::fact::create_minted(
        conn,
        NewFact {
            note_id: card.to_owned(),
            section: "bank".into(),
            body: name.to_owned(),
            data: data.as_object().cloned().unwrap(),
            ..NewFact::default()
        },
        Minted::fresh(),
    )
    .unwrap()
    .id
}

fn track(conn: &Connection, profile_id: &str, title: &str, tradition: Option<&str>) -> String {
    work::create(
        conn,
        profile_id,
        NewWork {
            kind: "track".into(),
            title: title.into(),
            meta: tradition.and_then(|name| json!({ "tradition": name }).as_object().cloned()),
            ..NewWork::default()
        },
    )
    .unwrap()
    .id
}

/// The free items come first, then what another work names before it goes
/// out, what rests on the work's day and what is locked - each saying why.
#[test]
fn a_work_is_offered_the_free_items_first_and_why_the_rest_are_not() {
    let (conn, profile_id, card) = channel();
    item(&conn, &card, "Gnawa", json!({ "locked": true }));
    let rests = item(&conn, &card, "Mande", json!({ "cooldown_months": 6 }));
    item(&conn, &card, "Fado", json!({}));
    item(
        &conn,
        &card,
        "Joik",
        json!({ "group": "Sapmi", "attributes": ["voice", "drum"] }),
    );
    let out = track(&conn, &profile_id, "Went out", Some("Joik"));
    let release = fixtures::release(&conn, &out, "youtube", Some("2026-10-05"));
    crate::release::mark_released(&conn, &release.id, None, Some("2026-10-05".into())).unwrap();
    crate::actions::canon::use_bank_item(&conn, &rests, &out, "2026-10-05").unwrap();
    let waiting = track(&conn, &profile_id, "Waiting", Some(" fado "));
    let mine = track(&conn, &profile_id, "Mine", Some("Joik"));
    fixtures::release(&conn, &mine, "youtube", Some("2026-12-01"));

    let offers = offered(&conn, &mine, "tradition").unwrap();
    let said: Vec<(&str, BankState, Option<&str>, Option<&str>)> = offers
        .iter()
        .map(|one| {
            (
                one.name.as_str(),
                one.state,
                one.until.as_deref(),
                one.claimed_by.as_ref().map(|claim| claim.work_id.as_str()),
            )
        })
        .collect();
    assert_eq!(
        said,
        [
            ("Joik", BankState::Available, None, None),
            ("Fado", BankState::Available, None, Some(waiting.as_str())),
            ("Mande", BankState::Cooldown, Some("2027-04"), None),
            ("Gnawa", BankState::Locked, None, None),
        ],
        "its own name and one a work went out with are no claim"
    );
    assert_eq!(offers[0].group.as_deref(), Some("Sapmi"));
    assert_eq!(offers[0].attributes, ["voice", "drum"]);

    // Booked past the rest, the same item is free.
    let later = track(&conn, &profile_id, "Later", None);
    fixtures::release(&conn, &later, "youtube", Some("2027-05-01"));
    let offers = offered(&conn, &later, "tradition").unwrap();
    let mande = offers.iter().find(|one| one.name == "Mande").unwrap();
    assert_eq!(mande.state, BankState::Available);

    assert!(offered(&conn, &mine, "mood").unwrap().is_empty());
}

/// What is made from a work names its item too, and is no other work.
#[test]
fn a_works_own_line_claims_nothing_from_it() {
    let (conn, profile_id, card) = channel();
    item(&conn, &card, "Fado", json!({ "cooldown_months": 6 }));
    let source = track(&conn, &profile_id, "Source", Some("Fado"));
    let made = track(&conn, &profile_id, "Made from it", Some("Fado"));
    crate::link::create(
        &conn,
        &profile_id,
        crate::link::NewLink {
            work_id: made.clone(),
            source_id: source.clone(),
            role: None,
            source_version_id: None,
        },
    )
    .unwrap();
    for id in [&source, &made] {
        let offers = offered(&conn, id, "tradition").unwrap();
        assert_eq!(offers[0].claimed_by, None);
    }
    let other = track(&conn, &profile_id, "Another", None);
    let offers = offered(&conn, &other, "tradition").unwrap();
    assert_eq!(
        offers[0].claimed_by.as_ref().map(|claim| &claim.work_id),
        Some(&source),
        "the source speaks for what is made from it"
    );
}
