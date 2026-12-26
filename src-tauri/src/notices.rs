//! What asks to be looked at, in one shape whatever said it (v1.11, ADR
//! 0168): an agent's proposal, a comment with no answer, a fact still a
//! draft, a file the cloud did not take, a release that goes out unready.
//!
//! A notice is not stored. It is read off what stands now, so one that was
//! dealt with is gone without anybody clearing it. What is stored is what
//! the person saw of it ([`see`]) and which sources they asked not to hear
//! ([`quiet`]) - in the application's database, since the bell gathers every
//! space of the machine and a space that is not open is only read.

use std::collections::{BTreeSet, HashMap};

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::assistant::apply;
use crate::error::Result;
use crate::journal;
use crate::profile::config::Label;

/// What says a notice. A source is what a person silences: "do not tell me
/// of this" is about proposals, not about one of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "NoticeSource")]
pub enum Source {
    /// Comments nobody has answered.
    Comments,
    /// The assistant stopped to ask.
    Questions,
    /// Something proposed for a work, a style, the profile.
    Proposals,
    /// Something proposed for the canon.
    Canon,
    /// Facts of the canon still drafts.
    Drafts,
    /// Files the cloud did not take or give.
    Cloud,
    /// A release that goes out soon and is not ready.
    Releases,
    /// The week's runs cost more than was set aside for them.
    Budget,
    /// Any other warning of the history.
    History,
    /// A copy of the space that did not reach its cloud (v1.12).
    Copies,
    /// Packs of styles: new in a registry, or newer than the space's.
    Packs,
    /// A newer kilna, or a newer plugin.
    Updates,
    /// A newer version of what the profile ships, beside the owner's words.
    Methods,
    /// What a plugin made, or failed to, while nobody was at the window.
    Builds,
    /// Playlists to put right, and releases in none.
    Playlists,
    /// Numbers an agent brought.
    Numbers,
}

impl Source {
    pub const ALL: [Source; 16] = [
        Source::Comments,
        Source::Questions,
        Source::Proposals,
        Source::Canon,
        Source::Drafts,
        Source::Cloud,
        Source::Releases,
        Source::Budget,
        Source::History,
        Source::Copies,
        Source::Packs,
        Source::Updates,
        Source::Methods,
        Source::Builds,
        Source::Playlists,
        Source::Numbers,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Source::Comments => "comments",
            Source::Questions => "questions",
            Source::Proposals => "proposals",
            Source::Canon => "canon",
            Source::Drafts => "drafts",
            Source::Cloud => "cloud",
            Source::Releases => "releases",
            Source::Budget => "budget",
            Source::History => "history",
            Source::Copies => "copies",
            Source::Packs => "packs",
            Source::Updates => "updates",
            Source::Methods => "methods",
            Source::Builds => "builds",
            Source::Playlists => "playlists",
            Source::Numbers => "numbers",
        }
    }

    pub(crate) fn parse(raw: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|source| source.as_str() == raw)
    }

    fn group(self) -> Group {
        match self {
            Source::Comments
            | Source::Questions
            | Source::Proposals
            | Source::Canon
            | Source::Drafts => Group::Waiting,
            Source::Cloud
            | Source::Copies
            | Source::Releases
            | Source::Budget
            | Source::History => Group::Failed,
            Source::Packs
            | Source::Updates
            | Source::Methods
            | Source::Builds
            | Source::Playlists
            | Source::Numbers => Group::News,
        }
    }
}

/// What a notice asks for: an answer, a look at what went wrong, or nothing
/// but to be known.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "NoticeGroup")]
pub enum Group {
    Waiting,
    Failed,
    News,
}

/// One thing to look at.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[ts(optional_fields)]
pub struct Notice {
    /// Its space, its source and the thing itself: the same id for the same
    /// thing whenever it is read.
    pub id: String,
    pub source: Source,
    pub group: Group,
    /// The screen it is dealt with on, by the key the menu knows it by.
    pub screen: String,
    pub space_id: String,
    pub space: String,
    /// Whether its space is the open one.
    pub here: bool,
    /// How many things it speaks of, and how many came since it was seen.
    pub count: usize,
    pub fresh: usize,
    /// When the newest of them came.
    pub at: String,
    /// What they are about, by name, each once: works, cards, a chat.
    pub names: Vec<Label>,
    /// The kind of thing proposed, as [`apply::Pending`] says it; of news,
    /// what was found ([`crate::news`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub work_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chat_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message_id: Option<String>,
    /// The one card its drafts are on, when they are on one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub card_id: Option<String>,
    /// The warning itself, for its sentence.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entry: Option<journal::Entry>,
    /// When each thing came: what `fresh` is counted from.
    #[serde(skip)]
    #[ts(skip)]
    times: Vec<String>,
    /// Whether it goes once it was seen: there is nothing to do about it, so
    /// nothing stands after the look.
    #[serde(skip)]
    #[ts(skip)]
    passing: bool,
}

/// The space a notice is read in.
#[derive(Debug, Clone, Copy)]
pub struct Place<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub here: bool,
}

impl Notice {
    pub(crate) fn new(place: Place<'_>, source: Source, thing: Option<&str>, screen: &str) -> Self {
        let mut id = format!("{}:{}", place.id, source.as_str());
        if let Some(thing) = thing {
            id = format!("{id}:{thing}");
        }
        Self {
            id,
            source,
            group: source.group(),
            screen: screen.to_owned(),
            space_id: place.id.to_owned(),
            space: place.name.to_owned(),
            here: place.here,
            count: 0,
            fresh: 0,
            at: String::new(),
            names: Vec::new(),
            kind: None,
            work_id: None,
            chat_id: None,
            message_id: None,
            card_id: None,
            entry: None,
            times: Vec::new(),
            passing: matches!(source, Source::Builds | Source::Numbers),
        }
    }

    /// What was found decides what is asked: a build that failed is no news
    /// of a build, and a pack one has not got is only there to be known of.
    pub(crate) fn told_by_kind(&mut self, kind: &str) {
        match (self.source, kind) {
            (Source::Builds, "failed") => self.group = Group::Failed,
            (Source::Packs, "new") => self.passing = true,
            _ => {}
        }
    }

    /// It speaks of one thing more, which came at `at`.
    fn holding(mut self, at: &str, name: Option<&str>) -> Self {
        self.hold(at, name);
        self
    }

    fn hold(&mut self, at: &str, name: Option<&str>) {
        self.hold_named(at, name.map(|name| Label::One(name.trim().to_owned())));
    }

    pub(crate) fn hold_named(&mut self, at: &str, name: Option<Label>) {
        self.count += 1;
        self.fresh += 1;
        if at > self.at.as_str() {
            at.clone_into(&mut self.at);
        }
        self.times.push(at.to_owned());
        if let Some(name) = name.filter(|name| !name.is_blank())
            && !self.names.contains(&name)
        {
            self.names.push(name);
        }
    }
}

/// Everything a space has to say, newest first. A space of an older schema,
/// read and not migrated, says what it can: a source that cannot be read in
/// it is passed over.
pub fn of_space(conn: &Connection, place: Place<'_>) -> Vec<Notice> {
    let Ok(profile_id) = crate::actions::active_profile_id(conn) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for read in [
        comments, questions, proposals, drafts, cloud, warnings, numbers,
    ] {
        match read(conn, &profile_id, place) {
            Ok(notices) => found.extend(notices),
            Err(cause) if place.here => {
                crate::log::warn("notices", &format!("a source could not be read: {cause}"));
            }
            Err(_) => {}
        }
    }
    found.sort_by(|left, right| right.at.cmp(&left.at).then_with(|| left.id.cmp(&right.id)));
    found
}

/// One line for the space's comments, however many wait: they are read and
/// answered on one screen, one after another.
fn comments(conn: &Connection, profile_id: &str, place: Place<'_>) -> Result<Vec<Notice>> {
    let mut statement = conn.prepare(
        "SELECT c.created_at, w.title FROM comment c LEFT JOIN work w ON w.id = c.work_id
          WHERE c.profile_id = ?1 AND c.state = ?2
          ORDER BY c.created_at DESC, c.rowid DESC",
    )?;
    let rows = statement.query_map(params![profile_id, crate::comment::OPEN], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?))
    })?;
    let mut notice = Notice::new(place, Source::Comments, None, "comments");
    for row in rows {
        let (at, title) = row?;
        notice.hold(&at, title.as_deref());
    }
    Ok(some(notice))
}

/// A chat whose last answer was a question.
fn questions(conn: &Connection, profile_id: &str, place: Place<'_>) -> Result<Vec<Notice>> {
    let mut statement = conn.prepare(
        "SELECT c.id, c.waiting_since, coalesce(w.title, c.title), c.work_id
           FROM chat c LEFT JOIN work w ON w.id = c.work_id
          WHERE c.profile_id = ?1 AND c.waiting_since IS NOT NULL",
    )?;
    let rows = statement.query_map(params![profile_id], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, Option<String>>(2)?,
            row.get::<_, Option<String>>(3)?,
        ))
    })?;
    let mut found = Vec::new();
    for row in rows {
        let (chat, since, title, work) = row?;
        let mut notice = Notice::new(place, Source::Questions, Some(&chat), "catalogue")
            .holding(&since, title.as_deref());
        notice.chat_id = Some(chat);
        notice.work_id = work;
        found.push(notice);
    }
    Ok(found)
}

/// Each proposal waiting for an answer: one line each, since each is read
/// and answered by itself.
fn proposals(conn: &Connection, profile_id: &str, place: Place<'_>) -> Result<Vec<Notice>> {
    let mut titles = conn.prepare("SELECT title FROM work WHERE id = ?1")?;
    let mut found = Vec::new();
    for pending in apply::pending(conn, profile_id)? {
        let source = source_of(&pending.kind);
        let work = pending
            .work_id
            .as_deref()
            .and_then(|id| titles.query_row([id], |row| row.get::<_, String>(0)).ok());
        let mut notice = Notice::new(place, source, Some(&pending.message_id), "proposals")
            .holding(
                &pending.created_at,
                work.as_deref().or(pending.chat_title.as_deref()),
            );
        notice.kind = Some(pending.kind);
        notice.work_id = pending.work_id;
        notice.chat_id = Some(pending.chat_id);
        notice.message_id = Some(pending.message_id);
        found.push(notice);
    }
    Ok(found)
}

/// Whose a proposal is. Whatever it is about, it is gone through and answered
/// in the one queue (v1.16).
fn source_of(kind: &str) -> Source {
    match kind {
        "canon" | "cardPrompt" | "cardNote" => Source::Canon,
        _ => Source::Proposals,
    }
}

/// One line for every fact still a draft, by the cards they are on.
fn drafts(conn: &Connection, profile_id: &str, place: Place<'_>) -> Result<Vec<Notice>> {
    let mut statement = conn.prepare(
        "SELECT f.created_at, f.note_id, n.title
           FROM canon_fact f JOIN note n ON n.id = f.note_id
          WHERE f.profile_id = ?1 AND f.status = 'draft'
          ORDER BY f.created_at DESC, f.rowid DESC",
    )?;
    let rows = statement.query_map(params![profile_id], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, Option<String>>(2)?,
        ))
    })?;
    let mut notice = Notice::new(place, Source::Drafts, None, "canon");
    let mut cards = BTreeSet::new();
    for row in rows {
        let (at, card, title) = row?;
        notice.hold(&at, title.as_deref());
        cards.insert(card);
    }
    if cards.len() == 1 {
        notice.card_id = cards.pop_first();
    }
    Ok(some(notice))
}

/// One line for every file that did not go to the cloud or come from it.
fn cloud(conn: &Connection, profile_id: &str, place: Place<'_>) -> Result<Vec<Notice>> {
    let mut statement =
        conn.prepare("SELECT updated_at FROM transfer WHERE profile_id = ?1 AND state = 'failed'")?;
    let rows = statement.query_map(params![profile_id], |row| row.get::<_, String>(0))?;
    let mut notice = Notice::new(place, Source::Cloud, None, "settings");
    for at in rows {
        notice.hold(&at?, None);
    }
    Ok(some(notice))
}

/// The history's warnings, each its own line: what one says is a sentence
/// about one release or one week.
fn warnings(conn: &Connection, profile_id: &str, place: Place<'_>) -> Result<Vec<Notice>> {
    Ok(journal::warnings(conn, profile_id)?
        .into_iter()
        .map(|entry| {
            let (source, screen) = match entry.action.as_str() {
                "release.notReady" => (Source::Releases, "calendar"),
                "assistant.overBudget" => (Source::Budget, "settings"),
                _ => (Source::History, "catalogue"),
            };
            let mut notice = Notice::new(place, source, Some(&entry.id), screen)
                .holding(&entry.created_at, None);
            if entry.entity.as_deref() == Some("work") {
                notice.work_id.clone_from(&entry.entity_id);
            }
            // Read in the history, it is read here too.
            if entry.read_at.is_some() {
                notice.fresh = 0;
                notice.times.clear();
            }
            notice.entry = Some(entry);
            notice
        })
        .collect())
}

/// How far back numbers an agent brought are news.
const NUMBERS_DAYS: &str = "-7 days";

/// The last time an agent brought the numbers of the releases, unasked: the
/// person who presses the button sees them come.
fn numbers(conn: &Connection, profile_id: &str, place: Place<'_>) -> Result<Vec<Notice>> {
    let Some(entry) = journal::latest(conn, profile_id, "release.numbersRecorded", NUMBERS_DAYS)?
    else {
        return Ok(Vec::new());
    };
    let mut notice =
        Notice::new(place, Source::Numbers, None, "dashboard").holding(&entry.created_at, None);
    notice.entry = Some(entry);
    Ok(vec![notice])
}

fn some(notice: Notice) -> Vec<Notice> {
    if notice.count == 0 {
        Vec::new()
    } else {
        vec![notice]
    }
}

/// The notices with what the person saw of them taken off, and without the
/// sources they silenced.
pub fn told(app: &Connection, notices: Vec<Notice>) -> Result<Vec<Notice>> {
    let quiet = quieted(app)?;
    let heard = notices
        .into_iter()
        .filter(|notice| !quiet.contains(&notice.source))
        .collect();
    counted(app, heard)
}

/// How much of each is new since the person looked, whatever they asked the
/// bell not to say: the phone is told by a choice of its own (ADR 0303).
pub fn counted(app: &Connection, notices: Vec<Notice>) -> Result<Vec<Notice>> {
    let mut statement = app.prepare("SELECT id, at FROM notice_seen")?;
    let seen = statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<HashMap<String, String>>>()?;
    Ok(notices
        .into_iter()
        .map(|mut notice| {
            if let Some(at) = seen.get(&notice.id) {
                notice.fresh = notice.times.iter().filter(|time| *time > at).count();
            }
            notice
        })
        .filter(|notice| !notice.passing || notice.fresh > 0)
        .collect())
}

/// A notice as it was when it was seen.
#[derive(Debug, Clone, Deserialize, ts_rs::TS)]
#[ts(rename = "SeenNotice")]
pub struct Seen {
    pub id: String,
    /// The notice's own `at`: what came between the reading and the press is
    /// not seen by it.
    pub at: String,
}

/// The moment a notice was last looked at, when it was.
pub fn seen_at(app: &Connection, id: &str) -> Result<Option<String>> {
    Ok(app
        .query_row("SELECT at FROM notice_seen WHERE id = ?1", [id], |row| {
            row.get(0)
        })
        .optional()?)
}

/// Keep that these were seen. Seen up to a moment stays seen: an older
/// reading pressed late takes nothing back.
pub fn see(app: &Connection, seen: &[Seen]) -> Result<()> {
    let mut statement = app.prepare(
        "INSERT INTO notice_seen (id, at) VALUES (?1, ?2)
         ON CONFLICT (id) DO UPDATE SET at = max(at, excluded.at)",
    )?;
    for one in seen {
        statement.execute(params![one.id, one.at])?;
    }
    Ok(())
}

/// The line of the open space's history a notice speaks of, by its id.
pub fn line_of<'a>(id: &'a str, space_id: &str) -> Option<&'a str> {
    let (source, thing) = id
        .strip_prefix(space_id)?
        .strip_prefix(':')?
        .split_once(':')?;
    matches!(
        Source::parse(source)?,
        Source::Releases | Source::Budget | Source::History
    )
    .then_some(thing)
}

/// Hear no more of a source, or hear it again.
pub fn quiet(app: &Connection, source: Source, quiet: bool) -> Result<()> {
    if quiet {
        app.execute(
            "INSERT OR IGNORE INTO notice_quiet (source) VALUES (?1)",
            [source.as_str()],
        )?;
    } else {
        app.execute(
            "DELETE FROM notice_quiet WHERE source = ?1",
            [source.as_str()],
        )?;
    }
    Ok(())
}

/// The sources silenced. One a newer build silenced and this one does not
/// know is passed over.
pub fn quieted(app: &Connection) -> Result<BTreeSet<Source>> {
    let mut statement = app.prepare("SELECT source FROM notice_quiet")?;
    let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
    let mut found = BTreeSet::new();
    for row in rows {
        found.extend(Source::parse(&row?));
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::journal::Record;

    const HERE: Place<'_> = Place {
        id: "here",
        name: "Harbour",
        here: true,
    };

    fn space() -> (Connection, String) {
        let conn = crate::db::open_in_memory().unwrap();
        crate::profile::seed(&conn, crate::profile::DEFAULT_KIND).unwrap();
        let profile = crate::actions::active_profile_id(&conn).unwrap();
        (conn, profile)
    }

    fn comment(conn: &Connection, profile: &str, id: &str, state: &str, at: &str) {
        conn.execute(
            "INSERT INTO comment (id, profile_id, channel, body, state, created_at, updated_at)
             VALUES (?1, ?2, 'YouTube', 'Lovely', ?3, ?4, ?4)",
            params![id, profile, state, at],
        )
        .unwrap();
    }

    #[test]
    fn unanswered_comments_are_one_line_and_the_new_ones_are_counted() {
        let (conn, profile) = space();
        let app = crate::db::open_app_in_memory().unwrap();
        comment(&conn, &profile, "c1", "open", "2026-05-01T10:00:00Z");
        comment(&conn, &profile, "c2", "open", "2026-05-02T10:00:00Z");
        comment(&conn, &profile, "c3", "posted", "2026-05-03T10:00:00Z");

        let read = || told(&app, of_space(&conn, HERE)).unwrap();
        let first = read();
        assert_eq!(first.len(), 1);
        assert_eq!((first[0].count, first[0].fresh), (2, 2));
        assert_eq!(first[0].at, "2026-05-02T10:00:00Z");

        see(
            &app,
            &[Seen {
                id: first[0].id.clone(),
                at: first[0].at.clone(),
            }],
        )
        .unwrap();
        assert_eq!(read()[0].fresh, 0, "seen, it still stands");

        comment(&conn, &profile, "c4", "open", "2026-05-04T10:00:00Z");
        let again = read();
        assert_eq!((again[0].count, again[0].fresh), (3, 1));

        // An older reading pressed late does not make the newer one unseen.
        for at in ["2026-05-04T10:00:00Z", "2026-05-01T10:00:00Z"] {
            see(
                &app,
                &[Seen {
                    id: again[0].id.clone(),
                    at: at.to_owned(),
                }],
            )
            .unwrap();
        }
        assert_eq!(read()[0].fresh, 0);
    }

    #[test]
    fn a_proposal_is_told_until_it_is_answered() {
        let (conn, profile) = space();
        let chat = crate::assistant::create(
            &conn,
            &profile,
            crate::assistant::NewChat {
                title: Some("Harbour town".to_owned()),
                ..Default::default()
            },
        )
        .unwrap();
        for (kind, source) in [
            ("version", Source::Proposals),
            ("canon", Source::Canon),
            ("reply", Source::Proposals),
        ] {
            let meta = serde_json::json!({ "proposal": { "kind": kind } });
            let message = crate::assistant::append(
                &conn,
                &chat.id,
                "assistant",
                "Here it is",
                meta.as_object().unwrap().clone(),
            )
            .unwrap();
            let told = of_space(&conn, HERE);
            assert_eq!(told.len(), 1, "{kind}");
            assert_eq!(told[0].source, source);
            assert_eq!(told[0].screen, "proposals");
            assert_eq!(told[0].group, Group::Waiting);
            assert_eq!(told[0].names, [Label::One("Harbour town".to_owned())]);
            assert_eq!(told[0].message_id.as_deref(), Some(message.id.as_str()));

            conn.execute(
                "UPDATE chat_message SET meta = json_set(meta, '$.applied', json('{}'))",
                [],
            )
            .unwrap();
            assert!(of_space(&conn, HERE).is_empty(), "answered, it is gone");
        }
    }

    #[test]
    fn a_warning_read_in_the_history_is_seen_in_the_bell() {
        let (conn, profile) = space();
        let app = crate::db::open_app_in_memory().unwrap();
        journal::record(&conn, &profile, Record::new("work.updated"));
        journal::record(&conn, &profile, Record::new("release.notReady").warn());

        let told_now = told(&app, of_space(&conn, HERE)).unwrap();
        assert_eq!(told_now.len(), 1, "an ordinary edit is not a notice");
        assert_eq!(told_now[0].source, Source::Releases);
        assert_eq!(told_now[0].fresh, 1);

        let line = line_of(&told_now[0].id, "here").unwrap();
        assert_eq!(line_of(&told_now[0].id, "elsewhere"), None);
        journal::mark_one_read(&conn, line).unwrap();
        assert_eq!(told(&app, of_space(&conn, HERE)).unwrap()[0].fresh, 0);
        assert_eq!(journal::unread_count(&conn, &profile).unwrap(), 0);
    }

    #[test]
    fn a_silenced_source_is_not_told_until_it_is_heard_again() {
        let (conn, profile) = space();
        let app = crate::db::open_app_in_memory().unwrap();
        comment(&conn, &profile, "c1", "open", "2026-05-01T10:00:00Z");
        quiet(&app, Source::Comments, true).unwrap();
        quiet(&app, Source::Comments, true).unwrap();
        assert!(told(&app, of_space(&conn, HERE)).unwrap().is_empty());
        assert_eq!(quieted(&app).unwrap(), BTreeSet::from([Source::Comments]));
        quiet(&app, Source::Comments, false).unwrap();
        assert_eq!(told(&app, of_space(&conn, HERE)).unwrap().len(), 1);
    }

    #[test]
    fn a_space_of_an_older_schema_says_what_it_can() {
        let (conn, profile) = space();
        comment(&conn, &profile, "c1", "open", "2026-05-01T10:00:00Z");
        conn.execute("DROP TABLE transfer", []).unwrap();
        let away = Place {
            here: false,
            ..HERE
        };
        let told = of_space(&conn, away);
        assert_eq!(told.len(), 1);
        assert!(!told[0].here);
    }

    #[test]
    fn a_source_is_written_as_it_is_read() {
        for source in Source::ALL {
            assert_eq!(Source::parse(source.as_str()), Some(source));
            assert_eq!(
                serde_json::to_value(source).unwrap(),
                source.as_str(),
                "the window silences it by the word the table keeps"
            );
        }
    }
}
