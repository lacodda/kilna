//! Gestures on a work's files where they lie on disk (v0.189).

use std::path::{Path, PathBuf};

use rusqlite::Connection;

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

    crate::db::unit::atomically(conn, |conn| {
        follow_the_finished_file(conn, &work, dir.as_deref(), &from, name)?;
        rename_in_one(conn, work_id, dir.as_deref(), &from, path, name)
    })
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
        folder::rename_on_disk(from, &to)?;
        Ok(to_text)
    })
}

/// Give a renamed file its name back, and point its rows at it again: the
/// undo of [`rename`]. Refused rather than forced when the file is not where
/// the rename put it, or something else now has its old name - putting a
/// name back over somebody else's file would be a take lost.
pub fn rename_back(conn: &Connection, from: &str, to: &str, names: &Names) -> Result<()> {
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
    asset::repoint_file(conn, to, from)?;
    for (id, original_name, label) in names {
        if asset::get(conn, id)?.is_some() {
            asset::set_names(conn, id, original_name.as_deref(), label.as_deref())?;
        }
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
        let mut freed = 0u64;
        for (kept, size, drop) in &going {
            for path in drop.iter().copied() {
                match bin(Path::new(path)) {
                    Ok(()) => {
                        let repointed = asset::repoint_file_recorded(act, Path::new(path), kept)?;
                        dropped.push(Dropped {
                            path: path.clone(),
                            repointed,
                        });
                        freed += size;
                    }
                    Err(cause) => failed.push(NotBinned {
                        path: path.clone(),
                        cause,
                    }),
                }
            }
        }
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
