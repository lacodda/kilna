//! A batch of files told apart by the works they belong to (v0.157, FR-21
//! 21.2 p.2): takes and covers dropped in a heap, each matched to a work
//! without guessing - by the work's id in its name, by its title, by the
//! first words of its cover's prompt that an image generator names its
//! file after, by the title written into a track's tags.
//!
//! A track is also held against the length its work is meant to run
//! (v0.177, wish 8231 p.2): a length that fits one work alone of those a
//! name answers settles which, a track nothing else places is that work's
//! when its length fits no other, and a match whose length is far off is
//! said to be.
//!
//! Nothing here moves a file: what is matched is shown in a table the
//! person reads and corrects, and only what they confirm is taken in, by
//! the action every file goes in through (`actions::media::take`). A
//! picture named by a moment and nothing else - `202604112318.png` - is
//! left unmatched for the person or the assistant to place.

use std::collections::HashMap;
use std::path::Path;

use rusqlite::Connection;
use serde::Serialize;

use crate::actions::media::MediaRole;
use crate::error::Result;
use crate::media_kind::{self, MediaKind};
use crate::work::Work;

/// How far a track's length may be from its work's and still fit, in
/// seconds: a generator keeps near the length it is asked for, not to it.
pub const LENGTH_CORRIDOR: f64 = 45.0;

/// How long a work is meant to run, and how far a take may stray from it
/// and still fit: what a take is held against wherever one is offered - a
/// heap of files sorted here, the takes a plugin offers to choose from
/// (v0.178). Read once, here, so the window never parses a length or keeps
/// the corridor a second time.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, ts_rs::TS)]
pub struct TargetLength {
    /// Seconds the work is meant to run.
    pub seconds: f64,
    /// Seconds a take may stray either way and still fit.
    pub corridor: f64,
}

impl TargetLength {
    /// The length a work's fields say it is meant to run, when they say.
    pub fn of(work: &Work) -> Option<Self> {
        crate::scene::duration_of(work).map(|seconds| Self {
            seconds,
            corridor: LENGTH_CORRIDOR,
        })
    }

    /// Whether a take of `seconds` fits.
    pub fn fits(self, seconds: f64) -> bool {
        (self.seconds - seconds).abs() <= self.corridor
    }
}

/// How a file was matched to its work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
pub enum MatchedBy {
    /// The work's id, whole or its first eight characters, is in the name.
    Id,
    /// The title in a track's tags is the work's.
    Tag,
    /// The work's title is the name, or in it.
    Title,
    /// The name begins as the work's cover prompt does.
    CoverPrompt,
    /// The track's length fits this work's and no other's.
    Length,
    /// Nothing else placed it, and it was dropped on this work's row.
    Dropped,
}

/// One file of a batch, as it was matched.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct MediaMatch {
    pub path: String,
    pub name: String,
    /// `audio`, `image`, `video` or `other`.
    pub kind: String,
    /// The work it was matched to, when one was.
    pub work_id: Option<String>,
    pub work_title: Option<String>,
    pub by: Option<MatchedBy>,
    /// How sure the match is, from 0 to 1.
    pub confidence: Option<f64>,
    /// The works it could equally be, when it matched more than one.
    pub ambiguous: Vec<String>,
    /// What it would be taken as.
    pub role: MediaRole,
    /// A second download of the same file - `take (1).mp3` - likely to be
    /// let go.
    pub duplicate: bool,
    /// How long a track plays, in seconds, when its file says.
    pub seconds: Option<f64>,
    /// How long the work it was matched to is meant to run, when it says.
    pub target: Option<f64>,
    /// The track runs further from its work's length than the corridor.
    pub off_length: bool,
}

/// Words of a text as they are compared: lower case, letters and digits,
/// `ё` read as `е`, every run of anything else one space.
pub fn normalized(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut gap = false;
    for c in text.chars().flat_map(char::to_lowercase) {
        let c = if c == 'ё' { 'е' } else { c };
        if c.is_alphanumeric() {
            if gap && !out.is_empty() {
                out.push(' ');
            }
            gap = false;
            out.push(c);
        } else {
            gap = true;
        }
    }
    out
}

/// The stem of a file's name, without what a browser adds to a second
/// download of it, and whether it added that.
fn stem_of(name: &str) -> (String, bool) {
    let stem = Path::new(name)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or(name)
        .trim()
        .to_owned();
    // `take (1)`, `take(2)`: a number in brackets at the very end.
    if let Some(open) = stem.rfind('(')
        && stem.ends_with(')')
        && stem[open + 1..stem.len() - 1]
            .chars()
            .all(|c| c.is_ascii_digit())
        && open + 2 < stem.len()
    {
        return (stem[..open].trim_end().to_owned(), true);
    }
    (stem, false)
}

/// What a track says of itself: the title written into its tags and how
/// long it plays, read in one go.
#[derive(Debug, Clone, Default, PartialEq)]
struct TrackFacts {
    title: Option<String>,
    seconds: Option<f64>,
}

/// How long the track at `path` plays, as its file says it.
pub fn track_seconds(path: &Path) -> Option<f64> {
    track_facts(path).seconds
}

fn track_facts(path: &Path) -> TrackFacts {
    use lofty::file::{AudioFile, TaggedFileExt};
    use lofty::tag::Accessor;
    let Ok(tagged) = lofty::read_from_path(path) else {
        return TrackFacts::default();
    };
    let seconds = tagged.properties().duration().as_secs_f64();
    TrackFacts {
        title: tagged
            .primary_tag()
            .or_else(|| tagged.first_tag())
            .and_then(|tag| tag.title().map(|title| title.into_owned())),
        seconds: (seconds.is_finite() && seconds > 0.0).then_some(seconds),
    }
}

/// A work as the matcher reads it.
struct Known<'a> {
    work: &'a Work,
    title: String,
    prompt: String,
    /// How long it is meant to run.
    length: Option<TargetLength>,
}

impl Known<'_> {
    /// Whether a track of `seconds` fits this work's length; unknown either
    /// way is no answer.
    fn fits(&self, seconds: Option<f64>) -> Option<bool> {
        Some(self.length?.fits(seconds?))
    }
}

/// Of the works a name answers equally, the one alone whose length the track
/// fits; none when no length or more than one fits.
fn by_length(works: &[Known<'_>], answering: &[usize], seconds: Option<f64>) -> Option<usize> {
    let fitting: Vec<usize> = answering
        .iter()
        .copied()
        .filter(|index| works[*index].fits(seconds) == Some(true))
        .collect();
    match fitting[..] {
        [only] => Some(only),
        _ => None,
    }
}

/// The first words of a prompt an image generator names its file after.
const PROMPT_WORDS: usize = 4;

fn prompt_start(text: &str) -> String {
    normalized(text)
        .split(' ')
        .take(PROMPT_WORDS)
        .collect::<Vec<_>>()
        .join(" ")
}

/// What one file matched: the work, how and how sure; or the works it could
/// equally be.
type Found = (Option<(usize, MatchedBy, f64)>, Vec<usize>);

/// Match one file against the works. A track is narrowed by its length where
/// a name answers more than one work, and placed by its length alone where
/// nothing else places it.
fn one(path: &Path, kind: MediaKind, track: &TrackFacts, works: &[Known<'_>]) -> Found {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    let lower = name.to_lowercase();
    let (stem, _) = stem_of(name);
    let words = normalized(&stem);
    // Several works answer: the length may settle it.
    let settle = |answering: Vec<usize>, by: MatchedBy, sure: f64| -> Found {
        match by_length(works, &answering, track.seconds) {
            Some(only) => (Some((only, by, sure)), Vec::new()),
            None => (None, answering),
        }
    };

    // The id: as sure as a match gets.
    let by_id: Vec<usize> = works
        .iter()
        .enumerate()
        .filter(|(_, known)| {
            let id = known.work.id.to_lowercase();
            lower.contains(&id)
                || id
                    .get(..8)
                    .is_some_and(|short| contains_word(&lower, short))
        })
        .map(|(index, _)| index)
        .collect();
    if let [only] = by_id[..] {
        return (Some((only, MatchedBy::Id, 1.0)), Vec::new());
    }

    if kind == MediaKind::Audio
        && let Some(title) = track.title.as_deref().map(normalized)
        && !title.is_empty()
    {
        let tagged: Vec<usize> = works
            .iter()
            .enumerate()
            .filter(|(_, known)| known.title == title)
            .map(|(index, _)| index)
            .collect();
        match tagged[..] {
            [only] => return (Some((only, MatchedBy::Tag, 0.95)), Vec::new()),
            [] => {}
            _ => return settle(tagged, MatchedBy::Tag, 0.9),
        }
    }

    // The title: the whole name, else the longest title inside it.
    let exact: Vec<usize> = works
        .iter()
        .enumerate()
        .filter(|(_, known)| !known.title.is_empty() && known.title == words)
        .map(|(index, _)| index)
        .collect();
    match exact[..] {
        [only] => return (Some((only, MatchedBy::Title, 0.9)), Vec::new()),
        [] => {}
        _ => return settle(exact, MatchedBy::Title, 0.85),
    }
    let longest = works
        .iter()
        .filter(|known| known.title.chars().count() >= 3 && contains_word(&words, &known.title))
        .map(|known| known.title.chars().count())
        .max();
    if let Some(longest) = longest {
        let inside: Vec<usize> = works
            .iter()
            .enumerate()
            .filter(|(_, known)| {
                known.title.chars().count() == longest && contains_word(&words, &known.title)
            })
            .map(|(index, _)| index)
            .collect();
        match inside[..] {
            [only] => return (Some((only, MatchedBy::Title, 0.8)), Vec::new()),
            _ => return settle(inside, MatchedBy::Title, 0.75),
        }
    }

    // The cover prompt: a picture named after the words it was drawn from.
    if kind == MediaKind::Image {
        let prompted: Vec<usize> = works
            .iter()
            .enumerate()
            .filter(|(_, known)| {
                known.prompt.split(' ').count() >= 2
                    && (words.starts_with(&known.prompt) || known.prompt.starts_with(&words))
                    && words.split(' ').count() >= 2
            })
            .map(|(index, _)| index)
            .collect();
        match prompted[..] {
            [only] => return (Some((only, MatchedBy::CoverPrompt, 0.7)), Vec::new()),
            [] => {}
            _ => return (None, prompted),
        }
    }

    // The length alone: a track that fits one work's length and no other's.
    if kind == MediaKind::Audio {
        let every: Vec<usize> = (0..works.len()).collect();
        if let Some(only) = by_length(works, &every, track.seconds) {
            return (Some((only, MatchedBy::Length, 0.5)), Vec::new());
        }
    }
    (None, Vec::new())
}

/// Whether `needle` stands in `hay` as whole words.
fn contains_word(hay: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    hay.match_indices(needle).any(|(at, _)| {
        let before = hay[..at].chars().next_back();
        let after = hay[at + needle.len()..].chars().next();
        before.is_none_or(|c| !c.is_alphanumeric()) && after.is_none_or(|c| !c.is_alphanumeric())
    })
}

/// Match a batch of files against works. The first file of a kind matched
/// to a work is taken as what it finishes (its track, its cover, its video),
/// and the next ones of that kind as ones to choose from. `dropped_on` is
/// the work whose row the batch was dropped on: what nothing else places,
/// or a name answers it among others, is that work's.
pub fn match_files(paths: &[String], works: &[Work], dropped_on: Option<&str>) -> Vec<MediaMatch> {
    match_read(paths, works, dropped_on, |path, kind| {
        if kind == MediaKind::Audio {
            track_facts(path)
        } else {
            TrackFacts::default()
        }
    })
}

/// [`match_files`], with what a track says of itself read by `read`: a test
/// hands in lengths without writing tracks.
fn match_read(
    paths: &[String],
    works: &[Work],
    dropped_on: Option<&str>,
    read: impl Fn(&Path, MediaKind) -> TrackFacts,
) -> Vec<MediaMatch> {
    let known: Vec<Known<'_>> = works
        .iter()
        .map(|work| Known {
            work,
            title: normalized(&work.title),
            prompt: prompt_start(
                work.cover
                    .sent
                    .as_ref()
                    .map_or(work.cover.scene.as_str(), |sent| sent.picture.as_str()),
            ),
            length: TargetLength::of(work),
        })
        .collect();
    let hint = dropped_on.and_then(|id| known.iter().position(|one| one.work.id == id));
    let mut taken: HashMap<(String, MediaKind), usize> = HashMap::new();
    let mut out = Vec::new();
    for path in paths {
        let file = Path::new(path);
        let name = file
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.clone());
        let kind = media_kind::of_file(file);
        let track = read(file, kind);
        let (_, duplicate) = stem_of(&name);
        let (mut found, mut ambiguous) = one(file, kind, &track, &known);
        // The row it was dropped on answers what nothing else did, and
        // chooses among the works a name answers when it is one of them.
        if found.is_none()
            && let Some(hint) = hint
            && (ambiguous.is_empty() || ambiguous.contains(&hint))
        {
            found = Some((hint, MatchedBy::Dropped, 0.6));
            ambiguous.clear();
        }
        let index = found.map(|(index, _, _)| index);
        let work = index.map(|index| known[index].work);
        let target = index.and_then(|index| known[index].length.map(|length| length.seconds));
        let off_length = index
            .and_then(|index| known[index].fits(track.seconds))
            .is_some_and(|fits| !fits);
        // A second download takes no place: `take (1).mp3` sorted before
        // `take.mp3` must not make the original a take to choose from.
        let first = !duplicate
            && work.is_none_or(|work| {
                let count = taken.entry((work.id.clone(), kind)).or_insert(0);
                *count += 1;
                *count == 1
            });
        let role = match kind {
            MediaKind::Audio if first => MediaRole::FinalAudio,
            MediaKind::Audio => MediaRole::CandidateAudio,
            MediaKind::Image if first => MediaRole::FinalCover,
            MediaKind::Image => MediaRole::CandidateCover,
            MediaKind::Video => MediaRole::Video,
            MediaKind::Other => MediaRole::Asset,
        };
        out.push(MediaMatch {
            path: path.clone(),
            name,
            kind: kind.word().to_owned(),
            work_id: work.map(|work| work.id.clone()),
            work_title: work.map(|work| work.title.clone()),
            by: found.map(|(_, by, _)| by),
            // A length far from the work's makes a match by name less sure.
            confidence: found.map(|(_, _, sure)| if off_length { sure * 0.6 } else { sure }),
            ambiguous: ambiguous
                .into_iter()
                .map(|index| known[index].work.id.clone())
                .collect(),
            role,
            duplicate,
            seconds: track.seconds,
            target,
            off_length,
        });
    }
    out
}

/// The works a batch is matched against: a collection's, or every work of
/// the space.
pub fn candidates(
    conn: &Connection,
    profile_id: &str,
    collection_id: Option<&str>,
) -> Result<Vec<Work>> {
    crate::work::list(
        conn,
        profile_id,
        &crate::work::WorkFilter {
            collection_id: collection_id.map(str::to_owned),
            ..crate::work::WorkFilter::default()
        },
    )
}

#[cfg(test)]
mod tests;
