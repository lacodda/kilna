//! The audience's comments, the channels they came through, and the replies.
//!
//! A publishing plugin may read them off its platform and post the answers
//! written here (v0.228, ADR 0127): `read_comments` keeps what the audience
//! wrote under the space's releases there, and `post_reply` puts one
//! answer up under its comment.

use std::collections::BTreeSet;
use std::sync::{Mutex, PoisonError};

use rusqlite::Connection;
use serde::Serialize;
use tauri::{AppHandle, State};

use super::active;
use super::desk;
use super::numbers::is_counted;
use super::plugins::{Ready, count_quota, followed_raw, ready_in};
use super::publish::{through, writable};
use crate::actions;
use crate::actions::comment::{Heard, ReadThread};
use crate::comment::{self, Comment, CommentFilter, CommentPatch, NewComment, StateCounts};
use crate::error::{Error, Result};
use crate::plugin::publish::{self, Folders, Left};
use crate::plugin::{self, Outcome, PluginQuota};
use crate::state::AppState;
use crate::studio::StudioItem;
use crate::trash::Entity;

#[tauri::command]
pub fn list_comments(
    state: State<'_, AppState>,
    filter: Option<CommentFilter>,
) -> Result<Vec<Comment>> {
    let conn = state.conn();
    comment::list(&conn, &active(&conn)?, &filter.unwrap_or_default())
}

/// How many comments each state holds under the filter's other narrowing:
/// the counts on the state tabs.
#[tauri::command]
pub fn comment_state_counts(
    state: State<'_, AppState>,
    filter: Option<CommentFilter>,
) -> Result<StateCounts> {
    let conn = state.conn();
    comment::state_counts(&conn, &active(&conn)?, &filter.unwrap_or_default())
}

/// Every channel comments came through, with how many still wait on each.
#[tauri::command]
pub fn comment_channels(state: State<'_, AppState>) -> Result<Vec<(String, i64)>> {
    let conn = state.conn();
    comment::channels(&conn, &active(&conn)?)
}

#[tauri::command]
pub fn create_comment(state: State<'_, AppState>, comment: NewComment) -> Result<Comment> {
    actions::comment::create(&state.conn(), comment)
}

#[tauri::command]
pub fn update_comment(
    state: State<'_, AppState>,
    id: String,
    patch: CommentPatch,
) -> Result<Comment> {
    actions::comment::update(&state.conn(), &id, patch)
}

#[tauri::command]
pub fn delete_comment(state: State<'_, AppState>, id: String) -> Result<String> {
    actions::trash::discard(&state.conn(), Entity::Comment, &id)
}

/// What reading a platform's comments came to.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct CommentsRead {
    /// How many releases the plugin was handed.
    pub releases: usize,
    /// Comments met for the first time.
    pub new: u32,
    /// Comments that waited here and were answered there meanwhile.
    pub answered: u32,
    /// Comments whose words changed there.
    pub edited: u32,
    /// Comments typed or pasted in before, found there and tied to it.
    pub linked: u32,
    /// What it could not read, and why, in the plugin's words.
    pub left: Vec<Left>,
    /// What the plugin said, in the window's language.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub message: Option<String>,
    /// What the run spent of the platform's allowance.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub quota: Option<PluginQuota>,
}

/// Read what the audience wrote under the open space's releases that are out
/// through `executable`, and keep it under the channel it was written on.
///
/// The space is let go while the plugin runs, and the run is followed under
/// the `run` id the window gave; what it read is kept in the space it was
/// read for, whatever the window shows by then.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub fn read_comments(
    app: AppHandle,
    state: State<'_, AppState>,
    executable: String,
    today: String,
    run: String,
    language: Option<String>,
) -> Result<CommentsRead> {
    writable(&state)?;
    let space = state.space_id();
    read_into(
        &app,
        &state,
        &space,
        &executable,
        &today,
        &run,
        language.as_deref(),
    )
}

/// Read a space's comments through `executable` and keep them there: the
/// window's read and the background's.
pub(super) fn read_into(
    app: &AppHandle,
    state: &AppState,
    space: &str,
    executable: &str,
    today: &str,
    run: &str,
    language: Option<&str>,
) -> Result<CommentsRead> {
    let ready = ready_in(state, space, executable, publish::COMMENTS)?;
    let Some(service) = ready
        .publish
        .as_ref()
        .filter(|publish| publish.offers(publish::COMMENTS))
        .map(|publish| publish.service.clone())
    else {
        return Err(Error::refused("publish.notOffered")
            .param("plugin", executable)
            .param("command", publish::COMMENTS));
    };
    let (items, since, open) = {
        let conn = desk::to_read(state, space)?;
        let profile_id = active(&conn)?;
        let items: Vec<StudioItem> = through(&conn, &ready.executable, today)?
            .into_iter()
            .filter(is_counted)
            .collect();
        let since = comment::read_since(&conn, &profile_id, &ready.executable)?;
        let open = comment::waiting_from(&conn, &profile_id, &ready.executable)?;
        (items, since, open)
    };
    let folders = Folders::of(state.app_dir(), &ready.executable, space)?;
    let payload = publish::payload(
        publish::COMMENTS,
        serde_json::json!({ "releases": items, "since": since, "open": open }),
        &ready.settings,
        &folders,
        plugin::language_of(language).as_deref(),
    )?;
    let outcome = followed_raw(app, run, &ready.path, publish::HEARING, &payload)?;
    count_quota(state, &ready.executable, outcome.quota.as_ref());
    heard(
        &*desk::to_write(state, space)?,
        &items,
        &ready.executable,
        &service,
        outcome,
    )
}

/// Keep what a plugin's `comments` said, each thread under the work of the
/// release it was written under - when that is one the plugin was handed.
fn heard(
    conn: &Connection,
    items: &[StudioItem],
    executable: &str,
    service: &str,
    outcome: Outcome,
) -> Result<CommentsRead> {
    let profile_id = active(conn)?;
    let mut words: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    let mut threads = Vec::new();
    for one in outcome.comments {
        if one.id.trim().is_empty() || one.body.trim().is_empty() {
            crate::log::warn(
                "comments",
                &format!("{executable} read a comment with no id or no words"),
            );
            continue;
        }
        let work_id = match one.release.as_deref() {
            None => None,
            Some(release) => {
                let found = items.iter().find(|item| item.release.id == release);
                if found.is_none() {
                    crate::log::warn(
                        "comments",
                        &format!(
                            "{executable} read a comment under release {release}, which it was not handed"
                        ),
                    );
                }
                found.map(|item| item.release.work_id.clone())
            }
        };
        let day = one
            .at
            .as_deref()
            .and_then(|at| at.get(..10))
            .filter(|day| comment::is_day(day))
            .map(str::to_owned);
        // Under the channel it was written on, in the word the person files
        // that channel's comments under - the platform's name when the
        // plugin names none.
        let word = one
            .channel
            .as_deref()
            .map(str::trim)
            .filter(|word| !word.is_empty())
            .unwrap_or(service);
        let channel = match words.get(word) {
            Some(known) => known.clone(),
            None => {
                let known = comment::channel_called(conn, &profile_id, word)?;
                words.insert(word.to_owned(), known.clone());
                known
            }
        };
        threads.push(ReadThread {
            remote_id: one.id.trim().to_owned(),
            work_id,
            author: one.author,
            body: one.body,
            day,
            url: one.url,
            reply: one.reply,
            channel,
            rough: one.rough,
        });
    }
    let Heard {
        new,
        answered,
        edited,
        linked,
    } = actions::comment::keep_threads(conn, executable, &threads)?;
    Ok(CommentsRead {
        releases: items.len(),
        new,
        answered,
        edited,
        linked,
        left: outcome.left,
        message: outcome.message,
        quota: outcome.quota,
    })
}

/// Put the answer written to comment `id` up under it, through the plugin
/// that read it, and mark it posted.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub fn post_reply(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    run: String,
    language: Option<String>,
) -> Result<Comment> {
    writable(&state)?;
    let space = state.space_id();
    post(&state, &space, &id, language.as_deref(), |path, payload| {
        followed_raw(&app, &run, path, publish::REPLYING, payload)
    })
}

/// A plugin that can put an answer up on its platform.
pub(super) struct Answerer {
    ready: Ready,
    /// The platform, by its name.
    pub service: String,
}

/// The plugin that answers what `source` read, as it stands in `space`.
pub(super) fn answerer(state: &AppState, space: &str, source: &str) -> Result<Answerer> {
    let ready = ready_in(state, space, source, publish::REPLY)?;
    let service = ready
        .publish
        .as_ref()
        .filter(|publish| publish.offers(publish::REPLY))
        .map(|publish| publish.service.clone());
    match service {
        Some(service) => Ok(Answerer { ready, service }),
        None => Err(Error::refused("publish.notOffered")
            .param("plugin", source)
            .param("command", publish::REPLY)),
    }
}

/// The comments an answer is being put up under at this moment. There are two
/// doors to it, the window's and the phone's, and one answer.
static ANSWERING: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

struct Answering(String);

impl Answering {
    fn begin(id: &str) -> Result<Self> {
        let mut going = ANSWERING.lock().unwrap_or_else(PoisonError::into_inner);
        if going.insert(id.to_owned()) {
            Ok(Self(id.to_owned()))
        } else {
            Err(Error::AlreadyRunning)
        }
    }
}

impl Drop for Answering {
    fn drop(&mut self) {
        ANSWERING
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&self.0);
    }
}

/// Put the answer written to a comment of `space` up under it, whatever the
/// window shows, `call` running the plugin.
///
/// Only a comment a plugin read can be answered so, and only while it
/// waits. Once the platform has the answer it stays there whatever happens
/// here: one that could not be marked leaves the comment waiting, and the next
/// read finds the answer and marks it.
pub(super) fn post(
    state: &AppState,
    space: &str,
    id: &str,
    language: Option<&str>,
    call: impl FnOnce(&std::path::Path, &[u8]) -> Result<Outcome>,
) -> Result<Comment> {
    let _answering = Answering::begin(id)?;
    let found = comment::get(&*desk::to_write(state, space)?, id)?
        .ok_or_else(|| Error::not_found("comment", id))?;
    let (Some(source), Some(remote_id)) = (found.source.as_deref(), found.remote_id.as_deref())
    else {
        return Err(Error::refused("comment.notRead"));
    };
    if found.state != comment::OPEN {
        return Err(Error::refused("comment.notWaiting"));
    }
    let Some(text) = found
        .reply
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
    else {
        return Err(Error::refused("comment.noReply"));
    };
    let Answerer { ready, .. } = answerer(state, space, source)?;
    let folders = Folders::of(state.app_dir(), &ready.executable, space)?;
    let payload = publish::payload(
        publish::REPLY,
        serde_json::json!({
            "comment": { "id": remote_id, "url": found.url, "body": found.body },
            "text": text,
        }),
        &ready.settings,
        &folders,
        plugin::language_of(language).as_deref(),
    )?;
    let outcome = call(&ready.path, &payload)?;
    count_quota(state, &ready.executable, outcome.quota.as_ref());
    if outcome.posted.is_none() {
        return Err(Error::refused("publish.notPosted").param("plugin", ready.executable.clone()));
    }
    let marked = desk::to_write(state, space).and_then(|conn| {
        actions::comment::update(
            &conn,
            id,
            CommentPatch {
                state: Some(comment::POSTED.to_owned()),
                ..CommentPatch::default()
            },
        )
    });
    marked.map_err(|cause| {
        crate::log::warn("comments", &format!("an answer was not marked: {cause}"));
        Error::refused("publish.postedUnmarked")
    })
}

/// Whether a refusal says that the answer is up, and only its mark is missing.
pub(super) fn is_unmarked(cause: &Error) -> bool {
    cause
        .refusal()
        .is_some_and(|refusal| refusal.code == "publish.postedUnmarked")
}

#[cfg(test)]
mod tests;
