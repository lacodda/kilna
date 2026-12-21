//! Several files of a work at once (v0.201, task 3208): moved into a folder
//! inside the work's, or marked as candidates for its cover - each one
//! gesture, taken back by one undo.

use super::*;

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// Files move into a folder inside the work's, made for them: their rows
/// follow, and so does the finished file the work was said to be. One undo
/// puts them all back.
#[test]
fn files_move_into_a_folder_with_their_rows_and_come_back_on_undo() {
    let at = place();
    let still = at.lay("still.png", b"one");
    let take = at.lay("take.mov", b"two");
    let finished = at.lay("final.mp4", b"three");
    let record = at.attach(&still, asset::CANDIDATE);
    crate::actions::work::update(
        &at.conn,
        &at.work.id,
        crate::work::WorkPatch {
            file: Some(Some("final.mp4".into())),
            ..Default::default()
        },
    )
    .unwrap();

    let moved = crate::actions::file::move_into(
        &at.conn,
        &at.work.id,
        &[text(&still), text(&take), text(&finished)],
        "old/takes",
    )
    .unwrap();

    assert_eq!(moved, 3);
    let into = at.folder.join("old").join("takes");
    assert!(!still.exists() && !take.exists() && !finished.exists());
    assert!(into.join("still.png").is_file() && into.join("take.mov").is_file());
    let row = crate::asset::get(&at.conn, &record.id).unwrap().unwrap();
    assert!(folder::same_place(
        Path::new(&row.path),
        &into.join("still.png")
    ));
    let work = crate::work::get(&at.conn, &at.work.id).unwrap().unwrap();
    assert_eq!(work.file.as_deref(), Some("old/takes/final.mp4"));

    let offer = crate::undo::last(&at.conn).unwrap().expect("offered");
    assert_eq!(offer.action, "undo.file.moveAll");
    crate::undo::undo(&at.conn, &offer.operation_id).unwrap();
    assert!(still.is_file() && take.is_file() && finished.is_file());
    let row = crate::asset::get(&at.conn, &record.id).unwrap().unwrap();
    assert!(folder::same_place(Path::new(&row.path), &still));
    let work = crate::work::get(&at.conn, &at.work.id).unwrap().unwrap();
    assert_eq!(work.file.as_deref(), Some("final.mp4"));
}

/// A move is refused whole - nothing moves - when a name is taken where the
/// files go, when the folder climbs out of the work's, and when the cloud
/// holds another file of the name where one goes (v0.257).
#[test]
fn a_move_is_refused_whole_rather_than_done_in_part() {
    let at = place();
    let first = at.lay("a.png", b"one");
    let second = at.lay("b.png", b"two");
    at.lay("old/b.png", b"there already");

    let code = |into: &str| {
        crate::actions::file::move_into(&at.conn, &at.work.id, &[text(&first), text(&second)], into)
            .unwrap_err()
            .refusal()
            .map(|refusal| refusal.code.to_owned())
    };
    assert_eq!(code("old").as_deref(), Some("folder.nameTaken"));
    assert_eq!(code("../elsewhere").as_deref(), Some("folder.fileOutside"));
    assert!(first.is_file() && second.is_file());

    let root = folder::root(&at.conn, &at.profile_id).unwrap().unwrap();
    let only_there =
        crate::cloud::place_of(Path::new(&root), "/", &at.folder.join("new").join("b.png"))
            .unwrap();
    crate::cloud::record::found(
        &at.conn,
        &at.profile_id,
        &only_there,
        9,
        false,
        "2030-01-01T00:00:00.000Z",
    )
    .unwrap();
    assert_eq!(code("new").as_deref(), Some("cloud.nameTaken"));
    assert!(first.is_file() && second.is_file());
    assert!(!at.folder.join("new").join("a.png").exists());
}

/// A file the cloud holds moves with its copy there (v0.257, ADR 0152): the
/// record follows at once, a move in the cloud waits, and the undo takes
/// the file back with nothing left to move.
#[test]
fn a_file_the_cloud_holds_moves_with_its_copy_and_comes_back_on_undo() {
    let at = place();
    let first = at.lay("a.png", b"one");
    let root = folder::root(&at.conn, &at.profile_id).unwrap().unwrap();
    let placed = crate::cloud::place_of(Path::new(&root), "/", &first).unwrap();
    let stand = crate::file_index::stand_of(&first).unwrap();
    crate::cloud::record::up(
        &at.conn,
        &at.profile_id,
        &placed,
        stand,
        "2030-01-01T00:00:00.000Z",
    )
    .unwrap();

    crate::actions::file::move_into(&at.conn, &at.work.id, &[text(&first)], "new").unwrap();

    let moved = at.folder.join("new").join("a.png");
    assert!(moved.is_file());
    let there = crate::cloud::place_of(Path::new(&root), "/", &moved).unwrap();
    let known = crate::cloud::record::get(&at.conn, &at.profile_id, &there.key)
        .unwrap()
        .expect("the record followed the file");
    assert_eq!(known.remote, placed.remote, "the copy is where it went up");
    let waiting = crate::cloud::queue::list(&at.conn, &at.profile_id).unwrap();
    assert_eq!(waiting.len(), 1);
    assert_eq!(waiting[0].direction, crate::cloud::queue::Direction::Move);
    assert_eq!(waiting[0].written, there.written);

    let offer = crate::undo::last(&at.conn).unwrap().expect("offered");
    crate::undo::undo(&at.conn, &offer.operation_id).unwrap();

    assert!(first.is_file());
    assert!(
        crate::cloud::queue::list(&at.conn, &at.profile_id)
            .unwrap()
            .is_empty(),
        "back where its copy is: nothing to move"
    );
    assert!(
        crate::cloud::record::get(&at.conn, &at.profile_id, &placed.key)
            .unwrap()
            .is_some()
    );
}

/// Pictures of the folder are marked as candidates where they lie; one
/// recorded already and a file that is no picture are passed over. The
/// undo lets the records go and leaves every file.
#[test]
fn pictures_are_marked_as_candidates_and_let_go_on_undo() {
    let at = place();
    let loose = at.lay("loose.png", b"one");
    let kept = at.lay("kept.jpg", b"two");
    let words = at.lay("notes.txt", b"three");
    at.attach(&kept, asset::CANDIDATE);

    let marked = crate::actions::asset::mark_candidates(
        &at.conn,
        &at.media,
        &at.work.id,
        &[text(&loose), text(&kept), text(&words)],
    )
    .unwrap();

    assert_eq!(marked, 1);
    assert_eq!(at.named("loose.png").roles, [FileRole::Candidate]);
    assert!(at.named("notes.txt").roles.is_empty());
    assert!(folder::same_place(
        Path::new(&at.named("loose.png").path),
        &loose
    ));

    let offer = crate::undo::last(&at.conn).unwrap().expect("offered");
    assert_eq!(offer.action, "undo.asset.markCandidates");
    crate::undo::undo(&at.conn, &offer.operation_id).unwrap();
    assert!(at.named("loose.png").roles.is_empty());
    assert!(loose.is_file(), "the file stays where it lay");
    assert_eq!(at.named("kept.jpg").roles, [FileRole::Candidate]);
}

/// A file carried onto the top of the list goes to the top of the work's
/// folder (v0.202): an empty folder is the work's own.
#[test]
fn a_file_moves_up_to_the_top_of_the_works_folder() {
    let at = place();
    let deep = at.lay("old/takes/take.mov", b"one");
    let moved = crate::actions::file::move_into(&at.conn, &at.work.id, &[text(&deep)], "").unwrap();
    assert_eq!(moved, 1);
    assert!(!deep.exists());
    assert!(at.folder.join("take.mov").is_file());
}

/// Files chosen together take the names the dialog showed, each in the
/// folder it lies in, under a gesture of their own; one undo gives every
/// name back (v0.263).
#[test]
fn files_chosen_together_are_renamed_as_one_gesture_and_named_back_on_undo() {
    let at = place();
    let first = at.lay("IMG_0412.png", b"one");
    let second = at.lay("takes/IMG_0413.mov", b"two");
    let record = at.attach(&first, asset::CANDIDATE);
    let renaming = |from: &Path, to: &str| crate::naming::plan::Renaming {
        from: text(from),
        to: text(&from.with_file_name(to)),
        from_relative: String::new(),
        to_relative: String::new(),
    };
    let plan = [
        renaming(&first, "Harbour 1.png"),
        renaming(&second, "Harbour 2.mov"),
    ];

    let renamed = crate::actions::file::rename_chosen(&at.conn, &at.work.id, &plan).unwrap();

    assert_eq!(renamed, 2);
    let (now_first, now_second) = (
        at.folder.join("Harbour 1.png"),
        at.folder.join("takes").join("Harbour 2.mov"),
    );
    assert!(now_first.is_file() && now_second.is_file());
    assert!(!first.exists() && !second.exists());
    let row = crate::asset::get(&at.conn, &record.id).unwrap().unwrap();
    assert!(folder::same_place(Path::new(&row.path), &now_first));

    let offer = crate::undo::last(&at.conn).unwrap().expect("offered");
    assert_eq!(offer.action, "undo.file.renameChosen");
    crate::undo::undo(&at.conn, &offer.operation_id).unwrap();
    assert!(first.is_file() && second.is_file());
    let row = crate::asset::get(&at.conn, &record.id).unwrap().unwrap();
    assert!(folder::same_place(Path::new(&row.path), &first));
}

/// A name another file of the folder has refuses the whole plan before a
/// file is touched.
#[test]
fn a_chosen_rename_onto_a_name_taken_touches_nothing() {
    let at = place();
    let first = at.lay("a.png", b"one");
    let second = at.lay("b.png", b"two");
    at.lay("Harbour 2.png", b"there");
    let renaming = |from: &Path, to: &str| crate::naming::plan::Renaming {
        from: text(from),
        to: text(&from.with_file_name(to)),
        from_relative: String::new(),
        to_relative: String::new(),
    };
    let plan = [
        renaming(&first, "Harbour 1.png"),
        renaming(&second, "Harbour 2.png"),
    ];

    let refused = crate::actions::file::rename_chosen(&at.conn, &at.work.id, &plan).unwrap_err();

    assert_eq!(
        refused
            .refusal()
            .map(|refusal| refusal.code.to_owned())
            .as_deref(),
        Some("folder.nameTaken")
    );
    assert!(first.is_file() && second.is_file());
    assert!(!at.folder.join("Harbour 1.png").exists());
}

/// A file named again only in case is the same file, not a name taken.
#[test]
fn a_chosen_rename_may_change_only_the_case() {
    let at = place();
    let first = at.lay("harbour.png", b"one");
    let plan = [crate::naming::plan::Renaming {
        from: text(&first),
        to: text(&first.with_file_name("Harbour.png")),
        from_relative: String::new(),
        to_relative: String::new(),
    }];

    let renamed = crate::actions::file::rename_chosen(&at.conn, &at.work.id, &plan).unwrap();

    assert_eq!(renamed, 1);
    let names: Vec<String> = std::fs::read_dir(&at.folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(names.contains(&"Harbour.png".to_owned()), "{names:?}");
}
