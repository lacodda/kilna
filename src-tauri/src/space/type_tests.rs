//! A type renewed from the space that outgrew it, and the spaces made of it
//! that follow (ADR 0212).

use std::collections::BTreeMap;
use std::path::Path;

use rusqlite::Connection;

use super::type_styles::{self, Gathered};
use super::types::{self, ProfileDocument, SpaceType};
use super::{Folder, NewSpace, SPACES_DIR, create};
use crate::actions;
use crate::profile::config::ProfileConfig;
use crate::profile::{self, Profile, changes, follow, shipped};
use crate::style_brick::{self, NewStyleBrick, Origin, StyleBrickPatch};

/// The application's directory, its database, and a space of the empty
/// craft's neighbour: a blog is small and has everything.
struct Machine {
    dir: tempfile::TempDir,
    app: Connection,
}

impl Machine {
    fn new() -> Self {
        Self {
            dir: tempfile::tempdir().unwrap(),
            app: crate::db::open_app_in_memory().unwrap(),
        }
    }

    fn space(&self, name: &str, type_id: Option<&str>) -> Connection {
        self.space_of("blog", name, type_id)
    }

    fn space_of(&self, kind: &str, name: &str, type_id: Option<&str>) -> Connection {
        let made = create(
            &self.app,
            self.dir.path(),
            &NewSpace {
                name: name.into(),
                kind: kind.into(),
                colour: None,
                mark: None,
                type_id: type_id.map(str::to_owned),
            },
            None,
        )
        .unwrap();
        crate::db::open(&Folder::new(made.path.clone()).database()).unwrap()
    }

    fn save_type(&self, conn: &Connection) -> SpaceType {
        let (document, gathered) = document(conn);
        types::add(&self.app, document, &gathered.pictures).unwrap()
    }

    /// Renew a type from a space, all of it.
    fn renew(&self, id: &str, conn: &Connection) {
        let (document, gathered) = document(conn);
        types::renew(&self.app, id, document.config, Some(gathered)).unwrap();
    }
}

fn active(conn: &Connection) -> Profile {
    profile::active(conn).unwrap().unwrap()
}

fn document(conn: &Connection) -> (ProfileDocument, Gathered) {
    let open = active(conn);
    let gathered = type_styles::gather(conn, &open).unwrap();
    let document = ProfileDocument {
        key: open.key.clone(),
        name: "Night Shift".into(),
        description: None,
        extends: Some(open.key),
        config: open.config,
        styles: gathered.styles.clone(),
    };
    (document, gathered)
}

fn edit(conn: &Connection, change: impl FnOnce(&mut ProfileConfig)) {
    let open = active(conn);
    let mut config = open.config;
    change(&mut config);
    actions::profile::update_config(conn, &open.id, &config).unwrap();
}

fn style(conn: &Connection, type_key: &str, name: &str, text: &str) -> String {
    actions::style::create(
        conn,
        NewStyleBrick {
            type_key: type_key.into(),
            name: name.into(),
            description: Some(text.into()),
            ..NewStyleBrick::default()
        },
    )
    .unwrap()
    .id
}

fn reworded(conn: &Connection, id: &str, text: &str) {
    actions::style::update(
        conn,
        id,
        StyleBrickPatch {
            description: Some(Some(text.into())),
            ..StyleBrickPatch::default()
        },
    )
    .unwrap();
}

fn named(conn: &Connection, name: &str) -> Option<style_brick::StyleBrick> {
    style_brick::list(
        conn,
        &active(conn).id,
        &style_brick::StyleBrickFilter::default(),
    )
    .unwrap()
    .into_iter()
    .find(|brick| brick.name == name)
}

/// A kind of style, laid out in a craft that ships none.
fn a_style_type(conn: &Connection) -> String {
    edit(conn, |config| {
        let studio = profile::shipped_profile("music").unwrap().unwrap().config;
        config.style_types = studio.style_types.into_iter().take(1).collect();
    });
    active(conn).config.style_types[0].key.clone()
}

/// One white pixel.
const PIXEL: &[u8] = &[
    0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0x0d, b'I', b'H', b'D', b'R', 0, 0, 0,
    1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 0x1f, 0x15, 0xc4, 0x89,
];

fn picture(conn: &Connection, brick: &str) {
    let media = crate::state::media_dir_of(conn).unwrap();
    actions::style::paste_reference(conn, &media, brick, PIXEL, "sample.png").unwrap();
}

#[test]
fn a_space_made_of_a_type_has_its_styles_with_their_pictures() {
    let machine = Machine::new();
    let first = machine.space_of("music", "First", None);
    let of_the_set = style_brick::list(
        &first,
        &active(&first).id,
        &style_brick::StyleBrickFilter::default(),
    )
    .unwrap()
    .into_iter()
    .find(|brick| brick.origin == Origin::Set)
    .unwrap();
    let own = style(
        &first,
        &of_the_set.type_key,
        "Harbour",
        "grey water, long lenses",
    );
    picture(&first, &own);
    // Of the starter set: one reworded, the rest left alone.
    reworded(&first, &of_the_set.id, "in words of my own");

    let kept = machine.save_type(&first);
    assert_eq!(kept.styles, 2);

    let second = machine.space("Second", Some(&kept.id));
    let landed = named(&second, "Harbour").expect("the style came with the type");
    assert_eq!(
        landed.description.as_deref(),
        Some("grey water, long lenses")
    );
    assert_eq!(landed.origin, Origin::Set, "it reads as it was given");
    assert_eq!(landed.reference_count, 1, "and its picture came too");
    let file = &crate::asset::for_style_brick(&second, &landed.id).unwrap()[0].path;
    assert_eq!(std::fs::read(Path::new(file)).unwrap(), PIXEL);
    let here = named(&second, &of_the_set.name).unwrap();
    assert_eq!(here.description.as_deref(), Some("in words of my own"));
    assert_eq!(here.origin, Origin::Changed);
    let words = types::shipped_style(&machine.app, &kept.id, &landed)
        .unwrap()
        .expect("the type says what it gave");
    assert_eq!(words.description, "grey water, long lenses");
}

#[test]
fn an_untouched_space_follows_its_type() {
    let machine = Machine::new();
    let first = machine.space("First", None);
    let kind = a_style_type(&first);
    let own = style(&first, &kind, "Harbour", "grey water");
    let kept = machine.save_type(&first);
    let second = machine.space("Second", Some(&kept.id));
    assert!(!types::catch_up(&machine.app, &second, false).unwrap());

    let mut gone = String::new();
    edit(&first, |config| {
        gone = config.prompts.remove(0).key;
        config.prompts[0].label = "Reworded".into();
        let mut action = config.prompts[1].clone();
        action.key = "my-own".into();
        config.prompts.insert(1, action);
        config.work_kinds[0].axes[0].weight += 3.0;
        let statuses = &mut config.work_kinds[0].statuses;
        let mut status = statuses[1].clone();
        status.key = "resting".into();
        status.label = "Resting".into();
        statuses.insert(1, status);
    });
    reworded(&first, &own, "grey water, slow shutter");
    machine.renew(&kept.id, &first);

    let before = active(&second);
    assert!(types::catch_up(&machine.app, &second, false).unwrap());
    assert_eq!(
        serde_json::to_value(active(&second).config).unwrap(),
        serde_json::to_value(active(&first).config).unwrap()
    );
    assert_eq!(
        named(&second, "Harbour").unwrap().description.as_deref(),
        Some("grey water, slow shutter")
    );
    let told = crate::journal::list(&second, &before.id).unwrap();
    assert!(told.iter().any(|entry| entry.action == "profile.renewed"));

    // A start finds nothing left to do, and nothing waiting.
    profile::seed(&second, "blog").unwrap();
    assert_eq!(
        serde_json::to_value(active(&second).config).unwrap(),
        serde_json::to_value(active(&first).config).unwrap()
    );
    assert!(!types::catch_up(&machine.app, &second, false).unwrap());
    assert!(shipped::offers(&second, &before.id).unwrap().is_empty());

    // An action the type takes back in after letting it go arrives again.
    let back = profile::shipped_profile("blog").unwrap().unwrap().config;
    let action = back.prompts.iter().find(|one| one.key == gone).unwrap();
    edit(&first, |config| config.prompts.push(action.clone()));
    machine.renew(&kept.id, &first);
    assert!(types::catch_up(&machine.app, &second, false).unwrap());
    assert!(
        active(&second)
            .config
            .prompts
            .iter()
            .any(|one| one.key == gone)
    );
}

/// What the space's owner made theirs stays theirs, and where the type has
/// newer words for the same thing they wait to be taken or turned down.
#[test]
fn the_owners_words_stay_and_the_types_wait_beside_them() {
    let machine = Machine::new();
    let first = machine.space("First", None);
    let kept = machine.save_type(&first);
    let second = machine.space("Second", Some(&kept.id));
    let own = active(&second);
    let base = follow::read(&second, &own.id).unwrap().unwrap();
    assert!(
        changes::between(&base.words.whole().unwrap(), &own.config)
            .unwrap()
            .is_empty()
    );

    let mut key = String::new();
    edit(&second, |config| {
        key.clone_from(&config.prompts[0].key);
        config.prompts[0].template = "Mine.".into();
        config.work_kinds[0].label = "Column".into();
    });
    edit(&first, |config| {
        config.prompts[0].template = "The type's.".into();
        config.prompts[1].template = "Also the type's.".into();
        config.work_kinds[0].axes[0].weight += 3.0;
    });
    machine.renew(&kept.id, &first);
    assert!(types::catch_up(&machine.app, &second, false).unwrap());

    let now = active(&second);
    assert_eq!(now.config.prompts[0].template, "Mine.");
    assert_eq!(now.config.prompts[1].template, "Also the type's.");
    assert_eq!(now.config.work_kinds[0].label, "Column");
    assert_eq!(
        now.config.work_kinds[0].axes[0].weight,
        active(&first).config.work_kinds[0].axes[0].weight
    );
    let waiting = shipped::offers(&second, &now.id).unwrap();
    assert_eq!(waiting.len(), 1, "{waiting:?}");
    assert_eq!(waiting[0].key, key);
    assert_eq!(waiting[0].standard["template"], "The type's.");
}

/// Taken back, a renewal is not made again at the next start; asked for, it
/// is. A space told not to follow is left alone.
#[test]
fn a_renewal_taken_back_waits_to_be_asked_for() {
    let machine = Machine::new();
    let first = machine.space("First", None);
    let kept = machine.save_type(&first);
    let second = machine.space("Second", Some(&kept.id));
    let pinned = machine.space("Third", Some(&kept.id));
    actions::profile::pin_type(&pinned, &active(&pinned).id, true).unwrap();

    edit(&first, |config| {
        config.prompts[0].template = "Newer.".into()
    });
    machine.renew(&kept.id, &first);
    let was = serde_json::to_value(active(&second).config).unwrap();
    assert!(types::catch_up(&machine.app, &second, false).unwrap());
    let offer = crate::undo::last(&second).unwrap().unwrap();
    assert_eq!(offer.action, "undo.profile.renew");
    crate::undo::undo(&second, &offer.operation_id).unwrap();
    assert_eq!(serde_json::to_value(active(&second).config).unwrap(), was);

    assert!(!types::catch_up(&machine.app, &second, false).unwrap());
    let words = types::words(&machine.app, &kept.id).unwrap().unwrap();
    let stands = |conn: &Connection| {
        shipped::base(conn, &active(conn).id, Some(&words))
            .unwrap()
            .unwrap()
            .follows
            .unwrap()
    };
    assert!(stands(&second).waits);
    assert!(types::catch_up(&machine.app, &second, true).unwrap());
    assert_eq!(active(&second).config.prompts[0].template, "Newer.");
    assert!(!stands(&second).waits);

    assert!(!types::catch_up(&machine.app, &pinned, false).unwrap());
    assert!(stands(&pinned).pinned && stands(&pinned).waits);
}

/// The space a type is renewed from follows it like any other, and only takes
/// it when it is next opened: so the renewal taken back meanwhile leaves the
/// words it was renewed with where they were written.
#[test]
fn the_space_a_type_is_renewed_from_keeps_its_words() {
    let machine = Machine::new();
    let first = machine.space("First", None);
    let kept = machine.save_type(&first);
    let grown = machine.space("Second", Some(&kept.id));
    edit(&grown, |config| {
        config.prompts[0].template = "Newer.".into()
    });
    let says = || active(&grown).config.prompts[0].template.clone();
    let waits = || {
        let words = types::words(&machine.app, &kept.id).unwrap().unwrap();
        let base = shipped::base(&grown, &active(&grown).id, Some(&words)).unwrap();
        base.unwrap().follows.unwrap().waits
    };

    machine.renew(&kept.id, &grown);
    assert!(!waits(), "it takes it by itself");
    types::take_back(&machine.app, &kept.id).unwrap();
    assert!(!types::catch_up(&machine.app, &grown, false).unwrap());
    assert_eq!(says(), "Newer.");

    machine.renew(&kept.id, &grown);
    assert!(!types::catch_up(&machine.app, &grown, false).unwrap());
    assert_eq!(says(), "Newer.", "the type's word now, and the same one");
    assert!(!waits());
}

#[test]
fn a_type_renewed_goes_back_to_what_it_was() {
    let machine = Machine::new();
    let first = machine.space("First", None);
    let kind = a_style_type(&first);
    let own = style(&first, &kind, "Harbour", "grey water");
    picture(&first, &own);
    let kept = machine.save_type(&first);
    let was = types::words(&machine.app, &kept.id).unwrap().unwrap();
    assert!(types::take_back(&machine.app, &kept.id).is_err());

    edit(&first, |config| {
        config.prompts[0].template = "Newer.".into()
    });
    actions::trash::discard(&first, crate::trash::Entity::Style, &own).unwrap();
    machine.renew(&kept.id, &first);
    assert_eq!(types::get(&machine.app, &kept.id).unwrap().styles, 0);

    types::take_back(&machine.app, &kept.id).unwrap();
    let back = types::words(&machine.app, &kept.id).unwrap().unwrap();
    assert_eq!(back, was);
    let styles = types::styles(&machine.app, &kept.id).unwrap();
    assert_eq!(styles.pictures.len(), 1, "its pictures were not let go");
}

/// Only what was picked goes into the type.
#[test]
fn a_type_takes_only_what_was_picked() {
    let machine = Machine::new();
    let first = machine.space("First", None);
    let kept = machine.save_type(&first);
    edit(&first, |config| {
        config.prompts[0].template = "Newer.".into();
        config.prompts[1].template = "Not this.".into();
    });
    let held = types::document(&machine.app, &kept.id).unwrap().config;
    let mine = active(&first).config;
    let told = changes::between(&held, &mine).unwrap();
    assert_eq!(told.len(), 2);
    let next = changes::taking(&held, &mine, &[told[0].id.clone()]).unwrap();
    types::renew(&machine.app, &kept.id, next, None).unwrap();
    let now = types::document(&machine.app, &kept.id).unwrap().config;
    assert_eq!(now.prompts[0].template, "Newer.");
    assert_ne!(now.prompts[1].template, "Not this.");
}

/// A space made before there was anything to follow is stood on a type, and
/// stepped off it.
#[test]
fn a_space_is_stood_on_a_type_and_off_it() {
    use crate::profile::rebase::{self, Onto};

    let machine = Machine::new();
    let first = machine.space("First", None);
    edit(&first, |config| {
        config.prompts[0].template = "The type's.".into()
    });
    let kept = machine.save_type(&first);
    let second = machine.space("Second", None);
    let id = active(&second).id;

    let types = types::to_stand_on(&machine.app).unwrap();
    let choices = rebase::choices(&second, &id, &types).unwrap();
    assert_eq!(choices[0].type_id.as_deref(), Some(kept.id.as_str()));
    assert!(!choices[0].current);
    let moved = actions::profile::change_base(&second, &id, Onto::Type(&types[0].0, None)).unwrap();
    assert_eq!(moved.config.prompts[0].template, "The type's.");
    assert_eq!(moved.name, "Night Shift");
    let choices = rebase::choices(&second, &id, &types).unwrap();
    assert!(choices[0].current && choices.iter().filter(|one| one.current).count() == 1);

    let blog = profile::shipped_profile("blog").unwrap().unwrap();
    let back = actions::profile::change_base(&second, &id, Onto::Shipped(&blog)).unwrap();
    assert_eq!(
        serde_json::to_value(&back.config).unwrap(),
        serde_json::to_value(&blog.config).unwrap()
    );
    assert!(follow::read(&second, &id).unwrap().is_none());
}

#[test]
fn a_file_carries_the_words_of_the_styles_and_not_their_pictures() {
    let machine = Machine::new();
    let first = machine.space("First", None);
    let kind = a_style_type(&first);
    let own = style(&first, &kind, "Harbour", "grey water");
    picture(&first, &own);
    let text = document(&first).0.to_text().unwrap();
    let read = ProfileDocument::from_text(&text).unwrap();
    assert_eq!(read.styles.len(), 1);
    assert_eq!(read.styles[0].brick.description, "grey water");
    assert!(read.styles[0].pictures.is_empty());

    let kept = types::add(&machine.app, read, &BTreeMap::new()).unwrap();
    let second = machine.space("Second", Some(&kept.id));
    assert!(named(&second, "Harbour").is_some());
    assert!(machine.dir.path().join(SPACES_DIR).join("second").is_dir());
}
