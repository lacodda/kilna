use std::path::{Path, PathBuf};

use super::*;
use crate::asset::{self, Asset, NewAsset};
use crate::fixtures;
use crate::work::Work;

/// A workspace on disk with a media folder, a video with its folder made,
/// and a recycle bin of the test's own.
struct Place {
    conn: Connection,
    profile_id: String,
    media: PathBuf,
    root: PathBuf,
    folder: PathBuf,
    work: Work,
    bin: tempfile::TempDir,
    _space: tempfile::TempDir,
    _root: tempfile::TempDir,
    outside: tempfile::TempDir,
}

fn place() -> Place {
    let (conn, profile_id, space) = fixtures::workspace_on_disk();
    let media = crate::state::media_dir_of(&conn).unwrap();
    std::fs::create_dir_all(&media).unwrap();
    let root = tempfile::tempdir().unwrap();
    folder::set_root(
        &conn,
        &profile_id,
        Some(&root.path().to_string_lossy()),
        "2030-01-01T00:00:00.000Z",
    )
    .unwrap();
    let work = fixtures::video(&conn, &profile_id, "Dawn");
    let config = crate::profile::config_for(&conn, &profile_id).unwrap();
    let made = folder::ensure(&conn, &config, &work).unwrap();
    Place {
        conn,
        profile_id,
        media,
        root: root.path().to_path_buf(),
        folder: PathBuf::from(made.path.expect("a video's folder is named")),
        work,
        bin: tempfile::tempdir().unwrap(),
        _space: space,
        _root: root,
        outside: tempfile::tempdir().unwrap(),
    }
}

impl Place {
    /// A file `relative` below `dir`, holding `body`.
    fn lay_in(dir: &Path, relative: &str, body: &[u8]) -> PathBuf {
        let path = relative
            .split('/')
            .fold(dir.to_path_buf(), |path, step| path.join(step));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, body).unwrap();
        path
    }

    fn lay(&self, relative: &str, body: &[u8]) -> PathBuf {
        Self::lay_in(&self.folder, relative, body)
    }

    fn attach(&self, source: &Path, kind: &str) -> Asset {
        crate::actions::asset::attach(
            &self.conn,
            &self.media,
            &source.to_string_lossy(),
            NewAsset {
                work_id: Some(self.work.id.clone()),
                kind: Some(kind.to_owned()),
                ..NewAsset::default()
            },
        )
        .unwrap()
    }

    fn bring(&self, source: &Path, kind: &str) -> crate::error::Result<Asset> {
        crate::actions::asset::bring(
            &self.conn,
            &self.media,
            &source.to_string_lossy(),
            NewAsset {
                work_id: Some(self.work.id.clone()),
                kind: Some(kind.to_owned()),
                ..NewAsset::default()
            },
            None,
        )
    }

    fn find(&self, scope: &Scope) -> Duplicates {
        find(|| &self.conn, scope, &|_| {}).unwrap()
    }

    /// Merge into the test's own recycle bin: each file moved there under a
    /// number, so that it can be brought back.
    fn merge(
        &self,
        keep: &Path,
        drop: &[&Path],
    ) -> crate::error::Result<crate::actions::file::Merged> {
        let sets = [crate::actions::file::MergeSet {
            keep: keep.to_string_lossy().into_owned(),
            drop: drop
                .iter()
                .map(|path| path.to_string_lossy().into_owned())
                .collect(),
        }];
        let bin = self.bin.path().to_path_buf();
        crate::actions::file::merge_with(&self.conn, &sets, |path| {
            let at = std::fs::read_dir(&bin).map_err(|e| e.to_string())?.count();
            std::fs::rename(path, bin.join(at.to_string())).map_err(|e| e.to_string())
        })
    }
}

fn names(group: &DuplicateGroup) -> Vec<String> {
    let mut names: Vec<String> = group
        .files
        .iter()
        .map(|file| {
            Path::new(&file.path)
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    names
}

/// The same bytes under two names are one content held twice; a hard link
/// is one file with two names, and no duplicate; a file of the same size
/// and other bytes is a file of its own.
#[test]
fn a_work_holds_a_file_twice_under_two_names() {
    let at = place();
    let first = at.lay("images/still.png", b"the same picture");
    at.lay("raw/still (2).png", b"the same picture");
    at.lay("raw/other.png", b"another picture!");
    std::fs::hard_link(&first, at.folder.join("still-link.png")).unwrap();

    let found = at.find(&Scope::Work(at.work.id.clone()));
    assert_eq!(found.groups.len(), 1, "{:?}", found.groups);
    let group = &found.groups[0];
    assert_eq!(group.files.len(), 2);
    assert_eq!(group.size, 16);
    assert_eq!(found.wasted, 16);
    // The hard link goes with one of the two names, not as a third copy.
    let linked: usize = group.files.iter().map(|file| file.also.len()).sum();
    assert_eq!(linked, 1);
    assert!(names(group).iter().any(|name| name == "still (2).png"));
}

/// The whole media folder is read, and a file the space records outside
/// it - a copy in its own `media/` - with it. The name kept by default is
/// the one the space records as the cover.
#[test]
fn the_space_is_read_whole_and_the_cover_is_kept() {
    let at = place();
    let shared = Place::lay_in(
        &at.root,
        "_shared/_Characters/cat.png",
        b"a cat, drawn once",
    );
    let cover = at.attach(
        &at.lay("images/cat.png", b"a cat, drawn once"),
        asset::COVER,
    );
    let kept = Place::lay_in(at.outside.path(), "cat copy.png", b"a cat, drawn once");
    at.attach(&kept, asset::CANDIDATE);

    let found = at.find(&Scope::Space(at.profile_id.clone()));
    assert_eq!(found.groups.len(), 1, "{:?}", found.groups);
    let group = &found.groups[0];
    assert_eq!(group.files.len(), 3, "{:?}", group.files);
    let keep = &group.files[group.keep];
    assert!(
        folder::same_place(Path::new(&keep.path), Path::new(&cover.path)),
        "the cover is kept: {keep:?}"
    );
    assert_eq!(keep.records[0].title.as_deref(), Some("Dawn"));
    assert!(
        group
            .files
            .iter()
            .any(|file| folder::same_place(Path::new(&file.path), &shared))
    );
    // Read whole, so the next reading has every digest it needs kept.
    let kept_digests: i64 = at
        .conn
        .query_row(
            "SELECT COUNT(*) FROM file_index WHERE sha256 IS NOT NULL",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(kept_digests, 3);
}

/// Kept one, the others go to the bin, and every row that named them names
/// the one kept; an undo points them back once the files are back.
#[test]
fn a_merge_keeps_one_and_points_the_records_at_it() {
    let at = place();
    let keep = at.lay("images/still.png", b"the same picture");
    let twin = at.lay("raw/still (2).png", b"the same picture");
    let candidate = at.attach(&twin, asset::CANDIDATE);

    let merged = at.merge(&keep, &[&twin]).unwrap();
    assert_eq!((merged.binned, merged.freed), (1, 16));
    assert!(!twin.exists());
    let moved = asset::get(&at.conn, &candidate.id).unwrap().unwrap();
    assert!(folder::same_place(Path::new(&moved.path), &keep));
    assert!(at.find(&Scope::Work(at.work.id.clone())).groups.is_empty());

    // The test's bin is none the system knows: the undo says which file it
    // could not take out of it.
    let offer = crate::undo::last(&at.conn)
        .unwrap()
        .expect("the merge is offered");
    let refused = crate::undo::undo(&at.conn, &offer.operation_id).unwrap_err();
    assert!(
        matches!(&refused, crate::error::Error::Refused(refusal) if refusal.code == "undo.notInTheBin"),
        "{refused:?}"
    );
    // Brought back, the undo points the record at it again.
    std::fs::rename(at.bin.path().join("0"), &twin).unwrap();
    crate::undo::undo(&at.conn, &offer.operation_id).unwrap();
    let back = asset::get(&at.conn, &candidate.id).unwrap().unwrap();
    assert!(folder::same_place(Path::new(&back.path), &twin));
}

/// A file written since the reading that found it is no duplicate any
/// more, and nothing moves.
#[test]
fn a_merge_refuses_a_file_that_is_not_the_same_now() {
    let at = place();
    let keep = at.lay("a.png", b"one picture");
    let other = at.lay("b.png", b"another one");
    let refused = at.merge(&keep, &[&other]).unwrap_err();
    assert!(
        matches!(&refused, crate::error::Error::Refused(refusal) if refusal.code == "file.notTheSame"),
        "{refused:?}"
    );
    assert!(other.exists());
}

/// A file the work already has is not brought in again under another name;
/// brought as the cover, it is worn where it lies.
#[test]
fn a_file_the_work_has_is_not_brought_in_twice() {
    let at = place();
    at.lay("raw/take.wav", b"the take");
    let download = Place::lay_in(at.outside.path(), "take (1).wav", b"the take");

    let refused = at.bring(&download, "attachment").unwrap_err();
    match &refused {
        crate::error::Error::Refused(refusal) => {
            assert_eq!(refusal.code, "asset.alreadyThere");
        }
        other => panic!("{other:?}"),
    }
    assert!(!at.folder.join("raw").join("take (1).wav").exists());

    let picture = at.lay("images/still.png", b"a still");
    let again = Place::lay_in(at.outside.path(), "still.png", b"a still");
    let worn = at.bring(&again, asset::COVER).unwrap();
    assert_eq!(worn.kind, asset::COVER);
    assert!(folder::same_place(Path::new(&worn.path), &picture));

    // Brought as a still, a picture of the folder is one where it lies;
    // brought as a still again, it is refused.
    let framed = at.bring(&again, crate::scene_frame::FRAME).unwrap();
    assert!(folder::same_place(Path::new(&framed.path), &picture));
    assert_eq!(framed.kind, crate::scene_frame::FRAME);
    let refused = at.bring(&again, crate::scene_frame::FRAME).unwrap_err();
    assert!(
        matches!(&refused, crate::error::Error::Refused(refusal) if refusal.code == "asset.alreadyThere"),
        "{refused:?}"
    );
    let images: Vec<_> = std::fs::read_dir(at.folder.join("images"))
        .unwrap()
        .collect();
    assert_eq!(images.len(), 1, "nothing was copied");

    // Something new is brought in as before.
    let new = Place::lay_in(at.outside.path(), "new.wav", b"a new take");
    assert!(at.bring(&new, "attachment").is_ok());
}

/// A still the work's folder already holds is hung on a scene where it
/// lies, and hung there twice it is refused - the folder keeps one copy.
#[test]
fn a_scene_hangs_the_picture_the_folder_holds() {
    let at = place();
    let picture = at.lay("images/shot.png", b"a shot of the sea");
    let scene = crate::scene::create(
        &at.conn,
        &at.profile_id,
        crate::scene::NewScene {
            work_id: at.work.id.clone(),
            ..crate::scene::NewScene::default()
        },
    )
    .unwrap();
    let download = Place::lay_in(at.outside.path(), "shot (1).png", b"a shot of the sea");
    let source = download.to_string_lossy().into_owned();

    let hung = crate::actions::scene::attach_frame(
        &at.conn,
        &at.media,
        &scene.id,
        crate::scene_frame::FRAME,
        &source,
    )
    .unwrap();
    assert!(folder::same_place(Path::new(&hung.path), &picture));
    let refused = crate::actions::scene::paste_frame(
        &at.conn,
        &at.media,
        &scene.id,
        crate::scene_frame::FRAME,
        b"a shot of the sea",
        "pasted.png",
    )
    .unwrap_err();
    assert!(
        matches!(&refused, crate::error::Error::Refused(refusal) if refusal.code == "asset.alreadyThere"),
        "{refused:?}"
    );
    let images: Vec<_> = std::fs::read_dir(at.folder.join("images"))
        .unwrap()
        .collect();
    assert_eq!(images.len(), 1, "nothing was copied");
}

/// A generator asked twice can give the same picture back: it is kept once.
#[test]
fn a_generators_picture_is_kept_once() {
    let at = place();
    let first = Place::lay_in(at.outside.path(), "made-1.png", b"a made picture");
    let again = Place::lay_in(at.outside.path(), "made-2.png", b"a made picture");
    let keep = |path: &Path| {
        crate::actions::plugin::keep_picture(
            &at.conn,
            &at.media,
            &at.work.id,
            &path.to_string_lossy(),
        )
        .unwrap()
    };
    assert!(keep(&first));
    assert!(!keep(&again), "the work has it already");
    let candidates = asset::for_work(&at.conn, &at.work.id).unwrap();
    assert_eq!(candidates.len(), 1);
}

/// A file chosen where it lies under the media folder is recorded as it is,
/// not as the twin of it the work also holds: nothing is copied either way.
#[test]
fn a_file_chosen_in_the_folder_is_itself() {
    let at = place();
    at.lay("images/still.png", b"the same picture");
    let twin = at.lay("raw/still (2).png", b"the same picture");
    let recorded = at.bring(&twin, asset::CANDIDATE).unwrap();
    assert!(folder::same_place(Path::new(&recorded.path), &twin));
}

/// A file let go of goes with every name it has: a hard link left behind
/// would keep its bytes on the disk, and free nothing. A record naming the
/// link names the file kept.
#[test]
fn a_merge_lets_go_of_every_name_of_a_file() {
    let at = place();
    let keep = at.lay("raw/still.png", b"the same picture");
    let twin = at.lay("images/still (2).png", b"the same picture");
    let link = at.folder.join("still-link.png");
    std::fs::hard_link(&twin, &link).unwrap();
    let candidate = at.bring(&link, asset::CANDIDATE).unwrap();

    let found = at.find(&Scope::Work(at.work.id.clone()));
    let group = &found.groups[0];
    let held = group
        .files
        .iter()
        .find(|file| !folder::same_place(Path::new(&file.path), &keep))
        .unwrap();
    assert_eq!(
        held.records.len(),
        1,
        "the link's record goes with its file"
    );

    let merged = at.merge(&keep, &[&twin, &link]).unwrap();
    assert!(!twin.exists() && !link.exists());
    assert_eq!(
        (merged.binned, merged.freed),
        (2, 16),
        "two names of one file free its bytes once"
    );
    let moved = asset::get(&at.conn, &candidate.id).unwrap().unwrap();
    assert!(folder::same_place(Path::new(&moved.path), &keep));
}

/// A name let go of while another name of the same file stays frees
/// nothing: the bytes are still on the disk under the name kept.
#[test]
fn a_name_let_go_of_beside_another_frees_nothing() {
    let at = place();
    let keep = at.lay("raw/still.png", b"the same picture");
    let twin = at.lay("images/still (2).png", b"the same picture");
    let link = at.folder.join("still-link.png");
    std::fs::hard_link(&twin, &link).unwrap();

    let merged = at.merge(&keep, &[&twin]).unwrap();
    assert_eq!((merged.binned, merged.freed), (1, 0));
    assert!(link.is_file(), "the other name stays");
}
