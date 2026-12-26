//! Undo puts back what the last operation changed — and nothing else.
//!
//! The interesting failures here are not "nothing happened". They are the ones
//! where something happened and it was slightly too much: an undo that reverts
//! a field nobody touched, or that quietly reverses the wrong operation because
//! the offer went stale. Each has its own test below.
//!
//! One of them needs the log itself rather than the row. Making `invert` build
//! its answer from the whole row instead of from the patch leaves every
//! assertion about rows green: `WorkPatch` is deserialised with serde, which
//! drops the keys it does not know, so an inverse carrying `id`, `created_at`
//! and the rest arrives at the domain looking exactly like a correct one. The
//! damage is real but invisible from here — it is a `before` that claims to
//! describe fields the person never edited, and the next kind of patch that
//! does know one of those keys will act on it. So the shape of what was
//! recorded is asserted directly, in `the_recorded_before_names_only_the_edit`.

mod common;

use rusqlite::Connection;

use kilna_lib::actions;
use kilna_lib::minted::Minted;
use kilna_lib::profile::rebase::Onto;
use kilna_lib::work::version;
use kilna_lib::work::{NewWork, WorkPatch};
use kilna_lib::{db, fixtures, operation, profile, undo, work};

/// A workspace with one work in it, and the id of that work.
fn workspace() -> (Connection, String, String) {
    let (conn, profile_id) = fixtures::workspace();
    let work_id = actions::work::create(
        &conn,
        NewWork {
            kind: "song".into(),
            title: "Harbour lights".into(),
            ..NewWork::default()
        },
    )
    .unwrap()
    .id;
    (conn, profile_id, work_id)
}

/// Take back the operation on offer, and hold the undo to the log.
///
/// Every undo here goes through this, so every kind these tests take back is
/// also checked to have left its own line in the operations log - the undo is
/// a change like any other, and a log without it replays to a database that
/// still holds what was taken back. Until v0.77 that was a check that
/// `undo.rs` mentioned `operation::record` somewhere in its text.
fn take_back(conn: &mut Connection, offer: &undo::Undoable) {
    let taken = operation::by_id(conn, &offer.operation_id)
        .unwrap()
        .expect("the offer names an operation in the log");
    let before = operation::count(conn).unwrap();

    undo::undo(conn, &offer.operation_id).unwrap();

    assert_eq!(
        operation::count(conn).unwrap(),
        before + 1,
        "taking back `{}` left no line of its own in the operations log",
        taken.kind
    );
    let written = operation::latest(conn, 1).unwrap().remove(0);
    assert_eq!(written.kind, format!("{}{}", undo::UNDO_PREFIX, taken.kind));
    assert_eq!(
        written.params.get("operation").and_then(|id| id.as_str()),
        Some(taken.id.as_str()),
        "the undo's line does not say which operation it took back"
    );
}

/// Edit a work the way the command does: `actions::work::update`, exactly.
fn edit(conn: &mut Connection, _profile_id: &str, work_id: &str, patch: WorkPatch) {
    actions::work::update(conn, work_id, patch).unwrap();
}

#[test]
fn an_edit_is_taken_back() {
    let (mut conn, profile_id, work_id) = workspace();

    edit(
        &mut conn,
        &profile_id,
        &work_id,
        WorkPatch {
            title: Some("Winter road".into()),
            ..WorkPatch::default()
        },
    );
    assert_eq!(
        work::get(&conn, &work_id).unwrap().unwrap().title,
        "Winter road"
    );

    let offer = undo::last(&conn).unwrap().expect("the edit can be undone");
    assert_eq!(offer.action, "undo.work.update");
    take_back(&mut conn, &offer);

    assert_eq!(
        work::get(&conn, &work_id).unwrap().unwrap().title,
        "Harbour lights",
        "the title did not come back"
    );
}

/// A status chosen by hand pins it; taking the choice back gives the status
/// back to the facts, as it was before the hand. Until v0.185 the undone
/// status stayed pinned, and the automation never moved the work again.
#[test]
fn an_undone_status_is_the_facts_again() {
    let (mut conn, profile_id, work_id) = workspace();
    let before = work::get(&conn, &work_id).unwrap().unwrap();
    assert!(before.status_pinned_at.is_none());

    edit(
        &mut conn,
        &profile_id,
        &work_id,
        WorkPatch {
            status: Some("shelved".into()),
            ..WorkPatch::default()
        },
    );
    assert!(
        work::get(&conn, &work_id)
            .unwrap()
            .unwrap()
            .status_pinned_at
            .is_some()
    );
    let offer = undo::last(&conn).unwrap().unwrap();
    take_back(&mut conn, &offer);

    let after = work::get(&conn, &work_id).unwrap().unwrap();
    assert_eq!(after.status, before.status);
    assert!(
        after.status_pinned_at.is_none(),
        "the undone status is still pinned"
    );
}

/// Handing a status back to the facts is taken back: the status the hand
/// chose stands again, pinned since the moment it was.
#[test]
fn a_status_handed_back_is_pinned_again_by_undo() {
    let (mut conn, profile_id, work_id) = workspace();
    edit(
        &mut conn,
        &profile_id,
        &work_id,
        WorkPatch {
            status: Some("shelved".into()),
            ..WorkPatch::default()
        },
    );
    let pinned = work::get(&conn, &work_id).unwrap().unwrap();
    actions::work::unpin_status(&conn, &work_id).unwrap();
    let freed = work::get(&conn, &work_id).unwrap().unwrap();
    assert!(freed.status_pinned_at.is_none());
    assert_ne!(freed.status, "shelved");

    let offer = undo::last(&conn)
        .unwrap()
        .expect("handing the status back can be taken back");
    assert_eq!(offer.action, "undo.work.unpinStatus");
    take_back(&mut conn, &offer);

    let after = work::get(&conn, &work_id).unwrap().unwrap();
    assert_eq!(after.status, "shelved");
    assert_eq!(after.status_pinned_at, pinned.status_pinned_at);
}

/// Letting a tier go is taken back: the work is held there again, with the
/// reason it was held for.
#[test]
fn a_tier_let_go_is_held_again_with_its_reason() {
    let (mut conn, _profile_id, work_id) = workspace();
    actions::work::pin_tier(&conn, &work_id, "hold", "waits for a better mix").unwrap();
    actions::work::unpin_tier(&conn, &work_id).unwrap();
    assert!(
        work::get(&conn, &work_id)
            .unwrap()
            .unwrap()
            .tier_pinned
            .is_none()
    );

    let offer = undo::last(&conn)
        .unwrap()
        .expect("letting the tier go can be taken back");
    assert_eq!(offer.action, "undo.work.unpinTier");
    take_back(&mut conn, &offer);

    let after = work::get(&conn, &work_id).unwrap().unwrap();
    assert_eq!(after.tier_pinned.as_deref(), Some("hold"));
    assert_eq!(
        after.tier_pin_reason.as_deref(),
        Some("waits for a better mix")
    );
}

/// The property that separates a real undo from a plausible one.
///
/// Undoing a rename must leave alone a status somebody set in between. This is
/// the failure that would never show up in a demo and would cost real work.
#[test]
fn undoing_one_field_leaves_another_alone() {
    let (mut conn, profile_id, work_id) = workspace();

    edit(
        &mut conn,
        &profile_id,
        &work_id,
        WorkPatch {
            title: Some("Winter road".into()),
            ..WorkPatch::default()
        },
    );
    edit(
        &mut conn,
        &profile_id,
        &work_id,
        WorkPatch {
            status: Some("shelved".into()),
            ..WorkPatch::default()
        },
    );

    // Take back the status change; the rename must survive.
    let offer = undo::last(&conn).unwrap().unwrap();
    take_back(&mut conn, &offer);

    let after = work::get(&conn, &work_id).unwrap().unwrap();
    assert_eq!(after.status, "draft", "the status did not come back");
    assert_eq!(
        after.title, "Winter road",
        "undoing the status change also reverted the rename — the inverse is \
         being built from the whole row instead of from the patch"
    );
}

/// A patch naming these fields of the work's, and nothing else.
fn fields(value: serde_json::Value) -> WorkPatch {
    WorkPatch {
        meta: value.as_object().cloned(),
        ..WorkPatch::default()
    }
}

/// The work's fields, as the row holds them now.
fn meta_of(conn: &Connection, work_id: &str) -> serde_json::Value {
    serde_json::Value::Object(work::get(conn, work_id).unwrap().unwrap().meta)
}

/// Two fields edited one after the other, and the second is taken back: the
/// first keeps its new value. The log's `before` names the one field the edit
/// sent, not the object it sat in.
#[test]
fn undoing_one_field_of_a_work_leaves_the_field_edited_before_it() {
    let (mut conn, profile_id, work_id) = workspace();

    edit(
        &mut conn,
        &profile_id,
        &work_id,
        fields(serde_json::json!({ "bpm": 92 })),
    );
    edit(
        &mut conn,
        &profile_id,
        &work_id,
        fields(serde_json::json!({ "key": "Am" })),
    );
    assert_eq!(
        meta_of(&conn, &work_id),
        serde_json::json!({ "bpm": 92, "key": "Am" })
    );

    let entry = operation::latest(&conn, 1).unwrap().pop().unwrap();
    assert_eq!(
        entry.params["before"],
        serde_json::json!({ "meta": { "key": null } }),
        "`before` should name the key the edit sent - and as absent, so the undo removes it"
    );

    let offer = undo::last(&conn)
        .unwrap()
        .expect("a field edit can be undone");
    assert_eq!(offer.action, "undo.work.update");
    take_back(&mut conn, &offer);

    assert_eq!(
        meta_of(&conn, &work_id),
        serde_json::json!({ "bpm": 92 }),
        "the key went, and the tempo edited before it stayed"
    );
}

/// The first of two field edits is taken back while the second - made
/// meanwhile by something that is not on the undo stack, a second window or
/// an arriving sync - stays. With the whole object in `before`, as until
/// v0.82, the undo put the neighbour back to what it was before the edit.
#[test]
fn undoing_one_field_leaves_a_neighbour_changed_since() {
    let (mut conn, profile_id, work_id) = workspace();
    edit(
        &mut conn,
        &profile_id,
        &work_id,
        fields(serde_json::json!({ "bpm": 128, "key": "Am" })),
    );

    edit(
        &mut conn,
        &profile_id,
        &work_id,
        fields(serde_json::json!({ "bpm": 92 })),
    );
    let offer = undo::last(&conn).unwrap().unwrap();
    work::update(&conn, &work_id, fields(serde_json::json!({ "key": "Em" }))).unwrap();

    take_back(&mut conn, &offer);

    assert_eq!(
        meta_of(&conn, &work_id),
        serde_json::json!({ "bpm": 128, "key": "Em" }),
        "the tempo came back and the key changed since stayed"
    );
}

/// An edit logged before v0.82 held the whole object on both sides. Taken
/// back under the merge it still puts the work back as it was - the field it
/// added removed again, the one it dropped restored.
#[test]
fn a_whole_object_edit_from_an_older_log_is_taken_back_whole() {
    let (mut conn, profile_id, work_id) = workspace();
    work::update(
        &conn,
        &work_id,
        fields(serde_json::json!({ "bpm": 128, "key": "Am" })),
    )
    .unwrap();

    // What the screen sent until v0.82 to change the tempo, drop the key and
    // add a mood: every field the work was to be left with.
    let key = profile::key_for_id(&conn, &profile_id).unwrap().unwrap();
    let at = kilna_lib::time::now();
    let logged = operation::Intent::new("work.update")
        .in_profile(&profile_id)
        .param("profile", key)
        .param("id", work_id.clone())
        .param(
            "patch",
            serde_json::json!({ "meta": { "bpm": 92, "mood": "dark" } }),
        )
        .param(
            "before",
            serde_json::json!({ "meta": { "bpm": 128, "key": "Am" } }),
        )
        .param("at", at.clone());
    let transaction = conn.transaction().unwrap();
    work::update_at(
        &transaction,
        &work_id,
        fields(serde_json::json!({ "bpm": 92, "key": null, "mood": "dark" })),
        &at,
    )
    .unwrap();
    operation::record(&transaction, logged).unwrap();
    transaction.commit().unwrap();

    let offer = undo::last(&conn).unwrap().unwrap();
    take_back(&mut conn, &offer);

    assert_eq!(
        meta_of(&conn, &work_id),
        serde_json::json!({ "bpm": 128, "key": "Am" })
    );
}

/// An undo is not itself undoable.
///
/// Offering to take back an undo would be a redo wearing the same button, and
/// pressing undo twice would then oscillate rather than walk back.
#[test]
fn an_undo_cannot_itself_be_undone() {
    let (mut conn, profile_id, work_id) = workspace();

    edit(
        &mut conn,
        &profile_id,
        &work_id,
        WorkPatch {
            title: Some("Winter road".into()),
            ..WorkPatch::default()
        },
    );
    let offer = undo::last(&conn).unwrap().unwrap();
    take_back(&mut conn, &offer);

    // The step before it is offered, not the undo: the work being made.
    let next = undo::last(&conn).unwrap().expect("the walk goes on");
    assert_eq!(next.action, "undo.work.create");
    take_back(&mut conn, &next);
    assert!(
        undo::last(&conn).unwrap().is_none(),
        "everything is taken back, and an undo is being offered"
    );
}

/// Pressing undo twice takes back the two things before it, newest first, and
/// a third press the one before those (v0.232). Until then the newest line of
/// the log was the undo itself, and the second press found nothing.
#[test]
fn undo_walks_back_one_gesture_at_a_time() {
    let (mut conn, profile_id, work_id) = workspace();
    for title in ["Winter road", "The long way round", "Salt"] {
        edit(
            &mut conn,
            &profile_id,
            &work_id,
            WorkPatch {
                title: Some(title.into()),
                ..WorkPatch::default()
            },
        );
    }

    for expected in ["The long way round", "Winter road", "Harbour lights"] {
        let offer = undo::last(&conn).unwrap().expect("there is a step back");
        take_back(&mut conn, &offer);
        assert_eq!(work::get(&conn, &work_id).unwrap().unwrap().title, expected);
    }

    // A new change after the walk is the first to go back.
    edit(
        &mut conn,
        &profile_id,
        &work_id,
        WorkPatch {
            title: Some("Tar".into()),
            ..WorkPatch::default()
        },
    );
    let offer = undo::last(&conn).unwrap().unwrap();
    assert_eq!(offer.params["name"], "Tar", "the offer names the work");
    take_back(&mut conn, &offer);
    assert_eq!(
        work::get(&conn, &work_id).unwrap().unwrap().title,
        "Harbour lights"
    );
}

/// A recount recorded before it kept what it replaced (v1.9.2): nothing to put
/// back, so the walk stops there still.
fn an_older_recount(conn: &Connection) {
    let profile_id = profile::active(conn).unwrap().unwrap().id;
    let key = profile::key_for_id(conn, &profile_id).unwrap().unwrap();
    let logged = operation::Intent::new("status.resync")
        .in_profile(&profile_id)
        .param("profile", key)
        .param("at", kilna_lib::time::now());
    operation::record(conn, logged).unwrap();
}

/// A change that cannot be taken back stops the walk and is named: what came
/// before it has it standing on top.
#[test]
fn the_walk_stops_at_what_cannot_be_taken_back_and_names_it() {
    let (conn, _profile_id, _work_id) = workspace();
    an_older_recount(&conn);

    let offer = undo::offer(&conn).unwrap();
    assert!(offer.undoable.is_none());
    assert_eq!(
        offer.stopped_by.map(|one| one.action).as_deref(),
        Some("undo.status.resync")
    );
}

/// A deletion answered from the trash is stepped over with the restore that
/// answered it: the step back from there is the one before both.
#[test]
fn a_deletion_restored_by_hand_is_not_offered_again() {
    let (conn, _profile_id, work_id) = workspace();
    let discarded = actions::work::discard(&conn, std::slice::from_ref(&work_id)).unwrap();
    assert_eq!(
        undo::last(&conn).unwrap().unwrap().action,
        "undo.work.discardBatch"
    );
    actions::trash::restore(&conn, &discarded.entries[0]).unwrap();

    let offer = undo::last(&conn).unwrap().expect("the making of the work");
    assert_eq!(offer.action, "undo.work.create");
}

/// A batch of works thrown away comes back whole with one undo.
#[test]
fn a_batch_thrown_away_comes_back_whole() {
    let (mut conn, profile_id, work_id) = workspace();
    let other = fixtures::song(&conn, &profile_id, "Winter road");
    actions::work::discard(&conn, &[work_id.clone(), other.id.clone()]).unwrap();
    assert!(work::get(&conn, &other.id).unwrap().is_none());

    let offer = undo::last(&conn).unwrap().expect("the batch is offered");
    take_back(&mut conn, &offer);
    for id in [&work_id, &other.id] {
        assert!(
            work::get(&conn, id).unwrap().is_some(),
            "{id} did not come back"
        );
    }
}

/// A status set on many works goes back on each to the one it had, with the
/// pin that held it, or with none.
#[test]
fn a_status_set_on_many_works_goes_back_on_each() {
    let (mut conn, profile_id, work_id) = workspace();
    let other = fixtures::song(&conn, &profile_id, "Winter road");
    actions::work::set_status(&conn, std::slice::from_ref(&other.id), "shelved").unwrap();
    let stood = |conn: &Connection, id: &str| {
        let found = work::get(conn, id).unwrap().unwrap();
        (found.status, found.status_pinned_at)
    };
    let before = [stood(&conn, &work_id), stood(&conn, &other.id)];
    assert!(before[0].1.is_none() && before[1].1.is_some());

    actions::work::set_status(&conn, std::slice::from_ref(&work_id), "shelved").unwrap();
    assert_eq!(stood(&conn, &work_id).0, "shelved");

    let offer = undo::last(&conn).unwrap().expect("the batch is offered");
    take_back(&mut conn, &offer);
    assert_eq!([stood(&conn, &work_id), stood(&conn, &other.id)], before);
}

/// A release moved on the calendar goes back to the day it held and stays
/// settled there; one given its first day goes back to the queue; one taken
/// off gets its day again.
#[test]
fn a_release_goes_back_to_the_day_it_held() {
    let (mut conn, profile_id, _work_id) = workspace();
    let video = fixtures::video(&conn, &profile_id, "Winter road");
    let release = fixtures::release(&conn, &video.id, "youtube", None);
    let slot = |conn: &Connection| {
        let found = kilna_lib::release::get(conn, &release.id).unwrap().unwrap();
        (found.scheduled_at, found.slot_pinned_at)
    };

    actions::release::schedule(&conn, &release.id, "2030-05-01").unwrap();
    actions::release::set_slot_pin(&conn, &release.id, true).unwrap();
    let settled = slot(&conn);
    assert!(settled.1.is_some());

    actions::release::schedule(&conn, &release.id, "2030-05-08").unwrap();
    let offer = undo::last(&conn).unwrap().expect("the move is offered");
    assert_eq!(offer.params["name"], "Winter road");
    take_back(&mut conn, &offer);
    assert_eq!(slot(&conn), settled, "back on its day, still settled");

    actions::release::unschedule(&conn, &release.id).unwrap();
    assert_eq!(slot(&conn), (None, None));
    let offer = undo::last(&conn)
        .unwrap()
        .expect("the taking off is offered");
    take_back(&mut conn, &offer);
    assert_eq!(slot(&conn), settled);

    // Back through the pin and the first booking, to the queue.
    for _ in 0..2 {
        let offer = undo::last(&conn).unwrap().unwrap();
        take_back(&mut conn, &offer);
    }
    assert_eq!(slot(&conn), (None, None));
}

/// A release marked as not out by mistake is out again, on the day it went.
#[test]
fn a_mark_taken_off_by_mistake_goes_back_with_its_day() {
    let (mut conn, profile_id, _work_id) = workspace();
    let video = fixtures::video(&conn, &profile_id, "Winter road");
    let release = fixtures::release(&conn, &video.id, "youtube", Some("2026-03-04"));
    actions::release::mark_released(&conn, &release.id, None, Some("2026-03-04".into()), None)
        .unwrap();
    let out = kilna_lib::release::get(&conn, &release.id)
        .unwrap()
        .unwrap();

    actions::release::unmark_released(&conn, &release.id).unwrap();
    let offer = undo::last(&conn).unwrap().expect("offered");
    take_back(&mut conn, &offer);

    let back = kilna_lib::release::get(&conn, &release.id)
        .unwrap()
        .unwrap();
    assert_eq!(
        (back.status, back.released_at),
        (out.status, out.released_at)
    );
}

/// Taking back a new draft leaves the work on the text it stood on, and
/// throwing the current one away moves it to the newest left: until v0.232
/// both left the work standing on nothing.
#[test]
fn a_work_is_never_left_without_its_text() {
    let (mut conn, _profile_id, work_id) = workspace();
    let current = |conn: &Connection| version::current_of(conn, &work_id).unwrap();
    let draft = |conn: &Connection, body: &str| {
        actions::version::create(
            conn,
            &work_id,
            version::NewVersion {
                role: "lyrics".into(),
                body: body.into(),
                ..version::NewVersion::default()
            },
        )
        .unwrap()
        .id
    };
    let first = draft(&conn, "one");
    let second = draft(&conn, "two");
    // The person chose the first, so it is not the newest that must come back.
    version::stand_on_at(&conn, &work_id, &first, &kilna_lib::time::now()).unwrap();
    let third = draft(&conn, "three");
    assert_eq!(current(&conn).as_deref(), Some(third.as_str()));

    let offer = undo::last(&conn).unwrap().unwrap();
    take_back(&mut conn, &offer);
    assert_eq!(current(&conn).as_deref(), Some(first.as_str()));

    let entry = actions::trash::discard(&conn, kilna_lib::trash::Entity::Version, &first).unwrap();
    assert_eq!(current(&conn).as_deref(), Some(second.as_str()));
    actions::trash::restore(&conn, &entry).unwrap();
    assert_eq!(
        current(&conn).as_deref(),
        Some(first.as_str()),
        "the text came back without its place"
    );
}

/// Undoing an operation that is no longer the last one is refused.
///
/// The offer is read once and pressed later; in between, a background sweep or
/// a second window may have written. Reversing regardless would take back
/// something the person did not mean.
#[test]
fn a_stale_offer_is_refused() {
    let (mut conn, profile_id, work_id) = workspace();

    edit(
        &mut conn,
        &profile_id,
        &work_id,
        WorkPatch {
            title: Some("Winter road".into()),
            ..WorkPatch::default()
        },
    );
    let stale = undo::last(&conn).unwrap().unwrap();

    edit(
        &mut conn,
        &profile_id,
        &work_id,
        WorkPatch {
            title: Some("The long way round".into()),
            ..WorkPatch::default()
        },
    );

    let refused = undo::undo(&conn, &stale.operation_id);

    assert!(refused.is_err(), "a stale undo was carried out anyway");
    assert_eq!(
        work::get(&conn, &work_id).unwrap().unwrap().title,
        "The long way round",
        "the refused undo changed the row anyway"
    );
}

/// The `before` written into the log names the edited fields and no others.
///
/// Asserted on the log rather than on the row because the row cannot tell:
/// serde drops unknown keys when the inverse is read back into a patch, so a
/// `before` describing the whole work behaves identically — until a patch type
/// gains a field that was riding along unnoticed. Verified by mutation: making
/// `invert` iterate the row instead of the patch leaves every other test in
/// this file green and fails this one.
#[test]
fn the_recorded_before_names_only_the_edit() {
    let (mut conn, profile_id, work_id) = workspace();

    edit(
        &mut conn,
        &profile_id,
        &work_id,
        WorkPatch {
            title: Some("Winter road".into()),
            ..WorkPatch::default()
        },
    );

    let entry = operation::latest(&conn, 1).unwrap().pop().unwrap();
    assert_eq!(entry.kind, "work.update");
    let before = entry.params["before"]
        .as_object()
        .expect("a `before` object");

    let named: Vec<&String> = before.keys().collect();
    assert_eq!(
        named,
        vec!["title"],
        "`before` should describe the one field the patch touched, not {named:?}"
    );
    assert_eq!(before["title"], "Harbour lights");
}

/// Undoing a creation puts the thing in the trash, not out of existence.
///
/// The difference matters: kilna never destroys a row on one gesture, and an
/// undo that did would be the only place in the application where changing your
/// mind twice is impossible.
#[test]
fn undoing_a_creation_sends_it_to_the_trash() {
    let (mut conn, profile_id, work_id) = workspace();

    let offer = undo::last(&conn)
        .unwrap()
        .expect("a creation can be undone");
    assert_eq!(offer.action, "undo.work.create");
    take_back(&mut conn, &offer);

    assert!(
        work::get(&conn, &work_id).unwrap().is_none(),
        "the work is still there"
    );
    let waiting = kilna_lib::trash::list(&conn, &profile_id).unwrap();
    assert_eq!(
        waiting.len(),
        1,
        "the work was destroyed rather than moved to the trash"
    );
    assert_eq!(waiting[0].entity_id, work_id);
}

/// Undoing a deletion brings the row back under the same id.
///
/// Under the *same* id, not an equivalent row: everything that pointed at it —
/// versions, scores, releases — has to still point at it afterwards.
#[test]
fn undoing_a_deletion_brings_the_row_back() {
    let (mut conn, _profile_id, work_id) = workspace();

    kilna_lib::actions::trash::discard(&conn, kilna_lib::trash::Entity::Work, &work_id).unwrap();
    assert!(work::get(&conn, &work_id).unwrap().is_none());

    let offer = undo::last(&conn)
        .unwrap()
        .expect("a deletion can be undone");
    take_back(&mut conn, &offer);

    let back = work::get(&conn, &work_id).unwrap();
    assert!(back.is_some(), "the work did not come back");
    assert_eq!(
        back.unwrap().title,
        "Harbour lights",
        "the work came back as something else"
    );
}

/// A link made is taken back by removing it; a link removed is taken back by
/// putting the same row back — same id, same moment, same version taken.
#[test]
fn a_link_is_taken_back_both_ways() {
    let (mut conn, profile_id, song_id) = workspace();
    let video_id = fixtures::video(&conn, &profile_id, "Harbour lights").id;

    let new = kilna_lib::link::NewLink {
        work_id: video_id.clone(),
        source_id: song_id.clone(),
        role: None,
        source_version_id: None,
    };
    let link_id = actions::link::create(&conn, new).unwrap().id;

    let offer = undo::last(&conn)
        .unwrap()
        .expect("a link made can be undone");
    assert_eq!(offer.action, "undo.link.create");
    take_back(&mut conn, &offer);
    assert!(
        kilna_lib::link::get(&conn, &link_id).unwrap().is_none(),
        "the link is still there"
    );

    // Made again, then removed the way the command removes it, then undone.
    let made = actions::link::create(
        &conn,
        kilna_lib::link::NewLink {
            work_id: video_id.clone(),
            source_id: song_id.clone(),
            role: None,
            source_version_id: None,
        },
    )
    .unwrap();
    let link_id = made.id.clone();
    actions::link::delete(&conn, &link_id).unwrap();
    assert!(kilna_lib::link::get(&conn, &link_id).unwrap().is_none());

    let offer = undo::last(&conn)
        .unwrap()
        .expect("a link removed can be undone");
    assert_eq!(offer.action, "undo.link.delete");
    take_back(&mut conn, &offer);

    let back = kilna_lib::link::get(&conn, &link_id)
        .unwrap()
        .expect("the link came back");
    assert_eq!(back.created_at, made.created_at, "under its own moment");
    assert_eq!(back.source_id, song_id);
    assert_eq!(back.role, "donor");
}

/// What came back from the trash long after it went is a step like any other
/// (v0.239): fifty things put back by one press are fifty things to throw away
/// again, and until then nothing done before them could be reached.
#[test]
fn several_restored_go_back_to_the_trash_together() {
    use kilna_lib::trash::{self, Entity};

    let (conn, profile_id, work_id) = workspace();
    let part = fixtures::version(&conn, &work_id, "lyrics", "a line").id;
    // Thrown away where the log does not say it, as a deletion months old is.
    let part = trash::discard(&conn, Entity::Version, &part).unwrap();
    let whole = trash::discard(&conn, Entity::Work, &work_id).unwrap();

    let done = actions::trash::restore_many(&conn, &[part, whole]).unwrap();
    assert_eq!(done.changed, 2);
    assert!(trash::list(&conn, &profile_id).unwrap().is_empty());

    let offer = undo::last(&conn).unwrap().expect("a restore can be undone");
    assert_eq!(offer.action, "undo.gesture.restoreMany");
    // Two operations, so two lines of the log: `take_back` counts one.
    undo::undo(&conn, &offer.operation_id).unwrap();

    let back = trash::list(&conn, &profile_id).unwrap();
    assert_eq!(back.len(), 2, "each under an entry of its own");
}

/// An operation that does not carry what its undo puts back is not offered,
/// whatever its kind: a log older than the undo of that kind holds such lines.
#[test]
fn an_operation_without_its_before_is_not_offered() {
    let (conn, _profile_id, _work_id) = workspace();
    an_older_recount(&conn);

    assert!(
        undo::last(&conn).unwrap().is_none(),
        "a recount is being offered as undoable, and nothing says what it replaced"
    );
}

/// Every kind of operation is either undoable or has a reason why not.
///
/// The list below is the promise made to the person who presses the key: this
/// is what comes back and this is what does not, and none of it is decided by
/// whatever the `match` in `undo::reverse` happens to cover. A kind added to
/// the log without being sorted into one of the two fails here, so the
/// question cannot be skipped by forgetting it.
#[test]
fn every_operation_is_undoable_or_says_why_not() {
    // The reason is not read by the code — it is read by whoever runs into this
    // test after adding a kind, which is exactly when it needs to exist.
    // Impossible to take back, with why. Each stops the walk, so a kind that
    // nothing earlier stands on belongs in `undo::stepped_over` instead.
    const NOT_UNDOABLE: [(&str, &str); 0] = [];

    // Every operation the backend writes, wherever it is written: the kind a
    // gesture records, and any intent still built by hand. Read from the whole
    // backend rather than one file, so an action moved to a file of its own is
    // still read.
    let sources = common::backend();
    let mut kinds: Vec<String> = Vec::new();
    let gestured = sources
        .iter()
        .flat_map(common::gestures)
        .filter_map(|(_, kind)| kind);
    let by_hand = common::literal_arguments(&sources, "Intent::new")
        .into_iter()
        .map(|(_, kind)| kind);
    for kind in gestured.chain(by_hand) {
        if !kinds.contains(&kind) {
            kinds.push(kind);
        }
    }

    assert!(
        kinds.len() > 20,
        "only {} kinds found — the scan has stopped seeing the operations",
        kinds.len()
    );

    let unsorted: Vec<&String> = kinds
        .iter()
        .filter(|kind| !undo::reversible(kind))
        .filter(|kind| !NOT_UNDOABLE.iter().any(|(named, _)| named == *kind))
        .filter(|kind| !undo::stepped_over(kind))
        .collect();

    assert!(
        unsorted.is_empty(),
        "these operations are neither undoable nor listed as not: {unsorted:?}\n\
         Add each to `undo::reversible` with a reversal, or to NOT_UNDOABLE with \
         the reason a person cannot take it back."
    );

    // And the list may not name something that has quietly become undoable.
    let stale: Vec<&str> = NOT_UNDOABLE
        .iter()
        .map(|(kind, _)| *kind)
        .filter(|kind| undo::reversible(kind))
        .collect();
    assert!(
        stale.is_empty(),
        "these are listed as impossible to undo but `undo::reversible` says otherwise: {stale:?}"
    );
}

/// A version's body goes back whole, and the revision number does not move.
#[test]
fn a_body_edit_is_taken_back() {
    let (mut conn, _profile_id, work_id) = workspace();
    let version = fixtures::version(&conn, &work_id, "lyrics", "as written");

    actions::version::edit(&conn, &version.id, "as rewritten").unwrap();

    let offer = undo::last(&conn).unwrap().expect("the edit can be undone");
    assert_eq!(offer.action, "undo.version.edit");
    take_back(&mut conn, &offer);

    let back = version::get(&conn, &version.id).unwrap().unwrap();
    assert_eq!(back.body, "as written", "the text did not come back");
    assert_eq!(back.revision, version.revision);
}

/// Choosing the current version is an edit of the work, and Ctrl+Z takes back
/// that choice. It used to be written past the log, so the undo offered after
/// it was the edit before it.
#[test]
fn choosing_the_current_version_is_what_undo_takes_back() {
    let (mut conn, profile_id, work_id) = workspace();
    let first = fixtures::version(&conn, &work_id, "lyrics", "first");
    let second = fixtures::version(&conn, &work_id, "lyrics", "second");
    assert_eq!(
        work::get(&conn, &work_id)
            .unwrap()
            .unwrap()
            .current_version_id
            .as_deref(),
        Some(second.id.as_str())
    );

    // What `set_current_version` records since v0.76.1.
    edit(
        &mut conn,
        &profile_id,
        &work_id,
        WorkPatch {
            current_version_id: Some(Some(first.id.clone())),
            ..WorkPatch::default()
        },
    );

    let offer = undo::last(&conn)
        .unwrap()
        .expect("the choice can be undone");
    assert_eq!(offer.action, "undo.work.update");
    take_back(&mut conn, &offer);
    assert_eq!(
        work::get(&conn, &work_id)
            .unwrap()
            .unwrap()
            .current_version_id
            .as_deref(),
        Some(second.id.as_str()),
        "the version current before the choice is current again"
    );
}

/// A profile is saved as one document and taken back as one.
#[test]
fn a_profile_edit_is_taken_back_whole() {
    let (mut conn, profile_id, _) = workspace();
    let before = profile::config_for(&conn, &profile_id).unwrap();

    let mut edited = before.clone();
    let as_seeded = serde_json::to_value(&edited).unwrap();
    edited.work_kinds[0].label = "Track".into();
    assert_ne!(
        serde_json::to_value(&edited).unwrap(),
        as_seeded,
        "the edit changes something"
    );

    actions::profile::update_config(&conn, &profile_id, &edited).unwrap();

    let offer = undo::last(&conn)
        .unwrap()
        .expect("the profile edit can be undone");
    assert_eq!(offer.action, "undo.profile.update");
    take_back(&mut conn, &offer);

    assert_eq!(
        serde_json::to_value(profile::config_for(&conn, &profile_id).unwrap()).unwrap(),
        serde_json::to_value(&before).unwrap(),
        "the document came back as it was"
    );
}

fn shipped(key: &str) -> profile::BuiltinProfile {
    profile::shipped_profile(key).unwrap().unwrap()
}

/// A profile moved onto another base, with words of its owner's in it, is
/// taken back whole: the document, its name, and what the space was given of
/// the base it left - so nothing kept before is offered again.
#[test]
fn a_profile_moved_onto_another_base_goes_back() {
    let mut conn = db::open_in_memory().unwrap();
    profile::seed(&conn, "blog").unwrap();
    let profile_id = profile::active(&conn).unwrap().unwrap().id;
    let mut edited = profile::config_for(&conn, &profile_id).unwrap();
    edited.prompts[0].label = "Mine".into();
    let dropped = edited.prompts.remove(1).key;
    actions::profile::update_config(&conn, &profile_id, &edited).unwrap();
    let before = profile::Footing::of(&conn, &profile_id).unwrap();

    let moved =
        actions::profile::change_base(&conn, &profile_id, Onto::Shipped(&shipped("newsletter")))
            .unwrap();
    assert_eq!(moved.key, "newsletter");
    assert_eq!(moved.name, "Newsletter", "it was called by its base's name");
    assert!(
        moved
            .config
            .prompts
            .iter()
            .all(|prompt| prompt.key != dropped),
        "what its owner took out stays out"
    );
    // The next start finds nothing to add and nothing to offer.
    profile::seed(&conn, "newsletter").unwrap();
    assert_eq!(
        serde_json::to_value(profile::config_for(&conn, &profile_id).unwrap()).unwrap(),
        serde_json::to_value(&moved.config).unwrap()
    );
    assert!(
        profile::shipped::offers(&conn, &profile_id)
            .unwrap()
            .is_empty()
    );

    let offer = undo::last(&conn).unwrap().expect("the move can be undone");
    assert_eq!(offer.action, "undo.profile.rebase");
    take_back(&mut conn, &offer);

    let after = profile::Footing::of(&conn, &profile_id).unwrap();
    assert_eq!(
        serde_json::to_value(&after).unwrap(),
        serde_json::to_value(&before).unwrap()
    );
}

/// Undoing the version an editing session minted throws it away — into the
/// trash, like every other undone creation, so a second change of mind is
/// one click.
#[test]
fn a_created_version_is_taken_back_into_the_trash() {
    let (mut conn, profile_id, work_id) = workspace();
    let _key = profile::key_for_id(&conn, &profile_id).unwrap().unwrap();
    let new: kilna_lib::work::version::NewVersion =
        serde_json::from_value(serde_json::json!({ "role": "lyrics", "body": "a first change" }))
            .unwrap();
    let version_id = kilna_lib::actions::version::create(&conn, &work_id, new)
        .unwrap()
        .id;

    let offer = undo::last(&conn)
        .unwrap()
        .expect("the creation can be undone");
    assert_eq!(offer.action, "undo.version.create");
    take_back(&mut conn, &offer);

    assert!(
        version::get(&conn, &version_id).unwrap().is_none(),
        "the version is still there"
    );
    let trashed: i64 = conn
        .query_row(
            "SELECT count(*) FROM deletion WHERE entity = 'version' AND entity_id = ?1",
            [&version_id],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(
        trashed, 1,
        "an undone creation goes to the trash, not into thin air"
    );
}

/// Nothing to undo in a fresh workspace, and saying so is not an error.
#[test]
fn an_empty_log_offers_nothing() {
    let conn = db::open_in_memory().unwrap();
    profile::seed(&conn, profile::DEFAULT_KIND).unwrap();

    assert!(undo::last(&conn).unwrap().is_none());
}

/// A scene added is taken back into the trash; an edit to one puts back only
/// the fields the edit named — the blocks as a set, and nothing beside them.
#[test]
fn a_scene_is_taken_back_both_ways() {
    let (mut conn, profile_id, _song_id) = workspace();
    let video_id = fixtures::video(&conn, &profile_id, "Harbour lights").id;

    // Added the way the command adds it.
    let scene_id = actions::scene::create(
        &conn,
        kilna_lib::scene::NewScene {
            work_id: video_id.clone(),
            description: Some("a lighthouse at dusk".into()),
            ..kilna_lib::scene::NewScene::default()
        },
    )
    .unwrap()
    .id;

    // Edited the way the command edits it: the blocks as a set, and a section.
    let patch = kilna_lib::scene::ScenePatch {
        section: Some(Some("chorus".into())),
        layer: Some(Some("performance".into())),
        blocks: Some(
            serde_json::json!({ "still": "a lighthouse, warm light" })
                .as_object()
                .unwrap()
                .clone(),
        ),
        ..kilna_lib::scene::ScenePatch::default()
    };
    actions::scene::update(&conn, &scene_id, patch).unwrap();
    // Something else changes the description meanwhile; the undo must leave it.
    kilna_lib::scene::update(
        &conn,
        &scene_id,
        kilna_lib::scene::ScenePatch {
            description: Some("a gull over the harbour".into()),
            ..kilna_lib::scene::ScenePatch::default()
        },
    )
    .unwrap();
    // That edit was not logged, so the offer is still the logged one.

    let offer = undo::last(&conn)
        .unwrap()
        .expect("an edit to a scene can be undone");
    assert_eq!(offer.action, "undo.scene.update");
    take_back(&mut conn, &offer);
    let back = kilna_lib::scene::get(&conn, &scene_id).unwrap().unwrap();
    assert!(back.section.is_none(), "the section is back to none");
    assert!(back.layer.is_none(), "the layer is back to none");
    assert!(
        back.blocks.is_empty(),
        "the blocks are back to the empty set"
    );
    assert_eq!(
        back.description, "a gull over the harbour",
        "a field the edit did not name is left alone"
    );

    // The undo of the update is itself logged; the creation is further back
    // and no longer the last operation, so it is checked on its own board.
    let (mut conn, profile_id, _) = workspace();
    let video_id = fixtures::video(&conn, &profile_id, "Harbour lights").id;
    let scene_id = actions::scene::create(
        &conn,
        kilna_lib::scene::NewScene {
            work_id: video_id,
            ..kilna_lib::scene::NewScene::default()
        },
    )
    .unwrap()
    .id;

    let offer = undo::last(&conn)
        .unwrap()
        .expect("a scene added can be undone");
    assert_eq!(offer.action, "undo.scene.create");
    take_back(&mut conn, &offer);
    assert!(
        kilna_lib::scene::get(&conn, &scene_id).unwrap().is_none(),
        "the scene is still on the board"
    );
    let trashed = kilna_lib::trash::list(&conn, &profile_id).unwrap();
    assert!(
        trashed
            .iter()
            .any(|entry| entry.entity_id == scene_id && entry.label == "Scene 1"),
        "into the trash, not destroyed: {trashed:?}"
    );
}

/// Timing a board is one gesture, and taking it back is one too: every scene
/// goes back to the span it held, including the ones that held none. Undoing
/// it scene by scene would leave the board in as many half-timed states as it
/// has scenes.
#[test]
fn a_timed_board_is_taken_back_whole() {
    let (mut conn, profile_id, _song_id) = workspace();
    let _key = profile::key_for_id(&conn, &profile_id).unwrap().unwrap();
    let video_id = work::create(
        &conn,
        &profile_id,
        NewWork {
            kind: "video".into(),
            title: "Harbour lights".into(),
            meta: Some(
                serde_json::json!({ "duration": 90 })
                    .as_object()
                    .unwrap()
                    .clone(),
            ),
            ..NewWork::default()
        },
    )
    .unwrap()
    .id;

    let mut scene_ids = Vec::new();
    for _ in 0..3 {
        scene_ids.push(
            kilna_lib::scene::create(
                &conn,
                &profile_id,
                kilna_lib::scene::NewScene {
                    work_id: video_id.clone(),
                    ..kilna_lib::scene::NewScene::default()
                },
            )
            .unwrap()
            .id,
        );
    }

    // One scene was timed by hand before the board was: its span is what the
    // undo has to put back, not "nothing".
    kilna_lib::scene::update(
        &conn,
        &scene_ids[1],
        kilna_lib::scene::ScenePatch {
            starts_at: Some(Some(12.0)),
            ends_at: Some(Some(15.0)),
            ..kilna_lib::scene::ScenePatch::default()
        },
    )
    .unwrap();

    kilna_lib::actions::scene::time(&conn, &video_id).unwrap();

    let timed = kilna_lib::scene::for_work(&conn, &video_id).unwrap();
    assert_eq!(timed[0].starts_at, Some(0.0));
    assert_eq!(timed[2].ends_at, Some(90.0));

    let offer = undo::last(&conn)
        .unwrap()
        .expect("a timed board can be undone");
    assert_eq!(offer.action, "undo.scene.time");
    take_back(&mut conn, &offer);

    let back = kilna_lib::scene::for_work(&conn, &video_id).unwrap();
    assert!(
        back[0].starts_at.is_none() && back[0].ends_at.is_none(),
        "a scene that held no span holds none again"
    );
    assert_eq!(
        (back[1].starts_at, back[1].ends_at),
        (Some(12.0), Some(15.0)),
        "the span set by hand comes back as it was, not as nothing"
    );
    assert!(
        back[2].starts_at.is_none(),
        "the last scene is back to untimed too"
    );
}

/// Renumbering is one gesture over the whole board, so taking it back is one
/// too: the order the board stood in comes back, not four scenes out of five
/// while the fifth keeps the number it was given.
///
/// The board here is deliberately crooked to start with — a number typed by
/// hand, a twin — because that is the state `position` allows and the state a
/// renumbering is called on. The undo has to restore THAT, not a tidy
/// 1,2,3,4: putting the board somewhere it never was is not taking anything
/// back.
#[test]
fn a_renumbered_board_goes_back_to_the_order_it_stood_in() {
    let (mut conn, profile_id, _song_id) = workspace();
    let _key = profile::key_for_id(&conn, &profile_id).unwrap().unwrap();
    let video_id = fixtures::video(&conn, &profile_id, "Harbour lights").id;

    let mut scene_ids = Vec::new();
    for position in [3, 1, 3, 9] {
        scene_ids.push(
            kilna_lib::scene::create(
                &conn,
                &profile_id,
                kilna_lib::scene::NewScene {
                    work_id: video_id.clone(),
                    position: Some(position),
                    ..kilna_lib::scene::NewScene::default()
                },
            )
            .unwrap()
            .id,
        );
    }

    let numbers = |conn: &rusqlite::Connection| -> Vec<(String, i64)> {
        kilna_lib::scene::for_work(conn, &video_id)
            .unwrap()
            .into_iter()
            .map(|scene| (scene.id, scene.position))
            .collect()
    };
    let crooked = numbers(&conn);

    // The numbers travel in the operation's `before`, so the undo can put
    // back a crooked board rather than a tidy one it has never been.
    let wanted: Vec<String> = crooked.iter().rev().map(|(id, _)| id.clone()).collect();
    kilna_lib::actions::scene::renumber(&conn, &video_id, &wanted).unwrap();

    assert_eq!(
        numbers(&conn)
            .into_iter()
            .map(|(_, position)| position)
            .collect::<Vec<_>>(),
        [1, 2, 3, 4],
        "the board came out straight, whatever it held before"
    );
    assert_eq!(
        numbers(&conn)
            .into_iter()
            .map(|(id, _)| id)
            .collect::<Vec<_>>(),
        wanted,
        "and in the order asked for"
    );

    let offer = undo::last(&conn)
        .unwrap()
        .expect("a renumbered board can be undone");
    assert_eq!(offer.action, "undo.scene.renumber");
    take_back(&mut conn, &offer);

    assert_eq!(
        numbers(&conn),
        crooked,
        "every scene holds the number it held, crooked board and all"
    );
}

/// Framing a board makes every scene in one gesture, so taking it back
/// leaves none of them behind — in the trash, not destroyed, for the person
/// who undid by mistake.
#[test]
fn a_framed_board_is_taken_back_whole() {
    let (mut conn, profile_id, song_id) = workspace();
    let _key = profile::key_for_id(&conn, &profile_id).unwrap().unwrap();
    kilna_lib::work::version::create(
        &conn,
        &song_id,
        kilna_lib::work::version::NewVersion {
            role: "lyrics".into(),
            body: "[Intro]\n\n[Verse 1]\na line\n\n[Chorus]\nthe hook\n".into(),
            label: None,
            meta: None,
            make_current: true,
            parent_version_id: None,
            trial_id: None,
        },
    )
    .unwrap();

    let video_id = fixtures::video(&conn, &profile_id, "Harbour lights").id;
    kilna_lib::link::create(
        &conn,
        &profile_id,
        kilna_lib::link::NewLink {
            work_id: video_id.clone(),
            source_id: song_id.clone(),
            role: None,
            source_version_id: None,
        },
    )
    .unwrap();

    let framed = kilna_lib::actions::scene::frame(&conn, &video_id, "lyrics").unwrap();
    let ids: Vec<String> = framed.iter().map(|scene| scene.id.clone()).collect();
    assert_eq!(framed.len(), 3);

    let offer = undo::last(&conn)
        .unwrap()
        .expect("a framed board can be undone");
    assert_eq!(offer.action, "undo.scene.frame");
    take_back(&mut conn, &offer);

    assert_eq!(
        kilna_lib::scene::count(&conn, &video_id).unwrap(),
        0,
        "the whole frame goes, not all but one"
    );
    let trashed = kilna_lib::trash::list(&conn, &profile_id).unwrap();
    assert_eq!(
        ids.iter()
            .filter(|id| trashed.iter().any(|entry| &&entry.entity_id == id))
            .count(),
        3,
        "into the trash, not destroyed: {trashed:?}"
    );
}

/// Choosing a frame is taken back to the frame that was chosen before, not to
/// an undecided scene. A board where the undo forgot the previous verdict
/// would quietly lose a decision the person had already made.
#[test]
fn undoing_a_chosen_frame_puts_the_previous_one_back() {
    let (mut conn, profile_id, _song_id) = workspace();
    let media = tempfile::tempdir().unwrap();
    let source = tempfile::tempdir().unwrap();

    let video_id = fixtures::video(&conn, &profile_id, "Harbour lights").id;
    let scene_id = kilna_lib::scene::create(
        &conn,
        &profile_id,
        kilna_lib::scene::NewScene {
            work_id: video_id,
            ..kilna_lib::scene::NewScene::default()
        },
    )
    .unwrap()
    .id;

    let mut frames = Vec::new();
    for name in ["still-v1.png", "still-v2.png"] {
        let file = source.path().join(name);
        std::fs::write(&file, b"not really a png").unwrap();
        frames.push(
            kilna_lib::scene_frame::attach(
                &conn,
                media.path(),
                &scene_id,
                kilna_lib::scene_frame::FRAME,
                &file,
            )
            .unwrap(),
        );
    }

    // The first verdict, unlogged: it is the state the logged one replaces.
    kilna_lib::scene_frame::select(&conn, &frames[0].id).unwrap();

    // The second, recorded the way the command records it.
    actions::scene::select_frame(&conn, &frames[1].id).unwrap();

    let offer = undo::last(&conn)
        .unwrap()
        .expect("choosing a frame can be undone");
    assert_eq!(offer.action, "undo.scene.selectFrame");
    take_back(&mut conn, &offer);

    let chosen: Vec<_> = kilna_lib::scene_frame::for_scene(&conn, &scene_id)
        .unwrap()
        .into_iter()
        .filter(|one| one.is_selected)
        .collect();
    assert_eq!(chosen.len(), 1, "still exactly one verdict");
    assert_eq!(
        chosen[0].id, frames[0].id,
        "and it is the frame that was chosen before, not none"
    );
}

/// Describing a style is taken back to what stood there — blank included.
///
/// The interesting half is the status. A brick is a draft until it carries a
/// description; describing it makes it ready. An undo that put the old text
/// back and left the brick `ready` would leave a draft masquerading as a
/// finished part, and the constructor would offer it. So both travel in the
/// `before`, and both come back.
#[test]
fn undoing_a_description_puts_back_the_draft_it_was() {
    use kilna_lib::style_brick::{self, DRAFT, NewStyleBrick, READY, StyleBrickPatch};

    let (mut conn, profile_id, _work_id) = workspace();
    let key = profile::key_for_id(&conn, &profile_id).unwrap().unwrap();

    let brick = style_brick::create(
        &conn,
        &profile_id,
        NewStyleBrick {
            type_key: "image-style".into(),
            name: "Cold north".into(),
            description: None,
            hint: None,
            ..NewStyleBrick::default()
        },
    )
    .unwrap();
    assert_eq!(brick.status, DRAFT);

    // Exactly what the command records, including the `before` it carries.
    let at = kilna_lib::time::now();
    let logged = operation::Intent::new("style.describe")
        .in_profile(&profile_id)
        .param("profile", key)
        .param("id", brick.id.clone())
        .param(
            "before",
            serde_json::to_value(StyleBrickPatch {
                description: Some(brick.description.clone()),
                status: Some(brick.status.clone()),
                ..Default::default()
            })
            .unwrap(),
        )
        .param("at", at.clone());

    let transaction = conn.transaction().unwrap();
    style_brick::describe(&transaction, &brick.id, "Grainy monochrome film.").unwrap();
    operation::record(&transaction, logged).unwrap();
    transaction.commit().unwrap();

    let described = style_brick::get(&conn, &brick.id).unwrap().unwrap();
    assert_eq!(described.status, READY);

    let offer = undo::last(&conn)
        .unwrap()
        .expect("describing a style can be undone");
    assert_eq!(offer.action, "undo.style.describe");
    take_back(&mut conn, &offer);

    let back = style_brick::get(&conn, &brick.id).unwrap().unwrap();
    assert_eq!(back.description, None, "the text did not come back");
    assert_eq!(
        back.status, DRAFT,
        "a brick whose description was undone is a draft again, not a ready one with no text"
    );
}

/// Promoting a note is taken back as the gesture it was: the work goes, and
/// the note it stayed tied to (ADR 0064) is let go of it first - a note tied
/// to a work in the trash would go with it.
#[test]
fn a_promotion_is_taken_back_whole() {
    use kilna_lib::note::{self, NewNote, Promotion};

    let (mut conn, profile_id, _) = workspace();
    let _key = profile::key_for_id(&conn, &profile_id).unwrap().unwrap();
    let idea = note::create(
        &conn,
        &profile_id,
        NewNote {
            body: "a comma in the rock".into(),
            kind: None,
            title: None,
            work_id: None,
            tags: vec![],
            ..Default::default()
        },
    )
    .unwrap();

    let promotion = Promotion {
        kind: "song".into(),
        title: "Graphite".into(),
    };
    let promoted = kilna_lib::actions::note::promote(&conn, &idea.id, promotion).unwrap();

    let offer = undo::last(&conn)
        .unwrap()
        .expect("a promotion can be undone");
    assert_eq!(offer.action, "undo.note.promote");
    take_back(&mut conn, &offer);

    assert!(
        work::get(&conn, &promoted.work_id).unwrap().is_none(),
        "the work the promotion made is still there"
    );
    let back = note::get(&conn, &idea.id)
        .unwrap()
        .expect("the note went with the work");
    assert_eq!(back.body, "a comma in the rock");
    assert_eq!(back.work_id, None, "the note is let go of the work");
}

#[test]
fn a_spent_phrase_goes_back_to_fresh_when_its_promotion_is_taken_back() {
    use kilna_lib::note::{self, NewNote, NoteState, Promotion};

    let (mut conn, profile_id, _) = workspace();
    let idea = note::create(
        &conn,
        &profile_id,
        NewNote {
            body: "a lighthouse keeps the hours".into(),
            kind: Some("phrase".into()),
            ..Default::default()
        },
    )
    .unwrap();

    let promoted = kilna_lib::actions::note::promote(
        &conn,
        &idea.id,
        Promotion {
            kind: "song".into(),
            title: "Lighthouse".into(),
        },
    )
    .unwrap();
    let spent = note::get(&conn, &idea.id).unwrap().unwrap();
    assert_eq!(spent.state, NoteState::Used, "a phrase is spent, not moved");
    assert_eq!(spent.work_id.as_deref(), Some(promoted.work_id.as_str()));

    let offer = undo::last(&conn)
        .unwrap()
        .expect("the promotion can be undone");
    take_back(&mut conn, &offer);

    assert!(work::get(&conn, &promoted.work_id).unwrap().is_none());
    let back = note::get(&conn, &idea.id).unwrap().unwrap();
    assert_eq!(
        back.state,
        NoteState::Fresh,
        "the phrase is there to use again"
    );
    assert_eq!(back.work_id, None);
}

#[test]
fn a_term_and_the_works_named_for_it_are_taken_back() {
    use kilna_lib::actions::register as gestures;
    use kilna_lib::register::{self, NewTerm, TermKind, TermPatch};

    let (mut conn, profile_id, _) = workspace();
    let song = work::create(
        &conn,
        &profile_id,
        work::NewWork {
            kind: "song".into(),
            title: "Harbour lights".into(),
            ..work::NewWork::default()
        },
    )
    .unwrap();
    let term = gestures::create(
        &conn,
        NewTerm {
            word: "a lighthouse nobody keeps".into(),
            kind: Some(TermKind::Image),
            ..NewTerm::default()
        },
    )
    .unwrap();

    gestures::update(
        &conn,
        &term.id,
        TermPatch {
            note: Some(Some("every other song".into())),
            ..TermPatch::default()
        },
    )
    .unwrap();
    let offer = undo::last(&conn).unwrap().expect("an edit can be undone");
    take_back(&mut conn, &offer);
    assert_eq!(register::get(&conn, &term.id).unwrap().unwrap().note, None);

    gestures::link(&conn, &term.id, &song.id).unwrap();
    let offer = undo::last(&conn)
        .unwrap()
        .expect("naming a work can be undone");
    take_back(&mut conn, &offer);
    assert!(register::uses(&conn, &term.id).unwrap().is_empty());

    gestures::link(&conn, &term.id, &song.id).unwrap();
    gestures::unlink(&conn, &term.id, &song.id).unwrap();
    let offer = undo::last(&conn)
        .unwrap()
        .expect("letting go can be undone");
    take_back(&mut conn, &offer);
    assert_eq!(
        register::uses(&conn, &term.id).unwrap().len(),
        1,
        "named again"
    );

    let made = gestures::create(
        &conn,
        NewTerm {
            word: "dust".into(),
            ..NewTerm::default()
        },
    )
    .unwrap();
    let offer = undo::last(&conn)
        .unwrap()
        .expect("a new term can be undone");
    take_back(&mut conn, &offer);
    assert!(
        register::get(&conn, &made.id).unwrap().is_none(),
        "undoing a term's making puts it in the trash"
    );
}

/// A reply written onto a comment is taken back to what stood there.
#[test]
fn a_reply_is_taken_back() {
    use kilna_lib::comment::{self, NewComment};

    let (mut conn, profile_id, _) = workspace();
    let kept = comment::create_minted(
        &conn,
        &profile_id,
        NewComment {
            channel: "main".into(),
            body: "what is the bridge about?".into(),
            reply: Some("first thought".into()),
            ..NewComment::default()
        },
        Minted::fresh(),
    )
    .unwrap();

    actions::comment::reply(&conn, &kept.id, "a better answer").unwrap();

    let offer = undo::last(&conn)
        .unwrap()
        .expect("an edit to a comment can be undone");
    assert_eq!(offer.action, "undo.comment.update");
    take_back(&mut conn, &offer);

    assert_eq!(
        comment::get(&conn, &kept.id)
            .unwrap()
            .unwrap()
            .reply
            .as_deref(),
        Some("first thought")
    );
}

/// A card of the canon to write facts on, made the way the window makes it.
fn a_card(conn: &Connection, title: &str) -> String {
    actions::canon::create_card(
        conn,
        kilna_lib::note::NewNote {
            kind: Some("character".into()),
            title: Some(title.into()),
            ..kilna_lib::note::NewNote::default()
        },
    )
    .unwrap()
    .id
}

fn a_fact(conn: &Connection, card: &str, section: &str, body: &str) -> kilna_lib::canon::Fact {
    actions::canon::add_fact(
        conn,
        kilna_lib::canon::NewFact {
            note_id: card.into(),
            section: section.into(),
            body: body.into(),
            ..kilna_lib::canon::NewFact::default()
        },
    )
    .unwrap()
}

/// A list of facts added at once is one gesture: one undo takes the whole
/// list back (v0.142).
#[test]
fn a_list_of_facts_comes_off_with_one_undo() {
    use kilna_lib::canon::{self, NewFact};

    let (conn, _, _) = workspace();
    let card = a_card(&conn, "Wren");
    let fact = |body: &str| NewFact {
        note_id: card.clone(),
        section: "looks".into(),
        body: body.into(),
        ..NewFact::default()
    };
    let added = actions::canon::add_facts(
        &conn,
        vec![
            fact("Copper hair."),
            fact("Freckles."),
            fact("A grey coat."),
        ],
    )
    .unwrap();
    assert_eq!(added.len(), 3);

    let offer = undo::last(&conn).unwrap().expect("the list can be undone");
    assert_eq!(offer.also, 2, "the other two go back with it");
    // Said as what was asked for, not as the last of its facts (v0.230).
    assert_eq!(offer.action, "undo.gesture.addFacts");
    assert!(offer.whole, "the name already says the whole list went");
    // Each fact taken back leaves its own line, as each was added by one.
    let before = operation::count(&conn).unwrap();
    undo::undo(&conn, &offer.operation_id).unwrap();
    assert_eq!(operation::count(&conn).unwrap(), before + 3);
    for one in &added {
        assert!(canon::fact::get(&conn, &one.id).unwrap().is_none());
    }
}

#[test]
fn a_fact_added_goes_to_the_trash_and_an_edit_comes_back_to_where_it_stood() {
    use kilna_lib::canon::{self, FactPatch};

    let (mut conn, _, _) = workspace();
    let card = a_card(&conn, "Wren");
    let hair = a_fact(&conn, &card, "looks", "Copper hair.");
    a_fact(&conn, &card, "looks", "Freckles.");

    let freckled = a_fact(&conn, &card, "looks", "A third.");
    let offer = undo::last(&conn)
        .unwrap()
        .expect("adding a fact can be undone");
    assert_eq!(offer.action, "undo.fact.create");
    take_back(&mut conn, &offer);
    assert!(canon::fact::get(&conn, &freckled.id).unwrap().is_none());

    // Moved to another section and made internal: the undo puts it back in
    // its section, at its place, in its layer - and nothing else.
    actions::canon::update_fact(
        &conn,
        &hair.id,
        FactPatch {
            section: Some("symbols".into()),
            layer: Some(canon::Layer::Internal),
            ..FactPatch::default()
        },
    )
    .unwrap();
    let offer = undo::last(&conn).unwrap().unwrap();
    assert_eq!(offer.action, "undo.fact.update");
    take_back(&mut conn, &offer);
    let back = canon::fact::get(&conn, &hair.id).unwrap().unwrap();
    assert_eq!(back.section, "looks");
    assert_eq!(back.position, 1);
    assert_eq!(back.layer, canon::Layer::Public);

    actions::canon::retire_fact(&conn, &hair.id, "the loose hair stays").unwrap();
    let offer = undo::last(&conn).unwrap().unwrap();
    take_back(&mut conn, &offer);
    let live = canon::fact::get(&conn, &hair.id).unwrap().unwrap();
    assert_eq!(live.status, canon::FactStatus::Canon);
    assert_eq!(live.retired_reason, None);
}

#[test]
fn an_order_of_facts_goes_back_to_the_one_it_replaced() {
    use kilna_lib::canon;

    let (mut conn, _, _) = workspace();
    let card = a_card(&conn, "Wren");
    let a = a_fact(&conn, &card, "looks", "a").id;
    let b = a_fact(&conn, &card, "looks", "b").id;
    let c = a_fact(&conn, &card, "looks", "c").id;

    actions::canon::reorder_facts(&conn, &card, "looks", &[c.clone(), a.clone(), b.clone()])
        .unwrap();
    let offer = undo::last(&conn).unwrap().unwrap();
    assert_eq!(offer.action, "undo.fact.reorder");
    take_back(&mut conn, &offer);

    let order: Vec<String> = canon::fact::in_section(&conn, &card, "looks")
        .unwrap()
        .into_iter()
        .map(|f| f.id)
        .collect();
    assert_eq!(order, [a, b, c]);
}

#[test]
fn a_relation_undrawn_comes_back_as_the_same_row() {
    use kilna_lib::canon::{self, CanonLinkPatch, NewCanonLink};

    let (mut conn, _, _) = workspace();
    let wren = a_card(&conn, "Wren");
    let otto = a_card(&conn, "Otto");
    let drawn = actions::canon::relate(
        &conn,
        NewCanonLink {
            from_id: wren.clone(),
            to_id: otto.clone(),
            label: Some("neighbour".into()),
            ..NewCanonLink::default()
        },
    )
    .unwrap();

    actions::canon::update_relation(
        &conn,
        &drawn.id,
        CanonLinkPatch {
            label: Some(Some("first listener".into())),
            ..CanonLinkPatch::default()
        },
    )
    .unwrap();
    let offer = undo::last(&conn).unwrap().unwrap();
    take_back(&mut conn, &offer);
    assert_eq!(
        canon::link::get(&conn, &drawn.id)
            .unwrap()
            .unwrap()
            .label
            .as_deref(),
        Some("neighbour")
    );

    actions::canon::unrelate(&conn, &drawn.id).unwrap();
    let offer = undo::last(&conn).unwrap().unwrap();
    assert_eq!(offer.action, "undo.canonLink.delete");
    take_back(&mut conn, &offer);
    let back = canon::link::get(&conn, &drawn.id)
        .unwrap()
        .expect("the same row came back");
    assert_eq!(back, drawn);

    let offer = undo::last(&conn)
        .unwrap()
        .expect("the relation is still drawn");
    assert_eq!(
        offer.action, "undo.canonLink.create",
        "an undo was offered for an undo"
    );
    actions::canon::relate(
        &conn,
        NewCanonLink {
            from_id: wren,
            to_id: a_card(&conn, "Ferris"),
            ..NewCanonLink::default()
        },
    )
    .unwrap();
    let offer = undo::last(&conn).unwrap().unwrap();
    assert_eq!(offer.action, "undo.canonLink.create");
    take_back(&mut conn, &offer);
    assert_eq!(canon::link::for_card(&conn, &otto).unwrap().len(), 1);
}

/// Choosing the cover among the candidates (v0.88) is taken back whole: the
/// cover that was set aside is the cover again, and the chosen picture a
/// candidate.
#[test]
fn choosing_a_cover_is_taken_back() {
    let (mut conn, profile_id, media) = fixtures::workspace_with_media();
    let clip = fixtures::work(&conn, &profile_id, "video", "Harbour lights — clip");
    let attach = |conn: &Connection, name: &str, kind: &str| {
        actions::asset::attach(
            conn,
            media.path(),
            fixtures::file(media.path(), name).to_str().unwrap(),
            kilna_lib::asset::NewAsset {
                work_id: Some(clip.id.clone()),
                kind: Some(kind.into()),
                ..Default::default()
            },
        )
        .unwrap()
    };
    let first = attach(&conn, "first.png", kilna_lib::asset::COVER);
    let second = attach(&conn, "second.png", kilna_lib::asset::CANDIDATE);
    // The day the cover changed, as the catalogue tells it (v0.235).
    let changed = |conn: &Connection| {
        kilna_lib::score::catalogue(conn, &profile_id)
            .unwrap()
            .into_iter()
            .find(|row| row.work_id == clip.id)
            .unwrap()
            .cover_at
    };
    assert_eq!(changed(&conn), Some(first.created_at.clone()));
    std::thread::sleep(std::time::Duration::from_millis(5));

    actions::asset::choose_cover(&conn, &second.id).unwrap();
    assert!(
        changed(&conn).unwrap() > second.created_at,
        "the moment of the choice, not the day the picture came in"
    );
    let kind = |conn: &Connection, id: &str| kilna_lib::asset::get(conn, id).unwrap().unwrap().kind;
    assert_eq!(kind(&conn, &second.id), kilna_lib::asset::COVER);
    assert_eq!(kind(&conn, &first.id), kilna_lib::asset::CANDIDATE);
    assert_eq!(
        kilna_lib::asset::cover_of(&conn, &clip.id)
            .unwrap()
            .map(|a| a.id),
        Some(second.id.clone()),
        "the chosen one is what the catalogue shows"
    );

    let offer = undo::last(&conn)
        .unwrap()
        .expect("the choice can be undone");
    assert_eq!(offer.action, "undo.asset.chooseCover");
    take_back(&mut conn, &offer);

    assert_eq!(kind(&conn, &first.id), kilna_lib::asset::COVER);
    assert_eq!(kind(&conn, &second.id), kilna_lib::asset::CANDIDATE);
    assert_eq!(changed(&conn), Some(first.created_at));
}

/// Calling a file something (FR-14) is taken back: the label it had is its
/// label again, and a file that had none is shown by the name it came with.
#[test]
fn renaming_a_file_is_taken_back() {
    let (mut conn, profile_id, media) = fixtures::workspace_with_media();
    let song = fixtures::song(&conn, &profile_id, "Harbour lights");
    let kept = actions::asset::attach(
        &conn,
        media.path(),
        fixtures::file(media.path(), "suno-take.wav")
            .to_str()
            .unwrap(),
        kilna_lib::asset::NewAsset {
            work_id: Some(song.id.clone()),
            label: Some("First take".into()),
            ..Default::default()
        },
    )
    .unwrap();
    let label = |conn: &Connection| {
        kilna_lib::asset::get(conn, &kept.id)
            .unwrap()
            .unwrap()
            .label
    };

    actions::asset::rename(&conn, &kept.id, Some("The final take")).unwrap();
    assert_eq!(label(&conn).as_deref(), Some("The final take"));
    let offer = undo::last(&conn)
        .unwrap()
        .expect("the rename can be undone");
    assert_eq!(offer.action, "undo.asset.rename");
    assert_eq!(offer.params["title"], "First take", "named as it was shown");
    take_back(&mut conn, &offer);
    assert_eq!(label(&conn).as_deref(), Some("First take"));

    // Cleared and taken back: the label comes back.
    actions::asset::rename(&conn, &kept.id, None).unwrap();
    assert_eq!(label(&conn), None);
    let offer = undo::last(&conn).unwrap().expect("offered");
    take_back(&mut conn, &offer);
    assert_eq!(label(&conn).as_deref(), Some("First take"));

    // A file that had no label goes back to having none.
    let plain = actions::asset::attach(
        &conn,
        media.path(),
        fixtures::file(media.path(), "mix.wav").to_str().unwrap(),
        kilna_lib::asset::NewAsset {
            work_id: Some(song.id.clone()),
            ..Default::default()
        },
    )
    .unwrap();
    actions::asset::rename(&conn, &plain.id, Some("Mix")).unwrap();
    let offer = undo::last(&conn).unwrap().expect("offered");
    take_back(&mut conn, &offer);
    assert_eq!(
        kilna_lib::asset::get(&conn, &plain.id)
            .unwrap()
            .unwrap()
            .label,
        None
    );
}

/// A cover's concept travels whole, so one undo takes a whole change back.
#[test]
fn a_change_to_a_cover_is_taken_back() {
    let (mut conn, profile_id, _) = workspace();
    let clip = fixtures::work(&conn, &profile_id, "video", "Harbour lights — clip");
    let built = kilna_lib::cover::Cover {
        scene: "a lighthouse at dusk".into(),
        framing: Some(kilna_lib::cover::framing::Layout::Figure.defaults()),
        picture: "a lantern".into(),
        ..Default::default()
    };
    actions::work::update(
        &conn,
        &clip.id,
        WorkPatch {
            cover: Some(built.clone()),
            ..WorkPatch::default()
        },
    )
    .unwrap();
    assert_eq!(work::get(&conn, &clip.id).unwrap().unwrap().cover, built);

    let offer = undo::last(&conn)
        .unwrap()
        .expect("the change can be undone");
    take_back(&mut conn, &offer);

    assert_eq!(
        work::get(&conn, &clip.id).unwrap().unwrap().cover,
        kilna_lib::cover::Cover::default()
    );
}

/// Closed days come and go with the undo: a span closed is opened again, a
/// span renamed has its old name back, a span opened comes back as the same
/// row.
#[test]
fn closed_days_are_taken_back_like_any_edit() {
    use kilna_lib::time_off::{self, NewTimeOff, TimeOffPatch};

    let (mut conn, _, _) = workspace();
    let span = actions::time_off::create(
        &conn,
        NewTimeOff {
            starts_on: "2026-10-20".into(),
            ends_on: "2026-10-27".into(),
            label: "Away".into(),
        },
    )
    .unwrap();

    actions::time_off::update(
        &conn,
        &span.id,
        TimeOffPatch {
            label: Some("Moving house".into()),
            ..TimeOffPatch::default()
        },
    )
    .unwrap();
    let offer = undo::last(&conn).unwrap().unwrap();
    assert_eq!(offer.action, "undo.timeOff.update");
    take_back(&mut conn, &offer);
    assert_eq!(
        time_off::get(&conn, &span.id).unwrap().unwrap().label,
        "Away"
    );

    actions::time_off::delete(&conn, &span.id).unwrap();
    let offer = undo::last(&conn).unwrap().unwrap();
    assert_eq!(offer.action, "undo.timeOff.delete");
    take_back(&mut conn, &offer);
    let back = time_off::get(&conn, &span.id)
        .unwrap()
        .expect("the same row came back");
    assert_eq!(
        (back.starts_on.as_str(), back.ends_on.as_str()),
        ("2026-10-20", "2026-10-27")
    );

    let other = actions::time_off::create(
        &conn,
        NewTimeOff {
            starts_on: "2027-01-01".into(),
            ends_on: "2027-01-01".into(),
            label: "New Year".into(),
        },
    )
    .unwrap();
    let offer = undo::last(&conn).unwrap().unwrap();
    assert_eq!(offer.action, "undo.timeOff.create");
    take_back(&mut conn, &offer);
    assert!(time_off::get(&conn, &other.id).unwrap().is_none());
}

/// A note in the margin is taken back at each of its steps, and comes back
/// out of the trash with its work (v1.38).
#[test]
fn a_note_in_the_margin_is_taken_back() {
    use kilna_lib::margin::{self, LineRun, MarginNotePatch, NewMarginNote};

    let (mut conn, _, work_id) = workspace();
    let lyrics = fixtures::version(
        &conn,
        &work_id,
        "lyrics",
        "the lamp is low\nthe tide is out",
    );
    let written = actions::margin::create(
        &conn,
        NewMarginNote {
            version_id: lyrics.id,
            lines: LineRun { from: 0, to: 1 },
            body: "two pictures at once".into(),
        },
    )
    .unwrap();

    let dealt_with = MarginNotePatch {
        done: Some(true),
        ..MarginNotePatch::default()
    };
    actions::margin::update(&conn, &written.id, dealt_with.clone()).unwrap();
    let offer = undo::last(&conn).unwrap().unwrap();
    assert_eq!(offer.action, "undo.marginNote.update");
    take_back(&mut conn, &offer);
    let open = margin::get(&conn, &written.id).unwrap().unwrap();
    assert_eq!((open.done_at, open.body), (None, written.body.clone()));

    actions::margin::update(&conn, &written.id, dealt_with).unwrap();
    let done = margin::get(&conn, &written.id).unwrap().unwrap();
    actions::margin::delete(&conn, &written.id).unwrap();
    let offer = undo::last(&conn).unwrap().unwrap();
    assert_eq!(offer.action, "undo.marginNote.delete");
    take_back(&mut conn, &offer);
    assert_eq!(margin::get(&conn, &written.id).unwrap().unwrap(), done);

    let discarded = actions::work::discard(&conn, std::slice::from_ref(&work_id)).unwrap();
    assert_eq!(margin::get(&conn, &written.id).unwrap(), None);
    actions::trash::restore(&conn, &discarded.entries[0]).unwrap();
    assert_eq!(margin::get(&conn, &written.id).unwrap().unwrap(), done);
}

/// "Not a repeat" is taken back, and so is taking it back (v1.38).
#[test]
fn a_word_that_is_no_repeat_is_taken_back() {
    use kilna_lib::register::gathered::dismissals;

    let (mut conn, profile_id, _) = workspace();
    actions::register::dismiss_gathered(&conn, "Lantern").unwrap();
    let offer = undo::last(&conn).unwrap().unwrap();
    assert_eq!(offer.action, "undo.gathered.dismiss");
    take_back(&mut conn, &offer);
    assert!(dismissals(&conn, &profile_id).unwrap().is_empty());

    actions::register::dismiss_gathered(&conn, "lantern").unwrap();
    actions::register::restore_gathered(&conn, "lantern").unwrap();
    let offer = undo::last(&conn).unwrap().unwrap();
    assert_eq!(offer.action, "undo.gathered.restore");
    take_back(&mut conn, &offer);
    assert_eq!(dismissals(&conn, &profile_id).unwrap(), ["lantern"]);
}

/// What was said of two works goes into the trash with either and comes back
/// when both are there again - every answer of several about the one pair
/// (v1.39).
#[test]
fn what_was_said_of_two_works_comes_back_with_both() {
    use kilna_lib::pairing::{NewPairing, Stronger};

    let (conn, profile_id, tide) = workspace();
    let harbour = fixtures::song(&conn, &profile_id, "Harbour").id;
    let texts = [&tide, &harbour]
        .map(|work| fixtures::version(&conn, work, "lyrics", "the lamp is low").id);
    for stronger in [Stronger::One, Stronger::Other] {
        let said = NewPairing {
            one_version_id: texts[0].clone(),
            other_version_id: texts[1].clone(),
            stronger,
        };
        actions::pairing::answer(&conn, &said).unwrap();
    }
    let kept = || -> i64 {
        conn.query_row("SELECT count(*) FROM pairing", [], |row| row.get(0))
            .unwrap()
    };
    let gone = [&tide, &harbour].map(|work| {
        actions::work::discard(&conn, std::slice::from_ref(work))
            .unwrap()
            .entries
            .remove(0)
    });
    assert_eq!(kept(), 0);
    actions::trash::restore(&conn, &gone[0]).unwrap();
    assert_eq!(kept(), 0, "the other work is still away");
    actions::trash::restore(&conn, &gone[1]).unwrap();
    assert_eq!(kept(), 2);
}

/// A mixtape goes back and forth whole: its list, its name, the row itself.
#[test]
fn a_mixtape_is_taken_back_whole() {
    use kilna_lib::mixtape::{self, MixtapeItem, MixtapePatch, NewMixtape};

    let item = |work_id: &str, file: Option<&str>| MixtapeItem {
        work_id: work_id.into(),
        file: file.map(str::to_owned),
    };
    let (mut conn, _, _) = workspace();
    let kept = actions::mixtape::create(
        &conn,
        NewMixtape {
            name: "Evening walk".into(),
            items: vec![item("one", Some("mix.wav")), item("two", None)],
        },
    )
    .unwrap();

    actions::mixtape::update(
        &conn,
        &kept.id,
        MixtapePatch {
            items: Some(vec![item("two", None)]),
            ..MixtapePatch::default()
        },
    )
    .unwrap();
    let offer = undo::last(&conn).unwrap().unwrap();
    assert_eq!(offer.action, "undo.mixtape.update");
    take_back(&mut conn, &offer);
    let back = mixtape::get(&conn, &kept.id).unwrap().unwrap();
    assert_eq!(back.items, kept.items);

    actions::mixtape::delete(&conn, &kept.id).unwrap();
    let offer = undo::last(&conn).unwrap().unwrap();
    assert_eq!(offer.action, "undo.mixtape.delete");
    take_back(&mut conn, &offer);
    let back = mixtape::get(&conn, &kept.id).unwrap().unwrap();
    assert_eq!((back.name, back.items), (kept.name, kept.items));

    let other = actions::mixtape::create(
        &conn,
        NewMixtape {
            name: "Morning".into(),
            items: vec![item("one", None)],
        },
    )
    .unwrap();
    let offer = undo::last(&conn).unwrap().unwrap();
    assert_eq!(offer.action, "undo.mixtape.create");
    take_back(&mut conn, &offer);
    assert!(mixtape::get(&conn, &other.id).unwrap().is_none());
}

/// Three releases of three works, each with a date: the 5th, the 8th, the
/// 12th of September.
fn three_booked(conn: &Connection, profile_id: &str) -> Vec<String> {
    ["First", "Second", "Third"]
        .iter()
        .zip(["2026-09-05", "2026-09-08", "2026-09-12"])
        .map(|(title, day)| {
            let video = fixtures::video(conn, profile_id, title);
            fixtures::release(conn, &video.id, "youtube", Some(day)).id
        })
        .collect()
}

fn day_of(conn: &Connection, id: &str) -> Option<String> {
    kilna_lib::release::get(conn, id)
        .unwrap()
        .unwrap()
        .scheduled_at
}

/// The calendar's batch gestures are one step back each (v0.96): a shift
/// puts every release on the day it left, a pinned range loses exactly the
/// pins it set.
#[test]
fn a_shift_and_a_pinned_range_are_one_step_back_each() {
    let (mut conn, profile_id, _) = workspace();
    let ids = three_booked(&conn, &profile_id);

    let plan =
        kilna_lib::layout::plan_shift(&conn, &profile_id, "2026-09-06", 7, "2026-09-01").unwrap();
    assert_eq!(actions::release::shift(&conn, &plan.moves).unwrap(), 2);
    assert_eq!(day_of(&conn, &ids[2]).as_deref(), Some("2026-09-19"));
    let offer = undo::last(&conn).unwrap().unwrap();
    assert_eq!(offer.action, "undo.layout.shift");
    take_back(&mut conn, &offer);
    assert_eq!(day_of(&conn, &ids[1]).as_deref(), Some("2026-09-08"));
    assert_eq!(day_of(&conn, &ids[2]).as_deref(), Some("2026-09-12"));

    assert_eq!(
        actions::release::pin_range(&conn, "2026-09-01", "2026-09-30", true).unwrap(),
        3
    );
    let offer = undo::last(&conn).unwrap().unwrap();
    assert_eq!(offer.action, "undo.release.pinRange");
    take_back(&mut conn, &offer);
    for id in &ids {
        let release = kilna_lib::release::get(&conn, id).unwrap().unwrap();
        assert!(
            release.slot_pinned_at.is_none(),
            "every pin the range set is gone"
        );
    }
}

/// A booked layout is one step back: everything it placed is queued again.
#[test]
fn a_booked_layout_is_one_step_back() {
    let (mut conn, profile_id, _) = workspace();
    let mut config = profile::config_for(&conn, &profile_id).unwrap();
    config.rhythm = Some(kilna_lib::profile::config::Rhythm {
        every_days: 2,
        monthly: Vec::new(),
        plan_lead_days: 7,
        plan_match_window_days: 7,
        ..Default::default()
    });
    profile::update_config(&conn, &profile_id, &config).unwrap();
    for title in ["First", "Second"] {
        let video = fixtures::video(&conn, &profile_id, title);
        fixtures::release(&conn, &video.id, "youtube", None);
    }

    let plan = kilna_lib::layout::plan(&conn, &profile_id, "2026-09-01").unwrap();
    assert_eq!(actions::release::apply_layout(&conn, &plan).unwrap(), 2);
    let offer = undo::last(&conn).unwrap().unwrap();
    assert_eq!(offer.action, "undo.layout.apply");
    take_back(&mut conn, &offer);

    assert_eq!(
        kilna_lib::release::queue(&conn, &profile_id).unwrap().len(),
        2
    );
    assert!(
        kilna_lib::release::calendar(&conn, &profile_id)
            .unwrap()
            .is_empty()
    );
}

/// One gesture is one undo (v0.114).
///
/// Making a clip from a song records three operations in one unit of work -
/// the work, the link to its song, the release it goes out through. Until
/// v0.114 undo took back the last of them and left a person to press it
/// twice more, or not know to. Now the offer says how many go with it, one
/// press takes them all, and each leaves its own line in the log.
#[test]
fn a_gesture_of_several_operations_is_taken_back_whole() {
    let (conn, profile_id, song_id) = workspace();
    let before = operation::count(&conn).unwrap();

    let made = actions::work::derive(&conn, &song_id, "video", None, None, None).unwrap();
    let recorded = operation::count(&conn).unwrap() - before;
    assert!(
        recorded > 1,
        "making a clip recorded {recorded} operation; the test needs a gesture of several"
    );
    let gesture: Vec<_> = operation::latest(&conn, recorded)
        .unwrap()
        .into_iter()
        .map(|entry| entry.gesture_id)
        .collect();
    assert!(
        gesture[0].is_some() && gesture.iter().all(|id| id == &gesture[0]),
        "the operations of one gesture do not share an id: {gesture:?}"
    );

    let offer = undo::last(&conn).unwrap().expect("the gesture is offered");
    assert_eq!(offer.also as i64, recorded - 1);
    undo::undo(&conn, &offer.operation_id).unwrap();

    assert!(work::get(&conn, &made.work.id).unwrap().is_none());
    assert!(
        kilna_lib::link::sources(&conn, &made.work.id)
            .unwrap()
            .is_empty()
    );
    if let Some(release_id) = &made.release_id {
        assert!(
            kilna_lib::release::get(&conn, release_id)
                .unwrap()
                .is_none()
        );
    }
    // The song it was made from is where it was.
    assert!(work::get(&conn, &song_id).unwrap().is_some());
    // Nothing destroyed: the clip waits in the trash, whole.
    assert!(
        kilna_lib::trash::list(&conn, &profile_id)
            .unwrap()
            .iter()
            .any(|entry| entry.entity_id == made.work.id)
    );
    // And what stands last in the log is an undo, which is not offered again:
    // one press took the whole gesture, and the next step back is not a part
    // of it.
    if let Some(next) = undo::last(&conn).unwrap() {
        let next = operation::by_id(&conn, &next.operation_id)
            .unwrap()
            .unwrap();
        assert!(
            next.params.get("id").and_then(|id| id.as_str()) != Some(made.work.id.as_str()),
            "a part of the gesture just taken back is offered: {}",
            next.kind
        );
    }
    let last = operation::latest(&conn, 1).unwrap().remove(0);
    assert!(last.kind.starts_with(undo::UNDO_PREFIX), "{}", last.kind);
}

/// A gesture is taken back whole or not at all: one operation of it that
/// cannot be reversed withdraws the offer, rather than leaving half of what
/// was asked for standing.
#[test]
fn a_gesture_holding_an_irreversible_operation_is_not_offered() {
    let (conn, _profile_id, _work_id) = workspace();

    kilna_lib::db::unit::atomically(&conn, |conn| {
        actions::work::create(
            conn,
            NewWork {
                kind: "song".into(),
                title: "Winter road".into(),
                ..NewWork::default()
            },
        )?;
        an_older_recount(conn);
        Ok(())
    })
    .unwrap();

    assert!(
        undo::last(&conn).unwrap().is_none(),
        "half a gesture is being offered: the creation without the resync recorded with it"
    );

    // The same creation alone, in a unit of its own, is offered as before.
    actions::work::create(
        &conn,
        NewWork {
            kind: "song".into(),
            title: "The long way round".into(),
            ..NewWork::default()
        },
    )
    .unwrap();
    assert_eq!(undo::last(&conn).unwrap().map(|offer| offer.also), Some(0));
}

/// The newest thing on offer, taken back; its action's name.
fn step(conn: &mut Connection) -> String {
    let offer = undo::last(conn).unwrap().expect("something to take back");
    take_back(conn, &offer);
    offer.action
}

/// A file attached goes to the trash with its bytes, and what was done before
/// it is reached by the next press (v1.9.2). Until then the walk stopped here.
#[test]
fn an_attached_file_is_taken_back_and_does_not_close_the_rest() {
    let (mut conn, profile_id, media) = fixtures::workspace_with_media();
    let work = fixtures::song(&conn, &profile_id, "Harbour lights");
    actions::work::update(
        &conn,
        &work.id,
        WorkPatch {
            title: Some("Winter road".into()),
            ..WorkPatch::default()
        },
    )
    .unwrap();
    let outside = tempfile::tempdir().unwrap();
    let source = fixtures::file(outside.path(), "cover.png");
    let attached = actions::asset::attach(
        &conn,
        media.path(),
        &source.to_string_lossy(),
        kilna_lib::asset::NewAsset {
            work_id: Some(work.id.clone()),
            ..kilna_lib::asset::NewAsset::default()
        },
    )
    .unwrap();

    assert_eq!(step(&mut conn), "undo.asset.attach");
    assert!(
        kilna_lib::asset::get(&conn, &attached.id)
            .unwrap()
            .is_none()
    );
    let trash = kilna_lib::trash::list(&conn, &profile_id).unwrap();
    assert_eq!(trash.len(), 1);
    kilna_lib::trash::restore(&conn, &trash[0].id).unwrap();
    let back = kilna_lib::asset::get(&conn, &attached.id).unwrap().unwrap();
    assert!(
        std::path::Path::new(&back.path).is_file(),
        "its bytes waited in the trash"
    );

    assert_eq!(step(&mut conn), "undo.work.update");
    let work = work::get(&conn, &work.id).unwrap().unwrap();
    assert_eq!(work.title, "Harbour lights");
}

/// Emptying the trash is not a wall: what was done before it is still there to
/// take back. A deletion it made final is one, and says its name.
#[test]
fn an_emptied_trash_is_stepped_over_and_what_it_took_is_not() {
    let (mut conn, profile_id, work_id) = workspace();
    let other = fixtures::song(&conn, &profile_id, "Glass orchard");
    actions::trash::discard(&conn, kilna_lib::trash::Entity::Work, &other.id).unwrap();
    edit(
        &mut conn,
        &profile_id,
        &work_id,
        WorkPatch {
            title: Some("Winter road".into()),
            ..WorkPatch::default()
        },
    );
    actions::trash::empty(&conn).unwrap();

    assert_eq!(step(&mut conn), "undo.work.update");
    let offer = undo::offer(&conn).unwrap();
    assert!(offer.undoable.is_none());
    assert_eq!(offer.stopped_by.unwrap().action, "undo.entity.discard");
}

/// A line of the dashboard is taken back like anything else a person wrote:
/// made, pinned, moved, rubbed out.
#[test]
fn a_line_of_the_dashboard_is_taken_back_step_by_step() {
    use kilna_lib::focus::{FocusNotePatch, NewFocusNote};
    let (mut conn, profile_id, _work_id) = workspace();
    let line = |body: &str| NewFocusNote {
        body: body.into(),
        work_id: None,
        due_on: None,
    };
    let first = actions::focus::create_note(&conn, line("ask the label")).unwrap();
    let second = actions::focus::create_note(&conn, line("send the stems")).unwrap();
    actions::focus::reorder_notes(&conn, &[second.id.clone(), first.id.clone()]).unwrap();
    let pinned = FocusNotePatch {
        pinned: Some(true),
        ..FocusNotePatch::default()
    };
    actions::focus::update_note(&conn, &first.id, pinned).unwrap();
    actions::focus::delete_note(&conn, &first.id).unwrap();
    let bodies = |conn: &Connection| -> Vec<(String, bool)> {
        kilna_lib::focus::notes(conn, &profile_id)
            .unwrap()
            .into_iter()
            .map(|note| (note.body, note.pinned_at.is_some()))
            .collect()
    };
    let said = |body: &str, pinned: bool| (body.to_owned(), pinned);
    assert_eq!(bodies(&conn), [said("send the stems", false)]);

    assert_eq!(step(&mut conn), "undo.entity.discard");
    assert_eq!(
        bodies(&conn),
        [said("ask the label", true), said("send the stems", false)]
    );
    assert_eq!(step(&mut conn), "undo.focusNote.update");
    assert_eq!(
        bodies(&conn),
        [said("send the stems", false), said("ask the label", false)]
    );
    assert_eq!(step(&mut conn), "undo.focusNote.reorder");
    assert_eq!(
        bodies(&conn),
        [said("ask the label", false), said("send the stems", false)]
    );
    assert_eq!(step(&mut conn), "undo.focusNote.create");
    assert_eq!(bodies(&conn), [said("ask the label", false)]);
}

/// Statuses recounted across the catalogue go back to what they were, and the
/// undo does not recount them on its way out.
#[test]
fn recounted_statuses_go_back_to_what_they_were() {
    let (mut conn, _profile_id, work_id) = workspace();
    conn.execute(
        "UPDATE work SET status = 'released' WHERE id = ?1",
        [&work_id],
    )
    .unwrap();
    let changes = actions::work::resync_statuses(&conn).unwrap();
    assert_eq!(changes.len(), 1, "the status drifted from the facts");

    assert_eq!(step(&mut conn), "undo.status.resync");
    assert_eq!(
        work::get(&conn, &work_id).unwrap().unwrap().status,
        "released"
    );
}
