//! The window's side of the backend: one Tauri command per thing the window
//! asks for, grouped by what it is about.
//!
//! A command is an adapter. It takes the workspace's connection and hands the
//! request to a read in the domain or to a gesture in [`crate::actions`] -
//! it does not write a row, record an operation or journal a line itself, and
//! `tests/operation_coverage.rs` holds it to that. Until v0.83 the commands
//! were one file of 4,400 lines in the order they were written, each carrying
//! its own copy of the gesture's ceremony (ADR 0040).

pub mod activity;
pub mod analytics;
pub mod assets;
pub mod assistant;
pub mod audience;
pub mod availability;
pub mod background;
pub mod boards;
pub mod calibration;
pub mod canon;
pub mod channel_playlists;
pub mod checks;
pub mod cloud;
pub mod cloud_copies;
pub mod cloud_pictures;
pub mod collections;
pub mod comments;
pub mod cuts;
pub mod data;
mod desk;
pub mod diagnostics;
pub mod finds;
pub mod focus;
pub mod folders;
pub mod ideas;
pub mod journal;
pub mod links;
pub mod margin;
pub mod matcher;
pub mod messages;
pub mod mixtapes;
pub mod notes;
pub mod notices;
pub mod numbers;
pub mod packs;
pub mod pairing;
pub mod pictures;
pub mod pins;
pub mod playlists;
pub mod plugins;
pub mod profiles;
pub mod publish;
pub mod receiver;
pub mod refusal;
pub mod register;
pub mod releases;
pub mod scenes;
pub mod scores;
pub mod search;
pub mod self_update;
pub mod spaces;
pub mod studio;
pub mod styles;
pub mod telegram;
pub mod time_off;
pub mod trash;
pub mod trials;
pub mod types;
pub mod updates;
pub mod upkeep;
pub mod versions;
pub mod work_plans;
pub mod works;
pub mod workspace;

use crate::error::Result;

/// The id of the active profile: what every read of the workspace is scoped
/// to, so the window never carries a profile id and a request cannot land in
/// the wrong profile.
fn active(conn: &rusqlite::Connection) -> Result<String> {
    crate::actions::active_profile_id(conn)
}
