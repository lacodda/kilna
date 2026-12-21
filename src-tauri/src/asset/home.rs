//! Where kilna keeps a thing's own files (v0.258, ADR 0153): a folder of its
//! own under the space's `media/`, named after it - a card's, a note's, a
//! style's, a work's - and each file in it under the name it arrived by.
//!
//! ```text
//! media/cards/<kind>/<Card title>/portrait.png
//! media/notes/<Note title>/sketch.jpg
//! media/styles/<type>/<Style name>/reference.webp
//! media/works/<kind>/<Work title>/take.wav
//! media/works/<kind>/<Work title>/trials/still.png
//! ```
//!
//! The folder is found, not kept: it is where a file of the thing already
//! lies, and a thing with none is given a new one, named after it and made
//! free with ` (2)` and on. Nothing records where a thing's folder is, so
//! nothing can say it wrongly; the rows of its files are the record.
//!
//! A picture written into a note's text has no folder here: the text links
//! it as `media/<name>`, at the top, by its id (ADR 0058).

use std::collections::{BTreeSet, HashMap};
use std::path::{Component, Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, params};

use super::INLINE;
use crate::error::Result;

/// The folders a thing's files go in, under `media/`.
pub const CARDS: &str = "cards";
pub const NOTES: &str = "notes";
pub const STYLES: &str = "styles";
pub const WORKS: &str = "works";
/// Inside a work's folder: the files of its trials.
pub const TRIALS: &str = "trials";

/// Every folder of things under `media/`. What else is there - the cache of
/// the cloud's pictures, a picture of a text - is no thing's.
pub const AREAS: [&str; 4] = [CARDS, NOTES, STYLES, WORKS];

/// The longest a thing's name runs as its folder's: past it, a file inside
/// a space's folder nears the length Windows still opens.
const LONGEST: usize = 64;

/// What a file of kilna's own belongs to, as its folder is named.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Owner {
    Card {
        id: String,
        kind: String,
        title: String,
    },
    Note {
        id: String,
        title: String,
    },
    Style {
        id: String,
        kind: String,
        name: String,
    },
    Work {
        id: String,
        kind: String,
        title: String,
    },
}

impl Owner {
    pub fn id(&self) -> &str {
        match self {
            Self::Card { id, .. }
            | Self::Note { id, .. }
            | Self::Style { id, .. }
            | Self::Work { id, .. } => id,
        }
    }

    /// The steps under `media/` its folder stands in: `cards/<kind>`.
    pub fn area(&self) -> PathBuf {
        let kind = |kind: &str| {
            let step = crate::folder::as_name(kind);
            if step.is_empty() {
                "other".to_owned()
            } else {
                step
            }
        };
        match self {
            Self::Card { kind: k, .. } => Path::new(CARDS).join(kind(k)),
            Self::Note { .. } => PathBuf::from(NOTES),
            Self::Style { kind: k, .. } => Path::new(STYLES).join(kind(k)),
            Self::Work { kind: k, .. } => Path::new(WORKS).join(kind(k)),
        }
    }

    /// The name its folder wants: its title as a folder may be called, or
    /// the start of its id when the title leaves nothing.
    pub fn wanted(&self) -> String {
        let title = match self {
            Self::Card { title, .. } | Self::Note { title, .. } | Self::Work { title, .. } => title,
            Self::Style { name, .. } => name,
        };
        let mut name: String = crate::folder::as_name(title)
            .chars()
            .take(LONGEST)
            .collect();
        // Cut short, it may end where Windows drops what ends a name.
        while name.ends_with(['.', ' ']) {
            name.pop();
        }
        if name.is_empty() {
            self.id().chars().take(8).collect()
        } else {
            name
        }
    }

    /// Whether a row of the asset table called `row` is one of its files,
    /// as SQL - never NULL, so that `NOT` of it says what it means.
    fn owns(&self, row: &str) -> String {
        let owns = match self {
            Self::Card { .. } | Self::Note { .. } => format!("{row}.note_id = ?1"),
            Self::Style { .. } => format!("{row}.style_brick_id = ?1"),
            Self::Work { .. } => format!(
                "{row}.work_id = ?1
                 OR {row}.release_id IN (SELECT id FROM release WHERE work_id = ?1)
                 OR {row}.trial_id IN (SELECT id FROM trial WHERE work_id = ?1)"
            ),
        };
        format!("COALESCE(({owns}), 0)")
    }
}

/// Whose a file is, and the folder inside its owner's it goes in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Home {
    pub owner: Owner,
    pub inner: Option<&'static str>,
}

/// The columns of a file's row that say whose it is.
#[derive(Debug, Clone, Copy, Default)]
pub struct Owners<'a> {
    pub profile_id: &'a str,
    pub kind: &'a str,
    pub work_id: Option<&'a str>,
    pub release_id: Option<&'a str>,
    pub style_brick_id: Option<&'a str>,
    pub note_id: Option<&'a str>,
    pub trial_id: Option<&'a str>,
}

/// The note kinds a profile reads as cards, asked once per profile.
#[derive(Default)]
pub struct Cards(HashMap<String, BTreeSet<String>>);

impl Cards {
    fn is_card(&mut self, conn: &Connection, profile_id: &str, kind: &str) -> Result<bool> {
        if let Some(kinds) = self.0.get(profile_id) {
            return Ok(kinds.contains(kind));
        }
        let kinds: BTreeSet<String> = crate::profile::config_for(conn, profile_id)?
            .note_kinds
            .iter()
            .filter(|one| one.is_card())
            .map(|one| one.key.clone())
            .collect();
        let card = kinds.contains(kind);
        self.0.insert(profile_id.to_owned(), kinds);
        Ok(card)
    }
}

/// Whose a file of these columns is: a card's or a note's, a style's, the
/// work of its trial, its work's or its release's. None for a picture
/// written into a text, and for a row whose owner is not found.
pub fn of(conn: &Connection, owners: Owners<'_>, cards: &mut Cards) -> Result<Option<Home>> {
    if let Some(note_id) = owners.note_id {
        if owners.kind == INLINE {
            return Ok(None);
        }
        let found: Option<(String, Option<String>)> = conn
            .query_row(
                "SELECT kind, title FROM note WHERE id = ?1",
                params![note_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let Some((kind, title)) = found else {
            return Ok(None);
        };
        let title = title.unwrap_or_default();
        let id = note_id.to_owned();
        let owner = if cards.is_card(conn, owners.profile_id, &kind)? {
            Owner::Card { id, kind, title }
        } else {
            Owner::Note { id, title }
        };
        return Ok(Some(Home { owner, inner: None }));
    }
    if let Some(brick_id) = owners.style_brick_id {
        let found: Option<(String, String)> = conn
            .query_row(
                "SELECT type_key, name FROM style_brick WHERE id = ?1",
                params![brick_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        return Ok(found.map(|(kind, name)| Home {
            owner: Owner::Style {
                id: brick_id.to_owned(),
                kind,
                name,
            },
            inner: None,
        }));
    }
    let (work_id, inner) = if let Some(trial_id) = owners.trial_id {
        let work_id: Option<String> = conn
            .query_row(
                "SELECT work_id FROM trial WHERE id = ?1",
                params![trial_id],
                |row| row.get(0),
            )
            .optional()?;
        (work_id, Some(TRIALS))
    } else if let Some(work_id) = owners.work_id {
        (Some(work_id.to_owned()), None)
    } else if let Some(release_id) = owners.release_id {
        let work_id: Option<String> = conn
            .query_row(
                "SELECT work_id FROM release WHERE id = ?1",
                params![release_id],
                |row| row.get(0),
            )
            .optional()?;
        (work_id, None)
    } else {
        (None, None)
    };
    let Some(work_id) = work_id else {
        return Ok(None);
    };
    Ok(work_owner(conn, &work_id)?.map(|owner| Home { owner, inner }))
}

/// A work as the owner of files.
pub fn work_owner(conn: &Connection, work_id: &str) -> Result<Option<Owner>> {
    Ok(conn
        .query_row(
            "SELECT kind, title FROM work WHERE id = ?1",
            params![work_id],
            |row| {
                Ok(Owner::Work {
                    id: work_id.to_owned(),
                    kind: row.get(0)?,
                    title: row.get(1)?,
                })
            },
        )
        .optional()?)
}

/// A note or a card as the owner of files.
pub fn note_owner(conn: &Connection, note_id: &str) -> Result<Option<Owner>> {
    let profile_id: Option<String> = conn
        .query_row(
            "SELECT profile_id FROM note WHERE id = ?1",
            params![note_id],
            |row| row.get(0),
        )
        .optional()?;
    let Some(profile_id) = profile_id else {
        return Ok(None);
    };
    let owners = Owners {
        profile_id: &profile_id,
        note_id: Some(note_id),
        ..Owners::default()
    };
    Ok(of(conn, owners, &mut Cards::default())?.map(|home| home.owner))
}

/// A style as the owner of files.
pub fn style_owner(conn: &Connection, style_brick_id: &str) -> Result<Option<Owner>> {
    let owners = Owners {
        style_brick_id: Some(style_brick_id),
        ..Owners::default()
    };
    Ok(of(conn, owners, &mut Cards::default())?.map(|home| home.owner))
}

/// The folder of a thing a file at `path` lies in under `media`, when it
/// lies in one: `<area>/<kind>/<folder>`, or `notes/<folder>`. Whatever area
/// it is in: a card made a plain note, a style or a work of another kind,
/// still has its folder where it was until [`follow`] moves it.
fn folder_under(media: &Path, path: &Path) -> Option<PathBuf> {
    let mut steps = path.strip_prefix(media).ok()?.components();
    let Some(Component::Normal(area)) = steps.next() else {
        return None;
    };
    let depth = match area.to_str() {
        Some(NOTES) => 1,
        Some(CARDS | STYLES | WORKS) => 2,
        _ => return None,
    };
    let mut at = media.join(area);
    for _ in 0..depth {
        let Some(Component::Normal(step)) = steps.next() else {
            return None;
        };
        at.push(step);
    }
    // A file straight in the area is in no thing's folder.
    steps.next()?;
    Some(at)
}

/// The folder a file of `owner` already lies in under `media`, if one does.
///
/// A file several things name - a cloned work's rows point at the bytes of
/// the work it was cloned from (v0.69) - is the file of the one that named
/// it first: the clone is not given its original's folder, and never
/// renames it.
pub fn found(conn: &Connection, media: &Path, owner: &Owner) -> Result<Option<PathBuf>> {
    let mut statement = conn.prepare(&format!(
        "SELECT a.path FROM asset a
          WHERE {}
            AND NOT EXISTS (
                SELECT 1 FROM asset b
                 WHERE b.path = a.path
                   AND (b.created_at, b.rowid) < (a.created_at, a.rowid)
                   AND NOT {})
          ORDER BY a.created_at, a.rowid",
        owner.owns("a"),
        owner.owns("b"),
    ))?;
    let paths = statement
        .query_map(params![owner.id()], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(paths
        .iter()
        .find_map(|path| folder_under(media, Path::new(path))))
}

/// A folder in `dir` called `name` that nothing holds yet: the name itself,
/// else `<name> (2)`, `(3)`... A name with a dot in it is a name, not a
/// stem and an ending.
pub fn free_folder(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    (2..)
        .map(|n| dir.join(format!("{name} ({n})")))
        .find(|candidate| !candidate.exists())
        .unwrap_or(first)
}

/// The folder of `owner` under `media`: where a file of its own lies, or a
/// new one, named after it and free. Not made.
pub fn folder(conn: &Connection, media: &Path, owner: &Owner) -> Result<PathBuf> {
    if let Some(folder) = found(conn, media, owner)? {
        return Ok(folder);
    }
    Ok(free_folder(&media.join(owner.area()), &owner.wanted()))
}

/// A file's name as a folder may hold it, `file` when nothing is left.
fn file_name_of(name: &str) -> String {
    let name = crate::folder::as_name(
        Path::new(name)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default()
            .as_str(),
    );
    if name.is_empty() {
        "file".to_owned()
    } else {
        name
    }
}

/// Where a file called `name` of `home` goes: in its owner's folder - and
/// the folder inside it - made, under a name nothing there holds yet.
pub fn place_for(conn: &Connection, media: &Path, home: &Home, name: &str) -> Result<PathBuf> {
    place_in(&folder(conn, media, &home.owner)?, home.inner, name)
}

/// [`place_for`] in a folder already known.
fn place_in(dir: &Path, inner: Option<&str>, name: &str) -> Result<PathBuf> {
    let dir = match inner {
        Some(inner) => dir.join(inner),
        None => dir.to_path_buf(),
    };
    std::fs::create_dir_all(&dir)?;
    Ok(crate::folder::free_name(&dir, &file_name_of(name)))
}

/// Whether a folder called `current` already answers to `wanted`: the name
/// itself, or the name with a ` (n)` while the plain one is another's.
fn answers(current: &str, wanted: &str, plain_taken: bool) -> bool {
    if current == wanted {
        return true;
    }
    let Some(number) = current
        .strip_prefix(wanted)
        .and_then(|rest| rest.strip_prefix(" ("))
        .and_then(|rest| rest.strip_suffix(')'))
    else {
        return false;
    };
    plain_taken && !number.is_empty() && number.chars().all(|c| c.is_ascii_digit())
}

/// A folder moved to bear its owner's name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Renamed {
    pub from: PathBuf,
    pub to: PathBuf,
}

/// Rename `owner`'s folder to the name it wants now, the rows of its files
/// pointed at where they are: after the thing was called something else.
/// Nothing when it has no folder on the disk or its folder already answers
/// to the name; nothing either, said in the log, when the disk refuses - a
/// folder with an old name is a smaller wrong than files lost half way.
pub fn follow(conn: &Connection, media: &Path, owner: &Owner) -> Result<Option<Renamed>> {
    let Some(from) = found(conn, media, owner)? else {
        return Ok(None);
    };
    if !from.is_dir() {
        return Ok(None);
    }
    let current = from
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let wanted = owner.wanted();
    let area = media.join(owner.area());
    let plain = area.join(&wanted);
    let in_area = from.parent() == Some(area.as_path());
    // A name that differs only in case is the same folder to Windows: it is
    // renamed in place, never made free from itself.
    let same_but_case = in_area && current.to_lowercase() == wanted.to_lowercase();
    if in_area && answers(&current, &wanted, plain.exists() && !same_but_case) {
        return Ok(None);
    }
    let to = if same_but_case {
        plain
    } else {
        std::fs::create_dir_all(&area)?;
        free_folder(&area, &wanted)
    };
    if let Err(cause) = std::fs::rename(&from, &to) {
        crate::log::warn(
            "media",
            &format!(
                "could not rename {} to {}: {cause}",
                from.display(),
                to.display()
            ),
        );
        return Ok(None);
    }
    if let Err(cause) = crate::db::unit::atomically(conn, |conn| super::repoint(conn, &from, &to)) {
        // The rows still name the old folder: so must the disk.
        let _ = std::fs::rename(&to, &from);
        return Err(cause);
    }
    // A thing of another kind now leaves its old kind's folder behind.
    prune(media, &from);
    Ok(Some(Renamed { from, to }))
}

/// Every thing that has a folder under `media`, by its files' rows.
fn owners_with_folders(conn: &Connection, media: &Path) -> Result<BTreeSet<Owner>> {
    let mut cards = Cards::default();
    let mut owners = BTreeSet::new();
    for row in rows(conn)? {
        let path = Path::new(&row.path);
        if !AREAS.iter().any(|area| path.starts_with(media.join(area))) {
            continue;
        }
        if let Some(home) = of(conn, row.owners(), &mut cards)? {
            owners.insert(home.owner);
        }
    }
    Ok(owners)
}

/// Rename every thing's folder that no longer bears its name: after an
/// undo, a change from another machine, or an assistant's. Says what moved.
pub fn follow_all(conn: &Connection, media: &Path) -> Result<Vec<Renamed>> {
    let mut moved = Vec::new();
    for owner in owners_with_folders(conn, media)? {
        if let Some(renamed) = follow(conn, media, &owner)? {
            moved.push(renamed);
        }
    }
    Ok(moved)
}

/// Said to the window when a thing's folder followed it: the paths of its
/// files changed, and every list of files is read again.
pub const MOVED_EVENT: &str = "media:moved";

/// [`follow`], after a gesture that may have called the thing something
/// else: on the space's own `media/`, and said in the log rather than
/// raised - the rename stands whatever its folder does. Whether a folder
/// moved.
pub fn follow_quietly(conn: &Connection, owner: Result<Option<Owner>>) -> bool {
    let followed = owner.and_then(|owner| {
        let Some(owner) = owner else {
            return Ok(None);
        };
        follow(conn, &crate::state::media_dir_of(conn)?, &owner)
    });
    match followed {
        Ok(moved) => moved.is_some(),
        Err(cause) => {
            crate::log::warn("media", &format!("could not rename a folder: {cause}"));
            false
        }
    }
}

/// [`follow_all`] after a gesture that may have renamed anything - an undo -
/// as quietly as [`follow_quietly`]. Whether a folder moved.
pub fn follow_all_quietly(conn: &Connection) -> bool {
    let followed = crate::state::media_dir_of(conn).and_then(|media| follow_all(conn, &media));
    match followed {
        Ok(moved) => !moved.is_empty(),
        Err(cause) => {
            crate::log::warn("media", &format!("could not rename the folders: {cause}"));
            false
        }
    }
}

/// A file's row, as much as says where it is and whose it is.
struct Row {
    path: String,
    profile_id: String,
    kind: String,
    original_name: Option<String>,
    work_id: Option<String>,
    release_id: Option<String>,
    style_brick_id: Option<String>,
    note_id: Option<String>,
    trial_id: Option<String>,
}

impl Row {
    fn owners(&self) -> Owners<'_> {
        Owners {
            profile_id: &self.profile_id,
            kind: &self.kind,
            work_id: self.work_id.as_deref(),
            release_id: self.release_id.as_deref(),
            style_brick_id: self.style_brick_id.as_deref(),
            note_id: self.note_id.as_deref(),
            trial_id: self.trial_id.as_deref(),
        }
    }
}

fn rows(conn: &Connection) -> Result<Vec<Row>> {
    let mut statement = conn.prepare(
        "SELECT path, profile_id, kind, original_name, work_id, release_id, style_brick_id,
                note_id, trial_id
           FROM asset ORDER BY created_at, rowid",
    )?;
    let rows = statement
        .query_map([], |row| {
            Ok(Row {
                path: row.get(0)?,
                profile_id: row.get(1)?,
                kind: row.get(2)?,
                original_name: row.get(3)?,
                work_id: row.get(4)?,
                release_id: row.get(5)?,
                style_brick_id: row.get(6)?,
                note_id: row.get(7)?,
                trial_id: row.get(8)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// What moving the files kept at the top of `media/` did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settled {
    /// Files moved into their owners' folders.
    pub moved: usize,
    /// Files left where they were: the disk would not move them.
    pub left: usize,
}

/// The journal of a settling under way, beside `media/`: each move written
/// down before it is made, so that a space closed half way through has its
/// rows pointed at the files already moved the next time it opens.
pub const SETTLING: &str = "media-settling.jsonl";

/// How many files are moved before their rows are pointed at them: the
/// tables are read once a batch, not once a file.
const BATCH: usize = 256;

fn journal_of(media: &Path) -> PathBuf {
    media.parent().unwrap_or(media).join(SETTLING)
}

/// Point the rows at the moves the journal holds that were made - the file
/// gone from where it was and standing where it went - and drop the
/// journal. A move not made is made again by the settling that follows.
fn finish_journal(conn: &Connection, media: &Path) -> Result<()> {
    let journal = journal_of(media);
    let Ok(text) = std::fs::read_to_string(&journal) else {
        return Ok(());
    };
    let made: Vec<(PathBuf, PathBuf)> = text
        .lines()
        .filter_map(|line| serde_json::from_str::<(PathBuf, PathBuf)>(line).ok())
        .filter(|(from, to)| !from.exists() && to.is_file())
        .collect();
    crate::db::unit::atomically(conn, |conn| super::repoint_files(conn, &made))?;
    let _ = std::fs::remove_file(&journal);
    Ok(())
}

/// Move every file of a thing that lies at the top of `media/` into its
/// folder (v0.258): the files kilna kept before. A batch at a time: each
/// move written in the journal, made, and every row naming one of the
/// batch's files, a cloned work's too, pointed at it in one unit. A file
/// that is not there, and a picture of a text, stay as they are; run again,
/// it moves nothing more.
pub fn settle(conn: &Connection, media: &Path) -> Result<Settled> {
    finish_journal(conn, media)?;
    let mut cards = Cards::default();
    let mut done = Settled::default();
    // The folder each thing was given in this run: its rows name the top
    // until the batch is pointed, so it could not be found by them.
    let mut given: HashMap<String, PathBuf> = HashMap::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut batch: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut journal: Option<std::fs::File> = None;
    for row in rows(conn)? {
        let from = PathBuf::from(&row.path);
        let at_the_top = from
            .parent()
            .is_some_and(|parent| crate::folder::same_place(parent, media));
        if !at_the_top || !from.is_file() {
            continue;
        }
        // Two rows may name one file - a cloned work's: it moves once, with
        // the first, and the second row follows it.
        if !seen.insert(row.path.to_lowercase()) {
            continue;
        }
        let Some(home) = of(conn, row.owners(), &mut cards)? else {
            continue;
        };
        let dir = match given.get(home.owner.id()) {
            Some(dir) => dir.clone(),
            None => {
                let dir = folder(conn, media, &home.owner)?;
                given.insert(home.owner.id().to_owned(), dir.clone());
                dir
            }
        };
        let name = row
            .original_name
            .clone()
            .or_else(|| {
                from.file_name()
                    .map(|name| name.to_string_lossy().into_owned())
            })
            .unwrap_or_default();
        let to = place_in(&dir, home.inner, &name)?;
        if journal.is_none() {
            journal = Some(
                std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(journal_of(media))?,
            );
        }
        if let Some(journal) = journal.as_mut() {
            use std::io::Write;
            writeln!(journal, "{}", serde_json::to_string(&(&from, &to))?)?;
        }
        if let Err(cause) = std::fs::rename(&from, &to) {
            crate::log::warn(
                "media",
                &format!(
                    "could not move {} to {}: {cause}",
                    from.display(),
                    to.display()
                ),
            );
            // The folder made for it holds nothing then.
            prune(media, &to);
            done.left += 1;
            continue;
        }
        batch.push((from, to));
        if batch.len() == BATCH {
            done.moved += batch.len();
            crate::db::unit::atomically(conn, |conn| super::repoint_files(conn, &batch))?;
            batch.clear();
        }
    }
    done.moved += batch.len();
    crate::db::unit::atomically(conn, |conn| super::repoint_files(conn, &batch))?;
    drop(journal);
    let _ = std::fs::remove_file(journal_of(media));
    Ok(done)
}

/// Take away the folders a file's going left empty, from the one it lay in
/// up to - not including - `media` itself.
pub fn prune(media: &Path, file: &Path) {
    let mut dir = file.parent();
    while let Some(here) = dir {
        if here == media || !here.starts_with(media) {
            break;
        }
        let empty = std::fs::read_dir(here).is_ok_and(|mut entries| entries.next().is_none());
        if !empty || std::fs::remove_dir(here).is_err() {
            break;
        }
        dir = here.parent();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::asset::{self, NewAsset};
    use crate::fixtures;

    fn a_file(dir: &Path, name: &str) -> PathBuf {
        fixtures::file(dir, name)
    }

    fn at(media: &Path, steps: &str) -> PathBuf {
        steps
            .split('/')
            .fold(media.to_path_buf(), |path, step| path.join(step))
    }

    fn style(conn: &Connection, profile_id: &str, name: &str) -> String {
        crate::style_brick::create(
            conn,
            profile_id,
            crate::style_brick::NewStyleBrick {
                type_key: "image-style".into(),
                name: name.into(),
                ..crate::style_brick::NewStyleBrick::default()
            },
        )
        .unwrap()
        .id
    }

    fn note(conn: &Connection, profile_id: &str, kind: &str, title: &str) -> String {
        fixtures::card(conn, profile_id, kind, title).id
    }

    /// Each thing's file goes into a folder named after it, under the name
    /// it came by; a second of one name is made free beside it; a picture
    /// written into a text stays at the top, by its id.
    #[test]
    fn a_things_files_land_in_its_own_folder_under_the_names_they_came_by() {
        let (conn, profile_id, media) = fixtures::workspace_with_media();
        let outside = tempfile::tempdir().unwrap();
        let source = a_file(outside.path(), "north.png");
        let attach =
            |new: NewAsset| asset::attach(&conn, &profile_id, media.path(), &source, new).unwrap();

        let song = fixtures::song(&conn, &profile_id, "Harbour lights");
        let first = attach(NewAsset {
            work_id: Some(song.id.clone()),
            ..NewAsset::default()
        });
        let second = attach(NewAsset {
            work_id: Some(song.id.clone()),
            ..NewAsset::default()
        });
        assert_eq!(
            PathBuf::from(&first.path),
            at(media.path(), "works/song/Harbour lights/north.png")
        );
        assert_eq!(
            PathBuf::from(&second.path),
            at(media.path(), "works/song/Harbour lights/north (2).png"),
            "a second of one name is never written over the first"
        );

        let mara = note(&conn, &profile_id, "character", "Mara");
        let card = attach(NewAsset {
            note_id: Some(mara.clone()),
            ..NewAsset::default()
        });
        assert_eq!(
            PathBuf::from(&card.path),
            at(media.path(), "cards/character/Mara/north.png")
        );

        let ferry = note(&conn, &profile_id, "note", "Night ferry");
        let plain = attach(NewAsset {
            note_id: Some(ferry.clone()),
            ..NewAsset::default()
        });
        assert_eq!(
            PathBuf::from(&plain.path),
            at(media.path(), "notes/Night ferry/north.png")
        );

        let cold = style(&conn, &profile_id, "Cold north");
        let reference = attach(NewAsset {
            style_brick_id: Some(cold),
            ..NewAsset::default()
        });
        assert_eq!(
            PathBuf::from(&reference.path),
            at(media.path(), "styles/image-style/Cold north/north.png")
        );

        let sweep = fixtures::work(&conn, &profile_id, "experiment", "Style sweep");
        let trial = crate::actions::trial::create(
            &conn,
            crate::lab::trial::NewTrial {
                work_id: sweep.id.clone(),
                body: Some("dark synthwave".into()),
                ..crate::lab::trial::NewTrial::default()
            },
        )
        .unwrap();
        let tried = attach(NewAsset {
            trial_id: Some(trial.id),
            ..NewAsset::default()
        });
        assert_eq!(
            PathBuf::from(&tried.path),
            at(
                media.path(),
                "works/experiment/Style sweep/trials/north.png"
            )
        );

        let inline = attach(NewAsset {
            note_id: Some(ferry),
            kind: Some(asset::INLINE.into()),
            ..NewAsset::default()
        });
        assert_eq!(
            Path::new(&inline.path).parent(),
            Some(media.path()),
            "the text links it at the top"
        );
        assert!(
            Path::new(&inline.path)
                .file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with(&inline.id)
        );
    }

    /// Two things of one name keep their files apart: the second's folder is
    /// made free, and each later file finds its own by its rows.
    #[test]
    fn two_things_of_one_name_keep_their_files_apart() {
        let (conn, profile_id, media) = fixtures::workspace_with_media();
        let outside = tempfile::tempdir().unwrap();
        let source = a_file(outside.path(), "take.wav");
        let one = fixtures::song(&conn, &profile_id, "Tide").id;
        let other = fixtures::song(&conn, &profile_id, "Tide").id;
        let file_of = |work: &str| {
            PathBuf::from(
                asset::attach(
                    &conn,
                    &profile_id,
                    media.path(),
                    &source,
                    NewAsset {
                        work_id: Some(work.to_owned()),
                        ..NewAsset::default()
                    },
                )
                .unwrap()
                .path,
            )
        };
        assert_eq!(file_of(&one), at(media.path(), "works/song/Tide/take.wav"));
        assert_eq!(
            file_of(&other),
            at(media.path(), "works/song/Tide (2)/take.wav")
        );
        assert_eq!(
            file_of(&other),
            at(media.path(), "works/song/Tide (2)/take (2).wav")
        );
        assert_eq!(
            file_of(&one),
            at(media.path(), "works/song/Tide/take (2).wav")
        );
    }

    /// A cloned work's rows name its original's bytes: its folder is not
    /// the clone's, and renaming the clone leaves it alone - until the
    /// original lets the file go.
    #[test]
    fn a_clone_neither_takes_nor_renames_its_originals_folder() {
        let (conn, profile_id, media) = fixtures::workspace_with_media();
        let outside = tempfile::tempdir().unwrap();
        let source = a_file(outside.path(), "still.png");
        let original = fixtures::song(&conn, &profile_id, "Harbour lights").id;
        let file = asset::attach(
            &conn,
            &profile_id,
            media.path(),
            &source,
            NewAsset {
                work_id: Some(original.clone()),
                ..NewAsset::default()
            },
        )
        .unwrap();
        let clone = fixtures::song(&conn, &profile_id, "Second attempt").id;
        conn.execute(
            "INSERT INTO asset (id, profile_id, work_id, kind, path, created_at)
             VALUES ('cloned-row', ?1, ?2, 'reference', ?3, '2999-01-01T00:00:00.000Z')",
            params![profile_id, clone, file.path],
        )
        .unwrap();
        let clone_owner = work_owner(&conn, &clone).unwrap().unwrap();
        assert_eq!(found(&conn, media.path(), &clone_owner).unwrap(), None);
        assert_eq!(
            folder(&conn, media.path(), &clone_owner).unwrap(),
            at(media.path(), "works/song/Second attempt")
        );

        conn.execute(
            "UPDATE work SET title = 'Third attempt' WHERE id = ?1",
            params![clone],
        )
        .unwrap();
        let clone_owner = work_owner(&conn, &clone).unwrap().unwrap();
        assert_eq!(follow(&conn, media.path(), &clone_owner).unwrap(), None);
        assert!(at(media.path(), "works/song/Harbour lights/still.png").is_file());

        // The original's row gone, the file is the clone's: so is its folder.
        conn.execute("DELETE FROM asset WHERE id = ?1", params![file.id])
            .unwrap();
        let renamed = follow(&conn, media.path(), &clone_owner).unwrap().unwrap();
        assert_eq!(renamed.to, at(media.path(), "works/song/Third attempt"));
    }

    /// A thing called something else takes its folder along, and every row
    /// naming a file in it - the trash's too - follows; asked again, nothing
    /// moves.
    #[test]
    fn a_renamed_thing_takes_its_folder_along_and_its_rows_follow() {
        let (conn, profile_id, media) = fixtures::workspace_with_media();
        let outside = tempfile::tempdir().unwrap();
        let source = a_file(outside.path(), "portrait.png");
        let mara = note(&conn, &profile_id, "character", "Mara");
        let file = asset::attach(
            &conn,
            &profile_id,
            media.path(),
            &source,
            NewAsset {
                note_id: Some(mara.clone()),
                ..NewAsset::default()
            },
        )
        .unwrap();
        // A row the trash keeps names a file of the folder too.
        conn.execute(
            "INSERT INTO deletion (id, profile_id, entity, entity_id, label, snapshot, deleted_at)
             VALUES ('d1', ?1, 'asset', 'gone', 'gone', ?2, '2030-01-01T00:00:00.000Z')",
            params![
                profile_id,
                serde_json::json!({ "asset": [{ "path": file.path }] }).to_string()
            ],
        )
        .unwrap();

        conn.execute(
            "UPDATE note SET title = 'Mara of the North' WHERE id = ?1",
            params![mara],
        )
        .unwrap();
        let owner = note_owner(&conn, &mara).unwrap().unwrap();
        let renamed = follow(&conn, media.path(), &owner).unwrap().unwrap();
        assert_eq!(renamed.from, at(media.path(), "cards/character/Mara"));
        assert_eq!(
            renamed.to,
            at(media.path(), "cards/character/Mara of the North")
        );
        let here = at(
            media.path(),
            "cards/character/Mara of the North/portrait.png",
        );
        assert!(here.is_file());
        assert_eq!(
            PathBuf::from(asset::get(&conn, &file.id).unwrap().unwrap().path),
            here
        );
        let kept: String = conn
            .query_row(
                "SELECT json_extract(snapshot, '$.asset[0].path') FROM deletion WHERE id = 'd1'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(PathBuf::from(kept), here, "the trash's row follows too");
        assert_eq!(follow(&conn, media.path(), &owner).unwrap(), None);
    }

    /// A folder made free keeps its number while the plain name is
    /// another's, and drops it once the plain name is free.
    #[test]
    fn a_numbered_folder_keeps_its_number_while_the_plain_name_is_taken() {
        let (conn, profile_id, media) = fixtures::workspace_with_media();
        let outside = tempfile::tempdir().unwrap();
        let source = a_file(outside.path(), "take.wav");
        let one = fixtures::song(&conn, &profile_id, "Tide").id;
        let other = fixtures::song(&conn, &profile_id, "Tide").id;
        for work in [&one, &other] {
            asset::attach(
                &conn,
                &profile_id,
                media.path(),
                &source,
                NewAsset {
                    work_id: Some(work.clone()),
                    ..NewAsset::default()
                },
            )
            .unwrap();
        }
        let owner = work_owner(&conn, &other).unwrap().unwrap();
        assert_eq!(follow(&conn, media.path(), &owner).unwrap(), None);

        std::fs::remove_dir_all(at(media.path(), "works/song/Tide")).unwrap();
        let renamed = follow(&conn, media.path(), &owner).unwrap().unwrap();
        assert_eq!(renamed.to, at(media.path(), "works/song/Tide"));
    }

    /// A rename by case alone renames the folder in place - on Windows the
    /// two names are one folder, and it is never made free from itself.
    #[test]
    fn a_rename_by_case_alone_renames_the_folder_in_place() {
        let (conn, profile_id, media) = fixtures::workspace_with_media();
        let outside = tempfile::tempdir().unwrap();
        let source = a_file(outside.path(), "take.wav");
        let song = fixtures::song(&conn, &profile_id, "harbour lights").id;
        asset::attach(
            &conn,
            &profile_id,
            media.path(),
            &source,
            NewAsset {
                work_id: Some(song.clone()),
                ..NewAsset::default()
            },
        )
        .unwrap();
        conn.execute(
            "UPDATE work SET title = 'Harbour Lights' WHERE id = ?1",
            params![song],
        )
        .unwrap();
        let owner = work_owner(&conn, &song).unwrap().unwrap();
        let renamed = follow(&conn, media.path(), &owner).unwrap().unwrap();
        assert_eq!(renamed.to, at(media.path(), "works/song/Harbour Lights"));
        let names: Vec<String> = std::fs::read_dir(at(media.path(), "works/song"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["Harbour Lights"]);
    }

    /// A card made a plain note moves from the cards to the notes, and the
    /// folders it leaves empty go.
    #[test]
    fn a_card_made_a_note_moves_to_the_notes_and_leaves_no_empty_folders() {
        let (conn, profile_id, media) = fixtures::workspace_with_media();
        let outside = tempfile::tempdir().unwrap();
        let source = a_file(outside.path(), "portrait.png");
        let mara = note(&conn, &profile_id, "character", "Mara");
        asset::attach(
            &conn,
            &profile_id,
            media.path(),
            &source,
            NewAsset {
                note_id: Some(mara.clone()),
                ..NewAsset::default()
            },
        )
        .unwrap();
        conn.execute("UPDATE note SET kind = 'note' WHERE id = ?1", params![mara])
            .unwrap();
        let moved = follow_all(&conn, media.path()).unwrap();
        assert_eq!(moved.len(), 1);
        assert!(at(media.path(), "notes/Mara/portrait.png").is_file());
        assert!(!at(media.path(), "cards").exists(), "nothing empty is left");
    }

    /// The files kilna kept at the top before move into their owners'
    /// folders, once: a cloned row follows the file it shares, a missing
    /// file and a picture of a text stay, and a second run moves nothing.
    #[test]
    fn settling_moves_the_files_kept_at_the_top_into_their_folders_once() {
        let (conn, profile_id, media) = fixtures::workspace_with_media();
        let outside = tempfile::tempdir().unwrap();
        let source = a_file(outside.path(), "north.png");
        let song = fixtures::song(&conn, &profile_id, "Harbour lights").id;
        let ferry = note(&conn, &profile_id, "note", "Night ferry");
        let attach =
            |new: NewAsset| asset::attach(&conn, &profile_id, media.path(), &source, new).unwrap();
        let mut kept = Vec::new();
        for _ in 0..3 {
            kept.push(attach(NewAsset {
                work_id: Some(song.clone()),
                ..NewAsset::default()
            }));
        }
        let inline = attach(NewAsset {
            note_id: Some(ferry),
            kind: Some(asset::INLINE.into()),
            ..NewAsset::default()
        });
        // As v0.257 kept them: at the top, by their ids.
        for file in &kept {
            let flat = media.path().join(format!("{}.png", file.id));
            std::fs::rename(&file.path, &flat).unwrap();
            conn.execute(
                "UPDATE asset SET path = ?2 WHERE id = ?1",
                params![file.id, flat.to_string_lossy()],
            )
            .unwrap();
        }
        std::fs::remove_dir_all(media.path().join(WORKS)).unwrap();
        let shared = media.path().join(format!("{}.png", kept[0].id));
        let clone = fixtures::song(&conn, &profile_id, "Second attempt").id;
        conn.execute(
            "INSERT INTO asset (id, profile_id, work_id, kind, path, created_at)
             VALUES ('cloned-row', ?1, ?2, 'reference', ?3, '2999-01-01T00:00:00.000Z')",
            params![profile_id, clone, shared.to_string_lossy()],
        )
        .unwrap();
        // One whose file is gone stays lost where it was.
        std::fs::remove_file(media.path().join(format!("{}.png", kept[2].id))).unwrap();

        let settled = settle(&conn, media.path()).unwrap();
        assert_eq!(settled, Settled { moved: 2, left: 0 });
        let path_of = |id: &str| PathBuf::from(asset::get(&conn, id).unwrap().unwrap().path);
        assert_eq!(
            path_of(&kept[0].id),
            at(media.path(), "works/song/Harbour lights/north.png")
        );
        assert_eq!(
            path_of(&kept[1].id),
            at(media.path(), "works/song/Harbour lights/north (2).png"),
            "one folder for the thing, not one a file"
        );
        assert_eq!(path_of("cloned-row"), path_of(&kept[0].id));
        assert_eq!(
            path_of(&kept[2].id),
            media.path().join(format!("{}.png", kept[2].id))
        );
        assert_eq!(path_of(&inline.id), PathBuf::from(&inline.path));
        assert!(Path::new(&inline.path).is_file());
        assert!(!journal_of(media.path()).exists());

        assert_eq!(settle(&conn, media.path()).unwrap(), Settled::default());
    }

    /// A settling cut short - a file moved, its rows not yet pointed - is
    /// finished from its journal the next time.
    #[test]
    fn a_settling_cut_short_is_finished_from_its_journal() {
        let (conn, profile_id, media) = fixtures::workspace_with_media();
        let outside = tempfile::tempdir().unwrap();
        let source = a_file(outside.path(), "north.png");
        let song = fixtures::song(&conn, &profile_id, "Harbour lights").id;
        let file = asset::attach(
            &conn,
            &profile_id,
            media.path(),
            &source,
            NewAsset {
                work_id: Some(song),
                ..NewAsset::default()
            },
        )
        .unwrap();
        let flat = media.path().join(format!("{}.png", file.id));
        conn.execute(
            "UPDATE asset SET path = ?2 WHERE id = ?1",
            params![file.id, flat.to_string_lossy()],
        )
        .unwrap();
        // The move made and written down; the rows never pointed.
        std::fs::write(
            journal_of(media.path()),
            format!(
                "{}\n",
                serde_json::to_string(&(&flat, Path::new(&file.path))).unwrap()
            ),
        )
        .unwrap();

        assert_eq!(settle(&conn, media.path()).unwrap(), Settled::default());
        assert_eq!(
            asset::get(&conn, &file.id).unwrap().unwrap().path,
            file.path
        );
        assert!(!journal_of(media.path()).exists());
    }

    /// Every thing renamed has its folder follow in one sweep.
    #[test]
    fn following_all_renames_every_folder_whose_thing_was_renamed() {
        let (conn, profile_id, media) = fixtures::workspace_with_media();
        let outside = tempfile::tempdir().unwrap();
        let source = a_file(outside.path(), "north.png");
        let song = fixtures::song(&conn, &profile_id, "Harbour lights").id;
        let cold = style(&conn, &profile_id, "Cold north");
        let still = fixtures::song(&conn, &profile_id, "Unchanged").id;
        for new in [
            NewAsset {
                work_id: Some(song.clone()),
                ..NewAsset::default()
            },
            NewAsset {
                style_brick_id: Some(cold.clone()),
                ..NewAsset::default()
            },
            NewAsset {
                work_id: Some(still),
                ..NewAsset::default()
            },
        ] {
            asset::attach(&conn, &profile_id, media.path(), &source, new).unwrap();
        }
        conn.execute(
            "UPDATE work SET title = 'Harbour nights' WHERE id = ?1",
            params![song],
        )
        .unwrap();
        conn.execute(
            "UPDATE style_brick SET name = 'Warm south' WHERE id = ?1",
            params![cold],
        )
        .unwrap();
        let mut moved: Vec<PathBuf> = follow_all(&conn, media.path())
            .unwrap()
            .into_iter()
            .map(|renamed| renamed.to)
            .collect();
        moved.sort();
        assert_eq!(
            moved,
            [
                at(media.path(), "styles/image-style/Warm south"),
                at(media.path(), "works/song/Harbour nights"),
            ]
        );
    }

    /// A folder's name is the thing's as a folder may be called: cut at a
    /// length Windows still opens inside, with no dot or space to end it,
    /// and the start of its id when nothing is left.
    #[test]
    fn a_folder_is_named_as_a_folder_may_be() {
        let work = |title: &str| Owner::Work {
            id: "0193f0aa-1111-7000-8000-000000000000".into(),
            kind: "song".into(),
            title: title.into(),
        };
        assert_eq!(work("Who: me?").wanted(), "Who me");
        assert_eq!(work("???").wanted(), "0193f0aa");
        let long = format!("{}. tail", "a".repeat(63));
        assert_eq!(work(&long).wanted(), "a".repeat(63));
        assert_eq!(
            work("x").area(),
            Path::new(WORKS).join("song"),
            "a work's folder stands under its kind"
        );
    }

    /// A card's last picture deleted takes its folder, and the folders above
    /// it left empty, along: in a space on disk, as the window's is.
    #[test]
    fn deleting_a_things_last_file_takes_its_folder_along() {
        let (conn, profile_id, dir) = fixtures::workspace_on_disk();
        let media = crate::state::media_dir_of(&conn).unwrap();
        let mara = note(&conn, &profile_id, "character", "Mara");
        let picture = |name: &str| {
            asset::attach(
                &conn,
                &profile_id,
                &media,
                &a_file(dir.path(), name),
                NewAsset {
                    note_id: Some(mara.clone()),
                    ..NewAsset::default()
                },
            )
            .unwrap()
        };
        let first = picture("portrait.png");
        let second = picture("profile.png");
        let folder = at(&media, "cards/character/Mara");

        asset::delete(&conn, &first.id).unwrap();
        assert!(folder.is_dir(), "a folder still holding a file stays");
        asset::delete(&conn, &second.id).unwrap();
        assert!(!folder.exists());
        assert!(!media.join(CARDS).exists());
        assert!(media.is_dir());
    }

    /// A file's going takes away the folders it leaves empty, up to the
    /// space's `media/` and never `media/` itself.
    #[test]
    fn pruning_stops_at_media_and_at_a_folder_still_holding_something() {
        let media = tempfile::tempdir().unwrap();
        let file = at(media.path(), "works/song/Tide/take.wav");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let neighbour = at(media.path(), "works/song/Ebb/take.wav");
        std::fs::create_dir_all(neighbour.parent().unwrap()).unwrap();
        std::fs::write(&neighbour, b"x").unwrap();

        prune(media.path(), &file);
        assert!(!at(media.path(), "works/song/Tide").exists());
        assert!(at(media.path(), "works/song/Ebb").exists());

        std::fs::remove_file(&neighbour).unwrap();
        prune(media.path(), &neighbour);
        assert!(!at(media.path(), "works").exists());
        assert!(media.path().is_dir());
    }
}
