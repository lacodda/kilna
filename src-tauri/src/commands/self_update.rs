//! kilna updating itself (v1.28, ADR 0185): the newest release read with what
//! it says of itself, brought down, held to its signature, and installed over
//! this one, which starts again.
//!
//! The person asks for it, always: the daily look ([`super::updates`]) only
//! says that there is something.

use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Error as Cause, UpdaterExt};
use tauri_plugin_window_state::AppHandleExt;

use crate::diagnostics::is_newer;
use crate::error::{Error, Result};
use crate::exchange::backup;
use crate::state::AppState;

/// The event a download says how far it is on: a share from 0 to 1.
pub const EVENT: &str = "app:update-progress";

/// How often it says so.
const SAY_EVERY: Duration = Duration::from_millis(200);

/// A kilna newer than this one.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct NewKilna {
    pub version: String,
    /// What is new since this one, version by version, as markdown.
    pub notes: String,
    /// Whether this copy can install it: one unpacked beside its data, or
    /// built by hand, was put there by no installer and is not replaced.
    pub installs: bool,
}

/// The versions of the changelog `text` later than `current`: every section
/// `## [x.y.z] - …`, in the order written, the version out of its brackets.
fn since(text: &str, current: &str) -> String {
    let mut out = String::new();
    let mut later = true;
    for line in text.lines() {
        let mut line = line.to_owned();
        if let Some((version, rest)) = line
            .strip_prefix("## [")
            .and_then(|rest| rest.split_once(']'))
        {
            later = is_newer(version, current);
            line = format!("## {version}{rest}");
        }
        if later {
            out.push_str(&line);
            out.push('\n');
        }
    }
    out.trim().to_owned()
}

/// Why an update did not come, for a person: no answer is told from an
/// update that cannot be trusted or put in place.
fn failed(cause: &Cause) -> Error {
    match cause {
        Cause::Reqwest(_) | Cause::Network(_) | Cause::ReleaseNotFound => {
            Error::refused("update.noAnswer").param("cause", cause.to_string())
        }
        Cause::Minisign(_) | Cause::Base64(_) | Cause::SignatureUtf8(_) => {
            Error::refused("update.notSigned")
        }
        _ => Error::refused("update.failed").param("cause", cause.to_string()),
    }
}

fn installs() -> bool {
    crate::space::portable_dir().is_none() && tauri::utils::platform::bundle_type().is_some()
}

/// Ask for the newest kilna and what it brings; none when this is it.
#[tauri::command]
pub async fn new_kilna(app: AppHandle) -> Result<Option<NewKilna>> {
    let current = app.package_info().version.to_string();
    let found = app
        .updater()
        .map_err(|cause| failed(&cause))?
        .check()
        .await
        .map_err(|cause| failed(&cause))?;
    Ok(found.map(|update| NewKilna {
        notes: since(update.body.as_deref().unwrap_or_default(), &current),
        version: update.version,
        installs: installs(),
    }))
}

/// Bring the newest kilna down, take a copy of the open space, and install
/// it. This kilna ends - whatever it has going ends with it - and the new one
/// opens in its place.
#[tauri::command]
pub async fn update_kilna(app: AppHandle) -> Result<()> {
    if !installs() {
        return Err(Error::refused("update.notInstalled"));
    }
    let leaving = app.clone();
    let update = app
        .updater_builder()
        // On Windows the installer takes over from here, and the process ends
        // without the application's own goodbye.
        .on_before_exit(move || {
            let _ = leaving.save_window_state(tauri_plugin_window_state::StateFlags::all());
            crate::leave(&leaving);
        })
        .build()
        .map_err(|cause| failed(&cause))?
        .check()
        .await
        .map_err(|cause| failed(&cause))?
        .ok_or_else(|| Error::refused("update.none"))?;

    let mut done = 0;
    let mut said = Instant::now();
    let telling = app.clone();
    let bytes = update
        .download(
            |count, whole| {
                done += count as u64;
                let Some(whole) = whole.filter(|whole| *whole > 0) else {
                    return;
                };
                if said.elapsed() >= SAY_EVERY || done >= whole {
                    said = Instant::now();
                    #[allow(clippy::cast_precision_loss)]
                    let _ = telling.emit(EVENT, done as f64 / whole as f64);
                }
            },
            || {},
        )
        .await
        .map_err(|cause| failed(&cause))?;

    let place = Arc::new(update);
    let after = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        copy_first(&after)?;
        crate::log::info("updates", &format!("installing kilna {}", place.version));
        place.install(bytes).map_err(|cause| failed(&cause))
    })
    .await
    .map_err(|cause| Error::Internal(format!("the update was cut short: {cause}")))??;
    // Reached where the new kilna was put in place by this one.
    app.restart();
}

/// A copy of the open space before a newer kilna opens it. The others are
/// copied as each is opened. No update without it: an update is asked for at
/// leisure, and a disk with no room for a copy has none for an installer.
fn copy_first(app: &AppHandle) -> Result<()> {
    let state = app.state::<AppState>();
    if state.held_by().is_some() {
        return Ok(());
    }
    let folder = state.folder().path().to_path_buf();
    backup::before_update(&state.conn(), &folder, &crate::time::now())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_new_is_every_version_since_this_one() {
        let text = "## [1.10.0] - 2027-01-02\n\n### Features\n- Two\n\n\
                    ## [1.9.1] - 2027-01-01\n\n### Bug Fixes\n- One\n\n\
                    ## [1.9.0] - 2026-12-30\n\n### Features\n- Known\n";
        assert_eq!(
            since(text, "1.9.0"),
            "## 1.10.0 - 2027-01-02\n\n### Features\n- Two\n\n\
             ## 1.9.1 - 2027-01-01\n\n### Bug Fixes\n- One"
        );
        assert_eq!(since(text, "1.10.0"), "");
        // Words of a release that are no changelog are shown as they are.
        assert_eq!(since("Mended.", "1.9.0"), "Mended.");
    }
}
