//! A work an agent says belongs in the trash (v0.250, ADR 0145).

use serde_json::json;

use crate::assistant::apply;
use crate::assistant::proposal::{Proposal, ProposedDiscard};
use crate::error::{Error, Result};
use crate::link;
use crate::mcp::call::{Call, find_work, required};
use crate::mcp::deliver::deliver;
use crate::mcp::schema::{Told, text_arg, work_arg};
use crate::speech::Speech;

/// What a client is told of `propose_discard`.
pub(super) fn propose_discard_told() -> Told {
    Told::new(
        "Propose moving a work to the trash, with why: one recorded as out that its \
         platform never had, one entered twice. The person sees the reason, the day kilna \
         has it out on and what was made from it, and decides; what goes to the trash comes \
         back whole, with its texts, its release and its chats. Only for a work that should \
         not be there at all - a release that was closed or taken down did go out: say that \
         with `availability` of `record_release`. It waits in the chat named after you.",
        json!({
            "work": work_arg(),
            "reason": text_arg("Why it does not belong, in a sentence the person can check"),
        }),
        &["work", "reason"],
    )
}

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
