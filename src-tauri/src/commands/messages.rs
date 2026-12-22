//! What is said outside the window, through the system (v1.15, ADR 0172): with
//! a picture of what it is about and buttons that do it.
//!
//! What to say, and what a button does, is the page's: a press is handed back
//! to it by the message's number.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

use crate::error::Result;
use crate::tray;

/// Heard by the page when a message, or a button on it, is pressed.
const EVENT: &str = "app:message-pressed";

/// The buttons that leave the window where it is: one puts the message off,
/// the other opens a page in the browser.
const ELSEWHERE: [&str; 2] = ["later", "link"];

/// A button on a message.
#[derive(Debug, Clone, Deserialize, ts_rs::TS)]
#[ts(rename = "SystemMessageButton")]
pub struct Button {
    /// What the page knows it by; `later` and `link` leave the window where it
    /// is.
    pub key: String,
    pub label: String,
}

/// Something to say through the system.
#[derive(Debug, Clone, Deserialize, ts_rs::TS)]
#[ts(rename = "SystemMessage", optional_fields)]
pub struct Message {
    pub id: i32,
    pub title: String,
    pub body: Option<String>,
    /// The file of a picture of what it is about. One that is not here, or
    /// cannot be read, is left out.
    pub picture: Option<String>,
    pub buttons: Vec<Button>,
}

/// A message was pressed.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[ts(rename = "SystemMessagePress")]
pub struct Press {
    pub id: i32,
    /// The button, by its key; none when the message itself was.
    pub button: Option<String>,
}

/// Say a message through the system.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub fn show_message(app: AppHandle, message: Message) -> Result<()> {
    let picture = message
        .picture
        .as_deref()
        .map(PathBuf::from)
        .and_then(|path| crate::thumb::for_message(&path));
    shown(&app, message, picture)
}

fn pressed(app: &AppHandle, id: i32, button: Option<String>) {
    if !button
        .as_deref()
        .is_some_and(|key| ELSEWHERE.contains(&key))
    {
        tray::show_main(app);
    }
    let _ = app.emit(EVENT, Press { id, button });
}

/// Straight to Windows: the notification plugin gives a toast no picture, and
/// stops listening to it once it has moved to the notification centre.
#[cfg(windows)]
fn shown(
    app: &AppHandle,
    message: Message,
    picture: Option<crate::thumb::MessagePicture>,
) -> Result<()> {
    use tauri_winrt_notification::{IconCrop, Toast};

    // Only an installed kilna is known to Windows by its own name.
    let built = std::env::current_exe().is_ok_and(|exe| {
        exe.parent()
            .is_some_and(|dir| dir.ends_with("target/debug") || dir.ends_with("target/release"))
    });
    let id = if built {
        Toast::POWERSHELL_APP_ID
    } else {
        &app.config().identifier
    };
    let mut toast = Toast::new(id)
        .title(&message.title)
        .text1(message.body.as_deref().unwrap_or_default());
    if let Some(picture) = picture {
        toast = if picture.wide {
            toast.hero(&picture.path, "")
        } else {
            toast.icon(&picture.path, IconCrop::Square, "")
        };
    }
    for button in &message.buttons {
        toast = toast.add_button(&button.label, &button.key);
    }
    let app = app.clone();
    toast
        .on_activated(move |button| {
            pressed(&app, message.id, button);
            Ok(())
        })
        .show()
        .map_err(|cause| crate::error::Error::Internal(format!("no notification: {cause}")))
}

#[cfg(not(windows))]
fn shown(
    app: &AppHandle,
    message: Message,
    picture: Option<crate::thumb::MessagePicture>,
) -> Result<()> {
    use tauri_plugin_notification::{Action, ActionType, NotificationExt};

    let kind = format!("message-{}", message.id);
    let actions = message
        .buttons
        .iter()
        .map(|button| Action::builder(&button.key, &button.label).build())
        .collect();
    let failed = |cause: tauri_plugin_notification::Error| {
        crate::error::Error::Internal(format!("no notification: {cause}"))
    };
    app.notification()
        .register_action_types(vec![ActionType::builder(&kind).actions(actions).build()])
        .map_err(failed)?;
    let mut said = app
        .notification()
        .builder()
        .id(message.id)
        .title(message.title)
        .action_type_id(kind);
    if let Some(body) = message.body {
        said = said.body(body);
    }
    if let Some(picture) = picture {
        said = said.icon(picture.path.to_string_lossy());
    }
    said.show().map_err(failed)
}

/// Hear the presses the notification plugin reports, where messages go through
/// it. Called once, at setup.
#[cfg(not(windows))]
pub fn listen(app: &AppHandle) {
    use tauri_plugin_notification::NotificationExt;
    let handle = app.clone();
    let _ = app.notification().on_action(move |performed| {
        let Some(notification) = performed.notification() else {
            return;
        };
        let button = Some(performed.action_id().to_owned()).filter(|key| key != "tap");
        pressed(&handle, notification.id(), button);
    });
}
