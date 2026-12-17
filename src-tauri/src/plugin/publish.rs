//! A release put out by a plugin (v0.224, ADR 0124).
//!
//! A plugin whose manifest names a `publish` platform answers `publish`
//! through the ordinary `run` call, with `"target": "publish"`. It is handed
//! the release as the outgoing step shows it - its file, its cover, its
//! fields, the moment it goes out as an instant in UTC, its earlier meta -
//! and answers with `released`: the link the platform gave back, and the day
//! it is out, none for one booked to go out later. A plugin may offer more,
//! and names it in its manifest: `sign_in` signs a person in to the platform
//! for the open space, `check` says which account the open space is signed
//! in as, both answering with `account`.
//!
//! Every call is handed two folders of the plugin's own on this machine:
//! `machine`, for what it keeps for every space - an allowance the platform
//! counts over all of them - and `space`, for what it keeps for the open
//! space alone - its sign-in. Neither is in the space's folder: a sign-in is
//! a secret, and a space's folder is copied and moved (ADR 0077). A plugin
//! keeps each space's sign-in apart by keeping it where it is told to.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::Result;

/// The command that puts a release out.
pub const PUBLISH: &str = "publish";

/// The command that signs a person in to the platform for the open space.
pub const SIGN_IN: &str = "sign_in";

/// The command that says which account the open space is signed in as.
pub const CHECK: &str = "check";

/// How long a `sign_in` may take: a person signs in, in a browser.
pub const SIGNING_IN: Duration = Duration::from_secs(600);

/// How long a `check` may take.
pub const CHECKING: Duration = Duration::from_secs(120);

/// How long a platform may take in a file after it has its bytes: a short's
/// own cover is set only once the platform has processed its video.
const TAKING_IN: Duration = Duration::from_secs(600);

/// Where a release went out, as the plugin says it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(rename = "PublishedAt")]
pub struct Released {
    /// The link the platform gave back.
    pub url: String,
    /// The day it is out, `YYYY-MM-DD`. None for one booked to go out
    /// later: only its link is kept, and the window marks it out when its
    /// moment comes (ADR 0099).
    #[serde(default)]
    #[ts(optional)]
    pub out_on: Option<String>,
}

/// A publishing plugin's own folders on this machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Folders {
    /// What it keeps for every space.
    pub machine: PathBuf,
    /// What it keeps for the open space alone.
    pub space: PathBuf,
}

impl Folders {
    /// The folders of `executable` under `app_dir` for the space `space_id`,
    /// made where they are missing.
    pub fn of(app_dir: &Path, executable: &str, space_id: &str) -> Result<Self> {
        let machine = app_dir.join("plugin-data").join(executable);
        let space = machine.join("spaces").join(space_id);
        std::fs::create_dir_all(&space)?;
        Ok(Self { machine, space })
    }
}

/// What a publishing command is handed: the shape of a command run on a
/// row, so one reader of stdin serves both, and the plugin's folders.
#[derive(Debug, Serialize)]
struct Call<'a> {
    command: &'a str,
    target: &'static str,
    subject: Value,
    settings: &'a Map<String, Value>,
    folders: &'a Folders,
    #[serde(skip_serializing_if = "Option::is_none")]
    language: Option<&'a str>,
}

/// A publishing command, written out as the plugin reads it.
pub fn payload(
    command: &str,
    subject: Value,
    settings: &Map<String, Value>,
    folders: &Folders,
    language: Option<&str>,
) -> Result<Vec<u8>> {
    Ok(serde_json::to_vec(&Call {
        command,
        target: "publish",
        subject,
        settings,
        folders,
        language,
    })?)
}

/// How long a `publish` of a file of `size` bytes may take: what sending
/// it may take, and the time the platform takes it in.
pub fn allowance(size: u64) -> Duration {
    super::storage::allowance(size) + TAKING_IN
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn each_space_has_a_folder_of_its_own_inside_the_plugins() {
        let dir = tempfile::tempdir().unwrap();
        let one = Folders::of(dir.path(), "kilna-plugin-demo", "studio").unwrap();
        let two = Folders::of(dir.path(), "kilna-plugin-demo", "second").unwrap();

        assert_eq!(one.machine, two.machine);
        assert_ne!(one.space, two.space);
        assert!(one.space.is_dir() && two.space.is_dir());
        assert!(one.space.starts_with(&one.machine));
    }

    #[test]
    fn a_call_names_its_target_and_folders() {
        let dir = tempfile::tempdir().unwrap();
        let folders = Folders::of(dir.path(), "kilna-plugin-demo", "studio").unwrap();
        let written = payload(
            PUBLISH,
            json!({ "file": "a.mp4" }),
            &Map::new(),
            &folders,
            Some("en"),
        )
        .unwrap();
        let read: Value = serde_json::from_slice(&written).unwrap();

        assert_eq!(read["target"], "publish");
        assert_eq!(read["command"], "publish");
        assert_eq!(read["subject"]["file"], "a.mp4");
        assert_eq!(read["language"], "en");
        assert_eq!(read["folders"]["space"], json!(folders.space));
    }

    #[test]
    fn a_release_booked_for_later_says_no_day() {
        let booked: Released =
            serde_json::from_value(json!({ "url": "https://x.test/v/1" })).unwrap();
        let out: Released =
            serde_json::from_value(json!({ "url": "https://x.test/v/2", "out_on": "2026-12-17" }))
                .unwrap();

        assert_eq!(booked.out_on, None);
        assert_eq!(out.out_on.as_deref(), Some("2026-12-17"));
    }

    #[test]
    fn a_big_file_is_given_longer() {
        assert!(allowance(1_000_000_000) > allowance(1_000));
        assert!(allowance(0) >= Duration::from_secs(1200));
    }
}
