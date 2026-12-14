//! A cloud kept by a plugin (v0.193, ADR 0113).
//!
//! A plugin whose manifest names a `storage` service answers six commands
//! through the ordinary `run` call, with `"target": "storage"`: `put` and
//! `get` move one file, `list` reads every file and folder under a folder,
//! `stat` reads one, `remove` deletes one, `cancel` calls off a transfer
//! kilna stopped. Each answers with `entries` - the cloud as it stands after
//! the command.
//!
//! Nothing it says is taken on its word: a file sent is sent when the entry
//! it answers with has the size of the file, and a file fetched when the file
//! on the disk has the size asked for. Cloud clients report uploads done that
//! never happened, so the size is read back every time.
//!
//! A `put` or a `get` stopped before it is done - by hand, or by the clock -
//! is followed by a `cancel` naming it: a service that moves files in a
//! server of its own goes on moving them once the plugin that asked is gone,
//! and only the plugin knows how to tell it to stop.

use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use unicode_normalization::UnicodeNormalization;

use super::{Run, invoke_raw};
use crate::error::{Error, Result};

/// One thing a cloud holds: a file with its size, or a folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(rename = "CloudEntry")]
pub struct Entry {
    /// Its whole path in the cloud: absolute, `/` between the steps.
    pub path: String,
    /// The bytes it holds; none for a folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub size: Option<u64>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub folder: bool,
}

/// What a storage command is handed, beside its subject: the same shape as a
/// command run on a work, so one reader of stdin serves both.
#[derive(Debug, Serialize)]
struct Call<'a> {
    command: &'a str,
    target: &'static str,
    subject: Value,
    settings: &'a Map<String, Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    language: Option<&'a str>,
}

/// A storage plugin, ready to be called: where it is and what it is handed.
pub struct Keeper<'a> {
    pub path: &'a Path,
    pub settings: &'a Map<String, Value>,
    pub language: Option<&'a str>,
}

/// A cloud path as the protocol writes it: from the top, `/` between steps,
/// no step empty, in composed form - the form a cloud keeps a name in, and
/// the only one a lookup finds.
pub fn remote_path(path: &str) -> String {
    let steps: Vec<String> = path
        .split(['/', '\\'])
        .filter(|step| !step.is_empty())
        .map(|step| step.nfc().collect())
        .collect();
    format!("/{}", steps.join("/"))
}

/// How long a transfer of `size` bytes may take: ten minutes for the
/// asking, and a quarter of a megabyte a second for the bytes - slow enough
/// for a poor uplink, so a stop by the clock means something is wrong.
pub fn allowance(size: u64) -> Duration {
    const FLOOR: u64 = 600;
    const BYTES_A_SECOND: u64 = 256 * 1024;
    Duration::from_secs(FLOOR + size / BYTES_A_SECOND)
}

/// How long a `list`, a `stat` or a `remove` may take.
const ASKING: Duration = Duration::from_secs(600);

/// How long the `cancel` after a stopped transfer may take.
const CALLING_OFF: Duration = Duration::from_secs(60);

impl Keeper<'_> {
    fn call(&self, command: &str, subject: Value, run: Run<'_>) -> Result<Vec<Entry>> {
        let call = Call {
            command,
            target: "storage",
            subject,
            settings: self.settings,
            language: self.language,
        };
        let outcome = invoke_raw(self.path, &serde_json::to_vec(&call)?, run)?;
        Ok(outcome.entries)
    }

    /// A call that moves a file: one stopped before it is done is called off
    /// with the plugin as well, once, and whatever that answers changes
    /// nothing of what the stop said.
    fn moving(&self, command: &str, subject: Value, run: Run<'_>) -> Result<Vec<Entry>> {
        let moved = self.call(command, subject.clone(), run);
        let stopped = moved
            .as_ref()
            .err()
            .and_then(Error::refusal)
            .is_some_and(|refusal| matches!(refusal.code, "plugin.cancelled" | "plugin.timedOut"));
        if stopped {
            let still = std::sync::atomic::AtomicBool::new(false);
            let _ = self.call(
                "cancel",
                json!({ "command": command, "subject": subject }),
                Run {
                    limit: CALLING_OFF,
                    cancel: &still,
                    on_progress: &mut |_| {},
                },
            );
        }
        moved
    }

    /// Send a file to `remote`, and say it is there only when the cloud says
    /// so with its size.
    pub fn put(&self, local: &Path, remote: &str, size: u64, run: Run<'_>) -> Result<Entry> {
        let remote = remote_path(remote);
        let entries = self.moving(
            "put",
            json!({ "local": local, "remote": remote, "size": size }),
            run,
        )?;
        let there = entries
            .into_iter()
            .find(|entry| !entry.folder && remote_path(&entry.path) == remote);
        match there {
            Some(entry) if entry.size == Some(size) => Ok(entry),
            Some(entry) => Err(Error::refused("cloud.sizeDiffers")
                .param("path", remote)
                .param("size", size)
                .param("there", entry.size.unwrap_or(0))),
            None => Err(Error::refused("cloud.notThere").param("path", remote)),
        }
    }

    /// Fetch `remote` to `local`, and say it is here only when the file on
    /// the disk has the size the cloud gave.
    pub fn get(&self, remote: &str, local: &Path, size: u64, run: Run<'_>) -> Result<()> {
        let remote = remote_path(remote);
        self.moving(
            "get",
            json!({ "remote": remote, "local": local, "size": size }),
            run,
        )?;
        let here = std::fs::metadata(local).map(|meta| meta.len()).ok();
        match here {
            Some(here) if here == size => Ok(()),
            Some(here) => Err(Error::refused("cloud.sizeDiffers")
                .param("path", local.to_string_lossy().into_owned())
                .param("size", size)
                .param("there", here)),
            None => {
                Err(Error::refused("cloud.notHere")
                    .param("path", local.to_string_lossy().into_owned()))
            }
        }
    }

    /// Every file and folder under `remote`, at every depth. A folder the
    /// cloud does not have holds nothing.
    pub fn list(&self, remote: &str, run: Run<'_>) -> Result<Vec<Entry>> {
        let remote = remote_path(remote);
        let below = format!("{}/", remote.trim_end_matches('/'));
        let entries = self.call("list", json!({ "remote": remote }), run)?;
        Ok(entries
            .into_iter()
            .map(|entry| Entry {
                path: remote_path(&entry.path),
                ..entry
            })
            .filter(|entry| entry.path.starts_with(&below))
            .collect())
    }

    /// The one entry at `remote`, when the cloud has it.
    pub fn stat(&self, remote: &str, run: Run<'_>) -> Result<Option<Entry>> {
        let remote = remote_path(remote);
        let entries = self.call("stat", json!({ "remote": remote }), run)?;
        Ok(entries
            .into_iter()
            .find(|entry| remote_path(&entry.path) == remote))
    }

    /// Delete `remote` - into the service's bin, when it keeps one.
    pub fn remove(&self, remote: &str, run: Run<'_>) -> Result<()> {
        self.call("remove", json!({ "remote": remote_path(remote) }), run)?;
        Ok(())
    }
}

/// How long a call that moves no file may take.
pub fn asking() -> Duration {
    ASKING
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::atomic::AtomicBool;

    use super::*;

    /// A storage plugin that writes down what it was handed and answers
    /// with `reply`, whatever it was asked.
    fn scripted(dir: &Path, reply: &str) -> (PathBuf, PathBuf) {
        let handed = dir.join("handed.json");
        let answer = dir.join("reply.json");
        std::fs::write(&answer, reply).unwrap();
        #[cfg(windows)]
        let path = {
            let path = dir.join("kilna-plugin-cloud.cmd");
            std::fs::write(
                &path,
                format!(
                    "@echo off\r\nfindstr \"^\" > \"{}\"\r\ntype \"{}\"\r\n",
                    handed.display(),
                    answer.display()
                ),
            )
            .unwrap();
            path
        };
        #[cfg(not(windows))]
        let path = {
            use std::os::unix::fs::PermissionsExt;
            let path = dir.join("kilna-plugin-cloud");
            std::fs::write(
                &path,
                format!(
                    "#!/bin/sh\ncat > '{}'\ncat '{}'\n",
                    handed.display(),
                    answer.display()
                ),
            )
            .unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            path
        };
        (path, handed)
    }

    /// A storage plugin that writes down what it was handed and answers with
    /// `reply` - after five seconds, unless it is asked to `cancel`: a
    /// transfer long enough to be stopped.
    fn lingering(dir: &Path, reply: &str) -> (PathBuf, PathBuf) {
        let handed = dir.join("handed.json");
        let answer = dir.join("reply.json");
        std::fs::write(&answer, reply).unwrap();
        #[cfg(windows)]
        let path = {
            let path = dir.join("kilna-plugin-cloud.cmd");
            std::fs::write(
                &path,
                format!(
                    "@echo off\r\nfindstr \"^\" > \"{handed}\"\r\nfindstr /c:\"\\\"cancel\\\"\" \"{handed}\" >nul || ping -n 6 127.0.0.1 >nul\r\ntype \"{answer}\"\r\n",
                    handed = handed.display(),
                    answer = answer.display()
                ),
            )
            .unwrap();
            path
        };
        #[cfg(not(windows))]
        let path = {
            use std::os::unix::fs::PermissionsExt;
            let path = dir.join("kilna-plugin-cloud");
            std::fs::write(
                &path,
                format!(
                    "#!/bin/sh\ncat > '{handed}'\ngrep -q '\"cancel\"' '{handed}' || sleep 5\ncat '{answer}'\n",
                    handed = handed.display(),
                    answer = answer.display()
                ),
            )
            .unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            path
        };
        (path, handed)
    }

    /// A `get` that is stopped, by hand or by the clock: what it refused
    /// with, and what the plugin was handed last.
    fn stopped_get(by_hand: bool) -> (Error, Value) {
        let dir = tempfile::tempdir().unwrap();
        let (path, handed) = lingering(dir.path(), "{}");
        let settings = Map::new();
        let keeper = Keeper {
            path: &path,
            settings: &settings,
            language: None,
        };
        let cancel = AtomicBool::new(by_hand);
        let local = dir.path().join("take.wav.part");
        let refused = keeper
            .get(
                "/Channels/Dawn Chorus/take.wav",
                &local,
                6,
                Run {
                    limit: Duration::from_millis(if by_hand { 30_000 } else { 400 }),
                    cancel: &cancel,
                    on_progress: &mut |_| {},
                },
            )
            .expect_err("a stopped transfer is no transfer");
        let last = serde_json::from_str(&std::fs::read_to_string(handed).unwrap()).unwrap();
        (refused, last)
    }

    #[test]
    fn a_transfer_stopped_by_hand_is_called_off_with_the_plugin() {
        let (refused, last) = stopped_get(true);
        assert_eq!(refused.refusal().map(|r| r.code), Some("plugin.cancelled"));
        assert_eq!(last["command"], "cancel");
        assert_eq!(last["target"], "storage");
        assert_eq!(last["subject"]["command"], "get");
        assert_eq!(
            last["subject"]["subject"]["remote"],
            "/Channels/Dawn Chorus/take.wav"
        );
        assert_eq!(last["subject"]["subject"]["size"], 6);
    }

    #[test]
    fn a_transfer_stopped_by_the_clock_is_called_off_too() {
        let (refused, last) = stopped_get(false);
        assert_eq!(refused.refusal().map(|r| r.code), Some("plugin.timedOut"));
        assert_eq!(last["command"], "cancel");
        assert_eq!(last["subject"]["command"], "get");
    }

    fn put_with(reply: &str) -> (Result<Entry>, String) {
        let dir = tempfile::tempdir().unwrap();
        let (path, handed) = scripted(dir.path(), reply);
        let settings = Map::new();
        let keeper = Keeper {
            path: &path,
            settings: &settings,
            language: Some("ru"),
        };
        let cancel = AtomicBool::new(false);
        let sent = keeper.put(
            Path::new("take.wav"),
            "Channels/Dawn Chorus/take.wav",
            6,
            Run {
                limit: Duration::from_secs(30),
                cancel: &cancel,
                on_progress: &mut |_| {},
            },
        );
        (sent, std::fs::read_to_string(handed).unwrap_or_default())
    }

    #[test]
    fn a_storage_command_is_handed_as_any_command_is() {
        let (sent, handed) =
            put_with(r#"{"entries":[{"path":"/Channels/Dawn Chorus/take.wav","size":6}]}"#);

        assert_eq!(sent.unwrap().size, Some(6));
        let handed: Value = serde_json::from_str(handed.trim()).unwrap();
        assert_eq!(handed["command"], "put");
        assert_eq!(handed["target"], "storage");
        assert_eq!(
            handed["subject"]["remote"],
            "/Channels/Dawn Chorus/take.wav"
        );
        assert_eq!(handed["subject"]["size"], 6);
        assert_eq!(handed["language"], "ru");
    }

    /// A plugin's word that a file went up is taken only with the size of
    /// the file sent.
    #[test]
    fn a_file_sent_is_sent_only_at_its_size() {
        let (other, _) =
            put_with(r#"{"entries":[{"path":"/Channels/Dawn Chorus/take.wav","size":5}]}"#);
        assert_eq!(
            other.unwrap_err().refusal().map(|r| r.code),
            Some("cloud.sizeDiffers")
        );

        let (silent, _) = put_with(r#"{"message":"uploaded"}"#);
        assert_eq!(
            silent.unwrap_err().refusal().map(|r| r.code),
            Some("cloud.notThere")
        );
    }

    #[test]
    fn a_remote_path_is_from_the_top_with_one_slash_between_steps() {
        assert_eq!(remote_path("Channels/Dusk"), "/Channels/Dusk");
        assert_eq!(remote_path("/Channels//Dusk/"), "/Channels/Dusk");
        assert_eq!(remote_path("\\Channels\\Dusk"), "/Channels/Dusk");
    }

    /// A name typed on one system and read on another comes in either form
    /// of a letter with a mark; the cloud finds only the composed one.
    #[test]
    fn a_remote_path_is_composed() {
        let decomposed = "/Channels/Neslu\u{0447}a\u{0306}inye";
        assert_eq!(
            remote_path(decomposed),
            "/Channels/Neslu\u{0447}\u{0103}inye"
        );
        let short_i = "/\u{0438}\u{0306}";
        assert_eq!(remote_path(short_i), "/\u{0439}");
    }

    #[test]
    fn a_transfer_is_allowed_time_by_its_size() {
        assert_eq!(allowance(0), Duration::from_secs(600));
        let five_gigabytes = 5 * 1024 * 1024 * 1024;
        assert_eq!(allowance(five_gigabytes), Duration::from_secs(600 + 20_480));
    }
}
