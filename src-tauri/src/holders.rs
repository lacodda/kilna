//! What holds a folder that will not move (v0.264, task 3402): the programs
//! with a file or a folder of it open, named when the system refuses a move
//! with no more than "access is denied".
//!
//! The system has no plain question for it. Restart Manager names a program
//! that holds a file, but not one that holds a folder - and File Explorer
//! holds a folder it watches, even with no window showing it any more. So
//! every handle on the system is read and the ones under the folder kept
//! (`filelocksmith`, the way PowerToys' File Locksmith does it), in a
//! process of its own, `kilna --holders <path>`: the reading stops a thread
//! that hangs on a handle, and a thread stopped that way may leave a lock
//! of its process taken for good - never the window's.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::Error;

/// How long the search may take before it is given up: reading every
/// handle on a busy machine takes seconds.
const PATIENCE: Duration = Duration::from_secs(20);

/// A program that holds a file or a folder open.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Holder {
    pub pid: u32,
    /// The program's file, `explorer.exe`; empty when it could not be read.
    pub program: String,
}

/// The programs holding `path` or anything under it: the search itself, run
/// by `kilna --holders`. Nothing elsewhere than on Windows, where a program
/// holding a file does not stop it moving.
pub fn search(path: &Path) -> Vec<Holder> {
    #[cfg(windows)]
    {
        let own = std::process::id() as usize;
        let mut found: Vec<Holder> = filelocksmith::find_processes_locking_path(path)
            .into_iter()
            .filter(|pid| *pid != own)
            .filter_map(|pid| {
                let program = filelocksmith::pid_to_process_path(pid)
                    .and_then(|exe| {
                        Path::new(&exe)
                            .file_name()
                            .map(|name| name.to_string_lossy().into_owned())
                    })
                    .unwrap_or_default();
                Some(Holder {
                    pid: u32::try_from(pid).ok()?,
                    program,
                })
            })
            .collect();
        found.sort_by_key(|one| one.pid);
        found
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Vec::new()
    }
}

/// The programs holding `path`, asked of a `kilna --holders` of its own;
/// none when it cannot be started, says nothing readable or takes longer
/// than [`PATIENCE`].
fn ask(path: &Path) -> Vec<Holder> {
    let Ok(exe) = std::env::current_exe() else {
        return Vec::new();
    };
    let mut command = Command::new(exe);
    command
        .arg("--holders")
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let Ok(mut child) = command.spawn() else {
        return Vec::new();
    };
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if started.elapsed() < PATIENCE => {
                std::thread::sleep(Duration::from_millis(100));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Vec::new();
            }
        }
    }
    let mut said = String::new();
    if let Some(mut out) = child.stdout.take() {
        let _ = out.read_to_string(&mut said);
    }
    serde_json::from_str(said.trim()).unwrap_or_default()
}

/// A refusal to move that the system gave as it does when a program holds
/// the files, told again with what holds them - asked outside every lock of
/// the space, for the search takes seconds. Any other error, or one whose
/// holder is not found, is as it was.
pub fn named(error: Error) -> Error {
    let held = error
        .refusal()
        .filter(|refusal| refusal.code == "folder.moveFailed")
        .and_then(|refusal| refusal.params.get("held"))
        .and_then(Value::as_str)
        .map(PathBuf::from);
    match held {
        Some(path) => {
            let holders = ask(&path);
            told(error, &path, &holders)
        }
        None => error,
    }
}

/// `error` told with `holders`: File Explorer alone has a sentence of its
/// own - it holds a folder no window of it shows, and the way out is
/// closing it or starting it again - and any other is named by its program.
fn told(error: Error, path: &Path, holders: &[Holder]) -> Error {
    if holders.is_empty() {
        return error;
    }
    let cause = error
        .refusal()
        .and_then(|refusal| refusal.params.get("cause"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let path = path.to_string_lossy().into_owned();
    let explorer = |one: &Holder| one.program.eq_ignore_ascii_case("explorer.exe");
    if holders.iter().all(explorer) {
        return Error::refused("folder.moveHeldByExplorer")
            .param("path", path)
            .param("cause", cause);
    }
    let mut names: Vec<String> = Vec::new();
    for one in holders {
        let name = if one.program.is_empty() {
            format!("#{}", one.pid)
        } else {
            one.program.clone()
        };
        if !names.contains(&name) {
            names.push(name);
        }
    }
    Error::refused("folder.moveHeld")
        .param("path", path)
        .param("holders", names.join(", "))
        .param("cause", cause)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn locked(path: &str) -> Error {
        Error::refused("folder.moveFailed")
            .param("path", path)
            .param("cause", "Access is denied. (os error 5)")
            .param("held", path)
    }

    fn holder(pid: u32, program: &str) -> Holder {
        Holder {
            pid,
            program: program.into(),
        }
    }

    /// File Explorer alone has its own sentence; any other holder is named
    /// by its program, once, beside Explorer too; none found leaves the
    /// refusal as it was.
    #[test]
    fn a_refusal_is_told_with_what_holds_the_folder() {
        let path = Path::new("D:/media/audios/a");
        let told_with = |holders: &[Holder]| told(locked("D:/media/audios/a"), path, holders);

        let explorer = told_with(&[holder(7, "Explorer.EXE")]);
        let refusal = explorer.refusal().unwrap();
        assert_eq!(refusal.code, "folder.moveHeldByExplorer");
        assert_eq!(refusal.params["path"], "D:/media/audios/a");

        let many = told_with(&[
            holder(7, "explorer.exe"),
            holder(9, "Photoshop.exe"),
            holder(11, "Photoshop.exe"),
            holder(12, ""),
        ]);
        let refusal = many.refusal().unwrap();
        assert_eq!(refusal.code, "folder.moveHeld");
        assert_eq!(
            refusal.params["holders"],
            "explorer.exe, Photoshop.exe, #12"
        );
        assert_eq!(refusal.params["cause"], "Access is denied. (os error 5)");

        let none = told_with(&[]);
        assert_eq!(none.refusal().unwrap().code, "folder.moveFailed");
    }

    /// Only a refusal the system gave as a lock is searched for: another
    /// error passes as it is, without a search.
    #[test]
    fn only_a_lock_is_searched_for() {
        let other = named(Error::refused("folder.moveFailed").param("path", "x"));
        assert_eq!(other.refusal().unwrap().code, "folder.moveFailed");
        assert!(!other.refusal().unwrap().params.contains_key("held"));
    }

    /// The search finds this very process holding a folder it has a file of
    /// open - the way a program holds one a move then fails on - and does
    /// not name it when it is the one searching.
    #[cfg(windows)]
    #[test]
    fn the_search_finds_a_file_held_open() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("held.wav");
        std::fs::write(&file, b"take").unwrap();
        let _open = std::fs::File::open(&file).unwrap();
        let own = std::process::id() as usize;
        let pids = filelocksmith::find_processes_locking_path(dir.path());
        assert!(pids.contains(&own), "{pids:?}");
        assert!(search(dir.path()).iter().all(|one| one.pid as usize != own));
    }
}
