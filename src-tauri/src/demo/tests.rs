//! The demo of every craft, and the stand of all of them.

use super::*;
use crate::{db, profile};

fn space(kind: &str) -> Connection {
    let conn = db::open_in_memory().unwrap();
    profile::seed(&conn, kind).unwrap();
    conn
}

#[test]
fn every_shipped_craft_gets_a_demo_with_something_on_each_screen() {
    for kind in [
        "music",
        "novel",
        "podcast",
        "blog",
        "poetry",
        "newsletter",
        "track-channel",
    ] {
        let conn = space(kind);
        let report = seed(&conn).unwrap();
        assert!(report.works >= 3, "{kind}: {report:?}");
        assert!(report.notes >= 2, "{kind}: {report:?}");
        let scored: i64 = conn
            .query_row("SELECT count(*) FROM work_score", [], |row| row.get(0))
            .unwrap();
        assert_eq!(scored, 1, "{kind}: one finished piece is judged");
        let stages: Vec<i64> = conn
            .prepare("SELECT DISTINCT stage FROM work ORDER BY stage")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert!(
            stages.contains(&0) && stages.contains(&100),
            "{kind}: {stages:?}"
        );
    }
}

#[test]
fn studio_s_demo_books_its_releases_in_the_coming_days() {
    let conn = space("music");
    let report = seed(&conn).unwrap();
    assert!(report.releases >= 1, "{report:?}");
    let today = time::OffsetDateTime::now_utc().date().to_string();
    let booked: Vec<String> = conn
        .prepare("SELECT scheduled_at FROM release WHERE scheduled_at IS NOT NULL")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert!(!booked.is_empty());
    assert!(
        booked.iter().all(|day| day.as_str() > today.as_str()),
        "{booked:?}"
    );
}

#[test]
fn a_stand_holds_one_demo_space_of_every_craft_and_is_made_again_whole() {
    let dir = tempfile::tempdir().unwrap();
    let made = stand(dir.path()).unwrap();
    let shipped = profile::builtin().unwrap().len() - 1;
    assert_eq!(made.len(), shipped, "{made:?}");
    assert!(made.iter().all(|(_, report)| report.works >= 3));
    assert!(dir.path().join(STAND_MARKER).is_file());

    // Made again: wiped first - its log and kept copies with it - never
    // doubled.
    let logs = dir.path().join(crate::log::DIRECTORY);
    let backups = dir.path().join(crate::exchange::backup::KEPT_DIR);
    for folder in [&logs, &backups] {
        std::fs::create_dir_all(folder).unwrap();
        std::fs::write(folder.join("left-from-the-last-taking"), "x").unwrap();
    }
    let again = stand(dir.path()).unwrap();
    assert_eq!(again.len(), shipped);
    assert!(
        !logs.exists() && !backups.exists(),
        "the last taking's log and copies are gone"
    );
    let app = crate::db::open_app(&dir.path().join(crate::db::APP_DATABASE_FILE)).unwrap();
    let listed = crate::space::registry::list(&app, dir.path(), None).unwrap();
    assert_eq!(listed.len(), shipped);
}

#[test]
fn a_folder_of_someone_s_spaces_is_never_made_a_stand() {
    let dir = tempfile::tempdir().unwrap();
    let state = crate::state::AppState::start(dir.path(), None).unwrap();
    drop(state);
    assert_eq!(
        stand(dir.path()).unwrap_err().refusal().map(|r| r.code),
        Some("demo.notAStand")
    );
    assert!(
        dir.path().join(crate::space::SPACES_DIR).is_dir(),
        "nothing was wiped"
    );
}

#[test]
fn a_demo_comes_in_russian_for_the_window_s_second_language() {
    for kind in [
        "music",
        "novel",
        "podcast",
        "blog",
        "poetry",
        "newsletter",
        "track-channel",
    ] {
        let conn = space(kind);
        seed_in(&conn, "ru").unwrap();
        let title: String = conn
            .query_row(
                "SELECT title FROM work ORDER BY created_at, rowid LIMIT 1",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(
            title
                .chars()
                .any(|c| ('\u{0400}'..='\u{04FF}').contains(&c)),
            "{kind}: {title}"
        );
    }
}

#[test]
fn a_demo_is_never_mixed_into_a_space_with_works() {
    let conn = space("blog");
    seed(&conn).unwrap();
    assert_eq!(
        seed(&conn).unwrap_err().refusal().map(|r| r.code),
        Some("demo.notEmpty")
    );
}

/// Rows of a table, counted.
fn count(conn: &Connection, table: &str) -> i64 {
    conn.query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
        row.get(0)
    })
    .unwrap()
}

/// What 8105 found missing (v0.203): the boards of the piece at its idea,
/// the register's words, a collection and a slot on the plan - in every
/// craft that has each of them, in both languages.
#[test]
fn every_craft_s_demo_fills_its_boards_register_collection_and_plan() {
    for kind in [
        "music",
        "novel",
        "podcast",
        "blog",
        "poetry",
        "newsletter",
        "track-channel",
    ] {
        for language in ["en", "ru"] {
            let conn = space(kind);
            seed_in(&conn, language).unwrap();
            let at = format!("{kind} ({language})");
            assert!(count(&conn, "term") >= 2, "{at}: register");
            assert_eq!(count(&conn, "collection"), 1, "{at}: collection");
            let gathered: i64 = conn
                .query_row(
                    "SELECT count(*) FROM work WHERE collection_id IS NOT NULL",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            assert!(gathered >= 2, "{at}: gathered");
            assert_eq!(count(&conn, "work_plan"), 1, "{at}: a slot on the plan");
            let config = profile::active(&conn).unwrap().unwrap().config;
            let prepared = config.work_kinds.iter().any(|kind| {
                config
                    .conception(&kind.key)
                    .is_some_and(|c| !c.boards.is_empty())
            });
            if prepared {
                let starred: i64 = conn
                    .query_row(
                        "SELECT count(*) FROM board_card WHERE verdict = 'star'",
                        [],
                        |row| row.get(0),
                    )
                    .unwrap();
                assert_eq!(
                    count(&conn, "board_card"),
                    3,
                    "{at}: two scenarios, a concept"
                );
                assert_eq!(starred, 1, "{at}: the first scenario is starred");
            }
            // Every word of the register is found in the demo's own texts.
            let profile_id = crate::actions::active_profile_id(&conn).unwrap();
            let unused: Vec<String> = crate::register::list(&conn, &profile_id)
                .unwrap()
                .into_iter()
                .filter(|term| crate::register::uses(&conn, &term.id).unwrap().is_empty())
                .map(|term| term.word)
                .collect();
            assert!(unused.is_empty(), "{at}: words nothing uses: {unused:?}");
        }
    }
}

/// What 8666 found empty on the documentation's pictures (v0.203): Studio's
/// canon beyond its passport, the lab, the cover board in styles of the
/// library, the clip's storyboard and the comments.
#[test]
fn studio_s_demo_fills_the_screens_the_documentation_shows() {
    for language in ["en", "ru"] {
        let conn = space("music");
        seed_in(&conn, language).unwrap();
        let cards: i64 = conn
            .query_row(
                "SELECT count(*) FROM note WHERE kind IN ('location', 'theme')",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(cards, 2, "{language}: a place and a theme");
        assert!(
            count(&conn, "canon_fact") >= 5,
            "{language}: what is known of them"
        );
        assert_eq!(
            count(&conn, "canon_link"),
            3,
            "{language}: the theme's place, and who is what to whom"
        );
        let groups: Vec<(String, i64)> = conn
            .prepare(
                "SELECT s.name, count(*) FROM shelf s JOIN shelf_note n ON n.shelf_id = s.id
                 WHERE s.holds = 'characters' GROUP BY s.id ORDER BY s.position",
            )
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(
            groups.iter().map(|(_, held)| *held).collect::<Vec<_>>(),
            [3, 1],
            "{language}: the characters in their groups"
        );
        assert_eq!(count(&conn, "trial"), 3, "{language}: an experiment");
        assert_eq!(count(&conn, "cover_idea"), 3, "{language}: a cover board");
        assert_eq!(count(&conn, "style_brick"), 3, "{language}: styles");
        assert_eq!(count(&conn, "scene"), 4, "{language}: a storyboard");
        assert_eq!(count(&conn, "comment"), 3, "{language}: comments");
        // The starred idea is drawn in the library's styles: they are in use.
        let worn: String = conn
            .query_row(
                "SELECT concept FROM cover_idea WHERE verdict = 'star'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        let bricks: Vec<String> = conn
            .prepare("SELECT id FROM style_brick")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert!(
            bricks
                .iter()
                .filter(|id| worn.contains(id.as_str()))
                .count()
                >= 2,
            "{language}: {worn}"
        );
    }
}
