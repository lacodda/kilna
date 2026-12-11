use super::*;
use crate::fixtures;

#[test]
fn a_header_is_read_in_english_and_in_russian() {
    assert_eq!(column_of("Content"), Some("id"));
    assert_eq!(column_of("Название видео"), Some("title"));
    assert_eq!(column_of("Impressions click-through rate (%)"), Some("ctr"));
    assert_eq!(column_of("Impressions"), Some("impressions"));
    assert_eq!(column_of("Отметки Нравится"), Some("likes"));
    assert_eq!(column_of("Отметки \"Нравится\""), Some("likes"));
    assert_eq!(
        column_of("Средний процент просмотра (%)"),
        Some("avg_view_pct")
    );
    assert_eq!(
        column_of("Duration"),
        None,
        "a column it does not know is left out"
    );
}

#[test]
fn a_cell_is_read_as_a_number_however_it_is_written() {
    assert_eq!(number_of("1,234", "views"), Some(1234.0));
    assert_eq!(number_of("5,4", "ctr"), Some(5.4));
    assert_eq!(number_of("12.5%", "avg_view_pct"), Some(12.5));
    assert_eq!(number_of("0:03:05", "avg_view_seconds"), Some(185.0));
    assert_eq!(number_of("", "views"), None);
    assert_eq!(number_of("n/a", "views"), None);
}

#[test]
fn a_videos_id_is_read_from_any_link_to_it() {
    assert_eq!(
        video_id("https://youtu.be/dQw4w9WgXcQ").as_deref(),
        Some("dQw4w9WgXcQ")
    );
    assert_eq!(
        video_id("https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=3").as_deref(),
        Some("dQw4w9WgXcQ")
    );
    assert_eq!(video_id("https://youtube.com/@channel"), None);
}

#[test]
fn rows_are_matched_by_the_link_then_the_title_and_the_total_is_left_out() {
    let (conn, profile_id) = fixtures::workspace();
    let linked = fixtures::work(&conn, &profile_id, "video", "Dawn");
    let named = fixtures::work(&conn, &profile_id, "video", "Dusk");
    let release = |work_id: &str, url: Option<&str>| {
        let made = crate::release::create(
            &conn,
            crate::release::NewRelease {
                work_id: work_id.to_owned(),
                kind: "youtube".into(),
                scheduled_at: None,
                meta: None,
                scheduled_time: None,
                time_zone: None,
            },
        )
        .unwrap();
        conn.execute(
            "UPDATE release SET url = ?1 WHERE id = ?2",
            rusqlite::params![url, made.id],
        )
        .unwrap();
        made
    };
    let by_link = release(&linked.id, Some("https://youtu.be/dQw4w9WgXcQ"));
    let by_title = release(&named.id, None);

    let csv = "Content,Video title,Views,Impressions click-through rate (%),Average view duration\n\
               Total,,3000,5.1,0:02:00\n\
               dQw4w9WgXcQ,Something else,1200,6.2,0:03:05\n\
               xxxxxxxxxxx,Dusk,800,4.0,0:01:30\n\
               yyyyyyyyyyy,Nobody's,1000,3.0,0:01:00\n";
    let read = read(&conn, &profile_id, csv).unwrap();

    assert_eq!(read.columns, vec!["views", "ctr", "avg_view_seconds"]);
    assert_eq!(read.rows.len(), 3, "the total is no video");
    assert_eq!(
        read.rows[0].release_id.as_deref(),
        Some(by_link.id.as_str())
    );
    assert_eq!(read.rows[0].by.as_deref(), Some("id"));
    assert_eq!(read.rows[0].metrics.get("avg_view_seconds"), Some(&185.0));
    assert_eq!(
        read.rows[1].release_id.as_deref(),
        Some(by_title.id.as_str())
    );
    assert_eq!(read.rows[1].by.as_deref(), Some("title"));
    assert_eq!(read.rows[2].release_id, None);
}

#[test]
fn a_file_with_no_video_column_is_refused() {
    let (conn, profile_id) = fixtures::workspace();
    let refused = read(&conn, &profile_id, "Views,Likes\n10,2\n").unwrap_err();
    assert_eq!(
        refused.refusal().map(|one| one.code),
        Some("analytics.noVideoColumn")
    );
}

/// Numbers kept are the release's, all in one undo, and the catalogue reads
/// its views (v0.160).
#[test]
fn kept_numbers_land_on_the_release_and_in_the_catalogue() {
    let (conn, profile_id) = fixtures::workspace();
    let video = fixtures::work(&conn, &profile_id, "video", "Dawn");
    let made = crate::release::create(
        &conn,
        crate::release::NewRelease {
            work_id: video.id.clone(),
            kind: "youtube".into(),
            scheduled_at: None,
            meta: None,
            scheduled_time: None,
            time_zone: None,
        },
    )
    .unwrap();
    let read = read(
        &conn,
        &profile_id,
        "Content,Video title,Views,Likes
xxxxxxxxxxx,Dawn,1200,40
",
    )
    .unwrap();

    assert_eq!(crate::actions::analytics::keep(&conn, &read).unwrap(), 1);
    let kept = crate::release::get(&conn, &made.id).unwrap().unwrap();
    let numbers = kept.meta.get("analytics").unwrap();
    assert_eq!(numbers.get("views"), Some(&json!(1200.0)));
    assert_eq!(numbers.get("from"), Some(&json!("youtube_studio")));
    let row = crate::score::catalogue(&conn, &profile_id)
        .unwrap()
        .into_iter()
        .find(|row| row.work_id == video.id)
        .unwrap();
    assert_eq!(row.views, Some(1200.0));
}

/// A release of `kind` watched `views` times, its work made from `song`.
fn watched(conn: &Connection, profile_id: &str, song: &str, door: (&str, &str), views: f64) {
    let (kind, release_kind) = door;
    let title = format!("{song} {kind} {release_kind}");
    let work = fixtures::work(conn, profile_id, kind, &title);
    let source = conn
        .query_row("SELECT id FROM work WHERE title = ?1", [song], |row| {
            row.get::<_, String>(0)
        })
        .unwrap();
    crate::link::create(
        conn,
        profile_id,
        crate::link::NewLink {
            work_id: work.id.clone(),
            source_id: source,
            role: None,
            source_version_id: None,
        },
    )
    .unwrap();
    let made = fixtures::release(conn, &work.id, release_kind, None);
    let numbers = BTreeMap::from([("views".to_owned(), views)]);
    crate::actions::release::update(
        conn,
        &made.id,
        crate::release::ReleasePatch {
            meta: Some(with_numbers(
                &made.meta,
                &numbers,
                "2026-11-19T10:00:00.000Z",
            )),
            ..Default::default()
        },
    )
    .unwrap();
}

#[test]
fn a_later_reading_keeps_the_ones_before_it() {
    let read = |meta: &Map<String, Value>, views: f64, at: &str| {
        with_numbers(meta, &BTreeMap::from([("views".to_owned(), views)]), at)
    };
    let points = |meta: &Map<String, Value>| -> Vec<(String, f64)> {
        meta["analytics"]
            .get("history")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|point| {
                (
                    point["read_at"].as_str().unwrap()[..10].to_owned(),
                    point["views"].as_f64().unwrap(),
                )
            })
            .collect()
    };
    let first = read(&Map::new(), 10.0, "2026-05-01T10:00:00.000Z");
    assert!(points(&first).is_empty());
    // The same day again corrects the reading rather than adding one.
    let first = read(&first, 12.0, "2026-05-01T18:00:00.000Z");
    assert!(points(&first).is_empty());
    let second = read(&first, 40.0, "2026-05-20T10:00:00.000Z");
    assert_eq!(points(&second), [("2026-05-01".to_owned(), 12.0)]);
    let third = read(&second, 60.0, "2026-06-02T10:00:00.000Z");
    assert_eq!(third["analytics"]["views"], json!(60.0));
    assert_eq!(points(&third).len(), 2, "two months back, all of it");
    // Half a year on, May keeps its last reading and June its one.
    let later = read(&third, 90.0, "2026-12-01T10:00:00.000Z");
    assert_eq!(
        points(&later),
        [
            ("2026-05-20".to_owned(), 40.0),
            ("2026-06-02".to_owned(), 60.0)
        ]
    );
    // What a point is keeps no copy of what it belongs to.
    assert!(later["analytics"]["history"][0].get("history").is_none());
}

/// A short watched ten times as often as a clip says nothing of either: each
/// release is held against the middle one of its own door, and a value is
/// named when works with it did better than that.
#[test]
fn what_worked_is_measured_against_the_usual_of_each_door() {
    let (conn, profile_id) = fixtures::workspace();
    for (title, direction) in [
        ("Dawn", "Synthwave, Dream pop"),
        ("Noon", "synthwave"),
        ("Dusk", "Folk"),
        ("Midnight", "Folk"),
        ("Rain", "Waltz"),
    ] {
        let song = fixtures::song(&conn, &profile_id, title);
        conn.execute(
            "UPDATE work SET meta = json_object('direction', ?1) WHERE id = ?2",
            rusqlite::params![direction, song.id],
        )
        .unwrap();
    }
    let clip = ("video", "youtube");
    let short = ("short", "short");
    for (song, clip_views, short_views) in [
        ("Dawn", 200.0, 3000.0),
        ("Noon", 300.0, 2000.0),
        ("Dusk", 50.0, 500.0),
        ("Midnight", 100.0, 1000.0),
        ("Rain", 90.0, 900.0),
    ] {
        watched(&conn, &profile_id, song, clip, clip_views);
        watched(&conn, &profile_id, song, short, short_views);
    }

    let config = crate::profile::config_for(&conn, &profile_id).unwrap();
    let found = what_worked(&conn, &config, &profile_id).unwrap();
    assert_eq!(found.releases, 10);
    assert_eq!(found.read_at.as_deref(), Some("2026-11-19T10:00:00.000Z"));
    assert_eq!(found.groups.len(), 1, "{:?}", found.groups);
    let values = &found.groups[0].values;
    // Folk did worse than usual, dream pop and waltz rest on one song each.
    assert_eq!(values.len(), 1, "{values:?}");
    assert_eq!(
        values[0].name,
        crate::profile::config::Label::from("Synthwave")
    );
    assert_eq!(values[0].works, 2);
    assert!((values[0].times - 2.5).abs() < 1e-9, "{}", values[0].times);
}

#[test]
fn too_few_numbers_say_nothing() {
    let (conn, profile_id) = fixtures::workspace();
    let config = crate::profile::config_for(&conn, &profile_id).unwrap();
    assert_eq!(
        what_worked(&conn, &config, &profile_id).unwrap(),
        WhatWorked::default()
    );
}
