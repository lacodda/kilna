//! The commands of a batch put out by hand (v0.159, FR-22 22.1 p.1).

use serde::Serialize;
use tauri::State;

use crate::actions;
use crate::error::{Error, Result};
use crate::release::{Release, ReleasePatch};
use crate::state::AppState;
use crate::studio::{self, StudioPack};

/// The steps of a pack: these works' releases that are still to go out and
/// have what their places are handed. `today` is the person's own day.
#[tauri::command(async)]
pub fn studio_pack(
    state: State<'_, AppState>,
    work_ids: Vec<String>,
    today: String,
) -> Result<StudioPack> {
    studio::pack(&state.conn(), &work_ids, &today)
}

/// What became of a release once its link was given.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct StudioDone {
    pub release: Release,
    /// It went out: its moment has come. Otherwise it waits on the platform,
    /// booked, its link kept, and is marked out when its moment comes.
    pub released: bool,
}

/// Keep the link the platform gave back for a release: marked out when its
/// moment has come, kept on the release while it waits for it otherwise. A
/// link that is not one of its place is refused.
#[tauri::command(async)]
pub fn studio_link(
    state: State<'_, AppState>,
    release_id: String,
    url: String,
    today: String,
) -> Result<StudioDone> {
    let conn = state.conn();
    let found = crate::release::get(&conn, &release_id)?
        .ok_or_else(|| Error::not_found("release", release_id.clone()))?;
    let work = crate::work::get(&conn, &found.work_id)?
        .ok_or_else(|| Error::not_found("work", found.work_id.clone()))?;
    let config = crate::profile::config_for(&conn, &work.profile_id)?;
    let url = url.trim().to_owned();
    if !studio::is_link_at(&url, &studio::links_of(&config, &found)) {
        return Err(Error::refused("studio.notALink")
            .param("url", url)
            .param("door", config.door_named(&work.kind, &found.kind)));
    }
    // Copied without its scheme it is the same address; kept with one, so
    // the window can open it.
    let url = if url.contains("://") {
        url
    } else {
        format!("https://{url}")
    };
    let rhythm = config.rhythm.as_ref();
    if studio::is_out_by(&found, &work.kind, rhythm, &crate::time::now(), &today) {
        let day = found
            .scheduled_at
            .as_deref()
            .and_then(|at| at.get(..10))
            .unwrap_or(&today)
            .to_owned();
        let release =
            actions::release::mark_released(&conn, &release_id, Some(url), Some(day), None)?;
        return Ok(StudioDone {
            release,
            released: true,
        });
    }
    let release = actions::release::update(
        &conn,
        &release_id,
        ReleasePatch {
            url: Some(Some(url)),
            ..ReleasePatch::default()
        },
    )?;
    Ok(StudioDone {
        release,
        released: false,
    })
}

/// A release that went out by itself, for the window to say so.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct WentOut {
    pub work_id: String,
    pub title: String,
}

/// Mark out the releases booked on their platforms whose moment has come
/// (ADR 0099), and name them for the window. The window asks as its clock
/// goes on; with nothing due it costs a look.
#[tauri::command(async)]
pub fn mark_due_releases(state: State<'_, AppState>, today: String) -> Result<Vec<WentOut>> {
    let conn = state.conn();
    Ok(
        actions::release::mark_due(&conn, &crate::time::now(), &today)?
            .into_iter()
            .map(|release| WentOut {
                title: crate::journal::work_title(&conn, &release.work_id).unwrap_or_default(),
                work_id: release.work_id,
            })
            .collect(),
    )
}
