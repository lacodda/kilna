//! The tools, each a function of its own name, filed by what it is about.
//!
//! A tool reads, or it proposes: nothing here writes a version, a score or a
//! note. The one exception is what happened outside kilna - a release as it
//! went out, the numbers its platform counted - which [`record`] writes as a
//! gesture of kilna's own (ADR 0103). What a client is told about each is in
//! [`super::schema`].

use rusqlite::Connection;
use serde_json::{Map, Value};

use super::Session;
use super::call::{Call, active};
use crate::error::{Error, Result};
use crate::profile;

mod batch;
mod calendar;
mod canon;
mod conception;
mod cover;
mod cuts;
mod discard;
mod lab;
mod media;
mod notes;
mod playlists;
mod profile_document;
mod proposals;
mod record;
mod shorts;
mod space;
mod storyboard;
mod styles;
mod words;
mod works;

pub(super) use space::{PARTS as WORKSPACE_PARTS, style_types};

/// Runs the tool a client named, in the space the call is served from, and
/// gives its answer as the text the client is handed.
pub fn run_tool(
    conn: &Connection,
    session: &Session,
    name: &str,
    args: &Map<String, Value>,
) -> Result<String> {
    // A space another machine holds is served for reading: nothing may be
    // proposed into it or recorded in it. The hold is read at every call, so
    // a space taken by another machine while the session had it open for
    // writing is refused as well, before anything is tried.
    if writes(name)
        && let Some(space) = session.space.as_ref()
        && let Some(holder) = space.read_only_held_by.as_deref()
    {
        return Err(Error::refused("mcp.spaceHeld")
            .param("space", space.name.clone())
            .param("machine", holder));
    }
    super::schema::check(name, args)?;
    let profile = active(conn)?;
    let config = profile::config_for(conn, &profile.id)?;
    let call = Call {
        conn,
        session,
        profile: &profile,
        config: &config,
        args,
    };

    match name {
        "workspace" => space::workspace(&call),
        "guide" => super::skills::guide(&call),
        "catalogue" => works::catalogue(&call),
        "work" => works::work(&call),
        "text" => works::text(&call),
        "texts" => works::texts(&call),
        "scores" => works::scores(&call),
        "calendar" => calendar::calendar(&call),
        "outgoing" => calendar::outgoing(&call),
        "propose_batch_prompts" => calendar::propose_batch_prompts(&call),
        "propose_media" => media::propose_media(&call),
        "quotas" => calendar::quotas(&call),
        "notes" => notes::notes(&call),
        "register" => words::register(&call),
        "scenes" => storyboard::scenes(&call),
        "styles" => styles::styles(&call),
        "propose_style" => styles::propose_style(&call),
        "propose_words" => words::propose_words(&call),
        "search" => space::search(&call),
        "canon" => canon::canon(&call),
        "propose_canon" => canon::propose_canon(&call),
        "propose_version" => works::propose_version(&call),
        "propose_score" => works::propose_score(&call),
        "propose_work" => works::propose_work(&call),
        "propose_discard" => discard::propose_discard(&call),
        "cover" => cover::cover(&call),
        "propose_cover" => cover::propose_cover(&call),
        "propose_short" => shorts::propose_short(&call),
        "brief" => conception::brief(&call),
        "propose_cards" => conception::propose_cards(&call),
        "trials" => lab::trials(&call),
        "propose_trials" => lab::propose_trials(&call),
        "propose_scenes" => storyboard::propose_scenes(&call),
        "propose_release" => calendar::propose_release(&call),
        "playlists" => playlists::playlists(&call),
        "propose_playlists" => playlists::propose_playlists(&call),
        "propose_note" => notes::propose_note(&call),
        "propose_batch" => batch::propose_batch(&call),
        "proposals" => proposals::proposals(&call),
        "profile" => profile_document::profile(&call),
        "propose_profile" => profile_document::propose_profile(&call),
        "record_release" => record::record_release(&call),
        "record_analytics" => record::record_analytics(&call),
        other => Err(Error::refused("mcp.unknownTool").param("name", other)),
    }
}

/// Whether a tool leaves something in the space: a proposal waiting in a
/// chat, or a fact recorded.
fn writes(name: &str) -> bool {
    super::ToolMode::of(name) != super::ToolMode::Reads
}
