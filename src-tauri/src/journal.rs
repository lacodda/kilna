//! The journal: what happened, kept in a form that can still be translated.
//!
//! An entry is an action key and its values, never a finished sentence. The
//! frontend turns `work.created` plus `{"title": "Winter road"}` into a line of
//! text in whatever language the interface is in — including a language chosen
//! long after the entry was written.
//!
//! Two rules shape the rest:
//!
//! * **Writing never fails the caller.** Recording that something happened is
//!   not part of that something happening. [`record`] returns nothing and
//!   swallows its own errors: a full disk must not turn a successful deletion
//!   into a failed one.
//! * **Titles are copied, not referenced.** An entry outlives what it describes,
//!   so "Winter road deleted" has to keep saying that after the work is gone.

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::Result;
use crate::readiness::Need;
use crate::time::now;

/// How loudly an entry asks to be noticed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum Level {
    /// The ordinary record: something was created, edited, released.
    #[default]
    Info,
    /// Something the person should look at — a release that lost its slot, a
    /// plan that no longer holds. Only these are counted as unread.
    Warn,
}

impl Level {
    fn as_str(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warn => "warn",
        }
    }

    fn parse(raw: &str) -> Self {
        match raw {
            "warn" => Self::Warn,
            // An unknown level is shown rather than dropped: a line of history
            // is worth more than its severity.
            _ => Self::Info,
        }
    }
}

/// One thing that happened, as the feed shows it.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct Entry {
    pub id: String,
    /// The i18n key naming what happened, e.g. `work.created`.
    pub action: String,
    /// Values the key interpolates.
    pub params: Map<String, Value>,
    pub level: Level,
    pub entity: Option<String>,
    pub entity_id: Option<String>,
    /// How many times it happened, counting the first.
    pub occurrences: i64,
    pub created_at: String,
    pub read_at: Option<String>,
}

/// Something about to be written down.
///
/// Built with [`Entry::of`] and the `with_*` methods rather than a struct
/// literal, because almost every call site sets two of the six fields.
#[derive(Debug, Clone)]
pub struct Record {
    action: String,
    params: Map<String, Value>,
    level: Level,
    entity: Option<String>,
    entity_id: Option<String>,
    dedupe_key: Option<String>,
    write_once: bool,
}

impl Record {
    /// An entry for `action`, at the ordinary level, about nothing in
    /// particular.
    pub fn new(action: impl Into<String>) -> Self {
        Self {
            action: action.into(),
            params: Map::new(),
            level: Level::Info,
            entity: None,
            entity_id: None,
            dedupe_key: None,
            write_once: false,
        }
    }

    /// A value the sentence interpolates. Copied, not referenced.
    pub fn param(mut self, key: &str, value: impl Into<Value>) -> Self {
        self.params.insert(key.to_owned(), value.into());
        self
    }

    /// What it happened to, so the thing's own card can show it.
    pub fn about(mut self, entity: &str, id: impl Into<String>) -> Self {
        self.entity = Some(entity.to_owned());
        self.entity_id = Some(id.into());
        self
    }

    /// Mark it as something the person should look at.
    pub fn warn(mut self) -> Self {
        self.level = Level::Warn;
        self
    }

    /// Collapse repeats into one line instead of filling the feed.
    ///
    /// The key has to name the *situation*, not the moment: `ready:<release id>`
    /// is the same warning however many times it is noticed.
    pub fn deduped(mut self, key: impl Into<String>) -> Self {
        self.dedupe_key = Some(key.into());
        self
    }

    /// Write only the first time this situation is seen; after that, nothing.
    ///
    /// Different from [`Record::deduped`] in what a repeat means. A deduped
    /// repeat is news — someone displaced the same release *again* — so it
    /// counts up and turns unread. A once-entry describes a standing state
    /// noticed by a sweep, and a sweep re-noticing it is not news: turning it
    /// unread on every startup would keep the bell lit until the situation is
    /// fixed, and a bell that is always lit stops meaning anything.
    pub fn once(mut self, key: impl Into<String>) -> Self {
        self.dedupe_key = Some(key.into());
        self.write_once = true;
        self
    }
}

/// Write an entry down, or quietly fail to.
///
/// Deliberately returns nothing. Journalling is a side effect of an action that
/// has already succeeded; letting it report failure would tempt every call site
/// into `?`, and a full disk would start turning completed work into errors.
/// The failure is printed, because a journal that silently stops recording is
/// worse than one that says so on the console.
pub fn record(conn: &Connection, profile_id: &str, entry: Record) {
    record_news(conn, profile_id, entry);
}

/// Write an entry down, and say whether it is news: a line written for the
/// first time, or a repeat that turned an old one unread. A once-entry that
/// was already there is not (v0.107).
///
/// What the window tells the person outside itself - an OS notification, a
/// toast - is exactly the news the history gained, so a standing state
/// noticed by every sweep is said once, as it is written once. A failure to
/// write is no news, and is printed as [`record`] prints it.
pub fn record_news(conn: &Connection, profile_id: &str, entry: Record) -> bool {
    match write(conn, profile_id, entry) {
        Ok(news) => news,
        Err(cause) => {
            crate::log::error(
                "journal",
                &format!("could not record what happened: {cause}"),
            );
            false
        }
    }
}

fn write(conn: &Connection, profile_id: &str, entry: Record) -> Result<bool> {
    let timestamp = now();

    // A once-entry is written the first time and never touched again — not
    // even to count up, because its repeats are the same standing state being
    // re-noticed, not new occurrences.
    if entry.write_once {
        let key = entry.dedupe_key.as_ref().expect("once always sets the key");
        let exists: bool = conn
            .query_row(
                "SELECT 1 FROM journal WHERE profile_id = ?1 AND dedupe_key = ?2",
                params![profile_id, key],
                |_| Ok(true),
            )
            .optional()?
            .unwrap_or(false);
        if exists {
            return Ok(false);
        }
    }

    // A deduped repeat moves the existing line to now and counts up, so the feed
    // says "three times, most recently just now" rather than repeating itself.
    if let Some(key) = &entry.dedupe_key {
        let updated = conn.execute(
            "UPDATE journal
                SET occurrences = occurrences + 1,
                    created_at = ?1,
                    params = ?2,
                    level = ?3,
                    read_at = NULL
              WHERE profile_id = ?4 AND dedupe_key = ?5",
            params![
                timestamp,
                Value::Object(entry.params.clone()).to_string(),
                entry.level.as_str(),
                profile_id,
                key,
            ],
        )?;
        // Unread again on purpose: a warning that came back is news, even if the
        // person had already dismissed the first one.
        if updated > 0 {
            return Ok(true);
        }
    }

    conn.execute(
        "INSERT INTO journal
             (id, profile_id, action, params, level, entity, entity_id, dedupe_key, occurrences, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 1, ?9)",
        params![
            uuid::Uuid::new_v4().to_string(),
            profile_id,
            entry.action,
            Value::Object(entry.params).to_string(),
            entry.level.as_str(),
            entry.entity,
            entry.entity_id,
            entry.dedupe_key,
            timestamp,
        ],
    )?;

    Ok(true)
}

/// How many entries a feed page holds.
///
/// The feed is history, not a work surface: someone looking for something older
/// than this is looking for a search, which the journal does not pretend to be.
pub const PAGE: i64 = 200;

/// The profile's history, newest first.
pub fn list(conn: &Connection, profile_id: &str) -> Result<Vec<Entry>> {
    query(
        conn,
        "SELECT id, action, params, level, entity, entity_id, occurrences, created_at, read_at
           FROM journal
          WHERE profile_id = ?1
          ORDER BY created_at DESC, rowid DESC
          LIMIT ?2",
        params![profile_id, PAGE],
    )
}

/// One thing's own history, newest first - the journal's part of a work's
/// axis (`work::timeline`).
pub fn for_entity(conn: &Connection, entity: &str, entity_id: &str) -> Result<Vec<Entry>> {
    query(
        conn,
        "SELECT id, action, params, level, entity, entity_id, occurrences, created_at, read_at
           FROM journal
          WHERE entity = ?1 AND entity_id = ?2
          ORDER BY created_at DESC, rowid DESC
          LIMIT ?3",
        params![entity, entity_id, PAGE],
    )
}

/// How many entries are asking to be looked at.
///
/// Only warnings count. If every ordinary edit lit the bell, the bell would be
/// lit permanently and would stop meaning anything.
pub fn unread_count(conn: &Connection, profile_id: &str) -> Result<i64> {
    Ok(conn.query_row(
        "SELECT count(*) FROM journal
          WHERE profile_id = ?1 AND read_at IS NULL AND level = 'warn'",
        params![profile_id],
        |row| row.get(0),
    )?)
}

/// Mark everything currently unread as seen.
pub fn mark_read(conn: &Connection, profile_id: &str) -> Result<usize> {
    Ok(conn.execute(
        "UPDATE journal SET read_at = ?1 WHERE profile_id = ?2 AND read_at IS NULL",
        params![now(), profile_id],
    )?)
}

/// Mark one line as seen, as seeing its notice in the bell does (v1.11).
pub fn mark_one_read(conn: &Connection, id: &str) -> Result<()> {
    conn.execute(
        "UPDATE journal SET read_at = ?2 WHERE id = ?1 AND read_at IS NULL",
        params![id, now()],
    )?;
    Ok(())
}

/// The last entry of `action` written no longer than `back` ago - a modifier
/// of SQLite's, `-7 days`.
pub fn latest(
    conn: &Connection,
    profile_id: &str,
    action: &str,
    back: &str,
) -> Result<Option<Entry>> {
    Ok(query(
        conn,
        "SELECT id, action, params, level, entity, entity_id, occurrences, created_at, read_at
           FROM journal
          WHERE profile_id = ?1 AND action = ?2
            AND julianday(created_at) >= julianday('now', ?3)
          ORDER BY created_at DESC, rowid DESC
          LIMIT 1",
        params![profile_id, action, back],
    )?
    .pop())
}

/// Every warning still kept, newest first, seen or not: what the bell lists
/// (v1.11).
pub fn warnings(conn: &Connection, profile_id: &str) -> Result<Vec<Entry>> {
    query(
        conn,
        "SELECT id, action, params, level, entity, entity_id, occurrences, created_at, read_at
           FROM journal
          WHERE profile_id = ?1 AND level = 'warn'
          ORDER BY created_at DESC, rowid DESC
          LIMIT ?2",
        params![profile_id, PAGE],
    )
}

/// Mark seen the unread line kept under a key: what it said is said again, and
/// better, by a newer one. True when there was one.
pub fn settle(conn: &Connection, profile_id: &str, key: &str) -> Result<bool> {
    let settled = conn.execute(
        "UPDATE journal SET read_at = ?1
          WHERE profile_id = ?2 AND dedupe_key = ?3 AND read_at IS NULL",
        params![now(), profile_id, key],
    )?;
    Ok(settled > 0)
}

/// Mark seen the unread warnings that a release of `kind` is not ready and
/// lacks nothing but `silenced` needs (v0.268). A line that names anything
/// else, or was written before needs rode with it, stays as it is.
pub fn settle_needs(
    conn: &Connection,
    profile_id: &str,
    kind: &str,
    silenced: &[Need],
) -> Result<usize> {
    let unread = query(
        conn,
        "SELECT id, action, params, level, entity, entity_id, occurrences, created_at, read_at
           FROM journal
          WHERE profile_id = ?1 AND read_at IS NULL
            AND action IN ('release.notReady', 'release.notReadyTomorrow')",
        params![profile_id],
    )?;
    let mut settled = 0;
    for entry in unread {
        let needs: Vec<Need> = entry
            .params
            .get("needs")
            .and_then(|needs| serde_json::from_value(needs.clone()).ok())
            .unwrap_or_default();
        let ours = entry.params.get("kind").and_then(Value::as_str) == Some(kind);
        if ours && !needs.is_empty() && needs.iter().all(|need| silenced.contains(need)) {
            settled += conn.execute(
                "UPDATE journal SET read_at = ?1 WHERE id = ?2",
                params![now(), entry.id],
            )?;
        }
    }
    Ok(settled)
}

/// Days a read entry is kept before it is swept, unless the space says
/// otherwise.
pub const RETENTION_DAYS: u32 = 7;

/// Drop read entries older than [`RETENTION_DAYS`], keeping no archive.
/// Returns how many went.
pub fn sweep(conn: &Connection, profile_id: &str) -> Result<usize> {
    sweep_into(conn, profile_id, RETENTION_DAYS, None)
}

/// Drop read entries older than `days`, writing each into `archive` first
/// when there is one. Returns how many went. `0` days keeps everything.
///
/// Unread entries are never swept, however old: the journal exists so that
/// nothing happens unnoticed, and quietly deleting the notice would be exactly
/// that. Run at startup rather than on a timer — a desktop app that is open for
/// a week can wait a week.
///
/// The archive is a folder of pages, a month each, in the export's English
/// (v0.114): what leaves the window is still the space's own history, and a
/// line that could not be written to its page stays in the journal rather
/// than going nowhere.
pub fn sweep_into(
    conn: &Connection,
    profile_id: &str,
    days: u32,
    archive: Option<&std::path::Path>,
) -> Result<usize> {
    if days == 0 {
        return Ok(0);
    }
    // Both sides are put through `strftime` before they are compared. Stored
    // timestamps are RFC 3339 (`2026-08-17T09:00:00Z`) while `datetime()`
    // returns `2026-08-17 09:00:00`, and comparing those as plain strings is
    // wrong in the direction that hides itself: `T` sorts above a space, so
    // every entry would look newer than the cutoff and nothing would ever be
    // swept.
    let old = format!(
        "profile_id = ?1
           AND read_at IS NOT NULL
           AND strftime('%Y-%m-%dT%H:%M:%SZ', created_at)
             < strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-{days} days')"
    );
    if let Some(archive) = archive {
        let leaving = query(
            conn,
            &format!(
                "SELECT id, action, params, level, entity, entity_id, occurrences, created_at,
                        read_at
                   FROM journal WHERE {old} ORDER BY created_at, rowid"
            ),
            params![profile_id],
        )?;
        write_archive(archive, &leaving)?;
    }
    Ok(conn.execute(
        &format!("DELETE FROM journal WHERE {old}"),
        params![profile_id],
    )?)
}

/// Append entries to the pages of an archive, a month each: the minute, and
/// the sentence the window said, in English.
fn write_archive(archive: &std::path::Path, entries: &[Entry]) -> Result<()> {
    use std::io::Write;

    if entries.is_empty() {
        return Ok(());
    }
    std::fs::create_dir_all(archive)?;
    let mut pages: std::collections::BTreeMap<&str, String> = std::collections::BTreeMap::new();
    for entry in entries {
        let month = entry.created_at.get(..7).unwrap_or("undated");
        let minute = entry
            .created_at
            .get(..16)
            .unwrap_or(&entry.created_at)
            .replace('T', " ");
        // An action the locale has no sentence for is said by its key and
        // its values: a line of history is kept even when it cannot be worded.
        let sentence = crate::error::said_in(
            crate::error::SOURCE_LOCALE,
            &format!("journal.{}", entry.action),
            &entry.params,
        )
        .unwrap_or_else(|| format!("{} {}", entry.action, Value::Object(entry.params.clone())));
        let times = if entry.occurrences > 1 {
            format!(" (×{})", entry.occurrences)
        } else {
            String::new()
        };
        pages
            .entry(month)
            .or_default()
            .push_str(&format!("- {minute} · {sentence}{times}\n"));
    }
    for (month, lines) in pages {
        let path = archive.join(format!("{month}.md"));
        let new = !path.exists();
        let mut page = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)?;
        if new {
            page.write_all(format!("# History, {month}\n\n").as_bytes())?;
        }
        page.write_all(lines.as_bytes())?;
    }
    Ok(())
}

fn query(conn: &Connection, sql: &str, args: impl rusqlite::Params) -> Result<Vec<Entry>> {
    let mut statement = conn.prepare(sql)?;
    let rows = statement
        .query_map(args, |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, Option<String>>(5)?,
                row.get::<_, i64>(6)?,
                row.get::<_, String>(7)?,
                row.get::<_, Option<String>>(8)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    Ok(rows
        .into_iter()
        .map(
            |(id, action, params, level, entity, entity_id, occurrences, created_at, read_at)| {
                Entry {
                    id,
                    action,
                    // A malformed params blob costs the values, not the line.
                    params: serde_json::from_str(&params).unwrap_or_default(),
                    level: Level::parse(&level),
                    entity,
                    entity_id,
                    occurrences,
                    created_at,
                    read_at,
                }
            },
        )
        .collect())
}

/// Look up a work's title for an entry that will outlive it.
///
/// Returns `None` when the work is not there, which is not an error: an entry
/// about something already gone is written without a title rather than not
/// written at all.
pub fn work_title(conn: &Connection, work_id: &str) -> Option<String> {
    conn.query_row(
        "SELECT title FROM work WHERE id = ?1",
        params![work_id],
        |row| row.get::<_, String>(0),
    )
    .optional()
    .ok()
    .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;

    #[test]
    fn an_entry_keeps_its_key_and_values_rather_than_a_sentence() {
        let (conn, profile_id) = fixtures::workspace();

        record(
            &conn,
            &profile_id,
            Record::new("work.created")
                .param("title", "Winter road")
                .about("work", "w1"),
        );

        let entries = list(&conn, &profile_id).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].action, "work.created");
        assert_eq!(entries[0].params["title"], "Winter road");
        assert_eq!(entries[0].entity.as_deref(), Some("work"));
        assert_eq!(entries[0].occurrences, 1);
        assert!(entries[0].read_at.is_none());
    }

    #[test]
    fn a_deduped_repeat_counts_up_instead_of_filling_the_feed() {
        let (conn, profile_id) = fixtures::workspace();
        let warning = || {
            Record::new("release.notReady")
                .param("title", "Winter road")
                .deduped("ready:r1")
                .warn()
        };

        record(&conn, &profile_id, warning());
        record(&conn, &profile_id, warning());
        record(&conn, &profile_id, warning());

        let entries = list(&conn, &profile_id).unwrap();
        assert_eq!(entries.len(), 1, "one line, not three: {entries:?}");
        assert_eq!(entries[0].occurrences, 3);
    }

    #[test]
    fn a_warning_that_comes_back_is_unread_again() {
        let (conn, profile_id) = fixtures::workspace();
        let warning = || Record::new("release.notReady").deduped("ready:r1").warn();

        record(&conn, &profile_id, warning());
        mark_read(&conn, &profile_id).unwrap();
        assert_eq!(unread_count(&conn, &profile_id).unwrap(), 0);

        record(&conn, &profile_id, warning());

        assert_eq!(
            unread_count(&conn, &profile_id).unwrap(),
            1,
            "a repeat of a dismissed warning is news again"
        );
    }

    /// What the window says outside itself is the news the history gained
    /// (v0.107): a once-entry is news when it is written and never after, and
    /// a deduped repeat is news every time, as it turns the line unread.
    #[test]
    fn news_is_a_line_written_or_woken_never_a_standing_one_re_noticed() {
        let (conn, profile_id) = fixtures::workspace();
        let standing = || Record::new("release.notReadyTomorrow").once("tomorrow:r1:2026-09-02");
        let repeated = || Record::new("release.displaced").deduped("displaced:r1");

        assert!(record_news(&conn, &profile_id, standing()));
        assert!(!record_news(&conn, &profile_id, standing()));
        assert!(record_news(&conn, &profile_id, repeated()));
        assert!(record_news(&conn, &profile_id, repeated()));
    }

    /// A once-entry stays exactly as written: a sweep re-noticing the same
    /// standing state must not count up and must not wake a dismissed warning,
    /// or every startup would relight the bell until the situation is fixed.
    #[test]
    fn a_once_entry_is_written_once_and_left_alone() {
        let (conn, profile_id) = fixtures::workspace();
        let warning = || {
            Record::new("release.notReady")
                .param("title", "Winter road")
                .once("ready:r1:2026-09-01")
                .warn()
        };

        record(&conn, &profile_id, warning());
        mark_read(&conn, &profile_id).unwrap();

        record(&conn, &profile_id, warning());
        record(&conn, &profile_id, warning());

        let entries = list(&conn, &profile_id).unwrap();
        assert_eq!(entries.len(), 1, "one line however often it is noticed");
        assert_eq!(entries[0].occurrences, 1, "repeats are not occurrences");
        assert_eq!(
            unread_count(&conn, &profile_id).unwrap(),
            0,
            "a re-noticed standing state is not news"
        );

        // A different key is a different situation: the same release moved to
        // another date warns afresh.
        record(
            &conn,
            &profile_id,
            Record::new("release.notReady")
                .once("ready:r1:2026-09-08")
                .warn(),
        );
        assert_eq!(list(&conn, &profile_id).unwrap().len(), 2);
        assert_eq!(unread_count(&conn, &profile_id).unwrap(), 1);
    }

    #[test]
    fn only_warnings_are_counted_unread() {
        let (conn, profile_id) = fixtures::workspace();

        record(&conn, &profile_id, Record::new("work.created"));
        record(&conn, &profile_id, Record::new("work.updated"));
        record(&conn, &profile_id, Record::new("release.notReady").warn());

        assert_eq!(
            unread_count(&conn, &profile_id).unwrap(),
            1,
            "ordinary edits must not light the bell"
        );
        assert_eq!(list(&conn, &profile_id).unwrap().len(), 3, "but are kept");
    }

    #[test]
    fn a_things_own_history_is_only_its_own() {
        let (conn, profile_id) = fixtures::workspace();

        record(
            &conn,
            &profile_id,
            Record::new("work.created").about("work", "w1"),
        );
        record(
            &conn,
            &profile_id,
            Record::new("work.created").about("work", "w2"),
        );
        record(&conn, &profile_id, Record::new("profile.switched"));

        let mine = for_entity(&conn, "work", "w1").unwrap();
        assert_eq!(mine.len(), 1);
        assert_eq!(mine[0].entity_id.as_deref(), Some("w1"));
    }

    #[test]
    fn the_feed_is_scoped_to_its_profile() {
        let (conn, profile_id) = fixtures::workspace();
        conn.execute(
            "INSERT INTO profile (id, key, name, config, is_active, is_builtin, created_at, updated_at)
             SELECT 'other', 'other', 'Other', config, 0, 0, created_at, updated_at FROM profile LIMIT 1",
            [],
        )
        .unwrap();

        record(&conn, &profile_id, Record::new("work.created"));
        record(&conn, "other", Record::new("work.created"));

        assert_eq!(list(&conn, &profile_id).unwrap().len(), 1);
    }

    #[test]
    fn the_same_dedupe_key_in_another_profile_is_a_different_situation() {
        let (conn, profile_id) = fixtures::workspace();
        conn.execute(
            "INSERT INTO profile (id, key, name, config, is_active, is_builtin, created_at, updated_at)
             SELECT 'other', 'other', 'Other', config, 0, 0, created_at, updated_at FROM profile LIMIT 1",
            [],
        )
        .unwrap();

        record(&conn, &profile_id, Record::new("x").deduped("same"));
        record(&conn, "other", Record::new("x").deduped("same"));

        assert_eq!(list(&conn, &profile_id).unwrap()[0].occurrences, 1);
        assert_eq!(list(&conn, "other").unwrap()[0].occurrences, 1);
    }

    #[test]
    fn sweeping_takes_old_read_entries_and_spares_unread_ones() {
        let (conn, profile_id) = fixtures::workspace();

        // Three entries, all old enough to sweep; only some of them read. The
        // timestamp is written in the format `record` uses — RFC 3339 with a `T`
        // and a `Z` — because a fixture in SQLite's own `datetime()` shape would
        // compare differently from every real row and prove nothing.
        for (id, level, read) in [
            ("old-read", "info", true),
            ("old-unread", "warn", false),
            ("old-read-warn", "warn", true),
        ] {
            conn.execute(
                "INSERT INTO journal (id, profile_id, action, params, level, occurrences, created_at, read_at)
                 VALUES (?1, ?2, 'x', '{}', ?3,
                         1, strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-30 days'), ?4)",
                params![id, profile_id, level, read.then(now)],
            )
            .unwrap();
        }
        // And one read entry that is still young.
        conn.execute(
            "INSERT INTO journal (id, profile_id, action, params, level, occurrences, created_at, read_at)
             VALUES ('fresh-read', ?1, 'x', '{}', 'info', 1, ?2, ?2)",
            params![profile_id, now()],
        )
        .unwrap();

        // One a minute past the cutoff — the case that decides whether the two
        // timestamp formats are actually being reconciled. Stored timestamps
        // carry `T` and `Z`; SQLite's own `datetime()` uses a space. Those only
        // differ from position ten onwards, so any entry from a different day is
        // classified correctly by either comparison, and a test using one would
        // pass over a broken cutoff. On the cutoff's own day the separator is
        // what is compared, `T` sorts above a space, and a naive cutoff decides
        // this entry is newer than it is and leaves it lying there.
        conn.execute(
            "INSERT INTO journal (id, profile_id, action, params, level, occurrences, created_at, read_at)
             VALUES ('just-over-read', ?1, 'x', '{}', 'info', 1,
                     strftime('%Y-%m-%dT%H:%M:%SZ', 'now', ?3, '-1 minutes'), ?2)",
            params![profile_id, now(), format!("-{RETENTION_DAYS} days")],
        )
        .unwrap();

        assert_eq!(sweep(&conn, &profile_id).unwrap(), 3);

        let left: Vec<String> = list(&conn, &profile_id)
            .unwrap()
            .into_iter()
            .map(|entry| entry.id)
            .collect();
        assert!(
            left.contains(&"old-unread".to_owned()),
            "an unread entry is never swept, however old: {left:?}"
        );
        assert!(left.contains(&"fresh-read".to_owned()));
        assert_eq!(left.len(), 2);
    }

    #[test]
    fn recording_into_a_broken_journal_does_not_raise() {
        let (conn, profile_id) = fixtures::workspace();
        conn.execute_batch("DROP TABLE journal").unwrap();

        // The point of the signature: this compiles without a `?` and the caller
        // has nothing to handle. A deletion must not fail because the note about
        // it could not be written.
        record(&conn, &profile_id, Record::new("work.created"));
    }

    #[test]
    fn a_title_is_read_while_the_work_is_still_there() {
        let (conn, profile_id) = fixtures::workspace();
        let work = crate::work::create(
            &conn,
            &profile_id,
            crate::work::NewWork {
                kind: "song".into(),
                title: "Winter road".into(),
                ..crate::work::NewWork::default()
            },
        )
        .unwrap();

        assert_eq!(work_title(&conn, &work.id).as_deref(), Some("Winter road"));
        assert_eq!(
            work_title(&conn, "gone"),
            None,
            "and missing is not an error"
        );
    }
}

#[cfg(test)]
mod keeping_tests {
    use super::*;
    use crate::fixtures;

    fn old_read(conn: &Connection, profile_id: &str, id: &str, action: &str, params: &str) {
        conn.execute(
            "INSERT INTO journal (id, profile_id, action, params, level, occurrences, created_at, read_at)
             VALUES (?1, ?2, ?3, ?4, 'info', 2, '2026-03-04T09:15:00Z', '2026-03-05T10:00:00Z')",
            params![id, profile_id, action, params],
        )
        .unwrap();
    }

    /// What the history lets go of is written to its page first: the minute
    /// and the sentence, and a line the locale cannot word by its key.
    #[test]
    fn a_swept_line_goes_to_the_archive_first() {
        let (conn, profile_id) = fixtures::workspace();
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("history");
        old_read(
            &conn,
            &profile_id,
            "a",
            "work.created",
            r#"{"title":"Harbour lights"}"#,
        );
        old_read(&conn, &profile_id, "b", "nothing.wordsThis", r#"{"n":1}"#);

        assert_eq!(
            sweep_into(&conn, &profile_id, 30, Some(&archive)).unwrap(),
            2
        );

        assert!(list(&conn, &profile_id).unwrap().is_empty());
        let page = std::fs::read_to_string(archive.join("2026-03.md")).unwrap();
        assert!(page.starts_with("# History, 2026-03\n\n"), "{page}");
        assert!(
            page.contains("- 2026-03-04 09:15 · “Harbour lights” added. (×2)\n"),
            "{page}"
        );
        assert!(page.contains("nothing.wordsThis {\"n\":1}"), "{page}");

        // A second sweep adds to the page rather than starting it again.
        old_read(
            &conn,
            &profile_id,
            "c",
            "work.created",
            r#"{"title":"Winter road"}"#,
        );
        sweep_into(&conn, &profile_id, 30, Some(&archive)).unwrap();
        let page = std::fs::read_to_string(archive.join("2026-03.md")).unwrap();
        assert_eq!(page.matches("# History").count(), 1);
        assert!(page.contains("Harbour lights") && page.contains("Winter road"));
    }

    /// A space told to keep its history for good loses none of it, and one
    /// whose archive cannot be written keeps the line in the journal.
    #[test]
    fn a_line_is_never_dropped_without_a_place_to_go() {
        let (conn, profile_id) = fixtures::workspace();
        let dir = tempfile::tempdir().unwrap();
        old_read(
            &conn,
            &profile_id,
            "a",
            "work.created",
            r#"{"title":"Harbour lights"}"#,
        );

        assert_eq!(
            sweep_into(&conn, &profile_id, 0, Some(&dir.path().join("history"))).unwrap(),
            0
        );
        assert_eq!(list(&conn, &profile_id).unwrap().len(), 1);

        // A file stands where the archive's folder should be.
        let blocked = dir.path().join("blocked");
        std::fs::write(&blocked, b"not a folder").unwrap();
        assert!(sweep_into(&conn, &profile_id, 30, Some(&blocked)).is_err());
        assert_eq!(list(&conn, &profile_id).unwrap().len(), 1);
    }
}
