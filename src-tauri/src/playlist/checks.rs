//! What there is to put right about a playlist, read off what is in it
//! (v0.252, ADR 0147; here rather than in the window since v1.12, for the
//! bell to read it in a space that is not open).
//!
//! Worked out once for every place that says it: the mark on its row, the
//! line over its releases, the finding on the first screen, the notice.
//! Nothing is stored: a check leaves the moment its playlist is put right.

use std::collections::HashSet;

use serde::Serialize;

use super::{PlaylistItem, PlaylistKind, PlaylistView, RELEASED, Season};
use crate::layout::shift_date;
use crate::profile::config::ProfileConfig;
use crate::release::Closed;

/// How long a playlist may stand empty before it is worth saying: one just
/// made is empty because it was just made.
const EMPTY_AFTER_DAYS: i64 = 14;
/// How long before its season a playlist is said to be due on the channel's
/// page, and how long after it, to be off it.
const SEASON_LEAD_DAYS: i64 = 7;
const SEASON_AFTER_DAYS: i64 = 14;

/// Where a seasonal playlist stands against a day of the year.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum SeasonPhase {
    Soon,
    On,
    Over,
}

#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PlaylistCheck {
    /// Releases in it that nobody can open any more, and how many are left
    /// to watch.
    Closed {
        items: Vec<PlaylistItem>,
        left: usize,
    },
    /// Excerpts in it - shorts - that are watched in a feed of their own.
    Short { items: Vec<PlaylistItem> },
    /// Its season is near, has come, or has just gone: `day` is its first
    /// day, or the last one once it is over.
    Season { phase: SeasonPhase, day: String },
    /// Nothing in it, for longer than it takes to fill one.
    Empty,
}

impl PlaylistCheck {
    /// The check as a thing to notice once: the same words for the same
    /// complaint, others once there is more to it. A season put away before
    /// it came is not said again once it has.
    pub fn complaint(&self) -> String {
        match self {
            Self::Closed { items, .. } => format!("closed:{}", items.len()),
            Self::Short { items } => format!("short:{}", items.len()),
            Self::Season { phase, day } => {
                let gone = if *phase == SeasonPhase::Over {
                    "over"
                } else {
                    "on"
                };
                format!("season:{gone}:{day}")
            }
            Self::Empty => "empty".to_owned(),
        }
    }
}

/// Whether nobody but its owner can open a release any more. One left to
/// those who have the link plays from a playlist like any other.
fn is_shut(item: &PlaylistItem) -> bool {
    item.status == RELEASED
        && item
            .availability
            .as_ref()
            .is_some_and(|one| one.state != Closed::Unlisted)
}

/// A day of the year in a year: the 29th of February is the 28th in most.
fn day_in(year: i32, day: &str) -> String {
    let date = format!("{year:04}-{day}");
    if day == "02-29" && !crate::time::is_date(&date) {
        return format!("{year:04}-02-28");
    }
    date
}

/// `days` after `date`, both `YYYY-MM-DD`. A date that is none comes back
/// as it is: a check says nothing about it rather than failing the list.
fn after(date: &str, days: i64) -> String {
    shift_date(date, days).unwrap_or_else(|_| date.to_owned())
}

/// Where a season stands on `today`, or none on the days it is nobody's
/// business. A season that has come, or is about to, is said over one that
/// has gone.
fn season_phase(season: &Season, today: &str) -> Option<(SeasonPhase, String)> {
    let year: i32 = today.get(..4)?.parse().ok()?;
    let mut over = None;
    for at in [year - 1, year, year + 1] {
        let from = day_in(at, &season.from);
        let end = if season.to < season.from { at + 1 } else { at };
        let to = day_in(end, &season.to);
        if from.as_str() <= today && today <= to.as_str() {
            return Some((SeasonPhase::On, from));
        }
        if after(&from, -SEASON_LEAD_DAYS).as_str() <= today && today < from.as_str() {
            return Some((SeasonPhase::Soon, from));
        }
        if to.as_str() < today && today <= after(&to, SEASON_AFTER_DAYS).as_str() {
            over = Some((SeasonPhase::Over, to));
        }
    }
    over
}

/// The kinds of work that are excerpts of another: a short, cut from a clip.
pub fn excerpts(config: &ProfileConfig) -> HashSet<&str> {
    config
        .work_kinds
        .iter()
        .filter(|kind| kind.excerpt)
        .map(|kind| kind.key.as_str())
        .collect()
}

/// What there is to put right about a playlist: nothing for one set aside,
/// which is out of use as it stands. `featured` is whether it stands on the
/// channel's front page, when that is known: a season brought forward already,
/// or already taken off, asks for nothing.
pub fn checks_of(
    view: &PlaylistView,
    excerpts: &HashSet<&str>,
    today: &str,
    featured: Option<bool>,
) -> Vec<PlaylistCheck> {
    let (playlist, items) = (&view.playlist, &view.items);
    if playlist.aside {
        return Vec::new();
    }
    let mut found = Vec::new();
    let made = playlist.created_at.get(..10).unwrap_or_default();

    let shut: Vec<PlaylistItem> = items.iter().filter(|one| is_shut(one)).cloned().collect();
    if !shut.is_empty() {
        let out = items.iter().filter(|one| one.status == RELEASED).count();
        found.push(PlaylistCheck::Closed {
            left: out - shut.len(),
            items: shut,
        });
    }
    let shorts: Vec<PlaylistItem> = items
        .iter()
        .filter(|one| excerpts.contains(one.work_kind.as_str()))
        .cloned()
        .collect();
    if !shorts.is_empty() {
        found.push(PlaylistCheck::Short { items: shorts });
    }

    let phase = playlist
        .season
        .as_ref()
        .filter(|_| playlist.kind == PlaylistKind::Season)
        .and_then(|season| season_phase(season, today));
    let due = phase
        .as_ref()
        .is_some_and(|(phase, _)| *phase != SeasonPhase::Over);
    // Gone before the playlist was made, a season was never on the page.
    if let Some((phase, day)) = phase
        && !(phase == SeasonPhase::Over && day.as_str() < made)
        && featured != Some(phase != SeasonPhase::Over)
    {
        found.push(PlaylistCheck::Season { phase, day });
    }
    if items.is_empty() && (due || after(made, EMPTY_AFTER_DAYS).as_str() <= today) {
        found.push(PlaylistCheck::Empty);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::playlist::{Playlist, PlaylistOrder};
    use crate::release::Availability;

    const TODAY: &str = "2026-12-10";

    fn item(id: &str) -> PlaylistItem {
        PlaylistItem {
            release_id: id.to_owned(),
            work_id: format!("w-{id}"),
            title: format!("Song {id}"),
            work_kind: "video".to_owned(),
            door: "youtube".to_owned(),
            status: RELEASED.to_owned(),
            day: Some("2026-11-01".to_owned()),
            availability: None,
        }
    }

    fn shut(id: &str, state: Closed) -> PlaylistItem {
        PlaylistItem {
            availability: Some(Availability {
                state,
                since: "2026-12-01".to_owned(),
                reason: None,
            }),
            ..item(id)
        }
    }

    fn view(items: Vec<PlaylistItem>, change: impl FnOnce(&mut Playlist)) -> PlaylistView {
        let mut playlist = Playlist {
            id: "pl".to_owned(),
            profile_id: "p".to_owned(),
            title: "Night Roads".to_owned(),
            kind: PlaylistKind::Theme,
            topic: None,
            rule: None,
            description: None,
            hashtags: Vec::new(),
            season: None,
            ordering: PlaylistOrder::Oldest,
            url: None,
            aside: false,
            one_of_topic: false,
            position: 0,
            created_at: "2026-01-05T10:00:00Z".to_owned(),
            updated_at: "2026-01-05T10:00:00Z".to_owned(),
        };
        change(&mut playlist);
        PlaylistView { playlist, items }
    }

    fn checks(view: &PlaylistView) -> Vec<PlaylistCheck> {
        checks_of(view, &HashSet::from(["short"]), TODAY, None)
    }

    fn complaints(view: &PlaylistView) -> Vec<String> {
        checks(view).iter().map(PlaylistCheck::complaint).collect()
    }

    fn season(from: &str, to: &str) -> Season {
        Season {
            from: from.to_owned(),
            to: to.to_owned(),
        }
    }

    #[test]
    fn a_season_is_said_as_it_nears_comes_and_goes() {
        let winter = season("12-01", "02-29");
        let said = |phase, day: &str| Some((phase, day.to_owned()));
        for (day, phase) in [
            ("2026-11-23", None),
            ("2026-11-24", said(SeasonPhase::Soon, "2026-12-01")),
            ("2026-12-01", said(SeasonPhase::On, "2026-12-01")),
            // Over the new year it is the season that began in the old one,
            // and the 29th of a February without one is its last day.
            ("2027-02-28", said(SeasonPhase::On, "2026-12-01")),
            ("2027-03-01", said(SeasonPhase::Over, "2027-02-28")),
            ("2027-03-14", said(SeasonPhase::Over, "2027-02-28")),
            ("2027-03-15", None),
            ("2028-02-29", said(SeasonPhase::On, "2027-12-01")),
        ] {
            assert_eq!(season_phase(&winter, day), phase, "{day}");
        }
        // All the year but ten days: both ends are near at once, and the one
        // ahead is said.
        assert_eq!(
            season_phase(&season("07-11", "06-30"), "2026-07-06"),
            said(SeasonPhase::Soon, "2026-07-11")
        );
    }

    #[test]
    fn what_nobody_can_open_is_counted_with_what_is_left() {
        let ahead = PlaylistItem {
            status: "planned".to_owned(),
            ..item("e")
        };
        let items = vec![
            shut("a", Closed::Private),
            shut("b", Closed::Deleted),
            // Plays from a playlist like any other.
            shut("c", Closed::Unlisted),
            item("d"),
            ahead,
        ];
        let closed = items[..2].to_vec();
        assert_eq!(
            checks(&view(items, |_| {})),
            [PlaylistCheck::Closed {
                items: closed,
                left: 2
            }]
        );
    }

    #[test]
    fn shorts_are_named() {
        let short = PlaylistItem {
            work_kind: "short".to_owned(),
            ..item("b")
        };
        assert_eq!(
            checks(&view(vec![item("a"), short.clone()], |_| {})),
            [PlaylistCheck::Short { items: vec![short] }]
        );
    }

    #[test]
    fn one_just_made_has_its_time_to_be_filled_unless_its_season_has_come() {
        let made = |at: &str| view(Vec::new(), |one| one.created_at = format!("{at}T10:00:00Z"));
        assert!(complaints(&made("2026-11-27")).is_empty());
        assert_eq!(complaints(&made("2026-11-26")), ["empty"]);
        let mut wintry = made("2026-12-09");
        wintry.playlist.kind = PlaylistKind::Season;
        wintry.playlist.season = Some(season("12-01", "02-28"));
        assert_eq!(complaints(&wintry), ["season:on:2026-12-01", "empty"]);
    }

    #[test]
    fn a_season_over_before_the_playlist_was_made_is_not_said() {
        let autumn = |made: &str| {
            view(vec![item("a")], |one| {
                one.kind = PlaylistKind::Season;
                one.season = Some(season("09-01", "11-30"));
                one.created_at = format!("{made}T10:00:00Z");
            })
        };
        assert_eq!(
            complaints(&autumn("2026-01-05")),
            ["season:over:2026-11-30"]
        );
        assert!(complaints(&autumn("2026-12-05")).is_empty());
    }

    #[test]
    fn one_set_aside_or_of_another_kind_says_nothing() {
        let aside = view(vec![shut("a", Closed::Private)], |one| one.aside = true);
        assert!(checks(&aside).is_empty());
        let themed = view(vec![item("a")], |one| {
            one.season = Some(season("12-01", "02-28"));
        });
        assert!(checks(&themed).is_empty());
    }

    /// What the channel's front page shows answers the season (v1.24): one
    /// brought forward is not asked for again, nor one taken off after.
    #[test]
    fn a_season_on_the_front_page_asks_for_nothing() {
        let asks = |from: &str, to: &str, featured: Option<bool>| {
            let one = view(vec![item("a")], |playlist| {
                playlist.kind = PlaylistKind::Season;
                playlist.season = Some(season(from, to));
            });
            checks_of(&one, &HashSet::new(), TODAY, featured)
                .iter()
                .any(|check| matches!(check, PlaylistCheck::Season { .. }))
        };
        for (from, to, wanted) in [("12-01", "12-31", true), ("11-01", "12-05", false)] {
            assert!(asks(from, to, None), "not looked for, it is said");
            assert!(asks(from, to, Some(!wanted)));
            assert!(!asks(from, to, Some(wanted)));
        }
    }
}
