//! What the bot asks of the one it works for, and what it is given to say.
//!
//! The bot decides when something is said, to whom and how often; whose desk it
//! stands on knows what there is to say. kilna implements this over the spaces
//! of the machine; a server at home would implement it over the network.

use serde::{Deserialize, Serialize};
use serde_json::Value;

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

    /// What the settings show of the bot is not what it was: it was bound, the
    /// token stopped working, the queue moved.
    fn changed(&self) {}

    /// Write a line into the log. What a person wrote is never in it, nor the
    /// token.
    fn log(&self, line: &str);
}

/// What a message says, and what can be done under it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Card {
    /// The first line, in bold.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default)]
    pub text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub buttons: Vec<Button>,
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

    /// The card with a line under it that says what became of it.
    pub fn noted(mut self, line: &str) -> Self {
        if !self.text.is_empty() {
            self.text.push_str("\n\n");
        }
        self.text.push_str(line);
        self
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
        assert_eq!(Card::titled("One", "").noted("Three").text, "Three");
        assert_eq!(Card::text("Two").noted("Three").text, "Two\n\nThree");
    }
}
