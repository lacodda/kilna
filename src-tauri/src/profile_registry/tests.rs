use super::*;
use crate::packs::NoCache;
use crate::profile::shipped_profile;

fn app() -> Connection {
    crate::db::open_app_in_memory().unwrap()
}

fn music() -> ProfileConfig {
    shipped_profile("music").unwrap().unwrap().config
}

/// A folder holding a registry, written as an author would: the index and a
/// document over the shipped profile.
struct Shelf {
    dir: tempfile::TempDir,
}

impl Shelf {
    fn new() -> Self {
        Self {
            dir: tempfile::tempdir().unwrap(),
        }
    }

    fn source(&self) -> Source {
        Source::Folder(self.dir.path().to_string_lossy().into_owned())
    }

    /// Put out a version of the one profile here.
    fn publish(
        &self,
        version: u32,
        styles: &[(&str, &str)],
        change: impl FnOnce(&mut ProfileConfig),
    ) {
        let mut config = music();
        change(&mut config);
        let kind = config.style_types[0].key.clone();
        let document = ProfileDocument {
            key: "music".to_owned(),
            name: "Rap".to_owned(),
            description: None,
            extends: Some("music".to_owned()),
            config,
            styles: styles
                .iter()
                .map(|(key, words)| {
                    serde_json::from_value(serde_json::json!({
                        "key": key, "type": kind, "label": key, "description": words,
                        "preview_webp": format!("pictures/{key}.webp"),
                    }))
                    .unwrap()
                })
                .collect(),
        };
        let text = document.to_text().unwrap();
        std::fs::create_dir_all(self.dir.path().join("profiles")).unwrap();
        std::fs::create_dir_all(self.dir.path().join("pictures")).unwrap();
        for (key, words) in styles {
            std::fs::write(self.dir.path().join(format!("pictures/{key}.webp")), words).unwrap();
        }
        std::fs::write(self.dir.path().join("profiles/rap.json"), &text).unwrap();
        self.index(&serde_json::json!({
            "id": "rap",
            "version": version,
            "digest": hex(text.as_bytes()),
            "name": { "en": "Rap", "ru": "Рэп" },
            "description": { "en": "Verses of sixteen.", "ru": "Куплеты по 16 строк." },
            "author": "somebody",
            "extends": "music",
            "kilna": env!("CARGO_PKG_VERSION"),
            "updated_at": "2026-12-26",
            "document_url": "profiles/rap.json",
        }));
    }

    fn index(&self, entry: &Value) {
        let index = serde_json::json!({ "format_version": 1, "profiles": [entry] });
        std::fs::write(self.dir.path().join("index.json"), index.to_string()).unwrap();
    }

    fn entry(&self) -> ProfileEntry {
        index(&self.registry(), &self.source()).unwrap().remove(0)
    }

    fn registry(&self) -> Registry<'_> {
        Registry::new(self.dir.path(), &NoCache)
    }

    fn take(&self, app: &Connection) -> Result<SpaceType> {
        let entry = self.entry();
        let document = document(&self.registry(), &self.source(), &entry)?;
        let gathered = gather(&self.registry(), &self.source(), &document.styles);
        take(app, &entry, document, gathered, "ru")
    }
}

#[test]
fn an_address_is_read_the_way_it_is_typed() {
    let url = |address: &str| match source_of(address).unwrap() {
        Source::Url(url) => url,
        other => panic!("{address} is {other:?}"),
    };
    let raw = "https://raw.githubusercontent.com/somebody/shelf";
    assert_eq!(
        url("https://github.com/somebody/shelf"),
        format!("{raw}/HEAD")
    );
    assert_eq!(url("github.com/somebody/shelf.git/"), format!("{raw}/HEAD"));
    assert_eq!(
        url("https://github.com/somebody/shelf/tree/next/music"),
        format!("{raw}/next/music")
    );
    assert_eq!(
        url("https://example.org/profiles/"),
        "https://example.org/profiles"
    );
    let folder = std::env::temp_dir();
    assert!(matches!(
        source_of(&folder.to_string_lossy()).unwrap(),
        Source::Folder(_)
    ));
    for wrong in [
        "http://example.org",
        "somewhere",
        "github.com/somebody",
        "https://",
        "",
    ] {
        assert!(source_of(wrong).is_err(), "{wrong}");
    }
}

#[test]
fn the_address_is_kilnas_own_until_another_is_named() {
    let app = app();
    assert_eq!(address(&app).unwrap(), HOME);
    set_address(&app, " https://example.org/profiles/ ").unwrap();
    assert_eq!(address(&app).unwrap(), "https://example.org/profiles");
    assert!(set_address(&app, "nowhere").is_err());
    assert_eq!(address(&app).unwrap(), "https://example.org/profiles");
    set_address(&app, "").unwrap();
    assert_eq!(address(&app).unwrap(), HOME);
}

#[test]
fn a_profile_taken_is_a_type_with_its_styles_and_pictures() {
    let shelf = Shelf::new();
    shelf.publish(1, &[("boom", "dusty drums")], |config| {
        config.work_kinds[0].label = "Track".into();
    });
    let app = app();
    let listed_now = || listed(&app, vec![shelf.entry()]).unwrap().remove(0);
    assert!(listed_now().fits);
    assert_eq!(listed_now().held, None);

    let kept = shelf.take(&app).unwrap();
    assert_eq!(
        (kept.name.as_str(), kept.kind.as_str(), kept.styles),
        ("Рэп", "music", 1)
    );
    assert_eq!(kept.description.as_deref(), Some("Куплеты по 16 строк."));
    let styles = types::styles(&app, &kept.id).unwrap();
    assert_eq!(styles.pictures.values().next().unwrap(), b"dusty drums");
    let held = listed_now().held.unwrap();
    assert_eq!(
        (held.type_id.as_str(), held.version, held.newer),
        (kept.id.as_str(), 1, false)
    );

    // Taken again as it is, it is the type it was.
    assert_eq!(shelf.take(&app).unwrap(), kept);
    assert_eq!(types::list(&app).unwrap().len(), 1);
}

/// A newer version comes in under the person's own words, in the profile and
/// in the styles alike, and goes back in one step.
#[test]
fn a_newer_version_leaves_what_the_person_changed_in_the_type() {
    let shelf = Shelf::new();
    shelf.publish(
        1,
        &[
            ("boom", "dusty drums"),
            ("trap", "fast hats"),
            ("jazz", "upright bass"),
        ],
        |config| {
            config.prompts[0].template = "One.".into();
        },
    );
    let app = app();
    let kept = shelf.take(&app).unwrap();

    let mut mine = types::document(&app, &kept.id).unwrap().config;
    mine.work_kinds[0].label = "Mine".into();
    let mut styles = types::styles(&app, &kept.id).unwrap();
    styles.styles.retain(|style| style.brick.key != "jazz");
    styles.styles[1].brick.description = "my own hats".to_owned();
    types::renew(&app, &kept.id, mine, Some(styles)).unwrap();

    shelf.publish(
        2,
        &[
            ("boom", "cleaner drums"),
            ("trap", "slower hats"),
            ("jazz", "bass"),
            ("drill", "slides"),
        ],
        |config| {
            config.prompts[0].template = "Two.".into();
            config.work_kinds[0].label = "Track".into();
        },
    );
    assert!(
        listed(&app, vec![shelf.entry()]).unwrap()[0]
            .held
            .as_ref()
            .unwrap()
            .newer
    );
    let renewed = shelf.take(&app).unwrap();
    assert_eq!(renewed.id, kept.id);
    let config = types::document(&app, &kept.id).unwrap().config;
    assert_eq!(config.prompts[0].template, "Two.");
    assert_eq!(config.work_kinds[0].label.as_str(), "Mine");
    let says: BTreeMap<String, String> = types::styles(&app, &kept.id)
        .unwrap()
        .styles
        .into_iter()
        .map(|style| (style.brick.key, style.brick.description))
        .collect();
    let says: Vec<(&str, &str)> = says.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    assert_eq!(
        says,
        [
            ("boom", "cleaner drums"),
            ("drill", "slides"),
            ("trap", "my own hats")
        ]
    );

    types::take_back(&app, &kept.id).unwrap();
    let held = listed(&app, vec![shelf.entry()])
        .unwrap()
        .remove(0)
        .held
        .unwrap();
    assert_eq!(
        (held.version, held.newer),
        (1, true),
        "the version goes back with it"
    );
}

#[test]
fn a_document_that_is_not_what_the_index_says_is_refused() {
    let shelf = Shelf::new();
    shelf.publish(1, &[], |_| {});
    let refused = |change: &dyn Fn(&mut ProfileEntry)| {
        let mut entry = shelf.entry();
        change(&mut entry);
        document(&shelf.registry(), &shelf.source(), &entry)
            .unwrap_err()
            .refusal()
            .map(|refusal| refusal.code.to_owned())
    };
    let says = |key: &str| Some(key.to_owned());
    assert_eq!(
        refused(&|entry| entry.digest = "00".into()),
        says("profiles.digestMismatch")
    );
    assert_eq!(
        refused(&|entry| entry.kilna = "99.0".into()),
        says("profiles.needsNewer")
    );
    assert_eq!(
        refused(&|entry| entry.extends = "opera".into()),
        says("profiles.needsNewer")
    );
    assert_eq!(
        refused(&|entry| entry.extends = "blog".into()),
        says("profiles.notADocument")
    );
    for outside in [
        "../rap.json",
        "/etc/rap.json",
        "C:/rap.json",
        "https://example.org/a.json",
    ] {
        assert_eq!(
            refused(&|entry| entry.document_url = outside.into()),
            says("profiles.notADocument"),
            "{outside}"
        );
    }
}

/// Reads the registry in the folder `KILNA_PROFILES` names the way a person's
/// kilna would, and takes everything in it: what a registry's own check cannot
/// say without kilna. Run by hand before a registry is pushed.
#[test]
#[ignore = "needs KILNA_PROFILES to name a folder"]
fn every_profile_of_a_registry_on_this_machine_is_taken() {
    let folder = std::env::var("KILNA_PROFILES").unwrap();
    let app = app();
    let registry = Registry::new(Path::new(&folder), &NoCache);
    let source = Source::Folder(folder.clone());
    let mut entries = index(&registry, &source).unwrap();
    assert!(!entries.is_empty());
    for entry in &mut entries {
        entry.kilna = env!("CARGO_PKG_VERSION").to_owned();
        let document = document(&registry, &source, entry)
            .unwrap_or_else(|cause| panic!("{}: {cause}", entry.id));
        let base = base_of(entry).unwrap();
        let changes = crate::profile::changes::between(&base, &document.config).unwrap();
        let kinds: BTreeSet<&str> = document
            .config
            .style_types
            .iter()
            .map(|kind| kind.key.as_str())
            .collect();
        for style in &document.styles {
            assert!(
                kinds.contains(style.brick.type_key.as_str()),
                "{}: style {} is of no kind",
                entry.id,
                style.brick.key
            );
        }
        let gathered = gather(&registry, &source, &document.styles);
        let kept = take(&app, entry, document, gathered, "en").unwrap();
        println!(
            "{}: {} changes, {} styles",
            kept.name,
            changes.len(),
            kept.styles
        );
    }
}
