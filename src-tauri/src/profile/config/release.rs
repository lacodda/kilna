//! Kinds of release and the fields each goes out with.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::*;

/// A kind of release, and what a release of it cannot ship without.
///
/// `requires` names version roles: a clip needs lyrics and a style prompt, a
/// beta read needs the text. An empty list means the kind asks for none -
/// readiness is then judged on the universal facts alone, and every role mark
/// reads as "not applicable" rather than "missing".
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
pub struct ReleaseKind {
    pub key: String,
    pub label: Label,
    /// Absent is a profile that says nothing of it - one written before the
    /// field existed - and an empty list is the owner's word that nothing is
    /// asked for (v0.268): only the first is filled from the shipped door, so
    /// a box unticked in the settings stays unticked at the next start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub requires: Option<Vec<String>>,
    /// The glyph the calendar draws this kind with, named from a fixed set the
    /// frontend knows. The profile names it because the code is not allowed to
    /// know which kinds exist (ADR 0001) -- a clip and a beta read have nothing
    /// in common but the shape of the row they sit in. Absent, or naming a
    /// glyph the set does not hold, falls back to a neutral one: a profile
    /// written before this field existed still loads, and a typo costs an
    /// icon rather than a screen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// Axis weights that apply when a work is judged *for this kind* of
    /// release, keyed by axis key. A clip lives or dies on its hook and its
    /// visuals; the same song as an audio release is carried by its lyrics.
    /// An axis not named here keeps the weight the axis itself declares, so a
    /// kind may reweight one axis and say nothing about the rest. Empty — the
    /// state of every profile written before the field — means the axes'
    /// own weights, and one tier for every kind.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub axis_weights: BTreeMap<String, f64>,
    /// What has to be written *about* a release of this kind before it can go
    /// out: a title, a description, tags, a comment to pin under it. The
    /// craft's own list, because the fields a video ships with and the fields
    /// a paperback ships with have nothing in common but being text someone
    /// has to write.
    ///
    /// Each field may carry a template, so the writing starts from the work
    /// rather than from an empty box. Empty — the state of every profile
    /// written before the field existed — means a release of this kind says
    /// nothing about itself, and the tab shows no metadata for it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<ReleaseField>,
    /// The shape of the picture a release of this kind goes out with, as
    /// width to height: `16:9` for a video platform's preview, `9:16` for a
    /// vertical short, `1:1` for a streaming cover. The place decides the
    /// shape, so the shape is the door's - a work that goes out in two
    /// places needs two covers (v0.86). Absent means the door shows no
    /// picture of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover_format: Option<String>,
    /// How the title of this place's cover is set (v0.255): the band it
    /// stands in, what the place cuts off, how many lines a long one takes,
    /// its smallest letters, its alignment. Said once here, said in every
    /// cover prompt made for this place and drawn on the frame's scheme.
    /// Absent says nothing - but a tall cover's title still stands in the
    /// middle, the one band a feed's crop leaves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub cover_title: Option<CoverTitle>,
    /// Whether a release of this kind cannot go out without a cover chosen
    /// for its work (v0.97). Not read off `cover_format`: a shape says what
    /// a picture would be, not that the place refuses to go without one - a
    /// short takes a frame of itself when nobody gives it a picture. Absent
    /// is no such requirement. `false` is kept as written rather than dropped:
    /// it is how a requirement the owner took off a shipped door stays off
    /// when the upgrade carries the shipped one forward.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requires_cover: Option<bool>,
    /// What an address of this place looks like, so a link pasted when a
    /// release is marked out can say where it went (v0.97): a host, and the
    /// start of a path when the host alone is shared - `youtube.com/shorts/`,
    /// `youtu.be`, `open.spotify.com`. A host matches itself and its
    /// subdomains; the most specific pattern of the kind's doors wins, and a
    /// tie says nothing rather than guess. Absent is a place no link names.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<String>,
    /// What this place is handed to publish (v0.180): the video a work is
    /// finished as, or the sound - a streaming service takes the track of an
    /// audio release whose finished file is the video it goes out as on a
    /// video platform. Absent is what the kind's `file` rule names, and a
    /// kind with no such rule hands over no file: a post is its text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub takes: Option<DoorFile>,
    /// The plugin a release of this kind goes out through (v0.224, ADR
    /// 0124): the executable of a publishing plugin, `kilna-plugin-youtube`.
    /// kilna never names a platform (ADR 0001): the door names the plugin,
    /// and the plugin the platform. Absent is a place the person puts out by
    /// hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub publisher: Option<String>,
    /// The plugins a release of this kind does not go out without a word from
    /// (v1.40, ADR 0218), by their executables: `kilna-plugin-sound`. One that
    /// found nothing bad in the work is one item of the checklist met. What
    /// the others find is said and holds nothing back.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<String>>")]
    pub checked_by: Vec<String>,
}

/// The file a place is handed, for a door that says it itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
pub enum DoorFile {
    Video,
    Audio,
}

/// A link taken apart the way a door's pattern reads it: the host without
/// `www.`, lower case, and everything after it. None for what is no web
/// address. A link copied without its scheme is one all the same.
fn link_parts(url: &str) -> Option<(String, &str)> {
    let url = url.trim();
    let rest = match url.split_once("://") {
        Some((scheme, rest)) => ["http", "https"]
            .iter()
            .any(|known| scheme.eq_ignore_ascii_case(known))
            .then_some(rest)?,
        None => url,
    };
    let at = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (host, path) = rest.split_at(at);
    let host = host.split(':').next().unwrap_or_default().to_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host).to_owned();
    (is_link_pattern(&host) && !path.contains(char::is_whitespace)).then_some((host, path))
}

/// Whether `url` is an address on the web at all, its scheme written or not.
pub fn is_web_link(url: &str) -> bool {
    link_parts(url).is_some()
}

/// Whether `url` is a link to something at the place `pattern` describes:
/// the host itself or a subdomain of it, the path beginning as the pattern's
/// does, and more after it - `youtu.be/` alone is the place's door, not what
/// went out through it.
pub fn link_fits(url: &str, pattern: &str) -> bool {
    let Some((host, path)) = link_parts(url) else {
        return false;
    };
    let (wanted, start) = match pattern.find('/') {
        Some(at) => pattern.split_at(at),
        None => (pattern, ""),
    };
    let wanted = wanted.to_lowercase();
    let at_host = host == wanted || host.ends_with(&format!(".{wanted}"));
    at_host
        && path
            .strip_prefix(start)
            .is_some_and(|rest| !rest.trim_matches(['/', '?', '#', '&']).is_empty())
}

/// A link as it is kept: trimmed, and with a scheme - copied without one it
/// is the same address, and kept with one the window can open it.
pub fn web_address(url: &str) -> String {
    let url = url.trim();
    if url.contains("://") {
        url.to_owned()
    } else {
        format!("https://{url}")
    }
}

/// Whether `url` is a link to something at a place known by `links` - the
/// patterns [`ProfileConfig::place_links`] gathers for a door: any address at
/// all, for a place that names none.
pub fn is_link_at(url: &str, links: &[String]) -> bool {
    if links.is_empty() {
        return is_web_link(url);
    }
    links.iter().any(|pattern| link_fits(url, pattern))
}

/// The door of `doors` a link was put out through (v0.183): the one whose
/// pattern holds it most closely - a longer host, then a longer path - so
/// `music.youtube.com` beats `youtube.com/watch` for a streaming page, and
/// `youtube.com/shorts/` beats `youtube.com`. A pattern holds a link only as
/// [`link_fits`] says, so the door alone names nothing. Two doors holding it
/// equally well - a premiere and an upload are both a watch page - say
/// nothing: a guess between them would be wrong half the time, and silently.
///
/// The window reads a pasted link the same way before the press (`readLink`),
/// and both are held to one table of cases, `src/lib/releaseLink.cases.json`.
pub fn door_of_link<'d>(url: &str, doors: &'d [ReleaseKind]) -> Option<&'d ReleaseKind> {
    match doors_of_link(url, doors).as_slice() {
        [only] => Some(only),
        _ => None,
    }
}

/// The doors a link names equally well, in the profile's order: two where a
/// kind goes out to one place in two ways, as a video and as a premiere.
pub fn doors_of_link<'d>(url: &str, doors: &'d [ReleaseKind]) -> Vec<&'d ReleaseKind> {
    let weighed: Vec<(&ReleaseKind, (usize, usize))> = doors
        .iter()
        .filter_map(|door| {
            let nearest = door
                .links
                .iter()
                .filter(|pattern| link_fits(url, pattern))
                .map(|pattern| match pattern.find('/') {
                    Some(at) => (at, pattern.len() - at),
                    None => (pattern.len(), 0),
                })
                .max()?;
            Some((door, nearest))
        })
        .collect();
    let best = weighed.iter().map(|(_, weight)| *weight).max();
    weighed
        .into_iter()
        .filter(|(_, weight)| Some(*weight) == best)
        .map(|(door, _)| door)
        .collect()
}

/// Whether `pattern` is a link pattern a door can name: a host with a dot
/// in it, optionally followed by the start of a path - no scheme, no query,
/// no spaces, nothing a link could not hold.
pub fn is_link_pattern(pattern: &str) -> bool {
    let (host, path) = pattern.split_once('/').unwrap_or((pattern, ""));
    let host_fits = host.contains('.')
        && !host.starts_with('.')
        && !host.ends_with('.')
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'));
    let path_fits = path
        .chars()
        .all(|c| c.is_ascii_graphic() && !matches!(c, '?' | '#'));
    host_fits && path_fits
}

/// How a cover's title is set for one place (v0.255, ADR 0150). Every part
/// may be left unsaid.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(rename = "CoverTitleRules")]
pub struct CoverTitle {
    /// The band of the frame the title stands in. Unsaid, where the frame
    /// puts it - but in the middle on a tall cover.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub band: Option<TitleBand>,
    /// What the place cuts off or covers, kept free of the title and of all
    /// that has to be read.
    #[serde(default, skip_serializing_if = "Cut::is_none")]
    #[ts(optional, as = "Option<Cut>")]
    pub cut: Cut,
    /// The most lines a long title is broken into, rather than shrunk.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub lines: Option<u8>,
    /// The smallest letters, in percent of the frame's height: what still
    /// reads on a phone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub smallest: Option<u8>,
    /// How the title's lines are aligned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub align: Option<TitleAlign>,
}

/// The most a place may cut off one side, and two opposite sides together,
/// in percent: past it there is no cover left to set a title in.
pub const MOST_CUT_SIDE: u8 = 40;
pub const MOST_CUT_ACROSS: u8 = 60;
/// The most lines a title is broken into.
pub const MOST_TITLE_LINES: u8 = 6;
/// The largest "smallest letters", in percent of the frame's height.
pub const MOST_SMALLEST: u8 = 20;

impl CoverTitle {
    /// The rules of several places one picture goes out to: the strictest of
    /// each part - the most cut off, the fewest lines, the largest smallest
    /// letters - and the band and alignment of the first that says one (the
    /// profile is refused when two of them say different ones).
    pub fn strictest<'a>(all: impl IntoIterator<Item = &'a CoverTitle>) -> Self {
        let mut out = Self::default();
        for one in all {
            out.band = out.band.or(one.band);
            out.align = out.align.or(one.align);
            out.cut = Cut {
                top: out.cut.top.max(one.cut.top),
                bottom: out.cut.bottom.max(one.cut.bottom),
                left: out.cut.left.max(one.cut.left),
                right: out.cut.right.max(one.cut.right),
            };
            out.lines = match (out.lines, one.lines) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            };
            out.smallest = out.smallest.max(one.smallest);
        }
        out
    }

    /// The rules as a cover of `tall` shape keeps them: a band unsaid is the
    /// frame's own, except on a tall cover, whose title stands in the middle.
    pub fn settled(self, tall: bool) -> Self {
        Self {
            band: Some(self.band.unwrap_or(if tall {
                TitleBand::Middle
            } else {
                TitleBand::Frame
            })),
            ..self
        }
    }

    /// What is wrong with them, at `place`.
    pub fn problems(&self, place: &Reason) -> Vec<Reason> {
        let mut out = Vec::new();
        let cut = self.cut;
        if [cut.top, cut.bottom, cut.left, cut.right]
            .into_iter()
            .any(|side| side > MOST_CUT_SIDE)
            || u16::from(cut.top) + u16::from(cut.bottom) > u16::from(MOST_CUT_ACROSS)
            || u16::from(cut.left) + u16::from(cut.right) > u16::from(MOST_CUT_ACROSS)
        {
            out.push(
                Reason::of("problem.coverTitleCut")
                    .param("place", place.clone())
                    .param("side", MOST_CUT_SIDE.to_string())
                    .param("across", MOST_CUT_ACROSS.to_string()),
            );
        }
        if self
            .lines
            .is_some_and(|lines| lines == 0 || lines > MOST_TITLE_LINES)
        {
            out.push(
                Reason::of("problem.coverTitleLines")
                    .param("place", place.clone())
                    .param("most", MOST_TITLE_LINES.to_string()),
            );
        }
        if self
            .smallest
            .is_some_and(|smallest| smallest == 0 || smallest > MOST_SMALLEST)
        {
            out.push(
                Reason::of("problem.coverTitleSmallest")
                    .param("place", place.clone())
                    .param("most", MOST_SMALLEST.to_string()),
            );
        }
        out
    }
}

/// The band of the frame a title stands in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "CoverTitleBand")]
pub enum TitleBand {
    /// Where the frame puts it.
    Frame,
    Top,
    Middle,
    Bottom,
}

/// How a title's lines are aligned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "CoverTitleAlign")]
pub enum TitleAlign {
    Left,
    Centre,
    Right,
}

/// What a place cuts off or covers of a cover, in percent: of the frame's
/// height at the top and the bottom, of its width at the sides.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(rename = "CoverCut")]
pub struct Cut {
    #[serde(default)]
    pub top: u8,
    #[serde(default)]
    pub bottom: u8,
    #[serde(default)]
    pub left: u8,
    #[serde(default)]
    pub right: u8,
}

impl Cut {
    /// Whether nothing is cut off.
    pub fn is_none(&self) -> bool {
        *self == Self::default()
    }
}

/// Whether `format` is a shape a cover can take: two whole numbers above
/// zero with a colon between them, `16:9`.
pub fn is_cover_format(format: &str) -> bool {
    let Some((width, height)) = format.split_once(':') else {
        return false;
    };
    let whole = |side: &str| {
        !side.is_empty()
            && side.bytes().all(|byte| byte.is_ascii_digit())
            && side.parse::<u32>().is_ok_and(|value| value > 0)
    };
    whole(width) && whole(height)
}

/// One thing written about a release: the box it is typed in, and the
/// template it starts from.
///
/// The key is what the value is stored under in `release.meta`, so renaming
/// the label never loses what was written. The template is in the same
/// language as an AI action's prompt — `{title}`, `{role:lyrics}`, `{scenes}`
/// — because a placeholder that meant one thing in one box and another thing
/// in the next box would be two vocabularies wearing one syntax. See
/// [`crate::assistant::prompt`].
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
pub struct ReleaseField {
    pub key: String,
    pub label: Label,
    /// The shape of the box. Absent is a line: the state a field written
    /// before the type existed reads as.
    #[serde(default, rename = "type")]
    pub field_type: ReleaseFieldType,
    /// What the field is filled with when it is generated, in the prompt
    /// language. Absent means the field is only ever typed by hand — which is
    /// the honest answer for a link, and a bad one for a description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template: Option<String>,
    /// A line under the box saying what goes in it — the platform's limit,
    /// the house style. The same role `hint` plays on a scene block.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<Label>,
    /// How many characters the place this is going will accept. Absent means
    /// nobody is counting. Shown as a count beside the box rather than
    /// enforced: kilna is not the authority on what YouTube accepts this
    /// month, and a field it refuses to hold is a field typed somewhere else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// A tail the value always ends with, whoever writes the rest: an audio
    /// track's title on a video platform ends with " (audio)" when it is
    /// typed, generated or proposed, and a clip's has none (v0.90). Kept by
    /// the release itself (`release_meta::keep_suffixes`), so a title written
    /// by hand cannot lose it. Absent is no tail.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suffix: Option<String>,
    /// The tail instead of `suffix` when the release opens its song - the
    /// first of what was made from it to go out (v0.100.1): the audio track a
    /// song premieres with is "Song (Song premiere 2026)", the one that follows
    /// its clip keeps " (audio)". `{year}` reads the year it goes out. Kept by
    /// the release as `suffix` is, in the language of the title it ends: a
    /// title in Cyrillic letters takes the Russian word when there is one.
    /// Absent is the plain tail always. See ADR 0067.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub premiere: Option<Label>,
    /// Whether a release cannot go out with this field empty (v0.97): a
    /// video without a title, a newsletter without a subject. Kept on the
    /// field rather than in a list on the kind, so a field taken out of the
    /// profile takes its requirement with it. Absent is optional; `false` is
    /// kept as written, so a field the owner made optional stays optional when
    /// the upgrade carries a shipped requirement forward.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required: Option<bool>,
}

/// The shape of a release field's box.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
pub enum ReleaseFieldType {
    /// One line: a title.
    #[default]
    Line,
    /// Paragraphs: a description, a comment to pin.
    Text,
    /// A list of words, kept as text with a comma between them — the form
    /// every platform's box takes, and the form that survives a copy.
    Tags,
    /// The playlists of the space it stands in (v0.251, ADR 0146): chosen
    /// among them, and kept as rows of theirs rather than as text of the
    /// release. Where it is said as text - to the assistant, to a script -
    /// it is their names with a comma between.
    Playlists,
}

/// The key a release's playlists and the channel's section of them shipped
/// under, when they were still text: what a document older than format 5 is
/// read by.
pub(super) const PLAYLISTS: &str = "playlists";

impl ReleaseField {
    pub fn new(key: &str, label: &str, field_type: ReleaseFieldType) -> Self {
        Self {
            key: key.to_owned(),
            label: Label::from(label),
            field_type,
            template: None,
            hint: None,
            limit: None,
            suffix: None,
            premiere: None,
            required: None,
        }
    }

    /// Whether the field is the playlists a release stands in, kept as rows of
    /// theirs rather than under its key in the release's words.
    pub fn is_playlists(&self) -> bool {
        self.field_type == ReleaseFieldType::Playlists
    }

    /// Whether a release cannot go out with this field empty.
    pub fn is_required(&self) -> bool {
        self.required == Some(true)
    }

    /// Whether `value`, as stored under this field, says anything: blank is
    /// nothing, and so is the field's own tail standing alone - " (audio)"
    /// is not a title anyone wrote.
    pub fn is_filled(&self, value: Option<&serde_json::Value>) -> bool {
        let Some(text) = value.and_then(serde_json::Value::as_str) else {
            return false;
        };
        let body = self.without_tail(text.trim());
        // A list of words is filled when one of them is a word.
        match self.field_type {
            ReleaseFieldType::Tags => body.split(',').any(|word| !word.trim().is_empty()),
            _ => !body.trim().is_empty(),
        }
    }

    /// The tail the field keeps, when it names one worth keeping: blank is
    /// none.
    pub fn suffix(&self) -> Option<&str> {
        self.suffix
            .as_deref()
            .filter(|tail| !tail.trim().is_empty())
    }

    /// `value` ending with the field's tail: added where the value is written
    /// and does not end with it yet, never to an empty value - a title nobody
    /// wrote is not " (audio)". Within the limit, the tail is what stays: the
    /// words before it are cut to make room.
    pub fn with_suffix(&self, value: &str) -> String {
        match self.suffix() {
            Some(tail) => self.with_tail(value, tail),
            None => value.to_owned(),
        }
    }

    /// Whether the field keeps any tail at all: the plain one or a
    /// premiere's.
    pub fn keeps_a_tail(&self) -> bool {
        self.suffix().is_some() || self.premiere.as_ref().is_some_and(|tail| !tail.is_blank())
    }

    /// The tail a premiere in `year` ends `title` with, in the title's own
    /// language. None when the field names no premiere tail.
    pub fn premiere_tail(&self, year: i32, title: &str) -> Option<String> {
        let tail = self.premiere.as_ref().filter(|tail| !tail.is_blank())?;
        let locale = if title.chars().any(is_cyrillic) {
            "ru"
        } else {
            SOURCE_LOCALE
        };
        Some(tail.in_locale(locale).replace("{year}", &year.to_string()))
    }

    /// `text` without the tail it ends with, when it ends with one this field
    /// keeps: the plain tail, or a premiere's in any of its languages and
    /// any year - what a release moving to another year, another door or
    /// out of its premiere has to take off before it takes the right one.
    pub fn without_tail<'t>(&self, text: &'t str) -> &'t str {
        if let Some(tail) = self.suffix()
            && let Some(body) = text.strip_suffix(tail.trim_start())
        {
            return body.trim_end();
        }
        if let Some(premiere) = &self.premiere {
            for word in premiere.words() {
                if let Some(body) = strip_dated(text, word) {
                    return body.trim_end();
                }
            }
        }
        text
    }

    /// `value` ending with `tail`, on the terms of [`with_suffix`]: never on
    /// an empty value, and within the limit the tail is what stays.
    ///
    /// [`with_suffix`]: Self::with_suffix
    pub fn with_tail(&self, value: &str, tail: &str) -> String {
        let body = value.trim_end();
        if body.trim().is_empty() {
            return value.to_owned();
        }
        if body.ends_with(tail) {
            return body.to_owned();
        }
        let mut body = body.to_owned();
        if let Some(limit) = self.limit {
            let room = (limit as usize).saturating_sub(tail.chars().count());
            if body.chars().count() > room {
                body = body
                    .chars()
                    .take(room)
                    .collect::<String>()
                    .trim_end()
                    .to_owned();
            }
        }
        format!("{body}{tail}")
    }

    /// The same field, filled from a template.
    pub fn from_template(mut self, template: &str) -> Self {
        self.template = Some(template.to_owned());
        self
    }

    /// The template, when the field states one worth rendering: blank is none.
    pub fn template(&self) -> Option<&str> {
        self.template
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
    }
}

/// `text` without a tail written as `word` with any year in its `{year}`:
/// " (Song premiere {year})" comes off "Tide (Song premiere 2026)" as it
/// would off "Tide (Song premiere 2027)".
pub(super) fn strip_dated<'t>(text: &'t str, word: &str) -> Option<&'t str> {
    let Some((before, after)) = word.split_once("{year}") else {
        return text.strip_suffix(word.trim_start());
    };
    let rest = text.strip_suffix(after)?;
    let digits = rest.len() - rest.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    if digits == 0 {
        return None;
    }
    rest[..rest.len() - digits].strip_suffix(before.trim_start())
}

pub(super) fn is_cyrillic(c: char) -> bool {
    matches!(c, '\u{0400}'..='\u{04FF}' | '\u{0500}'..='\u{052F}')
}

impl ReleaseKind {
    pub fn new(key: &str, label: &str, requires: &[&str]) -> Self {
        Self {
            key: key.to_owned(),
            label: Label::from(label),
            requires: Some(requires.iter().map(|role| (*role).to_owned()).collect()),
            icon: None,
            axis_weights: BTreeMap::new(),
            fields: Vec::new(),
            cover_format: None,
            cover_title: None,
            requires_cover: None,
            links: Vec::new(),
            takes: None,
            publisher: None,
            checked_by: Vec::new(),
        }
    }

    /// The version roles a release of this kind cannot go out without.
    pub fn required_roles(&self) -> &[String] {
        self.requires.as_deref().unwrap_or_default()
    }

    /// Whether a release of this kind cannot go out without a cover.
    pub fn needs_cover(&self) -> bool {
        self.requires_cover == Some(true)
    }

    /// What the place is handed (see [`Self::takes`]), for a work whose kind
    /// finds its finished file by `rule`. None is a place handed no media.
    pub fn file_for(&self, rule: Option<&str>) -> Option<DoorFile> {
        self.takes
            .or_else(|| match crate::media_kind::by_name(rule?) {
                crate::media_kind::MediaKind::Audio => Some(DoorFile::Audio),
                crate::media_kind::MediaKind::Video => Some(DoorFile::Video),
                _ => None,
            })
    }

    /// The host of each address the place is known by, once each.
    pub(super) fn hosts(&self) -> std::collections::BTreeSet<String> {
        self.links
            .iter()
            .map(|link| link.split('/').next().unwrap_or_default().to_lowercase())
            .collect()
    }

    /// The same kind, drawn with a named glyph.
    pub fn with_icon(mut self, icon: &str) -> Self {
        self.icon = Some(icon.to_owned());
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The cases the window's `releaseLink.ts` is held to as well.
    #[derive(Deserialize)]
    struct Table {
        fits: Vec<FitSet>,
        doors: Vec<DoorSet>,
    }

    #[derive(Deserialize)]
    struct FitSet {
        links: Vec<String>,
        cases: Vec<FitCase>,
    }

    #[derive(Deserialize)]
    struct FitCase {
        url: String,
        fits: bool,
    }

    #[derive(Deserialize)]
    struct DoorSet {
        doors: Vec<DoorLinks>,
        cases: Vec<DoorCase>,
    }

    #[derive(Deserialize)]
    struct DoorLinks {
        key: String,
        links: Vec<String>,
    }

    #[derive(Deserialize)]
    struct DoorCase {
        url: String,
        door: Option<String>,
    }

    fn table() -> Table {
        serde_json::from_str(include_str!("../../../../src/lib/releaseLink.cases.json")).unwrap()
    }

    #[test]
    fn a_link_fits_its_place_by_the_shared_cases() {
        let table = table();
        assert!(!table.fits.is_empty());
        for set in table.fits {
            for case in set.cases {
                assert_eq!(
                    is_link_at(&case.url, &set.links),
                    case.fits,
                    "{} against {:?}",
                    case.url,
                    set.links
                );
            }
        }
    }

    #[test]
    fn a_link_names_its_door_by_the_shared_cases() {
        let table = table();
        assert!(!table.doors.is_empty());
        for set in table.doors {
            let doors: Vec<ReleaseKind> = set
                .doors
                .into_iter()
                .map(|door| ReleaseKind {
                    links: door.links,
                    ..ReleaseKind::new(&door.key, &door.key, &[])
                })
                .collect();
            for case in set.cases {
                assert_eq!(
                    door_of_link(&case.url, &doors).map(|door| door.key.as_str()),
                    case.door.as_deref(),
                    "{}",
                    case.url
                );
            }
        }
    }
}
