use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};

use kilna_bot::api::{Account, Command, Heard, KeyDoes, Me, Outgoing, Press, Update};
use rusqlite::params;
use serde_json::json;

use super::*;
use crate::actions::proposal::tests as proposals;
use crate::assistant::proposal::Proposal;
use crate::background::WentOut;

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

/// The desk over a state of its own, without a window.
struct TestDesk(Arc<AppState>, Arc<AtomicBool>);

impl Desk for TestDesk {
    fn language(&self) -> Language {
        Language::English
    }
    fn is_quiet(&self) -> bool {
        self.1.load(Ordering::SeqCst)
    }
    fn clock(&self, at: i64) -> String {
        crate::time::clock(&self.0.app(), at)
    }
    fn stands(&self, about: &Value) -> bool {
        stands(&self.0, about)
    }
    fn press(&self, card: &Card, key: &str) -> kilna_bot::Result<Turn> {
        Ok(press(&self.0, card, key, &Says::of("en")).unwrap().turn)
    }
    fn ask(&self, question: Question) -> kilna_bot::Result<Card> {
        Ok(ask(&self.0, question, &Says::of("en")).unwrap())
    }
    fn take_in(&self, arrival: &Arrival) -> kilna_bot::Result<Option<Card>> {
        Ok(take_in(&self.0, arrival, &Says::of("en")).unwrap())
    }
    fn log(&self, _: &str) {}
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
    let bot = Bot::new(
        store,
        Arc::default(),
        Arc::clone(&sent) as Arc<dyn Api>,
        Arc::new(TestDesk(Arc::clone(&state), Arc::clone(&quiet))),
    );
    Kilna {
        _dir: dir,
        state,
        quiet,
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
        tell(&self.state, &self.bot, &Says::of("en"), away).unwrap();
        self.speaks();
        self.sent.titles()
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
    tell(&kilna.state, &kilna.bot, &Says::of("en"), true).unwrap();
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
    tell(&kilna.state, &kilna.bot, &Says::of("en"), true).unwrap();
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
    tell(&kilna.state, &kilna.bot, &Says::of("en"), true).unwrap();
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
    tell(&kilna.state, &kilna.bot, &Says::of("en"), true).unwrap();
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
    let state = AppState::start(dir.path(), None).unwrap();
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
    let undone = press(&state, &card, proposal::UNDO, &Says::of("en")).unwrap();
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
