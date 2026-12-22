//! A space to work on, open in the window or not (v1.14).
//!
//! What a plugin takes a minute over must not hold a space while it runs, and
//! must not lose what it read because the window went to another space
//! meanwhile. So a command that runs one names its space, reads from it, lets
//! it go, and comes back to the same space to keep what came.

use std::ops::Deref;
use std::sync::MutexGuard;

use rusqlite::Connection;

use crate::error::{Error, Result};
use crate::space::{self, registry};
use crate::state::{self, AppState, Visit};

/// A space's database at hand, however it was come by.
pub(super) enum Desk<'a> {
    /// The open space's: the window's own connection.
    Window(MutexGuard<'a, Connection>),
    /// Another's, as it stands, for reading.
    Peek(Connection),
    /// Another's, held while it is written to.
    Visit(Visit),
}

impl Deref for Desk<'_> {
    type Target = Connection;

    fn deref(&self) -> &Connection {
        match self {
            Self::Window(conn) => conn,
            Self::Peek(conn) => conn,
            Self::Visit(visit) => visit.conn(),
        }
    }
}

/// The window's connection, when `space` is the one it shows.
fn window<'a>(state: &'a AppState, space: &str) -> Option<Desk<'a>> {
    let conn = state.conn();
    // Asked once the connection is held: the space cannot change under it.
    (state.space_id() == space).then_some(Desk::Window(conn))
}

/// `space`, for reading.
pub(super) fn to_read<'a>(state: &'a AppState, space: &str) -> Result<Desk<'a>> {
    if let Some(desk) = window(state, space) {
        return Ok(desk);
    }
    let found = registry::get(&state.app(), state.app_dir(), space, None)?;
    space::peek(&found)
        .map(Desk::Peek)
        .ok_or_else(|| Error::refused("space.unreachable").param("path", found.path))
}

/// `space`, for writing: refused while another machine holds it.
pub(super) fn to_write<'a>(state: &'a AppState, space: &str) -> Result<Desk<'a>> {
    if let Some(desk) = window(state, space) {
        super::publish::writable(state)?;
        return Ok(desk);
    }
    let folder = registry::folder(&state.app(), state.app_dir(), space)?;
    state::visit(&folder)?
        .map(Desk::Visit)
        .ok_or_else(|| Error::refused("space.readOnly"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::space::NewSpace;

    fn another(state: &AppState, dir: &std::path::Path) -> String {
        let new = NewSpace {
            name: "Second".into(),
            kind: "novel".into(),
            colour: None,
            mark: None,
            type_id: None,
        };
        space::create(&state.app(), dir, &new, None).unwrap().id
    }

    fn kind(conn: &Connection) -> String {
        crate::profile::active(conn).unwrap().unwrap().key
    }

    #[test]
    fn a_space_is_come_by_whether_the_window_shows_it_or_not() {
        let dir = tempfile::tempdir().unwrap();
        let state = AppState::start(dir.path(), None).unwrap();
        let (open, second) = (state.space_id(), another(&state, dir.path()));

        assert!(matches!(to_read(&state, &open).unwrap(), Desk::Window(_)));
        assert!(matches!(to_write(&state, &open).unwrap(), Desk::Window(_)));
        assert_eq!(kind(&to_read(&state, &second).unwrap()), "novel");
        assert_eq!(kind(&to_write(&state, &second).unwrap()), "novel");
        assert!(to_read(&state, "no-such-space").is_err());
    }

    /// A plugin reads for a minute, and the window goes elsewhere meanwhile:
    /// what came is kept where it was asked for.
    #[test]
    fn what_was_read_for_a_space_is_written_there_after_the_window_left_it() {
        let dir = tempfile::tempdir().unwrap();
        let state = AppState::start(dir.path(), None).unwrap();
        let (first, second) = (state.space_id(), another(&state, dir.path()));
        state.switch(&second).unwrap();

        crate::plugin::settings::set_enabled(
            &to_write(&state, &first).unwrap(),
            "kilna-plugin-test",
            false,
        )
        .unwrap();

        let enabled = |space: &str| {
            crate::plugin::settings::kept(&to_read(&state, space).unwrap(), "kilna-plugin-test")
                .unwrap()
                .enabled
        };
        assert!(!enabled(&first));
        assert!(enabled(&second), "the open one was not touched");
    }
}
