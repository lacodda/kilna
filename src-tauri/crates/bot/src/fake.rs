//! A Telegram and a desk made up for the tests.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::api::{Account, Api, Command, Fault, Heard, Me, Message, Outgoing, Update};
use crate::bot::Bot;
use crate::desk::Desk;
use crate::door::Door;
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
    /// What the next calls that send come to; then they go through.
    faults: Mutex<VecDeque<Fault>>,
}

impl FakeApi {
    /// Somebody did something.
    pub fn happens(&self, id: i64, what: Option<Heard>) {
        self.waiting.lock().unwrap().push(Update { id, what });
    }

    pub fn fail(&self, faults: impl IntoIterator<Item = Fault>) {
        self.faults.lock().unwrap().extend(faults);
    }

    fn fault(&self) -> Result<(), Fault> {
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
    fn me(&self) -> Result<Me, Fault> {
        Ok(Me {
            id: 7,
            username: "made_up_bot".into(),
        })
    }

    fn updates(&self, offset: Option<i64>, _: Duration) -> Result<Vec<Update>, Fault> {
        self.offsets.lock().unwrap().push(offset);
        let mut waiting = self.waiting.lock().unwrap();
        if let Some(offset) = offset {
            waiting.retain(|one| one.id >= offset);
        }
        Ok(waiting.clone())
    }

    fn send(&self, chat: i64, message: &Outgoing) -> Result<i64, Fault> {
        self.fault()?;
        let mut sent = self.sent.lock().unwrap();
        sent.push((chat, message.clone()));
        Ok(i64::try_from(sent.len()).unwrap())
    }

    fn edit(&self, _: i64, _: i64, _: &Outgoing) -> Result<(), Fault> {
        self.fault()
    }

    fn answer(&self, _: &str, _: Option<&str>) -> Result<(), Fault> {
        Ok(())
    }

    fn commands(&self, _: &[Command]) -> Result<(), Fault> {
        Ok(())
    }

    fn file(&self, _: &str, _: u64) -> Result<Vec<u8>, Fault> {
        Err(Fault::TooLarge)
    }
}

pub(crate) struct FakeDesk {
    pub now: AtomicI64,
    pub log: Mutex<Vec<String>>,
}

impl Default for FakeDesk {
    fn default() -> Self {
        Self {
            now: AtomicI64::new(NOW),
            log: Mutex::default(),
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
