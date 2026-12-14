//! The space's way with files (v0.191): where a file lands, what it is
//! called, whether it is copied or moved, what a file the space already has
//! becomes, and which names no list shows.

use super::*;
use crate::actions::asset::{Twin, bring};
use crate::duplicates::{Scope, find};
use crate::profile::config::{Bringing, DuplicatesAction, DuplicatesScope, FilesConfig};

impl Place {
    /// Change the space's way with files.
    fn files(&self, change: impl FnOnce(&mut FilesConfig)) {
        let mut config = crate::profile::config_for(&self.conn, &self.profile_id).unwrap();
        let mut files = config.files();
        change(&mut files);
        config.files = Some(files);
        crate::profile::update_config(&self.conn, &self.profile_id, &config).unwrap();
    }

    /// Another work of the space, its folder made.
    fn other(&self, title: &str) -> Work {
        let work = fixtures::video(&self.conn, &self.profile_id, title);
        let config = crate::profile::config_for(&self.conn, &self.profile_id).unwrap();
        folder::ensure(&self.conn, &config, &work).unwrap();
        work
    }

    /// A file brought into `work` as a person brings one, with what they
    /// chose when the space asked.
    fn bring(&self, work: &Work, source: &Path, twin: Option<Twin>) -> Result<Asset> {
        bring(
            &self.conn,
            &self.media,
            &source.to_string_lossy(),
            NewAsset {
                work_id: Some(work.id.clone()),
                ..NewAsset::default()
            },
            twin,
        )
    }

    /// Where a file lies inside the work's folder, `/` between the steps.
    fn inside(&self, asset: &Asset) -> String {
        Path::new(&asset.path)
            .strip_prefix(&self.folder)
            .unwrap_or_else(|_| panic!("{} lies in the work's folder", asset.path))
            .components()
            .map(|step| step.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/")
    }
}

/// The space says where a file of each role lands and what it is called: a
/// candidate in a folder of its own, a clip and a sound by what they are,
/// each named by the template with the first number free. A step that
/// climbs out of the work's folder is passed over.
#[test]
fn a_file_lands_where_the_space_says_named_as_it_says() {
    let at = place();
    at.files(|files| {
        files.naming.by_template = true;
        files.naming.language = Some("en".into());
        files.subfolders.candidate = "covers/maybe".into();
        files.subfolders.video = "clips".into();
        files.subfolders.audio = "../sound".into();
    });
    let first = at.attach(&at.download("img_7fc71227.png"), asset::CANDIDATE);
    let second = at.attach(&at.download("img_8ad02b13.png"), asset::CANDIDATE);
    let clip = at.attach(&at.download("take.mp4"), "attachment");
    let sound = at.attach(&at.download("take.wav"), "attachment");
    assert_eq!(at.inside(&first), "covers/maybe/Dawn - candidate 01.png");
    assert_eq!(at.inside(&second), "covers/maybe/Dawn - candidate 02.png");
    assert_eq!(at.inside(&clip), "clips/Dawn - video 01.mp4");
    assert_eq!(at.inside(&sound), "sound/Dawn - audio 01.wav");
    assert_eq!(
        first.original_name.as_deref(),
        Some("img_7fc71227.png"),
        "the name it came with is kept on its record"
    );

    // By the name it came with, a generator's tail taken off.
    at.files(|files| files.naming.by_template = false);
    let kept = at.attach(&at.download("dusk_9be1c4d2.png"), asset::CANDIDATE);
    assert_eq!(at.inside(&kept), "covers/maybe/dusk.png");
}

/// Where the space moves what it brings, a file leaves where it was. A file
/// a record names stays where it is, and a copy comes in.
#[test]
fn a_file_is_moved_in_where_the_space_moves() {
    let at = place();
    at.files(|files| files.bring = Bringing::Move);
    let take = at.download("take.wav");
    let moved = at.attach(&take, "attachment");
    assert!(!take.exists(), "it left where it was");
    assert!(Path::new(&moved.path).is_file());

    // A card's picture lies in the space's own media/, named by its record.
    let card = fixtures::card(&at.conn, &at.profile_id, "character", "Mara");
    let picture = crate::actions::asset::attach(
        &at.conn,
        &at.media,
        &at.download("mara.png").to_string_lossy(),
        NewAsset {
            note_id: Some(card.id),
            ..NewAsset::default()
        },
    )
    .unwrap();
    let copied = at.attach(Path::new(&picture.path), asset::CANDIDATE);
    assert!(
        Path::new(&picture.path).is_file(),
        "the card keeps its picture"
    );
    assert!(Path::new(&copied.path).is_file());
}

/// Where the space looks for its files everywhere, a file of another work
/// is refused, asked about or linked in, as the space says; what the person
/// chose when asked is done.
#[test]
fn a_file_of_another_work_is_refused_asked_or_linked() {
    let at = place();
    let dusk = at.other("Dusk");
    let backdrop = at.download("backdrop.png");
    let theirs = at.bring(&dusk, &backdrop, None).unwrap();
    let identity_of = |path: &str| crate::file_index::identity(Path::new(path));

    // Looking at the work alone, the file is the work's first.
    let alone = at.other("Alone");
    let copy = at.bring(&alone, &backdrop, None).unwrap();
    assert_ne!(identity_of(&copy.path), identity_of(&theirs.path));

    let refusal = |error: crate::error::Error| {
        let refusal = error.refusal().expect("refused").clone();
        (refusal.code, refusal.params.get("ask").cloned())
    };
    at.files(|files| {
        files.duplicates.scope = DuplicatesScope::Space;
        files.duplicates.action = DuplicatesAction::Skip;
    });
    let skipped = at.bring(&at.work, &backdrop, None).unwrap_err();
    assert_eq!(
        refusal(skipped),
        ("asset.alreadyInSpace", Some(serde_json::json!(false)))
    );
    at.files(|files| files.duplicates.action = DuplicatesAction::Ask);
    let asked = at.bring(&at.work, &backdrop, None).unwrap_err();
    assert_eq!(
        refusal(asked),
        ("asset.alreadyInSpace", Some(serde_json::json!(true)))
    );

    // Asked, the person chose a link: one file, a name in each folder.
    let linked = at.bring(&at.work, &backdrop, Some(Twin::Link)).unwrap();
    assert!(Path::new(&linked.path).starts_with(&at.folder));
    let held = [&theirs, &copy].map(|one| identity_of(&one.path));
    assert!(held.contains(&identity_of(&linked.path)), "{held:?}");
    // The work has it now, and says so - asking, as the space asks.
    let again = at.bring(&at.work, &backdrop, None).unwrap_err();
    assert_eq!(
        refusal(again),
        ("asset.alreadyThere", Some(serde_json::json!(true)))
    );
    // Asked again, the person chose a copy.
    let twin = at.bring(&at.work, &backdrop, Some(Twin::Copy)).unwrap();
    assert!(
        !held.contains(&identity_of(&twin.path)),
        "a file of its own"
    );

    // Where the space links, nothing is asked: the new name is one more of
    // a file the space holds, and no bytes are added.
    at.files(|files| files.duplicates.action = DuplicatesAction::Link);
    let noon = at.other("Noon");
    let shared = at.bring(&noon, &backdrop, None).unwrap();
    let held = [&theirs, &copy, &twin].map(|one| identity_of(&one.path));
    assert!(held.contains(&identity_of(&shared.path)), "{held:?}");
    assert_eq!(
        shared.original_name.as_deref(),
        Some("backdrop.png"),
        "named as the file brought"
    );
}

/// What the space hides no list shows and no reading for duplicates reads;
/// a mask taken away shows it again.
#[test]
fn what_the_space_hides_no_list_shows() {
    let at = place();
    at.lay("raw/take.wav", b"take");
    at.lay("raw/take.alignment.json", b"{}");
    at.lay("raw/again.alignment.json", b"{}");
    at.lay("raw/clip.mp4.part", b"part");
    let names = || {
        let mut names: Vec<String> = at
            .listed()
            .files
            .into_iter()
            .map(|file| file.name)
            .collect();
        names.sort();
        names
    };
    assert_eq!(names(), ["take.wav"]);
    let space = Scope::Space(at.profile_id.clone());
    let read = find(|| &at.conn, &space, &|_| {}).unwrap();
    assert!(read.groups.is_empty(), "{:?}", read.groups);

    at.files(|files| files.hidden.clear());
    assert_eq!(
        names(),
        [
            "again.alignment.json",
            "clip.mp4.part",
            "take.alignment.json",
            "take.wav"
        ]
    );
    let read = find(|| &at.conn, &space, &|_| {}).unwrap();
    assert_eq!(read.groups.len(), 1, "the two alignments are one content");
}

/// The files of a work's folder are named again by the template as shown:
/// a file named by it already keeps its name and its number, the finished
/// file keeps the name its rule found it by, and the records follow. One
/// undo gives every name back; a plan the folder no longer bears is refused
/// with nothing renamed.
#[test]
fn a_works_files_are_named_again_by_the_template() {
    let at = place();
    at.files(|files| {
        files.naming.by_template = true;
        files.naming.language = Some("en".into());
    });
    let still = at.lay("images/IMG_7fc71227.png", b"one");
    let named = at.lay("images/Dawn - picture 01.png", b"two");
    let take = at.lay("raw/take.wav", b"three");
    let finished = at.lay("final.mp4", b"four");
    let record = at.attach(&still, asset::CANDIDATE);

    let plan = crate::naming::plan::for_work(&at.conn, &at.work).unwrap();
    let shown: Vec<(&str, &str)> = plan
        .iter()
        .map(|one| (one.from_relative.as_str(), one.to_relative.as_str()))
        .collect();
    assert_eq!(
        shown,
        [
            ("images/IMG_7fc71227.png", "images/Dawn - candidate 01.png"),
            ("raw/take.wav", "raw/Dawn - audio 01.wav"),
        ]
    );

    let renamed = crate::actions::file::rename_by_template(&at.conn, &at.work.id, &plan).unwrap();
    assert_eq!(renamed, 2);
    let row = crate::asset::get(&at.conn, &record.id).unwrap().unwrap();
    assert!(
        row.path.ends_with("Dawn - candidate 01.png"),
        "{}",
        row.path
    );
    assert_eq!(
        row.original_name.as_deref(),
        Some("IMG_7fc71227.png"),
        "the name it came with stays on its record"
    );
    assert!(!still.exists() && !take.exists());
    assert!(at.folder.join("raw").join("Dawn - audio 01.wav").is_file());
    assert!(named.is_file() && finished.is_file(), "left as they were");
    assert!(
        crate::naming::plan::for_work(&at.conn, &at.work)
            .unwrap()
            .is_empty(),
        "named, nothing is left to name"
    );

    let offer = crate::undo::last(&at.conn).unwrap().expect("offered");
    assert_eq!(offer.action, "undo.file.renameAll");
    crate::undo::undo(&at.conn, &offer.operation_id).unwrap();
    assert!(still.is_file() && take.is_file());
    let row = crate::asset::get(&at.conn, &record.id).unwrap().unwrap();
    assert!(folder::same_place(Path::new(&row.path), &still));

    // Something took a name the plan gives: nothing is renamed.
    let plan = crate::naming::plan::for_work(&at.conn, &at.work).unwrap();
    std::fs::write(at.folder.join("raw").join("Dawn - audio 01.wav"), b"other").unwrap();
    let refused =
        crate::actions::file::rename_by_template(&at.conn, &at.work.id, &plan).unwrap_err();
    assert_eq!(refused.refusal().map(|r| r.code), Some("folder.nameTaken"));
    assert!(still.is_file() && take.is_file());
}

/// A work's files are not named again where there is no template to name
/// them by, or where the folder is shared by several works and names each
/// file after the work that has it: refused, not "nothing to rename".
#[test]
fn a_plan_is_refused_without_a_template_or_in_a_shared_folder() {
    let at = place();
    at.lay("raw/take.wav", b"one");
    let refused = |at: &Place| {
        crate::naming::plan::for_work(&at.conn, &at.work)
            .unwrap_err()
            .refusal()
            .map(|refusal| refusal.code)
    };
    // `place` keeps the names files come with.
    assert_eq!(refused(&at), Some("naming.noTemplate"));

    at.files(|files| files.naming.by_template = true);
    let mut config = crate::profile::config_for(&at.conn, &at.profile_id).unwrap();
    let video = config
        .work_kinds
        .iter_mut()
        .find(|kind| kind.key == "video")
        .expect("a video kind");
    video.folder = Some("videos/all".into());
    video.files_named = Some("{title}".into());
    crate::profile::update_config(&at.conn, &at.profile_id, &config).unwrap();
    assert_eq!(refused(&at), Some("naming.sharedFolder"));
}
