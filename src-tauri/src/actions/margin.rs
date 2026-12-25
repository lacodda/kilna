//! Gestures on the notes in a version's margin: writing one, saying it
//! otherwise, dealing with it, letting it go.

use rusqlite::Connection;

use super::gesture;
use crate::error::{Error, Result};
use crate::journal::Record;
use crate::margin::{self, MarginNote, MarginNotePatch, NewMarginNote};

/// Note something at lines of a version.
pub fn create(conn: &Connection, new: NewMarginNote) -> Result<MarginNote> {
    gesture(conn, "marginNote.create", |act| {
        act.json("note", &new)?;
        let minted = act.mint();
        let created = margin::create_minted(act, &new, &minted)?;
        act.param("title", act.title_of(&created.work_id));
        act.journal(
            Record::new("marginNote.created")
                .param("title", act.title_of(&created.work_id))
                .param("revision", created.revision)
                .about("work", created.work_id.clone()),
        );
        Ok(created)
    })
}

/// Say it otherwise, deal with it, or open it again.
pub fn update(conn: &Connection, id: &str, patch: MarginNotePatch) -> Result<MarginNote> {
    gesture(conn, "marginNote.update", |act| {
        let before = margin::get(act, id)?.ok_or_else(|| Error::not_found("margin_note", id))?;
        act.param("id", id);
        act.param("title", act.title_of(&before.work_id));
        act.json("patch", &patch)?;
        act.before(Some(&before), &patch)?;
        act.stamped();
        let after = margin::update_at(act, id, &patch, act.at())?;
        if after == before {
            act.unchanged();
        } else if before.done_at.is_none() && after.done_at.is_some() {
            act.journal(
                Record::new("marginNote.done")
                    .param("title", act.title_of(&after.work_id))
                    .about("work", after.work_id.clone()),
            );
        }
        Ok(after)
    })
}

/// Let one go. The row goes outright; the log keeps a copy for the undo.
pub fn delete(conn: &Connection, id: &str) -> Result<()> {
    gesture(conn, "marginNote.delete", |act| {
        let before = margin::get(act, id)?.ok_or_else(|| Error::not_found("margin_note", id))?;
        act.param("id", id);
        act.param("title", act.title_of(&before.work_id));
        act.json("before", &before)?;
        margin::delete(act, id)?;
        act.journal(
            Record::new("marginNote.deleted")
                .param("title", act.title_of(&before.work_id))
                .about("work", before.work_id.clone()),
        );
        Ok(())
    })
}
