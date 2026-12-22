//! What became of an agent's proposals (v0.184, ADR 0104).

use serde_json::{Map, Value, json};

use crate::assistant::apply::{self, DISMISSED, Sent, WITHDRAWN};
use crate::error::{Error, Result};
use crate::journal::{self, Record};
use crate::mcp::call::{Call, Page, arg, compact, find_work, required};
use crate::mcp::deliver::UNNAMED_CLIENT;
use crate::mcp::schema::{Told, text_arg, work_arg};

/// The states a proposal is in, as the tool names them.
const STATES: [&str; 5] = [
    "waiting",
    "kept",
    "kept_in_part",
    "turned_down",
    "withdrawn",
];

/// What a client is told of `proposals`.
pub(super) fn proposals_told() -> Told {
    Told::new(
        "What became of your proposals (v0.184): each one you made in this space, newest \
         first, with its kind, the work it is on and whether it is waiting, kept, kept in \
         part (with the items kept), turned down, or withdrawn by you. Read it before proposing again, so \
         what the person turned down is not proposed a second time and what waits is not \
         proposed twice. `status` narrows the list; it is paged like the other long \
         readings.",
        json!({
            "status": {
                "type": "string",
                "enum": ["waiting", "kept", "kept_in_part", "turned_down", "withdrawn"],
                "description": "Only the proposals in this state",
            },
            "work": work_arg(),
            "limit": { "type": "integer", "description": "At most this many, 50 when unsaid" },
            "offset": { "type": "integer", "description": "Skip this many first" },
        }),
        &[],
    )
}

/// `proposals`: the client's own proposals in this space, newest first, each
/// with what became of it.
pub(super) fn proposals(call: &Call) -> Result<String> {
    let Call {
        conn,
        session,
        profile,
        args,
        ..
    } = *call;
    let wanted = arg(args, "status");
    if let Some(status) = wanted
        && !STATES.contains(&status)
    {
        return Err(Error::refused("mcp.unknownProposalState")
            .param("status", status)
            .param("known", STATES.join(", ")));
    }
    let on = match arg(args, "work") {
        Some(named) => Some(find_work(conn, &profile.id, named)?),
        None => None,
    };
    let client = session.client.as_deref().unwrap_or(UNNAMED_CLIENT);
    let page = Page::of(args, 50);

    let entries: Vec<Value> = apply::sent_by(conn, &profile.id, client)?
        .iter()
        .filter(|sent| on.as_ref().is_none_or(|work| touches(sent, &work.id)))
        .map(entry)
        .filter(|entry| wanted.is_none_or(|status| entry["status"] == status))
        .collect();
    let mut out = page.cut("proposals", entries);
    out.insert("client".into(), json!(client));
    compact(&out)
}

/// Whether a proposal is on a work: its chat is, or an item of its batch.
fn touches(sent: &Sent, work_id: &str) -> bool {
    sent.work_id.as_deref() == Some(work_id)
        || items_of(&sent.meta)
            .iter()
            .any(|item| item.get("work_id").and_then(Value::as_str) == Some(work_id))
}

/// The items of a batch, as stored; none for any other proposal.
fn items_of(meta: &Map<String, Value>) -> Vec<Value> {
    let proposal = meta.get("proposal");
    if proposal.and_then(|p| p.get("kind")).and_then(Value::as_str) != Some("batch") {
        return Vec::new();
    }
    proposal
        .and_then(|p| p.get("items"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

/// What became of a proposal, and when.
fn state_of(sent: &Sent) -> (&'static str, Option<Value>) {
    match (sent.meta.get("applied"), sent.meta.get(DISMISSED)) {
        (Some(applied), _) => (
            if applied.get("chosen").is_some_and(Value::is_array) {
                "kept_in_part"
            } else {
                "kept"
            },
            applied.get("at").cloned(),
        ),
        (None, Some(when)) if sent.meta.contains_key(WITHDRAWN) => {
            ("withdrawn", Some(when.clone()))
        }
        (None, Some(when)) => ("turned_down", Some(when.clone())),
        (None, None) => ("waiting", None),
    }
}

/// What a client is told of `withdraw_proposal`.
pub(super) fn withdraw_proposal_told() -> Told {
    Told::new(
        "Take back a proposal of yours that still waits (v1.22): one made by mistake, or \
         that a better one stands in for. It stops waiting at once - the person is not asked \
         - and stays in its chat marked as withdrawn, with your reason. `proposal` is the \
         `message` that `proposals` gives. Only your own, and only while nobody has answered \
         it: what was kept is the person's now, and a batch goes back whole.",
        json!({
            "proposal": text_arg("The proposal, by the `message` that `proposals` gives"),
            "reason": text_arg("Why, in a line the person reads on the card, optional"),
        }),
        &["proposal"],
    )
}

/// `withdraw_proposal`: a proposal of the client's own stops waiting.
pub(super) fn withdraw_proposal(call: &Call) -> Result<String> {
    let Call {
        conn,
        session,
        profile,
        args,
        ..
    } = *call;
    let named = required(args, "proposal")?.trim();
    let client = session.client.as_deref().unwrap_or(UNNAMED_CLIENT);
    let sent = apply::sent_by(conn, &profile.id, client)?
        .into_iter()
        .find(|sent| sent.message_id == named)
        .ok_or_else(|| Error::refused("mcp.proposalNotYours").param("proposal", named))?;
    let (status, _) = state_of(&sent);
    if status != "waiting" {
        return Err(Error::refused("mcp.proposalAnswered").param("status", status));
    }
    let reason = arg(args, "reason")
        .map(str::trim)
        .filter(|reason| !reason.is_empty());
    let record = match (&sent.work_id, &sent.work_title) {
        (Some(id), Some(title)) => Record::new("proposal.withdrawn")
            .param("title", title.clone())
            .about("work", id.clone()),
        _ => Record::new("proposal.withdrawnFree"),
    };
    crate::db::unit::atomically(conn, |conn| {
        apply::withdraw(conn, &sent.message_id, reason)?;
        journal::record(conn, &profile.id, record.param("client", client));
        Ok(())
    })?;
    Ok("Withdrawn: it waits for nobody any more, and stays in its chat to be read.".into())
}

/// One proposal as the agent reads it.
fn entry(sent: &Sent) -> Value {
    let proposal = sent.meta.get("proposal");
    let kind = proposal
        .and_then(|p| p.get("kind"))
        .and_then(Value::as_str)
        .unwrap_or("proposal");
    let applied = sent.meta.get("applied");
    // What the person kept, when they kept only some: the keys the card
    // sent. A proposal kept whole carries none.
    let kept = applied
        .and_then(|a| a.get("chosen"))
        .and_then(Value::as_array)
        .cloned();
    let (status, at) = state_of(sent);

    let mut out = Map::new();
    out.insert("message".into(), json!(sent.message_id));
    out.insert("kind".into(), json!(kind));
    out.insert(
        "work".into(),
        match (&sent.work_id, &sent.work_title) {
            (Some(id), title) => json!({ "id": id, "title": title }),
            (None, _) => Value::Null,
        },
    );
    out.insert("made".into(), json!(sent.created_at));
    out.insert("status".into(), json!(status));
    if let Some(at) = at {
        out.insert("answered".into(), at);
    }
    if let Some(reason) = sent
        .meta
        .get(WITHDRAWN)
        .filter(|reason| reason.as_str() != Some(""))
    {
        out.insert("reason".into(), reason.clone());
    }
    if let Some(note) = sent.meta.get("note") {
        out.insert("note".into(), note.clone());
    }
    let items = items_of(&sent.meta);
    // What was kept of a proposal of several, by the keys its card names
    // them with (`note:0`, counted from 0); a batch says it item by item.
    if let Some(kept) = kept
        && items.is_empty()
    {
        out.insert("kept".into(), Value::Array(kept));
    }
    if !items.is_empty() {
        // A batch says what it carried, item by item, from 1 - as its
        // refusals count them.
        let taken: Vec<u64> = applied
            .and_then(|a| a.get("batch_items"))
            .and_then(Value::as_array)
            .map(|taken| taken.iter().filter_map(Value::as_u64).collect())
            .unwrap_or_default();
        let listed: Vec<Value> = items
            .iter()
            .enumerate()
            .map(|(index, item)| {
                let mut one = json!({
                    "item": index + 1,
                    "tool": item.get("tool").cloned().unwrap_or(Value::Null),
                    "kind": item.pointer("/proposal/kind").cloned().unwrap_or(Value::Null),
                    "work": item.get("work_title").cloned().unwrap_or(Value::Null),
                });
                if applied.is_some() {
                    one["kept"] = json!(taken.contains(&(index as u64)));
                }
                one
            })
            .collect();
        out.insert("items".into(), Value::Array(listed));
    }
    // A package's changes of the work's properties, in its order, each with
    // whether it was kept (v0.185).
    let changes = proposal
        .and_then(|p| p.get("properties"))
        .and_then(Value::as_array)
        .filter(|changes| !changes.is_empty());
    if let Some(changes) = changes {
        let taken: Vec<u64> = applied
            .and_then(|a| a.get("properties"))
            .and_then(Value::as_array)
            .map(|taken| taken.iter().filter_map(Value::as_u64).collect())
            .unwrap_or_default();
        let listed: Vec<Value> = changes
            .iter()
            .enumerate()
            .map(|(index, change)| {
                let mut one = json!({
                    "property": change.get("property").cloned().unwrap_or(Value::Null),
                });
                if applied.is_some() {
                    one["kept"] = json!(taken.contains(&(index as u64)));
                }
                one
            })
            .collect();
        out.insert("properties".into(), Value::Array(listed));
    }
    // The changes of the profile, by path, each with whether it was kept
    // (v0.187).
    let changes = (kind == "profile")
        .then(|| proposal.and_then(|p| p.get("changes")))
        .flatten()
        .and_then(Value::as_array);
    if let Some(changes) = changes {
        let taken: Vec<u64> = applied
            .and_then(|a| a.get("profile_changes"))
            .and_then(Value::as_array)
            .map(|taken| taken.iter().filter_map(Value::as_u64).collect())
            .unwrap_or_default();
        let listed: Vec<Value> = changes
            .iter()
            .enumerate()
            .map(|(index, change)| {
                let mut one = json!({ "path": change.get("path").cloned().unwrap_or(Value::Null) });
                if applied.is_some() {
                    one["kept"] = json!(taken.contains(&(index as u64)));
                }
                one
            })
            .collect();
        out.insert("changes".into(), Value::Array(listed));
    }
    Value::Object(out)
}
