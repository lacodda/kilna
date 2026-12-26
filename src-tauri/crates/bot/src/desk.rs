//! What the bot asks of the one it works for, and what it is given to say.
//!
//! The bot decides when something is said, to whom and how often; whose desk it
//! stands on knows what there is to say. kilna implements this over the spaces
//! of the machine; a server at home would implement it over the network.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::api::FileKind;
use crate::error::Result;
use crate::words::{Language, Word};

pub trait Desk: Send + Sync {
    /// The language the person reads.
    fn language(&self) -> Language;

    /// What time it is, in seconds since 1970.
    fn now(&self) -> i64 {
        crate::now()
    }

    /// Whether these are the hours nothing unasked is said in.
    fn is_quiet(&self) -> bool;

    /// The time of day at a moment, as the person's clock shows it: `12:14`.
    fn clock(&self, at: i64) -> String;

    /// Whether what a message is about still stands. Asked of what waited - in
    /// the quiet hours, for the network, for an hour - right before it is said:
    /// a comment answered meanwhile is no news.
    fn stands(&self, about: &Value) -> bool;

    /// Do what a button of the desk's own says, `key` being the word it was
    /// given with, under the message of that number. What cannot be done and
    /// never will is a line in the [`Turn`]; an error is tried again.
    fn press(&self, message: i64, card: &Card, key: &str) -> Result<Turn>;

    /// Begin what a message says is under way ([`Card::going`]). Asked for
    /// once the message is kept that way, its button gone, so that what goes
    /// out into the world goes out once however often the press comes. It is
    /// not waited for: how it ended is told by [`crate::bot::Bot::settle`].
    fn begin(&self, message: i64, card: &Card);

    /// How a message reads whose doing was cut off by the end of the program:
    /// nobody knows whether it was done.
    fn cut_off(&self, card: &Card) -> Card;

    /// Keep what the person sent: what is said of it, or nothing when it has
    /// joined something spoken of already. What cannot be kept and never will
    /// is said in the card; an error is tried again, and so may be what was
    /// kept: the same key is the same thing.
    fn take_in(&self, arrival: &Arrival) -> Result<Option<Card>>;

    /// Answer one of the two questions.
    fn ask(&self, question: Question) -> Result<Card>;

    /// What the settings show of the bot is not what it was: it was bound, the
    /// token stopped working, the queue moved.
    fn changed(&self) {}

    /// Write a line into the log. What a person wrote is never in it, nor the
    /// token.
    fn log(&self, line: &str);
}

/// What the bot can be asked, by a button under the chat or a command.
/// Anything else that is written to it is a note.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Question {
    /// What goes out in the days to come.
    Week,
    /// What is being made.
    InWork,
}

impl Question {
    pub const ALL: [Self; 2] = [Self::Week, Self::InWork];

    /// The words of its button.
    pub fn word(self) -> Word {
        match self {
            Self::Week => Word::AskWeek,
            Self::InWork => Word::AskInWork,
        }
    }

    /// Its command, without the slash.
    pub fn command(self) -> &'static str {
        match self {
            Self::Week => "week",
            Self::InWork => "work",
        }
    }

    /// The question somebody asked, if this is one: the button's own words, in
    /// any language - a button stays under the chat after the language was
    /// changed - or the command.
    pub fn asked(said: &str) -> Option<Self> {
        let said = said.trim();
        Self::ALL.into_iter().find(|question| {
            let is_button = Language::ALL
                .iter()
                .any(|language| language.say(question.word()) == said);
            // In a menu a command may come with the name of its bot.
            let command = said
                .strip_prefix('/')
                .and_then(|rest| rest.split('@').next());
            is_button || command == Some(question.command())
        })
    }
}

/// Something the person sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arrival {
    /// The same for the same message, however often it is given.
    pub key: String,
    /// The same for the pictures sent together: each comes by itself, and the
    /// words are under one of them.
    pub album: Option<String>,
    pub text: Option<String>,
    pub file: Option<Brought>,
}

/// A file the person sent. There is one or there are words, or both.
#[derive(Clone, PartialEq, Eq)]
pub struct Brought {
    /// A name of the bot's making, the same for the same file.
    pub name: String,
    pub kind: FileKind,
    pub bytes: Vec<u8>,
}

impl std::fmt::Debug for Brought {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({} bytes)", self.name, self.bytes.len())
    }
}

/// What came of a press.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Turn {
    /// How the message reads from here on; none leaves it as it is.
    pub card: Option<Card>,
    /// A line shown over the chat for a moment.
    pub told: Option<String>,
    /// Another message, under everything there is in the chat.
    pub also: Option<Card>,
}

impl Turn {
    pub fn reads(card: Card) -> Self {
        Self {
            card: Some(card),
            ..Self::default()
        }
    }

    pub fn also(card: Card) -> Self {
        Self {
            also: Some(card),
            ..Self::default()
        }
    }

    pub fn told(line: impl Into<String>) -> Self {
        Self {
            told: Some(line.into()),
            ..Self::default()
        }
    }
}

/// What a message says, and what can be done under it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Card {
    /// The first line, in bold.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default)]
    pub text: String,
    /// What became of it, under the text: accepted, put off until an hour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub buttons: Vec<Button>,
    /// Whether it brings the buttons of the two questions under the chat.
    /// Telegram takes them with a message that has none of its own.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub asks: bool,
    /// Whether something it speaks of is being done at this moment.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_going: bool,
    /// What it is about, in the desk's own terms. The bot keeps it and gives it
    /// back; it does not read it.
    #[serde(default)]
    pub about: Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Button {
    pub label: String,
    pub does: Does,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Does {
    /// The desk's to do, by a word of the desk's.
    Press(String),
    /// Opens a page.
    Open(String),
    /// Says the message again in an hour.
    Later,
    /// Says what a digest told of, one by one.
    Each,
}

impl Card {
    pub fn text(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }

    pub fn titled(title: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            title: Some(title.into()),
            text: text.into(),
            ..Self::default()
        }
    }

    pub fn about(mut self, about: Value) -> Self {
        self.about = about;
        self
    }

    pub fn button(mut self, label: impl Into<String>, press: impl Into<String>) -> Self {
        self.buttons.push(Button {
            label: label.into(),
            does: Does::Press(press.into()),
        });
        self
    }

    /// A button that opens a page, when there is one to open. Telegram refuses
    /// a whole message for the address of one button, so what is no page of the
    /// web is left out here.
    pub fn link(mut self, label: impl Into<String>, url: Option<&str>) -> Self {
        if let Some(url) = url.map(str::trim).filter(|url| is_page(url)) {
            self.buttons.push(Button {
                label: label.into(),
                does: Does::Open(url.to_owned()),
            });
        }
        self
    }

    /// The button "In an hour".
    pub fn later(mut self, language: Language) -> Self {
        self.buttons.push(Button {
            label: language.say(Word::InAnHour),
            does: Does::Later,
        });
        self
    }

    pub(crate) fn without(mut self, does: &Does) -> Self {
        self.buttons.retain(|button| button.does != *does);
        self
    }

    /// The card with a line under it that says what became of it, in the
    /// place of the one before.
    pub fn noted(mut self, line: impl Into<String>) -> Self {
        self.note = Some(line.into());
        self
    }

    /// The card with nothing left to press, while what was pressed is done.
    pub fn going(self) -> Self {
        Self {
            is_going: true,
            ..self.done()
        }
    }

    /// The card with the buttons of the two questions.
    pub fn asking(mut self) -> Self {
        self.asks = true;
        self
    }

    /// The card with nothing left to press.
    pub fn done(mut self) -> Self {
        self.buttons.clear();
        self.is_going = false;
        self
    }

    /// Everything under its title.
    pub(crate) fn body(&self) -> String {
        match (&self.note, self.text.is_empty()) {
            (None, _) => self.text.clone(),
            (Some(note), true) => note.clone(),
            (Some(note), false) => format!("{}\n\n{note}", self.text),
        }
    }

    /// What it says, in one line.
    pub fn headline(&self) -> &str {
        self.title
            .as_deref()
            .unwrap_or(&self.text)
            .lines()
            .next()
            .unwrap_or_default()
    }
}

fn is_page(url: &str) -> bool {
    let Some(rest) = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
    else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    host.contains('.') && !url.contains(char::is_whitespace)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_page_of_the_web_becomes_a_link() {
        let links = |url: Option<&str>| Card::text("x").link("Open page", url).buttons.len();
        assert_eq!(links(Some("https://example.com/watch?v=1")), 1);
        assert_eq!(links(Some(" http://example.com ")), 1);
        for url in [
            None,
            Some(""),
            Some("kilna://space/work/1"),
            Some("https://localhost/a"),
            Some("https://example.com/a b"),
            Some("example.com"),
        ] {
            assert_eq!(links(url), 0, "{url:?}");
        }
    }

    #[test]
    fn a_card_reads_in_one_line() {
        assert_eq!(Card::titled("One", "Two\nThree").headline(), "One");
        assert_eq!(Card::text("Two\nThree").headline(), "Two");
        assert_eq!(Card::default().headline(), "");
        assert_eq!(Card::titled("One", "").noted("Three").body(), "Three");
        let twice = Card::text("Two").noted("Three").noted("Four");
        assert_eq!(twice.body(), "Two\n\nFour");
    }
}
