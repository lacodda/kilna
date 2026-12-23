//! A cloud kept by a plugin (v0.193, ADR 0113).
//!
//! A plugin whose manifest names a `storage` service answers six commands
//! through the ordinary `run` call, with `"target": "storage"`: `put` and
//! `get` move one file, `list` reads every file and folder under a folder,
//! `stat` reads one, `remove` deletes one, `cancel` calls off a transfer
//! kilna stopped. Each answers with `entries` - the cloud as it stands after
//! the command. A plugin may offer more, and names it in its manifest:
//! `picture` writes the picture the service keeps of a file, without the
//! file, and answers with it in `files` (v0.221); `move` takes a file to
//! other steps in the cloud, its bytes never coming down (v0.257); `prune`
//! takes away the folders that leaves empty (v1.25).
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

use super::{Outcome, Run, invoke_raw};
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

/// The storage command that brings a file's picture without the file, for a
/// plugin that offers it (v0.221).
pub const PICTURE: &str = "picture";

/// The storage command that moves a file in the cloud, for a plugin that
/// offers it (v0.257, ADR 0152).
pub const MOVE: &str = "move";

/// The storage command that takes away folders holding nothing, for a plugin
/// that offers it (v1.25, ADR 0183).
pub const PRUNE: &str = "prune";

/// Which picture of a file is asked for (v0.221).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Picture {
    /// A small one, for a tile: MEGA's is a square of 200 px.
    Thumb,
    /// One to look at: MEGA's is up to 1000 px on its longer side.
    Preview,
}

/// Whether `bytes` begin as a picture the window draws: a JPEG, a PNG or a
/// WebP.
fn is_picture(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xFF, 0xD8, 0xFF])
        || bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        || (bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP")
}

/// The first bytes of a file, enough to tell a picture by.
fn head_of(path: &Path) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut head = Vec::with_capacity(12);
    std::fs::File::open(path)
        .ok()?
        .take(12)
        .read_to_end(&mut head)
        .ok()?;
    Some(head)
}

/// Where a picture is written before it is taken: beside its place, so a
/// picture there already stays until the new one is read and found whole.
fn landing_of(local: &Path) -> std::path::PathBuf {
    let mut name = local.file_name().unwrap_or_default().to_owned();
    name.push(".part");
    local.with_file_name(name)
}

impl Keeper<'_> {
    fn call(&self, command: &str, subject: Value, run: Run<'_>) -> Result<Vec<Entry>> {
        Ok(self.outcome(command, subject, run)?.entries)
    }

    fn outcome(&self, command: &str, subject: Value, run: Run<'_>) -> Result<Outcome> {
        let call = Call {
            command,
            target: "storage",
            subject,
            settings: self.settings,
            language: self.language,
        };
        invoke_raw(self.path, &serde_json::to_vec(&call)?, run)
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

    /// Move the file at `from` to `to` in the cloud, without its bytes coming
    /// down (v0.257) - only of a plugin that offers [`MOVE`]. Said moved
    /// only when the cloud lists it at `to` with the size it had.
    pub fn move_file(&self, from: &str, to: &str, size: u64, run: Run<'_>) -> Result<Entry> {
        let to = remote_path(to);
        let entries = self.call(MOVE, json!({ "from": remote_path(from), "to": to }), run)?;
        let there = entries
            .into_iter()
            .find(|entry| !entry.folder && remote_path(&entry.path) == to);
        match there {
            Some(entry) if entry.size == Some(size) => Ok(entry),
            Some(entry) => Err(Error::refused("cloud.sizeDiffers")
                .param("path", to)
                .param("size", size)
                .param("there", entry.size.unwrap_or(0))),
            None => Err(Error::refused("cloud.notMoved").param("path", to)),
        }
    }

    /// Take away the folder `folder` when it holds nothing, and each one over
    /// it that this leaves empty, up to `above`, which stays (v1.25) - only
    /// of a plugin that offers [`PRUNE`]. How many went.
    pub fn prune(&self, folder: &str, above: &str, run: Run<'_>) -> Result<usize> {
        let below = format!("{}/", remote_path(above).trim_end_matches('/'));
        let entries = self.call(
            PRUNE,
            json!({ "remote": remote_path(folder), "above": remote_path(above) }),
            run,
        )?;
        Ok(entries
            .iter()
            .filter(|entry| entry.folder && remote_path(&entry.path).starts_with(&below))
            .count())
    }

    /// Write the picture the cloud keeps of `remote` to `local`, without the
    /// file itself (v0.221) - only of a plugin that offers [`PICTURE`].
    /// Whether there is one: a file the service keeps no picture of, a
    /// sound or a text, is answered with no file, and that is no failure.
    ///
    /// The plugin writes beside `local`, and its picture takes `local` only
    /// once kilna has read it there as a picture the window draws: a name
    /// in the answer with nothing at it, or something that is no picture,
    /// is refused, and a picture kept at `local` before stays.
    pub fn picture(&self, remote: &str, size: Picture, local: &Path, run: Run<'_>) -> Result<bool> {
        let landing = landing_of(local);
        let _ = std::fs::remove_file(&landing);
        let outcome = self.outcome(
            PICTURE,
            json!({ "remote": remote_path(remote), "size": size, "local": landing }),
            run,
        );
        let taken = outcome.and_then(|outcome| {
            let named = outcome
                .files
                .iter()
                .any(|file| crate::folder::same_place(Path::new(file), &landing));
            if !named {
                return Ok(false);
            }
            if !head_of(&landing).is_some_and(|head| is_picture(&head)) {
                return Err(Error::refused("cloud.noPicture").param("path", remote_path(remote)));
            }
            std::fs::rename(&landing, local)?;
            Ok(true)
        });
        if !matches!(taken, Ok(true)) {
            let _ = std::fs::remove_file(&landing);
        }
        taken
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

    /// A storage command against a fake plugin, run again while its script
    /// is still "Text file busy": on Unix a test spawning a process in
    /// parallel can hold the write descriptor of a script another test has
    /// just written, and executing it in that window answers ETXTBSY - see
    /// `plugin::tests::discovered`. Retried on that error alone, so a real
    /// refusal still fails the test.
    fn unbusy<T>(mut run: impl FnMut() -> Result<T>) -> Result<T> {
        let mut attempt = run();
        for _ in 0..50 {
            match &attempt {
                Err(error) if error.to_string().contains("Text file busy") => {
                    std::thread::sleep(Duration::from_millis(20));
                    attempt = run();
                }
                _ => break,
            }
        }
        attempt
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
        let refused = unbusy(|| {
            keeper.get(
                "/Channels/Dawn Chorus/take.wav",
                &local,
                6,
                Run {
                    limit: Duration::from_millis(if by_hand { 30_000 } else { 400 }),
                    cancel: &cancel,
                    on_progress: &mut |_| {},
                },
            )
        })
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
        let sent = unbusy(|| {
            keeper.put(
                Path::new("take.wav"),
                "Channels/Dawn Chorus/take.wav",
                6,
                Run {
                    limit: Duration::from_secs(30),
                    cancel: &cancel,
                    on_progress: &mut |_| {},
                },
            )
        });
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

    fn move_with(reply: &str) -> (Result<Entry>, String) {
        let dir = tempfile::tempdir().unwrap();
        let (path, handed) = scripted(dir.path(), reply);
        let settings = Map::new();
        let keeper = Keeper {
            path: &path,
            settings: &settings,
            language: None,
        };
        let cancel = AtomicBool::new(false);
        let moved = unbusy(|| {
            keeper.move_file(
                "Channels/Dawn Chorus/take.wav",
                "/Channels/Dawn Chorus/takes//take.wav",
                6,
                Run {
                    limit: Duration::from_secs(30),
                    cancel: &cancel,
                    on_progress: &mut |_| {},
                },
            )
        });
        (moved, std::fs::read_to_string(handed).unwrap_or_default())
    }

    /// A move is handed both places as the protocol writes them, and taken
    /// only when the cloud lists the file at the new one, of its size
    /// (v0.257).
    #[test]
    fn a_file_moved_is_moved_only_where_the_cloud_lists_it() {
        let (moved, handed) =
            move_with(r#"{"entries":[{"path":"/Channels/Dawn Chorus/takes/take.wav","size":6}]}"#);
        assert_eq!(moved.unwrap().size, Some(6));
        let handed: Value = serde_json::from_str(handed.trim()).unwrap();
        assert_eq!(handed["command"], "move");
        assert_eq!(handed["target"], "storage");
        assert_eq!(handed["subject"]["from"], "/Channels/Dawn Chorus/take.wav");
        assert_eq!(
            handed["subject"]["to"],
            "/Channels/Dawn Chorus/takes/take.wav"
        );

        let (still, _) =
            move_with(r#"{"entries":[{"path":"/Channels/Dawn Chorus/take.wav","size":6}]}"#);
        assert_eq!(
            still.unwrap_err().refusal().map(|r| r.code),
            Some("cloud.notMoved")
        );
        let (other, _) =
            move_with(r#"{"entries":[{"path":"/Channels/Dawn Chorus/takes/take.wav","size":2}]}"#);
        assert_eq!(
            other.unwrap_err().refusal().map(|r| r.code),
            Some("cloud.sizeDiffers")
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

    /// A storage plugin asked for a picture: it writes down what it was
    /// handed, copies `drawn` - when there is one - to where kilna asked,
    /// and answers with `reply`.
    fn picturing(
        dir: &Path,
        drawn: Option<&Path>,
        landing: &Path,
        reply: &str,
    ) -> (PathBuf, PathBuf) {
        let handed = dir.join("handed.json");
        let answer = dir.join("reply.json");
        std::fs::write(&answer, reply).unwrap();
        #[cfg(windows)]
        let path = {
            let path = dir.join("kilna-plugin-cloud.cmd");
            let copy = drawn.map_or_else(String::new, |drawn| {
                format!(
                    "copy /y \"{}\" \"{}\" >nul\r\n",
                    drawn.display(),
                    landing.display()
                )
            });
            std::fs::write(
                &path,
                format!(
                    "@echo off\r\nfindstr \"^\" > \"{}\"\r\n{copy}type \"{}\"\r\n",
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
            let copy = drawn.map_or_else(String::new, |drawn| {
                format!("cp '{}' '{}'\n", drawn.display(), landing.display())
            });
            std::fs::write(
                &path,
                format!(
                    "#!/bin/sh\ncat > '{}'\n{copy}cat '{}'\n",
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

    /// Ask for the thumbnail of a picture, kept at a place where a picture
    /// of it lies already; the plugin draws `drawn` and says `files`.
    fn picture_with(drawn: Option<&[u8]>, named: bool) -> (Result<bool>, Value, Vec<u8>, bool) {
        let dir = tempfile::tempdir().unwrap();
        let local = dir.path().join("cloud").join("raven.jpg");
        std::fs::create_dir_all(local.parent().unwrap()).unwrap();
        std::fs::write(&local, b"\xFF\xD8\xFF the picture before").unwrap();
        let landing = landing_of(&local);
        let source = drawn.map(|bytes| {
            let source = dir.path().join("drawn.bin");
            std::fs::write(&source, bytes).unwrap();
            source
        });
        let reply = if named {
            json!({ "files": [landing] }).to_string()
        } else {
            "{}".to_owned()
        };
        let (path, handed) = picturing(dir.path(), source.as_deref(), &landing, &reply);
        let settings = Map::new();
        let keeper = Keeper {
            path: &path,
            settings: &settings,
            language: None,
        };
        let cancel = AtomicBool::new(false);
        let got = unbusy(|| {
            keeper.picture(
                "/Channels/Dawn Chorus/v1/scenes/raven.png",
                Picture::Thumb,
                &local,
                Run {
                    limit: Duration::from_secs(30),
                    cancel: &cancel,
                    on_progress: &mut |_| {},
                },
            )
        });
        let handed = serde_json::from_str(std::fs::read_to_string(handed).unwrap().trim()).unwrap();
        (
            got,
            handed,
            std::fs::read(&local).unwrap(),
            landing.exists(),
        )
    }

    /// Only folders under the one that stays are counted: what else an answer
    /// names was never asked to go.
    #[test]
    fn the_folders_taken_away_are_counted_under_the_one_that_stays() {
        let dir = tempfile::tempdir().unwrap();
        let (path, handed) = scripted(
            dir.path(),
            r#"{"entries":[{"path":"/Channels/Dusk/v1/old","folder":true},{"path":"/Channels/Dusk/v1","folder":true},{"path":"/Channels/Dusk","folder":true},{"path":"/Channels/Dusk/a.wav","size":1}]}"#,
        );
        let settings = Map::new();
        let keeper = Keeper {
            path: &path,
            settings: &settings,
            language: None,
        };
        let cancel = AtomicBool::new(false);
        let taken = unbusy(|| {
            keeper.prune(
                "Channels/Dusk/v1/old",
                "/Channels/Dusk/",
                Run {
                    limit: Duration::from_secs(30),
                    cancel: &cancel,
                    on_progress: &mut |_| {},
                },
            )
        });
        assert_eq!(taken.unwrap(), 2);
        let handed: Value =
            serde_json::from_str(std::fs::read_to_string(handed).unwrap().trim()).unwrap();
        assert_eq!(handed["command"], "prune");
        assert_eq!(
            handed["subject"],
            json!({ "remote": "/Channels/Dusk/v1/old", "above": "/Channels/Dusk" })
        );
    }

    #[test]
    fn a_picture_the_cloud_keeps_takes_its_place() {
        let jpeg = b"\xFF\xD8\xFF\xE0 a raven";
        let (got, handed, kept, left) = picture_with(Some(jpeg), true);

        assert!(got.unwrap());
        assert_eq!(kept, jpeg);
        assert!(!left, "the picture stays under kilna's working name");
        assert_eq!(handed["command"], "picture");
        assert_eq!(handed["target"], "storage");
        assert_eq!(
            handed["subject"]["remote"],
            "/Channels/Dawn Chorus/v1/scenes/raven.png"
        );
        assert_eq!(handed["subject"]["size"], "thumb");
        assert!(
            handed["subject"]["local"]
                .as_str()
                .unwrap()
                .ends_with("raven.jpg.part")
        );
    }

    /// A file the service keeps no picture of is no failure, and the
    /// picture kept before stays.
    #[test]
    fn a_file_without_a_picture_is_answered_with_none() {
        let (got, _, kept, left) = picture_with(None, false);

        assert!(!got.unwrap());
        assert_eq!(kept, b"\xFF\xD8\xFF the picture before");
        assert!(!left);
    }

    /// A picture is taken only as one the window draws, read where the
    /// plugin says it wrote it - never on its word.
    #[test]
    fn a_picture_named_but_not_drawn_is_refused() {
        let (text, _, kept, left) = picture_with(Some(b"Failed to get thumbnail"), true);
        assert_eq!(
            text.unwrap_err().refusal().map(|r| r.code),
            Some("cloud.noPicture")
        );
        assert_eq!(kept, b"\xFF\xD8\xFF the picture before");
        assert!(!left, "what is no picture is taken away");

        let (nothing, _, kept, _) = picture_with(None, true);
        assert_eq!(
            nothing.unwrap_err().refusal().map(|r| r.code),
            Some("cloud.noPicture")
        );
        assert_eq!(kept, b"\xFF\xD8\xFF the picture before");
    }

    #[test]
    fn a_picture_is_told_by_its_first_bytes() {
        assert!(is_picture(b"\xFF\xD8\xFF\xE0"));
        assert!(is_picture(b"\x89PNG\r\n\x1a\n...."));
        assert!(is_picture(b"RIFF\x10\0\0\0WEBPVP8 "));
        assert!(!is_picture(b"RIFF\x10\0\0\0WAVEfmt "));
        assert!(!is_picture(b"<html>"));
        assert!(!is_picture(b""));
    }

    #[test]
    fn a_transfer_is_allowed_time_by_its_size() {
        assert_eq!(allowance(0), Duration::from_secs(600));
        let five_gigabytes = 5 * 1024 * 1024 * 1024;
        assert_eq!(allowance(five_gigabytes), Duration::from_secs(600 + 20_480));
    }
}
