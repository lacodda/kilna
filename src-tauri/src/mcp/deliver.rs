//! Where a proposal goes: into a chat a person reads, never into the work.

use rusqlite::Connection;

use super::Session;
use crate::assistant::apply;
use crate::assistant::proposal::Proposal;
use crate::error::{Error, Result};
use crate::journal::{self, Record};
use crate::work;

/// How the chat a proposal lands in is named when the client did not say
/// who it is.
pub(super) const UNNAMED_CLIENT: &str = "An agent";

/// A proposal a tool made while `propose_batch` ran it (v0.184): gathered
/// for the batch instead of put in a chat of its own.
#[derive(Debug)]
pub(crate) struct Gathered {
    pub(crate) work_id: Option<String>,
    pub(crate) work_title: Option<String>,
    pub(crate) proposal: Proposal,
    pub(crate) body: String,
    pub(crate) note: Option<String>,
}

/// Put a proposal where a person will see it: an assistant message in the
/// chat named after the client, on the work when there is one.
///
/// The chat is the client's, one per work, so a week of proposals from one
/// agent reads as one conversation rather than twenty chats named
/// "Proposal". The message body is the proposed text itself for a version —
/// that is what *insert as version* keeps, verbatim — and the reasoning goes
/// beside it in `meta.note`. A line in the journal says it arrived, so the
/// bell in the corner counts it.
///
/// While `propose_batch` runs its items, the session gathers what they
/// propose instead: nothing lands in a chat until the batch does, whole.
pub(super) fn deliver(
    conn: &Connection,
    profile_id: &str,
    session: &Session,
    work: Option<&work::Work>,
    proposal: Proposal,
    body: &str,
    note: Option<&str>,
) -> Result<()> {
    // Comments are read and answered inside the window, from where a
    // screenshot was pasted or a comment was opened; no tool proposes them,
    // and the sentence below has no line for one.
    if matches!(
        proposal,
        Proposal::Comment { .. } | Proposal::Reply { .. } | Proposal::Description { .. }
    ) {
        return Err(Error::refused("mcp.commentsNotProposable"));
    }
    // What a person could not keep is refused here, while the one who
    // proposed it can still put it right (v1.22): said only at the click, it
    // reached the person and never the agent.
    crate::actions::proposal::refuse_unkeepable(
        conn,
        profile_id,
        work.map(|w| w.id.as_str()),
        &proposal,
    )?;
    let client = session
        .client
        .clone()
        .unwrap_or_else(|| UNNAMED_CLIENT.to_owned());
    // A chat on a work goes to the trash with it, and an answer to whether it
    // should go has to outlive it: that one waits in the chat on nothing.
    let work_id = work
        .filter(|_| !matches!(proposal, Proposal::Discard(_)))
        .map(|w| w.id.as_str());
    if let Some(gathering) = &session.gathering {
        if matches!(proposal, Proposal::Batch { .. }) {
            return Err(Error::refused("mcp.batchInBatch"));
        }
        gathering.borrow_mut().push(Gathered {
            work_id: work.map(|w| w.id.clone()),
            work_title: work.map(|w| w.title.clone()),
            proposal,
            body: body.to_owned(),
            note: note.map(str::to_owned),
        });
        return Ok(());
    }
    apply::into_chat(conn, profile_id, &client, work_id, &proposal, body, note)?;

    // Literal keys, one per sentence in the locale: the journal gate reads
    // them out of the source. A note on nothing has no title to name, and a
    // sentence with an empty quotation in it reads as a bug, so it gets a
    // sentence of its own. A work that does not exist yet has no row to file
    // the line under; the title it would have is the one thing to name. The
    // arms stay close under the `let`: the gate finds a bound record by it.
    let record = match (&proposal, work) {
        (Proposal::Version { .. }, _) => Record::new("proposal.version"),
        (Proposal::Score { .. }, _) => Record::new("proposal.score"),
        (Proposal::Note { .. }, Some(_)) => Record::new("proposal.note"),
        (Proposal::Note { .. }, None) => Record::new("proposal.freeNote"),
        (Proposal::Notes { .. }, Some(_)) => Record::new("proposal.notes"),
        (Proposal::Notes { .. }, None) => Record::new("proposal.freeNotes"),
        (Proposal::Work(_), Some(_)) => Record::new("proposal.package"),
        (Proposal::Profile { changes, .. }, _) => {
            Record::new("proposal.profile").param("count", changes.len())
        }
        (Proposal::Scenes { .. }, _) => Record::new("proposal.scenes"),
        (Proposal::Release { .. }, _) => Record::new("proposal.release"),
        (Proposal::Discard(_), _) => Record::new("proposal.discard"),
        (Proposal::Playlists { package }, _) => {
            Record::new("proposal.playlists").param("count", package.playlists.len())
        }
        (Proposal::CoverIdeas { .. }, _) => Record::new("proposal.coverIdeas"),
        (Proposal::Trials { .. }, _) => Record::new("proposal.trials"),
        (Proposal::Cards { .. }, _) => Record::new("proposal.cards"),
        (Proposal::Month { .. }, _) => Record::new("proposal.month"),
        (Proposal::Media { .. }, _) => Record::new("proposal.media"),
        (Proposal::Batch { items }, _) => {
            let works: std::collections::BTreeSet<&str> = items
                .iter()
                .filter_map(|item| item.work_id.as_deref())
                .collect();
            Record::new("proposal.batch")
                .param("count", items.len())
                .param("works", works.len())
        }
        // A work made from another without a title of its own is named by
        // the title its kind gives it (v0.186).
        (Proposal::Work(package), None) => Record::new("proposal.work").param(
            "title",
            package
                .title
                .clone()
                .or_else(|| package.from.as_ref().map(|from| from.made_title.clone()))
                .unwrap_or_default(),
        ),
        (Proposal::Words { .. }, _) => Record::new("proposal.words"),
        (Proposal::Styles { .. }, _) => Record::new("proposal.styles"),
        (Proposal::Short { .. }, Some(_)) => Record::new("proposal.short"),
        (Proposal::Short { .. }, None) => Record::new("proposal.shortStyle"),
        (Proposal::Canon { .. }, Some(_)) => Record::new("proposal.canon"),
        (Proposal::Canon { .. }, None) => Record::new("proposal.freeCanon"),
        // Refused at the top of this function.
        (Proposal::Comment { .. } | Proposal::Reply { .. } | Proposal::Description { .. }, _) => {
            return Err(Error::refused("mcp.commentsNotProposable"));
        }
        // A card's description alone is the action on the card, which knows
        // the facts it answers to; an agent proposes one inside a package for
        // the canon (`propose_canon` descriptions), read with the card.
        (Proposal::CardPrompt { .. } | Proposal::CardNote { .. }, _) => {
            return Err(Error::refused("mcp.cardPromptNotProposable"));
        }
        // Bricks are proposed by the dictionary's own "Explain", which read
        // the phrases against it; no tool sends a package of them.
        (Proposal::Bricks { .. }, _) => {
            return Err(Error::refused("mcp.bricksNotProposable"));
        }
    };
    let mut record = record.param("client", client);
    if let Some(w) = work {
        record = record
            .param("title", w.title.clone())
            .about("work", w.id.clone());
    }
    journal::record(conn, profile_id, record);

    Ok(())
}
