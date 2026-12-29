//! The releases of kilna and of its plugins: whether a newer one is out, and
//! which of kilna's two lines this machine follows (v1.38, ADR 0192).
//!
//! The stable line is what everybody gets. The alpha is early builds of the
//! next major version, numbered `2.0.0-alpha.3`, for whoever asked for them in
//! Settings. Both lie among the project's releases on GitHub, an alpha marked
//! there as a pre-release: "the latest release" is always a stable one, and an
//! alpha is looked for in the list.
//!
//! All of it is read off the site, as a browser would, and nothing off GitHub's
//! API: that one takes sixty questions an hour from one address on the network,
//! from everybody and every program behind it together.

use std::cmp::Reverse;
use std::path::Path;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use semver::Version;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::Result;

/// The site the releases are on.
const SITE: &str = "https://github.com/";
/// Where the project's newest stable release is.
const LATEST: &str = "https://github.com/lacodda/kilna/releases/latest";
/// The releases it put out last, of both lines, as a reader of feeds gets them.
const RECENT: &str = "https://github.com/lacodda/kilna/releases.atom";
/// The project's releases as a person sees them.
const PAGES: &str = "https://github.com/lacodda/kilna/releases";
/// The file of a release that says what it brings and how it is signed.
const FEED: &str = "latest.json";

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

/// One release, by its page on the site.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Release {
    version: String,
    page: String,
}

/// Nothing was learnt: nobody answered, or not as was asked. The log says why.
#[derive(Debug, PartialEq, Eq)]
struct Silence;

type Learnt<T> = std::result::Result<T, Silence>;

/// The newest of `releases` that `comes` to this system - by its number, not
/// by its day: a mend of the stable line put out after an alpha is behind it.
fn newest(
    mut releases: Vec<Release>,
    comes: impl Fn(&str) -> Learnt<bool>,
) -> Learnt<Option<Release>> {
    releases.sort_by_key(|release| Reverse(number(&release.version)));
    for release in releases {
        if comes(&release.version)? {
            return Ok(Some(release));
        }
    }
    Ok(None)
}

/// Asks the site, following where a page leads as many as `redirects` times.
fn agent(redirects: u32) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        // A refusal is read, and not only reported.
        .http_status_as_error(false)
        .max_redirects(redirects)
        .user_agent("kilna")
        .build()
        .new_agent()
}

/// What did not answer, for whoever reads the log.
fn unanswered(address: &str, why: &dyn std::fmt::Display) {
    crate::log::warn("updates", &format!("{address} did not answer: {why}"));
}

/// What stands at `address`; none when nothing does.
fn read(address: &str) -> Learnt<Option<String>> {
    // A file of a release is kept elsewhere, and its address leads there.
    let mut answer = agent(5).get(address).call().map_err(|cause| {
        unanswered(address, &cause);
        Silence
    })?;
    if answer.status() == 404 {
        return Ok(None);
    }
    if !answer.status().is_success() {
        unanswered(address, &answer.status());
        return Err(Silence);
    }
    answer
        .body_mut()
        .read_to_string()
        .map(Some)
        .map_err(|cause| {
            unanswered(address, &cause);
            Silence
        })
}

/// The release `address`, a repository's `/releases/latest`, leads to. None
/// when nothing answered, or nothing was released.
///
/// The page sends whoever opens it on to the newest release, whose tag ends
/// the address: that is all there is to know.
fn latest(address: &str) -> Option<Release> {
    // Where the page leads is the answer: it is read rather than followed.
    let agent = agent(0);
    let mut address = address.to_owned();
    // A repository under a new name leads there first.
    for _ in 0..3 {
        let answer = agent.head(&address).call();
        let answer = answer.map_err(|cause| unanswered(&address, &cause)).ok()?;
        let Some(next) = answer.headers().get("location") else {
            if !answer.status().is_success() {
                unanswered(&address, &answer.status());
            }
            return None;
        };
        let next = next.to_str().ok()?;
        if let Some(found) = tagged(next) {
            return Some(found);
        }
        if !next.starts_with(SITE) {
            return None;
        }
        next.clone_into(&mut address);
    }
    None
}

/// The release a page of the site is of, by the address of the page.
fn tagged(page: &str) -> Option<Release> {
    let (_, tag) = page.strip_prefix(SITE)?.split_once("/releases/tag/")?;
    (!tag.is_empty()).then(|| Release {
        version: tag.trim_start_matches('v').to_owned(),
        page: page.to_owned(),
    })
}

/// The releases a feed lists, by the link each entry has to its page. An address
/// in the words of a release is no link of the feed: they are escaped there.
fn listed(feed: &str) -> Vec<Release> {
    feed.split("<link ")
        .skip(1)
        .filter_map(|link| {
            let (link, _) = link.split_once('>')?;
            let (_, address) = link.split_once("href=\"")?;
            tagged(address.split_once('"')?.0)
        })
        .collect()
}

/// Where the release `version` says what it brings.
fn feed_of(version: &str) -> String {
    format!("{PAGES}/download/v{version}/{FEED}")
}

/// Whether what a release says of itself, its [`FEED`], names a file for
/// `system`. An alpha is not built for every one of them.
fn names(feed: &str, system: &str) -> bool {
    serde_json::from_str::<Value>(feed).is_ok_and(|feed| feed["platforms"].get(system).is_some())
}

/// Whether this system can be updated to the release `version`.
fn comes_here(version: &str) -> Learnt<bool> {
    let Some(system) = tauri_plugin_updater::target() else {
        return Ok(false);
    };
    Ok(read(&feed_of(version))?.is_some_and(|feed| names(&feed, &system)))
}

/// The newest release of either line, `stable` being the newest of its own: the
/// list is of the last few alone, and early builds in a row push that one out.
fn of_either_line(stable: Option<Release>) -> Option<Release> {
    let mut releases = listed(&read(RECENT).ok()??);
    releases.extend(stable);
    newest(releases, comes_here).ok()?
}

/// Where the newest release of a repository is, by its address. Only GitHub
/// keeps one where kilna looks.
pub fn releases_of(repository: &str) -> Option<String> {
    let path = repository
        .trim()
        .strip_prefix(SITE)?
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
    (plain(owner) && plain(name)).then(|| format!("{SITE}{owner}/{name}/releases/latest"))
}

fn against(current: &str, latest: Option<&Release>) -> UpdateCheck {
    UpdateCheck {
        current: current.to_owned(),
        newer: latest.is_some_and(|latest| is_newer(&latest.version, current)),
        latest: latest.map(|latest| latest.version.clone()),
        url: latest.map(|latest| latest.page.clone()),
    }
}

/// Whether `current` is behind the newest release, which is at `address`
/// ([`releases_of`]). A machine offline, or a page that cannot be read, says
/// nothing is known rather than failing.
pub fn check_at(address: &str, current: &str) -> UpdateCheck {
    against(current, latest(address).as_ref())
}

/// Whether kilna `current` is behind the newest one its channel gives. What
/// is learnt of the stable line on the way is kept.
pub fn check(app_dir: &Path, current: &str) -> UpdateCheck {
    let stable = latest(LATEST);
    let found = match following(app_dir).channel {
        Channel::Stable => stable.clone(),
        Channel::Alpha => of_either_line(stable.clone()),
    };
    if let Some(stable) = stable
        && let Err(cause) = follow(app_dir, |kept| kept.stable = Some(stable.version))
    {
        crate::log::warn(
            "updates",
            &format!("the newest stable was not kept: {cause}"),
        );
    }
    against(current, found.as_ref())
}

/// Where the newest release of the alpha channel says what it brings; none
/// when nothing answered. The stable line needs no asking: GitHub keeps its
/// newest at one address, which is the one kilna is built with.
pub fn alpha_feed() -> Option<String> {
    of_either_line(latest(LATEST)).map(|newest| feed_of(&newest.version))
}

/// The page of the release `version`.
pub fn page_of(version: &str) -> String {
    format!("{PAGES}/tag/v{version}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(version: &str) -> Release {
        tagged(&page_of(version)).unwrap()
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
    fn the_newest_is_the_one_by_number_that_this_system_can_take() {
        // As the site lists them: a mend of the stable line after an alpha.
        let out = ["2.0.0-alpha.9", "1.40.1", "2.0.0-alpha.10", "1.40.0"].map(release);
        let found = |comes: &dyn Fn(&str) -> Learnt<bool>| {
            newest(out.to_vec(), comes).map(|one| one.map(|one| one.version))
        };
        assert_eq!(found(&|_| Ok(true)), Ok(Some("2.0.0-alpha.10".into())));
        // Where no early build is made, the stable line goes on coming.
        assert_eq!(
            found(&|version| Ok(!is_early(version))),
            Ok(Some("1.40.1".into()))
        );
        assert_eq!(found(&|_| Ok(false)), Ok(None));
        // One that could not be asked about is not passed over for an older.
        assert_eq!(found(&|_| Err(Silence)), Err(Silence));
        // The major out, the alpha channel gives it.
        let out = ["2.0.0-alpha.9", "2.0.0"].map(release).to_vec();
        assert_eq!(newest(out, |_| Ok(true)), Ok(Some(release("2.0.0"))));
    }

    #[test]
    fn a_feed_lists_the_releases_by_their_links_and_not_by_their_words() {
        let feed = r#"<feed>
  <link type="text/html" rel="alternate" href="https://github.com/someone/tide/releases"/>
  <entry>
    <link rel="alternate" type="text/html" href="https://github.com/someone/tide/releases/tag/v2.0.0-alpha.1"/>
    <content type="html">&lt;a href="https://github.com/someone/tide/releases/tag/v9.0.0"&gt;</content>
  </entry>
  <entry>
    <link rel="alternate" type="text/html" href="https://github.com/someone/tide/releases/tag/v1.4.0"/>
  </entry>
</feed>"#;
        let found: Vec<_> = listed(feed).into_iter().map(|one| one.version).collect();
        assert_eq!(found, ["2.0.0-alpha.1", "1.4.0"]);
        assert_eq!(listed("Whoa there!"), []);
    }

    #[test]
    fn a_release_comes_to_the_systems_it_names() {
        let feed = r#"{ "platforms": { "windows-x86_64": { "url": "…" } } }"#;
        assert!(names(feed, "windows-x86_64"));
        assert!(!names(feed, "darwin-aarch64"));
        for wrong in ["", "{}", "[]", "Not Found"] {
            assert!(!names(wrong, "windows-x86_64"), "{wrong:?}");
        }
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
    fn the_newest_release_is_read_off_the_address_its_page_leads_to() {
        let page = "https://github.com/someone/kilna-plugin-tide/releases/tag/v1.4.0";
        let found = tagged(page).unwrap();
        assert_eq!(found.version, "1.4.0");
        assert_eq!(found.page, page);
        for wrong in [
            // Nothing was released there.
            "https://github.com/someone/kilna-plugin-tide/releases",
            "https://github.com/someone/kilna-plugin-tide/releases/tag/",
            "https://example.com/a/b/releases/tag/v9.0.0",
        ] {
            assert_eq!(tagged(wrong), None, "{wrong}");
        }
    }

    #[test]
    #[ignore = "asks github.com"]
    fn the_newest_kilna_is_found_without_the_api() {
        let found = check_at(LATEST, "1.39.0");
        assert!(found.newer, "{found:?}");
        assert!(
            found
                .url
                .is_some_and(|url| url.ends_with(&found.latest.unwrap()))
        );
        // One that was released nowhere, and one that is not there.
        for none in ["kilna-profiles", "no-such-repository"] {
            let at = releases_of(&format!("https://github.com/lacodda/{none}")).unwrap();
            assert_eq!(check_at(&at, "1.0.0").latest, None, "{none}");
        }
    }

    #[test]
    #[ignore = "asks github.com"]
    fn the_newest_of_either_line_is_found_without_the_api() {
        let found = of_either_line(latest(LATEST)).unwrap();
        assert!(!is_newer("2.0.0-alpha.1", &found.version), "{found:?}");
        assert_eq!(comes_here(&found.version), Ok(true));
        // A number nobody gave.
        assert_eq!(comes_here("0.0.0-alpha.1"), Ok(false));
    }

    #[test]
    fn a_repository_says_where_its_releases_are_and_nothing_else_does() {
        assert_eq!(
            releases_of("https://github.com/someone/kilna-plugin-tide.git").as_deref(),
            Some("https://github.com/someone/kilna-plugin-tide/releases/latest")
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
