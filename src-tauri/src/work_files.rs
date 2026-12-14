//! A work's files as one list (v0.189): what lies in its folder on disk and
//! what is recorded against it, drawn together.
//!
//! Until v0.189 the Files tab drew two lists - the files attached to the
//! work, and the files of its folder - and a file attached in place, lying in
//! the folder, stood in the first one only, under what it was for rather than
//! where it lay. A person looking for `raw/take 3.wav` looked in two places,
//! and found a hard link of one render twice. The list here is the folder as
//! the disk has it, with what kilna knows of each file laid over it: its
//! record, its role, the other names its bytes go by.
//!
//! Which names are one file is the disk's answer, not the names': two names
//! of one hard link differ in everything a listing shows but their bytes.
//! The system tells it by the volume a file is on and its index there, and
//! the list asks for that only of files whose size another file shares -
//! the one thing two names of one file always have in common.

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

use rusqlite::{Connection, params};
use serde::Serialize;

use crate::asset::{self, Asset};
use crate::error::{Error, Result};
use crate::file_index::{Identity, identity};
use crate::folder::{self, FolderFile, FolderState, WorkFolder};
use crate::profile::config::ProfileConfig;
use crate::work::Work;

/// Where a file of a work lies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum Lies {
    /// In the work's folder, or a folder under it.
    Folder,
    /// Among the copies kilna keeps in the space's own `media/`: a file
    /// attached before the space had a media folder, or to a work whose
    /// folder could not be named. What a backup of the space carries.
    Media,
    /// Anywhere else - named where it lay, outside this work's folder.
    Elsewhere,
}

/// What a file is to its work, beyond being one of its files.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum FileRole {
    /// What the work wears.
    Cover,
    /// A picture tried for the cover.
    Candidate,
    /// The file the work is finished as (ADR 0070).
    Finished,
    /// A still of the work, or of one of its scenes.
    Frame,
    /// A clip animated for one of its scenes.
    Clip,
}

/// One file of a work, as the Files tab draws it.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct WorkFile {
    /// Unique in the list: the record's id when the file has one, else its
    /// path.
    pub key: String,
    /// Where the bytes are, whole: the record's path when there is one.
    pub path: String,
    /// What it is called on screen: a file of the space's `media/` by the
    /// label it was given or the name it arrived under; any other by its
    /// name on the disk.
    pub name: String,
    pub lies: Lies,
    /// Where it is inside the work's folder, `/` between the steps, when it
    /// lies there.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub relative: Option<String>,
    pub size: u64,
    /// When it last changed, as RFC 3339, when the system says.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub modified: Option<String>,
    /// The record names a file that is not there.
    pub missing: bool,
    /// What kilna records of the file, when it records anything.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub asset: Option<Asset>,
    pub roles: Vec<FileRole>,
    /// The number of the scene a still or a clip is material of.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub scene: Option<i64>,
    /// The other places in the work's folder the same bytes lie at - hard
    /// links of one file - each inside the folder, `/` between the steps.
    pub also: Vec<String>,
}

/// A work's files, and where its folder is.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct WorkFiles {
    /// The work's folder as it was found - where it is or why there is none,
    /// and its finished file. Its own `files` stay empty: the files are
    /// below, with the recorded ones among them.
    pub folder: WorkFolder,
    pub files: Vec<WorkFile>,
    /// Whether the folder held more files than a listing goes to.
    pub truncated: bool,
}

/// A file found on the way to the list: a record, or a file of the folder.
struct Found {
    path: PathBuf,
    size: u64,
    modified: Option<String>,
    there: bool,
    record: Option<Asset>,
    relative: Option<String>,
}

/// A work's files: its records and its folder's files as one list (v0.189).
pub fn of_work(conn: &Connection, config: &ProfileConfig, work: &Work) -> Result<WorkFiles> {
    let located = folder::locate(conn, config, work)?;
    let dir = match (located.state, located.path.as_deref()) {
        (FolderState::Found, Some(path)) => Some(PathBuf::from(path)),
        _ => None,
    };
    let records = asset::for_work(conn, &work.id)?;
    let cover = records
        .iter()
        .rfind(|record| record.kind == asset::COVER)
        .map(|record| record.id.clone());
    let scenes = scenes_of(conn, &work.id)?;

    let mut found: Vec<Found> = Vec::new();
    for record in records {
        let path = PathBuf::from(&record.path);
        let there = path.is_file();
        let relative = dir.as_deref().and_then(|dir| relative_in(&path, dir));
        found.push(Found {
            size: record.size_bytes,
            modified: record.modified_at.clone(),
            there,
            relative,
            record: Some(record),
            path,
        });
    }
    let mut truncated = false;
    if let Some(dir) = dir.as_deref() {
        let named = folder::named_prefix(conn, config, work);
        let (listed, cut) = folder::list(dir, named.as_deref(), &config.files().hidden);
        truncated = cut;
        for FolderFile {
            path,
            relative,
            size,
            modified,
        } in listed
        {
            found.push(Found {
                path: PathBuf::from(path),
                size,
                modified,
                there: true,
                record: None,
                relative: Some(relative),
            });
        }
    }

    // Which names are one file: asked of the disk only where a size is
    // shared, since two names of one file always share it.
    let mut sizes: HashMap<u64, usize> = HashMap::new();
    for one in found.iter().filter(|one| one.there) {
        *sizes.entry(one.size).or_default() += 1;
    }
    let identities: Vec<Option<Identity>> = found
        .iter()
        .map(|one| {
            if one.there && sizes.get(&one.size).copied().unwrap_or(0) > 1 {
                identity(&one.path)
            } else {
                None
            }
        })
        .collect();

    let finished = located.file.path.as_deref().map(PathBuf::from);
    let mut files: Vec<WorkFile> = Vec::new();
    let mut by_identity: HashMap<Identity, usize> = HashMap::new();
    for (one, known) in found.into_iter().zip(identities) {
        let at = known
            .and_then(|known| by_identity.get(&known).copied())
            .or_else(|| {
                if one.there {
                    files
                        .iter()
                        .position(|file| folder::same_place(Path::new(&file.path), &one.path))
                } else {
                    None
                }
            });
        let is_finished = finished
            .as_deref()
            .is_some_and(|finished| folder::same_place(&one.path, finished));
        if let Some(at) = at {
            let file = &mut files[at];
            if !folder::same_place(Path::new(&file.path), &one.path)
                && let Some(relative) = one.relative
                && !file.also.contains(&relative)
                && file.relative.as_ref() != Some(&relative)
            {
                file.also.push(relative);
            }
            if is_finished && !file.roles.contains(&FileRole::Finished) {
                file.roles.push(FileRole::Finished);
            }
            if let Some(record) = one.record {
                for role in roles_of(&record, cover.as_deref()) {
                    if !file.roles.contains(&role) {
                        file.roles.push(role);
                    }
                }
                if file.scene.is_none() {
                    file.scene = scenes.get(&record.id).copied();
                }
            }
            continue;
        }
        let lies = if one.relative.is_some() {
            Lies::Folder
        } else if asset::kept_by_kilna(conn, &one.path.to_string_lossy()) {
            Lies::Media
        } else {
            Lies::Elsewhere
        };
        let mut roles = one
            .record
            .as_ref()
            .map(|record| roles_of(record, cover.as_deref()))
            .unwrap_or_default();
        if is_finished {
            roles.push(FileRole::Finished);
        }
        let name = match (&one.record, lies) {
            (Some(record), Lies::Media) => asset::shown_name(record),
            _ => one
                .path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
        };
        if let Some(known) = known {
            by_identity.insert(known, files.len());
        }
        files.push(WorkFile {
            key: one
                .record
                .as_ref()
                .map_or_else(|| one.path.to_string_lossy().into_owned(), |r| r.id.clone()),
            path: one.path.to_string_lossy().into_owned(),
            name,
            lies,
            relative: one.relative,
            size: one.size,
            modified: one.modified,
            missing: !one.there,
            scene: one
                .record
                .as_ref()
                .and_then(|record| scenes.get(&record.id).copied()),
            asset: one.record,
            roles,
            also: Vec::new(),
        });
    }
    let mut located = located;
    located.files = Vec::new();
    located.truncated = false;
    Ok(WorkFiles {
        folder: located,
        files,
        truncated,
    })
}

/// How many files a work has, wherever they lie - the number beside its
/// Files tab. A work that is not there has none.
pub fn count(conn: &Connection, work_id: &str) -> Result<i64> {
    let Some(work) = crate::work::get(conn, work_id)? else {
        return Ok(0);
    };
    let config = crate::profile::config_for(conn, &work.profile_id)?;
    let listed = of_work(conn, &config, &work)?;
    Ok(i64::try_from(listed.files.len()).unwrap_or(i64::MAX))
}

/// The bytes a file is about to bring into a work, as a duplicate is
/// looked for by: their size and their digest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Content {
    pub size: u64,
    pub sha256: String,
}

impl Content {
    /// What a file on the disk holds; nothing when it is no file, or cannot
    /// be read.
    pub fn of_file(path: &Path) -> Option<Self> {
        let stand = crate::file_index::stand_of(path)?;
        Some(Self {
            size: stand.size,
            sha256: crate::file_index::sha256_of(path)?,
        })
    }

    /// What bytes in hand hold - a picture pasted from the clipboard.
    pub fn of_bytes(bytes: &[u8]) -> Self {
        use sha2::Digest;
        Self {
            size: bytes.len() as u64,
            sha256: sha2::Sha256::digest(bytes)
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect(),
        }
    }
}

/// The file of a work that already holds these bytes (v0.190): under any
/// name, in its folder or recorded against it. A file the work has under
/// one name is not brought in again under another. The digests of the
/// work's files are read only for a file of the same size, and kept
/// (`file_index`), so a folder of forty takes is read once.
pub fn already_in(conn: &Connection, work: &Work, content: &Content) -> Result<Option<WorkFile>> {
    let config = crate::profile::config_for(conn, &work.profile_id)?;
    let listed = of_work(conn, &config, work)?;
    let root = folder::root(conn, &work.profile_id)?.map(PathBuf::from);
    for file in listed.files {
        if file.missing || file.size != content.size {
            continue;
        }
        let digest = crate::file_index::digest(
            conn,
            &work.profile_id,
            root.as_deref(),
            Path::new(&file.path),
        )?;
        if digest.as_deref() == Some(content.sha256.as_str()) {
            return Ok(Some(file));
        }
    }
    Ok(None)
}

/// The roles a record gives its file. The cover is the newest file
/// attached as one - an older one left from before v0.189, when attaching a
/// cover did not set the last one aside, is a file like any other.
fn roles_of(record: &Asset, cover: Option<&str>) -> Vec<FileRole> {
    match record.kind.as_str() {
        asset::COVER if cover == Some(record.id.as_str()) => vec![FileRole::Cover],
        asset::CANDIDATE => vec![FileRole::Candidate],
        crate::scene_frame::FRAME => vec![FileRole::Frame],
        crate::scene_frame::VIDEO => vec![FileRole::Clip],
        _ => Vec::new(),
    }
}

/// The number of the first scene each file of a work is material of.
fn scenes_of(conn: &Connection, work_id: &str) -> Result<HashMap<String, i64>> {
    let rows = conn
        .prepare(
            "SELECT f.asset_id, MIN(s.position) FROM scene_frame f \
               JOIN scene s ON s.id = f.scene_id \
              WHERE s.work_id = ?1 GROUP BY f.asset_id",
        )?
        .query_map(params![work_id], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<HashMap<String, i64>>>()?;
    Ok(rows)
}

/// Where `path` is inside `dir`, `/` between the steps - read step by step
/// as [`folder::lies_under`] reads it, so a drive letter or a step in
/// another case is still inside.
pub(crate) fn relative_in(path: &Path, dir: &Path) -> Option<String> {
    if !folder::lies_under(path, dir) {
        return None;
    }
    let counted = |path: &Path| {
        path.components()
            .filter(|step| !matches!(step, Component::RootDir | Component::CurDir))
            .count()
    };
    let skip = counted(dir);
    let steps: Vec<String> = path
        .components()
        .filter(|step| !matches!(step, Component::RootDir | Component::CurDir))
        .skip(skip)
        .map(|step| step.as_os_str().to_string_lossy().into_owned())
        .collect();
    (!steps.is_empty()).then(|| steps.join("/"))
}

/// The files of a work's folder a missing file may be now (v0.189): those
/// called what it was called, a ` (2)` a copy was given or taken away -
/// `take.wav` for `take (2).wav` and the other way round - with the same
/// ending. The nearest first: the same name, then the same folder. The
/// size of the missing file is not known - kilna reads a file's size off
/// the disk, never stores it, and the disk no longer has it - so it is
/// shown beside each, not compared.
pub fn found_again(
    conn: &Connection,
    config: &ProfileConfig,
    work: &Work,
    asset_id: &str,
) -> Result<Vec<FolderFile>> {
    let record = asset::get(conn, asset_id)?.ok_or_else(|| Error::not_found("asset", asset_id))?;
    if record.work_id.as_deref() != Some(work.id.as_str()) {
        return Err(Error::not_found("asset", asset_id));
    }
    let located = folder::locate(conn, config, work)?;
    let (FolderState::Found, Some(dir)) = (located.state, located.path.as_deref()) else {
        return Ok(Vec::new());
    };
    let lost = Path::new(&record.path);
    let Some(lost_name) = lost
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
    else {
        return Ok(Vec::new());
    };
    let (lost_base, lost_ending) = base_of(&lost_name);
    let lost_parent = lost.parent().map(Path::to_path_buf);
    let named = folder::named_prefix(conn, config, work);
    let (listed, _) = folder::list(Path::new(dir), named.as_deref(), &config.files().hidden);
    let mut matching: Vec<(u8, FolderFile)> = listed
        .into_iter()
        .filter_map(|file| {
            let name = Path::new(&file.path)
                .file_name()?
                .to_string_lossy()
                .into_owned();
            let (base, ending) = base_of(&name);
            (base == lost_base && ending == lost_ending).then(|| {
                let same_name = name.to_lowercase() == lost_name.to_lowercase();
                let same_folder = lost_parent.as_deref().is_some_and(|parent| {
                    Path::new(&file.path)
                        .parent()
                        .is_some_and(|here| folder::same_place(here, parent))
                });
                let rank = match (same_name, same_folder) {
                    (true, _) => 0,
                    (false, true) => 1,
                    (false, false) => 2,
                };
                (rank, file)
            })
        })
        .collect();
    matching.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.relative.cmp(&b.1.relative)));
    Ok(matching.into_iter().map(|(_, file)| file).collect())
}

/// A name without the ` (2)` a copy is given, and its ending, both read
/// without case: `Take (2).WAV` is `take` and `wav`.
fn base_of(name: &str) -> (String, String) {
    let (stem, ending) = match name.rsplit_once('.') {
        Some((stem, ending)) if !stem.is_empty() => (stem, ending),
        _ => (name, ""),
    };
    let stem = stem.trim_end();
    let stem = match stem.rsplit_once(" (") {
        Some((before, number))
            if number.ends_with(')')
                && number.len() > 1
                && number[..number.len() - 1]
                    .chars()
                    .all(|c| c.is_ascii_digit()) =>
        {
            before.trim_end()
        }
        _ => stem,
    };
    (stem.to_lowercase(), ending.to_lowercase())
}

#[cfg(test)]
mod tests;
