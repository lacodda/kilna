use super::*;
use crate::asset::NewAsset;
use crate::fixtures;

/// A workspace on disk with a media folder, and a video whose folder is
/// made: what the Files tab of a work with files lists.
struct Place {
    conn: Connection,
    profile_id: String,
    media: PathBuf,
    folder: PathBuf,
    work: Work,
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
    fixtures::keep_names(&conn, &profile_id);
    let work = fixtures::video(&conn, &profile_id, "Dawn");
    let config = crate::profile::config_for(&conn, &profile_id).unwrap();
    let made = folder::ensure(&conn, &config, &work).unwrap();
    let folder = PathBuf::from(made.path.expect("a video's folder is named"));
    Place {
        conn,
        profile_id,
        media,
        folder,
        work,
        _space: space,
        _root: root,
        outside: tempfile::tempdir().unwrap(),
    }
}

impl Place {
    /// A file of the work's folder, `relative` inside it, holding `body`.
    fn lay(&self, relative: &str, body: &[u8]) -> PathBuf {
        let path = relative
            .split('/')
            .fold(self.folder.clone(), |path, step| path.join(step));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, body).unwrap();
        path
    }

    /// A file outside every folder kilna knows, as a download is.
    fn download(&self, name: &str) -> PathBuf {
        let path = self.outside.path().join(name);
        std::fs::write(&path, name.as_bytes()).unwrap();
        path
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

    fn listed(&self) -> WorkFiles {
        let work = crate::work::get(&self.conn, &self.work.id)
            .unwrap()
            .unwrap();
        let config = crate::profile::config_for(&self.conn, &self.profile_id).unwrap();
        of_work(&self.conn, &config, &work).unwrap()
    }

    fn named(&self, name: &str) -> WorkFile {
        self.listed()
            .files
            .into_iter()
            .find(|file| file.name == name)
            .unwrap_or_else(|| panic!("{name} is listed"))
    }
}

/// The folder's files and the recorded ones are one list: a file attached
/// in the folder stands once, where it lies, with its role; a file of the
/// folder nothing records stands beside it.
#[test]
fn a_works_files_are_one_list_wherever_they_lie() {
    let at = place();
    at.lay("raw/take 1.wav", b"first take");
    let candidate = at.attach(&at.download("variant.png"), asset::CANDIDATE);

    let listed = at.listed();
    assert_eq!(listed.folder.state, FolderState::Found);
    assert!(listed.folder.files.is_empty(), "the files are in the list");
    assert_eq!(listed.files.len(), 2, "{:?}", listed.files);

    let take = at.named("take 1.wav");
    assert_eq!(take.lies, Lies::Folder);
    assert_eq!(take.relative.as_deref(), Some("raw/take 1.wav"));
    assert!(take.asset.is_none());
    assert!(take.roles.is_empty());

    let picture = at.named("variant.png");
    assert_eq!(
        picture.key, candidate.id,
        "a recorded file goes by its record"
    );
    assert_eq!(picture.lies, Lies::Folder);
    assert_eq!(picture.relative.as_deref(), Some("candidates/variant.png"));
    assert_eq!(picture.roles, vec![FileRole::Candidate]);
    assert!(!picture.missing);
}

/// A file kilna keeps in the space's own `media/` - attached before there
/// was a media folder - is listed as lying there, under its label.
#[test]
fn a_file_of_the_spaces_own_media_is_listed_as_lying_there() {
    let (conn, profile_id, _space) = fixtures::workspace_on_disk();
    let media = crate::state::media_dir_of(&conn).unwrap();
    std::fs::create_dir_all(&media).unwrap();
    let work = fixtures::video(&conn, &profile_id, "Dawn");
    let outside = tempfile::tempdir().unwrap();
    let kept = crate::actions::asset::attach(
        &conn,
        &media,
        &fixtures::file(outside.path(), "still.png").to_string_lossy(),
        NewAsset {
            work_id: Some(work.id.clone()),
            label: Some("Opening still".into()),
            ..NewAsset::default()
        },
    )
    .unwrap();

    let config = crate::profile::config_for(&conn, &profile_id).unwrap();
    let listed = of_work(&conn, &config, &work).unwrap();
    assert_eq!(listed.folder.state, FolderState::NoRoot);
    assert_eq!(listed.files.len(), 1);
    let file = &listed.files[0];
    assert_eq!(file.key, kept.id);
    assert_eq!(file.lies, Lies::Media);
    assert_eq!(file.name, "Opening still");
    assert!(file.relative.is_none());
}

/// Two names of one file - a hard link - are one entry, the other name said
/// beside it; a file of the same size with other bytes is a file of its own.
#[test]
fn hard_links_of_one_file_are_one_entry() {
    let at = place();
    let clip = at.lay("clip.mp4", b"the same bytes");
    let linked = at.folder.join("v1").join("video");
    std::fs::create_dir_all(&linked).unwrap();
    std::fs::hard_link(&clip, linked.join("clip.mp4")).unwrap();
    at.lay("v2/clip.mp4", b"other  bytes!!");

    let listed = at.listed();
    assert_eq!(listed.files.len(), 2, "{:?}", listed.files);
    let one = listed
        .files
        .iter()
        .find(|file| file.relative.as_deref() == Some("clip.mp4"))
        .expect("the first name stands");
    assert_eq!(one.also, vec!["v1/video/clip.mp4".to_owned()]);
    let other = listed
        .files
        .iter()
        .find(|file| file.relative.as_deref() == Some("v2/clip.mp4"))
        .expect("a file of the same size is listed");
    assert!(other.also.is_empty());
    assert_eq!(count(&at.conn, &at.work.id).unwrap(), 2);
}

/// A recorded file whose other name lies in the folder is one entry too,
/// under its record.
#[test]
fn a_record_and_a_hard_link_of_its_file_are_one_entry() {
    let at = place();
    let still = at.lay("images/still.png", b"a still");
    let record = at.attach(&still, asset::CANDIDATE);
    std::fs::hard_link(&still, at.folder.join("still.png")).unwrap();

    let listed = at.listed();
    assert_eq!(listed.files.len(), 1, "{:?}", listed.files);
    assert_eq!(listed.files[0].key, record.id);
    assert_eq!(listed.files[0].also, vec!["still.png".to_owned()]);
}

/// A record whose file is not there stands as missing; a file called what it
/// was called, but for the ` (2)` of a copy, is offered as what it is now,
/// the same name first.
#[test]
fn a_missing_file_is_listed_and_found_again_by_its_name() {
    let at = place();
    let take = at.lay("raw/Take (2).wav", b"take");
    let record = at.attach(&take, "attachment");
    std::fs::remove_file(&take).unwrap();
    at.lay("raw/take.wav", b"take");
    at.lay("mix/Take (3).wav", b"another");
    at.lay("mix/take (2).wav", b"other");
    at.lay("raw/take.mp3", b"not a wav");

    let listed = at.listed();
    let missing = listed
        .files
        .iter()
        .find(|file| file.key == record.id)
        .expect("the record is listed");
    assert!(missing.missing);
    assert_eq!(missing.size, 0);

    let config = crate::profile::config_for(&at.conn, &at.profile_id).unwrap();
    let found = found_again(&at.conn, &config, &at.work, &record.id).unwrap();
    let relatives: Vec<&str> = found.iter().map(|file| file.relative.as_str()).collect();
    // The same name first, wherever it lies; then the same folder; then
    // the rest.
    assert_eq!(
        relatives,
        vec!["mix/take (2).wav", "raw/take.wav", "mix/Take (3).wav"]
    );
}

/// The file the work is finished as says so.
#[test]
fn the_finished_file_is_marked() {
    let at = place();
    at.lay("final.mp4", b"render");
    crate::actions::work::update(
        &at.conn,
        &at.work.id,
        crate::work::WorkPatch {
            file: Some(Some("final.mp4".into())),
            ..Default::default()
        },
    )
    .unwrap();

    assert_eq!(at.named("final.mp4").roles, vec![FileRole::Finished]);
}

/// The tab's number is the list's: a folder of three takes and one record
/// is four files, where it was one.
#[test]
fn the_tab_counts_every_file() {
    let at = place();
    for take in ["a.wav", "b.wav", "c.wav"] {
        at.lay(&format!("raw/{take}"), take.as_bytes());
    }
    at.attach(&at.download("cover.png"), asset::COVER);
    assert_eq!(crate::card::counts(&at.conn, &at.work.id).unwrap().files, 4);
}

#[test]
fn a_copys_number_is_not_part_of_the_name() {
    assert_eq!(base_of("Take (2).WAV"), ("take".into(), "wav".into()));
    assert_eq!(base_of("take.wav"), ("take".into(), "wav".into()));
    assert_eq!(
        base_of("Mix (final).wav"),
        ("mix (final)".into(), "wav".into())
    );
    assert_eq!(base_of("notes"), ("notes".into(), String::new()));
    assert_eq!(base_of(".hidden"), (".hidden".into(), String::new()));
}

// The gestures on the list's files.

/// A recorded file of the folder is renamed on disk; its row follows and is
/// known by the new name, its label let go of; an undo gives everything back.
#[test]
fn a_recorded_file_is_renamed_on_disk_and_taken_back() {
    let at = place();
    let still = at.lay("images/still.png", b"a still");
    let record = at.attach(&still, asset::CANDIDATE);
    crate::asset::set_label(&at.conn, &record.id, Some("Old label")).unwrap();

    let renamed = crate::actions::file::rename(
        &at.conn,
        &at.work.id,
        &still.to_string_lossy(),
        "opening.png",
    )
    .unwrap();
    let now = at.folder.join("images").join("opening.png");
    assert!(folder::same_place(Path::new(&renamed), &now));
    assert!(now.is_file() && !still.exists());
    let row = crate::asset::get(&at.conn, &record.id).unwrap().unwrap();
    assert!(folder::same_place(Path::new(&row.path), &now));
    assert_eq!(row.original_name.as_deref(), Some("opening.png"));
    assert_eq!(row.label, None);

    let offer = crate::undo::last(&at.conn).unwrap().expect("offered");
    assert_eq!(offer.action, "undo.file.rename");
    crate::undo::undo(&at.conn, &offer.operation_id).unwrap();
    assert!(still.is_file() && !now.exists());
    let row = crate::asset::get(&at.conn, &record.id).unwrap().unwrap();
    assert!(folder::same_place(Path::new(&row.path), &still));
    assert_eq!(row.original_name.as_deref(), Some("still.png"));
    assert_eq!(row.label.as_deref(), Some("Old label"));
}

/// A file kilna keeps in `media/` is named by its label, not on disk; a
/// file of no folder of the work's is not renamed at all.
#[test]
fn a_rename_on_disk_is_only_for_the_works_own_files() {
    let (conn, profile_id, _space) = fixtures::workspace_on_disk();
    let media = crate::state::media_dir_of(&conn).unwrap();
    std::fs::create_dir_all(&media).unwrap();
    let work = fixtures::video(&conn, &profile_id, "Dawn");
    let outside = tempfile::tempdir().unwrap();
    let kept = crate::actions::asset::attach(
        &conn,
        &media,
        &fixtures::file(outside.path(), "still.png").to_string_lossy(),
        NewAsset {
            work_id: Some(work.id.clone()),
            ..NewAsset::default()
        },
    )
    .unwrap();

    let refused = crate::actions::file::rename(&conn, &work.id, &kept.path, "other.png");
    assert!(
        matches!(&refused, Err(Error::Refused(refusal)) if refusal.code == "file.keptInSpace"),
        "{refused:?}"
    );
    let stranger = fixtures::file(outside.path(), "stranger.png");
    let refused =
        crate::actions::file::rename(&conn, &work.id, &stranger.to_string_lossy(), "x.png");
    assert!(
        matches!(&refused, Err(Error::Refused(refusal)) if refusal.code == "folder.fileOutside"),
        "{refused:?}"
    );
    assert!(stranger.is_file());
}

/// The file the work is finished as keeps being it under its new name, and
/// one undo takes back the name and the choice together.
#[test]
fn the_finished_file_follows_its_rename() {
    let at = place();
    let render = at.lay("final.mp4", b"render");
    crate::actions::work::update(
        &at.conn,
        &at.work.id,
        crate::work::WorkPatch {
            file: Some(Some("final.mp4".into())),
            ..Default::default()
        },
    )
    .unwrap();

    crate::actions::file::rename(&at.conn, &at.work.id, &render.to_string_lossy(), "Dawn.mp4")
        .unwrap();
    let work = crate::work::get(&at.conn, &at.work.id).unwrap().unwrap();
    assert_eq!(work.file.as_deref(), Some("Dawn.mp4"));
    assert_eq!(at.named("Dawn.mp4").roles, vec![FileRole::Finished]);

    let offer = crate::undo::last(&at.conn).unwrap().expect("offered");
    assert_eq!(offer.action, "undo.file.rename");
    assert_eq!(offer.also, 1, "the choice goes back with the name");
    crate::undo::undo(&at.conn, &offer.operation_id).unwrap();
    let work = crate::work::get(&at.conn, &at.work.id).unwrap().unwrap();
    assert_eq!(work.file.as_deref(), Some("final.mp4"));
    assert!(render.is_file());
}

/// Any picture of the work can be its cover - a still, a picture attached
/// for nothing in particular - and the cover before it is a candidate.
#[test]
fn any_picture_of_the_work_can_be_its_cover() {
    let at = place();
    let first = at.attach(&at.download("first.png"), asset::COVER);
    let still = at.attach(&at.download("still.png"), "frame");
    let notes = at.attach(&at.download("notes.txt"), "attachment");

    crate::actions::asset::choose_cover(&at.conn, &still.id).unwrap();
    let kinds = |id: &str| crate::asset::get(&at.conn, id).unwrap().unwrap().kind;
    assert_eq!(kinds(&still.id), asset::COVER);
    assert_eq!(kinds(&first.id), asset::CANDIDATE);

    let refused = crate::actions::asset::choose_cover(&at.conn, &notes.id);
    assert!(
        matches!(&refused, Err(Error::Refused(refusal)) if refusal.code == "asset.notAPicture"),
        "{refused:?}"
    );

    // Taken back, the still is a still again.
    let offer = crate::undo::last(&at.conn).unwrap().expect("offered");
    crate::undo::undo(&at.conn, &offer.operation_id).unwrap();
    assert_eq!(kinds(&still.id), "frame");
    assert_eq!(kinds(&first.id), asset::COVER);
}

/// A cover attached is the one cover: the one before it is set aside as a
/// candidate, not left a cover behind the newer.
#[test]
fn a_cover_attached_sets_the_last_one_aside() {
    let at = place();
    let first = at.attach(&at.download("first.png"), asset::COVER);
    let second = at.attach(&at.download("second.png"), asset::COVER);
    let kinds = |id: &str| crate::asset::get(&at.conn, id).unwrap().unwrap().kind;
    assert_eq!(kinds(&first.id), asset::CANDIDATE);
    assert_eq!(kinds(&second.id), asset::COVER);
    assert_eq!(at.named("first.png").roles, vec![FileRole::Candidate]);
    assert_eq!(at.named("second.png").roles, vec![FileRole::Cover]);
}

/// A picture of the folder nothing records becomes the cover where it lies,
/// never copied; an undo forgets the record and leaves the file.
#[test]
fn a_picture_of_the_folder_becomes_the_cover_where_it_lies() {
    let at = place();
    let first = at.attach(&at.download("first.png"), asset::COVER);
    let still = at.lay("images/poster.png", b"poster");

    let worn = crate::actions::asset::choose_cover_file(
        &at.conn,
        &at.media,
        &at.work.id,
        &still.to_string_lossy(),
    )
    .unwrap();
    assert_eq!(worn.kind, asset::COVER);
    assert!(
        folder::same_place(Path::new(&worn.path), &still),
        "not copied"
    );
    assert_eq!(at.listed().files.len(), 2, "one entry for the poster");

    let offer = crate::undo::last(&at.conn).unwrap().expect("offered");
    assert_eq!(offer.action, "undo.asset.chooseCover");
    crate::undo::undo(&at.conn, &offer.operation_id).unwrap();
    assert!(crate::asset::get(&at.conn, &worn.id).unwrap().is_none());
    assert!(still.is_file(), "the person's file stays");
    let first = crate::asset::get(&at.conn, &first.id).unwrap().unwrap();
    assert_eq!(first.kind, asset::COVER);

    // A file of no folder of the work's is not made its cover.
    let stranger = at.download("stranger.png");
    let refused = crate::actions::asset::choose_cover_file(
        &at.conn,
        &at.media,
        &at.work.id,
        &stranger.to_string_lossy(),
    );
    assert!(refused.is_err());
}

/// A record whose file went missing is pointed at the file it is now, and
/// an undo points it back.
#[test]
fn a_missing_file_is_found_again_and_taken_back() {
    let at = place();
    let take = at.lay("raw/take (2).wav", b"take");
    let record = at.attach(&take, "attachment");
    std::fs::remove_file(&take).unwrap();
    let now = at.lay("raw/take.wav", b"take");

    let found =
        crate::actions::asset::relink(&at.conn, &record.id, &now.to_string_lossy()).unwrap();
    assert!(folder::same_place(Path::new(&found.path), &now));
    let entry = at.named("take.wav");
    assert_eq!(entry.key, record.id);
    assert!(!entry.missing);

    // Found already, it is not found again.
    let refused = crate::actions::asset::relink(&at.conn, &record.id, &now.to_string_lossy());
    assert!(refused.is_err());

    let offer = crate::undo::last(&at.conn).unwrap().expect("offered");
    assert_eq!(offer.action, "undo.asset.relink");
    crate::undo::undo(&at.conn, &offer.operation_id).unwrap();
    let row = crate::asset::get(&at.conn, &record.id).unwrap().unwrap();
    assert!(folder::same_place(Path::new(&row.path), &take));
}

mod batch;
mod rules;
