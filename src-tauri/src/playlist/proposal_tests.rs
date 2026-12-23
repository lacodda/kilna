use serde_json::json;

use super::*;
use crate::fixtures;
use crate::playlist::{self, Playlist};
use crate::release::Release;

fn made(conn: &Connection, title: &str) -> Playlist {
    actions::playlist::create(
        conn,
        NewPlaylist {
            title: title.into(),
            ..NewPlaylist::default()
        },
    )
    .unwrap()
}

fn clip(conn: &Connection, profile_id: &str, title: &str, day: &str) -> Release {
    let work = fixtures::video(conn, profile_id, title);
    fixtures::release(conn, &work.id, "youtube", Some(day))
}

fn inside(conn: &Connection, id: &str) -> Vec<String> {
    let views = playlist::views(conn, &playlist::require(conn, id).unwrap().profile_id).unwrap();
    let view = views.into_iter().find(|one| one.playlist.id == id).unwrap();
    view.items.into_iter().map(|item| item.title).collect()
}

fn reasons(package: &PlaylistsPackage) -> Vec<String> {
    package.dropped.iter().map(Reason::english).collect()
}

/// One card makes a playlist and fills it, changes another, and one undo
/// takes it all back.
#[test]
fn a_package_makes_changes_and_fills_playlists_by_their_own_gestures() {
    let (conn, space) = fixtures::workspace();
    let quiet = made(&conn, "🖤 Deep Work");
    let one = clip(&conn, &space, "One", "2026-01-05");
    let two = clip(&conn, &space, "Two", "2026-02-05");
    clip(&conn, &space, "Three", "2026-03-05");
    actions::playlist::add(&conn, &quiet.id, &one.id).unwrap();

    let package = read(
        &conn,
        &space,
        &json!([
            // Found by the name it goes by, which is no wish to rename it.
            { "title": "deep work", "rule": "No voice.", "topic": null,
              "add": ["Three", one.id], "remove": ["One"] },
            { "title": "Night Roads", "kind": "season", "hashtags": ["#night", "drive"],
              "season": { "from": "12-01", "to": "02-28" },
              "add": [two.work_id, "three"], "by_hand": ["Three"] },
        ]),
    )
    .unwrap();

    assert_eq!(reasons(&package), Vec::<String>::new());
    let [first, second] = package.playlists.as_slice() else {
        panic!("{package:?}")
    };
    assert_eq!(first.playlist_id.as_deref(), Some(quiet.id.as_str()));
    assert_eq!(first.title, "🖤 Deep Work");
    let rule = |said: &Option<PlaylistPatch>| serde_json::to_value(said.as_ref().unwrap()).unwrap();
    assert_eq!(rule(&first.was), json!({ "rule": null }));
    assert_eq!(rule(&first.becomes), json!({ "rule": "No voice." }));
    // In already, it is not put in again; nor is it taken out and kept.
    let names = |places: &[ProposedPlace]| -> Vec<String> {
        places.iter().map(|one| one.title.clone()).collect()
    };
    assert_eq!(names(&first.add), ["Three"]);
    assert_eq!(names(&first.remove), ["One"]);
    assert_eq!(second.playlist_id, None);
    assert_eq!(second.was, None);

    let written = crate::db::unit::named(&conn, "keepProposal", |conn| {
        keep(conn, package.clone(), None)
    })
    .unwrap();
    assert_eq!(inside(&conn, &quiet.id), ["Three"]);
    let night = playlist::require(&conn, &written[1]).unwrap();
    assert_eq!(night.hashtags, ["night", "drive"]);
    assert_eq!(night.ordering, PlaylistOrder::Hand);
    assert_eq!(inside(&conn, &night.id), ["Three", "Two"]);

    let offer = crate::undo::last(&conn).unwrap().unwrap();
    crate::undo::undo(&conn, &offer.operation_id).unwrap();
    assert_eq!(inside(&conn, &quiet.id), ["One"]);
    let [back] = playlist::list(&conn, &space).unwrap().try_into().unwrap();
    assert_eq!((back.title, back.rule), (quiet.title, None));
}

/// One release in the wrong place costs the others nothing, and a new
/// playlist is made when only a release of it was kept.
#[test]
fn a_package_is_kept_down_to_one_release() {
    let (conn, space) = fixtures::workspace();
    let quiet = made(&conn, "Deep Work");
    clip(&conn, &space, "One", "2026-01-05");
    clip(&conn, &space, "Two", "2026-02-05");
    let package = read(
        &conn,
        &space,
        &json!([
            { "playlist": quiet.id, "title": "Focus", "add": ["One", "Two"] },
            { "title": "Night Roads", "rule": "Drives.", "add": ["One", "Two"] },
            { "title": "Old Days", "rule": "Before the war." },
        ]),
    )
    .unwrap();
    let items = [add_item(0, 1), add_item(1, 0)];
    assert_eq!(
        check(&conn, &space, &package, Some(&items)).unwrap(),
        Vec::new()
    );
    let written = keep(&conn, package.clone(), Some(&items)).unwrap();

    assert_eq!(written.len(), 2);
    assert_eq!(inside(&conn, &quiet.id), ["Two"]);
    assert_eq!(playlist::require(&conn, &quiet.id).unwrap(), quiet);
    let night = playlist::require(&conn, &written[1]).unwrap();
    assert_eq!((night.title.as_str(), night.rule), ("Night Roads", None));
    assert_eq!(inside(&conn, &night.id), ["One"]);

    // Kept again, the new one would be a second of its name.
    let said = |items: &[String]| -> Vec<String> {
        check(&conn, &space, &package, Some(items))
            .unwrap()
            .iter()
            .map(Reason::english)
            .collect()
    };
    assert_eq!(
        said(&[words_item(1)]),
        ["There is a playlist called “Night Roads” already."]
    );
    assert_eq!(
        said(&[]),
        [crate::error::english(
            "proposal.nothingTaken",
            &serde_json::Map::new()
        )]
    );

    actions::trash::discard(&conn, crate::trash::Entity::Playlist, &quiet.id).unwrap();
    assert_eq!(
        said(&[words_item(0), words_item(2)]),
        ["The playlist “Deep Work” is not there any more."]
    );
}

/// What names nothing is left out with why, and the rest of its entry stands.
#[test]
fn what_names_nothing_is_left_out_and_said() {
    let (conn, space) = fixtures::workspace();
    let quiet = made(&conn, "Deep Work");
    made(&conn, "Night Roads");
    clip(&conn, &space, "One", "2026-01-05");
    let song = fixtures::song(&conn, &space, "A song");
    let package = read(
        &conn,
        &space,
        &json!([
            { "playlist": "Deep Work", "add": ["Nobody", song.id, "One"] },
            { "playlist": "No such", "add": ["One"] },
            { "playlist": quiet.id, "title": "night roads" },
            { "title": "Winter", "season": { "from": "13-01", "to": "02-28" } },
            { "title": "Winter", "url": "nowhere" },
            { "name": "Winter" },
            { "add": ["One"] },
            { "playlist": quiet.id, "kind": "theme", "aside": false },
        ]),
    )
    .unwrap();

    assert_eq!(package.playlists.len(), 1);
    assert_eq!(package.playlists[0].add.len(), 1);
    let said = reasons(&package);
    assert_eq!(said.len(), 9, "{said:#?}");
    assert_eq!(said[0], "“Deep Work”: There is no release “Nobody”.");
    assert_eq!(
        said[1],
        "“Deep Work”: “A song” does not go out where there are playlists."
    );
    assert_eq!(
        said[2],
        "There is no playlist “No such”; the space has: Deep Work, Night Roads."
    );
    assert_eq!(
        said[3],
        "“Deep Work”: There is a playlist called “Night Roads” already."
    );
    assert!(said[4].starts_with("“4”: A season runs"), "{}", said[4]);
    assert!(said[5].starts_with("“5”: “nowhere”"), "{}", said[5]);
    assert!(said[6].contains("unknown field `name`"), "{}", said[6]);
    assert_eq!(
        said[7],
        "Playlist 7 says neither which one it is nor what a new one is called."
    );
    assert_eq!(said[8], "“Deep Work” stands so already.");
}

/// The order by hand starts from the order the playlist is read in, and a
/// release the package takes out has no place in it.
#[test]
fn an_order_by_hand_puts_the_named_ones_first() {
    let (conn, space) = fixtures::workspace();
    let quiet = made(&conn, "Deep Work");
    for (title, day) in [
        ("One", "2026-01-05"),
        ("Two", "2026-02-05"),
        ("Three", "2026-03-05"),
    ] {
        let release = clip(&conn, &space, title, day);
        actions::playlist::add(&conn, &quiet.id, &release.id).unwrap();
    }
    let order = |first: &[&str]| {
        read(
            &conn,
            &space,
            &json!([{ "playlist": "Deep Work", "by_hand": first }]),
        )
        .unwrap()
    };
    let package = order(&["Three"]);
    keep(&conn, package, None).unwrap();
    assert_eq!(inside(&conn, &quiet.id), ["Three", "One", "Two"]);

    // So it stands: nothing to propose.
    assert!(order(&["Three", "One"]).playlists.is_empty());
    let package = read(
        &conn,
        &space,
        &json!([{ "playlist": "Deep Work", "remove": ["Three"], "by_hand": ["Three", "Two"] }]),
    )
    .unwrap();
    keep(&conn, package, None).unwrap();
    assert_eq!(inside(&conn, &quiet.id), ["Two", "One"]);
}

/// Put in another playlist of a topic a release stands in one of, it is said
/// to leave the first (v1.24), and does.
#[test]
fn a_release_moved_within_its_topic_is_said_to_leave() {
    let (conn, space) = fixtures::workspace();
    let made = |title: &str| {
        actions::playlist::create(
            &conn,
            NewPlaylist {
                title: title.into(),
                topic: Some("Region".into()),
                one_of_topic: Some(true),
                ..NewPlaylist::default()
            },
        )
        .unwrap()
    };
    let coast = made("Coast");
    made("Hills");
    let clip = fixtures::video(&conn, &space, "One");
    let release = fixtures::release(&conn, &clip.id, "youtube", Some("2026-01-05"));
    actions::playlist::add(&conn, &coast.id, &release.id).unwrap();

    let package = read(
        &conn,
        &space,
        &serde_json::json!([
            { "playlist": "Hills", "add": [release.id] },
        ]),
    )
    .unwrap();
    let said: Vec<(&str, usize, usize)> = package
        .playlists
        .iter()
        .map(|one| (one.title.as_str(), one.add.len(), one.remove.len()))
        .collect();
    assert_eq!(said, [("Hills", 1, 0), ("Coast", 0, 1)]);

    keep(&conn, package, None).unwrap();
    let stands: Vec<String> = crate::playlist::of_release(&conn, &release.id)
        .unwrap()
        .into_iter()
        .map(|one| one.title)
        .collect();
    assert_eq!(stands, ["Hills"]);
}
