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
