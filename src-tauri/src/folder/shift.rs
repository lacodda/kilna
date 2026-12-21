//! Moving folders and files on the disk as one step: all of them, or none
//! (v0.192, wish 9723).
//!
//! A move is a rename where the disk allows one - on one volume, any size,
//! at once - and a copy, checked and dated as the original was, then the
//! original taken away, where it does not. When one move of several fails,
//! the ones before it are put back, last first: a move half done leaves a
//! work's files in two places, neither of them the one kilna looks in.

use std::path::{Path, PathBuf};

use crate::error::Error;

/// One folder or file, from where it is to where it goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shift {
    pub from: PathBuf,
    pub to: PathBuf,
}

impl Shift {
    pub fn new(from: impl Into<PathBuf>, to: impl Into<PathBuf>) -> Self {
        Self {
            from: from.into(),
            to: to.into(),
        }
    }
}

/// Why one move failed: the system's words, and whether they are the ones
/// it says when a program has the files open.
#[derive(Debug)]
struct Why {
    text: String,
    locked: bool,
}

impl From<std::io::Error> for Why {
    fn from(cause: std::io::Error) -> Self {
        // ERROR_ACCESS_DENIED, ERROR_SHARING_VIOLATION and ERROR_LOCK_VIOLATION
        // on Windows: a program with a file or a folder of it open is the
        // usual reason for any of them.
        let locked = cause.kind() == std::io::ErrorKind::PermissionDenied
            || (cfg!(windows) && matches!(cause.raw_os_error(), Some(5 | 32 | 33)));
        Self {
            text: cause.to_string(),
            locked,
        }
    }
}

impl From<String> for Why {
    fn from(text: String) -> Self {
        Self {
            text,
            locked: false,
        }
    }
}

impl Why {
    /// The same reason told with more around it.
    fn told(self, text: String) -> Self {
        Self {
            text,
            locked: self.locked,
        }
    }
}

/// A move that failed, and the moves before it that could not be put back.
#[derive(Debug)]
pub struct Failed {
    pub path: PathBuf,
    pub cause: String,
    /// The system refused as it does when a program holds the files: the
    /// window then asks what holds them ([`crate::holders`]).
    pub locked: bool,
    /// Done before it, and standing where they went: putting them back
    /// failed too.
    pub stuck: Vec<Shift>,
}

impl Failed {
    /// What the person is told: the move that failed, and - when the disk
    /// could not be put back whole - where what moved now stands.
    pub fn refusal(self) -> Error {
        let path = self.path.to_string_lossy().into_owned();
        if self.stuck.is_empty() {
            let refused = Error::refused("folder.moveFailed")
                .param("path", path.clone())
                .param("cause", self.cause);
            return if self.locked {
                refused.param("held", path)
            } else {
                refused
            };
        }
        let stuck = self
            .stuck
            .iter()
            .map(|one| format!("{} -> {}", one.from.display(), one.to.display()))
            .collect::<Vec<_>>()
            .join("; ");
        Error::refused("folder.moveStuck")
            .param("path", path)
            .param("cause", self.cause)
            .param("stuck", stuck)
    }
}

/// What one move did beside moving: the folders it made to hold what it
/// moved, outermost first, and whether an empty folder stood where it went.
struct Done {
    shift: Shift,
    made: Vec<PathBuf>,
    emptied: bool,
}

/// Carry out every move in order, or none: when one fails, the ones before
/// it are put back, last first, and the failure is the answer.
pub fn all_or_none(shifts: &[Shift]) -> Result<(), Failed> {
    let mut done = Vec::new();
    for shift in shifts {
        match one(shift) {
            Ok(one) => done.push(one),
            Err(why) => {
                return Err(Failed {
                    path: shift.from.clone(),
                    cause: why.text,
                    locked: why.locked,
                    stuck: put_back(done),
                });
            }
        }
    }
    Ok(())
}

/// Put moves that were carried out back, last first - after the rows that
/// follow them were refused, say. Answers with the ones that stay where
/// they went.
pub fn undo(shifts: &[Shift]) -> Vec<Shift> {
    put_back(
        shifts
            .iter()
            .cloned()
            .map(|shift| Done {
                shift,
                made: Vec::new(),
                emptied: false,
            })
            .collect(),
    )
}

fn put_back(done: Vec<Done>) -> Vec<Shift> {
    let mut stuck = Vec::new();
    for one in done.into_iter().rev() {
        if move_path(&one.shift.to, &one.shift.from).is_err() {
            stuck.push(one.shift);
            continue;
        }
        if one.emptied {
            let _ = std::fs::create_dir(&one.shift.to);
        }
        for dir in one.made.iter().rev() {
            let _ = std::fs::remove_dir(dir);
        }
    }
    stuck
}

fn one(shift: &Shift) -> Result<Done, Why> {
    let (from, to) = (shift.from.as_path(), shift.to.as_path());
    if !from.exists() {
        return Err(format!("{} is not there", from.display()).into());
    }
    if super::lies_under(to, from) {
        return Err(format!("{} would go inside itself", from.display()).into());
    }
    // A name that changes only in case is the same folder on Windows: it
    // is there already, and the rename is what is asked.
    let mut emptied = false;
    if to.exists() && !super::one_folder(from, to) {
        if !is_empty_dir(to) {
            return Err(format!("{} is already there", to.display()).into());
        }
        std::fs::remove_dir(to)?;
        emptied = true;
    }
    let made = match make_parents(to) {
        Ok(made) => made,
        Err(cause) => {
            if emptied {
                let _ = std::fs::create_dir(to);
            }
            return Err(cause);
        }
    };
    if let Err(cause) = move_path(from, to) {
        if emptied {
            let _ = std::fs::create_dir(to);
        }
        for dir in made.iter().rev() {
            let _ = std::fs::remove_dir(dir);
        }
        return Err(cause);
    }
    Ok(Done {
        shift: shift.clone(),
        made,
        emptied,
    })
}

/// Make the folders `path` lies in that are not there, and answer with
/// them, outermost first.
fn make_parents(path: &Path) -> Result<Vec<PathBuf>, Why> {
    let mut missing = Vec::new();
    let mut dir = path.parent();
    while let Some(here) = dir {
        if here.as_os_str().is_empty() || here.exists() {
            break;
        }
        missing.push(here.to_path_buf());
        dir = here.parent();
    }
    missing.reverse();
    for here in &missing {
        std::fs::create_dir(here)?;
    }
    Ok(missing)
}

fn is_empty_dir(path: &Path) -> bool {
    std::fs::read_dir(path).is_ok_and(|mut entries| entries.next().is_none())
}

/// Move a folder or a file: a rename, or across volumes a copy and the
/// original taken away.
fn move_path(from: &Path, to: &Path) -> Result<(), Why> {
    match std::fs::rename(from, to) {
        Ok(()) => Ok(()),
        Err(cause) if across_volumes(&cause) => copy_then_remove(from, to),
        Err(cause) => Err(cause.into()),
    }
}

/// The system's word for a rename from one volume to another, which only a
/// copy can carry out.
fn across_volumes(cause: &std::io::Error) -> bool {
    // ERROR_NOT_SAME_DEVICE on Windows, EXDEV elsewhere.
    let code = if cfg!(windows) { 17 } else { 18 };
    cause.kind() == std::io::ErrorKind::CrossesDevices || cause.raw_os_error() == Some(code)
}

/// Copy beside the destination, check it, give it its name, then take the
/// original away. An original that will not go is made whole again from
/// the copy, and the copy goes: the move did not happen.
fn copy_then_remove(from: &Path, to: &Path) -> Result<(), Why> {
    let mut part = to.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    if part.exists() {
        return Err(format!("{} is in the way", part.display()).into());
    }
    if let Err(cause) = copy_tree(from, &part) {
        let _ = remove_all(&part);
        return Err(cause);
    }
    if let Err(cause) = std::fs::rename(&part, to) {
        let _ = remove_all(&part);
        return Err(cause.into());
    }
    if let Err(cause) = remove_all(from) {
        let told = cause.text.clone();
        return match copy_missing(to, from).and_then(|()| remove_all(to)) {
            Ok(()) => Err(cause.told(format!("the original could not be taken away: {told}"))),
            Err(again) => Err(cause.told(format!(
                "the original could not be taken away ({told}), and its copy stays at {} ({})",
                to.display(),
                again.text
            ))),
        };
    }
    Ok(())
}

/// Copy a file, or a folder and all it holds, with each file's size checked
/// and its time of change kept: which render is newest is read off it.
fn copy_tree(from: &Path, to: &Path) -> Result<(), Why> {
    let facts = std::fs::metadata(from)?;
    if facts.is_dir() {
        std::fs::create_dir(to)?;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            copy_tree(&entry.path(), &to.join(entry.file_name()))?;
        }
        return Ok(());
    }
    let copied = std::fs::copy(from, to)?;
    if copied != facts.len() {
        return Err(format!(
            "{}: copied {copied} of {} bytes",
            from.display(),
            facts.len()
        )
        .into());
    }
    if let Ok(modified) = facts.modified() {
        let _ = std::fs::File::options()
            .write(true)
            .open(to)
            .and_then(|file| file.set_modified(modified));
    }
    Ok(())
}

/// Copy what `from` holds that `to` lacks, leaving every file `to` has.
fn copy_missing(from: &Path, to: &Path) -> Result<(), Why> {
    if !to.exists() {
        return copy_tree(from, to);
    }
    if from.is_dir() {
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            copy_missing(&entry.path(), &to.join(entry.file_name()))?;
        }
    }
    Ok(())
}

fn remove_all(path: &Path) -> Result<(), Why> {
    let removed = if path.is_dir() {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    };
    removed.map_err(Why::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// Moves carried out in order, a folder made to hold one and an empty
    /// one standing where another goes both handled.
    #[test]
    fn every_move_is_carried_out_in_order() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        write(&root.join("old/a/take.wav"), "a");
        write(&root.join("old/b/take.wav"), "b");
        std::fs::create_dir_all(root.join("new/b")).unwrap();

        all_or_none(&[
            Shift::new(root.join("old/a"), root.join("new/deep/a")),
            Shift::new(root.join("old/b"), root.join("new/b")),
        ])
        .unwrap();

        assert_eq!(
            std::fs::read_to_string(root.join("new/deep/a/take.wav")).unwrap(),
            "a"
        );
        assert_eq!(
            std::fs::read_to_string(root.join("new/b/take.wav")).unwrap(),
            "b"
        );
        assert!(!root.join("old/a").exists() && !root.join("old/b").exists());
    }

    /// The second move finds its place taken: the first goes back where it
    /// was, the folders made for it go, and the disk reads as before.
    #[test]
    fn a_failed_move_puts_back_the_ones_before_it() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        write(&root.join("old/a/take.wav"), "a");
        write(&root.join("old/b/take.wav"), "b");
        write(&root.join("new/b/someone else's.wav"), "c");

        let failed = all_or_none(&[
            Shift::new(root.join("old/a"), root.join("new/deep/a")),
            Shift::new(root.join("old/b"), root.join("new/b")),
        ])
        .unwrap_err();

        assert_eq!(failed.path, root.join("old/b"));
        assert!(failed.cause.contains("already there"), "{}", failed.cause);
        assert!(failed.stuck.is_empty());
        assert_eq!(
            std::fs::read_to_string(root.join("old/a/take.wav")).unwrap(),
            "a"
        );
        assert!(
            !root.join("new/deep").exists(),
            "the folder made for the move goes with it"
        );
        assert!(root.join("new/b/someone else's.wav").is_file());
    }

    /// A folder never goes inside itself, and a move put back with `undo`
    /// leaves the disk as it found it.
    #[test]
    fn a_folder_never_goes_inside_itself_and_undo_puts_back() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        write(&root.join("songs/a/take.wav"), "a");

        let failed =
            all_or_none(&[Shift::new(root.join("songs"), root.join("songs/inner"))]).unwrap_err();
        assert!(failed.cause.contains("inside itself"), "{}", failed.cause);

        let shifts = [Shift::new(root.join("songs/a"), root.join("tracks/a"))];
        all_or_none(&shifts).unwrap();
        assert!(undo(&shifts).is_empty());
        assert!(root.join("songs/a/take.wav").is_file());
    }

    /// Across volumes a folder is copied, its files dated as they were,
    /// then the original goes - the way a rename the disk refuses is
    /// carried out.
    #[test]
    fn a_copy_keeps_every_file_and_its_time() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        write(&root.join("from/raw/take.wav"), "take");
        write(&root.join("from/clip.mp4"), "clip");
        let then =
            std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_800_000_000);
        std::fs::File::options()
            .write(true)
            .open(root.join("from/clip.mp4"))
            .unwrap()
            .set_modified(then)
            .unwrap();

        copy_then_remove(&root.join("from"), &root.join("to")).unwrap();

        assert!(!root.join("from").exists());
        assert!(!root.join("to.part").exists());
        assert_eq!(
            std::fs::read_to_string(root.join("to/raw/take.wav")).unwrap(),
            "take"
        );
        let modified = std::fs::metadata(root.join("to/clip.mp4"))
            .unwrap()
            .modified()
            .unwrap();
        assert_eq!(modified, then);
    }
}
