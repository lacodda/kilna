//! When the audience is listened to by itself (v1.14, ADR 0171): how often
//! comments are read off a platform, the hours nothing is done in, and what a
//! plugin that failed, or is short of its allowance, is spared.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::plugin::settings::PluginMonthQuota;

/// How often comments are read unless said otherwise, in minutes.
pub const EVERY: u32 = 60;
/// The bounds of it. Nought is never.
const LEAST: u32 = 15;
const MOST: u32 = 24 * 60;

/// The part of a month's allowance the background may spend: the rest is the
/// person's, whose own press must not find it gone.
const SHARE: f64 = 0.9;

/// Hours of the day nothing is read or put up in, `HH:MM` to `HH:MM`, over
/// midnight or not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct QuietHours {
    pub from: String,
    pub to: String,
}

impl QuietHours {
    /// Whether `time`, `HH:MM`, falls into them.
    pub fn hold(&self, time: &str) -> bool {
        let (from, to) = (self.from.as_str(), self.to.as_str());
        if from <= to {
            from <= time && time < to
        } else {
            time >= from || time < to
        }
    }
}

/// Refuse an interval or hours that say nothing.
pub fn check(every: u32, quiet: Option<&QuietHours>) -> Result<()> {
    if every != 0 && !(LEAST..=MOST).contains(&every) {
        return Err(Error::refused("background.badEvery")
            .param("least", LEAST)
            .param("most", MOST));
    }
    if let Some(quiet) = quiet
        && (!crate::time::is_clock_time(&quiet.from)
            || !crate::time::is_clock_time(&quiet.to)
            || quiet.from == quiet.to)
    {
        return Err(Error::refused("background.badQuiet"));
    }
    Ok(())
}

/// How the last turn at one plugin in one space went.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Turn {
    /// When, in seconds since 1970.
    pub at: u64,
    /// How many in a row have failed.
    #[serde(default)]
    pub failures: u32,
    /// Whether one ever went through: a plugin never signed in is no news,
    /// one that stopped working is.
    #[serde(default)]
    pub worked: bool,
}

impl Turn {
    /// Whether it is time for the next one, `every` minutes after this - and
    /// twice as long after each failure, up to a day.
    pub fn is_over(&self, every: u32, now: u64) -> bool {
        let wait = every.saturating_mul(1 << self.failures.min(10)).min(MOST);
        // A clock set back is no reason to wait for it to catch up.
        now < self.at || now - self.at >= u64::from(wait) * 60
    }
}

const FILE: &str = "audience.json";

/// The last turns, by space and plugin: kept beside the application, so a
/// kilna started again does not begin with a read of everything.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Turns(BTreeMap<String, Turn>);

impl Turns {
    pub fn read(app_dir: &Path) -> Self {
        std::fs::read_to_string(app_dir.join(FILE))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    fn key(space: &str, plugin: &str) -> String {
        format!("{space}/{plugin}")
    }

    pub fn is_due(&self, space: &str, plugin: &str, every: u32, now: u64) -> bool {
        self.0
            .get(&Self::key(space, plugin))
            .is_none_or(|turn| turn.is_over(every, now))
    }

    /// Keep how a turn went. Whether a failure is news: the first after one
    /// that went through.
    pub fn took(
        &mut self,
        app_dir: &Path,
        space: &str,
        plugin: &str,
        went: bool,
        now: u64,
    ) -> Result<bool> {
        let turn = self.0.entry(Self::key(space, plugin)).or_default();
        let news = !went && turn.worked && turn.failures == 0;
        turn.at = now;
        turn.failures = if went { 0 } else { turn.failures + 1 };
        turn.worked |= went;
        std::fs::create_dir_all(app_dir)?;
        std::fs::write(app_dir.join(FILE), serde_json::to_string_pretty(self)?)?;
        Ok(news)
    }
}

/// Whether what is left of a plugin's month is to be left to the person. By
/// the month's limit alone: `left` may be the day's, as YouTube's is, and a day
/// spent must not silence the rest of the month.
pub fn is_short(month: &[PluginMonthQuota]) -> bool {
    month.iter().any(|count| {
        count
            .limit
            .is_some_and(|limit| limit > 0.0 && count.used >= limit * SHARE)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quiet(from: &str, to: &str) -> QuietHours {
        QuietHours {
            from: from.into(),
            to: to.into(),
        }
    }

    #[test]
    fn quiet_hours_go_over_midnight_and_end_at_their_end() {
        let night = quiet("23:00", "08:00");
        for (time, held) in [
            ("22:59", false),
            ("23:00", true),
            ("03:00", true),
            ("07:59", true),
            ("08:00", false),
        ] {
            assert_eq!(night.hold(time), held, "{time}");
        }
        let noon = quiet("12:00", "14:00");
        assert!(noon.hold("13:00") && !noon.hold("14:00") && !noon.hold("03:00"));
    }

    #[test]
    fn an_interval_and_hours_that_say_nothing_are_refused() {
        assert!(check(0, None).is_ok(), "never is an answer");
        assert!(check(15, Some(&quiet("23:00", "08:00"))).is_ok());
        assert!(check(5, None).is_err());
        assert!(check(MOST + 1, None).is_err());
        assert!(check(60, Some(&quiet("08:00", "08:00"))).is_err());
        assert!(check(60, Some(&quiet("8", "09:00"))).is_err());
    }

    #[test]
    fn a_plugin_that_fails_is_asked_less_and_said_once() {
        let dir = tempfile::tempdir().unwrap();
        let mut turns = Turns::default();
        let hour = 60 * 60;
        let at = 1_000_000;
        assert!(turns.is_due("a", "p", 60, at), "never asked");
        assert!(
            !turns.took(dir.path(), "a", "p", false, at).unwrap(),
            "never signed in: no news"
        );
        assert!(!turns.took(dir.path(), "a", "p", true, at).unwrap());
        assert!(!turns.is_due("a", "p", 60, at + hour - 1));
        assert!(turns.is_due("a", "p", 60, at + hour));
        assert!(
            turns.is_due("b", "p", 60, at),
            "another space, another turn"
        );

        assert!(turns.took(dir.path(), "a", "p", false, at).unwrap());
        assert!(!turns.is_due("a", "p", 60, at + hour));
        assert!(turns.is_due("a", "p", 60, at + 2 * hour));
        assert!(
            !turns.took(dir.path(), "a", "p", false, at).unwrap(),
            "said already"
        );
        for _ in 0..40 {
            turns.took(dir.path(), "a", "p", false, at).unwrap();
        }
        assert!(turns.is_due("a", "p", 60, at + 24 * hour), "a day at most");

        let kept = Turns::read(dir.path());
        assert!(!kept.is_due("a", "p", 60, at + hour));
        assert!(kept.is_due("a", "p", 60, at - 1), "the clock was set back");
    }

    #[test]
    fn the_last_of_a_month_is_left_to_the_person() {
        let month = |used, left, limit| PluginMonthQuota {
            month: "2026-12".into(),
            used,
            left,
            limit,
            unit: "units".into(),
        };
        assert!(!is_short(&[]));
        assert!(!is_short(&[month(500.0, None, None)]), "no limit said");
        assert!(!is_short(&[month(89.0, None, Some(100.0))]));
        assert!(is_short(&[month(90.0, None, Some(100.0))]));
        assert!(
            !is_short(&[month(9.0, Some(0.0), None)]),
            "a day spent, not a month"
        );
    }
}
