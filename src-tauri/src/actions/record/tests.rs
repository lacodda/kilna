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
        url: Some(url.to_owned()),
        out_on: out_on.map(str::to_owned),
        ..ReleaseFact::default()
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
                url: Some("https://youtu.be/aaaaaaaaaaa".into()),
                ..ReleaseFact::default()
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

/// What went out takes the link and the day it is recorded with anew (v0.250):
/// the day a platform names is the day, whatever the mark guessed. A place it
/// did not go out at is refused.
#[test]
fn a_release_already_out_takes_its_new_link_and_the_day_it_truly_went_out() {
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
            fact_of(&planned, "https://youtu.be/bbbbbbbbbbb", None),
            fact_of(&planned, "https://youtu.be/ccccccccccc", Some("2026-09-29")),
            fact_of(&planned, "https://youtu.be/ccccccccccc", Some("2026-09-29")),
            fact_of(&planned, "https://open.spotify.com/track/1", None),
        ],
    )
    .unwrap();
    let done: Vec<Done> = recorded.recorded.iter().map(|one| one.done).collect();
    assert_eq!(done, [Done::Linked, Done::Redated, Done::Unchanged]);
    assert_eq!(recorded.recorded[0].out_on.as_deref(), Some("2026-10-01"));
    assert_eq!(recorded.recorded[1].out_on.as_deref(), Some("2026-09-29"));
    assert_eq!(recorded.refused.len(), 1, "{:?}", recorded.refused);
    let out = get(&conn, &planned.id);
    assert_eq!(out.url.as_deref(), Some("https://youtu.be/ccccccccccc"));
    assert_eq!(out.kind, "youtube");
    assert_eq!(out.out_day(), Some("2026-09-29"));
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

    // The day it truly went out takes the item's use along (v0.250), and an
    // undo of the correction puts the use back where it was.
    let right = releases(
        &conn,
        CLIENT,
        &[ReleaseFact {
            url: None,
            ..fact_of(&booked, "", Some("2026-10-03"))
        }],
    )
    .unwrap();
    assert_eq!(right.recorded[0].done, Done::Redated);
    let moved = fact::get(&conn, &mande.id).unwrap().unwrap();
    assert_eq!(moved.data["last_used_at"], json!("2026-10-03"));
    assert_eq!(moved.data["used_in"].as_array().unwrap().len(), 1);
    let offer = crate::undo::last(&conn).unwrap().unwrap();
    crate::undo::undo(&conn, &offer.operation_id).unwrap();
    assert_eq!(
        fact::get(&conn, &mande.id).unwrap().unwrap().data["last_used_at"],
        json!("2026-10-05")
    );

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

/// What `said` makes of a release that is out: its state, and its day.
fn openness_of(state: &str, since: Option<&str>, seen: &str) -> Openness {
    Openness {
        closed: Closed::read(state).unwrap(),
        since: since.map(str::to_owned),
        seen: seen.to_owned(),
        reason: None,
    }
}

/// A video that went out and was closed since is still out, on its day: who
/// can see it is kept beside that, with the day and the reason (v0.249). The
/// link need not be said again, and one undo opens it again here.
#[test]
fn a_release_closed_since_stays_out_and_says_since_when() {
    let (conn, profile_id) = fixtures::workspace();
    let clip = fixtures::video(&conn, &profile_id, "Harbour lights");
    let booked = fixtures::release(&conn, &clip.id, "youtube", Some("2026-10-01"));
    releases(
        &conn,
        CLIENT,
        &[fact_of(&booked, "youtu.be/aaaaaaaaaaa", Some("2026-10-01"))],
    )
    .unwrap();
    let status = work::get(&conn, &clip.id).unwrap().unwrap().status;

    let said = ReleaseFact {
        release_id: booked.id.clone(),
        openness: Some(Openness {
            reason: Some("  Mixed anew. ".into()),
            ..openness_of("private", Some("2026-10-20"), "2026-10-25")
        }),
        ..ReleaseFact::default()
    };
    let recorded = releases(&conn, CLIENT, std::slice::from_ref(&said)).unwrap();

    assert_eq!(recorded.recorded[0].done, Done::Availability);
    let closed = get(&conn, &booked.id);
    assert_eq!(closed.status, release::RELEASED);
    assert_eq!(
        closed.released_at.as_deref(),
        Some("2026-10-01T12:00:00.000Z")
    );
    assert_eq!(closed.url.as_deref(), Some("https://youtu.be/aaaaaaaaaaa"));
    assert_eq!(
        closed.availability,
        Some(Availability {
            state: Closed::Private,
            since: "2026-10-20".into(),
            reason: Some("Mixed anew.".into()),
        })
    );
    assert_eq!(
        work::get(&conn, &clip.id).unwrap().unwrap().status,
        status,
        "the work is as out as it was"
    );
    assert_eq!(lines(&conn, &profile_id, "release.closed").len(), 1);

    let offer = crate::undo::last(&conn).unwrap().unwrap();
    crate::undo::undo(&conn, &offer.operation_id).unwrap();
    assert_eq!(get(&conn, &booked.id).availability, None);
}

/// What a platform is read to say is kept where it differs from what is
/// known, and only there: the same state keeps the day and the reason a
/// person gave it, and an open one is nothing to keep.
#[test]
fn a_platform_read_again_changes_only_what_changed() {
    let (conn, profile_id) = fixtures::workspace();
    let out = |title: &str, link: &str| {
        let clip = fixtures::video(&conn, &profile_id, title);
        let made = fixtures::release(&conn, &clip.id, "youtube", Some("2026-10-01"));
        releases(&conn, CLIENT, &[fact_of(&made, link, Some("2026-10-01"))]).unwrap();
        made.id
    };
    let dawn = out("Dawn", "youtu.be/aaaaaaaaaaa");
    let dusk = out("Dusk", "youtu.be/bbbbbbbbbbb");
    let kept = Availability {
        state: Closed::Unlisted,
        since: "2026-10-05".into(),
        reason: Some("For the press.".into()),
    };
    crate::actions::release::set_availability(&conn, &dawn, Some(kept.clone())).unwrap();
    let operations = operation::count(&conn).unwrap();

    let same = [
        (dawn.clone(), openness_of("unlisted", None, "2026-11-01")),
        (dusk.clone(), openness_of("open", None, "2026-11-01")),
    ];
    assert!(openness(&conn, &same).unwrap().is_empty());
    assert_eq!(operation::count(&conn).unwrap(), operations);
    assert_eq!(get(&conn, &dawn).availability, Some(kept));

    let changed = openness(
        &conn,
        &[
            (dawn.clone(), openness_of("public", None, "2026-11-02")),
            (dusk.clone(), openness_of("deleted", None, "2026-11-02")),
            ("gone".into(), openness_of("private", None, "2026-11-02")),
        ],
    )
    .unwrap();

    assert_eq!(changed.len(), 2);
    assert_eq!(
        (changed[0].was, changed[0].now.as_ref()),
        (Some(Closed::Unlisted), None)
    );
    assert_eq!(get(&conn, &dawn).availability, None);
    let down = get(&conn, &dusk);
    assert!(down.is_gone());
    assert_eq!(down.availability.unwrap().since, "2026-11-02");
}

/// A release that has not gone out is planned, not closed: a video booked
/// private on its platform until its day says nothing of who can see it.
#[test]
fn one_not_out_yet_cannot_be_closed() {
    let (conn, profile_id) = fixtures::workspace();
    let clip = fixtures::video(&conn, &profile_id, "Harbour lights");
    let booked = fixtures::release(&conn, &clip.id, "youtube", Some("2026-10-01"));

    let recorded = releases(
        &conn,
        CLIENT,
        &[ReleaseFact {
            release_id: booked.id.clone(),
            openness: Some(openness_of("private", None, "2026-09-20")),
            ..ReleaseFact::default()
        }],
    )
    .unwrap();

    assert!(recorded.recorded.is_empty());
    assert_eq!(recorded.refused.len(), 1);
    assert_eq!(get(&conn, &booked.id).availability, None);
}

/// Taken back from being out, a release is neither closed nor open; put
/// back out by the undo, it is as closed as it was.
#[test]
fn a_mark_taken_back_takes_the_closing_with_it_and_the_undo_brings_both() {
    let (conn, profile_id) = fixtures::workspace();
    let clip = fixtures::video(&conn, &profile_id, "Harbour lights");
    let made = fixtures::release(&conn, &clip.id, "youtube", Some("2026-10-01"));
    releases(
        &conn,
        CLIENT,
        &[fact_of(&made, "youtu.be/aaaaaaaaaaa", Some("2026-10-01"))],
    )
    .unwrap();
    let closed = Availability {
        state: Closed::Private,
        since: "2026-10-05".into(),
        reason: None,
    };
    crate::actions::release::set_availability(&conn, &made.id, Some(closed.clone())).unwrap();

    crate::actions::release::unmark_released(&conn, &made.id).unwrap();
    assert_eq!(get(&conn, &made.id).availability, None);

    let offer = crate::undo::last(&conn).unwrap().unwrap();
    crate::undo::undo(&conn, &offer.operation_id).unwrap();
    let back = get(&conn, &made.id);
    assert_eq!(back.status, release::RELEASED);
    assert_eq!(back.availability, Some(closed));
}
