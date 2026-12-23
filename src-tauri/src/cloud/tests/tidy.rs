//! Folders left empty in the cloud, taken away (v1.25, ADR 0183).

use super::super::carry::Following;
use super::super::tidy;
use super::*;

const TAKE: &str = "2026-12/takes/first/Low Tide.wav";

fn remote(written: &str) -> String {
    format!("{FOLDER}/{written}")
}

/// Carry the one transfer that waits, and tidy after it.
fn carry_and_tidy(place: &Place, cloud: &FolderCloud) -> usize {
    let transfer = queue::next(&place.conn, &place.profile_id)
        .unwrap()
        .expect("one waits");
    let job = carry::job(
        &place.conn,
        &place.profile_id,
        &place.root,
        FOLDER,
        transfer,
    )
    .unwrap();
    let cancel = AtomicBool::new(false);
    let mut following = Following {
        cancel: &cancel,
        on_progress: &mut |_| {},
    };
    carry::carry(cloud, &job, &mut following).unwrap();
    tidy::after(cloud, &job, &mut following).unwrap()
}

/// A take the cloud holds, moved on the disk to `to`, its copy waiting.
fn moved(to: &str) -> (Place, FolderCloud) {
    let place = place();
    let cloud = FolderCloud::new();
    let from = place.lay(TAKE, b"a take");
    place.ask(TAKE, Direction::Up, false);
    place.carry_next(&cloud, Freed::Delete).unwrap();
    let to = local_of(&place.root, to);
    std::fs::create_dir_all(to.parent().unwrap()).unwrap();
    std::fs::rename(&from, &to).unwrap();
    crate::cloud::follow::moved(&place.conn, &place.profile_id, &place.root, &from, &to, AT)
        .unwrap();
    (place, cloud)
}

#[test]
fn a_move_takes_the_folders_it_empties_with_it() {
    let (place, cloud) = moved("2026-12/Low Tide.wav");

    assert_eq!(carry_and_tidy(&place, &cloud), 2);

    assert!(cloud.at(&remote("2026-12/Low Tide.wav")).is_file());
    assert!(!cloud.at(&remote("2026-12/takes")).exists());
}

#[test]
fn a_folder_with_another_file_stays() {
    let (place, cloud) = moved("2026-12/Low Tide.wav");
    std::fs::write(cloud.at(&remote("2026-12/takes/Dusk.wav")), b"another").unwrap();

    assert_eq!(carry_and_tidy(&place, &cloud), 1);

    assert!(cloud.at(&remote("2026-12/takes/Dusk.wav")).is_file());
}

#[test]
fn a_whole_branch_left_empty_goes_up_to_the_spaces_folder() {
    let (place, cloud) = moved("elsewhere/Low Tide.wav");

    assert_eq!(carry_and_tidy(&place, &cloud), 3);

    assert!(!cloud.at(&remote("2026-12")).exists());
    assert!(cloud.at(&remote("elsewhere/Low Tide.wav")).is_file());
}

#[test]
fn a_file_renamed_where_it_is_or_moved_deeper_asks_nothing() {
    for to in [
        "2026-12/takes/first/Low Tide 2.wav",
        "2026-12/takes/first/old/Low Tide.wav",
    ] {
        let (place, cloud) = moved(to);
        assert_eq!(carry_and_tidy(&place, &cloud), 0);
        assert!(cloud.at(&remote(to)).is_file());
    }
}

/// Folders emptied by moves of before: gone when the cloud is read whole -
/// but not one the disk has, empty there too, nor the space's own corner.
#[test]
fn reading_the_cloud_whole_takes_the_folders_only_it_has() {
    let place = place();
    let cloud = FolderCloud::new();
    for folder in ["old/v1/takes", "kept/old", "2026-12"] {
        std::fs::create_dir_all(cloud.at(&remote(folder))).unwrap();
    }
    let own = crate::cloud::copies::remote_dir(FOLDER);
    std::fs::create_dir_all(cloud.at(&own)).unwrap();
    std::fs::write(cloud.at(&remote("2026-12/Dusk.wav")), b"a mix").unwrap();
    std::fs::create_dir_all(place.root.join("kept")).unwrap();
    let cancel = AtomicBool::new(false);
    let mut following = Following {
        cancel: &cancel,
        on_progress: &mut |_| {},
    };
    let entries = cloud
        .list(FOLDER, following.run(std::time::Duration::from_secs(5)))
        .unwrap();

    let tidied = tidy::left(&cloud, &place.root, FOLDER, &entries, &mut following);

    assert_eq!(tidied, 4);
    assert!(!cloud.at(&remote("old")).exists());
    assert!(cloud.at(&remote("kept")).is_dir());
    assert!(!cloud.at(&remote("kept/old")).exists());
    assert!(cloud.at(&own).is_dir());
    assert!(cloud.at(&remote("2026-12/Dusk.wav")).is_file());
}
