use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::db::unit::atomically;
use crate::error::{Error, Result};
use crate::minted::Minted;
use crate::time::now;

/// A draft kept whole. Bodies are never stored as diffs — see ADR 0002.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct Version {
    pub id: String,
    pub work_id: String,
    pub role: String,
    pub revision: i64,
    pub label: Option<String>,
    pub body: String,
    pub meta: Map<String, Value>,
    /// The version this one was written from, when it was written from one.
    /// Revisions stay a line per role for numbering; this is the tree behind
    /// the line. `None` after the parent is deleted — a pruned branch keeps
    /// its leaves.
    pub parent_version_id: Option<String>,
    /// The trial of an experiment this text was taken from, while the trial
    /// is there (ADR 0061).
    pub trial_id: Option<String>,
    pub created_at: String,
}

/// A version without its body — enough to draw a history list.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct VersionSummary {
    pub id: String,
    pub work_id: String,
    pub role: String,
    pub revision: i64,
    pub label: Option<String>,
    /// Characters in the body; the list shows growth without loading it.
    pub length: i64,
    pub parent_version_id: Option<String>,
    /// The trial it was taken from, when it was.
    pub trial_id: Option<String>,
    pub created_at: String,
    pub is_current: bool,
    /// Marked as the one that stands for its role, in a role that is no
    /// draft - the style prompt the song is made with (v0.100.3, ADR 0069).
    pub is_main: bool,
    /// For a version in a commenting role: the version it comments on, when
    /// it was written about one (`meta.about`). The versions tab pairs by
    /// this first, and by revision number only for commentary that has none.
    pub about_version_id: Option<String>,
    /// The other version, for a comparison of two (`meta.against`, v1.38).
    pub against_version_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(optional_fields)]
pub struct NewVersion {
    pub role: String,
    pub body: String,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub meta: Option<Map<String, Value>>,
    /// Make this the work's current version - current of its role. Defaults
    /// to true: a new draft is almost always the one being worked on. Only a
    /// draft can be: a version of a role that is not one - a style prompt, a
    /// brief, a review - is written beside the current text and never in its
    /// place, whatever this says (v0.99, see [`is_draft`]). And only in its
    /// role: a draft of another role than the current one - a video's context
    /// beside its plot - waits beside it too (v0.109, see `takes_current`).
    // Not an `Option`, so `optional_fields` cannot reach it - said by hand.
    #[serde(default = "default_true")]
    #[ts(optional = nullable)]
    pub make_current: bool,
    /// The version this one was derived from. Must belong to the same work
    /// and the same role: a draft is not written from a style prompt.
    #[serde(default)]
    pub parent_version_id: Option<String>,
    /// The trial of an experiment the text was taken from (ADR 0061): kept
    /// so the trial can show where it went. Must be a kept trial.
    #[serde(default)]
    pub trial_id: Option<String>,
}

fn default_true() -> bool {
    true
}

impl Default for NewVersion {
    /// An empty body in no role, made current - the shape a deserialised one
    /// takes when it names nothing else.
    fn default() -> Self {
        Self {
            role: String::new(),
            body: String::new(),
            label: None,
            meta: None,
            make_current: true,
            parent_version_id: None,
            trial_id: None,
        }
    }
}

const SELECT_VERSION: &str = "SELECT id, work_id, role, revision, label, body, meta, created_at, \
     parent_version_id, trial_id FROM work_version";

/// Add a version to a work.
///
/// The revision counts up per (work, role), so lyrics and style advance
/// independently — revising a style prompt does not renumber the lyrics.
pub fn create(conn: &Connection, work_id: &str, new: NewVersion) -> Result<Version> {
    create_minted(conn, work_id, new, Minted::fresh())
}

/// Add a version with the id and timestamp already decided.
///
/// The seam a replay comes back through: live, `create` mints them; replaying,
/// the log supplies what the first run generated, so the version lands under
/// the id everything else already names. See ADR 0014.
///
/// One unit: the row and the work's pointer to it land together, alone or as
/// part of a larger gesture - see [`crate::db::unit`].
pub fn create_minted(
    conn: &Connection,
    work_id: &str,
    new: NewVersion,
    minted: Minted,
) -> Result<Version> {
    let id = atomically(conn, |tx| create_in(tx, work_id, new, &minted))?;
    get(conn, &id)?.ok_or_else(|| Error::Internal("the version vanished after insert".into()))
}

/// The body of [`create_minted`]: the rows, and the new id.
fn create_in(tx: &Connection, work_id: &str, new: NewVersion, minted: &Minted) -> Result<String> {
    let exists: bool = tx
        .query_row("SELECT 1 FROM work WHERE id = ?1", params![work_id], |_| {
            Ok(true)
        })
        .optional()?
        .unwrap_or(false);
    if !exists {
        return Err(Error::not_found("work", work_id));
    }

    let revision: i64 = tx.query_row(
        "SELECT coalesce(max(revision), 0) + 1 FROM work_version WHERE work_id = ?1 AND role = ?2",
        params![work_id, new.role],
        |row| row.get(0),
    )?;

    // A parent is a fact about lineage, and lineage does not cross works or
    // roles. Checked here rather than left to the foreign key, which only
    // knows that the row exists.
    if let Some(parent) = &new.parent_version_id {
        check_line(tx, work_id, &new.role, parent)?;
    }
    // Taken from a trial: one that was kept, and only into the role its lab
    // keeps trials in - what "the trial went there" has to mean.
    if let Some(trial) = &new.trial_id {
        crate::lab::harvest::check_into(tx, trial, work_id, &new.role)?;
    }

    let id = minted.id().to_owned();
    let timestamp = minted.at().to_owned();

    tx.execute(
        "INSERT INTO work_version (id, work_id, role, revision, label, body, meta, created_at,
                                   parent_version_id, trial_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            id,
            work_id,
            new.role,
            revision,
            new.label,
            new.body,
            Value::Object(new.meta.unwrap_or_default()).to_string(),
            timestamp,
            new.parent_version_id,
            new.trial_id,
        ],
    )?;

    if new.make_current
        && is_draft(tx, work_id, &new.role)?
        && takes_current(tx, work_id, &new.role)?
    {
        tx.execute(
            "UPDATE work SET current_version_id = ?2, updated_at = ?3 WHERE id = ?1",
            params![work_id, id, timestamp],
        )?;
    } else {
        // The work still changed, even if its current version did not.
        tx.execute(
            "UPDATE work SET updated_at = ?2 WHERE id = ?1",
            params![work_id, timestamp],
        )?;
    }

    Ok(id)
}

/// The version a work stands on: its current text, when it has one.
pub fn current_of(conn: &Connection, work_id: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT current_version_id FROM work WHERE id = ?1",
            params![work_id],
            |row| row.get::<_, Option<String>>(0),
        )
        .optional()?
        .flatten())
}

/// Stand a work on one of its versions again, when it is still there.
pub fn stand_on_at(conn: &Connection, work_id: &str, id: &str, at: &str) -> Result<()> {
    conn.execute(
        "UPDATE work SET current_version_id = ?2, updated_at = ?3
          WHERE id = ?1 AND EXISTS (SELECT 1 FROM work_version WHERE id = ?2 AND work_id = ?1)",
        params![work_id, id, at],
    )?;
    Ok(())
}

/// Whether a new draft of `role` becomes the work's current version when it
/// asks to: "current" is current of its role. It takes the place of the
/// current version when that one is of the same role, or when the work has
/// none; a draft of another role of the same work - a video's context beside
/// its plot - is written beside it and does not take the work's text over.
/// Making another role's version the work's text is a choice of its own
/// (`set_current`). A script that wrote a plot, then a context, made the
/// context the text of 25 clips (wish 3988).
fn takes_current(conn: &Connection, work_id: &str, role: &str) -> Result<bool> {
    let current_role: Option<String> = conn
        .query_row(
            "SELECT v.role FROM work w JOIN work_version v ON v.id = w.current_version_id
              WHERE w.id = ?1",
            params![work_id],
            |row| row.get(0),
        )
        .optional()?;
    match current_role {
        None => Ok(true),
        Some(current) if current == role => Ok(true),
        // A current version that is no draft is no text of the work to keep.
        Some(current) => Ok(!is_draft(conn, work_id, &current)?),
    }
}

/// Whether `id` is a version of `work_id` in `role` - one a new version in
/// that role may be written from (ADR 0055).
pub fn in_line(conn: &Connection, work_id: &str, role: &str, id: &str) -> Result<bool> {
    Ok(conn
        .query_row(
            "SELECT 1 FROM work_version WHERE id = ?1 AND work_id = ?2 AND role = ?3",
            params![id, work_id, role],
            |_| Ok(true),
        )
        .optional()?
        .unwrap_or(false))
}

/// Refuse a parent that is not a version of `work_id` in `role`, in the
/// words a person and an agent both read.
pub fn check_line(conn: &Connection, work_id: &str, role: &str, parent: &str) -> Result<()> {
    if in_line(conn, work_id, role, parent)? {
        return Ok(());
    }
    Err(Error::refused("version.parentNotSameRole")
        .param("parent", parent)
        .param("role", role))
}

pub fn get(conn: &Connection, id: &str) -> Result<Option<Version>> {
    let raw = conn
        .query_row(
            &format!("{SELECT_VERSION} WHERE id = ?1"),
            params![id],
            read_row,
        )
        .optional()?;

    raw.map(RawVersion::into_version).transpose()
}

/// Every version of a work, newest first within each role.
pub fn list(conn: &Connection, work_id: &str) -> Result<Vec<VersionSummary>> {
    let mut statement = conn.prepare(
        "SELECT v.id, v.work_id, v.role, v.revision, v.label, length(v.body), v.created_at,
                v.id = coalesce(w.current_version_id, '') AS is_current, v.parent_version_id,
                json_extract(v.meta, '$.about'), v.trial_id, v.is_main,
                json_extract(v.meta, '$.against')
         FROM work_version v
         JOIN work w ON w.id = v.work_id
         WHERE v.work_id = ?1
         ORDER BY v.role, v.revision DESC",
    )?;

    let rows = statement.query_map(params![work_id], |row| {
        Ok(VersionSummary {
            id: row.get(0)?,
            work_id: row.get(1)?,
            role: row.get(2)?,
            revision: row.get(3)?,
            label: row.get(4)?,
            length: row.get(5)?,
            created_at: row.get(6)?,
            is_current: row.get::<_, i64>(7)? == 1,
            is_main: row.get::<_, i64>(11)? == 1,
            parent_version_id: row.get(8)?,
            about_version_id: row.get(9)?,
            trial_id: row.get(10)?,
            against_version_id: row.get(12)?,
        })
    })?;

    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

/// The newest version of a work in a given role.
pub fn latest(conn: &Connection, work_id: &str, role: &str) -> Result<Option<Version>> {
    let raw = conn
        .query_row(
            &format!(
                "{SELECT_VERSION} WHERE work_id = ?1 AND role = ?2 ORDER BY revision DESC LIMIT 1"
            ),
            params![work_id, role],
            read_row,
        )
        .optional()?;

    raw.map(RawVersion::into_version).transpose()
}

/// The version that stands for a role of a work: the work's current one when
/// it is of that role, the one marked main in a role that is no draft, and
/// the newest otherwise (v0.100.3, ADR 0069).
///
/// What a reader of "the song's style prompt" or "the song's lyrics" asks
/// for. The newest revision is not it: a person keeps six style prompts and
/// sings one of them, and writes a seventh to try without giving up the one
/// they sing.
pub fn for_role(conn: &Connection, work_id: &str, role: &str) -> Result<Option<Version>> {
    let raw = conn
        .query_row(
            "SELECT v.id, v.work_id, v.role, v.revision, v.label, v.body, v.meta, v.created_at,
                    v.parent_version_id, v.trial_id
               FROM work_version v JOIN work w ON w.id = v.work_id
              WHERE v.work_id = ?1 AND v.role = ?2
              ORDER BY v.id = coalesce(w.current_version_id, '') DESC, v.is_main DESC,
                       v.revision DESC
              LIMIT 1",
            params![work_id, role],
            read_row,
        )
        .optional()?;

    raw.map(RawVersion::into_version).transpose()
}

/// The version `version` follows (v0.106): the one it was written from while
/// that is still there in its role, otherwise the revision before it. The
/// Versions tab's rule (`lib/history`'s `predecessor`), so a prompt's
/// `{previous_version}` and the comparison on screen read the same text.
pub fn before(conn: &Connection, version: &Version) -> Result<Option<Version>> {
    if let Some(parent) = &version.parent_version_id
        && let Some(found) = get(conn, parent)?
        && found.work_id == version.work_id
        && found.role == version.role
    {
        return Ok(Some(found));
    }
    let raw = conn
        .query_row(
            &format!(
                "{SELECT_VERSION} WHERE work_id = ?1 AND role = ?2 AND revision < ?3 \
                 ORDER BY revision DESC LIMIT 1"
            ),
            params![version.work_id, version.role, version.revision],
            read_row,
        )
        .optional()?;

    raw.map(RawVersion::into_version).transpose()
}

/// Mark a version the main one of its role, and the one marked before it not;
/// what was main before, if anything, comes back for an undo.
///
/// Refused for a draft: the text the work is, is chosen by making it current,
/// and two marks saying which draft is the work would be two truths.
pub fn set_main_at(
    conn: &Connection,
    work_id: &str,
    version_id: &str,
    at: &str,
) -> Result<Option<String>> {
    check_belongs(conn, work_id, version_id)?;
    let role: String = conn.query_row(
        "SELECT role FROM work_version WHERE id = ?1",
        params![version_id],
        |row| row.get(0),
    )?;
    if is_draft(conn, work_id, &role)? {
        return Err(Error::refused("version.draftIsMadeCurrent").param("role", role));
    }
    let before: Option<String> = conn
        .query_row(
            "SELECT id FROM work_version WHERE work_id = ?1 AND role = ?2 AND is_main = 1",
            params![work_id, role],
            |row| row.get(0),
        )
        .optional()?;
    put_main_at(conn, work_id, &role, Some(version_id), at)?;
    Ok(before)
}

/// Make `version_id` the main one of `role`, or leave the role with none: an
/// undo puts back what was main, including nothing. A version gone since is
/// not marked - the role then reads its newest, as with none.
pub fn put_main_at(
    conn: &Connection,
    work_id: &str,
    role: &str,
    version_id: Option<&str>,
    at: &str,
) -> Result<()> {
    atomically(conn, |tx| {
        // The old mark comes off first: the index allows one per role, and a
        // second set before the first is cleared would be refused by it.
        tx.execute(
            "UPDATE work_version SET is_main = 0
              WHERE work_id = ?1 AND role = ?2 AND is_main = 1 AND id IS NOT ?3",
            params![work_id, role, version_id],
        )?;
        if let Some(id) = version_id {
            tx.execute(
                "UPDATE work_version SET is_main = 1
                  WHERE id = ?1 AND work_id = ?2 AND role = ?3",
                params![id, work_id, role],
            )?;
        }
        // Which style prompt the song is made with is a change to the song.
        tx.execute(
            "UPDATE work SET updated_at = ?2 WHERE id = ?1",
            params![work_id, at],
        )?;
        Ok(())
    })
}

/// Point a work at one of its versions.
/// Refuse a version that is not one of the work's own.
///
/// What is left of `set_current`: choosing the current version is a
/// `work.update` of `current_version_id` since v0.76.1, so it is in the
/// operations log and undo takes back that choice rather than whatever came
/// before it. The patch itself does not check whose version it names, so the
/// command asks here first.
pub fn check_belongs(conn: &Connection, work_id: &str, version_id: &str) -> Result<()> {
    let belongs: bool = conn
        .query_row(
            "SELECT 1 FROM work_version WHERE id = ?1 AND work_id = ?2",
            params![version_id, work_id],
            |_| Ok(true),
        )
        .optional()?
        .unwrap_or(false);

    if !belongs {
        return Err(Error::refused("version.notOfWork")
            .param("version", version_id)
            .param("work", work_id));
    }
    Ok(())
}

/// Whether a version of `role` is a draft of the work: a time the work was
/// written, which the work's current text can be.
///
/// The work's kind says, through the role (`counts_as_version`, ADR 0001): a
/// song's lyrics are; its style prompt, its brief and a review of it are
/// texts written about the song, and making one of them current made it the
/// song - its text on the overview, the corpus the guard of repeats reads,
/// what `{body}` gives the assistant. A role the kind does not name is taken
/// as a draft, as it was before any role could say otherwise.
pub fn is_draft(conn: &Connection, work_id: &str, role: &str) -> Result<bool> {
    let (profile_id, kind): (String, String) = conn
        .query_row(
            "SELECT profile_id, kind FROM work WHERE id = ?1",
            params![work_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?
        .ok_or_else(|| Error::not_found("work", work_id))?;
    let config = crate::profile::config_for(conn, &profile_id)?;
    Ok(config
        .vocabulary(&kind)
        .version_roles
        .iter()
        .find(|known| known.key == role)
        .is_none_or(|known| known.counts_as_a_version()))
}

/// Refuse to make a version current when it is not a draft of the work -
/// see [`is_draft`].
pub fn check_draft(conn: &Connection, work_id: &str, version_id: &str) -> Result<()> {
    let role: String = conn
        .query_row(
            "SELECT role FROM work_version WHERE id = ?1",
            params![version_id],
            |row| row.get(0),
        )
        .optional()?
        .ok_or_else(|| Error::not_found("version", version_id))?;
    if is_draft(conn, work_id, &role)? {
        return Ok(());
    }
    Err(Error::refused("version.notADraft").param("role", role))
}

/// Point every work whose current version is not a draft at its newest draft,
/// or at nothing when it has none (v0.99).
///
/// Before v0.99 nothing held a version that is no draft back from becoming
/// current: a style prompt typed into could become the song, and the brief
/// an experiment was written in was its current version. What a role is, is
/// read off the profile, which the upgrade has brought up to date by the time
/// a workspace is opened - so this runs there, after it, and finds nothing to
/// do once the rows obey the rule. Not logged: like a migration, it corrects
/// what an older build wrote rather than doing anything a person asked for.
pub fn settle_current(conn: &Connection) -> Result<usize> {
    let rows: Vec<(String, String, String, String)> = conn
        .prepare(
            "SELECT w.id, w.profile_id, w.kind, v.role FROM work w
             JOIN work_version v ON v.id = w.current_version_id",
        )?
        .query_map([], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut configs: std::collections::BTreeMap<String, crate::profile::config::ProfileConfig> =
        std::collections::BTreeMap::new();
    let mut settled = 0;
    for (work_id, profile_id, kind, role) in rows {
        if !configs.contains_key(&profile_id) {
            configs.insert(
                profile_id.clone(),
                crate::profile::config_for(conn, &profile_id)?,
            );
        }
        let vocabulary = configs[&profile_id].vocabulary(&kind);
        let draft = |key: &str| {
            vocabulary
                .version_roles
                .iter()
                .find(|known| known.key == key)
                .is_none_or(|known| known.counts_as_a_version())
        };
        if draft(&role) {
            continue;
        }
        let drafts: Vec<String> = vocabulary
            .version_roles
            .iter()
            .filter(|known| known.counts_as_a_version())
            .map(|known| known.key.clone())
            .collect();
        // The newest version of a role that is a draft: the text the work
        // was last written in, which is what "current" meant.
        let mut newest: Option<(String, String)> = None;
        let mut statement = conn.prepare(
            "SELECT id, role, created_at FROM work_version WHERE work_id = ?1
             ORDER BY created_at DESC, revision DESC, rowid DESC",
        )?;
        let versions = statement.query_map(params![work_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        for version in versions {
            let (id, of_role) = version?;
            if drafts.contains(&of_role) {
                newest = Some((id, of_role));
                break;
            }
        }
        conn.execute(
            "UPDATE work SET current_version_id = ?2 WHERE id = ?1",
            params![work_id, newest.map(|(id, _)| id)],
        )?;
        settled += 1;
    }
    Ok(settled)
}

/// Change the body of a version in place.
///
/// The one edit a version accepts, and only while nothing has judged it. The
/// editing session keeps its changes in one version rather than minting one
/// per keystroke or one per opening (ADR 0015) — but a score is a snapshot of
/// the text it read (ADR 0002), and a body rewritten underneath one would
/// silently change what the number was about. A scored version refuses with
/// its own error kind, so the session can start the next revision instead of
/// showing a refusal.
pub fn update_body_at(conn: &Connection, id: &str, body: &str, at: &str) -> Result<Version> {
    let Some(work_id) = conn
        .query_row(
            "SELECT work_id FROM work_version WHERE id = ?1",
            params![id],
            |row| row.get::<_, String>(0),
        )
        .optional()?
    else {
        return Err(Error::not_found("version", id));
    };

    let scored: bool = conn
        .query_row(
            "SELECT 1 FROM work_score WHERE version_id = ?1 LIMIT 1",
            params![id],
            |_| Ok(true),
        )
        .optional()?
        .unwrap_or(false);
    if scored {
        return Err(Error::Frozen(format!(
            "version `{id}` has been scored; a score is a snapshot of the text it read, so the next revision is where this change goes"
        )));
    }

    conn.execute(
        "UPDATE work_version SET body = ?2, edited_at = ?3 WHERE id = ?1",
        params![id, body, at],
    )?;
    // The work moved too: its summary, its place in "recently edited", the
    // catalogue's sort by change all read `updated_at`.
    conn.execute(
        "UPDATE work SET updated_at = ?2 WHERE id = ?1",
        params![work_id, at],
    )?;

    get(conn, id)?.ok_or_else(|| Error::Internal("the version vanished after update".into()))
}

/// Delete a version.
///
/// Deleting the current one leaves the work pointing at the newest remaining
/// version in the same role, rather than at nothing.
/// A part of a text, as its own markup names it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Section {
    /// The name the text gives it: `Verse 1`, `Chorus`, `Припев`.
    pub name: String,
    /// The lines under it, joined -- empty for a marker with nothing beneath.
    pub body: String,
}

/// The sections a text marks out for itself.
///
/// A lyric is written with its parts named on their own lines -- `[Verse 1]`,
/// `[Chorus]`, `(Bridge)` -- and that markup is the frame a storyboard is
/// built on: one scene per part, before a person touches it. Read from the
/// workspace's own texts rather than from a fixed list of names: 330 of the
/// 346 lyrics in the workspace this was written against mark their parts this
/// way, in two languages, and some name the part and then describe it
/// (`[Verse 1: Intimate Whisper]`).
///
/// Only a line that is *nothing but* a marker counts. A bracket inside a line
/// of the text is part of the line, and a heading (`## Chorus`) is not read as
/// a marker at all: headings belong to the other roles -- a critique, a style
/// note -- where they structure prose rather than name a part of a song, and
/// reading them here would cut a review into scenes.
///
/// Anything above the first marker is left out: a lyric often opens with a
/// line of style or a title, and that is not a part of the song.
pub fn sections(body: &str) -> Vec<Section> {
    let mut sections: Vec<Section> = Vec::new();
    let mut lines: Vec<&str> = Vec::new();

    for line in body.lines() {
        if let Some(name) = marker(line) {
            if let Some(open) = sections.last_mut() {
                open.body = joined(&lines);
            }
            lines.clear();
            sections.push(Section {
                name,
                body: String::new(),
            });
        } else if !sections.is_empty() {
            lines.push(line);
        }
    }
    if let Some(open) = sections.last_mut() {
        open.body = joined(&lines);
    }

    sections
}

/// The name on a line that is nothing but a marker, if it is one.
fn marker(line: &str) -> Option<String> {
    let line = line.trim();
    let inside = line
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
        .or_else(|| {
            line.strip_prefix('(')
                .and_then(|rest| rest.strip_suffix(')'))
        })?;
    let inside = inside.trim();
    // A bracket holding another bracket is not a marker but a line that
    // happens to start and end with one.
    if inside.is_empty() || inside.contains('[') || inside.contains(']') {
        return None;
    }
    Some(inside.to_owned())
}

/// The lines of a part, with the blank lines around it trimmed away.
fn joined(lines: &[&str]) -> String {
    let mut lines = lines;
    while lines.first().is_some_and(|line| line.trim().is_empty()) {
        lines = &lines[1..];
    }
    while lines.last().is_some_and(|line| line.trim().is_empty()) {
        lines = &lines[..lines.len() - 1];
    }
    lines.join(
        "
",
    )
}

pub fn delete(conn: &Connection, id: &str) -> Result<()> {
    atomically(conn, |tx| delete_in(tx, id))
}

fn delete_in(tx: &Connection, id: &str) -> Result<()> {
    let Some((work_id, role)) = tx
        .query_row(
            "SELECT work_id, role FROM work_version WHERE id = ?1",
            params![id],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
        )
        .optional()?
    else {
        return Err(Error::not_found("version", id));
    };

    let was_current: bool = tx
        .query_row(
            "SELECT 1 FROM work WHERE id = ?1 AND current_version_id = ?2",
            params![work_id, id],
            |_| Ok(true),
        )
        .optional()?
        .unwrap_or(false);

    tx.execute("DELETE FROM work_version WHERE id = ?1", params![id])?;

    if was_current {
        let replacement: Option<String> = tx
            .query_row(
                "SELECT id FROM work_version WHERE work_id = ?1 AND role = ?2
                 ORDER BY revision DESC LIMIT 1",
                params![work_id, role],
                |row| row.get(0),
            )
            .optional()?;

        tx.execute(
            "UPDATE work SET current_version_id = ?2, updated_at = ?3 WHERE id = ?1",
            params![work_id, replacement, now()],
        )?;
    }

    Ok(())
}

struct RawVersion {
    id: String,
    work_id: String,
    role: String,
    revision: i64,
    label: Option<String>,
    body: String,
    meta: String,
    created_at: String,
    parent_version_id: Option<String>,
    trial_id: Option<String>,
}

fn read_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<RawVersion> {
    Ok(RawVersion {
        id: row.get(0)?,
        work_id: row.get(1)?,
        role: row.get(2)?,
        revision: row.get(3)?,
        label: row.get(4)?,
        body: row.get(5)?,
        meta: row.get(6)?,
        created_at: row.get(7)?,
        parent_version_id: row.get(8)?,
        trial_id: row.get(9)?,
    })
}

impl RawVersion {
    fn into_version(self) -> Result<Version> {
        Ok(Version {
            meta: serde_json::from_str(&self.meta)?,
            id: self.id,
            work_id: self.work_id,
            role: self.role,
            revision: self.revision,
            label: self.label,
            body: self.body,
            parent_version_id: self.parent_version_id,
            trial_id: self.trial_id,
            created_at: self.created_at,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::work;

    /// The markup a lyric actually uses: a marker on its own line, the lines
    /// under it, a preamble above the first marker that belongs to no part.
    #[test]
    fn a_text_divides_at_the_markers_it_carries() {
        let body = "a note about the style

[Verse 1]
first line
second line

[Chorus]
the hook

(Bridge)
turning
";
        let parts = sections(body);
        assert_eq!(
            parts.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
            ["Verse 1", "Chorus", "Bridge"],
            "round brackets mark a part too, and the preamble is no part"
        );
        assert_eq!(
            parts[0].body,
            "first line
second line"
        );
        assert_eq!(parts[1].body, "the hook");
    }

    /// A video's plot is its text; a context written after it with "make
    /// current" is written beside it and does not take the text over - and a
    /// new plot still does (wish 3988).
    #[test]
    fn a_draft_of_another_role_does_not_take_the_works_text_over() {
        let (conn, profile_id) = crate::fixtures::workspace();
        let clip = crate::fixtures::video(&conn, &profile_id, "Tide (video)");
        let draft = |role: &str, body: &str| {
            create(
                &conn,
                &clip.id,
                NewVersion {
                    role: role.into(),
                    body: body.into(),
                    ..NewVersion::default()
                },
            )
            .unwrap()
        };
        let current = || {
            crate::work::get(&conn, &clip.id)
                .unwrap()
                .unwrap()
                .current_version_id
        };

        let plot = draft("plot", "A pier at dawn.");
        assert_eq!(current(), Some(plot.id.clone()));
        draft("context", "Shot on film, grey sea.");
        assert_eq!(
            current(),
            Some(plot.id),
            "the context waits beside the plot"
        );
        let second = draft("plot", "A pier at dusk.");
        assert_eq!(current(), Some(second.id), "a plot takes the plot's place");
    }
    /// A part named and left empty is the material, not a miss: `[End]`,
    /// `[Guitar Solo]`, a `[Chorus]` repeated by marker alone. It is a part of
    /// the song and becomes a scene like any other.
    #[test]
    fn a_marker_with_no_lines_is_still_a_part() {
        let parts = sections(
            "[Intro]

[Verse 1]
a line

[End]
",
        );
        assert_eq!(parts.len(), 3);
        assert!(parts[0].body.is_empty(), "an intro with no words is a part");
        assert!(parts[2].body.is_empty(), "and so is the end");
    }

    /// Only a line that is nothing but a marker counts. A bracket inside a
    /// line belongs to the line, and a heading is not a marker at all —
    /// headings structure the prose of a critique or a style note, and
    /// reading them here would cut a review into scenes.
    #[test]
    fn a_bracket_inside_a_line_and_a_heading_are_not_markers() {
        assert!(
            sections(
                "she said [quietly] and left
the door open
"
            )
            .is_empty(),
            "a bracket mid-line is part of the line"
        );
        assert!(
            sections(
                "## Chorus

the hook
"
            )
            .is_empty(),
            "a heading is not a part of a song"
        );
        assert!(
            sections(
                "[a line [with] brackets]
"
            )
            .is_empty(),
            "a bracket holding another is a line, not a marker"
        );
        assert!(
            sections(
                "[]
text
"
            )
            .is_empty(),
            "an empty marker is none"
        );
    }

    /// A text with no markup has no parts — said plainly, rather than coming
    /// back as one part holding everything.
    #[test]
    fn a_text_with_no_markup_has_no_parts() {
        assert!(
            sections(
                "just a few lines
with no markers at all
"
            )
            .is_empty()
        );
        assert!(sections("").is_empty());
    }

    fn a_work(conn: &Connection, profile_id: &str) -> String {
        fixtures::song(conn, profile_id, "Subject").id
    }

    fn draft(role: &str, body: &str) -> NewVersion {
        NewVersion {
            role: role.into(),
            body: body.into(),
            label: None,
            meta: None,
            make_current: true,
            parent_version_id: None,
            trial_id: None,
        }
    }

    #[test]
    fn revisions_count_up_per_role_independently() {
        let (conn, profile_id) = fixtures::workspace();
        let work_id = a_work(&conn, &profile_id);

        let lyrics_one = create(&conn, &work_id, draft("lyrics", "first verse")).unwrap();
        let style_one = create(&conn, &work_id, draft("style", "slow, warm")).unwrap();
        let lyrics_two = create(&conn, &work_id, draft("lyrics", "first verse, fixed")).unwrap();

        assert_eq!(lyrics_one.revision, 1);
        assert_eq!(style_one.revision, 1, "style starts its own count");
        assert_eq!(lyrics_two.revision, 2);
    }

    #[test]
    fn a_new_version_becomes_current_by_default() {
        let (conn, profile_id) = fixtures::workspace();
        let work_id = a_work(&conn, &profile_id);

        let version = create(&conn, &work_id, draft("lyrics", "body")).unwrap();

        let work = work::get(&conn, &work_id).unwrap().unwrap();
        assert_eq!(
            work.current_version_id.as_deref(),
            Some(version.id.as_str())
        );
    }

    #[test]
    fn a_version_can_be_added_without_taking_over() {
        let (conn, profile_id) = fixtures::workspace();
        let work_id = a_work(&conn, &profile_id);
        let first = create(&conn, &work_id, draft("lyrics", "keep me")).unwrap();

        let mut experiment = draft("lyrics", "an experiment");
        experiment.make_current = false;
        create(&conn, &work_id, experiment).unwrap();

        let work = work::get(&conn, &work_id).unwrap().unwrap();
        assert_eq!(work.current_version_id.as_deref(), Some(first.id.as_str()));
    }

    #[test]
    fn bodies_are_stored_whole() {
        let (conn, profile_id) = fixtures::workspace();
        let work_id = a_work(&conn, &profile_id);
        let body = "line one\nline two\nline three";

        let version = create(&conn, &work_id, draft("lyrics", body)).unwrap();

        assert_eq!(get(&conn, &version.id).unwrap().unwrap().body, body);
    }

    #[test]
    fn list_marks_the_current_version_and_reports_length() {
        let (conn, profile_id) = fixtures::workspace();
        let work_id = a_work(&conn, &profile_id);
        create(&conn, &work_id, draft("lyrics", "short")).unwrap();
        let second = create(&conn, &work_id, draft("lyrics", "a longer body")).unwrap();

        let versions = list(&conn, &work_id).unwrap();

        assert_eq!(versions.len(), 2);
        assert_eq!(versions[0].revision, 2, "newest first");
        assert!(versions[0].is_current);
        assert!(!versions[1].is_current);
        assert_eq!(versions[0].length, second.body.chars().count() as i64);
    }

    #[test]
    fn latest_returns_the_highest_revision_of_a_role() {
        let (conn, profile_id) = fixtures::workspace();
        let work_id = a_work(&conn, &profile_id);
        create(&conn, &work_id, draft("lyrics", "old")).unwrap();
        create(&conn, &work_id, draft("lyrics", "new")).unwrap();
        create(&conn, &work_id, draft("style", "unrelated")).unwrap();

        let latest = latest(&conn, &work_id, "lyrics").unwrap().unwrap();

        assert_eq!(latest.body, "new");
    }

    #[test]
    fn a_version_from_another_work_is_not_this_works_own() {
        let (conn, profile_id) = fixtures::workspace();
        let first = a_work(&conn, &profile_id);
        let second = a_work(&conn, &profile_id);
        let stranger = create(&conn, &second, draft("lyrics", "theirs")).unwrap();

        let result = check_belongs(&conn, &first, &stranger.id);

        assert!(result.is_err());
    }

    #[test]
    fn deleting_the_current_version_falls_back_to_the_previous_one() {
        let (conn, profile_id) = fixtures::workspace();
        let work_id = a_work(&conn, &profile_id);
        let first = create(&conn, &work_id, draft("lyrics", "first")).unwrap();
        let second = create(&conn, &work_id, draft("lyrics", "second")).unwrap();

        delete(&conn, &second.id).unwrap();

        let work = work::get(&conn, &work_id).unwrap().unwrap();
        assert_eq!(
            work.current_version_id.as_deref(),
            Some(first.id.as_str()),
            "the work must not be left pointing at nothing"
        );
    }

    #[test]
    fn deleting_the_only_version_clears_the_pointer() {
        let (conn, profile_id) = fixtures::workspace();
        let work_id = a_work(&conn, &profile_id);
        let only = create(&conn, &work_id, draft("lyrics", "alone")).unwrap();

        delete(&conn, &only.id).unwrap();

        let work = work::get(&conn, &work_id).unwrap().unwrap();
        assert!(work.current_version_id.is_none());
    }

    #[test]
    fn a_body_changes_in_place_until_something_judges_it() {
        let (conn, profile_id) = fixtures::workspace();
        let work_id = a_work(&conn, &profile_id);
        let version = create(&conn, &work_id, draft("lyrics", "first line")).unwrap();
        let before = work::get(&conn, &work_id).unwrap().unwrap().updated_at;

        let changed = update_body_at(
            &conn,
            &version.id,
            "first line, then a second",
            "2030-01-01T00:00:00.000Z",
        )
        .unwrap();

        assert_eq!(changed.body, "first line, then a second");
        assert_eq!(
            changed.revision, version.revision,
            "an edit is not a new revision"
        );
        assert_eq!(get(&conn, &version.id).unwrap().unwrap().body, changed.body);
        let after = work::get(&conn, &work_id).unwrap().unwrap().updated_at;
        assert_ne!(after, before, "the work did not register the change");
        assert_eq!(after, "2030-01-01T00:00:00.000Z");
    }

    #[test]
    fn a_scored_version_refuses_to_change_and_says_why() {
        let (conn, profile_id) = fixtures::workspace();
        let work_id = a_work(&conn, &profile_id);
        let version = create(&conn, &work_id, draft("lyrics", "judged as is")).unwrap();
        let new_score: crate::score::NewScore =
            serde_json::from_value(serde_json::json!({ "axes": { "hook": 7 } })).unwrap();
        crate::score::create(&conn, &work_id, new_score).unwrap();

        let refused =
            update_body_at(&conn, &version.id, "judged, then changed", &now()).unwrap_err();

        assert_eq!(refused.kind(), "frozen", "{refused}");
        assert_eq!(
            get(&conn, &version.id).unwrap().unwrap().body,
            "judged as is",
            "a refusal must leave the text as the score read it"
        );
    }

    #[test]
    fn a_body_change_is_clocked_on_the_field_it_changed() {
        let (conn, profile_id) = fixtures::workspace();
        let work_id = a_work(&conn, &profile_id);
        let version = create(&conn, &work_id, draft("lyrics", "one")).unwrap();

        update_body_at(&conn, &version.id, "two", &now()).unwrap();

        let fields: Vec<String> = conn
            .prepare("SELECT field FROM field_clock WHERE entity = 'work_version' AND entity_id = ?1 ORDER BY field")
            .unwrap()
            .query_map(params![version.id], |row| row.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(
            fields,
            vec!["body"],
            "the clock names the field that moved, and only it"
        );
    }

    #[test]
    fn a_version_needs_an_existing_work() {
        let (conn, _) = fixtures::workspace();

        let result = create(&conn, "nope", draft("lyrics", "orphan"));

        assert!(result.is_err());
    }

    #[test]
    fn a_version_remembers_the_one_it_was_written_from() {
        let (conn, profile_id) = fixtures::workspace();
        let work_id = a_work(&conn, &profile_id);
        let first = create(&conn, &work_id, draft("lyrics", "one")).unwrap();

        let second = create(
            &conn,
            &work_id,
            NewVersion {
                parent_version_id: Some(first.id.clone()),
                ..draft("lyrics", "one, revised")
            },
        )
        .unwrap();

        assert_eq!(second.parent_version_id.as_deref(), Some(first.id.as_str()));
        let listed = list(&conn, &work_id).unwrap();
        let summary = listed.iter().find(|v| v.id == second.id).unwrap();
        assert_eq!(
            summary.parent_version_id.as_deref(),
            Some(first.id.as_str())
        );
        assert_eq!(
            listed
                .iter()
                .find(|v| v.id == first.id)
                .unwrap()
                .parent_version_id,
            None
        );
    }

    #[test]
    fn a_parent_must_be_a_version_of_the_same_work_and_role() {
        let (conn, profile_id) = fixtures::workspace();
        let work_id = a_work(&conn, &profile_id);
        let other_work = a_work(&conn, &profile_id);
        let style = create(&conn, &work_id, draft("style", "warm")).unwrap();
        let elsewhere = create(&conn, &other_work, draft("lyrics", "far")).unwrap();

        for parent in [style.id.clone(), elsewhere.id.clone(), "nothing".to_owned()] {
            let refused = create(
                &conn,
                &work_id,
                NewVersion {
                    parent_version_id: Some(parent.clone()),
                    ..draft("lyrics", "child")
                },
            )
            .unwrap_err();
            assert_eq!(
                refused.refusal().map(|r| r.code),
                Some("version.parentNotSameRole"),
                "{parent}: {refused}"
            );
        }
    }

    #[test]
    fn a_pruned_parent_leaves_the_child_without_one_rather_than_gone() {
        let (conn, profile_id) = fixtures::workspace();
        let work_id = a_work(&conn, &profile_id);
        let first = create(&conn, &work_id, draft("lyrics", "one")).unwrap();
        let second = create(
            &conn,
            &work_id,
            NewVersion {
                parent_version_id: Some(first.id.clone()),
                ..draft("lyrics", "two")
            },
        )
        .unwrap();

        delete(&conn, &first.id).unwrap();

        let child = get(&conn, &second.id)
            .unwrap()
            .expect("the child is still there");
        assert_eq!(child.parent_version_id, None);
    }

    fn mains(conn: &Connection, work_id: &str) -> Vec<String> {
        list(conn, work_id)
            .unwrap()
            .into_iter()
            .filter(|summary| summary.is_main)
            .map(|summary| summary.id)
            .collect()
    }

    /// The point of the mark: the style prompt a song is sung with stands for
    /// the role, and a newer one written to try something does not replace
    /// it until it is chosen.
    #[test]
    fn a_main_style_prompt_stands_for_its_role_over_a_newer_one() {
        let (conn, profile_id) = fixtures::workspace();
        let work_id = a_work(&conn, &profile_id);
        let sung = create(&conn, &work_id, draft("style", "the one we sing")).unwrap();
        create(&conn, &work_id, draft("style", "a second try")).unwrap();
        assert_eq!(
            for_role(&conn, &work_id, "style").unwrap().unwrap().body,
            "a second try",
            "with nothing marked the newest stands, as it always did"
        );

        let before = set_main_at(&conn, &work_id, &sung.id, &now()).unwrap();
        create(&conn, &work_id, draft("style", "a third try")).unwrap();

        assert_eq!(before, None);
        assert_eq!(
            for_role(&conn, &work_id, "style").unwrap().unwrap().id,
            sung.id
        );
        assert_eq!(mains(&conn, &work_id), vec![sung.id]);
    }

    #[test]
    fn marking_another_main_takes_the_mark_off_the_first() {
        let (conn, profile_id) = fixtures::workspace();
        let work_id = a_work(&conn, &profile_id);
        let first = create(&conn, &work_id, draft("style", "one")).unwrap();
        let second = create(&conn, &work_id, draft("style", "two")).unwrap();
        set_main_at(&conn, &work_id, &first.id, &now()).unwrap();

        let before = set_main_at(&conn, &work_id, &second.id, &now()).unwrap();

        assert_eq!(before, Some(first.id));
        assert_eq!(mains(&conn, &work_id), vec![second.id]);
    }

    #[test]
    fn two_main_versions_of_one_role_is_not_a_state_the_schema_holds() {
        let (conn, profile_id) = fixtures::workspace();
        let work_id = a_work(&conn, &profile_id);
        create(&conn, &work_id, draft("style", "one")).unwrap();
        create(&conn, &work_id, draft("style", "two")).unwrap();

        let both = conn.execute(
            "UPDATE work_version SET is_main = 1 WHERE work_id = ?1 AND role = 'style'",
            params![work_id],
        );

        assert!(both.is_err(), "the index holds one main per role");
    }

    #[test]
    fn a_draft_is_made_current_not_main() {
        let (conn, profile_id) = fixtures::workspace();
        let work_id = a_work(&conn, &profile_id);
        let lyric = create(&conn, &work_id, draft("lyrics", "verse")).unwrap();

        let refused = set_main_at(&conn, &work_id, &lyric.id, &now()).unwrap_err();

        assert_eq!(
            refused.refusal().map(|r| r.code),
            Some("version.draftIsMadeCurrent")
        );
        assert!(mains(&conn, &work_id).is_empty());
    }

    #[test]
    fn a_draft_role_is_read_as_its_current_version_not_its_newest() {
        let (conn, profile_id) = fixtures::workspace();
        let work_id = a_work(&conn, &profile_id);
        let kept = create(&conn, &work_id, draft("lyrics", "the text")).unwrap();
        create(
            &conn,
            &work_id,
            NewVersion {
                make_current: false,
                ..draft("lyrics", "an experiment")
            },
        )
        .unwrap();

        assert_eq!(
            for_role(&conn, &work_id, "lyrics").unwrap().unwrap().id,
            kept.id
        );
    }
}
