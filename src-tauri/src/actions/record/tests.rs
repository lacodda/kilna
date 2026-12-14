use serde_json::json;

use super::*;
use crate::canon::{NewFact, fact};
use crate::minted::Minted;
use crate::work::{self, NewWork};
use crate::{fixtures, journal, operation};

const CLIENT: &str = "Claude Code";

fn fact_of(release: &Release, url: &str, out_on: Option<&str>) -> ReleaseFact {
    ReleaseFact {
        release_id: release.id.clone(),
        url: url.to_owned(),
        out_on: out_on.map(str::to_owned),
        door: None,
    }
}

fn get(conn: &Connection, id: &str) -> Release {
    release::get(conn, id).unwrap().unwrap()
}

/// The lines a call left in the history, by action.
fn lines(conn: &Connection, profile_id: &str, action: &str) -> Vec<journal::Entry> {
    journal::list(conn, profile_id)
        .unwrap()
        .into_iter()
        .filter(|entry| entry.action == action)
        .collect()
}

/// A video put up on its platform is out on its day, with its link, as a
/// person's mark makes it - its line in the history, its work restated - and
/// the call says who recorded it. One undo takes back the whole fact, the
/// link with it: a wrong link left behind would draw the next export's
/// numbers to the wrong release.
#[test]
fn a_release_out_on_its_platform_is_marked_out_and_one_undo_takes_it_back_whole() {
    let (conn, profile_id) = fixtures::workspace();
    let clip = fixtures::video(&conn, &profile_id, "Harbour lights");
    let booked = fixtures::release(&conn, &clip.id, "youtube", Some("2026-10-01"));
    let status_before = work::get(&conn, &clip.id).unwrap().unwrap().status;

    let recorded = releases(
        &conn,
        CLIENT,
        &[fact_of(&booked, "youtu.be/aaaaaaaaaaa", Some("2026-10-01"))],
    )
    .unwrap();

    assert!(recorded.refused.is_empty(), "{:?}", recorded.refused);
    assert_eq!(recorded.recorded.len(), 1);
    let one = &recorded.recorded[0];
    assert_eq!(one.done, Done::Out);
    assert_eq!(one.door, "youtube");
    assert_eq!(one.out_on.as_deref(), Some("2026-10-01"));
    assert_eq!(
        one.url, "https://youtu.be/aaaaaaaaaaa",
        "kept with its scheme"
    );
    let out = get(&conn, &booked.id);
    assert_eq!(out.status, release::RELEASED);
    assert_eq!(out.url.as_deref(), Some("https://youtu.be/aaaaaaaaaaa"));
    assert_ne!(
        work::get(&conn, &clip.id).unwrap().unwrap().status,
        status_before,
        "the work follows the fact"
    );
    assert_eq!(lines(&conn, &profile_id, "release.released").len(), 1);
    let said = lines(&conn, &profile_id, "release.recorded");
    assert_eq!(said.len(), 1);
    assert_eq!(said[0].params["client"], CLIENT);
    assert_eq!(said[0].params["out"], 1);
    assert_eq!(said[0].params["linked"], 0);

    let offer = crate::undo::last(&conn).unwrap().unwrap();
    assert_eq!(offer.also, 1, "the link and the mark are one gesture");
    crate::undo::undo(&conn, &offer.operation_id).unwrap();
    let back = get(&conn, &booked.id);
    assert_eq!(back.status, release::PLANNED);
    assert_eq!(back.url, None, "the recorded link goes back with the mark");
}

/// A video booked on its platform and not out yet keeps only its link: the
/// window marks it out when its moment comes (ADR 0099). Said again, nothing
/// changes, and nothing is logged or said in the history.
#[test]
fn a_booked_release_keeps_its_link_and_the_same_fact_twice_is_nothing() {
    let (conn, profile_id) = fixtures::workspace();
    let clip = fixtures::video(&conn, &profile_id, "Harbour lights");
    let booked = fixtures::release(&conn, &clip.id, "youtube", Some("2026-10-01"));
    let fact = fact_of(&booked, "https://www.youtube.com/watch?v=aaaaaaaaaaa", None);

    let first = releases(&conn, CLIENT, std::slice::from_ref(&fact)).unwrap();
    assert_eq!(first.recorded[0].done, Done::Linked);
    let kept = get(&conn, &booked.id);
    assert_eq!(kept.status, release::PLANNED);
    assert_eq!(
        kept.url.as_deref(),
        Some("https://www.youtube.com/watch?v=aaaaaaaaaaa")
    );

    let operations = operation::count(&conn).unwrap();
    let again = releases(&conn, CLIENT, &[fact]).unwrap();
    assert_eq!(again.recorded[0].done, Done::Unchanged);
    assert_eq!(operation::count(&conn).unwrap(), operations);
    assert_eq!(lines(&conn, &profile_id, "release.recorded").len(), 1);
}

/// A fact the space cannot take is passed over with its reason, and the
/// others are recorded in the same gesture: a link of a place the work does
/// not go out at, a day that is none, a release that is not there.
#[test]
fn a_fact_that_cannot_be_checked_is_refused_and_the_rest_is_recorded() {
    let (conn, profile_id) = fixtures::workspace();
    let clip = fixtures::video(&conn, &profile_id, "Harbour lights");
    let other = fixtures::video(&conn, &profile_id, "Lighthouse");
    let first = fixtures::release(&conn, &clip.id, "youtube", Some("2026-10-01"));
    let second = fixtures::release(&conn, &other.id, "youtube", Some("2026-10-02"));

    let recorded = releases(
        &conn,
        CLIENT,
        &[
            fact_of(
                &first,
                "https://open.spotify.com/track/1",
                Some("2026-10-01"),
            ),
            fact_of(&first, "https://youtu.be/", None),
            fact_of(&first, "https://youtu.be/aaaaaaaaaaa", Some("2026-13-01")),
            ReleaseFact {
                release_id: "no-such-release".into(),
                url: "https://youtu.be/aaaaaaaaaaa".into(),
                out_on: None,
                door: None,
            },
            fact_of(&second, "https://youtu.be/bbbbbbbbbbb", Some("2026-10-02")),
        ],
    )
    .unwrap();

    assert_eq!(recorded.recorded.len(), 1);
    assert_eq!(recorded.recorded[0].release, second.id);
    let reasons: Vec<&str> = recorded
        .refused
        .iter()
        .map(|one| one.reason.as_str())
        .collect();
    assert_eq!(reasons.len(), 4, "{reasons:?}");
    assert!(reasons[0].contains("open.spotify.com"), "{}", reasons[0]);
    assert!(
        reasons[1].contains("youtu.be/"),
        "the door alone: {}",
        reasons[1]
    );
    assert!(reasons[2].contains("2026-13-01"), "{}", reasons[2]);
    assert!(reasons[3].contains("no-such-release"), "{}", reasons[3]);
    assert_eq!(get(&conn, &first.id).status, release::PLANNED);
    assert_eq!(get(&conn, &first.id).url, None, "nothing of it was kept");
    assert_eq!(get(&conn, &second.id).status, release::RELEASED);
}

/// A link of another place the work goes out at says where it went, as the
/// window's mark reads a pasted link: the audio planned for the video
/// platform went out on a streaming service, and moves there as it is
/// marked. A place named outright is held to its own patterns.
#[test]
fn a_link_of_another_door_of_the_work_moves_the_release_there() {
    let (conn, profile_id) = fixtures::workspace();
    let audio = fixtures::work(&conn, &profile_id, "audio", "Tide (audio)");
    let planned = fixtures::release(&conn, &audio.id, "youtube", Some("2026-10-01"));

    let named = releases(
        &conn,
        CLIENT,
        &[ReleaseFact {
            door: Some("youtube".into()),
            ..fact_of(
                &planned,
                "https://open.spotify.com/track/1",
                Some("2026-10-01"),
            )
        }],
    )
    .unwrap();
    assert_eq!(named.refused.len(), 1, "the named door does not hold it");
    let unknown = releases(
        &conn,
        CLIENT,
        &[ReleaseFact {
            door: Some("premiere".into()),
            ..fact_of(&planned, "https://youtu.be/aaaaaaaaaaa", Some("2026-10-01"))
        }],
    )
    .unwrap();
    assert_eq!(unknown.refused.len(), 1, "an audio has no premiere");

    let read = releases(
        &conn,
        CLIENT,
        &[fact_of(
            &planned,
            "https://open.spotify.com/track/1",
            Some("2026-10-01"),
        )],
    )
    .unwrap();
    assert_eq!(read.recorded[0].done, Done::Out);
    assert_eq!(read.recorded[0].door, "streaming");
    let out = get(&conn, &planned.id);
    assert_eq!(out.kind, "streaming");
    assert_eq!(out.status, release::RELEASED);
}

/// What went out keeps the day it went out on; a link it is recorded with
/// anew is kept, and a place it did not go out at is refused.
#[test]
fn a_release_already_out_keeps_its_day_and_takes_its_new_link() {
    let (conn, profile_id) = fixtures::workspace();
    let audio = fixtures::work(&conn, &profile_id, "audio", "Tide (audio)");
    let planned = fixtures::release(&conn, &audio.id, "youtube", Some("2026-10-01"));
    crate::actions::release::mark_released(
        &conn,
        &planned.id,
        Some("https://youtu.be/aaaaaaaaaaa".into()),
        Some("2026-10-01".into()),
        None,
    )
    .unwrap();

    let recorded = releases(
        &conn,
        CLIENT,
        &[
            fact_of(&planned, "https://youtu.be/bbbbbbbbbbb", Some("2026-10-09")),
            fact_of(&planned, "https://youtu.be/bbbbbbbbbbb", Some("2026-10-09")),
            fact_of(&planned, "https://open.spotify.com/track/1", None),
        ],
    )
    .unwrap();
    let done: Vec<Done> = recorded.recorded.iter().map(|one| one.done).collect();
    assert_eq!(done, [Done::Linked, Done::Unchanged]);
    assert_eq!(recorded.recorded[0].out_on.as_deref(), Some("2026-10-01"));
    assert_eq!(recorded.refused.len(), 1, "{:?}", recorded.refused);
    let out = get(&conn, &planned.id);
    assert_eq!(out.url.as_deref(), Some("https://youtu.be/bbbbbbbbbbb"));
    assert_eq!(out.kind, "youtube");
    assert_eq!(
        out.released_at.as_deref().map(|at| &at[..10]),
        Some("2026-10-01")
    );
}

/// The parts of the mark a script outside kilna could not repeat (v0.183):
/// the song's premiere tail moves to the publication that now opens it, and
/// the bank's item the work names is used on the day it went out.
#[test]
fn a_recorded_mark_settles_the_premiere_and_uses_the_bank() {
    let (conn, profile_id) = fixtures::workspace();
    fixtures::with_audio_tails(&conn, &profile_id);
    let song = fixtures::song(&conn, &profile_id, "Tide - the song");
    let clip = fixtures::video(&conn, &profile_id, "Tide - the clip");
    let audio = fixtures::work(&conn, &profile_id, "audio", "Tide (audio)");
    for made in [&clip, &audio] {
        crate::link::create(
            &conn,
            &profile_id,
            crate::link::NewLink {
                work_id: made.id.clone(),
                source_id: song.id.clone(),
                role: None,
                source_version_id: None,
            },
        )
        .unwrap();
    }
    let track = fixtures::release(&conn, &audio.id, "youtube", Some("2026-12-30"));
    let video = fixtures::release(&conn, &clip.id, "youtube", Some("2027-01-06"));
    crate::actions::release::set_fields(
        &conn,
        &track.id,
        &std::collections::BTreeMap::from([("title".to_owned(), "Tide".to_owned())]),
    )
    .unwrap();
    let title = || get(&conn, &track.id).meta["title"].clone();
    assert_eq!(title(), "Tide (Song premiere 2026)");

    releases(
        &conn,
        CLIENT,
        &[fact_of(
            &video,
            "https://youtu.be/aaaaaaaaaaa",
            Some("2026-12-20"),
        )],
    )
    .unwrap();
    assert_eq!(
        title(),
        "Tide (audio)",
        "the clip went out first: it opens the song now"
    );

    let offer = crate::undo::last(&conn).unwrap().unwrap();
    crate::undo::undo(&conn, &offer.operation_id).unwrap();
    assert_eq!(title(), "Tide (Song premiere 2026)");
}

/// A channel's bank names its items by a field of the work: recorded out, the
/// work uses the item on the day it went out, in the same gesture.
#[test]
fn a_recorded_mark_uses_the_bank_item_its_work_names() {
    let conn = crate::db::open_in_memory().unwrap();
    crate::profile::seed(&conn, "track-channel").unwrap();
    let profile_id = crate::profile::active(&conn).unwrap().unwrap().id;
    let card = fixtures::card(&conn, &profile_id, "channel", "The channel").id;
    let mande = fact::create_minted(
        &conn,
        NewFact {
            note_id: card,
            section: "bank".into(),
            body: "Mande".into(),
            data: json!({ "cooldown_months": 6 })
                .as_object()
                .cloned()
                .unwrap(),
            ..NewFact::default()
        },
        Minted::fresh(),
    )
    .unwrap();
    let track = work::create(
        &conn,
        &profile_id,
        NewWork {
            kind: "track".into(),
            title: "Kora at dawn".into(),
            meta: json!({ "tradition": "mande" }).as_object().cloned(),
            ..NewWork::default()
        },
    )
    .unwrap();
    let booked = fixtures::release(&conn, &track.id, "youtube", Some("2026-10-05"));

    let recorded = releases(
        &conn,
        CLIENT,
        &[fact_of(
            &booked,
            "https://www.youtube.com/watch?v=aaaaaaaaaaa",
            Some("2026-10-05"),
        )],
    )
    .unwrap();
    assert!(recorded.refused.is_empty(), "{:?}", recorded.refused);
    let used = fact::get(&conn, &mande.id).unwrap().unwrap();
    assert_eq!(used.data["last_used_at"], json!("2026-10-05"));
    assert_eq!(used.data["used_in"][0]["work_id"], json!(track.id));

    let offer = crate::undo::last(&conn).unwrap().unwrap();
    crate::undo::undo(&conn, &offer.operation_id).unwrap();
    assert!(
        !fact::get(&conn, &mande.id)
            .unwrap()
            .unwrap()
            .data
            .contains_key("used_in"),
        "one undo takes back the use with the mark"
    );
}

/// The numbers of an export are kept on the releases they were matched to,
/// as one gesture, with a line naming who brought them.
#[test]
fn a_platforms_numbers_are_kept_with_a_line_naming_who_brought_them() {
    let (conn, profile_id) = fixtures::workspace();
    let clip = fixtures::video(&conn, &profile_id, "Harbour lights");
    let booked = fixtures::release(&conn, &clip.id, "youtube", Some("2026-10-01"));
    releases(
        &conn,
        CLIENT,
        &[fact_of(
            &booked,
            "https://youtu.be/aaaaaaaaaaa",
            Some("2026-10-01"),
        )],
    )
    .unwrap();
    let csv =
        "Content,Video title,Views\naaaaaaaaaaa,Harbour lights,120\nzzzzzzzzzzz,Elsewhere,5\n";
    let import = crate::analytics::read(&conn, &profile_id, csv).unwrap();

    assert_eq!(analytics(&conn, CLIENT, &import).unwrap(), 1);
    assert_eq!(get(&conn, &booked.id).meta["analytics"]["views"], 120.0);
    let said = lines(&conn, &profile_id, "release.numbersRecorded");
    assert_eq!(said.len(), 1);
    assert_eq!(said[0].params["client"], CLIENT);
    assert_eq!(said[0].params["count"], 1);
}
