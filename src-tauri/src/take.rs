//! A take a plugin offered to choose from (v0.231, ADR 0130).
//!
//! A generator answers a run with several takes - Suno makes two songs a
//! call - and the person keeps one. Until v0.231 the takes lived only in the
//! dialog that showed them, and closing it lost them; a take that cost money
//! at its service is a row instead, on the work it was made for or on a trial
//! of an experiment's board, waiting until it is kept or let go.
//!
//! A take may already be here - its `files` made on this machine - or only
//! at the service, with `fetch` saying what the plugin wants back to bring it
//! here and `cost` what that spends. Either way it may carry the `url` where
//! it is heard at the service: the link a trial is judged by.

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::{Error, Result};
use crate::minted::Minted;
use crate::plugin::PluginQuota;

/// One take, as the window and the log see it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
pub struct Take {
    pub id: String,
    pub profile_id: String,
    /// The work it was made for; an experiment's, for a trial's take.
    pub work_id: String,
    /// The trial it was made for, when it was made for one.
    pub trial_id: Option<String>,
    /// The plugin that made it, by its executable: `kilna-plugin-suno`.
    pub plugin: String,
    /// The command that made it, which keeping it runs again.
    pub command: String,
    /// Its place among the takes of its run.
    pub position: i64,
    pub label: String,
    /// Where it is heard at the service.
    pub url: Option<String>,
    /// How long it plays.
    pub seconds: Option<f64>,
    /// How it strays from what was asked, in the plugin's words.
    pub note: Option<String>,
    /// The files already made, whole paths.
    pub files: Vec<String>,
    /// The fields keeping it merges into the work's.
    #[ts(type = "Record<string, unknown>")]
    pub meta: Map<String, Value>,
    /// What the plugin wants back to bring its files here, for a take that
    /// is only at the service.
    #[ts(type = "unknown")]
    pub fetch: Option<Value>,
    /// What bringing it here spends, as the plugin said it.
    pub cost: Option<PluginQuota>,
    pub created_at: String,
    /// When it was kept; none while it waits.
    pub kept_at: Option<String>,
}

impl Take {
    /// Whether keeping it brings its files from the service first.
    pub fn needs_fetching(&self) -> bool {
        self.fetch.is_some()
    }
}

/// A take to put on a work or a trial - what the log carries.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewTake {
    pub work_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trial_id: Option<String>,
    pub plugin: String,
    pub command: String,
    #[serde(default)]
    pub position: i64,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seconds: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub meta: Map<String, Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fetch: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost: Option<PluginQuota>,
}

impl NewTake {
    /// A take as a plugin offered it, for the work or trial it was run on.
    pub fn offered(
        work_id: &str,
        trial_id: Option<&str>,
        plugin: &str,
        command: &str,
        candidate: crate::plugin::PluginCandidate,
    ) -> Self {
        Self {
            work_id: work_id.to_owned(),
            trial_id: trial_id.map(str::to_owned),
            plugin: plugin.to_owned(),
            command: command.to_owned(),
            position: 0,
            label: candidate.label,
            url: candidate.url.filter(|url| !url.trim().is_empty()),
            seconds: candidate.seconds.filter(|seconds| seconds.is_finite()),
            note: candidate.note.filter(|note| !note.trim().is_empty()),
            files: candidate.files,
            meta: candidate.meta,
            fetch: candidate.fetch.filter(|fetch| !fetch.is_null()),
            cost: candidate.cost,
        }
    }
}

/// A take as the log carries it: what was offered, and the id it got.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Offered {
    pub id: String,
    #[serde(flatten)]
    pub take: NewTake,
}

/// Write the takes an offer carries, under their ids and its moment: what the
/// offer does, and what a replay of it does.
pub fn put_offered(
    conn: &Connection,
    profile_id: &str,
    offered: &[Offered],
    at: &str,
) -> Result<Vec<Take>> {
    offered
        .iter()
        .map(|one| {
            create_minted(
                conn,
                profile_id,
                one.take.clone(),
                Minted::of(one.id.clone(), at.to_owned()),
            )
        })
        .collect()
}

const SELECT: &str = "SELECT id, profile_id, work_id, trial_id, plugin, command, position, \
     label, url, seconds, note, files, meta, fetch, cost, created_at, kept_at FROM take";

fn json<T: serde::de::DeserializeOwned>(raw: &str, column: usize) -> rusqlite::Result<T> {
    serde_json::from_str(raw).map_err(|cause| {
        rusqlite::Error::FromSqlConversionFailure(column, rusqlite::types::Type::Text, cause.into())
    })
}

fn read(row: &rusqlite::Row<'_>) -> rusqlite::Result<Take> {
    let files: String = row.get(11)?;
    let meta: String = row.get(12)?;
    let fetch: Option<String> = row.get(13)?;
    let cost: Option<String> = row.get(14)?;
    Ok(Take {
        id: row.get(0)?,
        profile_id: row.get(1)?,
        work_id: row.get(2)?,
        trial_id: row.get(3)?,
        plugin: row.get(4)?,
        command: row.get(5)?,
        position: row.get(6)?,
        label: row.get(7)?,
        url: row.get(8)?,
        seconds: row.get(9)?,
        note: row.get(10)?,
        files: json(&files, 11)?,
        meta: json(&meta, 12)?,
        fetch: fetch.as_deref().map(|raw| json(raw, 13)).transpose()?,
        cost: cost.as_deref().map(|raw| json(raw, 14)).transpose()?,
        created_at: row.get(15)?,
        kept_at: row.get(16)?,
    })
}

fn unknown(id: &str) -> Error {
    Error::not_found("take", id)
}

/// Put a take on its work or trial, under the id and moment minted for it.
pub fn create_minted(
    conn: &Connection,
    profile_id: &str,
    new: NewTake,
    minted: Minted,
) -> Result<Take> {
    if let Some(trial_id) = new.trial_id.as_deref() {
        let trial = crate::lab::trial::get(conn, trial_id)?
            .ok_or_else(|| Error::not_found("trial", trial_id))?;
        if trial.work_id != new.work_id {
            return Err(Error::Internal(format!(
                "the trial {trial_id} is not on the board of {}",
                new.work_id
            )));
        }
    }
    if new.label.trim().is_empty() {
        return Err(Error::refused("take.noLabel"));
    }
    conn.execute(
        "INSERT INTO take (id, profile_id, work_id, trial_id, plugin, command, position, label, \
         url, seconds, note, files, meta, fetch, cost, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
        params![
            minted.id(),
            profile_id,
            new.work_id,
            new.trial_id,
            new.plugin,
            new.command,
            new.position,
            new.label.trim(),
            new.url,
            new.seconds,
            new.note,
            serde_json::to_string(&new.files)?,
            serde_json::to_string(&new.meta)?,
            new.fetch.as_ref().map(serde_json::to_string).transpose()?,
            new.cost.as_ref().map(serde_json::to_string).transpose()?,
            minted.at(),
        ],
    )?;
    get(conn, minted.id())?.ok_or_else(|| Error::Internal("the take vanished after insert".into()))
}

/// Put back a take let go, as it was: the same id, moment and fields.
pub fn put_back(conn: &Connection, take: &Take) -> Result<()> {
    conn.execute(
        "INSERT INTO take (id, profile_id, work_id, trial_id, plugin, command, position, label, \
         url, seconds, note, files, meta, fetch, cost, created_at, kept_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
        params![
            take.id,
            take.profile_id,
            take.work_id,
            take.trial_id,
            take.plugin,
            take.command,
            take.position,
            take.label,
            take.url,
            take.seconds,
            take.note,
            serde_json::to_string(&take.files)?,
            serde_json::to_string(&take.meta)?,
            take.fetch.as_ref().map(serde_json::to_string).transpose()?,
            take.cost.as_ref().map(serde_json::to_string).transpose()?,
            take.created_at,
            take.kept_at,
        ],
    )?;
    Ok(())
}

/// Say a take is kept, at `at`. Its files are the work's or the trial's by
/// then; the row stays, so a trial still shows where it was heard.
pub fn mark_kept(conn: &Connection, id: &str, at: &str) -> Result<Take> {
    if conn.execute(
        "UPDATE take SET kept_at = ?2 WHERE id = ?1 AND kept_at IS NULL",
        params![id, at],
    )? == 0
    {
        let found = get(conn, id)?.ok_or_else(|| unknown(id))?;
        return Err(Error::refused("take.keptAlready").param("label", found.label));
    }
    get(conn, id)?.ok_or_else(|| unknown(id))
}

/// A take kept waits again (v1.9.2): with its files where keeping it left
/// them and what fetching them said, so that keeping it again asks the
/// service for nothing.
pub fn wait_again(
    conn: &Connection,
    id: &str,
    files: &[String],
    fetched: &Map<String, Value>,
) -> Result<()> {
    let found = get(conn, id)?.ok_or_else(|| unknown(id))?;
    conn.execute("UPDATE take SET kept_at = NULL WHERE id = ?1", params![id])?;
    if !files.is_empty() {
        let mut meta = found.meta;
        meta.extend(fetched.clone());
        conn.execute(
            "UPDATE take SET files = ?2, meta = ?3, fetch = NULL, cost = NULL WHERE id = ?1",
            params![
                id,
                serde_json::to_string(files)?,
                serde_json::to_string(&meta)?
            ],
        )?;
    }
    Ok(())
}

pub fn delete(conn: &Connection, id: &str) -> Result<()> {
    if conn.execute("DELETE FROM take WHERE id = ?1", params![id])? == 0 {
        return Err(unknown(id));
    }
    Ok(())
}

pub fn get(conn: &Connection, id: &str) -> Result<Option<Take>> {
    Ok(conn
        .query_row(&format!("{SELECT} WHERE id = ?1"), params![id], read)
        .optional()?)
}

/// The takes offered on a work itself - not on the trials of its board -
/// oldest first, the kept with the waiting.
pub fn for_work(conn: &Connection, work_id: &str) -> Result<Vec<Take>> {
    let mut stmt = conn.prepare(&format!(
        "{SELECT} WHERE work_id = ?1 AND trial_id IS NULL ORDER BY created_at, position, rowid"
    ))?;
    let rows = stmt.query_map(params![work_id], read)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The takes offered on a trial, oldest first.
pub fn for_trial(conn: &Connection, trial_id: &str) -> Result<Vec<Take>> {
    let mut stmt = conn.prepare(&format!(
        "{SELECT} WHERE trial_id = ?1 ORDER BY created_at, position, rowid"
    ))?;
    let rows = stmt.query_map(params![trial_id], read)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;

    fn offered(work_id: &str) -> NewTake {
        NewTake {
            work_id: work_id.to_owned(),
            plugin: "kilna-plugin-suno".into(),
            command: "generate".into(),
            label: "Take 1".into(),
            url: Some("https://suno.com/song/abc".into()),
            seconds: Some(212.4),
            fetch: Some(serde_json::json!({ "clip": "abc" })),
            cost: Some(PluginQuota {
                used: 1.0,
                left: None,
                limit: None,
                unit: "downloads".into(),
            }),
            ..NewTake::default()
        }
    }

    /// A take is kept whole: what the plugin said of it reads back as it was
    /// said, and it waits until it is kept, once.
    #[test]
    fn a_take_waits_and_is_kept_once() {
        let (conn, profile_id) = fixtures::workspace();
        let work = fixtures::song(&conn, &profile_id, "Harbour lights");
        let made = create_minted(&conn, &profile_id, offered(&work.id), Minted::fresh()).unwrap();
        assert_eq!(made.url.as_deref(), Some("https://suno.com/song/abc"));
        assert_eq!(made.fetch, Some(serde_json::json!({ "clip": "abc" })));
        assert_eq!(
            made.cost.as_ref().map(|cost| cost.unit.as_str()),
            Some("downloads")
        );
        assert!(made.needs_fetching());
        assert_eq!(made.kept_at, None);
        assert_eq!(for_work(&conn, &work.id).unwrap(), vec![made.clone()]);

        let kept = mark_kept(&conn, &made.id, "2026-12-18T10:00:00.000Z").unwrap();
        assert_eq!(kept.kept_at.as_deref(), Some("2026-12-18T10:00:00.000Z"));
        let again = mark_kept(&conn, &made.id, "2026-12-18T11:00:00.000Z").unwrap_err();
        assert_eq!(
            again.refusal().map(|refusal| refusal.code),
            Some("take.keptAlready")
        );
    }

    /// A trial's takes are the trial's: the work's list leaves them out, and
    /// a trial of another board is refused.
    #[test]
    fn a_trials_takes_are_its_own() {
        let (conn, profile_id) = fixtures::workspace();
        let experiment = fixtures::work(&conn, &profile_id, "experiment", "Style sweep");
        let trial = crate::actions::trial::create(
            &conn,
            crate::lab::trial::NewTrial {
                work_id: experiment.id.clone(),
                body: Some("dark synthwave".into()),
                ..crate::lab::trial::NewTrial::default()
            },
        )
        .unwrap();
        let other = fixtures::song(&conn, &profile_id, "Tide");

        let mut new = offered(&experiment.id);
        new.trial_id = Some(trial.id.clone());
        let made = create_minted(&conn, &profile_id, new.clone(), Minted::fresh()).unwrap();
        assert_eq!(for_trial(&conn, &trial.id).unwrap(), vec![made]);
        assert!(for_work(&conn, &experiment.id).unwrap().is_empty());

        new.work_id = other.id;
        assert!(create_minted(&conn, &profile_id, new, Minted::fresh()).is_err());
    }

    /// A take let go comes back as it was.
    #[test]
    fn a_take_let_go_is_put_back_whole() {
        let (conn, profile_id) = fixtures::workspace();
        let work = fixtures::song(&conn, &profile_id, "Harbour lights");
        let made = create_minted(&conn, &profile_id, offered(&work.id), Minted::fresh()).unwrap();
        delete(&conn, &made.id).unwrap();
        assert!(get(&conn, &made.id).unwrap().is_none());
        put_back(&conn, &made).unwrap();
        assert_eq!(get(&conn, &made.id).unwrap(), Some(made));
    }
}
