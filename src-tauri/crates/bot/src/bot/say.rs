//! How the bot says things: one at a time, in order, at hours it may
//! (ADR 0302).

use std::sync::PoisonError;
use std::time::Duration;

use super::Bot;
use crate::api::{Fault, Key, KeyDoes, Outgoing};
use crate::desk::{Button, Card, Does, Question};
use crate::error::Result;
use crate::health::{Side, Standing};
use crate::outbox::{Kept, Kind, Mark};
use crate::words::{Language, Word};

/// The pauses after a failure, in seconds: the first, and the longest.
const FIRST_PAUSE: i64 = 2;
const LONGEST_PAUSE: i64 = 5 * 60;

/// More notices than this at once are told in one message, held or not: after
/// a day without a network a phone does not ring twenty times.
const AT_ONCE: usize = 3;

/// How many of them such a message names.
const NAMED: usize = 10;

/// The letters a row of buttons holds on a narrow phone.
const ROW: usize = 28;

/// Not to send again before some time.
#[derive(Default)]
pub(super) struct Pace {
    since: i64,
    wait: i64,
    failures: u32,
}

impl Pace {
    /// How long there is still to wait. A clock set back ends the pause.
    fn left(&self, now: i64) -> i64 {
        if now < self.since {
            return 0;
        }
        (self.since + self.wait - now).max(0)
    }
}

/// What there is to do next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    /// Something was done; there may be more.
    Go,
    /// Nothing is to be said now.
    Rest,
    /// Something is, and not before so long.
    Wait(Duration),
    /// Nothing more goes out with this token.
    Stop,
}

impl Does {
    /// What its button is known by when it is pressed; none for a link, which
    /// the phone opens by itself.
    pub(super) fn key(&self) -> Option<&str> {
        match self {
            Self::Press(key) => Some(key),
            Self::Later => Some("!later"),
            Self::Each => Some("!each"),
            Self::Open(_) => None,
        }
    }
}

impl Bot {
    /// Tell the bound account of something, unasked: whether there is one.
    /// What is told of the same `thing` and not sent yet gives way.
    pub fn tell(&self, thing: Option<&str>, card: &Card) -> Result<bool> {
        let Some(bound) = self.store.binding()? else {
            return Ok(false);
        };
        let now = self.desk.now();
        self.store
            .put(bound.chat, Kind::Notice, thing, card, now, now)?;
        self.gate.ring();
        self.desk.changed();
        Ok(true)
    }

    /// Tell of these things together, unasked, unless the first was told of
    /// already as of its mark or a later one: whether it is told now.
    pub fn tell_new(&self, things: &[Mark<'_>], card: &Card) -> Result<bool> {
        self.keep_new(Kind::Notice, things, card)
    }

    /// The same of what was asked for: at any hour.
    pub fn answer_new(&self, things: &[Mark<'_>], card: &Card) -> Result<bool> {
        self.keep_new(Kind::Answer, things, card)
    }

    fn keep_new(&self, kind: Kind, things: &[Mark<'_>], card: &Card) -> Result<bool> {
        let (Some(bound), Some(own)) = (self.store.binding()?, things.first()) else {
            return Ok(false);
        };
        if self.store.is_told(*own)? {
            return Ok(false);
        }
        self.store
            .put_new(bound.chat, kind, things, card, self.desk.now())?;
        self.gate.ring();
        self.desk.changed();
        Ok(true)
    }

    /// Say something to the bound account that was asked for just now, at any
    /// hour: whether there is one.
    pub fn answer(&self, card: &Card) -> Result<bool> {
        let Some(bound) = self.store.binding()? else {
            return Ok(false);
        };
        self.put(bound.chat, card)?;
        Ok(true)
    }

    /// Let out what waits - for the quiet hours to end, or for the next try.
    pub fn send_waiting(&self) -> Result<()> {
        let now = self.desk.now();
        let (due, held) = self.store.due(now)?;
        if let [one] = due.as_slice() {
            self.store.say_now(one.id, now)?;
        } else {
            self.store
                .fold(Kind::Answer, &due, &self.digest(&due, held), now)?;
        }
        {
            let mut pace = self.pace.lock().unwrap_or_else(PoisonError::into_inner);
            // One Telegram asked for is kept: sooner, it only grows.
            if pace.failures > 0 {
                pace.wait = 0;
            }
        }
        self.gate.ring();
        Ok(())
    }

    /// Say the next thing that is to be said.
    pub fn say_next(&self) -> Result<Next> {
        let now = self.desk.now();
        let wait = self
            .pace
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .left(now);
        if wait > 0 {
            return Ok(Next::Wait(Duration::from_secs(wait.unsigned_abs())));
        }
        let quiet = self.desk.is_quiet();
        if quiet {
            self.store.hold(now)?;
        } else {
            self.gather(now)?;
        }
        let Some(kept) = self.store.next_out(now, quiet)? else {
            return Ok(Next::Rest);
        };
        if kept.kind == Kind::Reminder && !self.desk.stands(&kept.card.about) {
            self.store.forget(kept.id)?;
            return Ok(Next::Go);
        }
        let outgoing = outgoing(&kept, self.desk.language());
        let said = match kept.telegram_id {
            Some(there) => self.api.edit(kept.chat, there, &outgoing).map(|()| there),
            None => self.api.send(kept.chat, &outgoing),
        };
        match said {
            Ok(there) => {
                self.store.is_said(&kept, there)?;
                self.goes_through();
                self.desk.changed();
                Ok(Next::Go)
            }
            Err(fault) => self.failed(&kept, &fault, now),
        }
    }

    fn goes_through(&self) {
        *self.pace.lock().unwrap_or_else(PoisonError::into_inner) = Pace::default();
        self.fares(Side::Sending, Standing::Working);
    }

    fn failed(&self, kept: &Kept, fault: &Fault, now: i64) -> Result<Next> {
        match fault {
            Fault::Unauthorised => {
                self.fares(Side::Sending, fault.into());
                return Ok(Next::Stop);
            }
            Fault::Flood { retry_after } => {
                self.fares(Side::Sending, Standing::Working);
                *self.pace.lock().unwrap_or_else(PoisonError::into_inner) = Pace {
                    since: now,
                    wait: i64::from(*retry_after) + 1,
                    failures: 0,
                };
            }
            // Whoever was bound before and stopped the bot has said goodbye.
            Fault::Blocked
                if self
                    .store
                    .binding()?
                    .is_none_or(|bound| bound.chat != kept.chat) =>
            {
                self.store.is_refused(kept.id, &fault.to_string())?;
            }
            Fault::Refused { .. } | Fault::TooLarge => {
                self.goes_through();
                self.desk
                    .log(&format!("message {} was refused: {fault}", kept.id));
                let plain = without_links(&kept.card);
                if plain == kept.card {
                    self.store.is_refused(kept.id, &fault.to_string())?;
                } else {
                    // An address Telegram does not like must not cost the
                    // whole message.
                    self.store.rewrite(kept.id, &plain)?;
                }
            }
            Fault::Blocked | Fault::Conflict | Fault::Unreachable(_) => {
                self.fares(Side::Sending, fault.into());
                let mut pace = self.pace.lock().unwrap_or_else(PoisonError::into_inner);
                let wait = FIRST_PAUSE
                    .saturating_mul(1 << pace.failures.min(16))
                    .min(LONGEST_PAUSE);
                *pace = Pace {
                    since: now,
                    wait,
                    failures: pace.failures.saturating_add(1),
                };
            }
        }
        Ok(Next::Go)
    }

    /// Drop what is past, and tell what gathered in one message.
    fn gather(&self, now: i64) -> Result<()> {
        let (due, held) = self.store.due(now)?;
        let mut stand = Vec::with_capacity(due.len());
        for one in due {
            if self.desk.stands(&one.card.about) {
                stand.push(one);
            } else {
                self.store.forget(one.id)?;
            }
        }
        if stand.len() > AT_ONCE || (held && stand.len() > 1) {
            self.store
                .fold(Kind::Digest, &stand, &self.digest(&stand, held), now)?;
        }
        Ok(())
    }

    fn digest(&self, notices: &[Kept], held: bool) -> Card {
        let language = self.desk.language();
        let title = if held { Word::Held } else { Word::Several };
        let mut lines: Vec<String> = notices
            .iter()
            .take(NAMED)
            .map(|one| format!("- {}", one.card.headline()))
            .collect();
        if notices.len() > NAMED {
            lines.push(language.count(Word::AndMore, notices.len() - NAMED, &[]));
        }
        let mut card = Card::titled(language.count(title, notices.len(), &[]), lines.join("\n"));
        card.buttons.push(Button {
            label: language.say(Word::OneByOne),
            does: Does::Each,
        });
        card
    }
}

fn without_links(card: &Card) -> Card {
    let mut plain = card.clone();
    plain
        .buttons
        .retain(|button| !matches!(button.does, Does::Open(_)));
    plain
}

/// The message as Telegram takes it. A button says which message it is under,
/// so it is known after a restart.
fn outgoing(kept: &Kept, language: Language) -> Outgoing {
    let mut buttons: Vec<Vec<Key>> = Vec::new();
    let mut room = 0;
    for button in &kept.card.buttons {
        let does = match (&button.does, button.does.key()) {
            (Does::Open(url), _) => KeyDoes::Open(url.clone()),
            (_, Some(key)) => KeyDoes::Press(format!("{}:{key}", kept.id)),
            (_, None) => continue,
        };
        let key = Key {
            label: button.label.clone(),
            does,
        };
        let letters = button.label.chars().count();
        match buttons.last_mut() {
            Some(row) if letters <= room => {
                row.push(key);
                room -= letters;
            }
            _ => {
                buttons.push(vec![key]);
                room = ROW.saturating_sub(letters);
            }
        }
    }
    Outgoing {
        title: kept.card.title.clone(),
        text: kept.card.body(),
        standing: if kept.card.asks && buttons.is_empty() {
            Question::ALL
                .map(|question| vec![language.say(question.word())])
                .to_vec()
        } else {
            Vec::new()
        },
        buttons,
    }
}

#[cfg(test)]
mod tests;
