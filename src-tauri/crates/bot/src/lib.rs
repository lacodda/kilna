//! The Telegram bot of kilna: kilna reaches a person on the phone and takes a
//! word from them while they are away from the desk (ADR 0300).
//!
//! This crate knows neither kilna nor its window. What it needs of kilna - the
//! language, the hours it may speak in, what a button does - it asks through
//! [`desk::Desk`], so the same bot can later work on a machine of its own.
//!
//! - [`token`] - the secret of the bot, which nothing here can print;
//! - [`api`] and [`http`] - the Bot API as a trait, and that trait over the
//!   network;
//! - [`store`] - `telegram.db`: who the bot is bound to, what was heard and
//!   what is to be said;
//! - [`door`] - the one-time code an account is bound by;
//! - [`words`] - everything the bot says, in one place;
//! - [`outbox`] - what is to be said, kept before it is sent;
//! - [`bot`] - what it does with what it hears, and how it says things;
//! - [`run`] - the two threads it does it on, and [`gate`] - how they stop;
//! - [`health`] - how it fares.

pub mod api;
pub mod bot;
pub mod desk;
pub mod door;
pub mod error;
#[cfg(test)]
mod fake;
pub mod gate;
pub mod health;
pub mod http;
pub mod outbox;
pub mod run;
pub mod store;
pub mod token;
pub mod words;

pub use error::{Error, Result};

/// Seconds since 1970, by the clock on the wall: a machine that slept wakes to
/// the time it is.
pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_secs()).unwrap_or(i64::MAX)
        })
}
