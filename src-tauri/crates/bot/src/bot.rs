//! What the bot does with what it hears.

use std::sync::Arc;
use std::time::Duration;

#[cfg(test)]
use crate::api::Fault;
use crate::api::{Account, Api, Heard, Message, Outgoing, Update};
use crate::desk::Desk;
use crate::door::{Door, Knock};
use crate::error::{Error, Result};
use crate::store::{Begun, Binding, Store};
use crate::words::Word;

/// The bot of one token.
pub struct Bot {
    pub(crate) store: Arc<Store>,
    pub(crate) door: Arc<Door>,
    pub(crate) api: Arc<dyn Api>,
    pub(crate) desk: Arc<dyn Desk>,
}

impl Bot {
    pub fn new(store: Arc<Store>, door: Arc<Door>, api: Arc<dyn Api>, desk: Arc<dyn Desk>) -> Self {
        Self {
            store,
            door,
            api,
            desk,
        }
    }

    /// Ask what has happened, for as long as `wait`, and act on it: how much
    /// was heard.
    pub fn read(&self, wait: Duration) -> Result<usize> {
        let offset = self.store.offset(self.desk.now())?;
        let updates = self.api.updates(offset, wait)?;
        let heard = updates.len();
        for update in updates {
            self.take(update)?;
        }
        Ok(heard)
    }

    /// Act on one update, once. What fails is not finished: Telegram gives it
    /// again, and everything after it, in the same order.
    fn take(&self, update: Update) -> Result<()> {
        let id = update.id;
        match self.store.begin(id, self.desk.now())? {
            Begun::Now | Begun::Again => match update.what {
                Some(Heard::Message(message)) => self.hear(&message)?,
                Some(Heard::Press(_)) | None => {}
            },
            Begun::Done => {}
            Begun::GivenUp => self
                .desk
                .log(&format!("update {id} was begun too often and is let go")),
        }
        self.store.finish(id, self.desk.now())
    }

    fn hear(&self, message: &Message) -> Result<()> {
        // In a group everybody would read what is the person's.
        if !message.private {
            return Ok(());
        }
        let bound = self.store.binding()?;
        let is_owner = bound
            .as_ref()
            .is_some_and(|bound| bound.account == message.from.id);
        if is_owner {
            return Ok(());
        }
        self.meet(message, bound.as_ref())
    }

    /// Somebody the bot is not bound to. Only while kilna shows a code are they
    /// answered at all; to anybody else at any other time there is nobody here.
    fn meet(&self, message: &Message, bound: Option<&Binding>) -> Result<()> {
        let now = self.desk.now();
        let Some(said) = message.text.as_deref() else {
            return Ok(());
        };
        if !self.door.is_open(now) {
            return Ok(());
        }
        let language = self.desk.language();
        if is_start(said) {
            return self.say(message.chat, language.say(Word::Hello));
        }
        match self.door.knock(said, now) {
            Knock::Nothing => Ok(()),
            Knock::Wrong { left } => self.say(
                message.chat,
                language.count(Word::WrongCode, usize::from(left), &[]),
            ),
            Knock::Spent => {
                self.desk.log("the code was tried too often");
                self.say(message.chat, language.say(Word::CodeSpent))
            }
            Knock::Right => self.bind(&message.from, message.chat, bound),
        }
    }

    fn bind(&self, who: &Account, chat: i64, before: Option<&Binding>) -> Result<()> {
        let language = self.desk.language();
        self.store.bind(who, chat, self.desk.now())?;
        self.desk.log("bound to an account");
        if let Some(before) = before {
            self.say(before.chat, language.say(Word::BoundElsewhere))?;
        }
        self.send(
            chat,
            &Outgoing {
                title: Some(language.say(Word::Bound)),
                text: language.say(Word::WhatIDo),
                ..Outgoing::default()
            },
        )?;
        self.say(chat, language.say(Word::OneDay))
    }

    fn say(&self, chat: i64, text: String) -> Result<()> {
        self.send(
            chat,
            &Outgoing {
                text,
                ..Outgoing::default()
            },
        )
    }

    fn send(&self, chat: i64, message: &Outgoing) -> Result<()> {
        self.api
            .send(chat, message)
            .map(|_| ())
            .map_err(Error::from)
    }
}

/// `/start`, with whatever a link that led here put after it.
fn is_start(said: &str) -> bool {
    said.split_whitespace().next() == Some("/start")
}

#[cfg(test)]
mod tests;
