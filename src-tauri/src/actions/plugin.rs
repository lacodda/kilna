//! What a plugin is given, and the gesture that keeps what it returns.
//!
//! Running a plugin is three steps with the workspace let go in the middle:
//! read the subject, run the executable - which may take as long as it likes -
//! and merge what it returned. The command holds the lock for the first and
//! the last and not for the wait; the two halves live here.

use std::path::Path;

use rusqlite::Connection;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::error::{Error, Result};
use crate::folder::{FileState, WorkFolder};
use crate::journal::{self, Record};
use crate::plugin::{self, ProposedMarks, manifest::Target};
use crate::profile::config::ProfileConfig;
use crate::release::{self, ReleasePatch};
use crate::work::{self, Work, WorkPatch, version};

/// The newest text of each role a work is written in, by the role's key.
fn newest_bodies(conn: &Connection, work_id: &str) -> Result<Map<String, Value>> {
    let mut bodies = Map::new();
    for summary in version::list(conn, work_id)? {
        if bodies.contains_key(&summary.role) {
            continue;
        }
        if let Some(full) = version::get(conn, &summary.id)? {
            bodies.insert(summary.role.clone(), Value::String(full.body));
        }
    }
    Ok(bodies)
}

/// What an exporting command is handed (v1.40, ADR 0217): the works of the
/// open space, each as the window holds it with its newest texts and its
/// release, and `place` - where the person said to write.
pub fn works_subject(conn: &Connection, place: Option<&str>) -> Result<Value> {
    let profile_id = super::active_profile_id(conn)?;
    let mut works = Vec::new();
    for found in work::list(conn, &profile_id, &work::WorkFilter::default())? {
        let mut value = serde_json::to_value(&found)?;
        if let Some(object) = value.as_object_mut() {
            object.insert(
                "bodies".into(),
                Value::Object(newest_bodies(conn, &found.id)?),
            );
            object.insert(
                "release".into(),
                serde_json::to_value(release::of_work(conn, &found.id)?)?,
            );
        }
        works.push(value);
    }
    Ok(json!({ "place": place, "works": works }))
}

/// The row a plugin is run against, as it is sent.
///
/// A plugin acting on a work almost always wants its text, so a work travels
/// with the newest body of each role: sending only the row would make every
/// plugin ask for the body back. Since v0.101 it also travels with everything
/// a cutter needs, so no plugin has to ask for anything back (ADR 0070):
///
/// - `folder` - the work's folder on disk, when the template names one;
/// - `file` - its finished file, and how it was found;
/// - `shots` - the stretches it is spliced from, each beside the donor's
///   finished file;
/// - `donors` - what it was made from, each with its folder and file;
/// - `chain` - the titles up the chain "made from", nearest first, and
///   `origin` - what it is all made from (the song, for a short);
/// - `cover` - the picture it goes out under, when it has one;
/// - `short` - for a command on the Cuts tab of a work cut from another, what
///   it looks like and what its words are (v0.168);
/// - `axes` - for a command on the Score tab, the axes to judge along, as the
///   work's kind names them (v0.108);
/// - `release` - for a command that checks the work before it goes out, what
///   it goes out under (v1.40).
///
/// A command on a trial (v0.231) is handed the experiment as a work's command
/// is handed it, and beside it the `trial` - its text, what it moves, who to
/// listen to - and the `source` it reworks, when it reworks a version of
/// another work: that work's title, kind, fields and bodies, and the version.
pub fn subject(conn: &Connection, target: Target, id: &str) -> Result<Value> {
    match target {
        Target::Release => Ok(serde_json::to_value(
            release::get(conn, id)?.ok_or_else(|| Error::not_found("release", id))?,
        )?),
        Target::Trial => trial_subject(conn, id),
        // Of the space, not of a row: run by commands of their own.
        Target::Import | Target::Export => Err(Error::refused("plugin.notOnARow")),
        Target::Work | Target::Cuts | Target::Score | Target::Cover | Target::Check => {
            let found = work::get(conn, id)?.ok_or_else(|| Error::not_found("work", id))?;
            let config = crate::profile::config_for(conn, &found.profile_id)?;
            let mut value = serde_json::to_value(&found)?;
            let bodies = newest_bodies(conn, id)?;

            let place = crate::folder::locate(conn, &config, &found)?;
            let mut donors = Vec::new();
            for link in crate::link::sources(conn, id)? {
                if link.role == crate::link::LAB {
                    continue;
                }
                let Some(donor) = work::get(conn, &link.source_id)? else {
                    continue;
                };
                let at = crate::folder::locate(conn, &config, &donor)?;
                donors.push(json!({
                    "id": donor.id,
                    "title": donor.title,
                    "kind": donor.kind,
                    "folder": folder_of(&at),
                    "file": at.file,
                }));
            }
            let mut chain = Vec::new();
            for ancestor in crate::link::ancestors(conn, id)? {
                if let Some(up) = work::get(conn, &ancestor)? {
                    chain.push(named(&up));
                }
            }
            let origin = crate::publication::origin(conn, &config, id)?;

            if let Some(object) = value.as_object_mut() {
                object.insert("bodies".into(), Value::Object(bodies));
                object.insert("folder".into(), folder_of(&place));
                object.insert("file".into(), serde_json::to_value(&place.file)?);
                object.insert(
                    "shots".into(),
                    serde_json::to_value(crate::cut::shot_list(conn, &config, id)?)?,
                );
                object.insert("donors".into(), Value::Array(donors));
                object.insert("chain".into(), Value::Array(chain));
                object.insert("origin".into(), origin.as_ref().map_or(Value::Null, named));
                object.insert(
                    "cover".into(),
                    crate::asset::cover_of(conn, id)?
                        .map_or(Value::Null, |asset| Value::String(asset.path)),
                );
                // What lies in its folder attached to nothing (v0.180), then
                // the files attached to the work, oldest first (v0.148): a
                // track kept on its Files tab rather than in a folder is
                // still the track a renderer needs. The last of a kind is
                // the one meant, so an attached one is taken over one that
                // only lies there.
                let lying = crate::folder::lying_in(conn, &config, &found)?
                    .into_iter()
                    .map(|file| {
                        let name = file.relative.rsplit('/').next().map(str::to_owned);
                        json!({ "kind": "folder", "path": file.path, "name": name })
                    });
                let attached = crate::asset::for_work(conn, id)?.into_iter().map(|asset| {
                    json!({
                        "kind": asset.kind,
                        "path": asset.path,
                        "name": asset.original_name.or(asset.label),
                    })
                });
                object.insert(
                    "files".into(),
                    Value::Array(lying.chain(attached).collect()),
                );
                // What a short looks like and what its words are (v0.168): the
                // look it wears, the layers the window drew for it, and the
                // song's lines with their times.
                if target == Target::Cuts && config.vocabulary(&found.kind).excerpt {
                    object.insert(
                        "short".into(),
                        crate::short::brief(conn, id, &crate::short::layers_dir(id))?,
                    );
                }
                if target == Target::Score {
                    object.insert(
                        "axes".into(),
                        serde_json::to_value(&config.vocabulary(&found.kind).axes)?,
                    );
                }
                // What it goes out under, for a command that checks it before
                // it does (v1.40).
                if target == Target::Check {
                    object.insert(
                        "release".into(),
                        serde_json::to_value(release::of_work(conn, id)?)?,
                    );
                }
                // What a picture generator draws from (v0.158): the cover's
                // prompt as the Cover tab writes it, for its shape.
                if target == Target::Cover {
                    let view = crate::cover::read::view(conn, id, None)?;
                    object.insert(
                        "picture".into(),
                        json!({
                            "prompt": view.prompts.picture,
                            "negative": view.prompts.negative,
                            "typography": view.prompts.typography,
                            "aspect_ratio": view.format,
                        }),
                    );
                }
            }
            Ok(value)
        }
    }
}

/// A trial as a command on it is handed: the experiment, the trial, and what
/// it reworks.
fn trial_subject(conn: &Connection, id: &str) -> Result<Value> {
    let trial = crate::lab::trial::get(conn, id)?.ok_or_else(|| Error::not_found("trial", id))?;
    let mut value = subject(conn, Target::Work, &trial.work_id)?;
    let source = match trial.source_version_id.as_deref() {
        Some(version_id) => match version::get(conn, version_id)? {
            Some(reworked) => {
                let whole = subject(conn, Target::Work, &reworked.work_id)?;
                Some(json!({
                    "id": whole["id"],
                    "title": whole["title"],
                    "kind": whole["kind"],
                    "meta": whole["meta"],
                    "bodies": whole["bodies"],
                    "version": {
                        "id": reworked.id,
                        "role": reworked.role,
                        "revision": reworked.revision,
                        "body": reworked.body,
                    },
                }))
            }
            None => None,
        },
        None => None,
    };
    if let Some(object) = value.as_object_mut() {
        object.insert(
            "trial".into(),
            json!({
                "id": trial.id,
                "series": trial.series,
                "angle": trial.angle,
                "body": trial.body,
                "reference": trial.reference,
                "outcome": trial.outcome,
                "verdict": trial.verdict,
            }),
        );
        object.insert("source".into(), source.unwrap_or(Value::Null));
    }
    Ok(value)
}

/// Files from disk a command is run on instead of a row (v0.176, FR-15):
/// what the Tools screen hands the simple-video renderer - a picture and a
/// track that belong to no work, the timeline set for them, and where the
/// video goes.
#[derive(Debug, Clone, Default, Deserialize, ts_rs::TS)]
pub struct FileSubject {
    /// The picture, whole: a still or a loop.
    #[serde(default)]
    pub picture: Option<String>,
    /// The sound, whole.
    #[serde(default)]
    pub track: Option<String>,
    /// What the plugin reads as the subject's fields: the timeline the
    /// screen set, under `simple_video`. Kept nowhere.
    #[serde(default)]
    #[ts(type = "Record<string, unknown>")]
    pub meta: Map<String, Value>,
    /// Where what the command makes goes; none for one that makes nothing,
    /// a measure.
    #[serde(default)]
    pub into: Option<Destination>,
}

/// Where a run on files puts what it makes.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, ts_rs::TS)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Destination {
    /// Into a work: its folder, as a render on the work itself would, and
    /// its finished file once made.
    Work { id: String },
    /// A file the person chose, whole.
    File { path: String },
}

/// The subject a run on files is handed: the shape a work travels in, so a
/// plugin reads it as it reads any work - `cover` the picture, `file` the
/// track, `meta` the timeline - with nothing borrowed from a work but where
/// the video goes. Into a work, its id, title, kind and folder; into a file,
/// the file as `save_as`, and its folder and name as `folder` and `title`
/// for a plugin that knows no `save_as`.
pub fn files_subject(conn: &Connection, files: &FileSubject) -> Result<Value> {
    let stem = |path: &str| {
        Path::new(path)
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
    };
    let mut subject = json!({
        "title": files.track.as_deref().and_then(stem).unwrap_or_default(),
        "folder": Value::Null,
        "cover": files.picture,
        "file": files.track.as_ref().map(|path| json!({ "path": path })),
        "files": [],
        "donors": [],
        "meta": files.meta,
    });
    let Some(object) = subject.as_object_mut() else {
        return Ok(subject);
    };
    match &files.into {
        Some(Destination::Work { id }) => {
            let found = work::get(conn, id)?.ok_or_else(|| Error::not_found("work", id))?;
            let config = crate::profile::config_for(conn, &found.profile_id)?;
            let place = crate::folder::locate(conn, &config, &found)?;
            object.insert("id".into(), Value::String(found.id.clone()));
            object.insert("title".into(), Value::String(found.title.clone()));
            object.insert("kind".into(), Value::String(found.kind.clone()));
            object.insert("folder".into(), folder_of(&place));
        }
        Some(Destination::File { path }) => {
            let file = Path::new(path);
            object.insert("save_as".into(), Value::String(path.clone()));
            object.insert(
                "title".into(),
                Value::String(stem(path).unwrap_or_default()),
            );
            object.insert(
                "folder".into(),
                file.parent()
                    .filter(|folder| !folder.as_os_str().is_empty())
                    .map_or(Value::Null, |folder| {
                        Value::String(folder.to_string_lossy().into_owned())
                    }),
            );
        }
        None => {}
    }
    Ok(subject)
}

/// A work as the chain names it.
fn named(work: &Work) -> Value {
    json!({ "id": work.id, "title": work.title, "kind": work.kind })
}

/// The work's folder, when the template could name it - made or not, since a
/// cutter may be the one to make it.
fn folder_of(place: &WorkFolder) -> Value {
    place.path.clone().map_or(Value::Null, Value::String)
}

/// Keep what a plugin returned: merged into the fields as they are NOW.
///
/// Read after the plugin returned rather than taken from what it was sent: a
/// field edited while it ran would otherwise be put back to what it was when
/// it started. Written as the ordinary edit it is - through the log, with what
/// it replaced - so undo takes back what the plugin wrote. It used to write
/// past the log, and Ctrl+Z after a plugin took back the person's previous
/// edit instead.
///
/// A plugin can add and overwrite its own keys but cannot clear the rest —
/// losing unrelated metadata to a third-party integration is not recoverable.
pub fn keep(
    conn: &Connection,
    target: Target,
    id: &str,
    returned: &Map<String, Value>,
) -> Result<()> {
    if returned.is_empty() {
        return Ok(());
    }
    match target {
        Target::Release => {
            let before = release::get(conn, id)?.ok_or_else(|| Error::not_found("release", id))?;
            super::release::update(
                conn,
                id,
                ReleasePatch {
                    meta: Some(plugin::merge_meta(&before.meta, returned)),
                    ..ReleasePatch::default()
                },
            )?;
        }
        // A trial has no fields of its own to merge into: what a run on it
        // offers waits on it as takes (v0.231). A check changes nothing: what
        // it says is kept beside the work, not in it (v1.40).
        Target::Trial | Target::Import | Target::Export | Target::Check => {}
        Target::Work | Target::Cuts | Target::Score | Target::Cover => {
            // Only the plugin's own keys: a work's fields merge by key, so the
            // rest cannot be cleared and the undo takes back exactly what the
            // plugin wrote.
            super::work::update(
                conn,
                id,
                WorkPatch {
                    meta: Some(returned.clone()),
                    ..WorkPatch::default()
                },
            )?;
        }
    }
    Ok(())
}

/// A picture a generator made, set beside the work's cover to choose from
/// (v0.158): copied into the space as a cover candidate. A file that is no
/// picture is left out, and so is one the work already has (v0.190): a
/// generator asked twice can give the same picture back.
pub fn keep_picture(conn: &Connection, media: &Path, work_id: &str, file: &str) -> Result<bool> {
    if !crate::actions::media::MediaRole::CandidateCover.fits(std::path::Path::new(file)) {
        return Ok(false);
    }
    if let Some(work) = crate::work::get(conn, work_id)?
        && let Some(content) = crate::work_files::Content::of_file(std::path::Path::new(file))
        && crate::work_files::already_in(conn, &work, &content)?.is_some()
    {
        return Ok(false);
    }
    super::asset::attach(
        conn,
        media,
        file,
        crate::asset::NewAsset {
            work_id: Some(work_id.to_owned()),
            kind: Some(crate::asset::CANDIDATE.to_owned()),
            ..crate::asset::NewAsset::default()
        },
    )?;
    Ok(true)
}

/// The files a plugin made, called after the work where they lie in a folder
/// many works share (v0.180): a render named by its title alone would lie
/// there as nobody's - not found by the rule, not shown on the work, and
/// written over by the next work of that title. A file that will not be
/// renamed keeps its name, and is still the one the plugin made.
pub fn own_names(conn: &Connection, id: &str, files: Vec<String>) -> Result<Vec<String>> {
    if files.is_empty() {
        return Ok(files);
    }
    let found = work::get(conn, id)?.ok_or_else(|| Error::not_found("work", id))?;
    let config: ProfileConfig = crate::profile::config_for(conn, &found.profile_id)?;
    let Some(prefix) = crate::folder::named_prefix(conn, &config, &found) else {
        return Ok(files);
    };
    let Some(folder) = crate::folder::locate(conn, &config, &found)?.path else {
        return Ok(files);
    };
    Ok(files
        .into_iter()
        .map(|file| {
            let path = Path::new(&file);
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let (Some(dir), Some(_)) = (path.parent(), inside_folder(Path::new(&folder), path))
            else {
                return file;
            };
            if crate::folder::is_named_after(&name, &prefix) {
                return file;
            }
            let to = crate::folder::free_name(dir, &crate::folder::name_after(&prefix, &name));
            match crate::folder::move_file(path, &to) {
                Ok(()) => to.to_string_lossy().into_owned(),
                Err(_) => file,
            }
        })
        .collect())
}

/// Make the file a plugin says it made the work's finished file, when the
/// kind's rule would not find it by itself (ADR 0070).
///
/// The first file named that lies inside the work's folder is the one: a
/// cutter that also wrote a log beside it names the video first. When the rule
/// already finds that file - the ordinary case, a new `v2.mp4` beside `v1` -
/// nothing is written, so the next render made outside kilna is found too.
/// When the person had chosen a file by hand, or the rule finds another, the
/// new file becomes the choice, as the ordinary edit it is: undo takes it
/// back. A file outside the folder is the plugin's business and changes
/// nothing. Returns the file made that is now the work's finished file,
/// found by the rule or chosen for it - what the window says once a cut is
/// done.
pub fn keep_files(conn: &Connection, id: &str, files: &[String]) -> Result<Option<String>> {
    if files.is_empty() {
        return Ok(None);
    }
    let found = work::get(conn, id)?.ok_or_else(|| Error::not_found("work", id))?;
    let config: ProfileConfig = crate::profile::config_for(conn, &found.profile_id)?;
    let place = crate::folder::locate(conn, &config, &found)?;
    let Some(folder) = place.path.as_deref() else {
        return Ok(None);
    };
    let Some((made, relative)) = files.iter().find_map(|file| {
        inside_folder(Path::new(folder), Path::new(file)).map(|relative| (file.clone(), relative))
    }) else {
        return Ok(None);
    };
    let found_by_rule =
        place.file.state == FileState::Found && place.file.relative.as_deref() == Some(&relative);
    let chosen_already =
        place.file.state == FileState::Chosen && place.file.relative.as_deref() == Some(&relative);
    if found_by_rule || chosen_already {
        return Ok(Some(made));
    }
    super::work::update(
        conn,
        id,
        WorkPatch {
            file: Some(Some(relative)),
            ..WorkPatch::default()
        },
    )?;
    Ok(Some(made))
}

/// Keep what a plugin heard in the videos `short_id` is made from (ADR 0071),
/// and say how many were kept.
///
/// Only a video the short is made from is kept, and only for the file kilna
/// handed over as its finished file - still that file now: a plugin naming
/// another work, or a file rendered again while it listened, keeps nothing.
/// Written past the log: what was heard is a record of a file, rebuilt by
/// listening again, which no replay could rebuild (see the migration).
pub fn keep_heard(
    conn: &Connection,
    short_id: &str,
    heard_by: &str,
    suggestions: &[crate::plugin::Suggestion],
) -> Result<usize> {
    if suggestions.is_empty() {
        return Ok(0);
    }
    let short = work::get(conn, short_id)?.ok_or_else(|| Error::not_found("work", short_id))?;
    let config: ProfileConfig = crate::profile::config_for(conn, &short.profile_id)?;
    let mut donors: Vec<String> = crate::link::sources(conn, short_id)?
        .into_iter()
        .filter(|link| link.role != crate::link::LAB)
        .map(|link| link.source_id)
        .collect();
    donors.extend(crate::cut::sources_of(conn, short_id)?);
    let at = crate::time::now();
    let mut kept = 0;
    for heard in suggestions {
        if !donors.contains(&heard.source_id) {
            continue;
        }
        let Some(donor) = work::get(conn, &heard.source_id)? else {
            continue;
        };
        let file = crate::folder::finished(conn, &config, &donor)?;
        if file.path.as_deref() != Some(heard.file.as_str()) {
            continue;
        }
        let Some(stamp) = crate::donor_map::Stamp::of(Path::new(&heard.file)) else {
            continue;
        };
        crate::donor_map::keep_heard(
            conn,
            &donor.profile_id,
            &donor.id,
            &heard.file,
            &stamp,
            &heard.boundaries,
            &heard.stretches,
            heard_by,
            &at,
        )?;
        kept += 1;
    }
    Ok(kept)
}

/// Keep what a judge returned as a proposal (v0.108), in the chat named after
/// the plugin, and say which message it is.
///
/// Held to the kind's axes as an answer of the assistant's is, by the same
/// call: marks are brought within their scales, an axis the kind does not have
/// is named, one it skipped is named. Nothing about the work changes until the
/// person keeps it, and then it is an ordinary score naming the plugin as its
/// judge. Only a chat's row and a line of history are written here, and a chat
/// is past the log by design.
pub fn keep_score(
    conn: &Connection,
    work_id: &str,
    plugin: &str,
    marks: ProposedMarks,
) -> Result<String> {
    let found = work::get(conn, work_id)?.ok_or_else(|| Error::not_found("work", work_id))?;
    let config: ProfileConfig = crate::profile::config_for(conn, &found.profile_id)?;
    let vocabulary = config.vocabulary(&found.kind);
    let proposal =
        crate::assistant::proposal::score_from(marks.axes, marks.note.clone(), vocabulary)
            .ok_or_else(|| {
                Error::refused("plugin.noKnownAxes")
                    .param("plugin", plugin)
                    .param("kind", found.kind.clone())
                    .param(
                        "known",
                        vocabulary
                            .axes
                            .iter()
                            .map(|axis| axis.key.as_str())
                            .collect::<Vec<_>>()
                            .join(", "),
                    )
            })?;
    let body = marks
        .note
        .unwrap_or_else(|| format!("A score, proposed by {plugin}."));
    let message = crate::assistant::apply::into_chat(
        conn,
        &found.profile_id,
        plugin,
        Some(&found.id),
        &proposal,
        &body,
        None,
    )?;
    journal::record(
        conn,
        &found.profile_id,
        Record::new("proposal.score")
            .param("client", plugin)
            .param("title", found.title.clone())
            .about("work", found.id.clone()),
    );
    Ok(message.id)
}

/// Where `file` lies inside `folder`, `/` between the steps; `None` when it
/// lies elsewhere or is not there.
fn inside_folder(folder: &Path, file: &Path) -> Option<String> {
    if !file.is_file() {
        return None;
    }
    let under = file.strip_prefix(folder).ok()?;
    let steps: Vec<String> = under
        .components()
        .map(|step| match step {
            std::path::Component::Normal(name) => Some(name.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect::<Option<_>>()?;
    (!steps.is_empty()).then(|| steps.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;

    /// A short made from a clip made from a song, with a media folder: the
    /// shape a cutter is run on.
    fn a_family() -> (Connection, String, tempfile::TempDir, Work, Work, Work) {
        let (conn, profile_id) = fixtures::workspace();
        let root = tempfile::tempdir().unwrap();
        crate::folder::set_root(
            &conn,
            &profile_id,
            Some(&root.path().to_string_lossy()),
            "2026-10-26T00:00:00.000Z",
        )
        .unwrap();
        let song = fixtures::song(&conn, &profile_id, "Tide");
        let clip = super::super::work::derive(&conn, &song.id, "video", None, None, None)
            .unwrap()
            .work;
        let short = super::super::work::derive(&conn, &clip.id, "short", None, None, None)
            .unwrap()
            .work;
        (conn, profile_id, root, song, clip, short)
    }

    /// A cutter is handed everything at once: the shot list with the donor's
    /// file, both folders, the chain up to the song and the cover.
    #[test]
    fn a_cutter_is_handed_everything_it_needs() {
        let (conn, profile_id, root, song, clip, short) = a_family();
        let clip_folder = root.path().join("videos").join(&clip.id);
        std::fs::create_dir_all(&clip_folder).unwrap();
        std::fs::write(clip_folder.join("v1.mp4"), b"not really an mp4").unwrap();
        crate::cut::create(
            &conn,
            &profile_id,
            crate::cut::NewCut {
                work_id: short.id.clone(),
                source_id: clip.id.clone(),
                starts_at: 12.0,
                ends_at: 20.0,
                position: None,
                label: None,
            },
        )
        .unwrap();

        let subject = subject(&conn, Target::Cuts, &short.id).unwrap();

        let shot = &subject["shots"][0];
        assert_eq!(shot["starts_at"], json!(12.0));
        assert_eq!(
            shot["path"],
            json!(clip_folder.join("v1.mp4").to_string_lossy()),
            "the donor's finished file beside the stretch"
        );
        assert_eq!(
            subject["folder"],
            json!(root.path().join("shorts").join(&short.id).to_string_lossy()),
            "the short's own folder, named by its id"
        );
        assert_eq!(subject["donors"][0]["title"], json!("Tide (video)"));
        assert_eq!(
            subject["donors"][0]["folder"],
            json!(clip_folder.to_string_lossy())
        );
        assert_eq!(subject["origin"]["title"], json!(song.title));
        assert_eq!(
            subject["chain"]
                .as_array()
                .unwrap()
                .iter()
                .map(|up| up["title"].as_str().unwrap())
                .collect::<Vec<_>>(),
            vec!["Tide (video)", "Tide"],
            "nearest first"
        );
        assert_eq!(subject["cover"], Value::Null, "no cover yet");
        assert_eq!(subject["ordinal"], json!(1));
    }

    /// A judge is handed the axes it is to judge along; nothing else is.
    #[test]
    fn a_judge_is_handed_the_axes_and_only_a_judge_is() {
        let (conn, _profile_id, _root, song, _clip, _short) = a_family();

        let judged = subject(&conn, Target::Score, &song.id).unwrap();
        let axes = judged["axes"].as_array().expect("the kind's axes");
        assert!(!axes.is_empty());
        assert!(axes[0]["key"].is_string());
        assert!(axes[0]["scale"].is_number(), "{:?}", axes[0]);
        assert!(judged["bodies"].is_object(), "and what a work is handed");

        let plain = subject(&conn, Target::Work, &song.id).unwrap();
        assert!(plain.get("axes").is_none());
    }

    /// A picture generator is handed what the Cover tab would copy, for the
    /// cover's shape (v0.158).
    #[test]
    fn a_picture_generator_is_handed_the_covers_prompt_and_shape() {
        let (conn, profile_id) = crate::fixtures::workspace();
        let video = crate::fixtures::work(&conn, &profile_id, "video", "Dawn");
        let handed = subject(&conn, Target::Cover, &video.id).unwrap();
        let picture = handed.get("picture").expect("a picture to draw");
        assert!(picture.get("prompt").is_some_and(Value::is_string));
        assert!(
            picture
                .get("aspect_ratio")
                .and_then(Value::as_str)
                .is_some_and(|shape| !shape.is_empty())
        );
        assert!(
            subject(&conn, Target::Work, &video.id)
                .unwrap()
                .get("picture")
                .is_none()
        );
    }

    /// A work's attached files travel with it - a track kept on its Files
    /// tab is what a renderer needs (v0.148).
    #[test]
    fn a_work_is_handed_the_files_attached_to_it() {
        let (conn, profile_id, dir) = crate::fixtures::workspace_with_media();
        let song = crate::fixtures::song(&conn, &profile_id, "Harbour lights");
        let track = crate::fixtures::file(dir.path(), "mix.wav");
        let media = dir.path().join("media");
        std::fs::create_dir_all(&media).unwrap();
        crate::actions::asset::attach(
            &conn,
            &media,
            &track.to_string_lossy(),
            crate::asset::NewAsset {
                work_id: Some(song.id.clone()),
                ..crate::asset::NewAsset::default()
            },
        )
        .unwrap();

        let handed = subject(&conn, Target::Work, &song.id).unwrap();
        let files = handed["files"].as_array().expect("the attached files");
        assert_eq!(files.len(), 1);
        assert_eq!(files[0]["name"], "mix.wav");
        assert!(files[0]["path"].as_str().unwrap().ends_with(".wav"));
    }

    /// A work of a channel keeps its track in the month's folder, beside the
    /// other works' (v0.180): the render is handed that track, and what it
    /// makes is called after the work, where the rule finds it.
    #[test]
    fn a_work_in_a_shared_folder_is_handed_its_track_and_keeps_what_is_made() {
        let (conn, profile_id, root, song, _clip, _short) = a_family();
        let mut config = crate::profile::config_for(&conn, &profile_id).unwrap();
        for kind in &mut config.work_kinds {
            if kind.key == "song" {
                kind.folder = Some("Month".into());
                kind.files_named = Some("Demo – {title}".into());
                kind.file = Some("*.mp4".into());
            }
        }
        crate::profile::update_config(&conn, &profile_id, &config).unwrap();
        let folder = root.path().join("Month");
        std::fs::create_dir_all(folder.join("candidates")).unwrap();
        let prefix = format!("Demo – {}", song.title);
        for name in [
            format!("{prefix}.mp3"),
            format!("candidates/{prefix} (take).mp3"),
            "Demo – Another.mp3".to_owned(),
        ] {
            std::fs::write(folder.join(name), b"x").unwrap();
        }

        let handed = subject(&conn, Target::Work, &song.id).unwrap();
        let names: Vec<_> = handed["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|file| file["name"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(names, [format!("{prefix}.mp3")], "its own, and chosen");
        let built = crate::build::sources(&conn, &song.id).unwrap();
        assert_eq!(built.track_name, Some(format!("{prefix}.mp3")));

        let made = folder.join(format!("{}.mp4", song.title));
        std::fs::write(&made, b"x").unwrap();
        let files = own_names(&conn, &song.id, vec![made.to_string_lossy().into_owned()]).unwrap();
        let named = folder.join(format!("{prefix}.mp4"));
        assert_eq!(files, [named.to_string_lossy().into_owned()]);
        assert!(named.is_file() && !made.exists());
        assert_eq!(
            keep_files(&conn, &song.id, &files).unwrap().as_deref(),
            files.first().map(String::as_str)
        );
        assert_eq!(
            work::get(&conn, &song.id).unwrap().unwrap().file,
            None,
            "found by the rule, nothing chosen by hand"
        );
    }

    /// Files from disk travel in a work's shape: the picture as the cover,
    /// the track as the finished file, the screen's timeline as the fields -
    /// and where the video goes, a work's folder or a file named whole, with
    /// nothing else of a work handed over.
    #[test]
    fn files_from_disk_are_handed_in_a_works_shape_with_where_they_go() {
        let (conn, _profile_id, root, _song, clip, _short) = a_family();
        let timeline = json!({ "simple_video": { "aspect": "9:16", "fit": "blur" } });
        let files = |into: Option<Destination>| FileSubject {
            picture: Some("D:/stills/sea.png".into()),
            track: Some("D:/mixes/Tide final.wav".into()),
            meta: timeline.as_object().unwrap().clone(),
            into,
        };

        let measured = files_subject(&conn, &files(None)).unwrap();
        assert_eq!(measured["cover"], json!("D:/stills/sea.png"));
        assert_eq!(measured["file"]["path"], json!("D:/mixes/Tide final.wav"));
        assert_eq!(measured["meta"]["simple_video"]["fit"], json!("blur"));
        assert_eq!(measured["title"], json!("Tide final"));
        assert_eq!(measured["folder"], Value::Null);
        assert!(measured.get("save_as").is_none());
        assert_eq!(measured["donors"], json!([]), "no work's donors borrowed");

        let into_work = files_subject(
            &conn,
            &files(Some(Destination::Work {
                id: clip.id.clone(),
            })),
        )
        .unwrap();
        assert_eq!(into_work["id"], json!(clip.id));
        assert_eq!(into_work["title"], json!(clip.title));
        assert_eq!(
            into_work["folder"],
            json!(root.path().join("videos").join(&clip.id).to_string_lossy()),
            "the work's own folder, as a render on the work would use"
        );
        assert_eq!(
            into_work["meta"]["simple_video"]["aspect"],
            json!("9:16"),
            "the screen's timeline, not the work's"
        );
        assert!(
            files_subject(
                &conn,
                &files(Some(Destination::Work {
                    id: "no-such-work".into()
                }))
            )
            .is_err()
        );

        let into_file = files_subject(
            &conn,
            &files(Some(Destination::File {
                path: "E:/out/Tide cut.mp4".into(),
            })),
        )
        .unwrap();
        assert_eq!(into_file["save_as"], json!("E:/out/Tide cut.mp4"));
        assert_eq!(into_file["title"], json!("Tide cut"));
        assert_eq!(into_file["folder"], json!("E:/out"));
    }

    /// Marks reach the Score tab as a proposal under the plugin's name, held to
    /// the kind's axes; the work has no new score until the person keeps it,
    /// and keeping it names the plugin as the judge.
    #[test]
    fn a_judges_marks_wait_for_the_person_and_name_the_plugin() {
        let (conn, _profile_id, _root, song, _clip, _short) = a_family();
        let config = crate::profile::config_for(&conn, &song.profile_id).unwrap();
        let axis = config.vocabulary(&song.kind).axes[0].clone();
        let marks = ProposedMarks {
            axes: serde_json::from_value(json!({ axis.key.clone(): 1, "no_such_axis": 3 }))
                .unwrap(),
            note: Some("It holds.".into()),
        };

        let message_id = keep_score(&conn, &song.id, "kilna-plugin-judge", marks).unwrap();

        let waiting = crate::assistant::apply::waiting_scores(&conn, &song.id).unwrap();
        assert_eq!(waiting.len(), 1);
        assert_eq!(waiting[0].message_id, message_id);
        assert_eq!(waiting[0].client.as_deref(), Some("kilna-plugin-judge"));
        let crate::assistant::proposal::Proposal::Score { axes, unknown, .. } =
            &waiting[0].proposal
        else {
            panic!("a score: {:?}", waiting[0].proposal);
        };
        assert_eq!(axes.get(&axis.key), Some(&json!(1.0)));
        assert_eq!(unknown, &vec!["no_such_axis".to_owned()]);
        assert_eq!(
            crate::score::history(&conn, &song.id).unwrap().len(),
            0,
            "nothing is written until the person keeps it"
        );

        crate::actions::proposal::apply(
            &conn,
            &message_id,
            crate::actions::proposal::Overrides::default(),
        )
        .unwrap();

        assert!(
            crate::assistant::apply::waiting_scores(&conn, &song.id)
                .unwrap()
                .is_empty(),
            "kept, it waits no longer"
        );
        let kept = crate::score::history(&conn, &song.id).unwrap();
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].rater.as_deref(), Some("kilna-plugin-judge"));
    }

    /// Marks along none of the kind's axes are nothing to propose, and the
    /// refusal says which axes there are.
    #[test]
    fn marks_along_no_known_axis_are_refused() {
        let (conn, _profile_id, _root, song, _clip, _short) = a_family();
        let marks = ProposedMarks {
            axes: serde_json::from_value(json!({ "no_such_axis": 3 })).unwrap(),
            note: None,
        };

        let refused = keep_score(&conn, &song.id, "kilna-plugin-judge", marks).unwrap_err();

        assert_eq!(
            refused.refusal().map(|r| r.code),
            Some("plugin.noKnownAxes")
        );
        assert!(
            crate::assistant::apply::waiting_scores(&conn, &song.id)
                .unwrap()
                .is_empty()
        );
    }

    /// A file the plugin made is chosen as the finished file only when the
    /// rule would not find it, and is the finished file either way; a file
    /// elsewhere changes nothing.
    #[test]
    fn a_made_file_becomes_the_finished_file_when_the_rule_would_miss_it() {
        let (conn, _profile_id, root, _song, _clip, short) = a_family();
        let folder = root.path().join("shorts").join(&short.id);
        std::fs::create_dir_all(folder.join("drafts")).unwrap();
        let by_rule = folder.join("v1.mp4");
        std::fs::write(&by_rule, b"not really an mp4").unwrap();

        let made = by_rule.to_string_lossy().into_owned();
        assert_eq!(
            keep_files(&conn, &short.id, std::slice::from_ref(&made)).unwrap(),
            Some(made),
            "the rule finds it by itself: it is the finished file"
        );
        assert_eq!(work::get(&conn, &short.id).unwrap().unwrap().file, None);

        let deeper = folder.join("drafts").join("cut.mp4");
        std::fs::write(&deeper, b"not really an mp4").unwrap();
        let log = folder.join("cut.log");
        std::fs::write(&log, b"").unwrap();
        let elsewhere = tempfile::tempdir().unwrap();
        let note = elsewhere.path().join("note.txt");
        std::fs::write(&note, b"").unwrap();
        let made = deeper.to_string_lossy().into_owned();
        assert_eq!(
            keep_files(
                &conn,
                &short.id,
                &[
                    note.to_string_lossy().into_owned(),
                    made.clone(),
                    log.to_string_lossy().into_owned()
                ]
            )
            .unwrap(),
            Some(made),
            "the first file inside the folder is the one"
        );
        assert_eq!(
            work::get(&conn, &short.id)
                .unwrap()
                .unwrap()
                .file
                .as_deref(),
            Some("drafts/cut.mp4"),
            "a file the rule would not find is chosen"
        );

        let outside = elsewhere.path().join("cut.mp4");
        std::fs::write(&outside, b"not really an mp4").unwrap();
        assert_eq!(
            keep_files(&conn, &short.id, &[outside.to_string_lossy().into_owned()]).unwrap(),
            None
        );
    }

    /// What a plugin heard is kept for a video the short is made from, and
    /// only for the file kilna handed over as its finished file; a work the
    /// short is not made from, or another file, keeps nothing.
    #[test]
    fn only_what_was_heard_in_a_donors_finished_file_is_kept() {
        let (conn, _profile_id, root, song, clip, short) = a_family();
        let clip_folder = root.path().join("videos").join(&clip.id);
        std::fs::create_dir_all(&clip_folder).unwrap();
        let render = clip_folder.join("v1.mp4");
        std::fs::write(&render, b"not really an mp4").unwrap();
        let heard = |source_id: &str, file: &std::path::Path| crate::plugin::Suggestion {
            source_id: source_id.into(),
            file: file.to_string_lossy().into_owned(),
            boundaries: vec![0.0, 21.5],
            stretches: vec![crate::donor_map::HeardPart {
                starts_at: 21.5,
                ends_at: 50.0,
                reason: "chorus".into(),
                score: 0.8,
            }],
        };

        let kept = keep_heard(
            &conn,
            &short.id,
            "kilna-plugin-cut 0.2.0",
            &[
                heard(&clip.id, &render),
                heard(&song.id, &render),
                heard(&clip.id, &clip_folder.join("old.mp4")),
            ],
        )
        .unwrap();

        assert_eq!(kept, 1, "only the donor, only its finished file");
        let config = crate::profile::config_for(&conn, &short.profile_id).unwrap();
        let offered = crate::parts::for_short(&conn, &config, &short.id).unwrap();
        assert_eq!(offered[0].hearing, crate::parts::HearingState::Heard);
        assert_eq!(offered[0].boundaries, vec![0.0, 21.5]);
    }
}
