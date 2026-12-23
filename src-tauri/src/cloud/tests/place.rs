//! A space set to another cloud, and back (v1.26, ADR 0184).

use super::super::place::{name_of, only_there, settle};
use super::*;
use crate::profile::config::ProfileConfig;

const TAKE: &str = "2026-12/Low Tide.wav";

fn set(config: &mut ProfileConfig, plugin: &str, folder: &str) {
    let mut files = config.files();
    files.cloud.plugin = (!plugin.is_empty()).then(|| plugin.to_owned());
    files.cloud.folder = folder.to_owned();
    config.files = Some(files);
}

/// A space in one cloud, a take of it up there.
fn in_one() -> (Place, ProfileConfig) {
    let place = place();
    let mut config = crate::profile::config_for(&place.conn, &place.profile_id).unwrap();
    set(&mut config, "kilna-plugin-one", FOLDER);
    assert!(!settle(&place.conn, &place.profile_id, &config).unwrap());
    place.lay(TAKE, b"a take");
    place.ask(TAKE, Direction::Up, false);
    place
        .carry_next(&FolderCloud::new(), Freed::Delete)
        .unwrap();
    assert_eq!(place.standing(TAKE), Some(Standing::Up));
    (place, config)
}

#[test]
fn a_file_is_up_only_in_the_cloud_it_went_to() {
    let (place, mut config) = in_one();
    for (plugin, folder) in [
        ("kilna-plugin-two", FOLDER),
        ("kilna-plugin-one", "/elsewhere"),
        ("", FOLDER),
    ] {
        let mut other = config.clone();
        set(&mut other, plugin, folder);
        assert!(settle(&place.conn, &place.profile_id, &other).unwrap());
        assert_eq!(place.standing(TAKE), None, "{plugin} {folder}");
    }
    // Back where it was: known again, without reading the cloud - however
    // the folder is written.
    set(&mut config, "kilna-plugin-one", "Channels/Dawn Chorus/");
    assert!(settle(&place.conn, &place.profile_id, &config).unwrap());
    assert_eq!(place.standing(TAKE), Some(Standing::Up));
    assert!(!settle(&place.conn, &place.profile_id, &config).unwrap());
}

/// A machine of before knows no place: what it knows is of the one set.
#[test]
fn what_was_known_before_places_were_is_kept() {
    let (place, config) = in_one();
    place.conn.execute("DELETE FROM cloud_place", []).unwrap();
    assert!(!settle(&place.conn, &place.profile_id, &config).unwrap());
    assert_eq!(place.standing(TAKE), Some(Standing::Up));
}

#[test]
fn what_waits_goes_up_to_the_new_place_and_nothing_is_awaited_from_the_old() {
    let (place, mut config) = in_one();
    record::freed(&place.conn, &place.profile_id, &key_of(TAKE), None).unwrap();
    assert_eq!(only_there(&place.conn, &place.profile_id).unwrap(), 1);
    place.ask(TAKE, Direction::Down, false);
    place.lay("2026-12/Dusk.wav", b"a mix");
    place.ask("2026-12/Dusk.wav", Direction::Up, false);

    set(&mut config, "kilna-plugin-two", FOLDER);
    settle(&place.conn, &place.profile_id, &config).unwrap();

    let waiting = queue::list(&place.conn, &place.profile_id).unwrap();
    assert_eq!(waiting.len(), 1);
    assert_eq!(waiting[0].written, "2026-12/Dusk.wav");
    assert_eq!(only_there(&place.conn, &place.profile_id).unwrap(), 0);
    assert_eq!(name_of(&config), format!("kilna-plugin-two:{FOLDER}"));
}
