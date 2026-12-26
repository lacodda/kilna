//! The gesture on two works held side by side: which is stronger (ADR 0204).

use rusqlite::Connection;

use super::gesture;
use crate::error::Result;
use crate::pairing::{self, NewPairing};

/// Say which of the two is stronger. Not a line of the journal: twenty of them
/// are one sitting, and the place each work stands at is where it is read.
pub fn answer(conn: &Connection, new: &NewPairing) -> Result<()> {
    gesture(conn, "pairing.answer", |act| {
        act.json("pairing", new)?;
        let minted = act.mint();
        pairing::answer_minted(act, new, &minted)
    })
}
