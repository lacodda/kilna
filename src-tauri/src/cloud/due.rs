//! A release's files back on the disk before it goes out (v0.201, task
//! 3207).
//!
//! A file freed to the cloud is drawn in its place and comes back on a
//! press. The file a release goes out as cannot wait for the press: the
//! upload is due at its hour, and the person may be away. So a release booked
//! within [`AHEAD_DAYS`] that has its finished file or its cover only in the
//! cloud asks for them back, by itself - the runner asks while the window is
//! open, and asks again on the next start for whatever it missed.

use std::path::{Path, PathBuf};

use rusqlite::{Connection, params};

use super::{Standing, key_of, marks, place_of, queue, record};
use crate::error::Result;
use crate::file_index::stand_of;
use crate::folder::{self, FileState};
use crate::profile::config::ProfileConfig;
use crate::work::Work;

/// How many days ahead of its day a release's files come back: room for a
/// file of gigabytes over a slow line, and for a day the machine is off.
pub const AHEAD_DAYS: i64 = 3;

/// Ask the cloud for the files of every release of `profile_id` booked on
/// or before `AHEAD_DAYS` after `today` (`YYYY-MM-DD`) and not out yet, that
/// live only there and are not asked for already. `media` is the space's own
/// files. Gives the steps, below the media folder, of each file asked for.
pub fn ask(
    conn: &Connection,
    config: &ProfileConfig,
    profile_id: &str,
    media: &Path,
    today: &str,
    at: &str,
) -> Result<Vec<String>> {
    let Some(root) = folder::root(conn, profile_id)?.map(PathBuf::from) else {
        return Ok(Vec::new());
    };
    if config.files().cloud.place().is_none() {
        return Ok(Vec::new());
    }
    let Some(until) = day_after(today, AHEAD_DAYS) else {
        return Ok(Vec::new());
    };
    let mut statement = conn.prepare(
        "SELECT DISTINCT r.work_id FROM release r JOIN work w ON w.id = r.work_id
          WHERE w.profile_id = ?1 AND r.status <> ?2 AND r.scheduled_at IS NOT NULL
            AND substr(r.scheduled_at, 1, 10) <= ?3",
    )?;
    let due: Vec<String> = statement
        .query_map(
            params![profile_id, crate::release::RELEASED, until],
            |row| row.get(0),
        )?
        .collect::<rusqlite::Result<_>>()?;
    let waiting: Vec<String> = queue::list(conn, profile_id)?
        .into_iter()
        .map(|transfer| key_of(&transfer.written))
        .collect();
    let mut asked = Vec::new();
    for work_id in due {
        let Some(work) = crate::work::get(conn, &work_id)? else {
            continue;
        };
        for wanted in wanted(conn, config, profile_id, &root, &work, media)? {
            let Some(placed) = place_of(&root, "/", Path::new(&wanted)) else {
                continue;
            };
            if waiting.contains(&placed.key) || asked.contains(&placed.written) {
                continue;
            }
            let Some(known) = record::get(conn, profile_id, &placed.key)? else {
                continue;
            };
            queue::ask(
                conn,
                profile_id,
                &placed.written,
                queue::Direction::Down,
                false,
                known.size,
                None,
                at,
            )?;
            asked.push(placed.written);
        }
    }
    Ok(asked)
}

/// The files of `work` a release goes out with that live only in the cloud:
/// its cover, and the file it is finished as - the one chosen, or, by the
/// kind's rule, the newest the rule names, the disk's and the cloud's
/// together, as the rule would have found it before its place was freed.
fn wanted(
    conn: &Connection,
    config: &ProfileConfig,
    profile_id: &str,
    root: &Path,
    work: &Work,
    media: &Path,
) -> Result<Vec<String>> {
    let away: Vec<marks::CloudMark> = marks::of_work(conn, config, work, media)?
        .marks
        .into_iter()
        .filter(|mark| mark.standing == Standing::OnlyThere)
        .collect();
    if away.is_empty() {
        return Ok(Vec::new());
    }
    let mut wanted = Vec::new();

    let cover = crate::asset::for_work(conn, &work.id)?
        .into_iter()
        .rfind(|record| record.kind == crate::asset::COVER);
    if let Some(cover) = cover
        && let Some(mark) = away
            .iter()
            .find(|mark| folder::same_place(Path::new(&mark.path), Path::new(&cover.path)))
    {
        wanted.push(mark.path.clone());
    }

    let located = folder::locate(conn, config, work)?;
    let finished = &located.file;
    match (finished.state, finished.relative.as_deref()) {
        (FileState::ChosenMissing, Some(chosen)) => {
            if let Some(mark) = away
                .iter()
                .find(|mark| key_of(&mark.relative) == key_of(chosen))
            {
                wanted.push(mark.path.clone());
            }
        }
        (FileState::Found | FileState::NotYet, _) => {
            if let Some(rule) = finished.rule.as_deref() {
                let named = folder::named_prefix(conn, config, work);
                let on_disk = finished
                    .path
                    .as_deref()
                    .and_then(|path| stand_of(Path::new(path)))
                    .map(|stand| stand.modified);
                let newest_away = away
                    .iter()
                    .filter(|mark| {
                        folder::rule_takes(rule, &mark.relative)
                            && named.as_deref().is_none_or(|prefix| {
                                let name = mark.relative.rsplit('/').next().unwrap_or_default();
                                folder::is_named_after(name, prefix)
                            })
                    })
                    .filter_map(|mark| {
                        let placed = place_of(root, "/", Path::new(&mark.path))?;
                        let known = record::get(conn, profile_id, &placed.key).ok()??;
                        Some((known.modified.unwrap_or(i64::MIN), mark))
                    })
                    .max_by_key(|(modified, _)| *modified);
                if let Some((modified, mark)) = newest_away
                    && on_disk.is_none_or(|here| modified > here)
                {
                    wanted.push(mark.path.clone());
                }
            }
        }
        _ => {}
    }
    Ok(wanted)
}

/// The day `days` after `today` (`YYYY-MM-DD`), as the same text.
fn day_after(today: &str, days: i64) -> Option<String> {
    let format = time::macros::format_description!("[year]-[month]-[day]");
    let day = time::Date::parse(today.get(..10)?, &format).ok()?;
    (day + time::Duration::days(days)).format(&format).ok()
}

#[cfg(test)]
mod tests {
    use super::day_after;

    #[test]
    fn three_days_ahead_crosses_a_month() {
        assert_eq!(day_after("2026-12-30", 3).as_deref(), Some("2027-01-02"));
        assert_eq!(day_after("nonsense", 3), None);
    }
}
