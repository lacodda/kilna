//! What an agent reads of the space beside its works: the collections they
//! stand in, the files of one, the answers a person starred (v1.37).

use super::*;
use crate::collection::{self, NewCollection};
use crate::folder;

/// An album of three songs, two of them judged, and one song outside it.
fn album(conn: &Connection) -> (String, Vec<String>) {
    let profile_id = profile::active(conn).unwrap().unwrap().id;
    let made = collection::create(
        conn,
        &profile_id,
        NewCollection {
            kind: "album".into(),
            title: "Low water".into(),
            description: Some("Songs of one harbour".into()),
            meta: None,
            target_size: Some(8),
            due_on: Some("2027-03-01".into()),
        },
    )
    .unwrap();
    let songs = ["First light", "Second bell", "Third watch"]
        .into_iter()
        .map(|title| {
            let song = fixtures::song(conn, &profile_id, title);
            work::update(
                conn,
                &song.id,
                work::WorkPatch {
                    collection_id: Some(Some(made.id.clone())),
                    ..Default::default()
                },
            )
            .unwrap();
            song.id
        })
        .collect();
    (made.id, songs)
}

/// The album is read with its goal and its verdict, and whole with its works
/// in their order: the judged ones alone make the average, and the weakest is
/// named among them.
#[test]
fn a_collection_is_read_with_its_works_in_order_and_where_it_stands() {
    let (conn, _) = workspace();
    let (id, songs) = album(&conn);
    for (song, mark) in [(&songs[0], 9), (&songs[2], 4)] {
        let axes = profile::config_for(&conn, &profile::active(&conn).unwrap().unwrap().id)
            .unwrap()
            .vocabulary("song")
            .axes
            .iter()
            .map(|axis| (axis.key.clone(), json!(mark)))
            .collect::<Map<_, _>>();
        fixtures::score(&conn, song, Value::Object(axes));
    }

    let all = read(&conn, "collections", json!({}));
    let one = &all["collections"][0];
    assert_eq!(all["total"], 1);
    assert_eq!(one["title"], "Low water");
    assert_eq!(one["works"], 3);
    assert_eq!(one["target_size"], 8);
    assert_eq!(one["due_on"], "2027-03-01");
    assert_eq!(one["scored"], 2);
    assert_eq!(one["weakest"]["title"], "Third watch");
    assert_eq!(one["strongest"]["title"], "First light");
    let (low, high) = (
        one["weakest"]["total"].as_f64().unwrap(),
        one["strongest"]["total"].as_f64().unwrap(),
    );
    assert!((one["average"].as_f64().unwrap() - f64::midpoint(low, high)).abs() < 1e-9);

    let whole = read(
        &conn,
        "collections",
        json!({ "collection": "Low water", "limit": 2 }),
    );
    assert_eq!(whole["collection"]["id"], json!(id));
    assert_eq!(whole["has_more"], true);
    let places: Vec<_> = whole["works"]
        .as_array()
        .unwrap()
        .iter()
        .map(|work| (work["place"].as_u64().unwrap(), work["id"].clone()))
        .collect();
    assert_eq!(places, [(1, json!(songs[0])), (2, json!(songs[1]))]);

    let refused = run_tool(
        &conn,
        &claude(),
        "collections",
        &args(json!({ "collection": "High water" })),
    )
    .unwrap_err();
    assert_eq!(
        refused.refusal().map(|r| r.code),
        Some("property.unknownCollection")
    );
}

/// One judged work is neither the weakest nor the strongest, and an empty
/// collection has no verdict at all.
#[test]
fn a_collection_with_one_score_names_no_weakest() {
    let (conn, _) = workspace();
    let (_, songs) = album(&conn);
    let bare = read(&conn, "collections", json!({}));
    assert_eq!(bare["collections"][0]["scored"], 0);
    assert!(bare["collections"][0].get("average").is_none());

    let axis = profile::config_for(&conn, &profile::active(&conn).unwrap().unwrap().id)
        .unwrap()
        .vocabulary("song")
        .axes[0]
        .key
        .clone();
    fixtures::score(&conn, &songs[1], json!({ axis: 7 }));
    let judged = read(&conn, "collections", json!({}));
    assert_eq!(judged["collections"][0]["scored"], 1);
    assert!(judged["collections"][0].get("average").is_some());
    assert!(judged["collections"][0].get("weakest").is_none());
}

/// A work says which collection it is in and where it stands there, on its
/// card, on the head of it, and in the catalogue.
#[test]
fn a_work_says_the_collection_it_is_in() {
    let (conn, alone) = workspace();
    let (id, songs) = album(&conn);
    let place = json!({ "id": id, "title": "Low water", "kind": "album", "place": 2, "of": 3 });
    for summary in [false, true] {
        let card = read(
            &conn,
            "work",
            json!({ "work": songs[1], "summary": summary }),
        );
        assert_eq!(card["collection"], place);
    }
    assert_eq!(
        read(&conn, "work", json!({ "work": alone }))["collection"],
        Value::Null
    );

    let listed = read(&conn, "catalogue", json!({}));
    for row in listed["works"].as_array().unwrap() {
        let expected = if row["id"] == json!(alone) {
            Value::Null
        } else {
            json!("Low water")
        };
        assert_eq!(row["collection"], expected, "{row}");
    }
}

/// What was rendered into a work's folder is read by the names the tools
/// take a file by, with its size; without a media folder the answer says so.
#[test]
fn the_files_of_a_work_are_read_from_its_folder() {
    let (conn, profile_id, _media) = fixtures::workspace_on_disk();
    let song = fixtures::song(&conn, &profile_id, "Harbour lights");
    let bare = read(&conn, "work", json!({ "work": song.id, "files": true }));
    assert_eq!(bare["files"], json!([]));
    assert_eq!(bare["folder"]["state"], "noRoot");

    let root = tempfile::tempdir().unwrap();
    folder::set_root(
        &conn,
        &profile_id,
        Some(&root.path().to_string_lossy()),
        "2030-01-01T00:00:00.000Z",
    )
    .unwrap();
    let config = profile::config_for(&conn, &profile_id).unwrap();
    let located = folder::locate(&conn, &config, &song).unwrap();
    let place = std::path::PathBuf::from(located.path.unwrap());
    std::fs::create_dir_all(place.join("covers")).unwrap();
    std::fs::write(place.join("covers/pier.png"), b"\x89PNG").unwrap();
    std::fs::write(place.join("Harbour lights.mp3"), b"ID3").unwrap();

    let answer = read(&conn, "work", json!({ "work": song.id, "files": true }));
    assert_eq!(answer["folder"]["state"], "found");
    assert_eq!(answer["total"], 2);
    let files = answer["files"].as_array().unwrap();
    let pier = files
        .iter()
        .find(|file| file["name"] == "covers/pier.png")
        .unwrap();
    assert_eq!(pier["picture"], true);
    assert_eq!(pier["size"], 4);
    assert!(pier["modified"].is_string());
    let song_file = files
        .iter()
        .find(|file| file["name"] == "Harbour lights.mp3")
        .unwrap();
    assert_eq!(song_file["picture"], false);
}

/// The answers a person starred are read whole, and only by the beginning
/// when a summary is asked for; one work's alone when it is named.
#[test]
fn starred_answers_are_read_whole() {
    let (conn, song) = workspace();
    let profile_id = profile::active(&conn).unwrap().unwrap().id;
    let long = "The second verse says it twice. ".repeat(20);
    for (work_id, said) in [(Some(song.clone()), long.as_str()), (None, "A plan")] {
        let chat = assistant::create(
            &conn,
            &profile_id,
            assistant::NewChat {
                work_id,
                ..Default::default()
            },
        )
        .unwrap();
        assistant::append(&conn, &chat.id, assistant::USER, "What now?", Map::new()).unwrap();
        let answer =
            assistant::append(&conn, &chat.id, assistant::ASSISTANT, said, Map::new()).unwrap();
        assistant::append(
            &conn,
            &chat.id,
            assistant::ASSISTANT,
            "Not starred",
            Map::new(),
        )
        .unwrap();
        assistant::star(&conn, &answer.id, true).unwrap();
    }

    assert_eq!(read(&conn, "starred_answers", json!({}))["total"], 2);
    let whole = read(&conn, "starred_answers", json!({ "work": song }));
    assert_eq!(whole["total"], 1);
    assert_eq!(whole["answers"][0]["answer"], json!(long));
    assert_eq!(whole["answers"][0]["chat"], "What now?");
    assert_eq!(whole["answers"][0]["work"]["title"], "Harbour lights");

    let short = read(
        &conn,
        "starred_answers",
        json!({ "work": song, "summary": true }),
    );
    assert!(short["answers"][0]["answer"].as_str().unwrap().len() < long.len());
}
