//! The guard of repeats: a song held against the songs that went out before
//! it goes out itself (ADR 0054).
//!
//! The register says what is spent; the guard says when a song is about to
//! spend it again. A song that has not gone out - nothing made from it has -
//! is read against every song that has, and every song that holds a day in
//! the calendar, and what they share is a finding:
//!
//! - **orange** - a term of the register both say ("кофе", "шторы",
//!   "холодильник": spent, and one more use says nothing new - whatever its
//!   strictness, and whenever the other song went out), or a rare word the
//!   other song said long ago;
//! - **red** - a rare word the other song said within the window (90 days by
//!   default): a listener who heard "пульсар" last month hears it again.
//!
//! A word is rare by two measures and no model: a Russian word past a rank in
//! the language's frequency list (the language pack) and in no more than a
//! couple of the owner's own works - a word the owner says in twenty songs is
//! theirs, and spent only if the register says so; or a word the owner keeps
//! as a phrase of its own (ADR 0064). A word in another script has no
//! frequency to read and is rare only when the owner keeps it so. Measured on the owner's workspace on
//! 2026-10-01: the register's "rare" terms, read as rare words, lit 69 songs
//! red for words already in twenty songs each; English lines lit a dozen
//! more.
//!
//! Nothing here is stored (ADR 0010): the findings are read off the texts and
//! the calendar every time they are asked for, so a rewrite that drops the
//! word drops the finding, and a release moved out of the window turns red to
//! orange. What a person says about one - "I know, I am keeping it" - is
//! stored, on the pair of the song and the word (`repeat_kept`).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use rusqlite::{Connection, params};
use serde::Serialize;
use time::{Date, macros::format_description};

use super::TermScope;
use super::matching::{Matcher, Stems};
use crate::error::Result;
use crate::period::YearMonth;
use crate::words::{self, pack};

/// How loud a finding is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum RepeatLevel {
    /// Spent, or said long ago: worth a look.
    Orange,
    /// A rare word said lately: the listener remembers it.
    Red,
}

/// RepeatWhy two songs sharing a word is a finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum RepeatWhy {
    /// A term of the register: spent, whenever it was said.
    Register,
    /// A rare word: the closer the other song, the louder.
    Rare,
    /// A work of culture both songs drew on - an entry of the library on
    /// both their boards, not turned down (ADR 0066). Not a word a listener
    /// hears, so worth a look and never louder: `word` is the entry's title.
    Source,
}

/// One word a song shares with the songs that went out or are booked: one
/// finding a word, however many terms of the register catch it and however
/// many songs say it - what "I know, I am keeping it" is said about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct RepeatFinding {
    /// The word as this song writes it.
    pub word: String,
    /// The loudest any of the other songs makes it.
    pub level: RepeatLevel,
    pub why: RepeatWhy,
    /// The other song that makes it loudest - of those, the latest.
    pub neighbour_id: String,
    pub neighbour_title: String,
    /// The day it went out, or is booked for, `YYYY-MM-DD` - or, of a song
    /// with no day yet, the month of the collection it stands in, `YYYY-MM`:
    /// such a song is a neighbour only where a term's month is over full
    /// (v0.179).
    pub day: String,
    /// Booked rather than out.
    pub booked: bool,
    /// How many more songs out or booked say it.
    pub also: u32,
    /// The person said they know and keep it: drawn, not counted.
    pub kept: bool,
    /// Where it was found (v0.151): the sung text unless said - a title, a
    /// picture, a sound, for a term of the register scoped to one.
    #[serde(default, skip_serializing_if = "TermScope::is_lyrics")]
    #[ts(optional, as = "Option<TermScope>")]
    pub scope: TermScope,
}

impl RepeatFinding {
    /// Whether this finding says more than `other` about the same word: the
    /// louder, then the later.
    fn outranks(&self, other: &RepeatFinding) -> bool {
        (self.level, &self.day) > (other.level, &other.day)
    }
}

/// What the guard says about one song.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct Repeats {
    /// The song.
    pub work_id: String,
    pub title: String,
    /// The loudest finding not kept; none when every one is kept.
    pub level: Option<RepeatLevel>,
    /// Loudest first, then the most recent neighbour first.
    pub findings: Vec<RepeatFinding>,
}

/// The mark a work wears in a list, a chip, a header: its own song's level,
/// and the finding that says why - for a publication, the song it is made
/// from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct RepeatMark {
    pub work_id: String,
    /// The song the mark is about: the work itself, or what it is made from.
    pub song_id: String,
    pub level: RepeatLevel,
    /// The loudest finding, for a hint: the word, the other song, the day.
    pub top: RepeatFinding,
    /// How many findings stand, not kept.
    pub count: usize,
}

/// A song's text, and where it stands.
struct Song {
    id: String,
    title: String,
    body: String,
    /// Whether the body is sung, and so may carry stress marks and spellings
    /// of the owner's that nobody else should read.
    sung: bool,
    /// Its title, picture and sound, for the terms scoped to them (v0.151):
    /// read of a work made from nothing, and only while such a term exists.
    texts: BTreeMap<TermScope, String>,
    /// The first day something made from it went out.
    out: Option<Date>,
    /// The first day something made from it is booked for, not out yet.
    booked: Option<Date>,
    /// The month of the collection it is in, when that says one (v0.179).
    stands: Option<YearMonth>,
}

impl Song {
    /// The month it counts in for a term's limit: its day's - and, with no
    /// day yet, its collection's. None for a song that is in no month until
    /// somebody asks about one.
    fn month(&self) -> Option<YearMonth> {
        self.day().map(|(day, _)| month_of(day)).or(self.stands)
    }

    /// The day it said its words to the audience, or will.
    fn day(&self) -> Option<(Date, bool)> {
        match (self.out, self.booked) {
            (Some(out), _) => Some((out, false)),
            (None, Some(booked)) => Some((booked, true)),
            (None, None) => None,
        }
    }
}

fn month_of(day: Date) -> YearMonth {
    (day.year(), day.month())
}

fn day_of(raw: &str) -> Option<Date> {
    let format = format_description!("[year]-[month]-[day]");
    Date::parse(raw.get(..10)?, &format).ok()
}

fn iso(day: Date) -> String {
    let format = format_description!("[year]-[month]-[day]");
    day.format(&format).unwrap_or_default()
}

/// Which texts of a work are read against the others.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Read {
    /// The sung ones: what the guard compares word by word. Prose repeats its
    /// words by its nature, and a guard over it would never be quiet.
    Sung,
    /// The sung ones, and where a kind sings nothing, the text its works are
    /// written in - a chapter, a post (v1.40, ADR 0214).
    Written,
}

/// Every work with a text to `read`, that text as it stands - the latest
/// version of each of its roles - and where the work stands, read off its own
/// releases and those of everything made from it.
fn songs(conn: &Connection, profile_id: &str, scoped: bool, read: Read) -> Result<Vec<Song>> {
    let config = crate::profile::config_for(conn, profile_id)?;
    let mut statement = conn.prepare(
        "SELECT w.id, w.title, w.kind, v.role, v.body FROM work w
           JOIN work_version v ON v.work_id = w.id
          WHERE w.profile_id = ?1
            AND v.id = (SELECT v2.id FROM work_version v2
                         WHERE v2.work_id = w.id AND v2.role = v.role
                         ORDER BY v2.created_at DESC, v2.rowid DESC LIMIT 1)
          ORDER BY w.created_at, w.rowid",
    )?;
    let rows = statement
        .query_map(params![profile_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut by_work: Vec<Song> = Vec::new();
    for (id, title, kind, role, body) in rows {
        let roles = &config.vocabulary(&kind).version_roles;
        let sung = roles.iter().any(|known| known.key == role && known.sung);
        let written = read == Read::Written
            && !roles.iter().any(|known| known.sung)
            && config.lab(&kind).is_none()
            && config.text_role(&kind).is_some_and(|text| text.key == role);
        if !sung && !written {
            continue;
        }
        match by_work.iter_mut().find(|song| song.id == id) {
            Some(song) => {
                song.body.push('\n');
                song.body.push_str(&body);
            }
            None => by_work.push(Song {
                id,
                title,
                body,
                sung,
                texts: BTreeMap::new(),
                out: None,
                booked: None,
                stands: None,
            }),
        }
    }
    // A work with no sung text still has a title, a picture and a sound: an
    // instrumental is read for the terms scoped to them (v0.151).
    if scoped {
        for work in super::scope::texts(conn, profile_id)? {
            match by_work.iter_mut().find(|song| song.id == work.work_id) {
                Some(song) => song.texts = work.texts,
                None => by_work.push(Song {
                    id: work.work_id,
                    title: work.title,
                    body: String::new(),
                    sung: true,
                    texts: work.texts,
                    out: None,
                    booked: None,
                    stands: None,
                }),
            }
        }
    }

    researched(conn, &config, &mut by_work, &drawn_on(conn, profile_id)?)?;

    // A release speaks for its own work and for everything up the chain it
    // was made from: a song is out when its audio is.
    let up = crate::link::ancestors_by_work(conn, profile_id)?;
    let mut statement = conn.prepare(
        "SELECT r.work_id, r.status, r.released_at, r.scheduled_at FROM release r
           JOIN work w ON w.id = r.work_id
          WHERE w.profile_id = ?1",
    )?;
    let releases = statement
        .query_map(params![profile_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<String>>(3)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (work_id, status, released_at, scheduled_at) in releases {
        let out = (status == crate::release::RELEASED)
            .then(|| {
                released_at
                    .as_deref()
                    .or(scheduled_at.as_deref())
                    .and_then(day_of)
            })
            .flatten();
        let booked = (status != crate::release::RELEASED)
            .then(|| scheduled_at.as_deref().and_then(day_of))
            .flatten();
        let speaks_for = std::iter::once(&work_id).chain(up.get(&work_id).into_iter().flatten());
        for id in speaks_for {
            if let Some(song) = by_work.iter_mut().find(|song| song.id == *id) {
                if let Some(out) = out {
                    song.out = Some(song.out.map_or(out, |known| known.min(out)));
                }
                if let Some(booked) = booked {
                    song.booked = Some(song.booked.map_or(booked, |known| known.min(booked)));
                }
            }
        }
    }
    let months = crate::collection::months(conn, &config, profile_id)?;
    for song in &mut by_work {
        song.stands = months.get(&song.id).copied();
    }
    // A planned slot books its work's day too (v0.138, FR-11): a song is
    // held against what is planned around it before anything is made of it.
    for plan in crate::work_plan::open(conn, profile_id, config.plan_window())? {
        let Some(day) = day_of(&plan.scheduled_at) else {
            continue;
        };
        if let Some(song) = by_work.iter_mut().find(|song| song.id == plan.work_id)
            && song.out.is_none()
        {
            song.booked = Some(song.booked.map_or(day, |known| known.min(day)));
        }
    }
    Ok(by_work)
}

/// The works of culture each work drew on: the entries of the library its
/// boards link to, not turned down, by id, with their titles.
fn drawn_on(
    conn: &Connection,
    profile_id: &str,
) -> Result<HashMap<String, BTreeMap<String, String>>> {
    let mut statement = conn.prepare(
        "SELECT DISTINCT c.work_id, c.note_id, coalesce(n.title, '') FROM board_card c
           JOIN note n ON n.id = c.note_id
          WHERE c.profile_id = ?1 AND (c.verdict IS NULL OR c.verdict <> 'rejected')",
    )?;
    let rows = statement
        .query_map(params![profile_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut out: HashMap<String, BTreeMap<String, String>> = HashMap::new();
    for (work_id, note_id, title) in rows {
        out.entry(work_id).or_default().insert(note_id, title);
    }
    Ok(out)
}

/// A song not written yet that already drew on the library - a song being
/// researched - is held against the others too: it has no words to share
/// yet, only its sources. Only a work of a kind that is sung.
fn researched(
    conn: &Connection,
    config: &crate::profile::config::ProfileConfig,
    songs: &mut Vec<Song>,
    drawn: &HashMap<String, BTreeMap<String, String>>,
) -> Result<()> {
    // In the order the ids sort, so the guard reads the same twice.
    let mut ids: Vec<&String> = drawn.keys().collect();
    ids.sort();
    for work_id in ids {
        if songs.iter().any(|song| song.id == *work_id) {
            continue;
        }
        let Some(work) = crate::work::get(conn, work_id)? else {
            continue;
        };
        let sung = config
            .vocabulary(&work.kind)
            .version_roles
            .iter()
            .any(|role| role.sung);
        if sung {
            songs.push(Song {
                id: work.id,
                title: work.title,
                body: String::new(),
                sung,
                texts: BTreeMap::new(),
                out: None,
                booked: None,
                stands: None,
            });
        }
    }
    Ok(())
}

/// The words of a text by stem, each with the first way the text writes it:
/// what two texts share. Section names, function words and words of fewer
/// than three letters are not words a listener remembers.
fn stems_of(text: &str, stems: &mut Stems) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for word in words::words(text) {
        if word.bracketed || word.is_stop() || word.text.chars().count() < 3 {
            continue;
        }
        let key = stems.of(word.text);
        out.entry(key)
            .or_insert_with(|| words::sung::clean(word.text, &[]).to_lowercase());
    }
    out
}

/// What the guard says about every song of a profile that has not gone out,
/// on `today` (`YYYY-MM-DD`): the songs it shares something with, and how
/// loudly. Songs with nothing to say are left out.
pub fn all(conn: &Connection, profile_id: &str, today: &str) -> Result<Vec<Repeats>> {
    let Some(day) = day_of(today) else {
        return Err(crate::error::Error::refused("release.badDay").param("value", today));
    };
    Ok(read(conn, profile_id)?.on(day))
}

/// What a song shares with one neighbour, before a day is named.
struct Shared {
    /// What the finding is counted by: the stem, or the work of culture.
    key: String,
    /// The finding as it stands when the neighbour's day is far away.
    finding: RepeatFinding,
    /// The neighbour's day, for a rare word: red when it is within the window
    /// of the day asked about. A spent term and a shared source are orange
    /// whenever the neighbour said them.
    rare_on: Option<Date>,
    /// A term that must stand this many days from the next work carrying it
    /// (v0.151): red when the neighbour is that near the day asked about.
    cooldown: Option<u32>,
    /// The neighbour's month, when the song standing in it too would make
    /// more works carry the term than the term allows a month (v0.151): red
    /// when that is the month asked about.
    crowds: Option<YearMonth>,
}

/// A song that has not gone out, and everything it shares.
struct Sharing {
    id: String,
    title: String,
    /// The month it stands in, if any: its day's or its collection's.
    month: Option<YearMonth>,
    shared: Vec<Shared>,
}

/// Everything the guard reads off the texts, the register and the calendar,
/// before a day is named.
///
/// Reading is the whole cost: every sung text stemmed, the register matched in
/// each, every song held against every other. The day decides one thing only,
/// whether a rare word was said within the window of it, so a chip carried
/// across a week asks about seven days of one reading rather than reading the
/// workspace seven times (v0.111: 0.7 s a day on the owner's workspace, and
/// the date written on letting go stood in line behind them).
pub struct Reading {
    window_days: u32,
    /// The songs that share something, in the order the workspace lists them.
    songs: Vec<Sharing>,
}

impl Reading {
    /// What the guard says on `today`, song by song.
    pub fn on(&self, today: Date) -> Vec<Repeats> {
        self.songs
            .iter()
            .map(|song| self.song_on(song, today, None))
            .collect()
    }

    /// One song's findings on `today`: one a stem, the loudest neighbour
    /// speaking for it. The limits of a month are read in `month` - or, when
    /// nobody names one, in the month the song stands in; a song that stands
    /// in none is read as if it went out on `today`, as its window and its
    /// cooldowns are (v0.179).
    fn song_on(&self, song: &Sharing, today: Date, month: Option<YearMonth>) -> Repeats {
        let month = month.or(song.month).unwrap_or_else(|| month_of(today));
        let near =
            |day: Date| (day - today).whole_days().unsigned_abs() <= u64::from(self.window_days);
        let mut by_stem: BTreeMap<&str, (RepeatFinding, BTreeSet<&str>)> = BTreeMap::new();
        for entry in &song.shared {
            let over_month = entry.crowds == Some(month);
            // A neighbour with no day was never heard near anything: it says
            // a month is over full, and otherwise nothing.
            if !over_month && day_of(&entry.finding.day).is_none() {
                continue;
            }
            let mut found = entry.finding.clone();
            if entry.rare_on.is_some_and(near) {
                found.level = RepeatLevel::Red;
            }
            if over_month
                || entry.cooldown.is_some_and(|days| {
                    day_of(&found.day).is_some_and(|day| {
                        (day - today).whole_days().unsigned_abs() <= u64::from(days)
                    })
                })
            {
                found.level = RepeatLevel::Red;
            }
            let neighbour = entry.finding.neighbour_id.as_str();
            match by_stem.get_mut(entry.key.as_str()) {
                Some((known, neighbours)) => {
                    if found.outranks(known) {
                        *known = found;
                    }
                    neighbours.insert(neighbour);
                }
                None => {
                    by_stem.insert(entry.key.as_str(), (found, BTreeSet::from([neighbour])));
                }
            }
        }
        let mut findings: Vec<RepeatFinding> = by_stem
            .into_values()
            .map(|(mut found, neighbours)| {
                found.also = u32::try_from(neighbours.len().saturating_sub(1)).unwrap_or(u32::MAX);
                found
            })
            .collect();
        findings.sort_by(|a, b| {
            a.kept
                .cmp(&b.kept)
                .then(b.level.cmp(&a.level))
                .then_with(|| b.day.cmp(&a.day))
                .then_with(|| a.word.cmp(&b.word))
        });
        let level = findings
            .iter()
            .filter(|finding| !finding.kept)
            .map(|finding| finding.level)
            .max();
        Repeats {
            work_id: song.id.clone(),
            title: song.title.clone(),
            level,
            findings,
        }
    }

    /// What the guard says on `today` about the song a work is, or is made
    /// from: its own, or the nearest up the chain with anything to say.
    fn of_work(
        &self,
        conn: &Connection,
        work_id: &str,
        today: Date,
        month: Option<YearMonth>,
    ) -> Result<Option<Repeats>> {
        let named = |id: &str| self.songs.iter().find(|song| song.id == id);
        if let Some(own) = named(work_id) {
            return Ok(Some(self.song_on(own, today, month)));
        }
        for id in crate::link::ancestors(conn, work_id)? {
            if let Some(theirs) = named(&id) {
                return Ok(Some(self.song_on(theirs, today, month)));
            }
        }
        Ok(None)
    }

    /// The findings that would be red were `work_id` to go out on `slot`
    /// ([`at_slot`]), off this reading.
    pub fn at_slot(
        &self,
        conn: &Connection,
        work_id: &str,
        slot: &str,
    ) -> Result<Vec<RepeatFinding>> {
        let Some(slot_day) = day_of(slot) else {
            return Ok(Vec::new());
        };
        // The month is the slot's, wherever the song stands now: what is
        // asked is what the day it is carried to would make of it.
        let Some(repeats) = self.of_work(conn, work_id, slot_day, Some(month_of(slot_day)))? else {
            return Ok(Vec::new());
        };
        Ok(repeats
            .findings
            .into_iter()
            .filter(|finding| !finding.kept && finding.neighbour_id != work_id)
            .filter(|finding| {
                // A neighbour with no day is only ever here for the month.
                day_of(&finding.day).is_none_or(|day| {
                    (day - slot_day).whole_days().unsigned_abs() <= u64::from(self.window_days)
                })
            })
            .filter(|finding| finding.level == RepeatLevel::Red)
            .collect())
    }
}

/// Read the workspace once for the guard: what every song that has not gone
/// out shares with every song that has a day ([`Reading`]).
pub fn read(conn: &Connection, profile_id: &str) -> Result<Reading> {
    let config = crate::profile::config_for(conn, profile_id)?;
    let guard = config.guard.unwrap_or_default();
    let terms = super::list(conn, profile_id)?;
    let scoped = terms
        .iter()
        .any(|term| term.strictness.is_some() && !term.scope.is_lyrics());
    let songs = songs(conn, profile_id, scoped, Read::Sung)?;
    if songs.is_empty() {
        return Ok(Reading {
            window_days: guard.window_days,
            songs: Vec::new(),
        });
    }

    let mut stems = Stems::default();
    let words_of: Vec<BTreeMap<String, String>> = songs
        .iter()
        .map(|song| stems_of(&song.body, &mut stems))
        .collect();
    // In how many of the owner's works each stem stands.
    let mut corpus: HashMap<&str, usize> = HashMap::new();
    for words in &words_of {
        for stem in words.keys() {
            *corpus.entry(stem.as_str()).or_default() += 1;
        }
    }

    // The register, found in each text; and the words kept as phrases, by
    // stem.
    let spent: Vec<super::Term> = terms
        .iter()
        .filter(|term| term.strictness.is_some())
        .cloned()
        .collect();
    let matcher = Matcher::new(&spent, &mut stems);
    let mut named: HashMap<String, BTreeSet<String>> = HashMap::new();
    {
        let mut statement =
            conn.prepare("SELECT term_id, work_id FROM term_work WHERE profile_id = ?1")?;
        let rows = statement.query_map(params![profile_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        for row in rows {
            let (term, work) = row?;
            named.entry(work).or_default().insert(term);
        }
    }
    // Each term in the place it is scoped to (v0.151): the sung text, the
    // title, the picture, the sound - and where it was found.
    let taken: Vec<BTreeMap<usize, (String, TermScope)>> = songs
        .iter()
        .map(|song| {
            let mut out: BTreeMap<usize, (String, TermScope)> = BTreeMap::new();
            let places = std::iter::once((TermScope::Lyrics, &song.body))
                .chain(song.texts.iter().map(|(place, text)| (*place, text)));
            for (place, text) in places {
                if text.is_empty() {
                    continue;
                }
                let units: Vec<u16> = text.encode_utf16().collect();
                for hit in matcher.find(text, &mut stems) {
                    if !spent[hit.term].scope.reads(place) {
                        continue;
                    }
                    let said = String::from_utf16_lossy(&units[hit.start..hit.end]);
                    out.entry(hit.term)
                        .or_insert_with(|| (words::sung::clean(&said, &[]).to_lowercase(), place));
                }
            }
            for (index, term) in spent.iter().enumerate() {
                if named
                    .get(&song.id)
                    .is_some_and(|ids| ids.contains(&term.id))
                {
                    out.entry(index)
                        .or_insert_with(|| (term.word.clone(), TermScope::Lyrics));
                }
            }
            out
        })
        .collect();
    let kept = kept_words(conn, profile_id, &terms, &mut stems)?;
    // A word is rare when the owner keeps it, or when it is a Russian word
    // past the rank and in no more than a couple of the owner's works.
    let is_rare = |stem: &str, word: &str| -> bool {
        if kept.contains(stem) {
            return true;
        }
        if !pack::is_cyrillic(word) {
            return false;
        }
        let in_language = pack::rank(stem).is_none_or(|rank| rank > u64::from(guard.rare_rank));
        let in_works = corpus.get(stem).copied().unwrap_or(0);
        in_language && in_works <= guard.rare_in_works as usize
    };
    let kept = kept_pairs(conn, profile_id, &mut stems)?;
    let drawn = drawn_on(conn, profile_id)?;

    // How many works of each month carry each term, for the terms a month
    // may hold only so many of (v0.151): a work with no day counts in the
    // month of its collection (v0.179).
    let mut carriers: HashMap<(usize, YearMonth), usize> = HashMap::new();
    for (song, carried) in songs.iter().zip(&taken) {
        let Some(month) = song.month() else {
            continue;
        };
        for term in carried.keys() {
            *carriers.entry((*term, month)).or_default() += 1;
        }
    }

    let mut out = Vec::new();
    for (index, song) in songs.iter().enumerate() {
        if song.out.is_some() {
            continue;
        }
        let own_month = song.month();
        // Whether the song in `month` would make more works of it carry the
        // term than the term allows, the song itself counted once.
        let crowds = |term: usize, month: YearMonth| -> bool {
            spent[term].max_per_month.is_some_and(|most| {
                let there = carriers.get(&(term, month)).copied().unwrap_or(0);
                let others = there - usize::from(own_month == Some(month));
                others + 1 > most as usize
            })
        };
        let mut shared: Vec<Shared> = Vec::new();
        for (other, neighbour) in songs.iter().enumerate() {
            if other == index {
                continue;
            }
            let Some(stands) = neighbour.month() else {
                continue;
            };
            let day = neighbour.day().map(|(day, _)| day);
            let booked = neighbour.out.is_none();
            let when =
                day.map_or_else(|| format!("{:04}-{:02}", stands.0, u8::from(stands.1)), iso);
            let finding =
                |word: &str, why: RepeatWhy, level: RepeatLevel, stem: &str| RepeatFinding {
                    word: word.to_owned(),
                    level,
                    why,
                    neighbour_id: neighbour.id.clone(),
                    neighbour_title: neighbour.title.clone(),
                    day: when.clone(),
                    booked,
                    also: 0,
                    kept: kept.contains(&(song.id.clone(), stem.to_owned())),
                    scope: TermScope::Lyrics,
                };
            let mut said: BTreeSet<String> = BTreeSet::new();
            for (term, (word, place)) in &taken[index] {
                if !taken[other].contains_key(term) {
                    continue;
                }
                let crowded = Some(stands).filter(|month| crowds(*term, *month));
                if day.is_none() && crowded.is_none() {
                    continue;
                }
                let stem = stems.of(word);
                said.insert(stem.clone());
                let mut found = finding(word, RepeatWhy::Register, RepeatLevel::Orange, &stem);
                found.scope = *place;
                shared.push(Shared {
                    // A title and a lyric saying one word are two findings.
                    key: if place.is_lyrics() {
                        stem
                    } else {
                        format!("{}:{stem}", place.as_str())
                    },
                    finding: found,
                    rare_on: None,
                    cooldown: spent[*term].cooldown_days,
                    crowds: crowded,
                });
            }
            // What is left to share is a word and a source the audience has
            // heard or will on a day: a song with none says neither yet.
            if day.is_none() {
                continue;
            }
            for (stem, word) in &words_of[index] {
                if said.contains(stem)
                    || !words_of[other].contains_key(stem)
                    || !is_rare(stem, word)
                {
                    continue;
                }
                shared.push(Shared {
                    key: stem.clone(),
                    finding: finding(word, RepeatWhy::Rare, RepeatLevel::Orange, stem),
                    rare_on: day,
                    cooldown: None,
                    crowds: None,
                });
            }
            // The works of culture both drew on: "Old Joy already worked in
            // that song" - kept by its title, as a word is.
            if let (Some(mine), Some(theirs)) = (drawn.get(&song.id), drawn.get(&neighbour.id)) {
                for (note_id, title) in mine {
                    if !theirs.contains_key(note_id) || title.trim().is_empty() {
                        continue;
                    }
                    let key = stems.of(title);
                    let found = finding(title, RepeatWhy::Source, RepeatLevel::Orange, &key);
                    shared.push(Shared {
                        key: format!("source:{note_id}"),
                        finding: found,
                        rare_on: None,
                        cooldown: None,
                        crowds: None,
                    });
                }
            }
        }
        if !shared.is_empty() {
            out.push(Sharing {
                id: song.id.clone(),
                title: song.title.clone(),
                month: own_month,
                shared,
            });
        }
    }
    Ok(Reading {
        window_days: guard.window_days,
        songs: out,
    })
}

/// How much of the works that went out `{released}` gives whole, in
/// characters: some forty songs, or a book's last fifteen chapters.
const RELEASED_WHOLE: usize = 200_000;

/// How much of a work past that is given: enough to know it by.
const RELEASED_OPENING: usize = 400;

/// The works that went out, newest first, each with its day and its words -
/// for `{released}`, what an action reads a work against for a meaning the
/// stemmer cannot see (ADR 0054). The work asking is left out. Past
/// [`RELEASED_WHOLE`] a work is given by its opening, and says so.
pub fn released_sheet(conn: &Connection, profile_id: &str, except: &str) -> Result<String> {
    let mut out: Vec<Song> = songs(conn, profile_id, false, Read::Written)?
        .into_iter()
        .filter(|song| song.out.is_some() && song.id != except)
        .collect();
    if out.is_empty() {
        return Ok("(nothing has gone out yet)".to_owned());
    }
    out.sort_by(|a, b| b.out.cmp(&a.out).then_with(|| a.title.cmp(&b.title)));
    let mut sheet = String::from("The works that went out, newest first:\n");
    let mut room = RELEASED_WHOLE;
    for song in out {
        let body = match song.sung {
            true => crate::words::sung::clean(song.body.trim(), &[]),
            false => song.body.trim().to_owned(),
        };
        let long = body.chars().count();
        let (body, part) = if long <= room {
            room -= long;
            (body, "")
        } else {
            // Once one does not fit, nothing older is given whole: what is
            // left out is then the oldest, and not whatever was longest.
            room = 0;
            let opening: String = body.chars().take(RELEASED_OPENING).collect();
            (format!("{}…", opening.trim_end()), " - its opening alone")
        };
        sheet.push_str(&format!(
            "\n### “{}” - out {}{part}\n\n{body}\n",
            song.title,
            song.out.map(iso).unwrap_or_default(),
        ));
    }
    Ok(sheet.trim_end().to_owned())
}

/// The pairs of a song and a word the person said they keep, by stem.
fn kept_pairs(
    conn: &Connection,
    profile_id: &str,
    stems: &mut Stems,
) -> Result<BTreeSet<(String, String)>> {
    let mut statement =
        conn.prepare("SELECT work_id, word FROM repeat_kept WHERE profile_id = ?1")?;
    let rows = statement
        .query_map(params![profile_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows
        .into_iter()
        .map(|(work, word)| (work, stems.of(&word)))
        .collect())
}

/// The mark every work wears: a song its own, a publication its song's - the
/// nearest work up the chain the guard has something to say about. Works with
/// nothing to wear are left out, and so is a song whose findings are all
/// kept.
pub fn marks(conn: &Connection, profile_id: &str, today: &str) -> Result<Vec<RepeatMark>> {
    let found = all(conn, profile_id, today)?;
    let by_song: HashMap<&str, &Repeats> = found
        .iter()
        .map(|repeats| (repeats.work_id.as_str(), repeats))
        .collect();
    let mark = |work_id: &str, repeats: &Repeats| -> Option<RepeatMark> {
        let level = repeats.level?;
        let standing: Vec<&RepeatFinding> = repeats
            .findings
            .iter()
            .filter(|finding| !finding.kept)
            .collect();
        Some(RepeatMark {
            work_id: work_id.to_owned(),
            song_id: repeats.work_id.clone(),
            level,
            top: (*standing.first()?).clone(),
            count: standing.len(),
        })
    };
    let mut out: Vec<RepeatMark> = found
        .iter()
        .filter_map(|repeats| mark(&repeats.work_id, repeats))
        .collect();
    for (work_id, ancestors) in crate::link::ancestors_by_work(conn, profile_id)? {
        if by_song.contains_key(work_id.as_str()) {
            continue;
        }
        if let Some(repeats) = ancestors.iter().find_map(|id| by_song.get(id.as_str()))
            && let Some(found) = mark(&work_id, repeats)
        {
            out.push(found);
        }
    }
    Ok(out)
}

/// What the guard says about the song a work is, or is made from.
pub fn of_work(conn: &Connection, work_id: &str, today: &str) -> Result<Option<Repeats>> {
    let Some(work) = crate::work::get(conn, work_id)? else {
        return Ok(None);
    };
    let Some(day) = day_of(today) else {
        return Err(crate::error::Error::refused("release.badDay").param("value", today));
    };
    read(conn, &work.profile_id)?.of_work(conn, work_id, day, None)
}

/// The findings that would be red were `work_id` to go out on `slot`: a rare
/// word of its song shared with a song out or booked within the window of
/// that day. What the calendar says before the release lands (v0.90).
pub fn at_slot(conn: &Connection, work_id: &str, slot: &str) -> Result<Vec<RepeatFinding>> {
    let Some(work) = crate::work::get(conn, work_id)? else {
        return Ok(Vec::new());
    };
    read(conn, &work.profile_id)?.at_slot(conn, work_id, slot)
}

/// Whether the person said they keep `word` in `work_id`'s song.
pub fn is_kept(conn: &Connection, work_id: &str, word: &str) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM repeat_kept WHERE work_id = ?1 AND word = ?2)",
        params![work_id, word.trim().to_lowercase()],
        |row| row.get(0),
    )?)
}

/// "I know, I am keeping it": the finding on this word stays drawn and stops
/// counting. With the id and moment decided (ADR 0014).
pub fn keep_minted(
    conn: &Connection,
    profile_id: &str,
    work_id: &str,
    word: &str,
    minted: crate::minted::Minted,
) -> Result<()> {
    let word = word.trim().to_lowercase();
    if word.is_empty() {
        return Err(crate::error::Error::refused("repeat.needsWord"));
    }
    conn.execute(
        "INSERT INTO repeat_kept (id, profile_id, work_id, word, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT (work_id, word) DO NOTHING",
        params![minted.id(), profile_id, work_id, word, minted.at()],
    )?;
    Ok(())
}

/// Take back "I am keeping it". Whether there was one.
pub fn unkeep(conn: &Connection, work_id: &str, word: &str) -> Result<bool> {
    Ok(conn.execute(
        "DELETE FROM repeat_kept WHERE work_id = ?1 AND word = ?2",
        params![work_id, word.trim().to_lowercase()],
    )? > 0)
}

/// Drop the decisions about works that are gone for good: not in the table
/// and not in the trash to come back from. Run at startup, as the dashboard's
/// dismissals are (ADR 0010).
pub fn sweep(conn: &Connection) -> Result<usize> {
    Ok(conn.execute(
        "DELETE FROM repeat_kept
          WHERE work_id NOT IN (SELECT id FROM work)
            AND work_id NOT IN (SELECT entity_id FROM deletion WHERE entity = 'work')",
        [],
    )?)
}

/// The stems of the words the owner keeps: a phrase that is one word and is
/// not given up on, with the forms the record counts as that word. A phrase of
/// several words is a line, not a word, and makes none of its words rare.
fn kept_words(
    conn: &Connection,
    profile_id: &str,
    terms: &[super::Term],
    stems: &mut Stems,
) -> Result<BTreeSet<String>> {
    let lines = crate::note::list(
        conn,
        profile_id,
        &crate::note::NoteFilter {
            line: Some(true),
            ..crate::note::NoteFilter::default()
        },
    )?;
    let mut out = BTreeSet::new();
    for line in lines {
        if line.state == crate::note::NoteState::Dropped || words::words(&line.body).len() != 1 {
            continue;
        }
        let plain = words::plain(&line.body);
        out.insert(stems.of(&plain));
        if let Some(term) = terms.iter().find(|term| words::plain(&term.word) == plain) {
            for form in &term.forms {
                out.insert(stems.of(form));
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::register::{self, NewTerm, Strictness};

    const TODAY: &str = "2026-10-01";

    /// A song with its lyric, and - when `out` names a day - an audio made
    /// from it that went out that day.
    /// A phrase kept as the owner keeps one.
    fn keep(conn: &Connection, profile_id: &str, body: &str) {
        crate::note::create(
            conn,
            profile_id,
            crate::note::NewNote {
                body: body.into(),
                kind: Some("phrase".into()),
                ..crate::note::NewNote::default()
            },
        )
        .unwrap();
    }

    fn song(
        conn: &Connection,
        profile_id: &str,
        title: &str,
        text: &str,
        out: Option<&str>,
    ) -> String {
        let made = fixtures::song(conn, profile_id, title);
        fixtures::version(conn, &made.id, "lyrics", text);
        if let Some(day) = out {
            let audio =
                crate::actions::work::derive(conn, &made.id, "audio", None, None, None).unwrap();
            crate::release::mark_released(
                conn,
                audio.release_id.as_deref().unwrap(),
                None,
                Some(day.into()),
            )
            .unwrap();
        }
        made.id
    }

    fn findings(
        conn: &Connection,
        profile_id: &str,
        work_id: &str,
    ) -> Vec<(String, RepeatLevel, RepeatWhy, bool)> {
        all(conn, profile_id, TODAY)
            .unwrap()
            .into_iter()
            .find(|repeats| repeats.work_id == work_id)
            .map(|repeats| {
                repeats
                    .findings
                    .into_iter()
                    .map(|f| (f.word, f.level, f.why, f.kept))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// A craft that sings nothing is read by the text its works are written
    /// in, as it is written; its experiments are not works that went out; and
    /// the guard of words stays quiet over prose.
    #[test]
    fn what_went_out_is_read_in_a_craft_that_does_not_sing() {
        let (conn, profile_id) = fixtures::workspace_of("novel");
        let chapter = |title: &str, text: &str, out: Option<&str>| {
            let made = fixtures::work(&conn, &profile_id, "chapter", title);
            fixtures::version(&conn, &made.id, "outline", "an outline nobody reads");
            fixtures::version(&conn, &made.id, "text", text);
            if let Some(day) = out {
                let release = fixtures::release(&conn, &made.id, "serial", None);
                crate::release::mark_released(&conn, &release.id, None, Some(day.into())).unwrap();
            }
            made.id
        };
        assert_eq!(
            released_sheet(&conn, &profile_id, "").unwrap(),
            "(nothing has gone out yet)"
        );
        let long = "A tram bell. ".repeat(RELEASED_WHOLE / 13);
        chapter(
            "The lamp room",
            &format!("The iPhone rang.\n\n{long}"),
            Some("2026-08-01"),
        );
        chapter("The ferry", "Nobody was at the window.", Some("2026-09-01"));
        let asking = chapter("The mole", "Nobody was at the window, again.", None);

        let sheet = released_sheet(&conn, &profile_id, &asking).unwrap();

        let ferry = sheet.find("### “The ferry” - out 2026-09-01\n").unwrap();
        let lamp = sheet
            .find("### “The lamp room” - out 2026-08-01 - its opening alone\n")
            .unwrap();
        assert!(ferry < lamp, "the newest first, and whole");
        assert!(
            sheet.contains("The iPhone rang."),
            "prose is left as written"
        );
        assert!(sheet.chars().count() < 1_000, "the long one is cut");
        assert!(!sheet.contains("The mole") && !sheet.contains("outline"));
        assert!(all(&conn, &profile_id, TODAY).unwrap().is_empty());
    }

    #[test]
    fn a_spent_term_is_orange_and_a_rare_word_is_red_while_it_is_recent() {
        let (conn, profile_id) = fixtures::workspace();
        register::create(
            &conn,
            &profile_id,
            NewTerm {
                word: "кофе".into(),
                ..NewTerm::default()
            },
        )
        .unwrap();
        song(
            &conn,
            &profile_id,
            "Out lately",
            "кофе на столе и пульсар над крышей",
            Some("2026-09-20"),
        );
        let draft = song(
            &conn,
            &profile_id,
            "Draft",
            "остывший кофе, далёкий пульсар",
            None,
        );

        assert_eq!(
            findings(&conn, &profile_id, &draft),
            vec![
                (
                    "пульсар".to_owned(),
                    RepeatLevel::Red,
                    RepeatWhy::Rare,
                    false
                ),
                (
                    "кофе".to_owned(),
                    RepeatLevel::Orange,
                    RepeatWhy::Register,
                    false
                ),
            ]
        );
    }

    /// A work of culture a song that went out drew on, drawn on again by a
    /// song still being researched - no words of its own yet - is a finding
    /// of its own: orange, named by the entry's title, kept like a word. A
    /// card turned down has not drawn on it.
    #[test]
    fn a_source_drawn_on_again_is_seen_before_a_line_is_written() {
        let (conn, profile_id) = fixtures::workspace();
        let out = song(
            &conn,
            &profile_id,
            "Out lately",
            "тихий берег",
            Some("2026-09-20"),
        );
        let draft = fixtures::song(&conn, &profile_id, "Being researched").id;
        let card = |work: &str| {
            crate::actions::board::put(
                &conn,
                work,
                "research",
                crate::board::answer::Packaged {
                    kind: "work".into(),
                    topic: String::new(),
                    source: crate::board::Source::Ai,
                    fields: Default::default(),
                    entry: Some(crate::library::Asked {
                        title: "Old Joy".into(),
                        ..Default::default()
                    }),
                    starred: false,
                },
            )
            .unwrap()
        };
        card(&out);
        let drawn = card(&draft);

        assert_eq!(
            findings(&conn, &profile_id, &draft),
            vec![(
                "Old Joy".to_owned(),
                RepeatLevel::Orange,
                RepeatWhy::Source,
                false
            )]
        );
        keep_minted(
            &conn,
            &profile_id,
            &draft,
            "Old Joy",
            crate::minted::Minted::fresh(),
        )
        .unwrap();
        assert!(
            findings(&conn, &profile_id, &draft)[0].3,
            "kept like a word"
        );

        crate::actions::board::judge(&conn, &drawn.id, Some(crate::board::Verdict::Rejected))
            .unwrap();
        assert!(findings(&conn, &profile_id, &draft).is_empty());
    }

    #[test]
    fn a_word_is_one_finding_however_many_terms_catch_it_and_songs_say_it() {
        let (conn, profile_id) = fixtures::workspace();
        for term in [
            NewTerm {
                word: "кофе".into(),
                ..NewTerm::default()
            },
            NewTerm {
                word: "напиток".into(),
                forms: vec!["кофе".into()],
                ..NewTerm::default()
            },
        ] {
            register::create(&conn, &profile_id, term).unwrap();
        }
        keep(&conn, &profile_id, "пульсар");
        song(
            &conn,
            &profile_id,
            "Long ago",
            "кофе и пульсар",
            Some("2026-01-10"),
        );
        let lately = song(
            &conn,
            &profile_id,
            "Lately",
            "пульсар и кофе",
            Some("2026-09-20"),
        );
        let draft = song(&conn, &profile_id, "Draft", "кофе, пульсар", None);

        let found = all(&conn, &profile_id, TODAY)
            .unwrap()
            .into_iter()
            .find(|repeats| repeats.work_id == draft)
            .unwrap()
            .findings;
        let said: Vec<(&str, RepeatLevel, &str, u32)> = found
            .iter()
            .map(|f| (f.word.as_str(), f.level, f.neighbour_id.as_str(), f.also))
            .collect();
        assert_eq!(
            said,
            vec![
                ("пульсар", RepeatLevel::Red, lately.as_str(), 1),
                ("кофе", RepeatLevel::Orange, lately.as_str(), 1),
            ],
            "the loudest song names the word, the latest of equals; the other is counted"
        );
    }

    /// One reading answers for every day asked about (v0.111): what a chip
    /// carried across the calendar is told on each day is what a fresh
    /// reading of the workspace would tell it there - red inside the window
    /// of the neighbour's day, nothing outside it.
    #[test]
    fn one_reading_says_on_each_day_what_a_fresh_one_would() {
        let (conn, profile_id) = fixtures::workspace();
        song(
            &conn,
            &profile_id,
            "Out",
            "пульсар в ночи",
            Some("2026-09-20"),
        );
        let draft = song(&conn, &profile_id, "Draft", "пульсар, опять", None);
        let audio = crate::actions::work::derive(&conn, &draft, "audio", None, None, None)
            .unwrap()
            .work
            .id;

        let reading = read(&conn, &profile_id).unwrap();
        let mut red_days = 0;
        for day in [
            "2026-06-01",
            "2026-09-21",
            "2026-10-15",
            "2026-12-18",
            "2027-03-01",
        ] {
            for work in [&draft, &audio] {
                let kept = reading.at_slot(&conn, work, day).unwrap();
                assert_eq!(
                    kept,
                    at_slot(&conn, work, day).unwrap(),
                    "{day}: the kept reading and a fresh one disagree"
                );
                red_days += usize::from(!kept.is_empty());
            }
        }
        // The window is ninety days either side of 20 September: the three
        // days inside it are red for the song and for what is made from it.
        assert_eq!(red_days, 6, "three days inside the window, two works");
        assert!(
            reading
                .at_slot(&conn, &draft, "2027-03-01")
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            reading.at_slot(&conn, &audio, "2026-10-15").unwrap()[0].word,
            "пульсар"
        );
    }

    #[test]
    fn a_rare_word_said_long_ago_is_orange_and_a_word_the_owner_says_everywhere_is_not_rare() {
        let (conn, profile_id) = fixtures::workspace();
        song(
            &conn,
            &profile_id,
            "Long ago",
            "пульсар и туманность",
            Some("2026-01-10"),
        );
        song(
            &conn,
            &profile_id,
            "Two",
            "туманность снова",
            Some("2026-09-25"),
        );
        song(
            &conn,
            &profile_id,
            "Three",
            "туманность опять",
            Some("2026-09-26"),
        );
        let draft = song(&conn, &profile_id, "Draft", "пульсар, туманность", None);

        assert_eq!(
            findings(&conn, &profile_id, &draft),
            vec![(
                "пульсар".to_owned(),
                RepeatLevel::Orange,
                RepeatWhy::Rare,
                false
            )],
            "туманность stands in four of the owner's works: it is theirs, not rare"
        );
    }

    #[test]
    fn a_word_kept_as_a_phrase_is_rare_however_common_and_a_song_that_went_out_is_not_held() {
        let (conn, profile_id) = fixtures::workspace();
        keep(&conn, &profile_id, "окно");
        // A line of several words makes none of its words rare.
        keep(&conn, &profile_id, "открытое небо");
        let out = song(
            &conn,
            &profile_id,
            "Out",
            "открытое окно",
            Some("2026-09-01"),
        );
        let draft = song(&conn, &profile_id, "Draft", "моё окно, открытое", None);

        assert_eq!(
            findings(&conn, &profile_id, &draft),
            vec![("окно".to_owned(), RepeatLevel::Red, RepeatWhy::Rare, false)]
        );
        assert!(
            findings(&conn, &profile_id, &out).is_empty(),
            "it went out already"
        );
    }

    /// The register's own word is spent, whatever it calls it and however
    /// recently it went out: orange. A word in another script has no
    /// frequency to read, and is not rare unless the owner keeps it.
    #[test]
    fn a_term_of_the_register_is_orange_and_a_foreign_word_is_not_rare() {
        let (conn, profile_id) = fixtures::workspace();
        register::create(
            &conn,
            &profile_id,
            NewTerm {
                word: "пульсар".into(),
                strictness: Some(Strictness::Rare),
                ..NewTerm::default()
            },
        )
        .unwrap();
        song(
            &conn,
            &profile_id,
            "Out lately",
            "пульсар, lighthouse",
            Some("2026-09-20"),
        );
        let draft = song(&conn, &profile_id, "Draft", "пульсар и lighthouse", None);

        assert_eq!(
            findings(&conn, &profile_id, &draft),
            vec![(
                "пульсар".to_owned(),
                RepeatLevel::Orange,
                RepeatWhy::Register,
                false
            )]
        );
    }

    #[test]
    fn a_word_kept_stays_drawn_and_stops_counting() {
        let (conn, profile_id) = fixtures::workspace();
        song(&conn, &profile_id, "Out", "пульсар", Some("2026-09-20"));
        let draft = song(&conn, &profile_id, "Draft", "пульсар", None);

        crate::actions::register::keep_repeat(&conn, &draft, "Пульсар").unwrap();
        crate::actions::register::keep_repeat(&conn, &draft, "пульсар").unwrap();

        let found = all(&conn, &profile_id, TODAY).unwrap();
        let repeats = found.iter().find(|r| r.work_id == draft).unwrap();
        assert_eq!(repeats.level, None);
        assert!(repeats.findings[0].kept);
        assert!(marks(&conn, &profile_id, TODAY).unwrap().is_empty());

        crate::actions::register::unkeep_repeat(&conn, &draft, "пульсар").unwrap();
        assert_eq!(
            all(&conn, &profile_id, TODAY).unwrap()[0].level,
            Some(RepeatLevel::Red)
        );
    }

    #[test]
    fn a_publication_wears_its_songs_mark_and_a_day_near_the_neighbour_warns() {
        let (conn, profile_id) = fixtures::workspace();
        song(&conn, &profile_id, "Out", "пульсар", Some("2026-09-20"));
        let draft = song(&conn, &profile_id, "Draft", "пульсар", None);
        let clip = crate::actions::work::derive(&conn, &draft, "video", None, None, None).unwrap();

        let worn: Vec<(String, String, RepeatLevel)> = marks(&conn, &profile_id, TODAY)
            .unwrap()
            .into_iter()
            .map(|mark| (mark.work_id, mark.song_id, mark.level))
            .collect();
        assert!(worn.contains(&(draft.clone(), draft.clone(), RepeatLevel::Red)));
        assert!(worn.contains(&(clip.work.id.clone(), draft.clone(), RepeatLevel::Red)));

        assert_eq!(
            at_slot(&conn, &clip.work.id, "2026-10-05").unwrap().len(),
            1
        );
        assert!(
            at_slot(&conn, &clip.work.id, "2027-06-01")
                .unwrap()
                .is_empty(),
            "far from the neighbour, nothing to warn about"
        );
    }

    #[test]
    fn a_booked_song_is_a_neighbour_by_its_day() {
        let (conn, profile_id) = fixtures::workspace();
        let booked = song(&conn, &profile_id, "Booked", "пульсар", None);
        let audio =
            crate::actions::work::derive(&conn, &booked, "audio", None, None, None).unwrap();
        crate::release::schedule(&conn, audio.release_id.as_deref().unwrap(), "2026-10-10")
            .unwrap();
        let draft = song(&conn, &profile_id, "Draft", "пульсар", None);

        let found = all(&conn, &profile_id, TODAY).unwrap();
        let mine = found.iter().find(|r| r.work_id == draft).unwrap();
        assert!(mine.findings[0].booked);
        assert_eq!(mine.findings[0].day, "2026-10-10");
        assert_eq!(mine.level, Some(RepeatLevel::Red));
    }
}
