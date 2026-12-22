//! What an agent sets right about things that are there (v0.250, ADR 0145):
//! the stretches a short is cut from, the picture that is a work's cover,
//! what a release goes out under and when, and a work that should not be in
//! the space at all.

use super::*;
use crate::actions::proposal::{Overrides, apply as keep};
use crate::{folder, release};

fn profile_id(conn: &Connection) -> String {
    profile::active(conn).unwrap().unwrap().id
}

/// A short cut from a clip ninety-five seconds long, in two stretches.
fn short_with_cuts(conn: &Connection) -> (String, Vec<crate::cut::Cut>) {
    let clip = video(conn);
    crate::actions::work::update(
        conn,
        &clip,
        work::WorkPatch {
            meta: json!({ scene::DURATION: 95 }).as_object().cloned(),
            ..work::WorkPatch::default()
        },
    )
    .unwrap();
    let short = crate::actions::work::derive(conn, &clip, "short", None, None, None)
        .unwrap()
        .work;
    for (starts_at, ends_at, label) in [(12.0, 41.5, Some("the hook")), (60.0, 75.0, None)] {
        crate::actions::cut::create(
            conn,
            crate::cut::NewCut {
                work_id: short.id.clone(),
                source_id: clip.clone(),
                starts_at,
                ends_at,
                position: None,
                label: label.map(str::to_owned),
            },
        )
        .unwrap();
    }
    let cuts = crate::cut::for_work(conn, &short.id).unwrap();
    (short.id, cuts)
}

/// The splice as its seconds and labels.
fn splice(conn: &Connection, work_id: &str) -> Vec<(f64, f64, Option<String>)> {
    crate::cut::for_work(conn, work_id)
        .unwrap()
        .into_iter()
        .map(|cut| (cut.starts_at, cut.ends_at, cut.label))
        .collect()
}

/// One undo of the last thing done, as Ctrl+Z asks for it.
fn take_back(conn: &Connection) {
    let last = crate::undo::last(conn).unwrap().unwrap();
    crate::undo::undo(conn, &last.operation_id).unwrap();
}

fn propose(conn: &Connection, tool: &str, said: Value) -> crate::error::Result<String> {
    run_tool(conn, &claude(), tool, &args(said))
}

fn refused(conn: &Connection, tool: &str, said: Value) -> String {
    propose(conn, tool, said)
        .unwrap_err()
        .refusal()
        .unwrap()
        .code
        .to_owned()
}

/// One stretch corrected by its number, only in what is said of it; another by
/// its id; both kept as moves of the stretches that are there, and taken back
/// by one undo. `work` is where the agent reads both names.
#[test]
fn stretches_are_corrected_by_number_and_by_id() {
    let (conn, _) = workspace();
    let (short, cuts) = short_with_cuts(&conn);

    let card = read(&conn, "work", json!({ "work": short }));
    let told = &card["short"]["cuts"];
    assert_eq!(told[0]["cut"], cuts[0].id.as_str());
    assert_eq!(told[0]["number"], 1);
    assert_eq!(told[0]["label"], "the hook");

    propose(
        &conn,
        "propose_work",
        json!({ "work": short, "cuts": { "revise": [
            { "cut": 1, "ends_at": 40 },
            { "cut": cuts[1].id, "label": "the drop" },
            { "cut": 2, "starts_at": 60 },
        ] } }),
    )
    .unwrap();
    let message = first_message(&conn, &short);
    let changes = message.meta["proposal"]["properties"].as_array().unwrap();
    assert_eq!(
        changes.len(),
        2,
        "the third says what stands already: {changes:?}"
    );
    assert!(
        message.body.contains("0:12-0:41.5 · the hook → 0:12-0:40"),
        "{}",
        message.body
    );
    assert_eq!(splice(&conn, &short)[0].1, 41.5, "nothing is written yet");

    keep(&conn, &message.id, Overrides::default()).unwrap();
    assert_eq!(
        splice(&conn, &short),
        [
            (12.0, 40.0, Some("the hook".to_owned())),
            (60.0, 75.0, Some("the drop".to_owned())),
        ]
    );
    let ids: Vec<String> = crate::cut::for_work(&conn, &short)
        .unwrap()
        .into_iter()
        .map(|cut| cut.id)
        .collect();
    assert_eq!(ids, [cuts[0].id.clone(), cuts[1].id.clone()]);

    take_back(&conn);
    assert_eq!(splice(&conn, &short)[0].1, 41.5);
    assert_eq!(splice(&conn, &short)[1].2, None);
}

/// A stretch the work does not have is named and left out; one past the end
/// of its source refuses the call, as the card's own edit does.
#[test]
fn a_correction_is_held_to_the_splice_and_to_the_source() {
    let (conn, song) = workspace();
    let (short, _) = short_with_cuts(&conn);
    let revise = |one: Value| json!({ "work": short, "cuts": { "revise": [one] } });

    let error = propose(
        &conn,
        "propose_work",
        revise(json!({ "cut": 7, "ends_at": 40 })),
    )
    .unwrap_err();
    assert_eq!(
        error.refusal().map(|one| one.code),
        Some("mcp.nothingToChangeLeftOut")
    );
    assert!(
        refused(
            &conn,
            "propose_work",
            revise(json!({ "cut": 1, "ends_at": 120 }))
        )
        .starts_with("cut.")
    );
    assert_eq!(
        refused(&conn, "propose_work", revise(json!({ "ends_at": 40 }))),
        "mcp.cutNotNamed"
    );
    assert_eq!(
        refused(
            &conn,
            "propose_work",
            json!({ "work": short, "cuts": { "swap": [] } })
        ),
        "mcp.cutsUnknownWay"
    );
    assert_eq!(
        refused(
            &conn,
            "propose_work",
            json!({ "work": short, "cuts": {
                "replace": [{ "starts_at": 0, "ends_at": 5 }],
                "add": [{ "starts_at": 6, "ends_at": 9 }],
            } })
        ),
        "mcp.cutsReplaceAlone"
    );
    assert_eq!(
        refused(
            &conn,
            "propose_work",
            json!({ "kind": "short", "title": "New", "from": { "work": song },
                "cuts": { "revise": [{ "cut": 1 }] } })
        ),
        "mcp.cutsNeedWork"
    );
}

/// The whole splice said anew: the stretch that stands at a place is moved and
/// keeps its id, the ones past the last go to the trash, and an undo puts the
/// old splice back.
#[test]
fn a_splice_is_replaced_whole() {
    let (conn, _) = workspace();
    let (short, cuts) = short_with_cuts(&conn);

    propose(
        &conn,
        "propose_work",
        json!({ "work": short, "cuts": { "replace": [{ "starts_at": 5, "ends_at": 25, "label": "opening" }] } }),
    )
    .unwrap();
    let message = first_message(&conn, &short);
    keep(&conn, &message.id, Overrides::default()).unwrap();
    assert_eq!(
        splice(&conn, &short),
        [(5.0, 25.0, Some("opening".to_owned()))]
    );
    assert_eq!(
        crate::cut::for_work(&conn, &short).unwrap()[0].id,
        cuts[0].id
    );

    take_back(&conn);
    assert_eq!(
        splice(&conn, &short),
        [
            (12.0, 41.5, Some("the hook".to_owned())),
            (60.0, 75.0, None),
        ]
    );

    // And longer than it was: what nobody stands on is a new stretch.
    propose(
        &conn,
        "propose_work",
        json!({ "work": short, "cuts": { "replace": [
            { "starts_at": 12, "ends_at": 41.5, "label": "the hook" },
            { "starts_at": 50, "ends_at": 55 },
            { "starts_at": 80, "ends_at": 90 },
        ] } }),
    )
    .unwrap();
    let chat = &assistant::summaries(&conn, &profile_id(&conn), Some(&short)).unwrap()[0].id;
    let last = assistant::transcript(&conn, chat)
        .unwrap()
        .unwrap()
        .messages
        .pop()
        .unwrap();
    keep(&conn, &last.id, Overrides::default()).unwrap();
    let after = crate::cut::for_work(&conn, &short).unwrap();
    assert_eq!(
        after.iter().map(|cut| cut.starts_at).collect::<Vec<_>>(),
        [12.0, 50.0, 80.0]
    );
    assert_eq!(after[1].id, cuts[1].id);
}

/// A picture that only lies in the work's folder is named by its place there,
/// shown beside the cover it would replace, and recorded where it lies when
/// kept. Two of one name are not guessed between, and a track is no cover.
#[test]
fn a_picture_of_the_folder_is_made_the_cover() {
    let (conn, profile_id, _media) = fixtures::workspace_on_disk();
    let root = tempfile::tempdir().unwrap();
    folder::set_root(
        &conn,
        &profile_id,
        Some(&root.path().to_string_lossy()),
        "2030-01-01T00:00:00.000Z",
    )
    .unwrap();
    let song = fixtures::song(&conn, &profile_id, "Harbour lights");
    let config = profile::config_for(&conn, &profile_id).unwrap();
    let located = folder::locate(&conn, &config, &song).unwrap();
    let place = std::path::PathBuf::from(located.path.unwrap());
    std::fs::create_dir_all(place.join("covers/old")).unwrap();
    for name in [
        "covers/final.png",
        "covers/old/final.png",
        "covers/pier.png",
    ] {
        std::fs::write(place.join(name), b"\x89PNG").unwrap();
    }
    std::fs::write(place.join("Harbour lights.mp3"), b"ID3").unwrap();

    let card = read(&conn, "work", json!({ "work": song.id }));
    assert_eq!(
        card["pictures"],
        json!([
            { "name": "covers/final.png" },
            { "name": "covers/old/final.png" },
            { "name": "covers/pier.png" },
        ])
    );

    for (said, why) in [
        ("final.png", "property.ambiguousFile"),
        ("gone.png", "property.unknownFile"),
        ("Harbour lights.mp3", "property.coverNotPicture"),
    ] {
        let error = propose(
            &conn,
            "propose_work",
            json!({ "work": song.id, "cover": said }),
        )
        .unwrap_err();
        let told = serde_json::to_string(&error.reason()).unwrap();
        assert!(told.contains(why), "{said}: {told}");
    }

    propose(
        &conn,
        "propose_work",
        json!({ "work": song.id, "cover": "covers/final.png" }),
    )
    .unwrap();
    let message = first_message(&conn, &song.id);
    assert!(
        message.body.contains("none → covers/final.png"),
        "{}",
        message.body
    );
    keep(&conn, &message.id, Overrides::default()).unwrap();
    let cover = crate::asset::cover_of(&conn, &song.id).unwrap().unwrap();
    assert!(folder::same_place(
        std::path::Path::new(&cover.path),
        &place.join("covers/final.png")
    ));
    assert_eq!(
        read(&conn, "work", json!({ "work": song.id }))["pictures"][0],
        json!({ "name": "covers/final.png", "id": cover.id, "cover": true })
    );
    assert_eq!(
        refused(
            &conn,
            "propose_work",
            json!({ "work": song.id, "cover": cover.id })
        ),
        "mcp.nothingToChange",
        "named by its id, it is the cover already"
    );
}

/// The words of a release are read in the window's own language, as every
/// body kilna writes out itself is: when it goes out, and what is cleared -
/// alone in the chat, and among the things of a batch.
#[test]
fn a_release_is_read_in_the_windows_language() {
    let (conn, _) = workspace();
    let video_id = video(&conn);
    let booked = fixtures::release(&conn, &video_id, "youtube", Some("2026-10-02"));
    release::update(
        &conn,
        &booked.id,
        release::ReleasePatch {
            meta: json!({ "title": "Harbour lights" }).as_object().cloned(),
            ..release::ReleasePatch::default()
        },
    )
    .unwrap();
    let call = json!({
        "work": video_id, "scheduled_time": "18:00", "time_zone": "Europe/Madrid",
        "fields": { "title": "" },
    });
    propose(&conn, "propose_release", call.clone()).unwrap();
    propose(
        &conn,
        "propose_batch",
        json!({ "items": [{ "tool": "propose_release", "args": call }] }),
    )
    .unwrap();
    let russian = crate::speech::Speech::of("ru");
    let told = [
        "2026-10-02 → 2026-10-02 18:00 (Europe/Madrid)".to_owned(),
        russian.say("proposalBody.release.goesOut"),
        russian.say("proposalBody.release.cleared"),
    ];
    let mut bodies = Vec::new();
    let chats: Vec<String> = conn
        .prepare("SELECT DISTINCT chat_id FROM chat_message")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    for chat in chats {
        let stored = crate::assistant::transcript(&conn, &chat).unwrap().unwrap();
        let read = crate::assistant::transcript_in(&conn, &chat, russian)
            .unwrap()
            .unwrap();
        for (was, message) in stored.messages.iter().zip(&read.messages) {
            match message.meta["proposal"]["items"][0]["body"].as_str() {
                Some(item) => {
                    let cleared = "Goes out: 2026-10-02 → 2026-10-02 18:00 (Europe/Madrid) · Title: _cleared_";
                    assert!(was.body.contains(cleared), "{}", was.body);
                    let was = &was.meta["proposal"]["items"][0]["body"];
                    assert!(was.as_str().unwrap().starts_with("**Goes out**"), "{was}");
                    bodies.push(item.to_owned());
                }
                None => {
                    assert!(was.body.starts_with("**Goes out**"), "{}", was.body);
                    bodies.push(message.body.clone());
                }
            }
        }
    }
    assert_eq!(bodies.len(), 2);
    for body in &bodies {
        for said in &told {
            assert!(body.contains(said), "{said}: {body}");
        }
    }
}

/// A copy kilna keeps lies under an id of its own: it is named as it arrived,
/// and two that arrived under one name are told apart by their ids.
#[test]
fn a_kept_copy_is_named_as_it_arrived() {
    let (conn, song) = workspace();
    let profile_id = profile_id(&conn);
    let dir = tempfile::tempdir().unwrap();
    for (id, kind, name) in [
        ("a-1", "cover", "harbour at dawn.png"),
        ("a-2", "candidate", "pier.png"),
        ("a-3", "candidate", "pier.png"),
    ] {
        let path = fixtures::file(dir.path(), &format!("{id}.png"));
        conn.execute(
            "INSERT INTO asset (id, profile_id, work_id, kind, path, original_name, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, '2026-10-01T10:00:00.000Z')",
            rusqlite::params![id, profile_id, song, kind, path.to_string_lossy(), name],
        )
        .unwrap();
    }
    let error = propose(
        &conn,
        "propose_work",
        json!({ "work": song, "cover": "pier.png" }),
    )
    .unwrap_err();
    assert!(
        serde_json::to_string(&error.reason())
            .unwrap()
            .contains("property.ambiguousFile")
    );
    propose(
        &conn,
        "propose_work",
        json!({ "work": song, "cover": "a-3" }),
    )
    .unwrap();
    let message = first_message(&conn, &song);
    assert!(
        message.body.contains("harbour at dawn.png → pier.png"),
        "{}",
        message.body
    );
    keep(&conn, &message.id, Overrides::default()).unwrap();
    let cover = crate::asset::cover_of(&conn, &song).unwrap().unwrap();
    assert_eq!(cover.id, "a-3");
}

/// A field said empty is cleared, one said as it stands is no change, and the
/// hour goes with them as one thing to keep.
#[test]
fn a_release_is_proposed_with_a_field_cleared_and_another_hour() {
    let (conn, _) = workspace();
    let video_id = video(&conn);
    let booked = fixtures::release(&conn, &video_id, "youtube", Some("2026-10-02"));
    crate::actions::release::update(
        &conn,
        &booked.id,
        release::ReleasePatch {
            meta: json!({ "title": "Harbour lights", "tags": "sea, night" })
                .as_object()
                .cloned(),
            ..release::ReleasePatch::default()
        },
    )
    .unwrap();

    let said = propose(
        &conn,
        "propose_release",
        json!({
            "work": video_id,
            "fields": { "title": "Harbour lights", "tags": [], "description": "" },
            "scheduled_time": "18:30",
            "time_zone": "Europe/Madrid",
        }),
    )
    .unwrap();
    assert!(said.contains("clearing tags"), "{said}");
    assert!(said.contains("2026-10-02 18:30 (Europe/Madrid)"), "{said}");
    let message = first_message(&conn, &video_id);
    assert_eq!(
        message.meta["proposal"]["fields"],
        json!({ "tags": "" }),
        "what stands already, filled or empty, is no change"
    );
    let waiting = crate::release_meta::pending(&conn, &booked.id).unwrap();
    assert_eq!(waiting[0].fields[0].current, "sea, night");
    let slot = waiting[0].slot.as_ref().unwrap();
    assert_eq!(slot.becomes.time.as_deref(), Some("18:30"));
    assert_eq!(slot.becomes.day.as_deref(), Some("2026-10-02"));

    // Moved by hand since: only what the proposal says of the slot is written.
    crate::actions::release::update(
        &conn,
        &booked.id,
        release::ReleasePatch {
            scheduled_at: Some(Some("2026-10-05".into())),
            ..release::ReleasePatch::default()
        },
    )
    .unwrap();
    let kept = keep(
        &conn,
        &message.id,
        Overrides {
            items: Some(vec!["release:slot".into()]),
            ..Overrides::default()
        },
    )
    .unwrap();
    assert_eq!(kept.release_fields, ["release:slot"]);
    let after = release::get(&conn, &booked.id).unwrap().unwrap();
    assert_eq!(after.scheduled_at.as_deref(), Some("2026-10-05"));
    assert_eq!(after.scheduled_time.as_deref(), Some("18:30"));
    assert_eq!(after.time_zone.as_deref(), Some("Europe/Madrid"));
    assert_eq!(after.meta["tags"], "sea, night", "left out by the person");
}

/// Kept whole, a cleared field is empty afterwards.
#[test]
fn a_field_cleared_by_proposal_is_empty_once_kept() {
    let (conn, _) = workspace();
    let video_id = video(&conn);
    let booked = fixtures::release(&conn, &video_id, "youtube", None);
    crate::actions::release::update(
        &conn,
        &booked.id,
        release::ReleasePatch {
            meta: json!({ "tags": "sea, night" }).as_object().cloned(),
            ..release::ReleasePatch::default()
        },
    )
    .unwrap();
    propose(
        &conn,
        "propose_release",
        json!({ "work": video_id, "fields": { "tags": null } }),
    )
    .unwrap();
    keep(
        &conn,
        &first_message(&conn, &video_id).id,
        Overrides::default(),
    )
    .unwrap();
    let tags = crate::release_meta::fields(&conn, &booked.id)
        .unwrap()
        .into_iter()
        .find(|field| field.key == "tags")
        .unwrap();
    assert_eq!(tags.value, "");
}

/// The playlists of a release are named by the space's own names (v0.251, ADR
/// 0146): a list or a line of them, a name of none left out and said, and a
/// call that names nothing the space has refused with what it has. Kept, the
/// release stands in them.
#[test]
fn a_release_is_proposed_into_the_playlists_the_space_has() {
    let (conn, _) = workspace();
    let video_id = video(&conn);
    let booked = fixtures::release(&conn, &video_id, "youtube", Some("2026-10-02"));
    for title in ["Rain, Wind & Snow", "Deep Work"] {
        crate::actions::playlist::create(
            &conn,
            crate::playlist::NewPlaylist {
                title: title.into(),
                ..crate::playlist::NewPlaylist::default()
            },
        )
        .unwrap();
    }

    let nowhere = propose(
        &conn,
        "propose_release",
        json!({ "work": video_id, "fields": { "playlists": "Night Roads" } }),
    )
    .unwrap_err();
    let nowhere = nowhere.refusal().unwrap();
    assert_eq!(nowhere.code, "mcp.playlistsUnknown");
    assert_eq!(nowhere.params["names"], "Night Roads");
    assert_eq!(nowhere.params["known"], "Rain, Wind & Snow, Deep Work");

    let said = propose(
        &conn,
        "propose_release",
        json!({ "work": video_id, "fields": { "playlists": ["rain, wind and snow", "Night Roads"] } }),
    )
    .unwrap();
    assert!(
        said.contains("the space has no such playlist: Night Roads"),
        "{said}"
    );
    let message = first_message(&conn, &video_id);
    assert_eq!(
        message.meta["proposal"]["fields"],
        json!({ "playlists": "Rain, Wind & Snow" })
    );
    assert_eq!(
        message.meta["proposal"]["unknown_playlists"],
        json!(["Night Roads"])
    );
    keep(&conn, &message.id, Overrides::default()).unwrap();
    let standing: Vec<String> = crate::playlist::of_release(&conn, &booked.id)
        .unwrap()
        .into_iter()
        .map(|one| one.title)
        .collect();
    assert_eq!(standing, ["Rain, Wind & Snow"]);
    assert_eq!(
        refused(
            &conn,
            "propose_release",
            json!({ "work": video_id, "fields": { "playlists": "Rain, Wind & Snow" } })
        ),
        "mcp.nothingToChange"
    );
}

/// The slot of a release that is out is not moved, an hour that is none is
/// refused, and a call that says just what stands proposes nothing.
#[test]
fn a_slot_is_proposed_only_while_there_is_one() {
    let (conn, _) = workspace();
    let video_id = video(&conn);
    let booked = fixtures::release(&conn, &video_id, "youtube", Some("2026-10-02"));

    assert_eq!(
        refused(
            &conn,
            "propose_release",
            json!({ "work": video_id, "scheduled_time": "25:00" })
        ),
        "release.badTime"
    );
    assert_eq!(
        refused(
            &conn,
            "propose_release",
            json!({ "work": video_id, "scheduled_at": "soon" })
        ),
        "release.badDay"
    );
    assert_eq!(
        refused(
            &conn,
            "propose_release",
            json!({ "work": video_id, "scheduled_at": "2026-10-02" })
        ),
        "mcp.nothingToChange"
    );
    assert_eq!(
        refused(&conn, "propose_release", json!({ "work": video_id })),
        "mcp.missingArg"
    );
    crate::actions::release::mark_released(
        &conn,
        &booked.id,
        None,
        Some("2026-10-02".into()),
        None,
    )
    .unwrap();
    assert_eq!(
        refused(
            &conn,
            "propose_release",
            json!({ "work": video_id, "scheduled_at": "2026-10-03" })
        ),
        "release.slotAfterOut"
    );
}

/// The day a release truly went out, recorded over the one kept: its day on
/// the calendar moves with it, the history says so, and one undo takes it
/// back. Said again it is no change, and of one that is not out a day alone
/// is not enough.
#[test]
fn a_day_out_is_set_right() {
    let (conn, _) = workspace();
    let video_id = video(&conn);
    let booked = fixtures::release(&conn, &video_id, "youtube", Some("2026-10-02"));
    let record = |said: Value| read(&conn, "record_release", json!({ "releases": [said] }));

    let early = record(json!({ "work": video_id, "out_on": "2026-10-02" }));
    assert!(
        early["refused"][0]["reason"]
            .as_str()
            .unwrap()
            .contains("has no link"),
        "{early}"
    );
    record(
        json!({ "work": video_id, "url": "https://youtu.be/aaaaaaaaaaa", "out_on": "2026-10-02" }),
    );

    let right = record(json!({ "work": video_id, "out_on": "2026-09-30" }));
    assert_eq!(right["recorded"][0]["done"], "redated", "{right}");
    let after = release::get(&conn, &booked.id).unwrap().unwrap();
    assert_eq!(after.out_day(), Some("2026-09-30"));
    assert_eq!(after.scheduled_at.as_deref(), Some("2026-09-30"));
    assert!(
        crate::journal::list(&conn, &profile_id(&conn))
            .unwrap()
            .iter()
            .any(|entry| entry.action == "release.redated")
    );
    assert_eq!(
        record(json!({ "work": video_id, "out_on": "2026-09-30" }))["recorded"][0]["done"],
        "unchanged"
    );

    take_back(&conn);
    let back = release::get(&conn, &booked.id).unwrap().unwrap();
    assert_eq!(back.out_day(), Some("2026-10-02"));
    assert_eq!(back.scheduled_at.as_deref(), Some("2026-10-02"));
}

/// A work proposed for the trash: the answer waits in the chat on nothing, says
/// what there is to weigh, outlives the work, and what went comes back whole.
#[test]
fn a_work_is_proposed_for_the_trash_and_comes_back() {
    let (conn, _) = workspace();
    let (short, _) = short_with_cuts(&conn);
    let clip = crate::link::sources(&conn, &short).unwrap()[0]
        .source_id
        .clone();
    let booked = fixtures::release(&conn, &clip, "youtube", Some("2026-10-02"));
    crate::actions::release::mark_released(
        &conn,
        &booked.id,
        Some("https://youtu.be/aaaaaaaaaaa".into()),
        Some("2026-10-02".into()),
        None,
    )
    .unwrap();

    assert_eq!(
        refused(&conn, "propose_discard", json!({ "work": clip })),
        "mcp.missingArg"
    );
    propose(
        &conn,
        "propose_discard",
        json!({ "work": clip, "reason": "The channel never had it: entered twice." }),
    )
    .unwrap();
    let chats = assistant::summaries(&conn, &profile_id(&conn), None).unwrap();
    let chat = chats
        .iter()
        .find(|chat| chat.work_id.is_none())
        .expect("a chat on a work would go with it");
    let message = assistant::transcript(&conn, &chat.id)
        .unwrap()
        .unwrap()
        .messages
        .remove(0);
    let said = &message.meta["proposal"];
    assert_eq!(said["kind"], "discard");
    assert_eq!(said["out_on"], "2026-10-02");
    assert_eq!(said["url"], "https://youtu.be/aaaaaaaaaaa");
    assert_eq!(said["source_of"].as_array().unwrap().len(), 1);
    assert!(message.body.contains("entered twice"), "{}", message.body);
    assert!(work::get(&conn, &clip).unwrap().is_some());

    let kept = keep(&conn, &message.id, Overrides::default()).unwrap();
    assert_eq!(kept.discarded.len(), 1);
    assert_eq!(kept.work_id, None);
    assert!(work::get(&conn, &clip).unwrap().is_none());
    assert!(
        assistant::message(&conn, &message.id)
            .unwrap()
            .unwrap()
            .meta
            .contains_key("applied")
    );

    crate::actions::trash::restore(&conn, &kept.discarded[0]).unwrap();
    assert!(work::get(&conn, &clip).unwrap().is_some());
    assert_eq!(
        release::of_work(&conn, &clip)
            .unwrap()
            .unwrap()
            .url
            .as_deref(),
        Some("https://youtu.be/aaaaaaaaaaa")
    );
}

/// Gone before the person answered, the card says so rather than deleting
/// something else.
#[test]
fn a_work_already_gone_refuses_the_card() {
    let (conn, _) = workspace();
    let video_id = video(&conn);
    propose(
        &conn,
        "propose_discard",
        json!({ "work": video_id, "reason": "Entered twice" }),
    )
    .unwrap();
    crate::actions::work::discard(&conn, std::slice::from_ref(&video_id)).unwrap();
    let chats = assistant::summaries(&conn, &profile_id(&conn), None).unwrap();
    let chat = chats.iter().find(|chat| chat.work_id.is_none()).unwrap();
    let message = assistant::transcript(&conn, &chat.id)
        .unwrap()
        .unwrap()
        .messages
        .remove(0);
    let error = keep(&conn, &message.id, Overrides::default()).unwrap_err();
    assert!(
        serde_json::to_string(&error.reason())
            .unwrap()
            .contains("proposal.workGone")
    );
}

/// Every proposal of the agent's, oldest first.
fn proposed(conn: &Connection) -> Vec<crate::assistant::apply::Sent> {
    let mut sent =
        crate::assistant::apply::sent_by(conn, &profile_id(conn), "Claude Code").unwrap();
    sent.reverse();
    sent
}

fn body_of(conn: &Connection, message_id: &str) -> String {
    assistant::message(conn, message_id).unwrap().unwrap().body
}

/// A short made from another clip (v1.22): its stretches go along, or are
/// said anew, as one change beside the clip it was made from; one undo brings
/// the old clip and its splice back.
#[test]
fn a_short_is_made_from_another_clip() {
    let (conn, _) = workspace();
    let (short, standing) = short_with_cuts(&conn);
    let old = standing[0].source_id.clone();
    let config = profile::config_for(&conn, &profile_id(&conn)).unwrap();
    let anew = crate::actions::work::create(
        &conn,
        work::NewWork {
            kind: work::get(&conn, &old).unwrap().unwrap().kind,
            title: "Rain on the roof, sung again".into(),
            meta: json!({ scene::DURATION: 70 }).as_object().cloned(),
            ..work::NewWork::default()
        },
    )
    .unwrap();
    assert!(config.require_kind(&anew.kind).is_ok());

    // At the same seconds the second stretch runs past the new clip's end.
    let short_of_it = refused(
        &conn,
        "propose_work",
        json!({ "work": short, "from": anew.id }),
    );
    assert!(short_of_it == "cut.pastEnd", "{short_of_it}");
    let beside = refused(
        &conn,
        "propose_work",
        json!({ "work": short, "from": anew.id, "cuts": { "add": [{ "starts_at": 1, "ends_at": 4 }] } }),
    );
    assert!(beside == "mcp.cutsWithFrom", "{beside}");
    let own = refused(&conn, "propose_work", json!({ "work": old, "from": short }));
    assert!(own == "proposal.sourceIsOwn", "{own}");

    propose(
        &conn,
        "propose_work",
        json!({ "work": short, "from": anew.id, "cuts": [{ "starts_at": 10, "ends_at": 38, "label": "the hook" }] }),
    )
    .unwrap();
    let message = proposed(&conn).pop().unwrap();
    assert!(
        body_of(&conn, &message.message_id).contains("sung again"),
        "{}",
        body_of(&conn, &message.message_id)
    );
    keep(&conn, &message.message_id, Overrides::default()).unwrap();
    let sources = crate::link::sources(&conn, &short).unwrap();
    assert_eq!(
        sources
            .iter()
            .map(|l| l.source_id.as_str())
            .collect::<Vec<_>>(),
        [anew.id.as_str()]
    );
    assert_eq!(
        splice(&conn, &short),
        [(10.0, 38.0, Some("the hook".to_owned()))]
    );

    // Said again it is no change.
    let same = refused(
        &conn,
        "propose_work",
        json!({ "work": short, "from": anew.id }),
    );
    assert!(same == "mcp.nothingToChange", "{same}");

    take_back(&conn);
    assert_eq!(
        crate::link::sources(&conn, &short).unwrap()[0].source_id,
        old
    );
    assert_eq!(splice(&conn, &short).len(), 2);
}

/// `propose_work` with a release on a work that has one says when that one
/// goes out (v1.22), rather than proposing a second nobody can keep; one of
/// another kind, or a day for one that is out, is refused in the answer.
#[test]
fn a_release_there_already_is_given_its_day() {
    let (conn, _) = workspace();
    let clip = video(&conn);
    let planned = crate::fixtures::release(&conn, &clip, "youtube", None);
    propose(
        &conn,
        "propose_work",
        json!({ "work": clip, "releases": [{ "kind": "youtube", "scheduled_at": "2027-03-05", "scheduled_time": "18:00" }] }),
    )
    .unwrap();
    let message = proposed(&conn).pop().unwrap();
    assert!(
        body_of(&conn, &message.message_id).contains("→ 2027-03-05 18:00"),
        "{}",
        body_of(&conn, &message.message_id)
    );
    let outcome = keep(&conn, &message.message_id, Overrides::default()).unwrap();
    assert_eq!(outcome.releases, std::slice::from_ref(&planned.id));
    let booked = release::of_work(&conn, &clip).unwrap().unwrap();
    assert_eq!(booked.id, planned.id);
    assert_eq!(booked.scheduled_at.as_deref(), Some("2027-03-05"));
    assert_eq!(booked.scheduled_time.as_deref(), Some("18:00"));

    // Booked so already.
    refused(
        &conn,
        "propose_work",
        json!({ "work": clip, "releases": [{ "kind": "youtube", "scheduled_at": "2027-03-05" }] }),
    );
    let two = refused(
        &conn,
        "propose_work",
        json!({ "work": clip, "releases": [{ "kind": "premiere", "scheduled_at": "2027-03-06" }] }),
    );
    assert!(two == "proposal.couldNotKeep", "{two}");
    assert_eq!(proposed(&conn).len(), 1, "a refused proposal lands nowhere");

    crate::actions::release::mark_released(&conn, &planned.id, None, None, None).unwrap();
    let out = refused(
        &conn,
        "propose_work",
        json!({ "work": clip, "releases": [{ "kind": "youtube", "scheduled_at": "2027-03-09" }] }),
    );
    assert!(out == "proposal.couldNotKeep", "{out}");
}

/// Two items of a batch that each give a work its release could not both be
/// kept: the batch is refused while the agent can still put it right.
#[test]
fn a_batch_gives_a_work_one_release() {
    let (conn, _) = workspace();
    let clip = video(&conn);
    let one = |day: &str| {
        json!({ "tool": "propose_work", "args": {
            "work": clip, "releases": [{ "kind": "youtube", "scheduled_at": day }] } })
    };
    let said = refused(
        &conn,
        "propose_batch",
        json!({ "items": [one("2027-03-05"), one("2027-03-06")] }),
    );
    assert!(said == "proposal.couldNotKeep", "{said}");
    assert!(proposed(&conn).is_empty());
}

/// A proposal is taken back by the one who made it, while it waits (v1.22).
#[test]
fn an_agent_withdraws_its_own_waiting_proposal() {
    let (conn, _) = workspace();
    let clip = video(&conn);
    let note = |body: &str| {
        propose(&conn, "propose_note", json!({ "work": clip, "body": body })).unwrap();
        proposed(&conn).pop().unwrap().message_id
    };
    let mistaken = note("Shorten the bridge");
    propose(
        &conn,
        "withdraw_proposal",
        json!({ "proposal": mistaken, "reason": "said of the wrong clip" }),
    )
    .unwrap();
    let told: Value = serde_json::from_str(
        &propose(&conn, "proposals", json!({ "status": "withdrawn" })).unwrap(),
    )
    .unwrap();
    assert_eq!(told["proposals"][0]["message"], json!(mistaken));
    assert_eq!(told["proposals"][0]["reason"], "said of the wrong clip");
    assert!(keep(&conn, &mistaken, Overrides::default()).is_err());
    let again = refused(&conn, "withdraw_proposal", json!({ "proposal": mistaken }));
    assert!(again == "mcp.proposalAnswered", "{again}");
    let nobody = refused(&conn, "withdraw_proposal", json!({ "proposal": "no-such" }));
    assert!(nobody == "mcp.proposalNotYours", "{nobody}");

    let kept = note("Keep the bridge");
    keep(&conn, &kept, Overrides::default()).unwrap();
    let late = refused(&conn, "withdraw_proposal", json!({ "proposal": kept }));
    assert!(late == "mcp.proposalAnswered", "{late}");
}

/// A sound file of `seconds`, silent.
fn sound(path: &std::path::Path, seconds: u32) {
    let mut body = b"WAVEfmt ".to_vec();
    body.extend_from_slice(&16u32.to_le_bytes());
    body.extend_from_slice(&1u16.to_le_bytes());
    body.extend_from_slice(&1u16.to_le_bytes());
    body.extend_from_slice(&8_000u32.to_le_bytes());
    body.extend_from_slice(&8_000u32.to_le_bytes());
    body.extend_from_slice(&1u16.to_le_bytes());
    body.extend_from_slice(&8u16.to_le_bytes());
    body.extend_from_slice(b"data");
    body.extend_from_slice(&(8_000 * seconds).to_le_bytes());
    body.resize(body.len() + (8_000 * seconds) as usize, 0);
    let mut bytes = b"RIFF".to_vec();
    bytes.extend_from_slice(&u32::try_from(body.len()).unwrap().to_le_bytes());
    bytes.extend(body);
    std::fs::write(path, bytes).unwrap();
}

/// A space on disk with a media folder of its own.
fn with_folders() -> (Connection, String, tempfile::TempDir, tempfile::TempDir) {
    let (conn, profile_id, media) = fixtures::workspace_on_disk();
    let root = tempfile::tempdir().unwrap();
    folder::set_root(
        &conn,
        &profile_id,
        Some(&root.path().to_string_lossy()),
        "2030-01-01T00:00:00.000Z",
    )
    .unwrap();
    (conn, profile_id, media, root)
}

/// "The source is this file now" (v1.23): the file is chosen by one change,
/// with the length it runs, and one undo takes both back.
#[test]
fn a_file_of_the_folder_is_made_the_finished_one_with_its_length() {
    let (conn, profile_id, _media, _root) = with_folders();
    let clip = fixtures::video(&conn, &profile_id, "Harbour lights - the clip");
    let config = profile::config_for(&conn, &profile_id).unwrap();
    let place =
        std::path::PathBuf::from(folder::locate(&conn, &config, &clip).unwrap().path.unwrap());
    std::fs::create_dir_all(place.join("takes")).unwrap();
    sound(&place.join("takes/second.wav"), 7);

    let error = propose(
        &conn,
        "propose_work",
        json!({ "work": clip.id, "file": "gone.mp4" }),
    )
    .unwrap_err();
    let told = serde_json::to_string(&error.reason()).unwrap();
    assert!(told.contains("property.unknownFile"), "{told}");
    propose(
        &conn,
        "propose_work",
        json!({ "work": clip.id, "file": "second.wav" }),
    )
    .unwrap();
    let message = first_message(&conn, &clip.id);
    assert!(
        message.body.contains("none → takes/second.wav (0:07)"),
        "{}",
        message.body
    );
    keep(&conn, &message.id, Overrides::default()).unwrap();

    let now = work::get(&conn, &clip.id).unwrap().unwrap();
    assert_eq!(now.file.as_deref(), Some("takes/second.wav"));
    assert_eq!(scene::duration_of(&now), Some(7.0));
    assert_eq!(
        refused(
            &conn,
            "propose_work",
            json!({ "work": clip.id, "file": "second.wav" })
        ),
        "mcp.nothingToChange"
    );
}

/// A file gone between the proposal and the click is said, not recorded.
#[test]
fn a_finished_file_gone_since_is_refused() {
    let (conn, profile_id, _media, _root) = with_folders();
    let clip = fixtures::video(&conn, &profile_id, "Harbour lights - the clip");
    let config = profile::config_for(&conn, &profile_id).unwrap();
    let place =
        std::path::PathBuf::from(folder::locate(&conn, &config, &clip).unwrap().path.unwrap());
    std::fs::create_dir_all(place.join("takes")).unwrap();
    sound(&place.join("takes/second.wav"), 7);
    propose(
        &conn,
        "propose_work",
        json!({ "work": clip.id, "file": "second.wav" }),
    )
    .unwrap();
    std::fs::remove_file(place.join("takes/second.wav")).unwrap();

    let message = first_message(&conn, &clip.id);
    let error = keep(&conn, &message.id, Overrides::default()).unwrap_err();
    let told = serde_json::to_string(&error.reason()).unwrap();
    assert!(told.contains("property.fileGone"), "{told}");
    assert_eq!(work::get(&conn, &clip.id).unwrap().unwrap().file, None);
}

/// A short made with its stretches is rendered next: its folder is there for
/// the script, with the one its file is looked for in (v1.23). One made with
/// nothing to cut has none until it is opened, as any work.
#[test]
fn a_short_proposed_with_its_stretches_has_its_folder_made() {
    let (conn, profile_id, _media, _root) = with_folders();
    let clip = fixtures::video(&conn, &profile_id, "Harbour lights - the clip");
    let config = profile::config_for(&conn, &profile_id).unwrap();
    let folder_of = |said: Value| {
        let before: Vec<String> = made_from(&conn, &clip.id);
        propose(&conn, "propose_work", said).unwrap();
        let message: String = conn
            .query_row(
                "SELECT id FROM chat_message ORDER BY rowid DESC LIMIT 1",
                [],
                |row| row.get(0),
            )
            .unwrap();
        keep(&conn, &message, Overrides::default()).unwrap();
        let made = made_from(&conn, &clip.id)
            .into_iter()
            .find(|id| !before.contains(id))
            .unwrap();
        let made = work::get(&conn, &made).unwrap().unwrap();
        folder::of_work(&conn, &config, &made).unwrap()
    };
    let bare = folder_of(json!({
        "kind": "short", "title": "Bare", "from": { "work": clip.id }
    }));
    assert_ne!(bare.state, folder::FolderState::Found);
    let cut = folder_of(json!({
        "kind": "short", "title": "Cut", "from": { "work": clip.id },
        "cuts": [{ "starts_at": 1, "ends_at": 9 }]
    }));
    assert_eq!(cut.state, folder::FolderState::Found);
}

fn made_from(conn: &Connection, source: &str) -> Vec<String> {
    crate::link::derived(conn, source)
        .unwrap()
        .into_iter()
        .map(|link| link.work_id)
        .collect()
}
