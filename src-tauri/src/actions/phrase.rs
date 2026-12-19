//! Gestures on the tags the owner's texts say that the dictionary lacks.

use rusqlite::Connection;

use super::gesture;
use crate::error::Result;
use crate::phrase::aside;

/// These are not phrases for the dictionary: one gesture however many were
/// ticked, so one undo brings them all back.
pub fn set_aside(conn: &Connection, composition: &str, phrases: &[String]) -> Result<()> {
    gesture(conn, "phrase.setAside", |act| {
        act.param("composition", composition);
        act.json("phrases", &phrases)?;
        act.stamped();
        aside::set_at(act, act.profile_id(), composition, phrases, act.at())
    })
}

/// They are, after all.
pub fn bring_back(conn: &Connection, composition: &str, phrases: &[String]) -> Result<()> {
    gesture(conn, "phrase.bringBack", |act| {
        act.param("composition", composition);
        act.json("phrases", &phrases)?;
        aside::bring_back(act, act.profile_id(), composition, phrases)
    })
}
