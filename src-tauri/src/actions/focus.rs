//! Gestures on the focus board: dismissed findings and the notes pinned to
//! the board.

use rusqlite::Connection;

use super::gesture;
use crate::error::Result;
use crate::focus::{self, Dismissal, DismissalKey, FocusNote, FocusNotePatch, NewFocusNote};

pub fn dismiss(conn: &Connection, key: &DismissalKey) -> Result<Dismissal> {
    gesture(conn, "finding.dismiss", |act| {
        act.json("key", key)?;
        act.stamped();
        focus::dismiss_at(act, act.profile_id(), key, act.at())
    })
}

pub fn restore(conn: &Connection, key: &DismissalKey) -> Result<()> {
    gesture(conn, "finding.restore", |act| {
        act.json("key", key)?;
        focus::restore(act, act.profile_id(), key)
    })
}

pub fn create_note(conn: &Connection, new: NewFocusNote) -> Result<FocusNote> {
    gesture(conn, "focusNote.create", |act| {
        act.json("note", &new)?;
        let minted = act.mint();
        focus::add_note_minted(act, act.profile_id(), new, minted)
    })
}

pub fn update_note(conn: &Connection, id: &str, patch: FocusNotePatch) -> Result<FocusNote> {
    gesture(conn, "focusNote.update", |act| {
        let before = focus::get_note(act, id)?;
        act.param("id", id);
        act.json("patch", &patch)?;
        let mut held = crate::reversal::before_of(before.as_ref(), &patch)?;
        // The row says when it was pinned, the patch whether.
        if patch.pinned.is_some()
            && let Some(held) = held.as_object_mut()
        {
            let pinned = before.as_ref().is_some_and(|note| note.pinned_at.is_some());
            held.insert("pinned".into(), pinned.into());
        }
        act.param("before", held);
        act.stamped();
        focus::update_note_at(act, id, patch, act.at())
    })
}

pub fn reorder_notes(conn: &Connection, order: &[String]) -> Result<()> {
    gesture(conn, "focusNote.reorder", |act| {
        act.json("order", &order)?;
        let before: Vec<String> = focus::notes_in_order(act, act.profile_id())?;
        act.json("before", &before)?;
        focus::reorder_notes(act, act.profile_id(), order)
    })
}

/// Rub a line off the board: into the trash, as anything else a person wrote
/// (v1.9.2). Until then it went for good, and with it the undo of everything
/// done before.
pub fn delete_note(conn: &Connection, id: &str) -> Result<String> {
    super::trash::discard(conn, crate::trash::Entity::FocusNote, id)
}
