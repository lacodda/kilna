//! Gestures on a work's files where they lie on disk (v0.189).

use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use super::gesture;
use crate::asset;
use crate::error::{Error, Result};
use crate::folder::{self, FolderState};

/// What a record called its file before a rename: its id, the name it was
/// known by, and its label.
pub type Names = Vec<(String, Option<String>, Option<String>)>;

/// Give a file of a work another name, in the folder it lies in (FR-14,
/// v0.189), and answer with where it is now.
///
/// One rename for every file the Files tab lists outside the space's own
/// `media/` - recorded or not, in the work's folder or named where it lay
/// elsewhere. Until v0.189 a recorded file was only given a label, while
/// the folder's file beside it was renamed on disk: two renames for files
/// drawn alike. A file kilna keeps in `media/` is named by its label still;
/// its name on disk is the workspace's, not the person's.
///
/// Every row that names the file follows it, the trash's included, and a
/// row of this work is known by the new name from then on, its label let go
/// of. What the rows were called travels as `names`, and the two paths as
/// `from` and `to`, so an undo puts the name and the rows back. Rows and the
/// trash first, the disk last: a rename the system refuses takes the rows'
/// change back with it.
///
/// When the file is the one the work was said to be finished as, the choice
/// follows the name: an edit of the work, in the same unit as the rename, so
/// they are one gesture and one undo takes both back (v0.114). The edit is
/// written first, the rename last - the disk is the one write a rollback
/// cannot take back.
pub fn rename(conn: &Connection, work_id: &str, path: &str, name: &str) -> Result<String> {
    let work = crate::work::get(conn, work_id)?.ok_or_else(|| Error::not_found("work", work_id))?;
    let config = crate::profile::config_for(conn, &work.profile_id)?;
    let located = folder::locate(conn, &config, &work)?;
    let dir = match (located.state, located.path.as_deref()) {
        (FolderState::Found, Some(dir)) => Some(PathBuf::from(dir)),
        _ => None,
    };
    let from = PathBuf::from(path);
    let cloud = Followed::of(conn, &work.profile_id)?;

    crate::db::unit::named(conn, "file.rename", |conn| {
        follow_the_finished_file(conn, &work, dir.as_deref(), &from, name)?;
        rename_in_one(conn, work_id, dir.as_deref(), &cloud, &from, path, name)
    })
}

/// What the cloud of a work's space keeps of the files a gesture moves on
/// the disk (v0.257, ADR 0152): the media folder its places are read
/// under. Before the move, a file the cloud is carrying right now, or
/// another file the cloud holds where one goes, refuses it; inside the
/// gesture, the records follow the files and the moves in the cloud are
/// asked for - rolled back with the rest when the disk refuses.
pub(crate) struct Followed {
    profile_id: String,
    root: Option<PathBuf>,
}

impl Followed {
    pub(crate) fn of(conn: &Connection, profile_id: &str) -> Result<Self> {
        Ok(Self {
            profile_id: profile_id.to_owned(),
            root: folder::root(conn, profile_id)?.map(PathBuf::from),
        })
    }

    /// Why `from` may not move to `to`, for the cloud's sake.
    fn hindrance(&self, conn: &Connection, from: &Path, to: &Path) -> Result<()> {
        if let Some(root) = self.root.as_deref()
            && let Some(refused) =
                crate::cloud::follow::hindrance(conn, &self.profile_id, root, from, to)?
        {
            return Err(refused);
        }
        Ok(())
    }

    /// The cloud follows each file of `moves`, from and to.
    fn follow(&self, conn: &Connection, moves: &[(&str, &str)]) -> Result<()> {
        let Some(root) = self.root.as_deref() else {
            return Ok(());
        };
        let at = crate::time::now();
        for (from, to) in moves {
            crate::cloud::follow::moved(
                conn,
                &self.profile_id,
                root,
                Path::new(from),
                Path::new(to),
                &at,
            )?;
        }
        Ok(())
    }
}

/// The work's finished file, when it is the file being renamed, chosen
/// under the name it is about to have.
fn follow_the_finished_file(
    conn: &Connection,
    work: &crate::work::Work,
    dir: Option<&Path>,
    from: &Path,
    name: &str,
) -> Result<()> {
    let Some(dir) = dir else {
        return Ok(());
    };
    if !from.is_file() {
        return Ok(());
    }
    let to = folder::renamed(from, name)?;
    if let (Some(chosen), Some(before), Some(after)) = (
        work.file.as_deref(),
        crate::work_files::relative_in(from, dir),
        crate::work_files::relative_in(&to, dir),
    ) && chosen == before
        && before != after
    {
        super::work::update(
            conn,
            &work.id,
            crate::work::WorkPatch {
                file: Some(Some(after)),
                ..Default::default()
            },
        )?;
    }
    Ok(())
}

/// The rename itself, as its own operation: the rows, the trash, the disk.
fn rename_in_one(
    conn: &Connection,
    work_id: &str,
    dir: Option<&Path>,
    cloud: &Followed,
    from: &Path,
    path: &str,
    name: &str,
) -> Result<String> {
    gesture(conn, "file.rename", |act| {
        if !from.is_file() {
            return Err(Error::refused("folder.fileMissing").param("path", path));
        }
        let records: Vec<asset::Asset> = asset::for_work(act, work_id)?
            .into_iter()
            .filter(|record| folder::same_place(Path::new(&record.path), from))
            .collect();
        let in_folder = dir.is_some_and(|dir| folder::lies_under(from, dir));
        if !in_folder && records.is_empty() {
            return Err(Error::refused("folder.fileOutside").param("path", path));
        }
        if asset::kept_by_kilna(act, path) {
            return Err(Error::refused("file.keptInSpace"));
        }
        let to = folder::renamed(from, name)?;
        let to_text = to.to_string_lossy().into_owned();
        if to == from {
            act.unchanged();
            return Ok(to_text);
        }
        cloud.hindrance(act, from, &to)?;
        let new_name = to
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        act.param("workId", work_id);
        act.param("from", path);
        act.param("to", to_text.clone());
        act.param(
            "title",
            from.file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
        );
        act.param("name", new_name.clone());
        let names: Names = records
            .iter()
            .map(|record| {
                (
                    record.id.clone(),
                    record.original_name.clone(),
                    record.label.clone(),
                )
            })
            .collect();
        act.json("names", &names)?;
        asset::repoint_file(act, from, &to)?;
        for (id, _, _) in &names {
            asset::set_names(act, id, Some(&new_name), None)?;
        }
        cloud.follow(act, &[(path, to_text.as_str())])?;
        folder::rename_on_disk(from, &to)?;
        Ok(to_text)
    })
}

/// A file named again by the template, and the rows that followed it: what
/// an undo of [`rename_by_template`] reads.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Renamed {
    pub from: String,
    pub to: String,
    pub repointed: asset::Repointed,
}

/// Name the files of a work's folder by the space's template (v0.191), as
/// [`crate::naming::plan::for_work`] showed them, and answer with how many
/// were renamed.
///
/// Every file of the plan is checked before one is touched: it is there, it
/// stays in its folder inside the work's, its new name is a name and no
/// file has it. One gesture and one undo for all of them. The rows first
/// and the disk last, as [`rename`] does; a rename the system refuses puts
/// the names before it back, and takes the rows' change back with it.
pub fn rename_by_template(
    conn: &Connection,
    work_id: &str,
    plan: &[crate::naming::plan::Renaming],
) -> Result<usize> {
    let (title, cloud) = checked_plan(conn, work_id, plan)?;
    if plan.is_empty() {
        return Ok(0);
    }
    gesture(conn, "file.renameAll", |act| {
        renamed_as_planned(act, work_id, title, &cloud, plan)
    })
}

/// Name files chosen together in the Files tab (v0.263, wish 10057), each
/// in the folder it lies in, as the dialog showed them: checked as
/// [`rename_by_template`] checks its plan, and undone the same way, but
/// a gesture of its own - the history says what was done, and naming by the
/// template it was not.
pub fn rename_chosen(
    conn: &Connection,
    work_id: &str,
    plan: &[crate::naming::plan::Renaming],
) -> Result<usize> {
    let (title, cloud) = checked_plan(conn, work_id, plan)?;
    if plan.is_empty() {
        return Ok(0);
    }
    gesture(conn, "file.renameChosen", |act| {
        renamed_as_planned(act, work_id, title, &cloud, plan)
    })
}

/// Every file of a rename plan checked before one is touched, as
/// [`rename_by_template`] says; answers with the work's title, which the
/// gesture names, and what the space's cloud follows.
fn checked_plan(
    conn: &Connection,
    work_id: &str,
    plan: &[crate::naming::plan::Renaming],
) -> Result<(String, Followed)> {
    let work = crate::work::get(conn, work_id)?.ok_or_else(|| Error::not_found("work", work_id))?;
    let config = crate::profile::config_for(conn, &work.profile_id)?;
    let located = folder::locate(conn, &config, &work)?;
    let Some(dir) = (located.state == FolderState::Found)
        .then_some(located.path)
        .flatten()
        .map(PathBuf::from)
    else {
        return Err(Error::refused("folder.noTemplate"));
    };
    let cloud = Followed::of(conn, &work.profile_id)?;
    let mut names = std::collections::HashSet::new();
    for one in plan {
        let (from, to) = (Path::new(&one.from), Path::new(&one.to));
        if !from.is_file() {
            return Err(Error::refused("folder.fileMissing").param("path", one.from.clone()));
        }
        if !folder::lies_under(from, &dir) || from.parent() != to.parent() {
            return Err(Error::refused("folder.fileOutside").param("path", one.from.clone()));
        }
        let name = to
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        folder::renamed(from, &name)?;
        // The same file under another case is this file, not one in the way.
        let itself = one.to.to_lowercase() == one.from.to_lowercase();
        if (to.exists() && !itself) || !names.insert(one.to.to_lowercase()) {
            return Err(Error::refused("folder.nameTaken").param("name", name));
        }
        cloud.hindrance(conn, from, to)?;
    }
    Ok((work.title, cloud))
}

/// A checked plan carried out inside its gesture: the rows first, the
/// cloud's copies told, and the disk last.
fn renamed_as_planned(
    act: &super::Act<'_>,
    work_id: &str,
    title: String,
    cloud: &Followed,
    plan: &[crate::naming::plan::Renaming],
) -> Result<usize> {
    act.param("workId", work_id);
    act.param("title", title);
    act.param("count", plan.len());
    let mut renamed = Vec::new();
    for one in plan {
        let repointed =
            asset::repoint_file_recorded(act, Path::new(&one.from), Path::new(&one.to))?;
        renamed.push(Renamed {
            from: one.from.clone(),
            to: one.to.clone(),
            repointed,
        });
    }
    act.json("renamed", &renamed)?;
    let moves: Vec<(&str, &str)> = renamed
        .iter()
        .map(|one| (one.from.as_str(), one.to.as_str()))
        .collect();
    cloud.follow(act, &moves)?;
    rename_each(&moves)?;
    Ok(renamed.len())
}

/// Move files of a work's folder into a folder inside it (v0.201, task
/// 3208): `into` is steps inside the work's folder, `/` between them, made
/// when it is not there, and empty for the work's folder itself - where a
/// file carried onto the top of the list goes (v0.202). Answers with how
/// many moved; a file already there is passed over.
///
/// One gesture and one undo, with the undo naming by the template has: the
/// rows follow the files, and the finished file the work was said to be is
/// chosen again where it went, in the same unit. Every file is checked
/// before one moves - it is there, in the work's folder, and nothing has
/// its name where it goes - and the disk is written last.
///
/// A file the space's cloud holds moves with its copy there (v0.257, ADR
/// 0152): its record follows it at once, and a move in the cloud waits in
/// the queue. A file the cloud is carrying right now, and another file the
/// cloud holds where one goes, refuse the whole move.
pub fn move_into(conn: &Connection, work_id: &str, paths: &[String], into: &str) -> Result<usize> {
    let work = crate::work::get(conn, work_id)?.ok_or_else(|| Error::not_found("work", work_id))?;
    let config = crate::profile::config_for(conn, &work.profile_id)?;
    let located = folder::locate(conn, &config, &work)?;
    let Some(dir) = (located.state == FolderState::Found)
        .then_some(located.path)
        .flatten()
        .map(PathBuf::from)
    else {
        return Err(Error::refused("asset.noFolder"));
    };
    let into = if into.trim().is_empty() {
        String::new()
    } else {
        folder::inside(into)?
    };
    let target = into
        .split('/')
        .filter(|step| !step.is_empty())
        .fold(dir.clone(), |path, step| path.join(step));
    let cloud = Followed::of(conn, &work.profile_id)?;
    let mut plan: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut names = std::collections::HashSet::new();
    for path in paths {
        let from = PathBuf::from(path);
        if !from.is_file() {
            return Err(Error::refused("folder.fileMissing").param("path", path.clone()));
        }
        if !folder::lies_under(&from, &dir) {
            return Err(Error::refused("folder.fileOutside").param("path", path.clone()));
        }
        if from
            .parent()
            .is_some_and(|parent| folder::same_place(parent, &target))
        {
            continue;
        }
        let name = from
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let to = target.join(&name);
        if to.exists() || !names.insert(name.to_lowercase()) {
            return Err(Error::refused("folder.nameTaken").param("name", name));
        }
        cloud.hindrance(conn, &from, &to)?;
        plan.push((from, to));
    }
    if plan.is_empty() {
        return Ok(0);
    }
    std::fs::create_dir_all(&target).map_err(|cause| {
        Error::refused("folder.createFailed")
            .param("path", target.to_string_lossy().into_owned())
            .param("cause", cause.to_string())
    })?;

    crate::db::unit::named(conn, "file.moveAll", |conn| {
        let chosen = work.file.as_deref().and_then(|chosen| {
            plan.iter().find_map(|(from, to)| {
                (crate::work_files::relative_in(from, &dir).as_deref() == Some(chosen))
                    .then(|| crate::work_files::relative_in(to, &dir))
                    .flatten()
            })
        });
        if let Some(after) = chosen {
            super::work::update(
                conn,
                &work.id,
                crate::work::WorkPatch {
                    file: Some(Some(after)),
                    ..Default::default()
                },
            )?;
        }
        gesture(conn, "file.moveAll", |act| {
            act.param("workId", work_id);
            act.param("title", work.title.clone());
            act.param("count", plan.len());
            act.param("into", into.clone());
            let mut moved = Vec::new();
            for (from, to) in &plan {
                let repointed = asset::repoint_file_recorded(act, from, to)?;
                moved.push(Renamed {
                    from: from.to_string_lossy().into_owned(),
                    to: to.to_string_lossy().into_owned(),
                    repointed,
                });
            }
            act.json("renamed", &moved)?;
            let moves: Vec<(&str, &str)> = moved
                .iter()
                .map(|one| (one.from.as_str(), one.to.as_str()))
                .collect();
            cloud.follow(act, &moves)?;
            rename_each(&moves)?;
            Ok(moved.len())
        })
    })
}

/// Give files named by the template their names back, and point their rows
/// at them again: the undo of [`rename_by_template`]. Refused, with nothing
/// moved, when a file is not where the rename put it or its old name is
/// taken.
///
/// What the cloud holds of the files follows them back, as it followed them
/// there (v0.257): a move still waiting is called off, one carried is asked
/// back.
pub fn rename_all_back(
    conn: &Connection,
    profile_id: Option<&str>,
    renamed: &[Renamed],
) -> Result<()> {
    let cloud = profile_id
        .map(|profile_id| Followed::of(conn, profile_id))
        .transpose()?;
    for one in renamed {
        if !Path::new(&one.to).is_file() {
            return Err(Error::refused("undo.fileMoved").param("path", one.to.clone()));
        }
        if Path::new(&one.from).exists() {
            return Err(Error::refused("undo.fileMoved").param("path", one.from.clone()));
        }
        if let Some(cloud) = &cloud {
            cloud.hindrance(conn, Path::new(&one.to), Path::new(&one.from))?;
        }
    }
    for one in renamed {
        asset::point_back(conn, &one.repointed, Path::new(&one.from))?;
    }
    let moves: Vec<(&str, &str)> = renamed
        .iter()
        .map(|one| (one.to.as_str(), one.from.as_str()))
        .collect();
    if let Some(cloud) = &cloud {
        cloud.follow(conn, &moves)?;
    }
    rename_each(&moves)
}

/// Rename each file, `from` to `to`; when one is refused, the ones before
/// it get their names back and the refusal is the answer.
fn rename_each(moves: &[(&str, &str)]) -> Result<()> {
    for (at, (from, to)) in moves.iter().enumerate() {
        if let Err(refused) = folder::rename_on_disk(Path::new(from), Path::new(to)) {
            for (from, to) in moves[..at].iter().rev() {
                let _ = folder::rename_on_disk(Path::new(to), Path::new(from));
            }
            return Err(refused);
        }
    }
    Ok(())
}

/// Give a renamed file its name back, and point its rows at it again: the
/// undo of [`rename`]. Refused rather than forced when the file is not where
/// the rename put it, or something else now has its old name - putting a
/// name back over somebody else's file would be a take lost.
pub fn rename_back(
    conn: &Connection,
    profile_id: Option<&str>,
    from: &str,
    to: &str,
    names: &Names,
) -> Result<()> {
    let cloud = profile_id
        .map(|profile_id| Followed::of(conn, profile_id))
        .transpose()?;
    let (from_text, to_text) = (from, to);
    let (from, to) = (Path::new(from), Path::new(to));
    if !to.is_file() {
        return Err(
            Error::refused("undo.fileMoved").param("path", to.to_string_lossy().into_owned())
        );
    }
    if from.exists() && !folder::same_place(from, to) {
        return Err(
            Error::refused("undo.fileMoved").param("path", from.to_string_lossy().into_owned())
        );
    }
    if let Some(cloud) = &cloud {
        cloud.hindrance(conn, to, from)?;
    }
    asset::repoint_file(conn, to, from)?;
    for (id, original_name, label) in names {
        if asset::get(conn, id)?.is_some() {
            asset::set_names(conn, id, original_name.as_deref(), label.as_deref())?;
        }
    }
    if let Some(cloud) = &cloud {
        cloud.follow(conn, &[(to_text, from_text)])?;
    }
    folder::rename_on_disk(to, from)
}

/// One name of a content let go of by [`merge`]: where it lay, and the rows
/// that named it, pointed at the name kept.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Dropped {
    pub path: String,
    pub repointed: asset::Repointed,
}

/// What a merge did: how many files went to the recycle bin and the bytes
/// that freed, and each it could not move there, with why.
#[derive(Debug, Clone, serde::Serialize, ts_rs::TS)]
pub struct Merged {
    pub binned: usize,
    #[ts(type = "number")]
    pub freed: u64,
    pub failed: Vec<NotBinned>,
}

#[derive(Debug, Clone, serde::Serialize, ts_rs::TS)]
pub struct NotBinned {
    pub path: String,
    pub cause: String,
}

/// Keep one name of a content the space holds twice and send the others to
/// the system's recycle bin (v0.190, ADR 0110). Every row that named a file
/// let go of - a record, the trash's copy of one - names the file kept, so
/// a cover stays a cover and a scene keeps its still.
///
/// Each file let go of is read again before anything moves: one written
/// since the reading that found it is no duplicate now, and the whole merge
/// is refused rather than one of two different files thrown away. A hard
/// link of the file kept is passed over - it is the same file, and binning a
/// name frees nothing.
///
/// A file goes to the bin first and its rows follow it, one at a time: a
/// file the system will not move keeps its rows and is said, the rest go
/// on. An undo takes the files out of the bin and points the rows back
/// (see [`merge_back`]).
pub fn merge(conn: &Connection, sets: &[MergeSet]) -> Result<Merged> {
    merge_with(conn, sets, folder::to_the_bin)
}

/// One content to keep once: the name kept, and the names let go of.
#[derive(Debug, Clone, serde::Deserialize, ts_rs::TS)]
pub struct MergeSet {
    pub keep: String,
    pub drop: Vec<String>,
}

/// [`merge`], with the recycle bin given: the system's for the window, a
/// folder of a test's own where a system has none to offer a test.
pub fn merge_with(
    conn: &Connection,
    sets: &[MergeSet],
    bin: impl Fn(&Path) -> std::result::Result<(), String>,
) -> Result<Merged> {
    use crate::work_files::Content;
    // Every file is read before anything moves, so that one changed since
    // the reading stops the whole cleaning, not half of it.
    let mut going: Vec<(&Path, u64, Vec<&String>)> = Vec::new();
    for set in sets {
        let kept = Path::new(&set.keep);
        let Some(content) = Content::of_file(kept) else {
            return Err(Error::refused("folder.fileMissing").param("path", set.keep.clone()));
        };
        let kept_identity = crate::file_index::identity(kept);
        let mut drop = Vec::new();
        for path in &set.drop {
            let one = Path::new(path);
            if folder::same_place(one, kept)
                || (kept_identity.is_some() && crate::file_index::identity(one) == kept_identity)
            {
                continue;
            }
            match Content::of_file(one) {
                Some(found) if found == content => drop.push(path),
                Some(_) => {
                    return Err(Error::refused("file.notTheSame").param(
                        "name",
                        one.file_name()
                            .map(|name| name.to_string_lossy().into_owned())
                            .unwrap_or_default(),
                    ));
                }
                // Gone already: nothing to free.
                None => {}
            }
        }
        going.push((kept, content.size, drop));
    }
    gesture(conn, "file.merge", |act| {
        let mut dropped: Vec<Dropped> = Vec::new();
        let mut failed: Vec<NotBinned> = Vec::new();
        // A file's bytes are freed once, and only once every name of it is
        // in the bin: two names of one file let go of free one file's bytes,
        // and a name let go of while another stays frees none (v0.191). By
        // file: its names read before the first goes, the names binned, its
        // size.
        let mut by_file: std::collections::HashMap<crate::file_index::Identity, (u64, u64, u64)> =
            std::collections::HashMap::new();
        let mut freed = 0u64;
        for (kept, size, drop) in &going {
            for path in drop.iter().copied() {
                let which = crate::file_index::identity(Path::new(path))
                    .zip(crate::file_index::names(Path::new(path)));
                match bin(Path::new(path)) {
                    Ok(()) => {
                        let repointed = asset::repoint_file_recorded(act, Path::new(path), kept)?;
                        dropped.push(Dropped {
                            path: path.clone(),
                            repointed,
                        });
                        match which {
                            Some((identity, names)) => {
                                by_file.entry(identity).or_insert((names, 0, *size)).1 += 1;
                            }
                            // A system that will not say which file it is:
                            // each name is taken for a file of its own.
                            None => freed += size,
                        }
                    }
                    Err(cause) => failed.push(NotBinned {
                        path: path.clone(),
                        cause,
                    }),
                }
            }
        }
        freed += by_file
            .values()
            .filter(|(names, binned, _)| binned >= names)
            .map(|(_, _, size)| size)
            .sum::<u64>();
        if dropped.is_empty() {
            if let Some(first) = failed.first() {
                return Err(Error::refused("folder.trashFailed")
                    .param("path", first.path.clone())
                    .param("cause", first.cause.clone()));
            }
            act.unchanged();
        }
        act.param("count", dropped.len().to_string());
        act.json("dropped", &dropped)?;
        Ok(Merged {
            binned: dropped.len(),
            freed,
            failed,
        })
    })
}

/// Bring the files a merge let go of back from the recycle bin and point
/// the rows it moved at them again: the undo of [`merge`]. A file already
/// back where it lay is taken as it is. Refused, naming it, when one is in
/// the bin no more, or something else now has its name - or where the
/// system gives no way to take a file out of its bin (macOS): there the
/// person brings the files back, and the undo points the rows.
pub fn merge_back(conn: &Connection, dropped: &[Dropped]) -> Result<()> {
    let gone: Vec<&str> = dropped
        .iter()
        .map(|one| one.path.as_str())
        .filter(|path| !Path::new(path).is_file())
        .collect();
    if !gone.is_empty() {
        out_of_the_bin(&gone)?;
    }
    for one in dropped {
        asset::point_back(conn, &one.repointed, Path::new(&one.path))?;
    }
    Ok(())
}

#[cfg(any(
    target_os = "windows",
    all(
        unix,
        not(target_os = "macos"),
        not(target_os = "ios"),
        not(target_os = "android")
    )
))]
fn out_of_the_bin(paths: &[&str]) -> Result<()> {
    let not_there = |path: &str| Error::refused("undo.notInTheBin").param("path", path);
    let items = trash::os_limited::list().map_err(|_| not_there(paths[0]))?;
    let mut chosen = Vec::new();
    for &path in paths {
        // The newest thing sent to the bin from that place: an older one
        // of the same name is another file's.
        let item = items
            .iter()
            .filter(|item| folder::same_place(&item.original_path(), Path::new(path)))
            .max_by_key(|item| item.time_deleted)
            .cloned()
            .ok_or_else(|| not_there(path))?;
        chosen.push(item);
    }
    trash::os_limited::restore_all(chosen).map_err(|cause| match cause {
        trash::Error::RestoreCollision { path, .. } => not_there(&path.to_string_lossy()),
        _ => not_there(paths[0]),
    })
}

#[cfg(not(any(
    target_os = "windows",
    all(
        unix,
        not(target_os = "macos"),
        not(target_os = "ios"),
        not(target_os = "android")
    )
)))]
fn out_of_the_bin(paths: &[&str]) -> Result<()> {
    Err(Error::refused("undo.notInTheBin").param("path", paths[0]))
}
