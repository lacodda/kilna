//! A release put out through the plugin its door names (v0.224, ADR 0124).
//!
//! The door says which plugin, the plugin says which platform: kilna names
//! neither (ADR 0001). The plugin is handed the release as the outgoing step
//! shows it, and what it says back - the link, the day - is recorded as a
//! recorded fact is (ADR 0103), with what it keeps of the release under its
//! own name, as one gesture one undo takes back.
//!
//! A release that went out stays out whatever kilna makes of the answer: a
//! link that cannot be kept - the space was switched while it went, the
//! link names another place - comes back all the same, with why, for the
//! person to keep by hand.

use rusqlite::Connection;
use serde::Serialize;
use serde_json::{Map, Value};
use tauri::{AppHandle, State};

use super::plugins::{count_quota, followed_raw, ready};
use crate::actions::record::{self, Done, ReleaseFact};
use crate::error::{Error, Reason, Result};
use crate::plugin::manifest::Target;
use crate::plugin::publish::{self, Folders, Released};
use crate::plugin::{self, Outcome, PluginQuota};
use crate::state::AppState;
use crate::studio::{self, StudioItem};

/// What a release would be handed to its plugin as, or why it cannot go.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct PublishPreview {
    /// The step it goes out by.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub item: Option<StudioItem>,
    /// Why it has none: `released`, `noVideo`, `noAudio`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub reason: Option<String>,
}

/// What putting a release out came to.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct Published {
    /// What the plugin said, in the window's language.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub message: Option<String>,
    /// Where it went out, as the plugin said it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub released: Option<Released>,
    /// What kilna made of it: marked out, its link kept, or already so.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub recorded: Option<Done>,
    /// Why what the plugin said could not be kept: its link is here for the
    /// person to keep by hand.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub refused: Option<Reason>,
    /// What the run spent of the platform's allowance.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub quota: Option<PluginQuota>,
}

/// Which account the open space is signed in as on a plugin's platform.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct PublisherAccount {
    /// The account, in the plugin's words; none for a space not signed in.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub account: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub message: Option<String>,
}

/// A space another machine holds takes nothing in: what went out could not
/// be recorded, so nothing goes.
fn writable(state: &AppState) -> Result<()> {
    if state.held_by().is_some() {
        return Err(Error::refused("space.readOnly"));
    }
    Ok(())
}

/// What `release` is handed to its plugin as, or why it cannot go - what the
/// window shows before it goes.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub fn release_step(
    state: State<'_, AppState>,
    release: String,
    today: String,
) -> Result<PublishPreview> {
    Ok(match studio::step_of(&state.conn(), &release, &today)? {
        Ok(item) => PublishPreview {
            item: Some(item),
            reason: None,
        },
        Err(skip) => PublishPreview {
            item: None,
            reason: Some(skip.reason),
        },
    })
}

/// Put `release` out through the plugin its door names.
///
/// The space is let go while the plugin runs, as any plugin run lets it go;
/// the run is followed under the `run` id the window gave, and stopped when
/// `cancel_plugin` names it. `today` is the window's day, as the outgoing
/// step reads it.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub fn publish_release(
    app: AppHandle,
    state: State<'_, AppState>,
    release: String,
    today: String,
    run: String,
    language: Option<String>,
) -> Result<Published> {
    writable(&state)?;
    let space = state.space_id();
    let (item, executable) = prepared(&state.conn(), &release, &today)?;
    let ready = ready(&state, &executable, publish::PUBLISH)?;
    if ready.publish.is_none() {
        return Err(Error::refused("publish.notAPublisher").param("plugin", executable));
    }
    let size = item
        .file
        .as_deref()
        .and_then(|file| std::fs::metadata(file).ok())
        .map_or(0, |found| found.len());
    let folders = Folders::of(state.app_dir(), &ready.executable, &space)?;
    let payload = publish::payload(
        publish::PUBLISH,
        serde_json::to_value(&item)?,
        &ready.settings,
        &folders,
        plugin::language_of(language.as_deref()).as_deref(),
    )?;
    let outcome = followed_raw(&app, &run, &ready.path, publish::allowance(size), &payload)?;
    count_quota(&state, &ready.executable, outcome.quota.as_ref());
    if let Some(released) = &outcome.released {
        crate::log::info(
            "publish",
            &format!(
                "release {release} went out through {}: {}",
                ready.executable, released.url
            ),
        );
    }
    let kept = if state.space_id() == space {
        keep(&state.conn(), &release, &ready.executable, &outcome)
    } else {
        Err(Error::refused("publish.spaceChanged"))
    };
    let (recorded, refused) = match kept {
        Ok(kept) => kept,
        Err(cause) => {
            crate::log::warn(
                "publish",
                &format!(
                    "what {} said of release {release} was not kept: {cause}",
                    ready.executable
                ),
            );
            (None, Some(cause.reason()))
        }
    };
    Ok(Published {
        message: outcome.message,
        released: outcome.released,
        recorded,
        refused,
        quota: outcome.quota,
    })
}

/// The step `release` goes out by and the plugin its door names - or why it
/// cannot go: it is out, what its place is handed is not made, or its door
/// names no plugin.
fn prepared(conn: &Connection, release: &str, today: &str) -> Result<(StudioItem, String)> {
    let item =
        studio::step_of(conn, release, today)?.map_err(|skip| match skip.reason.as_str() {
            "released" => Error::refused("publish.alreadyOut"),
            _ => Error::refused("publish.notReady").param(
                "reason",
                Reason::of(&format!("studio.skip.{}", skip.reason)),
            ),
        })?;
    let executable = item
        .publisher
        .clone()
        .ok_or_else(|| Error::refused("publish.noPublisher"))?;
    Ok((item, executable))
}

/// Keep what a plugin said of a release it put out: what it keeps of the
/// release under its own name, and where it went out, as one gesture. A
/// link the release cannot take leaves what the plugin keeps kept - it
/// knows the release went - and says why the link was not.
fn keep(
    conn: &Connection,
    release: &str,
    executable: &str,
    outcome: &Outcome,
) -> Result<(Option<Done>, Option<Reason>)> {
    crate::db::unit::atomically(conn, |conn| {
        if !outcome.meta.is_empty() {
            let mut own = Map::new();
            own.insert(executable.to_owned(), Value::Object(outcome.meta.clone()));
            crate::actions::plugin::keep(conn, Target::Release, release, &own)?;
        }
        let Some(released) = &outcome.released else {
            return Ok((None, None));
        };
        let fact = ReleaseFact {
            release_id: release.to_owned(),
            url: released.url.clone(),
            out_on: released.out_on.clone(),
            door: None,
        };
        let done = record::releases(conn, executable, std::slice::from_ref(&fact))?;
        Ok(match done.refused.first() {
            Some(refused) => (
                None,
                Some(
                    Reason::of("refusal.publish.notRecorded")
                        .param("reason", refused.cause.clone()),
                ),
            ),
            None => (done.recorded.first().map(|one| one.done), None),
        })
    })
}

/// Which account the open space is signed in as on `executable`'s platform.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub fn check_publisher(
    app: AppHandle,
    state: State<'_, AppState>,
    executable: String,
    run: String,
    language: Option<String>,
) -> Result<PublisherAccount> {
    account(
        &app,
        &state,
        &executable,
        publish::CHECK,
        &run,
        language.as_deref(),
    )
}

/// Sign a person in to `executable`'s platform for the open space: the
/// plugin opens the platform's own page, in a browser, and waits.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub fn sign_in_publisher(
    app: AppHandle,
    state: State<'_, AppState>,
    executable: String,
    run: String,
    language: Option<String>,
) -> Result<PublisherAccount> {
    account(
        &app,
        &state,
        &executable,
        publish::SIGN_IN,
        &run,
        language.as_deref(),
    )
}

/// Run a command that answers with the account, as the plugin offers it.
fn account(
    app: &AppHandle,
    state: &AppState,
    executable: &str,
    command: &str,
    run: &str,
    language: Option<&str>,
) -> Result<PublisherAccount> {
    let ready = ready(state, executable, command)?;
    let offered = ready
        .publish
        .as_ref()
        .is_some_and(|publish| publish.offers(command));
    if !offered {
        return Err(Error::refused("publish.notOffered")
            .param("plugin", executable)
            .param("command", command));
    }
    let folders = Folders::of(state.app_dir(), &ready.executable, &state.space_id())?;
    let payload = publish::payload(
        command,
        Value::Object(Map::new()),
        &ready.settings,
        &folders,
        plugin::language_of(language).as_deref(),
    )?;
    let limit = if command == publish::SIGN_IN {
        publish::SIGNING_IN
    } else {
        publish::CHECKING
    };
    let outcome = followed_raw(app, run, &ready.path, limit, &payload)?;
    count_quota(state, &ready.executable, outcome.quota.as_ref());
    Ok(PublisherAccount {
        account: outcome.account,
        message: outcome.message,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::fixtures;
    use crate::release::{self, Release};

    const TODAY: &str = "2027-01-15";
    const PLUGIN: &str = "kilna-plugin-test";

    /// A space whose video door goes out through the test plugin, or by
    /// hand.
    fn space(through: Option<&str>) -> (Connection, String) {
        let (conn, profile_id) = fixtures::workspace();
        let mut config = crate::profile::config_for(&conn, &profile_id).unwrap();
        for kind in &mut config.work_kinds {
            for door in &mut kind.release_kinds {
                if door.key == "youtube" {
                    door.publisher = through.map(str::to_owned);
                }
            }
        }
        crate::profile::update_config(&conn, &profile_id, &config).unwrap();
        (conn, profile_id)
    }

    /// A video booked for a day, with its finished file, or without one.
    fn booked(conn: &Connection, profile_id: &str, file: bool) -> Release {
        let work = fixtures::video(conn, profile_id, "Dawn");
        let made = fixtures::release(conn, &work.id, "youtube", Some("2027-02-02"));
        if file {
            conn.execute(
                "INSERT INTO asset (id, profile_id, work_id, kind, path, created_at)
                 VALUES (?1, ?2, ?3, 'attachment', 'C:/nowhere/dawn.mp4', ?4)",
                rusqlite::params![
                    uuid::Uuid::new_v4().to_string(),
                    profile_id,
                    work.id,
                    crate::time::now()
                ],
            )
            .unwrap();
        }
        made
    }

    fn went(url: &str, out_on: Option<&str>, meta: serde_json::Value) -> Outcome {
        serde_json::from_value(json!({
            "released": { "url": url, "out_on": out_on },
            "meta": meta,
        }))
        .unwrap()
    }

    #[test]
    fn a_release_is_handed_its_step_and_the_plugin_its_door_names() {
        let (conn, profile_id) = space(Some(PLUGIN));
        let made = booked(&conn, &profile_id, true);

        let (item, executable) = prepared(&conn, &made.id, TODAY).unwrap();

        assert_eq!(executable, PLUGIN);
        assert_eq!(item.release.id, made.id);
        assert_eq!(item.file.as_deref(), Some("C:/nowhere/dawn.mp4"));
        assert_eq!(item.publisher.as_deref(), Some(PLUGIN));
    }

    #[test]
    fn a_release_that_cannot_go_is_refused_before_any_plugin_runs() {
        let (by_hand, profile_id) = space(None);
        let made = booked(&by_hand, &profile_id, true);
        let refused = prepared(&by_hand, &made.id, TODAY).unwrap_err();
        assert_eq!(
            refused.refusal().map(|one| one.code),
            Some("publish.noPublisher")
        );

        let (conn, profile_id) = space(Some(PLUGIN));
        let unmade = booked(&conn, &profile_id, false);
        let refused = prepared(&conn, &unmade.id, TODAY).unwrap_err();
        let refusal = refused.refusal().unwrap();
        assert_eq!(refusal.code, "publish.notReady");
        assert_eq!(refusal.params["reason"]["key"], "studio.skip.noVideo");
    }

    #[test]
    fn a_release_booked_for_later_keeps_its_link_and_the_plugins_meta() {
        let (conn, profile_id) = space(Some(PLUGIN));
        let made = booked(&conn, &profile_id, true);

        let (done, refused) = keep(
            &conn,
            &made.id,
            PLUGIN,
            &went(
                "https://youtu.be/abc123",
                None,
                json!({ "video": "abc123" }),
            ),
        )
        .unwrap();

        assert_eq!((done, refused), (Some(Done::Linked), None));
        let after = release::get(&conn, &made.id).unwrap().unwrap();
        assert_eq!(after.url.as_deref(), Some("https://youtu.be/abc123"));
        assert_ne!(after.status, release::RELEASED);
        assert_eq!(after.meta[PLUGIN], json!({ "video": "abc123" }));
        // Its earlier meta is the plugin's to read on the next run.
        let (item, _) = prepared(&conn, &made.id, TODAY).unwrap();
        assert_eq!(item.release.meta[PLUGIN]["video"], "abc123");
    }

    #[test]
    fn a_release_out_today_is_marked_out_as_one_gesture() {
        let (conn, profile_id) = space(Some(PLUGIN));
        let made = booked(&conn, &profile_id, true);
        let before: Vec<String> = crate::operation::all(&conn)
            .unwrap()
            .into_iter()
            .map(|op| op.id)
            .collect();

        let (done, _) = keep(
            &conn,
            &made.id,
            PLUGIN,
            &went(
                "https://youtu.be/abc123",
                Some(TODAY),
                json!({ "video": "abc123" }),
            ),
        )
        .unwrap();

        assert_eq!(done, Some(Done::Out));
        let after = release::get(&conn, &made.id).unwrap().unwrap();
        assert_eq!(after.status, release::RELEASED);
        assert_eq!(after.meta[PLUGIN]["video"], "abc123");
        let gestures: std::collections::BTreeSet<Option<String>> = crate::operation::all(&conn)
            .unwrap()
            .into_iter()
            .filter(|op| !before.contains(&op.id))
            .map(|op| op.gesture_id)
            .collect();
        assert_eq!(
            gestures.len(),
            1,
            "the meta, the link and the mark as one gesture"
        );
        assert!(gestures.iter().all(Option::is_some));
    }

    #[test]
    fn a_link_of_another_place_is_said_and_the_plugin_keeps_what_it_knows() {
        let (conn, profile_id) = space(Some(PLUGIN));
        let made = booked(&conn, &profile_id, true);

        let (done, refused) = keep(
            &conn,
            &made.id,
            PLUGIN,
            &went("not a link", None, json!({ "video": "abc123" })),
        )
        .unwrap();

        assert_eq!(done, None);
        assert_eq!(refused.unwrap().key, "refusal.publish.notRecorded");
        let after = release::get(&conn, &made.id).unwrap().unwrap();
        assert_eq!(after.url, None);
        assert_eq!(after.meta[PLUGIN]["video"], "abc123");
    }
}
