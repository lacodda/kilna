//! The two threads the bot works on: one listens, one speaks. Apart, so that a
//! question held open for half a minute keeps nothing from being said.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use crate::api::Fault;
use crate::bot::{Bot, Next};
use crate::error::Error;
use crate::health::Side;

/// How long Telegram holds a question open while nothing happens.
const HELD_OPEN: Duration = Duration::from_secs(30);

/// Telegram takes one message a second in one chat.
const BETWEEN: Duration = Duration::from_millis(1100);

/// How often it is looked whether something came due: the quiet hours ended, an
/// hour passed.
const LOOK: Duration = Duration::from_secs(20);

/// The pauses after a failed question: the first, the longest, and the first
/// after another program was met - it is given the time to finish.
const FIRST_PAUSE: Duration = Duration::from_secs(2);
const LONGEST_PAUSE: Duration = Duration::from_secs(60);
const PAUSE_FOR_ANOTHER: Duration = Duration::from_secs(30);

/// A bot at work.
pub struct Running(Arc<Bot>);

impl Running {
    pub fn start(bot: Bot) -> std::io::Result<Self> {
        let bot = Arc::new(bot);
        let running = Self(Arc::clone(&bot));
        let listens = Arc::clone(&bot);
        thread::Builder::new()
            .name("telegram-read".into())
            .spawn(move || listen(&listens))?;
        // If this one cannot be had, dropping the first ends the other.
        thread::Builder::new()
            .name("telegram-send".into())
            .spawn(move || speak(&bot))?;
        Ok(running)
    }

    pub fn bot(&self) -> &Bot {
        &self.0
    }

    /// Stop: what is being acted on is finished, though not for longer than
    /// `within`; whether it was. Nothing after it is begun.
    pub fn stop(&self, within: Duration) -> bool {
        self.0.gate.close(within)
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.0.gate.close(Duration::ZERO);
    }
}

fn listen(bot: &Bot) {
    if let Err(error) = bot.pick_up() {
        bot.log(&format!("what was cut off was not picked up: {error}"));
    }
    let mut introduced = false;
    let mut pause = Duration::ZERO;
    while !bot.gate.is_closed() {
        let heard = if introduced {
            bot.read(HELD_OPEN).map(|_| ())
        } else {
            bot.introduce().inspect(|()| introduced = true)
        };
        let Err(error) = heard else {
            pause = Duration::ZERO;
            continue;
        };
        if let Error::Fault(fault) = &error {
            bot.fares(Side::Reading, fault.into());
            if matches!(fault, Fault::Unauthorised) {
                return;
            }
        } else {
            bot.log(&format!("reading: {error}"));
        }
        pause = match &error {
            Error::Fault(Fault::Flood { retry_after }) => {
                Duration::from_secs(u64::from(*retry_after) + 1)
            }
            Error::Fault(Fault::Conflict) => PAUSE_FOR_ANOTHER,
            _ => (pause * 2).clamp(FIRST_PAUSE, LONGEST_PAUSE),
        };
        bot.gate.pause(pause);
    }
}

fn speak(bot: &Bot) {
    loop {
        let next = {
            let Some(_pass) = bot.gate.enter() else {
                return;
            };
            catch_unwind(AssertUnwindSafe(|| bot.say_next())).unwrap_or(Err(Error::Panicked))
        };
        match next {
            Ok(Next::Go) => bot.gate.pause(BETWEEN),
            Ok(Next::Rest) => bot.gate.rest(LOOK),
            Ok(Next::Wait(long)) => bot.gate.rest(long.min(LOOK)),
            Ok(Next::Stop) => return,
            Err(error) => {
                bot.log(&format!("sending: {error}"));
                bot.gate.pause(LOOK);
            }
        }
    }
}

#[cfg(test)]
mod tests;
