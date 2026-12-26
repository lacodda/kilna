//! The Bot API, as far as the bot speaks it. A trait, so that what the bot does
//! is tested without a network; [`crate::http`] is the one that has it.

use std::time::Duration;

/// Why a call came to nothing, by what is to be done about it.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Fault {
    /// The token is not one, or not any more: nothing is asked until there is
    /// another.
    #[error("Telegram does not take the token")]
    Unauthorised,
    /// Somebody else reads the messages of this bot: another kilna, or a
    /// service it was given to.
    #[error("another program reads the messages of this bot")]
    Conflict,
    /// Too much was said; nothing is to be sent for so many seconds.
    #[error("Telegram asks to wait {retry_after} seconds")]
    Flood { retry_after: u32 },
    /// The person stopped the bot, or never started it.
    #[error("the person stopped the bot in Telegram")]
    Blocked,
    /// No network, no answer, or an answer that is not Telegram's.
    #[error("Telegram cannot be reached: {0}")]
    Unreachable(&'static str),
    /// A file over the limit it was asked for with.
    #[error("the file is too large")]
    TooLarge,
    /// This one call is refused, and will be however often it is made.
    #[error("Telegram refused it: {said}")]
    Refused { code: u16, said: String },
}

/// Who the bot is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Me {
    pub id: i64,
    /// Its name in Telegram, without the `@`.
    pub username: String,
}

/// An account that wrote or pressed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub id: i64,
    /// What a person knows it by: `@name`, or the name it gave itself.
    pub name: String,
}

/// Something that happened, by its number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Update {
    pub id: i64,
    /// None for a kind the bot does not know: it is passed over, and counted
    /// as heard, or it would be given again for a day.
    pub what: Option<Heard>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Heard {
    Message(Message),
    Press(Press),
}

/// A message somebody sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub id: i64,
    pub chat: i64,
    /// A chat with the bot alone. In any other the bot says nothing.
    pub private: bool,
    pub from: Account,
    /// When it was sent, in seconds since 1970.
    pub at: i64,
    /// Its text, or the words under its picture.
    pub text: Option<String>,
    pub file: Option<Sent>,
    /// What several pictures sent together have in common.
    pub album: Option<String>,
}

/// The largest file Telegram gives a bot.
pub const LARGEST: u64 = 20 * 1024 * 1024;

/// A file somebody sent, not brought down yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sent {
    pub id: String,
    pub kind: FileKind,
    pub size: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    Voice {
        seconds: u32,
    },
    Picture,
    /// Anything else: a film, a document, a sticker.
    Other,
}

/// A button somebody pressed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Press {
    /// What the press is answered by.
    pub id: String,
    pub from: Account,
    pub chat: i64,
    pub private: bool,
    /// The message the button is under.
    pub message: i64,
    /// What the button was given to say.
    pub data: String,
}

/// A message on its way out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Outgoing {
    /// Its first line, in bold.
    pub title: Option<String>,
    pub text: String,
    /// Buttons under it, by rows.
    pub buttons: Vec<Vec<Key>>,
    /// Buttons that stand under the chat from now on, by rows.
    pub standing: Vec<Vec<String>>,
}

/// A button of a message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Key {
    pub label: String,
    pub does: KeyDoes,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyDoes {
    /// Comes back as a [`Press`]. At most 64 bytes.
    Press(String),
    /// Opens a page. Telegram takes `http` and `https`, and no scheme of a
    /// program's own: a `kilna://` link refuses the whole message.
    Open(String),
}

/// A command in the menu of the chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    pub name: &'static str,
    pub says: String,
}

/// The calls the bot makes.
pub trait Api: Send + Sync {
    fn me(&self) -> Result<Me, Fault>;

    /// What has happened, held open for `wait` while nothing has. An `offset`
    /// tells Telegram that everything before it was heard and may be
    /// forgotten; none asks for whatever it still has.
    fn updates(&self, offset: Option<i64>, wait: Duration) -> Result<Vec<Update>, Fault>;

    /// Send a message, and say its number in the chat.
    fn send(&self, chat: i64, message: &Outgoing) -> Result<i64, Fault>;

    /// Put other words and buttons into a message that was sent. One that
    /// already says them is no fault.
    fn edit(&self, chat: i64, message: i64, becomes: &Outgoing) -> Result<(), Fault>;

    /// Answer a press, so its button stops waiting: with a line over the chat,
    /// or with nothing.
    fn answer(&self, press: &str, said: Option<&str>) -> Result<(), Fault>;

    /// Put these commands into the menu of the chat.
    fn commands(&self, commands: &[Command]) -> Result<(), Fault>;

    /// Bring a file down, if it is no larger than `most` bytes.
    fn file(&self, id: &str, most: u64) -> Result<Vec<u8>, Fault>;
}
