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

/// The tools, in the order a session uses them: learn the vocabulary, read,
/// then propose.
pub(super) const TOOLS: &[Tool] = &[
    Tool {
        name: "workspace",
        told: space::workspace_told,
        run: space::workspace,
    },
    Tool {
        name: "guide",
        told: super::skills::guide_told,
        run: super::skills::guide,
    },
    Tool {
        name: "catalogue",
        told: works::catalogue_told,
        run: works::catalogue,
    },
    Tool {
        name: "work",
        told: works::work_told,
        run: works::work,
    },
    Tool {
        name: "trials",
        told: lab::trials_told,
        run: lab::trials,
    },
    Tool {
        name: "text",
        told: works::text_told,
        run: works::text,
    },
    Tool {
        name: "texts",
        told: works::texts_told,
        run: works::texts,
    },
    Tool {
        name: "scores",
        told: works::scores_told,
        run: works::scores,
    },
    Tool {
        name: "calendar",
        told: calendar::calendar_told,
        run: calendar::calendar,
    },
    Tool {
        name: "outgoing",
        told: calendar::outgoing_told,
        run: calendar::outgoing,
    },
    Tool {
        name: "propose_batch_prompts",
        told: calendar::propose_batch_prompts_told,
        run: calendar::propose_batch_prompts,
    },
    Tool {
        name: "propose_media",
        told: media::propose_media_told,
        run: media::propose_media,
    },
    Tool {
        name: "quotas",
        told: calendar::quotas_told,
        run: calendar::quotas,
    },
    Tool {
        name: "notes",
        told: notes::notes_told,
        run: notes::notes,
    },
    Tool {
        name: "register",
        told: words::register_told,
        run: words::register,
    },
    Tool {
        name: "styles",
        told: styles::styles_told,
        run: styles::styles,
    },
    Tool {
        name: "propose_words",
        told: words::propose_words_told,
        run: words::propose_words,
    },
    Tool {
        name: "propose_short",
        told: shorts::propose_short_told,
        run: shorts::propose_short,
    },
    Tool {
        name: "propose_style",
        told: styles::propose_style_told,
        run: styles::propose_style,
    },
    Tool {
        name: "scenes",
        told: storyboard::scenes_told,
        run: storyboard::scenes,
    },
    Tool {
        name: "search",
        told: space::search_told,
        run: space::search,
    },
    Tool {
        name: "propose_work",
        told: works::propose_work_told,
        run: works::propose_work,
    },
    Tool {
        name: "propose_trials",
        told: lab::propose_trials_told,
        run: lab::propose_trials,
    },
    Tool {
        name: "propose_scenes",
        told: storyboard::propose_scenes_told,
        run: storyboard::propose_scenes,
    },
    Tool {
        name: "propose_release",
        told: calendar::propose_release_told,
        run: calendar::propose_release,
    },
    Tool {
        name: "propose_discard",
        told: discard::propose_discard_told,
        run: discard::propose_discard,
    },
    Tool {
        name: "playlists",
        told: playlists::playlists_told,
        run: playlists::playlists,
    },
    Tool {
        name: "propose_playlists",
        told: playlists::propose_playlists_told,
        run: playlists::propose_playlists,
    },
    Tool {
        name: "cover",
        told: cover::cover_told,
        run: cover::cover,
    },
    Tool {
        name: "propose_cover",
        told: cover::propose_cover_told,
        run: cover::propose_cover,
    },
    Tool {
        name: "brief",
        told: conception::brief_told,
        run: conception::brief,
    },
    Tool {
        name: "propose_cards",
        told: conception::propose_cards_told,
        run: conception::propose_cards,
    },
    Tool {
        name: "propose_version",
        told: works::propose_version_told,
        run: works::propose_version,
    },
    Tool {
        name: "propose_score",
        told: works::propose_score_told,
        run: works::propose_score,
    },
    Tool {
        name: "propose_note",
        told: notes::propose_note_told,
        run: notes::propose_note,
    },
    Tool {
        name: "canon",
        told: canon::canon_told,
        run: canon::canon,
    },
    Tool {
        name: "propose_canon",
        told: canon::propose_canon_told,
        run: canon::propose_canon,
    },
    Tool {
        name: "propose_batch",
        told: batch::propose_batch_told,
        run: batch::propose_batch,
    },
    Tool {
        name: "profile",
        told: profile_document::profile_told,
        run: profile_document::profile,
    },
    Tool {
        name: "propose_profile",
        told: profile_document::propose_profile_told,
        run: profile_document::propose_profile,
    },
    Tool {
        name: "proposals",
        told: proposals::proposals_told,
        run: proposals::proposals,
    },
    Tool {
        name: "record_release",
        told: record::record_release_told,
        run: record::record_release,
    },
    Tool {
        name: "record_analytics",
        told: record::record_analytics_told,
        run: record::record_analytics,
    },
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
