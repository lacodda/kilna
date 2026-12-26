//! A Telegram and a desk made up for the tests.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::Value;

use crate::api::{
    Account, Api, Command, Fault, Heard, KeyDoes, Me, Message, Outgoing, Press, Update,
};
use crate::bot::{Bot, Next};
use crate::desk::{Arrival, Card, Desk, Question, Turn};
use crate::door::Door;
use crate::error::{Error, Result};
use crate::store::Store;
use crate::words::Language;

/// When the tests happen, unless one says otherwise.
pub(crate) const NOW: i64 = 1_798_000_000;

/// A Telegram that keeps what it is told and forgets what it is told to.
#[derive(Default)]
pub(crate) struct FakeApi {
    waiting: Mutex<Vec<Update>>,
    /// The offsets it was asked with.
    pub offsets: Mutex<Vec<Option<i64>>>,
    pub sent: Mutex<Vec<(i64, Outgoing)>>,
    /// What messages were made to read, by their numbers.
    pub edited: Mutex<Vec<(i64, Outgoing)>>,
    /// The presses answered, with what was shown.
    pub answered: Mutex<Vec<(String, Option<String>)>>,
    numbers: AtomicI64,
    /// What the next calls that send come to; then they go through.
    faults: Mutex<VecDeque<Fault>>,
    unread: Mutex<Option<Fault>>,
    pub commands: Mutex<Vec<Command>>,
    /// What a file that is asked for comes to.
    pub file: Mutex<Option<std::result::Result<Vec<u8>, Fault>>>,
    /// Set, questions are held open until it is taken away; told of each.
    pub held: Mutex<Option<Sender<()>>>,
}

impl FakeApi {
    /// Somebody did something.
    pub fn happens(&self, id: i64, what: Option<Heard>) {
        self.waiting.lock().unwrap().push(Update { id, what });
    }

    pub fn fail(&self, faults: impl IntoIterator<Item = Fault>) {
        self.faults.lock().unwrap().extend(faults);
    }

    /// The next question comes to this.
    pub fn fail_reading(&self, fault: Fault) {
        *self.unread.lock().unwrap() = Some(fault);
    }

    fn fault(&self) -> std::result::Result<(), Fault> {
        self.faults.lock().unwrap().pop_front().map_or(Ok(()), Err)
    }

    /// The texts sent since they were last asked for, with their chats.
    pub fn said(&self) -> Vec<(i64, String)> {
        std::mem::take(&mut *self.sent.lock().unwrap())
            .into_iter()
            .map(|(chat, message)| (chat, message.title.unwrap_or(message.text)))
            .collect()
    }
}

impl Api for FakeApi {
    fn me(&self) -> std::result::Result<Me, Fault> {
        Ok(Me {
            id: 7,
            username: "made_up_bot".into(),
        })
    }

    fn updates(&self, offset: Option<i64>, _: Duration) -> std::result::Result<Vec<Update>, Fault> {
        self.offsets.lock().unwrap().push(offset);
        if let Some(fault) = self.unread.lock().unwrap().take() {
            return Err(fault);
        }
        let is_held = || self.held.lock().unwrap().is_some();
        if let Some(asked) = self.held.lock().unwrap().as_ref() {
            let _ = asked.send(());
        }
        while is_held() {
            std::thread::sleep(Duration::from_millis(5));
        }
        let mut waiting = self.waiting.lock().unwrap();
        if let Some(offset) = offset {
            waiting.retain(|one| one.id >= offset);
        }
        Ok(waiting.clone())
    }

    fn send(&self, chat: i64, message: &Outgoing) -> std::result::Result<i64, Fault> {
        self.fault()?;
        self.sent.lock().unwrap().push((chat, message.clone()));
        Ok(1000 + self.numbers.fetch_add(1, Ordering::SeqCst))
    }

    fn edit(&self, _: i64, message: i64, becomes: &Outgoing) -> std::result::Result<(), Fault> {
        self.fault()?;
        self.edited.lock().unwrap().push((message, becomes.clone()));
        Ok(())
    }

    fn answer(&self, press: &str, said: Option<&str>) -> std::result::Result<(), Fault> {
        self.answered
            .lock()
            .unwrap()
            .push((press.to_owned(), said.map(str::to_owned)));
        Ok(())
    }

    fn commands(&self, commands: &[Command]) -> std::result::Result<(), Fault> {
        *self.commands.lock().unwrap() = commands.to_vec();
        self.fault()
    }

    fn file(&self, _: &str, _: u64) -> std::result::Result<Vec<u8>, Fault> {
        let file = self.file.lock().unwrap();
        file.clone()
            .expect("a file was asked for and none is there")
    }
}

pub(crate) struct FakeDesk {
    pub now: AtomicI64,
    pub log: Mutex<Vec<String>>,
    pub quiet: AtomicBool,
    /// Asked whether something stands, it stumbles.
    pub stumbles: AtomicBool,
    /// What has been dealt with, by what it was about.
    pub past: Mutex<Vec<Value>>,
    /// The words of the desk's own that were pressed.
    pub pressed: Mutex<Vec<String>>,
    pub kept: Mutex<Vec<Arrival>>,
    /// What was set going, by the message that says so.
    pub begun: Mutex<Vec<(i64, Card)>>,
    /// It takes nothing in, now.
    pub refuses: AtomicBool,
}

impl Default for FakeDesk {
    fn default() -> Self {
        Self {
            now: AtomicI64::new(NOW),
            log: Mutex::default(),
            quiet: AtomicBool::new(false),
            stumbles: AtomicBool::new(false),
            past: Mutex::default(),
            pressed: Mutex::default(),
            kept: Mutex::default(),
            begun: Mutex::default(),
            refuses: AtomicBool::new(false),
        }
    }
}

impl FakeDesk {
    pub fn passes(&self, seconds: i64) {
        self.now.fetch_add(seconds, Ordering::SeqCst);
    }
}

impl Desk for FakeDesk {
    fn language(&self) -> Language {
        Language::English
    }

    fn now(&self) -> i64 {
        self.now.load(Ordering::SeqCst)
    }

    fn is_quiet(&self) -> bool {
        self.quiet.load(Ordering::SeqCst)
    }

    /// By a clock that began with the tests.
    fn clock(&self, at: i64) -> String {
        let minutes = (at - NOW) / 60;
        format!("{:02}:{:02}", 9 + minutes / 60, minutes % 60)
    }

    fn stands(&self, about: &Value) -> bool {
        assert!(
            !self.stumbles.load(Ordering::SeqCst),
            "made up for the test"
        );
        !self.past.lock().unwrap().contains(about)
    }

    /// Knows a word of each sort: one that changes the message, one that says
    /// something, one that cannot be done now, one that asks in a message of
    /// its own, and one that sets something going.
    fn press(&self, _: i64, card: &Card, key: &str) -> Result<Turn> {
        self.pressed.lock().unwrap().push(key.to_owned());
        match key {
            "accept" => Ok(Turn::reads(
                card.clone()
                    .done()
                    .noted("Accepted.")
                    .button("Undo", "undo"),
            )),
            "busy" => Err(Error::Desk("the space is held".into())),
            "sure" => Ok(Turn::also(Card::text("Sure?").button("Go", "go"))),
            "go" => Ok(Turn::reads(card.clone().noted("Going...").going())),
            _ => Ok(Turn::told("Not today")),
        }
    }

    fn begin(&self, message: i64, card: &Card) {
        self.begun.lock().unwrap().push((message, card.clone()));
    }

    fn cut_off(&self, card: &Card) -> Card {
        card.clone().done().noted("Cut off.").button("Go", "go")
    }

    fn take_in(&self, arrival: &Arrival) -> Result<Option<Card>> {
        if self.refuses.load(Ordering::SeqCst) {
            return Err(Error::Desk("the disk is full".into()));
        }
        self.kept.lock().unwrap().push(arrival.clone());
        let is_quiet = arrival.text.as_deref() == Some("quietly");
        Ok((!is_quiet).then(|| Card::text("Kept.").button("Undo", "undo")))
    }

    fn ask(&self, question: Question) -> Result<Card> {
        Ok(Card::text(format!("Asked: {question:?}")))
    }

    fn log(&self, line: &str) {
        self.log.lock().unwrap().push(line.to_owned());
    }
}

/// A bot with everything around it in reach.
pub(crate) struct Stand {
    pub api: Arc<FakeApi>,
    pub desk: Arc<FakeDesk>,
    pub store: Arc<Store>,
    pub door: Arc<Door>,
    pub bot: Bot,
    next: AtomicI64,
}

pub(crate) const OWNER: i64 = 41;

impl Stand {
    pub fn new() -> Self {
        let store = Arc::new(Store::in_memory().unwrap());
        store.is_of(7).unwrap();
        Self::over(store)
    }

    /// The same file, after a restart.
    pub fn over(store: Arc<Store>) -> Self {
        let api = Arc::new(FakeApi::default());
        let desk = Arc::new(FakeDesk::default());
        let door = Arc::new(Door::default());
        let bot = Bot::new(
            Arc::clone(&store),
            Arc::clone(&door),
            Arc::clone(&api) as Arc<dyn Api>,
            Arc::clone(&desk) as Arc<dyn Desk>,
        );
        Self {
            api,
            desk,
            store,
            door,
            bot,
            next: AtomicI64::new(100),
        }
    }

    /// One that is bound already.
    pub fn bound() -> Self {
        let stand = Self::new();
        stand.store.bind(&account(OWNER), OWNER, NOW).unwrap();
        stand
    }

    fn number(&self) -> i64 {
        self.next.fetch_add(1, Ordering::SeqCst)
    }

    /// An account writes to the bot, and the bot hears it.
    pub fn writes(&self, who: i64, text: &str) {
        self.sends(message(who, text));
    }

    pub fn sends(&self, message: Message) {
        self.api
            .happens(self.number(), Some(Heard::Message(message)));
        self.bot.read(Duration::ZERO).unwrap();
        self.speaks();
    }

    /// Say everything that can be said now: what came of the last.
    pub fn speaks(&self) -> Next {
        loop {
            match self.bot.say_next().unwrap() {
                Next::Go => {}
                next => return next,
            }
        }
    }

    /// An account presses a button that says `data`: what is shown to it.
    pub fn presses(&self, who: i64, data: &str) -> Option<Option<String>> {
        self.api.happens(
            self.number(),
            Some(Heard::Press(Press {
                id: "press".into(),
                from: account(who),
                chat: who,
                private: true,
                message: 1,
                data: data.to_owned(),
            })),
        );
        self.bot.read(Duration::ZERO).unwrap();
        self.api
            .answered
            .lock()
            .unwrap()
            .pop()
            .map(|(_, said)| said)
    }
}

pub(crate) fn account(id: i64) -> Account {
    Account {
        id,
        name: format!("@made_up_{id}"),
    }
}

pub(crate) fn message(who: i64, text: &str) -> Message {
    Message {
        id: 1,
        chat: who,
        private: true,
        from: account(who),
        at: NOW,
        text: Some(text.to_owned()),
        file: None,
        album: None,
    }
}

/// What a button of a message says when it is pressed.
pub(crate) fn data(message: &Outgoing, label: &str) -> String {
    let key = message
        .buttons
        .iter()
        .flatten()
        .find(|key| key.label == label)
        .unwrap_or_else(|| panic!("no {label} under {message:?}"));
    match &key.does {
        KeyDoes::Press(data) => data.clone(),
        KeyDoes::Open(url) => panic!("{label} opens {url}"),
    }
}
