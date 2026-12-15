//! A demo corpus for a space that wants one (v0.129, FR-16): a handful of
//! works at every stage, versions to compare, a score, notes, a card of the
//! canon and releases on the calendar of the coming days - so a new person
//! sees each screen with something on it. Since v0.203 also the boards of
//! the piece at its idea, the words of the register, a collection and a
//! slot booked on the plan; and Studio's demo fills the screens the
//! documentation's pictures show (`studio`).
//!
//! Made up, neutral and in English: no real person, no real title, nothing of
//! anyone's own (the privacy rule of the line). Written through the same
//! gestures a person makes, so every bit of it is in the history and can be
//! undone or deleted like anything else; the dates are counted from today, so
//! the calendar is never a page of the past.

use rusqlite::Connection;
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::actions;
use crate::error::{Error, Result};
use crate::note::NewNote;
use crate::profile::config::ProfileConfig;
use crate::score::NewScore;
use crate::work::version::NewVersion;
use crate::work::{NewWork, WorkPatch};

mod corpus;
mod studio;

use corpus::*;

/// What a demo put into a space.
#[derive(Debug, Clone, Default, Serialize, ts_rs::TS)]
pub struct DemoReport {
    pub works: usize,
    pub notes: usize,
    pub releases: usize,
}

/// Put the demo of the space's craft into it. Refused for a space that
/// already holds works: a demo is a way to look around a new space, never
/// something mixed into a person's own.
pub fn seed(conn: &Connection) -> Result<DemoReport> {
    seed_in(conn, "en")
}

/// The demo in a language: Russian for the window's second language, English
/// - the product's - for any other.
pub fn seed_in(conn: &Connection, language: &str) -> Result<DemoReport> {
    let works: i64 = conn.query_row("SELECT count(*) FROM work", [], |row| row.get(0))?;
    if works > 0 {
        return Err(Error::refused("demo.notEmpty"));
    }
    let profile =
        crate::profile::active(conn)?.ok_or_else(|| Error::refused("profile.noneActive"))?;
    let russian = language.starts_with("ru");
    let corpus = match (profile.key.as_str(), russian) {
        ("music", false) => &STUDIO,
        ("music", true) => &STUDIO_RU,
        ("novel", false) => &NOVEL,
        ("novel", true) => &NOVEL_RU,
        ("podcast", false) => &PODCAST,
        ("podcast", true) => &PODCAST_RU,
        ("poetry", false) => &POETRY,
        ("poetry", true) => &POETRY_RU,
        ("newsletter", false) => &NEWSLETTER,
        ("newsletter", true) => &NEWSLETTER_RU,
        ("track-channel", false) => &TRACKS,
        ("track-channel", true) => &TRACKS_RU,
        (_, false) => &BLOG,
        (_, true) => &BLOG_RU,
    };
    let config = &profile.config;
    let kind = first_writing_kind(config).ok_or_else(|| Error::refused("demo.noKind"))?;
    let mut report = DemoReport::default();
    let mut finished = None;
    let mut made = Vec::new();
    // The piece still at its idea: the first with no text yet. It carries
    // the brief and the boards it is prepared on.
    let at_idea = corpus
        .pieces
        .iter()
        .position(|piece| piece.versions.is_empty());

    for (index, piece) in corpus.pieces.iter().enumerate() {
        let work = actions::work::create(
            conn,
            NewWork {
                kind: kind.clone(),
                title: piece.title.to_owned(),
                ..NewWork::default()
            },
        )?;
        report.works += 1;
        let role = config
            .vocabulary(&kind)
            .version_roles
            .first()
            .map(|r| r.key.clone());
        if let Some(role) = &role {
            for (index, body) in piece.versions.iter().enumerate() {
                actions::version::create(
                    conn,
                    &work.id,
                    NewVersion {
                        role: role.clone(),
                        body: (*body).to_owned(),
                        label: None,
                        meta: None,
                        make_current: index + 1 == piece.versions.len(),
                        parent_version_id: None,
                        trial_id: None,
                    },
                )?;
            }
        }
        // The piece still at its idea carries its brief and its boards,
        // where the kind prepares a work on a conception.
        if Some(index) == at_idea
            && let Some(conception) = config.conception(&kind)
        {
            actions::version::create(
                conn,
                &work.id,
                NewVersion {
                    role: conception.brief.clone(),
                    body: corpus.brief.to_owned(),
                    label: None,
                    meta: None,
                    make_current: true,
                    parent_version_id: None,
                    trial_id: None,
                },
            )?;
            boards(conn, config, &conception.boards, corpus, &work.id)?;
        }
        actions::work::update(
            conn,
            &work.id,
            WorkPatch {
                stage: Some(Some(piece.stage)),
                ..WorkPatch::default()
            },
        )?;
        if piece.stage == 100 && !piece.versions.is_empty() {
            score(conn, config, &kind, &work.id)?;
            finished = Some(work.id.clone());
        }
        made.push((piece, work.id));
    }
    register(conn, corpus)?;
    gather(conn, config, corpus, &made)?;
    // The piece half written is booked a slot on the plan, ten days on: the
    // day it is meant to be finished by.
    if let Some((_, work_id)) = made
        .iter()
        .find(|(piece, _)| piece.stage > 0 && piece.stage < 100 && !piece.versions.is_empty())
    {
        actions::work_plan::plan(
            conn,
            crate::work_plan::NewWorkPlan {
                work_id: work_id.clone(),
                scheduled_at: days_from_today(10),
                note: None,
            },
        )?;
    }

    for (note_kind, body) in corpus.notes {
        let known = config.note_kind(note_kind).is_some();
        actions::note::create(
            conn,
            NewNote {
                body: (*body).to_owned(),
                kind: known.then(|| (*note_kind).to_owned()),
                ..NewNote::default()
            },
        )?;
        report.notes += 1;
    }
    if let Some((card_kind, name, body)) = corpus.card
        && let Some(kind) = config.card_kind(card_kind)
    {
        let profile_id = actions::active_profile_id(conn)?;
        let passport = if kind.root {
            crate::note::root_card(conn, &profile_id, config)?
        } else {
            None
        };
        match passport {
            Some(card) => {
                actions::note::update(
                    conn,
                    &card.id,
                    crate::note::NotePatch {
                        title: Some(Some(name.to_owned())),
                        body: Some(body.to_owned()),
                        ..crate::note::NotePatch::default()
                    },
                )?;
            }
            None => {
                actions::canon::create_card(
                    conn,
                    NewNote {
                        body: body.to_owned(),
                        kind: Some(card_kind.to_owned()),
                        title: Some(name.to_owned()),
                        ..NewNote::default()
                    },
                )?;
            }
        }
        report.notes += 1;
    }

    // What the finished piece goes out as, booked for the coming days: the
    // piece itself where its kind goes out, as a post or a poem does; what is
    // made from it where it does not, as a song goes out as its clip.
    let doors: Vec<String> = config
        .vocabulary(&kind)
        .release_kinds
        .iter()
        .map(|door| door.key.clone())
        // A publication goes out once: through its first door.
        .take(1)
        .collect();
    if let Some(source) = finished.as_ref().filter(|_| !doors.is_empty()) {
        for (offset, door) in doors.iter().enumerate() {
            actions::release::create(
                conn,
                crate::release::NewRelease {
                    work_id: source.clone(),
                    kind: door.clone(),
                    scheduled_at: Some(days_from_today(3 + 4 * offset as i64)),
                    meta: None,
                    scheduled_time: None,
                    time_zone: None,
                },
            )?;
            report.releases += 1;
        }
    } else if let Some(source) = finished {
        let made_of: Vec<String> = config
            .work_kinds
            .iter()
            .filter(|k| k.key != kind && k.has_doors() && k.lab.is_none())
            .map(|k| k.key.clone())
            .take(2)
            .collect();
        let mut derived = Vec::new();
        for (offset, made_kind) in made_of.iter().enumerate() {
            let locale = if russian { "ru" } else { "en" };
            let made = actions::work::derive(conn, &source, made_kind, None, Some(locale), None)?;
            report.works += 1;
            if let Some(release) = made.release_id {
                let day = days_from_today(3 + 4 * offset as i64);
                actions::release::schedule(conn, &release, &day)?;
                report.releases += 1;
            }
            derived.push((made_kind.clone(), made.work.id));
        }
        if profile.key == "music" {
            let found = studio::Found { derived: &derived };
            studio::seed(conn, config, russian, &found, &mut report)?;
        }
    }
    Ok(report)
}

/// The boards of the piece at its idea: the scenarios to write it by, the
/// first starred, on a board a writer reads one card of; the concept on a
/// board every card of goes in. A board's card kind is its first that is
/// not a work of the library - a card of the library needs an entry first.
fn boards(
    conn: &Connection,
    config: &ProfileConfig,
    keys: &[String],
    corpus: &Corpus,
    work_id: &str,
) -> Result<()> {
    use crate::board::{NewCard, Source, Verdict};
    use crate::profile::config::BoardRule;
    for key in keys {
        let Some(board) = config.board(key) else {
            continue;
        };
        let Some(card) = board.cards.iter().find(|card| !card.library) else {
            continue;
        };
        let concept = [corpus.concept.0, corpus.concept.1];
        let texts: Vec<&[&str]> = match board.rule {
            BoardRule::One => corpus.scenarios.iter().map(|one| &one[..]).collect(),
            BoardRule::All => vec![&concept[..]],
        };
        for (index, words) in texts.into_iter().enumerate() {
            let fields = card
                .fields
                .iter()
                .zip(words)
                .map(|(field, text)| (field.key.clone(), (*text).to_owned()))
                .collect();
            actions::board::create(
                conn,
                NewCard {
                    work_id: work_id.to_owned(),
                    board: board.key.clone(),
                    kind: card.key.clone(),
                    topic: String::new(),
                    position: None,
                    source: Source::Own,
                    verdict: (index == 0 && board.rule == BoardRule::One).then_some(Verdict::Star),
                    fields,
                    note_id: None,
                },
            )?;
        }
    }
    Ok(())
}

/// The words the demo's texts spend, in the register: each found again in
/// the texts that use it.
fn register(conn: &Connection, corpus: &Corpus) -> Result<()> {
    for forms in corpus.terms {
        let Some((word, rest)) = forms.split_first() else {
            continue;
        };
        actions::register::create(
            conn,
            crate::register::NewTerm {
                word: (*word).to_owned(),
                forms: rest.iter().map(|form| (*form).to_owned()).collect(),
                kind: None,
                strictness: None,
                sung: Vec::new(),
                topic: None,
                note: None,
                scope: crate::register::TermScope::default(),
                max_per_month: None,
                cooldown_days: None,
            },
        )?;
    }
    Ok(())
}

/// The collection the pieces gather in, of the craft's first kind of
/// collection: the pieces that have a text, room for two more, due in six
/// weeks.
fn gather(
    conn: &Connection,
    config: &ProfileConfig,
    corpus: &Corpus,
    made: &[(&Piece, String)],
) -> Result<()> {
    let Some(kind) = config.collection_kinds.first() else {
        return Ok(());
    };
    let gathered: Vec<String> = made
        .iter()
        .filter(|(piece, _)| !piece.versions.is_empty())
        .map(|(_, id)| id.clone())
        .collect();
    let collection = actions::collection::create(
        conn,
        crate::collection::NewCollection {
            kind: kind.key.clone(),
            title: corpus.collection.0.to_owned(),
            description: Some(corpus.collection.1.to_owned()),
            meta: None,
            target_size: i64::try_from(gathered.len() + 2).ok(),
            due_on: Some(days_from_today(42)),
        },
    )?;
    actions::collection::add(conn, &collection.id, &gathered)?;
    Ok(())
}

/// The file that marks an application folder as a demo stand: one kilna
/// made with `--demo-all`, and may wipe and make again.
pub const STAND_MARKER: &str = "demo-stand";

/// A demo stand (v0.130, FR-16): an application folder holding one space of
/// every shipped craft, each filled with its demo - made from nothing, or
/// wiped and made again, its log and any copy kept beside it with it
/// (v0.203): a stand made again starts as a stand made the first time.
/// Refused for a folder that holds spaces and was not made a stand: nothing
/// a person wrote is ever wiped by a flag.
pub fn stand(app_dir: &std::path::Path) -> Result<Vec<(String, DemoReport)>> {
    let marker = app_dir.join(STAND_MARKER);
    let spaces = app_dir.join(crate::space::SPACES_DIR);
    let database = app_dir.join(crate::db::APP_DATABASE_FILE);
    let holds = spaces.is_dir()
        && std::fs::read_dir(&spaces)
            .map(|mut entries| entries.next().is_some())
            .unwrap_or(false);
    if holds && !marker.is_file() {
        return Err(Error::refused("demo.notAStand").param("path", app_dir.display().to_string()));
    }
    let kept = [
        spaces,
        app_dir.join(crate::log::DIRECTORY),
        app_dir.join(crate::exchange::backup::KEPT_DIR),
    ];
    for dir in kept.iter().filter(|dir| dir.is_dir()) {
        std::fs::remove_dir_all(dir).map_err(|cause| {
            Error::refused("file.notWritten")
                .param("path", dir.display().to_string())
                .param("cause", cause.to_string())
        })?;
    }
    for file in ["", "-wal", "-shm"] {
        let path = std::path::PathBuf::from(format!("{}{file}", database.display()));
        if path.is_file() {
            std::fs::remove_file(&path).map_err(|cause| {
                Error::refused("file.notWritten")
                    .param("path", path.display().to_string())
                    .param("cause", cause.to_string())
            })?;
        }
    }
    std::fs::create_dir_all(app_dir).map_err(|cause| {
        Error::refused("file.notWritten")
            .param("path", app_dir.display().to_string())
            .param("cause", cause.to_string())
    })?;
    std::fs::write(
        &marker,
        "Made by kilna --demo-all: wiped and made again by it.\n",
    )
    .map_err(|cause| {
        Error::refused("file.notWritten")
            .param("path", marker.display().to_string())
            .param("cause", cause.to_string())
    })?;

    let app = crate::db::open_app(&database)?;
    let mut made = Vec::new();
    for profile in crate::profile::builtin()? {
        if profile.key == crate::profile::BLANK_KIND {
            continue;
        }
        let space = crate::space::create(
            &app,
            app_dir,
            &crate::space::NewSpace {
                name: format!("Demo - {}", profile.name),
                kind: profile.key.clone(),
                colour: None,
                mark: None,
                type_id: None,
            },
            None,
        )?;
        let folder = crate::space::registry::folder(&app, app_dir, &space.id)?;
        let (conn, _) = crate::state::open_space(&folder, crate::state::Role::Companion)?;
        made.push((space.name.clone(), seed(&conn)?));
    }
    Ok(made)
}

/// Seed the demo into one space of an application folder while it holds no
/// works yet: the one named, or the only one there is. With several, a guess
/// is refused as every migration refuses it (v0.180).
pub fn seed_space(app_dir: &std::path::Path, name: Option<&str>) -> Result<(String, DemoReport)> {
    use crate::space::registry;
    let app = crate::db::open_app(&app_dir.join(crate::db::APP_DATABASE_FILE))?;
    let found = crate::exchange::target_space(&app, app_dir, name, true)?;
    let folder = registry::folder(&app, app_dir, &found.id)?;
    let (conn, held_by) = crate::state::open_space(&folder, crate::state::Role::Companion)?;
    if held_by.is_some() {
        return Err(Error::refused("space.unreachable").param("path", found.path.clone()));
    }
    Ok((found.name, seed(&conn)?))
}

/// The kind a craft writes in: the first one with a role to write into.
fn first_writing_kind(config: &ProfileConfig) -> Option<String> {
    config
        .work_kinds
        .iter()
        .find(|kind| !config.vocabulary(&kind.key).version_roles.is_empty() && kind.lab.is_none())
        .or_else(|| config.work_kinds.first())
        .map(|kind| kind.key.clone())
}

/// A judgement of the finished piece: every axis a little above the middle
/// of its scale, said to be the demo's.
fn score(conn: &Connection, config: &ProfileConfig, kind: &str, work_id: &str) -> Result<()> {
    let axes: Map<String, Value> = config
        .vocabulary(kind)
        .axes
        .iter()
        .map(|axis| {
            let value = (axis.scale * 0.7).round();
            (axis.key.clone(), json!(value))
        })
        .collect();
    if axes.is_empty() {
        return Ok(());
    }
    actions::score::create(
        conn,
        work_id,
        NewScore {
            axes,
            version_id: None,
            note: Some("A demo score: every axis a little above the middle.".into()),
            rater: None,
        },
    )?;
    Ok(())
}

/// A day `days` from today, as the calendar writes it.
fn days_from_today(days: i64) -> String {
    let day = time::OffsetDateTime::now_utc().date() + time::Duration::days(days);
    day.to_string()
}

#[cfg(test)]
mod tests;
