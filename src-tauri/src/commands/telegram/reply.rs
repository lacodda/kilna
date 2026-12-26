//! An answer to a comment from the phone, where it needs more than a space: the
//! plugin that puts it up, and the assistant that drafts it (ADR 0307). How it
//! reads is [`crate::telegram::reply`]'s.

use std::collections::BTreeSet;
use std::sync::{Mutex, PoisonError};

use kilna_bot::bot::Bot;
use kilna_bot::desk::{Card, Turn};
use kilna_bot::words::Word;
use tauri::{AppHandle, Manager};

use super::{Done, Hand};
use crate::assistant;
use crate::commands::{comments, desk, plugins};
use crate::comment::{self, Comment};
use crate::error::{Error, Result};
use crate::notices::Notice;
use crate::plugin::publish;
use crate::state::AppState;
use crate::telegram::feed::About;
use crate::telegram::proposal::{self, Answered, Asked as Proposed, UNDO};
use crate::telegram::reply::{self, ASK, Answer, CANCEL, Drafts, NEXT, PUBLISH};
use crate::telegram::words::Says;
use crate::tray;

/// The comments a draft was asked for from the phone, each with its space. Not
/// kept: a run ends with the program, and a draft with it.
pub(super) type Asked = Mutex<BTreeSet<(String, String)>>;

/// What answering a comment needs of the world outside a space.
pub(super) trait Outside {
    /// The platform that what `source` read is answered on, by its name.
    fn service(&self, space: &str, source: &str) -> Result<String>;
    /// Have an answer to a comment of the open space drafted.
    fn draft(&self, comment: &str) -> Result<()>;
    fn is_drafting(&self, comment: &str) -> bool;
    /// Put the answer written to a comment up, and mark it.
    fn post(&self, space: &str, comment: &str) -> Result<Comment>;
}

/// The world itself.
pub(super) struct World<'a>(pub &'a AppHandle);

impl World<'_> {
    fn action(&self) -> Result<String> {
        assistant::task::reply_action(&self.0.state::<AppState>().conn())?
            .ok_or_else(|| Error::refused("task.noReplyAction"))
    }
}

impl Outside for World<'_> {
    fn service(&self, space: &str, source: &str) -> Result<String> {
        let state = self.0.state::<AppState>();
        comments::answerer(state.inner(), space, source).map(|found| found.service)
    }

    fn draft(&self, comment: &str) -> Result<()> {
        let locale = self.0.state::<tray::Words>().language();
        let state = self.0.state::<AppState>();
        let action = self.action()?;
        crate::commands::assistant::draft_reply(
            self.0,
            state.inner(),
            comment,
            &action,
            Some(&locale),
        )
        .map(drop)
    }

    fn is_drafting(&self, comment: &str) -> bool {
        self.action().is_ok_and(|action| {
            let key = assistant::task::comment_key(&action, comment);
            self.0.state::<AppState>().runs().task_running(&key)
        })
    }

    fn post(&self, space: &str, comment: &str) -> Result<Comment> {
        let locale = self.0.state::<tray::Words>().language();
        let state = self.0.state::<AppState>();
        let run = uuid::Uuid::new_v4().to_string();
        comments::post(
            state.inner(),
            space,
            comment,
            Some(&locale),
            |path, payload| plugins::followed_raw(self.0, &run, path, publish::REPLYING, payload),
        )
    }
}

impl Hand<'_> {
    /// The platform a comment can be answered on from here, if there is one.
    fn service(&self, space: &str, comment: &Comment) -> Result<Option<String>> {
        match comment.source.as_deref() {
            Some(source) => self.outside.service(space, source).map(Some),
            None => Ok(None),
        }
    }

    /// The name of a space, when there is more than one to tell apart.
    fn space_name(&self, space: &str) -> Result<Option<String>> {
        Ok(super::space_names(self.state)?.remove(space))
    }

    /// A draft as it is read on the phone, none when a proposal is of
    /// something else.
    fn draft(&self, asked: &Proposed) -> Result<Option<Card>> {
        let drafts = Drafts::of(&*desk::to_read(self.state, &asked.space)?, &asked.message)?;
        let Some(drafts) = drafts else {
            return Ok(None);
        };
        // A plugin that is off takes nothing out, and the draft can be kept
        // all the same.
        let service = self
            .service(&asked.space, &drafts.comment)
            .unwrap_or_default();
        let space = self.space_name(&asked.space)?;
        let card = reply::card(
            &drafts,
            asked.variant,
            service.as_deref(),
            &self.says,
            space.as_deref(),
        );
        Ok(Some(card.about(About::Proposal(asked.clone()).value())))
    }

    fn answered(&self, card: &Card) -> Turn {
        let word = self.says.bot.say(Word::AnsweredAtTheDesk);
        Turn::reads(card.clone().done().noted(word))
    }
}

/// The card of a proposal told of just now, with where its answer can go out;
/// none when it is no answer to a comment.
pub(super) fn draft_told(hand: &Hand<'_>, card: &Card) -> Result<Option<Card>> {
    match About::read(&card.about) {
        Some(About::Proposal(asked)) => hand.draft(&asked),
        _ => Ok(None),
    }
}

/// "Reply" under a comment: the draft there is, the answer written at the desk,
/// or a draft begun now.
pub(super) fn ask(hand: &Hand<'_>, card: &Card, space: &str, id: &str) -> Result<Turn> {
    let bot = hand.says.bot;
    let (comment, waiting) = {
        let conn = desk::to_read(hand.state, space)?;
        (comment::get(&conn, id)?, reply::waiting(&conn, id)?)
    };
    let Some(comment) = comment.filter(|comment| comment.state == comment::OPEN) else {
        return Ok(hand.answered(card));
    };
    if let Some(message) = waiting {
        let asked = Proposed {
            space: space.to_owned(),
            message,
            answered: None,
            variant: 0,
        };
        if let Some(card) = hand.draft(&asked)? {
            return Ok(Turn::also(card));
        }
    }
    let name = hand.space_name(space)?;
    let written = comment.reply.as_deref().map(str::trim).unwrap_or_default();
    if !written.is_empty()
        && let Some(service) = hand.service(space, &comment)?
    {
        let card = reply::written_card(&comment, written, &service, &hand.says, name.as_deref());
        let answer = Answer {
            space: space.to_owned(),
            comment: comment.id.clone(),
            text: written.to_owned(),
            service,
            proposal: None,
            draft: None,
        };
        return Ok(Turn::also(card.about(About::Reply(answer).value())));
    }
    if hand.state.space_id() != space {
        let name = name.unwrap_or_default();
        let told = bot.say_with(Word::DraftedInTheOpenSpace, &[("space", &name)]);
        return Ok(Turn::told(told));
    }
    match hand.outside.draft(id) {
        Ok(()) | Err(Error::AlreadyRunning) => {
            hand.asked
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert((space.to_owned(), id.to_owned()));
            Ok(Turn::told(bot.say(Word::Drafting)))
        }
        Err(cause) => Err(cause),
    }
}

/// A button under a draft that is the draft's own; none when it is one any
/// proposal has.
pub(super) fn choose(
    hand: &Hand<'_>,
    message: i64,
    card: &Card,
    asked: &Proposed,
    key: &str,
) -> Result<Option<Turn>> {
    let is_taken_up = key == UNDO && asked.answered == Some(Answered::Rejected);
    if !(matches!(key, NEXT | ASK) || is_taken_up) {
        return Ok(None);
    }
    let (drafts, waits) = {
        let conn = desk::to_read(hand.state, &asked.space)?;
        (
            Drafts::of(&conn, &asked.message)?,
            proposal::stands(&conn, &asked.message)?,
        )
    };
    let Some(drafts) = drafts else {
        return Ok(None);
    };
    if is_taken_up {
        assistant::apply::take_up_again(
            &*desk::to_write(hand.state, &asked.space)?,
            &asked.message,
        )?;
        let asked = Proposed {
            answered: None,
            ..asked.clone()
        };
        return Ok(hand.draft(&asked)?.map(Turn::reads));
    }
    if !waits {
        return Ok(Some(hand.answered(card)));
    }
    if key == NEXT {
        let asked = Proposed {
            variant: drafts.after(asked.variant),
            ..asked.clone()
        };
        return Ok(hand.draft(&asked)?.map(Turn::reads));
    }
    let Some(service) = hand.service(&asked.space, &drafts.comment)? else {
        return Ok(None);
    };
    let answer = Answer {
        space: asked.space.clone(),
        comment: drafts.comment.id.clone(),
        text: drafts.text(asked.variant).to_owned(),
        service,
        proposal: Some(asked.message.clone()),
        draft: Some(message),
    };
    Ok(Some(question(&answer, &hand.says)))
}

fn question(answer: &Answer, says: &Says<'_>) -> Turn {
    let card = reply::question(answer, says);
    Turn::also(card.about(About::Reply(answer.clone()).value()))
}

/// A button under an answer that may go out: the first asks, and only the
/// second, in a message of its own, publishes.
pub(super) fn confirm(
    hand: &Hand<'_>,
    message: i64,
    card: &Card,
    answer: Answer,
    key: &str,
) -> Result<Done> {
    let bot = hand.says.bot;
    let is_open = || -> Result<bool> {
        let conn = desk::to_read(hand.state, &answer.space)?;
        Ok(comment::get(&conn, &answer.comment)?.is_some_and(|one| one.state == comment::OPEN))
    };
    let turn = match key {
        CANCEL => Turn::reads(card.clone().done().noted(bot.say(Word::Cancelled))),
        ASK | PUBLISH if !is_open()? => hand.answered(card),
        ASK => {
            let answer = Answer {
                draft: Some(message),
                ..answer
            };
            question(&answer, &hand.says)
        }
        PUBLISH => Turn::reads(card.clone().noted(bot.say(Word::Publishing)).going()),
        _ => Turn::told(bot.say(Word::PastButton)),
    };
    Ok(turn.into())
}

/// How the messages about a publication read once it ended.
pub(super) struct Ended {
    /// The question's own.
    card: Card,
    /// The draft it was asked under, by its number, and what is said of it.
    draft: Option<(i64, String)>,
}

impl Ended {
    pub(super) fn tell(self, bot: &Bot, message: i64) -> Result<()> {
        bot.settle(message, &self.card)?;
        if let Some((draft, note)) = self.draft
            && let Some(card) = bot.card(draft)?
        {
            bot.settle(draft, &card.done().noted(note))?;
        }
        Ok(())
    }
}

/// Publish the answer a message says is being published: as the window does,
/// by the same action, with the same checks, into the same history.
pub(super) fn publish(hand: &Hand<'_>, card: &Card) -> Ended {
    let says = &hand.says;
    let of = |card: Card| Ended { card, draft: None };
    let Some(About::Reply(answer)) = About::read(&card.about) else {
        return of(card.clone().done());
    };
    let kept =
        desk::to_write(hand.state, &answer.space).and_then(|conn| reply::keep(&conn, &answer));
    let done = match kept {
        Ok(true) => hand.outside.post(&answer.space, &answer.comment).map(Some),
        Ok(false) => Ok(None),
        Err(cause) => Err(cause),
    };
    match done {
        Ok(Some(comment)) => {
            let word = says
                .bot
                .say_with(Word::Published, &[("service", &answer.service)]);
            Ended {
                card: reply::published(card, &answer.service, &comment, says),
                draft: answer.draft.map(|draft| (draft, word)),
            }
        }
        Ok(None) => of(card
            .clone()
            .done()
            .noted(says.bot.say(Word::AnsweredAtTheDesk))),
        Err(cause) => {
            crate::log::warn("telegram", &format!("an answer was not published: {cause}"));
            let why = says.reason(&cause);
            // It is out: there is nothing to press a second time.
            if comments::is_unmarked(&cause) {
                return of(card.clone().done().noted(why));
            }
            let note = says.bot.say_with(Word::NotPublished, &[("why", &why)]);
            of(reply::asked_again(card, note, says))
        }
    }
}

/// How a publication reads that the end of kilna cut off. What is known by now
/// is said; else it may be asked for again, after a look at the page.
pub(super) fn cut_off(state: &AppState, card: &Card, says: &Says<'_>) -> Card {
    let Some(About::Reply(answer)) = About::read(&card.about) else {
        return card.clone().done();
    };
    let comment = desk::to_read(state, &answer.space)
        .and_then(|conn| comment::get(&conn, &answer.comment))
        .ok()
        .flatten();
    match comment {
        Some(comment) if comment.state == comment::POSTED => {
            reply::published(card, &answer.service, &comment, says)
        }
        comment => reply::asked_again(card, says.bot.say(Word::PublishCutOff), says).link(
            says.bot.say(Word::OpenPage),
            comment.as_ref().and_then(|comment| comment.url.as_deref()),
        ),
    }
}

/// Bring the phone the drafts it asked for, or say that there will be none.
/// They are answers: the quiet hours do not hold them, nor what the phone is
/// sent unasked.
pub(super) fn tell_asked(hand: &Hand<'_>, bot: &Bot, found: &[Notice]) -> Result<()> {
    let asked = hand
        .asked
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    for one in asked {
        let (space, comment) = &one;
        // Asked before the draft is looked for: a run that ended has written
        // whatever it was to write.
        let is_drafting = hand.outside.is_drafting(comment);
        let drafted = reply::waiting(&*desk::to_read(hand.state, space)?, comment)?;
        match drafted {
            Some(message) => {
                let Some(notice) = found
                    .iter()
                    .find(|notice| notice.message_id.as_deref() == Some(&message))
                else {
                    // It came after the bell was read: next time.
                    continue;
                };
                let asked = Proposed {
                    space: space.clone(),
                    message,
                    answered: None,
                    variant: 0,
                };
                if let Some(card) = hand.draft(&asked)? {
                    bot.answer_new(&[(&notice.id, &notice.at)], &card)?;
                }
            }
            None if is_drafting => continue,
            None => {
                bot.answer(&Card::text(hand.says.bot.say(Word::NotDrafted)))?;
            }
        }
        hand.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&one);
    }
    Ok(())
}
