//! Whether an old mark still means what a new one does (v1.39, ADR 0206).
//!
//! Scores of a year are read as one list, and what gave them moved in the
//! meantime: the author's ear, or the assistant that scores for them. Each
//! month kilna asks for five old works to be scored again by the same text, and
//! what lies between the two scores is how far the measure moved.
//!
//! Nothing is kept for it: which five they are follows from the month, what
//! was done and how far the measure moved is read off the scores.

use std::collections::{BTreeMap, HashMap};

use rusqlite::{Connection, params};
use serde::Serialize;
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

use crate::error::{Error, Result};

/// How many works a month asks for.
pub const A_MONTH: usize = 5;

/// How long ago a score was given for it to be old, in days: long enough to
/// have forgotten it.
pub const OLD_DAYS: f64 = 90.0;

/// How far back the drift is read, in days.
const READ_DAYS: f64 = 365.0;

/// A work this month asks to be scored again.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct Again {
    pub work_id: String,
    pub title: String,
    /// The version it was scored by, and is to be scored by again.
    pub version_id: String,
    /// When it was scored.
    pub scored_at: String,
    /// The two totals, once it has been scored again. Until then there is no
    /// word of the old one: a mark that is seen is a mark that is repeated.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub was_and_is: Option<(f64, f64)>,
}

/// How far the marks moved on one axis, in the axis's own measure: below zero
/// is stricter.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct AxisDrift {
    pub axis: String,
    pub by: f64,
    /// Over how many works.
    pub works: usize,
}

/// How the totals of one rater stand to another's over the same texts.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct HandDrift {
    /// Who gave the earlier score; none is the author.
    pub was: Option<String>,
    /// Who gave the later one.
    pub is: Option<String>,
    /// In points of the total.
    pub by: f64,
    pub works: usize,
}

/// How far they moved over all axes, in the works scored again in one month.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct MonthDrift {
    /// `YYYY-MM`.
    pub month: String,
    pub by: f64,
    pub works: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct Calibration {
    /// This month's, in the order they are asked for. Fewer than five when
    /// the space has fewer old scores.
    pub works: Vec<Again>,
    /// The kind's axes in the profile's order; one nothing is known of is
    /// left out.
    pub axes: Vec<AxisDrift>,
    pub months: Vec<MonthDrift>,
    /// Whose scores were held against whose, the pair with the most texts
    /// first: two raters may differ by more than a year does.
    pub hands: Vec<HandDrift>,
}

/// One score of a text.
struct Given {
    work_id: String,
    title: String,
    version_id: String,
    rater: Option<String>,
    axes: Map<String, Value>,
    total: f64,
    at: String,
    /// Days, on a count of its own.
    day: f64,
    /// The text it was given for.
    text: String,
    /// Whether the version still says that text.
    stands: bool,
}

/// What this month asks for and how far the marks have moved, for the works of
/// a kind. `today` is the person's day: the month is the one it falls in.
pub fn read(conn: &Connection, profile_id: &str, kind: &str, today: &str) -> Result<Calibration> {
    if !crate::time::is_date(today) {
        return Err(Error::refused("release.badDay").param("value", today));
    }
    let month = &today[..7];
    let (first, now): (f64, f64) = conn.query_row(
        "SELECT julianday(?1), julianday(?2)",
        params![format!("{month}-01"), today],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    let given = given(conn, profile_id, kind)?;
    let mut by_work: HashMap<&str, Vec<&Given>> = HashMap::new();
    for one in &given {
        by_work.entry(&one.work_id).or_default().push(one);
    }

    let mut works: Vec<(Vec<u8>, Again)> = by_work
        .values()
        .filter_map(|scores| {
            let last = scores.iter().rfind(|one| one.day < first)?;
            if first - last.day < OLD_DAYS || !last.stands {
                return None;
            }
            let again = scores
                .iter()
                .find(|one| one.day >= first && one.text == last.text);
            Some((
                lot(month, &last.work_id),
                Again {
                    work_id: last.work_id.clone(),
                    title: last.title.clone(),
                    version_id: last.version_id.clone(),
                    scored_at: last.at.clone(),
                    was_and_is: again.map(|one| (last.total, one.total)),
                },
            ))
        })
        .collect();
    works.sort_by(|a, b| a.0.cmp(&b.0));
    works.truncate(A_MONTH);

    // Every text scored twice within the year read, asked for or not.
    let twice: Vec<(&Given, &Given)> = by_work
        .values()
        .flat_map(|scores| {
            scores.iter().enumerate().filter_map(|(at, is)| {
                let was = scores[..at].iter().rfind(|one| one.text == is.text)?;
                (now - is.day <= READ_DAYS).then_some((*was, *is))
            })
        })
        .collect();
    let mut hands: BTreeMap<(&Option<String>, &Option<String>), Vec<f64>> = BTreeMap::new();
    for (was, is) in &twice {
        // One rater twice in a week is a second thought, not a drift.
        if was.rater != is.rater || is.day - was.day >= OLD_DAYS {
            hands
                .entry((&was.rater, &is.rater))
                .or_default()
                .push(is.total - was.total);
        }
    }
    let mut hands: Vec<HandDrift> = hands
        .into_iter()
        .filter_map(|((was, is), by)| {
            Some(HandDrift {
                was: was.clone(),
                is: is.clone(),
                by: mean(&by)?,
                works: by.len(),
            })
        })
        .collect();
    hands.sort_by_key(|hand| std::cmp::Reverse(hand.works));

    // What the year did to the marks: whoever gave them, an old one and a new
    // one stand in the same list.
    let twice: Vec<(&Given, &Given)> = twice
        .into_iter()
        .filter(|(was, is)| is.day - was.day >= OLD_DAYS)
        .collect();
    let config = crate::profile::config_for(conn, profile_id)?;
    let keys: Vec<&str> = config
        .vocabulary(kind)
        .axes
        .iter()
        .map(|axis| axis.key.as_str())
        .collect();
    let moved = |(was, is): &(&Given, &Given), key: &str| {
        Some(is.axes.get(key)?.as_f64()? - was.axes.get(key)?.as_f64()?)
    };
    let axes = keys
        .iter()
        .filter_map(|key| {
            let by: Vec<f64> = twice.iter().filter_map(|pair| moved(pair, key)).collect();
            Some(AxisDrift {
                axis: (*key).to_owned(),
                by: mean(&by)?,
                works: by.len(),
            })
        })
        .collect();
    let mut months: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
    for pair in &twice {
        let by: Vec<f64> = keys.iter().filter_map(|key| moved(pair, key)).collect();
        if let Some(by) = mean(&by) {
            months.entry(&pair.1.at[..7]).or_default().push(by);
        }
    }

    Ok(Calibration {
        works: works.into_iter().map(|(_, one)| one).collect(),
        axes,
        months: months
            .into_iter()
            .filter_map(|(month, by)| {
                Some(MonthDrift {
                    month: month.to_owned(),
                    by: mean(&by)?,
                    works: by.len(),
                })
            })
            .collect(),
        hands,
    })
}

/// The scores of texts, the earliest first. One given for a work as a whole
/// has no text to be given again.
fn given(conn: &Connection, profile_id: &str, kind: &str) -> Result<Vec<Given>> {
    let mut statement = conn.prepare(
        "SELECT w.id, w.title, v.id, s.axes, s.total, s.scored_at, julianday(s.scored_at),
                coalesce(s.judged_text, v.body), v.body, s.rater
           FROM work_score s
           JOIN work w ON w.id = s.work_id
           JOIN work_version v ON v.id = s.version_id
          WHERE w.profile_id = ?1 AND w.kind = ?2
          ORDER BY s.scored_at, s.rowid",
    )?;
    let rows = statement
        .query_map(params![profile_id, kind], |row| {
            let text: String = row.get(7)?;
            let stands = text == row.get::<_, String>(8)?;
            Ok((
                row.get::<_, String>(3)?,
                Given {
                    work_id: row.get(0)?,
                    title: row.get(1)?,
                    version_id: row.get(2)?,
                    rater: row.get(9)?,
                    axes: Map::new(),
                    total: row.get(4)?,
                    at: row.get(5)?,
                    day: row.get(6)?,
                    text,
                    stands,
                },
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.into_iter()
        .map(|(axes, one)| {
            Ok(Given {
                axes: serde_json::from_str(&axes)?,
                ..one
            })
        })
        .collect()
}

/// A work's lot in a month: the same whenever the month is read, and another
/// in the next.
fn lot(month: &str, work_id: &str) -> Vec<u8> {
    Sha256::digest(format!("{month} {work_id}").as_bytes()).to_vec()
}

fn mean(of: &[f64]) -> Option<f64> {
    (!of.is_empty()).then(|| of.iter().sum::<f64>() / of.len() as f64)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::fixtures;
    use crate::minted::Minted;
    use crate::score::{self, NewScore};

    const TODAY: &str = "2026-12-25";

    fn scored(conn: &Connection, work_id: &str, at: &str, hook: f64, rater: Option<&str>) {
        let new = NewScore {
            axes: json!({ "hook": hook }).as_object().unwrap().clone(),
            version_id: None,
            note: None,
            rater: rater.map(str::to_owned),
        };
        let id = uuid::Uuid::new_v4().to_string();
        let at = format!("{at}T12:00:00.000Z");
        score::create_minted(conn, work_id, new, Minted::of(id, at)).unwrap();
    }

    fn song(conn: &Connection, profile_id: &str, title: &str) -> String {
        let work = fixtures::song(conn, profile_id, title);
        fixtures::version(conn, &work.id, "lyrics", &format!("{title} it is"));
        work.id
    }

    #[test]
    fn a_month_asks_for_five_old_ones_and_keeps_to_them() {
        let (conn, profile) = fixtures::workspace();
        for at in 0..8 {
            let work = song(&conn, &profile, &format!("Old {at}"));
            scored(&conn, &work, "2026-06-10", 7.0, None);
        }
        let fresh = song(&conn, &profile, "Fresh");
        scored(&conn, &fresh, "2026-11-20", 7.0, None);

        let asked = read(&conn, &profile, "song", TODAY).unwrap();
        assert_eq!(asked.works.len(), A_MONTH);
        assert!(asked.works.iter().all(|one| one.title.starts_with("Old")));
        assert!(asked.works.iter().all(|one| one.was_and_is.is_none()));
        assert!(asked.axes.is_empty() && asked.months.is_empty());

        // Scoring one of them again does not bring a sixth in.
        scored(&conn, &asked.works[1].work_id, "2026-12-25", 6.0, None);
        let after = read(&conn, &profile, "song", TODAY).unwrap();
        let ids = |of: &Calibration| -> Vec<String> {
            of.works.iter().map(|one| one.work_id.clone()).collect()
        };
        assert_eq!(ids(&after), ids(&asked));
        let (was, is) = after.works[1].was_and_is.unwrap();
        assert!(is < was);
        assert_eq!(after.axes.len(), 1);
        assert_eq!((after.axes[0].by, after.axes[0].works), (-1.0, 1));
        assert_eq!(after.months[0].month, "2026-12");

        let next = read(&conn, &profile, "song", "2027-01-05").unwrap();
        assert_eq!(next.works.len(), A_MONTH);
        assert!(
            !ids(&next).contains(&after.works[1].work_id),
            "it is fresh now"
        );
    }

    /// The one that scores may be an assistant, and another the next year: how
    /// they stand to each other is told apart from what the year did.
    #[test]
    fn two_raters_are_held_against_each_other() {
        let (conn, profile) = fixtures::workspace();
        for at in 0..3 {
            let work = song(&conn, &profile, &format!("Tide {at}"));
            scored(&conn, &work, "2026-10-01", 9.0, Some("one"));
            scored(&conn, &work, "2026-10-02", 6.0, Some("another"));
            scored(&conn, &work, "2026-10-03", 5.0, Some("another"));
        }
        let told = read(&conn, &profile, "song", TODAY).unwrap();
        assert_eq!(told.hands.len(), 1, "{:?}", told.hands);
        let hand = &told.hands[0];
        assert_eq!(
            (hand.was.as_deref(), hand.is.as_deref(), hand.works),
            (Some("one"), Some("another"), 3)
        );
        assert!(hand.by < 0.0);
        assert!(told.axes.is_empty(), "nothing is a season apart");
    }

    #[test]
    fn a_text_rewritten_since_is_not_the_same_text() {
        let (conn, profile) = fixtures::workspace();
        let work = song(&conn, &profile, "Tide");
        scored(&conn, &work, "2026-03-14", 8.0, None);
        fixtures::version(&conn, &work, "lyrics", "Another text");
        scored(&conn, &work, "2026-08-14", 5.0, None);
        let told = read(&conn, &profile, "song", TODAY).unwrap();
        assert!(told.axes.is_empty(), "two texts, not a measure that moved");
        assert_eq!(told.works.len(), 1, "the last text is asked for");
        assert_eq!(told.works[0].scored_at, "2026-08-14T12:00:00.000Z");
    }

    #[test]
    fn a_day_that_is_no_day_is_refused() {
        let (conn, profile) = fixtures::workspace();
        assert!(read(&conn, &profile, "song", "December").is_err());
    }
}
