use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};

use kilna_bot::api::{Account, Command, Heard, KeyDoes, Me, Outgoing, Press, Update};
use rusqlite::params;
use serde_json::json;

use super::*;
use crate::actions::proposal::tests as proposals;
use crate::assistant::proposal::{Proposal, ReplyVariant};
use crate::background::WentOut;
use crate::comment::{self, Comment, CommentPatch};

/// A Telegram that takes what it is sent, and gives back the presses made on
/// it.
#[derive(Default)]
struct Sent {
    messages: Mutex<Vec<Outgoing>>,
    edited: Mutex<Vec<Outgoing>>,
    heard: Mutex<Vec<Update>>,
    told: Mutex<Vec<String>>,
    pressed: AtomicI64,
}

impl Sent {
    fn titles(&self) -> Vec<String> {
        std::mem::take(&mut *self.messages.lock().unwrap())
            .into_iter()
            .map(|message| message.title.unwrap_or(message.text))
            .collect()
    }
}

impl Api for Sent {
    fn me(&self) -> std::result::Result<Me, Fault> {
        Err(Fault::Unauthorised)
    }
    fn updates(&self, _: Option<i64>, _: Duration) -> std::result::Result<Vec<Update>, Fault> {
        Ok(std::mem::take(&mut *self.heard.lock().unwrap()))
    }
    fn send(&self, _: i64, message: &Outgoing) -> std::result::Result<i64, Fault> {
        self.messages.lock().unwrap().push(message.clone());
        Ok(1)
    }
    fn edit(&self, _: i64, _: i64, message: &Outgoing) -> std::result::Result<(), Fault> {
        self.edited.lock().unwrap().push(message.clone());
        Ok(())
    }
    fn answer(&self, _: &str, said: Option<&str>) -> std::result::Result<(), Fault> {
        self.told.lock().unwrap().extend(said.map(str::to_owned));
        Ok(())
    }
    fn commands(&self, _: &[Command]) -> std::result::Result<(), Fault> {
        Ok(())
    }
    fn file(&self, _: &str, _: u64) -> std::result::Result<Vec<u8>, Fault> {
        Err(Fault::TooLarge)
    }
}

/// A platform that takes answers, and an assistant that drafts when it is told
/// to in the test.
struct FakeWorld {
    state: Arc<AppState>,
    /// The platform's name, none while its plugin is off.
    service: Mutex<Option<&'static str>>,
    asked: Mutex<Vec<String>>,
    is_drafting: AtomicBool,
    posted: Mutex<Vec<(String, String)>>,
    fails: Mutex<Option<Error>>,
}

impl Outside for FakeWorld {
    fn service(&self, _: &str, _: &str) -> Result<String> {
        let service = *self.service.lock().unwrap();
        service
            .map(str::to_owned)
            .ok_or_else(|| Error::refused("plugin.turnedOff"))
    }
    fn draft(&self, comment: &str) -> Result<()> {
        self.asked.lock().unwrap().push(comment.to_owned());
        if self.is_drafting.swap(true, Ordering::SeqCst) {
            return Err(Error::AlreadyRunning);
        }
        Ok(())
    }
    fn is_drafting(&self, _: &str) -> bool {
        self.is_drafting.load(Ordering::SeqCst)
    }
    fn post(&self, space: &str, id: &str) -> Result<Comment> {
        if let Some(cause) = self.fails.lock().unwrap().take() {
            return Err(cause);
        }
        let conn = super::super::desk::to_write(&self.state, space)?;
        let reply = comment::get(&conn, id)?.unwrap().reply.unwrap();
        self.posted.lock().unwrap().push((id.to_owned(), reply));
        let patch = CommentPatch {
            state: Some(comment::POSTED.to_owned()),
            ..CommentPatch::default()
        };
        crate::actions::comment::update(&conn, id, patch)
    }
}

/// The desk over a state of its own, without a window.
struct TestDesk {
    state: Arc<AppState>,
    quiet: Arc<AtomicBool>,
    world: Arc<FakeWorld>,
    asked: Arc<Asked>,
    begun: Arc<Mutex<Vec<(i64, Card)>>>,
}

impl Desk for TestDesk {
    fn language(&self) -> Language {
        Language::English
    }
    fn is_quiet(&self) -> bool {
        self.quiet.load(Ordering::SeqCst)
    }
    fn clock(&self, at: i64) -> String {
        crate::time::clock(&self.state.app(), at)
    }
    fn stands(&self, about: &Value) -> bool {
        stands(&self.state, about)
    }
    fn press(&self, message: i64, card: &Card, key: &str) -> kilna_bot::Result<Turn> {
        let hand = Hand {
            state: &self.state,
            outside: &*self.world,
            asked: &self.asked,
            says: Says::of("en"),
        };
        Ok(press(&hand, message, card, key).unwrap().turn)
    }
    /// Begun, and left for the test to go on with.
    fn begin(&self, message: i64, card: &Card) {
        self.begun.lock().unwrap().push((message, card.clone()));
    }
    fn cut_off(&self, card: &Card) -> Card {
        reply::cut_off(&self.state, card, &Says::of("en"))
    }
    fn ask(&self, question: Question) -> kilna_bot::Result<Card> {
        Ok(ask(&self.state, question, &Says::of("en")).unwrap())
    }
    fn take_in(&self, arrival: &Arrival) -> kilna_bot::Result<Option<Card>> {
        Ok(take_in(&self.state, arrival, &Says::of("en")).unwrap())
    }
    fn log(&self, _: &str) {}
}

/// A world with no platform in it.
fn nowhere(state: &Arc<AppState>) -> FakeWorld {
    FakeWorld {
        state: Arc::clone(state),
        service: Mutex::new(None),
        asked: Mutex::default(),
        is_drafting: AtomicBool::new(false),
        posted: Mutex::default(),
        fails: Mutex::default(),
    }
}

const OWNER: i64 = 41;

fn owner() -> Account {
    Account {
        id: OWNER,
        name: "@made_up".into(),
    }
}

struct Kilna {
    _dir: tempfile::TempDir,
    state: Arc<AppState>,
    quiet: Arc<AtomicBool>,
    world: Arc<FakeWorld>,
    asked: Arc<Asked>,
    begun: Arc<Mutex<Vec<(i64, Card)>>>,
    sent: Arc<Sent>,
    bot: Bot,
}

/// kilna with a phone bound a day ago.
fn kilna() -> Kilna {
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join(crate::db::DATABASE_FILE);
    crate::db::write_migrated(&database).unwrap();
    let state = Arc::new(AppState::open(&database).unwrap());
    let store = Arc::new(Store::in_memory().unwrap());
    store.is_of(7).unwrap();
    store
        .bind(&owner(), OWNER, kilna_bot::now() - 24 * 60 * 60)
        .unwrap();
    let sent = Arc::new(Sent::default());
    let quiet = Arc::new(AtomicBool::new(false));
    let world = Arc::new(FakeWorld {
        state: Arc::clone(&state),
        service: Mutex::new(Some("YouTube")),
        asked: Mutex::default(),
        is_drafting: AtomicBool::new(false),
        posted: Mutex::default(),
        fails: Mutex::default(),
    });
    let (asked, begun) = (Arc::<Asked>::default(), Arc::default());
    let bot = Bot::new(
        store,
        Arc::default(),
        Arc::clone(&sent) as Arc<dyn Api>,
        Arc::new(TestDesk {
            state: Arc::clone(&state),
            quiet: Arc::clone(&quiet),
            world: Arc::clone(&world),
            asked: Arc::clone(&asked),
            begun: Arc::clone(&begun),
        }),
    );
    Kilna {
        _dir: dir,
        state,
        quiet,
        world,
        asked,
        begun,
        sent,
        bot,
    }
}

impl Kilna {
    fn comment(&self, id: &str, seconds_ago: i64) {
        let conn = self.state.conn();
        let profile = crate::actions::active_profile_id(&conn).unwrap();
        let at = crate::time::moment(kilna_bot::now() - seconds_ago);
        conn.execute(
            "INSERT INTO comment (id, profile_id, channel, author, body, state, created_at,
                                  updated_at)
             VALUES (?1, ?2, 'YouTube', ?1, 'Lovely', 'open', ?3, ?3)",
            params![id, profile, at],
        )
        .unwrap();
    }

    /// One look of the feed, and what came out on the phone.
    fn told(&self, away: bool) -> Vec<String> {
        tell(&self.hand(), &self.bot, away).unwrap();
        self.speaks();
        self.sent.titles()
    }

    fn hand(&self) -> Hand<'_> {
        Hand {
            state: &self.state,
            outside: &*self.world,
            asked: &self.asked,
            says: Says::of("en"),
        }
    }

    /// A comment a plugin read, by its viewer.
    fn read(&self, id: &str) {
        self.comment(id, 10);
        self.state
            .conn()
            .execute(
                "UPDATE comment SET source = 'kilna-plugin-test', remote_id = id,
                                    url = 'https://example.com/watch' WHERE id = ?1",
                [id],
            )
            .unwrap();
    }

    /// Three ways to answer a comment, as the assistant drafts them.
    fn drafted(&self, comment: &str) -> String {
        let conn = self.state.conn();
        let profile = crate::actions::active_profile_id(&conn).unwrap();
        let chat = proposals::chat_on(&conn, &profile, None);
        let way = |reply: &str| ReplyVariant {
            reply: reply.into(),
            translation: None,
        };
        let reply = Proposal::Reply {
            comment_id: comment.into(),
            variants: vec![way("One."), way("Two."), way("Three.")],
            translation: None,
            context: None,
            language: None,
        };
        proposals::propose(&conn, &chat, "One.", reply)
    }

    /// What the phone was sent since the last look.
    fn just_sent(&self) -> Outgoing {
        self.speaks();
        let mut sent = self.sent.messages.lock().unwrap();
        assert_eq!(sent.len(), 1, "{sent:?}");
        sent.remove(0)
    }

    /// Go on with what was begun: how its message reads then.
    fn goes_on(&self) -> Outgoing {
        let (message, card) = self.begun.lock().unwrap().remove(0);
        reply::publish(&self.hand(), &card)
            .tell(&self.bot, message)
            .unwrap();
        self.speaks();
        self.edited().last().unwrap().clone()
    }

    fn edited(&self) -> Vec<Outgoing> {
        self.sent.edited.lock().unwrap().clone()
    }

    fn comment_of(&self, id: &str) -> Comment {
        comment::get(&self.state.conn(), id).unwrap().unwrap()
    }

    fn speaks(&self) {
        while self.bot.say_next().unwrap() == kilna_bot::bot::Next::Go {}
    }

    /// Press a button of a message, and read the message as it stands then.
    fn presses(&self, message: &Outgoing, label: &str) -> Option<Outgoing> {
        let keys = message.buttons.concat();
        let key = keys.iter().find(|key| key.label == label);
        let Some(KeyDoes::Press(data)) = key.map(|key| key.does.clone()) else {
            panic!("no button {label} among {keys:?}");
        };
        let id = self.sent.pressed.fetch_add(1, Ordering::SeqCst);
        self.sent.heard.lock().unwrap().push(Update {
            id,
            what: Some(Heard::Press(Press {
                id: "press".into(),
                from: owner(),
                chat: OWNER,
                private: true,
                message: 1,
                data,
            })),
        });
        self.bot.read(Duration::ZERO).unwrap();
        self.speaks();
        self.sent.edited.lock().unwrap().last().cloned()
    }

    /// A proposal of a version for a work of its own, as an agent leaves it.
    fn proposal(&self, body: &str) -> String {
        let conn = self.state.conn();
        let profile = crate::actions::active_profile_id(&conn).unwrap();
        let work = crate::fixtures::song(&conn, &profile, "Night Ferry").id;
        let chat = proposals::chat_on(&conn, &profile, Some(&work));
        let version = Proposal::Version {
            role: "lyrics".into(),
            label: None,
            from: None,
        };
        proposals::propose(&conn, &chat, body, version)
    }

    fn versions(&self) -> i64 {
        self.state
            .conn()
            .query_row("SELECT count(*) FROM work_version", [], |row| row.get(0))
            .unwrap()
    }
}

#[test]
fn a_comment_reaches_the_phone_once() {
    let kilna = kilna();
    kilna.comment("Before", 2 * 24 * 60 * 60);
    assert_eq!(kilna.told(true), Vec::<String>::new(), "before the phone");
    kilna.comment("Mara", 10);
    assert_eq!(kilna.told(true), ["Mara wrote a comment"]);
    assert_eq!(kilna.told(true), Vec::<String>::new());
}

/// Whoever is at the window sees it there; what nobody looked at for a while
/// is told all the same.
#[test]
fn a_window_in_front_is_given_time() {
    let kilna = kilna();
    kilna.comment("Mara", 10);
    kilna.comment("Tomas", AT_THE_WINDOW + 60);
    assert_eq!(kilna.told(false), ["Tomas wrote a comment"]);
    assert_eq!(kilna.told(true), ["Mara wrote a comment"]);
}

#[test]
fn what_was_answered_at_the_desk_is_not_told_after_the_quiet_hours() {
    let kilna = kilna();
    kilna.quiet.store(true, Ordering::SeqCst);
    for name in ["Mara", "Tomas", "Ines"] {
        kilna.comment(name, 10);
    }
    let proposal = kilna.proposal("The light is out");
    assert_eq!(kilna.told(true), Vec::<String>::new());
    crate::assistant::apply::dismiss(&kilna.state.conn(), &proposal).unwrap();
    kilna
        .state
        .conn()
        .execute("UPDATE comment SET state = 'posted' WHERE id <> 'Ines'", [])
        .unwrap();
    kilna.quiet.store(false, Ordering::SeqCst);
    assert_eq!(kilna.told(true), ["Ines wrote a comment"]);
}

#[test]
fn a_warning_stands_until_it_is_read_at_the_desk() {
    let kilna = kilna();
    let warn = |key: &str| {
        let conn = kilna.state.conn();
        let profile = crate::actions::active_profile_id(&conn).unwrap();
        crate::journal::record(
            &conn,
            &profile,
            crate::journal::Record::new("release.notReady")
                .param("title", key)
                .param("date", "2026-12-27")
                .once(key)
                .warn(),
        );
    };
    warn("Night Ferry");
    assert_eq!(
        kilna.told(true),
        ["“Night Ferry” goes out on 27 December but is not ready."]
    );
    let line = crate::commands::notices::every(&kilna.state).unwrap()[0].clone();
    let about = About::Notice {
        space: line.space_id.clone(),
        id: line.id,
    };
    assert!(stands(&kilna.state, &about.value()));
    {
        let conn = kilna.state.conn();
        let profile = crate::actions::active_profile_id(&conn).unwrap();
        crate::journal::settle(&conn, &profile, "Night Ferry").unwrap();
    }
    assert!(!stands(&kilna.state, &about.value()));
    // What cannot be asked about is told rather than lost.
    assert!(stands(&kilna.state, &Value::Null));
    assert!(stands(
        &kilna.state,
        &json!({ "is": "comment", "space": "gone", "id": "c" })
    ));
}

#[test]
fn a_release_that_went_out_is_told_with_its_page() {
    let kilna = kilna();
    let told = Told::new(
        &kilna.state.space_id(),
        "",
        News::WentOut {
            works: vec![WentOut {
                work_id: "w1".into(),
                title: "Night Ferry".into(),
                url: Some("https://example.com/w1".into()),
                picture: None,
            }],
        },
    );
    tell_went_out(&kilna.state, &kilna.bot, &Says::of("en"), &[told]).unwrap();
    kilna.bot.say_next().unwrap();
    let sent = kilna.sent.messages.lock().unwrap();
    assert_eq!(sent[0].title.as_deref(), Some("“Night Ferry” went out"));
    assert_eq!(sent[0].buttons.concat().len(), 1);
}

#[test]
fn a_kilna_with_no_token_says_the_bot_is_off() {
    let kilna = kilna();
    let telegram = Telegram::default();
    let shown = state_of(&telegram, &kilna.state).unwrap();
    assert_eq!(shown.standing, TelegramStanding::Off);
    assert!(shown.sources.notices.contains(&Source::Comments));
    assert!(at_work(&telegram).is_err());
    assert_ne!(shown.sources.notices, BTreeSet::new());
}

/// The hours are those of the settings, on the person's own clock.
#[test]
fn the_quiet_hours_are_the_ones_of_the_settings() {
    let kilna = kilna();
    let now = kilna_bot::now();
    assert!(!is_quiet(&kilna.state, now));
    let clock = |at| crate::time::clock(&kilna.state.app(), at);
    let settings = crate::background::BackgroundSettings {
        quiet: Some(crate::audience::QuietHours {
            from: clock(now - 3600),
            to: clock(now + 3600),
        }),
        ..Default::default()
    };
    crate::background::set_settings(kilna.state.app_dir(), &settings).unwrap();
    assert!(is_quiet(&kilna.state, now));
    assert!(!is_quiet(&kilna.state, now + 2 * 3600));
}

#[test]
fn a_proposal_is_accepted_and_taken_back_from_the_phone() {
    let kilna = kilna();
    kilna.proposal("The light is out");
    let before = kilna.versions();
    tell(&kilna.hand(), &kilna.bot, true).unwrap();
    kilna.speaks();
    let asked = kilna.sent.messages.lock().unwrap()[0].clone();
    assert!(asked.text.starts_with("Night Ferry"), "{}", asked.text);

    let kept = kilna.presses(&asked, "Accept").unwrap();
    assert_eq!(kilna.versions(), before + 1);
    assert!(kept.text.ends_with("Accepted."), "{}", kept.text);

    let back = kilna.presses(&kept, "Undo").unwrap();
    assert_eq!(kilna.versions(), before);
    assert!(back.text.ends_with("Taken back."), "{}", back.text);
    assert!(back.buttons.concat().is_empty());
}

#[test]
fn a_proposal_turned_down_can_be_taken_up_again() {
    let kilna = kilna();
    let message = kilna.proposal("The light is out");
    let waits = || proposal::waits(&kilna.state.conn(), &message).unwrap();
    tell(&kilna.hand(), &kilna.bot, true).unwrap();
    kilna.speaks();
    let asked = kilna.sent.messages.lock().unwrap()[0].clone();

    let down = kilna.presses(&asked, "Reject").unwrap();
    assert!(!waits());
    let again = kilna.presses(&down, "Undo").unwrap();
    assert!(waits());
    assert_eq!(again, asked, "asked as it was");
    kilna.presses(&again, "Accept").unwrap();
    assert!(!waits());
}

/// The message on the phone is as old as the look at it.
#[test]
fn a_proposal_answered_in_the_window_is_not_answered_again() {
    let kilna = kilna();
    let message = kilna.proposal("The light is out");
    tell(&kilna.hand(), &kilna.bot, true).unwrap();
    kilna.speaks();
    let asked = kilna.sent.messages.lock().unwrap()[0].clone();
    crate::assistant::apply::dismiss(&kilna.state.conn(), &message).unwrap();
    let before = kilna.versions();
    let told = kilna.presses(&asked, "Accept").unwrap();
    assert_eq!(kilna.versions(), before);
    assert!(
        told.text.ends_with("answered in kilna already."),
        "{}",
        told.text
    );
    assert!(told.buttons.concat().is_empty());
}

/// An undo that something else stands on is refused in words, and the message
/// keeps its button.
#[test]
fn an_acceptance_something_stands_on_is_not_taken_back() {
    let kilna = kilna();
    kilna.proposal("The light is out");
    tell(&kilna.hand(), &kilna.bot, true).unwrap();
    kilna.speaks();
    let asked = kilna.sent.messages.lock().unwrap()[0].clone();
    let kept = kilna.presses(&asked, "Accept").unwrap();
    {
        let conn = kilna.state.conn();
        let version: String = conn
            .query_row(
                "SELECT id FROM work_version ORDER BY created_at DESC, rowid DESC LIMIT 1",
                [],
                |row| row.get(0),
            )
            .unwrap();
        crate::actions::version::edit(&conn, &version, "The light is on").unwrap();
    }
    let edits = kilna.sent.edited.lock().unwrap().len();
    kilna.presses(&kept, "Undo");
    assert_eq!(kilna.sent.edited.lock().unwrap().len(), edits);
    assert_eq!(kilna.sent.told.lock().unwrap().len(), 1);
}

#[test]
fn an_evening_of_proposals_is_told_as_a_number() {
    let kilna = kilna();
    for one in 0..11 {
        kilna.proposal(&format!("Line {one}"));
    }
    assert_eq!(kilna.told(true), ["11 proposals wait"]);
    assert_eq!(kilna.told(true), Vec::<String>::new());
    // The next one is asked about by itself: the others were told of.
    kilna.proposal("One more line");
    let more = kilna.told(true);
    assert_eq!(more.len(), 1);
    assert!(!more[0].contains("proposals wait"), "{more:?}");
}

/// What is sent goes where the person said, and where they are while they did
/// not say; the answer names the space either way.
#[test]
fn what_is_sent_goes_to_the_space_chosen() {
    let dir = tempfile::tempdir().unwrap();
    let state = Arc::new(AppState::start(dir.path(), None).unwrap());
    let new = |name: &str| space::NewSpace {
        name: name.into(),
        kind: "novel".into(),
        colour: None,
        mark: None,
        type_id: None,
    };
    let second = space::create(&state.app(), dir.path(), &new("Second"), None)
        .unwrap()
        .id;
    let send = |key: &str| {
        let arrival = Arrival {
            key: key.into(),
            album: None,
            text: Some(format!("line {key}")),
            file: None,
        };
        take_in(&state, &arrival, &Says::of("en")).unwrap().unwrap()
    };
    let lines = |space: &str| -> i64 {
        super::super::desk::to_read(&state, space)
            .unwrap()
            .query_row(
                "SELECT count(*) FROM note WHERE body LIKE 'line %'",
                [],
                |row| row.get(0),
            )
            .unwrap()
    };
    send("1");
    assert_eq!((lines(&state.space_id()), lines(&second)), (1, 0));

    telegram::set_space(dir.path(), Some(&second)).unwrap();
    let card = send("2");
    assert_eq!(card.text, "Kept in the notes of “Second”.");
    assert_eq!((lines(&state.space_id()), lines(&second)), (1, 1));
    let world = nowhere(&state);
    let asked = Asked::default();
    let hand = Hand {
        state: &state,
        outside: &world,
        asked: &asked,
        says: Says::of("en"),
    };
    let undone = press(&hand, 1, &card, proposal::UNDO).unwrap();
    assert_eq!(
        undone.turn.card.unwrap().text,
        "It is in the trash of “Second”."
    );
    assert_eq!(lines(&second), 0);

    // The space chosen is gone from the list: nothing is lost with it.
    telegram::set_space(dir.path(), Some("no-such-space")).unwrap();
    send("3");
    assert_eq!(lines(&state.space_id()), 2);
    telegram::set_space(dir.path(), Some(&second)).unwrap();
    space::registry::trash(&state.app(), &second, &state.space_id()).unwrap();
    send("4");
    assert_eq!(lines(&state.space_id()), 3);
}

#[test]
fn a_question_is_answered_over_every_space() {
    let dir = tempfile::tempdir().unwrap();
    let state = AppState::start(dir.path(), None).unwrap();
    let says = Says::of("en");
    let asked = || ask(&state, Question::InWork, &says).unwrap();
    assert_eq!(asked().text, "Nothing is in work.");
    let begin = |space: &str, title: &str| {
        let conn = super::super::desk::to_write(&state, space).unwrap();
        let profile = crate::actions::active_profile_id(&conn).unwrap();
        let kind = crate::profile::config_for(&conn, &profile)
            .unwrap()
            .work_kinds[0]
            .key
            .clone();
        let work = crate::fixtures::work(&conn, &profile, &kind, title).id;
        conn.execute("UPDATE work SET stage = 25 WHERE id = ?1", [&work])
            .unwrap();
    };
    begin(&state.space_id(), "Night Ferry");
    let one = asked();
    assert_eq!(one.title.as_deref(), Some("In work"));
    assert!(one.text.starts_with("Night Ferry"), "{}", one.text);

    let new = space::NewSpace {
        name: "Second".into(),
        kind: "novel".into(),
        colour: None,
        mark: None,
        type_id: None,
    };
    let second = space::create(&state.app(), dir.path(), &new, None)
        .unwrap()
        .id;
    for one in 0..LISTED + 2 {
        begin(&second, &format!("Chapter {one}"));
    }
    let both = asked().text;
    assert!(
        both.contains("Night Ferry") && both.contains("\n\nSecond:\n"),
        "{both}"
    );
    let chapters = both.lines().filter(|line| line.starts_with("Chapter"));
    assert_eq!(chapters.count(), LISTED);
    assert!(both.ends_with("... and 2 more"), "{both}");
}

fn labels(message: &Outgoing) -> Vec<String> {
    message
        .buttons
        .concat()
        .into_iter()
        .map(|key| key.label)
        .collect()
}

/// Nothing is published on one press: the first asks in a message of its own,
/// and what goes out is what was read there.
#[test]
fn an_answer_goes_out_after_a_second_question() {
    let kilna = kilna();
    kilna.read("Mara");
    kilna.drafted("Mara");
    tell(&kilna.hand(), &kilna.bot, true).unwrap();
    kilna.speaks();
    let sent = std::mem::take(&mut *kilna.sent.messages.lock().unwrap());
    let draft = sent
        .iter()
        .find(|one| one.title.as_deref() == Some("Draft of a reply · variant 1 of 3"))
        .unwrap_or_else(|| panic!("{sent:?}"));
    assert_eq!(
        labels(draft),
        [
            "Reply on YouTube",
            "Another variant",
            "Reject",
            "In an hour"
        ]
    );
    let second = kilna.presses(draft, "Another variant").unwrap();
    assert!(second.text.ends_with("Two."), "{}", second.text);

    kilna.presses(&second, "Reply on YouTube");
    let asks = kilna.just_sent();
    assert_eq!(asks.title.as_deref(), Some("Publish the reply on YouTube?"));
    assert!(asks.text.starts_with("Two."), "{}", asks.text);
    assert_eq!(labels(&asks), ["Publish", "Cancel"]);
    assert!(kilna.begun.lock().unwrap().is_empty());
    assert_eq!(
        kilna.comment_of("Mara").reply,
        None,
        "nothing is written yet"
    );

    // The draft turns to another way, and the question stands by its own.
    kilna.presses(&second, "Another variant");
    let going = kilna.presses(&asks, "Publish").unwrap();
    assert!(going.text.ends_with("Publishing…"), "{}", going.text);
    assert!(going.buttons.is_empty());
    assert!(kilna.world.posted.lock().unwrap().is_empty());
    let done = kilna.goes_on();
    assert_eq!(
        *kilna.world.posted.lock().unwrap(),
        [("Mara".to_owned(), "Two.".to_owned())]
    );
    assert_eq!(kilna.comment_of("Mara").state, comment::POSTED);
    assert!(
        done.text.ends_with("Published on YouTube."),
        "{}",
        done.text
    );
    assert_eq!(labels(&done), ["Open page"]);
    let edited = kilna.edited();
    let draft = &edited[edited.len() - 2];
    assert!(draft.text.ends_with("Published on YouTube."));
    assert!(draft.buttons.is_empty(), "the draft is dealt with too");

    // Pressed again, from a phone that did not hear of it.
    kilna.presses(&asks, "Publish");
    assert!(kilna.begun.lock().unwrap().is_empty());
}

#[test]
fn a_question_answered_with_no_publishes_nothing() {
    let kilna = kilna();
    kilna.read("Mara");
    kilna.drafted("Mara");
    kilna.told(true);
    let comment = About::Comment {
        space: kilna.state.space_id(),
        id: "Mara".into(),
    };
    let card = Card::text("Lovely").button("Reply", telegram::reply::ANSWER);
    kilna.bot.answer(&card.about(comment.value())).unwrap();
    let told = kilna.just_sent();
    kilna.presses(&told, "Reply");
    let draft = kilna.just_sent();
    kilna.presses(&draft, "Reply on YouTube");
    let asks = kilna.just_sent();
    let left = kilna.presses(&asks, "Cancel").unwrap();
    assert!(left.text.ends_with("Not published."), "{}", left.text);
    assert!(left.buttons.is_empty());
    assert!(kilna.begun.lock().unwrap().is_empty());
    assert_eq!(kilna.comment_of("Mara").reply, None);
}

/// The platform refuses, or cannot be reached: the answer stays written, and
/// may be sent once more - by another press.
#[test]
fn what_did_not_go_out_can_be_tried_again() {
    let kilna = kilna();
    kilna.read("Mara");
    crate::actions::comment::reply(&kilna.state.conn(), "Mara", "Thank you!").unwrap();
    kilna.bot.answer(&asked_about(&kilna, "Mara")).unwrap();
    let told = kilna.just_sent();
    kilna.presses(&told, "Reply");
    let written = kilna.just_sent();
    assert_eq!(labels(&written), ["Reply on YouTube"]);
    kilna.presses(&written, "Reply on YouTube");
    let asks = kilna.just_sent();
    *kilna.world.fails.lock().unwrap() = Some(Error::refused("comment.noReply"));
    kilna.presses(&asks, "Publish");
    let failed = kilna.goes_on();
    assert!(failed.text.contains("Not published. "), "{}", failed.text);
    assert_eq!(labels(&failed), ["Publish", "Cancel"]);
    assert_eq!(kilna.comment_of("Mara").state, comment::OPEN);

    // Up, and only the mark is missing: there is nothing to press again.
    *kilna.world.fails.lock().unwrap() = Some(Error::refused("publish.postedUnmarked"));
    kilna.presses(&failed, "Publish");
    let unmarked = kilna.goes_on();
    assert!(unmarked.text.contains("The answer is posted"));
    assert!(unmarked.buttons.is_empty());
}

fn asked_about(kilna: &Kilna, comment: &str) -> Card {
    let about = About::Comment {
        space: kilna.state.space_id(),
        id: comment.into(),
    };
    Card::text("Lovely")
        .button("Reply", telegram::reply::ANSWER)
        .about(about.value())
}

/// Asked for, a draft comes at night too, and once; and when there will be
/// none, that is said.
#[test]
fn a_draft_asked_for_comes_to_the_phone() {
    let kilna = kilna();
    kilna.read("Mara");
    kilna.told(true);
    kilna.quiet.store(true, Ordering::SeqCst);
    telegram::set_sources(
        kilna.state.app_dir(),
        &TelegramSources {
            notices: BTreeSet::new(),
            went_out: false,
        },
    )
    .unwrap();
    kilna.bot.answer(&asked_about(&kilna, "Mara")).unwrap();
    let told = kilna.just_sent();
    kilna.presses(&told, "Reply");
    kilna.presses(&told, "Reply");
    let toast = "The assistant is drafting a reply. It will come here.";
    assert_eq!(*kilna.sent.told.lock().unwrap(), [toast, toast]);
    assert_eq!(kilna.told(true), Vec::<String>::new());

    let message = kilna.drafted("Mara");
    kilna.world.is_drafting.store(false, Ordering::SeqCst);
    assert_eq!(kilna.told(true), ["Draft of a reply · variant 1 of 3"]);
    assert_eq!(kilna.told(true), Vec::<String>::new());
    crate::assistant::apply::dismiss(&kilna.state.conn(), &message).unwrap();

    kilna.presses(&told, "Reply");
    kilna.world.is_drafting.store(false, Ordering::SeqCst);
    let said = kilna.told(true);
    assert!(
        said[0].starts_with("The reply was not drafted."),
        "{said:?}"
    );
    assert_eq!(kilna.told(true), Vec::<String>::new());
}

#[test]
fn a_comment_answered_at_the_desk_is_not_answered_from_the_phone() {
    let kilna = kilna();
    kilna.read("Mara");
    kilna.drafted("Mara");
    kilna.bot.answer(&asked_about(&kilna, "Mara")).unwrap();
    let told = kilna.just_sent();
    kilna.presses(&told, "Reply");
    let draft = kilna.just_sent();
    kilna.presses(&draft, "Reply on YouTube");
    let asks = kilna.just_sent();
    kilna
        .state
        .conn()
        .execute("UPDATE comment SET state = 'posted'", [])
        .unwrap();
    for (message, label) in [
        (&asks, "Publish"),
        (&draft, "Reply on YouTube"),
        (&told, "Reply"),
    ] {
        let reads = kilna.presses(message, label).unwrap();
        assert!(
            reads.text.ends_with("It was answered in kilna already."),
            "{label}: {}",
            reads.text
        );
    }
    assert!(kilna.begun.lock().unwrap().is_empty());
}

#[test]
fn a_draft_turned_down_is_taken_up_again() {
    let kilna = kilna();
    kilna.read("Mara");
    let message = kilna.drafted("Mara");
    kilna.bot.answer(&asked_about(&kilna, "Mara")).unwrap();
    let told = kilna.just_sent();
    kilna.presses(&told, "Reply");
    let draft = kilna.just_sent();
    let second = kilna.presses(&draft, "Another variant").unwrap();
    let rejected = kilna.presses(&second, "Reject").unwrap();
    assert_eq!(labels(&rejected), ["Undo"]);
    let waits = || proposal::waits(&kilna.state.conn(), &message).unwrap();
    assert!(!waits());
    let again = kilna.presses(&rejected, "Undo").unwrap();
    assert!(waits());
    assert_eq!(again.title, second.title);
    assert_eq!(labels(&again), labels(&second));

    // With the plugin off it can be kept, and the kept one is what was read.
    *kilna.world.service.lock().unwrap() = None;
    let third = kilna.presses(&again, "Another variant").unwrap();
    let kept = kilna.presses(&third, "Accept").unwrap();
    assert_eq!(labels(&kept), ["Undo"]);
    assert_eq!(kilna.comment_of("Mara").reply.as_deref(), Some("Three."));
    kilna.presses(&kept, "Undo");
    assert_eq!(kilna.comment_of("Mara").reply, None);
}

#[test]
fn a_publication_cut_off_says_what_is_known_of_it() {
    let kilna = kilna();
    kilna.read("Mara");
    crate::actions::comment::reply(&kilna.state.conn(), "Mara", "Thank you!").unwrap();
    kilna.bot.answer(&asked_about(&kilna, "Mara")).unwrap();
    let told = kilna.just_sent();
    kilna.presses(&told, "Reply");
    let written = kilna.just_sent();
    kilna.presses(&written, "Reply on YouTube");
    let asks = kilna.just_sent();
    kilna.presses(&asks, "Publish");
    let (_, card) = kilna.begun.lock().unwrap().remove(0);
    let cut = reply::cut_off(&kilna.state, &card, &Says::of("en"));
    let has = |card: &Card, label: &str| card.buttons.iter().any(|one| one.label == label);
    assert!(cut.note.as_deref().unwrap().contains("Look at the page"));
    assert!(has(&cut, "Publish") && has(&cut, "Open page"));
    kilna
        .state
        .conn()
        .execute("UPDATE comment SET state = 'posted'", [])
        .unwrap();
    let known = reply::cut_off(&kilna.state, &card, &Says::of("en"));
    assert_eq!(known.note.as_deref(), Some("Published on YouTube."));
    assert!(!has(&known, "Publish"));
}

/// The assistant works in the space that is open, and nowhere else.
#[test]
fn a_draft_is_asked_for_only_in_the_open_space() {
    let kilna = kilna();
    kilna.read("Mara");
    let hand = kilna.hand();
    let turn = reply::ask(&hand, &Card::text("Lovely"), "elsewhere", "Mara");
    assert!(turn.is_err(), "there is no such space");
    assert!(kilna.world.asked.lock().unwrap().is_empty());
}

#[test]
fn what_was_sent_is_moved_made_a_work_and_brought_back() {
    let dir = tempfile::tempdir().unwrap();
    let state = Arc::new(AppState::start(dir.path(), None).unwrap());
    let new = space::NewSpace {
        name: "Second".into(),
        kind: "novel".into(),
        colour: None,
        mark: None,
        type_id: None,
    };
    let second = space::create(&state.app(), dir.path(), &new, None)
        .unwrap()
        .id;
    let first = state.space_id();
    let world = nowhere(&state);
    let asked = Asked::default();
    let hand = Hand {
        state: &state,
        outside: &world,
        asked: &asked,
        says: Says::of("en"),
    };
    let count = |space: &str, of: &str| -> i64 {
        super::super::desk::to_read(&state, space)
            .unwrap()
            .query_row(&format!("SELECT count(*) FROM {of}"), [], |row| row.get(0))
            .unwrap()
    };
    let notes = |space: &str| count(space, "note WHERE body = 'The pier at night'");
    let presses = |card: &Card, label: &str| -> Card {
        let button = card
            .buttons
            .iter()
            .find(|one| one.label == label)
            .unwrap_or_else(|| panic!("no {label} under {card:?}"));
        let kilna_bot::desk::Does::Press(key) = &button.does else {
            panic!("{label}");
        };
        press(&hand, 1, card, key).unwrap().turn.card.unwrap()
    };
    let arrival = Arrival {
        key: "1".into(),
        album: None,
        text: Some("The pier at night".into()),
        file: None,
    };
    let card = take_in(&state, &arrival, &Says::of("en")).unwrap().unwrap();
    let asks = presses(&card, "To another space");
    assert_eq!(asks.note.as_deref(), Some("Which space is it for?"));
    let left = presses(&asks, "Leave it");
    assert_eq!((left.note, left.buttons), (None, card.buttons.clone()));

    let moved = presses(&asks, "Second");
    assert_eq!(moved.text, "Moved: it is in the notes of “Second”.");
    assert_eq!((notes(&first), notes(&second)), (0, 1));
    let works = count(&second, "work");
    let made = presses(&moved, "Make it a work");
    assert!(made.text.contains("became the work “The pier at night”"));
    assert_eq!(count(&second, "work"), works + 1);

    // Each undo takes back the last thing, and the one before is there again.
    let unmade = presses(&made, "Undo");
    assert_eq!(count(&second, "work"), works);
    assert_eq!(unmade.text, moved.text);
    let back = presses(&unmade, "Undo");
    assert_eq!(back.text, card.text);
    assert_eq!((notes(&first), notes(&second)), (1, 0));
    presses(&back, "Undo");
    assert_eq!((notes(&first), notes(&second)), (0, 0));
}

/// The pictures of an album come one by one, and the first may be moved before
/// the last is there.
#[test]
fn a_late_picture_follows_its_album() {
    let dir = tempfile::tempdir().unwrap();
    let state = Arc::new(AppState::start(dir.path(), None).unwrap());
    let new = space::NewSpace {
        name: "Second".into(),
        kind: "novel".into(),
        colour: None,
        mark: None,
        type_id: None,
    };
    let second = space::create(&state.app(), dir.path(), &new, None)
        .unwrap()
        .id;
    let picture = |key: &str| Arrival {
        key: key.into(),
        album: Some("album".into()),
        text: None,
        file: Some(kilna_bot::desk::Brought {
            name: format!("picture-{key}.jpg"),
            kind: kilna_bot::api::FileKind::Picture,
            bytes: format!("the picture {key}").into_bytes(),
        }),
    };
    let says = Says::of("en");
    let card = take_in(&state, &picture("1"), &says).unwrap().unwrap();
    let Some(About::Arrival(kept)) = About::read(&card.about) else {
        panic!("{:?}", card.about);
    };
    carry(&state, &kept.note, &kept.space, &second).unwrap();
    assert!(take_in(&state, &picture("2"), &says).unwrap().is_none());
    let conn = super::super::desk::to_read(&state, &second).unwrap();
    let body = crate::note::get(&conn, &kept.note).unwrap().unwrap().body;
    assert_eq!(crate::asset::linked_from(&body).len(), 2);
}

/// The window reads its lists again after the phone wrote, and only then.
#[test]
fn a_press_that_wrote_is_told_from_one_that_did_not() {
    let kilna = kilna();
    kilna.read("Mara");
    let message = kilna.drafted("Mara");
    let about = About::Proposal(proposal::Asked {
        space: kilna.state.space_id(),
        message,
        answered: None,
        variant: 0,
    });
    let card = Card::text("One.").about(about.value());
    let hand = kilna.hand();
    let wrote = |key: &str| {
        let (done, wrote) = watched(&kilna.state, || press(&hand, 1, &card, key));
        done.unwrap();
        wrote
    };
    assert!(!wrote(telegram::reply::NEXT));
    assert!(!wrote(telegram::reply::ASK));
    assert!(wrote(proposal::REJECT));
}
