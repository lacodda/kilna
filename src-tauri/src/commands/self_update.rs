//! kilna updating itself (v1.28, ADR 0185): the newest release read with what
//! it says of itself, brought down, held to its signature, and installed over
//! this one, which starts again.
//!
//! The person asks for it, always: the daily look ([`super::updates`]) only
//! says that there is something.

use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Url};
use tauri_plugin_updater::{Error as Cause, UpdaterBuilder, UpdaterExt};
use tauri_plugin_window_state::AppHandleExt;

use super::refusal::Refused;
use crate::error::{Error, Result};
use crate::exchange::backup::BackupKind;
use crate::releases::{self, Channel, is_early, is_newer};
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
    /// The page to take it from by hand.
    pub page: String,
}

/// A section's heading in the changelog, `## [x.y.z] - …`: the version, and
/// what stands after its brackets.
fn heading(line: &str) -> Option<(&str, &str)> {
    line.strip_prefix("## [")?.split_once(']')
}

/// The versions of the changelog `text` that came out after `current`, in the
/// order written, each version out of its brackets.
///
/// After, and not above in number (v1.37): the changelog is written newest
/// first, so what is new is what stands over this version's own section. Two
/// lines come out side by side - 1.40.0 after 2.0.0-alpha.3 - and the numbers
/// would hide the one. They decide only where this version has no section: it
/// lies further back than the notes reach, or was never released.
fn since(text: &str, current: &str) -> String {
    let known = text
        .lines()
        .any(|line| heading(line).is_some_and(|(version, _)| version == current));
    let mut out = String::new();
    let mut later = true;
    for line in text.lines() {
        let mut line = line.to_owned();
        if let Some((version, rest)) = heading(&line) {
            if known && version == current {
                break;
            }
            later = known || is_newer(version, current);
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

/// The application's own folder, in a kilna that started and in one that did
/// not.
fn app_dir(app: &AppHandle) -> std::path::PathBuf {
    match app.try_state::<Refused>() {
        Some(refused) => refused.app_dir.clone(),
        None => app.state::<AppState>().app_dir().to_path_buf(),
    }
}

pub(super) fn installs() -> bool {
    crate::space::portable_dir().is_none() && tauri::utils::platform::bundle_type().is_some()
}

/// What asks for the newest kilna the channel of this machine gives.
///
/// The stable one is always at the address kilna is built with. An alpha has
/// no such address - GitHub has none for "the latest pre-release" - so the
/// newest release is found first, and its own file is read.
async fn updater(app: &AppHandle) -> Result<UpdaterBuilder> {
    let builder = app.updater_builder();
    if releases::following(&app_dir(app)).channel == Channel::Stable {
        return Ok(builder);
    }
    let feed = tauri::async_runtime::spawn_blocking(releases::alpha_feed)
        .await
        .ok()
        .flatten()
        .and_then(|feed| Url::parse(&feed).ok())
        .ok_or_else(|| Error::refused("update.noAnswer").param("cause", "api.github.com"))?;
    builder
        .endpoints(vec![feed])
        .map_err(|cause| failed(&cause))
}

/// Ask for the newest kilna and what it brings; none when this is it.
#[tauri::command]
pub async fn new_kilna(app: AppHandle) -> Result<Option<NewKilna>> {
    let current = app.package_info().version.to_string();
    let found = updater(&app)
        .await?
        .build()
        .map_err(|cause| failed(&cause))?
        .check()
        .await
        .map_err(|cause| failed(&cause))?;
    Ok(found.map(|update| NewKilna {
        notes: since(update.body.as_deref().unwrap_or_default(), &current),
        page: releases::page_of(&update.version),
        version: update.version,
        installs: installs(),
    }))
}

/// Bring the newest kilna down, take a copy of every space, and install it.
/// This kilna ends - whatever it has going ends with it - and the new one opens
/// in its place.
#[tauri::command]
pub async fn update_kilna(app: AppHandle) -> Result<()> {
    if !installs() {
        return Err(Error::refused("update.notInstalled"));
    }
    let leaving = app.clone();
    let update = updater(&app)
        .await?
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

    // From the stable line to the next major's: the copies are the way back.
    let kind = if is_early(&update.version) && !is_early(&app.package_info().version.to_string()) {
        BackupKind::BeforeAlpha
    } else {
        BackupKind::BeforeUpgrade
    };
    let place = Arc::new(update);
    let after = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        // No update without the copies: a disk with no room for them has none
        // for an installer. A kilna that did not start read nothing and wrote
        // nothing: there the newer one finds its data as it left them, and a
        // copy of them is no way back to this one.
        if let Some(state) = after.try_state::<AppState>() {
            let copied = state.copy_every_space(kind, &crate::time::now())?;
            crate::log::info("updates", &format!("{copied} spaces copied first"));
        }
        crate::log::info("updates", &format!("installing kilna {}", place.version));
        place.install(bytes).map_err(|cause| failed(&cause))
    })
    .await
    .map_err(|cause| Error::Internal(format!("the update was cut short: {cause}")))??;
    // Reached where the new kilna was put in place by this one.
    app.restart();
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
        // One with no section of its own goes by the number.
        assert!(since(text, "1.9.0+dev").ends_with("- One"));
        assert_eq!(since(text, "1.11.0"), "");
        // Words of a release that are no changelog are shown as they are.
        assert_eq!(since("Mended.", "1.9.0"), "Mended.");
    }

    #[test]
    fn what_is_new_goes_by_the_order_versions_came_out_in() {
        let text = "## [2.0.0-alpha.4] - 2027-02-03\n- Four\n\n\
                    ## [1.40.0] - 2027-02-02\n- Forty\n\n\
                    ## [2.0.0-alpha.3] - 2027-02-01\n- Three\n\n\
                    ## [1.39.0] - 2027-01-30\n- Known\n";
        assert_eq!(
            since(text, "2.0.0-alpha.3"),
            "## 2.0.0-alpha.4 - 2027-02-03\n- Four\n\n## 1.40.0 - 2027-02-02\n- Forty"
        );
    }
}
