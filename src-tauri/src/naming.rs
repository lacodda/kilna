//! What a file is called when it comes into a work's folder (v0.191): the
//! name it came with - a generator's tail taken off - or the space's
//! template filled for the work, `Kaleidoscope - still 03.jpg`.
//!
//! A template is words as they are and variables in braces. A variable has
//! an English name and a name in every language the window speaks, read
//! from the window's own locale (`files.naming.variable.*`), so a template
//! typed in Russian - `{название} - {роль} {номер}` - names files as the
//! same template typed in English does. What a file is to the work is said
//! in the language the space chose (`files.naming.role.*`).

use std::path::{Path, PathBuf};
use std::sync::{LazyLock, RwLock};

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Map;

use crate::profile::config::Naming;

/// The language the window speaks, as it last said: what a space that
/// pins no language names its files' roles in.
static WINDOW_LANGUAGE: RwLock<String> = RwLock::new(String::new());

/// Remember the language the window speaks: `ru` for `ru-RU`. A language
/// it has no words for is not remembered.
pub fn set_window_language(language: &str) {
    let base = language.split(['-', '_']).next().unwrap_or(language);
    if crate::error::languages().any(|known| known == base)
        && let Ok(mut kept) = WINDOW_LANGUAGE.write()
    {
        base.clone_into(&mut kept);
    }
}

/// The language the window last said it speaks, when it has said one:
/// what a message of the cloud's, asked with no window to ask it, is in.
pub fn window_language() -> Option<String> {
    WINDOW_LANGUAGE
        .read()
        .ok()
        .map(|kept| kept.clone())
        .filter(|kept| !kept.is_empty())
}

/// The language `naming` says a file's role in: its own, the window's, or
/// English when neither is known.
pub fn language_of(naming: &Naming) -> String {
    naming
        .language
        .clone()
        .filter(|language| !language.trim().is_empty())
        .or_else(window_language)
        .unwrap_or_else(|| crate::error::SOURCE_LOCALE.to_owned())
}

/// The variables a template fills, by their English names.
pub const VARIABLES: [&str; 6] = ["title", "kind", "role", "n", "date", "original"];

/// What a file is to its work, as its name says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Cover,
    Candidate,
    Still,
    Clip,
    Video,
    Audio,
    Picture,
    File,
}

impl Role {
    /// Every role, as a name says it.
    pub const ALL: [Self; 8] = [
        Self::Cover,
        Self::Candidate,
        Self::Still,
        Self::Clip,
        Self::Video,
        Self::Audio,
        Self::Picture,
        Self::File,
    ];

    /// The role a key names: `still`.
    pub fn of_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|role| role.key() == key)
    }

    fn key(self) -> &'static str {
        match self {
            Self::Cover => "cover",
            Self::Candidate => "candidate",
            Self::Still => "still",
            Self::Clip => "clip",
            Self::Video => "video",
            Self::Audio => "audio",
            Self::Picture => "picture",
            Self::File => "file",
        }
    }

    /// The word for the role in `language`.
    pub fn word(self, language: &str) -> String {
        crate::error::said_in(
            language,
            &format!("files.naming.role.{}", self.key()),
            &Map::new(),
        )
        .unwrap_or_else(|| self.key().to_owned())
    }
}

/// What a template is filled with for one file.
#[derive(Debug, Clone)]
pub struct Filling {
    pub title: String,
    /// The work's kind, in its own word.
    pub kind: String,
    pub role: Role,
    /// The day it comes in, `2026-12-14`.
    pub date: String,
    /// The name it came with, without its extension.
    pub original: String,
}

impl Filling {
    /// What a template is filled with for a file of `work` that is `role`
    /// to it, brought by the name `original` (without its extension), on
    /// this machine's day. The kind is said in the language the space names
    /// files in.
    pub fn of(
        config: &crate::profile::config::ProfileConfig,
        work: &crate::work::Work,
        role: Role,
        original: &str,
    ) -> Self {
        let language = language_of(&config.files().naming);
        Self {
            title: work.title.clone(),
            kind: config
                .work_kinds
                .iter()
                .find(|one| one.key == work.kind)
                .map(|one| one.label.in_locale(&language).to_owned())
                .unwrap_or_else(|| work.kind.clone()),
            role,
            date: jiff::Timestamp::now()
                .to_zoned_datetime(jiff::tz::TimeZone::system())
                .date()
                .to_string(),
            original: original.to_owned(),
        }
    }
}

/// The English name of a variable written in a template, in whatever
/// language the window speaks it in.
fn variable(written: &str) -> Option<&'static str> {
    let written = written.trim().to_lowercase();
    VARIABLES.into_iter().find(|name| {
        *name == written
            || crate::error::languages().any(|language| {
                crate::error::said_in(
                    language,
                    &format!("files.naming.variable.{name}"),
                    &Map::new(),
                )
                .is_some_and(|word| word.to_lowercase() == written)
            })
    })
}

/// A template in its pieces: words as they are, and variables by their
/// English names - or as written, when no variable is called that.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    Text(String),
    Variable(&'static str),
    Unknown(String),
}

/// A template read into its pieces. A brace with no partner is a word.
pub fn pieces(template: &str) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open..].find('}').map(|at| open + at) else {
            break;
        };
        if open > 0 {
            pieces.push(Piece::Text(rest[..open].to_owned()));
        }
        let written = &rest[open + 1..close];
        pieces.push(match variable(written) {
            Some(name) => Piece::Variable(name),
            None => Piece::Unknown(written.to_owned()),
        });
        rest = &rest[close + 1..];
    }
    if !rest.is_empty() {
        pieces.push(Piece::Text(rest.to_owned()));
    }
    pieces
}

/// The variables a template writes that no variable is called.
pub fn unknown(template: &str) -> Vec<String> {
    pieces(template)
        .into_iter()
        .filter_map(|piece| match piece {
            Piece::Unknown(written) => Some(written),
            _ => None,
        })
        .collect()
}

/// The template filled for a file, numbered `n`, without its extension. A
/// value no file name may hold is taken out; an unknown variable stands as
/// it was written.
pub fn fill(template: &str, filling: &Filling, language: &str, n: u32) -> String {
    crate::folder::as_name(&filled(
        &pieces(template),
        filling,
        language,
        &format!("{n:02}"),
    ))
}

/// The pieces of a template with their values put in, `number` for `{n}`.
fn filled(pieces: &[Piece], filling: &Filling, language: &str, number: &str) -> String {
    let mut name = String::new();
    for piece in pieces {
        match piece {
            Piece::Text(text) => name.push_str(text),
            Piece::Unknown(written) => {
                name.push('{');
                name.push_str(written);
                name.push('}');
            }
            Piece::Variable(variable) => name.push_str(&match *variable {
                "title" => filling.title.clone(),
                "kind" => filling.kind.clone(),
                "role" => filling.role.word(language),
                "n" => number.to_owned(),
                "date" => filling.date.clone(),
                _ => filling.original.clone(),
            }),
        }
    }
    name
}

/// Whether a name without its extension is what the template makes of this
/// file, under any number: a file named so already is left as it is.
pub fn fits(template: &str, filling: &Filling, language: &str, stem: &str) -> bool {
    // A character no title holds, standing for the number.
    const MARK: &str = "\u{E000}";
    let made = crate::folder::as_name(&filled(&pieces(template), filling, language, MARK));
    let Some((before, after)) = made.split_once(MARK) else {
        return made == stem;
    };
    stem.strip_prefix(before)
        .and_then(|rest| rest.strip_suffix(after))
        .is_some_and(|number| !number.is_empty() && number.chars().all(|c| c.is_ascii_digit()))
}

/// Whether a template numbers the files it names.
pub fn numbers(template: &str) -> bool {
    pieces(template).contains(&Piece::Variable("n"))
}

/// What a generator adds to the end of a name: a hash or an id
/// (`_7fc71227`), the span of a song it was cut from (`[0m00s-5m05s]`), the
/// model of an upscaler and its scale (`-cloud-wonder 4-4x`).
static TAILS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    [
        // An id: a run of hex with a letter and a digit in it, or a UUID.
        r"(?i)[\s_-]+[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}$",
        r"(?i)[\s_-]+(?:[0-9]+[a-f]|[a-f]+[0-9])[0-9a-f]{4,}$",
        // A span of time.
        r"\s*\[\d+m\d{1,2}s\s*-\s*\d+m\d{1,2}s\]$",
        // An upscaler's model, and its scale.
        r"(?i)-cloud-[a-z]+(?:[\s_-]+[\d.]+(?:-[\d.]+)?x)?$",
        r"(?i)[\s_-]+[\d.]+(?:-[\d.]+)?x$",
    ]
    .into_iter()
    .map(|pattern| Regex::new(pattern).expect("a tail's pattern is valid"))
    .collect()
});

/// A name with what a generator added to its end taken off, as often as
/// something is there to take: `take_7fc71227 [0m00s-5m05s]` is `take`.
/// A name that would be nothing keeps its last tail.
pub fn strip_tails(stem: &str) -> String {
    let mut stem = stem.trim().to_owned();
    loop {
        let Some(shorter) = TAILS.iter().find_map(|tail| {
            let found = tail.find(&stem)?;
            let kept = stem[..found.start()].trim_end().to_owned();
            (!kept.is_empty()).then_some(kept)
        }) else {
            return stem;
        };
        stem = shorter;
    }
}

/// The name a file takes in `dir` when it comes in: the template filled with
/// the first number nothing in the folder holds, or the name it came with -
/// its tail taken off when the space says so - never over a file there.
pub fn name_in(dir: &Path, naming: &Naming, filling: &Filling, extension: &str) -> PathBuf {
    let language = language_of(naming);
    let with = |stem: &str| {
        if extension.is_empty() {
            stem.to_owned()
        } else {
            format!("{stem}.{extension}")
        }
    };
    let original = if naming.strip_tails {
        strip_tails(&filling.original)
    } else {
        filling.original.clone()
    };
    let filling = Filling {
        original,
        ..filling.clone()
    };
    if !naming.by_template || naming.template.trim().is_empty() {
        let stem = crate::folder::as_name(&filling.original);
        let stem = if stem.is_empty() {
            Role::File.word(&language)
        } else {
            stem
        };
        return crate::folder::free_name(dir, &with(&stem));
    }
    if numbers(&naming.template) {
        for n in 1..10_000 {
            let candidate = dir.join(with(&fill(&naming.template, &filling, &language, n)));
            if !candidate.exists() {
                return candidate;
            }
        }
    }
    let stem = fill(&naming.template, &filling, &language, 1);
    crate::folder::free_name(dir, &with(&stem))
}

/// A name the space's naming gives a file, for its settings to show as the
/// template is typed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct NameExample {
    /// The name, without its extension.
    pub name: String,
    /// The variables the template writes that no variable is called.
    pub unknown: Vec<String>,
}

/// The file an example is named for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct ExampleFile {
    pub title: String,
    pub kind: String,
    /// The role's key: `still`, `cover`.
    pub role: String,
    /// The name it came with, without its extension.
    pub original: String,
}

/// What `naming` calls the example file, the third of its kind in its
/// folder.
pub fn example(naming: &crate::profile::config::Naming, file: &ExampleFile) -> NameExample {
    let original = if naming.strip_tails {
        strip_tails(&file.original)
    } else {
        file.original.clone()
    };
    let language = language_of(naming);
    if !naming.by_template {
        return NameExample {
            name: crate::folder::as_name(&original),
            unknown: Vec::new(),
        };
    }
    let filling = Filling {
        title: file.title.clone(),
        kind: file.kind.clone(),
        role: Role::of_key(&file.role).unwrap_or(Role::File),
        date: jiff::Timestamp::now()
            .to_zoned_datetime(jiff::tz::TimeZone::system())
            .date()
            .to_string(),
        original,
    };
    NameExample {
        name: fill(&naming.template, &filling, &language, 3),
        unknown: unknown(&naming.template),
    }
}

pub mod plan;

#[cfg(test)]
mod tests;
