//! A channel brought in from a made-up folder: the shapes the owner's files
//! are written in, none of their words.

use rusqlite::Connection;
use serde_json::json;

use super::{apply, cooldown_of, plan, read};

const README: &str = "# DEMO — Demo Channel

## Identity

- A channel of night drives.
- One track every other day.

## Main rule: no tradition twice

Never repeat a tradition within three months.

## Literary register of descriptions

Short, warm, second person.

## Visual engine

### Artists (for cover prompt)

- Painter One
- Painter Two

### Banned in covers

- Neon signs

## Approved playlists

### Regions

- Night Roads
- Coastlines
";

const REGISTER: &str = "# DEMO — register

## Stop-list of patterns

| # | Pattern | Frequency | Rule |
|---|---------|-----------|------|
| 1 | **«cyber-city»** as a default scene | 12 | once a month at most |
| 2 | holo-prefix | 7 | never |
";

const BANK: &str = "# Bank of traditions

> Taken traditions rest 3 months before they return.

## Taken: plan 2027

- **2027-01:** Galician · Atlantis

## Reference

### Europe

| Region | Instruments | Devices | Character |
|--------|-------------|---------|-----------|
| **Galician** | gaita, pandeireta | duels | playful |
| Breton | bombarde, biniou | drones | stormy |
";

const PLAN: &str = "# DEMO — Plan

## 2027-01 ✅ — «Cold start» (2 tracks)

Arc: the month warms up.

| Date | Title | Tradition × Genre | BPM·key·mood | Sound | Cover | Artist | Playlists |
|------|-------|-------------------|--------------|-------|-------|--------|-----------|
| 01-05 Tue | Low Tide 🎙 | Galician (gaita) × Broken Beat 🇪🇺 | 126 · dorian · playful | pipes duel | A beach at dusk | Painter One | Night Roads |
| 01-07 Thu 📌 | Storm Pipes *(was: Storm Drums - a cliché)* | Breton × Techno | 130 · minor · stormy | bombarde | A lighthouse *(was: a pier)* | Painter Two | Coastlines |
";

const PACK: &str = "# 2027-01-05 (Demo Channel – Low Tide (Galician x Broken Beat))

### Title

```
Demo Channel – Low Tide (Galician x Broken Beat)
```

### Description

```
Two pipes, one beat. #Demo
```

### Duration

```
3:05
```

### Suno prompt

```
gaita duel, broken beat, warm sub
```

### Cover prompt

```
two pipers facing each other on a beach at dusk
```

### Playlists

- Night Roads
- Coastlines
";

fn folder() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("README.md"), README).unwrap();
    std::fs::write(dir.path().join("Реестр самоповторов.md"), REGISTER).unwrap();
    std::fs::write(dir.path().join("Банк традиций.md"), BANK).unwrap();
    std::fs::write(dir.path().join("План.md"), PLAN).unwrap();
    std::fs::create_dir(dir.path().join("Подборки")).unwrap();
    std::fs::write(dir.path().join("Подборки").join("DEMO - 2027-01.md"), PACK).unwrap();
    dir
}

fn channel_space() -> (Connection, String) {
    let conn = crate::db::open_in_memory().unwrap();
    crate::profile::seed(&conn, "track-channel").unwrap();
    let profile_id = crate::profile::active(&conn).unwrap().unwrap().id;
    (conn, profile_id)
}

/// The files are read by their shapes: sections, tables, months, packs.
#[test]
fn a_channels_folder_is_read_by_its_shapes() {
    let dir = folder();
    let channel = read::read(dir.path()).unwrap();
    assert_eq!(channel.patterns.len(), 2);
    assert_eq!(
        channel.patterns[0].pattern,
        "«cyber-city» as a default scene"
    );
    assert_eq!(channel.traditions.len(), 2);
    assert_eq!(channel.traditions[0].name, "Galician");
    assert_eq!(channel.traditions[0].group, "Europe");
    assert_eq!(
        channel.traditions[0].attributes,
        vec!["gaita", "pandeireta", "duels"]
    );
    assert_eq!(
        channel.taken,
        vec![(
            "2027-01".to_owned(),
            vec!["Galician".to_owned(), "Atlantis".to_owned()]
        )]
    );
    assert_eq!(channel.plan.len(), 1);
    let month = &channel.plan[0];
    assert_eq!(month.title.as_deref(), Some("Cold start"));
    assert_eq!(month.arc.as_deref(), Some("the month warms up."));
    assert_eq!(month.tracks[0].date, "2027-01-05");
    assert_eq!(month.tracks[0].title, "Low Tide");
    assert!(month.tracks[0].vocal);
    assert!(month.tracks[1].peak);
    // An editor's note in italics is the plan's history, not its words.
    assert_eq!(month.tracks[1].title, "Storm Pipes");
    let cover = month.tracks[1]
        .cells
        .iter()
        .find(|(column, _)| column == "Cover")
        .map(|(_, text)| text.as_str());
    assert_eq!(cover, Some("A lighthouse"));
    assert_eq!(channel.packs.len(), 1);
    assert_eq!(cooldown_of(BANK), Some(3));
}

/// Planned and applied: the passport, the register, the bank with its rest
/// and last uses, the month's collection, its tracks planned or booked with
/// what their pack says; applied again, nothing is written twice.
#[test]
fn a_channel_is_planned_and_applied_once() {
    let (conn, profile_id) = channel_space();
    let dir = folder();
    let channel = read::read(dir.path()).unwrap();
    let mut planned = plan(&conn, &profile_id, &channel).unwrap();
    planned.cooldown_months = cooldown_of(BANK);
    assert_eq!(planned.rules, vec!["Main rule: no tradition twice"]);
    assert!(
        planned
            .facts
            .iter()
            .any(|f| f.section == "artists" && f.body == "Painter One")
    );
    assert!(
        planned
            .facts
            .iter()
            .any(|f| f.section == "bans" && f.body == "Neon signs")
    );
    let listed: Vec<(&str, Option<&str>)> = planned
        .playlists
        .iter()
        .map(|one| (one.title.as_str(), one.topic.as_deref()))
        .collect();
    assert_eq!(
        listed,
        [
            ("Night Roads", Some("Regions")),
            ("Coastlines", Some("Regions"))
        ]
    );
    assert!(planned.facts.iter().all(|f| f.section != "playlists"));
    assert!(planned.facts.iter().any(|f| f.section == "voice"));
    let low_tide = &planned.months[0].tracks[0];
    assert_eq!(low_tide.fields["tradition"], json!("Galician (gaita)"));
    assert_eq!(low_tide.fields["genre"], json!("Broken Beat"));
    assert_eq!(low_tide.fields["bpm"], json!(126.0));
    assert_eq!(low_tide.fields["duration"], json!("3:05"));
    assert_eq!(
        low_tide.suno.as_deref(),
        Some("gaita duel, broken beat, warm sub")
    );
    assert_eq!(
        low_tide.release["playlists"],
        json!("Night Roads, Coastlines")
    );
    assert!(planned.conflicts.is_empty(), "{:?}", planned.conflicts);

    let done = apply(&conn, &planned).unwrap();
    assert_eq!(done.collections, 1);
    assert_eq!(done.works, 2);
    assert_eq!(
        done.releases, 1,
        "the packed track is booked; the other is planned"
    );
    assert_eq!(done.terms, 2);
    assert_eq!(done.playlists, 2);
    let held: Vec<(String, usize)> = crate::playlist::views(&conn, &profile_id)
        .unwrap()
        .into_iter()
        .map(|one| (one.playlist.title, one.items.len()))
        .collect();
    assert_eq!(
        held,
        [("Night Roads".to_owned(), 1), ("Coastlines".to_owned(), 1)],
        "the booked track stands in both its pack names"
    );
    assert_eq!(done.traditions, 3, "two of the tables and one only taken");

    let works = crate::score::catalogue(&conn, &profile_id).unwrap();
    let storm = works.iter().find(|w| w.title == "Storm Pipes").unwrap();
    assert!(
        crate::work_plan::of_work(&conn, &storm.work_id)
            .unwrap()
            .is_some()
    );
    let root = crate::note::root_card(
        &conn,
        &profile_id,
        &crate::profile::config_for(&conn, &profile_id).unwrap(),
    )
    .unwrap()
    .unwrap();
    let basque = crate::canon::fact::in_section(&conn, &root.id, "bank")
        .unwrap()
        .into_iter()
        .find(|f| f.body == "Galician")
        .unwrap();
    assert_eq!(basque.data["cooldown_months"], json!(3));
    assert_eq!(basque.data["last_used_at"], json!("2027-01-15"));

    // Again: the works are there by title, the facts by their words.
    let again = plan(&conn, &profile_id, &channel).unwrap();
    assert!(again.months[0].tracks.iter().all(|t| t.existing.is_some()));
    let twice = apply(&conn, &again).unwrap();
    assert_eq!(
        (
            twice.works,
            twice.facts,
            twice.terms,
            twice.traditions,
            twice.playlists
        ),
        (0, 0, 0, 0, 0)
    );
}

/// A month's media folder gives each track the files named after it; a file
/// no track is named after is a conflict.
#[test]
fn a_tracks_files_are_found_by_its_title() {
    let (conn, profile_id) = channel_space();
    let dir = folder();
    let channel = read::read(dir.path()).unwrap();
    let mut planned = plan(&conn, &profile_id, &channel).unwrap();
    let media = tempfile::tempdir().unwrap();
    let month = media.path().join("2027-01").join("DEMO - 2027-01");
    std::fs::create_dir_all(&month).unwrap();
    for name in [
        "Demo Channel – Low Tide (Galician x Broken Beat).mp3",
        "Demo Channel – Low Tide (Galician x Broken Beat).jpeg",
        "Demo Channel – Someone Else (Nowhere).mp3",
    ] {
        std::fs::write(month.join(name), b"x").unwrap();
    }
    super::media(&mut planned, media.path(), "DEMO");
    assert_eq!(planned.months[0].tracks[0].files.len(), 2);
    assert_eq!(planned.conflicts.len(), 1, "{:?}", planned.conflicts);
}

/// A row is kept as it is written (v0.180): a genre in a column of its own, a
/// key's flat and the arrow between two, a song sung in words, the playlists
/// of a row no pack fills - and what no field takes is said, not dropped.
#[test]
fn a_planned_row_loses_nothing_it_says() {
    let dir = folder();
    std::fs::write(
        dir.path().join("План.md"),
        "# DEMO — Plan

## 2027-02 — «Thaw»

| Date | Title | Genre | BPM·key·mood | Playlists | Remark |
|------|-------|-------|--------------|-----------|--------|
| 02-02 Tue 🎤 | «Ice» on the *Pier* | Dub Techno | 124 · E♭ minor→major · calm · cold | Night Roads | ask for a remix |
| 02-04 Thu 🧊 | Slow Water | House | fast · A♭ major | – | |
",
    )
    .unwrap();
    let (conn, profile_id) = channel_space();
    let channel = read::read(dir.path()).unwrap();
    let mut planned = plan(&conn, &profile_id, &channel).unwrap();
    planned
        .conflicts
        .retain(|one| !one.contains("a pack track"));
    let [ice, water] = &planned.months[0].tracks[..] else {
        panic!("two rows: {:?}", planned.months[0].tracks);
    };
    assert_eq!(ice.title, "«Ice» on the Pier");
    assert_eq!(ice.fields["genre"], json!("Dub Techno"));
    assert_eq!(ice.fields["key"], json!("E♭ minor→major"));
    assert_eq!(ice.fields["mood"], json!("calm · cold"));
    assert_eq!(ice.fields["slot_flags"], json!(["vocal"]));
    assert_eq!(ice.note.as_deref(), Some("Playlists: Night Roads"));
    assert_eq!(water.fields["key"], json!("A♭ major"));
    assert_eq!(
        planned.conflicts,
        [
            "2027-02-04 Slow Water: a tempo that is not a number: fast",
            "2027-02-04 Slow Water: a mark with no meaning here: 🧊",
            "the plan's column \"Remark\" is not read: no field of a track is for it",
        ]
    );

    apply(&conn, &planned).unwrap();
    let works = crate::score::catalogue(&conn, &profile_id).unwrap();
    let id = &works
        .iter()
        .find(|work| work.title == ice.title)
        .unwrap()
        .work_id;
    let slot = crate::work_plan::of_work(&conn, id).unwrap().unwrap();
    assert_eq!(slot.note.as_deref(), Some("Playlists: Night Roads"));

    // Brought in by a version that lost the genre: given it now, and what
    // was set by hand since stays.
    conn.execute(
        "UPDATE work SET meta = json_set(json_remove(meta, '$.genre'), '$.mood', 'mine') WHERE id = ?1",
        [id],
    )
    .unwrap();
    let again = plan(&conn, &profile_id, &channel).unwrap();
    let done = apply(&conn, &again).unwrap();
    assert_eq!((done.works, done.filled), (0, 1));
    let work = crate::work::get(&conn, id).unwrap().unwrap();
    assert_eq!(work.meta["genre"], json!("Dub Techno"));
    assert_eq!(work.meta["mood"], json!("mine"));
}
