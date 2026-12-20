//! A channel brought in from the folder a previous system kept it in (v0.154,
//! FR-20 20.5): `kilna --import-channel <dir>` reads the channel's README,
//! its register of repeats, its bank of traditions, its plan and its month
//! packs into a space made from the music channel profile - a plan and a
//! report unless `--apply` is said, a copy of the space kept before anything
//! is written, every row it writes one unit.
//!
//! What a channel says is never read for its meaning: a section goes to the
//! passport by the words of its heading, a table's column by the words of its
//! header, a track by its title.

pub mod archive;
pub mod read;

use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::error::{Error, Result};
use read::{Channel, Section};

/// The kind of collection a month's tracks are gathered in.
const MONTH_PACK: &str = "month_pack";

/// A fact for the passport: its section, its words, and a slot's name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PassportFact {
    pub section: String,
    pub body: String,
    pub slot: Option<String>,
}

/// A playlist the README names, under the heading it is listed under.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PlannedPlaylist {
    pub title: String,
    pub topic: Option<String>,
}

/// A track to make or to fill: its plan and what its pack says.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Track {
    pub date: String,
    pub title: String,
    /// The work of that title already in the space: filled where empty,
    /// never made twice.
    pub existing: Option<String>,
    pub fields: Map<String, Value>,
    pub suno: Option<String>,
    pub cover: Option<String>,
    pub release: Map<String, Value>,
    /// What its planned slot is told when no pack books it yet: the
    /// playlists the plan names for it (v0.180).
    pub note: Option<String>,
    /// The files of its month's media folder named after it: its track,
    /// its picture.
    pub files: Vec<String>,
}

/// A month: its collection and its tracks.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Month {
    pub month: String,
    pub title: String,
    pub arc: Option<String>,
    pub tracks: Vec<Track>,
}

/// An item for the bank.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct BankItem {
    pub name: String,
    pub group: String,
    pub attributes: Vec<String>,
    pub note: String,
    /// The last month it was taken in, `YYYY-MM`.
    pub taken: Option<String>,
}

/// What bringing a channel in would do.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Plan {
    pub facts: Vec<PassportFact>,
    /// The channel's playlists, for the space's own table of them (v0.251).
    pub playlists: Vec<PlannedPlaylist>,
    /// The README's sections that state rules - to be written as quotas by
    /// a person: a rule in prose is not a predicate a machine can read.
    pub rules: Vec<String>,
    pub terms: Vec<(String, String)>,
    pub traditions: Vec<BankItem>,
    pub cooldown_months: Option<u64>,
    pub months: Vec<Month>,
    /// What could not be placed: a pack track no plan row names, and so on.
    pub conflicts: Vec<String>,
    /// The tracks of the archive from before the plan, to bring in as works
    /// that went out on their day (v0.164).
    pub archive: Vec<archive::ArchiveTrack>,
    /// Tracks of the archive passed over: a work of that title is here.
    pub archive_held: usize,
    /// Where the channel's files are to live, when this run says it.
    pub setup: Option<Setup>,
    /// What the channel is called - the space's name - for its releases'
    /// titles, `<Channel> – <Title> (<Formula>)`.
    pub channel_name: String,
}

/// Where a channel's files live (v0.164): its media folder, and what a
/// track's folder and its files are called under it - a month's folder the
/// month's tracks share, each file named after its track.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Setup {
    pub root: String,
    pub folder: Option<String>,
    pub files_named: Option<String>,
}

/// Which passport section a README section's words go to, by its heading.
fn section_for(heading: &str) -> &'static str {
    let lower = heading.to_lowercase();
    if lower.contains("плейлист") || lower.contains("playlist") {
        "playlists"
    } else if lower.contains("регистр")
        || lower.contains("register")
        || lower.contains("voice")
        || lower.contains("голос")
    {
        "voice"
    } else if lower.contains("запрещ") || lower.contains("ловушк") || lower.contains("ban")
    {
        "bans"
    } else if lower.contains("художник") || lower.contains("artist") {
        "artists"
    } else {
        "identity"
    }
}

/// The statements of a block of words: its bullets and its paragraphs, a
/// table's lines and quotes left out.
fn statements(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('|') && !line.starts_with('>'))
        .map(|line| {
            line.trim_start_matches(['-', '*', '•'])
                .trim()
                .replace("**", "")
                .replace('`', "")
        })
        .filter(|line| !line.is_empty())
        .collect()
}

/// The playlists a block of words lists - one a bullet, or several on a line
/// with a ` · ` between - and what it says about them in prose.
fn listed(text: &str) -> (Vec<String>, String) {
    let mut names = Vec::new();
    let mut prose = String::new();
    for line in text.lines() {
        let bullet = line.trim_start().starts_with(['-', '*', '•']);
        for said in statements(line) {
            if said.ends_with('.') || !(bullet || said.contains(" · ")) {
                prose.push_str(&format!("{said}\n"));
            } else {
                names.extend(
                    said.split(" · ")
                        .map(str::trim)
                        .filter(|name| !name.is_empty())
                        .map(str::to_owned),
                );
            }
        }
    }
    (names, prose)
}

/// The passport facts of the README: a section's words under the section
/// its heading names - an identity's as named slots - and the parts of a
/// section by their own headings. The playlists it lists are the space's own
/// (v0.251), and only what is said about them stays in the passport.
fn passport(readme: &[Section], plan: &mut Plan) {
    let mut push = |section: &str, slot: Option<String>, text: &str, topic: Option<&str>| {
        let prose;
        let text = if section == "playlists" {
            let (names, rest) = listed(text);
            plan.playlists
                .extend(names.into_iter().map(|title| PlannedPlaylist {
                    title,
                    topic: topic.map(str::to_owned),
                }));
            prose = rest;
            &prose
        } else {
            text
        };
        for body in statements(text) {
            let slot = match section {
                "identity" => slot.clone().or_else(|| Some("-".into())),
                _ => None,
            };
            plan.facts.push(PassportFact {
                section: section.into(),
                body,
                slot,
            });
        }
    };
    for section in readme {
        let lower = section.heading.to_lowercase();
        if lower.contains("правил") || lower.contains("rule") {
            plan.rules.push(section.heading.clone());
        }
        let target = section_for(&section.heading);
        push(target, Some(section.heading.clone()), &section.body, None);
        for (heading, body) in &section.parts {
            let part = section_for(heading);
            let target = if part == "identity" { target } else { part };
            push(target, Some(heading.clone()), body, Some(heading));
        }
    }
}

/// The words a plan's columns are known by, in either language.
const TRADITION: &[&str] = &["традиц", "tradition"];
const GENRE: &[&str] = &["жанр", "genre"];
const TEMPO: &[&str] = &["bpm"];
const SOUND: &[&str] = &["звук", "sound"];
const COVER: &[&str] = &["обложк", "cover"];
const ARTIST: &[&str] = &["худ", "artist"];
const PLAYLISTS: &[&str] = &["плейлист", "playlist"];
const COLUMNS: [&[&str]; 7] = [TRADITION, GENRE, TEMPO, SOUND, COVER, ARTIST, PLAYLISTS];

/// Whether a column's heading says one of `words`.
fn headed(header: &str, words: &[&str]) -> bool {
    let header = header.to_lowercase();
    words.iter().any(|word| header.contains(word))
}

/// A plan row's cell by the words of its column.
fn cell<'a>(cells: &'a [(String, String)], words: &[&str]) -> Option<&'a str> {
    cells
        .iter()
        .find(|(header, _)| headed(header, words))
        .map(|(_, value)| value.as_str())
        .filter(|value| !value.is_empty())
}

/// What a planned row says of its track.
#[derive(Default)]
struct Told {
    fields: Map<String, Value>,
    release: Map<String, Value>,
    note: Option<String>,
    /// What it says that no field took.
    unplaced: Vec<String>,
}

/// A planned track's fields, read off its row.
fn fields_of(track: &read::PlannedTrack) -> Told {
    let mut told = Told::default();
    let fields = &mut told.fields;
    if let Some(formula) = cell(&track.cells, TRADITION) {
        match formula
            .split_once('×')
            .or_else(|| formula.split_once(" x "))
        {
            Some((tradition, genre)) => {
                fields.insert("tradition".into(), json!(tradition.trim()));
                fields.insert("genre".into(), json!(genre.trim()));
            }
            None => {
                fields.insert("tradition".into(), json!(formula.trim()));
            }
        }
    }
    // A genre in a column of its own (v0.180), beside a tradition's or alone.
    if let Some((_, genre)) = track.cells.iter().find(|(header, value)| {
        headed(header, GENRE) && !headed(header, TRADITION) && !value.is_empty()
    }) {
        fields.insert("genre".into(), json!(genre));
    }
    if let Some(sound) = cell(&track.cells, TEMPO) {
        let parts: Vec<&str> = sound.split('·').map(str::trim).collect();
        match parts.first().map(|bpm| (bpm, bpm.parse::<f64>())) {
            Some((_, Ok(bpm))) => {
                fields.insert("bpm".into(), json!(bpm));
            }
            Some((said, Err(_))) if !matches!(*said, "" | "-" | "–" | "—") => {
                told.unplaced
                    .push(format!("a tempo that is not a number: {said}"));
            }
            _ => {}
        }
        if let Some(key) = parts.get(1).filter(|key| !key.is_empty()) {
            fields.insert("key".into(), json!(key));
        }
        let mood = parts.get(2..).unwrap_or_default().join(" · ");
        if !mood.is_empty() {
            fields.insert("mood".into(), json!(mood));
        }
    }
    if let Some(sound) = cell(&track.cells, SOUND) {
        fields.insert("sound_design".into(), json!(sound));
    }
    if let Some(cover) = cell(&track.cells, COVER) {
        fields.insert("cover_idea".into(), json!(cover));
    }
    if let Some(artist) = cell(&track.cells, ARTIST) {
        fields.insert("artist_register".into(), json!(artist));
    }
    let mut flags = Vec::new();
    if track.peak {
        flags.push(json!("peak"));
    }
    if track.vocal {
        flags.push(json!("vocalise"));
    }
    if track.sung {
        flags.push(json!("vocal"));
    }
    if !flags.is_empty() {
        fields.insert("slot_flags".into(), Value::Array(flags));
    }
    if let Some((header, playlists)) = track
        .cells
        .iter()
        .find(|(header, value)| headed(header, PLAYLISTS) && !value.is_empty())
    {
        told.release.insert("playlists".into(), json!(playlists));
        // Said in the plan's own words: no field of a planned slot is for it.
        told.note = Some(format!("{header}: {playlists}"));
    }
    for mark in &track.unread {
        told.unplaced
            .push(format!("a mark with no meaning here: {mark}"));
    }
    told
}

/// A pack's title out of its heading: `<channel> – <title> (<formula>)`.
fn pack_title(heading: &str) -> String {
    let after = heading
        .split_once(" – ")
        .or_else(|| heading.split_once(" - "))
        .map_or(heading, |(_, rest)| rest);
    let title = match after.rfind(" (") {
        Some(at) if after.ends_with(')') => &after[..at],
        _ => after,
    };
    title.trim().to_owned()
}

/// A block of a pack by the words of its heading.
fn block<'a>(blocks: &'a [(String, String)], words: &[&str]) -> Option<&'a str> {
    blocks
        .iter()
        .find(|(heading, _)| {
            let heading = heading.to_lowercase();
            words.iter().any(|word| heading.contains(word))
        })
        .map(|(_, body)| body.as_str())
        .filter(|body| !body.is_empty())
}

/// The plan of bringing `channel` into the space `conn` holds.
pub fn plan(conn: &Connection, profile_id: &str, channel: &Channel) -> Result<Plan> {
    let mut out = Plan::default();
    passport(&channel.readme, &mut out);
    out.terms = channel
        .patterns
        .iter()
        .map(|one| {
            (
                one.pattern.trim_matches(['«', '»', '"']).trim().to_owned(),
                one.rule.clone(),
            )
        })
        .filter(|(word, _)| !word.is_empty())
        .collect();

    // The bank: each tradition of the tables, and the last month each was
    // taken in; a taken one the tables do not name joins as its own item.
    let last_taken = |name: &str| {
        channel
            .taken
            .iter()
            .filter(|(_, names)| {
                names
                    .iter()
                    .any(|one| one.to_lowercase().starts_with(&name.to_lowercase()))
            })
            .map(|(month, _)| month.clone())
            .max()
    };
    for one in &channel.traditions {
        out.traditions.push(BankItem {
            name: one.name.clone(),
            group: one.group.clone(),
            attributes: one.attributes.clone(),
            note: one.note.clone(),
            taken: last_taken(&one.name),
        });
    }
    for (month, names) in &channel.taken {
        for name in names {
            let known = out
                .traditions
                .iter()
                .any(|known| name.to_lowercase().starts_with(&known.name.to_lowercase()));
            if !known && !out.traditions.iter().any(|known| known.name == *name) {
                out.traditions.push(BankItem {
                    name: name.clone(),
                    taken: Some(month.clone()),
                    ..BankItem::default()
                });
            }
        }
    }

    let works = crate::score::catalogue(conn, profile_id)?;
    let existing = |title: &str| {
        works
            .iter()
            .find(|work| read::bare(&work.title) == read::bare(title))
            .map(|work| work.work_id.clone())
    };
    let mut unread: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
    for month in &channel.plan {
        let mut planned = Month {
            month: month.month.clone(),
            title: month.title.clone().unwrap_or_else(|| month.month.clone()),
            arc: month.arc.clone(),
            tracks: Vec::new(),
        };
        for track in &month.tracks {
            let told = fields_of(track);
            for one in &told.unplaced {
                out.conflicts
                    .push(format!("{} {}: {one}", track.date, track.title));
            }
            unread.extend(
                track
                    .cells
                    .iter()
                    .filter(|(header, value)| {
                        !value.is_empty() && !COLUMNS.iter().any(|words| headed(header, words))
                    })
                    .map(|(header, _)| header.as_str()),
            );
            planned.tracks.push(Track {
                date: track.date.clone(),
                title: track.title.clone(),
                existing: existing(&track.title),
                fields: told.fields,
                release: told.release,
                note: told.note,
                ..Track::default()
            });
        }
        out.months.push(planned);
    }
    for header in unread {
        out.conflicts.push(format!(
            "the plan's column \"{header}\" is not read: no field of a track is for it"
        ));
    }
    // The packs fill the plan's tracks of the same title: the prompt, the
    // cover, what the release goes out under.
    for pack in &channel.packs {
        let title = pack_title(&pack.heading);
        let found = out
            .months
            .iter_mut()
            .flat_map(|month| month.tracks.iter_mut())
            .find(|track| read::bare(&track.title) == read::bare(&title));
        let Some(track) = found else {
            out.conflicts.push(format!(
                "{} {title}: a pack track no plan row names",
                pack.date
            ));
            continue;
        };
        if track.date != pack.date {
            out.conflicts.push(format!(
                "{title}: planned for {}, packed for {}",
                track.date, pack.date
            ));
        }
        track.suno = block(&pack.blocks, &["suno"]).map(str::to_owned);
        track.cover = block(&pack.blocks, &["cover"]).map(str::to_owned);
        if let Some(name) = block(&pack.blocks, &["назван", "title"]) {
            track.release.insert("title".into(), json!(name));
        }
        if let Some(description) = block(&pack.blocks, &["описан", "description"]) {
            track
                .release
                .insert("description".into(), json!(description));
        }
        if let Some(playlists) = block(&pack.blocks, &["playlist", "плейлист"]) {
            let joined = statements(playlists).join(", ");
            track.release.insert("playlists".into(), json!(joined));
        }
        if let Some(duration) = block(&pack.blocks, &["продолж", "duration"])
            && let Some(first) = statements(duration).first()
        {
            track.fields.insert("duration".into(), json!(first));
        }
    }
    Ok(out)
}

/// Give a track brought in before what its row says and it does not hold
/// (v0.180): a field left empty, the note of its slot. What it holds stays.
/// Says whether there was anything to give.
fn fill(conn: &Connection, work_id: &str, track: &Track) -> Result<bool> {
    use crate::actions;
    let Some(work) = crate::work::get(conn, work_id)? else {
        return Ok(false);
    };
    let missing: Map<String, Value> = track
        .fields
        .iter()
        .filter(|(key, _)| work.meta.get(key.as_str()).is_none_or(Value::is_null))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    let mut filled = !missing.is_empty();
    if filled {
        actions::work::update(
            conn,
            work_id,
            crate::work::WorkPatch {
                meta: Some(missing),
                ..crate::work::WorkPatch::default()
            },
        )?;
    }
    if let (Some(note), Some(slot)) = (&track.note, crate::work_plan::of_work(conn, work_id)?)
        && slot.note.is_none()
    {
        actions::work_plan::update(
            conn,
            &slot.id,
            crate::work_plan::WorkPlanPatch {
                note: Some(Some(note.clone())),
                ..crate::work_plan::WorkPlanPatch::default()
            },
        )?;
        filled = true;
    }
    Ok(filled)
}

/// The files of a channel's media named after its tracks: under
/// `<root>/<YYYY-MM>/<channel> - <YYYY-MM>/`, each file called as its pack
/// is - `<channel> – <title> (<formula>).<ext>`.
pub fn media(plan: &mut Plan, root: &Path, channel: &str) {
    for month in &mut plan.months {
        let dir = root
            .join(&month.month)
            .join(format!("{channel} - {}", month.month));
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut files: Vec<PathBuf> = entries
            .filter_map(std::result::Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.is_file())
            .collect();
        files.sort();
        for file in files {
            let Some(stem) = file.file_stem().and_then(|stem| stem.to_str()) else {
                continue;
            };
            let title = read::bare(&pack_title(stem));
            match month
                .tracks
                .iter_mut()
                .find(|track| read::bare(&track.title) == title)
            {
                Some(track) => track.files.push(file.display().to_string()),
                None => plan.conflicts.push(format!(
                    "{}: a file no track of the month is named after",
                    file.display()
                )),
            }
        }
    }
}

/// The cooldown a bank states in its own words: the first `N месяц…` or
/// `N month…` of its page.
pub fn cooldown_of(text: &str) -> Option<u64> {
    let lower = text.to_lowercase();
    for marker in ["месяц", "month"] {
        if let Some(at) = lower.find(marker) {
            let before: String = lower[..at]
                .chars()
                .rev()
                .skip_while(|c| c.is_whitespace())
                .take_while(char::is_ascii_digit)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            if let Ok(months) = before.parse() {
                return Some(months);
            }
        }
    }
    None
}

/// What applying wrote.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Applied {
    pub facts: usize,
    pub playlists: usize,
    pub terms: usize,
    pub traditions: usize,
    pub collections: usize,
    pub works: usize,
    /// Tracks brought in before and given now what they lacked (v0.180).
    pub filled: usize,
    pub releases: usize,
    pub files: usize,
    /// Releases marked out on their day: a packed track whose day has passed.
    pub released: usize,
    /// Works made from the archive.
    pub archived: usize,
}

/// Write the plan into the space, as one unit; the files of the tracks are
/// copied into `media`, the space's own folder of files.
pub fn apply(conn: &Connection, plan: &Plan) -> Result<Applied> {
    apply_with(conn, plan, None)
}

/// [`apply`], with the space's folder of files when the tracks bring some.
pub fn apply_with(conn: &Connection, plan: &Plan, media: Option<&Path>) -> Result<Applied> {
    use crate::actions;
    crate::db::unit::atomically(conn, |tx| {
        let profile_id = actions::active_profile_id(tx)?;
        let config = crate::profile::config_for(tx, &profile_id)?;
        let mut done = Applied::default();
        let root = match crate::note::root_card(tx, &profile_id, &config)? {
            Some(card) => card,
            None => actions::canon::seed_passport(tx, "Channel")?
                .ok_or_else(|| Error::refused("channel.noPassport"))?,
        };
        let held: Vec<(String, String)> = crate::canon::fact::for_card(tx, &root.id)?
            .into_iter()
            .map(|fact| (fact.section, fact.body))
            .collect();
        for fact in &plan.facts {
            if held
                .iter()
                .any(|(section, body)| *section == fact.section && *body == fact.body)
            {
                continue;
            }
            let mut data = Map::new();
            if let Some(slot) = &fact.slot {
                data.insert("slot".into(), json!(slot));
            }
            actions::canon::add_fact(
                tx,
                crate::canon::NewFact {
                    note_id: root.id.clone(),
                    section: fact.section.clone(),
                    body: fact.body.clone(),
                    data,
                    ..crate::canon::NewFact::default()
                },
            )?;
            done.facts += 1;
        }
        // The README's playlists, then the ones only a track names: what the
        // plan says of a track is not lost for the README leaving it out.
        for one in &plan.playlists {
            done.playlists += usize::from(keep_playlist(tx, &profile_id, &one.title, &one.topic)?);
        }
        for track in plan.months.iter().flat_map(|month| &month.tracks) {
            let Some(said) = track.release.get("playlists") else {
                continue;
            };
            let known = crate::playlist::list(tx, &profile_id)?;
            for name in crate::playlist::read(&known, said).1 {
                done.playlists += usize::from(keep_playlist(tx, &profile_id, &name, &None)?);
            }
        }
        for (word, rule) in &plan.terms {
            if crate::register::find_word(tx, &profile_id, word, None)?.is_some() {
                continue;
            }
            actions::register::create(
                tx,
                crate::register::NewTerm {
                    word: word.clone(),
                    kind: Some(crate::register::TermKind::Pattern),
                    scope: crate::register::TermScope::VisualMotif,
                    note: Some(rule.clone()).filter(|rule| !rule.is_empty()),
                    ..crate::register::NewTerm::default()
                },
            )?;
            done.terms += 1;
        }
        for BankItem {
            name,
            group,
            attributes,
            note,
            taken,
        } in &plan.traditions
        {
            if held
                .iter()
                .any(|(section, body)| section == "bank" && body == name)
            {
                continue;
            }
            let mut data = Map::new();
            if !group.is_empty() {
                data.insert("group".into(), json!(group));
            }
            if !attributes.is_empty() {
                data.insert("attributes".into(), json!(attributes));
            }
            if !note.is_empty() {
                data.insert("note".into(), json!(note));
            }
            if let Some(months) = plan.cooldown_months {
                data.insert("cooldown_months".into(), json!(months));
            }
            if let Some(month) = taken {
                data.insert("last_used_at".into(), json!(format!("{month}-15")));
            }
            actions::canon::add_fact(
                tx,
                crate::canon::NewFact {
                    note_id: root.id.clone(),
                    section: "bank".into(),
                    body: name.clone(),
                    data,
                    ..crate::canon::NewFact::default()
                },
            )?;
            done.traditions += 1;
        }
        // Where the files live comes first: a track's files are attached
        // where they lie, under the media folder this sets (v0.164).
        if let Some(setup) = &plan.setup {
            crate::folder::set_root(
                tx,
                &profile_id,
                Some(setup.root.as_str()),
                &crate::time::now(),
            )?;
            if setup.folder.is_some() || setup.files_named.is_some() {
                let mut config = crate::profile::config_for(tx, &profile_id)?;
                for kind in &mut config.work_kinds {
                    if kind.key == "track" {
                        if setup.folder.is_some() {
                            kind.folder.clone_from(&setup.folder);
                        }
                        if setup.files_named.is_some() {
                            kind.files_named.clone_from(&setup.files_named);
                        }
                    }
                }
                actions::profile::update_config(tx, &profile_id, &config)?;
            }
        }
        let today = crate::time::now().chars().take(10).collect::<String>();
        let collections = crate::collection::list(tx, &profile_id)?;
        let config = crate::profile::config_for(tx, &profile_id)?;
        // A pack whose kind keeps the arc of its month is told it there
        // (v0.179); one without the field is told it in its description.
        let keeps_arc = config
            .collection_kinds
            .iter()
            .filter(|kind| kind.key == MONTH_PACK)
            .flat_map(|kind| &kind.fields)
            .any(|field| field.key == "arc");
        for month in &plan.months {
            let gathered = match collections.iter().find(|one| one.title == month.title) {
                Some(found) => found.id.clone(),
                None => {
                    done.collections += 1;
                    let mut meta = serde_json::Map::new();
                    meta.insert(config.month_key(MONTH_PACK).to_owned(), json!(month.month));
                    if let Some(arc) = month.arc.as_ref().filter(|_| keeps_arc) {
                        meta.insert("arc".into(), json!(arc));
                    }
                    actions::collection::create(
                        tx,
                        crate::collection::NewCollection {
                            kind: MONTH_PACK.into(),
                            title: month.title.clone(),
                            description: month.arc.clone().filter(|_| !keeps_arc),
                            meta: Some(meta),
                            target_size: None,
                            due_on: None,
                        },
                    )?
                    .id
                }
            };
            for track in &month.tracks {
                if let Some(existing) = &track.existing {
                    // Brought in before: what went out since is marked so.
                    if track.release.contains_key("title") && track.date < today {
                        done.released += mark_gone_out(tx, existing, &today)?;
                    }
                    done.filled += usize::from(fill(tx, existing, track)?);
                    continue;
                }
                let work = actions::work::create(
                    tx,
                    crate::work::NewWork {
                        kind: "track".into(),
                        title: track.title.clone(),
                        collection_id: Some(gathered.clone()),
                        meta: Some(track.fields.clone()),
                        ..crate::work::NewWork::default()
                    },
                )?;
                done.works += 1;
                if let Some(suno) = &track.suno {
                    actions::version::create(
                        tx,
                        &work.id,
                        crate::work::version::NewVersion {
                            role: "suno_prompt".into(),
                            body: suno.clone(),
                            ..crate::work::version::NewVersion::default()
                        },
                    )?;
                }
                if let Some(cover) = &track.cover {
                    let mut drawn = work.cover.clone();
                    drawn.scene = cover.clone();
                    actions::work::update(
                        tx,
                        &work.id,
                        crate::work::WorkPatch {
                            cover: Some(drawn),
                            ..crate::work::WorkPatch::default()
                        },
                    )?;
                }
                if let Some(media) = media {
                    for file in &track.files {
                        actions::asset::attach(
                            tx,
                            media,
                            file,
                            crate::asset::NewAsset {
                                work_id: Some(work.id.clone()),
                                ..crate::asset::NewAsset::default()
                            },
                        )?;
                        done.files += 1;
                    }
                }
                if track.release.contains_key("title") {
                    let booked = actions::release::create(
                        tx,
                        crate::release::NewRelease {
                            work_id: work.id.clone(),
                            kind: "youtube".into(),
                            scheduled_at: Some(track.date.clone()),
                            meta: Some(track.release.clone()),
                            scheduled_time: None,
                            time_zone: None,
                        },
                    )?;
                    done.releases += 1;
                    // A packed track whose day has passed went out on it.
                    if track.date < today {
                        actions::release::mark_released(
                            tx,
                            &booked.id,
                            None,
                            Some(track.date.clone()),
                            None,
                        )?;
                        done.released += 1;
                    }
                } else {
                    actions::work_plan::plan(
                        tx,
                        crate::work_plan::NewWorkPlan {
                            work_id: work.id.clone(),
                            scheduled_at: track.date.clone(),
                            note: track.note.clone(),
                        },
                    )?;
                }
            }
        }
        let channel = plan.channel_name.as_str();
        for track in &plan.archive {
            let mut fields = Map::new();
            if let Some(formula) = &track.formula {
                match split_formula(formula) {
                    (Some(tradition), genre) => {
                        fields.insert("tradition".into(), json!(tradition));
                        fields.insert("genre".into(), json!(genre));
                    }
                    (None, genre) => {
                        fields.insert("genre".into(), json!(genre));
                    }
                }
            }
            let work = actions::work::create(
                tx,
                crate::work::NewWork {
                    kind: "track".into(),
                    title: track.title.clone(),
                    meta: Some(fields),
                    ..crate::work::NewWork::default()
                },
            )?;
            done.archived += 1;
            let heading = match &track.formula {
                Some(formula) if !channel.is_empty() => {
                    format!("{channel} – {} ({formula})", track.title)
                }
                Some(formula) => format!("{} ({formula})", track.title),
                None if !channel.is_empty() => format!("{channel} – {}", track.title),
                None => track.title.clone(),
            };
            let booked = actions::release::create(
                tx,
                crate::release::NewRelease {
                    work_id: work.id.clone(),
                    kind: "youtube".into(),
                    scheduled_at: Some(track.date.clone()),
                    meta: Some([("title".to_owned(), json!(heading))].into_iter().collect()),
                    scheduled_time: None,
                    time_zone: None,
                },
            )?;
            actions::release::mark_released(tx, &booked.id, None, Some(track.date.clone()), None)?;
            done.releases += 1;
            done.released += 1;
            if let Some(media) = media {
                for (file, picture) in &track.files {
                    actions::asset::attach(
                        tx,
                        media,
                        file,
                        crate::asset::NewAsset {
                            work_id: Some(work.id.clone()),
                            kind: picture.then(|| crate::asset::COVER.to_owned()),
                            ..crate::asset::NewAsset::default()
                        },
                    )?;
                    done.files += 1;
                }
            }
        }
        Ok(done)
    })
}

/// Make a playlist the channel names, unless the space has it: whether it was
/// made.
fn keep_playlist(
    conn: &Connection,
    profile_id: &str,
    title: &str,
    topic: &Option<String>,
) -> Result<bool> {
    // Dashes standing for "none" in a table's cell are no name.
    if !title.chars().any(char::is_alphanumeric)
        || crate::playlist::find(conn, profile_id, title)?.is_some()
    {
        return Ok(false);
    }
    crate::actions::playlist::create(
        conn,
        crate::playlist::NewPlaylist {
            title: title.to_owned(),
            topic: topic.clone(),
            ..crate::playlist::NewPlaylist::default()
        },
    )?;
    Ok(true)
}

/// A formula as its tradition and genre: `Ossetian x Industrial Techno`,
/// `India × Electronica`; one with no cross is a genre alone.
fn split_formula(formula: &str) -> (Option<String>, String) {
    for cross in [" x ", " X ", " × "] {
        if let Some((tradition, genre)) = formula.split_once(cross) {
            return (Some(tradition.trim().to_owned()), genre.trim().to_owned());
        }
    }
    (None, formula.trim().to_owned())
}

/// Mark out on their day the work's booked releases whose day has passed;
/// how many were marked.
fn mark_gone_out(conn: &Connection, work_id: &str, today: &str) -> Result<usize> {
    let due: Vec<(String, String)> = conn
        .prepare(
            "SELECT id, scheduled_at FROM release
             WHERE work_id = ?1 AND released_at IS NULL AND scheduled_at IS NOT NULL
               AND substr(scheduled_at, 1, 10) < ?2",
        )?
        .query_map(rusqlite::params![work_id, today], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    for (id, day) in &due {
        crate::actions::release::mark_released(
            conn,
            id,
            None,
            Some(day.chars().take(10).collect()),
            None,
        )?;
    }
    Ok(due.len())
}

/// Where a channel's files are and are to be, besides its month folders:
/// the media folder to set, and the archive list to bring in (v0.164).
#[derive(Debug, Clone, Copy, Default)]
pub struct Files<'a> {
    /// The media folder the channel's files live under - `C:\YouTube`.
    pub root: Option<&'a Path>,
    /// The archive's list, `<Channel> - All Tracks.md`.
    pub archive: Option<&'a Path>,
}

/// What setting `root` as the channel's media folder writes: the folder,
/// and, while the track's folder is still the one the profile ships, a
/// month's folder the month's tracks share under where the month folders
/// are, `Music/{month}/DC - {month}`, each file named after its track.
fn setup(
    conn: &Connection,
    profile_id: &str,
    config: &crate::profile::config::ProfileConfig,
    root: &Path,
    months: Option<&Path>,
    abbreviation: &str,
    channel: &str,
) -> Result<Setup> {
    let current = crate::folder::root(conn, profile_id)?;
    if let Some(current) = current.as_deref()
        && !crate::folder::same_place(Path::new(current), root)
        && !Path::new(current).as_os_str().is_empty()
    {
        return Err(Error::refused("channel.otherRoot").param("path", current.to_owned()));
    }
    let shipped = config
        .kind("track")
        .and_then(|kind| kind.folder.as_deref())
        .is_none_or(|folder| folder == "{kind}s/{id}");
    let under = months
        .and_then(|months| months.strip_prefix(root).ok())
        .map(|rest| {
            rest.components()
                .map(|step| step.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/")
        })
        .unwrap_or_default();
    let month = if under.is_empty() {
        format!("{{month}}/{abbreviation} - {{month}}")
    } else {
        format!("{under}/{{month}}/{abbreviation} - {{month}}")
    };
    Ok(Setup {
        root: root.to_string_lossy().into_owned(),
        folder: shipped.then_some(month),
        files_named: shipped.then(|| format!("{channel} – {{title}}")),
    })
}

/// Read the channel's folder against a space and write the plan and its
/// report; with `apply_it`, keep a copy of the space and apply. The folder
/// the report is written to comes back.
pub fn run(
    app_dir: &Path,
    space: Option<&str>,
    dir: &Path,
    media_root: Option<&Path>,
    files: Files<'_>,
    apply_it: bool,
) -> Result<PathBuf> {
    use crate::space::registry;
    let channel = read::read(dir)?;
    let app = crate::db::open_app(&app_dir.join(crate::db::APP_DATABASE_FILE))?;
    let found = super::target_space(&app, app_dir, space, apply_it)?;
    let folder = registry::folder(&app, app_dir, &found.id)?;
    let (conn, held_by) = crate::state::open_space(&folder, crate::state::Role::Companion)?;
    if apply_it && held_by.is_some() {
        return Err(Error::refused("space.unreachable").param("path", found.path.clone()));
    }
    let profile_id = crate::actions::active_profile_id(&conn)?;
    let config = crate::profile::config_for(&conn, &profile_id)?;
    if config.kind("track").is_none() {
        return Err(Error::refused("channel.notAChannelSpace").param("space", found.name.clone()));
    }
    let mut planned = plan(&conn, &profile_id, &channel)?;
    planned.cooldown_months = std::fs::read_to_string(dir.join("Банк традиций.md"))
        .ok()
        .and_then(|text| cooldown_of(text.lines().take(8).collect::<Vec<_>>().join("\n").as_str()));
    let abbreviation = dir
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
        .to_owned();
    if let Some(root) = media_root {
        media(&mut planned, root, &abbreviation);
    }
    planned.channel_name = found.name.clone();
    planned.setup = files
        .root
        .map(|root| {
            setup(
                &conn,
                &profile_id,
                &config,
                root,
                media_root,
                &abbreviation,
                &found.name,
            )
        })
        .transpose()?;
    if let Some(list) = files.archive {
        let text = std::fs::read_to_string(list).map_err(|cause| {
            Error::refused("channel.archiveUnreadable")
                .param("path", list.display().to_string())
                .param("cause", cause.to_string())
        })?;
        let mut tracks = archive::tracks(&text);
        let folder = archive::folder_named(&text).unwrap_or_else(|| list.with_file_name("_All"));
        archive::find_files(&mut tracks, &folder);
        // The files stay where they are: an archive is tens of gigabytes,
        // and a copy of it in the space's own folder is never what is meant.
        let root = planned
            .setup
            .as_ref()
            .map(|setup| setup.root.clone())
            .or(crate::folder::root(&conn, &profile_id)?);
        let outside = tracks
            .iter()
            .flat_map(|track| &track.files)
            .find(|(file, _)| {
                !root
                    .as_deref()
                    .is_some_and(|root| crate::folder::lies_under(Path::new(file), Path::new(root)))
            });
        if let Some((file, _)) = outside {
            return Err(Error::refused("channel.archiveOutsideRoot").param("path", file.clone()));
        }
        let held: std::collections::BTreeSet<String> =
            crate::work::list(&conn, &profile_id, &crate::work::WorkFilter::default())?
                .into_iter()
                .map(|work| work.title.trim().to_lowercase())
                .chain(
                    planned
                        .months
                        .iter()
                        .flat_map(|month| &month.tracks)
                        .map(|track| track.title.trim().to_lowercase()),
                )
                .collect();
        for track in tracks {
            if held.contains(&track.title.trim().to_lowercase()) {
                planned.archive_held += 1;
            } else {
                planned.archive.push(track);
            }
        }
    }
    let moment = crate::time::now().replace([':', '.'], "-");
    let out = app_dir.join("import-channel").join(&moment);
    let applied = if apply_it {
        crate::exchange::backup::write_database(&conn, &out.join("kilna.before-import.db"))?;
        let files = crate::state::media_dir_beside(&folder.database())?;
        Some(apply_with(&conn, &planned, Some(&files))?)
    } else {
        None
    };
    report(&out, &found.name, &planned, applied.as_ref())?;
    Ok(out)
}

/// The plan as `import_plan.json` and a page, `import_plan.md`.
fn report(dir: &Path, space: &str, plan: &Plan, applied: Option<&Applied>) -> Result<()> {
    use std::fmt::Write as _;
    std::fs::create_dir_all(dir)?;
    std::fs::write(
        dir.join("import_plan.json"),
        serde_json::to_string_pretty(&json!({ "space": space, "plan": plan, "applied": applied }))?,
    )?;
    let tracks: usize = plan.months.iter().map(|month| month.tracks.len()).sum();
    let packed = plan
        .months
        .iter()
        .flat_map(|month| &month.tracks)
        .filter(|track| track.suno.is_some())
        .count();
    let mut page = format!("# A channel brought into {space}\n\n");
    let _ = writeln!(
        page,
        "- passport facts: {}\n- playlists: {}\n- rules to write as quotas: {}\n- register terms: {}\n- bank items: {} (rest {} months)\n- months: {}\n- tracks: {tracks} ({packed} with a pack)\n- conflicts: {}\n",
        plan.facts.len(),
        plan.playlists.len(),
        plan.rules.len(),
        plan.terms.len(),
        plan.traditions.len(),
        plan.cooldown_months
            .map_or_else(|| "-".into(), |m| m.to_string()),
        plan.months.len(),
        plan.conflicts.len(),
    );
    if !plan.rules.is_empty() {
        page.push_str("## Rules to write as quotas\n\n");
        for rule in &plan.rules {
            let _ = writeln!(page, "- {rule}");
        }
        page.push('\n');
    }
    if let Some(setup) = &plan.setup {
        let _ = writeln!(
            page,
            "## Where the files live\n\n- media folder: `{}`\n- a track's folder: `{}`\n- its files called: `{}`\n",
            setup.root,
            setup.folder.as_deref().unwrap_or("as the profile has it"),
            setup
                .files_named
                .as_deref()
                .unwrap_or("as the profile has it"),
        );
    }
    if !plan.archive.is_empty() || plan.archive_held > 0 {
        let files: usize = plan.archive.iter().map(|track| track.files.len()).sum();
        let _ = writeln!(
            page,
            "## Archive\n\n- tracks to bring in: {} ({} files, named where they lie)\n- passed over, a work of that title is here: {}\n",
            plan.archive.len(),
            files,
            plan.archive_held,
        );
    }
    if !plan.conflicts.is_empty() {
        page.push_str("## Conflicts\n\n");
        for conflict in &plan.conflicts {
            let _ = writeln!(page, "- {conflict}");
        }
        page.push('\n');
    }
    match applied {
        Some(done) => {
            let _ = writeln!(
                page,
                "## Applied\n\nfacts {}, playlists {}, terms {}, bank items {}, collections {}, works {} ({} here before given what they lacked), releases {} ({} marked out on their day), archive works {}, files {}",
                done.facts,
                done.playlists,
                done.terms,
                done.traditions,
                done.collections,
                done.works,
                done.filled,
                done.releases,
                done.released,
                done.archived,
                done.files
            );
        }
        None => page.push_str("Nothing was written: run again with `--apply`.\n"),
    }
    std::fs::write(dir.join("import_plan.md"), page)?;
    Ok(())
}

#[cfg(test)]
mod tests;
