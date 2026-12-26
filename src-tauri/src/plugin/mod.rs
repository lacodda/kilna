pub mod found;
pub mod manifest;
pub mod publish;
pub mod settings;
pub mod storage;

pub use found::Found;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[cfg(unix)]
use process_wrap::std::ProcessGroup;
use process_wrap::std::{ChildWrapper, CommandWrap};
#[cfg(windows)]
use process_wrap::std::{CreationFlags, JobObject};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::{Error, Reason, Result};
use manifest::{Manifest, PREFIX, PROTOCOL_VERSION, Plugin, Target};

/// Where kilna looks for plugins, in order.
///
/// Following the line's convention: an external executable named by prefix,
/// found on the PATH or in the workspace's own plugins directory. No dynamic
/// libraries — Rust has no stable ABI — and no sandboxed runtime, because the
/// integrations plugins exist for are exactly the ones a sandbox forbids.
pub fn search_paths(app_data_dir: &Path) -> Vec<PathBuf> {
    let mut paths = vec![app_data_dir.join("plugins")];

    if let Some(system) = std::env::var_os("PATH") {
        paths.extend(std::env::split_paths(&system));
    }

    paths
}

/// Everything installed, usable or not.
///
/// A plugin that fails to describe itself is still listed, with the reason —
/// an integration that silently does not appear is indistinguishable from one
/// that was never installed.
///
/// Each is asked at the same time as the rest: the list takes as long as the
/// slowest of them rather than all of them together, so one that does not answer
/// costs its limit once.
pub fn discover(app_data_dir: &Path) -> Vec<Plugin> {
    let installed = installed(app_data_dir);
    let mut found: Vec<Plugin> = std::thread::scope(|scope| {
        let asking: Vec<_> = installed
            .iter()
            .map(|(name, path)| (name, path, scope.spawn(move || describe(path, name))))
            .collect();
        asking
            .into_iter()
            .map(|(name, path, asked)| {
                asked.join().unwrap_or_else(|_| Plugin {
                    executable: name.clone(),
                    path: path.display().to_string(),
                    manifest: None,
                    usable: false,
                    reason: Some(Reason::of("plugins.why.askFailed")),
                    enabled: true,
                    settings: Map::new(),
                })
            })
            .collect()
    });

    found.sort_by(|a, b| a.executable.cmp(&b.executable));
    found
}

/// One plugin by its name, as [`discover`] would find it, and none of the others
/// started: running a command must not wait on a plugin it is not about.
pub fn find(app_data_dir: &Path, executable: &str) -> Option<Plugin> {
    installed(app_data_dir)
        .into_iter()
        .find(|(name, _)| name == executable)
        .map(|(name, path)| describe(&path, &name))
}

/// The plugins on this machine, by name and path, none of them started. The first
/// copy on the path wins, as with any other command.
fn installed(app_data_dir: &Path) -> Vec<(String, PathBuf)> {
    let mut found: Vec<(String, PathBuf)> = Vec::new();
    for directory in search_paths(app_data_dir) {
        let Ok(entries) = std::fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries.filter_map(std::result::Result::ok) {
            // The prefix first: a directory on the PATH may hold thousands of
            // files, and asking about each of them is the slow part.
            if !entry.file_name().to_string_lossy().starts_with(PREFIX) {
                continue;
            }
            let path = entry.path();
            let Some(name) = executable_name(&path) else {
                continue;
            };
            if !found.iter().any(|(known, _)| *known == name) {
                found.push((name, path));
            }
        }
    }
    found
}

/// How long a plugin may take to say what it is. Asked of every plugin each
/// time the list is read, so one that never answers must not hold the rest.
const DESCRIBE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

/// Ask a plugin what it is.
fn describe(path: &Path, name: &str) -> Plugin {
    let language = crate::naming::window_language();
    describe_within(path, name, language.as_deref(), DESCRIBE_TIMEOUT)
}

/// What a plugin finds the window's language under in its environment, when it
/// is asked what it is and when it runs (v1.40, ADR 0216). An environment
/// rather than an argument: a plugin that knows nothing of it answers as it
/// always did, where one more argument would have been refused by some.
pub const LANGUAGE_VARIABLE: &str = "KILNA_LANGUAGE";

fn describe_within(
    path: &Path,
    name: &str,
    language: Option<&str>,
    limit: std::time::Duration,
) -> Plugin {
    let base = Plugin {
        executable: name.to_owned(),
        path: path.display().to_string(),
        manifest: None,
        usable: false,
        reason: None,
        enabled: true,
        settings: Map::new(),
    };

    let mut ask = command(path);
    speaking(&mut ask, language);
    ask.arg("--manifest")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let child = match grouped(ask).spawn() {
        Ok(child) => child,
        Err(error) => {
            return Plugin {
                reason: Some(Reason::of("plugins.why.notRun").param("cause", error.to_string())),
                ..base
            };
        }
    };
    let never = std::sync::atomic::AtomicBool::new(false);
    let output = match wait_within(child, limit, &never, &mut |_| {}) {
        Ok(output) => output,
        Err(_) => {
            return Plugin {
                reason: Some(Reason::of("plugins.why.silent").param("seconds", limit.as_secs())),
                ..base
            };
        }
    };

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Plugin {
            // What a plugin wrote as it refused is its own words, in its own
            // language: passed on as said.
            reason: Some(if stderr.trim().is_empty() {
                Reason::of("plugins.why.refused")
            } else {
                Reason::of("plugins.why.said").param("said", stderr.trim())
            }),
            ..base
        };
    }

    let manifest: Manifest = match serde_json::from_slice(&output.stdout) {
        Ok(manifest) => manifest,
        Err(error) => {
            return Plugin {
                reason: Some(
                    Reason::of("plugins.why.badManifest").param("cause", error.to_string()),
                ),
                ..base
            };
        }
    };

    if manifest.protocol_version != PROTOCOL_VERSION {
        return Plugin {
            reason: Some(
                Reason::of("plugins.why.protocol")
                    .param("theirs", manifest.protocol_version)
                    .param("ours", PROTOCOL_VERSION),
            ),
            manifest: Some(manifest),
            ..base
        };
    }

    if let Some(fault) = manifest.fault() {
        return Plugin {
            reason: Some(fault),
            manifest: Some(manifest),
            ..base
        };
    }

    Plugin {
        manifest: Some(manifest),
        usable: true,
        ..base
    }
}

/// What a plugin is given when a command runs.
#[derive(Debug, Clone, Serialize)]
pub struct Invocation<'a> {
    pub command: &'a str,
    pub target: Target,
    /// The row the command was invoked on, as the frontend sees it.
    pub subject: Value,
    /// The plugin's settings as they stand: what was set in the window, and
    /// the defaults of its manifest for the rest (v0.108).
    pub settings: Map<String, Value>,
    /// The language the window speaks, as its two-letter code - `en`, `ru`
    /// (v0.176): what the plugin says back, its progress and its failures,
    /// it says in this. Left out when the window named none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// What the plugin asked to be handed back to bring a take here (v0.231,
    /// ADR 0130): set when a take offered with `fetch` is kept, and only
    /// then - a run with it fetches rather than makes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fetch: Option<Value>,
    /// The plugin's own folders on this machine (v0.231): what it keeps for
    /// every space - a sign-in - and for the open space alone. Handed to a
    /// publishing plugin since v0.224, and to every command since.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub folders: Option<publish::Folders>,
}

/// A language as a plugin is told it: the base of the tag the window gave,
/// lower-case - `ru` for `ru-RU` - or none for a tag that is no language.
pub fn language_of(tag: Option<&str>) -> Option<String> {
    let base = tag?.trim().split(['-', '_']).next()?.to_ascii_lowercase();
    (base.len() >= 2 && base.chars().all(|c| c.is_ascii_alphabetic())).then_some(base)
}

/// What a plugin may send back.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Outcome {
    /// Fields to merge into the subject's `meta`.
    #[serde(default)]
    pub meta: Map<String, Value>,
    /// A line to show the user.
    #[serde(default)]
    pub message: Option<String>,
    /// Set by a plugin that wants to report failure without a non-zero exit.
    #[serde(default)]
    pub error: Option<String>,
    /// The files the command made, whole paths (v0.101). A file inside the
    /// work's folder becomes its finished file when the kind's rule would not
    /// find it by itself (ADR 0070).
    #[serde(default)]
    pub files: Vec<String>,
    /// What the command heard in the videos a work is cut from (v0.103):
    /// where their parts begin and the parts worth a short, kept beside each
    /// video for as long as the file heard is its finished file (ADR 0071).
    #[serde(default)]
    pub suggestions: Vec<Suggestion>,
    /// What a command on the Score tab judged (v0.108). Kept as a proposal, for
    /// the person to take or not, under the plugin's name.
    #[serde(default)]
    pub score: Option<ProposedMarks>,
    /// Several results to choose one from (v0.155, FR-21 21.1): the takes a
    /// generator made, each with its label, its files and what it would
    /// write. They wait on the work or the trial as takes until the person
    /// keeps one or lets it go (v0.231, ADR 0130).
    #[serde(default)]
    pub candidates: Vec<PluginCandidate>,
    /// What the run spent of the allowance the plugin's service gives, as
    /// the plugin says it - shown, never kept in the space.
    #[serde(default)]
    pub quota: Option<PluginQuota>,
    /// What a cloud holds, as a storage command reads it (v0.193, ADR
    /// 0113): the file sent or fetched as it stands there, or every file
    /// and folder under the one listed.
    #[serde(default)]
    pub entries: Vec<storage::Entry>,
    /// Where a release went out, as a publishing plugin says it (v0.224,
    /// ADR 0124): the link the platform gave back, and the day it is out -
    /// none for one booked to go out later.
    #[serde(default)]
    pub released: Option<publish::Released>,
    /// The account a space is signed in as on a publishing plugin's
    /// platform, in the plugin's words: `Demo Channel (@demo)`.
    #[serde(default)]
    pub account: Option<String>,
    /// Why a plugin stopped, with `error`. Of a publishing plugin (v0.226):
    /// `quota`, when the platform's allowance is spent for now, or
    /// `signed_out`, when the space is not signed in or its sign-in was
    /// withdrawn. Either way the release can still go out by hand, and the
    /// window offers that. Of a storage plugin (v1.27) the same two, and
    /// `unreachable`, when nothing answers: no file would pass, and the
    /// cloud's queue rests. A word kilna
    /// does not know is read as the error alone.
    #[serde(default)]
    pub stop: Option<String>,
    /// The releases a publishing plugin found on its platform, as `links`
    /// reads them (v0.226): each with its link, and the day it is out.
    #[serde(default)]
    pub links: Vec<publish::Found>,
    /// What `links` did not link, or `numbers` or `comments` did not read,
    /// and why, in the plugin's words.
    #[serde(default)]
    pub left: Vec<publish::Left>,
    /// The numbers a publishing plugin read of the releases it was handed,
    /// as `numbers` says them (v0.227).
    #[serde(default)]
    pub numbers: Vec<publish::Reading>,
    /// What the audience wrote under the releases a publishing plugin was
    /// handed, as `comments` reads it (v0.228).
    #[serde(default)]
    pub comments: Vec<publish::Thread>,
    /// The answer a publishing plugin's `reply` put up on its platform.
    #[serde(default)]
    pub posted: Option<publish::Posted>,
    /// The releases' pinned comments, as a publishing plugin's `pins` looked
    /// for them or put them up (v0.229).
    #[serde(default)]
    pub pins: Vec<publish::Pin>,
    /// Who can see the releases a publishing plugin was handed, as it read
    /// them there or changed them (v0.249).
    #[serde(default)]
    pub availability: Vec<publish::Open>,
    /// The channel's playlists, as a publishing plugin read them, left them
    /// or put a release in them (v0.253).
    #[serde(default)]
    pub playlists: Vec<publish::ChannelPlaylist>,
    /// What each change of a playlist costs there, by its name, in the unit
    /// of the plugin's `quota` (v0.253).
    #[serde(default)]
    pub prices: std::collections::BTreeMap<String, f64>,
    /// What an importing command read (v1.40, ADR 0217), in the order it
    /// stands there. What it could not read it says in `left`.
    #[serde(default)]
    pub found: Vec<Found>,
    /// What a checking command says of the work (v1.40, ADR 0218), in the
    /// order it is to be read.
    #[serde(default)]
    pub checks: Vec<crate::plugin_check::CheckLine>,
}

/// One result of several a command offers to choose from.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(default)]
pub struct PluginCandidate {
    pub label: String,
    /// Whole paths of the files it made.
    pub files: Vec<String>,
    /// Fields it would merge into the subject's `meta`.
    #[ts(type = "Record<string, unknown>")]
    pub meta: Map<String, Value>,
    /// How long it plays, when it plays.
    pub seconds: Option<f64>,
    /// How far it strays from what was asked - a length off by so many
    /// seconds - in the plugin's own words.
    pub note: Option<String>,
    /// Where it is heard at the service (v0.231): the page of a song, which
    /// a trial keeps as the link it was judged by.
    pub url: Option<String>,
    /// What the plugin wants back to bring the take's files here, for a take
    /// that is only at the service (v0.231, ADR 0130): keeping it runs the
    /// command again with this as `fetch`. Opaque to kilna.
    #[ts(type = "unknown")]
    pub fetch: Option<Value>,
    /// What bringing it here spends, said on the button before it is
    /// pressed: `{"used": 1, "unit": "downloads"}`.
    pub cost: Option<PluginQuota>,
}

/// What a run spent of a service's allowance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
pub struct PluginQuota {
    pub used: f64,
    #[serde(default)]
    pub left: Option<f64>,
    /// What the service allows in a month, when the plugin knows - from the
    /// service, or from a setting of its own for the plan the person is on
    /// (v0.178): what the month's count is held against, `12 / 60`.
    #[serde(default)]
    pub limit: Option<f64>,
    /// What is counted: credits, generations, minutes.
    pub unit: String,
}

/// Marks a plugin proposes along the axes it was handed.
#[derive(Debug, Clone, Deserialize)]
pub struct ProposedMarks {
    /// Axis key to mark. Held to the profile as any other proposal is: marks
    /// are brought within their scales, an axis it does not have is named.
    pub axes: Map<String, Value>,
    /// Why, in the plugin's words.
    #[serde(default)]
    pub note: Option<String>,
}

/// What a plugin heard in one video a work is cut from.
#[derive(Debug, Clone, Deserialize)]
pub struct Suggestion {
    /// The video, as kilna named it in the invocation's `donors`.
    pub source_id: String,
    /// The file that was heard, whole, as kilna handed it over.
    pub file: String,
    /// Seconds where its parts begin.
    #[serde(default)]
    pub boundaries: Vec<f64>,
    /// The parts worth a short, best first.
    #[serde(default)]
    pub stretches: Vec<crate::donor_map::HeardPart>,
}

/// One line of progress a plugin writes to stderr while it runs:
/// `{"progress": 0.4, "message": "cutting 2 of 3"}` (v0.101). Both are
/// optional; a line that is not a JSON object naming either is ordinary
/// stderr, kept for the message if the plugin fails.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
pub struct Progress {
    /// How far along, from 0 to 1, when the plugin can say.
    #[serde(default)]
    pub progress: Option<f64>,
    /// What it is doing now.
    #[serde(default)]
    pub message: Option<String>,
}

impl Progress {
    /// A line of stderr read as progress, when it is one. A share outside 0..1
    /// is held to it: a bar past its end says nothing a full bar does not.
    pub fn of_line(line: &str) -> Option<Self> {
        let line = line.trim();
        if !line.starts_with('{') {
            return None;
        }
        let mut progress: Self = serde_json::from_str(line).ok()?;
        if progress.progress.is_none() && progress.message.is_none() {
            return None;
        }
        progress.progress = progress
            .progress
            .filter(|share| share.is_finite())
            .map(|share| share.clamp(0.0, 1.0));
        Some(progress)
    }
}

/// How long a plugin may take before it is stopped, when its command names no
/// allowance of its own (see [`manifest::Command::allowance`]).
pub const PLUGIN_TIMEOUT: std::time::Duration =
    std::time::Duration::from_secs(manifest::DEFAULT_TIMEOUT_SECONDS);

/// How long the output of a child that has exited is waited for once it has
/// stopped coming. A child that finished has written all it will; what is
/// still on its way is in the pipe and arrives at once. A pipe that stays
/// open past this is held by something the child left running - a service
/// it started, such as a cloud client's server - and the end it would
/// bring may be hours away.
const SILENCE_AFTER_EXIT: std::time::Duration = std::time::Duration::from_secs(1);

/// What the reader of a child's stderr hands on: a line of progress, or
/// bytes kept for the message if the child fails.
enum Said {
    Progress(Progress),
    Kept(Vec<u8>),
}

/// Wait for a child to finish, reading its output as it goes, and stop it if
/// it runs past `limit` or `cancel` is raised.
///
/// The output is read on threads of its own: a child that writes more than a
/// pipe holds blocks until someone reads, and waiting for it to exit first
/// would wait for ever. Lines of stderr that are progress are handed to
/// `on_progress` on this thread as they come; the rest are kept as the
/// child's stderr.
///
/// The wait is for the child itself, and the readers hand what they read
/// over as it comes, not at the end of the pipe (v0.193): a program the
/// child starts and leaves running - a cloud client's server - is in its
/// group and, on Windows, holds the pipes it inherited for as long as it
/// runs. Once the child has exited, what it said is taken until the pipes
/// fall silent, and the wait is over.
fn wait_within(
    mut child: Box<dyn ChildWrapper>,
    limit: std::time::Duration,
    cancel: &std::sync::atomic::AtomicBool,
    on_progress: &mut dyn FnMut(Progress),
) -> Result<std::process::Output> {
    use std::io::{BufRead, Read};
    use std::sync::atomic::Ordering;
    use std::sync::mpsc::channel;

    let stdout = child.stdout().take();
    let stderr = child.stderr().take();
    let (out_sender, out) = channel::<Vec<u8>>();
    std::thread::spawn(move || {
        let Some(mut pipe) = stdout else {
            return;
        };
        let mut chunk = vec![0u8; 64 * 1024];
        while let Ok(read) = pipe.read(&mut chunk) {
            if read == 0 || out_sender.send(chunk[..read].to_vec()).is_err() {
                break;
            }
        }
    });
    let (err_sender, err) = channel::<Said>();
    std::thread::spawn(move || {
        let Some(pipe) = stderr else {
            return;
        };
        let mut reader = std::io::BufReader::new(pipe);
        let mut line = Vec::new();
        // Split on the byte, not read as text: a plugin's stderr is in
        // whatever encoding its system speaks, and one bad byte must not end
        // the reading of the rest.
        while let Ok(read) = reader.read_until(b'\n', &mut line) {
            if read == 0 {
                break;
            }
            let said = match Progress::of_line(&String::from_utf8_lossy(&line)) {
                Some(step) => Said::Progress(step),
                None => Said::Kept(std::mem::take(&mut line)),
            };
            if err_sender.send(said).is_err() {
                break;
            }
            line.clear();
        }
    });

    let mut stdout = Vec::new();
    let mut kept = Vec::new();
    let mut take = |said: Said, on_progress: &mut dyn FnMut(Progress)| match said {
        Said::Progress(step) => on_progress(step),
        Said::Kept(bytes) => kept.extend_from_slice(&bytes),
    };

    let started = std::time::Instant::now();
    let status = loop {
        while let Ok(said) = err.try_recv() {
            take(said, on_progress);
        }
        while let Ok(chunk) = out.try_recv() {
            stdout.extend_from_slice(&chunk);
        }
        // The plugin itself, not its group: a job object is done only when
        // every program in it is, and a plugin may leave one running on
        // purpose - a browser it opened, a cloud client's server. The group
        // is still what a stop ends.
        match child.inner_mut().try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if cancel.load(Ordering::SeqCst) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Error::refused("plugin.cancelled"));
            }
            Ok(None) if started.elapsed() >= limit => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Error::refused("plugin.timedOut").param("seconds", limit.as_secs()));
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(20)),
            Err(error) => {
                return Err(Error::Internal(format!(
                    "the plugin process could not be waited on: {error}"
                )));
            }
        }
    };

    // What the child said in its last moments, after the loop stopped
    // looking: a bar that ends at 90 % reads as a plugin that gave up, and
    // an answer cut short is no answer.
    // Each stops at the end of its pipe, or at a pause long enough that
    // what holds it open is not the child.
    while let Ok(chunk) = out.recv_timeout(SILENCE_AFTER_EXIT) {
        stdout.extend_from_slice(&chunk);
    }
    while let Ok(said) = err.recv_timeout(SILENCE_AFTER_EXIT) {
        take(said, on_progress);
    }
    Ok(std::process::Output {
        status,
        stdout,
        stderr: kept,
    })
}

/// How a run is let go of: how long it may take, and how it is stopped or
/// followed while it runs.
pub struct Run<'a> {
    /// How long the command may take - its manifest's allowance.
    pub limit: std::time::Duration,
    /// Raised to stop the plugin before it finishes.
    pub cancel: &'a std::sync::atomic::AtomicBool,
    /// Told each line of progress the plugin writes.
    pub on_progress: &'a mut dyn FnMut(Progress),
}

/// Run one command of one plugin.
///
/// The invocation goes in over stdin as JSON and the outcome comes back over
/// stdout, so a plugin can be written in any language. Plugins live for the
/// duration of a call; nothing here starts a service.
pub fn invoke(path: &Path, invocation: &Invocation<'_>, run: Run<'_>) -> Result<Outcome> {
    invoke_raw(path, &serde_json::to_vec(invocation)?, run)
}

/// Run one call of one plugin with what it is handed already written: a
/// command on a row, or a storage command (v0.193).
pub(crate) fn invoke_raw(path: &Path, payload: &[u8], run: Run<'_>) -> Result<Outcome> {
    let mut run_it = command(path);
    speaking(&mut run_it, crate::naming::window_language().as_deref());
    run_it
        .arg("run")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = grouped(run_it)
        .spawn()
        .map_err(|error| Error::refused("plugin.spawnFailed").param("cause", error.to_string()))?;

    {
        let mut stdin = child
            .stdin()
            .take()
            .ok_or_else(|| Error::Internal("the plugin's stdin was not piped".into()))?;
        if let Err(error) = stdin.write_all(payload) {
            // A plugin is allowed to answer without reading its input; if it
            // exits first, the write sees a closed pipe. The verdict still
            // arrives through stdout and the exit status, so only a failure
            // other than the closed pipe is real.
            if error.kind() != std::io::ErrorKind::BrokenPipe {
                return Err(Error::refused("plugin.sendFailed").param("cause", error.to_string()));
            }
        }
    }

    let output = wait_within(child, run.limit, run.cancel, run.on_progress)?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let detail = if stderr.trim().is_empty() {
            format!("failed with {}", output.status)
        } else {
            stderr.trim().to_owned()
        };
        return Err(Error::refused("plugin.failed").param("detail", detail));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    if stdout.trim().is_empty() {
        // Silence is success with nothing to say.
        return Ok(Outcome::default());
    }

    let outcome: Outcome = serde_json::from_str(stdout.trim()).map_err(|error| {
        Error::refused("plugin.badReply")
            .param("cause", error.to_string())
            .param("output", stdout.trim().to_owned())
    })?;

    if let Some(message) = outcome.error {
        return Err(reported(message, outcome.stop.as_deref()));
    }

    Ok(outcome)
}

/// A plugin's error, said as a refusal that says why the plugin stopped -
/// so the window can offer the way round it - or as the error alone.
fn reported(message: String, stop: Option<&str>) -> Error {
    match stop {
        Some("quota") => Error::refused("plugin.quotaSpent").param("message", message),
        Some("signed_out") => Error::refused("plugin.signedOut").param("message", message),
        Some("unreachable") => Error::refused("plugin.unreachable").param("message", message),
        _ => Error::refused("plugin.reported").param("message", message),
    }
}

// Name a plugin is known by: the file name without its extension.
fn executable_name(path: &Path) -> Option<String> {
    if !path.is_file() {
        return None;
    }

    let name = path.file_stem()?.to_str()?;

    // On Windows only these are runnable; without the check, a stray
    // `kilna-plugin-notes.txt` would be treated as a program.
    #[cfg(windows)]
    {
        let runnable = path
            .extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| matches!(ext.to_ascii_lowercase().as_str(), "exe" | "cmd" | "bat"))
            .unwrap_or(false);
        if !runnable {
            return None;
        }
    }

    Some(name.to_owned())
}

fn command(path: &Path) -> Command {
    // Only the Windows branch below mutates it.
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut command = Command::new(path);

    // Otherwise a console window flashes on every call on Windows.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }

    command
}

/// Tell a plugin the window's language, or leave the variable out: one set
/// for kilna itself by whoever started it is no word of the window's.
fn speaking(command: &mut Command, language: Option<&str>) {
    match language {
        Some(language) => command.env(LANGUAGE_VARIABLE, language),
        None => command.env_remove(LANGUAGE_VARIABLE),
    };
}

/// A run's command, started in a group of its own with whatever it starts.
///
/// A plugin may run other programs - a cutter runs ffmpeg - and stopping the
/// plugin alone would leave them running: on Windows a child outlives its
/// parent, and a half-made file would go on growing with no one to finish
/// it. So a run is a job object on Windows and a process group elsewhere,
/// and stopping it, by hand or at its allowance, stops all of it. A plugin
/// that finishes is let go as it is: what it leaves running on purpose, a
/// browser it opened, is its own.
fn grouped(command: Command) -> CommandWrap {
    let mut wrapped = CommandWrap::from(command);
    // The job object replaces the command's creation flags with its own, so
    // the flag that keeps a console window from flashing is handed to it.
    #[cfg(windows)]
    {
        wrapped.wrap(CreationFlags(
            windows::Win32::System::Threading::CREATE_NO_WINDOW.0,
        ));
        wrapped.wrap(JobObject);
    }
    #[cfg(unix)]
    wrapped.wrap(ProcessGroup::leader());
    wrapped
}

/// Merge a plugin's returned fields into an existing `meta` object.
///
/// A plugin adds and overwrites its own keys; it cannot clear the rest. Losing
/// unrelated metadata to a third-party integration is not a recoverable
/// mistake.
pub fn merge_meta(
    existing: &Map<String, Value>,
    returned: &Map<String, Value>,
) -> Map<String, Value> {
    let mut merged = existing.clone();
    for (key, value) in returned {
        merged.insert(key.clone(), value.clone());
    }
    merged
}

#[cfg(test)]
pub(crate) mod tests {
    use serde_json::json;

    use super::*;

    /// A child that runs for a while and says nothing.
    fn a_sleeper() -> Box<dyn ChildWrapper> {
        #[cfg(windows)]
        let mut command = {
            let mut command = std::process::Command::new("cmd");
            command.args(["/C", "ping -n 6 127.0.0.1 >NUL"]);
            command
        };
        #[cfg(not(windows))]
        let mut command = {
            let mut command = std::process::Command::new("sleep");
            command.arg("5");
            command
        };
        command.stdout(Stdio::piped()).stderr(Stdio::piped());
        grouped(command).spawn().unwrap()
    }

    /// A plugin that stops for a reason the window can go round says which;
    /// a reason kilna does not know is the error alone, not a bad reply.
    #[test]
    fn a_stop_is_said_as_what_can_be_done_about_it() {
        let code = |stop: Option<&str>| {
            let said = reported("spent".into(), stop);
            let refusal = said.refusal().unwrap();
            assert_eq!(refusal.params["message"], "spent");
            refusal.code
        };
        assert_eq!(code(Some("quota")), "plugin.quotaSpent");
        assert_eq!(code(Some("signed_out")), "plugin.signedOut");
        assert_eq!(code(Some("unreachable")), "plugin.unreachable");
        assert_eq!(code(Some("tomorrow")), "plugin.reported");
        assert_eq!(code(None), "plugin.reported");
        let outcome: Outcome =
            serde_json::from_value(json!({ "error": "spent", "stop": "tomorrow" })).unwrap();
        assert_eq!(outcome.stop.as_deref(), Some("tomorrow"));
    }

    /// A plugin that never answers is stopped, and says so, instead of
    /// holding the command for as long as it likes.
    #[test]
    fn a_plugin_that_does_not_answer_is_stopped() {
        let started = std::time::Instant::now();
        let refused = wait_within(
            a_sleeper(),
            std::time::Duration::from_millis(300),
            &std::sync::atomic::AtomicBool::new(false),
            &mut |_| {},
        );

        let error = refused.expect_err("the wait gives up");
        assert_eq!(error.refusal().map(|r| r.code), Some("plugin.timedOut"));
        assert!(
            started.elapsed() < std::time::Duration::from_secs(3),
            "stopped at the limit, not when the child finished on its own"
        );
    }

    /// A plugin that leaves a program running - a cloud client's server it
    /// started - is done when it exits, not when that program lets go of the
    /// pipes it inherited (v0.193). What it said before it exited is all
    /// there.
    #[test]
    fn a_plugin_that_leaves_something_running_is_done_when_it_exits() {
        #[cfg(windows)]
        let mut command = {
            let mut command = std::process::Command::new("cmd");
            command.args([
                "/C",
                "start /B ping -n 9 127.0.0.1 >NUL & echo {\"message\":\"done\"}",
            ]);
            command
        };
        #[cfg(not(windows))]
        let mut command = {
            let mut command = std::process::Command::new("sh");
            command.args(["-c", "sleep 8 & echo '{\"message\":\"done\"}'"]);
            command
        };
        command.stdout(Stdio::piped()).stderr(Stdio::piped());
        let child = grouped(command).spawn().unwrap();

        let started = std::time::Instant::now();
        let output = wait_within(
            child,
            std::time::Duration::from_secs(30),
            &std::sync::atomic::AtomicBool::new(false),
            &mut |_| {},
        )
        .unwrap();
        assert!(output.status.success());
        assert!(
            String::from_utf8_lossy(&output.stdout).contains("done"),
            "what it said before it exited is kept: {:?}",
            String::from_utf8_lossy(&output.stdout)
        );
        assert!(
            started.elapsed() < std::time::Duration::from_secs(5),
            "done at the exit, not when the program it left let go: {:?}",
            started.elapsed()
        );
    }

    /// Output larger than a pipe holds is read while the child runs, so the
    /// child is never left blocked on a full pipe with nobody reading.
    ///
    /// Larger than any pipe's buffer (64 KiB on Linux, less on Windows) is
    /// all it takes. It used to print 8,000 lines through `cmd`, which alone
    /// takes a moment and under the whole suite's load overran the 30 seconds
    /// `wait_within` allows - failing a test about deadlock for being slow.
    #[test]
    fn a_plugin_that_says_a_lot_is_read_to_the_end() {
        #[cfg(windows)]
        let mut command = {
            let mut command = std::process::Command::new("cmd");
            command.args([
                "/C",
                "for /L %i in (1,1,3000) do @echo 0123456789012345678901234567890123456789",
            ]);
            command
        };
        #[cfg(not(windows))]
        let mut command = {
            let mut command = std::process::Command::new("sh");
            command.args(["-c", "head -c 300000 /dev/zero"]);
            command
        };
        command.stdout(Stdio::piped()).stderr(Stdio::piped());
        let child = grouped(command).spawn().unwrap();

        let output = wait_within(
            child,
            std::time::Duration::from_secs(30),
            &std::sync::atomic::AtomicBool::new(false),
            &mut |_| {},
        )
        .unwrap();
        assert!(output.status.success());
        assert!(
            output.stdout.len() > 100_000,
            "read {} bytes",
            output.stdout.len()
        );
    }

    /// A plugin stopped by hand is stopped at once, and says so, rather than
    /// running out its allowance.
    #[test]
    fn a_plugin_is_stopped_when_asked() {
        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let raise = {
            let cancel = cancel.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(200));
                cancel.store(true, std::sync::atomic::Ordering::SeqCst);
            })
        };
        let started = std::time::Instant::now();

        let stopped = wait_within(
            a_sleeper(),
            std::time::Duration::from_secs(60),
            &cancel,
            &mut |_| {},
        );
        raise.join().unwrap();

        let error = stopped.expect_err("the wait gives up when asked");
        assert_eq!(error.refusal().map(|r| r.code), Some("plugin.cancelled"));
        assert!(
            started.elapsed() < std::time::Duration::from_secs(4),
            "stopped when asked, not when the child finished on its own"
        );
    }

    /// What a plugin started is stopped with it: a cutter's ffmpeg must not
    /// run on, writing its file, after the cut was stopped.
    #[test]
    fn what_a_stopped_plugin_started_is_stopped_with_it() {
        let dir = tempfile::tempdir().unwrap();
        // The plugin starts a program of its own that writes a file two
        // seconds later, and then waits far longer than the test does.
        // Scripts are named by their whole path: cmd may be told not to look
        // in the current directory for what it runs.
        #[cfg(windows)]
        let mut command = {
            std::fs::write(
                dir.path().join("late.cmd"),
                "@ping -n 3 127.0.0.1 >NUL\r\n@echo late> \"%~dp0late.txt\"\r\n",
            )
            .unwrap();
            let plugin = dir.path().join("plugin.cmd");
            std::fs::write(
                &plugin,
                "@start \"\" /B \"%~dp0late.cmd\"\r\n@ping -n 30 127.0.0.1 >NUL\r\n",
            )
            .unwrap();
            let mut command = std::process::Command::new("cmd");
            command.arg("/C").arg(&plugin);
            command
        };
        #[cfg(not(windows))]
        let mut command = {
            let mut command = std::process::Command::new("sh");
            command.args(["-c", "(sleep 2; echo late > late.txt) & sleep 30"]);
            command
        };
        command
            .current_dir(dir.path())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let raise = {
            let cancel = cancel.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(500));
                cancel.store(true, std::sync::atomic::Ordering::SeqCst);
            })
        };

        let stopped = wait_within(
            grouped(command).spawn().unwrap(),
            std::time::Duration::from_secs(60),
            &cancel,
            &mut |_| {},
        );
        raise.join().unwrap();
        assert!(
            stopped.is_err(),
            "the wait gives up when asked: {:?}",
            stopped.map(|output| String::from_utf8_lossy(&output.stderr).into_owned())
        );
        std::thread::sleep(std::time::Duration::from_secs(4));

        assert!(
            !dir.path().join("late.txt").exists(),
            "what the plugin started was stopped before it wrote its file"
        );
    }

    /// Lines of progress on stderr are handed on as they come, and only the
    /// other lines are kept as what the plugin said.
    #[test]
    fn progress_on_stderr_is_followed_and_the_rest_kept() {
        // The lines are written to a file and printed from there: cmd's `echo`
        // mangles quotes, and this is about kilna, not batch escaping.
        let dir = tempfile::tempdir().unwrap();
        let said = dir.path().join("stderr.txt");
        std::fs::write(
            &said,
            "{\"progress\":0.5,\"message\":\"half\"}\nffmpeg says hello\n{\"progress\":7}\n",
        )
        .unwrap();
        #[cfg(windows)]
        let mut command = {
            let mut command = std::process::Command::new("cmd");
            command.args(["/C", "type", &said.to_string_lossy(), "1>&2"]);
            command
        };
        #[cfg(not(windows))]
        let mut command = {
            let mut command = std::process::Command::new("sh");
            command.args(["-c", "cat \"$0\" >&2", &said.to_string_lossy()]);
            command
        };
        command.stdout(Stdio::piped()).stderr(Stdio::piped());
        let child = grouped(command).spawn().unwrap();
        let mut seen = Vec::new();

        let output = wait_within(
            child,
            std::time::Duration::from_secs(30),
            &std::sync::atomic::AtomicBool::new(false),
            &mut |step| seen.push(step),
        )
        .unwrap();

        assert_eq!(
            seen,
            vec![
                Progress {
                    progress: Some(0.5),
                    message: Some("half".into())
                },
                Progress {
                    progress: Some(1.0),
                    message: None
                },
            ],
            "a share past the end is a full bar"
        );
        let said = String::from_utf8_lossy(&output.stderr);
        assert!(said.contains("ffmpeg says hello"), "kept: {said:?}");
        assert!(!said.contains("progress"), "progress is not kept: {said:?}");
    }

    #[test]
    fn search_starts_with_the_workspace_plugins_directory() {
        let paths = search_paths(Path::new("C:/workspace"));

        assert_eq!(paths[0], Path::new("C:/workspace/plugins"));
    }

    /// Write a runnable stand-in for a plugin into `dir/plugins`.
    ///
    /// A batch file on Windows, a shell script elsewhere: the point of the
    /// convention is that a plugin is any executable, not a Rust artefact.
    pub(crate) fn fake_plugin(dir: &Path, name: &str, manifest: &str) -> PathBuf {
        let plugins = dir.join("plugins");
        std::fs::create_dir_all(&plugins).unwrap();

        #[cfg(windows)]
        {
            // The manifest is written beside the script and printed from there:
            // cmd's `echo` mangles quotes, and this is about testing kilna, not
            // batch escaping.
            let manifest_path = plugins.join(format!("{name}.manifest.json"));
            std::fs::write(&manifest_path, manifest).unwrap();

            let outcome_path = plugins.join(format!("{name}.outcome.json"));
            std::fs::write(&outcome_path, r#"{"message":"ran"}"#).unwrap();

            let path = plugins.join(format!("{name}.cmd"));
            std::fs::write(
                &path,
                format!(
                    "@echo off\r\nif \"%1\"==\"--manifest\" (type \"{}\") else (type \"{}\")\r\n",
                    manifest_path.display(),
                    outcome_path.display()
                ),
            )
            .unwrap();
            path
        }

        #[cfg(not(windows))]
        {
            use std::os::unix::fs::PermissionsExt;
            let path = plugins.join(name);
            std::fs::write(
                &path,
                format!(
                    "#!/bin/sh\nif [ \"$1\" = \"--manifest\" ]; then\n  cat <<'EOF'\n{manifest}\nEOF\nelse\n  echo '{{\"message\":\"ran\"}}'\nfi\n"
                ),
            )
            .unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            path
        }
    }

    const GOOD_MANIFEST: &str = r#"{"protocol_version":1,"name":"demo","version":"0.1.0","commands":[{"key":"fetch","label":"Fetch","target":"release"}]}"#;

    /// [`discover`], retried while a fake plugin is still "Text file busy".
    ///
    /// On Unix a test spawning a process in parallel can inherit the write
    /// descriptor of a script another test has just created — descriptors only
    /// close when exec flips CLOEXEC — and executing that script in the window
    /// answers ETXTBSY. The window is microseconds and nothing about kilna is
    /// wrong: a real plugin is not being written while it is being run. Caught
    /// by CI on a release commit; the same flake and the same cure as turnout.
    fn discovered(dir: &Path) -> Vec<Plugin> {
        for _ in 0..50 {
            let found = discover(dir);
            let busy = found.iter().any(|plugin| {
                plugin
                    .reason
                    .as_ref()
                    .map(Reason::english)
                    .unwrap_or_default()
                    .contains("Text file busy")
            });
            if !busy {
                return found;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        panic!("a fake plugin stayed busy far longer than the exec window");
    }

    #[test]
    fn an_empty_workspace_directory_contributes_no_plugins() {
        let dir = tempfile::tempdir().unwrap();
        let plugins = dir.path().join("plugins");
        std::fs::create_dir_all(&plugins).unwrap();
        let prefix = plugins.display().to_string();

        // Anything else on this machine's PATH is not this test's business.
        let from_here = discovered(dir.path())
            .into_iter()
            .filter(|plugin| plugin.path.starts_with(&prefix))
            .count();

        assert_eq!(from_here, 0);
    }

    #[test]
    fn a_well_formed_plugin_is_discovered_and_usable() {
        let dir = tempfile::tempdir().unwrap();
        fake_plugin(dir.path(), "kilna-plugin-demo", GOOD_MANIFEST);

        let plugin = discovered(dir.path())
            .into_iter()
            .find(|plugin| plugin.executable == "kilna-plugin-demo")
            .expect("the plugin must be discovered");

        assert!(plugin.usable, "reason: {:?}", plugin.reason);
        let manifest = plugin.manifest.unwrap();
        assert_eq!(manifest.name, "demo");
        assert_eq!(manifest.commands[0].target, Target::Release);
    }

    #[test]
    fn a_plugin_speaking_another_protocol_is_listed_but_refused() {
        let dir = tempfile::tempdir().unwrap();
        fake_plugin(
            dir.path(),
            "kilna-plugin-future",
            r#"{"protocol_version":99,"name":"future","version":"9.0.0"}"#,
        );

        let plugin = discovered(dir.path())
            .into_iter()
            .find(|plugin| plugin.executable == "kilna-plugin-future")
            .expect("it must still be listed");

        assert!(!plugin.usable);
        assert!(
            plugin
                .reason
                .as_ref()
                .map(Reason::english)
                .unwrap_or_default()
                .contains("99"),
            "the mismatch must be shown, not hidden"
        );
    }

    #[test]
    fn a_plugin_with_an_unreadable_manifest_says_why() {
        let dir = tempfile::tempdir().unwrap();
        fake_plugin(dir.path(), "kilna-plugin-broken", "this is not json");

        let plugin = discovered(dir.path())
            .into_iter()
            .find(|plugin| plugin.executable == "kilna-plugin-broken")
            .expect("a broken plugin must still be listed");

        assert!(!plugin.usable);
        assert!(plugin.reason.is_some());
    }

    #[test]
    fn a_file_without_the_prefix_is_not_a_plugin() {
        let dir = tempfile::tempdir().unwrap();
        fake_plugin(dir.path(), "something-else", GOOD_MANIFEST);

        let found = discovered(dir.path());

        assert!(
            !found
                .iter()
                .any(|plugin| plugin.executable == "something-else")
        );
    }

    #[test]
    fn a_command_runs_and_its_outcome_comes_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = fake_plugin(dir.path(), "kilna-plugin-demo", GOOD_MANIFEST);

        // Retried for the same reason as `discovered`: a script written moments
        // ago can still be busy in another test's fork/exec window.
        let outcome = {
            let invocation = Invocation {
                command: "fetch",
                target: Target::Release,
                subject: json!({ "id": "r1" }),
                settings: Map::new(),
                language: None,
                fetch: None,
                folders: None,
            };
            let cancel = std::sync::atomic::AtomicBool::new(false);
            let run = || {
                invoke(
                    &path,
                    &invocation,
                    Run {
                        limit: PLUGIN_TIMEOUT,
                        cancel: &cancel,
                        on_progress: &mut |_| {},
                    },
                )
            };
            let mut attempt = run();
            for _ in 0..50 {
                match &attempt {
                    Err(error) if error.to_string().contains("Text file busy") => {
                        std::thread::sleep(std::time::Duration::from_millis(20));
                        attempt = run();
                    }
                    _ => break,
                }
            }
            attempt.unwrap()
        };

        assert_eq!(outcome.message.as_deref(), Some("ran"));
    }

    #[test]
    fn merging_adds_and_overwrites_but_never_clears() {
        let existing = json!({ "keep": 1, "replace": "old" })
            .as_object()
            .cloned()
            .unwrap();
        let returned = json!({ "replace": "new", "add": true })
            .as_object()
            .cloned()
            .unwrap();

        let merged = merge_meta(&existing, &returned);

        assert_eq!(merged.get("keep").unwrap(), &json!(1));
        assert_eq!(merged.get("replace").unwrap(), &json!("new"));
        assert_eq!(merged.get("add").unwrap(), &json!(true));
    }

    #[test]
    fn an_outcome_may_be_empty() {
        let outcome: Outcome = serde_json::from_str("{}").unwrap();

        assert!(outcome.meta.is_empty());
        assert!(outcome.message.is_none());
    }

    #[test]
    fn an_outcome_can_report_failure_without_a_nonzero_exit() {
        let outcome: Outcome = serde_json::from_str(r#"{"error":"no credentials"}"#).unwrap();

        assert_eq!(outcome.error.as_deref(), Some("no credentials"));
    }

    /// A judge's marks come back beside whatever else it said, and a plugin
    /// that says nothing of a score has none.
    #[test]
    fn an_outcome_may_carry_marks() {
        let judged: Outcome = serde_json::from_str(
            r#"{"score": {"axes": {"hook": 8}, "note": "It holds."}, "message": "judged"}"#,
        )
        .unwrap();
        let marks = judged.score.expect("the marks");
        assert_eq!(marks.axes.get("hook"), Some(&json!(8)));
        assert_eq!(marks.note.as_deref(), Some("It holds."));

        let silent: Outcome = serde_json::from_str("{}").unwrap();
        assert!(silent.score.is_none());
    }

    /// The settings travel in the invocation beside what the plugin was already
    /// handed, under a name of their own.
    #[test]
    fn an_invocation_carries_the_settings() {
        let invocation = Invocation {
            command: "cut",
            target: Target::Cuts,
            subject: json!({ "id": "w1" }),
            settings: json!({ "channel": "Sea" }).as_object().unwrap().clone(),
            language: None,
            fetch: None,
            folders: None,
        };

        let sent = serde_json::to_value(&invocation).unwrap();

        assert_eq!(sent["settings"]["channel"], json!("Sea"));
        assert_eq!(sent["target"], json!("cuts"));
        assert!(
            sent.get("language").is_none(),
            "no language named, none sent"
        );
    }

    /// The window's language travels as its base, so a plugin need know no
    /// regions: `ru-RU` is `ru`, and what is no language is none.
    #[test]
    fn an_invocation_names_the_windows_language_by_its_base() {
        assert_eq!(language_of(Some("ru-RU")).as_deref(), Some("ru"));
        assert_eq!(language_of(Some(" EN ")).as_deref(), Some("en"));
        assert_eq!(language_of(Some("pt_BR")).as_deref(), Some("pt"));
        assert_eq!(language_of(Some("")), None);
        assert_eq!(language_of(Some("1")), None);
        assert_eq!(language_of(None), None);

        let invocation = Invocation {
            command: "render",
            target: Target::Work,
            subject: json!({ "id": "w1" }),
            settings: Map::new(),
            language: language_of(Some("ru-RU")),
            fetch: None,
            folders: None,
        };
        let sent = serde_json::to_value(&invocation).unwrap();
        assert_eq!(sent["language"], json!("ru"));
    }

    /// One plugin that never answers must not hold the list: it is listed, with
    /// the reason, inside the limit.
    #[test]
    fn a_plugin_that_will_not_say_what_it_is_is_listed_with_the_reason() {
        let dir = tempfile::tempdir().unwrap();
        #[cfg(windows)]
        let path = {
            let path = dir.path().join("kilna-plugin-mute.cmd");
            std::fs::write(&path, "@ping -n 30 127.0.0.1 >NUL\r\n").unwrap();
            path
        };
        #[cfg(not(windows))]
        let path = {
            use std::os::unix::fs::PermissionsExt;
            let path = dir.path().join("kilna-plugin-mute");
            std::fs::write(&path, "#!/bin/sh\nsleep 30\n").unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            path
        };

        let started = std::time::Instant::now();
        let plugin = describe_within(
            &path,
            "kilna-plugin-mute",
            None,
            std::time::Duration::from_millis(400),
        );

        assert!(
            started.elapsed() < std::time::Duration::from_secs(10),
            "held for {:?}",
            started.elapsed()
        );
        assert!(!plugin.usable);
        assert!(plugin.manifest.is_none());
        assert!(
            plugin
                .reason
                .as_ref()
                .is_some_and(|reason| reason.key == "plugins.why.silent"
                    && reason.english().contains("did not say what it is")),
            "{:?}",
            plugin.reason
        );
    }

    /// A plugin asked what it is can answer in the window's language (v1.40,
    /// ADR 0216): settings it words itself, in a language kilna has not got.
    #[test]
    fn a_plugin_describes_itself_in_the_windows_language() {
        let dir = tempfile::tempdir().unwrap();
        for (language, label) in [("", "Quality"), ("ru", "Kachestvo")] {
            std::fs::write(
                dir.path().join(format!("said-{language}.json")),
                format!(r#"{{"protocol_version":1,"name":"{label}","version":"1.0.0"}}"#),
            )
            .unwrap();
        }
        #[cfg(windows)]
        let path = {
            let path = dir.path().join("kilna-plugin-polyglot.cmd");
            std::fs::write(&path, "@type \"%~dp0said-%KILNA_LANGUAGE%.json\"\r\n").unwrap();
            path
        };
        #[cfg(not(windows))]
        let path = {
            use std::os::unix::fs::PermissionsExt;
            let path = dir.path().join("kilna-plugin-polyglot");
            std::fs::write(
                &path,
                "#!/bin/sh\ncat \"$(dirname \"$0\")/said-$KILNA_LANGUAGE.json\"\n",
            )
            .unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            path
        };
        let named = |language: Option<&str>| {
            for _ in 0..50 {
                let asked = describe_within(&path, "polyglot", language, DESCRIBE_TIMEOUT);
                if let Some(manifest) = asked.manifest {
                    return manifest.name;
                }
                // "Text file busy", as in `discovered`.
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            panic!("the plugin never said what it is");
        };

        assert_eq!(named(Some("ru")), "Kachestvo");
        assert_eq!(named(None), "Quality");
    }

    /// A stand-in that never answers, beside `dir`'s other plugins.
    fn a_mute_plugin(dir: &Path, name: &str) {
        let plugins = dir.join("plugins");
        std::fs::create_dir_all(&plugins).unwrap();
        #[cfg(windows)]
        std::fs::write(
            plugins.join(format!("{name}.cmd")),
            "@ping -n 30 127.0.0.1 >NUL\r\n",
        )
        .unwrap();
        #[cfg(not(windows))]
        {
            use std::os::unix::fs::PermissionsExt;
            let path = plugins.join(name);
            std::fs::write(&path, "#!/bin/sh\nsleep 30\n").unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
    }

    /// Running a command asks only the plugin it is about: one that never answers
    /// does not hold it for its limit.
    #[test]
    fn one_plugin_is_found_without_asking_the_others() {
        let dir = tempfile::tempdir().unwrap();
        a_mute_plugin(dir.path(), "kilna-plugin-mute");
        fake_plugin(
            dir.path(),
            "kilna-plugin-quick",
            r#"{"protocol_version":1,"name":"quick","version":"1.0.0"}"#,
        );

        let started = std::time::Instant::now();
        let found = find(dir.path(), "kilna-plugin-quick").expect("it is there");

        assert!(found.usable, "{:?}", found.reason);
        assert!(
            started.elapsed() < std::time::Duration::from_secs(3),
            "held for {:?}",
            started.elapsed()
        );
        assert!(find(dir.path(), "kilna-plugin-nobody").is_none());
    }

    /// Those that never answer cost the list their limit once, not once each.
    #[test]
    fn the_list_takes_as_long_as_the_slowest_plugin_not_all_of_them() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["kilna-plugin-a", "kilna-plugin-b", "kilna-plugin-c"] {
            a_mute_plugin(dir.path(), name);
        }

        let started = std::time::Instant::now();
        let listed = discovered(dir.path());

        let elapsed = started.elapsed();
        let mutes: Vec<_> = listed
            .iter()
            .filter(|plugin| plugin.executable.starts_with("kilna-plugin-") && !plugin.usable)
            .collect();
        assert!(mutes.len() >= 3, "{listed:?}");
        assert!(
            elapsed < DESCRIBE_TIMEOUT * 2,
            "three in a row would be {:?}; took {elapsed:?}",
            DESCRIBE_TIMEOUT * 3
        );
    }

    /// A manifest at odds with itself is listed with what is wrong with it and
    /// cannot be run: its form could not be drawn.
    #[test]
    fn a_plugin_whose_manifest_contradicts_itself_is_unusable_with_the_reason() {
        let dir = tempfile::tempdir().unwrap();
        let path = fake_plugin(
            dir.path(),
            "kilna-plugin-odd",
            r#"{"protocol_version":1,"name":"odd","version":"1.0.0","settings":[
                {"key":"a","label":"A","type":"choice","options":[]}]}"#,
        );

        let plugin = describe(&path, "kilna-plugin-odd");

        assert!(!plugin.usable);
        assert!(plugin.manifest.is_some(), "what it said is still shown");
        assert!(
            plugin
                .reason
                .as_ref()
                .is_some_and(|reason| reason.english().contains("nothing to choose")),
            "{:?}",
            plugin.reason
        );
    }
}
