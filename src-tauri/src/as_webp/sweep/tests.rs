//! Which pictures are written as WebP, and what follows one to its new
//! name - and back, from the trash (v0.260).

use std::path::{Path, PathBuf};

use rusqlite::Connection;

use super::super::{Kept, held};
use super::*;
use crate::cloud::queue::{self, Direction};
use crate::cloud::{place_of, record};
use crate::fixtures;
use crate::work::Work;

const AT: &str = "2030-01-01T00:00:00.000Z";
const TODAY: &str = "2030-03-01";

/// A space with a media folder, and a place in a cloud when `cloud`.
struct Space {
    conn: Connection,
    profile_id: String,
    root: PathBuf,
    holding: PathBuf,
    cloud: bool,
    _space: tempfile::TempDir,
    _root: tempfile::TempDir,
}

fn space(cloud: bool) -> Space {
    let (conn, profile_id, dir) = fixtures::workspace_on_disk();
    let root = tempfile::tempdir().unwrap();
    crate::folder::set_root(&conn, &profile_id, Some(&root.path().to_string_lossy()), AT).unwrap();
    if cloud {
        let mut config = crate::profile::config_for(&conn, &profile_id).unwrap();
        let mut files = config.files();
        files.cloud.plugin = Some("kilna-plugin-test".into());
        files.cloud.folder = "/Channels/Dawn Chorus".into();
        config.files = Some(files);
        crate::profile::update_config(&conn, &profile_id, &config).unwrap();
    }
    let holding = held::folder_of(&conn).unwrap();
    Space {
        conn,
        profile_id,
        root: root.path().to_path_buf(),
        holding,
        cloud,
        _space: dir,
        _root: root,
    }
}

/// A photograph's grain: what a JPEG of a render holds, and what a WebP
/// writes smaller.
fn photograph(width: u32, height: u32) -> Vec<u8> {
    let mut seed = 0x2545_f491_u32;
    let picture = image::RgbImage::from_fn(width, height, |x, y| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let grain = u8::try_from(seed >> 28).unwrap();
        let base = u8::try_from((x * 255 / width + y * 255 / height) / 2).unwrap();
        image::Rgb([
            base.saturating_add(grain),
            base / 2 + grain,
            255 - base.saturating_sub(grain),
        ])
    });
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 95)
        .encode_image(&picture)
        .unwrap();
    jpeg
}

impl Space {
    /// A video whose folder is made.
    fn video(&self, title: &str) -> (Work, PathBuf) {
        let work = fixtures::video(&self.conn, &self.profile_id, title);
        let config = self.config();
        let made = crate::folder::ensure(&self.conn, &config, &work).unwrap();
        let work = crate::work::get(&self.conn, &work.id).unwrap().unwrap();
        (work, PathBuf::from(made.path.unwrap()))
    }

    fn config(&self) -> ProfileConfig {
        crate::profile::config_for(&self.conn, &self.profile_id).unwrap()
    }

    /// The work went out on `day`.
    fn released(&self, work: &Work, day: &str) {
        let release = fixtures::release(&self.conn, &work.id, "youtube", Some(day));
        crate::release::mark_released_at(&self.conn, &release.id, None, Some(day.into()), AT)
            .unwrap();
    }

    fn lay(&self, folder: &Path, relative: &str, bytes: &[u8]) -> PathBuf {
        let path = relative
            .split('/')
            .fold(folder.to_path_buf(), |path, step| path.join(step));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, bytes).unwrap();
        path
    }

    /// A record of `kind` naming the file at `path`, attached to `work`.
    fn named(&self, work: &Work, path: &Path, kind: &str) -> String {
        let id = uuid::Uuid::new_v4().to_string();
        self.conn
            .execute(
                "INSERT INTO asset (id, profile_id, work_id, kind, path, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                rusqlite::params![
                    id,
                    self.profile_id,
                    work.id,
                    kind,
                    path.to_string_lossy(),
                    AT
                ],
            )
            .unwrap();
        id
    }

    fn path_of(&self, asset_id: &str) -> String {
        self.conn
            .query_row("SELECT path FROM asset WHERE id = ?1", [asset_id], |row| {
                row.get(0)
            })
            .unwrap()
    }

    fn pictures(&self, work: &Work) -> WorkPictures {
        let kept = held::kept(&self.conn, &self.profile_id).unwrap();
        of_work(&self.conn, &self.config(), work, TODAY, &kept).unwrap()
    }

    /// Write one picture, as the sweep does.
    fn write(&self, candidate: &Candidate) -> Settled {
        let prepared = prepare(candidate).unwrap();
        settle(
            &self.conn,
            &Place {
                profile_id: &self.profile_id,
                root: Some(&self.root),
                cloud: self.cloud,
                holding: &self.holding,
                at: AT,
            },
            candidate,
            prepared,
        )
        .unwrap()
    }
}

#[test]
fn a_picture_of_a_work_out_a_while_is_written_as_webp_and_its_original_held() {
    let space = space(false);
    let (work, folder) = space.video("Low Tide");
    space.released(&work, "2030-01-10");
    let still = space.lay(&folder, "raw/still 01.jpg", &photograph(320, 240));
    let attached = space.named(&work, &still, "attachment");
    let before = std::fs::metadata(&still).unwrap().modified().unwrap();

    let found = space.pictures(&work);
    assert_eq!(found.waiting, Vec::new());
    assert_eq!(found.ready.len(), 1);
    let settled = space.write(&found.ready[0]);

    let webp = folder.join("raw").join("still 01.webp");
    let Settled::Written {
        webp: written,
        freed,
    } = settled
    else {
        panic!("written: {settled:?}");
    };
    assert_eq!(written, webp);
    assert!(freed > 0);
    assert!(webp.is_file());
    assert!(!still.exists(), "the original left the work's folder");
    assert_eq!(
        std::fs::metadata(&webp).unwrap().modified().unwrap(),
        before,
        "dated as the picture was made"
    );
    assert_eq!(space.path_of(&attached), webp.to_string_lossy());
    let held = held::list(&space.conn, &space.profile_id).unwrap();
    assert_eq!(held.len(), 1);
    assert_eq!(held[0].name, "still 01.jpg");
    assert_eq!(held[0].title.as_deref(), Some("Low Tide"));
    assert!(held[0].restorable);
    assert!(
        space.holding.join(format!("{}.jpg", held[0].id)).is_file(),
        "held in the space's own originals"
    );
    assert!(
        space.pictures(&work).ready.is_empty(),
        "a WebP is not written again"
    );
}

#[test]
fn an_original_brought_back_takes_its_place_and_is_kept_as_it_is() {
    let space = space(false);
    let (work, folder) = space.video("Low Tide");
    space.released(&work, "2030-01-10");
    let jpeg = photograph(320, 240);
    let still = space.lay(&folder, "raw/still 01.jpg", &jpeg);
    let attached = space.named(&work, &still, "attachment");
    space.write(&space.pictures(&work).ready[0]);
    let id = held::list(&space.conn, &space.profile_id).unwrap()[0]
        .id
        .clone();

    held::restore(&space.conn, &space.profile_id, &id, AT).unwrap();

    assert_eq!(std::fs::read(&still).unwrap(), jpeg);
    assert!(!folder.join("raw").join("still 01.webp").exists());
    assert_eq!(space.path_of(&attached), still.to_string_lossy());
    assert!(
        held::list(&space.conn, &space.profile_id)
            .unwrap()
            .is_empty()
    );
    assert!(
        space.pictures(&work).ready.is_empty(),
        "wanted as it was: not written as WebP again"
    );
}

#[test]
fn an_original_let_go_leaves_the_disk() {
    let space = space(false);
    let (work, folder) = space.video("Low Tide");
    space.released(&work, "2030-01-10");
    space.lay(&folder, "raw/a.jpg", &photograph(320, 240));
    space.lay(&folder, "raw/b.jpg", &photograph(240, 320));
    for candidate in space.pictures(&work).ready {
        space.write(&candidate);
    }
    let held = held::list(&space.conn, &space.profile_id).unwrap();
    assert_eq!(held.len(), 2);
    assert_eq!(
        held::tally(&space.conn, &space.profile_id).unwrap(),
        (2, held.iter().map(|one| one.size).sum())
    );

    held::purge(&space.conn, &space.profile_id, &held[0].id).unwrap();
    assert_eq!(std::fs::read_dir(&space.holding).unwrap().count(), 1);
    assert_eq!(held::empty(&space.conn, &space.profile_id).unwrap(), 1);
    assert_eq!(std::fs::read_dir(&space.holding).unwrap().count(), 0);
    assert!(
        folder.join("raw").join("a.webp").is_file(),
        "the WebP stays"
    );
}

#[test]
fn a_work_not_out_long_enough_keeps_its_pictures_waiting() {
    let space = space(false);
    let (recent, folder) = space.video("Low Tide");
    space.released(&recent, "2030-02-25");
    space.lay(&folder, "raw/still.jpg", &photograph(64, 64));
    let (making, made) = space.video("High Water");
    space.lay(&made, "raw/still.jpg", &photograph(64, 64));

    for work in [&recent, &making] {
        let found = space.pictures(work);
        assert!(found.ready.is_empty(), "{}", work.title);
        assert_eq!(found.waiting.len(), 1, "{}", work.title);
    }
}

#[test]
fn what_a_work_wears_is_finished_as_or_could_be_is_left_alone() {
    let space = space(false);
    let mut config = space.config();
    for kind in &mut config.work_kinds {
        if kind.key == "video" {
            kind.file = Some("final/*.jpg".into());
        }
    }
    crate::profile::update_config(&space.conn, &space.profile_id, &config).unwrap();
    let (work, folder) = space.video("Low Tide");
    space.released(&work, "2030-01-10");
    let picture = photograph(64, 64);
    let cover = space.lay(&folder, "images/cover.jpg", &picture);
    space.named(&work, &cover, crate::asset::COVER);
    let tried = space.lay(&folder, "images/tried.png", &picture);
    space.named(&work, &tried, crate::asset::CANDIDATE);
    space.lay(&folder, "final/older.jpg", &picture);
    space.lay(&folder, "final/newest.jpg", &picture);
    space.lay(&folder, "raw/notes.txt", b"words");
    let still = space.lay(&folder, "raw/still.jpg", &picture);

    let found = space.pictures(&work);

    assert_eq!(
        found
            .ready
            .iter()
            .map(|one| one.path.clone())
            .collect::<Vec<_>>(),
        vec![still]
    );
}

#[test]
fn a_picture_a_webp_cannot_carry_is_remembered_and_left() {
    let space = space(false);
    let (work, folder) = space.video("Low Tide");
    space.released(&work, "2030-01-10");
    // A render that carries its generator's words: a WebP has nowhere to
    // keep them.
    let mut png = Vec::new();
    image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(64, 64, image::Rgb([9, 9, 9])))
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    let words = b"parameters\x00a castle, night";
    let mut chunk = u32::try_from(words.len()).unwrap().to_be_bytes().to_vec();
    chunk.extend_from_slice(b"tEXt");
    chunk.extend_from_slice(words);
    chunk.extend_from_slice(&[0, 0, 0, 0]);
    let first = 8 + 12 + 13;
    let render = [&png[..first], &chunk, &png[first..]].concat();
    let still = space.lay(&folder, "raw/still.png", &render);

    let settled = space.write(&space.pictures(&work).ready[0]);

    assert_eq!(settled, Settled::Kept(Kept::Words));
    assert!(still.is_file());
    assert!(space.pictures(&work).ready.is_empty(), "looked at once");
    std::fs::write(&still, photograph(320, 240)).unwrap();
    assert_eq!(
        space.pictures(&work).ready.len(),
        1,
        "written again, it is looked at again"
    );
}

#[test]
fn a_picture_the_cloud_holds_is_replaced_there_and_back() {
    let space = space(true);
    let (work, folder) = space.video("Low Tide");
    space.released(&work, "2030-01-10");
    let still = space.lay(&folder, "raw/still.jpg", &photograph(320, 240));
    let placed = place_of(&space.root, "/", &still).unwrap();
    let stand = crate::file_index::stand_of(&still).unwrap();
    record::up(&space.conn, &space.profile_id, &placed, stand, AT).unwrap();

    space.write(&space.pictures(&work).ready[0]);

    let asked = queue::list(&space.conn, &space.profile_id).unwrap();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].direction, Direction::Replace);
    assert!(asked[0].written.ends_with("raw/still.webp"));
    assert_eq!(
        asked[0].moved_from.as_deref(),
        Some(placed.written.as_str())
    );
    // While the copy waits to be replaced, the work's tiles show the WebP
    // alone: the original waits in the trash, not only in the cloud.
    let config = crate::profile::config_for(&space.conn, &space.profile_id).unwrap();
    let marks = crate::cloud::marks::of_work(&space.conn, &config, &work, &space.holding)
        .unwrap()
        .marks;
    assert!(
        marks
            .iter()
            .all(|mark| !mark.relative.ends_with("still.jpg")),
        "{marks:?}"
    );

    // Brought back before the replacement went: it is called off, and the
    // cloud holds the original still.
    let id = held::list(&space.conn, &space.profile_id).unwrap()[0]
        .id
        .clone();
    held::restore(&space.conn, &space.profile_id, &id, AT).unwrap();
    assert!(
        queue::list(&space.conn, &space.profile_id)
            .unwrap()
            .is_empty()
    );
    assert!(
        record::get(&space.conn, &space.profile_id, &placed.key)
            .unwrap()
            .is_some()
    );
}

#[test]
fn an_original_whose_place_is_taken_stays_held() {
    let space = space(false);
    let (work, folder) = space.video("Low Tide");
    space.released(&work, "2030-01-10");
    let still = space.lay(&folder, "raw/still.jpg", &photograph(320, 240));
    space.write(&space.pictures(&work).ready[0]);
    std::fs::write(&still, b"another").unwrap();
    let id = held::list(&space.conn, &space.profile_id).unwrap()[0]
        .id
        .clone();
    assert!(!held::list(&space.conn, &space.profile_id).unwrap()[0].restorable);

    assert!(held::restore(&space.conn, &space.profile_id, &id, AT).is_err());
    assert_eq!(std::fs::read(&still).unwrap(), b"another");
    assert_eq!(held::list(&space.conn, &space.profile_id).unwrap().len(), 1);
}

#[test]
fn the_estimate_reads_each_kind_of_picture_by_its_sample() {
    let at = |name: &str, size: u64| Candidate {
        path: PathBuf::from(name),
        stand: crate::file_index::Stand { size, modified: 0 },
        work_id: "w".into(),
        title: "Low Tide".into(),
    };
    let ready = vec![
        at("a.jpg", 1000),
        at("b.jpg", 3000),
        at("c.png", 2000),
        at("d.bmp", 500),
    ];
    let waiting = vec![at("e.jpg", 700)];
    // A photograph came to a fifth; a PNG was kept as it is; no BMP read.
    let sampled = vec![(&ready[0], Some(200)), (&ready[2], None)];

    let estimate = estimate(&ready, &waiting, &sampled);

    assert_eq!(
        estimate,
        PictureEstimate {
            ready: Tally {
                pictures: 4,
                bytes: 6500
            },
            waiting: Tally {
                pictures: 1,
                bytes: 700
            },
            freed: 800 + 2400,
            sampled: 2,
        }
    );
}

#[test]
fn a_sample_spreads_over_the_sizes() {
    let at = |size: u64| Candidate {
        path: PathBuf::from(format!("{size}.jpg")),
        stand: crate::file_index::Stand { size, modified: 0 },
        work_id: "w".into(),
        title: "t".into(),
    };
    let ready: Vec<Candidate> = (1..=9).map(at).collect();
    let sizes =
        |picked: Vec<&Candidate>| -> Vec<u64> { picked.iter().map(|one| one.stand.size).collect() };
    assert_eq!(sizes(sample(&ready, 3)), vec![1, 5, 9]);
    assert_eq!(sizes(sample(&ready[..2], 3)), vec![1, 2]);
}
