//! What the audience said, and the reply to it.
//!
//! One table for every channel a work went out through (migration 0027): the
//! channel is the word the person uses for it, the work is a key, and where a
//! comment stands is one of three states. A reply is drafted here — by hand or
//! by the assistant — and always posted by hand: kilna does not speak for
//! anyone on their channel.

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::minted::Minted;

/// Waiting for the person.
pub const OPEN: &str = "open";
/// Answered where it was written.
pub const POSTED: &str = "posted";
/// Needs nothing.
pub const ARCHIVED: &str = "archived";

/// Every state a comment can be in, in the order a person meets them.
pub const STATES: [&str; 3] = [OPEN, POSTED, ARCHIVED];

#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct Comment {
    pub id: String,
    pub profile_id: String,
    pub channel: String,
    pub work_id: Option<String>,
    pub author: Option<String>,
    pub body: String,
    pub reply: Option<String>,
    pub state: String,
    /// The day the viewer wrote it, `YYYY-MM-DD`.
    pub commented_on: Option<String>,
    /// The plugin that read it off its platform (v0.228, ADR 0127); none for
    /// a comment typed or pasted in.
    pub source: Option<String>,
    /// The platform's own id of its thread, as `source` read it: what a
    /// second read finds it by, and what an answer is posted under.
    pub remote_id: Option<String>,
    /// Where it stands on the platform.
    pub url: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, ts_rs::TS)]
#[ts(optional_fields)]
pub struct NewComment {
    pub channel: String,
    pub body: String,
    #[serde(default)]
    pub work_id: Option<String>,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub reply: Option<String>,
    #[serde(default)]
    pub commented_on: Option<String>,
    /// Where it stands from the start: `open` when left out. A comment read
    /// off a platform the channel already answered there is `posted`.
    #[serde(default)]
    pub state: Option<String>,
    /// The plugin that read it, its thread's id there and its link (v0.228):
    /// left out for a comment typed or pasted in.
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub remote_id: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
}

/// Fields that may be changed; `None` leaves one alone, `Some(None)` clears a
/// field that can be empty.
#[derive(Debug, Clone, Default, Serialize, Deserialize, ts_rs::TS)]
pub struct CommentPatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<String>,
    #[serde(
        default,
        deserialize_with = "crate::reversal::nullable",
        skip_serializing_if = "Option::is_none"
    )]
    pub work_id: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "crate::reversal::nullable",
        skip_serializing_if = "Option::is_none"
    )]
    pub author: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    #[serde(
        default,
        deserialize_with = "crate::reversal::nullable",
        skip_serializing_if = "Option::is_none"
    )]
    pub reply: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    #[serde(
        default,
        deserialize_with = "crate::reversal::nullable",
        skip_serializing_if = "Option::is_none"
    )]
    pub commented_on: Option<Option<String>>,
    /// Where it came from (v0.228): set when a read finds that a comment
    /// pasted in before is a thread on the platform. Never sent by the
    /// window.
    #[serde(
        default,
        deserialize_with = "crate::reversal::nullable",
        skip_serializing_if = "Option::is_none"
    )]
    pub source: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "crate::reversal::nullable",
        skip_serializing_if = "Option::is_none"
    )]
    pub remote_id: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "crate::reversal::nullable",
        skip_serializing_if = "Option::is_none"
    )]
    pub url: Option<Option<String>>,
}

/// Narrowing applied to a listing. Every field may be left out - serde
/// reads a missing `Option` as none - and the generated type says so.
#[derive(Debug, Clone, Default, Deserialize, ts_rs::TS)]
#[ts(optional_fields = nullable)]
pub struct CommentFilter {
    pub work_id: Option<String>,
    pub channel: Option<String>,
    /// One state. Absent means everything that still asks for something or
    /// was answered — every state but `archived`, which is the inbox's own
    /// "done with it" and stays out unless asked for.
    pub state: Option<String>,
    /// Case-insensitive substring of the text, the reply or the author.
    pub search: Option<String>,
}

const SELECT_COMMENT: &str = "SELECT id, profile_id, channel, work_id, author, body, reply, state, \
     commented_on, source, remote_id, url, created_at, updated_at FROM comment";

/// Add a comment with the id and timestamp already decided.
///
/// The seam a replay comes back through, as every creation is (ADR 0014).
pub fn create_minted(
    conn: &Connection,
    profile_id: &str,
    new: NewComment,
    minted: Minted,
) -> Result<Comment> {
    let channel = required_text(&new.channel, "channel")?;
    let body = required_text(&new.body, "text")?;
    let commented_on = day(new.commented_on.as_deref())?;
    if let Some(work_id) = &new.work_id {
        a_publication(conn, profile_id, work_id)?;
    }
    let state = new.state.unwrap_or_else(|| OPEN.to_owned());
    if !STATES.contains(&state.as_str()) {
        return Err(Error::refused("comment.unknownState").param("state", state));
    }
    let source = optional_text(new.source.as_deref());
    let remote_id = optional_text(new.remote_id.as_deref());
    // A thread's id means something only beside the plugin that read it.
    if remote_id.is_some() && source.is_none() {
        return Err(Error::refused("comment.needsField").param("field", "source"));
    }

    conn.execute(
        "INSERT INTO comment (id, profile_id, channel, work_id, author, body, reply, state,
                              commented_on, source, remote_id, url, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?13)",
        params![
            minted.id(),
            profile_id,
            channel,
            new.work_id,
            optional_text(new.author.as_deref()),
            body,
            optional_text(new.reply.as_deref()),
            state,
            commented_on,
            source,
            remote_id,
            optional_text(new.url.as_deref()),
            minted.at(),
        ],
    )?;

    get(conn, minted.id())?
        .ok_or_else(|| Error::Internal("the comment vanished after insert".into()))
}

pub fn get(conn: &Connection, id: &str) -> Result<Option<Comment>> {
    Ok(conn
        .query_row(
            &format!("{SELECT_COMMENT} WHERE id = ?1"),
            params![id],
            read_row,
        )
        .optional()?)
}

/// A profile's comments, the latest written first.
///
/// By the day the viewer wrote it, the day each row shows (v0.197): ordered
/// by when it was kept instead, a list of screenshots pasted in a batch read
/// "17 Nov, 7 Nov, 10 Nov, 9 Nov" down the page, and the person had to read
/// every date to find a week. A comment with no day written goes by the day
/// it was kept; of one day, the later kept comes first.
pub fn list(conn: &Connection, profile_id: &str, filter: &CommentFilter) -> Result<Vec<Comment>> {
    let (narrowing, values) = narrowed(profile_id, filter, true);
    let sql = format!(
        "{SELECT_COMMENT} WHERE {narrowing} \
         ORDER BY coalesce(commented_on, substr(created_at, 1, 10)) DESC, created_at DESC, rowid DESC"
    );

    let mut statement = conn.prepare(&sql)?;
    let params = rusqlite::params_from_iter(values.iter().map(AsRef::as_ref));
    let rows = statement
        .query_map(params, read_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// How many comments each state holds, as narrowed by everything in the
/// filter but the state: the counts on the state tabs (v0.197). An empty
/// "Open" said "no comments yet" over sixty-one answered ones; with the
/// counts the tab says where they went.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct StateCounts {
    pub open: i64,
    pub posted: i64,
    pub archived: i64,
}

pub fn state_counts(
    conn: &Connection,
    profile_id: &str,
    filter: &CommentFilter,
) -> Result<StateCounts> {
    let (narrowing, values) = narrowed(profile_id, filter, false);
    let sql = format!(
        "SELECT coalesce(sum(state = '{OPEN}'), 0), coalesce(sum(state = '{POSTED}'), 0), \
                coalesce(sum(state = '{ARCHIVED}'), 0) \
           FROM comment WHERE {narrowing}"
    );
    let params = rusqlite::params_from_iter(values.iter().map(AsRef::as_ref));
    Ok(conn.query_row(&sql, params, |row| {
        Ok(StateCounts {
            open: row.get(0)?,
            posted: row.get(1)?,
            archived: row.get(2)?,
        })
    })?)
}

/// The `WHERE` a filter makes, with its values: the state's part only when
/// `by_state`, so the counts can be taken across every state at once.
fn narrowed(
    profile_id: &str,
    filter: &CommentFilter,
    by_state: bool,
) -> (String, Vec<Box<dyn rusqlite::ToSql>>) {
    let mut sql = String::from("profile_id = ?1");
    let mut values: Vec<Box<dyn rusqlite::ToSql>> = vec![Box::new(profile_id.to_owned())];

    if let Some(work_id) = &filter.work_id {
        values.push(Box::new(work_id.clone()));
        sql.push_str(&format!(" AND work_id = ?{}", values.len()));
    }
    if let Some(channel) = &filter.channel {
        values.push(Box::new(channel.clone()));
        sql.push_str(&format!(" AND channel = ?{}", values.len()));
    }
    if by_state {
        match &filter.state {
            Some(state) => {
                values.push(Box::new(state.clone()));
                sql.push_str(&format!(" AND state = ?{}", values.len()));
            }
            None => sql.push_str(&format!(" AND state <> '{ARCHIVED}'")),
        }
    }
    if let Some(search) = filter
        .search
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        values.push(Box::new(format!("%{search}%")));
        let n = values.len();
        sql.push_str(&format!(
            " AND (body LIKE ?{n} OR coalesce(reply, '') LIKE ?{n} OR coalesce(author, '') LIKE ?{n})"
        ));
    }
    (sql, values)
}

/// Update a comment with the change's moment already decided (ADR 0014).
pub fn update_at(conn: &Connection, id: &str, patch: CommentPatch, at: &str) -> Result<Comment> {
    let current = get(conn, id)?.ok_or_else(|| unknown(id))?;

    let mut assignments: Vec<String> = Vec::new();
    let mut values: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
    fn put(
        assignments: &mut Vec<String>,
        values: &mut Vec<Box<dyn rusqlite::ToSql>>,
        column: &str,
        value: Box<dyn rusqlite::ToSql>,
    ) {
        values.push(value);
        assignments.push(format!("{column} = ?{}", values.len()));
    }

    if let Some(channel) = patch.channel {
        put(
            &mut assignments,
            &mut values,
            "channel",
            Box::new(required_text(&channel, "channel")?),
        );
    }
    if let Some(work_id) = patch.work_id {
        if let Some(work_id) = &work_id {
            a_publication(conn, &current.profile_id, work_id)?;
        }
        put(&mut assignments, &mut values, "work_id", Box::new(work_id));
    }
    if let Some(author) = patch.author {
        put(
            &mut assignments,
            &mut values,
            "author",
            Box::new(optional_text(author.as_deref())),
        );
    }
    if let Some(body) = patch.body {
        put(
            &mut assignments,
            &mut values,
            "body",
            Box::new(required_text(&body, "text")?),
        );
    }
    if let Some(reply) = patch.reply {
        put(
            &mut assignments,
            &mut values,
            "reply",
            Box::new(optional_text(reply.as_deref())),
        );
    }
    if let Some(state) = patch.state {
        if !STATES.contains(&state.as_str()) {
            return Err(Error::refused("comment.unknownState").param("state", state.clone()));
        }
        put(&mut assignments, &mut values, "state", Box::new(state));
    }
    if let Some(commented_on) = patch.commented_on {
        put(
            &mut assignments,
            &mut values,
            "commented_on",
            Box::new(day(commented_on.as_deref())?),
        );
    }

    for (column, value) in [
        ("source", patch.source),
        ("remote_id", patch.remote_id),
        ("url", patch.url),
    ] {
        if let Some(value) = value {
            put(
                &mut assignments,
                &mut values,
                column,
                Box::new(optional_text(value.as_deref())),
            );
        }
    }

    if assignments.is_empty() {
        return Ok(current);
    }
    put(
        &mut assignments,
        &mut values,
        "updated_at",
        Box::new(at.to_owned()),
    );
    values.push(Box::new(id.to_owned()));

    let sql = format!(
        "UPDATE comment SET {} WHERE id = ?{}",
        assignments.join(", "),
        values.len()
    );
    conn.execute(
        &sql,
        rusqlite::params_from_iter(values.iter().map(AsRef::as_ref)),
    )?;

    get(conn, id)?.ok_or_else(|| unknown(id))
}

/// Every channel the profile's comments came through, with how many of them
/// still wait — the chips of the inbox. Channels whose comments are all dealt
/// with stay in the list at zero: they are still where comments come from,
/// and the next one is filed under the same word rather than a near-miss.
pub fn channels(conn: &Connection, profile_id: &str) -> Result<Vec<(String, i64)>> {
    let mut statement = conn.prepare(
        "SELECT channel, sum(state = 'open') AS waiting
           FROM comment
          WHERE profile_id = ?1
          GROUP BY channel
          ORDER BY waiting DESC, count(*) DESC, channel",
    )?;
    let rows = statement
        .query_map(params![profile_id], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// The word the profile already files `word`'s comments under, whatever
/// its case - `youtube` when the person wrote it so - else `word` itself:
/// comments a plugin reads join the chip the person's own already make.
pub fn channel_called(conn: &Connection, profile_id: &str, word: &str) -> Result<String> {
    let known: Option<String> = conn
        .query_row(
            "SELECT channel FROM comment
              WHERE profile_id = ?1 AND lower(channel) = lower(?2)
              GROUP BY channel ORDER BY count(*) DESC, channel LIMIT 1",
            params![profile_id, word.trim()],
            |row| row.get(0),
        )
        .optional()?;
    Ok(known.unwrap_or_else(|| word.trim().to_owned()))
}

/// How many comments a work has that are not archived, and how many of those
/// still wait: the counter on its card.
pub fn count_for_work(conn: &Connection, work_id: &str) -> Result<(i64, i64)> {
    Ok(conn.query_row(
        "SELECT count(*), coalesce(sum(state = 'open'), 0)
           FROM comment WHERE work_id = ?1 AND state <> 'archived'",
        params![work_id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?)
}

/// The replies already posted on a channel, newest first: what "the voice of
/// the channel" is made of when a reply is drafted. The voice is read off
/// what was said there rather than kept as a setting, because the channel is
/// only a word and a setting would need somewhere to live.
pub fn posted_on(
    conn: &Connection,
    profile_id: &str,
    channel: &str,
    except: &str,
    limit: usize,
) -> Result<Vec<(String, String)>> {
    let mut statement = conn.prepare(
        "SELECT body, reply FROM comment
          WHERE profile_id = ?1 AND channel = ?2 AND id <> ?3
            AND state = 'posted' AND coalesce(trim(reply), '') <> ''
          ORDER BY updated_at DESC, rowid DESC
          LIMIT ?4",
    )?;
    let rows = statement
        .query_map(params![profile_id, channel, except, limit as i64], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// The comment `source` read as the thread `remote_id`, in whatever state
/// it stands: a second read of the same thread finds it here.
pub fn by_remote(
    conn: &Connection,
    profile_id: &str,
    source: &str,
    remote_id: &str,
) -> Result<Option<Comment>> {
    Ok(conn
        .query_row(
            &format!("{SELECT_COMMENT} WHERE profile_id = ?1 AND source = ?2 AND remote_id = ?3"),
            params![profile_id, source, remote_id],
            read_row,
        )
        .optional()?)
}

/// The comments typed or pasted in - read off no platform - that could be
/// the thread saying `body`, under `work_id` when it is under one: the same
/// words, or a screenshot's cut of them, under the same work or none.
/// Words are compared by their letters and digits alone, whatever their
/// case, spaces and marks.
pub fn pasted_like(
    conn: &Connection,
    profile_id: &str,
    body: &str,
    work_id: Option<&str>,
) -> Result<Vec<Comment>> {
    let wanted = letters_of(body);
    if wanted.is_empty() {
        return Ok(Vec::new());
    }
    let mut statement = conn.prepare(&format!(
        "{SELECT_COMMENT} WHERE profile_id = ?1 AND source IS NULL
            AND (?2 IS NULL OR work_id IS NULL OR work_id = ?2)"
    ))?;
    let rows = statement
        .query_map(params![profile_id, work_id], read_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows
        .into_iter()
        .filter(|one| same_or_cut(&letters_of(&one.body), &wanted))
        .collect())
}

/// What a text says, kept to its letters and digits in lower case.
fn letters_of(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// How long the shorter of two texts must be to be taken for a cut of the
/// longer: a screenshot ends where "Read more" begins.
const CUT_AT_LEAST: usize = 24;

fn same_or_cut(a: &str, b: &str) -> bool {
    let (short, long) = if a.chars().count() <= b.chars().count() {
        (a, b)
    } else {
        (b, a)
    };
    short == long || (short.chars().count() >= CUT_AT_LEAST && long.starts_with(short))
}

/// The latest day a comment `source` read was written: where its next read
/// may stop. None before its first read.
pub fn read_since(conn: &Connection, profile_id: &str, source: &str) -> Result<Option<String>> {
    Ok(conn.query_row(
        "SELECT max(commented_on) FROM comment
          WHERE profile_id = ?1 AND source = ?2 AND remote_id IS NOT NULL",
        params![profile_id, source],
        |row| row.get(0),
    )?)
}

/// The comments `source` read since the moment `since` that wait for an
/// answer, the latest written first.
pub fn waiting_since(
    conn: &Connection,
    profile_id: &str,
    source: &str,
    since: &str,
) -> Result<Vec<Comment>> {
    let mut statement = conn.prepare(&format!(
        "{SELECT_COMMENT} WHERE profile_id = ?1 AND source = ?2 AND state = 'open'
                            AND created_at >= ?3
         ORDER BY commented_on DESC, created_at DESC, rowid DESC"
    ))?;
    let rows = statement
        .query_map(params![profile_id, source, since], read_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// The threads `source` read that still wait for an answer, newest first:
/// the ones its next read looks at again, to see whether the channel
/// answered them on the platform meanwhile.
pub fn waiting_from(conn: &Connection, profile_id: &str, source: &str) -> Result<Vec<String>> {
    let mut statement = conn.prepare(
        "SELECT remote_id FROM comment
          WHERE profile_id = ?1 AND source = ?2 AND remote_id IS NOT NULL AND state = 'open'
          ORDER BY coalesce(commented_on, substr(created_at, 1, 10)) DESC, rowid DESC",
    )?;
    let rows = statement
        .query_map(params![profile_id, source], |row| row.get(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// A field that must say something, trimmed.
fn required_text(value: &str, what: &str) -> Result<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(Error::refused("comment.needsField").param("field", what));
    }
    Ok(trimmed.to_owned())
}

/// A field that may be empty: blank is stored as nothing, so "no author" has
/// one spelling.
fn optional_text(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

/// A day as `YYYY-MM-DD`, checked to be a real one. Blank is no day.
fn day(value: Option<&str>) -> Result<Option<String>> {
    let Some(value) = value.map(str::trim).filter(|v| !v.is_empty()) else {
        return Ok(None);
    };
    if !is_day(value) {
        return Err(Error::refused("comment.badDay").param("value", value));
    }
    Ok(Some(value.to_owned()))
}

/// Whether a string is a real day written `YYYY-MM-DD` — the 30th of
/// February is not one. Public because the answer that reads a comment off a
/// screenshot is held to the same rule as a comment typed in.
pub fn is_day(value: &str) -> bool {
    let parts: Vec<&str> = value.split('-').collect();
    let [year, month, day] = parts.as_slice() else {
        return false;
    };
    if year.len() != 4 || month.len() != 2 || day.len() != 2 {
        return false;
    }
    let (Ok(year), Ok(month), Ok(day)) =
        (year.parse::<i32>(), month.parse::<u8>(), day.parse::<u8>())
    else {
        return false;
    };
    ::time::Month::try_from(month)
        .ok()
        .and_then(|month| ::time::Date::from_calendar_date(year, month, day).ok())
        .is_some()
}

/// Refuse a work of another profile - a comment filed there would be
/// invisible from both sides - and a work that does not go out itself.
///
/// The audience comments on what it saw: a clip, an audio release, a short.
/// A song is never in front of anyone as the song, so a comment filed on it
/// says where it was read wrongly; its card sums up the comments of what was
/// made from it instead (v0.86).
fn a_publication(conn: &Connection, profile_id: &str, work_id: &str) -> Result<()> {
    let found: Option<(String, String)> = conn
        .query_row(
            "SELECT profile_id, kind FROM work WHERE id = ?1",
            params![work_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let Some((_, kind)) = found.filter(|(owner, _)| owner == profile_id) else {
        return Err(Error::not_found("work", work_id));
    };
    let config = crate::profile::config_for(conn, profile_id)?;
    let vocabulary = config.vocabulary(&kind);
    if !vocabulary.has_doors() {
        return Err(Error::refused("comment.notAPublication").param(
            "kind",
            serde_json::to_value(&vocabulary.label).unwrap_or_default(),
        ));
    }
    Ok(())
}

fn unknown(id: &str) -> Error {
    Error::not_found("comment", id)
}

fn read_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Comment> {
    Ok(Comment {
        id: row.get(0)?,
        profile_id: row.get(1)?,
        channel: row.get(2)?,
        work_id: row.get(3)?,
        author: row.get(4)?,
        body: row.get(5)?,
        reply: row.get(6)?,
        state: row.get(7)?,
        commented_on: row.get(8)?,
        source: row.get(9)?,
        remote_id: row.get(10)?,
        url: row.get(11)?,
        created_at: row.get(12)?,
        updated_at: row.get(13)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;

    /// A clip: what an audience comments on. A song never is (v0.86).
    fn song(conn: &Connection, profile_id: &str) -> String {
        fixtures::video(conn, profile_id, "Harbour lights").id
    }

    fn said(channel: &str, body: &str) -> NewComment {
        NewComment {
            channel: channel.into(),
            body: body.into(),
            ..NewComment::default()
        }
    }

    fn keep(conn: &Connection, profile_id: &str, new: NewComment) -> Result<Comment> {
        create_minted(conn, profile_id, new, Minted::fresh())
    }

    #[test]
    fn a_comment_read_off_a_platform_keeps_its_thread_once() {
        let (conn, profile_id) = fixtures::workspace();
        let thread = |remote_id: &str| NewComment {
            channel: "YouTube".into(),
            body: "Seen it twice".into(),
            state: Some(POSTED.into()),
            source: Some("kilna-plugin-test".into()),
            remote_id: Some(remote_id.into()),
            url: Some("https://example.com/c/1".into()),
            ..NewComment::default()
        };

        let kept = keep(&conn, &profile_id, thread("c1")).unwrap();
        assert_eq!(kept.state, POSTED, "answered there before it was read");
        assert_eq!(kept.remote_id.as_deref(), Some("c1"));
        assert!(
            keep(&conn, &profile_id, thread("c1")).is_err(),
            "one row a thread"
        );
        assert_eq!(
            keep(
                &conn,
                &profile_id,
                NewComment {
                    source: None,
                    ..thread("c2")
                }
            )
            .unwrap_err()
            .refusal()
            .map(|refusal| refusal.code),
            Some("comment.needsField"),
            "a thread's id means nothing without the plugin that read it"
        );
        assert_eq!(
            keep(
                &conn,
                &profile_id,
                NewComment {
                    state: Some("pinned".into()),
                    ..thread("c3")
                }
            )
            .unwrap_err()
            .refusal()
            .map(|refusal| refusal.code),
            Some("comment.unknownState")
        );
        assert_eq!(
            channel_called(&conn, &profile_id, "youtube").unwrap(),
            "YouTube",
            "the word already used, whatever its case"
        );
        assert_eq!(
            channel_called(&conn, &profile_id, "TikTok").unwrap(),
            "TikTok"
        );
    }

    #[test]
    fn a_comment_arrives_open_and_trimmed() {
        let (conn, profile_id) = fixtures::workspace();

        let kept = keep(
            &conn,
            &profile_id,
            NewComment {
                author: Some("  ".into()),
                ..said(" main ", "  loved the bridge ")
            },
        )
        .unwrap();

        assert_eq!(kept.state, OPEN);
        assert_eq!(kept.channel, "main");
        assert_eq!(kept.body, "loved the bridge");
        assert_eq!(kept.author, None, "a blank author is no author");
    }

    #[test]
    fn a_comment_without_words_or_a_channel_is_refused() {
        let (conn, profile_id) = fixtures::workspace();

        assert!(keep(&conn, &profile_id, said("main", "   ")).is_err());
        assert!(keep(&conn, &profile_id, said("  ", "hello")).is_err());
    }

    #[test]
    fn the_day_must_be_a_real_day() {
        let (conn, profile_id) = fixtures::workspace();
        let with_day = |day: &str| NewComment {
            commented_on: Some(day.into()),
            ..said("main", "hi")
        };

        assert!(keep(&conn, &profile_id, with_day("2026-02-30")).is_err());
        assert!(keep(&conn, &profile_id, with_day("3 weeks ago")).is_err());
        let kept = keep(&conn, &profile_id, with_day("2026-09-01")).unwrap();
        assert_eq!(kept.commented_on.as_deref(), Some("2026-09-01"));
    }

    #[test]
    fn an_archived_comment_stays_out_of_the_inbox_until_asked_for() {
        let (conn, profile_id) = fixtures::workspace();
        let first = keep(&conn, &profile_id, said("main", "one")).unwrap();
        keep(&conn, &profile_id, said("main", "two")).unwrap();
        update_at(
            &conn,
            &first.id,
            CommentPatch {
                state: Some(ARCHIVED.into()),
                ..CommentPatch::default()
            },
            "2026-09-22T00:00:00Z",
        )
        .unwrap();

        let inbox = list(&conn, &profile_id, &CommentFilter::default()).unwrap();
        assert_eq!(inbox.len(), 1);
        assert_eq!(inbox[0].body, "two");

        let archived = list(
            &conn,
            &profile_id,
            &CommentFilter {
                state: Some(ARCHIVED.into()),
                ..CommentFilter::default()
            },
        )
        .unwrap();
        assert_eq!(archived.len(), 1);
        assert_eq!(archived[0].body, "one");
    }

    /// The list goes by the day each comment was written, the day its row
    /// shows, whatever order they were kept in (v0.197).
    #[test]
    fn comments_are_listed_by_the_day_they_were_written() {
        let (conn, profile_id) = fixtures::workspace();
        for (body, day) in [
            ("kept first", Some("2026-11-07")),
            ("kept second", Some("2026-11-17")),
            ("no day", None),
            ("kept last", Some("2026-11-10")),
        ] {
            keep(
                &conn,
                &profile_id,
                NewComment {
                    commented_on: day.map(Into::into),
                    ..said("main", body)
                },
            )
            .unwrap();
        }

        let listed: Vec<String> = list(&conn, &profile_id, &CommentFilter::default())
            .unwrap()
            .into_iter()
            .map(|one| one.body)
            .collect();

        // The one with no day goes by the day it was kept: today, the latest.
        assert_eq!(
            listed,
            ["no day", "kept second", "kept last", "kept first"],
            "{listed:?}"
        );
    }

    /// The tabs count what each state holds, under the channel and the
    /// search, and the state filter itself is no part of the count.
    #[test]
    fn the_states_are_counted_under_everything_but_the_state() {
        let (conn, profile_id) = fixtures::workspace();
        let open = keep(&conn, &profile_id, said("main", "open one")).unwrap();
        let answered = keep(&conn, &profile_id, said("main", "answered one")).unwrap();
        let archived = keep(&conn, &profile_id, said("main", "archived one")).unwrap();
        keep(&conn, &profile_id, said("other", "open elsewhere")).unwrap();
        for (id, state) in [(&answered.id, POSTED), (&archived.id, ARCHIVED)] {
            update_at(
                &conn,
                id,
                CommentPatch {
                    state: Some(state.into()),
                    ..CommentPatch::default()
                },
                "2026-09-22T00:00:00Z",
            )
            .unwrap();
        }
        assert_eq!(open.state, OPEN);

        let on_main = CommentFilter {
            channel: Some("main".into()),
            state: Some(OPEN.into()),
            ..CommentFilter::default()
        };
        assert_eq!(
            state_counts(&conn, &profile_id, &on_main).unwrap(),
            StateCounts {
                open: 1,
                posted: 1,
                archived: 1
            }
        );
        let searched = CommentFilter {
            search: Some("open".into()),
            ..CommentFilter::default()
        };
        assert_eq!(
            state_counts(&conn, &profile_id, &searched).unwrap(),
            StateCounts {
                open: 2,
                posted: 0,
                archived: 0
            }
        );
    }

    #[test]
    fn a_state_outside_the_three_is_refused() {
        let (conn, profile_id) = fixtures::workspace();
        let kept = keep(&conn, &profile_id, said("main", "hi")).unwrap();

        let refused = update_at(
            &conn,
            &kept.id,
            CommentPatch {
                state: Some("answered".into()),
                ..CommentPatch::default()
            },
            "2026-09-22T00:00:00Z",
        );

        assert!(
            refused.is_err(),
            "a drafted reply is read off `reply`, not stored"
        );
    }

    #[test]
    fn channels_are_the_words_already_used_with_what_waits_on_each() {
        let (conn, profile_id) = fixtures::workspace();
        keep(&conn, &profile_id, said("main", "a")).unwrap();
        keep(&conn, &profile_id, said("main", "b")).unwrap();
        let done = keep(&conn, &profile_id, said("second", "c")).unwrap();
        update_at(
            &conn,
            &done.id,
            CommentPatch {
                state: Some(POSTED.into()),
                ..CommentPatch::default()
            },
            "2026-09-22T00:00:00Z",
        )
        .unwrap();

        let channels = channels(&conn, &profile_id).unwrap();

        assert_eq!(
            channels,
            vec![("main".to_owned(), 2), ("second".to_owned(), 0)],
            "a channel with nothing waiting is still a channel"
        );
    }

    #[test]
    fn a_work_counts_its_comments_and_what_still_waits() {
        let (conn, profile_id) = fixtures::workspace();
        let work_id = song(&conn, &profile_id);
        let about = |body: &str| NewComment {
            work_id: Some(work_id.clone()),
            ..said("main", body)
        };
        keep(&conn, &profile_id, about("one")).unwrap();
        let answered = keep(&conn, &profile_id, about("two")).unwrap();
        let archived = keep(&conn, &profile_id, about("three")).unwrap();
        keep(&conn, &profile_id, said("main", "about nothing")).unwrap();
        for (id, state) in [(&answered.id, POSTED), (&archived.id, ARCHIVED)] {
            update_at(
                &conn,
                id,
                CommentPatch {
                    state: Some(state.into()),
                    ..CommentPatch::default()
                },
                "2026-09-22T00:00:00Z",
            )
            .unwrap();
        }

        assert_eq!(count_for_work(&conn, &work_id).unwrap(), (2, 1));
    }

    #[test]
    fn the_voice_of_a_channel_is_what_was_posted_there() {
        let (conn, profile_id) = fixtures::workspace();
        let post = |channel: &str, body: &str, reply: &str| {
            let kept = keep(&conn, &profile_id, said(channel, body)).unwrap();
            update_at(
                &conn,
                &kept.id,
                CommentPatch {
                    reply: Some(Some(reply.into())),
                    state: Some(POSTED.into()),
                    ..CommentPatch::default()
                },
                "2026-09-22T00:00:00Z",
            )
            .unwrap();
            kept
        };
        post("main", "q1", "thank you!");
        post("second", "q2", "cheers");
        let drafted = keep(
            &conn,
            &profile_id,
            NewComment {
                reply: Some("not sent yet".into()),
                ..said("main", "q3")
            },
        )
        .unwrap();

        let voice = posted_on(&conn, &profile_id, "main", &drafted.id, 10).unwrap();

        assert_eq!(voice, vec![("q1".to_owned(), "thank you!".to_owned())]);
    }

    #[test]
    fn a_work_of_another_profile_is_refused() {
        let (conn, profile_id) = fixtures::workspace();

        let refused = keep(
            &conn,
            &profile_id,
            NewComment {
                work_id: Some("somewhere-else".into()),
                ..said("main", "hi")
            },
        );

        assert!(refused.is_err());
    }

    /// The audience comments on what it saw - a clip, an audio release, a
    /// short - and never on the song, which nobody sees as the song.
    #[test]
    fn a_comment_on_a_work_that_never_goes_out_is_refused() {
        let (conn, profile_id) = fixtures::workspace();
        let song = fixtures::song(&conn, &profile_id, "Harbour lights");

        let refused = keep(
            &conn,
            &profile_id,
            NewComment {
                work_id: Some(song.id.clone()),
                ..said("main", "loved it")
            },
        )
        .unwrap_err();
        assert_eq!(
            refused.refusal().map(|r| r.code),
            Some("comment.notAPublication")
        );

        // Moving one there is refused the same way.
        let loose = keep(&conn, &profile_id, said("main", "loved it")).unwrap();
        let moved = update_at(
            &conn,
            &loose.id,
            CommentPatch {
                work_id: Some(Some(song.id)),
                ..CommentPatch::default()
            },
            "2026-09-30T00:00:00Z",
        )
        .unwrap_err();
        assert_eq!(
            moved.refusal().map(|r| r.code),
            Some("comment.notAPublication")
        );
    }

    #[test]
    fn a_comment_goes_to_the_trash_with_its_work_and_comes_back_with_it() {
        let (conn, profile_id) = fixtures::workspace();
        let work_id = song(&conn, &profile_id);
        let kept = keep(
            &conn,
            &profile_id,
            NewComment {
                work_id: Some(work_id.clone()),
                ..said("main", "loved it")
            },
        )
        .unwrap();

        let entry = crate::trash::discard(&conn, crate::trash::Entity::Work, &work_id).unwrap();
        assert!(get(&conn, &kept.id).unwrap().is_none());

        crate::trash::restore(&conn, &entry).unwrap();
        assert_eq!(get(&conn, &kept.id).unwrap().unwrap().body, "loved it");
    }
}
