use super::*;

/// A space with its media folder at `old/`: a song's folder named by its
/// title, a short's inside it, a row naming the song's mix, and a library of
/// no work's beside them.
fn space() -> (Connection, String, tempfile::TempDir, crate::work::Work) {
    let (conn, profile_id) = crate::fixtures::workspace();
    let dir = tempfile::tempdir().unwrap();
    let old = dir.path().join("old");
    std::fs::create_dir_all(old.join("_library")).unwrap();
    std::fs::write(old.join("_library").join("loop.wav"), b"loop").unwrap();
    crate::folder::set_root(
        &conn,
        &profile_id,
        Some(&old.to_string_lossy()),
        "2030-01-01T00:00:00.000Z",
    )
    .unwrap();
    let mut config = crate::profile::config_for(&conn, &profile_id).unwrap();
    for kind in &mut config.work_kinds {
        match kind.key.as_str() {
            "song" => kind.folder = Some("{title}".into()),
            "short" => kind.folder = Some("{origin.title}/shorts/{n}".into()),
            _ => {}
        }
    }
    crate::profile::update_config(&conn, &profile_id, &config).unwrap();
    let config = crate::profile::config_for(&conn, &profile_id).unwrap();
    let song = crate::fixtures::song(&conn, &profile_id, "Harbour lights");
    let short = crate::actions::work::derive(&conn, &song.id, "short", None, None, None)
        .unwrap()
        .work;
    for (work, name) in [(&song, "mix.wav"), (&short, "cut.mp4")] {
        let made = crate::folder::ensure(&conn, &config, work).unwrap();
        std::fs::write(Path::new(&made.path.unwrap()).join(name), name).unwrap();
    }
    conn.execute(
        "INSERT INTO asset (id, profile_id, work_id, kind, path, created_at)
         VALUES ('mix', ?1, ?2, 'attachment', ?3, 't')",
        rusqlite::params![
            profile_id,
            song.id,
            old.join("Harbour lights").join("mix.wav").to_string_lossy()
        ],
    )
    .unwrap();
    (conn, profile_id, dir, song)
}

fn asked(to: &Path, templates: &[(&str, &str)]) -> MediaMoveRequest {
    MediaMoveRequest {
        to_root: to.to_string_lossy().into_owned(),
        templates: templates
            .iter()
            .map(|(kind, folder)| KindFolder {
                kind: (*kind).into(),
                folder: (*folder).into(),
            })
            .collect(),
        rest: false,
    }
}

fn path_of_mix(conn: &Connection) -> String {
    conn.query_row("SELECT path FROM asset WHERE id = 'mix'", [], |row| {
        row.get(0)
    })
    .unwrap()
}

/// The folder moves, the works' folders go where the new templates put
/// them under it - a short's out of its song's, once that has carried it
/// along - the row follows the mix, and the library of no work stays. One
/// undo puts every folder, the root and the template back.
#[test]
fn the_media_folder_moves_with_its_works_and_comes_back() {
    let (conn, profile_id, dir, _) = space();
    let (old, new) = (dir.path().join("old"), dir.path().join("new"));
    let request = asked(&new, &[("song", "songs/{title}")]);

    let shown = plan(&conn, &profile_id, &request).unwrap();
    let pairs: Vec<(PathBuf, PathBuf)> = shown
        .moves
        .iter()
        .map(|one| (PathBuf::from(&one.from), PathBuf::from(&one.to)))
        .collect();
    assert_eq!(
        pairs,
        [
            (
                old.join("Harbour lights"),
                new.join("songs").join("Harbour lights")
            ),
            (
                old.join("Harbour lights").join("shorts").join("1"),
                new.join("Harbour lights").join("shorts").join("1")
            ),
        ]
    );
    assert!(shown.held.is_empty(), "{:?}", shown.held);
    assert_eq!(
        (shown.moves[0].files, shown.moves[1].files, shown.files),
        (1, 1, 2),
        "a folder that moves on its own is not counted twice"
    );
    assert_eq!(shown.templates.len(), 1);
    assert_eq!(
        (shown.left.files, shown.left.names.clone()),
        (1, vec!["_library".to_owned()])
    );
    assert!(shown.same_volume);

    let moved =
        crate::actions::media_folder::move_media_folder(&conn, &profile_id, &request, &shown.moves)
            .unwrap();
    assert_eq!((moved.folders, moved.files), (2, 2));
    assert!(new.join("songs/Harbour lights/mix.wav").is_file());
    assert!(new.join("Harbour lights/shorts/1/cut.mp4").is_file());
    assert!(
        !new.join("songs/Harbour lights/shorts").exists(),
        "what the short left is taken away"
    );
    assert!(!old.join("Harbour lights").exists());
    assert!(
        old.join("_library/loop.wav").is_file(),
        "no work's files stay"
    );
    assert!(same_place(
        Path::new(&path_of_mix(&conn)),
        &new.join("songs/Harbour lights/mix.wav")
    ));
    assert_eq!(
        crate::folder::root(&conn, &profile_id).unwrap().as_deref(),
        Some(new.to_string_lossy().as_ref())
    );
    let config = crate::profile::config_for(&conn, &profile_id).unwrap();
    let song_folder = |config: &ProfileConfig| {
        config
            .work_kinds
            .iter()
            .find(|kind| kind.key == "song")
            .and_then(|kind| kind.folder.clone())
    };
    assert_eq!(song_folder(&config).as_deref(), Some("songs/{title}"));

    let offer = crate::undo::last(&conn).unwrap().unwrap();
    assert_eq!(offer.action, "undo.media.move");
    crate::undo::undo(&conn, &offer.operation_id).unwrap();
    assert!(old.join("Harbour lights/mix.wav").is_file());
    assert!(old.join("Harbour lights/shorts/1/cut.mp4").is_file());
    assert!(!new.join("songs").exists() && !new.join("Harbour lights").exists());
    assert!(same_place(
        Path::new(&path_of_mix(&conn)),
        &old.join("Harbour lights/mix.wav")
    ));
    assert_eq!(
        crate::folder::root(&conn, &profile_id).unwrap().as_deref(),
        Some(old.to_string_lossy().as_ref())
    );
    let config = crate::profile::config_for(&conn, &profile_id).unwrap();
    assert_eq!(song_folder(&config).as_deref(), Some("{title}"));
}

/// The layout a music channel grew up in - a month's folder of the shared
/// `Music/` folder, `Music/{month}/DC - {month}`, every track's files named
/// after it - moved to a folder of the channel's own, `{month}` under it.
/// A month's folder moves once with all its works, the folders it leaves
/// empty go, and what is no work's stays (v0.192, the owner's layout).
#[test]
fn a_month_folder_moves_once_to_a_channel_of_its_own() {
    let (conn, profile_id) = crate::fixtures::workspace();
    let dir = tempfile::tempdir().unwrap();
    let old = dir.path().join("YouTube");
    let new = dir.path().join("Channels").join("Dawn Chorus");
    std::fs::create_dir_all(old.join("_All")).unwrap();
    std::fs::write(old.join("_All").join("playlist.txt"), b"all").unwrap();
    crate::folder::set_root(
        &conn,
        &profile_id,
        Some(&old.to_string_lossy()),
        "2030-01-01T00:00:00.000Z",
    )
    .unwrap();
    let mut config = crate::profile::config_for(&conn, &profile_id).unwrap();
    for kind in &mut config.work_kinds {
        if kind.key == "song" {
            kind.folder = Some("Music/{month}/DC - {month}".into());
            kind.files_named = Some("{title}".into());
        }
    }
    crate::profile::update_config(&conn, &profile_id, &config).unwrap();
    for (title, month) in [
        ("Dusk", "2026-12"),
        ("Harbour lights", "2026-12"),
        ("Low tide", "2027-01"),
    ] {
        let song = crate::fixtures::song(&conn, &profile_id, title);
        conn.execute(
            "UPDATE work SET meta = json_set(meta, '$.month', ?2) WHERE id = ?1",
            rusqlite::params![song.id, month],
        )
        .unwrap();
        let folder = old.join("Music").join(month).join(format!("DC - {month}"));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(format!("{title}.wav")), title).unwrap();
    }
    let request = asked(&new, &[("song", "{month}")]);

    let shown = plan(&conn, &profile_id, &request).unwrap();
    let mut moves: Vec<(PathBuf, Vec<String>)> = shown
        .moves
        .iter()
        .map(|one| {
            let mut works = one.works.clone();
            works.sort();
            (PathBuf::from(&one.to), works)
        })
        .collect();
    moves.sort();
    assert_eq!(
        moves,
        [
            (
                new.join("2026-12"),
                vec!["Dusk".to_owned(), "Harbour lights".to_owned()]
            ),
            (new.join("2027-01"), vec!["Low tide".to_owned()]),
        ]
    );
    assert_eq!(shown.left.names, ["_All"]);
    crate::actions::media_folder::move_media_folder(&conn, &profile_id, &request, &shown.moves)
        .unwrap();

    for (month, title) in [
        ("2026-12", "Dusk"),
        ("2026-12", "Harbour lights"),
        ("2027-01", "Low tide"),
    ] {
        assert!(
            new.join(month).join(format!("{title}.wav")).is_file(),
            "{title}"
        );
    }
    assert!(!old.join("Music").exists(), "the folders it left empty go");
    assert!(
        old.join("_All/playlist.txt").is_file(),
        "no work's files stay"
    );
}

/// Where a folder would go something already is: the plan says so, and a
/// move is refused whole - nothing moves, nothing points elsewhere.
#[test]
fn a_taken_place_holds_the_move() {
    let (conn, profile_id, dir, _) = space();
    let (old, new) = (dir.path().join("old"), dir.path().join("new"));
    std::fs::create_dir_all(new.join("songs/Harbour lights")).unwrap();
    std::fs::write(new.join("songs/Harbour lights/other.wav"), b"other").unwrap();
    let request = asked(&new, &[("song", "songs/{title}")]);

    let shown = plan(&conn, &profile_id, &request).unwrap();
    assert_eq!(shown.held.len(), 1);
    assert_eq!(shown.held[0].reason, HeldReason::Taken);
    let refused =
        crate::actions::media_folder::move_media_folder(&conn, &profile_id, &request, &shown.moves)
            .unwrap_err();
    assert_eq!(
        refused.refusal().map(|refusal| refusal.code),
        Some("media.held")
    );
    assert!(old.join("Harbour lights/mix.wav").is_file());
    assert!(same_place(
        Path::new(&path_of_mix(&conn)),
        &old.join("Harbour lights/mix.wav")
    ));
}

/// What the person saw is what moves: a plan that reads otherwise now is
/// refused, and a new template that names no folder for a work holds it.
#[test]
fn a_move_is_what_was_seen() {
    let (conn, profile_id, dir, song) = space();
    let new = dir.path().join("new");
    let request = asked(&new, &[]);
    let shown = plan(&conn, &profile_id, &request).unwrap();
    assert_eq!(shown.moves.len(), 1, "the short rides along with its song");
    let refused = crate::actions::media_folder::move_media_folder(
        &conn,
        &profile_id,
        &request,
        &shown.moves[..0],
    )
    .unwrap_err();
    assert_eq!(
        refused.refusal().map(|refusal| refusal.code),
        Some("media.planChanged")
    );

    let unfilled = asked(&new, &[("song", "{lyricist}")]);
    let shown = plan(&conn, &profile_id, &unfilled).unwrap();
    assert!(
        shown
            .held
            .iter()
            .any(|one| one.reason == HeldReason::Unfilled && one.works == [song.title.clone()]),
        "{:?}",
        shown.held
    );
}

/// Everything the old folder holds goes when asked (v0.264): the library of
/// no work's and a loose file each keep their place under the new folder,
/// the row naming the loop follows it, and the old folder, empty, goes.
/// One undo puts it all back, the old folder made again.
#[test]
fn the_rest_goes_along_when_asked_and_comes_back() {
    let (conn, profile_id, dir, song) = space();
    let (old, new) = (dir.path().join("old"), dir.path().join("new"));
    std::fs::write(old.join("read me.txt"), b"notes").unwrap();
    conn.execute(
        "INSERT INTO asset (id, profile_id, work_id, kind, path, created_at)
         VALUES ('loop', ?1, ?2, 'attachment', ?3, 't')",
        rusqlite::params![
            profile_id,
            song.id,
            old.join("_library").join("loop.wav").to_string_lossy()
        ],
    )
    .unwrap();
    let mut request = asked(&new, &[]);
    request.rest = true;

    let shown = plan(&conn, &profile_id, &request).unwrap();
    let rest: Vec<(PathBuf, PathBuf, u64)> = shown
        .rest
        .iter()
        .map(|one| (PathBuf::from(&one.from), PathBuf::from(&one.to), one.files))
        .collect();
    assert_eq!(
        rest,
        [
            (old.join("_library"), new.join("_library"), 1),
            (old.join("read me.txt"), new.join("read me.txt"), 1),
        ]
    );
    assert!(shown.held.is_empty(), "{:?}", shown.held);
    assert_eq!(shown.files, 4, "the works' two and the rest's two");

    let seen: Vec<MediaShift> = shown.moves.iter().chain(&shown.rest).cloned().collect();
    crate::actions::media_folder::move_media_folder(&conn, &profile_id, &request, &shown.moves)
        .map(|_| ())
        .expect_err("the rest was asked for and not seen");
    crate::actions::media_folder::move_media_folder(&conn, &profile_id, &request, &seen).unwrap();
    assert!(new.join("_library/loop.wav").is_file());
    assert!(new.join("read me.txt").is_file());
    assert!(new.join("Harbour lights/mix.wav").is_file());
    assert!(!old.exists(), "the old folder, left empty, goes");
    let path_of_loop = || -> String {
        conn.query_row("SELECT path FROM asset WHERE id = 'loop'", [], |row| {
            row.get(0)
        })
        .unwrap()
    };
    assert!(same_place(
        Path::new(&path_of_loop()),
        &new.join("_library/loop.wav")
    ));

    let offer = crate::undo::last(&conn).unwrap().unwrap();
    crate::undo::undo(&conn, &offer.operation_id).unwrap();
    assert!(old.join("_library/loop.wav").is_file());
    assert!(old.join("read me.txt").is_file());
    assert!(old.join("Harbour lights/mix.wav").is_file());
    assert!(!new.join("_library").exists() && !new.join("read me.txt").exists());
    assert!(same_place(
        Path::new(&path_of_loop()),
        &old.join("_library/loop.wav")
    ));
}

/// What lies in no work's folder goes where nothing stands: a library of
/// the same name at the new place holds the move, and so does a folder of
/// it a work's folder would go into.
#[test]
fn the_rest_never_lands_on_what_is_there() {
    let (conn, profile_id, dir, _) = space();
    let (old, new) = (dir.path().join("old"), dir.path().join("new"));
    std::fs::create_dir_all(new.join("_library")).unwrap();
    std::fs::write(new.join("_library/theirs.wav"), b"theirs").unwrap();
    let mut request = asked(&new, &[("song", "_library/{title}")]);
    request.rest = true;

    let shown = plan(&conn, &profile_id, &request).unwrap();
    let held: Vec<(PathBuf, HeldReason)> = shown
        .held
        .iter()
        .map(|one| (PathBuf::from(&one.from), one.reason))
        .collect();
    assert_eq!(held, [(old.join("_library"), HeldReason::Merged)]);

    std::fs::create_dir_all(old.join("_loose")).unwrap();
    std::fs::write(old.join("_loose/a.txt"), b"a").unwrap();
    std::fs::create_dir_all(new.join("_loose")).unwrap();
    std::fs::write(new.join("_loose/b.txt"), b"b").unwrap();
    let shown = plan(&conn, &profile_id, &asked_with_rest(&new)).unwrap();
    assert!(
        shown.held.iter().any(|one| one.reason == HeldReason::Taken
            && same_place(Path::new(&one.from), &old.join("_loose"))),
        "{:?}",
        shown.held
    );
    let seen: Vec<MediaShift> = shown.moves.iter().chain(&shown.rest).cloned().collect();
    let refused = crate::actions::media_folder::move_media_folder(
        &conn,
        &profile_id,
        &asked_with_rest(&new),
        &seen,
    )
    .unwrap_err();
    assert_eq!(
        refused.refusal().map(|refusal| refusal.code),
        Some("media.held")
    );
    assert!(old.join("_loose/a.txt").is_file() && old.join("Harbour lights/mix.wav").is_file());
}

fn asked_with_rest(to: &Path) -> MediaMoveRequest {
    MediaMoveRequest {
        rest: true,
        ..asked(to, &[])
    }
}
