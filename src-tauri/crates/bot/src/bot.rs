//! What the bot does with what it hears.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::api::{Account, Api, Command, Heard, Message, Press, Update};
use crate::desk::{Card, Desk, Does, Question};
use crate::door::{Door, Knock};
use crate::error::{Error, Result};
use crate::gate::Gate;
use crate::health::{Health, Side, Standing};
use crate::outbox::{Kept, Kind, Mark};
use crate::store::{Begun, Binding, Store};
use crate::words::Word;

mod arrive;
mod say;

pub use say::Next;

/// How long "In an hour" is, in seconds.
const AN_HOUR: i64 = 60 * 60;

/// The bot of one token.
pub struct Bot {
    store: Arc<Store>,
    door: Arc<Door>,
    api: Arc<dyn Api>,
    desk: Arc<dyn Desk>,
    pub(crate) gate: Gate,
    health: Health,
    pace: Mutex<say::Pace>,
}

impl Bot {
    /// The door is the caller's: a code shown outlives a token replaced.
    pub fn new(store: Arc<Store>, door: Arc<Door>, api: Arc<dyn Api>, desk: Arc<dyn Desk>) -> Self {
        Self {
            store,
            door,
            api,
            desk,
            gate: Gate::default(),
            health: Health::default(),
            pace: Mutex::default(),
        }
    }

    pub fn standing(&self) -> Standing {
        self.health.standing()
    }

    /// Whom the bot answers.
    pub fn binding(&self) -> Result<Option<Binding>> {
        self.store.binding()
    }

    /// The bot's own name in Telegram, once it is known.
    pub fn username(&self) -> Result<Option<String>> {
        self.store.username()
    }

    /// How many notices should have been said by now and were not.
    pub fn waiting(&self) -> Result<usize> {
        self.store.waiting(self.desk.now())
    }

    /// Answer nobody from here on; what was to be said is not said.
    pub fn unbind(&self) -> Result<()> {
        self.door.shut();
        self.store.unbind()?;
        self.desk.log("unbound");
        self.desk.changed();
        Ok(())
    }

    /// Show that the bot reaches the phone: whether there is one.
    pub fn try_out(&self) -> Result<bool> {
        self.answer(&Card::text(self.desk.language().say(Word::Trial)))
    }

    /// Whether a thing was told of as of a mark, or of a later one.
    pub fn is_told(&self, mark: Mark<'_>) -> Result<bool> {
        self.store.is_told(mark)
    }

    /// A message as it should read, while it is remembered.
    pub fn card(&self, message: i64) -> Result<Option<Card>> {
        Ok(self.store.message(message)?.map(|kept| kept.card))
    }

    /// Have a message read otherwise from here on.
    pub fn settle(&self, message: i64, card: &Card) -> Result<()> {
        self.store.rewrite(message, card)?;
        self.gate.ring();
        Ok(())
    }

    /// Say of what was being done when the program ended that it was cut off:
    /// a message does not say for ever that something is under way.
    pub fn pick_up(&self) -> Result<()> {
        for kept in self.store.going()? {
            self.settle(kept.id, &self.desk.cut_off(&kept.card))?;
        }
        Ok(())
    }

    pub(crate) fn log(&self, line: &str) {
        self.desk.log(line);
    }

    pub(crate) fn fares(&self, side: Side, standing: Standing) {
        if self.health.set(side, standing) {
            self.desk.log(&format!("{side:?}: {standing:?}"));
            self.desk.changed();
        }
    }

    /// Ask Telegram who this is, and keep the name.
    pub fn introduce(&self) -> Result<()> {
        let me = self.api.me()?;
        let language = self.desk.language();
        let commands = Question::ALL.map(|question| Command {
            name: question.command(),
            says: language.say(question.word()),
        });
        // The buttons ask the same: a menu that did not come is no loss.
        if let Err(fault) = self.api.commands(&commands) {
            self.desk
                .log(&format!("the commands were not set: {fault}"));
        }
        if self.store.username()?.as_ref() != Some(&me.username) {
            self.store.set_username(&me.username)?;
            self.desk.changed();
        }
        Ok(())
    }

    /// Ask what has happened, for as long as `wait`, and act on it: how much
    /// was heard.
    pub fn read(&self, wait: Duration) -> Result<usize> {
        let offset = self.store.offset(self.desk.now())?;
        let updates = self.api.updates(offset, wait);
        self.fares(
            Side::Reading,
            updates.as_ref().err().map_or(Standing::Working, Into::into),
        );
        let updates = updates?;
        let heard = updates.len();
        for update in updates {
            // Stopped meanwhile: Telegram gives it again next time.
            let Some(_pass) = self.gate.enter() else {
                break;
            };
            self.take(&update)?;
        }
        Ok(heard)
    }

    /// Act on one update, once. What fails is not finished: Telegram gives it
    /// again, and everything after it, in the same order.
    fn take(&self, update: &Update) -> Result<()> {
        let id = update.id;
        match self.store.begin(id, self.desk.now())? {
            Begun::Now | Begun::Again => {
                catch_unwind(AssertUnwindSafe(|| match &update.what {
                    Some(Heard::Message(message)) => self.hear(message),
                    Some(Heard::Press(press)) => self.pressed(press),
                    None => Ok(()),
                }))
                .unwrap_or(Err(Error::Panicked))?;
            }
            Begun::Done => {}
            Begun::GivenUp => {
                self.desk
                    .log(&format!("update {id} was begun too often and is let go"));
                if let Some(Heard::Message(message)) = &update.what {
                    self.not_taken(message)?;
                }
            }
        }
        self.store.finish(id, self.desk.now())
    }

    fn hear(&self, message: &Message) -> Result<()> {
        // In a group everybody would read what is the person's.
        if !message.private {
            return Ok(());
        }
        let bound = self.store.binding()?;
        if self.knocked(message, bound.as_ref())? {
            return Ok(());
        }
        let is_owner = bound.as_ref().is_some_and(|bound| bound.is(message));
        let starts = message.text.as_deref().is_some_and(is_start);
        match (is_owner, starts) {
            (true, true) => self.welcome(message.chat),
            // Only while kilna shows a code is anybody else told how to come
            // in; at any other time there is nobody here.
            (false, true) if self.door.is_open(self.desk.now()) => {
                self.say(message.chat, self.desk.language().say(Word::Hello))
            }
            (true, false) => match message.text.as_deref().and_then(Question::asked) {
                Some(question) if message.file.is_none() => {
                    self.put(message.chat, &self.desk.ask(question)?.asking())
                }
                _ => self.arrived(message),
            },
            (false, _) => Ok(()),
        }
    }

    /// Hold what somebody sent against the code that is out, whoever they are:
    /// whether it was a try at it.
    fn knocked(&self, message: &Message, bound: Option<&Binding>) -> Result<bool> {
        let Some(said) = message.text.as_deref() else {
            return Ok(false);
        };
        let language = self.desk.language();
        match self.door.knock(said, self.desk.now()) {
            Knock::Nothing => return Ok(false),
            Knock::Wrong { left } => self.say(
                message.chat,
                language.count(Word::WrongCode, usize::from(left), &[]),
            )?,
            Knock::Spent => {
                self.desk.log("the code was tried too often");
                self.desk.changed();
                self.say(message.chat, language.say(Word::CodeSpent))?;
            }
            Knock::Right => self.bind(&message.from, message.chat, bound)?,
        }
        Ok(true)
    }

    fn bind(&self, who: &Account, chat: i64, before: Option<&Binding>) -> Result<()> {
        self.store.bind(who, chat, self.desk.now())?;
        self.desk.log("bound to an account");
        self.desk.changed();
        if let Some(before) = before.filter(|before| before.chat != chat) {
            self.say(before.chat, self.desk.language().say(Word::BoundElsewhere))?;
        }
        self.welcome(chat)
    }

    fn welcome(&self, chat: i64) -> Result<()> {
        let language = self.desk.language();
        self.put(
            chat,
            &Card::titled(language.say(Word::Bound), language.say(Word::WhatIDo)),
        )?;
        self.put(chat, &Card::text(language.say(Word::OneDay)).asking())
    }

    /// A button. Only the person's own, and only one that is still under its
    /// message as it should read: a press from before a change does nothing.
    fn pressed(&self, press: &Press) -> Result<()> {
        let is_owner = self
            .store
            .binding()?
            .is_some_and(|bound| bound.account == press.from.id && bound.chat == press.chat);
        if !press.private || !is_owner {
            return Ok(());
        }
        let language = self.desk.language();
        let toast = match self.button(press)? {
            Some((kept, does)) => self.act(kept, &does)?,
            None => Some(language.say(Word::PastButton)),
        };
        // It is for the eye alone, and late it is refused.
        if let Err(fault) = self.api.answer(&press.id, toast.as_deref()) {
            self.desk.log(&format!("a press was not answered: {fault}"));
        }
        Ok(())
    }

    fn button(&self, press: &Press) -> Result<Option<(Kept, Does)>> {
        let Some((id, key)) = press.data.split_once(':') else {
            return Ok(None);
        };
        let kept = match id.parse() {
            Ok(id) => self.store.message(id)?,
            Err(_) => None,
        };
        Ok(kept
            .filter(|kept| kept.chat == press.chat)
            .and_then(|kept| {
                let does = kept
                    .card
                    .buttons
                    .iter()
                    .find(|button| button.does.key() == Some(key))?
                    .does
                    .clone();
                Some((kept, does))
            }))
    }

    /// Do what a button does: what is shown over the chat, if anything.
    fn act(&self, kept: Kept, does: &Does) -> Result<Option<String>> {
        let language = self.desk.language();
        let now = self.desk.now();
        match does {
            Does::Later => {
                let due = now + AN_HOUR;
                let left =
                    kept.card.clone().without(&Does::Later).noted(
                        language.say_with(Word::WillRemind, &[("time", &self.desk.clock(due))]),
                    );
                self.store.put_off(&kept, &left, due, now)?;
                self.gate.ring();
                Ok(None)
            }
            Does::Each => {
                let mut left = 0;
                for one in self.store.folded(kept.id)? {
                    if self.desk.stands(&one.card.about) {
                        self.store.say_now(one.id, now)?;
                        left += 1;
                    } else {
                        self.store.forget(one.id)?;
                    }
                }
                self.store
                    .rewrite(kept.id, &kept.card.without(&Does::Each))?;
                self.gate.ring();
                Ok((left == 0).then(|| language.say(Word::AllDealtWith)))
            }
            Does::Press(key) => {
                let turn = self.desk.press(kept.id, &kept.card, key)?;
                if let Some(card) = turn.card {
                    self.settle(kept.id, &card)?;
                    if card.is_going {
                        self.desk.begin(kept.id, &card);
                    }
                }
                if let Some(card) = turn.also {
                    self.put(kept.chat, &card)?;
                }
                Ok(turn.told)
            }
            Does::Open(_) => Ok(None),
        }
    }

    /// Answer what somebody did, in words alone.
    fn say(&self, chat: i64, text: String) -> Result<()> {
        self.put(chat, &Card::text(text))
    }

    /// Answer what somebody did.
    fn put(&self, chat: i64, card: &Card) -> Result<()> {
        let now = self.desk.now();
        self.store.put(chat, Kind::Answer, None, card, now, now)?;
        self.gate.ring();
        Ok(())
    }
}

/// `/start`, with whatever a link that led here put after it.
fn is_start(said: &str) -> bool {
    said.split_whitespace().next() == Some("/start")
}

#[cfg(test)]
mod tests;
