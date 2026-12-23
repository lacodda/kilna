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
//! A plugin may offer `links` too (v0.226): it is handed every release of
//! the open space that goes out through it - the ones out already as well,
//! so it knows which of what the platform holds are linked - and answers
//! with the ones it found there, each with its link and the day it is out,
//! and with what it did not link and why. Nothing is kept until the person
//! keeps it.
//!
//! A plugin may offer `numbers` too (v0.227, ADR 0126): it is handed the
//! releases of the open space that are out through it with their links, and
//! answers with what the platform counts of each - under the keys a
//! release's numbers are kept by (ADR 0100): `views`, `likes`, `comments`,
//! `watch_hours`, `avg_view_seconds`, `avg_view_pct`, `subscribers`,
//! `impressions`, `ctr` - and with what it could not read and why. A number
//! is tied to its release by the release's own link, so kilna keeps them at
//! once, as one gesture.
//!
//! A plugin may offer `comments` and `reply` too (v0.228, ADR 0127).
//! `comments` is handed the releases of the open space that are out through
//! it with their links, `since` - the latest day a comment it read before
//! was written, none on its first read - and `open`, the threads it read
//! that still wait for an answer. It answers with the threads written since
//! that day and the open ones it found again: each with its id there, its
//! release when it is under one, who wrote it, when, what they said, its
//! link, and the channel's own answer when the channel gave one there. The
//! channel's own comments are not among them. kilna keeps them at once, as
//! one gesture: a thread it has not met becomes a comment - posted when it
//! was answered there - and one still waiting takes the answer the channel
//! gave it there. `reply` is handed one comment's thread and the answer
//! written in kilna, and answers with `posted` once the platform has it.
//! Each thread may name the channel it was written on, which kilna files it
//! under, and say its day is `rough`: a page's reckoning (v0.229).
//!
//! A plugin may offer `pins` too (v0.229, ADR 0128). It is handed the
//! releases of the open space that are out through it, and looks: each
//! release whose pinned comment is not up there as its words now say comes
//! back as one to `post`, to `change` or `found`, and nothing is written.
//! kilna keeps what the plugin keeps of the found ones at once. The person
//! ticks which go, and `pins` is handed them again under `act`: each comes
//! back `posted` or `changed`, with what the plugin keeps of its release,
//! which kilna keeps as one gesture.
//!
//! A plugin may offer `availability` and `set_availability` too (v0.249, ADR
//! 0144). The first is handed the releases of the open space that are out
//! through it, and says who can see each there now: `open`, `unlisted`,
//! `private` or `deleted`. The second is handed one `release` and the `state`
//! to give it - never `deleted`: kilna asks no platform to take a thing down
//! for good - and answers with the state it stands in after. Both answer
//! under `availability`, and so may `numbers`, which reads the same videos;
//! kilna keeps what changed at once, as one gesture.
//!
//! A plugin may offer `playlists` and `set_playlists` too (v0.253, ADR 0148).
//! The first is handed the releases of the open space that are out through it
//! and the playlists the space keeps - each with its id, its name and its
//! page, when kilna knows one - and answers with the channel's playlists:
//! each with what is in it, in its order, the release each video is, and the
//! playlist of kilna's it is when its page says so. Under `prices` it says
//! what each change costs of its allowance: `make`, `change`, `add`,
//! `remove`, `move`. The second is handed the same releases and how each
//! playlist a person settled is to stand: its name, its page (with none, it
//! is made), and, where they are to change, its text and the releases it is
//! to hold, in order. It is told how a playlist is to stand, not what to do, so asked
//! again it goes on from where it stopped; it answers with each playlist as
//! it stands after, under `playlists`, and with what was `left` undone. A
//! video no release names stays where it is, and no playlist is deleted.
//! `publish` is handed the playlists its release stands in, and may answer
//! with the ones it put it in, so a playlist made there takes its page here.
//!
//! A plugin that stops because the platform's allowance is spent, or the
//! space is not signed in, says so with `stop` beside its `error`: the
//! release can still go out by hand, and the window offers that.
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

/// The command that finds the open space's releases on the platform.
pub const LINKS: &str = "links";

/// How long a `sign_in` may take: a person signs in, in a browser.
pub const SIGNING_IN: Duration = Duration::from_secs(600);

/// How long a `check` may take.
pub const CHECKING: Duration = Duration::from_secs(120);

/// How long `links` may take: it reads a whole channel, page by page.
pub const LINKING: Duration = Duration::from_secs(300);

/// The command that reads the numbers of the open space's releases.
pub const NUMBERS: &str = "numbers";

/// How long `numbers` may take: a plugin whose platform refuses its API may
/// read each release's page instead, a few seconds each.
pub const COUNTING: Duration = Duration::from_secs(1800);

/// The command that reads what the audience wrote under the open space's
/// releases.
pub const COMMENTS: &str = "comments";

/// The command that posts an answer written in kilna under its comment.
pub const REPLY: &str = "reply";

/// How long `comments` may take: a first read goes through a channel's
/// whole history, and a plugin whose platform refuses its API may read each
/// release's page instead.
pub const HEARING: Duration = Duration::from_secs(1800);

/// How long a `reply` may take: one post.
pub const REPLYING: Duration = Duration::from_secs(120);

/// The command that looks for the releases whose pinned comment is not up
/// as written, and puts up the ones the person chose.
pub const PINS: &str = "pins";

/// How long `pins` may take: a look under every video, or a post each.
pub const PINNING: Duration = Duration::from_secs(900);

/// The command that says who can see the open space's releases there.
pub const AVAILABILITY: &str = "availability";

/// The command that opens or closes one release there.
pub const SET_AVAILABILITY: &str = "set_availability";

/// How long `availability` may take: a page of videos at a time.
pub const OBSERVING: Duration = Duration::from_secs(300);

/// How long a `set_availability` may take: one change.
pub const CLOSING: Duration = Duration::from_secs(120);

/// The command that reads the channel's playlists with what is in them.
pub const PLAYLISTS: &str = "playlists";

/// The command that brings the channel's playlists to what kilna keeps.
pub const SET_PLAYLISTS: &str = "set_playlists";

/// How long either may take: a channel of playlists read page by page, or a
/// day's allowance of changes made one after another.
pub const SORTING: Duration = Duration::from_secs(1800);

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

/// A release a plugin found on its platform, as `links` says it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(rename = "PlatformFind")]
pub struct Found {
    /// The release, by its id.
    pub release: String,
    /// Its link there.
    pub url: String,
    /// The day it is out, `YYYY-MM-DD`; none for one booked to go out later.
    #[serde(default)]
    #[ts(optional)]
    pub out_on: Option<String>,
    /// What the platform calls it.
    #[serde(default)]
    #[ts(optional)]
    pub title: Option<String>,
    /// What the person should know of the match, in the plugin's words: that
    /// it went out on another day than planned.
    #[serde(default)]
    #[ts(optional)]
    pub note: Option<String>,
}

/// Something `links` did not link, and why, in the plugin's words: two
/// videos of one title, a draft not booked yet, one no release names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(rename = "PlatformLeft")]
pub struct Left {
    /// What it is called, here or there.
    pub title: String,
    /// Why it was not linked.
    pub why: String,
    /// The release it is about, when it is about one.
    #[serde(default)]
    #[ts(optional)]
    pub release: Option<String>,
    /// Its link there, when it is there.
    #[serde(default)]
    #[ts(optional)]
    pub url: Option<String>,
}

/// The numbers a plugin read of one release, as `numbers` says them.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Reading {
    /// The release, by its id.
    pub release: String,
    /// Each number by its key. One the platform does not say - likes a
    /// video hides - is left out, never sent as nought; a value that is not
    /// a number is passed over rather than refusing the whole answer.
    #[serde(default)]
    pub values: Map<String, Value>,
}

impl Reading {
    /// Its numbers: every value that is a finite number, by its key.
    pub fn numbers(&self) -> std::collections::BTreeMap<String, f64> {
        self.values
            .iter()
            .filter_map(|(key, value)| {
                let number = value.as_f64().filter(|number| number.is_finite())?;
                Some((key.clone(), number))
            })
            .collect()
    }
}

/// A comment the audience wrote on the platform, as `comments` reads it:
/// the first comment of a thread, with the channel's answer under it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Thread {
    /// The thread, by the platform's own id.
    pub id: String,
    /// The release it was written under, by its id - none for one under
    /// something kilna did not hand over.
    #[serde(default)]
    pub release: Option<String>,
    /// Who wrote it, as the platform shows them.
    #[serde(default)]
    pub author: Option<String>,
    /// What they said, as plain text.
    pub body: String,
    /// When they wrote it, an instant: only its day is kept.
    #[serde(default)]
    pub at: Option<String>,
    /// Where it stands there.
    #[serde(default)]
    pub url: Option<String>,
    /// The channel's latest answer under it, when the channel gave one.
    #[serde(default)]
    pub reply: Option<String>,
    /// The name of the channel or account it was written on there (v0.229):
    /// the word kilna files it under, in the form the person already uses.
    /// None files it under the platform's name.
    #[serde(default)]
    pub channel: Option<String>,
    /// Its day is a reckoning - a page that says "3 weeks ago" - not the
    /// platform's record (v0.229): a comment typed or pasted in before keeps
    /// its own day over it.
    #[serde(default)]
    pub rough: bool,
}

/// A release's pinned comment, as `pins` says it (v0.229): when it looked,
/// one `post` - the channel has no comment there - one to `change` - it has
/// one that says something else - or one `found` saying the words already;
/// once done, `posted` or `changed`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Pin {
    /// The release, by its id.
    pub release: String,
    pub how: String,
    /// The words it says, or will.
    #[serde(default)]
    pub text: String,
    /// The channel's comment there: the one to change, or the one found or
    /// put up - handed back as the plugin gave it.
    #[serde(default)]
    pub comment: Option<String>,
    /// What the comment to change says there now.
    #[serde(default)]
    pub was: Option<String>,
    /// Where it stands there.
    #[serde(default)]
    pub url: Option<String>,
    /// What the plugin keeps of the release under its own name, whole: none
    /// for one only looked at.
    #[serde(default)]
    pub meta: Map<String, Value>,
}

/// Who can see a release on its platform, as a plugin read it there or left
/// it (v0.249).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Open {
    /// The release, by its id.
    pub release: String,
    /// `open`, `unlisted`, `private` or `deleted`.
    pub state: String,
    /// What the platform says of why, in the plugin's words: that it waits
    /// there to go public on another day.
    #[serde(default)]
    pub reason: Option<String>,
}

/// A playlist of the channel, as a plugin read it there or left it (v0.253).
/// Kept as it is said until the next reading.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChannelPlaylist {
    /// The platform's own id of it.
    pub id: String,
    /// Its page.
    pub url: String,
    pub title: String,
    /// The text under it, as it stands there.
    #[serde(default)]
    pub description: String,
    /// `open`, `unlisted` or `private`.
    #[serde(default)]
    pub state: String,
    /// The one of kilna's it is, by its id, when its page says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playlist: Option<String>,
    /// Whether it stands on the channel's front page (v1.24); none when the
    /// plugin did not look.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub featured: Option<bool>,
    /// What is in it, in its order; none when the plugin did not read it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub items: Option<Vec<ChannelItem>>,
}

/// A video in a playlist of the channel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChannelItem {
    pub url: String,
    #[serde(default)]
    pub title: String,
    /// The release of the space it is; none for a video kilna does not know.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<String>,
}

/// An answer the platform took, as `reply` says it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Posted {
    /// The answer, by the platform's own id.
    pub id: String,
    /// Where it stands there, when the plugin says.
    #[serde(default)]
    pub url: Option<String>,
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
    call("publish", command, subject, settings, folders, language)
}

/// A command about the plugin's own account (v0.240): on nothing of the
/// space's, so its subject is empty.
pub fn account_payload(
    command: &str,
    settings: &Map<String, Value>,
    folders: &Folders,
    language: Option<&str>,
) -> Result<Vec<u8>> {
    let nothing = Value::Object(Map::new());
    call("account", command, nothing, settings, folders, language)
}

fn call(
    target: &'static str,
    command: &str,
    subject: Value,
    settings: &Map<String, Value>,
    folders: &Folders,
    language: Option<&str>,
) -> Result<Vec<u8>> {
    Ok(serde_json::to_vec(&Call {
        command,
        target,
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

    /// What is asked about the plugin's own account is about nothing of the
    /// space's (v0.240).
    #[test]
    fn a_call_about_the_account_has_an_empty_subject() {
        let dir = tempfile::tempdir().unwrap();
        let folders = Folders::of(dir.path(), "kilna-plugin-demo", "studio").unwrap();
        let written = account_payload(SIGN_IN, &Map::new(), &folders, None).unwrap();
        let read: Value = serde_json::from_slice(&written).unwrap();

        assert_eq!(read["target"], "account");
        assert_eq!(read["command"], "sign_in");
        assert_eq!(read["subject"], json!({}));
        assert_eq!(read["folders"]["machine"], json!(folders.machine));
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
    fn what_links_found_is_read_with_what_it_left() {
        let outcome: crate::plugin::Outcome = serde_json::from_value(json!({
            "links": [
                { "release": "r1", "url": "https://x.test/v/1", "out_on": "2026-12-03" },
                { "release": "r2", "url": "https://x.test/v/2", "note": "a day late" }
            ],
            "left": [{ "title": "Dawn", "why": "two videos of that title" }]
        }))
        .unwrap();

        assert_eq!(outcome.links.len(), 2);
        assert_eq!(outcome.links[0].out_on.as_deref(), Some("2026-12-03"));
        assert_eq!(outcome.links[1].out_on, None);
        assert_eq!(outcome.left[0].release, None);
    }

    #[test]
    fn numbers_read_are_the_values_that_are_numbers() {
        let outcome: crate::plugin::Outcome = serde_json::from_value(json!({
            "numbers": [
                { "release": "r1", "values": { "views": 1200, "likes": null, "comments": "7" } },
                { "release": "r2" }
            ]
        }))
        .unwrap();

        assert_eq!(outcome.numbers.len(), 2);
        assert_eq!(
            outcome.numbers[0].numbers(),
            std::collections::BTreeMap::from([("views".to_owned(), 1200.0)])
        );
        assert!(outcome.numbers[1].numbers().is_empty());
    }

    #[test]
    fn a_big_file_is_given_longer() {
        assert!(allowance(1_000_000_000) > allowance(1_000));
        assert!(allowance(0) >= Duration::from_secs(1200));
    }
}
