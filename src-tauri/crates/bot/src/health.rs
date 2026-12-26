//! How the bot fares, for whoever shows it.

use std::sync::{Mutex, PoisonError};

use serde::Serialize;

use crate::api::Fault;

/// How the bot fares, in one word.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Standing {
    /// Telegram has not answered yet.
    #[default]
    Starting,
    Working,
    /// Another token is needed: the bot does nothing until it has one.
    TokenRefused,
    /// Another program reads the messages of this bot.
    TakenElsewhere,
    /// The person stopped the bot in Telegram: nothing gets to them.
    Stopped,
    /// No network, or Telegram is down. It is tried again and again.
    Unreachable,
}

#[derive(Default)]
struct Sides {
    reading: Standing,
    sending: Standing,
}

/// Reading and sending fail apart from each other.
#[derive(Default)]
pub struct Health(Mutex<Sides>);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Reading,
    Sending,
}

impl Health {
    pub fn standing(&self) -> Standing {
        one_word(&self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Set how one side fares: whether the word for both is another now.
    pub fn set(&self, side: Side, fares: Standing) -> bool {
        let mut sides = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let before = one_word(&sides);
        match side {
            Side::Reading => sides.reading = fares,
            Side::Sending => sides.sending = fares,
        }
        one_word(&sides) != before
    }
}

/// The worse of the two, by what the person has to do about it.
fn one_word(sides: &Sides) -> Standing {
    let either = |standing| sides.reading == standing || sides.sending == standing;
    [
        Standing::TokenRefused,
        Standing::TakenElsewhere,
        Standing::Stopped,
        Standing::Unreachable,
        Standing::Working,
    ]
    .into_iter()
    .find(|standing| either(*standing))
    .unwrap_or_default()
}

impl From<&Fault> for Standing {
    fn from(fault: &Fault) -> Self {
        match fault {
            Fault::Unauthorised => Self::TokenRefused,
            Fault::Conflict => Self::TakenElsewhere,
            Fault::Blocked => Self::Stopped,
            Fault::Unreachable(_) => Self::Unreachable,
            // One call was not to be, or too many were: Telegram is there.
            Fault::Flood { .. } | Fault::TooLarge | Fault::Refused { .. } => Self::Working,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_worse_side_is_the_word() {
        let health = Health::default();
        assert_eq!(health.standing(), Standing::Starting);
        assert!(health.set(Side::Reading, Standing::Working));
        assert_eq!(health.standing(), Standing::Working);
        assert!(health.set(Side::Sending, Standing::Stopped));
        assert!(!health.set(Side::Reading, Standing::Unreachable));
        assert_eq!(health.standing(), Standing::Stopped);
        assert!(health.set(Side::Sending, Standing::Working));
        assert_eq!(health.standing(), Standing::Unreachable);
    }
}
