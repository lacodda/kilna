//! The days ahead that are spoken for, and the ones that are free (v1.23).
//!
//! A calendar shows what is booked. It does not show the short that always
//! comes out the day after the clip: nobody has made it yet, and an agent
//! that reads the empty day as free plans another song on it. Nothing in a
//! profile says "a short the day after", because nobody ever had to say it -
//! the space's own past does. So it is read from there: what followed the
//! first release of the last works of a kind, and how many days later, when
//! at least half of them were followed so.
//!
//! What is made from one work - a song's audio, clip and shorts - is one
//! family, and its days are counted from the first of them.

use std::collections::{BTreeMap, BTreeSet};

use rusqlite::Connection;
use serde::Serialize;
use time::{Date, Duration};

use crate::error::Result;
use crate::layout::{iso, parse_date};
use crate::profile::config::ProfileConfig;

/// How many families of a kind the habit is read from: the last ones, since
/// a channel changes its ways.
const FAMILIES: usize = 12;

/// Fewer families that did the same than this are a coincidence.
const LEAST: usize = 3;

/// How many days after the first release something still follows it.
const REACH: i64 = 14;

/// A release nobody has booked, that the space's habit puts on a day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Expected {
    /// `YYYY-MM-DD`.
    pub date: String,
    /// The kind of work that goes out: a short.
    pub kind: String,
    /// The work it would be made from, or from something made from it.
    pub work_id: String,
    pub title: String,
    /// How many days after the first release of that work it falls.
    pub days_after: i64,
}

/// One work and everything made from it, by the days they go out.
struct Family {
    kind: String,
    title: String,
    /// The first day, then who goes out on which day, the first included.
    days: BTreeSet<(Date, String)>,
}

impl Family {
    fn first(&self) -> Option<Date> {
        self.days.first().map(|(day, _)| *day)
    }

    /// What followed the first day, each kind once a day.
    fn followers(&self) -> BTreeSet<(String, i64)> {
        let Some(first) = self.first() else {
            return BTreeSet::new();
        };
        self.days
            .iter()
            .map(|(day, kind)| (kind.clone(), (*day - first).whole_days()))
            .filter(|(_, after)| (1..=REACH).contains(after))
            .collect()
    }
}

/// What the space's habit puts on the days from `today` on, soonest first:
/// after a planned work's day, and after a first release that is not followed
/// yet as such releases are.
pub fn expected(
    conn: &Connection,
    profile_id: &str,
    config: &ProfileConfig,
    today: Date,
) -> Result<Vec<Expected>> {
    let families = families(conn, profile_id)?;
    let habits = habits(&families, today);
    let mut out = Vec::new();
    let mut follow = |work_id: &str, family: &Family, first: Date| -> Result<()> {
        let followed = family.followers();
        for (kind, after) in habits.get(&family.kind).into_iter().flatten() {
            let day = first + Duration::days(*after);
            // Booked a day aside is the same short, moved.
            let there = followed
                .iter()
                .any(|(own, on)| own == kind && (on - after).abs() <= 1);
            if day >= today && !there {
                out.push(Expected {
                    date: iso(day)?,
                    kind: kind.clone(),
                    work_id: work_id.to_owned(),
                    title: family.title.clone(),
                    days_after: *after,
                });
            }
        }
        Ok(())
    };
    for (work_id, family) in &families {
        if let Some(first) = family.first() {
            follow(work_id, family, first)?;
        }
    }
    for plan in crate::work_plan::open(conn, profile_id, config.plan_window())? {
        // One already on the calendar is counted from its own first day.
        if families.contains_key(&plan.work_id) {
            continue;
        }
        let Some(work) = crate::work::get(conn, &plan.work_id)? else {
            continue;
        };
        let family = Family {
            kind: work.kind,
            title: work.title,
            days: BTreeSet::new(),
        };
        follow(&plan.work_id, &family, parse_date(&plan.scheduled_at)?)?;
    }
    out.sort_by(|a, b| (&a.date, &a.title, &a.kind).cmp(&(&b.date, &b.title, &b.kind)));
    Ok(out)
}

/// The days of `from`..=`to` a release could be given: on the rhythm's grid,
/// or as far from the others as its pace asks, with nothing booked, planned,
/// expected or closed on them. None for a space with no rhythm to go by.
pub fn free(
    conn: &Connection,
    profile_id: &str,
    config: &ProfileConfig,
    from: Date,
    to: Date,
    expected: &[Expected],
) -> Result<Option<Vec<String>>> {
    let Some(rhythm) = config.rhythm.as_ref() else {
        return Ok(None);
    };
    let mut taken: BTreeSet<Date> = BTreeSet::new();
    for one in crate::release::calendar(conn, profile_id)? {
        if let Some(day) = one.release.scheduled_at.as_deref() {
            taken.insert(parse_date(day)?);
        }
    }
    for plan in crate::work_plan::open(conn, profile_id, config.plan_window())? {
        taken.insert(parse_date(&plan.scheduled_at)?);
    }
    for one in expected {
        taken.insert(parse_date(&one.date)?);
    }
    let closed = crate::time_off::spans(conn, profile_id)?;
    let apart = if rhythm.by_weekdays() {
        Duration::ZERO
    } else {
        Duration::days(i64::from(rhythm.every_days.max(1)) - 1)
    };
    let mut grids: BTreeMap<(i32, time::Month), BTreeSet<Date>> = BTreeMap::new();
    let mut out = Vec::new();
    let mut day = from;
    while day <= to {
        let on_grid = !rhythm.by_weekdays()
            || grids
                .entry((day.year(), day.month()))
                .or_insert_with(|| {
                    rhythm
                        .month_slots(day.year(), day.month())
                        .into_iter()
                        .map(|slot| slot.date)
                        .collect()
                })
                .contains(&day);
        if on_grid
            && !crate::time_off::closes(&closed, day)
            && taken.range(day - apart..=day + apart).next().is_none()
        {
            out.push(iso(day)?);
        }
        let Some(next) = day.next_day() else { break };
        day = next;
    }
    Ok(Some(out))
}

/// Every family with a day on the calendar, by the work it all comes from.
fn families(conn: &Connection, profile_id: &str) -> Result<BTreeMap<String, Family>> {
    let above = crate::link::ancestors_by_work(conn, profile_id)?;
    let mut out: BTreeMap<String, Family> = BTreeMap::new();
    for one in crate::release::calendar(conn, profile_id)? {
        let Some(day) = one.release.scheduled_at.as_deref() else {
            continue;
        };
        let day = parse_date(day)?;
        // The farthest of what it is made from; itself when made of nothing.
        let root = above
            .get(&one.release.work_id)
            .and_then(|above| above.last())
            .unwrap_or(&one.release.work_id);
        let family = match out.get_mut(root) {
            Some(family) => family,
            None => {
                let Some(work) = crate::work::get(conn, root)? else {
                    continue;
                };
                out.entry(root.clone()).or_insert(Family {
                    kind: work.kind,
                    title: work.title,
                    days: BTreeSet::new(),
                })
            }
        };
        family.days.insert((day, one.work_kind));
    }
    Ok(out)
}

/// What follows the first release of a family, by the family's kind: read
/// from the last families whose days to be followed in are over, and only
/// what at least half of them did.
fn habits(
    families: &BTreeMap<String, Family>,
    today: Date,
) -> BTreeMap<String, BTreeSet<(String, i64)>> {
    let mut by_kind: BTreeMap<&str, Vec<(Date, &Family)>> = BTreeMap::new();
    for family in families.values() {
        if let Some(first) = family.first()
            && first + Duration::days(REACH) < today
        {
            by_kind
                .entry(&family.kind)
                .or_default()
                .push((first, family));
        }
    }
    by_kind
        .into_iter()
        .map(|(kind, mut past)| {
            past.sort_by_key(|(first, _)| std::cmp::Reverse(*first));
            past.truncate(FAMILIES);
            let mut times: BTreeMap<(String, i64), usize> = BTreeMap::new();
            for (_, family) in &past {
                for follower in family.followers() {
                    *times.entry(follower).or_default() += 1;
                }
            }
            let usual = times
                .into_iter()
                .filter(|(_, times)| *times >= LEAST && *times * 2 >= past.len())
                .map(|(follower, _)| follower)
                .collect();
            (kind.to_owned(), usual)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;

    fn day(text: &str) -> Date {
        parse_date(text).unwrap()
    }

    /// A clip out on `on`, and a short of it on each of `shorts`.
    fn clip(conn: &Connection, profile_id: &str, title: &str, on: &str, shorts: &[&str]) -> String {
        let clip = fixtures::video(conn, profile_id, title).id;
        fixtures::release(conn, &clip, "youtube", Some(on));
        for day in shorts {
            let short = crate::actions::work::derive(conn, &clip, "short", None, None, None)
                .unwrap()
                .work;
            let release = crate::release::of_work(conn, &short.id).unwrap().unwrap();
            crate::actions::release::update(
                conn,
                &release.id,
                crate::release::ReleasePatch {
                    scheduled_at: Some(Some((*day).to_owned())),
                    ..crate::release::ReleasePatch::default()
                },
            )
            .unwrap();
        }
        clip
    }

    /// Three clips were each followed by a short the next day: the fourth, and
    /// a clip only planned, will be too. One short booked two days on once is
    /// no habit, and one that is there already is not expected again.
    #[test]
    fn a_habit_is_what_most_of_the_last_ones_did() {
        let (conn, profile_id) = fixtures::workspace();
        let config = crate::profile::config_for(&conn, &profile_id).unwrap();
        clip(
            &conn,
            &profile_id,
            "Harbour",
            "2027-01-04",
            &["2027-01-05", "2027-01-09"],
        );
        clip(&conn, &profile_id, "Pier", "2027-01-11", &["2027-01-12"]);
        let today = day("2027-02-10");
        let booked = clip(&conn, &profile_id, "Buoy", "2027-02-15", &[]);
        assert!(
            expected(&conn, &profile_id, &config, today)
                .unwrap()
                .is_empty(),
            "two are a coincidence"
        );

        clip(&conn, &profile_id, "Lamp", "2027-01-18", &["2027-01-19"]);
        clip(&conn, &profile_id, "Rope", "2027-02-20", &["2027-02-22"]);
        let planned = fixtures::video(&conn, &profile_id, "Tide").id;
        crate::actions::work_plan::plan(
            &conn,
            crate::work_plan::NewWorkPlan {
                work_id: planned.clone(),
                scheduled_at: "2027-02-17".into(),
                note: None,
            },
        )
        .unwrap();

        let ahead = expected(&conn, &profile_id, &config, today).unwrap();
        assert_eq!(
            ahead
                .iter()
                .map(|one| (one.date.as_str(), one.work_id.as_str(), one.kind.as_str()))
                .collect::<Vec<_>>(),
            [
                ("2027-02-16", booked.as_str(), "short"),
                ("2027-02-18", planned.as_str(), "short"),
            ]
        );

        let free = free(
            &conn,
            &profile_id,
            &ProfileConfig {
                rhythm: Some(crate::profile::config::Rhythm::default()),
                ..config
            },
            day("2027-02-14"),
            day("2027-02-20"),
            &ahead,
        )
        .unwrap()
        .unwrap();
        assert_eq!(free, ["2027-02-14", "2027-02-19"]);
    }
}
