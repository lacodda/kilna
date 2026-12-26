//! What tests start from: a workspace with the shipped profile, and the rows
//! most of them need first.
//!
//! Every module used to carry its own `workspace()` and `a_work()` - thirty-five
//! copies of the same six lines, drifting one field at a time. They live here
//! now, compiled into the library rather than behind `cfg(test)` so the
//! integration tests under `tests/` can reach them too. Nothing in the
//! application calls this module.
//!
//! The rows are written through the domain, not through the actions: a fixture
//! is the ground a test stands on, not a gesture the test is about, and it
//! leaves the operations log empty for the test to read.

use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde_json::Value;

use crate::release::{self, NewRelease, Release};
use crate::score::{self, NewScore, Score};
use crate::work::version::{self, NewVersion, Version};
use crate::work::{self, NewWork, Work};
use crate::{db, profile};

/// An empty workspace in memory, with the shipped profile active, and that
/// profile's id.
pub fn workspace() -> (Connection, String) {
    workspace_of(profile::DEFAULT_KIND)
}

/// [`workspace`] of another craft kilna ships.
pub fn workspace_of(kind: &str) -> (Connection, String) {
    let conn = db::open_in_memory().expect("an in-memory workspace opens");
    profile::seed(&conn, kind).expect("the shipped profiles seed");
    let profile_id = profile::active(&conn)
        .expect("the active profile reads")
        .expect("seeding activates a profile")
        .id;
    (conn, profile_id)
}

/// A second profile in the same database, of `kind`, not active - what a
/// workspace from before spaces held beside its own (ADR 0077), for a test
/// of what one profile must not reach in another.
pub fn another_profile(conn: &Connection, kind: &str) -> profile::Profile {
    let shipped = profile::builtin()
        .expect("the shipped profiles read")
        .into_iter()
        .find(|shipped| shipped.key == kind)
        .expect("kilna ships that kind");
    let id = format!("profile-{kind}");
    conn.execute(
        "INSERT INTO profile (id, key, name, description, config, is_active, is_builtin, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, 0, 1, '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
        rusqlite::params![
            id,
            shipped.key,
            shipped.name,
            shipped.description,
            serde_json::to_string(&shipped.config).expect("the profile serialises"),
        ],
    )
    .expect("the second profile is written");
    profile::list(conn)
        .expect("the profiles read")
        .into_iter()
        .find(|one| one.id == id)
        .expect("the second profile reads back")
}

/// [`workspace`] and a directory for the files a test attaches.
pub fn workspace_with_media() -> (Connection, String, tempfile::TempDir) {
    let (conn, profile_id) = workspace();
    let media = tempfile::tempdir().expect("a temporary directory");
    (conn, profile_id, media)
}

/// Keep the names files come with in the space's works' folders, as a
/// test that finds a file by its name needs: the line's own way names them
/// by a template since v0.191.
pub fn keep_names(conn: &Connection, profile_id: &str) {
    let mut config = crate::profile::config_for(conn, profile_id).unwrap();
    let mut files = config.files();
    files.naming.by_template = false;
    config.files = Some(files);
    crate::profile::update_config(conn, profile_id, &config).unwrap();
}

/// A workspace on disk, with the shipped profile active - for a gesture that
/// finds its files beside the database, as the window's workspace has them.
pub fn workspace_on_disk() -> (Connection, String, tempfile::TempDir) {
    let dir = tempfile::tempdir().expect("a temporary directory");
    let conn = workspace_file(&dir.path().join("kilna.db"));
    profile::seed(&conn, profile::DEFAULT_KIND).expect("the shipped profiles seed");
    let profile_id = profile::active(&conn)
        .expect("the active profile reads")
        .expect("seeding activates a profile")
        .id;
    (conn, profile_id, dir)
}

/// A new workspace file at `path`, opened: what [`db::open`] makes of a path
/// with nothing there, without migrating it again (see
/// [`db::write_migrated`]). Not seeded.
pub fn workspace_file(path: &Path) -> Connection {
    db::write_migrated(path).expect("the migrated schema is written");
    db::open(path).expect("a workspace on disk opens")
}

/// A work of `kind` titled `title`.
pub fn work(conn: &Connection, profile_id: &str, kind: &str, title: &str) -> Work {
    work::create(
        conn,
        profile_id,
        NewWork {
            kind: kind.into(),
            title: title.into(),
            ..NewWork::default()
        },
    )
    .expect("the work is created")
}

/// A song titled `title`: the kind most tests are about.
pub fn song(conn: &Connection, profile_id: &str, title: &str) -> Work {
    work(conn, profile_id, "song", title)
}

/// A video titled `title`: a kind with a storyboard.
pub fn video(conn: &Connection, profile_id: &str, title: &str) -> Work {
    work(conn, profile_id, "video", title)
}

/// An audio track titled `title`, made from a song whose clip already went
/// out: it follows the clip, so its title keeps the plain tail of its door
/// rather than a premiere's (ADR 0067).
pub fn audio_after_its_clip(conn: &Connection, profile_id: &str, title: &str) -> Work {
    let song = song(conn, profile_id, &format!("{title} - the song"));
    let clip = video(conn, profile_id, &format!("{title} - the clip"));
    let audio = work(conn, profile_id, "audio", title);
    for made in [&clip, &audio] {
        crate::link::create(
            conn,
            profile_id,
            crate::link::NewLink {
                work_id: made.id.clone(),
                source_id: song.id.clone(),
                role: None,
                source_version_id: None,
            },
        )
        .expect("the link is made");
    }
    let out = release(conn, &clip.id, "youtube", Some("2026-01-07"));
    release::mark_released(conn, &out.id, None, Some("2026-01-07".into()))
        .expect("the clip went out");
    audio
}

/// A version of a work in `role`, holding `body`.
pub fn version(conn: &Connection, work_id: &str, role: &str, body: &str) -> Version {
    version::create(
        conn,
        work_id,
        NewVersion {
            role: role.into(),
            body: body.into(),
            ..NewVersion::default()
        },
    )
    .expect("the version is created")
}

/// A score of a work: `axes` is an object of axis key to value.
pub fn score(conn: &Connection, work_id: &str, axes: Value) -> Score {
    score::create(
        conn,
        work_id,
        NewScore {
            axes: axes.as_object().cloned().expect("axes are an object"),
            version_id: None,
            note: None,
            rater: None,
        },
    )
    .expect("the score is created")
}

/// A release of a work, planned for `date` or queued without one.
pub fn release(conn: &Connection, work_id: &str, kind: &str, date: Option<&str>) -> Release {
    release::create(
        conn,
        NewRelease {
            work_id: work_id.into(),
            kind: kind.into(),
            scheduled_at: date.map(str::to_owned),
            meta: None,
            scheduled_time: None,
            time_zone: None,
        },
    )
    .expect("the release is created")
}

/// A cover chosen for a work: the row alone, pointing at a file that is not
/// there - what readiness reads is that a cover is chosen, not its pixels.
pub fn cover(conn: &Connection, profile_id: &str, work_id: &str) {
    conn.execute(
        "INSERT INTO asset (id, profile_id, work_id, kind, path, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        rusqlite::params![
            uuid::Uuid::new_v4().to_string(),
            profile_id,
            work_id,
            crate::asset::COVER,
            "media/cover.png",
            crate::time::now(),
        ],
    )
    .expect("the cover is recorded");
}

/// A file with a few bytes in it, to attach.
pub fn file(dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, b"not really a picture").expect("the file is written");
    path
}

/// An ISO media box: its size, its type and its body.
fn iso_box(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut out = u32::try_from(body.len() + 8)
        .expect("a test box is small")
        .to_be_bytes()
        .to_vec();
    out.extend_from_slice(kind);
    out.extend_from_slice(body);
    out
}

/// The bytes of an `.mp4` whose tracks have these handlers - `vide` a
/// picture, `soun` sound - its movie box after the media, as a recorder
/// writes it. Nothing plays; only its index is real.
pub fn mp4_with(handlers: &[&[u8; 4]]) -> Vec<u8> {
    let track = |handler: &[u8; 4]| {
        let mut hdlr = vec![0u8; 8];
        hdlr.extend_from_slice(handler);
        hdlr.extend_from_slice(&[0u8; 13]);
        let mdia = iso_box(
            b"mdia",
            &[iso_box(b"mdhd", &[0u8; 24]), iso_box(b"hdlr", &hdlr)].concat(),
        );
        iso_box(b"trak", &[iso_box(b"tkhd", &[0u8; 84]), mdia].concat())
    };
    let movie: Vec<u8> = std::iter::once(iso_box(b"mvhd", &[0u8; 100]))
        .chain(handlers.iter().map(|handler| track(handler)))
        .flatten()
        .collect();
    [
        iso_box(b"ftyp", b"isom\0\0\x02\0isomiso2mp41"),
        iso_box(b"mdat", &[0xAB; 4000]),
        iso_box(b"moov", &movie),
    ]
    .concat()
}

/// An `.mp4` of sound alone: a track in a video's box.
pub fn sound_mp4() -> Vec<u8> {
    mp4_with(&[b"soun"])
}

/// A card of the canon: a note of `kind`, which the shipped profile names
/// with sections, called `title`.
pub fn card(conn: &Connection, profile_id: &str, kind: &str, title: &str) -> crate::note::Note {
    crate::note::create(
        conn,
        profile_id,
        crate::note::NewNote {
            kind: Some(kind.into()),
            title: Some(title.into()),
            ..crate::note::NewNote::default()
        },
    )
    .expect("the card is created")
}

/// A fact of a card, in `section`, saying `body`, in the public layer.
pub fn fact(conn: &Connection, note_id: &str, section: &str, body: &str) -> crate::canon::Fact {
    crate::canon::fact::create_minted(
        conn,
        crate::canon::NewFact {
            note_id: note_id.into(),
            section: section.into(),
            body: body.into(),
            ..crate::canon::NewFact::default()
        },
        crate::minted::Minted::fresh(),
    )
    .expect("the fact is written")
}

/// The tails Studio shipped until v0.128 on the audio's YouTube titles - " (audio)"
/// on the title and the titles for later, and the premiere's " (Song premiere
/// {year})" on the title - written into a space's profile: the box names no
/// tail of its own since, and the tests of how a tail is kept give one here.
pub fn with_audio_tails(conn: &Connection, profile_id: &str) {
    let mut config = crate::profile::config_for(conn, profile_id).unwrap();
    let audio = config
        .work_kinds
        .iter_mut()
        .find(|kind| kind.key == "audio")
        .expect("Studio has an audio kind");
    for door in audio
        .release_kinds
        .iter_mut()
        .filter(|door| door.key == "youtube")
    {
        for field in &mut door.fields {
            if field.key == "title" || field.key.starts_with("alt_title") {
                field.suffix = Some(" (audio)".into());
            }
            if field.key == "title" {
                field.premiere = Some(crate::profile::config::Label::PerLocale(
                    [
                        ("en".to_owned(), " (Song premiere {year})".to_owned()),
                        ("ru".to_owned(), " (Премьера песни {year})".to_owned()),
                    ]
                    .into_iter()
                    .collect(),
                ));
            }
        }
    }
    crate::profile::update_config(conn, profile_id, &config).unwrap();
}

/// A publication of the work titled `song`, of the work kind and release kind
/// of `door`, gone out and read at `views` (v0.180): what "What worked" holds
/// against the usual of its door.
pub fn watched(conn: &Connection, profile_id: &str, song: &str, door: (&str, &str), views: f64) {
    let (kind, release_kind) = door;
    let title = format!("{song} {kind} {release_kind}");
    let made_from = work(conn, profile_id, kind, &title);
    let source = conn
        .query_row("SELECT id FROM work WHERE title = ?1", [song], |row| {
            row.get::<_, String>(0)
        })
        .expect("the song is there");
    crate::link::create(
        conn,
        profile_id,
        crate::link::NewLink {
            work_id: made_from.id.clone(),
            source_id: source,
            role: None,
            source_version_id: None,
        },
    )
    .expect("the link is written");
    let made = self::release(conn, &made_from.id, release_kind, None);
    let numbers = std::collections::BTreeMap::from([("views".to_owned(), views)]);
    release::update(
        conn,
        &made.id,
        release::ReleasePatch {
            meta: Some(crate::analytics::with_numbers(
                &made.meta,
                &numbers,
                "2026-11-19T10:00:00.000Z",
                crate::analytics::FROM_EXPORT,
            )),
            ..Default::default()
        },
    )
    .expect("the numbers are written");
}
