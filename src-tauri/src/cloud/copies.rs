//! A space's own copies in its cloud (v0.222, ADR 0123).
//!
//! The copies kilna keeps of a space's database go to the space's cloud
//! folder, squeezed, into a corner of its own - `.kilna/backups` - which no
//! work's folder is and which taking stock passes over. The disk keeps the
//! newest few; a copy beyond them leaves it only once the cloud has shown it
//! whole, asked again just before. The cloud keeps a copy for as long as the
//! space says, and the newest few whatever their age.
//!
//! What went up is written beside the copies, in `backups/cloud.json`, not
//! in the database: putting a copy back over the space puts back the
//! database's past, and what the cloud holds is not part of that past.

use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::Cloud;
use super::carry::Following;
use crate::error::{Error, Result};
use crate::exchange::backup::{self, BackupKind, KEPT_DIR, KeptBackup};
use crate::plugin::storage::{Entry, allowance, asking, remote_path};

/// The corner of a space's cloud folder that is kilna's own, not a work's.
pub const OWN_DIR: &str = ".kilna";
/// Where in that corner the copies go.
const COPIES_DIR: &str = "backups";
/// The file beside the copies that says which went up.
const SENT_FILE: &str = "cloud.json";
/// Where a copy is squeezed before it goes, and lands when it comes back:
/// in the copies' folder, under a name the list of copies passes over.
const WORK_DIR: &str = ".cloud";
/// What a squeezed copy's name ends with.
const SQUEEZED: &str = ".zst";
/// How hard a copy is squeezed: about eight times smaller in under a second
/// on a space of 350 MB - measured; the next levels gain a fifth for four
/// times the wait.
const LEVEL: i32 = 3;
/// How many of the newest copies the cloud keeps whatever their age: a
/// space not opened for a season still has some.
pub const CLOUD_KEEPS_AT_LEAST: usize = 3;

/// Whether a file's steps below the cloud folder lie in kilna's own corner.
pub fn is_own(written: &str) -> bool {
    let first = written.split('/').next().unwrap_or_default();
    first.eq_ignore_ascii_case(OWN_DIR)
}

/// The cloud folder the copies of a space whose files are in `folder` go to.
pub fn remote_dir(folder: &str) -> String {
    remote_path(&format!("{folder}/{OWN_DIR}/{COPIES_DIR}"))
}

/// The name a copy has in the cloud. A copy kilna named keeps its name; one
/// taken outside kilna goes by its kind and the moment of its file - a
/// folder's copy as one database - so the cloud's list alone says when
/// each was taken, should what went up be lost. Two of one second are told
/// apart by a count, as kilna's own are. `all` is every copy on the disk.
fn remote_name(copy: &KeptBackup, all: &[KeptBackup]) -> String {
    let outside = |one: &KeptBackup| one.folder || backup::named(&one.name).is_none();
    if !outside(copy) {
        return format!("{}{SQUEEZED}", copy.name);
    }
    let stamp = backup::stamp(&copy.made_at);
    let before = all
        .iter()
        .filter(|one| outside(one) && one.name < copy.name && backup::stamp(&one.made_at) == stamp)
        .count();
    let count = if before == 0 {
        String::new()
    } else {
        format!("~{}", before + 1)
    };
    format!(
        "{}{stamp}{count}.db{SQUEEZED}",
        BackupKind::Outside.prefix()
    )
}

/// A copy the cloud holds, as this machine saw it go up or listed it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sent {
    /// The copy's name on the disk, as [`backup::kept`] gives it.
    pub name: String,
    pub kind: BackupKind,
    pub made_at: String,
    /// What it took on the disk when it went: a copy by the same name and
    /// another size is another copy.
    pub bytes: u64,
    /// Its whole path in the cloud.
    pub remote: String,
    /// What it takes there, squeezed.
    pub remote_bytes: u64,
    /// When it went, or was found there.
    pub sent_at: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct SentFile {
    copies: Vec<Sent>,
}

/// One writer of what went up at a time: the runner writes down a copy it
/// sent while the window may be taking the cloud's list for the truth, and
/// a write read before the other's lands would undo it.
static WRITING: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn writing() -> std::sync::MutexGuard<'static, ()> {
    WRITING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn sent_path(folder: &Path) -> PathBuf {
    folder.join(KEPT_DIR).join(SENT_FILE)
}

/// The copies of the space in `folder` known to be in its cloud. A file that
/// cannot be read says none: every copy is asked of the cloud again, which
/// finds the ones it holds without sending them twice.
pub fn sent(folder: &Path) -> Vec<Sent> {
    std::fs::read(sent_path(folder))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<SentFile>(&bytes).ok())
        .map(|file| file.copies)
        .unwrap_or_default()
}

/// The space is set to another cloud (v1.26, ADR 0184): what is known of its
/// copies in the place `before` is put aside, and what was known of `now` put
/// back. A list that cannot be moved is no more than asked of the cloud again.
pub fn settle(folder: &Path, before: &str, now: &str) {
    let _one = writing();
    let kept = |place: &str| {
        let name: String = place
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { '-' })
            .collect();
        folder.join(KEPT_DIR).join(format!("cloud-{name}.json"))
    };
    let current = sent_path(folder);
    if current.is_file() && std::fs::rename(&current, kept(before)).is_err() {
        let _ = std::fs::remove_file(&current);
    }
    let _ = std::fs::rename(kept(now), current);
}

/// Write down what the cloud holds, whole or not at all.
fn write_sent(folder: &Path, copies: Vec<Sent>) -> Result<()> {
    let path = sent_path(folder);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let part = path.with_extension("json.part");
    let text = serde_json::to_vec_pretty(&SentFile { copies })
        .map_err(|cause| Error::Internal(format!("could not write what went up: {cause}")))?;
    std::fs::write(&part, text)?;
    std::fs::rename(&part, &path)?;
    Ok(())
}

/// Whether `copy` is the one `known` says went up.
fn is(known: &Sent, copy: &KeptBackup) -> bool {
    known.name == copy.name && known.bytes == copy.bytes
}

/// The copies on the disk the cloud is not known to hold, newest first: the
/// newest goes first, as it is the one a restore would want.
pub fn unsent(folder: &Path) -> Result<Vec<KeptBackup>> {
    let known = sent(folder);
    Ok(backup::kept(folder)?
        .into_iter()
        .filter(|copy| !known.iter().any(|one| is(one, copy)))
        .collect())
}

/// Squeeze a copy into the work folder, ready to go up. A copy whose log
/// holds writes - one taken with the space open, outside kilna - is read
/// through SQLite first, which alone reads it whole: from files of its own
/// in the work folder, never in place, as a reading leaves files beside
/// what it reads and the copy would no longer be the one sent.
fn squeeze(folder: &Path, copy: &KeptBackup, name: &str) -> Result<PathBuf> {
    let work = folder.join(KEPT_DIR).join(WORK_DIR);
    std::fs::create_dir_all(&work)?;
    let squeezed = work.join(name);
    let part = with_suffix(&squeezed, ".part");
    let snapshot = work.join(format!("{}.whole", copy.name));
    let source = if copy.logs_writes() {
        let _ = std::fs::remove_file(&snapshot);
        let aside = work.join(format!("{}.aside", copy.name));
        let taken = (|| -> Result<()> {
            let _ = std::fs::remove_dir_all(&aside);
            std::fs::create_dir_all(&aside)?;
            let database = aside.join("kilna.db");
            std::fs::copy(&copy.path, &database)?;
            std::fs::copy(
                with_suffix(Path::new(&copy.path), "-wal"),
                with_suffix(&database, "-wal"),
            )?;
            // Read and written: SQLite takes the log in as it opens.
            let reading = rusqlite::Connection::open(&database)?;
            backup::write_database(&reading, &snapshot)?;
            Ok(())
        })();
        let _ = std::fs::remove_dir_all(&aside);
        taken?;
        snapshot.clone()
    } else {
        PathBuf::from(&copy.path)
    };
    let squeezing = (|| -> std::io::Result<()> {
        let mut from = BufReader::new(std::fs::File::open(&source)?);
        let into = BufWriter::new(std::fs::File::create(&part)?);
        let mut encoder = zstd::stream::Encoder::new(into, LEVEL)?;
        std::io::copy(&mut from, &mut encoder)?;
        encoder.finish()?.flush()?;
        Ok(())
    })();
    let _ = std::fs::remove_file(&snapshot);
    if let Err(cause) = squeezing {
        let _ = std::fs::remove_file(&part);
        return Err(cause.into());
    }
    std::fs::rename(&part, &squeezed)?;
    Ok(squeezed)
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

/// Send one copy to the cloud folder `folder`, squeezed, and write it down.
///
/// The cloud is asked first what it holds at the place: the same size is
/// this copy, sent before a quit, and not sent again. What went up is read
/// back with a reading of its own before it is written down - a client that
/// answers for an upload it never checked would otherwise let the disk's
/// copy go - and the copy must still be the one squeezed.
pub fn send(
    cloud: &dyn Cloud,
    space: &Path,
    folder: &str,
    copy: &KeptBackup,
    following: &mut Following<'_>,
    at: &str,
) -> Result<Sent> {
    let name = remote_name(copy, &backup::kept(space)?);
    let squeezed = squeeze(space, copy, &name)?;
    let sent = (|| -> Result<Sent> {
        let size = std::fs::metadata(&squeezed)?.len();
        let remote = remote_path(&format!("{}/{name}", remote_dir(folder)));
        let there = cloud.stat(&remote, following.run(asking()))?;
        if there.as_ref().and_then(|entry| entry.size) != Some(size) {
            if there.is_some() {
                cloud.remove(&remote, following.run(asking()))?;
            }
            cloud.put(&squeezed, &remote, size, following.run(allowance(size)))?;
            let there = cloud.stat(&remote, following.run(asking()))?;
            if there.as_ref().and_then(|entry| entry.size) != Some(size) {
                return Err(Error::refused("cloud.notThere").param("path", remote));
            }
        }
        let now = backup::kept(space)?
            .into_iter()
            .find(|one| one.name == copy.name);
        if now.as_ref().map(|one| one.bytes) != Some(copy.bytes) {
            return Err(
                Error::refused("cloud.changedWhileSending").param("path", copy.path.clone())
            );
        }
        Ok(Sent {
            name: copy.name.clone(),
            kind: copy.kind,
            made_at: copy.made_at.clone(),
            bytes: copy.bytes,
            remote,
            remote_bytes: size,
            sent_at: at.to_owned(),
        })
    })();
    let _ = std::fs::remove_file(&squeezed);
    let sent = sent?;
    let _writing = writing();
    let mut known = self::sent(space);
    // One record a copy, and one a place in the cloud: a list read without
    // this machine's record names the copy by its cloud name.
    known.retain(|one| one.name != sent.name && one.remote != sent.remote);
    known.push(sent.clone());
    write_sent(space, known)?;
    Ok(sent)
}

/// Let the copies beyond the newest `keep` leave the disk - each only once
/// the cloud, asked now, shows it whole. A copy the cloud does not hold, or
/// holds of another size, stays. So does the newest one from before an alpha
/// (v1.38): it is put back by a kilna that cannot open the space, and knows
/// nothing of its cloud. Gives the names that went.
pub fn trim(
    cloud: &dyn Cloud,
    space: &Path,
    keep: usize,
    following: &mut Following<'_>,
) -> Result<Vec<String>> {
    let known = sent(space);
    let mut gone = Vec::new();
    let kept = backup::kept(space)?;
    let way_back = kept
        .iter()
        .find(|one| one.kind == BackupKind::BeforeAlpha)
        .map(|one| one.name.clone());
    for copy in kept.into_iter().skip(keep) {
        if Some(&copy.name) == way_back.as_ref() {
            continue;
        }
        let Some(record) = known.iter().find(|one| is(one, &copy)) else {
            continue;
        };
        let there = cloud.stat(&record.remote, following.run(asking()))?;
        if there.and_then(|entry| entry.size) != Some(record.remote_bytes) {
            continue;
        }
        backup::remove(&copy)?;
        gone.push(copy.name);
    }
    Ok(gone)
}

/// What a name in the cloud says of the copy it is: its name on the disk,
/// its kind and the moment it was taken. A name kilna did not give says
/// nothing, and is never let go by age.
fn of_remote(name: &str) -> Option<(String, BackupKind, String)> {
    let local = name.strip_suffix(SQUEEZED)?;
    let (kind, made_at) = backup::named(local)?;
    Some((local.to_owned(), kind, made_at))
}

/// The copies the cloud folder `folder` holds, as its listing shows them,
/// newest first. A folder not made yet holds none.
pub fn listed(
    cloud: &dyn Cloud,
    space: &Path,
    folder: &str,
    following: &mut Following<'_>,
) -> Result<Vec<Sent>> {
    let dir = remote_dir(folder);
    // Asked first whether the folder is there: a cloud says a folder never
    // made is missing in a way of its own, and not one copy is a list of
    // none.
    if cloud.stat(&dir, following.run(asking()))?.is_none() {
        return Ok(Vec::new());
    }
    let entries = cloud.list(&dir, following.run(asking()))?;
    let known = sent(space);
    let below = format!("{dir}/");
    let mut found: Vec<Sent> = entries
        .iter()
        .filter(|entry| !entry.folder)
        .filter_map(|entry: &Entry| {
            let remote = remote_path(&entry.path);
            let name = remote.strip_prefix(&below)?.to_owned();
            if name.contains('/') {
                return None;
            }
            let size = entry.size.unwrap_or(0);
            // What this machine sent says more than the name: a copy taken
            // outside kilna is dated by its file, not by a name kilna gave.
            if let Some(record) = known.iter().find(|one| one.remote == remote) {
                return Some(Sent {
                    remote_bytes: size,
                    ..record.clone()
                });
            }
            let (local, kind, made_at) = of_remote(&name)?;
            Some(Sent {
                name: local,
                kind,
                made_at,
                bytes: 0,
                remote,
                remote_bytes: size,
                sent_at: String::new(),
            })
        })
        .collect();
    found.sort_by(|a, b| (&b.made_at, &b.name).cmp(&(&a.made_at, &a.name)));
    Ok(found)
}

/// Take what the cloud's listing shows as what it holds: a copy sent from
/// another machine, or before the space was put back, is known again, and
/// one the cloud no longer has is forgotten.
///
/// The runner may write a copy down while the list is read: what is written
/// by then is read again here, a copy the list holds keeps this machine's
/// record of it, and one written down since the list was asked for -
/// `since` - stays, as the list may have been read before it went up.
pub fn reconcile(space: &Path, listed: &[Sent], since: &str) -> Result<()> {
    let _writing = writing();
    let now = sent(space);
    let mut known: Vec<Sent> = listed
        .iter()
        .map(|there| {
            now.iter()
                .find(|one| one.remote == there.remote)
                .map_or_else(
                    || there.clone(),
                    |one| Sent {
                        remote_bytes: there.remote_bytes,
                        ..one.clone()
                    },
                )
        })
        .collect();
    for one in now {
        if one.sent_at.as_str() >= since && !known.iter().any(|it| it.remote == one.remote) {
            known.push(one);
        }
    }
    write_sent(space, known)
}

/// Let go of the copies the cloud has kept longer than `days` (0 keeps
/// them all), all but the newest [`CLOUD_KEEPS_AT_LEAST`]. Only copies whose
/// moment is known go; what kilna cannot date stays. Gives the names that
/// went.
pub fn prune(
    cloud: &dyn Cloud,
    space: &Path,
    folder: &str,
    days: u32,
    today: &str,
    following: &mut Following<'_>,
) -> Result<Vec<String>> {
    if days == 0 {
        return Ok(Vec::new());
    }
    let Some(until) = day_before(today, days) else {
        return Ok(Vec::new());
    };
    let asked_at = crate::time::now();
    let there = listed(cloud, space, folder, following)?;
    let mut gone = Vec::new();
    for old in there.iter().skip(CLOUD_KEEPS_AT_LEAST) {
        let day = old.made_at.get(..10).unwrap_or_default();
        if day.is_empty() || day >= until.as_str() {
            continue;
        }
        cloud.remove(&old.remote, following.run(asking()))?;
        gone.push(old.remote.clone());
    }
    let left: Vec<Sent> = there
        .into_iter()
        .filter(|one| !gone.contains(&one.remote))
        .collect();
    reconcile(space, &left, &asked_at)?;
    Ok(gone)
}

/// The day `days` before `today` (`YYYY-MM-DD…`).
fn day_before(today: &str, days: u32) -> Option<String> {
    let format = time::macros::format_description!("[year]-[month]-[day]");
    let day = time::Date::parse(today.get(..10)?, &format).ok()?;
    let before = day.checked_sub(time::Duration::days(i64::from(days)))?;
    before.format(&format).ok()
}

/// Bring a copy back from the cloud to the copies' folder, whole, and check
/// it is a space kilna can open. Gives where it lies on the disk.
pub fn fetch(
    cloud: &dyn Cloud,
    space: &Path,
    copy: &Sent,
    following: &mut Following<'_>,
) -> Result<PathBuf> {
    let work = space.join(KEPT_DIR).join(WORK_DIR);
    std::fs::create_dir_all(&work)?;
    let squeezed = work.join(format!("{}{SQUEEZED}", copy.name));
    let part = with_suffix(&squeezed, ".part");
    let _ = std::fs::remove_file(&part);
    let brought = cloud.get(
        &copy.remote,
        &part,
        copy.remote_bytes,
        following.run(allowance(copy.remote_bytes)),
    );
    if let Err(error) = brought {
        let _ = std::fs::remove_file(&part);
        return Err(error);
    }
    let landed = std::fs::metadata(&part).map(|meta| meta.len()).ok();
    if landed != Some(copy.remote_bytes) {
        let _ = std::fs::remove_file(&part);
        return Err(Error::refused("cloud.notHere").param("path", copy.remote.clone()));
    }
    std::fs::rename(&part, &squeezed)?;
    // Unsqueezed and checked in the work folder: the reading a check is
    // leaves its files there, and the copy lands among the others clean.
    let landed = work.join(format!("{}.landed", copy.name));
    let traces = [with_suffix(&landed, "-wal"), with_suffix(&landed, "-shm")];
    let clear = || {
        for one in &traces {
            let _ = std::fs::remove_file(one);
        }
    };
    let unsqueezing = (|| -> std::io::Result<()> {
        let from = BufReader::new(std::fs::File::open(&squeezed)?);
        let mut decoder = zstd::stream::Decoder::new(from)?;
        let part = with_suffix(&landed, ".part");
        let mut to = BufWriter::new(std::fs::File::create(&part)?);
        let mut buffer = vec![0_u8; 1 << 16];
        loop {
            let read = decoder.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            to.write_all(&buffer[..read])?;
        }
        to.flush()?;
        drop(to);
        std::fs::rename(&part, &landed)
    })();
    let _ = std::fs::remove_file(&squeezed);
    if let Err(cause) = unsqueezing {
        let _ = std::fs::remove_file(with_suffix(&landed, ".part"));
        return Err(cause.into());
    }
    let checked = backup::check(&landed);
    // What the check left is empty: the copy went up whole, its log in it.
    clear();
    if let Err(error) = checked {
        let _ = std::fs::remove_file(&landed);
        return Err(error);
    }
    let into = free_name(space, &copy.name);
    if let Err(cause) = std::fs::rename(&landed, &into) {
        let _ = std::fs::remove_file(&landed);
        return Err(cause.into());
    }
    Ok(into)
}

/// Where a copy brought back lies: its own name, unless a file has it.
fn free_name(space: &Path, name: &str) -> PathBuf {
    let dir = space.join(KEPT_DIR);
    let name = if name.ends_with(".db") {
        name.to_owned()
    } else {
        format!("{name}.db")
    };
    let mut path = dir.join(&name);
    let stem = name.trim_end_matches(".db").to_owned();
    let mut count = 1;
    while path.exists() {
        count += 1;
        path = dir.join(format!("{stem}~{count}.db"));
    }
    path
}
