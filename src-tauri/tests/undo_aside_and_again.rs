//! Doing again what was taken back, taking one change back from the middle,
//! and a short's stretches as they stood before (v1.9.3, ADR 0176).

use kilna_lib::cut::{CutPatch, NewCut};
use kilna_lib::undo::{self, Undoable, again, aside};
use kilna_lib::work::{self, WorkPatch};
use kilna_lib::{actions, cut, cut_history, fixtures, operation, replay, trash};
use rusqlite::Connection;

fn title(conn: &Connection, id: &str, to: &str) {
    let patch = WorkPatch {
        title: Some(to.into()),
        ..WorkPatch::default()
    };
    actions::work::update(conn, id, patch).unwrap();
}

fn titled(conn: &Connection, id: &str) -> String {
    work::get(conn, id).unwrap().unwrap().title
}

fn back(conn: &Connection) -> Undoable {
    let offer = undo::last(conn).unwrap().expect("something to take back");
    actions::trash::undo(conn, &offer.operation_id).unwrap()
}

fn forward(conn: &Connection) -> Undoable {
    let offer = again::offer(conn).unwrap().expect("something to do again");
    actions::trash::redo(conn, &offer.operation_id).unwrap()
}

/// Back and forth over the same steps, any number of times, and a new change
/// starts a new line.
#[test]
fn what_was_taken_back_is_done_again_step_by_step() {
    let (conn, profile_id) = fixtures::workspace();
    let song = fixtures::song(&conn, &profile_id, "Harbour lights");
    title(&conn, &song.id, "Winter road");
    title(&conn, &song.id, "Tar");
    assert!(again::offer(&conn).unwrap().is_none(), "nothing taken back");

    for _ in 0..2 {
        back(&conn);
        back(&conn);
        assert_eq!(titled(&conn, &song.id), "Harbour lights");
        assert_eq!(forward(&conn).action, "undo.work.update");
        assert_eq!(titled(&conn, &song.id), "Winter road");
        forward(&conn);
        assert_eq!(titled(&conn, &song.id), "Tar");
        assert!(again::offer(&conn).unwrap().is_none());
    }

    back(&conn);
    title(&conn, &song.id, "Glass orchard");
    assert!(again::offer(&conn).unwrap().is_none(), "a new line begins");
    back(&conn);
    forward(&conn);
    assert_eq!(titled(&conn, &song.id), "Glass orchard");
    assert!(
        again::offer(&conn).unwrap().is_none(),
        "the older undo is past a change that stands"
    );
}

/// A thing made, unmade and made again is the same thing with what hung on
/// it; one deleted again is under the entry its undo looks for.
#[test]
fn what_was_made_and_what_was_deleted_come_and_go_whole() {
    let (conn, profile_id) = fixtures::workspace();
    let song = actions::work::create(
        &conn,
        work::NewWork {
            kind: "song".into(),
            title: "Harbour lights".into(),
            ..work::NewWork::default()
        },
    )
    .unwrap();
    back(&conn);
    assert!(work::get(&conn, &song.id).unwrap().is_none());
    forward(&conn);
    assert_eq!(titled(&conn, &song.id), "Harbour lights");

    actions::trash::discard(&conn, trash::Entity::Work, &song.id).unwrap();
    back(&conn);
    forward(&conn);
    assert!(work::get(&conn, &song.id).unwrap().is_none());
    assert_eq!(trash::list(&conn, &profile_id).unwrap().len(), 1);
    back(&conn);
    assert_eq!(titled(&conn, &song.id), "Harbour lights");
}

/// Everything undo can take back is known to the replay, which is what does
/// it again. A kind that is not says so in `again::repeatable`.
#[test]
fn every_kind_that_can_be_done_again_is_known_to_the_replay() {
    let read = |path: &str| {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        std::fs::read_to_string(root.join(path)).unwrap()
    };
    let source = read("src/undo.rs");
    let from = source.find("pub fn reversible").unwrap();
    let body = &source[from..from + source[from..].find("\n}").unwrap()];
    let kinds: Vec<&str> = body
        .split('"')
        .filter(|word| word.contains('.') && !word.contains(' '))
        .collect();
    assert!(kinds.len() > 60, "the scan found almost nothing");
    let replayed = read("src/replay.rs");
    let unknown: Vec<&&str> = kinds
        .iter()
        .filter(|kind| again::repeatable(kind))
        .filter(|kind| !replayed.contains(&format!("\"{kind}\"")))
        .collect();
    assert!(
        unknown.is_empty(),
        "nothing here can do these again: {unknown:?}"
    );
}

/// The log says the whole of it: rebuilt from the log alone, the workspace is
/// where the undos and the redos left it.
#[test]
fn a_replay_goes_back_and_forth_as_the_person_did() {
    let (conn, profile_id) = fixtures::workspace();
    let made = actions::work::create(
        &conn,
        work::NewWork {
            kind: "song".into(),
            title: "Harbour lights".into(),
            ..work::NewWork::default()
        },
    )
    .unwrap();
    title(&conn, &made.id, "Winter road");
    title(&conn, &made.id, "Tar");
    back(&conn);
    back(&conn);
    back(&conn);
    forward(&conn);
    forward(&conn);
    let _ = profile_id;

    let (mut into, _) = fixtures::workspace();
    let report = replay::rebuild(&conn, &mut into).unwrap();
    assert_eq!(report.unknown, Vec::<String>::new());
    assert_eq!(titled(&into, &made.id), "Winter road");
}

/// One change out of the middle goes back where nothing stands on it, and the
/// rest stays. Where a later one does, that one is named and nothing moves.
#[test]
fn one_change_is_taken_back_from_the_middle() {
    let (conn, profile_id) = fixtures::workspace();
    let song = fixtures::song(&conn, &profile_id, "Harbour lights");
    title(&conn, &song.id, "Winter road");
    let tempo = WorkPatch {
        meta: Some(
            serde_json::json!({ "bpm": 92 })
                .as_object()
                .unwrap()
                .clone(),
        ),
        ..WorkPatch::default()
    };
    actions::work::update(&conn, &song.id, tempo).unwrap();
    let version = actions::version::create(
        &conn,
        &song.id,
        work::version::NewVersion {
            role: "lyrics".into(),
            body: "The lamps go out one by one".into(),
            ..work::version::NewVersion::default()
        },
    )
    .unwrap();

    let changes = aside::of_work(&conn, &song.id).unwrap();
    let kinds: Vec<&str> = changes
        .iter()
        .map(|one| one.change.action.as_str())
        .collect();
    assert_eq!(
        kinds,
        [
            "undo.version.create",
            "undo.work.update",
            "undo.work.update"
        ]
    );
    assert!(
        changes
            .iter()
            .all(|one| one.possible && one.under.is_none())
    );

    let renamed = &changes[2].change;
    actions::trash::undo_change(&conn, &renamed.operation_id).unwrap();
    let now = work::get(&conn, &song.id).unwrap().unwrap();
    assert_eq!(now.title, "Harbour lights");
    assert_eq!(now.meta["bpm"], 92, "the tempo set since stays");
    assert!(work::version::get(&conn, &version.id).unwrap().is_some());

    // It is done again like any undo, and a rename over it stands on it.
    forward(&conn);
    title(&conn, &song.id, "Tar");
    let changes = aside::of_work(&conn, &song.id).unwrap();
    let under = changes[3]
        .under
        .as_ref()
        .expect("a later rename stands on it");
    assert_eq!(under.operation_id, changes[0].change.operation_id);
    let refused = actions::trash::undo_change(&conn, &changes[3].change.operation_id);
    assert!(matches!(
        refused.unwrap_err(),
        kilna_lib::error::Error::Refused(refusal) if refusal.code == "undo.stoodOn"
    ));
    assert_eq!(titled(&conn, &song.id), "Tar");
}

/// What was made is not taken back from under an edit of it.
#[test]
fn a_thing_edited_since_is_not_taken_back_from_under_the_edit() {
    let (conn, _, short) = a_short();
    let cuts = cut::for_work(&conn, &short).unwrap();
    let moved = CutPatch {
        ends_at: Some(9.0),
        ..CutPatch::default()
    };
    actions::cut::update(&conn, &cuts[0].id, moved).unwrap();

    let changes = aside::of_work(&conn, &short).unwrap();
    assert_eq!(changes[0].change.action, "undo.cut.update");
    let made = |at: usize| (&changes[at].change.action, changes[at].under.is_some());
    assert_eq!(made(1), (&"undo.cut.create".to_owned(), false));
    assert_eq!(made(2), (&"undo.cut.create".to_owned(), true));
}

/// A short of two stretches out of one clip: 0-10 and 20-30.
fn a_short() -> (Connection, String, String) {
    let (conn, profile_id) = fixtures::workspace();
    let clip = fixtures::video(&conn, &profile_id, "Harbour lights (clip)");
    let short = fixtures::video(&conn, &profile_id, "Harbour lights (short)");
    for from in [0.0, 20.0] {
        take(&conn, &short.id, &clip.id, from);
    }
    (conn, clip.id, short.id)
}

fn take(conn: &Connection, short: &str, clip: &str, from: f64) {
    let new = NewCut {
        work_id: short.into(),
        source_id: clip.into(),
        starts_at: from,
        ends_at: from + 10.0,
        position: None,
        label: None,
    };
    actions::cut::create(conn, new).unwrap();
}

fn spans(cuts: &[cut::Cut]) -> Vec<(f64, f64)> {
    cuts.iter()
        .map(|one| (one.starts_at, one.ends_at))
        .collect()
}

/// An evening of trying: a stretch moved, one taken off, the order turned
/// round. Any state of it is brought back, whatever came after, and the return
/// is one step of undo.
#[test]
fn the_stretches_come_back_to_any_way_they_stood() {
    let (conn, clip, short) = a_short();
    let now = |conn: &Connection| cut::for_work(conn, &short).unwrap();
    let first = now(&conn);
    let moved = CutPatch {
        starts_at: Some(4.0),
        ..CutPatch::default()
    };
    actions::cut::update(&conn, &first[0].id, moved).unwrap();
    actions::cut::reorder(&conn, &short, &[first[1].id.clone(), first[0].id.clone()]).unwrap();
    actions::trash::discard(&conn, trash::Entity::Cut, &first[1].id).unwrap();
    take(&conn, &short, &clip, 40.0);
    // Another work's change is no state of this one.
    title(&conn, &clip, "Harbour lights (long)");

    let logged = operation::count(&conn).unwrap();
    let states = cut_history::of_work(&conn, &short).unwrap();
    assert_eq!(
        operation::count(&conn).unwrap(),
        logged,
        "a look writes nothing"
    );
    assert_eq!(spans(&now(&conn)), [(4.0, 10.0), (40.0, 50.0)]);
    let stood: Vec<_> = states.iter().map(|one| spans(&one.cuts)).collect();
    assert_eq!(
        stood,
        [
            vec![(4.0, 10.0)],
            vec![(20.0, 30.0), (4.0, 10.0)],
            vec![(4.0, 10.0), (20.0, 30.0)],
            vec![(0.0, 10.0), (20.0, 30.0)],
            vec![(0.0, 10.0)],
            vec![],
        ]
    );

    let wanted = &states[3].until.operation_id;
    let brought = actions::cut::bring_back(&conn, &short, wanted).unwrap();
    assert_eq!(spans(&brought), [(0.0, 10.0), (20.0, 30.0)]);
    assert_eq!(
        brought[1].id, first[1].id,
        "the same stretch, out of the trash"
    );

    let taken = back(&conn);
    assert_eq!(taken.action, "undo.gesture.restoreCuts");
    assert_eq!(spans(&now(&conn)), [(4.0, 10.0), (40.0, 50.0)]);
}
