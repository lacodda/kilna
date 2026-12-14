//! The files of a work's folder named again by the space's template
//! (v0.191): what each would be called, shown before anything is renamed,
//! and renamed as shown.
//!
//! A file named by the template already - under any number - keeps its
//! name, and the numbers it holds are not given again. The file the work
//! is finished as keeps the name its kind's rule found it by. A folder many
//! works share names a work's files after the work, not by the template,
//! and is left alone.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use super::{Filling, Role, fill, fits, numbers, strip_tails};
use crate::error::{Error, Result};
use crate::media_kind::{MediaKind, by_name};
use crate::work::Work;
use crate::work_files::{FileRole, Lies, WorkFile};

/// One file and the name the template gives it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct Renaming {
    pub from: String,
    pub to: String,
    /// Where each lies inside the work's folder, `/` between the steps.
    pub from_relative: String,
    pub to_relative: String,
}

/// The files of a work's folder that the template names otherwise than
/// they are named, each with the name it would take; empty when every one
/// is named by it already. Refused, rather than empty, when there is no
/// template to name by (`naming.noTemplate`) or the folder is shared by
/// several works, whose files are named after the work that has each
/// (`naming.sharedFolder`): "nothing to rename" would not be true.
pub fn for_work(conn: &Connection, work: &Work) -> Result<Vec<Renaming>> {
    let config = crate::profile::config_for(conn, &work.profile_id)?;
    let naming = config.files().naming;
    let language = super::language_of(&naming);
    if !naming.by_template || naming.template.trim().is_empty() {
        return Err(Error::refused("naming.noTemplate"));
    }
    if crate::folder::named_prefix(conn, &config, work).is_some() {
        return Err(Error::refused("naming.sharedFolder"));
    }
    let listed = crate::work_files::of_work(conn, &config, work)?;
    let Some(dir) = listed.folder.path.as_deref().map(PathBuf::from) else {
        return Ok(Vec::new());
    };

    // The files to name, by the folder they lie in.
    let mut by_folder: BTreeMap<PathBuf, Vec<(WorkFile, Filling)>> = BTreeMap::new();
    for file in listed.files {
        if file.missing
            || file.lies != Lies::Folder
            || file.relative.is_none()
            || file.roles.contains(&FileRole::Finished)
        {
            continue;
        }
        let path = PathBuf::from(&file.path);
        let Some(parent) = path.parent().map(Path::to_path_buf) else {
            continue;
        };
        // The name it came with, when a record remembers one.
        let came_as = file
            .asset
            .as_ref()
            .and_then(|record| record.original_name.clone())
            .unwrap_or_else(|| file.name.clone());
        let stem = stem_of(&came_as);
        let original = if naming.strip_tails {
            strip_tails(&stem)
        } else {
            stem
        };
        let filling = Filling::of(&config, work, role_of(&file), &original);
        by_folder.entry(parent).or_default().push((file, filling));
    }

    let mut plan = Vec::new();
    for (parent, mut files) in by_folder {
        files.sort_by(|a, b| a.0.path.cmp(&b.0.path));
        // What the folder holds keeps its name until it is renamed: a new
        // name is never one a file has now.
        let mut taken: HashSet<String> = std::fs::read_dir(&parent)
            .map(|entries| {
                entries
                    .flatten()
                    .map(|entry| entry.file_name().to_string_lossy().to_lowercase())
                    .collect()
            })
            .unwrap_or_default();
        let mut waiting = Vec::new();
        for (file, filling) in files {
            if fits(&naming.template, &filling, &language, &stem_of(&file.name)) {
                continue;
            }
            waiting.push((file, filling));
        }
        for (file, filling) in waiting {
            let extension = extension_of(&file.name);
            let free = |stem: &str, taken: &HashSet<String>| {
                let name = with_extension(stem, &extension);
                (!taken.contains(&name.to_lowercase())).then_some(name)
            };
            let name = if numbers(&naming.template) {
                (1..10_000)
                    .find_map(|n| free(&fill(&naming.template, &filling, &language, n), &taken))
            } else {
                let stem = fill(&naming.template, &filling, &language, 1);
                free(&stem, &taken)
                    .or_else(|| (2..10_000).find_map(|n| free(&format!("{stem} ({n})"), &taken)))
            };
            let Some(name) = name else {
                continue;
            };
            taken.insert(name.to_lowercase());
            let to = parent.join(&name);
            plan.push(Renaming {
                from_relative: file.relative.clone().unwrap_or_default(),
                to_relative: crate::work_files::relative_in(&to, &dir).unwrap_or(name),
                from: file.path,
                to: to.to_string_lossy().into_owned(),
            });
        }
    }
    Ok(plan)
}

/// What a file is to its work, as its name says it: the role a record
/// gives it, or what it is.
fn role_of(file: &WorkFile) -> Role {
    if file.roles.contains(&FileRole::Cover) {
        return Role::Cover;
    }
    if file.roles.contains(&FileRole::Candidate) {
        return Role::Candidate;
    }
    if file.roles.contains(&FileRole::Frame) {
        return Role::Still;
    }
    if file.roles.contains(&FileRole::Clip) {
        return Role::Clip;
    }
    match by_name(&file.name) {
        MediaKind::Audio => Role::Audio,
        MediaKind::Video => Role::Video,
        MediaKind::Image => Role::Picture,
        MediaKind::Other => Role::File,
    }
}

fn stem_of(name: &str) -> String {
    Path::new(name)
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn extension_of(name: &str) -> String {
    Path::new(name)
        .extension()
        .map(|extension| extension.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn with_extension(stem: &str, extension: &str) -> String {
    if extension.is_empty() {
        stem.to_owned()
    } else {
        format!("{stem}.{extension}")
    }
}
