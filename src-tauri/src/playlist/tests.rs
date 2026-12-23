use serde_json::json;

use super::*;
use crate::actions;
use crate::fixtures;
use crate::release::{Release, ReleasePatch};
use crate::trash::{self, Entity};

fn playlist(conn: &Connection, title: &str) -> Playlist {
    actions::playlist::create(
        conn,
        NewPlaylist {
            title: title.into(),
            ..NewPlaylist::default()
        },
    )
    .unwrap()
}

/// A clip out or booked for `day`.
fn clip(conn: &Connection, profile_id: &str, title: &str, day: Option<&str>) -> Release {
    let work = fixtures::video(conn, profile_id, title);
    fixtures::release(conn, &work.id, "youtube", day)
}

fn titles(conn: &Connection, profile_id: &str, name: &str) -> Vec<String> {
    views(conn, profile_id)
        .unwrap()
        .into_iter()
        .find(|one| one.playlist.title == name)
        .unwrap()
        .items
        .into_iter()
        .map(|item| item.title)
        .collect()
}

fn code(error: Error) -> Option<&'static str> {
    error.refusal().map(|refusal| refusal.code)
}

/// Takes back the last gesture, as the window's undo does.
fn undo(conn: &Connection) {
    let offer = crate::undo::last(conn).unwrap().expect("offered");
    crate::undo::undo(conn, &offer.operation_id).unwrap();
}

/// A name is a playlist's once, however it is dressed: the sign before it,
/// its case and an `&` for "and" make no second one.
#[test]
fn a_name_is_kept_once_whatever_its_signs() {
    let (conn, _) = fixtures::workspace();
    playlist(&conn, "  🌌 Night   Roads ");
    let made = playlist(&conn, "Rain, Wind & Snow");

    let twin = |title: &str| {
        actions::playlist::create(
            &conn,
            NewPlaylist {
                title: title.into(),
                ..NewPlaylist::default()
            },
        )
        .map(|one| one.title)
        .map_err(code)
    };
    assert_eq!(twin("night roads"), Err(Some("playlist.exists")));
    assert_eq!(twin("Rain, wind and snow"), Err(Some("playlist.exists")));
    assert_eq!(twin(" "), Err(Some("playlist.needsTitle")));
    assert_eq!(made.position, 1);

    // Its own name spelt otherwise is no twin of it.
    let renamed = actions::playlist::update(
        &conn,
        &made.id,
        PlaylistPatch {
            title: Some("Rain, Wind and Snow".into()),
            ..PlaylistPatch::default()
        },
    )
    .unwrap();
    assert_eq!(renamed.title, "Rain, Wind and Snow");
}

/// What a playlist says is kept the way it is read: hashtags one word each,
/// a link that is one, a season of days a year has.
#[test]
fn what_a_playlist_says_is_tidied_and_checked() {
    let (conn, _) = fixtures::workspace();
    let made = playlist(&conn, "Deep Work");
    let edit = |patch: PlaylistPatch| actions::playlist::update(&conn, &made.id, patch);
    let season = |from: &str, to: &str| PlaylistPatch {
        season: Some(Some(Season {
            from: from.into(),
            to: to.into(),
        })),
        ..PlaylistPatch::default()
    };

    let said = edit(PlaylistPatch {
        hashtags: Some(vec![
            "#focus #study".into(),
            "Focus".into(),
            "late, night".into(),
        ]),
        topic: Some(Some("  ".into())),
        rule: Some(Some(" no vocals ".into())),
        ..season("12-01", "02-29")
    })
    .unwrap();
    assert_eq!(said.hashtags, ["focus", "study", "late", "night"]);
    assert_eq!(said.topic, None);
    assert_eq!(said.rule.as_deref(), Some("no vocals"));
    assert_eq!(said.season.unwrap().to, "02-29");

    for (from, to) in [("13-01", "02-01"), ("1-1", "02-01"), ("02-30", "03-01")] {
        assert_eq!(
            edit(season(from, to)).map(drop).map_err(code),
            Err(Some("playlist.badSeason")),
            "{from} to {to}"
        );
    }
    let linked = edit(PlaylistPatch {
        url: Some(Some("a playlist".into())),
        ..PlaylistPatch::default()
    });
    assert_eq!(
        linked.map(drop).map_err(code),
        Err(Some("playlist.badLink"))
    );
}

/// A line of names is cut at its commas, the longest run that is a name being
/// the name: a comma may be a part of it.
#[test]
fn a_line_names_playlists_with_commas_in_them() {
    let (conn, profile_id) = fixtures::workspace();
    for title in ["Night Roads", "Rain, Wind & Snow", "Rain"] {
        playlist(&conn, title);
    }
    let known = kept(&conn, &profile_id).unwrap();
    let told = |value: Value| {
        let (named, unknown) = read(&known, &value);
        (said(&named), unknown.join("; "))
    };

    assert_eq!(
        told(json!("Rain, wind and snow, 🌌 Night Roads")),
        ("Night Roads, Rain, Wind & Snow".into(), String::new())
    );
    assert_eq!(
        told(json!("Rain, Nowhere,  , Rain")),
        ("Rain".into(), "Nowhere".into())
    );
    assert_eq!(
        told(json!(["Rain, Wind & Snow", "Elsewhere"])),
        ("Rain, Wind & Snow".into(), "Elsewhere".into())
    );
    assert_eq!(told(json!("")), (String::new(), String::new()));
    assert_eq!(told(Value::Null), (String::new(), String::new()));
}

/// A playlist is read by the day each release goes out, or as it was put by
/// hand; one with no day stands last either way. Going over to the order by
/// hand starts from the order on the screen, and the order by hand is found
/// again as it was left.
#[test]
fn a_playlist_is_read_by_day_or_by_hand() {
    let (conn, profile_id) = fixtures::workspace();
    let list = playlist(&conn, "Night Roads");
    let later = clip(&conn, &profile_id, "Later", Some("2027-03-01"));
    let undated = clip(&conn, &profile_id, "Undated", None);
    let sooner = clip(&conn, &profile_id, "Sooner", Some("2027-01-01"));
    let ids = [&later, &undated, &sooner].map(|one| one.id.clone());
    assert_eq!(
        actions::playlist::add_many(&conn, &list.id, &ids).unwrap(),
        3
    );
    let order = |ordering: PlaylistOrder| {
        actions::playlist::update(
            &conn,
            &list.id,
            PlaylistPatch {
                ordering: Some(ordering),
                ..PlaylistPatch::default()
            },
        )
        .unwrap();
        titles(&conn, &profile_id, "Night Roads")
    };

    assert_eq!(
        titles(&conn, &profile_id, "Night Roads"),
        ["Sooner", "Later", "Undated"]
    );
    assert_eq!(
        actions::playlist::move_item(&conn, &list.id, &undated.id, 0).map_err(code),
        Err(Some("playlist.orderedByDay"))
    );
    assert_eq!(order(PlaylistOrder::Newest), ["Later", "Sooner", "Undated"]);
    assert_eq!(order(PlaylistOrder::Hand), ["Later", "Sooner", "Undated"]);

    actions::playlist::move_item(&conn, &list.id, &undated.id, 0).unwrap();
    assert_eq!(
        titles(&conn, &profile_id, "Night Roads"),
        ["Undated", "Later", "Sooner"]
    );
    undo(&conn);
    assert_eq!(
        titles(&conn, &profile_id, "Night Roads"),
        ["Later", "Sooner", "Undated"]
    );
    // One gesture put it in order by hand, and one takes that back: the order
    // it is read in, and the places that had been written for it.
    undo(&conn);
    let back = require(&conn, &list.id).unwrap();
    assert_eq!(back.ordering, PlaylistOrder::Newest);
    assert_eq!(by_hand(&conn, &list.id).unwrap(), ids);
}

/// What a playlist is filled from: every release that goes out at a door with
/// a field of playlists, the latest first, with who can see it - and none of
/// a door that has no such field.
#[test]
fn a_playlist_is_filled_from_the_releases_that_can_stand_in_one() {
    let (conn, profile_id) = fixtures::workspace();
    let sooner = clip(&conn, &profile_id, "Sooner", Some("2027-01-01"));
    clip(&conn, &profile_id, "Undated", None);
    clip(&conn, &profile_id, "Later", Some("2027-03-01"));
    let song = fixtures::song(&conn, &profile_id, "A demo");
    let elsewhere = crate::profile::active(&conn)
        .unwrap()
        .unwrap()
        .config
        .work_kinds
        .iter()
        .flat_map(|kind| {
            kind.release_kinds
                .iter()
                .map(move |door| (kind.key.clone(), door.clone()))
        })
        .find(|(_, door)| !door.fields.iter().any(ReleaseField::is_playlists))
        .unwrap();
    let other = if elsewhere.0 == "song" {
        song
    } else {
        fixtures::work(&conn, &profile_id, &elsewhere.0, "Elsewhere")
    };
    fixtures::release(&conn, &other.id, &elsewhere.1.key, Some("2027-04-01"));
    actions::release::mark_released(&conn, &sooner.id, None, Some("2027-01-01".into()), None)
        .unwrap();
    let closed = Availability {
        state: crate::release::Closed::Private,
        since: "2027-01-09".into(),
        reason: None,
    };
    actions::release::set_availability(&conn, &sooner.id, Some(closed.clone())).unwrap();

    let can = can_hold(&conn, &profile_id).unwrap();
    assert_eq!(
        can.iter().map(|one| one.title.as_str()).collect::<Vec<_>>(),
        ["Later", "Sooner", "Undated"]
    );
    assert_eq!(can[1].availability, Some(closed));
}

/// Put in twice, a release stands in a playlist once; taken out and back by
/// an undo, it stands where it stood.
#[test]
fn a_release_stands_in_a_playlist_once_and_where_it_stood() {
    let (conn, profile_id) = fixtures::workspace();
    let list = playlist(&conn, "Night Roads");
    let ids: Vec<String> = ["One", "Two", "Three"]
        .map(|title| clip(&conn, &profile_id, title, None).id)
        .to_vec();
    actions::playlist::add_many(&conn, &list.id, &ids).unwrap();
    assert_eq!(
        actions::playlist::add_many(&conn, &list.id, &ids[..2]).unwrap(),
        0
    );
    let row = row_of(&conn, &list.id, &ids[1]).unwrap();

    actions::playlist::remove(&conn, &list.id, &ids[1]).unwrap();
    assert_eq!(by_hand(&conn, &list.id).unwrap(), [&ids[0][..], &ids[2]]);
    undo(&conn);
    assert_eq!(by_hand(&conn, &list.id).unwrap(), ids);
    assert_eq!(row_of(&conn, &list.id, &ids[1]).unwrap(), row);
}

/// A release's field of playlists is written to their rows and read from
/// them: no word of it stays with the release, and a playlist set aside keeps
/// what it had, whatever the field says now.
#[test]
fn a_release_is_put_where_its_field_says() {
    let (conn, profile_id) = fixtures::workspace();
    playlist(&conn, "Night Roads");
    playlist(&conn, "Deep Work");
    let gone = playlist(&conn, "Old Days");
    let out = clip(&conn, &profile_id, "Harbour", None);
    actions::playlist::add(&conn, &gone.id, &out.id).unwrap();
    actions::playlist::update(
        &conn,
        &gone.id,
        PlaylistPatch {
            aside: Some(true),
            ..PlaylistPatch::default()
        },
    )
    .unwrap();
    let write = |said: Value| {
        let mut meta = crate::release::get(&conn, &out.id).unwrap().unwrap().meta;
        meta.insert("playlists".into(), said);
        actions::release::update(
            &conn,
            &out.id,
            ReleasePatch {
                meta: Some(meta),
                ..ReleasePatch::default()
            },
        )
        .unwrap()
    };
    let field = || {
        crate::release_meta::fields(&conn, &out.id)
            .unwrap()
            .into_iter()
            .find(|field| field.key == "playlists")
            .unwrap()
            .value
    };

    let written = write(json!("deep work, Nowhere, Night Roads"));
    assert!(!written.meta.contains_key("playlists"));
    assert_eq!(field(), "Night Roads, Deep Work");
    write(json!("Deep Work"));
    assert_eq!(field(), "Deep Work");
    undo(&conn);
    assert_eq!(
        field(),
        "Night Roads, Deep Work",
        "one gesture, taken back whole"
    );
    write(json!(""));
    assert_eq!(field(), "");
    assert_eq!(titles(&conn, &profile_id, "Old Days"), ["Harbour"]);
}

/// A release planned with its playlists named stands in them at once, and one
/// undo takes the whole of it.
#[test]
fn a_release_is_planned_into_its_playlists() {
    let (conn, profile_id) = fixtures::workspace();
    let list = playlist(&conn, "Night Roads");
    let work = fixtures::video(&conn, &profile_id, "Harbour");
    let made = actions::release::create(
        &conn,
        crate::release::NewRelease {
            work_id: work.id,
            kind: "youtube".into(),
            scheduled_at: None,
            meta: json!({ "title": "Harbour (official video)", "playlists": ["Night Roads"] })
                .as_object()
                .cloned(),
            scheduled_time: None,
            time_zone: None,
        },
    )
    .unwrap();
    assert_eq!(made.meta["title"], "Harbour (official video)");
    assert!(!made.meta.contains_key("playlists"));
    assert!(holds(&conn, &list.id, &made.id).unwrap());

    undo(&conn);
    assert!(crate::release::get(&conn, &made.id).unwrap().is_none());
    assert!(by_hand(&conn, &list.id).unwrap().is_empty());
}

/// A playlist thrown away comes back with what stood in it, and a release
/// with the playlists it stood in - each waiting in the trash for the other
/// when both went.
#[test]
fn the_trash_gives_back_what_stood_where() {
    let (conn, profile_id) = fixtures::workspace();
    let list = playlist(&conn, "Night Roads");
    let first = clip(&conn, &profile_id, "First", None);
    let second = clip(&conn, &profile_id, "Second", None);
    let ids = [first.id.clone(), second.id.clone()];
    actions::playlist::add_many(&conn, &list.id, &ids).unwrap();

    let binned = actions::trash::discard(&conn, Entity::Playlist, &list.id).unwrap();
    assert!(views(&conn, &profile_id).unwrap().is_empty());
    assert!(crate::release::get(&conn, &first.id).unwrap().is_some());
    // A release of it thrown away after it, and the playlist back first.
    let work = actions::trash::discard(&conn, Entity::Work, &first.work_id).unwrap();
    actions::trash::restore(&conn, &binned).unwrap();
    assert_eq!(by_hand(&conn, &list.id).unwrap(), [&second.id[..]]);
    actions::trash::restore(&conn, &work).unwrap();
    assert_eq!(by_hand(&conn, &list.id).unwrap(), ids);

    // The release first, then the playlist, and the release back first.
    let out = actions::trash::discard(&conn, Entity::Release, &second.id).unwrap();
    let binned = actions::trash::discard(&conn, Entity::Playlist, &list.id).unwrap();
    actions::trash::restore(&conn, &out).unwrap();
    actions::trash::restore(&conn, &binned).unwrap();
    assert_eq!(by_hand(&conn, &list.id).unwrap(), ids);
}

/// A release that went into the trash with its playlists as text (before
/// v0.251) stands in them when it comes back.
#[test]
fn a_release_trashed_with_names_stands_by_them_again() {
    let (conn, profile_id) = fixtures::workspace();
    let list = playlist(&conn, "Night Roads");
    let out = clip(&conn, &profile_id, "Harbour", None);
    conn.execute(
        "UPDATE release SET meta = json_set(meta, '$.playlists', 'Night Roads, Elsewhere')
          WHERE id = ?1",
        params![out.id],
    )
    .unwrap();
    let entry = trash::discard(&conn, Entity::Release, &out.id).unwrap();
    trash::restore(&conn, &entry).unwrap();

    let back = crate::release::get(&conn, &out.id).unwrap().unwrap();
    assert!(!back.meta.contains_key("playlists"));
    assert!(holds(&conn, &list.id, &out.id).unwrap());
}

/// Playlists kept and set aside are ordered apart: moving one counts only the
/// ones it stands among.
#[test]
fn a_playlist_is_moved_among_those_it_stands_with() {
    let (conn, profile_id) = fixtures::workspace();
    let made = ["One", "Two", "Three", "Four"].map(|title| playlist(&conn, title));
    actions::playlist::update(
        &conn,
        &made[1].id,
        PlaylistPatch {
            aside: Some(true),
            ..PlaylistPatch::default()
        },
    )
    .unwrap();
    let order = || -> Vec<String> {
        list(&conn, &profile_id)
            .unwrap()
            .into_iter()
            .map(|one| one.title)
            .collect()
    };
    assert_eq!(order(), ["One", "Three", "Four", "Two"]);
    actions::playlist::move_to(&conn, &made[3].id, 1).unwrap();
    assert_eq!(order(), ["One", "Four", "Three", "Two"]);
    undo(&conn);
    assert_eq!(order(), ["One", "Three", "Four", "Two"]);
}

/// What is left to sort: releases out and open, or with a day to go out on,
/// that no playlist by subject holds. A playlist of everything sorts nothing,
/// nor does one set aside.
#[test]
fn a_release_is_unsorted_until_a_playlist_by_subject_holds_it() {
    let (conn, space) = fixtures::workspace();
    let left = |conn: &Connection| -> Vec<String> {
        unsorted(conn, &space)
            .unwrap()
            .into_iter()
            .map(|one| one.item.title)
            .collect()
    };
    let one = clip(&conn, &space, "One", Some("2026-01-05"));
    let two = clip(&conn, &space, "Two", Some("2026-02-05"));
    let closed = clip(&conn, &space, "Closed", Some("2026-01-01"));
    clip(&conn, &space, "Someday", None);
    crate::actions::release::update(
        &conn,
        &closed.id,
        ReleasePatch {
            status: Some(RELEASED.into()),
            ..ReleasePatch::default()
        },
    )
    .unwrap();
    crate::actions::release::set_availability(
        &conn,
        &closed.id,
        Some(Availability {
            state: crate::release::Closed::Private,
            since: "2026-03-01".into(),
            reason: None,
        }),
    )
    .unwrap();

    let all = actions::playlist::create(
        &conn,
        NewPlaylist {
            title: "Everything".into(),
            kind: Some(PlaylistKind::Everything),
            ..NewPlaylist::default()
        },
    )
    .unwrap();
    actions::playlist::add(&conn, &all.id, &one.id).unwrap();
    assert_eq!(left(&conn), [""; 0], "there is nowhere to sort into");

    let quiet = playlist(&conn, "Deep Work");
    assert_eq!(left(&conn), ["Two", "One"]);
    actions::playlist::add(&conn, &quiet.id, &two.id).unwrap();
    assert_eq!(left(&conn), ["One"]);

    playlist(&conn, "Night Roads");
    let aside = PlaylistPatch {
        aside: Some(true),
        ..PlaylistPatch::default()
    };
    actions::playlist::update(&conn, &quiet.id, aside).unwrap();
    assert_eq!(left(&conn), ["Two", "One"]);
}

/// A playlist by subject under `topic`.
fn under(conn: &Connection, title: &str, topic: &str) -> Playlist {
    actions::playlist::create(
        conn,
        NewPlaylist {
            title: title.into(),
            topic: Some(topic.into()),
            ..NewPlaylist::default()
        },
    )
    .unwrap()
}

fn stands_in(conn: &Connection, release_id: &str) -> Vec<String> {
    of_release(conn, release_id)
        .unwrap()
        .into_iter()
        .map(|one| one.title)
        .collect()
}

/// Where a release stands in one playlist of a topic (v1.24), it is said of
/// the whole topic: by one, by a playlist made under it later, and by one put
/// under it from another.
#[test]
fn a_topic_says_the_same_on_each_of_its_playlists() {
    let (conn, space) = fixtures::workspace();
    let coast = under(&conn, "Coast", "Region");
    under(&conn, "Hills", "Region");
    let slow = under(&conn, "Slow", "Sound");
    let flags = |conn: &Connection| -> Vec<(String, bool)> {
        list(conn, &space)
            .unwrap()
            .into_iter()
            .map(|one| (one.title, one.one_of_topic))
            .collect()
    };
    let patch = |one: PlaylistPatch, id: &str| {
        actions::playlist::update(&conn, id, one).unwrap();
    };
    patch(
        PlaylistPatch {
            one_of_topic: Some(true),
            ..PlaylistPatch::default()
        },
        &coast.id,
    );
    let said = |rows: &[(&str, bool)]| -> Vec<(String, bool)> {
        rows.iter()
            .map(|(title, one)| ((*title).to_owned(), *one))
            .collect()
    };
    assert_eq!(
        flags(&conn),
        said(&[("Coast", true), ("Hills", true), ("Slow", false)])
    );
    undo(&conn);
    assert!(flags(&conn).iter().all(|(_, one)| !one), "one undo");

    patch(
        PlaylistPatch {
            one_of_topic: Some(true),
            ..PlaylistPatch::default()
        },
        &coast.id,
    );
    assert!(under(&conn, "Islands", "Region").one_of_topic);
    patch(
        PlaylistPatch {
            topic: Some(Some("Region".into())),
            ..PlaylistPatch::default()
        },
        &slow.id,
    );
    assert!(require(&conn, &slow.id).unwrap().one_of_topic);
    patch(
        PlaylistPatch {
            topic: Some(None),
            ..PlaylistPatch::default()
        },
        &slow.id,
    );
    assert!(!require(&conn, &slow.id).unwrap().one_of_topic);
}

/// Put in another playlist of such a topic, a release leaves the first -
/// by hand and by the names in its field - and one undo puts it back.
#[test]
fn a_release_stands_in_one_playlist_of_such_a_topic() {
    let (conn, space) = fixtures::workspace();
    let coast = under(&conn, "Coast", "Region");
    let hills = under(&conn, "Hills", "Region");
    let slow = under(&conn, "Slow", "Sound");
    actions::playlist::update(
        &conn,
        &coast.id,
        PlaylistPatch {
            one_of_topic: Some(true),
            ..PlaylistPatch::default()
        },
    )
    .unwrap();
    let one = clip(&conn, &space, "One", Some("2026-01-05"));
    actions::playlist::add(&conn, &coast.id, &one.id).unwrap();
    actions::playlist::add(&conn, &slow.id, &one.id).unwrap();
    actions::playlist::add(&conn, &hills.id, &one.id).unwrap();
    assert_eq!(stands_in(&conn, &one.id), ["Hills", "Slow"]);
    undo(&conn);
    assert_eq!(stands_in(&conn, &one.id), ["Coast", "Slow"]);

    for named in ["Coast, Hills, Slow", "Hills, Coast, Slow"] {
        actions::playlist::place(&conn, &one.id, &json!(named)).unwrap();
        assert_eq!(stands_in(&conn, &one.id), ["Hills", "Slow"], "{named}");
        actions::playlist::place(&conn, &one.id, &json!("Coast, Slow")).unwrap();
        assert_eq!(stands_in(&conn, &one.id), ["Coast", "Slow"]);
    }
}

/// One in none of a topic's playlists is left to sort, whatever else holds it,
/// and so is one that stood in two before the topic asked for one.
#[test]
fn a_release_is_left_to_sort_by_each_topic_that_asks_for_one() {
    let (conn, space) = fixtures::workspace();
    let coast = under(&conn, "Coast", "Region");
    let hills = under(&conn, "Hills", "Region");
    let slow = under(&conn, "Slow", "Sound");
    let one = clip(&conn, &space, "One", Some("2026-01-05"));
    let two = clip(&conn, &space, "Two", Some("2026-02-05"));
    actions::playlist::add(&conn, &slow.id, &one.id).unwrap();
    actions::playlist::add(&conn, &coast.id, &two.id).unwrap();
    actions::playlist::add(&conn, &hills.id, &two.id).unwrap();
    assert!(unsorted(&conn, &space).unwrap().is_empty());

    actions::playlist::update(
        &conn,
        &coast.id,
        PlaylistPatch {
            one_of_topic: Some(true),
            ..PlaylistPatch::default()
        },
    )
    .unwrap();
    let left: Vec<(String, Vec<String>, Vec<String>)> = unsorted(&conn, &space)
        .unwrap()
        .into_iter()
        .map(|one| (one.item.title, one.missing, one.twice))
        .collect();
    let region = vec!["Region".to_owned()];
    assert_eq!(
        left,
        [
            ("Two".to_owned(), Vec::new(), region.clone()),
            ("One".to_owned(), region, Vec::new()),
        ]
    );
}
