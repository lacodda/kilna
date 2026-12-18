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
}

/// Keep what `source` read of its platform's comments, filed under
/// `channel`, in one unit: one undo takes the whole read back.
///
/// A thread not met before becomes a comment - posted when the channel
/// answered it there. One met before takes what changed there: the answer
/// the channel gave it, words the viewer edited. A comment the person
/// archived is left as it is: it was set aside here, whatever happens there.
pub fn keep_threads(
    conn: &Connection,
    source: &str,
    channel: &str,
    threads: &[ReadThread],
) -> Result<Heard> {
    crate::db::unit::atomically(conn, |conn| {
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
                create(
                    conn,
                    NewComment {
                        channel: channel.to_owned(),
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
