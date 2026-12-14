//! What this machine's disk holds of a space's files (v0.190, ADR 0110).
//!
//! Two files are one content when the digests of their bytes agree - under
//! any name, in any folder. A digest costs a whole read of the file, so it is
//! asked for only of a file whose size another file shares, and it is kept in
//! `file_index` with the size and the moment the file stood at when it was
//! read: while the file still stands so, the digest is its own; written
//! again, it is read again.
//!
//! The record is the machine's, like the media folder it hangs from: never
//! logged, merged or exported. A file under the media folder is kept by its
//! steps below it, so the record holds when the folder is moved whole.

use std::io::Read;
use std::path::Path;
use std::time::UNIX_EPOCH;

use rusqlite::{Connection, OptionalExtension, params};
use sha2::{Digest, Sha256};

use crate::error::Result;
use crate::folder;

/// Which file on a disk a name is: the volume and the index the system
/// gives it, the same for every hard link of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Identity {
    pub(crate) volume: u64,
    pub(crate) index: u64,
}

#[cfg(windows)]
pub(crate) fn identity(path: &Path) -> Option<Identity> {
    use std::os::windows::fs::OpenOptionsExt;
    // Opened for no access at all, as the system's own reading of a file's
    // facts is: enough to be told which file it is, without a read that a
    // virus scanner would stop to look at.
    let file = std::fs::OpenOptions::new().access_mode(0).open(path).ok()?;
    let information = winapi_util::file::information(&file).ok()?;
    Some(Identity {
        volume: information.volume_serial_number(),
        index: information.file_index(),
    })
}

#[cfg(unix)]
pub(crate) fn identity(path: &Path) -> Option<Identity> {
    use std::os::unix::fs::MetadataExt;
    let found = std::fs::metadata(path).ok()?;
    Some(Identity {
        volume: found.dev(),
        index: found.ino(),
    })
}

#[cfg(not(any(windows, unix)))]
pub(crate) fn identity(_path: &Path) -> Option<Identity> {
    None
}

/// The volume a file or folder is on: two places on one can be renamed into
/// each other, two on different ones only copied (v0.192).
#[cfg(windows)]
pub(crate) fn volume(path: &Path) -> Option<u64> {
    use std::os::windows::fs::OpenOptionsExt;
    // FILE_FLAG_BACKUP_SEMANTICS: what lets a folder be opened at all.
    let file = std::fs::OpenOptions::new()
        .access_mode(0)
        .custom_flags(0x0200_0000)
        .open(path)
        .ok()?;
    Some(
        winapi_util::file::information(&file)
            .ok()?
            .volume_serial_number(),
    )
}

#[cfg(unix)]
pub(crate) fn volume(path: &Path) -> Option<u64> {
    use std::os::unix::fs::MetadataExt;
    Some(std::fs::metadata(path).ok()?.dev())
}

#[cfg(not(any(windows, unix)))]
pub(crate) fn volume(_path: &Path) -> Option<u64> {
    None
}

/// How many names a file has on its disk: one, unless hard links share it.
/// Nothing where the system will not say.
#[cfg(windows)]
pub(crate) fn names(path: &Path) -> Option<u64> {
    use std::os::windows::fs::OpenOptionsExt;
    let file = std::fs::OpenOptions::new().access_mode(0).open(path).ok()?;
    let information = winapi_util::file::information(&file).ok()?;
    Some(information.number_of_links())
}

#[cfg(unix)]
pub(crate) fn names(path: &Path) -> Option<u64> {
    use std::os::unix::fs::MetadataExt;
    Some(std::fs::metadata(path).ok()?.nlink())
}

#[cfg(not(any(windows, unix)))]
pub(crate) fn names(_path: &Path) -> Option<u64> {
    None
}

/// How a file stands on the disk: what tells whether a digest read of it is
/// still its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stand {
    pub size: u64,
    /// When it was last written, in nanoseconds since 1970: a second is too
    /// coarse a clock for a file a program writes twice in one.
    pub modified: i64,
}

/// How the file at `path` stands, when it is a file.
pub fn stand_of(path: &Path) -> Option<Stand> {
    let found = std::fs::metadata(path).ok()?;
    if !found.is_file() {
        return None;
    }
    let modified = found
        .modified()
        .ok()
        .and_then(|moment| moment.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |since| {
            i64::try_from(since.as_nanos()).unwrap_or(i64::MAX)
        });
    Some(Stand {
        size: found.len(),
        modified,
    })
}

/// The key a file is kept under, and whether it is kept below the media
/// folder: its steps below it, or its whole path from the top of the disk.
fn key_of(root: Option<&Path>, path: &Path) -> Option<(String, bool)> {
    let steps = folder::steps_of_path(path)?;
    if let Some(root) = root.and_then(folder::steps_of_path)
        && !root.is_empty()
        && steps.len() > root.len()
        && steps[..root.len()] == root[..]
    {
        return Some((steps[root.len()..].join("/"), true));
    }
    Some((steps.join("/"), false))
}

/// The SHA-256 of a file's bytes, in lowercase hex; nothing when it cannot
/// be read.
pub fn sha256_of(path: &Path) -> Option<String> {
    let mut file = std::fs::File::open(path).ok()?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1 << 20];
    loop {
        let read = file.read(&mut buffer).ok()?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Some(
        hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
    )
}

/// The first and the last mebibyte of a file, digested together: two files
/// of one size whose edges differ are not one content, and that is learnt
/// without reading either whole. A file of two mebibytes or less is read
/// whole, and its edges are its digest.
pub fn edges_of(path: &Path, size: u64) -> Option<String> {
    const EDGE: u64 = 1 << 20;
    if size <= 2 * EDGE {
        return sha256_of(path);
    }
    let mut file = std::fs::File::open(path).ok()?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; EDGE as usize];
    file.read_exact(&mut buffer).ok()?;
    hasher.update(&buffer);
    use std::io::Seek;
    file.seek(std::io::SeekFrom::Start(size - EDGE)).ok()?;
    file.read_exact(&mut buffer).ok()?;
    hasher.update(&buffer);
    Some(
        hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
    )
}

/// The digest kept for a file, when the file still stands as it did when it
/// was read.
pub fn kept_digest(
    conn: &Connection,
    profile_id: &str,
    root: Option<&Path>,
    path: &Path,
    stand: Stand,
) -> Result<Option<String>> {
    let Some((key, _)) = key_of(root, path) else {
        return Ok(None);
    };
    let kept: Option<(i64, i64, Option<String>)> = conn
        .query_row(
            "SELECT size, modified, sha256 FROM file_index WHERE profile_id = ?1 AND path = ?2",
            params![profile_id, key],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;
    Ok(kept.and_then(|(size, modified, digest)| {
        (u64::try_from(size).ok() == Some(stand.size) && modified == stand.modified)
            .then_some(digest)
            .flatten()
    }))
}

/// The digest of a file's bytes: the one kept for it while it stands as it
/// did, else read now and kept. Nothing when it is no file, or unreadable.
pub fn digest(
    conn: &Connection,
    profile_id: &str,
    root: Option<&Path>,
    path: &Path,
) -> Result<Option<String>> {
    let Some(stand) = stand_of(path) else {
        return Ok(None);
    };
    if let Some(kept) = kept_digest(conn, profile_id, root, path, stand)? {
        return Ok(Some(kept));
    }
    let Some(read) = sha256_of(path) else {
        return Ok(None);
    };
    // Read again after the bytes: a file written while it was read is not
    // the file the digest is of, and is not kept as one.
    if stand_of(path) == Some(stand) {
        note(conn, profile_id, root, path, stand, Some(&read))?;
    }
    Ok(Some(read))
}

/// Keep what is known of a file: how it stands, which file of the disk it
/// is, and its digest when one was read. A file seen again at the same size
/// and moment keeps the digest it had.
pub fn note(
    conn: &Connection,
    profile_id: &str,
    root: Option<&Path>,
    path: &Path,
    stand: Stand,
    digest: Option<&str>,
) -> Result<()> {
    let Some((key, rooted)) = key_of(root, path) else {
        return Ok(());
    };
    let known = identity(path);
    conn.execute(
        "INSERT INTO file_index
             (profile_id, path, rooted, size, modified, volume, file_index, sha256, seen_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
         ON CONFLICT (profile_id, path) DO UPDATE SET
             rooted = excluded.rooted,
             volume = excluded.volume,
             file_index = excluded.file_index,
             seen_at = excluded.seen_at,
             sha256 = CASE
                 WHEN excluded.sha256 IS NOT NULL THEN excluded.sha256
                 WHEN file_index.size = excluded.size
                      AND file_index.modified = excluded.modified THEN file_index.sha256
                 ELSE NULL
             END,
             size = excluded.size,
             modified = excluded.modified",
        params![
            profile_id,
            key,
            rooted,
            i64::try_from(stand.size).unwrap_or(i64::MAX),
            stand.modified,
            known.map(|one| one.volume.to_string()),
            known.map(|one| one.index.to_string()),
            digest,
            crate::time::now(),
        ],
    )?;
    Ok(())
}

/// Forget the files of a space a full reading of the disk did not meet
/// again: each one it met was noted at or after `seen_since`.
pub fn forget_except(conn: &Connection, profile_id: &str, seen_since: &str) -> Result<usize> {
    Ok(conn.execute(
        "DELETE FROM file_index WHERE profile_id = ?1 AND seen_at < ?2",
        params![profile_id, seen_since],
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn space() -> (Connection, String, tempfile::TempDir) {
        let (conn, profile_id, dir) = crate::fixtures::workspace_with_media();
        (conn, profile_id, dir)
    }

    #[test]
    fn a_digest_is_read_once_and_kept_while_the_file_stands() {
        let (conn, profile_id, dir) = space();
        let root = dir.path().join("root");
        std::fs::create_dir_all(root.join("raw")).unwrap();
        let file = root.join("raw").join("Take.wav");
        std::fs::write(&file, b"one take").unwrap();

        let first = digest(&conn, &profile_id, Some(&root), &file)
            .unwrap()
            .unwrap();
        assert_eq!(first, sha256_of(&file).unwrap());
        // Kept by its steps below the media folder, in one case on Windows.
        let (key, rooted): (String, bool) = conn
            .query_row("SELECT path, rooted FROM file_index", [], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .unwrap();
        assert!(rooted);
        assert_eq!(
            key,
            if cfg!(windows) {
                "raw/take.wav"
            } else {
                "raw/Take.wav"
            }
        );

        // Kept: the same file asks nothing of the disk's bytes again.
        let stand = stand_of(&file).unwrap();
        assert_eq!(
            kept_digest(&conn, &profile_id, Some(&root), &file, stand).unwrap(),
            Some(first.clone())
        );

        // Written again, the kept digest is not its own any more.
        std::fs::write(&file, b"another take, longer").unwrap();
        let now = stand_of(&file).unwrap();
        assert_eq!(
            kept_digest(&conn, &profile_id, Some(&root), &file, now).unwrap(),
            None
        );
        let second = digest(&conn, &profile_id, Some(&root), &file)
            .unwrap()
            .unwrap();
        assert_ne!(first, second);
    }

    #[test]
    fn a_file_outside_the_media_folder_is_kept_by_its_whole_path() {
        let (conn, profile_id, dir) = space();
        let file = dir.path().join("elsewhere.png");
        std::fs::write(&file, b"picture").unwrap();
        digest(&conn, &profile_id, Some(&dir.path().join("root")), &file).unwrap();
        let rooted: bool = conn
            .query_row("SELECT rooted FROM file_index", [], |row| row.get(0))
            .unwrap();
        assert!(!rooted);
    }

    #[test]
    fn seen_again_unchanged_a_file_keeps_its_digest() {
        let (conn, profile_id, dir) = space();
        let file = dir.path().join("a.wav");
        std::fs::write(&file, b"bytes").unwrap();
        let read = digest(&conn, &profile_id, None, &file).unwrap().unwrap();
        let stand = stand_of(&file).unwrap();
        note(&conn, &profile_id, None, &file, stand, None).unwrap();
        assert_eq!(
            kept_digest(&conn, &profile_id, None, &file, stand).unwrap(),
            Some(read)
        );
    }

    #[test]
    fn edges_tell_two_large_files_apart_without_a_whole_read() {
        let dir = tempfile::tempdir().unwrap();
        let size = 3 << 20;
        let mut one = vec![7u8; size];
        let two = one.clone();
        one[size - 1] = 8;
        std::fs::write(dir.path().join("one.bin"), &one).unwrap();
        std::fs::write(dir.path().join("two.bin"), &two).unwrap();
        std::fs::write(dir.path().join("three.bin"), &two).unwrap();
        let edges = |name: &str| edges_of(&dir.path().join(name), size as u64).unwrap();
        assert_ne!(edges("one.bin"), edges("two.bin"));
        assert_eq!(edges("two.bin"), edges("three.bin"));
    }
}
