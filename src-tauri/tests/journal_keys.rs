//! Holds the journal's two halves to the same vocabulary.
//!
//! The backend writes an action key; the frontend looks that key up in the
//! locale to build the sentence. Nothing connects them at compile time, so a key
//! renamed on one side becomes a line of history that reads as `work.created`
//! rather than as a sentence — visible only to whoever happens to scroll the
//! feed afterwards, in a build already shipped.
//!
//! `tools/check-locales.mjs` cannot see this: it compares locales against each
//! other, and a key missing from *both* is consistent.

mod common;

use std::collections::{BTreeMap, BTreeSet};

use common::{Source, backend, gestures, repo_root, the_function, without_comments};

/// Every `Record::new(` in the backend's code - not in a comment or a string
/// that mentions it - as the file and the offset just past the bracket.
fn record_calls(sources: &[Source]) -> Vec<(&Source, usize)> {
    let mut found = Vec::new();
    for file in sources {
        for (at, _) in file.code.match_indices("Record::new(") {
            // `Record::new(` inside `JournalRecord::new(` is someone else's.
            let before = file.code[..at].chars().next_back();
            if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                continue;
            }
            found.push((file, at + "Record::new(".len()));
        }
    }
    // The scanner's watchdog: the journal is written from the window's
    // commands, from what an agent proposed, from what a person applied and
    // from the upgrade at open - four places at the least.
    let files: BTreeSet<&str> = found.iter().map(|(file, _)| file.path.as_str()).collect();
    assert!(
        files.len() >= 4 && found.len() >= 40,
        "found {} `Record::new` calls in {} files ({files:?}) - the scan has stopped seeing the journal",
        found.len(),
        files.len()
    );
    found
}

/// Every action key the command layer can write.
///
/// Read from the source rather than by running the commands: a command no test
/// happens to call would otherwise contribute no key, and that is exactly the
/// case most likely to be wrong.
///
/// Deletions do not appear here as literals — `discard_and_record` builds
/// `<entity>.deleted` from the entity itself, so they are added from the list of
/// entities instead. That is deliberate: a key assembled in one place cannot be
/// worded six different ways, and this scanner does not have to guess.
fn keys_written() -> BTreeSet<String> {
    let sources = backend();
    let calls = record_calls(&sources);

    // A key computed in the argument — `Record::new(if x { "a" } else { "b" })`
    // — is invisible to the scan below, and an unseen key reaches the screen
    // raw. Rather than parse Rust, the rule is that the argument must open with
    // a string literal; anything else fails here with instructions.
    let computed: Vec<String> = calls
        .iter()
        .filter(|(file, at)| {
            let argument = &file.text[*at..];
            // `format!("{}.deleted", …)` is the one computed form this gate
            // knows about: the trash entities are enumerated below, so its
            // keys are covered.
            !argument.starts_with('"') && !argument.starts_with(r#"format!("{}.deleted""#)
        })
        .map(|(file, at)| {
            let line_start = file.text[..*at].rfind('\n').map_or(0, |i| i + 1);
            let line_end = file.text[*at..]
                .find('\n')
                .map_or(file.text.len(), |i| at + i);
            format!("{}: {}", file.path, file.text[line_start..line_end].trim())
        })
        .collect();

    assert!(
        computed.is_empty(),
        "these journal keys are computed rather than written out, so this gate \
         cannot see them — name each key literally: {computed:?}"
    );

    let mut found = BTreeSet::new();
    for (file, at) in &calls {
        let argument = &file.text[*at..];
        let Some(literal) = argument.strip_prefix('"') else {
            continue;
        };
        let Some(end) = literal.find('"') else {
            continue;
        };
        found.insert(literal[..end].to_owned());
    }

    // Every entity the trash holds, from the trash itself: a list kept here
    // by hand is the one a new entity is forgotten from.
    for entity in kilna_lib::trash::Entity::ALL {
        found.insert(format!("{}.deleted", entity.as_str()));
    }

    found
}

/// Keys under `journal.` in the source locale.
fn keys_translated() -> BTreeSet<String> {
    let source = std::fs::read_to_string(repo_root().join("src/i18n/locales/en.json"))
        .expect("en.json is readable");
    let locale: serde_json::Value = serde_json::from_str(&source).expect("en.json is valid JSON");

    locale["journal"]
        .as_object()
        .expect("the locale has a journal section")
        .keys()
        .map(|key| base_key(key).to_owned())
        .collect()
}

/// A sentence that counts things is written once per plural form —
/// `status.resynced_one`, `status.resynced_other` — but the backend records the
/// one key underneath them. Comparing the suffixed names against what the code
/// writes would report every counted sentence as both missing and stale, so
/// they are folded back to the key the code actually uses.
fn base_key(key: &str) -> &str {
    const FORMS: [&str; 6] = ["_zero", "_one", "_two", "_few", "_many", "_other"];
    FORMS
        .iter()
        .find_map(|form| key.strip_suffix(form))
        .unwrap_or(key)
}

#[test]
fn every_action_the_backend_writes_has_a_sentence() {
    let written = keys_written();
    assert!(
        !written.is_empty(),
        "no `Record::new` calls found — this test has stopped testing anything"
    );

    let translated = keys_translated();
    let missing: Vec<&String> = written.difference(&translated).collect();

    assert!(
        missing.is_empty(),
        "these actions are recorded but have no sentence in en.json: {missing:?}"
    );
}

#[test]
fn no_sentence_is_written_for_an_action_nobody_records() {
    // The journal section also holds the screen's own labels, which are not
    // action keys. Action keys are the dotted ones, by convention: `work.created`
    // names a thing that happened, `title` names a heading.
    let translated: BTreeSet<String> = keys_translated()
        .into_iter()
        .filter(|key| key.contains('.'))
        .collect();
    let written = keys_written();

    let stale: Vec<&String> = translated.difference(&written).collect();

    assert!(
        stale.is_empty(),
        "these sentences describe actions nothing records any more: {stale:?}"
    );
}

/// Every `Record::new("key")` in the source, with the names it is given.
///
/// Two shapes have to be read, because the code uses both:
///
/// - the chained one, `Record::new("x").param("a", …).param("b", …)`, ending
///   at the statement's `;`;
/// - the built-up one, where the record is put in a variable and added to
///   over several statements — `let mut record = Record::new("x"); … record =
///   record.param("a", …);` — which is what every branching case does.
///
/// For the second, the scan continues to the end of the enclosing block
/// rather than to the first semicolon. That over-reads: a `.param` on some
/// *other* record later in the same function is counted as belonging to this
/// one. Deliberate, and in the safe direction — this gate exists to catch a
/// hole nothing fills, and over-reading can only ever hide a hole, never
/// invent one. A gate that cried wolf on thirty correct sentences would be
/// turned off within a week.
///
/// `.param(` is also written across two lines when the value is long, so the
/// name is looked for after the bracket rather than tight against it.
fn params_written() -> BTreeMap<String, BTreeSet<String>> {
    let sources = backend();
    let mut found: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (file, at) in record_calls(&sources) {
        let source = &file.text;
        let Some(literal) = source[at..].strip_prefix('"') else {
            continue;
        };
        let Some(end) = literal.find('"') else {
            continue;
        };
        let key = literal[..end].to_owned();
        let index = at - "Record::new(".len();

        let rest = &source[at + 1 + end..];
        // A record handed straight to `record(…)` ends at the `;`. One put in
        // a variable is added to afterwards, so the window runs to the end of
        // the block — see the note above on why reading too much is the safe
        // direction here.
        // Is this record being put in a variable? Either the `let` is on this
        // line, or the `Record::new` is an arm of a `match` that a `let` a few
        // lines up is binding. Looking back a short way covers both without
        // parsing Rust.
        let before = &source[..index];
        // Thirty lines: the proposals' `match` in the MCP server grows an arm with
        // every kind of proposal (a month's, v0.153, put its last past 20).
        let assigned = before
            .rsplit('\n')
            .take(30)
            .any(|line| line.contains("let ") && !line.trim_start().starts_with("//"));
        let window = if assigned {
            &rest[..rest.find("\n}").unwrap_or(rest.len())]
        } else {
            &rest[..rest.find(';').unwrap_or(rest.len())]
        };

        let names = found.entry(key).or_default();
        for (at, _) in window.match_indices(".param(") {
            let after = &window[at + ".param(".len()..];
            // The name is the first string literal after the bracket, on this
            // line or the next: a long value pushes it onto its own line.
            let Some(open) = after.find('"') else {
                continue;
            };
            // ...but only if nothing but whitespace stands between, or a
            // `.param(some_variable)` would swallow the next literal it finds.
            if !after[..open].trim().is_empty() {
                continue;
            }
            let from = open + 1;
            let Some(to) = after[from..].find('"') else {
                continue;
            };
            names.insert(after[from..from + to].to_owned());
        }
    }
    found
}

/// The `{{name}}` holes in a sentence, across all its plural forms.
fn placeholders_of(key: &str, locale: &serde_json::Value) -> BTreeSet<String> {
    let journal = locale["journal"]
        .as_object()
        .expect("the locale has a journal section");

    let mut holes = BTreeSet::new();
    for (name, value) in journal {
        if base_key(name) != key {
            continue;
        }
        let Some(text) = value.as_str() else { continue };
        let mut rest = text;
        while let Some(open) = rest.find("{{") {
            let after = &rest[open + 2..];
            let Some(close) = after.find("}}") else { break };
            // `{{spent, usd}}` is the hole `spent` said in a format (v0.107):
            // what a record must pass is the name before the comma.
            let hole = after[..close].split(',').next().unwrap_or_default();
            holes.insert(hole.trim().to_owned());
            rest = &after[close + 2..];
        }
    }
    holes
}

#[test]
fn every_hole_in_a_sentence_is_filled_by_what_records_it() {
    // The defect this exists for: the owner read «{{title}}» удалено in his
    // own history. i18next leaves a hole it has no value for exactly as
    // written, so a sentence that interpolates `{{title}}` and a `Record`
    // that never passes `title` produce a line with braces in it — and the
    // rows are already written by the time anyone sees one.
    //
    // `count` is left out: it is i18next's own, the number that picks the
    // plural form, and it is passed as a param like any other where a
    // sentence counts something.
    let written = params_written();
    let source = std::fs::read_to_string(repo_root().join("src/i18n/locales/en.json"))
        .expect("en.json is readable");
    let locale: serde_json::Value = serde_json::from_str(&source).expect("en.json is valid JSON");

    let mut holes = Vec::new();
    for (key, passed) in &written {
        for hole in placeholders_of(key, &locale) {
            if !passed.contains(&hole) {
                holes.push(format!(
                    "journal.{key} says {{{{{hole}}}}}, which nothing passes"
                ));
            }
        }
    }

    assert!(
        holes.is_empty(),
        "these sentences have holes no `Record` fills, and print the braces: {holes:#?}"
    );
}

/// Every kind `undo` offers to take back, read out of the match arm that
/// decides it.
///
/// Scanned from the source for the reason `keys_written` gives: a kind no test
/// happens to undo would otherwise contribute nothing, and that is the one most
/// likely to be missing its sentence.
fn kinds_reversible() -> BTreeSet<String> {
    let sources = backend();
    // The function's own block, prose inside it blanked: only the strings the
    // code holds are read, so a comment between the arms cannot pass for a kind.
    let body = without_comments(the_function(&sources, "reversible").text);

    let mut found = BTreeSet::new();
    let mut rest = body.as_str();
    while let Some(open) = rest.find('"') {
        let after = &rest[open + 1..];
        let Some(close) = after.find('"') else { break };
        let kind = &after[..close];
        // The arm holds only dotted kind names.
        if kind.contains('.') {
            found.insert(kind.to_owned());
        }
        rest = &after[close + 1..];
    }
    found
}

/// The undo toast says "Took back {{what}}", and `what` is looked up as
/// `undo.<kind>` — so a reversible kind with no sentence puts the raw key in
/// front of the person: *Took back undo.cut.create*.
///
/// A kind that cannot be taken back needs one as much (v0.232): it stops the
/// walk, and undo says what it stopped at.
///
/// `check-locales.mjs` cannot see this either: a key missing from both locales
/// is consistent, which is exactly how this shipped unnoticed once.
#[test]
fn every_kind_undo_can_meet_has_a_sentence() {
    let reversible = kinds_reversible();
    assert!(
        reversible.len() > 10,
        "the scan of `reversible` found almost nothing — it has stopped testing anything"
    );

    let source = std::fs::read_to_string(repo_root().join("src/i18n/locales/en.json"))
        .expect("en.json is readable");
    let locale: serde_json::Value = serde_json::from_str(&source).expect("en.json is valid JSON");
    let translated: BTreeSet<String> = locale["undo"]
        .as_object()
        .expect("the locale has an undo section")
        .keys()
        .map(|key| base_key(key).to_owned())
        .collect();

    let recorded: BTreeSet<String> = backend()
        .iter()
        .flat_map(gestures)
        .filter_map(|(_, kind)| kind)
        .collect();
    // Written by builds before this one and by none since: the walk through an
    // older log still meets them, and has to name what it stops at.
    let retired = ["focusNote.delete".to_owned()];
    let met: BTreeSet<String> = reversible
        .union(&recorded)
        .chain(&retired)
        .cloned()
        .collect();
    let missing: Vec<&String> = met.difference(&translated).collect();
    assert!(
        missing.is_empty(),
        "undo can meet these and has no sentence for them in en.json: {missing:?}"
    );

    // And the other way: the frontend's locale check leaves `undo.*` to this
    // test, so a sentence for a kind nothing records any more is caught here.
    // Only dotted names are kinds; the section's own labels are not.
    let stale: Vec<&String> = translated
        .iter()
        .filter(|key| key.contains('.'))
        .filter(|key| !met.contains(*key))
        .collect();
    assert!(
        stale.is_empty(),
        "en.json has undo sentences for kinds nothing records: {stale:?}"
    );
}

/// The names gestures give themselves (v0.230): the second argument of every
/// `unit::named(…)` call in the backend, which must be a string literal for
/// this gate to see it.
fn gestures_named() -> BTreeSet<String> {
    let marker = "unit::named(";
    let mut found = BTreeSet::new();
    let mut computed = Vec::new();
    for file in backend() {
        for (at, _) in file.text.match_indices(marker) {
            // In code, not in a comment or a string that mentions the call.
            if file.code.as_bytes()[at] == b' ' {
                continue;
            }
            let args = &file.text[at + marker.len()..];
            let Some(comma) = args.find(',') else {
                continue;
            };
            let second = args[comma + 1..].trim_start();
            match second
                .strip_prefix('"')
                .and_then(|rest| rest.split_once('"'))
            {
                Some((name, _)) => {
                    found.insert(name.to_owned());
                }
                None => computed.push(file.path.clone()),
            }
        }
    }
    assert!(
        computed.is_empty(),
        "a gesture's name must be a string literal, so this gate can see it: {computed:?}"
    );
    found
}

/// An undo of a named gesture says "Taken back: {{what}}", `what` looked up
/// as `undo.gesture.<name>`: a name with no sentence puts the raw key on the
/// screen, and a sentence no gesture names is dead weight in two locales.
#[test]
fn every_gesture_that_names_itself_has_a_sentence() {
    let all = gestures_named();
    assert!(
        all.len() > 10,
        "the scan of `unit::named` found almost nothing - it has stopped testing anything"
    );
    // A name that is an operation's kind is said by the kind's sentence, which
    // undo must therefore offer.
    let (kinds, named): (BTreeSet<String>, BTreeSet<String>) =
        all.into_iter().partition(|name| name.contains('.'));
    let reversible = kinds_reversible();
    let unknown: Vec<&String> = kinds.difference(&reversible).collect();
    assert!(
        unknown.is_empty(),
        "these gestures are named by a kind undo does not take back: {unknown:?}"
    );
    let source = std::fs::read_to_string(repo_root().join("src/i18n/locales/en.json"))
        .expect("en.json is readable");
    let locale: serde_json::Value = serde_json::from_str(&source).expect("en.json is valid JSON");
    let translated: BTreeSet<String> = locale["undo"]["gesture"]
        .as_object()
        .expect("the locale has undo sentences for gestures")
        .keys()
        .cloned()
        .collect();
    let missing: Vec<&String> = named.difference(&translated).collect();
    assert!(
        missing.is_empty(),
        "these gestures name themselves but have no sentence under undo.gesture: {missing:?}"
    );
    let stale: Vec<&String> = translated.difference(&named).collect();
    assert!(
        stale.is_empty(),
        "en.json has undo sentences for gestures nothing names: {stale:?}"
    );
}

/// The scanner leaves out what is only for tests, wherever it is written, and
/// nothing that stands after it.
#[test]
fn a_test_module_is_left_out_in_braces_and_in_a_file() {
    let source = "#[cfg(test)]\nmod tests;\npub(crate) fn kept() { a() }\n\
                  #[cfg(test)]\npub(crate) mod inside { fn gone() {} }\n\
                  #[cfg(test)]\nuse x::y;\nfn also_kept() {}\n";
    assert_eq!(common::test_files(source), ["tests"]);
    let left = common::without_test_modules(source);
    assert!(left.contains("fn kept() { a() }"), "{left}");
    assert!(left.contains("fn also_kept() {}"), "{left}");
    assert!(!left.contains("gone"), "{left}");

    let read = backend();
    for file in &read {
        assert!(!file.path.ends_with("/tests.rs"), "{}", file.path);
        assert!(!file.path.contains("/tests/"), "{}", file.path);
    }
}
