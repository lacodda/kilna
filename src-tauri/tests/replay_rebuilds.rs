//! The property the operations log exists for: a workspace is the sum of its
//! operations.
//!
//! Playing the log into an empty database has to produce the same rows — not
//! similar ones. A missing operation is invisible when it is not written, and
//! this is the only check that sees it: the rebuilt database simply comes out
//! different.
//!
//! Comparison is over the live tables, read as text, column by column. The log
//! itself is excluded — the replay writes no operations of its own, and a log
//! that recorded its own replay would double on every rebuild.
//!
//! One value is normalised before comparing: a profile's id, which
//! `profile::seed` mints per workspace. Two copies of the same builtin profile
//! carry different ids and the same key, so an id is compared as the key it
//! belongs to. Comparing the raw ids fails on every rebuild while proving
//! nothing about the log — which is what it did the first time this ran.

use rusqlite::Connection;
use rusqlite::types::ValueRef;
use serde_json::{Map, Value, json};

use kilna_lib::profile::follow::Words;
use kilna_lib::profile::rebase::Onto;
use kilna_lib::{actions, fixtures, operation, profile, release, replay, undo, work};

/// Tables a rebuilt workspace has to match on. Everything the person's work
/// lives in; nothing about this machine or this conversation.
const COMPARED: [&str; 23] = [
    "canon_fact",
    "canon_link",
    "work",
    "work_version",
    "work_score",
    "release",
    "note",
    "collection",
    "work_link",
    "scene",
    "focus_note",
    "comment",
    "cover_idea",
    "trial",
    "board_card",
    "time_off",
    "work_plan",
    "take",
    "mixtape",
    "margin_note",
    "gathered_dismissal",
    "pairing",
    "tombstone",
];

fn shipped(key: &str) -> profile::BuiltinProfile {
    profile::shipped_profile(key).unwrap().unwrap()
}

/// Every profile id in the workspace, against the key that does not move.
fn profile_keys(conn: &Connection) -> Vec<(String, String)> {
    let mut statement = conn.prepare("SELECT id, key FROM profile").unwrap();
    let rows = statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap();
    rows.collect::<rusqlite::Result<Vec<(String, String)>>>()
        .unwrap()
}

/// Every compared table, as rows of text, in a fixed order.
fn contents(conn: &Connection) -> Map<String, Value> {
    let mut all = Map::new();
    let profiles = profile_keys(conn);

    for table in COMPARED {
        let mut statement = conn
            .prepare(&format!("SELECT * FROM {table}"))
            .unwrap_or_else(|cause| panic!("{table} is readable: {cause}"));
        let columns: Vec<String> = statement.column_names().map(str::to_owned).collect();

        let rows = statement
            .query_map([], |row| {
                let mut cells = Vec::new();
                for index in 0..columns.len() {
                    // Read as text rather than through `Debug`: a debug-printed
                    // value shows its bytes, and an id inside it can be neither
                    // recognised nor normalised.
                    let mut cell = match row.get_ref(index)? {
                        ValueRef::Null => "~null".to_owned(),
                        ValueRef::Integer(number) => number.to_string(),
                        ValueRef::Real(number) => number.to_string(),
                        ValueRef::Text(bytes) | ValueRef::Blob(bytes) => {
                            String::from_utf8_lossy(bytes).into_owned()
                        }
                    };
                    // A profile id says which copy this is, not what the work is.
                    for (id, key) in &profiles {
                        if cell == *id {
                            cell.clone_from(key);
                        }
                    }
                    cells.push(cell);
                }
                Ok(cells.join("\u{1f}"))
            })
            .unwrap()
            .collect::<rusqlite::Result<Vec<String>>>()
            .unwrap();

        // Sorted rather than left in insertion order: two databases holding the
        // same rows are the same database, whatever order SQLite hands them
        // back in.
        let mut rows = rows;
        rows.sort();
        all.insert(
            table.to_owned(),
            Value::Array(rows.into_iter().map(Value::String).collect()),
        );
    }

    all
}

/// An empty workspace, seeded exactly as a fresh install is.
fn workspace() -> Connection {
    fixtures::workspace().0
}

#[test]
fn a_workspace_is_rebuilt_from_its_operations() {
    let source = workspace();

    // Three works, written the way the window writes them: through the action,
    // which mints the id and records the operation together.
    for title in ["Harbour lights", "Winter road", "The long way round"] {
        actions::work::create(
            &source,
            work::NewWork {
                kind: "song".into(),
                title: title.into(),
                ..work::NewWork::default()
            },
        )
        .unwrap();
    }

    let mut rebuilt = workspace();
    let report = replay::rebuild(&source, &mut rebuilt).unwrap();

    assert_eq!(report.applied, 3, "every operation should have replayed");
    assert!(
        report.unknown.is_empty(),
        "the replay met kinds it does not know: {:?}",
        report.unknown
    );
    assert_eq!(
        contents(&rebuilt),
        contents(&source),
        "the rebuilt workspace is not the same workspace"
    );
}

/// The comparison has to be able to fail.
///
/// Without this, a `contents` that returned nothing — a renamed table, a typo in
/// the list — would make every rebuild look perfect. This project has been
/// caught by that shape of false green before, so the check is asserted rather
/// than assumed.
#[test]
fn the_comparison_notices_a_difference() {
    let one = workspace();
    let two = workspace();

    actions::work::create(
        &one,
        work::NewWork {
            kind: "song".into(),
            title: "Harbour lights".into(),
            ..work::NewWork::default()
        },
    )
    .unwrap();

    assert_ne!(
        contents(&one),
        contents(&two),
        "a workspace with a work in it reads the same as an empty one — the \
         comparison is not looking at anything"
    );
}

/// An operation this build does not understand is reported, not skipped in
/// silence.
///
/// A log written by a newer version reaches an older one this way. Saying so is
/// the difference between "I could not rebuild all of it" and a database
/// quietly missing whatever those operations did.
#[test]
fn an_unknown_kind_is_reported() {
    let source = workspace();
    operation::record(&source, operation::Intent::new("something.newer")).unwrap();

    let mut rebuilt = workspace();
    let report = replay::rebuild(&source, &mut rebuilt).unwrap();

    assert_eq!(report.applied, 0);
    assert_eq!(report.unknown, vec!["something.newer".to_owned()]);
}

/// A work whose status was *derived* rebuilds with that status, not the one it
/// started with.
///
/// `work.status` is a conclusion drawn from a work's releases and scores, not a
/// decision anyone recorded, so the log does not carry it — and must not, or the
/// same fact would live in two places. That leaves a trap: replaying the rows
/// without recomputing the conclusion gives a database that is right in every
/// table and wrong in the one column a person actually reads.
///
/// This is the test that says whether the replay closes it. It is written as a
/// full circle on purpose — a work, a release, the release going out — because
/// the gap does not exist for a work that was only ever created.
#[test]
fn a_derived_status_survives_the_rebuild() {
    let mut source = workspace();
    let profile_id = profile::active(&source).unwrap().unwrap().id;

    // A work.
    let work_id = actions::work::create(
        &source,
        work::NewWork {
            kind: "song".into(),
            title: "Harbour lights".into(),
            ..work::NewWork::default()
        },
    )
    .unwrap()
    .id;

    // Its audio release: a work made from it, with a release planned
    // through its first door (v0.86) - the song itself goes out as what is
    // made from it, so its status is derived one link away.
    let made = actions::work::derive(&source, &work_id, "audio", None, Some("en"), None).unwrap();
    let audio_id = made.work.id.clone();
    let release_id = made.release_id.expect("an audio work is planned a release");

    // And the release goes out, which is what makes the work "released". Kept
    // hand-built rather than `actions::release::mark_released`: that action's
    // restate stamps the live row with a fresh `now()` (by design - see
    // `work::status::refresh`), a moment a replay cannot reproduce, since it
    // restates at the operation's own `at` instead. Pinning the live restate
    // to the same `at` here is what makes the byte-for-byte comparison below
    // meaningful, rather than a coincidence of two clocks landing together.
    let key = profile::key_for_id(&source, &profile_id).unwrap().unwrap();
    let at = kilna_lib::time::now();
    let logged = operation::Intent::new("release.markReleased")
        .in_profile(&profile_id)
        .param("profile", key)
        .param("id", release_id.clone())
        .param("at", at.clone());
    let transaction = source.transaction().unwrap();
    release::mark_released_at(&transaction, &release_id, None, None, &at).unwrap();
    operation::record(&transaction, logged).unwrap();
    transaction.commit().unwrap();

    let config = profile::config_for(&source, &profile_id).unwrap();
    work::status::refresh_at(&source, &config, &audio_id, &at).unwrap();
    work::status::refresh_at(&source, &config, &work_id, &at).unwrap();

    let before = work::get(&source, &work_id).unwrap().unwrap().status;
    assert_eq!(
        before, "released",
        "the fixture is not set up: the song should be out as its audio before the rebuild"
    );

    let mut rebuilt = workspace();
    let report = replay::rebuild(&source, &mut rebuilt).unwrap();
    assert!(
        report.unknown.is_empty(),
        "the replay met kinds it does not know: {:?}",
        report.unknown
    );

    let after = work::get(&rebuilt, &work_id).unwrap().unwrap().status;
    assert_eq!(
        after, before,
        "the rebuilt work carries the status it was created with, not the one its \
         released release derives — the replay is not recomputing what the commands do"
    );

    assert_eq!(
        contents(&rebuilt),
        contents(&source),
        "the rebuilt workspace is not the same workspace"
    );
}

/// A work's fields rebuild as they stood, from a log that holds both ways of
/// writing them: the whole object, as an edit was logged until v0.82, and one
/// field merged by key, as it is logged since. The older entry dropped a field
/// by leaving it out, and read as a merge it would have kept it.
#[test]
fn field_edits_rebuild_whether_logged_whole_or_by_key() {
    let mut source = workspace();
    let profile_id = profile::active(&source).unwrap().unwrap().id;
    let key = profile::key_for_id(&source, &profile_id).unwrap().unwrap();

    let work_id = actions::work::create(
        &source,
        work::NewWork {
            kind: "song".into(),
            title: "Harbour lights".into(),
            meta: json!({ "bpm": 128, "key": "Am" }).as_object().cloned(),
            ..work::NewWork::default()
        },
    )
    .unwrap()
    .id;

    // Each edit is written by hand, one in the shape logged until v0.82 and one
    // in the shape logged since - what `actions::work::update` would write for
    // the second, but not for the first, which the current action can no
    // longer produce. Both have to replay the same, so both stay literal.
    let edits = [
        // Until v0.82: the tempo changed, the key dropped, a mood added -
        // written as every field the work was left with.
        (
            json!({ "meta": { "bpm": 92, "mood": "dark" } }),
            json!({ "meta": { "bpm": 128, "key": "Am" } }),
            json!({ "bpm": 92, "key": null, "mood": "dark" }),
        ),
        // Since: one field, removed by name.
        (
            json!({ "meta": { "mood": null } }),
            json!({ "meta": { "mood": "dark" } }),
            json!({ "mood": null }),
        ),
    ];
    for (patch, before, live) in edits {
        let at = kilna_lib::time::now();
        let logged = operation::Intent::new("work.update")
            .in_profile(&profile_id)
            .param("profile", key.clone())
            .param("id", work_id.clone())
            .param("patch", patch)
            .param("before", before)
            .param("at", at.clone());
        let transaction = source.transaction().unwrap();
        let fields = work::WorkPatch {
            meta: live.as_object().cloned(),
            ..work::WorkPatch::default()
        };
        work::update_at(&transaction, &work_id, fields, &at).unwrap();
        operation::record(&transaction, logged).unwrap();
        transaction.commit().unwrap();
    }
    assert_eq!(
        Value::Object(work::get(&source, &work_id).unwrap().unwrap().meta),
        json!({ "bpm": 92 }),
        "the fixture is not set up"
    );

    let mut rebuilt = workspace();
    let report = replay::rebuild(&source, &mut rebuilt).unwrap();
    assert!(report.unknown.is_empty(), "{:?}", report.unknown);

    assert_eq!(
        contents(&rebuilt),
        contents(&source),
        "the rebuilt fields are not the fields the work was left with"
    );
}

/// Codes rebuild as they were given - one as a song was made, the rest by a
/// batch - read from the log, not counted again (ADR 0059).
#[test]
fn codes_rebuild_as_they_were_given() {
    let source = workspace();
    let song = |title: &str| {
        actions::work::create(
            &source,
            work::NewWork {
                kind: "song".into(),
                title: title.into(),
                ..work::NewWork::default()
            },
        )
        .unwrap()
        .id
    };
    let before = [song("Harbour lights"), song("Winter road")];

    // The songs start being numbered here. Set on both sides as the ground
    // the test stands on rather than replayed: a profile edit replays by the
    // profile's id, which each seeded workspace mints for itself.
    let numbered = |conn: &Connection| {
        let profile_id = profile::active(conn).unwrap().unwrap().id;
        let mut config = profile::config_for(conn, &profile_id).unwrap();
        let mut code =
            profile::config::MetaField::new("code", "Code", profile::config::MetaFieldType::Text);
        code.kinds = vec!["song".into()];
        code.numbered_from = Some("CAT-001".into());
        config.work_meta_fields.push(code);
        profile::update_config(conn, &profile_id, &config).unwrap();
    };
    numbered(&source);
    let after = song("The long way round");

    actions::work::number(&source, "code", &before).unwrap();
    let codes: Vec<Value> = [&before[0], &before[1], &after]
        .iter()
        .map(|id| work::get(&source, id).unwrap().unwrap().meta["code"].clone())
        .collect();
    assert_eq!(
        codes,
        [json!("CAT-002"), json!("CAT-003"), json!("CAT-001")]
    );

    let mut rebuilt = workspace();
    numbered(&rebuilt);
    let report = replay::rebuild(&source, &mut rebuilt).unwrap();
    assert!(report.unknown.is_empty(), "{:?}", report.unknown);
    assert_eq!(
        contents(&rebuilt),
        contents(&source),
        "the rebuilt codes are not the codes given"
    );
}

/// A mark raised on a batch and taken off one of it rebuilds as the lists
/// the batches left (v0.139).
#[test]
fn marks_set_in_a_batch_rebuild_as_they_were_left() {
    let source = workspace();
    let song = |title: &str| {
        actions::work::create(
            &source,
            work::NewWork {
                kind: "song".into(),
                title: title.into(),
                ..work::NewWork::default()
            },
        )
        .unwrap()
        .id
    };
    let songs = [song("Harbour lights"), song("Winter road")];
    actions::work::mark(&source, &songs, "working", true).unwrap();
    actions::work::mark(&source, &songs[..1], "working", false).unwrap();
    assert_eq!(
        work::get(&source, &songs[1]).unwrap().unwrap().marks,
        ["working"]
    );

    let mut rebuilt = workspace();
    let report = replay::rebuild(&source, &mut rebuilt).unwrap();
    assert!(report.unknown.is_empty(), "{:?}", report.unknown);
    assert_eq!(
        contents(&rebuilt),
        contents(&source),
        "the rebuilt marks are not the marks the batches left"
    );
}

/// A note promoted to a work rebuilds as the work and the note tied to it -
/// from one operation, under the id the first run minted (ADR 0064).
#[test]
fn a_promoted_note_rebuilds_as_its_work() {
    use kilna_lib::note::{NewNote, Promotion};

    let source = workspace();
    let profile_id = profile::active(&source).unwrap().unwrap().id;
    let _key = profile::key_for_id(&source, &profile_id).unwrap().unwrap();

    let note_id = kilna_lib::actions::note::create(
        &source,
        NewNote {
            body: "a comma in the rock".into(),
            kind: None,
            title: None,
            work_id: None,
            tags: vec!["geology".into()],
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    kilna_lib::actions::note::promote(
        &source,
        &note_id,
        Promotion {
            kind: "song".into(),
            title: "Graphite".into(),
        },
    )
    .unwrap();

    let mut rebuilt = workspace();
    let report = replay::rebuild(&source, &mut rebuilt).unwrap();
    assert_eq!(report.applied, 2);
    assert!(report.unknown.is_empty(), "unknown: {:?}", report.unknown);

    // The tombstone's moment is the trigger's clock, not the log's, so it is
    // left out here; every row the person's work lives in is compared.
    let mut want = contents(&source);
    let mut got = contents(&rebuilt);
    want.remove("tombstone");
    got.remove("tombstone");
    assert_eq!(got, want, "the rebuilt workspace is not the same workspace");
    // Nothing is copied (ADR 0064): the work starts empty, the note stays
    // tied to it - on rebuild as on the first run.
    assert!(got["work_version"].as_array().unwrap().is_empty());
    let notes = got["note"].as_array().unwrap();
    assert_eq!(notes.len(), 1, "the note stays");
    assert_eq!(
        notes[0]["work_id"],
        got["work"].as_array().unwrap()[0]["id"],
        "tied to the work it grew into"
    );
}

/// A comment kept and then answered rebuilds as the same row: the creation and
/// the edit each replay under the id and the moment the first run recorded.
#[test]
fn a_comment_and_its_reply_rebuild() {
    use kilna_lib::comment::{self, CommentPatch, NewComment};

    let source = workspace();

    let id = actions::comment::create(
        &source,
        NewComment {
            channel: "main".into(),
            body: "loved the bridge".into(),
            author: Some("anna".into()),
            commented_on: Some("2026-09-01".into()),
            ..NewComment::default()
        },
    )
    .unwrap()
    .id;

    actions::comment::update(
        &source,
        &id,
        CommentPatch {
            reply: Some(Some("thank you!".into())),
            state: Some(comment::POSTED.into()),
            ..CommentPatch::default()
        },
    )
    .unwrap();

    let mut rebuilt = workspace();
    let report = replay::rebuild(&source, &mut rebuilt).unwrap();
    assert_eq!(report.applied, 2);
    assert!(report.unknown.is_empty(), "unknown: {:?}", report.unknown);
    assert_eq!(contents(&rebuilt), contents(&source));
    assert_eq!(contents(&rebuilt)["comment"].as_array().unwrap().len(), 1);
}

/// A canon made by hand rebuilds as the same canon: the cards, their facts in
/// their order and state, a fact moved and one retired, a fact taken to the
/// trash and back, and relations drawn, redrawn and undrawn (ADR 0043).
#[test]
fn a_canon_rebuilds_card_by_card_and_fact_by_fact() {
    use kilna_lib::canon::{CanonLinkPatch, FactPatch, Layer, NewCanonLink, NewFact, When};
    use kilna_lib::note::NewNote;
    use kilna_lib::trash::Entity;

    let source = workspace();
    let card = |kind: &str, title: &str| {
        actions::canon::create_card(
            &source,
            NewNote {
                kind: Some(kind.into()),
                title: Some(title.into()),
                aliases: vec![format!("{title}s")],
                ..NewNote::default()
            },
        )
        .unwrap()
    };
    let wren = card("character", "Wren");
    let otto = card("character", "Otto");
    let room = card("location", "The room");

    let fact = |section: &str, body: &str| {
        actions::canon::add_fact(
            &source,
            NewFact {
                note_id: wren.id.clone(),
                section: section.into(),
                body: body.into(),
                when: Some(When {
                    label: Some("autumn 2022".into()),
                    sort: None,
                }),
                ..NewFact::default()
            },
        )
        .unwrap()
    };
    let hair = fact("looks", "Copper hair.");
    let freckles = fact("looks", "Freckles.");
    let ponytail = fact("looks", "A ponytail.");
    let moved = fact("bio", "Moved into the room.");

    actions::canon::reorder_facts(
        &source,
        &wren.id,
        "looks",
        &[freckles.id.clone(), hair.id.clone(), ponytail.id.clone()],
    )
    .unwrap();
    actions::canon::update_fact(
        &source,
        &moved.id,
        FactPatch {
            section: Some("tastes".into()),
            layer: Some(Layer::Internal),
            ..FactPatch::default()
        },
    )
    .unwrap();
    actions::canon::retire_fact(&source, &ponytail.id, "the loose hair stays").unwrap();
    let entry = actions::trash::discard(&source, Entity::Fact, &freckles.id).unwrap();
    actions::trash::restore(&source, &entry).unwrap();

    let neighbours = actions::canon::relate(
        &source,
        NewCanonLink {
            from_id: wren.id.clone(),
            to_id: otto.id.clone(),
            kind: Some("neighbour".into()),
            label: Some("neighbour".into()),
            ..NewCanonLink::default()
        },
    )
    .unwrap();
    actions::canon::update_relation(
        &source,
        &neighbours.id,
        CanonLinkPatch {
            label: Some(Some("neighbour, first listener".into())),
            ..CanonLinkPatch::default()
        },
    )
    .unwrap();
    let lives = actions::canon::relate(
        &source,
        NewCanonLink {
            from_id: wren.id.clone(),
            to_id: room.id.clone(),
            ..NewCanonLink::default()
        },
    )
    .unwrap();
    actions::canon::unrelate(&source, &lives.id).unwrap();
    actions::canon::describe(&source, &wren.id, Some("a young woman".into()), None).unwrap();
    for body in ["Hums when she reads.", "Keeps the tickets."] {
        actions::canon::add_fact(
            &source,
            NewFact {
                note_id: wren.id.clone(),
                section: "tastes".into(),
                body: body.into(),
                status: Some(kilna_lib::canon::FactStatus::Draft),
                ..NewFact::default()
            },
        )
        .unwrap();
    }
    assert_eq!(
        actions::canon::settle_section(&source, &wren.id, "tastes").unwrap(),
        2,
        "the two drafts settled, the fact already canon left as it was"
    );

    let mut rebuilt = workspace();
    let report = replay::rebuild(&source, &mut rebuilt).unwrap();
    assert!(report.unknown.is_empty(), "unknown: {:?}", report.unknown);

    let mut want = contents(&source);
    let mut got = contents(&rebuilt);
    want.remove("tombstone");
    got.remove("tombstone");
    assert_eq!(got, want, "the rebuilt canon is not the same canon");
    assert_eq!(got["canon_fact"].as_array().unwrap().len(), 6);
    assert_eq!(got["canon_link"].as_array().unwrap().len(), 1);
}

/// An experiment's board rebuilds trial by trial: a trial put on it, varied,
/// judged, its words changed, and one taken to the trash and back; a kept
/// one taken into a song as a version that remembers it (ADR 0061).
#[test]
fn a_board_of_trials_rebuilds_with_its_harvest() {
    use kilna_lib::lab::{NewTrial, TrialPatch, Verdict};
    use kilna_lib::trash::Entity;

    let source = workspace();
    let experiment = actions::work::create(
        &source,
        work::NewWork {
            kind: "experiment".into(),
            title: "Breaks under guitars".into(),
            ..work::NewWork::default()
        },
    )
    .unwrap();
    let song = actions::work::create(
        &source,
        work::NewWork {
            kind: "song".into(),
            title: "Harbour lights".into(),
            ..work::NewWork::default()
        },
    )
    .unwrap();

    let core = actions::trial::create(
        &source,
        NewTrial {
            work_id: experiment.id.clone(),
            series: Some("sweep".into()),
            body: Some("amen break, fuzz bass".into()),
            ..NewTrial::default()
        },
    )
    .unwrap();
    let child = actions::trial::vary(&source, &core.id, "slower", None).unwrap();
    actions::trial::update(
        &source,
        &child.id,
        TrialPatch {
            body: Some("amen break, fuzz bass, 80 bpm".into()),
            outcome: Some("heavier, good".into()),
            ..TrialPatch::default()
        },
    )
    .unwrap();
    actions::trial::judge(&source, &child.id, Some(Verdict::Keep)).unwrap();
    let entry = actions::trash::discard(&source, Entity::Trial, &core.id).unwrap();
    actions::trash::restore(&source, &entry).unwrap();
    actions::trial::harvest_into(&source, &child.id, &song.id, None, false).unwrap();

    let mut rebuilt = workspace();
    let report = replay::rebuild(&source, &mut rebuilt).unwrap();
    assert!(report.unknown.is_empty(), "unknown: {:?}", report.unknown);
    // The trash's trip leaves a tombstone stamped by each machine at its own
    // moment; the rows are what has to match.
    let mut want = contents(&source);
    let mut got = contents(&rebuilt);
    want.remove("tombstone");
    got.remove("tombstone");
    assert_eq!(got, want, "the rebuilt board is not the same board");
    assert_eq!(got["trial"].as_array().unwrap().len(), 2);
}

/// The takes a plugin offered rebuild as they were left (v0.231, ADR 0130):
/// offered on a song and on a trial in one run each, one kept with what it
/// writes into the song's fields, one let go and brought back with Ctrl+Z,
/// one let go for good, and the experiment's trip to the trash and back.
#[test]
fn the_takes_a_plugin_offered_rebuild_as_they_were_left() {
    use kilna_lib::lab::NewTrial;
    use kilna_lib::plugin::{PluginCandidate, PluginQuota};
    use kilna_lib::take::NewTake;
    use kilna_lib::trash::Entity;

    let source = workspace();
    let media = tempfile::tempdir().unwrap();
    let song = actions::work::create(
        &source,
        work::NewWork {
            kind: "song".into(),
            title: "Harbour lights".into(),
            ..work::NewWork::default()
        },
    )
    .unwrap();
    let experiment = actions::work::create(
        &source,
        work::NewWork {
            kind: "experiment".into(),
            title: "Style sweep".into(),
            ..work::NewWork::default()
        },
    )
    .unwrap();
    let trial = actions::trial::create(
        &source,
        NewTrial {
            work_id: experiment.id.clone(),
            body: Some("dark synthwave, 96 bpm".into()),
            ..NewTrial::default()
        },
    )
    .unwrap();
    let candidate = |label: &str| PluginCandidate {
        label: label.into(),
        seconds: Some(181.5),
        url: Some(format!("https://suno.com/song/{label}")),
        fetch: Some(json!({ "clip": label })),
        cost: Some(PluginQuota {
            used: 1.0,
            left: None,
            limit: Some(60.0),
            unit: "downloads".into(),
        }),
        meta: json!({ "suno_clip": label }).as_object().cloned().unwrap(),
        ..PluginCandidate::default()
    };
    let offered = |work_id: &str, trial_id: Option<&str>, labels: [&str; 2]| {
        labels
            .into_iter()
            .map(|label| {
                NewTake::offered(
                    work_id,
                    trial_id,
                    "kilna-plugin-suno",
                    "generate",
                    candidate(label),
                )
            })
            .collect::<Vec<_>>()
    };
    let on_song = actions::take::offer(&source, offered(&song.id, None, ["a", "b"])).unwrap();
    let on_trial = actions::take::offer(
        &source,
        offered(&experiment.id, Some(&trial.id), ["c", "d"]),
    )
    .unwrap();

    actions::take::keep(
        &source,
        media.path(),
        &on_song[0].id,
        Vec::new(),
        &Map::new(),
    )
    .unwrap();
    actions::take::dismiss(&source, &on_song[1].id).unwrap();
    let back = kilna_lib::undo::last(&source).unwrap().unwrap();
    kilna_lib::undo::undo(&source, &back.operation_id).unwrap();
    actions::take::dismiss(&source, &on_trial[1].id).unwrap();
    let entry = actions::trash::discard(&source, Entity::Work, &experiment.id).unwrap();
    actions::trash::restore(&source, &entry).unwrap();

    let mut rebuilt = workspace();
    let report = replay::rebuild(&source, &mut rebuilt).unwrap();
    assert!(report.unknown.is_empty(), "unknown: {:?}", report.unknown);
    let mut want = contents(&source);
    let mut got = contents(&rebuilt);
    want.remove("tombstone");
    got.remove("tombstone");
    assert_eq!(got, want, "the rebuilt takes are not the same takes");
    let takes = got["take"].as_array().unwrap();
    assert_eq!(takes.len(), 3, "a, b brought back, and c: {takes:?}");
    assert_eq!(
        kilna_lib::work::get(&rebuilt, &song.id)
            .unwrap()
            .unwrap()
            .meta["suno_clip"],
        "a"
    );
}

/// The main style prompt rebuilds where it was left (ADR 0069): marked, moved
/// to another, the second taken to the trash and brought back after the
/// first was marked again - and it comes back as one of the role's versions,
/// not as a second main.
#[test]
fn a_main_version_rebuilds_where_it_was_left() {
    use kilna_lib::trash::Entity;
    use kilna_lib::work::version::NewVersion;

    let source = workspace();
    let song = actions::work::create(
        &source,
        work::NewWork {
            kind: "song".into(),
            title: "Harbour lights".into(),
            ..work::NewWork::default()
        },
    )
    .unwrap();
    let style = |body: &str| {
        actions::version::create(
            &source,
            &song.id,
            NewVersion {
                role: "style".into(),
                body: body.into(),
                ..NewVersion::default()
            },
        )
        .unwrap()
    };
    let sung = style("the one we sing");
    let tried = style("a second try");

    actions::version::set_main(&source, &song.id, &sung.id).unwrap();
    actions::version::set_main(&source, &song.id, &tried.id).unwrap();
    let entry = actions::trash::discard(&source, Entity::Version, &tried.id).unwrap();
    actions::version::set_main(&source, &song.id, &sung.id).unwrap();
    actions::trash::restore(&source, &entry).unwrap();

    let mut rebuilt = workspace();
    let report = replay::rebuild(&source, &mut rebuilt).unwrap();
    assert!(report.unknown.is_empty(), "unknown: {:?}", report.unknown);
    let mut want = contents(&source);
    let mut got = contents(&rebuilt);
    want.remove("tombstone");
    got.remove("tombstone");
    assert_eq!(got, want, "the rebuilt versions are not the same versions");
    let main: Vec<String> = rebuilt
        .prepare("SELECT id FROM work_version WHERE is_main = 1")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert_eq!(main, vec![sung.id]);
}

/// A card put on another entry and two entries made one rebuild as they were
/// (v0.244): the link, the entry written for the card, what the entry that
/// stays took from the other, and the one that went.
#[test]
fn a_relinked_card_and_merged_entries_rebuild() {
    use kilna_lib::actions::board::RelinkTo;
    use kilna_lib::library::Asked;

    let source = workspace();
    let song = actions::work::create(
        &source,
        work::NewWork {
            kind: "song".into(),
            title: "Harbour lights".into(),
            ..work::NewWork::default()
        },
    )
    .unwrap();
    let first =
        actions::board::add_own(&source, &song.id, "research", Some("work"), "Solaris").unwrap();
    let other =
        actions::board::add_own(&source, &song.id, "research", Some("work"), "The Ocean").unwrap();
    let film = actions::board::relink(
        &source,
        &first.id,
        RelinkTo::New {
            entry: Asked {
                title: "Solaris".into(),
                author: Some("Andrei Tarkovsky".into()),
                year: Some("1972".into()),
                ..Asked::default()
            },
        },
    )
    .unwrap()
    .note_id
    .unwrap();
    let kept = other.note_id.unwrap();
    actions::library::merge(&source, &film, &kept).unwrap();

    let mut rebuilt = workspace();
    let report = replay::rebuild(&source, &mut rebuilt).unwrap();
    assert!(report.unknown.is_empty(), "unknown: {:?}", report.unknown);
    let mut want = contents(&source);
    let mut got = contents(&rebuilt);
    want.remove("tombstone");
    got.remove("tombstone");
    assert_eq!(got, want, "the rebuilt library is not the same library");
    let there = kilna_lib::board::get(&rebuilt, &first.id).unwrap().unwrap();
    let entry = there.entry.unwrap();
    assert_eq!(entry.id, kept);
    assert_eq!(entry.year.as_deref(), Some("1972"));
    assert!(entry.knows("Solaris"));
}

/// A board of a conception rebuilds card by card (ADR 0065): a card put on
/// it, one of its fields written and another emptied, starred, dragged under
/// a topic, the topic renamed onto another and merged, and a card taken to the
/// trash and back - each card where it stood, under the topic it had.
#[test]
fn a_board_of_scenarios_rebuilds_card_by_card() {
    use kilna_lib::board::{CardPatch, NewCard, Source, Verdict};
    use kilna_lib::trash::Entity;

    let source = workspace();
    let song = actions::work::create(
        &source,
        work::NewWork {
            kind: "song".into(),
            title: "Harbour lights".into(),
            ..work::NewWork::default()
        },
    )
    .unwrap();
    let card = |line: &str, topic: &str| {
        actions::board::create(
            &source,
            NewCard {
                work_id: song.id.clone(),
                board: "scenarios".into(),
                kind: "scenario".into(),
                topic: topic.into(),
                position: None,
                source: Source::Ai,
                verdict: None,
                fields: [("line".to_owned(), line.to_owned())].into_iter().collect(),
                note_id: None,
            },
        )
        .unwrap()
    };
    let keeper = card("A keeper counts the ships", "Sea");
    let boat = card("A boat repainted every spring", "Shore");
    let own = actions::board::add_own(&source, &song.id, "scenarios", None, "A letter never sent")
        .unwrap();
    actions::board::update(
        &source,
        &keeper.id,
        CardPatch {
            fields: Some(
                [
                    ("image".to_owned(), json!("the lamp")),
                    ("ending".to_owned(), json!("it goes dark")),
                ]
                .into_iter()
                .collect(),
            ),
            ..CardPatch::default()
        },
    )
    .unwrap();
    actions::board::update(
        &source,
        &keeper.id,
        CardPatch {
            fields: Some([("ending".to_owned(), Value::Null)].into_iter().collect()),
            ..CardPatch::default()
        },
    )
    .unwrap();
    actions::board::judge(&source, &boat.id, Some(Verdict::Star)).unwrap();
    actions::board::move_card(&source, &own.id, "Sea", 0).unwrap();
    actions::board::retopic(&source, &song.id, "scenarios", "Shore", "sea").unwrap();
    let entry = actions::trash::discard(&source, Entity::Card, &keeper.id).unwrap();
    actions::trash::restore(&source, &entry).unwrap();

    let mut rebuilt = workspace();
    let report = replay::rebuild(&source, &mut rebuilt).unwrap();
    assert!(report.unknown.is_empty(), "unknown: {:?}", report.unknown);
    let mut want = contents(&source);
    let mut got = contents(&rebuilt);
    want.remove("tombstone");
    got.remove("tombstone");
    assert_eq!(got, want, "the rebuilt board is not the same board");
    assert_eq!(got["board_card"].as_array().unwrap().len(), 3);
}

/// The notes in a version's margin rebuild where they were written: one
/// reworded, one dealt with and opened again, one let go, one let go and
/// taken back (v1.38).
#[test]
fn the_notes_in_a_margin_rebuild() {
    use kilna_lib::margin::{LineRun, MarginNotePatch, NewMarginNote};

    let source = workspace();
    let song = actions::work::create(
        &source,
        work::NewWork {
            kind: "song".into(),
            title: "Harbour lights".into(),
            ..work::NewWork::default()
        },
    )
    .unwrap();
    let lyrics = actions::version::create(
        &source,
        &song.id,
        work::version::NewVersion {
            role: "lyrics".into(),
            body: "[Verse 1]\nthe lamp is low\nthe tide is out".into(),
            ..work::version::NewVersion::default()
        },
    )
    .unwrap();
    let note = |line: usize, body: &str| NewMarginNote {
        version_id: lyrics.id.clone(),
        lines: LineRun {
            from: line,
            to: line,
        },
        body: body.into(),
    };
    let done = |done: bool| MarginNotePatch {
        done: Some(done),
        ..MarginNotePatch::default()
    };
    let worn = actions::margin::create(&source, note(1, "worn out")).unwrap();
    let reworded = MarginNotePatch {
        body: Some("a worn-out picture".into()),
        ..MarginNotePatch::default()
    };
    actions::margin::update(&source, &worn.id, reworded).unwrap();
    actions::margin::update(&source, &worn.id, done(true)).unwrap();
    let name = actions::margin::create(&source, note(0, "call it a prologue")).unwrap();
    actions::margin::update(&source, &name.id, done(true)).unwrap();
    actions::margin::update(&source, &name.id, done(false)).unwrap();
    let slip = actions::margin::create(&source, note(2, "a slip")).unwrap();
    actions::margin::delete(&source, &slip.id).unwrap();
    let kept = actions::margin::create(&source, note(2, "end on the sea")).unwrap();
    actions::margin::delete(&source, &kept.id).unwrap();
    let last = undo::last(&source).unwrap().unwrap();
    undo::undo(&source, &last.operation_id).unwrap();

    let mut rebuilt = workspace();
    let report = replay::rebuild(&source, &mut rebuilt).unwrap();
    assert!(report.unknown.is_empty(), "unknown: {:?}", report.unknown);
    let (built, left) = (contents(&rebuilt), contents(&source));
    assert_eq!(built["margin_note"], left["margin_note"]);
    assert_eq!(left["margin_note"].as_array().unwrap().len(), 3);
}

/// Which of two works is stronger rebuilds as it was said, less the answer
/// taken back (v1.39, ADR 0204).
#[test]
fn which_of_two_is_stronger_rebuilds() {
    use kilna_lib::pairing::{NewPairing, Stronger};

    let source = workspace();
    let mut texts = Vec::new();
    for title in ["Harbour lights", "Lantern"] {
        let song = actions::work::create(
            &source,
            work::NewWork {
                kind: "song".into(),
                title: title.into(),
                ..work::NewWork::default()
            },
        )
        .unwrap();
        let text = actions::version::create(
            &source,
            &song.id,
            work::version::NewVersion {
                role: "lyrics".into(),
                body: format!("{title}, and the tide is out"),
                ..work::version::NewVersion::default()
            },
        )
        .unwrap();
        texts.push(text.id);
    }
    for stronger in [Stronger::One, Stronger::Neither, Stronger::Other] {
        let said = NewPairing {
            one_version_id: texts[0].clone(),
            other_version_id: texts[1].clone(),
            stronger,
        };
        actions::pairing::answer(&source, &said).unwrap();
    }
    let last = undo::last(&source).unwrap().unwrap();
    assert_eq!(last.action, "undo.pairing.answer");
    undo::undo(&source, &last.operation_id).unwrap();

    let mut rebuilt = workspace();
    let report = replay::rebuild(&source, &mut rebuilt).unwrap();
    assert!(report.unknown.is_empty(), "unknown: {:?}", report.unknown);
    let (built, left) = (contents(&rebuilt), contents(&source));
    assert_eq!(built["pairing"], left["pairing"]);
    assert_eq!(left["pairing"].as_array().unwrap().len(), 2);
}

/// A word said not to be a repeat is in the log; what the register gathered
/// is read off the texts and is not (ADR 0196).
#[test]
fn a_word_that_is_no_repeat_rebuilds() {
    let source = workspace();
    for word in ["lantern", "harbour"] {
        actions::register::dismiss_gathered(&source, word).unwrap();
    }
    actions::register::restore_gathered(&source, "lantern").unwrap();

    let mut rebuilt = workspace();
    let report = replay::rebuild(&source, &mut rebuilt).unwrap();
    assert!(report.unknown.is_empty(), "unknown: {:?}", report.unknown);
    let (built, left) = (contents(&rebuilt), contents(&source));
    assert_eq!(built["gathered_dismissal"], left["gathered_dismissal"]);
    assert_eq!(left["gathered_dismissal"].as_array().unwrap().len(), 1);
}

/// The research rebuilds with its library (ADR 0066): a work of culture
/// written into the library as its card lands, found again by another
/// work's card - its blanks filled, a name kept - the person's own card
/// naming an entry, and a chip kept as a phrase of the work. The entries,
/// the links and the phrase are where they were.
#[test]
fn the_research_rebuilds_with_its_library() {
    use kilna_lib::board::Source;
    use kilna_lib::board::answer::Packaged;
    use kilna_lib::library::Asked;

    let source = workspace();
    let song = |title: &str| {
        actions::work::create(
            &source,
            work::NewWork {
                kind: "song".into(),
                title: title.into(),
                ..work::NewWork::default()
            },
        )
        .unwrap()
    };
    let first = song("Harbour lights");
    let second = song("Letters");
    let card = |work: &str, title: &str, author: Option<&str>| {
        actions::board::put(
            &source,
            work,
            "research",
            Packaged {
                kind: "work".into(),
                topic: "Quiet".into(),
                source: Source::Ai,
                fields: [
                    ("why".to_owned(), "two friends drift".to_owned()),
                    ("chips".to_owned(), "the hot spring; a log".to_owned()),
                ]
                .into_iter()
                .collect(),
                entry: Some(Asked {
                    title: title.into(),
                    author: author.map(str::to_owned),
                    year: Some("2006".into()),
                    medium: Some("film".into()),
                    original: None,
                }),
                starred: false,
            },
        )
        .unwrap()
    };
    let landed = card(&first.id, "Old Joy", None);
    card(&second.id, "old joy", Some("Kelly Reichardt"));
    actions::board::add_own(&source, &second.id, "research", Some("work"), "Frances Ha").unwrap();
    actions::board::chip_to_phrase(&source, &landed.id, "the hot spring").unwrap();

    let mut rebuilt = workspace();
    let report = replay::rebuild(&source, &mut rebuilt).unwrap();
    assert!(report.unknown.is_empty(), "unknown: {:?}", report.unknown);
    let mut want = contents(&source);
    let mut got = contents(&rebuilt);
    want.remove("tombstone");
    got.remove("tombstone");
    assert_eq!(got, want, "the rebuilt research is not the same research");
    assert_eq!(got["board_card"].as_array().unwrap().len(), 3);
}

/// The calendar's days and shifts rebuild as they were (v0.96): spans closed,
/// renamed and opened, a range pinned, a shift booked.
///
/// Compared on the two tables these gestures write. The works' statuses are
/// restated by the scheduling action at the live clock (see
/// `a_derived_status_survives_the_rebuild`), and a tombstone is stamped by its
/// trigger at the moment of the delete, so neither is the log's to reproduce.
#[test]
fn closed_days_pins_and_shifts_rebuild() {
    use kilna_lib::time_off::{NewTimeOff, TimeOffPatch};

    let source = workspace();
    let profile_id = profile::active(&source).unwrap().unwrap().id;

    for (title, day) in [
        ("First", "2026-09-05"),
        ("Second", "2026-09-08"),
        ("Third", "2026-09-12"),
    ] {
        let video = actions::work::create(
            &source,
            work::NewWork {
                kind: "video".into(),
                title: title.into(),
                ..work::NewWork::default()
            },
        )
        .unwrap();
        let planned = actions::release::create(
            &source,
            release::NewRelease {
                work_id: video.id,
                kind: "youtube".into(),
                scheduled_at: None,
                meta: None,
                scheduled_time: None,
                time_zone: None,
            },
        )
        .unwrap();
        actions::release::schedule(&source, &planned.id, day).unwrap();
    }

    let away = actions::time_off::create(
        &source,
        NewTimeOff {
            starts_on: "2026-09-14".into(),
            ends_on: "2026-09-20".into(),
            label: "Away".into(),
        },
    )
    .unwrap();
    actions::time_off::update(
        &source,
        &away.id,
        TimeOffPatch {
            label: Some("Moving house".into()),
            ..TimeOffPatch::default()
        },
    )
    .unwrap();
    let gone = actions::time_off::create(
        &source,
        NewTimeOff {
            starts_on: "2026-12-31".into(),
            ends_on: "2026-12-31".into(),
            label: "New Year".into(),
        },
    )
    .unwrap();
    actions::time_off::delete(&source, &gone.id).unwrap();

    // A mixtape (v1.34): kept, its list changed, and one let go.
    let mixtape = |name: &str| kilna_lib::mixtape::NewMixtape {
        name: name.into(),
        items: vec![kilna_lib::mixtape::MixtapeItem {
            work_id: "one".into(),
            file: Some("mix.wav".into()),
        }],
    };
    let walk = actions::mixtape::create(&source, mixtape("Evening walk")).unwrap();
    actions::mixtape::update(
        &source,
        &walk.id,
        kilna_lib::mixtape::MixtapePatch {
            name: Some("Night walk".into()),
            items: None,
        },
    )
    .unwrap();
    let brief = actions::mixtape::create(&source, mixtape("Brief")).unwrap();
    actions::mixtape::delete(&source, &brief.id).unwrap();

    // A planned slot (v0.138): planned, moved with a note, and one taken off.
    let planned_song = actions::work::create(
        &source,
        work::NewWork {
            kind: "song".into(),
            title: "Planned song".into(),
            ..work::NewWork::default()
        },
    )
    .unwrap();
    let slot = actions::work_plan::plan(
        &source,
        kilna_lib::work_plan::NewWorkPlan {
            work_id: planned_song.id.clone(),
            scheduled_at: "2026-10-02".into(),
            note: None,
        },
    )
    .unwrap();
    actions::work_plan::update(
        &source,
        &slot.id,
        kilna_lib::work_plan::WorkPlanPatch {
            scheduled_at: Some("2026-10-09".into()),
            note: Some(Some("after the tour".into())),
        },
    )
    .unwrap();
    let dropped_song = actions::work::create(
        &source,
        work::NewWork {
            kind: "song".into(),
            title: "Dropped song".into(),
            ..work::NewWork::default()
        },
    )
    .unwrap();
    let dropped = actions::work_plan::plan(
        &source,
        kilna_lib::work_plan::NewWorkPlan {
            work_id: dropped_song.id.clone(),
            scheduled_at: "2026-11-01".into(),
            note: None,
        },
    )
    .unwrap();
    actions::work_plan::delete(&source, &dropped.id).unwrap();

    actions::release::pin_range(&source, "2026-09-07", "2026-09-09", true).unwrap();
    let plan =
        kilna_lib::layout::plan_shift(&source, &profile_id, "2026-09-01", 2, "2026-09-01").unwrap();
    assert_eq!(plan.moves.len(), 2, "the pinned one stays");
    actions::release::shift(&source, &plan.moves).unwrap();

    let mut rebuilt = workspace();
    let report = replay::rebuild(&source, &mut rebuilt).unwrap();
    assert!(report.unknown.is_empty(), "unknown: {:?}", report.unknown);
    let (built, kept) = (contents(&rebuilt), contents(&source));
    for table in ["release", "time_off", "mixtape"] {
        assert_eq!(
            built[table], kept[table],
            "{table} differs after the rebuild"
        );
    }
    assert_eq!(built["time_off"].as_array().unwrap().len(), 1);
}

/// A replay knows an undo (v0.114).
///
/// Until now every `undo.*` operation went to `report.unknown`, and a rebuilt
/// workspace still held what had been taken back. An undo is replayed as it
/// was made: the operation it names reversed, at the undo's moment, burying
/// what it buries under the entries it buried them under - so a restore from
/// the trash logged after it still finds the entry it names.
/// A status and a tier set, let go and taken back rebuild as they were left:
/// the pin of each, and the moment it was pinned (v0.185).
#[test]
fn pins_let_go_and_taken_back_rebuild() {
    let source = workspace();
    let song = actions::work::create(
        &source,
        work::NewWork {
            kind: "song".into(),
            title: "Harbour lights".into(),
            ..work::NewWork::default()
        },
    )
    .unwrap();
    let take_back = |conn: &Connection| {
        let offer = kilna_lib::undo::last(conn).unwrap().unwrap();
        kilna_lib::undo::undo(conn, &offer.operation_id).unwrap();
    };
    let shelve = || {
        actions::work::update(
            &source,
            &song.id,
            work::WorkPatch {
                status: Some("shelved".into()),
                ..work::WorkPatch::default()
            },
        )
        .unwrap();
    };
    shelve();
    take_back(&source);
    shelve();
    actions::work::unpin_status(&source, &song.id).unwrap();
    take_back(&source);
    actions::work::pin_tier(&source, &song.id, "hold", "waits for a better mix").unwrap();
    actions::work::unpin_tier(&source, &song.id).unwrap();
    take_back(&source);

    let mut rebuilt = workspace();
    let report = replay::rebuild(&source, &mut rebuilt).unwrap();

    assert!(report.unknown.is_empty(), "{:?}", report.unknown);
    let held = work::get(&rebuilt, &song.id).unwrap().unwrap();
    assert_eq!(held.status, "shelved");
    assert_eq!(held.tier_pinned.as_deref(), Some("hold"));
    assert_eq!(
        contents(&rebuilt),
        contents(&source),
        "the rebuilt workspace is not the same workspace"
    );
}

#[test]
fn an_undo_rebuilds_as_it_was_taken() {
    let source = workspace();
    let song = actions::work::create(
        &source,
        work::NewWork {
            kind: "song".into(),
            title: "Harbour lights".into(),
            ..work::NewWork::default()
        },
    )
    .unwrap();

    // An edit taken back: the title is the first one again.
    actions::work::update(
        &source,
        &song.id,
        work::WorkPatch {
            title: Some("Harbour lights, again".into()),
            ..work::WorkPatch::default()
        },
    )
    .unwrap();
    let offer = kilna_lib::undo::last(&source).unwrap().unwrap();
    kilna_lib::undo::undo(&source, &offer.operation_id).unwrap();

    // A gesture of several operations taken back whole: the clip, its link
    // and its release go, the clip to the trash.
    let made = actions::work::derive(&source, &song.id, "video", None, None, None).unwrap();
    let offer = kilna_lib::undo::last(&source).unwrap().unwrap();
    assert!(offer.also > 0);
    kilna_lib::undo::undo(&source, &offer.operation_id).unwrap();

    // And brought back out of the trash by the entry the undo buried it
    // under: the id a replay has to bury it under too.
    let profile_id = profile_keys(&source)[0].0.clone();
    let entry = kilna_lib::trash::list(&source, &profile_id)
        .unwrap()
        .into_iter()
        .find(|entry| entry.entity_id == made.work.id)
        .expect("the clip waits in the trash");
    actions::trash::restore(&source, &entry.id).unwrap();
    assert!(work::get(&source, &made.work.id).unwrap().is_some());

    let mut rebuilt = workspace();
    let report = replay::rebuild(&source, &mut rebuilt).unwrap();

    assert!(
        report.unknown.is_empty(),
        "the replay met kinds it does not know: {:?}",
        report.unknown
    );
    assert_eq!(
        work::get(&rebuilt, &song.id).unwrap().unwrap().title,
        "Harbour lights"
    );
    assert!(work::get(&rebuilt, &made.work.id).unwrap().is_some());
    // Everything but the moments of the deletions' traces: the database
    // writes those itself, at its own clock and under its own device, and a
    // rebuild is a different moment on a different device. That the same rows
    // were buried is what the traces are compared by.
    let without_moments = |conn: &Connection| {
        let mut all = contents(conn);
        let buried: Vec<String> = all
            .remove("tombstone")
            .and_then(|rows| rows.as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|row| row.as_str())
            .map(|row| row.split('\u{1f}').take(2).collect::<Vec<_>>().join(" "))
            .collect();
        (all, buried)
    };
    assert_eq!(
        without_moments(&rebuilt),
        without_moments(&source),
        "the rebuilt workspace is not the same workspace"
    );
}

/// A profile stood on another base, the move taken back and made again
/// (ADR 0209): the rebuilt one stands where the source does, called as it is
/// and given what it was. The undo names the profile by its id, which a
/// rebuild has another of, and by then its key is another too.
#[test]
fn a_profile_moved_between_bases_rebuilds() {
    let source = workspace();
    let profile_id = profile_keys(&source)[0].0.clone();
    let mut edited = profile::config_for(&source, &profile_id).unwrap();
    edited.prompts[0].label = "Mine".into();
    actions::profile::update_config(&source, &profile_id, &edited).unwrap();

    actions::profile::change_base(&source, &profile_id, Onto::Shipped(&shipped("poetry"))).unwrap();
    let offer = undo::last(&source).unwrap().unwrap();
    undo::undo(&source, &offer.operation_id).unwrap();
    assert_eq!(profile_keys(&source)[0].1, "music");
    let stands = |conn: &Connection| {
        let id = profile_keys(conn)[0].0.clone();
        serde_json::to_value(profile::Footing::of(conn, &id).unwrap()).unwrap()
    };

    let mut rebuilt = workspace();
    let report = replay::rebuild(&source, &mut rebuilt).unwrap();
    assert!(report.unknown.is_empty(), "{:?}", report.unknown);
    assert_eq!(stands(&rebuilt), stands(&source), "moved and taken back");

    actions::profile::change_base(&source, &profile_id, Onto::Shipped(&shipped("poetry"))).unwrap();
    let mut rebuilt = workspace();
    let report = replay::rebuild(&source, &mut rebuilt).unwrap();
    assert!(report.unknown.is_empty(), "{:?}", report.unknown);
    assert_eq!(stands(&rebuilt), stands(&source), "moved again");
    assert_eq!(profile_keys(&rebuilt)[0].1, "poetry");
}

/// A profile that stands on a type and took what is new in it, once undone
/// and once kept (ADR 0212): the rebuilt one follows the same words of the
/// type, and remembers which it was told not to take.
#[test]
fn a_profile_renewed_from_its_type_rebuilds() {
    let type_of = |weight: f64| {
        let base = shipped("music");
        let mut config = base.config.clone();
        config.work_kinds[0].label = format!("Track {weight}").into();
        Words {
            id: "type-1".to_owned(),
            name: "Night Shift".to_owned(),
            extends: base.key.clone(),
            own: kilna_lib::profile::over::own(&base.config, &config)
                .unwrap()
                .unwrap(),
            digest: format!("digest {weight}"),
        }
    };
    let source = workspace();
    let profile_id = profile_keys(&source)[0].0.clone();
    actions::profile::change_base(&source, &profile_id, Onto::Type(&type_of(1.0), None)).unwrap();
    actions::profile::follow_type(&source, &profile_id, &type_of(2.0))
        .unwrap()
        .expect("the kind is called otherwise in it");
    let stands = |conn: &Connection| {
        let id = profile_keys(conn)[0].0.clone();
        let mut footing = serde_json::to_value(profile::Footing::of(conn, &id).unwrap()).unwrap();
        // When it was taken is the moment of the write, as a row's dates are.
        footing["follows"]["taken_at"] = serde_json::Value::Null;
        footing
    };

    let mut rebuilt = workspace();
    let report = replay::rebuild(&source, &mut rebuilt).unwrap();
    assert!(report.unknown.is_empty(), "{:?}", report.unknown);
    assert_eq!(stands(&rebuilt), stands(&source), "renewed");

    let offer = undo::last(&source).unwrap().unwrap();
    assert_eq!(offer.action, "undo.profile.renew");
    undo::undo(&source, &offer.operation_id).unwrap();
    assert_eq!(stands(&source)["follows"]["kept"], "digest 2");

    let mut rebuilt = workspace();
    let report = replay::rebuild(&source, &mut rebuilt).unwrap();
    assert!(report.unknown.is_empty(), "{:?}", report.unknown);
    assert_eq!(stands(&rebuilt), stands(&source), "renewed and taken back");
}

/// The folder a song's kind names, read off a workspace's active profile.
fn song_folder(conn: &Connection) -> Option<String> {
    let profile_id = profile::active(conn).unwrap().unwrap().id;
    profile::config_for(conn, &profile_id)
        .unwrap()
        .work_kinds
        .into_iter()
        .find(|kind| kind.key == "song")
        .and_then(|kind| kind.folder)
}

/// Files named by the template, and the naming taken back, rebuild: what was
/// done on the disk was undone there, and a replay takes nothing of it back
/// (v0.192 - the undo looked for the files and stopped the whole rebuild).
#[test]
fn files_named_and_taken_back_rebuild() {
    let source = workspace();
    let profile_id = profile::active(&source).unwrap().unwrap().id;
    let media = tempfile::tempdir().unwrap();
    kilna_lib::folder::set_root(
        &source,
        &profile_id,
        Some(&media.path().to_string_lossy()),
        "2030-01-01T00:00:00.000Z",
    )
    .unwrap();
    let mut config = profile::config_for(&source, &profile_id).unwrap();
    for kind in &mut config.work_kinds {
        if kind.key == "song" {
            kind.folder = Some("{title}".into());
        }
    }
    actions::profile::update_config(&source, &profile_id, &config).unwrap();
    let config = profile::config_for(&source, &profile_id).unwrap();
    let song = actions::work::create(
        &source,
        work::NewWork {
            kind: "song".into(),
            title: "Harbour lights".into(),
            ..work::NewWork::default()
        },
    )
    .unwrap();
    let folder = kilna_lib::folder::ensure(&source, &config, &song).unwrap();
    let raw = std::path::Path::new(&folder.path.unwrap()).join("raw");
    std::fs::create_dir_all(&raw).unwrap();
    std::fs::write(raw.join("img_7fc71227.png"), b"still").unwrap();
    let plan = kilna_lib::naming::plan::for_work(&source, &song).unwrap();
    assert_eq!(plan.len(), 1);
    actions::file::rename_by_template(&source, &song.id, &plan).unwrap();
    let offer = kilna_lib::undo::last(&source).unwrap().unwrap();
    assert_eq!(offer.action, "undo.file.renameAll");
    kilna_lib::undo::undo(&source, &offer.operation_id).unwrap();

    let mut rebuilt = workspace();
    let report = replay::rebuild(&source, &mut rebuilt).unwrap();

    assert!(report.unknown.is_empty(), "{:?}", report.unknown);
    assert_eq!(contents(&rebuilt), contents(&source));
}

/// A media folder moved with a template changed, and moved back: the
/// template is the space's and rebuilds as it was left at each step; the
/// root and the folders are this machine's (v0.192).
#[test]
fn a_media_folder_moved_and_back_rebuilds_its_templates() {
    let source = workspace();
    let profile_id = profile::active(&source).unwrap().unwrap().id;
    let media = tempfile::tempdir().unwrap();
    let (old, new) = (media.path().join("old"), media.path().join("new"));
    std::fs::create_dir_all(&old).unwrap();
    kilna_lib::folder::set_root(
        &source,
        &profile_id,
        Some(&old.to_string_lossy()),
        "2030-01-01T00:00:00.000Z",
    )
    .unwrap();
    let mut config = profile::config_for(&source, &profile_id).unwrap();
    for kind in &mut config.work_kinds {
        if kind.key == "song" {
            kind.folder = Some("{title}".into());
        }
    }
    actions::profile::update_config(&source, &profile_id, &config).unwrap();
    let config = profile::config_for(&source, &profile_id).unwrap();
    let song = actions::work::create(
        &source,
        work::NewWork {
            kind: "song".into(),
            title: "Harbour lights".into(),
            ..work::NewWork::default()
        },
    )
    .unwrap();
    kilna_lib::folder::ensure(&source, &config, &song).unwrap();
    let request = kilna_lib::folder::relocate::MediaMoveRequest {
        to_root: new.to_string_lossy().into_owned(),
        templates: vec![kilna_lib::folder::relocate::KindFolder {
            kind: "song".into(),
            folder: "songs/{title}".into(),
        }],
        rest: false,
    };
    let shown = kilna_lib::folder::relocate::plan(&source, &profile_id, &request).unwrap();
    kilna_lib::actions::media_folder::move_media_folder(
        &source,
        &profile_id,
        &request,
        &shown.moves,
    )
    .unwrap();

    let mut moved = workspace();
    replay::rebuild(&source, &mut moved).unwrap();
    assert_eq!(song_folder(&moved).as_deref(), Some("songs/{title}"));

    let offer = kilna_lib::undo::last(&source).unwrap().unwrap();
    kilna_lib::undo::undo(&source, &offer.operation_id).unwrap();
    let mut back = workspace();
    let report = replay::rebuild(&source, &mut back).unwrap();
    assert!(report.unknown.is_empty(), "{:?}", report.unknown);
    assert_eq!(song_folder(&back).as_deref(), Some("{title}"));
    assert_eq!(contents(&back), contents(&source));
}

/// A copy of a board and the works brought in rebuild from the log (v0.230):
/// the clone's rows take ids drawn from the new work's, and a brought work's
/// parcel travels in its operation as it landed - a text from outside with
/// the code it was given here, a work of another space with its versions.
#[test]
fn a_clone_and_the_works_brought_in_rebuild() {
    use kilna_lib::exchange::parcel::{self, NoFiles, Parcel};
    use kilna_lib::work::version::NewVersion;
    use kilna_lib::{link, scene};

    let source = workspace();
    let song = actions::work::create(
        &source,
        work::NewWork {
            kind: "song".into(),
            title: "Harbour lights".into(),
            ..work::NewWork::default()
        },
    )
    .unwrap();
    let video = actions::work::create(
        &source,
        work::NewWork {
            kind: "video".into(),
            title: "Harbour lights (video)".into(),
            ..work::NewWork::default()
        },
    )
    .unwrap();
    actions::link::create(
        &source,
        link::NewLink {
            work_id: video.id.clone(),
            source_id: song.id.clone(),
            role: None,
            source_version_id: None,
        },
    )
    .unwrap();
    for description in ["a gull over the water", "the cranes go still"] {
        actions::scene::create(
            &source,
            scene::NewScene {
                work_id: video.id.clone(),
                description: Some(description.into()),
                ..scene::NewScene::default()
            },
        )
        .unwrap();
    }
    let copy = actions::work::clone(&source, &video.id, "Harbour lights (2)").unwrap();
    assert_eq!(copy.scenes, 2);

    // A text from outside, which begins here and takes its kind's code.
    let text = Parcel::of_text(
        "song",
        "style",
        "From outside",
        "a line\nanother",
        vec!["sea".into()],
    );
    actions::work::bring(&source, None, &text, &mut NoFiles, true).unwrap();

    // A work of another space, with a version and a score.
    let other = workspace();
    let away = actions::work::create(
        &other,
        work::NewWork {
            kind: "song".into(),
            title: "Winter road".into(),
            ..work::NewWork::default()
        },
    )
    .unwrap();
    actions::version::create(
        &other,
        &away.id,
        NewVersion {
            role: "style".into(),
            body: "cold and slow".into(),
            ..NewVersion::default()
        },
    )
    .unwrap();
    actions::score::create(
        &other,
        &away.id,
        kilna_lib::score::NewScore {
            axes: json!({ "hook": 4 }).as_object().unwrap().clone(),
            version_id: None,
            note: None,
            rater: None,
        },
    )
    .unwrap();
    let packed = parcel::of_work(&other, &away.id).unwrap();
    actions::work::bring(&source, None, &packed, &mut NoFiles, false).unwrap();

    let mut rebuilt = workspace();
    let report = replay::rebuild(&source, &mut rebuilt).unwrap();
    assert!(report.unknown.is_empty(), "unknown: {:?}", report.unknown);
    assert_eq!(
        contents(&rebuilt),
        contents(&source),
        "the clone and the works brought in did not rebuild as they were"
    );
}

/// A clone or a bring logged before v0.230 carries neither the drawn ids nor
/// the parcel: replaying it would make rows under ids nothing names, so it
/// is reported as one this build cannot replay rather than guessed at.
#[test]
fn a_clone_or_a_bring_logged_before_is_reported_not_guessed() {
    let source = workspace();
    for kind in ["work.clone", "work.bring"] {
        let logged = operation::Intent::new(kind)
            .param("id", "00000000-0000-4000-8000-000000000001")
            .param("at", "2026-01-01T00:00:00.000Z")
            .param("workId", "gone")
            .param("title", "Old");
        operation::record(&source, logged).unwrap();
    }
    let mut rebuilt = workspace();
    let report = replay::rebuild(&source, &mut rebuilt).unwrap();
    assert_eq!(report.unknown, ["work.clone", "work.bring"]);
}
