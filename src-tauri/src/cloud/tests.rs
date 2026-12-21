use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use rusqlite::Connection;

use super::carry::{self, Finished, Following};
use super::queue::{self, Direction};
use super::record;
use super::stock;
use super::*;
use crate::fixtures;
use crate::plugin::storage::Entry;
use crate::profile::config::Freed;

const AT: &str = "2030-01-01T00:00:00.000Z";
const FOLDER: &str = "/Channels/Dawn Chorus";

/// A cloud in a folder of the test's own, counting what it is sent - or
/// one that says a file is there when nothing went up, as cloud clients do.
struct FolderCloud {
    dir: tempfile::TempDir,
    sent: Cell<usize>,
    lies: bool,
}

impl FolderCloud {
    fn new() -> Self {
        Self {
            dir: tempfile::tempdir().unwrap(),
            sent: Cell::new(0),
            lies: false,
        }
    }

    fn at(&self, remote: &str) -> PathBuf {
        super::local_of(self.dir.path(), remote)
    }

    fn entry(&self, remote: &str) -> Option<Entry> {
        let meta = std::fs::metadata(self.at(remote)).ok()?;
        Some(Entry {
            path: remote.to_owned(),
            size: (!meta.is_dir()).then_some(meta.len()),
            folder: meta.is_dir(),
        })
    }

    fn walk(&self, dir: &Path, remote: &str, out: &mut Vec<Entry>) {
        let Ok(read) = std::fs::read_dir(dir) else {
            return;
        };
        for item in read.flatten() {
            let name = item.file_name().to_string_lossy().into_owned();
            let path = format!("{remote}/{name}");
            if item.path().is_dir() {
                out.push(Entry {
                    path: path.clone(),
                    size: None,
                    folder: true,
                });
                self.walk(&item.path(), &path, out);
            } else {
                out.push(Entry {
                    path,
                    size: Some(item.metadata().unwrap().len()),
                    folder: false,
                });
            }
        }
    }
}

impl Cloud for FolderCloud {
    fn put(&self, local: &Path, remote: &str, size: u64, _run: Run<'_>) -> Result<Entry> {
        if self.lies {
            return Ok(Entry {
                path: remote.to_owned(),
                size: Some(size),
                folder: false,
            });
        }
        let at = self.at(remote);
        std::fs::create_dir_all(at.parent().unwrap())?;
        std::fs::copy(local, &at)?;
        self.sent.set(self.sent.get() + 1);
        Ok(self.entry(remote).unwrap())
    }
    fn get(&self, remote: &str, local: &Path, _size: u64, _run: Run<'_>) -> Result<()> {
        std::fs::copy(self.at(remote), local)?;
        Ok(())
    }
    fn list(&self, remote: &str, _run: Run<'_>) -> Result<Vec<Entry>> {
        let mut out = Vec::new();
        self.walk(&self.at(remote), remote, &mut out);
        Ok(out)
    }
    fn stat(&self, remote: &str, _run: Run<'_>) -> Result<Option<Entry>> {
        Ok(self.entry(remote))
    }
    fn remove(&self, remote: &str, _run: Run<'_>) -> Result<()> {
        std::fs::remove_file(self.at(remote))?;
        Ok(())
    }
    fn move_file(&self, from: &str, to: &str, _size: u64, _run: Run<'_>) -> Result<Entry> {
        let at = self.at(to);
        std::fs::create_dir_all(at.parent().unwrap())?;
        std::fs::rename(self.at(from), &at)?;
        Ok(self.entry(to).unwrap())
    }
}

/// A space with a media folder, and a recycle bin of the test's own.
struct Place {
    conn: Connection,
    profile_id: String,
    root: PathBuf,
    bin: tempfile::TempDir,
    _space: tempfile::TempDir,
    _root: tempfile::TempDir,
}

fn place() -> Place {
    let (conn, profile_id, space) = fixtures::workspace_on_disk();
    let root = tempfile::tempdir().unwrap();
    crate::folder::set_root(&conn, &profile_id, Some(&root.path().to_string_lossy()), AT).unwrap();
    Place {
        conn,
        profile_id,
        root: root.path().to_path_buf(),
        bin: tempfile::tempdir().unwrap(),
        _space: space,
        _root: root,
    }
}

impl Place {
    fn lay(&self, written: &str, body: &[u8]) -> PathBuf {
        let path = local_of(&self.root, written);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, body).unwrap();
        path
    }

    fn ask(&self, written: &str, direction: Direction, free: bool) -> String {
        let size = std::fs::metadata(local_of(&self.root, written)).map_or(0, |meta| meta.len());
        queue::ask(
            &self.conn,
            &self.profile_id,
            written,
            direction,
            free,
            size,
            None,
            AT,
        )
        .unwrap()
    }

    /// Carry the next transfer through `cloud` and finish it, as the runner
    /// does; a failure is kept on the transfer.
    fn carry_next(&self, cloud: &dyn Cloud, freed: Freed) -> Result<Finished> {
        let transfer = queue::next(&self.conn, &self.profile_id)
            .unwrap()
            .expect("one waits");
        queue::start(&self.conn, &transfer.id, AT).unwrap();
        let id = transfer.id.clone();
        let job = carry::job(&self.conn, &self.profile_id, &self.root, FOLDER, transfer).unwrap();
        let cancel = AtomicBool::new(false);
        let carried = carry::carry(
            cloud,
            &job,
            &mut Following {
                cancel: &cancel,
                on_progress: &mut |_| {},
            },
        );
        let bin_dir = self.bin.path().to_path_buf();
        let bin = move |path: &Path| {
            std::fs::rename(path, bin_dir.join(path.file_name().unwrap()))
                .map_err(|error| error.to_string())
        };
        let finished = carried.and_then(|carried| {
            carry::finish(
                &self.conn,
                &self.profile_id,
                &job,
                carried,
                freed,
                &bin,
                Some("p.jpg"),
                AT,
            )
        });
        match &finished {
            Ok(_) => queue::done(&self.conn, &id).unwrap(),
            Err(error) => {
                queue::fail(&self.conn, &id, &serde_json::json!(error.to_string()), AT).unwrap()
            }
        }
        finished
    }

    fn standing(&self, written: &str) -> Option<Standing> {
        let known = record::get(&self.conn, &self.profile_id, &key_of(written)).unwrap();
        record::standing(
            known.as_ref(),
            crate::file_index::stand_of(&local_of(&self.root, written)),
        )
    }
}

#[test]
fn a_file_goes_to_the_same_steps_under_the_cloud_folder() {
    let root = Path::new(if cfg!(windows) {
        r"C:\Channels\Dawn Chorus"
    } else {
        "/Channels/Dawn Chorus"
    });
    let file = root.join("2026-12").join("Low Tide.wav");

    let placed = place_of(root, FOLDER, &file).unwrap();

    assert_eq!(placed.written, "2026-12/Low Tide.wav");
    assert_eq!(placed.remote, "/Channels/Dawn Chorus/2026-12/Low Tide.wav");
    assert_eq!(
        placed.key,
        if cfg!(windows) {
            "2026-12/low tide.wav"
        } else {
            "2026-12/Low Tide.wav"
        }
    );
    assert_eq!(place_of(root, FOLDER, Path::new("elsewhere.wav")), None);
    assert_eq!(place_of(root, FOLDER, root), None);
}

#[test]
fn a_file_sent_up_is_up_and_stays() {
    let place = place();
    let cloud = FolderCloud::new();
    let file = place.lay("2026-12/Low Tide.wav", b"a take");
    place.ask("2026-12/Low Tide.wav", Direction::Up, false);

    let finished = place.carry_next(&cloud, Freed::Delete).unwrap();

    assert_eq!(finished, Finished::Up);
    assert!(file.exists(), "sent, not moved");
    assert_eq!(
        std::fs::read(cloud.at("/Channels/Dawn Chorus/2026-12/Low Tide.wav")).unwrap(),
        b"a take"
    );
    assert_eq!(place.standing("2026-12/Low Tide.wav"), Some(Standing::Up));
    assert!(
        queue::list(&place.conn, &place.profile_id)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn a_file_whose_place_is_freed_leaves_the_disk_once_it_is_there() {
    let place = place();
    let cloud = FolderCloud::new();
    let file = place.lay("2026-12/Low Tide.wav", b"a take");
    place.ask("2026-12/Low Tide.wav", Direction::Up, true);

    let finished = place.carry_next(&cloud, Freed::RecycleBin).unwrap();

    assert_eq!(finished, Finished::Freed);
    assert!(!file.exists());
    assert!(
        place.bin.path().join("Low Tide.wav").exists(),
        "into the recycle bin"
    );
    assert_eq!(
        place.standing("2026-12/Low Tide.wav"),
        Some(Standing::OnlyThere)
    );
    let known = record::get(
        &place.conn,
        &place.profile_id,
        &key_of("2026-12/Low Tide.wav"),
    )
    .unwrap()
    .unwrap();
    assert_eq!(known.preview.as_deref(), Some("p.jpg"));
}

/// A cloud client that says a file is there when nothing went up must not
/// cost the file: what was sent is read back before its place is freed.
#[test]
fn a_cloud_that_says_it_has_a_file_it_does_not_frees_nothing() {
    let place = place();
    let mut cloud = FolderCloud::new();
    cloud.lies = true;
    let file = place.lay("Low Tide.wav", b"a take");
    place.ask("Low Tide.wav", Direction::Up, true);

    let refused = place.carry_next(&cloud, Freed::Delete).unwrap_err();

    assert_eq!(refused.refusal().map(|r| r.code), Some("cloud.notThere"));
    assert!(file.exists(), "the file stays where it was");
    assert_eq!(place.standing("Low Tide.wav"), None, "nothing written down");
}

#[test]
fn a_transfer_cut_short_is_not_sent_again() {
    let place = place();
    let cloud = FolderCloud::new();
    place.lay("Low Tide.wav", b"a take");
    // Sent before a quit, never written down.
    std::fs::create_dir_all(cloud.at("/Channels/Dawn Chorus")).unwrap();
    std::fs::write(cloud.at("/Channels/Dawn Chorus/Low Tide.wav"), b"a take").unwrap();
    place.ask("Low Tide.wav", Direction::Up, false);
    queue::start(
        &place.conn,
        &queue::next(&place.conn, &place.profile_id)
            .unwrap()
            .unwrap()
            .id,
        AT,
    )
    .unwrap();

    // kilna starts again.
    assert_eq!(queue::wake(&place.conn).unwrap(), 1);
    place.carry_next(&cloud, Freed::Delete).unwrap();

    assert_eq!(cloud.sent.get(), 0, "the cloud had it already");
    assert_eq!(place.standing("Low Tide.wav"), Some(Standing::Up));
}

#[test]
fn a_file_of_another_size_there_is_replaced() {
    let place = place();
    let cloud = FolderCloud::new();
    place.lay("Low Tide.wav", b"the final mix");
    std::fs::create_dir_all(cloud.at("/Channels/Dawn Chorus")).unwrap();
    std::fs::write(cloud.at("/Channels/Dawn Chorus/Low Tide.wav"), b"a rough").unwrap();
    place.ask("Low Tide.wav", Direction::Up, false);

    place.carry_next(&cloud, Freed::Delete).unwrap();

    assert_eq!(
        std::fs::read(cloud.at("/Channels/Dawn Chorus/Low Tide.wav")).unwrap(),
        b"the final mix"
    );
}

#[test]
fn a_file_changed_after_it_went_up_is_changed() {
    let place = place();
    let cloud = FolderCloud::new();
    let file = place.lay("Low Tide.wav", b"a take");
    place.ask("Low Tide.wav", Direction::Up, false);
    place.carry_next(&cloud, Freed::Delete).unwrap();

    std::fs::write(&file, b"a longer take").unwrap();

    assert_eq!(place.standing("Low Tide.wav"), Some(Standing::Changed));
}

#[test]
fn a_freed_file_comes_back_to_its_place() {
    let place = place();
    let cloud = FolderCloud::new();
    let file = place.lay("2026-12/Low Tide.wav", b"a take");
    place.ask("2026-12/Low Tide.wav", Direction::Up, true);
    place.carry_next(&cloud, Freed::Delete).unwrap();
    assert!(!file.exists());

    place.ask("2026-12/Low Tide.wav", Direction::Down, false);
    let finished = place.carry_next(&cloud, Freed::Delete).unwrap();

    assert_eq!(finished, Finished::Down);
    assert_eq!(std::fs::read(&file).unwrap(), b"a take");
    assert!(!carry::part_of(&file).exists(), "no part left beside it");
    assert_eq!(place.standing("2026-12/Low Tide.wav"), Some(Standing::Up));
}

#[test]
fn a_download_keeps_a_file_already_in_the_place() {
    let place = place();
    let cloud = FolderCloud::new();
    let file = place.lay("Low Tide.wav", b"a take");
    place.ask("Low Tide.wav", Direction::Up, false);
    place.carry_next(&cloud, Freed::Delete).unwrap();
    std::fs::write(&file, b"made again here").unwrap();

    place.ask("Low Tide.wav", Direction::Down, false);
    let refused = place.carry_next(&cloud, Freed::Delete).unwrap_err();

    assert_eq!(
        refused.refusal().map(|r| r.code),
        Some("cloud.localDiffers")
    );
    assert_eq!(std::fs::read(&file).unwrap(), b"made again here");
    let failed = queue::list(&place.conn, &place.profile_id).unwrap();
    assert_eq!(failed.len(), 1, "kept, to be asked again");
    assert_eq!(failed[0].state, queue::TransferState::Failed);
}

#[test]
fn a_file_asked_twice_goes_once_and_freed_if_either_said_so() {
    let place = place();
    place.lay("Low Tide.wav", b"a take");
    let first = place.ask("Low Tide.wav", Direction::Up, false);
    let second = place.ask("Low Tide.wav", Direction::Up, true);

    assert_eq!(first, second);
    let waiting = queue::list(&place.conn, &place.profile_id).unwrap();
    assert_eq!(waiting.len(), 1);
    assert!(waiting[0].free);
}

#[test]
fn a_failed_transfer_waits_again_when_asked_again() {
    let place = place();
    let cloud = FolderCloud::new();
    place.ask("Missing.wav", Direction::Up, false);
    let refused = place.carry_next(&cloud, Freed::Delete).unwrap_err();
    assert_eq!(refused.refusal().map(|r| r.code), Some("cloud.fileMissing"));

    place.lay("Missing.wav", b"found");
    place.ask("Missing.wav", Direction::Up, false);

    let again = queue::list(&place.conn, &place.profile_id).unwrap();
    assert_eq!(again[0].state, queue::TransferState::Waiting);
    assert!(again[0].error.is_none());
    place.carry_next(&cloud, Freed::Delete).unwrap();
}

#[test]
fn taking_stock_marks_what_is_there_without_sending_it() {
    let place = place();
    let cloud = FolderCloud::new();
    place.lay("2026-12/Low Tide.wav", b"a take");
    place.lay("2026-12/Dusk.wav", b"here, mixed again");
    for (remote, body) in [
        ("/Channels/Dawn Chorus/2026-12/Low Tide.wav", &b"a take"[..]),
        ("/Channels/Dawn Chorus/2026-12/Dusk.wav", b"the first mix"),
        ("/Channels/Dawn Chorus/2026-11/Harbour.wav", b"only there"),
    ] {
        std::fs::create_dir_all(cloud.at(remote).parent().unwrap()).unwrap();
        std::fs::write(cloud.at(remote), body).unwrap();
    }
    // Thought to be there, and gone from both.
    record::found(
        &place.conn,
        &place.profile_id,
        &Placed {
            key: key_of("Gone.wav"),
            written: "Gone.wav".into(),
            remote: "/Channels/Dawn Chorus/Gone.wav".into(),
        },
        5,
        false,
        AT,
    )
    .unwrap();
    let cancel = AtomicBool::new(false);
    let entries = cloud
        .list(
            FOLDER,
            Run {
                limit: std::time::Duration::from_secs(5),
                cancel: &cancel,
                on_progress: &mut |_| {},
            },
        )
        .unwrap();

    // The pictures kept of the one gone from the cloud go with its record.
    let media = tempfile::tempdir().unwrap();
    let kept = super::pictures::small_path(media.path(), &key_of("Gone.wav"));
    std::fs::create_dir_all(kept.parent().unwrap()).unwrap();
    std::fs::write(&kept, b"\xFF\xD8\xFF").unwrap();

    let stock = stock::take(
        &place.conn,
        &place.profile_id,
        &place.root,
        media.path(),
        FOLDER,
        &entries,
        AT,
    )
    .unwrap();

    assert_eq!(stock.matched, 1);
    assert_eq!(stock.only_there, 1);
    assert_eq!(stock.changed, vec!["2026-12/Dusk.wav".to_owned()]);
    assert_eq!(stock.lost, vec!["Gone.wav".to_owned()]);
    assert_eq!(cloud.sent.get(), 0);
    assert_eq!(place.standing("2026-12/Low Tide.wav"), Some(Standing::Up));
    assert_eq!(place.standing("2026-12/Dusk.wav"), Some(Standing::Changed));
    assert_eq!(
        place.standing("2026-11/Harbour.wav"),
        Some(Standing::OnlyThere)
    );
    assert_eq!(place.standing("Gone.wav"), None);
    assert!(!kept.exists(), "the picture of a file gone stays behind");
}

mod copies;
mod follow;
mod pictures;
mod storage;

/// A picture written again as WebP takes the place of its copy in the
/// cloud (v0.260, ADR 0155): the new copy goes up first, the old one goes
/// only once it is there, and the old one is known no longer.
#[test]
fn a_picture_written_again_replaces_its_copy_in_the_cloud() {
    let place = place();
    let cloud = FolderCloud::new();
    let jpeg = place.lay("2026-12/Harbour.jpg", b"a large picture");
    place.ask("2026-12/Harbour.jpg", Direction::Up, false);
    place.carry_next(&cloud, Freed::Delete).unwrap();
    std::fs::remove_file(&jpeg).unwrap();
    place.lay("2026-12/Harbour.webp", b"smaller");

    queue::ask_replace(
        &place.conn,
        &place.profile_id,
        "2026-12/Harbour.webp",
        "2026-12/Harbour.jpg",
        7,
        None,
        AT,
    )
    .unwrap();
    // Asked twice, it is one.
    queue::ask_replace(
        &place.conn,
        &place.profile_id,
        "2026-12/Harbour.webp",
        "2026-12/Harbour.jpg",
        7,
        None,
        AT,
    )
    .unwrap();
    assert_eq!(
        queue::list(&place.conn, &place.profile_id).unwrap().len(),
        1
    );

    let finished = place.carry_next(&cloud, Freed::Delete).unwrap();

    assert_eq!(finished, Finished::Up);
    assert_eq!(
        std::fs::read(cloud.at("/Channels/Dawn Chorus/2026-12/Harbour.webp")).unwrap(),
        b"smaller"
    );
    assert!(
        !cloud
            .at("/Channels/Dawn Chorus/2026-12/Harbour.jpg")
            .exists(),
        "the copy replaced is gone"
    );
    assert_eq!(place.standing("2026-12/Harbour.webp"), Some(Standing::Up));
    assert_eq!(
        place.standing("2026-12/Harbour.jpg"),
        None,
        "the picture it was is known no longer"
    );
}

/// A replacement whose new copy cannot go up takes nothing away: the copy
/// of the picture it was stays in the cloud.
#[test]
fn a_replacement_that_cannot_send_keeps_the_old_copy() {
    let place = place();
    let cloud = FolderCloud::new();
    place.lay("2026-12/Harbour.jpg", b"a large picture");
    place.ask("2026-12/Harbour.jpg", Direction::Up, false);
    place.carry_next(&cloud, Freed::Delete).unwrap();

    queue::ask_replace(
        &place.conn,
        &place.profile_id,
        "2026-12/Harbour.webp",
        "2026-12/Harbour.jpg",
        7,
        None,
        AT,
    )
    .unwrap();

    assert!(place.carry_next(&cloud, Freed::Delete).is_err());
    assert!(
        cloud
            .at("/Channels/Dawn Chorus/2026-12/Harbour.jpg")
            .exists()
    );
    assert!(
        record::get(
            &place.conn,
            &place.profile_id,
            &key_of("2026-12/Harbour.jpg")
        )
        .unwrap()
        .is_some()
    );
}
