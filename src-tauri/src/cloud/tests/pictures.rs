//! Which files the cloud is asked for a picture of, and what is kept of its
//! answer (v0.221).

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use rusqlite::Connection;

use super::super::{Placed, key_of, local_of, pictures, record};
use crate::fixtures;

const AT: &str = "2030-01-01T00:00:00.000Z";
const LATER: &str = "2030-01-02T00:00:00.000Z";

struct Space {
    conn: Connection,
    profile_id: String,
    root: PathBuf,
    _space: tempfile::TempDir,
    _root: tempfile::TempDir,
}

fn space() -> Space {
    let (conn, profile_id, dir) = fixtures::workspace_on_disk();
    let root = tempfile::tempdir().unwrap();
    Space {
        conn,
        profile_id,
        root: root.path().to_path_buf(),
        _space: dir,
        _root: root,
    }
}

impl Space {
    /// The cloud holds `written` at `size`; the disk has it too when `here`.
    fn there(&self, written: &str, size: u64, here: bool) {
        if here {
            let path = local_of(&self.root, written);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, vec![0u8; usize::try_from(size).unwrap()]).unwrap();
        }
        record::found(
            &self.conn,
            &self.profile_id,
            &Placed {
                key: key_of(written),
                written: written.into(),
                remote: format!("/Channels/Dawn Chorus/{written}"),
            },
            size,
            here,
            AT,
        )
        .unwrap();
    }

    fn wanted(&self) -> Vec<String> {
        pictures::wanted(&self.conn, &self.profile_id, &self.root).unwrap()
    }

    fn known(&self, written: &str) -> record::CloudFile {
        record::get(&self.conn, &self.profile_id, &key_of(written))
            .unwrap()
            .unwrap()
    }
}

#[test]
fn only_a_picture_or_a_video_only_the_cloud_holds_is_asked_about() {
    let space = space();
    space.there("v1/video/hd/take.mp4", 10, false);
    space.there("v1/scenes/raven.png", 10, false);
    space.there("mix/take.wav", 10, false);
    space.there("notes.md", 10, false);
    space.there("v1/scenes/here.png", 4, true);
    space.there("v1/scenes/drawn.png", 10, false);
    record::freed(
        &space.conn,
        &space.profile_id,
        &key_of("v1/scenes/drawn.png"),
        Some("cloud/drawn.jpg"),
    )
    .unwrap();
    space.there("v1/scenes/asked.jpg", 10, false);
    pictures::answered(
        &space.conn,
        &space.profile_id,
        &key_of("v1/scenes/asked.jpg"),
        false,
        AT,
    )
    .unwrap();

    assert_eq!(
        space.wanted(),
        vec![
            key_of("v1/scenes/raven.png"),
            key_of("v1/video/hd/take.mp4")
        ]
    );
    assert!(
        pictures::still_wanted(
            &space.conn,
            &space.profile_id,
            &space.root,
            &key_of("v1/scenes/raven.png")
        )
        .unwrap()
        .is_some()
    );
    assert!(
        pictures::still_wanted(
            &space.conn,
            &space.profile_id,
            &space.root,
            &key_of("mix/take.wav")
        )
        .unwrap()
        .is_none()
    );
}

#[test]
fn an_answer_is_kept_and_the_cloud_is_not_asked_again() {
    let space = space();
    space.there("v1/scenes/raven.png", 10, false);
    space.there("v1/scenes/blank.png", 10, false);
    let raven = key_of("v1/scenes/raven.png");

    pictures::answered(&space.conn, &space.profile_id, &raven, true, AT).unwrap();
    pictures::answered(
        &space.conn,
        &space.profile_id,
        &key_of("v1/scenes/blank.png"),
        false,
        AT,
    )
    .unwrap();

    let pictured = space.known("v1/scenes/raven.png");
    assert_eq!(
        pictured.preview,
        Some(super::super::marks::preview_name(&raven))
    );
    assert_eq!(pictured.pictured_at.as_deref(), Some(AT));
    let blank = space.known("v1/scenes/blank.png");
    assert_eq!(blank.preview, None);
    assert_eq!(blank.pictured_at.as_deref(), Some(AT));
    assert!(space.wanted().is_empty());
}

/// A file of another size in the cloud is another file: the picture of the
/// one before is let go, and the cloud is asked about the new one.
#[test]
fn a_file_changed_in_the_cloud_is_asked_about_again() {
    let space = space();
    space.there("v1/scenes/raven.png", 10, false);
    space.there("v1/scenes/blank.png", 10, false);
    let raven = key_of("v1/scenes/raven.png");
    pictures::answered(&space.conn, &space.profile_id, &raven, true, AT).unwrap();
    pictures::answered(
        &space.conn,
        &space.profile_id,
        &key_of("v1/scenes/blank.png"),
        false,
        AT,
    )
    .unwrap();

    // Read again at the same size: the same file, its answer kept.
    space.there("v1/scenes/raven.png", 10, false);
    space.there("v1/scenes/blank.png", 10, false);
    assert!(space.wanted().is_empty());

    space.there("v1/scenes/raven.png", 12, false);
    space.there("v1/scenes/blank.png", 12, false);
    let raven_now = space.known("v1/scenes/raven.png");
    assert_eq!(raven_now.preview, None);
    assert_eq!(raven_now.pictured_at, None);
    assert_eq!(space.wanted(), vec![key_of("v1/scenes/blank.png"), raven]);
    pictures::answered(
        &space.conn,
        &space.profile_id,
        &key_of("v1/scenes/blank.png"),
        false,
        LATER,
    )
    .unwrap();
    assert_eq!(
        space.known("v1/scenes/blank.png").pictured_at.as_deref(),
        Some(LATER)
    );
}

/// A file that went up from here at another size is another file in the
/// cloud too.
#[test]
fn a_file_sent_again_changed_lets_its_old_picture_go() {
    let space = space();
    space.there("v1/scenes/raven.png", 10, false);
    let raven = key_of("v1/scenes/raven.png");
    pictures::answered(&space.conn, &space.profile_id, &raven, true, AT).unwrap();
    let path = local_of(&space.root, "v1/scenes/raven.png");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, b"another raven").unwrap();
    let stand = crate::file_index::stand_of(&path).unwrap();

    record::up(
        &space.conn,
        &space.profile_id,
        &Placed {
            key: raven.clone(),
            written: "v1/scenes/raven.png".into(),
            remote: "/Channels/Dawn Chorus/v1/scenes/raven.png".into(),
        },
        stand,
        LATER,
    )
    .unwrap();

    let known = space.known("v1/scenes/raven.png");
    assert_eq!(known.preview, None);
    assert_eq!(known.pictured_at, None);
}

#[test]
fn the_pictures_of_a_file_go_with_it() {
    let media = tempfile::tempdir().unwrap();
    let key = key_of("v1/scenes/raven.png");
    for path in [
        pictures::small_path(media.path(), &key),
        pictures::large_path(media.path(), &key),
    ] {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, b"\xFF\xD8\xFF").unwrap();
    }
    assert_ne!(
        pictures::small_path(media.path(), &key),
        pictures::large_path(media.path(), &key)
    );

    pictures::forget(media.path(), &key);

    assert!(!pictures::small_path(media.path(), &key).exists());
    assert!(!pictures::large_path(media.path(), &key).exists());
}

fn written_at(path: &Path, seconds: u64) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, b"\xFF\xD8\xFF").unwrap();
    std::fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_900_000_000 + seconds))
        .unwrap();
}

#[test]
fn only_the_large_pictures_last_looked_at_are_kept() {
    let media = tempfile::tempdir().unwrap();
    let keys: Vec<String> = (0..pictures::LARGE_KEPT + 3)
        .map(|n| format!("v1/scenes/{n:04}.png"))
        .collect();
    for (n, key) in keys.iter().enumerate() {
        written_at(
            &pictures::large_path(media.path(), key),
            u64::try_from(n).unwrap(),
        );
    }
    // A small picture beside them is no large one.
    written_at(&pictures::small_path(media.path(), &keys[0]), 0);

    pictures::prune_large(media.path());

    let left = std::fs::read_dir(media.path().join("cloud").join("large"))
        .unwrap()
        .count();
    assert_eq!(left, pictures::LARGE_KEPT);
    for gone in &keys[..3] {
        assert!(!pictures::large_path(media.path(), gone).exists());
    }
    assert!(pictures::large_path(media.path(), &keys[3]).exists());
    assert!(pictures::small_path(media.path(), &keys[0]).exists());
}
