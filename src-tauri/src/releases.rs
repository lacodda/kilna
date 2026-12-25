//! The releases of kilna and of its plugins: whether a newer one is out, and
//! which of kilna's two lines this machine follows (v1.38, ADR 0192).
//!
//! The stable line is what everybody gets. The alpha is early builds of the
//! next major version, numbered `2.0.0-alpha.3`, for whoever asked for them in
//! Settings. Both lie among the project's releases on GitHub, an alpha marked
//! there as a pre-release: "the latest release" is always a stable one, and an
//! alpha is looked for in the list.

use std::path::Path;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use semver::Version;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::Result;

/// The project's newest stable release.
const LATEST: &str = "https://api.github.com/repos/lacodda/kilna/releases/latest";
/// The releases it put out last, of both lines.
const RECENT: &str = "https://api.github.com/repos/lacodda/kilna/releases?per_page=20";
/// The project's releases as a person sees them.
const PAGES: &str = "https://github.com/lacodda/kilna/releases";
/// The file of a release that says what it brings and how it is signed.
const FEED: &str = "latest.json";

/// What the file an update comes as ends with, on this system. An alpha is
/// not built for every one of them.
const BUNDLE: &str = if cfg!(windows) {
    "-setup.exe"
} else if cfg!(target_os = "macos") {
    ".app.tar.gz"
} else {
    ".AppImage"
};

/// Which of kilna's lines this machine is given updates from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum Channel {
    /// Releases of the present major version.
    #[default]
    Stable,
    /// Early builds of the next one as well: whichever is newer.
    Alpha,
}

impl Channel {
    /// Whether a release numbered `version` comes through this channel.
    pub fn gives(self, version: &str) -> bool {
        self == Self::Alpha || !is_early(version)
    }
}

/// What this machine follows, kept beside the application: of the copy of
/// kilna on it, not of a space.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Following {
    pub channel: Channel,
    /// The newest stable release seen: where the way back from an alpha leads.
    pub stable: Option<String>,
}

const FILE: &str = "updates.json";

/// Held while the file is read and written back: the daily look writes what it
/// saw, a press in Settings what was chosen.
static WRITING: Mutex<()> = Mutex::new(());

pub fn following(app_dir: &Path) -> Following {
    std::fs::read_to_string(app_dir.join(FILE))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Change what is followed, and give it as it is then.
pub fn follow(app_dir: &Path, change: impl FnOnce(&mut Following)) -> Result<Following> {
    let _writing = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    let before = following(app_dir);
    let mut now = before.clone();
    change(&mut now);
    if now != before {
        std::fs::create_dir_all(app_dir)?;
        std::fs::write(app_dir.join(FILE), serde_json::to_string_pretty(&now)?)?;
    }
    Ok(now)
}

/// A version to compare by. One that is not written as semver asks for - a
/// plugin's `1.4` - goes by its numbers, and a part that is no number is 0.
fn number(version: &str) -> Version {
    let plain = version.trim().trim_start_matches('v');
    Version::parse(plain).unwrap_or_else(|_| {
        let mut parts = plain
            .split(['.', '-', '+'])
            .map(|part| part.parse().unwrap_or(0));
        let mut next = || parts.next().unwrap_or(0);
        Version::new(next(), next(), next())
    })
}

/// Whether `latest` is a later version than `current`: `2.0.0` after
/// `2.0.0-alpha.3`, and that after every `1.x`.
pub fn is_newer(latest: &str, current: &str) -> bool {
    number(latest) > number(current)
}

/// Whether `version` is an early build: one numbered `-alpha.3`.
pub fn is_early(version: &str) -> bool {
    !number(version).pre.is_empty()
}

/// The major version the alpha channel leads `current` to: the next one, or
/// the one its own early builds are of.
pub fn next_major(current: &str) -> u64 {
    let current = number(current);
    if current.pre.is_empty() {
        current.major + 1
    } else {
        current.major
    }
}

/// Whether a newer kilna is out, as the project's releases say.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct UpdateCheck {
    pub current: String,
    /// The newest release's version, when the releases could be read.
    pub latest: Option<String>,
    /// Its page, to download it from.
    pub url: Option<String>,
    pub newer: bool,
}

/// One release as the project's page on GitHub describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Release {
    version: String,
    page: Option<String>,
    files: Vec<String>,
}

impl Release {
    fn read(value: &Value) -> Option<Self> {
        Some(Self {
            version: value
                .get("tag_name")?
                .as_str()?
                .trim_start_matches('v')
                .to_owned(),
            page: value
                .get("html_url")
                .and_then(Value::as_str)
                .map(str::to_owned),
            files: value
                .get("assets")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|file| file.get("name")?.as_str().map(str::to_owned))
                .collect(),
        })
    }

    /// Whether this system can be updated to it.
    fn comes_here(&self) -> bool {
        self.files.iter().any(|file| file == FEED)
            && self.files.iter().any(|file| file.ends_with(BUNDLE))
    }
}

/// The newest of `releases` a channel gives this system - by its number, not
/// by its day: a mend of the stable line put out after an alpha is behind it.
fn newest(releases: &[Release], channel: Channel) -> Option<&Release> {
    releases
        .iter()
        .filter(|release| channel.gives(&release.version) && release.comes_here())
        .max_by_key(|release| number(&release.version))
}

/// Ask GitHub; none when nothing answered, or not in a shape kilna reads.
fn ask(address: &str) -> Option<Value> {
    let text = ureq::get(address)
        .config()
        .timeout_global(Some(Duration::from_secs(10)))
        .build()
        .header("User-Agent", "kilna")
        .header("Accept", "application/vnd.github+json")
        .call()
        .ok()?
        .body_mut()
        .read_to_string()
        .ok()?;
    serde_json::from_str(&text).ok()
}

/// The releases of both lines put out last.
fn recent() -> Option<Vec<Release>> {
    let answer = ask(RECENT)?;
    Some(
        answer
            .as_array()?
            .iter()
            .filter_map(Release::read)
            .collect(),
    )
}

/// Where the releases of a repository are asked for, by its address. Only
/// GitHub keeps them in a shape kilna reads.
pub fn releases_of(repository: &str) -> Option<String> {
    let path = repository
        .trim()
        .strip_prefix("https://github.com/")?
        .trim_end_matches('/')
        .trim_end_matches(".git");
    let (owner, name) = path.split_once('/')?;
    let plain = |part: &str| {
        !part.is_empty()
            && !part.starts_with('.')
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    (plain(owner) && plain(name))
        .then(|| format!("https://api.github.com/repos/{owner}/{name}/releases/latest"))
}

fn against(current: &str, latest: Option<&Release>) -> UpdateCheck {
    UpdateCheck {
        current: current.to_owned(),
        newer: latest.is_some_and(|latest| is_newer(&latest.version, current)),
        latest: latest.map(|latest| latest.version.clone()),
        url: latest.and_then(|latest| latest.page.clone()),
    }
}

/// Whether `current` of the project at `releases` is behind its newest one. A
/// machine offline, or a page that cannot be read, says nothing is known
/// rather than failing.
pub fn check_at(releases: &str, current: &str) -> UpdateCheck {
    let latest = ask(releases).as_ref().and_then(Release::read);
    against(current, latest.as_ref())
}

/// Whether kilna `current` is behind the newest one its channel gives. What
/// is learnt of the stable line on the way is kept.
pub fn check(app_dir: &Path, current: &str) -> UpdateCheck {
    let (found, stable) = match following(app_dir).channel {
        Channel::Stable => {
            let found = check_at(LATEST, current);
            let stable = found.latest.clone();
            (found, stable)
        }
        Channel::Alpha => {
            let recent = recent().unwrap_or_default();
            (
                against(current, newest(&recent, Channel::Alpha)),
                newest(&recent, Channel::Stable).map(|one| one.version.clone()),
            )
        }
    };
    if stable.is_some()
        && let Err(cause) = follow(app_dir, |kept| kept.stable = stable)
    {
        crate::log::warn(
            "updates",
            &format!("the newest stable was not kept: {cause}"),
        );
    }
    found
}

/// Where the newest release of the alpha channel says what it brings; none
/// when nothing answered. The stable line needs no asking: GitHub keeps its
/// newest at one address, which is the one kilna is built with.
pub fn alpha_feed() -> Option<String> {
    let recent = recent()?;
    let newest = newest(&recent, Channel::Alpha)?;
    Some(format!("{PAGES}/download/v{}/{FEED}", newest.version))
}

/// The page of the release `version`.
pub fn page_of(version: &str) -> String {
    format!("{PAGES}/tag/v{version}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(version: &str, files: &[&str]) -> Release {
        Release::read(&serde_json::json!({
            "tag_name": format!("v{version}"),
            "html_url": page_of(version),
            "assets": files.iter().map(|name| serde_json::json!({ "name": name })).collect::<Vec<_>>(),
        }))
        .unwrap()
    }

    fn whole(version: &str) -> Release {
        release(version, &[FEED, &format!("kilna{BUNDLE}")])
    }

    #[test]
    fn a_later_version_is_newer_and_an_equal_one_is_not() {
        assert!(is_newer("0.162.0", "0.161.0"));
        assert!(is_newer("v1.0.0", "0.166.3"));
        assert!(!is_newer("0.161.0", "0.161.0"));
        assert!(!is_newer("0.160.9", "0.161.0"));
        // A plugin numbered in two parts, or in words.
        assert!(is_newer("1.4", "1.3.9"));
        assert!(!is_newer("nightly", "0.1.0"));
    }

    #[test]
    fn early_builds_stand_between_two_majors_in_their_own_order() {
        let order = [
            "1.99.0",
            "2.0.0-alpha.1",
            "2.0.0-alpha.2",
            "2.0.0-alpha.10",
            "2.0.0",
        ];
        for pair in order.windows(2) {
            assert!(is_newer(pair[1], pair[0]), "{pair:?}");
            assert!(!is_newer(pair[0], pair[1]), "{pair:?}");
        }
        assert!(is_early("2.0.0-alpha.1") && !is_early("2.0.0"));
        assert_eq!(next_major("1.38.0"), 2);
        assert_eq!(next_major("2.0.0-alpha.3"), 2);
        assert_eq!(next_major("2.0.0"), 3);
    }

    #[test]
    fn a_channel_gives_the_newest_by_number_that_this_system_can_take() {
        // As GitHub lists them: a mend of the stable line after an alpha.
        let out = [
            release("2.0.0-alpha.4", &[FEED, "kilna.zip"]),
            whole("1.40.1"),
            whole("2.0.0-alpha.3"),
            whole("1.40.0"),
            release("2.0.0-alpha.5", &[]),
        ];
        let version = |channel| newest(&out, channel).map(|one| one.version.as_str());
        assert_eq!(version(Channel::Alpha), Some("2.0.0-alpha.3"));
        assert_eq!(version(Channel::Stable), Some("1.40.1"));
        // The major out, the alpha channel gives it.
        let out = [whole("2.0.0"), whole("2.0.0-alpha.9")];
        assert_eq!(newest(&out, Channel::Alpha).unwrap().version, "2.0.0");
        assert_eq!(newest(&[], Channel::Alpha), None);
    }

    #[test]
    fn what_is_followed_is_kept_and_a_machine_that_never_chose_is_on_the_stable() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(following(dir.path()), Following::default());
        follow(dir.path(), |kept| kept.channel = Channel::Alpha).unwrap();
        follow(dir.path(), |kept| kept.stable = Some("1.40.0".into())).unwrap();
        assert_eq!(
            following(dir.path()),
            Following {
                channel: Channel::Alpha,
                stable: Some("1.40.0".into()),
            }
        );
        // A channel this build does not know is no channel to guess at.
        std::fs::write(dir.path().join(FILE), r#"{ "channel": "nightly" }"#).unwrap();
        assert_eq!(following(dir.path()).channel, Channel::Stable);
    }

    #[test]
    fn a_repository_says_where_its_releases_are_and_nothing_else_does() {
        assert_eq!(
            releases_of("https://github.com/someone/kilna-plugin-tide.git").as_deref(),
            Some("https://api.github.com/repos/someone/kilna-plugin-tide/releases/latest")
        );
        for wrong in [
            "",
            "https://example.com/a/b",
            "http://github.com/a/b",
            "https://github.com/a",
            "https://github.com/a/b/c",
            "https://github.com/a/b?c=d",
            "https://github.com/../b",
        ] {
            assert_eq!(releases_of(wrong), None, "{wrong}");
        }
    }
}
