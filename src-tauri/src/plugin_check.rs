//! What plugins say of a work before it goes out (v1.40, ADR 0218).
//!
//! kilna knows whether a cover is chosen and a description written. It does
//! not know how loud the sound is, or whether the title is read at the size
//! of a stamp: that is a plugin's to say. A checking command is handed a work
//! and answers with lines, each good, doubtful or bad, which stand on the
//! checklist of the work's release beside kilna's own.
//!
//! An answer is kept with what it was made of ([`stamp`]) and asked for again
//! only when that has changed: another file, another version of the plugin,
//! another setting. A plugin that found nothing to read is not run.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::error::{Error, Reason, Result};
use crate::plugin::manifest::Reads;
use crate::profile::config::ProfileConfig;
use crate::work::Work;

/// How a line of a check reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
pub enum CheckVerdict {
    Ok,
    /// Worth a look, and nothing to wait for.
    Warn,
    Bad,
}

/// One thing a plugin says of a work, in its own words.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
pub struct CheckLine {
    pub title: String,
    pub verdict: CheckVerdict,
    /// Why, or how much: "4.1 s at the end".
    #[serde(default)]
    pub detail: Option<String>,
    /// Where there is more to read.
    #[serde(default)]
    pub url: Option<String>,
}

/// A checking command the window knows of: the plugins are asked for their
/// manifests once, and not again for every card opened.
#[derive(Debug, Clone, Deserialize, ts_rs::TS)]
pub struct CheckAsked {
    pub plugin: String,
    pub command: String,
    /// The plugin's version, as its manifest says it.
    pub version: String,
    pub reads: Vec<Reads>,
    /// The window's language: the lines are the plugin's to word in it.
    pub language: String,
}

/// Where a command's answer about a work stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
pub enum CheckStanding {
    /// Made of what is there now.
    Fresh,
    /// Never asked, or made of something else.
    Stale,
    /// Nothing of what it reads is there yet.
    Nothing,
}

/// What a command said of a work, and whether it still holds.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct CheckAnswer {
    pub plugin: String,
    pub command: String,
    pub standing: CheckStanding,
    /// What it would be made of now; none when there is nothing to read.
    pub stamp: Option<String>,
    pub lines: Vec<CheckLine>,
    /// Why it could not say.
    pub failed: Option<Reason>,
    pub checked_at: Option<String>,
}

/// What a command's answer about a work is made of: what it reads, the
/// plugin's version, what is set for it and the language it was asked in.
/// None when nothing it reads is there.
///
/// A file is known by its path, its size and when it was written: reading a
/// video whole to see that it is the same one would cost what the check does.
pub fn stamp(
    conn: &Connection,
    config: &ProfileConfig,
    work: &Work,
    asked: &CheckAsked,
) -> Result<Option<String>> {
    let mut read = Map::new();
    for what in &asked.reads {
        let found = match what {
            Reads::File => crate::folder::locate(conn, config, work)?
                .file
                .path
                .as_deref()
                .and_then(file_mark),
            Reads::Cover => crate::asset::cover_of(conn, &work.id)?
                .as_ref()
                .and_then(|cover| file_mark(&cover.path)),
            Reads::Text => text_mark(conn, &work.id)?,
            Reads::Release => crate::release::of_work(conn, &work.id)?
                .map(|release| json!([release.kind, release.meta, release.url])),
        };
        if let Some(found) = found {
            read.insert(what.word().to_owned(), found);
        }
    }
    if read.is_empty() {
        return Ok(None);
    }
    let kept = crate::plugin::settings::kept(conn, &asked.plugin)?;
    Ok(Some(crate::origin::digest(&json!({
        "read": read,
        "version": asked.version,
        "settings": kept.settings,
        "language": crate::plugin::language_of(Some(&asked.language)),
    }))))
}

fn file_mark(path: &str) -> Option<Value> {
    let known = std::fs::metadata(Path::new(path)).ok()?;
    let written = known
        .modified()
        .ok()
        .and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |since| since.as_secs());
    Some(json!([path, known.len(), written]))
}

/// The newest text of each role, by its id and when it was last written.
fn text_mark(conn: &Connection, work_id: &str) -> Result<Option<Value>> {
    let mut statement = conn.prepare(
        "SELECT role, id, coalesce(edited_at, created_at) FROM work_version
          WHERE work_id = ?1 ORDER BY role, revision",
    )?;
    let rows = statement.query_map(params![work_id], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
        ))
    })?;
    let mut newest = Map::new();
    for row in rows {
        let (role, id, written) = row?;
        newest.insert(role, json!([id, written]));
    }
    Ok((!newest.is_empty()).then_some(Value::Object(newest)))
}

/// What each command asked about has said of a work, and where that stands.
pub fn answers(conn: &Connection, work_id: &str, asked: &[CheckAsked]) -> Result<Vec<CheckAnswer>> {
    let work = crate::work::get(conn, work_id)?.ok_or_else(|| Error::not_found("work", work_id))?;
    let config = crate::profile::config_for(conn, &work.profile_id)?;
    asked
        .iter()
        .map(|one| {
            let now = stamp(conn, &config, &work, one)?;
            let kept = kept(conn, work_id, &one.plugin, &one.command)?;
            Ok(answer(one, now, kept))
        })
        .collect()
}

struct Kept {
    stamp: String,
    lines: Vec<CheckLine>,
    failed: Option<Reason>,
    checked_at: String,
}

fn answer(asked: &CheckAsked, now: Option<String>, kept: Option<Kept>) -> CheckAnswer {
    let standing = match (&now, &kept) {
        (None, _) => CheckStanding::Nothing,
        (Some(now), Some(kept)) if *now == kept.stamp => CheckStanding::Fresh,
        _ => CheckStanding::Stale,
    };
    // What was said of a file that is gone is said of nothing.
    let kept = kept.filter(|_| standing != CheckStanding::Nothing);
    let (lines, failed, checked_at) = kept.map_or((Vec::new(), None, None), |kept| {
        (kept.lines, kept.failed, Some(kept.checked_at))
    });
    CheckAnswer {
        plugin: asked.plugin.clone(),
        command: asked.command.clone(),
        standing,
        stamp: now,
        lines,
        failed,
        checked_at,
    }
}

fn kept(conn: &Connection, work_id: &str, plugin: &str, command: &str) -> Result<Option<Kept>> {
    let row = conn
        .query_row(
            "SELECT stamp, lines, failed, checked_at FROM plugin_check
              WHERE work_id = ?1 AND plugin = ?2 AND command = ?3",
            params![work_id, plugin, command],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, String>(3)?,
                ))
            },
        )
        .optional()?;
    row.map(|(stamp, lines, failed, checked_at)| {
        Ok(Kept {
            stamp,
            lines: serde_json::from_str(&lines)?,
            failed: failed.as_deref().map(serde_json::from_str).transpose()?,
            checked_at,
        })
    })
    .transpose()
}

/// Keep what a command said of a work, or why it could not say, in place of
/// what it said before.
pub fn keep(
    conn: &Connection,
    work_id: &str,
    asked: &CheckAsked,
    stamp: &str,
    said: std::result::Result<&[CheckLine], &Reason>,
) -> Result<()> {
    let (lines, failed) = match said {
        Ok(lines) => (serde_json::to_string(lines)?, None),
        Err(why) => ("[]".to_owned(), Some(serde_json::to_string(why)?)),
    };
    conn.execute(
        "INSERT INTO plugin_check (work_id, plugin, command, stamp, lines, failed, checked_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT (work_id, plugin, command)
         DO UPDATE SET stamp = ?4, lines = ?5, failed = ?6, checked_at = ?7",
        params![
            work_id,
            asked.plugin,
            asked.command,
            stamp,
            lines,
            failed,
            crate::time::now()
        ],
    )?;
    Ok(())
}

/// The plugins that have looked at each work of the profile and found nothing
/// bad: every command of theirs that answered did, and none failed. One query,
/// for the calendar asks about every chip at once - so it goes by the last
/// answer kept, and not by whether the file has changed since.
pub fn passed(conn: &Connection, profile_id: &str) -> Result<HashMap<String, BTreeSet<String>>> {
    let mut statement = conn.prepare(
        "SELECT c.work_id, c.plugin
           FROM plugin_check c
           JOIN work w ON w.id = c.work_id
          WHERE w.profile_id = ?1
          GROUP BY c.work_id, c.plugin
         HAVING sum(c.failed IS NOT NULL OR EXISTS (
                    SELECT 1 FROM json_each(c.lines) WHERE json_extract(value, '$.verdict') = 'bad'
                )) = 0",
    )?;
    let rows = statement.query_map(params![profile_id], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    let mut map: HashMap<String, BTreeSet<String>> = HashMap::new();
    for row in rows {
        let (work_id, plugin) = row?;
        map.entry(work_id).or_default().insert(plugin);
    }
    Ok(map)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;

    fn asked(reads: &[Reads]) -> CheckAsked {
        CheckAsked {
            plugin: "kilna-plugin-sound".into(),
            command: "loudness".into(),
            version: "0.1.0".into(),
            reads: reads.to_vec(),
            language: "en".into(),
        }
    }

    fn line(title: &str, verdict: CheckVerdict) -> CheckLine {
        CheckLine {
            title: title.into(),
            verdict,
            detail: None,
            url: None,
        }
    }

    fn one(conn: &Connection, work_id: &str, asked: &CheckAsked) -> CheckAnswer {
        answers(conn, work_id, std::slice::from_ref(asked))
            .unwrap()
            .remove(0)
    }

    /// Nothing to read is nothing to run for; an answer holds until what it
    /// was made of changes, and is then shown as the old one it is.
    #[test]
    fn an_answer_holds_until_what_it_was_made_of_changes() {
        let (conn, profile_id) = fixtures::workspace();
        let work = fixtures::work(&conn, &profile_id, "song", "The night ferry");
        let asked = asked(&[Reads::File, Reads::Text]);

        let none = one(&conn, &work.id, &asked);
        assert_eq!(none.standing, CheckStanding::Nothing);
        assert_eq!(none.stamp, None);

        fixtures::version(&conn, &work.id, "lyrics", "The ferry leaves at one.");
        let never = one(&conn, &work.id, &asked);
        assert_eq!(never.standing, CheckStanding::Stale);

        let said = [line("Nothing repeats", CheckVerdict::Ok)];
        keep(&conn, &work.id, &asked, &never.stamp.unwrap(), Ok(&said)).unwrap();
        let fresh = one(&conn, &work.id, &asked);
        assert_eq!(fresh.standing, CheckStanding::Fresh);
        assert_eq!(fresh.lines, said);

        fixtures::version(&conn, &work.id, "lyrics", "The ferry leaves at two.");
        let old = one(&conn, &work.id, &asked);
        assert_eq!(old.standing, CheckStanding::Stale);
        assert_eq!(old.lines, said, "said until the new answer comes");
    }

    /// A newer plugin may judge otherwise, and so may another setting; another
    /// language says the same in other words.
    #[test]
    fn another_version_setting_or_language_asks_again() {
        let (conn, profile_id) = fixtures::workspace();
        let work = fixtures::work(&conn, &profile_id, "song", "The night ferry");
        fixtures::version(&conn, &work.id, "lyrics", "The ferry leaves at one.");
        let asked = asked(&[Reads::Text]);
        let at = one(&conn, &work.id, &asked).stamp.unwrap();
        keep(&conn, &work.id, &asked, &at, Ok(&[])).unwrap();
        assert_eq!(
            one(&conn, &work.id, &asked).standing,
            CheckStanding::Fresh,
            "said, and there was nothing to say"
        );

        let newer = CheckAsked {
            version: "0.2.0".into(),
            ..asked.clone()
        };
        assert_eq!(one(&conn, &work.id, &newer).standing, CheckStanding::Stale);
        // What was said in the language the window left is not read in it.
        let read_in = |language: &str| {
            let there = CheckAsked {
                language: language.into(),
                ..asked.clone()
            };
            one(&conn, &work.id, &there).standing
        };
        assert_eq!(read_in("ru"), CheckStanding::Stale);
        assert_eq!(read_in("en-GB"), CheckStanding::Fresh);

        conn.execute(
            "INSERT INTO plugin_settings (executable, enabled, settings, updated_at)
             VALUES (?1, 1, '{\"limit\": -15}', '2026-12-26T00:00:00Z')",
            params![asked.plugin],
        )
        .unwrap();
        assert_eq!(one(&conn, &work.id, &asked).standing, CheckStanding::Stale);
    }

    /// A failure is kept as an answer is, or the plugin would be run at every
    /// glance; and it passes nothing.
    #[test]
    fn a_plugin_has_passed_a_work_when_none_of_its_answers_is_bad() {
        let (conn, profile_id) = fixtures::workspace();
        let work = fixtures::work(&conn, &profile_id, "song", "The night ferry");
        fixtures::version(&conn, &work.id, "lyrics", "The ferry leaves at one.");
        let loudness = asked(&[Reads::Text]);
        let silence = CheckAsked {
            command: "silence".into(),
            ..loudness.clone()
        };
        let has = || {
            passed(&conn, &profile_id)
                .unwrap()
                .get(&work.id)
                .is_some_and(|by| by.contains("kilna-plugin-sound"))
        };
        assert!(!has(), "it has not looked yet");

        let doubtful = [line("Quiet", CheckVerdict::Warn)];
        keep(&conn, &work.id, &loudness, "a", Ok(&doubtful)).unwrap();
        assert!(has(), "a doubt is no refusal");

        let bad = [
            line("Loud enough", CheckVerdict::Ok),
            line("4.1 s of silence", CheckVerdict::Bad),
        ];
        keep(&conn, &work.id, &silence, "a", Ok(&bad)).unwrap();
        assert!(!has(), "one bad line of any command");

        let why = Reason::of("refusal.plugin.reported").param("message", "no sound in it");
        keep(&conn, &work.id, &silence, "b", Err(&why)).unwrap();
        assert!(!has());
        let failed = one(&conn, &work.id, &silence);
        assert_eq!(failed.failed, Some(why));
        assert!(failed.lines.is_empty());

        keep(&conn, &work.id, &silence, "c", Ok(&[])).unwrap();
        assert!(has());
    }
}
