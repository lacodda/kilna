//! An answer to a comment, from the phone (ADR 0307): a draft is read whole and
//! chosen, and goes out only after a second question, in a message of its own.
//! Nothing is published on one press.

use kilna_bot::desk::Card;
use kilna_bot::words::Word;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use super::proposal::{ACCEPT, REJECT, waits};
use super::words::{Says, lines, piece};
use crate::actions::proposal::{Overrides, apply, stored_proposal};
use crate::assistant;
use crate::assistant::proposal::{Proposal, ReplyVariant};
use crate::comment::{self, Comment};
use crate::error::Result;

/// The words of the buttons, as they are kept with the message.
pub const ANSWER: &str = "answer";
pub const NEXT: &str = "next";
pub const ASK: &str = "ask";
pub const PUBLISH: &str = "publish";
pub const CANCEL: &str = "cancel";

/// The longest reply that goes out from a phone, in characters. What is
/// published is read whole first, and a message is cut where it gets too long.
const WHOLE: usize = 2_000;

/// An answer that may be published, exactly as it was read on the phone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    pub space: String,
    pub comment: String,
    pub text: String,
    /// The platform it goes out on, by its name.
    pub service: String,
    /// The proposal it was drafted in, if it was not written at the desk.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposal: Option<String>,
    /// The message the draft was read in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draft: Option<i64>,
}

/// The ways to answer a comment that a proposal offers.
pub struct Drafts {
    pub comment: Comment,
    ways: Vec<ReplyVariant>,
}

impl Drafts {
    /// None when it proposes something else, or the comment is gone.
    pub fn of(conn: &Connection, message_id: &str) -> Result<Option<Self>> {
        let Some(message) = assistant::message(conn, message_id)? else {
            return Ok(None);
        };
        let Ok(Proposal::Reply {
            comment_id,
            variants,
            ..
        }) = stored_proposal(&message.meta)
        else {
            return Ok(None);
        };
        let mut ways = variants;
        if ways.is_empty() {
            ways.push(ReplyVariant {
                reply: message.body,
                translation: None,
            });
        }
        Ok(comment::get(conn, &comment_id)?.map(|comment| Self { comment, ways }))
    }

    /// The text of one of the ways, counted round.
    pub fn text(&self, variant: usize) -> &str {
        self.way(variant).reply.trim()
    }

    /// The way after this one, the first after the last.
    pub fn after(&self, variant: usize) -> usize {
        (variant + 1) % self.ways.len()
    }

    fn way(&self, variant: usize) -> &ReplyVariant {
        &self.ways[variant % self.ways.len()]
    }
}

/// A draft to read: one of the ways, and what can be done with it. `service`
/// is the platform it can be put up on; without one it can be kept.
pub fn card(
    drafts: &Drafts,
    variant: usize,
    service: Option<&str>,
    says: &Says<'_>,
    space: Option<&str>,
) -> Card {
    let bot = says.bot;
    let way = drafts.way(variant);
    let all = drafts.ways.len();
    let title = if all > 1 {
        let n = (variant % all + 1).to_string();
        bot.say_with(Word::DraftOf, &[("n", &n), ("all", &all.to_string())])
    } else {
        bot.say(Word::Draft)
    };
    let text = under(&drafts.comment, drafts.text(variant), says, space);
    let text = match way.translation.as_deref().map(str::trim) {
        Some(translation) if !translation.is_empty() => format!("{text}\n\n({translation})"),
        _ => text,
    };
    let card = Card::titled(title, text);
    let card = match service {
        _ if !is_whole(drafts.text(variant)) => card.noted(bot.say(Word::OnlyAtTheDesk)),
        Some(service) => card.button(bot.say_with(Word::ReplyOn, &[("service", service)]), ASK),
        None => card.button(bot.say(Word::Accept), ACCEPT),
    };
    let card = if all > 1 {
        card.button(bot.say(Word::Another), NEXT)
    } else {
        card
    };
    card.button(bot.say(Word::Reject), REJECT).later(bot)
}

/// An answer written at the desk and not put up yet: it can only go out.
pub fn written_card(
    comment: &Comment,
    text: &str,
    service: &str,
    says: &Says<'_>,
    space: Option<&str>,
) -> Card {
    let card = Card::titled(
        says.bot.say(Word::Draft),
        under(comment, text.trim(), says, space),
    );
    if is_whole(text) {
        let label = says.bot.say_with(Word::ReplyOn, &[("service", service)]);
        card.button(label, ASK)
    } else {
        card.noted(says.bot.say(Word::OnlyAtTheDesk))
    }
}

fn is_whole(text: &str) -> bool {
    text.chars().count() <= WHOLE
}

/// An answer under the comment it is to.
fn under(comment: &Comment, text: &str, says: &Says<'_>, space: Option<&str>) -> String {
    let author = comment.author.as_deref().unwrap_or(&comment.channel);
    let said = says.bot.say_with(
        Word::Quoted,
        &[("author", author), ("text", &piece(&comment.body))],
    );
    format!("{}\n\n{text}", lines([space, Some(&said)]))
}

/// The second question, before what cannot be taken back. It says again what
/// goes out: the draft above it may show another by now.
pub fn question(answer: &Answer, says: &Says<'_>) -> Card {
    let title = says
        .bot
        .say_with(Word::MayPublish, &[("service", &answer.service)]);
    let text = format!(
        "{}\n\n{}",
        answer.text,
        says.bot.say(Word::PublishedForGood)
    );
    asked(Card::titled(title, text), says)
}

/// The question once more, with what came of it so far.
pub fn asked_again(card: &Card, note: String, says: &Says<'_>) -> Card {
    asked(card.clone().done(), says).noted(note)
}

fn asked(card: Card, says: &Says<'_>) -> Card {
    card.button(says.bot.say(Word::Publish), PUBLISH)
        .button(says.bot.say(Word::Cancel), CANCEL)
}

/// The answer is out.
pub fn published(card: &Card, service: &str, comment: &Comment, says: &Says<'_>) -> Card {
    card.clone()
        .done()
        .noted(says.bot.say_with(Word::Published, &[("service", service)]))
        .link(says.bot.say(Word::OpenPage), comment.url.as_deref())
}

/// The newest draft of an answer to a comment that waits to be looked at.
pub fn waiting(conn: &Connection, comment_id: &str) -> Result<Option<String>> {
    let profile = crate::actions::active_profile_id(conn)?;
    let found = assistant::apply::pending_comments(conn, &profile)?;
    Ok(found
        .into_iter()
        .rfind(|one| {
            matches!(&one.proposal, Proposal::Reply { comment_id: to, .. } if to == comment_id)
        })
        .map(|one| one.message_id))
}

/// Whether "Reply" under a comment leads anywhere: to a draft there is, to one
/// the assistant can write, or to an answer written at the desk.
pub fn is_answerable(conn: &Connection, comment: &Comment, drafts: bool) -> Result<bool> {
    let is_written = comment.source.is_some()
        && comment
            .reply
            .as_deref()
            .is_some_and(|reply| !reply.trim().is_empty());
    Ok(drafts || is_written || waiting(conn, &comment.id)?.is_some())
}

/// Write the answer to its comment, as the window does before it puts one up:
/// whether it stands there now. It does not when the comment was dealt with at
/// the desk meanwhile, or answered in other words.
pub fn keep(conn: &Connection, answer: &Answer) -> Result<bool> {
    let Some(comment) =
        comment::get(conn, &answer.comment)?.filter(|comment| comment.state == comment::OPEN)
    else {
        return Ok(false);
    };
    if let Some(proposal) = &answer.proposal
        && waits(conn, proposal)?
    {
        let chosen = Overrides {
            reply: Some(answer.text.clone()),
            ..Overrides::default()
        };
        apply(conn, proposal, chosen)?;
        return Ok(true);
    }
    Ok(comment.reply.as_deref().map(str::trim) == Some(answer.text.trim()))
}

#[cfg(test)]
mod tests;
