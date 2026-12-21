//! Moving a space's media folder to another place (v0.192): the works'
//! folders go with it, each to where the space's templates put it under the
//! new one - templates the person may change in the same step, so that a
//! layout and its place change together.
//!
//! A plan first, as every move of the person's files is: [`plan`] reads the
//! disk and writes nothing; [`ready`] takes back what the person saw, plans
//! again, and refuses when the two differ or anything is held. Then one
//! gesture: the rows that name files under a moving folder follow it, the
//! root and the templates change, and the folders move - all of them or
//! none ([`super::shift`]). One undo puts everything back.
//!
//! What a work's folder holds moves. What lies under the old media folder
//! in no work's folder - a shared library, a script, a folder of another
//! tool - stays where it is unless the person asks for the rest too
//! (v0.264): the plan says how much of it there is, and the media folder is
//! the person's before it is kilna's. Taken along, each of it keeps its
//! place under the new folder, the rows naming files in it follow, and the
//! old folder, left empty, goes.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use super::shift::{self, Shift};
use super::{folder_path, lies_under, one_folder, same_place};
use crate::error::{Error, Result};
use crate::profile::config::ProfileConfig;
use crate::work::WorkFilter;

/// The files a walk counts before it says there are more: a media folder
/// holds tens of thousands.
const MOST_FILES: u64 = 400_000;
/// The names of what stays behind that a plan lists.
const MOST_NAMES: usize = 8;

/// What the person asks: where the media folder goes, and the template of
/// each kind whose folders it names differently there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct MediaMoveRequest {
    pub to_root: String,
    /// Only the kinds whose template changes; the rest keep theirs.
    #[serde(default)]
    pub templates: Vec<KindFolder>,
    /// What lies in no work's folder goes too, each where it is under the
    /// old folder (v0.264).
    #[serde(default)]
    pub rest: bool,
}

/// A kind of work and the template that names its folders.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct KindFolder {
    pub kind: String,
    pub folder: String,
}

/// A kind whose template the move changes, as it was and as it will be.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct TemplateEdit {
    pub kind: String,
    pub before: Option<String>,
    pub after: String,
}

/// A folder that moves: where it is, where it goes, the works it is the
/// folder of, and how much it holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct MediaShift {
    pub from: String,
    pub to: String,
    pub works: Vec<String>,
    #[ts(type = "number")]
    pub files: u64,
    #[ts(type = "number")]
    pub bytes: u64,
}

/// Why a folder cannot move as asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
pub enum HeldReason {
    /// Something is already there.
    Taken,
    /// Its works would go to different places: one folder cannot.
    Split,
    /// Another folder goes to the same place.
    Merged,
    /// It would go inside itself.
    Inside,
    /// A folder moved after it would carry it on somewhere else.
    Crossed,
    /// The new template names no folder for one of its works: a value it
    /// reads is not filled.
    Unfilled,
}

/// A folder that cannot move as asked, and why. A move with any held is
/// refused: a work whose folder stayed behind would find none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct MediaHeld {
    pub from: String,
    pub to: Option<String>,
    pub works: Vec<String>,
    pub reason: HeldReason,
}

/// What lies under the old media folder in no work's folder: it stays,
/// unless the move takes it along.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct LeftBehind {
    #[ts(type = "number")]
    pub files: u64,
    #[ts(type = "number")]
    pub bytes: u64,
    /// The first of what holds them, by name at the top of the old folder.
    pub names: Vec<String>,
    /// More names than are listed, or more files than were counted.
    pub more: bool,
}

/// What a move of the media folder would do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct MediaMovePlan {
    pub from_root: String,
    pub to_root: String,
    pub moves: Vec<MediaShift>,
    /// What lies in no work's folder, when the move takes it along: each
    /// file or folder of it to the same place under the new one.
    pub rest: Vec<MediaShift>,
    pub held: Vec<MediaHeld>,
    pub templates: Vec<TemplateEdit>,
    pub left: LeftBehind,
    /// Both places on one volume: every folder is renamed, at once.
    /// Otherwise each is copied and checked first.
    pub same_volume: bool,
    #[ts(type = "number")]
    pub files: u64,
    #[ts(type = "number")]
    pub bytes: u64,
}

/// What a move did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct MediaMoved {
    pub root: String,
    pub folders: usize,
    #[ts(type = "number")]
    pub files: u64,
}

/// One planned move: as shown, and where the folder will be when its turn
/// comes - inside a folder moved before it, it has been carried along.
struct Step {
    shown: MediaShift,
    at: PathBuf,
    to: PathBuf,
}

struct Planned {
    plan: MediaMovePlan,
    /// The works' folders, then what lies in none of them.
    steps: Vec<Step>,
    before: ProfileConfig,
    after: ProfileConfig,
}

/// What moving the media folder as asked would do. Reads the disk, writes
/// nothing.
pub fn plan(
    conn: &Connection,
    profile_id: &str,
    request: &MediaMoveRequest,
) -> Result<MediaMovePlan> {
    Ok(planned(conn, profile_id, request)?.plan)
}

fn planned(conn: &Connection, profile_id: &str, request: &MediaMoveRequest) -> Result<Planned> {
    let from_root =
        super::root(conn, profile_id)?.ok_or_else(|| Error::refused("folder.noRoot"))?;
    let from_root = PathBuf::from(from_root);
    if !from_root.is_dir() {
        return Err(Error::refused("folder.rootMissing")
            .param("path", from_root.to_string_lossy().into_owned()));
    }
    let to_text = request.to_root.trim();
    let to_root = PathBuf::from(to_text);
    if !to_root.is_absolute() {
        return Err(Error::refused("folder.rootNotAbsolute").param("path", to_text));
    }
    if to_root.exists() && !to_root.is_dir() {
        return Err(Error::refused("folder.rootMissing").param("path", to_text));
    }

    let before = crate::profile::config_for(conn, profile_id)?;
    let mut after = before.clone();
    let mut templates = Vec::new();
    for one in &request.templates {
        let folder = one.folder.trim();
        if let Some(problem) = super::problem(folder) {
            return Err(Error::refused("folder.badTemplate")
                .param("template", folder)
                .param("problem", problem));
        }
        let kind = after
            .work_kinds
            .iter_mut()
            .find(|kind| kind.key == one.kind)
            .ok_or_else(|| Error::not_found("kind", &one.kind))?;
        if kind.folder.as_deref() != Some(folder) {
            templates.push(TemplateEdit {
                kind: kind.key.clone(),
                before: kind.folder.clone(),
                after: folder.to_owned(),
            });
            kind.folder = Some(folder.to_owned());
        }
    }

    // Each work's folder as it is and as it will be; a folder several works
    // share is one folder, and moves once.
    let mut folders: BTreeMap<PathBuf, (BTreeSet<Option<PathBuf>>, Vec<String>)> = BTreeMap::new();
    for work in crate::work::list(conn, profile_id, &WorkFilter::default())? {
        let origin = crate::publication::origin(conn, &before, &work.id)?;
        let origin = origin.as_ref().unwrap_or(&work);
        let Some(from) = folder_path(conn, &before, &from_root, &work, origin) else {
            continue;
        };
        if !from.is_dir() {
            continue;
        }
        let to = folder_path(conn, &after, &to_root, &work, origin);
        let entry = folders.entry(from).or_default();
        entry.0.insert(to);
        entry.1.push(work.title.clone());
    }

    let works_folders: Vec<PathBuf> = folders.keys().cloned().collect();

    // Outer folders first: one inside a folder that moves is carried along,
    // and moves again only when that does not leave it where it goes.
    let mut ordered: Vec<_> = folders.into_iter().collect();
    ordered.sort_by_key(|(from, _)| from.components().count());
    let mut steps: Vec<Step> = Vec::new();
    let mut held = Vec::new();
    for (from, (tos, works)) in ordered {
        let hold = |to: Option<&PathBuf>, reason| MediaHeld {
            from: from.to_string_lossy().into_owned(),
            to: to.map(|to| to.to_string_lossy().into_owned()),
            works: works.clone(),
            reason,
        };
        if tos.contains(&None) {
            held.push(hold(None, HeldReason::Unfilled));
            continue;
        }
        let tos: Vec<PathBuf> = tos.into_iter().flatten().collect();
        if tos.len() > 1 {
            held.push(hold(None, HeldReason::Split));
            continue;
        }
        let to = tos.into_iter().next().unwrap_or_default();
        let at = carried(&steps, &from);
        if same_place(&at, &to) {
            continue;
        }
        if lies_under(&to, &at) {
            held.push(hold(Some(&to), HeldReason::Inside));
            continue;
        }
        if steps.iter().any(|step| same_place(&step.to, &to)) {
            held.push(hold(Some(&to), HeldReason::Merged));
            continue;
        }
        if to.exists() && !one_folder(&at, &to) && !is_empty_dir(&to) {
            held.push(hold(Some(&to), HeldReason::Taken));
            continue;
        }
        steps.push(Step {
            shown: MediaShift {
                from: from.to_string_lossy().into_owned(),
                to: to.to_string_lossy().into_owned(),
                works,
                files: 0,
                bytes: 0,
            },
            at,
            to,
        });
    }
    // A folder put where a later one moves from would be carried on.
    let mut crossed = Vec::new();
    for (index, step) in steps.iter().enumerate() {
        if steps[index + 1..]
            .iter()
            .any(|later| lies_under(&step.to, &later.at) || same_place(&step.to, &later.at))
        {
            crossed.push(index);
        }
    }
    for index in crossed.into_iter().rev() {
        let step = steps.remove(index);
        held.push(MediaHeld {
            from: step.shown.from,
            to: Some(step.shown.to),
            works: step.shown.works,
            reason: HeldReason::Crossed,
        });
    }

    // What lies in no work's folder, after them, when it goes too: each
    // to its place under the new folder, where nothing stands and no
    // work's folder comes or leaves.
    let mut rest = Vec::new();
    if request.rest {
        for (from, to) in outside(&from_root, &to_root, &works_folders) {
            let reason = if steps
                .iter()
                .any(|step| same_place(&to, &step.at) || lies_under(&to, &step.at))
            {
                Some(HeldReason::Crossed)
            } else if steps.iter().any(|step| {
                same_place(&to, &step.to) || lies_under(&to, &step.to) || lies_under(&step.to, &to)
            }) {
                Some(HeldReason::Merged)
            } else if to.exists() && !one_folder(&from, &to) && !is_empty_dir(&to) {
                Some(HeldReason::Taken)
            } else {
                None
            };
            let (from_text, to_text) = (
                from.to_string_lossy().into_owned(),
                to.to_string_lossy().into_owned(),
            );
            if let Some(reason) = reason {
                held.push(MediaHeld {
                    from: from_text,
                    to: Some(to_text),
                    works: Vec::new(),
                    reason,
                });
                continue;
            }
            rest.push(Step {
                shown: MediaShift {
                    from: from_text,
                    to: to_text,
                    works: Vec::new(),
                    files: 0,
                    bytes: 0,
                },
                at: from,
                to,
            });
        }
    }

    // How much each holds, not counting a folder inside it that moves on
    // its own; and what lies under the old folder in no work's.
    let froms: Vec<PathBuf> = steps
        .iter()
        .map(|step| PathBuf::from(&step.shown.from))
        .collect();
    let mut budget = MOST_FILES;
    let (mut files, mut bytes) = (0, 0);
    for step in steps.iter_mut().chain(rest.iter_mut()) {
        let own = PathBuf::from(&step.shown.from);
        let others: Vec<&Path> = froms
            .iter()
            .filter(|other| lies_under(other, &own))
            .map(PathBuf::as_path)
            .collect();
        let (count, size) = if own.is_dir() {
            measure(&own, &others, &mut budget)
        } else {
            budget = budget.saturating_sub(1);
            (
                1,
                std::fs::metadata(&own)
                    .map(|facts| facts.len())
                    .unwrap_or(0),
            )
        };
        step.shown.files = count;
        step.shown.bytes = size;
        files += count;
        bytes += size;
    }
    // The new place inside the old one is no part of what lies there.
    let mut skip = froms.clone();
    skip.push(to_root.clone());
    let left = left_behind(&from_root, &skip, &mut budget);

    let same_volume = match (volume(&from_root), volume(&to_root)) {
        (Some(a), Some(b)) => a == b,
        _ => false,
    };
    Ok(Planned {
        plan: MediaMovePlan {
            from_root: from_root.to_string_lossy().into_owned(),
            to_root: to_root.to_string_lossy().into_owned(),
            moves: steps.iter().map(|step| step.shown.clone()).collect(),
            rest: rest.iter().map(|step| step.shown.clone()).collect(),
            held,
            templates,
            left,
            same_volume,
            files,
            bytes,
        },
        steps: steps.into_iter().chain(rest).collect(),
        before,
        after,
    })
}

/// What lies under `root` in no work's folder, each with its place under
/// `to_root`: a file or a folder whole where it holds no work's folder, and
/// what one holds beside them where it does. The new place, when it lies in
/// the old, is no part of it.
fn outside(root: &Path, to_root: &Path, works: &[PathBuf]) -> Vec<(PathBuf, PathBuf)> {
    let mut found = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(here) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&here) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if same_place(&path, to_root) || works.iter().any(|work| same_place(&path, work)) {
                continue;
            }
            let holds =
                lies_under(to_root, &path) || works.iter().any(|work| lies_under(work, &path));
            if holds {
                if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                    stack.push(path);
                }
                continue;
            }
            if let Ok(below) = path.strip_prefix(root) {
                let to = to_root.join(below);
                found.push((path, to));
            }
        }
    }
    found.sort();
    found
}

/// Where `path` will be once the steps before it have been carried out.
fn carried(steps: &[Step], path: &Path) -> PathBuf {
    let mut path = path.to_path_buf();
    for step in steps {
        if let Ok(rest) = path.strip_prefix(&step.at) {
            path = step.to.join(rest);
        }
    }
    path
}

fn is_empty_dir(path: &Path) -> bool {
    std::fs::read_dir(path).is_ok_and(|mut entries| entries.next().is_none())
}

/// The files under `dir` and their size, leaving out what lies in `skip`.
fn measure(dir: &Path, skip: &[&Path], budget: &mut u64) -> (u64, u64) {
    let (mut files, mut bytes) = (0, 0);
    let mut stack = vec![dir.to_path_buf()];
    while let Some(here) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&here) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                if !skip.iter().any(|skipped| same_place(&path, skipped)) {
                    stack.push(path);
                }
            } else if *budget > 0 {
                *budget -= 1;
                files += 1;
                bytes += entry.metadata().map(|facts| facts.len()).unwrap_or(0);
            }
        }
    }
    (files, bytes)
}

/// What the old media folder holds outside every folder that moves.
fn left_behind(root: &Path, moving: &[PathBuf], budget: &mut u64) -> LeftBehind {
    let skip: Vec<&Path> = moving.iter().map(PathBuf::as_path).collect();
    let mut left = LeftBehind::default();
    let Ok(entries) = std::fs::read_dir(root) else {
        return left;
    };
    let mut names = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if skip.iter().any(|moving| same_place(&path, moving)) {
            continue;
        }
        let (files, bytes) = if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            measure(&path, &skip, budget)
        } else {
            *budget = budget.saturating_sub(1);
            (1, entry.metadata().map(|facts| facts.len()).unwrap_or(0))
        };
        if files > 0 {
            names.push(entry.file_name().to_string_lossy().into_owned());
        }
        left.files += files;
        left.bytes += bytes;
    }
    names.sort_by_key(|name| name.to_lowercase());
    left.more = names.len() > MOST_NAMES || *budget == 0;
    names.truncate(MOST_NAMES);
    left.names = names;
    left
}

/// The volume a place is on, or would be on: the nearest folder of it that
/// is there.
fn volume(path: &Path) -> Option<u64> {
    let mut here = Some(path);
    while let Some(dir) = here {
        if dir.exists() {
            return crate::file_index::volume(dir);
        }
        here = dir.parent();
    }
    None
}

/// A move the person saw planned, checked against the disk as it is now:
/// what [`crate::actions::media_folder::move_media_folder`] carries out.
pub(crate) struct Ready {
    pub plan: MediaMovePlan,
    pub shifts: Vec<Shift>,
    /// The whole folder goes: what is left of it, empty, goes too.
    pub whole: bool,
    pub before: ProfileConfig,
    pub after: ProfileConfig,
}

/// Plan again, and hold it to what the person saw - `seen`, the moves the
/// plan showed: refused when anything is held, or when the disk has changed
/// since and the plan reads otherwise.
pub(crate) fn ready(
    conn: &Connection,
    profile_id: &str,
    request: &MediaMoveRequest,
    seen: &[MediaShift],
) -> Result<Ready> {
    let Planned {
        plan,
        steps,
        before,
        after,
    } = planned(conn, profile_id, request)?;
    if !plan.held.is_empty() {
        return Err(Error::refused("media.held"));
    }
    let pairs = |moves: &[MediaShift]| -> Vec<(String, String)> {
        moves
            .iter()
            .map(|one| (one.from.clone(), one.to.clone()))
            .collect()
    };
    let shown: Vec<MediaShift> = plan.moves.iter().chain(&plan.rest).cloned().collect();
    if pairs(&shown) != pairs(seen) {
        return Err(Error::refused("media.planChanged"));
    }
    let shifts = steps
        .iter()
        .map(|step| Shift::new(step.at.clone(), step.to.clone()))
        .collect();
    Ok(Ready {
        plan,
        shifts,
        whole: request.rest,
        before,
        after,
    })
}

/// The move itself, inside its gesture: the rows follow the folders, the
/// root and the templates change, and the disk last - refused, it is as it
/// was, and the gesture takes the rows back with it.
pub(crate) fn carry_out(
    conn: &Connection,
    profile_id: &str,
    ready: &Ready,
    at: &str,
) -> Result<MediaMoved> {
    let roots = (
        Path::new(&ready.plan.from_root),
        Path::new(&ready.plan.to_root),
    );
    for one in &ready.shifts {
        crate::asset::repoint(conn, &one.from, &one.to)?;
        // What the cloud holds follows a folder whose steps the new layout
        // changes (v0.257); under the same steps, it stays as it is.
        crate::cloud::follow::shifted(conn, profile_id, roots, &one.from, &one.to, at)?;
    }
    super::set_root(conn, profile_id, Some(&ready.plan.to_root), at)?;
    if !ready.plan.templates.is_empty() {
        crate::profile::update_config_at(conn, profile_id, &ready.after, at)?;
    }
    shift::all_or_none(&ready.shifts).map_err(shift::Failed::refusal)?;
    Ok(MediaMoved {
        root: ready.plan.to_root.clone(),
        folders: ready.shifts.len(),
        files: ready.plan.files,
    })
}

/// What the folders left behind them empty goes: under the old folder, and
/// under the new for one carried along and moved on - and the old folder
/// itself, left empty by a move that took the whole of it. An undo makes
/// it again.
pub(crate) fn tidy(ready: &Ready) {
    let from_root = PathBuf::from(&ready.plan.from_root);
    let to_root = PathBuf::from(&ready.plan.to_root);
    for one in &ready.shifts {
        super::leave_no_empty_parents(&one.from, &from_root);
        super::leave_no_empty_parents(&one.from, &to_root);
    }
    if ready.whole && is_empty_dir(&from_root) {
        let _ = std::fs::remove_dir(&from_root);
    }
}

/// The moves as the log keeps them, from and to.
pub(crate) fn paths(shifts: &[Shift]) -> Vec<(String, String)> {
    shifts
        .iter()
        .map(|one| {
            (
                one.from.to_string_lossy().into_owned(),
                one.to.to_string_lossy().into_owned(),
            )
        })
        .collect()
}

/// Put a move of the media folder back: the undo of
/// [`crate::actions::media_folder::move_media_folder`]. The folders
/// go back where they were, last first, the rows with them, and the old
/// root and templates are the space's again. Refused, with nothing moved,
/// when a folder is not where the move put it or its old place is taken.
pub fn back(
    conn: &Connection,
    profile_id: &str,
    roots: (&str, &str),
    before: Option<&ProfileConfig>,
    at: &str,
    moved: &[(String, String)],
) -> Result<()> {
    let (root_before, root_after) = roots;
    for (from, to) in moved {
        if !Path::new(to).exists() {
            return Err(Error::refused("undo.fileMoved").param("path", to.clone()));
        }
        if Path::new(from).exists() && !is_empty_dir(Path::new(from)) {
            return Err(Error::refused("undo.fileMoved").param("path", from.clone()));
        }
    }
    let shifts: Vec<Shift> = moved
        .iter()
        .rev()
        .map(|(from, to)| Shift::new(to, from))
        .collect();
    for one in &shifts {
        crate::asset::repoint(conn, &one.from, &one.to)?;
        crate::cloud::follow::shifted(
            conn,
            profile_id,
            (Path::new(root_after), Path::new(root_before)),
            &one.from,
            &one.to,
            at,
        )?;
    }
    if !Path::new(root_before).is_dir() {
        std::fs::create_dir_all(root_before).map_err(|cause| {
            Error::refused("folder.createFailed")
                .param("path", root_before)
                .param("cause", cause.to_string())
        })?;
    }
    super::set_root(conn, profile_id, Some(root_before), at)?;
    if let Some(before) = before {
        crate::profile::update_config_at(conn, profile_id, before, at)?;
    }
    shift::all_or_none(&shifts).map_err(shift::Failed::refusal)?;
    for one in &shifts {
        super::leave_no_empty_parents(&one.from, Path::new(root_after));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
