//! The tools, each a function of its own name, filed by what it is about.
//!
//! A tool reads, or it proposes: nothing here writes a version, a score or a
//! note. The one exception is what happened outside kilna - a release as it
//! went out, the numbers its platform counted - which [`record`] writes as a
//! gesture of kilna's own (ADR 0103). What a client is told about each is the
//! function beside it, of its name with `_told` after it; [`TOOLS`] is where
//! a tool is put on the server.

use rusqlite::Connection;
use serde_json::{Map, Value};

use super::Session;
use super::call::{Call, active};
use super::schema::Told;
use crate::error::{Error, Result};
use crate::profile;

mod answers;
mod batch;
mod calendar;
mod canon;
mod collections;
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

#[cfg(test)]
pub(super) use space::PARTS as WORKSPACE_PARTS;
pub(super) use space::style_types;

/// A tool of the server: the name a client calls it by, what the client is
/// told of it, and the function that runs it. The one place a tool is put on
/// the server - the list a client is given and the call of a name are both
/// read from here, so neither can know a tool the other does not.
pub(super) struct Tool {
    pub(super) name: &'static str,
    pub(super) told: fn() -> Told,
    run: fn(&Call) -> Result<String>,
}

impl Tool {
    const fn new(name: &'static str, told: fn() -> Told, run: fn(&Call) -> Result<String>) -> Self {
        Self { name, told, run }
    }
}

/// The tools, in the order a session uses them: learn the vocabulary, read,
/// then propose.
pub(super) const TOOLS: &[Tool] = &[
    Tool::new("workspace", space::workspace_told, space::workspace),
    Tool::new("guide", super::skills::guide_told, super::skills::guide),
    Tool::new("catalogue", works::catalogue_told, works::catalogue),
    Tool::new("work", works::work_told, works::work),
    Tool::new(
        "collections",
        collections::collections_told,
        collections::collections,
    ),
    Tool::new("trials", lab::trials_told, lab::trials),
    Tool::new("text", works::text_told, works::text),
    Tool::new("texts", works::texts_told, works::texts),
    Tool::new("scores", works::scores_told, works::scores),
    Tool::new("calendar", calendar::calendar_told, calendar::calendar),
    Tool::new("outgoing", calendar::outgoing_told, calendar::outgoing),
    Tool::new(
        "propose_batch_prompts",
        calendar::propose_batch_prompts_told,
        calendar::propose_batch_prompts,
    ),
    Tool::new(
        "propose_media",
        media::propose_media_told,
        media::propose_media,
    ),
    Tool::new("quotas", calendar::quotas_told, calendar::quotas),
    Tool::new("notes", notes::notes_told, notes::notes),
    Tool::new("register", words::register_told, words::register),
    Tool::new("styles", styles::styles_told, styles::styles),
    Tool::new("channel_dna", styles::channel_dna_told, styles::channel_dna),
    Tool::new("timing", words::timing_told, words::timing),
    Tool::new(
        "propose_words",
        words::propose_words_told,
        words::propose_words,
    ),
    Tool::new(
        "propose_short",
        shorts::propose_short_told,
        shorts::propose_short,
    ),
    Tool::new(
        "propose_style",
        styles::propose_style_told,
        styles::propose_style,
    ),
    Tool::new("scenes", storyboard::scenes_told, storyboard::scenes),
    Tool::new("search", space::search_told, space::search),
    Tool::new(
        "propose_work",
        works::propose_work_told,
        works::propose_work,
    ),
    Tool::new(
        "propose_trials",
        lab::propose_trials_told,
        lab::propose_trials,
    ),
    Tool::new(
        "propose_scenes",
        storyboard::propose_scenes_told,
        storyboard::propose_scenes,
    ),
    Tool::new(
        "propose_release",
        calendar::propose_release_told,
        calendar::propose_release,
    ),
    Tool::new(
        "propose_discard",
        discard::propose_discard_told,
        discard::propose_discard,
    ),
    Tool::new("playlists", playlists::playlists_told, playlists::playlists),
    Tool::new(
        "propose_playlists",
        playlists::propose_playlists_told,
        playlists::propose_playlists,
    ),
    Tool::new("cover", cover::cover_told, cover::cover),
    Tool::new(
        "propose_cover",
        cover::propose_cover_told,
        cover::propose_cover,
    ),
    Tool::new("brief", conception::brief_told, conception::brief),
    Tool::new(
        "propose_cards",
        conception::propose_cards_told,
        conception::propose_cards,
    ),
    Tool::new(
        "propose_version",
        works::propose_version_told,
        works::propose_version,
    ),
    Tool::new(
        "propose_score",
        works::propose_score_told,
        works::propose_score,
    ),
    Tool::new(
        "propose_note",
        notes::propose_note_told,
        notes::propose_note,
    ),
    Tool::new("canon", canon::canon_told, canon::canon),
    Tool::new(
        "propose_canon",
        canon::propose_canon_told,
        canon::propose_canon,
    ),
    Tool::new(
        "propose_batch",
        batch::propose_batch_told,
        batch::propose_batch,
    ),
    Tool::new(
        "profile",
        profile_document::profile_told,
        profile_document::profile,
    ),
    Tool::new(
        "propose_profile",
        profile_document::propose_profile_told,
        profile_document::propose_profile,
    ),
    Tool::new(
        "starred_answers",
        answers::starred_answers_told,
        answers::starred_answers,
    ),
    Tool::new("proposals", proposals::proposals_told, proposals::proposals),
    Tool::new(
        "withdraw_proposal",
        proposals::withdraw_proposal_told,
        proposals::withdraw_proposal,
    ),
    Tool::new(
        "record_release",
        record::record_release_told,
        record::record_release,
    ),
    Tool::new(
        "record_analytics",
        record::record_analytics_told,
        record::record_analytics,
    ),
];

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

    let tool = TOOLS
        .iter()
        .find(|tool| tool.name == name)
        .ok_or_else(|| Error::refused("mcp.unknownTool").param("name", name))?;
    (tool.run)(&call)
}

/// Whether a tool leaves something in the space: a proposal waiting in a
/// chat, or a fact recorded.
fn writes(name: &str) -> bool {
    super::ToolMode::of(name) != super::ToolMode::Reads
}
