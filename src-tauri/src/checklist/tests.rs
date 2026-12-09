//! A package read before it is applied (v0.179).

use serde_json::{Value, json};

use super::*;
use crate::assistant::NewChat;
use crate::assistant::proposal::{PackagedItem, PackagedRelease};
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
    let package = |day: &str| Proposal::Work {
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
            kind: "youtube".into(),
            scheduled_at: Some(day.into()),
            fields: json!({ "title": "Kora" }).as_object().cloned().unwrap(),
            unknown_fields: Vec::new(),
        }],
        trials: Vec::new(),
        boards: Vec::new(),
        bank: vec![PackagedItem {
            fact_id: mande.clone(),
            name: "Mande".into(),
        }],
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
        read.quotas.rules, 3,
        "a rule of a month asks nothing of one work"
    );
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
