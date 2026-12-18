//! Gestures on the takes a plugin offered (v0.231, ADR 0130): putting them
//! on the work or trial a run made them for, keeping one, letting one go.
//!
//! Offering and keeping are not undone. A take offered cost what it cost at
//! the service, and one kept brought its files here - a download that took
//! the service's allowance; Ctrl+Z after either would take back kilna's
//! record of something it cannot take back. Letting a take go is undone: the
//! row comes back as it was.

use std::path::Path;

use rusqlite::Connection;
use serde::Serialize;
use serde_json::{Map, Value};

use super::gesture;
use crate::error::{Error, Result};
use crate::journal::Record;
use crate::plugin::manifest::Target;
use crate::take::{self, NewTake, Offered, Take};

/// A plugin's name as a line of the history says it: its executable without
/// the prefix every plugin's name carries.
fn said(plugin: &str) -> String {
    plugin
        .strip_prefix("kilna-plugin-")
        .unwrap_or(plugin)
        .to_owned()
}

/// Put what a run offered on the work or trial it ran on, as one
/// operation with one line in the history. Nothing offered writes nothing.
pub fn offer(conn: &Connection, news: Vec<NewTake>) -> Result<Vec<Take>> {
    let Some(first) = news.first().cloned() else {
        return Ok(Vec::new());
    };
    gesture(conn, "take.offer", |act| {
        act.stamped();
        let offered: Vec<Offered> = news
            .into_iter()
            .zip(0_i64..)
            .map(|(take, position)| Offered {
                id: act.fresh().id().to_owned(),
                take: NewTake { position, ..take },
            })
            .collect();
        act.json("takes", &offered)?;
        let made = take::put_offered(act, act.profile_id(), &offered, act.at())?;
        let title = act.title_of(&first.work_id);
        act.param("title", title.clone());
        let record = if first.trial_id.is_some() {
            Record::new("take.offeredOnTrial")
        } else {
            Record::new("take.offered")
        };
        act.journal(
            record
                .param("plugin", said(&first.plugin))
                .param("count", made.len())
                .param("title", title)
                .about("work", first.work_id.clone()),
        );
        Ok(made)
    })
}

/// What keeping a take did.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[ts(rename = "KeptTake")]
pub struct Kept {
    pub take: Take,
    /// Its files where they now lie: in the work's folder, named after it,
    /// or the trial's.
    pub files: Vec<String>,
    /// The one of them that is now the work's finished file, when one is.
    pub finished: Option<String>,
}

/// Keep a take with its files, those it came with or those just fetched for
/// it: on a work, its fields merged - with what the fetch said over them -
/// and its first file in the work's folder the finished one, as a run's
/// answer is kept; on a trial, its files the trial's takes. One unit: the
/// take is kept with all of that, or none of it is.
pub fn keep(
    conn: &Connection,
    media: &Path,
    id: &str,
    files: Vec<String>,
    fetched: &Map<String, Value>,
) -> Result<Kept> {
    crate::db::unit::atomically(conn, |conn| {
        let found = take::get(conn, id)?.ok_or_else(|| Error::not_found("take", id))?;
        if found.kept_at.is_some() {
            return Err(Error::refused("take.keptAlready").param("label", found.label));
        }
        let (files, finished) = match found.trial_id.as_deref() {
            Some(trial_id) => {
                let mut attached = Vec::new();
                for file in &files {
                    let asset = super::asset::attach(
                        conn,
                        media,
                        file,
                        crate::asset::NewAsset {
                            trial_id: Some(trial_id.to_owned()),
                            label: Some(found.label.clone()),
                            ..crate::asset::NewAsset::default()
                        },
                    )?;
                    attached.push(asset.path);
                }
                (attached, None)
            }
            None => {
                let mut meta = found.meta.clone();
                meta.extend(fetched.clone());
                super::plugin::keep(conn, Target::Work, &found.work_id, &meta)?;
                let files = super::plugin::own_names(conn, &found.work_id, files)?;
                let finished = super::plugin::keep_files(conn, &found.work_id, &files)?;
                (files, finished)
            }
        };
        let take = gesture(conn, "take.keep", |act| {
            act.param("id", id);
            act.stamped();
            let kept = take::mark_kept(act, id, act.at())?;
            let title = act.title_of(&kept.work_id);
            act.param("title", title.clone());
            act.journal(
                Record::new("take.kept")
                    .param("label", kept.label.clone())
                    .param("plugin", said(&kept.plugin))
                    .param("title", title)
                    .about("work", kept.work_id.clone()),
            );
            Ok(kept)
        })?;
        Ok(Kept {
            take,
            files,
            finished,
        })
    })
}

/// Let a take go. The log keeps the row for the undo.
pub fn dismiss(conn: &Connection, id: &str) -> Result<()> {
    gesture(conn, "take.dismiss", |act| {
        let before = take::get(act, id)?.ok_or_else(|| Error::not_found("take", id))?;
        let title = act.title_of(&before.work_id);
        act.param("id", id);
        act.param("title", title.clone());
        act.json("before", &before)?;
        take::delete(act, id)?;
        act.journal(
            Record::new("take.dismissed")
                .param("label", before.label.clone())
                .param("title", title)
                .about("work", before.work_id.clone()),
        );
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::plugin::{PluginCandidate, PluginQuota};

    fn candidate(label: &str) -> PluginCandidate {
        PluginCandidate {
            label: label.into(),
            seconds: Some(214.0),
            url: Some(format!("https://suno.com/song/{label}")),
            fetch: Some(serde_json::json!({ "clip": label })),
            cost: Some(PluginQuota {
                used: 1.0,
                left: None,
                limit: None,
                unit: "downloads".into(),
            }),
            meta: serde_json::json!({ "suno_clip": label })
                .as_object()
                .cloned()
                .unwrap(),
            ..PluginCandidate::default()
        }
    }

    fn offered(work_id: &str, trial_id: Option<&str>, labels: &[&str]) -> Vec<NewTake> {
        labels
            .iter()
            .map(|label| {
                NewTake::offered(
                    work_id,
                    trial_id,
                    "kilna-plugin-suno",
                    "generate",
                    candidate(label),
                )
            })
            .collect()
    }

    /// Two takes of one run are one operation and one line, and wait on the
    /// work; Ctrl+Z is not offered to take back what the service spent.
    #[test]
    fn a_runs_takes_wait_as_one_offer() {
        let (conn, profile_id) = fixtures::workspace();
        let work = fixtures::song(&conn, &profile_id, "Harbour lights");
        let before = crate::operation::count(&conn).unwrap();
        let made = offer(&conn, offered(&work.id, None, &["a", "b"])).unwrap();
        assert_eq!(made.len(), 2);
        assert_eq!(crate::operation::count(&conn).unwrap(), before + 1);
        assert_eq!(take::for_work(&conn, &work.id).unwrap(), made);
        assert!(crate::undo::last(&conn).unwrap().is_none());
        let lines = crate::journal::list(&conn, &profile_id).unwrap();
        assert_eq!(lines[0].action, "take.offered");
        assert_eq!(lines[0].params["count"], 2);
        assert_eq!(lines[0].params["plugin"], "suno");

        assert!(offer(&conn, Vec::new()).unwrap().is_empty());
        assert_eq!(crate::operation::count(&conn).unwrap(), before + 1);
    }

    /// A take kept on a work merges its fields and is kept once; one let go
    /// comes back with Ctrl+Z.
    #[test]
    fn a_take_is_kept_or_let_go_and_brought_back() {
        let (conn, profile_id, media) = fixtures::workspace_with_media();
        let work = fixtures::song(&conn, &profile_id, "Harbour lights");
        let made = offer(&conn, offered(&work.id, None, &["a", "b"])).unwrap();

        let kept = keep(&conn, media.path(), &made[0].id, Vec::new(), &Map::new()).unwrap();
        assert!(kept.take.kept_at.is_some());
        let work_now = crate::work::get(&conn, &work.id).unwrap().unwrap();
        assert_eq!(work_now.meta["suno_clip"], "a");
        let twice = keep(&conn, media.path(), &made[0].id, Vec::new(), &Map::new()).unwrap_err();
        assert_eq!(
            twice.refusal().map(|refusal| refusal.code),
            Some("take.keptAlready")
        );

        dismiss(&conn, &made[1].id).unwrap();
        assert!(take::get(&conn, &made[1].id).unwrap().is_none());
        let offer_back = crate::undo::last(&conn).unwrap().unwrap();
        assert_eq!(offer_back.action, "undo.take.dismiss");
        crate::undo::undo(&conn, &offer_back.operation_id).unwrap();
        assert_eq!(
            take::get(&conn, &made[1].id).unwrap(),
            Some(made[1].clone())
        );
    }

    /// A trial's take kept brings its file in as the trial's take.
    #[test]
    fn a_trials_take_kept_is_a_take_of_the_trial() {
        let (conn, profile_id, media) = fixtures::workspace_with_media();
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
        let made = offer(&conn, offered(&experiment.id, Some(&trial.id), &["a"])).unwrap();
        let lines = crate::journal::list(&conn, &profile_id).unwrap();
        assert_eq!(lines[0].action, "take.offeredOnTrial");

        let file = fixtures::file(media.path(), "take.mp3");
        let kept = keep(
            &conn,
            media.path(),
            &made[0].id,
            vec![file.to_string_lossy().into_owned()],
            &Map::new(),
        )
        .unwrap();
        assert_eq!(kept.files.len(), 1);
        let takes = crate::asset::for_trial(&conn, &trial.id).unwrap();
        assert_eq!(takes.len(), 1);
        assert_eq!(takes[0].label.as_deref(), Some("a"));
    }
}
