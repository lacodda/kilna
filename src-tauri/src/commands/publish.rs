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

use std::collections::HashSet;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use tauri::{AppHandle, State};

use super::plugins::{count_quota, followed_raw, ready};
use crate::actions::record::{self, Done, ReleaseFact};
use crate::error::{Error, Reason, Result};
use crate::plugin::manifest::Target;
use crate::plugin::publish::{self, ChannelItem, Folders, Left, Released};
use crate::plugin::{self, Outcome, PluginQuota};
use crate::profile::config::Label;
use crate::state::AppState;
use crate::studio::{self, Reach, StudioItem};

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

/// A release a plugin found on its platform, with what the window names it
/// by (v0.226).
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct FoundLink {
    pub release: String,
    /// The work it is the release of.
    pub work_title: String,
    /// Its door, as the profile names it.
    pub door: Label,
    /// The day it is planned for, `YYYY-MM-DD`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub date: Option<String>,
    /// Its link there.
    pub url: String,
    /// The day it is out there; none for one booked to go out later.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub out_on: Option<String>,
    /// What the platform calls it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub title: Option<String>,
    /// What the person should know of the match, in the plugin's words.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub note: Option<String>,
}

/// What a plugin found on its platform for the open space's releases.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct FoundLinks {
    /// How many releases go out through it: what it was handed.
    pub releases: usize,
    /// The releases it found there and nobody linked yet.
    pub links: Vec<FoundLink>,
    /// What it did not link, and why.
    pub left: Vec<Left>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub quota: Option<PluginQuota>,
}

/// A link the person keeps of what a plugin found.
#[derive(Debug, Clone, Deserialize, ts_rs::TS)]
pub struct KeptLink {
    pub release: String,
    pub url: String,
    #[serde(default)]
    #[ts(optional)]
    pub out_on: Option<String>,
}

/// What keeping found links came to.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct KeptLinks {
    /// Marked out, with their links.
    pub out: usize,
    /// Their links kept: booked there, or out under another link.
    pub linked: usize,
    /// The ones not kept, and why.
    pub refused: Vec<Reason>,
}

/// A space another machine holds takes nothing in: what went out could not
/// be recorded, so nothing goes.
pub(super) fn writable(state: &AppState) -> Result<()> {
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
    let (mut item, executable) = prepared(&state.conn(), &release, &today)?;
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
    // A platform takes a JPEG or a PNG: a cover kept as WebP, or brought in
    // as one, goes out as a copy written for it (v0.260, ADR 0155).
    if let Some(cover) = item.cover.as_deref() {
        let copy = crate::as_webp::platform_copy(
            std::path::Path::new(cover),
            &folders.space.join("covers"),
            &release,
        )?;
        item.cover = Some(copy.to_string_lossy().into_owned());
    }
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
        keep(&state.conn(), &item, &ready.executable, &outcome)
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
    item: &StudioItem,
    executable: &str,
    outcome: &Outcome,
) -> Result<(Option<Done>, Option<Reason>)> {
    let release = item.release.id.as_str();
    crate::db::unit::named(conn, "keepPublished", |conn| {
        keep_playlists(conn, item, executable, outcome)?;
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
            url: Some(released.url.clone()),
            out_on: released.out_on.clone(),
            ..ReleaseFact::default()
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

/// Keep the playlists a plugin put a release in (v0.253): the page of one
/// kilna kept none for - it was found there by its name, or made - and the
/// release where it now stands, in the last reading of the channel.
fn keep_playlists(
    conn: &Connection,
    item: &StudioItem,
    executable: &str,
    outcome: &Outcome,
) -> Result<()> {
    let Some(released) = &outcome.released else {
        return Ok(());
    };
    let pages: Vec<(String, String)> = outcome
        .playlists
        .iter()
        .filter_map(|there| {
            let here = item
                .playlists
                .iter()
                .find(|one| Some(&one.id) == there.playlist.as_ref())?;
            // A page it kept that is gone there: the plugin made it anew.
            (here.url.as_ref() != Some(&there.url)).then(|| (here.id.clone(), there.url.clone()))
        })
        .collect();
    if !pages.is_empty() {
        crate::actions::playlist::keep_pages(conn, &pages)?;
    }
    let first: HashSet<String> = item
        .playlists
        .iter()
        .filter(|one| one.first)
        .map(|one| one.id.clone())
        .collect();
    let came = ChannelItem {
        url: released.url.clone(),
        title: item.work_title.clone(),
        release: Some(item.release.id.clone()),
    };
    crate::playlist::channel::learn(
        conn,
        &crate::actions::active_profile_id(conn)?,
        executable,
        &outcome.playlists,
        Some((&came, &first)),
    )
}

/// Which account the open space is signed in as on `executable`'s platform,
/// or the plugin itself at the service it works at (v0.240).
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
    if !offered && !ready.account {
        return Err(Error::refused("publish.notOffered")
            .param("plugin", executable)
            .param("command", command));
    }
    let folders = Folders::of(state.app_dir(), &ready.executable, &state.space_id())?;
    let language = plugin::language_of(language);
    let payload = if offered {
        publish::payload(
            command,
            Value::Object(Map::new()),
            &ready.settings,
            &folders,
            language.as_deref(),
        )?
    } else {
        publish::account_payload(command, &ready.settings, &folders, language.as_deref())?
    };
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

/// Find the open space's releases on `executable`'s platform (v0.226): it
/// is handed every release whose door names it, the ones out already too,
/// and says which of the rest it found there. Nothing is kept: the person
/// keeps what they tick, with [`keep_links`].
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub fn find_links(
    app: AppHandle,
    state: State<'_, AppState>,
    executable: String,
    today: String,
    run: String,
    language: Option<String>,
) -> Result<FoundLinks> {
    let ready = ready(&state, &executable, publish::LINKS)?;
    if !ready
        .publish
        .as_ref()
        .is_some_and(|publish| publish.offers(publish::LINKS))
    {
        return Err(Error::refused("publish.notOffered")
            .param("plugin", executable)
            .param("command", publish::LINKS));
    }
    let items = through(&state.conn(), &ready.executable, &today)?;
    if items.is_empty() {
        return Ok(FoundLinks {
            releases: 0,
            links: Vec::new(),
            left: Vec::new(),
            message: None,
            quota: None,
        });
    }
    let folders = Folders::of(state.app_dir(), &ready.executable, &state.space_id())?;
    let payload = publish::payload(
        publish::LINKS,
        serde_json::json!({ "releases": items }),
        &ready.settings,
        &folders,
        plugin::language_of(language.as_deref()).as_deref(),
    )?;
    let outcome = followed_raw(&app, &run, &ready.path, publish::LINKING, &payload)?;
    count_quota(&state, &ready.executable, outcome.quota.as_ref());
    Ok(found(&items, &ready.executable, outcome))
}

/// Every release of the open space whose door goes out through
/// `executable`, read whether or not it is out and whether or not its file
/// is made.
pub(super) fn through(conn: &Connection, executable: &str, today: &str) -> Result<Vec<StudioItem>> {
    let profile_id = crate::actions::active_profile_id(conn)?;
    let reach = Reach {
        span: None,
        out: true,
        undated: true,
        fileless: true,
    };
    Ok(studio::outgoing(conn, &profile_id, &reach, today)?
        .items
        .into_iter()
        .filter(|item| item.publisher.as_deref() == Some(executable))
        .collect())
}

/// What a plugin's `links` said, named as the window names the releases.
/// A release it was not handed, or one that is linked already, is not its
/// to link.
fn found(items: &[StudioItem], executable: &str, outcome: Outcome) -> FoundLinks {
    let mut links = Vec::new();
    for one in outcome.links {
        let Some(item) = items.iter().find(|item| item.release.id == one.release) else {
            crate::log::warn(
                "publish",
                &format!(
                    "{executable} found release {}, which it was not handed",
                    one.release
                ),
            );
            continue;
        };
        if item.release.url.is_some() {
            continue;
        }
        links.push(FoundLink {
            release: one.release,
            work_title: item.work_title.clone(),
            door: item.door.clone(),
            date: item.date.clone(),
            url: one.url,
            out_on: one.out_on,
            title: one.title,
            note: one.note,
        });
    }
    links.sort_by(|a, b| {
        a.date
            .is_none()
            .cmp(&b.date.is_none())
            .then_with(|| a.date.cmp(&b.date))
            .then_with(|| a.work_title.cmp(&b.work_title))
    });
    FoundLinks {
        releases: items.len(),
        links,
        left: outcome.left,
        message: outcome.message,
        quota: outcome.quota,
    }
}

/// Keep the links the person ticked of what `executable` found, as one
/// gesture one undo takes back: each release marked out on the day it is
/// out there, or its link kept while it waits to go out. One that cannot
/// take its link is said, and the rest are kept.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub fn keep_links(
    state: State<'_, AppState>,
    executable: String,
    links: Vec<KeptLink>,
) -> Result<KeptLinks> {
    writable(&state)?;
    kept_links(&state.conn(), &executable, &links)
}

fn kept_links(conn: &Connection, executable: &str, links: &[KeptLink]) -> Result<KeptLinks> {
    let facts: Vec<ReleaseFact> = links
        .iter()
        .map(|one| ReleaseFact {
            release_id: one.release.clone(),
            url: Some(one.url.clone()),
            out_on: one.out_on.clone(),
            ..ReleaseFact::default()
        })
        .collect();
    let done = record::releases(conn, executable, &facts)?;
    let crate::actions::record::Counts { out, linked, .. } = done.counts();
    Ok(KeptLinks {
        out,
        linked,
        refused: done.refused.into_iter().map(|one| one.cause).collect(),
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

    /// A release as its plugin is handed it.
    fn step_of(conn: &Connection, release: &Release) -> StudioItem {
        through(conn, PLUGIN, TODAY)
            .unwrap()
            .into_iter()
            .find(|item| item.release.id == release.id)
            .unwrap()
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
            &step_of(&conn, &made),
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
            &step_of(&conn, &made),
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
    fn what_a_plugin_found_is_named_as_the_window_names_it() {
        let (conn, profile_id) = space(Some(PLUGIN));
        let open = booked(&conn, &profile_id, false);
        let dusk = fixtures::video(&conn, &profile_id, "Dusk");
        let linked = fixtures::release(&conn, &dusk.id, "youtube", Some("2027-02-03"));
        keep(
            &conn,
            &step_of(&conn, &linked),
            PLUGIN,
            &went("https://youtu.be/dusk01", None, json!({})),
        )
        .unwrap();

        let items = through(&conn, PLUGIN, TODAY).unwrap();
        assert_eq!(items.len(), 2, "a release with no file is handed too");
        assert!(
            through(&conn, "kilna-plugin-other", TODAY)
                .unwrap()
                .is_empty()
        );

        let outcome: Outcome = serde_json::from_value(json!({
            "links": [
                { "release": linked.id, "url": "https://youtu.be/dusk02" },
                { "release": "elsewhere", "url": "https://youtu.be/nowhere" },
                { "release": open.id, "url": "https://youtu.be/dawn01",
                  "out_on": "2027-02-02", "title": "Dawn (Live)" }
            ],
            "left": [{ "title": "Noon", "why": "nothing of that title" }]
        }))
        .unwrap();
        let found = found(&items, PLUGIN, outcome);

        assert_eq!(found.releases, 2);
        assert_eq!(found.links.len(), 1, "only what nobody linked yet");
        assert_eq!(found.links[0].release, open.id);
        assert_eq!(found.links[0].work_title, "Dawn");
        assert_eq!(found.links[0].date.as_deref(), Some("2027-02-02"));
        assert_eq!(found.links[0].title.as_deref(), Some("Dawn (Live)"));
        assert_eq!(found.left[0].why, "nothing of that title");
    }

    #[test]
    fn found_links_are_kept_as_one_gesture_and_a_wrong_one_is_said() {
        let (conn, profile_id) = space(Some(PLUGIN));
        let dawn = booked(&conn, &profile_id, false);
        let dusk = fixtures::video(&conn, &profile_id, "Dusk");
        let later = fixtures::release(&conn, &dusk.id, "youtube", Some("2027-02-03"));
        let noon = fixtures::video(&conn, &profile_id, "Noon");
        let wrong = fixtures::release(&conn, &noon.id, "youtube", Some("2027-02-04"));
        let before: Vec<String> = crate::operation::all(&conn)
            .unwrap()
            .into_iter()
            .map(|op| op.id)
            .collect();

        let kept = kept_links(
            &conn,
            PLUGIN,
            &[
                KeptLink {
                    release: dawn.id.clone(),
                    url: "https://youtu.be/dawn01".into(),
                    out_on: Some("2027-01-14".into()),
                },
                KeptLink {
                    release: later.id.clone(),
                    url: "https://youtu.be/dusk01".into(),
                    out_on: None,
                },
                KeptLink {
                    release: wrong.id.clone(),
                    url: "not a link".into(),
                    out_on: None,
                },
            ],
        )
        .unwrap();

        assert_eq!((kept.out, kept.linked, kept.refused.len()), (1, 1, 1));
        let dawn = release::get(&conn, &dawn.id).unwrap().unwrap();
        assert_eq!(dawn.status, release::RELEASED);
        let later = release::get(&conn, &later.id).unwrap().unwrap();
        assert_eq!(later.url.as_deref(), Some("https://youtu.be/dusk01"));
        assert_ne!(later.status, release::RELEASED);
        let gestures: std::collections::BTreeSet<Option<String>> = crate::operation::all(&conn)
            .unwrap()
            .into_iter()
            .filter(|op| !before.contains(&op.id))
            .map(|op| op.gesture_id)
            .collect();
        assert_eq!(gestures.len(), 1, "one undo takes every link back");
        assert!(gestures.iter().all(Option::is_some));
    }

    #[test]
    fn a_link_of_another_place_is_said_and_the_plugin_keeps_what_it_knows() {
        let (conn, profile_id) = space(Some(PLUGIN));
        let made = booked(&conn, &profile_id, true);

        let (done, refused) = keep(
            &conn,
            &step_of(&conn, &made),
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

    /// A release goes out into its playlists: one kilna had no page of takes
    /// the page it has there, and the last reading of the channel learns
    /// where the release stands - as one gesture with its link.
    #[test]
    fn the_playlists_a_release_was_put_in_are_kept_with_it() {
        use crate::playlist::{self, NewPlaylist, PlaylistOrder, channel};
        let (conn, profile_id) = space(Some(PLUGIN));
        let made = booked(&conn, &profile_id, true);
        let list = |title: &str, ordering| {
            let new = NewPlaylist {
                title: title.into(),
                description: Some("After dark.".into()),
                hashtags: Some(vec!["night".into()]),
                ordering: Some(ordering),
                ..NewPlaylist::default()
            };
            let made_list = crate::actions::playlist::create(&conn, new).unwrap();
            crate::actions::playlist::add(&conn, &made_list.id, &made.id).unwrap();
            made_list.id
        };
        let roads = list("Night Roads", PlaylistOrder::Newest);
        let work = list("Deep Work", PlaylistOrder::Oldest);

        let item = step_of(&conn, &made);
        let told: Vec<(&str, &str, bool)> = item
            .playlists
            .iter()
            .map(|one| (one.title.as_str(), one.description.as_str(), one.first))
            .collect();
        let text = "After dark.\n\n#night";
        assert_eq!(
            told,
            [("Night Roads", text, true), ("Deep Work", text, false)]
        );

        let there = |id: &str, playlist: &str, items: serde_json::Value| {
            json!({ "id": id, "url": format!("https://video.example/list/{id}"), "title": id,
                    "description": "", "state": "open", "playlist": playlist, "items": items })
        };
        let before = json!([{ "url": "https://video.example/old", "title": "Old" }]);
        let reading = channel::Reading {
            plugin: PLUGIN.into(),
            read_at: crate::time::now(),
            playlists: serde_json::from_value(json!([there("PLr", &roads, before)])).unwrap(),
            prices: std::collections::BTreeMap::new(),
        };
        channel::keep_reading(&conn, &profile_id, &reading).unwrap();

        let mut outcome = went("https://youtu.be/abc123", None, json!({}));
        outcome.playlists = serde_json::from_value(json!([
            there("PLr", &roads, serde_json::Value::Null),
            there("PLw", &work, serde_json::Value::Null),
        ]))
        .unwrap();
        keep(&conn, &item, PLUGIN, &outcome).unwrap();

        let page = |id: &str| playlist::require(&conn, id).unwrap().url;
        assert_eq!(
            page(&work).as_deref(),
            Some("https://video.example/list/PLw")
        );
        let kept = channel::reading(&conn, &profile_id, PLUGIN)
            .unwrap()
            .unwrap();
        let stands: Vec<Vec<Option<&str>>> = kept
            .playlists
            .iter()
            .map(|one| {
                one.items
                    .iter()
                    .flatten()
                    .map(|item| item.release.as_deref())
                    .collect()
            })
            .collect();
        let ours = Some(made.id.as_str());
        assert_eq!(stands, [vec![ours, None], vec![ours]]);

        let offer = crate::undo::last(&conn).unwrap().expect("offered");
        crate::undo::undo(&conn, &offer.operation_id).unwrap();
        assert_eq!(page(&roads), None);
        assert_eq!(release::get(&conn, &made.id).unwrap().unwrap().url, None);
    }
}
