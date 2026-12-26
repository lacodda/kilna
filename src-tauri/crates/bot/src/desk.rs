//! What the bot asks of the one it works for.
//!
//! The bot decides when something is said, to whom and how often; whose desk it
//! stands on knows what there is to say. kilna implements this over the spaces
//! of the machine; a server at home would implement it over the network.

use crate::words::Language;

pub trait Desk: Send + Sync {
    /// The language the person reads.
    fn language(&self) -> Language;

    /// What time it is, in seconds since 1970.
    fn now(&self) -> i64 {
        crate::now()
    }

    /// Write a line into the log. What a person wrote is never in it, nor the
    /// token.
    fn log(&self, line: &str);
}
