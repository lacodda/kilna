//! What the phone may ask: what goes out in the days to come, and what is being
//! made (ADR 0306).
//!
//! Both are readings of the dashboard (`src/lib/dashboard.ts`), and answer as
//! it does: the week as `summarise` counts it, the works in hand as `inHand`
//! does (ADR 0177). They are read here again because the window may not be
//! there to ask.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

use kilna_bot::desk::Question;
use kilna_bot::words::Word;
use rusqlite::Connection;

use super::words::Says;
use crate::error::Result;
use crate::profile::config::{Derive, ProfileConfig, WorkKind};
use crate::release::{self, RELEASED};
use crate::score;

/// The answer to a question over one space, a line for each thing.
pub fn lines(
    conn: &Connection,
    question: Question,
    today: &str,
    says: &Says<'_>,
) -> Result<Vec<String>> {
    match question {
        Question::Week => week(conn, today, says),
        Question::InWork => in_work(conn, says),
    }
}

/// Everything with a day inside the week that did not go out, soonest first.
fn week(conn: &Connection, today: &str, says: &Says<'_>) -> Result<Vec<String>> {
    let profile = crate::actions::active_profile_id(conn)?;
    let config = crate::profile::config_for(conn, &profile)?;
    let last: String = conn.query_row("SELECT date(?1, '+7 days')", [today], |row| row.get(0))?;
    let mut lines = Vec::new();
    for row in release::calendar(conn, &profile)? {
        let Some(day) = row.release.scheduled_at.as_deref() else {
            continue;
        };
        if row.release.released_at.is_some() || day < today || day > last.as_str() {
            continue;
        }
        let when = match &row.hour {
            Some(hour) => format!("{}, {}", says.bot.date(day), hour.time),
            None => says.bot.date(day),
        };
        let kind = config.vocabulary(&row.work_kind);
        let goes_as = kind
            .release_kinds
            .iter()
            .find(|one| one.key == row.release.kind)
            .map(|one| says.speech().word(&one.label).to_owned());
        lines.push(line(
            &format!("{when} - {}", row.work_title),
            [
                named(&config, kind, says),
                goes_as,
                (!row.readiness.ready).then(|| says.bot.say(Word::NotReady)),
            ],
        ));
    }
    Ok(lines)
}

/// The works being made: begun and not done, or chosen and not begun. Kind by
/// kind as the profile has them; in a kind the nearest day first, then the
/// starred, then the last one touched.
fn in_work(conn: &Connection, says: &Says<'_>) -> Result<Vec<String>> {
    let profile = crate::actions::active_profile_id(conn)?;
    let config = crate::profile::config_for(conn, &profile)?;
    let works = score::catalogue(conn, &profile)?;
    let calendar = release::calendar(conn, &profile)?;
    let mut gone = HashSet::new();
    let mut next: HashMap<&str, &str> = HashMap::new();
    for row in &calendar {
        let work = row.release.work_id.as_str();
        if row.release.status == RELEASED {
            gone.insert(work);
        } else if let Some(day) = row.release.scheduled_at.as_deref() {
            // The calendar is in the order of its days.
            next.entry(work).or_insert(day);
        }
    }
    let mut lines = Vec::new();
    for kind in &config.work_kinds {
        let aside = set_aside(kind);
        let mut held = Vec::new();
        for work in works.iter().filter(|work| work.kind == kind.key) {
            // A song goes out as what was made from it.
            let own = || {
                std::iter::once(&work.work_id)
                    .chain(&work.publications)
                    .map(String::as_str)
            };
            if work.released > 0
                || own().any(|id| gone.contains(id))
                || aside.contains(work.status.as_str())
            {
                continue;
            }
            let day = own().filter_map(|id| next.get(id).copied()).min();
            let is_chosen = work.bookmarked_at.is_some() || day.is_some();
            if (1..100).contains(&work.stage) || (work.stage == 0 && is_chosen) {
                held.push((day, work));
            }
        }
        held.sort_by_key(|(day, work)| {
            (
                day.is_none(),
                *day,
                work.bookmarked_at.is_none(),
                Reverse(work.updated_at.as_str()),
                work.title.as_str(),
            )
        });
        lines.extend(held.into_iter().map(|(day, work)| {
            line(
                &work.title,
                [
                    named(&config, kind, says),
                    (work.stage > 0).then(|| format!("{}%", work.stage)),
                    day.map(|day| says.bot.date(day)),
                ],
            )
        }));
    }
    Ok(lines)
}

/// The statuses that put a work aside: the ones only a hand sets. A kind all of
/// whose statuses are set by hand says nothing by it.
fn set_aside(kind: &WorkKind) -> HashSet<&str> {
    let by_hand: HashSet<&str> = kind
        .statuses
        .iter()
        .filter(|status| status.derive == Derive::Manual)
        .map(|status| status.key.as_str())
        .collect();
    if by_hand.len() == kind.statuses.len() {
        return HashSet::new();
    }
    by_hand
}

/// The kind of a work, where there is more than one to tell apart.
fn named(config: &ProfileConfig, kind: &WorkKind, says: &Says<'_>) -> Option<String> {
    (config.work_kinds.len() > 1).then(|| says.speech().word(&kind.label).to_owned())
}

fn line<const N: usize>(what: &str, about: [Option<String>; N]) -> String {
    let about: Vec<String> = about
        .into_iter()
        .flatten()
        .filter(|one| !one.is_empty())
        .collect();
    if about.is_empty() {
        return what.to_owned();
    }
    format!("{what} ({})", about.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;

    const TODAY: &str = "2026-08-27";

    fn titles(lines: &[String]) -> Vec<&str> {
        lines
            .iter()
            .map(|line| line.split(" (").next().unwrap())
            .collect()
    }

    fn held(conn: &Connection) -> Vec<String> {
        lines(conn, Question::InWork, TODAY, &Says::of("en")).unwrap()
    }

    fn set(conn: &Connection, work: &str, what: &str) {
        conn.execute(&format!("UPDATE work SET {what} WHERE id = ?1"), [work])
            .unwrap();
    }

    #[test]
    fn the_week_holds_what_has_a_day_in_it_and_did_not_go_out() {
        let (conn, profile) = fixtures::workspace();
        let release = |title: &str, day: &str| {
            let work = fixtures::video(&conn, &profile, title).id;
            fixtures::release(&conn, &work, "youtube", Some(day)).id
        };
        release("Late", "2026-08-26");
        release("Last day", "2026-09-03");
        release("Today", TODAY);
        release("Too far", "2026-09-04");
        let out = release("Out", "2026-08-28");
        conn.execute(
            "UPDATE release SET status = 'released', released_at = '2026-08-28' WHERE id = ?1",
            [&out],
        )
        .unwrap();
        let said = lines(&conn, Question::Week, TODAY, &Says::of("en")).unwrap();
        assert_eq!(
            titles(&said),
            ["27 August, 12:00 - Today", "3 September, 12:00 - Last day"],
            "{said:?}"
        );
        assert!(said[0].contains("not ready"), "{said:?}");
    }

    /// The rules of `inHand` in `dashboard.test.ts`, one by one.
    #[test]
    fn in_work_is_what_has_begun_and_is_not_done() {
        let (conn, profile) = fixtures::workspace();
        let video = |title: &str, what: &str| {
            let id = fixtures::video(&conn, &profile, title).id;
            set(&conn, &id, what);
            id
        };
        video("Idea", "stage = 0");
        video("Final", "stage = 100");
        video("Shelved", "stage = 50, status = 'shelved'");
        video("Old", "stage = 25, updated_at = '2026-08-01T10:00:00.000Z'");
        video("New", "stage = 25, updated_at = '2026-08-20T10:00:00.000Z'");
        video("Starred", "bookmarked_at = '2026-08-02T10:00:00.000Z'");
        let booked = video("Booked", "stage = 0");
        fixtures::release(&conn, &booked, "youtube", Some("2026-09-20"));
        let sooner = video("Sooner", "stage = 50");
        fixtures::release(&conn, &sooner, "youtube", Some("2026-08-29"));
        let song = fixtures::song(&conn, &profile, "Refrain").id;
        set(&conn, &song, "stage = 25");
        let gone = video("Out", "stage = 75");
        let out = fixtures::release(&conn, &gone, "youtube", Some("2026-08-20")).id;
        conn.execute(
            "UPDATE release SET status = 'released', released_at = '2026-08-20' WHERE id = ?1",
            [&out],
        )
        .unwrap();
        let said = held(&conn);
        assert_eq!(
            titles(&said),
            ["Refrain", "Sooner", "Booked", "Starred", "New", "Old"],
            "{said:?}"
        );
        assert_eq!(said[1], "Sooner (Video, 50%, 29 August)");
        assert_eq!(said[2], "Booked (Video, 20 September)");
    }

    /// A song has no door of its own: it went out when its audio did.
    #[test]
    fn a_song_that_went_out_as_its_audio_is_not_in_work() {
        let (conn, profile) = fixtures::workspace();
        let song = fixtures::song(&conn, &profile, "Night Ferry").id;
        set(&conn, &song, "stage = 75");
        let audio = fixtures::work(&conn, &profile, "audio", "Night Ferry - audio").id;
        let made_from = crate::link::NewLink {
            work_id: audio.clone(),
            source_id: song.clone(),
            role: None,
            source_version_id: None,
        };
        crate::link::create(&conn, &profile, made_from).unwrap();
        let release = fixtures::release(&conn, &audio, "youtube", Some("2026-08-29")).id;
        let said = held(&conn);
        assert!(
            said[0].starts_with("Night Ferry (") && said[0].contains("29 August"),
            "{said:?}"
        );
        conn.execute(
            "UPDATE release SET status = 'released', released_at = '2026-08-29' WHERE id = ?1",
            [&release],
        )
        .unwrap();
        assert_eq!(held(&conn), Vec::<String>::new());
    }

    /// Where nothing is derived, a status somebody set says nothing of its own.
    #[test]
    fn a_kind_with_no_facts_behind_its_statuses_puts_nothing_aside() {
        let mut kind = WorkKind::new("song", "Song");
        kind.statuses = vec![
            crate::profile::config::Status::new("draft", "Draft", Derive::Manual),
            crate::profile::config::Status::new("done", "Done", Derive::Manual),
        ];
        assert!(set_aside(&kind).is_empty());
        kind.statuses[1].derive = Derive::Released;
        assert_eq!(set_aside(&kind), HashSet::from(["draft"]));
    }
}
