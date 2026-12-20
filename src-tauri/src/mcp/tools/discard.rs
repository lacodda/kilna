//! A work an agent says belongs in the trash (v0.250, ADR 0145).

use crate::assistant::apply;
use crate::assistant::proposal::{Proposal, ProposedDiscard};
use crate::error::{Error, Result};
use crate::link;
use crate::mcp::call::{Call, find_work, required};
use crate::mcp::deliver::deliver;
use crate::speech::Speech;

/// `propose_discard`: a work that belongs in the trash, with why (v0.250) -
/// one recorded as out that never went out, one entered twice.
pub(super) fn propose_discard(call: &Call) -> Result<String> {
    let Call {
        conn,
        session,
        profile,
        args,
        ..
    } = *call;
    let found = find_work(conn, &profile.id, required(args, "work")?)?;
    let reason = required(args, "reason")?.trim().to_owned();
    if reason.is_empty() {
        return Err(Error::refused("mcp.missingArg").param("key", "reason"));
    }
    let out = crate::release::of_work(conn, &found.id)?;
    let said = ProposedDiscard {
        work_id: found.id.clone(),
        work_title: found.title.clone(),
        work_kind: found.kind.clone(),
        reason,
        out_on: out
            .as_ref()
            .and_then(|release| release.out_day())
            .map(str::to_owned),
        url: out.and_then(|release| release.url),
        source_of: link::derived(conn, &found.id)?
            .into_iter()
            .map(|made| made.title)
            .collect(),
    };
    let body = apply::render_discard(&said, Speech::ENGLISH);
    deliver(
        conn,
        &profile.id,
        session,
        Some(&found),
        Proposal::Discard(Box::new(said)),
        &body,
        None,
    )?;
    Ok(format!(
        "Proposed moving “{}” to the trash. It waits in the chat named after you; the person \
         decides, and what goes there comes back whole.",
        found.title
    ))
}
