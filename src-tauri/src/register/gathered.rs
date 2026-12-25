//! The words the register gathers by itself (v1.38, ADR 0196).
//!
//! A term is entered by a person, and until now that was the only way a word
//! got into the register: what nobody noticed was never spent. kilna reads the
//! texts as they stand - the current version of every work - and finds the
//! words they lean on ([`crate::words::gathered`]). The person says what each
//! is: a term, as strict as they like, or not a repeat. Until they do, it
//! stands apart from the terms and bans nothing.
//!
//! The count is made in the background when the texts have changed, and kept:
//! a text being written is checked against it at every pause, which is no
//! time to read two hundred others.

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use sha2::{Digest, Sha256};

use super::matching::Stems;
use super::{TermScope, TermUse};
use crate::error::{Error, Result};
use crate::words::{self, gathered::Gathered};

/// Raised when words are gathered by another rule: what the new rule finds is
/// then no news, any more than what the first count found.
const RULE: u32 = 1;
/// How long a word is new, and how long one that is gone is spoken of, in days.
const NEWS_DAYS: u32 = 7;

/// A word the texts lean on that nobody has said anything about yet.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct GatheredWord {
    /// What its forms are grouped by. Not for showing.
    pub stem: String,
    /// The form the texts say most.
    pub word: String,
    /// In how many works.
    pub works: usize,
    /// How many times more works than speech would put it in; none for a
    /// language kilna has no list of.
    pub times: Option<f64>,
    /// Whether it was found within the week.
    pub fresh: bool,
}

/// What the last count found.
#[derive(Debug, Clone, Default, PartialEq, Serialize, ts_rs::TS)]
pub struct Gathering {
    /// None until the texts are first counted.
    pub counted_at: Option<String>,
    /// How many texts were read.
    pub works: usize,
    /// The words, the one in most works first.
    pub words: Vec<GatheredWord>,
    /// The words the texts stopped leaning on within the week.
    pub gone: Vec<String>,
    /// The words said not to be a repeat.
    pub dismissed: Vec<String>,
}

/// A gathered word, told whole: how it is said, and where.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct GatheredCard {
    /// Every form the texts say, the one said most first.
    pub forms: Vec<String>,
    /// The works it is in, the one that says it most first.
    pub uses: Vec<TermUse>,
}

/// One work's current text.
struct Body {
    work_id: String,
    text: String,
}

/// The texts a count reads.
pub struct Texts {
    bodies: Vec<Body>,
    /// What they are, so that the same texts are not counted twice.
    mark: String,
}

impl Texts {
    /// The words they lean on. The long part, and it needs no database.
    pub fn count(&self) -> Vec<Gathered> {
        words::gathered::gather(self.bodies.iter().map(|body| body.text.as_str()))
    }
}

/// The current text of every work: of the sung roles where the space sings,
/// since the plot of a clip repeats "camera" and no song does; of every role
/// that is not put together from phrases where it does not.
pub fn texts(conn: &Connection, profile_id: &str) -> Result<Texts> {
    let config = crate::profile::config_for(conn, profile_id)?;
    let sung = |kind: &str, role: &str| {
        config
            .vocabulary(kind)
            .version_roles
            .iter()
            .any(|known| known.key == role && known.sung)
    };
    let sings = config.all_version_roles().iter().any(|role| role.sung);
    let mut statement = conn.prepare(
        "SELECT w.kind, v.role, w.id, v.body FROM work w
           JOIN work_version v ON v.id = w.current_version_id
          WHERE w.profile_id = ?1
          ORDER BY w.rowid",
    )?;
    let rows = statement
        .query_map(params![profile_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                Body {
                    work_id: row.get(2)?,
                    text: row.get(3)?,
                },
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let bodies: Vec<Body> = rows
        .into_iter()
        .filter(|(kind, role, _)| {
            if sings {
                sung(kind, role)
            } else {
                config.composition_for(kind, role).is_none()
            }
        })
        .map(|(_, _, body)| body)
        .collect();

    let mut hasher = Sha256::new();
    for body in &bodies {
        hasher.update(body.text.len().to_le_bytes());
        hasher.update(body.text.as_bytes());
    }
    let digest: String = hasher
        .finalize()
        .iter()
        .take(16)
        .map(|byte| format!("{byte:02x}"))
        .collect();
    Ok(Texts {
        bodies,
        mark: format!("{RULE}:{digest}"),
    })
}

/// Whether these are the texts that were counted last.
pub fn is_counted(conn: &Connection, profile_id: &str, texts: &Texts) -> Result<bool> {
    Ok(last_mark(conn, profile_id)?.as_deref() == Some(texts.mark.as_str()))
}

fn last_mark(conn: &Connection, profile_id: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT mark FROM gathering WHERE profile_id = ?1",
            params![profile_id],
            |row| row.get(0),
        )
        .optional()?)
}

/// Keep what a count of `texts` found.
pub fn keep(
    conn: &Connection,
    profile_id: &str,
    texts: &Texts,
    found: &[Gathered],
    at: &str,
) -> Result<()> {
    let rule = format!("{RULE}:");
    // What the first count finds, or the first by another rule, is what was
    // always there.
    let news = last_mark(conn, profile_id)?.is_some_and(|mark| mark.starts_with(&rule));
    crate::db::unit::atomically(conn, |conn| {
        if news {
            conn.execute(
                "UPDATE gathered_word SET gone_at = coalesce(gone_at, ?2) WHERE profile_id = ?1",
                params![profile_id, at],
            )?;
        } else {
            conn.execute(
                "DELETE FROM gathered_word WHERE profile_id = ?1",
                params![profile_id],
            )?;
        }
        let mut put = conn.prepare(
            "INSERT INTO gathered_word (profile_id, stem, word, works, times, since)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT (profile_id, stem) DO UPDATE
                SET word = excluded.word, works = excluded.works, times = excluded.times,
                    gone_at = NULL",
        )?;
        for one in found {
            put.execute(params![
                profile_id,
                one.stem,
                one.word,
                i64::try_from(one.texts).unwrap_or(i64::MAX),
                one.times,
                news.then_some(at),
            ])?;
        }
        conn.execute(
            "DELETE FROM gathered_word WHERE profile_id = ?1 AND gone_at < ?2",
            params![profile_id, week_before(conn, at)?],
        )?;
        conn.execute(
            "INSERT INTO gathering (profile_id, works, mark, counted_at) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (profile_id) DO UPDATE
                SET works = excluded.works, mark = excluded.mark, counted_at = excluded.counted_at",
            params![
                profile_id,
                i64::try_from(texts.bodies.len()).unwrap_or(i64::MAX),
                texts.mark,
                at
            ],
        )?;
        Ok(())
    })
}

/// The texts are the ones counted last: say that they were looked at.
pub fn looked(conn: &Connection, profile_id: &str, at: &str) -> Result<()> {
    conn.execute(
        "UPDATE gathering SET counted_at = ?2 WHERE profile_id = ?1",
        params![profile_id, at],
    )?;
    Ok(())
}

/// Count the texts now, whatever was counted before.
pub fn recount(conn: &Connection, profile_id: &str, at: &str) -> Result<()> {
    let texts = texts(conn, profile_id)?;
    keep(conn, profile_id, &texts, &texts.count(), at)
}

/// The moment news stops being news, in the shape every stamp has.
fn week_before(conn: &Connection, at: &str) -> Result<String> {
    Ok(conn.query_row(
        "SELECT strftime('%Y-%m-%dT%H:%M:%fZ', ?1, ?2)",
        params![at, format!("-{NEWS_DAYS} days")],
        |row| row.get(0),
    )?)
}

/// What the last count found, less what the person has spoken of: the words
/// that are terms and the words that are not a repeat. A space that does not
/// gather has nothing gathered, whatever was counted before it stopped.
pub fn read(conn: &Connection, profile_id: &str, now: &str) -> Result<Gathering> {
    let last: Option<(String, i64)> = conn
        .query_row(
            "SELECT counted_at, works FROM gathering WHERE profile_id = ?1",
            params![profile_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let dismissed = dismissals(conn, profile_id)?;
    let gathers = crate::profile::config_for(conn, profile_id)?.gather_words != Some(false);
    let Some((counted_at, works)) = last.filter(|_| gathers) else {
        return Ok(Gathering {
            dismissed,
            ..Gathering::default()
        });
    };
    let settled = settled(conn, profile_id, &dismissed)?;
    let week = week_before(conn, now)?;
    let mut statement = conn.prepare(
        "SELECT stem, word, works, times, since, gone_at FROM gathered_word
          WHERE profile_id = ?1 ORDER BY works DESC, word",
    )?;
    let rows = statement
        .query_map(params![profile_id], |row| {
            Ok((
                GatheredWord {
                    stem: row.get(0)?,
                    word: row.get(1)?,
                    works: usize::try_from(row.get::<_, i64>(2)?).unwrap_or(0),
                    times: row.get(3)?,
                    fresh: row
                        .get::<_, Option<String>>(4)?
                        .is_some_and(|since| since >= week),
                },
                row.get::<_, Option<String>>(5)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut words = Vec::new();
    let mut gone = Vec::new();
    for (word, gone_at) in rows {
        if settled.contains(&word.stem) {
            continue;
        }
        match gone_at {
            None => words.push(word),
            Some(at) if at >= week => gone.push(word.word),
            Some(_) => {}
        }
    }
    Ok(Gathering {
        counted_at: Some(counted_at),
        works: usize::try_from(works).unwrap_or(0),
        words,
        gone,
        dismissed,
    })
}

/// How a word is said across the texts, and in which works. Read from the
/// texts as they are now, not as they were counted.
pub fn card(conn: &Connection, profile_id: &str, word: &str) -> Result<GatheredCard> {
    let mut stems = Stems::default();
    let stem = stems.of(&kept_as(word)?);
    let mut forms: HashMap<String, usize> = HashMap::new();
    let mut uses = Vec::new();
    for body in texts(conn, profile_id)?.bodies {
        let mut found = 0;
        for one in words::words(&body.text) {
            if !one.bracketed && stems.of(one.text) == stem {
                found += 1;
                *forms.entry(one.text.to_lowercase()).or_default() += 1;
            }
        }
        if found == 0 {
            continue;
        }
        if let Some(work) = crate::work::get(conn, &body.work_id)? {
            uses.push(TermUse {
                work_id: work.id,
                title: work.title,
                kind: work.kind,
                found,
                named: false,
            });
        }
    }
    let mut forms: Vec<(String, usize)> = forms.into_iter().collect();
    forms.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    super::most_first(&mut uses);
    Ok(GatheredCard {
        forms: forms.into_iter().map(|(form, _)| form).collect(),
        uses,
    })
}

/// The gathered words a text is checked for: none where no count reads it, as
/// a clip's plot in a space of songs.
pub fn looked_for(conn: &Connection, profile_id: &str, sung: bool) -> Result<Vec<GatheredWord>> {
    let config = crate::profile::config_for(conn, profile_id)?;
    if !sung && config.all_version_roles().iter().any(|role| role.sung) {
        return Ok(Vec::new());
    }
    Ok(read(conn, profile_id, &crate::time::now())?.words)
}

/// The stems the person has spoken of. A term of several words speaks of none
/// of them alone.
fn settled(conn: &Connection, profile_id: &str, dismissed: &[String]) -> Result<HashSet<String>> {
    let mut stems = Stems::default();
    let mut out: HashSet<String> = HashSet::new();
    let mut add = |word: &str| {
        if let [one] = words::words(word).as_slice() {
            out.insert(stems.of(&one.lower()));
        }
    };
    for term in super::spent(conn, profile_id)? {
        if term.scope.reads(TermScope::Lyrics) {
            add(&term.word);
            term.forms.iter().for_each(|form| add(form));
        }
    }
    dismissed.iter().for_each(|word| add(word));
    Ok(out)
}

/// The words said not to be a repeat, by the alphabet.
pub fn dismissals(conn: &Connection, profile_id: &str) -> Result<Vec<String>> {
    let mut statement =
        conn.prepare("SELECT word FROM gathered_dismissal WHERE profile_id = ?1 ORDER BY word")?;
    let rows = statement.query_map(params![profile_id], |row| row.get(0))?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

/// The word as a dismissal is kept.
pub fn kept_as(word: &str) -> Result<String> {
    let word = word.trim().to_lowercase();
    if words::words(&word).len() == 1 {
        Ok(word)
    } else {
        Err(Error::refused("gathered.needsWord"))
    }
}

pub fn is_dismissed(conn: &Connection, profile_id: &str, word: &str) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM gathered_dismissal WHERE profile_id = ?1 AND word = ?2)",
        params![profile_id, word],
        |row| row.get(0),
    )?)
}

/// "Not a repeat", with the moment decided (ADR 0014).
pub fn dismiss_at(conn: &Connection, profile_id: &str, word: &str, at: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO gathered_dismissal (profile_id, word, dismissed_at) VALUES (?1, ?2, ?3)
         ON CONFLICT (profile_id, word) DO NOTHING",
        params![profile_id, word, at],
    )?;
    Ok(())
}

/// Take "not a repeat" back.
pub fn restore(conn: &Connection, profile_id: &str, word: &str) -> Result<()> {
    conn.execute(
        "DELETE FROM gathered_dismissal WHERE profile_id = ?1 AND word = ?2",
        params![profile_id, word],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::register::{NewTerm, TermPatch};

    const MONDAY: &str = "2026-12-07T10:00:00.000Z";
    const TUESDAY: &str = "2026-12-08T10:00:00.000Z";
    const NEXT_MONTH: &str = "2027-01-07T10:00:00.000Z";

    /// A song whose text says `words` and enough else to be a song.
    fn song(conn: &Connection, profile_id: &str, title: &str, words: &str) -> String {
        let song = fixtures::song(conn, profile_id, title);
        write(conn, &song.id, words);
        song.id
    }

    fn write(conn: &Connection, work_id: &str, words: &str) {
        let body = format!("[Verse 1]\n{words}\n{}", "и ".repeat(200));
        fixtures::version(conn, work_id, "lyrics", &body);
    }

    fn words(conn: &Connection, profile_id: &str, now: &str) -> Vec<(String, usize, bool)> {
        read(conn, profile_id, now)
            .unwrap()
            .words
            .into_iter()
            .map(|one| (one.word, one.works, one.fresh))
            .collect()
    }

    #[test]
    fn what_the_first_count_finds_is_no_news_and_what_the_next_one_finds_is() {
        let (conn, profile_id) = fixtures::workspace();
        assert_eq!(
            read(&conn, &profile_id, MONDAY).unwrap(),
            Gathering::default()
        );
        let songs: Vec<String> = (0..5)
            .map(|n| song(&conn, &profile_id, &format!("Song {n}"), "маяк"))
            .collect();
        recount(&conn, &profile_id, MONDAY).unwrap();
        assert_eq!(
            words(&conn, &profile_id, MONDAY),
            [("маяк".into(), 5, false)]
        );

        // The songs are rewritten: the current versions are what is read.
        for id in &songs {
            write(&conn, id, "сухогруз");
        }
        let now = texts(&conn, &profile_id).unwrap();
        assert!(!is_counted(&conn, &profile_id, &now).unwrap());
        keep(&conn, &profile_id, &now, &now.count(), TUESDAY).unwrap();
        assert!(is_counted(&conn, &profile_id, &now).unwrap());
        let found = read(&conn, &profile_id, TUESDAY).unwrap();
        assert_eq!(found.counted_at.as_deref(), Some(TUESDAY));
        assert_eq!((found.works, found.gone), (5, vec!["маяк".to_owned()]));
        assert_eq!(
            words(&conn, &profile_id, TUESDAY),
            [("сухогруз".into(), 5, true)]
        );

        // Neither is news for ever.
        let later = read(&conn, &profile_id, NEXT_MONTH).unwrap();
        assert!(later.gone.is_empty() && !later.words[0].fresh);
        recount(&conn, &profile_id, NEXT_MONTH).unwrap();
        let held: i64 = conn
            .query_row("SELECT count(*) FROM gathered_word", [], |row| row.get(0))
            .unwrap();
        assert_eq!(held, 1, "a word long gone is not kept");
    }

    #[test]
    fn a_word_spoken_of_is_not_brought_up() {
        let (conn, profile_id) = fixtures::workspace();
        for n in 0..5 {
            let title = format!("Song {n}");
            song(&conn, &profile_id, &title, "маяк, сухогруз, лестница");
        }
        recount(&conn, &profile_id, MONDAY).unwrap();
        assert_eq!(words(&conn, &profile_id, MONDAY).len(), 3);

        let term = crate::actions::register::create(
            &conn,
            NewTerm {
                word: "маяки".into(),
                ..NewTerm::default()
            },
        )
        .unwrap();
        crate::actions::register::dismiss_gathered(&conn, " Сухогрузы ").unwrap();
        crate::actions::register::dismiss_gathered(&conn, "сухогрузы").unwrap();
        let left = read(&conn, &profile_id, MONDAY).unwrap();
        assert_eq!(left.words.len(), 1, "{left:?}");
        assert_eq!(left.words[0].word, "лестница");
        assert_eq!(left.dismissed, ["сухогрузы"]);

        // A word that is only sung a certain way is still gathered, and one
        // no longer dismissed is there at once, without a count.
        let only_sung = TermPatch {
            strictness: Some(None),
            sung: Some(vec![crate::register::Sung {
                written: "маяк".into(),
                sung: "маЯк".into(),
            }]),
            ..TermPatch::default()
        };
        crate::actions::register::update(&conn, &term.id, only_sung).unwrap();
        crate::actions::register::restore_gathered(&conn, "сухогрузы").unwrap();
        assert_eq!(words(&conn, &profile_id, MONDAY).len(), 3);

        let refused = crate::actions::register::dismiss_gathered(&conn, "a dark sea");
        assert_eq!(
            refused.unwrap_err().reason().key,
            "refusal.gathered.needsWord"
        );
    }

    #[test]
    fn where_songs_are_sung_the_plot_of_a_clip_is_not_read() {
        let (conn, profile_id) = fixtures::workspace();
        song(&conn, &profile_id, "Tide", "маяк");
        let clip = fixtures::work(&conn, &profile_id, "video", "Tide, the clip");
        fixtures::version(&conn, &clip.id, "plot", "камера, маяк");
        assert_eq!(texts(&conn, &profile_id).unwrap().bodies.len(), 1);
        assert!(
            looked_for(&conn, &profile_id, false).unwrap().is_empty(),
            "nor is it checked for what the songs lean on"
        );
    }

    #[test]
    fn a_word_is_told_by_its_forms_and_the_works_that_say_it() {
        let (conn, profile_id) = fixtures::workspace();
        song(&conn, &profile_id, "Tide", "маяк");
        let most = song(&conn, &profile_id, "Pier", "маяка, у маяка, Маяк\n[Маяк]");
        song(&conn, &profile_id, "Rope", "сухогруз");

        let told = card(&conn, &profile_id, "маяки").unwrap();
        assert_eq!(told.forms, ["маяк", "маяка"]);
        let uses: Vec<(&str, usize)> = told
            .uses
            .iter()
            .map(|one| (one.title.as_str(), one.found))
            .collect();
        assert_eq!(uses, [("Pier", 3), ("Tide", 1)]);
        assert_eq!(told.uses[0].work_id, most);
    }

    #[test]
    fn a_space_that_does_not_gather_has_nothing_gathered() {
        let (conn, profile_id) = fixtures::workspace();
        for n in 0..5 {
            song(&conn, &profile_id, &format!("Song {n}"), "маяк");
        }
        recount(&conn, &profile_id, MONDAY).unwrap();
        conn.execute(
            "UPDATE profile SET config = json_set(config, '$.gather_words', json('false'))",
            [],
        )
        .unwrap();
        let off = read(&conn, &profile_id, MONDAY).unwrap();
        assert_eq!(off, Gathering::default());
    }
}
