//! What a space's files take, on the disk and in the cloud, and what its
//! rules would free (v0.201, tasks 3205 and 3206).
//!
//! Read in one pass over the space's works, each work's files as its Files
//! tab lists them: a work's weight here is the sum of what a person sees on
//! its tab. The media folder's own total is read from the disk, so a file no
//! work lists is counted all the same.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde::Serialize;

use super::{Standing, key_of, local_of, marks, place_of, queue, record};
use crate::error::Result;
use crate::file_index::stand_of;
use crate::profile::config::{OffloadRule, ProfileConfig};
use crate::work::{Work, WorkFilter};
use crate::work_files::{FileRole, Lies};

/// How many works the summary names as the heaviest.
pub const HEAVIEST: usize = 8;

/// A count of files and what they take.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(rename = "StorageTally")]
pub struct Tally {
    pub files: usize,
    #[ts(type = "number")]
    pub bytes: u64,
}

impl Tally {
    fn add(&mut self, bytes: u64) {
        self.files += 1;
        self.bytes += bytes;
    }
}

/// One of the heaviest works.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(rename = "StorageWork")]
pub struct Heavy {
    pub work_id: String,
    pub title: String,
    pub kind: String,
    /// What its files take on this disk.
    pub here: Tally,
    /// What of it lives only in the cloud.
    pub only_there: Tally,
}

/// A file the rules would free.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(rename = "OffloadFile")]
pub struct OffloadFile {
    /// Where it is on the disk, whole.
    pub path: String,
    /// Where it is inside the work's folder, `/` between the steps.
    pub relative: String,
    #[ts(type = "number")]
    pub size: u64,
    /// In the cloud already as it stands: freed without a byte sent.
    pub up: bool,
}

/// A work whose files the rules would free.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(rename = "OffloadWork")]
pub struct OffloadWork {
    pub work_id: String,
    pub title: String,
    pub kind: String,
    pub files: Vec<OffloadFile>,
}

/// What the rules would free now, heaviest work first.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct Offload {
    pub works: Vec<OffloadWork>,
    /// Every file named, the works together.
    pub total: Tally,
    /// What of it goes up first: the rest is in the cloud already.
    pub to_send: Tally,
}

/// The disk the media folder is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(rename = "StorageDisk")]
pub struct Disk {
    #[ts(type = "number")]
    pub free: u64,
    #[ts(type = "number")]
    pub total: u64,
}

/// What a space's files take.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct FileStorage {
    /// Whether the space has a media folder on this machine: without one
    /// there is nothing to read.
    pub root: bool,
    /// Every file under the media folder the space lists.
    pub here: Tally,
    /// In the cloud and here, the same: freed without a byte sent.
    pub up: Tally,
    /// In the cloud only: their places on the disk freed.
    pub only_there: Tally,
    pub heaviest: Vec<Heavy>,
    pub offload: Offload,
    /// None when the system would not say.
    pub disk: Option<Disk>,
}

/// What the files of the space `profile_id` take, and what its rules would
/// free on `today` (`YYYY-MM-DD`). `media` is the space's own files, where
/// the pictures of freed files are kept.
pub fn read(
    conn: &Connection,
    config: &ProfileConfig,
    profile_id: &str,
    media: &Path,
    today: &str,
) -> Result<FileStorage> {
    let Some(root) = crate::folder::root(conn, profile_id)?.map(PathBuf::from) else {
        return Ok(FileStorage::default());
    };
    let files = config.files();
    let mut storage = FileStorage {
        root: true,
        disk: disk_of(&root),
        ..FileStorage::default()
    };
    for (_, stand) in super::files_under(&root, &files.hidden) {
        storage.here.add(stand.size);
    }
    for known in record::all(conn, profile_id)? {
        match record::standing(Some(&known), stand_of(&local_of(&root, &known.written))) {
            Some(Standing::Up) => storage.up.add(known.size),
            Some(Standing::OnlyThere) => storage.only_there.add(known.size),
            _ => {}
        }
    }

    // The rules free nothing while the space has no place in a cloud: a
    // file leaves the disk only once it is there (ADR 0113).
    let rules: &[OffloadRule] = if files.cloud.place().is_some() {
        &files.cloud.rules
    } else {
        &[]
    };
    let waiting: BTreeSet<String> = queue::list(conn, profile_id)?
        .into_iter()
        .map(|transfer| key_of(&transfer.written))
        .collect();
    let mut heaviest = Vec::new();
    for work in crate::work::list(conn, profile_id, &WorkFilter::default())? {
        let listed = crate::work_files::of_work(conn, config, &work)?;
        let on_disk: Vec<_> = listed
            .files
            .into_iter()
            .filter(|file| file.lies == Lies::Folder && !file.missing)
            .collect();
        let mut weight = Heavy {
            work_id: work.id.clone(),
            title: work.title.clone(),
            kind: work.kind.clone(),
            here: Tally::default(),
            only_there: Tally::default(),
        };
        for file in &on_disk {
            weight.here.add(file.size);
        }
        for mark in marks::of_work(conn, config, &work, media)?.marks {
            if mark.standing == Standing::OnlyThere {
                weight.only_there.add(mark.size);
            }
        }
        if weight.here.bytes > 0 || weight.only_there.bytes > 0 {
            heaviest.push(weight);
        }

        let named: Vec<&OffloadRule> = if rules.is_empty() || holds_back(conn, config, &work)? {
            Vec::new()
        } else {
            let days = days_since(&went_out(conn, config, &work)?, today);
            rules
                .iter()
                .filter(|rule| rule.names(&work.status, days))
                .collect()
        };
        if named.is_empty() {
            continue;
        }
        let mut freed = Vec::new();
        for file in on_disk {
            let Some(relative) = file.relative.clone() else {
                continue;
            };
            // What the work wears stays where the window draws it from.
            if file.roles.contains(&FileRole::Cover)
                || !named.iter().any(|rule| rule.takes(&relative))
            {
                continue;
            }
            let path = PathBuf::from(&file.path);
            let Some(placed) = place_of(&root, "/", &path) else {
                continue;
            };
            if waiting.contains(&placed.key) {
                continue;
            }
            let known = record::get(conn, profile_id, &placed.key)?;
            let up = record::standing(known.as_ref(), stand_of(&path)) == Some(Standing::Up);
            storage.offload.total.add(file.size);
            if !up {
                storage.offload.to_send.add(file.size);
            }
            freed.push(OffloadFile {
                path: file.path,
                relative,
                size: file.size,
                up,
            });
        }
        if !freed.is_empty() {
            storage.offload.works.push(OffloadWork {
                work_id: work.id,
                title: work.title,
                kind: work.kind,
                files: freed,
            });
        }
    }
    heaviest.sort_by(|a, b| {
        b.here
            .bytes
            .cmp(&a.here.bytes)
            .then_with(|| b.only_there.bytes.cmp(&a.only_there.bytes))
            .then_with(|| a.title.cmp(&b.title))
    });
    heaviest.truncate(HEAVIEST);
    storage.heaviest = heaviest;
    let weight = |work: &OffloadWork| work.files.iter().map(|file| file.size).sum::<u64>();
    storage.offload.works.sort_by(|a, b| {
        weight(b)
            .cmp(&weight(a))
            .then_with(|| a.title.cmp(&b.title))
    });
    Ok(storage)
}

/// Whether the work, or anything made from it, still has a release to go
/// out: its files may be wanted for it, and no rule frees them.
pub(crate) fn holds_back(conn: &Connection, config: &ProfileConfig, work: &Work) -> Result<bool> {
    let pending = |status: &str| status != crate::release::RELEASED;
    if crate::release::of_work(conn, &work.id)?.is_some_and(|release| pending(&release.status)) {
        return Ok(true);
    }
    Ok(crate::publication::of(conn, config, &work.id)?
        .items
        .iter()
        .any(|item| {
            item.release
                .as_ref()
                .is_some_and(|going| pending(&going.status))
        }))
}

/// When the work last went out - itself, or anything made from it - or,
/// never out, when it last changed.
fn went_out(conn: &Connection, config: &ProfileConfig, work: &Work) -> Result<String> {
    Ok(last_out(conn, config, work)?.unwrap_or_else(|| work.updated_at.clone()))
}

/// When the work last went out - itself, or anything made from it - when
/// anything has.
pub(crate) fn last_out(
    conn: &Connection,
    config: &ProfileConfig,
    work: &Work,
) -> Result<Option<String>> {
    let own = crate::release::of_work(conn, &work.id)?
        .filter(|release| release.status == crate::release::RELEASED)
        .and_then(|release| release.released_at);
    let made = crate::publication::of(conn, config, &work.id)?
        .items
        .into_iter()
        .filter_map(|item| item.release)
        .filter(|going| going.status == crate::release::RELEASED)
        .filter_map(|going| going.released_at);
    Ok(own.into_iter().chain(made).max())
}

/// Whole days from the day `moment` falls on to `today`, both read by their
/// first ten letters; none passed when either is no day.
pub(crate) fn days_since(moment: &str, today: &str) -> i64 {
    let format = time::macros::format_description!("[year]-[month]-[day]");
    let day = |text: &str| time::Date::parse(text.get(..10)?, &format).ok();
    match (day(moment), day(today)) {
        (Some(then), Some(now)) => (now - then).whole_days(),
        _ => 0,
    }
}

/// How much room the disk `root` is on has, and in all.
fn disk_of(root: &Path) -> Option<Disk> {
    Some(Disk {
        free: fs4::available_space(root).ok()?,
        total: fs4::total_space(root).ok()?,
    })
}

#[cfg(test)]
mod tests {
    use super::days_since;

    #[test]
    fn days_are_counted_by_the_calendar() {
        assert_eq!(days_since("2026-11-14T23:59:00.000Z", "2026-12-14"), 30);
        assert_eq!(days_since("2026-12-14", "2026-12-14"), 0);
        assert_eq!(days_since("not a day", "2026-12-14"), 0);
    }
}
