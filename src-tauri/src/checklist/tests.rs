//! A package read before it is applied (v0.179).

use serde_json::{Value, json};

use super::*;
use crate::assistant::NewChat;
use crate::assistant::proposal::{PackagedItem, PackagedRelease, WorkPackage};
use crate::canon::NewFact;
use crate::fixtures;
use crate::minted::Minted;

/// A new work is read as it would stand, before there is one: its texts and
/// what its release goes out under against the rules of each work, the items
/// it takes on the day it books, the spent words of its title. Nothing is
/// written by asking.
#[test]
fn a_new_work_is_read_before_it_is_made() {
    let conn = crate::db::open_in_memory().unwrap();
    crate::profile::seed(&conn, "track-channel").unwrap();
    let profile_id = crate::profile::active(&conn).unwrap().unwrap().id;
    let card = fixtures::card(&conn, &profile_id, "channel", "The channel").id;
    let fact = |section: &str, body: &str, data: Value| {
        crate::canon::fact::create_minted(
            &conn,
            NewFact {
                note_id: card.clone(),
                section: section.into(),
                body: body.into(),
                data: data.as_object().cloned().unwrap(),
                ..NewFact::default()
            },
            Minted::fresh(),
        )
        .unwrap()
        .id
    };
    for (label, field) in [
        ("Prompt length", "suno_prompt"),
        ("Release title", "youtube.title"),
        ("Work title", "title"),
    ] {
        fact(
            "quotas",
            label,
            json!({ "field": field, "metric": "char_len", "op": "min", "value": 12 }),
        );
    }
    fact(
        "quotas",
        "Over a month",
        json!({ "field": "title", "metric": "unique_count", "op": "min", "value": 9,
                "scope": "collection_period" }),
    );
    let used = json!({ "cooldown_months": 6, "last_used_at": "2026-10-05" });
    let mande = fact("bank", "Mande", used.clone());
    fact("bank", "Fado", used);
    crate::register::create(
        &conn,
        &profile_id,
        crate::register::NewTerm {
            word: "dawn".into(),
            strictness: Some(crate::register::Strictness::Limit),
            scope: TermScope::Title,
            ..crate::register::NewTerm::default()
        },
    )
    .unwrap();
    let package = |day: &str| {
        Proposal::Work(Box::new(WorkPackage {
            vibe: None,
            title: Some("Kora at dawn".into()),
            work_kind: Some("track".into()),
            fields: json!({ "tradition": "fado" }).as_object().cloned().unwrap(),
            unknown_fields: Vec::new(),
            versions: vec![PackagedVersion {
                role: "suno_prompt".into(),
                body: "kora".into(),
                label: None,
                from: None,
            }],
            score: None,
            notes: Vec::new(),
            scenes: Vec::new(),
            releases: vec![PackagedRelease {
                was: None,
                kind: "youtube".into(),
                scheduled_at: Some(day.into()),
                scheduled_time: None,
                time_zone: None,
                fields: json!({ "title": "Kora" }).as_object().cloned().unwrap(),
                unknown_fields: Vec::new(),
                unknown_playlists: Vec::new(),
            }],
            trials: Vec::new(),
            boards: Vec::new(),
            bank: vec![PackagedItem {
                fact_id: mande.clone(),
                name: "Mande".into(),
            }],
            properties: Vec::new(),
            properties_left_out: Vec::new(),
            from: None,
            cuts: Vec::new(),
            ideas: Vec::new(),
            ideas_dropped: Vec::new(),
        }))
    };
    let on_nothing = crate::assistant::create(&conn, &profile_id, NewChat::default()).unwrap();
    let labels = |read: &ProposalCheck| -> Vec<String> {
        read.quotas
            .findings
            .iter()
            .map(|found| found.label.clone())
            .collect()
    };

    let read = check(&conn, &on_nothing, &package("2026-12-01")).unwrap();
    assert_eq!(
        read.quotas.rules, 4,
        "the rules of a work, and the one of the month it books"
    );
    // The month is eight titles short with this one and nine without it: a
    // breach the package makes smaller is not the package's.
    assert_eq!(labels(&read), ["Prompt length", "Release title"]);
    let taken: Vec<(&str, Option<&str>)> = read
        .bank
        .iter()
        .map(|one| (one.item.as_str(), one.until.as_deref()))
        .collect();
    assert_eq!(
        taken,
        [("Mande", Some("2027-04")), ("Fado", Some("2027-04"))],
        "the one it names and the one its field calls"
    );
    assert_eq!(read.register.len(), 1, "{:?}", read.register);
    assert_eq!(read.register[0].word, "dawn");

    let later = check(&conn, &on_nothing, &package("2027-05-01")).unwrap();
    assert!(later.bank.is_empty(), "rested by then: {:?}", later.bank);

    let works: i64 = conn
        .query_row("SELECT count(*) FROM work", [], |row| row.get(0))
        .unwrap();
    assert_eq!(works, 0);

    // On a work that is there, its own words count where the package is
    // silent, and its title is not the package's to answer for.
    let there = fixtures::work(&conn, &profile_id, "track", "Dawn");
    let on_it = crate::assistant::create(
        &conn,
        &profile_id,
        NewChat {
            work_id: Some(there.id.clone()),
            ..NewChat::default()
        },
    )
    .unwrap();
    let read = check(&conn, &on_it, &package("2026-12-01")).unwrap();
    assert_eq!(
        labels(&read),
        ["Prompt length", "Release title", "Work title"]
    );
    assert!(read.register.is_empty(), "{:?}", read.register);

    let version = Proposal::Version {
        role: "suno_prompt".into(),
        label: None,
        from: None,
    };
    assert_eq!(
        check(&conn, &on_nothing, &version)
            .unwrap_err()
            .refusal()
            .unwrap()
            .code,
        "proposal.nothingToCheck"
    );
}

/// A space of one channel, its card and a way to put a fact on it.
fn channel() -> (rusqlite::Connection, String, String) {
    let conn = crate::db::open_in_memory().unwrap();
    crate::profile::seed(&conn, "track-channel").unwrap();
    let profile_id = crate::profile::active(&conn).unwrap().unwrap().id;
    let card = fixtures::card(&conn, &profile_id, "channel", "The channel").id;
    (conn, profile_id, card)
}

fn fact(conn: &rusqlite::Connection, card: &str, section: &str, body: &str, data: Value) -> String {
    crate::canon::fact::create_minted(
        conn,
        NewFact {
            note_id: card.to_owned(),
            section: section.into(),
            body: body.into(),
            data: data.as_object().cloned().unwrap(),
            ..NewFact::default()
        },
        Minted::fresh(),
    )
    .unwrap()
    .id
}

/// A track of `genre` booked for a day.
fn track(
    conn: &rusqlite::Connection,
    profile_id: &str,
    title: &str,
    genre: &str,
    day: &str,
) -> Work {
    let work = fixtures::work(conn, profile_id, "track", title);
    conn.execute(
        "UPDATE work SET meta = json_object('genre', ?1) WHERE id = ?2",
        rusqlite::params![genre, work.id],
    )
    .unwrap();
    fixtures::release(conn, &work.id, "youtube", Some(day));
    crate::work::get(conn, &work.id).unwrap().unwrap()
}

/// A package is read against the month it stands in (v0.180): a breach it
/// brings is said, one that stood before it is not, and neither is one of
/// another month.
#[test]
fn a_package_answers_for_what_it_does_to_its_month() {
    let (conn, profile_id, card) = channel();
    fact(
        &conn,
        &card,
        "quotas",
        "A genre twice a month",
        json!({ "field": "genre", "metric": "count_per_value", "op": "max", "value": 2,
                "scope": "collection_period" }),
    );
    for (title, genre, day) in [
        ("One", "Dub", "2026-12-03"),
        ("Two", "Dub", "2026-12-05"),
        ("Three", "House", "2026-12-07"),
        ("Four", "House", "2026-12-09"),
        ("Five", "House", "2026-12-11"),
    ] {
        track(&conn, &profile_id, title, genre, day);
    }
    let sixth = track(&conn, &profile_id, "Six", "Ambient", "2026-12-13");
    let chat = crate::assistant::create(
        &conn,
        &profile_id,
        NewChat {
            work_id: Some(sixth.id.clone()),
            ..NewChat::default()
        },
    )
    .unwrap();
    let becoming = |genre: &str| {
        Proposal::Work(Box::new(WorkPackage {
            vibe: None,
            title: None,
            work_kind: None,
            fields: json!({ "genre": genre }).as_object().cloned().unwrap(),
            unknown_fields: Vec::new(),
            versions: Vec::new(),
            score: None,
            notes: Vec::new(),
            scenes: Vec::new(),
            releases: Vec::new(),
            trials: Vec::new(),
            boards: Vec::new(),
            bank: Vec::new(),
            properties: Vec::new(),
            properties_left_out: Vec::new(),
            from: None,
            cuts: Vec::new(),
            ideas: Vec::new(),
            ideas_dropped: Vec::new(),
        }))
    };
    let values = |genre: &str| -> Vec<(String, f64)> {
        check(&conn, &chat, &becoming(genre))
            .unwrap()
            .quotas
            .findings
            .into_iter()
            .map(|found| (found.value.unwrap(), found.measured))
            .collect()
    };
    // House is over without it; that is the month's news, not the package's.
    assert_eq!(values("Techno"), []);
    assert_eq!(values("dub").len(), 1, "a third one of two allowed");
    let worse = values("House");
    assert_eq!(worse.len(), 1, "{worse:?}");
    assert!(
        (worse[0].1 - 4.0).abs() < f64::EPSILON,
        "made worse: {worse:?}"
    );

    // The same package on a day of January meets an empty month.
    conn.execute(
        "UPDATE release SET scheduled_at = '2027-01-13' WHERE work_id = ?1",
        [&sixth.id],
    )
    .unwrap();
    assert_eq!(values("House"), []);
}

/// Two works of one month that take the same resting item: free to each of
/// them alone, and said of the second by the name of the first.
#[test]
fn one_item_taken_by_two_works_of_a_proposal_is_said() {
    let (conn, profile_id, card) = channel();
    let mande = fact(
        &conn,
        &card,
        "bank",
        "Mande",
        json!({ "cooldown_months": 6 }),
    );
    fact(&conn, &card, "bank", "Anything goes", json!({}));
    let one = track(&conn, &profile_id, "One", "Dub", "2026-12-03");
    let two = track(&conn, &profile_id, "Two", "Dub", "2026-12-17");
    let three = track(&conn, &profile_id, "Three", "Dub", "2026-12-20");
    let item = |work: &Work, tradition: &str, bank: &[&String]| MonthItem {
        work_id: work.id.clone(),
        work_title: work.title.clone(),
        title: None,
        fields: json!({ "tradition": tradition })
            .as_object()
            .cloned()
            .unwrap(),
        versions: Vec::new(),
        bank: bank.iter().map(|id| (*id).clone()).collect(),
    };
    let read = month_check(
        &conn,
        None,
        Some("2026-12".into()),
        &[
            item(&one, "", &[&mande]),
            item(&two, "mande", &[]),
            item(&three, "anything goes", &[]),
        ],
    )
    .unwrap();
    let said: Vec<_> = read
        .bank
        .iter()
        .map(|one| (one.title.as_str(), one.state, one.also.as_deref()))
        .collect();
    assert_eq!(said, [("Two", BankState::Available, Some("One"))]);
}
