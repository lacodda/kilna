//! Gestures on the mixtapes: keeping a queue, putting another in its place,
//! renaming one, letting one go.

use rusqlite::Connection;

use super::gesture;
use crate::error::{Error, Result};
use crate::journal::Record;
use crate::mixtape::{self, Mixtape, MixtapePatch, NewMixtape};

/// Keep a list under a name.
pub fn create(conn: &Connection, new: NewMixtape) -> Result<Mixtape> {
    gesture(conn, "mixtape.create", |act| {
        act.json("mixtape", &new)?;
        let minted = act.mint();
        let created = mixtape::create_minted(act, act.profile_id(), new, minted)?;
        act.param("title", created.name.clone());
        act.journal(Record::new("mixtape.created").param("title", created.name.clone()));
        Ok(created)
    })
}

/// Rename one, or put another list in its place.
pub fn update(conn: &Connection, id: &str, patch: MixtapePatch) -> Result<Mixtape> {
    gesture(conn, "mixtape.update", |act| {
        let before = mixtape::get(act, id)?.ok_or_else(|| Error::not_found("mixtape", id))?;
        act.param("id", id);
        act.param("title", before.name.clone());
        act.json("patch", &patch)?;
        act.before(Some(&before), &patch)?;
        act.stamped();
        let after = mixtape::update_at(act, id, patch, act.at())?;
        if after == before {
            act.unchanged();
        } else {
            act.journal(Record::new("mixtape.changed").param("title", after.name.clone()));
        }
        Ok(after)
    })
}

/// Let one go. The row goes outright; the log keeps a copy for the undo.
pub fn delete(conn: &Connection, id: &str) -> Result<()> {
    gesture(conn, "mixtape.delete", |act| {
        let before = mixtape::get(act, id)?.ok_or_else(|| Error::not_found("mixtape", id))?;
        act.param("id", id);
        act.param("title", before.name.clone());
        act.json("before", &before)?;
        mixtape::delete(act, id)?;
        act.journal(Record::new("mixtape.deleted").param("title", before.name.clone()));
        Ok(())
    })
}
