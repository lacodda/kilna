//! Gestures on the tags the owner's texts say that the dictionary lacks.

use rusqlite::Connection;

use super::gesture;
use crate::error::Result;
use crate::phrase::{aside, dna};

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

/// These are no longer what the channel sounds like. Only the ones that were
/// still in it are recorded, so an undo returns no phrase taken out before.
pub fn take_out_of_dna(conn: &Connection, composition: &str, phrases: &[String]) -> Result<()> {
    gesture(conn, "phrase.dnaOut", |act| {
        act.param("composition", composition);
        act.stamped();
        let taken = dna::take_out_at(act, act.profile_id(), composition, phrases, act.at())?;
        if taken.is_empty() {
            act.unchanged();
        }
        act.json("phrases", &taken)
    })
}

/// They are, after all.
pub fn bring_back_to_dna(conn: &Connection, composition: &str, phrases: &[String]) -> Result<()> {
    gesture(conn, "phrase.dnaBack", |act| {
        act.param("composition", composition);
        let back = dna::bring_back(act, act.profile_id(), composition, phrases)?;
        if back.is_empty() {
            act.unchanged();
        }
        act.json("phrases", &back)
    })
}
