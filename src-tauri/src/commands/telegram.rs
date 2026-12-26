//! The Telegram bot in the window's process: its threads, what it asks of
//! kilna, and what the settings ask of it (ADR 0303). What it says and to whom
//! is the bot's own business ([`kilna_bot`]); what goes to the phone is
//! [`crate::telegram`]'s.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Condvar, Mutex, OnceLock, PoisonError};
use std::time::Duration;

use kilna_bot::api::{Api, Fault};
use kilna_bot::bot::Bot;
use kilna_bot::desk::{Arrival, Card, Desk, Question, Turn};
use kilna_bot::door::Door;
use kilna_bot::health::Standing;
use kilna_bot::http::Http;
use kilna_bot::run::Running;
use kilna_bot::store::Store;
use kilna_bot::token::Token;
use kilna_bot::words::{Language, Word};
use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager, State};

use self::reply::{Asked, Outside, World};
use crate::actions::proposal::Outcome;
use crate::background::{self, News, Told};
use crate::error::{Error, Result};
use crate::notices::{self, Notice, Source};
use crate::state::AppState;
use crate::telegram::arrival::{Kept, Place};
use crate::telegram::feed::{self, About, Look};
use crate::telegram::words::Says;
use crate::telegram::{self, TelegramSources, arrival, ask, proposal};
use crate::{space, tray};

mod reply;

/// The event that says the bot is not how it was.
pub const EVENT: &str = "app:telegram";

/// How often the bell is looked into for the phone when nothing changes in
/// it: what somebody at the window had time to see comes due.
const LOOK_EVERY: Duration = Duration::from_secs(60);

/// How long after the start the phone is first told of anything: the page
/// says by then which language it speaks.
const LOOK_AFTER: Duration = Duration::from_secs(20);

/// How long something new is left to whoever is at the window, in seconds.
const AT_THE_WINDOW: i64 = 5 * 60;

/// How many lines of a space an answer to a question holds: more of them is a
/// list, and a list is read at the desk.
const LISTED: usize = 20;

/// How long a stop waits for what the bot is doing at that moment.
const STOP_WITHIN: Duration = Duration::from_secs(2);

/// The bot, and what outlives one of its tokens.
#[derive(Default)]
pub struct Telegram {
    door: Arc<Door>,
    store: OnceLock<Arc<Store>>,
    running: Mutex<Option<Arc<Running>>>,
    /// Whether the bell changed since the phone was last told of it.
    rung: Mutex<bool>,
    ring: Condvar,
    /// The drafts of answers the phone waits for.
    asked: Asked,
}

impl Telegram {
    fn running(&self) -> Option<Arc<Running>> {
        self.running
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Put a bot to work in the place of the one before it, or none.
    fn change(&self, to: Option<Running>) -> bool {
        let before = std::mem::replace(
            &mut *self.running.lock().unwrap_or_else(PoisonError::into_inner),
            to.map(Arc::new),
        );
        before.is_none_or(|before| before.stop(STOP_WITHIN))
    }

    fn store(&self, state: &AppState) -> Result<Arc<Store>> {
        if let Some(store) = self.store.get() {
            return Ok(Arc::clone(store));
        }
        let opened = Store::open(&state.app_dir().join(kilna_bot::store::FILE))?;
        Ok(Arc::clone(self.store.get_or_init(|| Arc::new(opened))))
    }

    /// Wait until the bell changes, though not for longer than `long`.
    fn wait(&self, long: Duration) {
        let rung = self.rung.lock().unwrap_or_else(PoisonError::into_inner);
        let (mut rung, _) = self
            .ring
            .wait_timeout_while(rung, long, |rung| !*rung)
            .unwrap_or_else(PoisonError::into_inner);
        *rung = false;
    }
}

/// What the bot asks of kilna.
struct KilnaDesk(AppHandle);

impl Desk for KilnaDesk {
    fn language(&self) -> Language {
        Language::of(&self.0.state::<tray::Words>().language())
    }

    fn is_quiet(&self) -> bool {
        is_quiet(self.0.state::<AppState>().inner(), kilna_bot::now())
    }

    fn clock(&self, at: i64) -> String {
        crate::time::clock(&self.0.state::<AppState>().app(), at)
    }

    fn stands(&self, about: &Value) -> bool {
        stands(self.0.state::<AppState>().inner(), about)
    }

    fn press(&self, message: i64, card: &Card, key: &str) -> kilna_bot::Result<Turn> {
        let done = at_hand(&self.0, |hand| press(hand, message, card, key))
            .map_err(|cause| kilna_bot::Error::Desk(cause.kind().to_owned()))?;
        if let Some(kept) = done.kept {
            super::assistant::kept_touched(&self.0, &[kept]);
        }
        super::assets::tell_if_moved(&self.0, done.moved);
        Ok(done.turn)
    }

    /// Only a publication is ever under way: it takes a plugin and a network,
    /// and the bot is not kept from hearing meanwhile.
    fn begin(&self, message: i64, card: &Card) {
        let (app, card) = (self.0.clone(), card.clone());
        std::thread::spawn(move || {
            let reads = at_hand(&app, |hand| reply::publish(hand, &card));
            // Asked for only now: the token may have been replaced meanwhile,
            // and the messages are the same.
            let Some(running) = app.state::<Telegram>().running() else {
                return;
            };
            if let Err(cause) = reads.tell(running.bot(), message) {
                crate::log::warn("telegram", &format!("a publication was not told: {cause}"));
            }
        });
    }

    fn cut_off(&self, card: &Card) -> Card {
        let locale = self.0.state::<tray::Words>().language();
        reply::cut_off(self.0.state::<AppState>().inner(), card, &Says::of(&locale))
    }

    fn ask(&self, question: Question) -> kilna_bot::Result<Card> {
        let locale = self.0.state::<tray::Words>().language();
        ask(
            self.0.state::<AppState>().inner(),
            question,
            &Says::of(&locale),
        )
        .map_err(|cause| kilna_bot::Error::Desk(cause.kind().to_owned()))
    }

    fn take_in(&self, arrival: &Arrival) -> kilna_bot::Result<Option<Card>> {
        at_hand(&self.0, |hand| take_in(hand.state, arrival, &hand.says))
            .map_err(|cause| kilna_bot::Error::Desk(cause.kind().to_owned()))
    }

    fn changed(&self) {
        let _ = self.0.emit(EVENT, ());
    }

    fn log(&self, line: &str) {
        crate::log::info("telegram", line);
    }
}

/// Whether these are the hours of Settings -> General nothing is said in.
fn is_quiet(state: &AppState, now: i64) -> bool {
    background::settings(state.app_dir())
        .quiet
        .is_some_and(|quiet| quiet.hold(&crate::time::clock(&state.app(), now)))
}

/// Whether what a message is about still stands. What cannot be asked now - a
/// space on a disk that is not there - is taken to stand: told for nothing is
/// better than not told.
fn stands(state: &AppState, about: &Value) -> bool {
    let answer = match About::read(about) {
        None => Ok(true),
        Some(About::Notice { id, .. }) => super::notices::every(state)
            .and_then(|found| notices::counted(&state.app(), found))
            .map(|found| {
                found
                    .iter()
                    .any(|notice| notice.id == id && !is_read(notice))
            }),
        Some(About::Comment { space, id }) => {
            super::desk::to_read(state, &space).and_then(|conn| feed::comment_waits(&conn, &id))
        }
        // One that was answered from the phone is not told a second time, nor
        // is it asked about.
        Some(About::Proposal(asked)) if asked.answered.is_none() => {
            super::desk::to_read(state, &asked.space)
                .and_then(|conn| proposal::stands(&conn, &asked.message))
        }
        Some(About::Proposal(_)) => Ok(false),
        // An answer to what was sent or pressed: it is about nothing that
        // passes.
        Some(About::Arrival(_) | About::Reply(_)) => Ok(true),
        Some(About::Proposals { space }) => super::notices::every(state).map(|found| {
            found
                .iter()
                .any(|notice| feed::is_proposal(notice) && notice.space_id == space)
        }),
    };
    answer.unwrap_or(true)
}

/// Whether a line is a warning somebody read in the history: it stays in the
/// bell, and is no news to anyone.
fn is_read(notice: &Notice) -> bool {
    notice
        .entry
        .as_ref()
        .is_some_and(|entry| entry.read_at.is_some())
}

/// What a press did.
#[derive(Default)]
struct Done {
    turn: Turn,
    /// What was accepted in the open space: a text written there is scored by
    /// itself, as it is after the window's own button.
    kept: Option<Outcome>,
    /// Whether files the window shows are elsewhere now.
    moved: bool,
}

impl From<Turn> for Done {
    fn from(turn: Turn) -> Self {
        Self {
            turn,
            ..Self::default()
        }
    }
}

/// What a press has in hand: kilna, the world outside it, and the words.
struct Hand<'a> {
    state: &'a AppState,
    outside: &'a dyn Outside,
    asked: &'a Asked,
    says: Says<'a>,
}

/// Do something the phone asked for, and have the window read again what it
/// shows when that wrote to the space it is in.
fn at_hand<T>(app: &AppHandle, act: impl FnOnce(&Hand<'_>) -> T) -> T {
    let state = app.state::<AppState>();
    let locale = app.state::<tray::Words>().language();
    let hand = Hand {
        state: state.inner(),
        outside: &World(app),
        asked: &app.state::<Telegram>().asked,
        says: Says::of(&locale),
    };
    let (done, is_written) = watched(state.inner(), || act(&hand));
    if is_written {
        super::notices::written(app);
    }
    done
}

/// Whether the open space was written while something was done.
fn watched<T>(state: &AppState, act: impl FnOnce() -> T) -> (T, bool) {
    let writes = || (state.space_id(), state.conn().total_changes());
    let before = writes();
    let done = act();
    (done, writes() != before)
}

/// Answer a button under a message about something of kilna's.
fn press(hand: &Hand<'_>, message: i64, card: &Card, key: &str) -> Result<Done> {
    let says = &hand.says;
    let done = match About::read(&card.about) {
        Some(About::Comment { space, id }) if key == telegram::reply::ANSWER => {
            reply::ask(hand, card, &space, &id).map(Into::into)
        }
        Some(About::Proposal(asked)) => match reply::choose(hand, message, card, &asked, key) {
            Ok(Some(turn)) => Ok(turn.into()),
            Ok(None) => answer(hand, card, key, asked),
            Err(cause) => Err(cause),
        },
        Some(About::Reply(answer)) => reply::confirm(hand, message, card, answer, key),
        Some(About::Arrival(kept)) => sort(hand.state, card, kept, key, says).map(Into::into),
        _ => Ok(Turn::told(says.bot.say(Word::PastButton)).into()),
    };
    match done {
        // A disk that was busy is asked again. Whatever else is wrong will be
        // wrong the next time too: that is the answer.
        Err(cause @ (Error::Database(_) | Error::Io(_) | Error::Busy(_))) => Err(cause),
        Err(cause) => Ok(Turn::told(says.reason(&crate::holders::named(cause))).into()),
        done => done,
    }
}

/// Answer a proposal of a space.
fn answer(hand: &Hand<'_>, card: &Card, key: &str, asked: proposal::Asked) -> Result<Done> {
    let state = hand.state;
    let is_open = state.space_id() == asked.space;
    let answer = {
        let conn = super::desk::to_write(state, &asked.space)?;
        proposal::press(&conn, card, &asked, key, &hand.says)?
    };
    let about = About::Proposal(proposal::Asked {
        answered: answer.answered,
        ..asked
    });
    let card = answer.card.about(about.value());
    Ok(Done {
        turn: Turn::reads(card),
        kept: answer.kept.filter(|_| is_open),
        moved: answer.moved && is_open,
    })
}

/// Do with what was sent what its button says: make a work of it, move it to
/// another space, or take back the last of it.
fn sort(state: &AppState, card: &Card, kept: Kept, key: &str, says: &Says<'_>) -> Result<Turn> {
    let name = |space: &str| -> Result<String> {
        Ok(space::registry::get(&state.app(), state.app_dir(), space, None)?.name)
    };
    let here = name(&kept.space)?;
    let others = others(state, &kept.space)?;
    let as_it_is = |kept: &Kept, space: &str| {
        let conn = super::desk::to_read(state, &kept.space)?;
        arrival::card(&conn, kept, space, !others.is_empty(), says).map(Turn::reads)
    };
    match (key, kept.work.clone(), kept.from.clone()) {
        (arrival::MAKE, None, _) => {
            let conn = super::desk::to_write(state, &kept.space)?;
            arrival::make_work(&conn, kept, &here, says).map(Turn::reads)
        }
        (arrival::MOVE, None, None) => Ok(Turn::reads(arrival::where_to(
            card,
            &others,
            false,
            Word::MoveWhere,
            says,
        ))),
        (arrival::LEAVE, None, None) => as_it_is(&kept, &here),
        (proposal::UNDO, Some(operation), _) => {
            crate::actions::trash::undo_change(
                &*super::desk::to_write(state, &kept.space)?,
                &operation,
            )?;
            as_it_is(&Kept { work: None, ..kept }, &here)
        }
        (proposal::UNDO, None, Some(from)) => {
            carry(state, &kept.note, &kept.space, &from)?;
            let there = name(&from)?;
            let kept = Kept {
                space: from,
                from: None,
                ..kept
            };
            as_it_is(&kept, &there)
        }
        (proposal::UNDO, None, None) => {
            let conn = super::desk::to_write(state, &kept.space)?;
            arrival::undo(&conn, &kept.note, says, &here).map(Turn::reads)
        }
        (key, None, None) => {
            let to = key.strip_prefix(arrival::TO);
            // Out of the list since it was offered, it takes nothing in.
            let Some(to) = to.and_then(|to| others.iter().find(|other| other.id == to)) else {
                return Ok(Turn::told(says.bot.say(Word::PastButton)));
            };
            carry(state, &kept.note, &kept.space, &to.id)?;
            let kept = Kept {
                from: Some(kept.space),
                space: to.id.clone(),
                ..kept
            };
            as_it_is(&kept, &to.name)
        }
        _ => Ok(Turn::told(says.bot.say(Word::PastButton))),
    }
}

/// Take a note from one space to another. It is set down there before it goes
/// to the trash here: cut off in between it is in both, and nowhere never.
fn carry(state: &AppState, note: &str, from: &str, to: &str) -> Result<()> {
    let lifted = crate::actions::note::lift(&*super::desk::to_read(state, from)?, note)?;
    {
        let conn = super::desk::to_write(state, to)?;
        let media = crate::state::media_dir_of(&conn)?;
        crate::actions::note::set_down(&conn, &media, &lifted)?;
    }
    let conn = super::desk::to_write(state, from)?;
    crate::actions::trash::discard(&conn, crate::trash::Entity::Note, note)?;
    Ok(())
}

/// The spaces something in `space` could go to, the ones opened last first.
fn others(state: &AppState, space: &str) -> Result<Vec<Place>> {
    let spaces = space::registry::list(&state.app(), state.app_dir(), None)?;
    Ok(spaces
        .into_iter()
        .filter(|one| one.id != space && one.trashed_at.is_none() && one.reachable)
        .map(|one| Place {
            id: one.id,
            name: one.name,
        })
        .collect())
}

/// Answer a question over every space of this machine, the open one first.
fn ask(state: &AppState, question: Question, says: &Says<'_>) -> Result<Card> {
    let names = space_names(state)?;
    let today = crate::time::today(&state.app());
    let open = state.space_id();
    let mut found = vec![(open, ask::lines(&state.conn(), question, &today, says)?)];
    for space in background::others(state) {
        // One that cannot be read now keeps its works to itself, as it does its
        // notices.
        let lines = space::peek(&space).map(|conn| ask::lines(&conn, question, &today, says));
        match lines {
            Some(Ok(lines)) => found.push((space.id, lines)),
            Some(Err(cause)) => crate::log::warn(
                "telegram",
                &format!("a space was not read for the phone: {cause}"),
            ),
            None => {}
        }
    }
    let (title, none) = match question {
        Question::Week => (Word::Week, Word::WeekEmpty),
        Question::InWork => (Word::InWork, Word::InWorkEmpty),
    };
    let mut said = Vec::new();
    for (space, mut lines) in found {
        if lines.is_empty() {
            continue;
        }
        let more = lines.len().saturating_sub(LISTED);
        if more > 0 {
            lines.truncate(LISTED);
            lines.push(says.bot.count(Word::AndMore, more, &[]));
        }
        if let Some(name) = names.get(&space) {
            lines.insert(0, format!("{name}:"));
        }
        said.push(lines.join("\n"));
    }
    if said.is_empty() {
        return Ok(Card::text(says.bot.say(none)));
    }
    Ok(Card::titled(says.bot.say(title), said.join("\n\n")))
}

/// The space chosen for what is sent, while it is there.
fn chosen(state: &AppState) -> Result<Option<space::Space>> {
    let Some(chosen) = telegram::space(state.app_dir()) else {
        return Ok(None);
    };
    match space::registry::get(&state.app(), state.app_dir(), &chosen, None) {
        Ok(found) => Ok(Some(found).filter(|found| found.trashed_at.is_none())),
        Err(Error::NotFound { .. }) => Ok(None),
        Err(cause) => Err(cause),
    }
}

/// The space that what is sent goes to: the one chosen, else the one that is
/// open.
fn home(state: &AppState) -> Result<space::Space> {
    if let Some(chosen) = chosen(state)? {
        return Ok(chosen);
    }
    let open = state.space_id();
    space::registry::get(&state.app(), state.app_dir(), &open, None)
}

/// The space the note of an album was moved to while its other pictures were
/// still on their way.
fn joined(state: &AppState, arrival: &Arrival, others: &[Place]) -> Result<Option<Place>> {
    if arrival.album.is_none() {
        return Ok(None);
    }
    let note = arrival::note_id(arrival);
    for place in others {
        // One that cannot be read now holds nothing that was put there a
        // moment ago.
        let is_there = super::desk::to_read(state, &place.id)
            .and_then(|conn| crate::note::get(&conn, &note))
            .is_ok_and(|note| note.is_some());
        if is_there {
            return Ok(Some(place.clone()));
        }
    }
    Ok(None)
}

/// Keep what was sent from the phone in the notes.
fn take_in(state: &AppState, arrival: &Arrival, says: &Says<'_>) -> Result<Option<Card>> {
    let kept = home(state).and_then(|space| {
        let others = others(state, &space.id)?;
        let into = joined(state, arrival, &others)?.unwrap_or(Place {
            id: space.id,
            name: space.name,
        });
        let conn = super::desk::to_write(state, &into.id)?;
        let media = crate::state::media_dir_of(&conn)?;
        arrival::take_in(&conn, &media, arrival, says, &into, &others)
    });
    match kept {
        Err(cause @ (Error::Database(_) | Error::Io(_) | Error::Busy(_))) => Err(cause),
        // Refused, it will be refused again. The person still has what they
        // sent, and is told that kilna does not.
        Err(cause) => {
            let why = says.reason(&cause);
            let told = says.bot.say_with(Word::NotKept, &[("why", &why)]);
            Ok(Some(Card::text(told)))
        }
        kept => kept,
    }
}

/// Bring the bot up, when this machine has a token, and tell the phone from
/// here on what comes to the bell. Called once, at setup.
pub fn start(app: &AppHandle) {
    let state = app.state::<AppState>();
    if let Some(token) = telegram::token(state.app_dir())
        && let Err(cause) = begin(app, token)
    {
        crate::log::error("telegram", &format!("the bot did not start: {cause}"));
    }
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(LOOK_AFTER);
        loop {
            let telegram = app.state::<Telegram>();
            if let Some(running) = telegram.running() {
                let state = app.state::<AppState>();
                let locale = app.state::<tray::Words>().language();
                let away = super::notices::is_away(&app);
                let hand = Hand {
                    state: state.inner(),
                    outside: &World(&app),
                    asked: &telegram.asked,
                    says: Says::of(&locale),
                };
                if let Err(cause) = tell(&hand, running.bot(), away) {
                    crate::log::warn("telegram", &format!("the bell was not told: {cause}"));
                }
            }
            telegram.wait(LOOK_EVERY);
        }
    });
}

/// Stop the bot, as kilna ends.
pub(crate) fn stop(app: &AppHandle) {
    if !app.state::<Telegram>().change(None) {
        crate::log::warn("telegram", "the bot was stopped in the middle of something");
    }
}

/// The bell changed: the phone may have something to be told.
pub(super) fn look(app: &AppHandle) {
    let telegram = app.state::<Telegram>();
    *telegram.rung.lock().unwrap_or_else(PoisonError::into_inner) = true;
    telegram.ring.notify_all();
}

/// The Bot API, or in a build for trying things out a made-up one in its
/// place: no real bot is needed to see this work.
fn api(token: Token) -> Http {
    #[cfg(debug_assertions)]
    if let Ok(home) = std::env::var("KILNA_TELEGRAM_API") {
        return Http::at(&home, token);
    }
    Http::new(token)
}

fn begin(app: &AppHandle, token: Token) -> Result<()> {
    let telegram = app.state::<Telegram>();
    let store = telegram.store(app.state::<AppState>().inner())?;
    // The one before is stopped first: the two would write one file.
    telegram.change(None);
    if store.is_of(token.bot())? {
        crate::log::info(
            "telegram",
            "another bot: what the one before knew is forgotten",
        );
    }
    let bot = Bot::new(
        store,
        Arc::clone(&telegram.door),
        Arc::new(api(token)),
        Arc::new(KilnaDesk(app.clone())),
    );
    telegram.change(Some(Running::start(bot)?));
    let _ = app.emit(EVENT, ());
    Ok(())
}

/// The names of the spaces, when there is more than one to tell apart.
fn space_names(state: &AppState) -> Result<HashMap<String, String>> {
    let spaces = space::registry::list(&state.app(), state.app_dir(), None)?;
    if spaces.len() < 2 {
        return Ok(HashMap::new());
    }
    Ok(spaces
        .into_iter()
        .map(|space| (space.id, space.name))
        .collect())
}

/// Tell the phone what came to the bell since it was last told.
fn tell(hand: &Hand<'_>, bot: &Bot, away: bool) -> Result<()> {
    let (state, says) = (hand.state, &hand.says);
    let Some(bound) = bot.binding()? else {
        return Ok(());
    };
    // Read by the clock before the bell is: what comes in between is not
    // taken for something that lay there.
    let settled = crate::time::moment(kilna_bot::now() - AT_THE_WINDOW);
    let since = crate::time::moment(bound.bound_at);
    let sources = telegram::sources(state.app_dir()).notices;
    let look = Look {
        since: &since,
        sources: &sources,
        settled: (!away).then_some(settled.as_str()),
        drafts: false,
    };
    let names = space_names(state)?;
    let found = super::notices::every(state)?;
    let found = notices::counted(&state.app(), found)?;
    reply::tell_asked(hand, bot, &found)?;
    let mut proposed: BTreeMap<&str, Vec<&Notice>> = BTreeMap::new();
    for notice in found.iter().filter(|notice| feed::is_proposal(notice)) {
        proposed.entry(&notice.space_id).or_default().push(notice);
    }
    let is_told = |thing: &str, at: &str| Ok(bot.is_told((thing, at))?);
    let tell_all = |told: Vec<feed::Told>| -> Result<()> {
        for one in told {
            let things: Vec<(&str, &str)> = one
                .things
                .iter()
                .map(|(thing, at)| (thing.as_str(), at.as_str()))
                .collect();
            bot.tell_new(&things, &one.card)?;
        }
        Ok(())
    };
    for (space, found) in proposed {
        let name = names.get(space).map(String::as_str);
        let mut told = {
            let conn = super::desk::to_read(state, space)?;
            feed::proposals(&look, &conn, &found, says, name, is_told)?
        };
        for one in &mut told {
            // Where an answer can go out is asked of a plugin, with the space
            // let go.
            if let Some(card) = reply::draft_told(hand, &one.card)? {
                one.card = card;
            }
        }
        tell_all(told)?;
    }
    for notice in &found {
        let space = names.get(&notice.space_id).map(String::as_str);
        let told = if notice.source == Source::Comments {
            if !sources.contains(&Source::Comments) || notice.fresh == 0 {
                continue;
            }
            let seen = notices::seen_at(&state.app(), &notice.id)?;
            let is_open = state.space_id() == notice.space_id;
            let conn = super::desk::to_read(state, &notice.space_id)?;
            let look = Look {
                drafts: is_open && crate::assistant::task::reply_action(&conn)?.is_some(),
                ..look
            };
            feed::comments(&look, &conn, notice, seen.as_deref(), says, space, is_told)?
        } else {
            feed::notice(&look, notice, says, space)
                .into_iter()
                .collect()
        };
        tell_all(told)?;
    }
    Ok(())
}

/// Tell the phone of releases that went out by themselves: the bell has no
/// line for them, for there is nothing to do about one.
pub(super) fn went_out(app: &AppHandle, told: &[Told]) {
    let Some(running) = app.state::<Telegram>().running() else {
        return;
    };
    let state = app.state::<AppState>();
    if !telegram::sources(state.app_dir()).went_out {
        return;
    }
    let locale = app.state::<tray::Words>().language();
    if let Err(cause) = tell_went_out(state.inner(), running.bot(), &Says::of(&locale), told) {
        crate::log::warn("telegram", &format!("a release was not told: {cause}"));
    }
}

fn tell_went_out(state: &AppState, bot: &Bot, says: &Says<'_>, told: &[Told]) -> Result<()> {
    let names = space_names(state)?;
    for one in told {
        let News::WentOut { works } = &one.news else {
            continue;
        };
        let space = names.get(&one.space_id).map(String::as_str);
        for work in works {
            let thing = format!("{}:wentOut:{}", one.space_id, work.work_id);
            bot.tell(Some(&thing), &says.went_out_card(work, space))?;
        }
    }
    Ok(())
}

/// How the bot fares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum TelegramStanding {
    /// No token was given: there is no bot.
    Off,
    /// Telegram has not answered yet.
    Starting,
    Working,
    /// Telegram does not take the token: another is needed.
    TokenRefused,
    /// Another program reads the messages of this bot.
    TakenElsewhere,
    /// The person stopped the bot in Telegram.
    Stopped,
    /// No network, or Telegram is down.
    Unreachable,
}

impl From<Standing> for TelegramStanding {
    fn from(standing: Standing) -> Self {
        match standing {
            Standing::Starting => Self::Starting,
            Standing::Working => Self::Working,
            Standing::TokenRefused => Self::TokenRefused,
            Standing::TakenElsewhere => Self::TakenElsewhere,
            Standing::Stopped => Self::Stopped,
            Standing::Unreachable => Self::Unreachable,
        }
    }
}

/// The account the bot answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct TelegramAccount {
    pub name: String,
    pub bound_at: String,
}

/// The code to send to the bot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct TelegramCode {
    pub digits: String,
    pub until: String,
}

/// Everything the settings show of the bot. The token is not in it: it goes in
/// and never comes out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct TelegramState {
    pub standing: TelegramStanding,
    /// The bot's name in Telegram, without the `@`, once it is known.
    pub username: Option<String>,
    pub account: Option<TelegramAccount>,
    pub code: Option<TelegramCode>,
    /// The notices that should have been sent by now and were not: held by
    /// the quiet hours, or kept back by the network.
    pub waiting: usize,
    pub sources: TelegramSources,
    /// The space chosen for what is sent from the phone, by its id; none
    /// while it goes to whichever is open.
    pub space_id: Option<String>,
}

fn state_of(telegram: &Telegram, state: &AppState) -> Result<TelegramState> {
    let running = telegram.running();
    let bot = running.as_deref().map(Running::bot);
    let sources = telegram::sources(state.app_dir());
    let space_id = chosen(state)?.map(|space| space.id);
    let Some(bot) = bot else {
        return Ok(TelegramState {
            standing: TelegramStanding::Off,
            username: None,
            account: None,
            code: None,
            waiting: 0,
            sources,
            space_id,
        });
    };
    Ok(TelegramState {
        standing: bot.standing().into(),
        username: bot.username()?,
        account: bot.binding()?.map(|bound| TelegramAccount {
            name: bound.name,
            bound_at: crate::time::moment(bound.bound_at),
        }),
        code: telegram.door.shown(kilna_bot::now()).map(code),
        waiting: bot.waiting()?,
        sources,
        space_id,
    })
}

fn code(shown: kilna_bot::door::Shown) -> TelegramCode {
    TelegramCode {
        digits: shown.digits,
        until: crate::time::moment(shown.until),
    }
}

fn at_work(telegram: &Telegram) -> Result<Arc<Running>> {
    telegram
        .running()
        .ok_or_else(|| Error::refused("telegram.noToken"))
}

/// The bot, as it stands.
#[tauri::command(async)]
pub fn telegram_state(
    telegram: State<'_, Telegram>,
    state: State<'_, AppState>,
) -> Result<TelegramState> {
    state_of(telegram.inner(), state.inner())
}

/// Give the bot its token, or take it away with none. Asked of Telegram before
/// it is kept; without a network it is kept all the same, and tried until
/// there is one.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub fn set_telegram_token(
    app: AppHandle,
    telegram: State<'_, Telegram>,
    state: State<'_, AppState>,
    token: Option<String>,
) -> Result<TelegramState> {
    match token {
        Some(token) => {
            let token = Token::parse(&token).ok_or_else(|| Error::refused("telegram.notAToken"))?;
            if matches!(api(token.clone()).me(), Err(Fault::Unauthorised)) {
                return Err(Error::refused("telegram.tokenRefused"));
            }
            telegram::set_token(state.app_dir(), Some(&token))?;
            begin(&app, token)?;
        }
        None => {
            telegram.door.shut();
            telegram.change(None);
            telegram::set_token(state.app_dir(), None)?;
            let _ = app.emit(EVENT, ());
        }
    }
    state_of(telegram.inner(), state.inner())
}

/// Make a code to bind an account by, in the place of the one before it.
#[tauri::command(async)]
pub fn new_telegram_code(telegram: State<'_, Telegram>) -> Result<TelegramCode> {
    at_work(telegram.inner())?;
    Ok(code(telegram.door.open(kilna_bot::now())?))
}

/// Answer nobody from here on.
#[tauri::command(async)]
pub fn unbind_telegram(telegram: State<'_, Telegram>) -> Result<()> {
    Ok(at_work(telegram.inner())?.bot().unbind()?)
}

/// Send the bound account a message, to see that it comes.
#[tauri::command(async)]
pub fn try_telegram(telegram: State<'_, Telegram>) -> Result<()> {
    if at_work(telegram.inner())?.bot().try_out()? {
        Ok(())
    } else {
        Err(Error::refused("telegram.notBound"))
    }
}

/// Send what waits now, quiet hours or not.
#[tauri::command(async)]
pub fn send_telegram_waiting(telegram: State<'_, Telegram>) -> Result<()> {
    Ok(at_work(telegram.inner())?.bot().send_waiting()?)
}

/// Choose what goes to the phone. What was found before it was asked for and
/// not looked at in the window is told of now.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub fn set_telegram_sources(
    app: AppHandle,
    state: State<'_, AppState>,
    wanted: TelegramSources,
) -> Result<TelegramSources> {
    telegram::set_sources(state.app_dir(), &wanted)?;
    look(&app);
    Ok(telegram::sources(state.app_dir()))
}

/// Choose the space that what is sent from the phone goes to, or none, which
/// is the one that is open.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub fn set_telegram_space(
    telegram: State<'_, Telegram>,
    state: State<'_, AppState>,
    space: Option<String>,
) -> Result<TelegramState> {
    if let Some(space) = &space {
        space::registry::get(&state.app(), state.app_dir(), space, None)?;
    }
    telegram::set_space(state.app_dir(), space.as_deref())?;
    state_of(telegram.inner(), state.inner())
}

#[cfg(test)]
mod tests;
