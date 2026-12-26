//! The background's thread, and what the window asks of it (v1.13): see
//! [`crate::background`].

use std::path::Path;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Emitter, Manager, Runtime, State};
use tauri_plugin_autostart::ManagerExt;

use crate::audience::QuietHours;
use crate::background::{
    self, BackgroundSettings, News, Outbox, Rounds, Told, Told as BackgroundNews,
};
use crate::error::{Error, Result};
use crate::state::AppState;

/// The event that says the background has news for the window.
pub const EVENT: &str = "app:background-news";

/// How often it is asked what has come due. A machine that slept wakes to a
/// look within this of its clock.
const EVERY: Duration = Duration::from_secs(30);

/// Starting with the system, for this copy of kilna: one on another folder of
/// data is started on that folder, under a name of its own.
pub fn autostart<R: Runtime>(copy: Option<&Path>) -> TauriPlugin<R> {
    let mut builder = tauri_plugin_autostart::Builder::new().arg("--background");
    if let Some(folder) = copy {
        builder = builder.app_name(format!("kilna {}", crate::copy_mark(folder)));
        if crate::space::portable_dir().is_none() {
            builder = builder.arg(format!("--workspace={}", folder.display()));
        }
    }
    builder.build()
}

/// Start looking round. Called once, at setup.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let mut rounds = Rounds::new(Instant::now());
        loop {
            {
                let state = app.state::<AppState>();
                let today = crate::time::today(&state.app());
                let told = rounds.look(state.inner(), &today, Instant::now());
                say(&app, told);
            }
            std::thread::sleep(EVERY);
        }
    });
}

/// Leave news for the window.
pub(super) fn say(app: &AppHandle, told: Vec<Told>) {
    if told.is_empty() {
        return;
    }
    super::telegram::went_out(app, &told);
    app.state::<Outbox>().put(told);
    let _ = app.emit(EVENT, ());
}

/// The window went behind the tray with nothing going: said once, the first
/// time, since a program that seemed to close and did not is a surprise.
pub(crate) fn stayed(app: &AppHandle) {
    let state = app.state::<AppState>();
    let settings = background::settings(state.app_dir());
    if settings.told {
        return;
    }
    let told = BackgroundSettings {
        told: true,
        ..settings
    };
    if let Err(cause) = background::set_settings(state.app_dir(), &told) {
        crate::log::warn(
            "background",
            &format!("could not keep that it was said: {cause}"),
        );
    }
    say(app, vec![Told::new(&state.space_id(), "", News::Stayed)]);
}

/// How kilna behaves with its window closed, as the settings show it.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
pub struct Background {
    /// A window closed goes behind the tray.
    pub tray: bool,
    /// kilna starts with the system; none where the system cannot say.
    pub autostart: Option<bool>,
    /// How often comments are read off their platforms, in minutes; nought is
    /// never.
    pub comments: u32,
    /// The hours nothing is read or put up in.
    pub quiet: Option<QuietHours>,
    /// How many messages the system is given an hour; nought is no limit.
    pub messages: u32,
}

#[tauri::command(async)]
pub fn background_settings(app: AppHandle, state: State<'_, AppState>) -> Background {
    let kept = background::settings(state.app_dir());
    Background {
        tray: kept.tray,
        autostart: app.autolaunch().is_enabled().ok(),
        comments: kept.comments,
        quiet: kept.quiet,
        messages: kept.messages,
    }
}

#[tauri::command(async)]
pub fn set_background_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    wanted: Background,
) -> Result<Background> {
    let Background {
        tray,
        autostart,
        comments,
        quiet,
        messages,
    } = wanted;
    crate::audience::check(comments, quiet.as_ref())?;
    let kept = background::settings(state.app_dir());
    background::set_settings(
        state.app_dir(),
        &BackgroundSettings {
            tray,
            comments,
            quiet,
            messages,
            ..kept
        },
    )?;
    let launch = app.autolaunch();
    if let Some(autostart) = autostart
        && launch.is_enabled().ok() != Some(autostart)
    {
        let done = if autostart {
            launch.enable()
        } else {
            launch.disable()
        };
        done.map_err(|cause| {
            Error::refused("background.autostart").param("cause", cause.to_string())
        })?;
    }
    Ok(background_settings(app.clone(), state))
}

/// What the background has for the window, handed over once.
#[tauri::command]
pub fn take_background_news(
    state: State<'_, AppState>,
    outbox: State<'_, Outbox>,
) -> Vec<BackgroundNews> {
    outbox.take(&state.space_id())
}

/// Leave altogether, window and tray: closing the window may no longer do it.
#[tauri::command]
pub fn quit(app: AppHandle) {
    app.exit(0);
}
