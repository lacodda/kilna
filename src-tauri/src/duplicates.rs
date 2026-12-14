//! Files a space holds twice (v0.190, ADR 0110): the same bytes under two
//! names, in a work's folder or anywhere under the media folder.
//!
//! A hard link is not a duplicate: it is one file with two names, and
//! taking one name away frees nothing. What is a duplicate is found the
//! cheap way first - a size no other file has is a file with no twin - then
//! by the first and last mebibyte of files that share a size, and only then
//! by a whole read, whose digest is kept (`file_index`) for the next time.
//!
//! The disk is read without the space's connection held: a media folder of
//! fifty thousand files takes a while, and the window goes on meanwhile.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Deref;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, params};
use serde::Serialize;

use crate::error::{Error, Result};
use crate::file_index::{self, Identity, Stand};
use crate::folder;

/// What is looked through: one work's files, or everything under the
/// space's media folder and every file the space records.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scope {
    Work(String),
    Space(String),
}

/// One name of a duplicated content.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct Duplicate {
    pub path: String,
    /// Where it lies below the media folder, `/` between the steps, when it
    /// lies under it.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relative: Option<String>,
    /// When it was last written, as RFC 3339.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modified: Option<String>,
    /// The other names of this very file - hard links of it - which are no
    /// duplicates, and go with it: to the recycle bin too when it is let go
    /// of, since a name left behind would keep its bytes on the disk.
    pub also: Vec<String>,
    /// What the space records of it: the works it is a file of, and as what.
    pub records: Vec<DuplicateRecord>,
}

/// A record naming a duplicated file.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct DuplicateRecord {
    pub asset_id: String,
    pub kind: String,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub work_id: Option<String>,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

/// One content, held more than once.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct DuplicateGroup {
    #[ts(type = "number")]
    pub size: u64,
    pub sha256: String,
    pub files: Vec<Duplicate>,
    /// Which of them to keep unless the person says another: the cover,
    /// else the one the space records most, else the first written, else
    /// the nearest the top.
    pub keep: usize,
}

/// What a reading found.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct Duplicates {
    pub groups: Vec<DuplicateGroup>,
    /// How many files were looked at.
    pub read: usize,
    /// The bytes that keeping one of each would free.
    #[ts(type = "number")]
    pub wasted: u64,
    /// Whether the media folder held more files than a reading goes to.
    pub truncated: bool,
}

/// How far a reading has got, for the window to say.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct DuplicatesProgress {
    pub stage: DuplicatesStage,
    pub done: usize,
    pub of: usize,
}

#[derive(Debug, Clone, Copy, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum DuplicatesStage {
    /// Walking the folders.
    Listing,
    /// Reading the files that share a size.
    Reading,
}

/// The most files a reading of a media folder looks at.
const MOST_FILES: usize = 200_000;
/// The deepest a reading of a media folder goes.
const DEEPEST: usize = 32;

/// A file met on the way, and how it stands.
struct Met {
    path: PathBuf,
    stand: Stand,
}

/// Find the files held twice in `scope`.
///
/// `lock` gives the space's connection; it is held only to read what the
/// space records and to keep what was read, never while the disk is.
pub fn find<G, F>(lock: F, scope: &Scope, told: &dyn Fn(DuplicatesProgress)) -> Result<Duplicates>
where
    F: Fn() -> G,
    G: Deref<Target = Connection>,
{
    let started = crate::time::now();
    // The other names of a file, when the list it came from knew them.
    let mut linked: HashMap<PathBuf, Vec<String>> = HashMap::new();
    let (profile_id, root, listed, records) = {
        let conn = lock();
        match scope {
            Scope::Work(work_id) => {
                let work = crate::work::get(&conn, work_id)?
                    .ok_or_else(|| Error::not_found("work", work_id))?;
                let config = crate::profile::config_for(&conn, &work.profile_id)?;
                let files = crate::work_files::of_work(&conn, &config, &work)?;
                // The list has drawn a file's hard links as one file
                // already; their names go with it.
                let dir = files.folder.path.clone().map(PathBuf::from);
                let mut paths = Vec::new();
                for file in files.files.into_iter().filter(|file| !file.missing) {
                    let path = PathBuf::from(&file.path);
                    if let Some(dir) = dir.as_deref() {
                        let others: Vec<String> = file
                            .also
                            .iter()
                            .map(|relative| {
                                relative
                                    .split('/')
                                    .fold(dir.to_path_buf(), |path, step| path.join(step))
                                    .to_string_lossy()
                                    .into_owned()
                            })
                            .collect();
                        if !others.is_empty() {
                            linked.insert(path.clone(), others);
                        }
                    }
                    paths.push(path);
                }
                let root = folder::root(&conn, &work.profile_id)?.map(PathBuf::from);
                let records = records_of(&conn, &work.profile_id)?;
                (work.profile_id, root, Some(paths), records)
            }
            Scope::Space(profile_id) => {
                let root = folder::root(&conn, profile_id)?.map(PathBuf::from);
                let records = records_of(&conn, profile_id)?;
                (profile_id.clone(), root, None, records)
            }
        }
    };
    let hidden = crate::profile::config_for(&lock(), &profile_id)?
        .files()
        .hidden;

    // The files to look at, and how each stands.
    let (paths, truncated) = match listed {
        Some(paths) => (paths, false),
        None => {
            let (mut paths, truncated) = match root.as_deref() {
                Some(root) => walk(root, &hidden, told),
                None => (Vec::new(), false),
            };
            // What the space records outside its media folder - its own
            // copies, a file named where it lay - is the space's too.
            let mut seen: HashSet<Vec<String>> = paths
                .iter()
                .filter_map(|path| folder::steps_of_path(path))
                .collect();
            for record in &records {
                let path = PathBuf::from(&record.path);
                if let Some(steps) = folder::steps_of_path(&path)
                    && path.is_file()
                    && seen.insert(steps)
                {
                    paths.push(path);
                }
            }
            (paths, truncated)
        }
    };
    let met: Vec<Met> = paths
        .into_iter()
        .filter_map(|path| file_index::stand_of(&path).map(|stand| Met { path, stand }))
        .collect();
    let read = met.len();

    // A size no other file has is a file with no twin.
    let mut by_size: BTreeMap<u64, Vec<usize>> = BTreeMap::new();
    for (at, one) in met.iter().enumerate() {
        if one.stand.size > 0 {
            by_size.entry(one.stand.size).or_default().push(at);
        }
    }
    by_size.retain(|_, members| members.len() > 1);

    // Hard links of one file are one file: the first name stands for it,
    // the rest go with it.
    let mut names: HashMap<usize, Vec<String>> = HashMap::new();
    let mut candidates: Vec<Vec<usize>> = Vec::new();
    for members in by_size.values() {
        let mut first_of: HashMap<Identity, usize> = HashMap::new();
        let mut distinct = Vec::new();
        for &at in members {
            match file_index::identity(&met[at].path) {
                Some(known) => match first_of.get(&known) {
                    Some(&first) => names
                        .entry(first)
                        .or_default()
                        .push(met[at].path.to_string_lossy().into_owned()),
                    None => {
                        first_of.insert(known, at);
                        distinct.push(at);
                    }
                },
                None => distinct.push(at),
            }
        }
        if distinct.len() > 1 {
            candidates.push(distinct);
        }
    }

    // The digests already kept, for files that stand as they did.
    let mut digests: HashMap<usize, String> = HashMap::new();
    {
        let conn = lock();
        for &at in candidates.iter().flatten() {
            let one = &met[at];
            if let Some(kept) =
                file_index::kept_digest(&conn, &profile_id, root.as_deref(), &one.path, one.stand)?
            {
                digests.insert(at, kept);
            }
        }
    }

    // Edges, then whole reads, only where edges agree.
    let to_read: usize = candidates.iter().map(Vec::len).sum();
    let mut done = 0;
    let mut fresh: Vec<usize> = Vec::new();
    for members in &candidates {
        let mut by_edges: HashMap<String, Vec<usize>> = HashMap::new();
        for &at in members {
            done += 1;
            if done % 25 == 0 || done == to_read {
                told(DuplicatesProgress {
                    stage: DuplicatesStage::Reading,
                    done,
                    of: to_read,
                });
            }
            if let Some(edges) = file_index::edges_of(&met[at].path, met[at].stand.size) {
                by_edges.entry(edges).or_default().push(at);
            }
        }
        for alike in by_edges.into_values().filter(|alike| alike.len() > 1) {
            for at in alike {
                if digests.contains_key(&at) {
                    continue;
                }
                if let Some(read) = file_index::sha256_of(&met[at].path)
                    && file_index::stand_of(&met[at].path) == Some(met[at].stand)
                {
                    digests.insert(at, read);
                    fresh.push(at);
                }
            }
        }
    }

    // What was read is kept; a reading of the whole media folder also keeps
    // how every file stood, and forgets what it did not meet again.
    {
        let conn = lock();
        let unit = conn.unchecked_transaction()?;
        for &at in &fresh {
            let one = &met[at];
            file_index::note(
                &unit,
                &profile_id,
                root.as_deref(),
                &one.path,
                one.stand,
                digests.get(&at).map(String::as_str),
            )?;
        }
        if matches!(scope, Scope::Space(_)) && !truncated {
            let fresh: HashSet<usize> = fresh.iter().copied().collect();
            for (at, one) in met.iter().enumerate() {
                if !fresh.contains(&at) {
                    file_index::note(
                        &unit,
                        &profile_id,
                        root.as_deref(),
                        &one.path,
                        one.stand,
                        None,
                    )?;
                }
            }
            file_index::forget_except(&unit, &profile_id, &started)?;
        }
        unit.commit()?;
    }

    // One group per content held by more than one file.
    let held = held_by_place(&records, &lock)?;
    let mut by_digest: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for members in &candidates {
        for &at in members {
            if let Some(digest) = digests.get(&at) {
                by_digest.entry(digest.clone()).or_default().push(at);
            }
        }
    }
    let mut groups: Vec<DuplicateGroup> = by_digest
        .into_iter()
        .filter(|(_, members)| members.len() > 1)
        .map(|(sha256, members)| {
            let files: Vec<Duplicate> = members
                .iter()
                .map(|&at| {
                    let one = &met[at];
                    let also: Vec<String> = names
                        .get(&at)
                        .or_else(|| linked.get(&one.path))
                        .cloned()
                        .unwrap_or_default();
                    // What any name of the file is recorded as: the records
                    // go with the file, whichever of its names they give.
                    let records = std::iter::once(one.path.clone())
                        .chain(also.iter().map(PathBuf::from))
                        .filter_map(|path| folder::steps_of_path(&path))
                        .filter_map(|steps| held.get(&steps).cloned())
                        .flatten()
                        .collect();
                    Duplicate {
                        path: one.path.to_string_lossy().into_owned(),
                        relative: root
                            .as_deref()
                            .and_then(|root| crate::work_files::relative_in(&one.path, root)),
                        modified: std::fs::metadata(&one.path)
                            .ok()
                            .and_then(|found| found.modified().ok())
                            .and_then(folder::stamp),
                        also,
                        records,
                    }
                })
                .collect();
            let keep = keeper(&files);
            DuplicateGroup {
                size: met[members[0]].stand.size,
                sha256,
                files,
                keep,
            }
        })
        .collect();
    let wasted_of = |group: &DuplicateGroup| group.size * (group.files.len() as u64 - 1);
    groups.sort_by(|a, b| {
        wasted_of(b)
            .cmp(&wasted_of(a))
            .then_with(|| a.files[0].path.cmp(&b.files[0].path))
    });
    let wasted = groups.iter().map(wasted_of).sum();
    Ok(Duplicates {
        groups,
        read,
        wasted,
        truncated,
    })
}

/// The name to keep of a content held twice: the one the space records
/// most - a cover before anything else - then the first written, then the
/// nearest the top of the media folder.
fn keeper(files: &[Duplicate]) -> usize {
    let rank = |file: &Duplicate| {
        let cover = file
            .records
            .iter()
            .any(|held| held.kind == crate::asset::COVER);
        let depth = file
            .relative
            .as_deref()
            .map_or(usize::MAX, |relative| relative.matches('/').count());
        (
            std::cmp::Reverse(cover),
            std::cmp::Reverse(file.records.len()),
            file.modified.clone().unwrap_or_else(|| "~".to_owned()),
            depth,
            file.path.clone(),
        )
    };
    files
        .iter()
        .enumerate()
        .min_by_key(|(_, file)| rank(file))
        .map_or(0, |(at, _)| at)
}

/// A record of the space, as a duplicate is told by.
struct Recorded {
    id: String,
    kind: String,
    work_id: Option<String>,
    path: String,
}

fn records_of(conn: &Connection, profile_id: &str) -> Result<Vec<Recorded>> {
    Ok(conn
        .prepare("SELECT id, kind, work_id, path FROM asset WHERE profile_id = ?1")?
        .query_map(params![profile_id], |row| {
            Ok(Recorded {
                id: row.get(0)?,
                kind: row.get(1)?,
                work_id: row.get(2)?,
                path: row.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

/// The records of the space by the place their file lies at.
fn held_by_place<G, F>(
    records: &[Recorded],
    lock: &F,
) -> Result<HashMap<Vec<String>, Vec<DuplicateRecord>>>
where
    F: Fn() -> G,
    G: Deref<Target = Connection>,
{
    let conn = lock();
    let mut titles: HashMap<String, String> = HashMap::new();
    let mut held: HashMap<Vec<String>, Vec<DuplicateRecord>> = HashMap::new();
    for record in records {
        let Some(steps) = folder::steps_of_path(Path::new(&record.path)) else {
            continue;
        };
        let title = match record.work_id.as_deref() {
            Some(work_id) => match titles.get(work_id) {
                Some(title) => Some(title.clone()),
                None => {
                    let title = crate::work::get(&conn, work_id)?.map(|work| work.title);
                    if let Some(title) = &title {
                        titles.insert(work_id.to_owned(), title.clone());
                    }
                    title
                }
            },
            None => None,
        };
        held.entry(steps).or_default().push(DuplicateRecord {
            asset_id: record.id.clone(),
            kind: record.kind.clone(),
            work_id: record.work_id.clone(),
            title,
        });
    }
    Ok(held)
}

/// Every file under `root`, as deep as a reading goes.
fn walk(root: &Path, hidden: &[String], told: &dyn Fn(DuplicatesProgress)) -> (Vec<PathBuf>, bool) {
    let mut files = Vec::new();
    let truncated = visit(root, hidden, &mut |entry| {
        if files.len() == MOST_FILES {
            return false;
        }
        files.push(entry.path());
        if files.len() % 500 == 0 {
            told(DuplicatesProgress {
                stage: DuplicatesStage::Listing,
                done: files.len(),
                of: 0,
            });
        }
        true
    });
    (files, truncated)
}

/// Go through every file under `root` the space does not hide, handing
/// each to `each` until it says to stop. Whether it was stopped.
fn visit(root: &Path, hidden: &[String], each: &mut dyn FnMut(&std::fs::DirEntry) -> bool) -> bool {
    let mut pending = vec![(root.to_path_buf(), 0usize)];
    while let Some((dir, depth)) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if folder::is_the_systems(&name) {
                continue;
            }
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                if depth + 1 < DEEPEST {
                    pending.push((entry.path(), depth + 1));
                }
                continue;
            }
            if !kind.is_file() || crate::profile::config::is_hidden(&name, hidden) {
                continue;
            }
            if !each(&entry) {
                return true;
            }
        }
    }
    false
}

/// A file under the space's media folder that holds these bytes (v0.191),
/// the first by its path when there are several: a backdrop every work
/// shares is found in the folder of any work that has it. Only a file of
/// the same length is read, and what is read is kept.
pub fn same_in_space(
    conn: &Connection,
    profile_id: &str,
    content: &crate::work_files::Content,
) -> Result<Option<PathBuf>> {
    let Some(root) = folder::root(conn, profile_id)?.map(PathBuf::from) else {
        return Ok(None);
    };
    if !root.is_dir() {
        return Ok(None);
    }
    let hidden = crate::profile::config_for(conn, profile_id)?.files().hidden;
    let mut sized = Vec::new();
    visit(&root, &hidden, &mut |entry| {
        // On Windows the length comes with the listing, and no file is
        // opened to learn it.
        if entry
            .metadata()
            .is_ok_and(|metadata| metadata.len() == content.size)
        {
            sized.push(entry.path());
        }
        true
    });
    sized.sort();
    for path in sized {
        let digest = crate::file_index::digest(conn, profile_id, Some(&root), &path)?;
        if digest.as_deref() == Some(content.sha256.as_str()) {
            return Ok(Some(path));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests;
