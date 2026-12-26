//! `telegram.db`: what the bot has to know after a restart.
//!
//! A file of its own (ADR 0301), numbered by a list of its own: the databases
//! of kilna are the stable line's to number, and a machine without kilna's has
//! this one all the same.

use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};

use crate::api::{Account, Message};
use crate::error::{Error, Result};
use crate::outbox;

/// The name of the file, beside whatever keeps the bot.
pub const FILE: &str = "telegram.db";

/// Every step the file has gone through. Appended to, never changed.
const STEPS: [&str; 3] = [
    include_str!("../migrations/0001_first.sql"),
    include_str!("../migrations/0002_message.sql"),
    include_str!("../migrations/0003_told.sql"),
];

/// How long Telegram keeps what a bot has not heard, in seconds.
pub const KEPT_FOR: i64 = 24 * 60 * 60;

/// How often one thing heard is begun before it is given up: something that
/// ends the program each time must not hold up everything after it.
const TRIES: i64 = 5;

/// The account the bot is bound to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binding {
    pub account: i64,
    pub chat: i64,
    /// What Telegram calls it: `@name`, or the name it gave itself.
    pub name: String,
    /// In seconds since 1970.
    pub bound_at: i64,
}

impl Binding {
    /// Whether this account sent a message, in its own chat with the bot.
    pub fn is(&self, message: &Message) -> bool {
        message.private && self.account == message.from.id && self.chat == message.chat
    }
}

/// Whether something heard is to be acted on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Begun {
    /// For the first time.
    Now,
    /// It was begun before and never finished: whatever is done may have been
    /// done already.
    Again,
    /// It was acted on.
    Done,
    /// It was begun too often, and is let go.
    GivenUp,
}

pub struct Store(Mutex<Connection>);

impl Store {
    /// Open the file, making it where there is none.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        Self::ready(Connection::open(path)?)
    }

    pub fn in_memory() -> Result<Self> {
        Self::ready(Connection::open_in_memory()?)
    }

    fn ready(mut conn: Connection) -> Result<Self> {
        conn.busy_timeout(Duration::from_secs(5))?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", true)?;
        let supported = i64::try_from(STEPS.len()).unwrap_or(i64::MAX);
        let found: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if found > supported {
            return Err(Error::Newer { found, supported });
        }
        for (number, step) in (1..).zip(STEPS) {
            if number <= found {
                continue;
            }
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            tx.execute_batch(step)?;
            tx.pragma_update(None, "user_version", number)?;
            tx.commit()?;
        }
        Ok(Self(Mutex::new(conn)))
    }

    pub(crate) fn conn(&self) -> MutexGuard<'_, Connection> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Take the file for this bot's. What was kept of another is forgotten:
    /// whether anything was.
    pub fn is_of(&self, bot: i64) -> Result<bool> {
        let mut conn = self.conn();
        let kept: Option<i64> = conn
            .query_row("SELECT id FROM bot", [], |row| row.get(0))
            .optional()?;
        if kept == Some(bot) {
            return Ok(false);
        }
        let tx = conn.transaction()?;
        for table in ["message", "told", "heard", "binding", "bot"] {
            tx.execute(&format!("DELETE FROM {table}"), [])?;
        }
        tx.execute("INSERT INTO bot (one, id) VALUES (1, ?1)", [bot])?;
        tx.commit()?;
        Ok(kept.is_some())
    }

    /// Which bot the file is of.
    pub fn bot(&self) -> Result<i64> {
        Ok(self
            .conn()
            .query_row("SELECT id FROM bot", [], |row| row.get(0))?)
    }

    /// The name the bot goes by, as Telegram said it last.
    pub fn username(&self) -> Result<Option<String>> {
        Ok(self
            .conn()
            .query_row("SELECT username FROM bot", [], |row| row.get(0))
            .optional()?
            .flatten())
    }

    pub fn set_username(&self, username: &str) -> Result<()> {
        self.conn()
            .execute("UPDATE bot SET username = ?1", [username])?;
        Ok(())
    }

    pub fn binding(&self) -> Result<Option<Binding>> {
        binding(&self.conn())
    }

    /// Bind the bot to an account and its chat, in the place of whoever it was
    /// bound to: who that was. What was to be said to another is not said.
    pub fn bind(&self, who: &Account, chat: i64, at: i64) -> Result<Option<Binding>> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let before = binding(&tx)?;
        tx.execute(
            "INSERT OR REPLACE INTO binding (one, account, chat, name, bound_at)
             VALUES (1, ?1, ?2, ?3, ?4)",
            params![who.id, chat, who.name, at],
        )?;
        if let Some(before) = before.as_ref().filter(|before| before.chat != chat) {
            outbox::clear(&tx, before.chat)?;
        }
        tx.commit()?;
        Ok(before)
    }

    /// Answer nobody from here on: who was answered.
    pub fn unbind(&self) -> Result<Option<Binding>> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let before = binding(&tx)?;
        tx.execute("DELETE FROM binding", [])?;
        if let Some(before) = &before {
            outbox::clear(&tx, before.chat)?;
        }
        tx.commit()?;
        Ok(before)
    }

    /// The number to ask for updates from; none asks for whatever there is.
    ///
    /// An offset is a promise that everything before it was heard, and Telegram
    /// forgets it. After a week of silence the numbers begin anew, anywhere -
    /// and an old offset would then have a message forgotten that nobody ever
    /// heard. So one older than what Telegram keeps is not given: there is
    /// nothing left for it to confirm.
    pub fn offset(&self, now: i64) -> Result<Option<i64>> {
        Ok(self
            .conn()
            .query_row(
                "SELECT next_update FROM bot WHERE abs(?1 - heard_at) < ?2",
                params![now, KEPT_FOR],
                |row| row.get(0),
            )
            .optional()?
            .flatten())
    }

    /// Say that an update is about to be acted on, and learn whether it should
    /// be.
    pub fn begin(&self, update: i64, now: i64) -> Result<Begun> {
        let conn = self.conn();
        let (tries, done): (i64, bool) = conn.query_row(
            "INSERT INTO heard (id, at, tries) VALUES (?1, ?2, 1)
             ON CONFLICT (id) DO UPDATE SET tries = tries + 1
             RETURNING tries, done",
            params![update, now],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        Ok(match (done, tries) {
            (true, _) => Begun::Done,
            (false, 1) => Begun::Now,
            (false, tries) if tries > TRIES => Begun::GivenUp,
            (false, _) => Begun::Again,
        })
    }

    /// Say that an update was acted on, and that the next is wanted. Both at
    /// once: what is confirmed to Telegram is what was done.
    pub fn finish(&self, update: i64, now: i64) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        tx.execute("UPDATE heard SET done = 1 WHERE id = ?1", [update])?;
        tx.execute(
            "UPDATE bot SET next_update = ?1, heard_at = ?2",
            params![update + 1, now],
        )?;
        // Telegram gives nothing twice that is older than a day.
        tx.execute("DELETE FROM heard WHERE at < ?1", [now - 3 * KEPT_FOR])?;
        tx.commit()?;
        Ok(())
    }
}

fn binding(conn: &Connection) -> Result<Option<Binding>> {
    Ok(conn
        .query_row(
            "SELECT account, chat, name, bound_at FROM binding",
            [],
            |row| {
                Ok(Binding {
                    account: row.get(0)?,
                    chat: row.get(1)?,
                    name: row.get(2)?,
                    bound_at: row.get(3)?,
                })
            },
        )
        .optional()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: i64 = 24 * 60 * 60;
    const NOW: i64 = 1_798_000_000;

    fn store() -> Store {
        let store = Store::in_memory().unwrap();
        store.is_of(7).unwrap();
        store
    }

    fn sasha() -> Account {
        Account {
            id: 41,
            name: "@sasha_example".into(),
        }
    }

    #[test]
    fn what_is_kept_is_there_after_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("deeper").join(FILE);
        {
            let store = Store::open(&path).unwrap();
            store.is_of(7).unwrap();
            store.set_username("made_up_bot").unwrap();
            store.bind(&sasha(), 41, NOW).unwrap();
            store.begin(10, NOW).unwrap();
            store.finish(10, NOW).unwrap();
        }
        let store = Store::open(&path).unwrap();
        assert!(
            !store.is_of(7).unwrap(),
            "a token renewed is of the same bot"
        );
        assert_eq!(store.username().unwrap().as_deref(), Some("made_up_bot"));
        assert_eq!(store.binding().unwrap().unwrap().name, "@sasha_example");
        assert_eq!(store.offset(NOW).unwrap(), Some(11));
        assert_eq!(store.begin(10, NOW).unwrap(), Begun::Done);
    }

    #[test]
    fn a_file_of_a_newer_kilna_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE);
        drop(Store::open(&path).unwrap());
        let conn = Connection::open(&path).unwrap();
        conn.pragma_update(None, "user_version", 999).unwrap();
        drop(conn);
        assert!(matches!(
            Store::open(&path),
            Err(Error::Newer { found: 999, .. })
        ));
    }

    #[test]
    fn another_bot_starts_the_file_anew() {
        let store = store();
        store.bind(&sasha(), 41, NOW).unwrap();
        store.finish(10, NOW).unwrap();
        assert!(store.is_of(8).unwrap());
        assert_eq!(store.binding().unwrap(), None);
        assert_eq!(store.offset(NOW).unwrap(), None);
        assert_eq!(store.begin(10, NOW).unwrap(), Begun::Now);
    }

    #[test]
    fn one_account_is_bound_at_a_time() {
        let store = store();
        assert_eq!(store.bind(&sasha(), 41, NOW).unwrap(), None);
        let other = Account {
            id: 42,
            name: "Robin".into(),
        };
        let before = store.bind(&other, 42, NOW + 1).unwrap().unwrap();
        assert_eq!(before.account, 41);
        assert_eq!(store.binding().unwrap().unwrap().account, 42);
        assert_eq!(store.unbind().unwrap().unwrap().account, 42);
        assert_eq!(store.binding().unwrap(), None);
        assert_eq!(store.unbind().unwrap(), None);
    }

    /// The case the table is for: acted on, and kilna died before Telegram
    /// heard of it.
    #[test]
    fn what_was_acted_on_is_not_acted_on_again() {
        let store = store();
        assert_eq!(store.begin(5, NOW).unwrap(), Begun::Now);
        assert_eq!(store.begin(5, NOW).unwrap(), Begun::Again, "died within");
        store.finish(5, NOW).unwrap();
        assert_eq!(store.begin(5, NOW).unwrap(), Begun::Done);
    }

    #[test]
    fn what_ends_the_program_each_time_is_let_go() {
        let store = store();
        let begun: Vec<Begun> = (0..7).map(|_| store.begin(5, NOW).unwrap()).collect();
        assert_eq!(begun[0], Begun::Now);
        assert_eq!(begun[4], Begun::Again);
        assert_eq!(begun[5], Begun::GivenUp);
    }

    /// Telegram begins its numbers anew after a quiet week. An offset kept
    /// from before would have it forget a message nobody heard.
    #[test]
    fn an_old_offset_is_not_given() {
        let store = store();
        assert_eq!(store.offset(NOW).unwrap(), None);
        store.begin(900, NOW).unwrap();
        store.finish(900, NOW).unwrap();
        assert_eq!(store.offset(NOW + DAY - 1).unwrap(), Some(901));
        assert_eq!(store.offset(NOW + DAY).unwrap(), None);
        // A lower number is as good as any other.
        store.finish(3, NOW + 8 * DAY).unwrap();
        assert_eq!(store.offset(NOW + 8 * DAY).unwrap(), Some(4));
        assert_eq!(
            store.begin(900, NOW + 8 * DAY).unwrap(),
            Begun::Now,
            "what was heard a week ago is forgotten with its number"
        );
    }
}
