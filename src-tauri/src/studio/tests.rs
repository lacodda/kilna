use super::*;
use crate::release::ReleasePatch;

const NOW: &str = "2027-01-15T12:00:00.000Z";
const TODAY: &str = "2027-01-15";

/// A video's release booked for a day, with the link the platform gave back.
fn booked(
    conn: &Connection,
    profile_id: &str,
    title: &str,
    day: &str,
    clock: Option<(&str, &str)>,
    url: Option<&str>,
) -> Release {
    let work = crate::fixtures::video(conn, profile_id, title);
    let made = crate::fixtures::release(conn, &work.id, "youtube", Some(day));
    crate::actions::release::update(
        conn,
        &made.id,
        ReleasePatch {
            url: Some(url.map(str::to_owned)),
            scheduled_time: clock.map(|(time, _)| Some(time.to_owned())),
            time_zone: clock.map(|(_, zone)| Some(zone.to_owned())),
            ..ReleasePatch::default()
        },
    )
    .unwrap()
}

fn titles(conn: &Connection, releases: &[Release]) -> Vec<String> {
    releases
        .iter()
        .map(|one| crate::journal::work_title(conn, &one.work_id).unwrap())
        .collect()
}

#[test]
fn a_zones_offset_follows_summer_time() {
    // New York: -05:00 in January, -04:00 in July.
    assert_eq!(
        offset_at("America/New_York", "2027-01-15", "18:00").as_deref(),
        Some("-05:00")
    );
    assert_eq!(
        offset_at("America/New_York", "2027-07-15", "18:00").as_deref(),
        Some("-04:00")
    );
    assert_eq!(offset_at("Nowhere/At_All", "2027-07-15", "18:00"), None);
}

#[test]
fn a_link_is_held_against_the_place_it_was_put_out_at() {
    let links = ["video.example/watch".to_owned(), "vid.example".to_owned()];
    assert!(is_link_at("https://www.video.example/watch?v=a1", &links));
    assert!(is_link_at("https://m.video.example/watch/a1", &links));
    assert!(is_link_at("vid.example/a1?t=3", &links));
    assert!(
        !is_link_at("https://vid.example/", &links),
        "the door alone"
    );
    assert!(!is_link_at("https://video.example/@channel", &links));
    assert!(!is_link_at("https://notvid.example/a1", &links));
    assert!(!is_link_at("ftp://vid.example/a1", &links));
    // A place that names no address takes any, and a sentence is none.
    assert!(is_link_at("https://anywhere.example/post", &[]));
    assert!(!is_link_at("not a link", &[]));
}

#[test]
fn a_place_is_known_by_every_form_its_platform_gives() {
    let (conn, profile_id) = crate::fixtures::workspace();
    let config = crate::profile::config_for(&conn, &profile_id).unwrap();
    let doors = config.all_release_kinds();
    let links = |key: &str| config.place_links(doors.iter().find(|door| door.key == key).unwrap());
    // A short is handed back as `youtu.be/…` as readily as by its own form.
    assert!(is_link_at("https://youtu.be/aaaaaaaaaaa", &links("short")));
    // A streaming service is another place altogether.
    assert!(!is_link_at(
        "https://youtu.be/aaaaaaaaaaa",
        &links("streaming")
    ));
    assert!(is_link_at(
        "https://open.spotify.com/track/1",
        &links("streaming")
    ));
}

#[test]
fn a_work_with_nothing_to_put_out_is_said_and_skipped() {
    let (conn, profile_id) = crate::fixtures::workspace();
    let song = crate::fixtures::song(&conn, &profile_id, "Dawn");
    let pack = pack(&conn, std::slice::from_ref(&song.id), TODAY).unwrap();
    assert!(pack.items.is_empty());
    assert_eq!(pack.skipped.len(), 1);
    assert_eq!(pack.skipped[0].reason, "noRelease");
}

/// One batch holds releases of several doors, and each is handed what its
/// own place takes: the video here, the track there.
#[test]
fn each_release_is_handed_what_its_place_takes() {
    let (conn, profile_id) = crate::fixtures::workspace();
    let clip = crate::fixtures::video(&conn, &profile_id, "Dawn (video)");
    crate::fixtures::release(&conn, &clip.id, "youtube", Some("2027-02-02"));
    let audio = crate::fixtures::work(&conn, &profile_id, "audio", "Dawn (audio)");
    crate::fixtures::release(&conn, &audio.id, "streaming", Some("2027-02-01"));
    let ids = [clip.id.clone(), audio.id.clone()];

    let empty = pack(&conn, &ids, TODAY).unwrap();
    let reasons: Vec<&str> = empty
        .skipped
        .iter()
        .map(|one| one.reason.as_str())
        .collect();
    assert_eq!(reasons, ["noVideo", "noAudio"]);

    let attach = |work_id: &str, path: &str| {
        conn.execute(
            "INSERT INTO asset (id, profile_id, work_id, kind, path, created_at)
             VALUES (?1, ?2, ?3, 'attachment', ?4, ?5)",
            rusqlite::params![
                uuid::Uuid::new_v4().to_string(),
                profile_id,
                work_id,
                path,
                crate::time::now()
            ],
        )
        .unwrap();
    };
    attach(&clip.id, "C:/nowhere/dawn.mp4");
    attach(&audio.id, "C:/nowhere/dawn-visual.mp4");
    attach(&audio.id, "C:/nowhere/dawn.wav");

    let full = pack(&conn, &ids, TODAY).unwrap();
    assert!(full.skipped.is_empty(), "{:?}", full.skipped);
    let handed: Vec<_> = full
        .items
        .iter()
        .map(|one| (one.work_title.as_str(), one.takes, one.file.as_deref()))
        .collect();
    assert_eq!(
        handed,
        [
            (
                "Dawn (audio)",
                Some(DoorFile::Audio),
                Some("C:/nowhere/dawn.wav")
            ),
            (
                "Dawn (video)",
                Some(DoorFile::Video),
                Some("C:/nowhere/dawn.mp4")
            ),
        ]
    );
}

#[test]
fn what_waits_on_its_platform_is_due_once_its_moment_is_past() {
    let (conn, profile_id) = crate::fixtures::workspace();
    let link = Some("https://youtu.be/aaaaaaaaaaa");
    // 07:00 in New York is noon in UTC: this minute.
    let york = |time| Some((time, "America/New_York"));
    booked(
        &conn,
        &profile_id,
        "This minute",
        TODAY,
        york("07:00"),
        link,
    );
    booked(&conn, &profile_id, "Tonight", TODAY, york("18:00"), link);
    booked(&conn, &profile_id, "Last week", "2027-01-08", None, link);
    booked(&conn, &profile_id, "Next week", "2027-01-22", None, link);
    booked(&conn, &profile_id, "No link", "2027-01-08", None, None);
    booked(
        &conn,
        &profile_id,
        "A draft's link",
        "2027-01-08",
        None,
        Some("https://drafts.example/1"),
    );

    let found = due(&conn, &profile_id, NOW, TODAY).unwrap();
    assert_eq!(titles(&conn, &found), ["Last week", "This minute"]);
}

#[test]
fn a_release_is_marked_out_by_itself_once_and_only_once() {
    let (conn, profile_id) = crate::fixtures::workspace();
    let made = booked(
        &conn,
        &profile_id,
        "Dawn",
        "2027-01-14",
        None,
        Some("https://youtu.be/aaaaaaaaaaa"),
    );

    let marked = crate::actions::release::mark_due(&conn, NOW, TODAY).unwrap();
    assert_eq!(titles(&conn, &marked), ["Dawn"]);
    assert_eq!(marked[0].status, release::RELEASED);
    assert_eq!(
        marked[0].released_at.as_deref().and_then(|at| at.get(..10)),
        Some("2027-01-14"),
        "on the day it was booked for, not the day of the sweep"
    );
    assert_eq!(marked[0].url, made.url);
    assert!(
        crate::actions::release::mark_due(&conn, NOW, TODAY)
            .unwrap()
            .is_empty()
    );

    // Taken back, it is the person's word: the sweep does not argue.
    let offer = crate::undo::last(&conn).unwrap().expect("one undo");
    crate::undo::undo(&conn, &offer.operation_id).unwrap();
    let back = release::get(&conn, &made.id).unwrap().unwrap();
    assert_eq!(back.status, release::PLANNED);
    assert_eq!(back.url, made.url);
    assert!(
        crate::actions::release::mark_due(&conn, NOW, TODAY)
            .unwrap()
            .is_empty()
    );
}
