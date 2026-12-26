//! Which of two is stronger (v1.39, ADR 0204).
//!
//! A score is given to one work at a time and drifts with the day it is given
//! on. Held side by side, two songs are easier to tell apart than to number.
//! kilna shows two works of a kind by their texts alone, the person says which
//! is stronger, and the answers put the works in an order that stands beside
//! the score and never changes it.

mod strength;

use std::collections::HashMap;

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use strength::{Held, strengths};

use crate::error::{Error, Result};
use crate::minted::Minted;
use crate::work::version;

/// How many answers a work needs before it has a place: one or two say more
/// about what it was held against than about the work.
pub const ENOUGH: usize = 3;

/// How far back "this month" looks when it says how a place has moved.
const MONTH_DAYS: u32 = 30;

/// Which of the two is stronger.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
pub enum Stronger {
    One,
    Other,
    /// The person could not tell, which is an answer too: they are close.
    Neither,
}

impl Stronger {
    fn key(self) -> &'static str {
        match self {
            Self::One => "one",
            Self::Other => "other",
            Self::Neither => "neither",
        }
    }

    /// How much of the win is the first one's.
    fn won(key: &str) -> f64 {
        match key {
            "one" => 1.0,
            "other" => 0.0,
            _ => 0.5,
        }
    }
}

/// An answer, as it is given: about the two texts that were shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct NewPairing {
    pub one_version_id: String,
    pub other_version_id: String,
    pub stronger: Stronger,
}

/// One side of a pair: a work by its text. The window keeps the title to
/// itself until the answer is given.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct Side {
    pub work_id: String,
    pub title: String,
    pub version_id: String,
    pub role: String,
    pub body: String,
}

/// Two works to be told apart.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct Pair {
    pub one: Side,
    pub other: Side,
}

/// Where one work stands.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct Place {
    pub work_id: String,
    pub title: String,
    /// How many answers were about it.
    pub answers: usize,
    /// From 1, the strongest first. None until enough answers are in.
    pub place: Option<usize>,
    /// Where its score puts it among the same works. None without a score.
    pub by_score: Option<usize>,
    /// Whether the two are so far apart that one of them is worth a look.
    pub apart: bool,
    /// How many places it has gone up in a month, or down when negative. None
    /// when it had no place then.
    pub moved: Option<i64>,
}

/// The works of a kind in the order the answers put them.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct Places {
    /// How many answers a place needs.
    pub enough: usize,
    /// The ones with a place, the strongest first, and then the ones that are
    /// waiting for more answers. A work nobody was asked about is not here.
    pub works: Vec<Place>,
}

/// One answer as it is kept, for the count.
struct Answer {
    one: String,
    other: String,
    won: f64,
    at: String,
}

/// Keep an answer. Both texts have to be of works of one kind: a song is not
/// stronger than a clip.
pub fn answer_minted(conn: &Connection, new: &NewPairing, minted: &Minted) -> Result<()> {
    let side = |id: &str| -> Result<crate::work::Work> {
        let on = version::get(conn, id)?.ok_or_else(|| Error::not_found("version", id))?;
        crate::work::get(conn, &on.work_id)?.ok_or_else(|| Error::not_found("work", &on.work_id))
    };
    let (one, other) = (side(&new.one_version_id)?, side(&new.other_version_id)?);
    if one.id == other.id || one.kind != other.kind || one.profile_id != other.profile_id {
        return Err(Error::refused("pairing.notAPair")
            .param("one", one.title)
            .param("other", other.title));
    }
    conn.execute(
        "INSERT INTO pairing (id, profile_id, one_id, other_id, one_version_id, \
                              other_version_id, stronger, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            minted.id(),
            one.profile_id,
            one.id,
            other.id,
            new.one_version_id,
            new.other_version_id,
            new.stronger.key(),
            minted.at(),
        ],
    )?;
    Ok(())
}

/// Take an answer away: what an undo does.
pub fn delete(conn: &Connection, id: &str) -> Result<()> {
    if conn.execute("DELETE FROM pairing WHERE id = ?1", params![id])? == 0 {
        return Err(Error::not_found("pairing", id));
    }
    Ok(())
}

/// The answers about works of a kind, as the works are now: one whose kind
/// was changed since is no longer among them.
fn answers(conn: &Connection, profile_id: &str, kind: &str) -> Result<Vec<Answer>> {
    let mut statement = conn.prepare(
        "SELECT p.one_id, p.other_id, p.stronger, p.created_at FROM pairing p
           JOIN work a ON a.id = p.one_id AND a.kind = ?2
           JOIN work b ON b.id = p.other_id AND b.kind = ?2
          WHERE p.profile_id = ?1
          ORDER BY p.rowid",
    )?;
    Ok(statement
        .query_map(params![profile_id, kind], |row| {
            Ok(Answer {
                one: row.get(0)?,
                other: row.get(1)?,
                won: Stronger::won(&row.get::<_, String>(2)?),
                at: row.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

/// What the answers come to: how many were about each work, and how strong it
/// is by them.
fn weigh<'a>(answers: &[&'a Answer]) -> HashMap<&'a str, (usize, f64)> {
    let mut seats: HashMap<&str, usize> = HashMap::new();
    let held: Vec<Held> = answers
        .iter()
        .map(|answer| {
            let mut seat = |id: &'a str| {
                let free = seats.len();
                *seats.entry(id).or_insert(free)
            };
            Held {
                one: seat(&answer.one),
                other: seat(&answer.other),
                won: answer.won,
            }
        })
        .collect();
    let mut counts = vec![0; seats.len()];
    for answer in &held {
        counts[answer.one] += 1;
        counts[answer.other] += 1;
    }
    let strong = strengths(seats.len(), &held);
    seats
        .into_iter()
        .map(|(id, seat)| (id, (counts[seat], strong[seat])))
        .collect()
}

/// The places of what is given, the largest first and from 1. Equal ones
/// share a place, and the next stands as far down as there are before it.
fn ranked<'a>(of: impl IntoIterator<Item = (&'a str, f64)>) -> HashMap<&'a str, usize> {
    const SAME: f64 = 1e-6;
    let mut order: Vec<(&str, f64)> = of.into_iter().collect();
    order.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut places = HashMap::with_capacity(order.len());
    let (mut place, mut last) = (0, f64::INFINITY);
    for (at, (id, value)) in order.into_iter().enumerate() {
        if last - value > SAME {
            (place, last) = (at + 1, value);
        }
        places.insert(id, place);
    }
    places
}

/// The works with enough answers, in their places.
fn placed<'a>(weighed: &HashMap<&'a str, (usize, f64)>) -> HashMap<&'a str, usize> {
    ranked(
        weighed
            .iter()
            .filter(|(_, (answers, _))| *answers >= ENOUGH)
            .map(|(id, (_, strong))| (*id, *strong)),
    )
}

/// Where the works of a kind stand by the answers, and where their scores
/// would put them.
pub fn places(conn: &Connection, profile_id: &str, kind: &str, now: &str) -> Result<Places> {
    let answers = answers(conn, profile_id, kind)?;
    let weighed = weigh(&answers.iter().collect::<Vec<_>>());
    let here = placed(&weighed);
    let month_ago: String = conn.query_row(
        "SELECT strftime('%Y-%m-%dT%H:%M:%fZ', ?1, ?2)",
        params![now, format!("-{MONTH_DAYS} days")],
        |row| row.get(0),
    )?;
    let before: Vec<&Answer> = answers.iter().filter(|one| one.at <= month_ago).collect();
    let then = placed(&weigh(&before));

    let mut statement = conn.prepare(&format!(
        "SELECT w.id, w.title, s.total FROM work w
           LEFT JOIN work_score s ON s.id = {speaking}
          WHERE w.profile_id = ?1 AND w.kind = ?2",
        speaking = crate::score::speaking_score_for("w.id"),
    ))?;
    let works = statement
        .query_map(params![profile_id, kind], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<f64>>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    // The two orders are held against each other over the same works: the ones
    // that have both.
    let scored: Vec<(&str, f64)> = works
        .iter()
        .filter(|(id, ..)| here.contains_key(id.as_str()))
        .filter_map(|(id, _, total)| Some((id.as_str(), (*total)?)))
        .collect();
    let by_score = ranked(scored.iter().copied());
    let among_scored = ranked(scored.iter().map(|(id, _)| (*id, weighed[id].1)));
    let far = (scored.len() / 5).max(5);

    let mut told: Vec<Place> = works
        .iter()
        .filter_map(|(id, title, _)| {
            let id = id.as_str();
            let (answers, _) = *weighed.get(id)?;
            let place = here.get(id).copied();
            let by_score = by_score.get(id).copied();
            Some(Place {
                work_id: id.to_owned(),
                title: title.clone(),
                answers,
                place,
                by_score,
                apart: by_score.is_some_and(|score| among_scored[id].abs_diff(score) > far),
                moved: place
                    .zip(then.get(id))
                    .map(|(now, &then)| then as i64 - now as i64),
            })
        })
        .collect();
    told.sort_by(|a, b| {
        (a.place.is_none(), a.place, &a.title).cmp(&(b.place.is_none(), b.place, &b.title))
    });
    Ok(Places {
        enough: ENOUGH,
        works: told,
    })
}

/// The next two to be told apart. None when no two texts of the kind can be
/// held side by side.
///
/// The works come into it one after another, the best scored first, and each
/// is asked about until it has a place: twenty answers put eight works in
/// order, where twenty spread over two hundred would put none. When all have
/// a place the ones least was said about are asked again.
pub fn next(conn: &Connection, profile_id: &str, kind: &str) -> Result<Option<Pair>> {
    let answers = answers(conn, profile_id, kind)?;
    let weighed = weigh(&answers.iter().collect::<Vec<_>>());
    let mut met: HashMap<(&str, &str), usize> = HashMap::new();
    for answer in &answers {
        *met.entry(ordered(&answer.one, &answer.other)).or_default() += 1;
    }

    let mut statement = conn.prepare(&format!(
        "SELECT w.id, w.title, v.id, v.role, v.body, s.total FROM work w
           JOIN work_version v ON v.id = w.current_version_id
           LEFT JOIN work_score s ON s.id = {speaking}
          WHERE w.profile_id = ?1 AND w.kind = ?2 AND trim(v.body) <> ''
          ORDER BY s.total DESC, w.rowid",
        speaking = crate::score::speaking_score_for("w.id"),
    ))?;
    let sides = statement
        .query_map(params![profile_id, kind], |row| {
            Ok(Side {
                work_id: row.get(0)?,
                title: row.get(1)?,
                version_id: row.get(2)?,
                role: row.get(3)?,
                body: row.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let said = |side: &Side| {
        weighed
            .get(side.work_id.as_str())
            .copied()
            .unwrap_or_default()
    };

    // The sorts keep the best scored first among equals.
    let mut turns: Vec<&Side> = sides.iter().collect();
    turns.sort_by_key(|side| match said(side).0 {
        // Nearly placed before barely begun, begun before new, new before
        // placed.
        0 => (1, 0),
        some if some < ENOUGH => (0, ENOUGH - some),
        enough => (2, enough),
    });
    let mut best: Option<(usize, &Side, &Side)> = None;
    for one in turns {
        let (_, strong) = said(one);
        let asked = |side: &Side| {
            met.get(&ordered(&one.work_id, &side.work_id))
                .copied()
                .unwrap_or_default()
        };
        let against = sides
            .iter()
            .filter(|side| side.work_id != one.work_id && side.role == one.role)
            .min_by(|a, b| {
                // One already in the order says more than a new one, and the
                // closest says most: an answer that could be foretold says
                // nothing.
                let far = |side: &Side| match said(side) {
                    (0, _) => (asked(side), true, 0.0),
                    (_, strength) => (asked(side), false, (strength - strong).abs()),
                };
                let ((asked_a, new_a, gap_a), (asked_b, new_b, gap_b)) = (far(a), far(b));
                (asked_a, new_a)
                    .cmp(&(asked_b, new_b))
                    .then(gap_a.total_cmp(&gap_b))
            });
        let Some(other) = against else { continue };
        // No pair twice while there is one nobody was asked about.
        let times = asked(other);
        if best.is_none_or(|(least, _, _)| times < least) {
            best = Some((times, one, other));
        }
        if times == 0 {
            break;
        }
    }
    Ok(best.map(|(_, one, other)| {
        // Which of them stands first is by turns: a person leans to a side.
        let (one, other) = if answers.len().is_multiple_of(2) {
            (one, other)
        } else {
            (other, one)
        };
        Pair {
            one: one.clone(),
            other: other.clone(),
        }
    }))
}

/// A pair by its works, whichever stood first.
fn ordered<'a>(one: &'a str, other: &'a str) -> (&'a str, &'a str) {
    if one < other {
        (one, other)
    } else {
        (other, one)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;

    fn song(conn: &Connection, profile_id: &str, title: &str) -> Side {
        let work = fixtures::song(conn, profile_id, title);
        let text = fixtures::version(conn, &work.id, "lyrics", &format!("{title} it is"));
        Side {
            work_id: work.id,
            title: title.into(),
            version_id: text.id,
            role: text.role,
            body: text.body,
        }
    }

    fn say(conn: &Connection, one: &Side, stronger: Stronger, other: &Side, at: &str) {
        let new = NewPairing {
            one_version_id: one.version_id.clone(),
            other_version_id: other.version_id.clone(),
            stronger,
        };
        let id = uuid::Uuid::new_v4().to_string();
        answer_minted(conn, &new, &Minted::of(id, at)).unwrap();
    }

    const NOW: &str = "2026-12-25T12:00:00.000Z";
    const LONG_AGO: &str = "2026-10-01T12:00:00.000Z";

    #[test]
    fn the_answers_put_the_works_in_an_order() {
        let (conn, profile) = fixtures::workspace();
        let songs = ["Tide", "Harbour", "Lantern", "Ferry"].map(|one| song(&conn, &profile, one));
        // Each beats all that follow it.
        for (at, one) in songs.iter().enumerate() {
            for other in &songs[at + 1..] {
                say(&conn, one, Stronger::One, other, NOW);
            }
        }
        let extra = song(&conn, &profile, "Anchor");
        say(&conn, &extra, Stronger::Neither, &songs[0], NOW);
        song(&conn, &profile, "Unasked");

        let told = places(&conn, &profile, "song", NOW).unwrap();
        let order: Vec<_> = told
            .works
            .iter()
            .map(|one| (one.title.as_str(), one.place, one.answers))
            .collect();
        assert_eq!(
            order,
            [
                ("Tide", Some(1), 4),
                ("Harbour", Some(2), 3),
                ("Lantern", Some(3), 3),
                ("Ferry", Some(4), 3),
                ("Anchor", None, 1),
            ]
        );
        assert!(told.works.iter().all(|one| one.moved.is_none()));
        assert!(told.works.iter().all(|one| one.by_score.is_none()));
    }

    #[test]
    fn a_place_says_how_it_moved_and_what_the_score_thinks() {
        let (conn, profile) = fixtures::workspace();
        let songs = ["Tide", "Harbour", "Lantern", "Ferry"].map(|one| song(&conn, &profile, one));
        for (at, one) in songs.iter().enumerate() {
            for other in &songs[at + 1..] {
                say(&conn, one, Stronger::One, other, LONG_AGO);
            }
        }
        for _ in 0..4 {
            for other in &songs[..3] {
                say(&conn, &songs[3], Stronger::One, other, NOW);
            }
        }
        fixtures::score(&conn, &songs[3].work_id, serde_json::json!({ "hook": 2.0 }));
        fixtures::score(&conn, &songs[0].work_id, serde_json::json!({ "hook": 9.0 }));

        let told = places(&conn, &profile, "song", NOW).unwrap();
        let of = |title: &str| told.works.iter().find(|one| one.title == title).unwrap();
        assert_eq!((of("Ferry").place, of("Ferry").moved), (Some(1), Some(3)));
        assert_eq!((of("Tide").place, of("Tide").moved), (Some(2), Some(-1)));
        assert_eq!(
            (of("Ferry").by_score, of("Tide").by_score),
            (Some(2), Some(1))
        );
        assert!(!of("Ferry").apart, "two works are too few to be far apart");
    }

    #[test]
    fn works_that_are_equal_share_a_place() {
        let places = ranked([("a", 2.0), ("b", 1.0), ("c", 1.0), ("d", 0.5)]);
        assert_eq!(
            ["a", "b", "c", "d"].map(|one| places[one]),
            [1, 2, 2, 4],
            "the next stands as far down as there are before it"
        );
    }

    #[test]
    fn every_pair_is_asked_once_before_any_twice() {
        let (conn, profile) = fixtures::workspace();
        assert_eq!(next(&conn, &profile, "song").unwrap(), None);
        let songs = ["Tide", "Harbour", "Lantern"].map(|one| song(&conn, &profile, one));
        fixtures::song(&conn, &profile, "Without a text");
        let mut seen = std::collections::HashSet::new();
        for _ in 0..3 {
            let pair = next(&conn, &profile, "song").unwrap().unwrap();
            assert_ne!(pair.one.work_id, pair.other.work_id);
            assert_eq!(next(&conn, &profile, "song").unwrap().unwrap(), pair);
            let mut both = [pair.one.title.clone(), pair.other.title.clone()];
            both.sort();
            seen.insert(both);
            say(&conn, &pair.one, Stronger::One, &pair.other, NOW);
        }
        assert_eq!(seen.len(), 3, "every pair once before any twice: {seen:?}");
        assert!(next(&conn, &profile, "song").unwrap().is_some());

        // Texts of different roles are not held side by side.
        let alone = fixtures::song(&conn, &profile, "Only a style");
        fixtures::version(&conn, &alone.id, "style", "slow waltz");
        let pair = next(&conn, &profile, "song").unwrap().unwrap();
        assert!(
            [&pair.one, &pair.other]
                .iter()
                .all(|side| side.role == "lyrics")
        );
        assert_eq!(songs.len(), 3);
    }

    /// Twenty answers over forty songs put the eight best scored in order:
    /// spread evenly they would put none.
    #[test]
    fn a_sitting_puts_the_best_scored_in_order() {
        let (conn, profile) = fixtures::workspace();
        let strength = |title: &str| title.parse::<u32>().unwrap();
        for at in 0..40 {
            let one = song(&conn, &profile, &at.to_string());
            let hook = f64::from(at) / 4.0;
            fixtures::score(&conn, &one.work_id, serde_json::json!({ "hook": hook }));
        }
        for _ in 0..20 {
            let pair = next(&conn, &profile, "song").unwrap().unwrap();
            let stronger = if strength(&pair.one.title) > strength(&pair.other.title) {
                Stronger::One
            } else {
                Stronger::Other
            };
            say(&conn, &pair.one, stronger, &pair.other, NOW);
        }
        let told = places(&conn, &profile, "song", NOW).unwrap();
        let order: Vec<u32> = told
            .works
            .iter()
            .filter(|one| one.place.is_some())
            .map(|one| strength(&one.title))
            .collect();
        assert_eq!(order, [39, 38, 37, 36, 35, 34, 33, 32]);
    }

    #[test]
    fn only_two_works_of_a_kind_are_a_pair() {
        let (conn, profile) = fixtures::workspace();
        let tide = song(&conn, &profile, "Tide");
        let again = fixtures::version(&conn, &tide.work_id, "lyrics", "The tide again");
        let same = NewPairing {
            one_version_id: tide.version_id.clone(),
            other_version_id: again.id,
            stronger: Stronger::One,
        };
        let refused = answer_minted(&conn, &same, &Minted::fresh()).unwrap_err();
        assert!(
            matches!(&refused, Error::Refused(why) if why.code == "pairing.notAPair"),
            "{refused}"
        );
    }
}
