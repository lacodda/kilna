//! What the space's files take, what its rules would free, and a release's
//! files back before it goes out (v0.201).

use std::path::{Path, PathBuf};

use rusqlite::Connection;

use super::super::queue::{self, Direction};
use super::super::{due, place_of, record, storage};
use crate::fixtures;
use crate::profile::config::OffloadRule;
use crate::work::Work;

const AT: &str = "2030-01-01T00:00:00.000Z";
const TODAY: &str = "2030-03-01";

/// A space with a media folder and a place in a cloud, and the space's own
/// files beside it.
struct Space {
    conn: Connection,
    profile_id: String,
    root: PathBuf,
    media: PathBuf,
    _space: tempfile::TempDir,
    _root: tempfile::TempDir,
}

fn space(rules: Vec<OffloadRule>, cloud: bool) -> Space {
    let (conn, profile_id, dir) = fixtures::workspace_on_disk();
    let media = crate::state::media_dir_of(&conn).unwrap();
    std::fs::create_dir_all(&media).unwrap();
    let root = tempfile::tempdir().unwrap();
    crate::folder::set_root(&conn, &profile_id, Some(&root.path().to_string_lossy()), AT).unwrap();
    let mut config = crate::profile::config_for(&conn, &profile_id).unwrap();
    let mut files = config.files();
    if cloud {
        files.cloud.plugin = Some("kilna-plugin-test".into());
        files.cloud.folder = "/Channels/Dawn Chorus".into();
    }
    files.cloud.rules = rules;
    config.files = Some(files);
    crate::profile::update_config(&conn, &profile_id, &config).unwrap();
    Space {
        conn,
        profile_id,
        root: root.path().to_path_buf(),
        media,
        _space: dir,
        _root: root,
    }
}

/// Released more than 30 days ago: raw takes and every cut.
fn old_cuts() -> OffloadRule {
    OffloadRule {
        statuses: vec!["released".into()],
        after_days: 30,
        folders: vec!["raw".into(), "v*/".into()],
    }
}

impl Space {
    /// A video whose folder is made, with `status`.
    fn video(&self, title: &str, status: &str) -> (Work, PathBuf) {
        let work = fixtures::video(&self.conn, &self.profile_id, title);
        self.conn
            .execute(
                "UPDATE work SET status = ?2 WHERE id = ?1",
                rusqlite::params![work.id, status],
            )
            .unwrap();
        let config = crate::profile::config_for(&self.conn, &self.profile_id).unwrap();
        let made = crate::folder::ensure(&self.conn, &config, &work).unwrap();
        let work = crate::work::get(&self.conn, &work.id).unwrap().unwrap();
        (
            work,
            PathBuf::from(made.path.expect("a video's folder is named")),
        )
    }

    fn lay(&self, folder: &Path, relative: &str, size: usize) -> PathBuf {
        let path = relative
            .split('/')
            .fold(folder.to_path_buf(), |path, step| path.join(step));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, vec![7u8; size]).unwrap();
        path
    }

    /// A release of `work` on `day`, gone out on that day when `out`.
    fn released(&self, work: &Work, day: &str, out: bool) {
        let release = fixtures::release(&self.conn, &work.id, "youtube", Some(day));
        if out {
            crate::release::mark_released_at(&self.conn, &release.id, None, Some(day.into()), AT)
                .unwrap();
        }
    }

    /// The file at `path` marked as in the cloud as it stands.
    fn up(&self, path: &Path) {
        let placed = place_of(&self.root, "/", path).unwrap();
        let stand = crate::file_index::stand_of(path).unwrap();
        record::up(&self.conn, &self.profile_id, &placed, stand, AT).unwrap();
    }

    /// The file at `path` in the cloud only: its place freed.
    fn away(&self, path: &Path, modified: Option<i64>) {
        let placed = place_of(&self.root, "/", path).unwrap();
        let stand = crate::file_index::stand_of(path).unwrap();
        record::up(
            &self.conn,
            &self.profile_id,
            &placed,
            crate::file_index::Stand {
                size: stand.size,
                modified: modified.unwrap_or(stand.modified),
            },
            AT,
        )
        .unwrap();
        record::freed(&self.conn, &self.profile_id, &placed.key, None).unwrap();
        std::fs::remove_file(path).unwrap();
    }

    fn read(&self) -> storage::FileStorage {
        let config = crate::profile::config_for(&self.conn, &self.profile_id).unwrap();
        storage::read(&self.conn, &config, &self.profile_id, &self.media, TODAY).unwrap()
    }

    fn due(&self) -> Vec<String> {
        let config = crate::profile::config_for(&self.conn, &self.profile_id).unwrap();
        due::ask(
            &self.conn,
            &config,
            &self.profile_id,
            &self.media,
            TODAY,
            AT,
        )
        .unwrap()
    }

    fn downloads(&self) -> Vec<String> {
        queue::list(&self.conn, &self.profile_id)
            .unwrap()
            .into_iter()
            .filter(|transfer| transfer.direction == Direction::Down)
            .map(|transfer| transfer.written.rsplit('/').next().unwrap().to_owned())
            .collect()
    }
}

fn names(offload: &storage::Offload) -> Vec<String> {
    let mut names: Vec<String> = offload
        .works
        .iter()
        .flat_map(|work| work.files.iter().map(|file| file.relative.clone()))
        .collect();
    names.sort();
    names
}

/// The rules free the folders they name, of works out long enough - never
/// the top of the folder, the cover the work wears, or a work out lately.
#[test]
fn the_rules_free_the_folders_they_name_of_works_out_long_enough() {
    let space = space(vec![old_cuts()], true);
    let (old, folder) = space.video("Dawn", "released");
    space.released(&old, "2030-01-10", true);
    space.lay(&folder, "raw/take 1.mov", 40);
    space.lay(&folder, "v1/cut.mp4", 30);
    space.lay(&folder, "final.mp4", 20);
    let cover = space.lay(&folder, "v2/cover.jpg", 5);
    crate::actions::asset::choose_cover_file(
        &space.conn,
        &space.media,
        &old.id,
        &cover.to_string_lossy(),
    )
    .unwrap();
    let (lately, recent) = space.video("Dusk", "released");
    space.released(&lately, "2030-02-20", true);
    space.lay(&recent, "raw/take.mov", 50);

    let offload = space.read().offload;
    assert_eq!(names(&offload), ["raw/take 1.mov", "v1/cut.mp4"]);
    assert_eq!(offload.works.len(), 1);
    assert_eq!(offload.works[0].work_id, old.id);
    assert_eq!(offload.total.bytes, 70);
    assert_eq!(offload.to_send.bytes, 70);
}

/// A work with a release still to go - its own, or one of something made
/// from it - keeps its files: they may be wanted for it.
#[test]
fn a_work_with_a_release_to_go_keeps_its_files() {
    let space = space(
        vec![OffloadRule {
            statuses: Vec::new(),
            after_days: 0,
            folders: Vec::new(),
        }],
        true,
    );
    let (booked, folder) = space.video("Dawn", "scheduled");
    space.released(&booked, "2030-04-01", false);
    space.lay(&folder, "final.mp4", 20);
    let (free, other) = space.video("Dusk", "draft");
    space.lay(&other, "final.mp4", 20);

    let offload = space.read().offload;
    assert_eq!(offload.works.len(), 1);
    assert_eq!(offload.works[0].work_id, free.id);
}

/// A file in the cloud already is freed without a byte sent, and said so.
#[test]
fn a_file_up_already_is_freed_without_sending() {
    let space = space(vec![old_cuts()], true);
    let (old, folder) = space.video("Dawn", "released");
    space.released(&old, "2030-01-10", true);
    let sent = space.lay(&folder, "raw/take 1.mov", 40);
    space.lay(&folder, "raw/take 2.mov", 25);
    space.up(&sent);

    let storage = space.read();
    assert_eq!(storage.offload.total.bytes, 65);
    assert_eq!(storage.offload.to_send.bytes, 25);
    assert_eq!(storage.up.bytes, 40);
    let up: Vec<bool> = storage.offload.works[0]
        .files
        .iter()
        .map(|file| file.up)
        .collect();
    assert!(up.contains(&true) && up.contains(&false));
}

/// Without a place in a cloud the rules free nothing - a file leaves the
/// disk only once it is there - while what the disk holds is still counted.
#[test]
fn nothing_is_freed_while_the_space_has_no_cloud() {
    let space = space(vec![old_cuts()], false);
    let (old, folder) = space.video("Dawn", "released");
    space.released(&old, "2030-01-10", true);
    space.lay(&folder, "raw/take 1.mov", 40);

    let storage = space.read();
    assert!(storage.root);
    assert!(storage.offload.works.is_empty());
    assert_eq!(storage.here.files, 1);
    assert_eq!(storage.here.bytes, 40);
}

/// The heaviest works lead, each with what lives only in the cloud.
#[test]
fn the_heaviest_works_lead_and_say_what_lives_only_there() {
    let space = space(Vec::new(), true);
    let (light, light_folder) = space.video("Light", "draft");
    space.lay(&light_folder, "a.mp4", 10);
    let (heavy, heavy_folder) = space.video("Heavy", "draft");
    space.lay(&heavy_folder, "a.mp4", 90);
    let gone = space.lay(&heavy_folder, "raw/b.mov", 300);
    space.away(&gone, None);

    let storage = space.read();
    let order: Vec<&str> = storage
        .heaviest
        .iter()
        .map(|work| work.work_id.as_str())
        .collect();
    assert_eq!(order, [heavy.id.as_str(), light.id.as_str()]);
    assert_eq!(storage.heaviest[0].here.bytes, 90);
    assert_eq!(storage.heaviest[0].only_there.bytes, 300);
    assert_eq!(storage.only_there.bytes, 300);
    assert_eq!(storage.here.bytes, 100);
}

/// A release booked within three days brings back the file it goes out as
/// - the newest its kind's rule names, the cloud's counted - and its cover;
///   asked once, however often the runner looks.
#[test]
fn a_release_booked_soon_brings_back_its_file_and_its_cover() {
    let space = space(Vec::new(), true);
    let (soon, folder) = space.video("Dawn", "scheduled");
    space.released(&soon, "2030-03-03", false);
    let older = space.lay(&folder, "first.mp4", 10);
    let newer = space.lay(&folder, "second.mp4", 12);
    let older_written = crate::file_index::stand_of(&older).unwrap().modified;
    space.away(&newer, Some(older_written + 1_000_000_000));
    let cover = space.lay(&folder, "cover.jpg", 5);
    crate::actions::asset::choose_cover_file(
        &space.conn,
        &space.media,
        &soon.id,
        &cover.to_string_lossy(),
    )
    .unwrap();
    space.away(&cover, None);

    let asked = space.due();
    assert_eq!(asked.len(), 2, "{asked:?}");
    let mut downloads = space.downloads();
    downloads.sort();
    assert_eq!(downloads, ["cover.jpg", "second.mp4"]);
    assert!(space.due().is_empty(), "asked for once");
}

/// A file the rule names that is older than the one on the disk stays in
/// the cloud: the release goes out as the newer one.
#[test]
fn an_older_file_in_the_cloud_stays_there() {
    let space = space(Vec::new(), true);
    let (soon, folder) = space.video("Dawn", "scheduled");
    space.released(&soon, "2030-03-02", false);
    let older = space.lay(&folder, "first.mp4", 10);
    space.lay(&folder, "second.mp4", 12);
    space.away(&older, Some(1));

    assert!(space.due().is_empty());
}

/// A release further off, or out already, asks for nothing.
#[test]
fn a_release_far_off_or_out_asks_for_nothing() {
    let space = space(Vec::new(), true);
    let (later, folder) = space.video("Dawn", "scheduled");
    space.released(&later, "2030-03-05", false);
    let file = space.lay(&folder, "final.mp4", 10);
    space.away(&file, None);
    let (out, gone) = space.video("Dusk", "released");
    space.released(&out, "2030-02-27", true);
    let file = space.lay(&gone, "final.mp4", 10);
    space.away(&file, None);

    assert!(space.due().is_empty());
}
