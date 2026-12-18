//! Gestures on the audience's comments and the replies to them.

use rusqlite::Connection;

use super::gesture;
use crate::comment::{self, Comment, CommentPatch, NewComment};
use crate::error::{Error, Result};

pub fn create(conn: &Connection, new: NewComment) -> Result<Comment> {
    gesture(conn, "comment.create", |act| {
        act.json("comment", &new)?;
        let minted = act.mint();
        comment::create_minted(act, act.profile_id(), new, minted)
    })
}

pub fn update(conn: &Connection, id: &str, patch: CommentPatch) -> Result<Comment> {
    gesture(conn, "comment.update", |act| {
        let before = comment::get(act, id)?;
        act.param("id", id);
        act.json("patch", &patch)?;
        act.before(before.as_ref(), &patch)?;
        act.stamped();
        comment::update_at(act, id, patch, act.at())
    })
}

/// Write a comment's reply: an edit with what stood there before, so it can
/// be taken back.
pub fn reply(conn: &Connection, id: &str, text: &str) -> Result<Comment> {
    comment::get(conn, id)?.ok_or_else(|| Error::not_found("comment", id))?;
    update(
        conn,
        id,
        CommentPatch {
            reply: Some(Some(text.to_owned())),
            ..CommentPatch::default()
        },
    )
}

/// A thread a publishing plugin read off its platform, as kilna keeps it
/// (v0.228, ADR 0127).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReadThread {
    /// The thread, by the platform's own id.
    pub remote_id: String,
    /// The work of the release it was written under.
    pub work_id: Option<String>,
    pub author: Option<String>,
    pub body: String,
    /// The day it was written, `YYYY-MM-DD`.
    pub day: Option<String>,
    pub url: Option<String>,
    /// The channel's own answer there.
    pub reply: Option<String>,
    /// The word it is filed under: the channel it was written on.
    pub channel: String,
    /// Its day is a reckoning, not the platform's record.
    pub rough: bool,
}

/// What a read of a platform's comments changed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Heard {
    /// Threads met for the first time, each now a comment.
    pub new: u32,
    /// Comments that waited here and were answered there meanwhile.
    pub answered: u32,
    /// Comments whose words changed there: the viewer's, or the channel's
    /// answer.
    pub edited: u32,
    /// Comments typed or pasted in before, found to be threads there and
    /// tied to them, rather than kept twice.
    pub linked: u32,
}

/// Keep what `source` read of its platform's comments, each filed under its
/// channel, in one unit: one undo takes the whole read back.
///
/// A thread not met before becomes a comment - posted when the channel
/// answered it there - unless one comment typed or pasted in before says
/// its words under its work: that one is tied to it, and takes the
/// platform's words, and its day unless the platform's is a reckoning and
/// the person gave one (v0.229). One met before takes what changed there: the
/// answer the channel gave it, words the viewer edited. A comment the
/// person archived is left as it is: it was set aside here, whatever
/// happens there.
pub fn keep_threads(conn: &Connection, source: &str, threads: &[ReadThread]) -> Result<Heard> {
    crate::db::unit::named(conn, "keepThreads", |conn| {
        let profile_id = super::active_profile_id(conn)?;
        let mut heard = Heard::default();
        for thread in threads {
            let reply = thread
                .reply
                .as_deref()
                .map(str::trim)
                .filter(|reply| !reply.is_empty());
            let Some(kept) = comment::by_remote(conn, &profile_id, source, &thread.remote_id)?
            else {
                let like = comment::pasted_like(
                    conn,
                    &profile_id,
                    &thread.body,
                    thread.work_id.as_deref(),
                )?;
                if let [pasted] = like.as_slice() {
                    let mut patch = CommentPatch {
                        source: Some(Some(source.to_owned())),
                        remote_id: Some(Some(thread.remote_id.clone())),
                        url: Some(thread.url.clone()),
                        ..CommentPatch::default()
                    };
                    if pasted.body != thread.body {
                        patch.body = Some(thread.body.clone());
                    }
                    // A page's "3 weeks ago" is no better than the day the
                    // person gave it from a screenshot.
                    let reckoned = thread.rough && pasted.commented_on.is_some();
                    if thread.day.is_some() && thread.day != pasted.commented_on && !reckoned {
                        patch.commented_on = Some(thread.day.clone());
                    }
                    if pasted.work_id.is_none() && thread.work_id.is_some() {
                        patch.work_id = Some(thread.work_id.clone());
                    }
                    if let (Some(reply), true) = (reply, pasted.state == comment::OPEN) {
                        patch.reply = Some(Some(reply.to_owned()));
                        patch.state = Some(comment::POSTED.to_owned());
                    }
                    update(conn, &pasted.id, patch)?;
                    heard.linked += 1;
                    continue;
                }
                create(
                    conn,
                    NewComment {
                        channel: thread.channel.clone(),
                        body: thread.body.clone(),
                        work_id: thread.work_id.clone(),
                        author: thread.author.clone(),
                        reply: reply.map(str::to_owned),
                        commented_on: thread.day.clone(),
                        state: Some(
                            if reply.is_some() {
                                comment::POSTED
                            } else {
                                comment::OPEN
                            }
                            .to_owned(),
                        ),
                        source: Some(source.to_owned()),
                        remote_id: Some(thread.remote_id.clone()),
                        url: thread.url.clone(),
                    },
                )?;
                heard.new += 1;
                continue;
            };
            if kept.state == comment::ARCHIVED {
                continue;
            }
            let mut patch = CommentPatch::default();
            if !same_words(&kept.body, &thread.body) {
                patch.body = Some(thread.body.clone());
            }
            let answered = match reply {
                Some(reply) if kept.state == comment::OPEN => {
                    patch.reply = Some(Some(reply.to_owned()));
                    patch.state = Some(comment::POSTED.to_owned());
                    true
                }
                Some(reply) if !same_words(kept.reply.as_deref().unwrap_or(""), reply) => {
                    patch.reply = Some(Some(reply.to_owned()));
                    false
                }
                _ => false,
            };
            if patch.body.is_none() && patch.reply.is_none() {
                continue;
            }
            update(conn, &kept.id, patch)?;
            if answered {
                heard.answered += 1;
            } else {
                heard.edited += 1;
            }
        }
        Ok(heard)
    })
}

/// Whether two texts say the same, whatever spaces and line ends a
/// platform puts between their words.
fn same_words(a: &str, b: &str) -> bool {
    a.split_whitespace().eq(b.split_whitespace())
}
