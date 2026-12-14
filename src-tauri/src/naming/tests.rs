use super::*;

fn filling(role: Role, original: &str) -> Filling {
    Filling {
        title: "Kaleidoscope".into(),
        kind: "Video".into(),
        role,
        date: "2026-12-14".into(),
        original: original.into(),
    }
}

/// The owner's template, typed in English or in Russian, names a still
/// `Kaleidoscope - still 03` - or `кадр` in a space that names in Russian.
#[test]
fn a_template_is_filled_in_either_language() {
    let english = "{title} - {role} {n}";
    let russian = "{название} - {роль} {номер}";
    assert_eq!(pieces(russian), pieces(english));
    let still = filling(Role::Still, "img_7fc71227");
    assert_eq!(fill(english, &still, "en", 3), "Kaleidoscope - still 03");
    assert_eq!(fill(russian, &still, "ru", 3), "Kaleidoscope - кадр 03");
    assert!(unknown(english).is_empty());
    assert_eq!(unknown("{title} {mood}"), vec!["mood".to_owned()]);
    // An unknown variable stands as written; a brace with no partner is a word.
    assert_eq!(
        fill("{title} {mood} {", &still, "en", 1),
        "Kaleidoscope {mood} {"
    );
}

/// A value no file name may hold is taken out of the name.
#[test]
fn a_title_is_made_a_name() {
    let mut still = filling(Role::Still, "x");
    still.title = "What: now?".into();
    assert_eq!(fill("{title} {n}", &still, "en", 1), "What now 01");
}

/// What a generator adds to a name comes off it, as often as it is there.
#[test]
fn a_generators_tails_come_off() {
    assert_eq!(strip_tails("Night drive_7fc71227"), "Night drive");
    assert_eq!(strip_tails("Night drive [0m00s-5m05s]"), "Night drive");
    assert_eq!(strip_tails("cover-cloud-wonder 4-4x"), "cover");
    assert_eq!(
        strip_tails("take_7fc71227 [0m00s-5m05s]"),
        "take",
        "one tail after another"
    );
    assert_eq!(
        strip_tails("still_3f2a1b9c-1d2e-4f50-8a6b-0c1d2e3f4a5b"),
        "still"
    );
    // What is no tail stays.
    assert_eq!(strip_tails("Take 2024"), "Take 2024");
    assert_eq!(strip_tails("b2b"), "b2b");
    // A name that is all tail keeps it.
    assert_eq!(strip_tails("7fc71227"), "7fc71227");
}

/// The number is the first one the folder does not hold; a template
/// without one is made free the way any name is.
#[test]
fn a_name_takes_the_first_free_number() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("Kaleidoscope - still 01.png"), b"").unwrap();
    std::fs::write(dir.path().join("Kaleidoscope - still 02.png"), b"").unwrap();
    let naming = Naming {
        language: Some("en".into()),
        ..Naming::default()
    };
    let still = filling(Role::Still, "img_7fc71227");
    assert_eq!(
        name_in(dir.path(), &naming, &still, "png")
            .file_name()
            .unwrap(),
        "Kaleidoscope - still 03.png"
    );
    // By the name it came with, its tail taken off.
    let original = Naming {
        by_template: false,
        ..Naming::default()
    };
    assert_eq!(
        name_in(dir.path(), &original, &still, "png")
            .file_name()
            .unwrap(),
        "img.png"
    );
    let unnumbered = Naming {
        template: "{title}".into(),
        ..Naming::default()
    };
    std::fs::write(dir.path().join("Kaleidoscope.png"), b"").unwrap();
    assert_eq!(
        name_in(dir.path(), &unnumbered, &still, "png")
            .file_name()
            .unwrap(),
        "Kaleidoscope (2).png"
    );
}

/// A name the template made, under any number, fits it; anything else does
/// not.
#[test]
fn a_name_fits_the_template_under_any_number() {
    let still = filling(Role::Still, "x");
    let template = "{title} - {role} {n}";
    assert!(fits(template, &still, "en", "Kaleidoscope - still 07"));
    assert!(fits(template, &still, "en", "Kaleidoscope - still 112"));
    assert!(!fits(template, &still, "en", "Kaleidoscope - still"));
    assert!(!fits(template, &still, "en", "Kaleidoscope - still 7a"));
    assert!(!fits(template, &still, "en", "Kaleidoscope - cover 01"));
    assert!(fits("{title}", &still, "en", "Kaleidoscope"));
}

/// The settings' example is the third file of its kind, or the name it came
/// with, its tail taken off.
#[test]
fn an_example_shows_what_a_naming_does() {
    let file = ExampleFile {
        title: "Kaleidoscope".into(),
        kind: "Video".into(),
        role: "still".into(),
        original: "img_7fc71227".into(),
    };
    let english = Naming {
        language: Some("en".into()),
        ..Naming::default()
    };
    assert_eq!(
        example(&english, &file),
        NameExample {
            name: "Kaleidoscope - still 03".into(),
            unknown: Vec::new()
        }
    );
    let russian = Naming {
        template: "{название} {вид} {настроение}".into(),
        language: Some("ru".into()),
        ..Naming::default()
    };
    assert_eq!(
        example(&russian, &file),
        NameExample {
            name: "Kaleidoscope Video {настроение}".into(),
            unknown: vec!["настроение".into()]
        }
    );
    let kept = Naming {
        by_template: false,
        ..Naming::default()
    };
    assert_eq!(example(&kept, &file).name, "img");
}

/// The roles and the variables are words of the locales the backend reads
/// (`tools/check-locales.mjs` counts them as the backend's): every one is in
/// every language, so a name never falls back to a key.
#[test]
fn every_role_and_variable_has_a_word_in_every_language() {
    for language in crate::error::languages() {
        let keys = Role::ALL
            .iter()
            .map(|role| format!("files.naming.role.{}", role.key()))
            .chain(
                VARIABLES
                    .iter()
                    .map(|name| format!("files.naming.variable.{name}")),
            );
        for key in keys {
            assert!(
                crate::error::said_in(language, &key, &Map::new()).is_some(),
                "{language} has no word for {key}"
            );
        }
    }
}
