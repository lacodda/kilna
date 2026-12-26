//! What can go wrong at the bot's own side. What goes wrong with Telegram is a
//! [`Fault`].

use crate::api::Fault;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Fault(#[from] Fault),

    #[error("the bot's database: {0}")]
    Database(#[from] rusqlite::Error),

    /// A newer kilna has been here: its file is left as it is.
    #[error(
        "the bot's database is of a newer kilna: schema {found}, and this one knows {supported}"
    )]
    Newer { found: i64, supported: i64 },

    #[error("the bot's database holds what cannot be read: {0}")]
    Kept(#[from] serde_json::Error),

    #[error("{0}")]
    Io(#[from] std::io::Error),

    #[error("the system gave no random numbers")]
    NoRandomness,

    /// Whoever keeps the desk could not do it now; it will be asked again.
    #[error("{0}")]
    Desk(String),

    /// A mistake in the program. It is caught where it happens: one message
    /// must not end the bot.
    #[error("the bot stumbled over a mistake in the program")]
    Panicked,
}
