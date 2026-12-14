//! Many proposals over many works, as one card (v0.184, ADR 0104).
//!
//! An agent that went over fifty works used to leave fifty cards in fifty
//! chats: the person opened each, and an undo took back one of them. A batch
//! runs each item through the tool it names, exactly as a call of its own
//! would be read and refused, but gathers what they propose instead of
//! putting each in a chat; the whole lands as one card in the chat named
//! after the agent, kept whole or item by item, and one undo takes back
//! everything kept with it.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value, json};

use super::run_tool;
use crate::assistant::proposal::{BatchedProposal, Proposal};
use crate::error::{Error, Result};
use crate::mcp::call::{Call, arg};
use crate::mcp::deliver::{Gathered, deliver};
use crate::mcp::{Session, ToolMode};

/// The most items one batch carries: a month of a channel's works with a
/// note or two each, and a card a person can still read down.
pub(super) const MOST_ITEMS: usize = 500;

/// The most failed items a refusal names one by one; the rest are counted.
const NAMED_FAILURES: usize = 20;

/// `propose_batch`: each item a `propose_*` call with its arguments, all of
/// them landing as one card - or, when any item is refused, none of them.
pub(super) fn propose_batch(call: &Call) -> Result<String> {
    let Call {
        conn,
        session,
        profile,
        args,
        ..
    } = *call;
    let raw = match args.get("items") {
        Some(Value::Array(list)) if !list.is_empty() => list,
        Some(Value::Array(_)) => return Err(Error::refused("mcp.batchEmpty")),
        _ => return Err(Error::refused("mcp.batchNotArray")),
    };
    if raw.len() > MOST_ITEMS {
        return Err(Error::refused("mcp.batchTooLarge")
            .param("count", raw.len())
            .param("most", MOST_ITEMS));
    }

    // The items are run as their own calls, in a session that gathers what
    // they propose: their tools read and refuse exactly as they do alone.
    let gathering = Session {
        client: session.client.clone(),
        space: session.space.clone(),
        gathering: Some(RefCell::new(Vec::new())),
    };
    let mut items: Vec<BatchedProposal> = Vec::with_capacity(raw.len());
    let mut failed: Vec<Value> = Vec::new();
    let mut failures = 0_usize;
    for (index, one) in raw.iter().enumerate() {
        let number = index + 1;
        let outcome = item_call(&gathering, one, number).and_then(|(tool, item_args)| {
            run_tool(conn, &gathering, &tool, &item_args).map(|_| tool)
        });
        let gathered: Vec<Gathered> = gathering
            .gathering
            .as_ref()
            .map(|cell| cell.borrow_mut().drain(..).collect())
            .unwrap_or_default();
        match outcome {
            Ok(tool) => items.extend(gathered.into_iter().map(|one| BatchedProposal {
                work_id: one.work_id,
                work_title: one.work_title,
                tool: tool.clone(),
                proposal: Box::new(one.proposal),
                body: one.body,
                note: one.note,
            })),
            Err(cause) => {
                failures += 1;
                if failed.len() < NAMED_FAILURES {
                    failed.push(
                        crate::error::Reason::of("refusal.mcp.batchItem")
                            .param("item", number)
                            .param("reason", cause.reason())
                            .into(),
                    );
                }
            }
        }
    }
    if failures > 0 {
        if failures > failed.len() {
            failed.push(
                crate::error::Reason::of("refusal.mcp.batchMore")
                    .param("count", failures - failed.len())
                    .into(),
            );
        }
        return Err(Error::refused("mcp.batchRefused")
            .param("count", failures)
            .param("total", raw.len())
            .param("problems", failed));
    }

    let summary = Summary::of(&items);
    let body = render(&items);
    deliver(
        conn,
        &profile.id,
        session,
        None,
        Proposal::Batch { items },
        &body,
        arg(args, "note"),
    )?;
    Ok(summary.said())
}

/// The tool an item names and the arguments it is called with, or why the
/// item cannot be run.
fn item_call(
    session: &Session,
    item: &Value,
    number: usize,
) -> Result<(String, Map<String, Value>)> {
    let Some(item) = item.as_object() else {
        return Err(Error::refused("mcp.batchItemNotObject"));
    };
    let tool =
        arg(item, "tool").ok_or_else(|| Error::refused("mcp.missingArg").param("key", "tool"))?;
    // Only what proposes, and not a batch in a batch: a read answers nothing
    // a card can hold, and a record is written at once, not proposed.
    if ToolMode::of(tool) != ToolMode::Proposes || tool == "propose_batch" {
        return Err(Error::refused("mcp.batchNotProposal").param("tool", tool));
    }
    let args = match item.get("args") {
        Some(Value::Object(args)) => args.clone(),
        None | Some(Value::Null) => Map::new(),
        Some(_) => return Err(Error::refused("mcp.batchArgsNotObject")),
    };
    // A batch is served from one space: an item naming another would be read
    // in this one without a word, so it is refused instead.
    if let Some(named) = arg(&args, "space")
        && let Some(space) = session.space.as_ref()
        && named != space.name
    {
        return Err(Error::refused("mcp.batchOtherSpace")
            .param("space", named)
            .param("batch", space.name.clone())
            .param("item", number));
    }
    Ok((tool.to_owned(), args))
}

/// What a batch holds, counted: by the tool that proposed each item and by
/// the works they are on.
struct Summary {
    count: usize,
    by_tool: BTreeMap<String, usize>,
    works: usize,
    on_nothing: usize,
}

impl Summary {
    fn of(items: &[BatchedProposal]) -> Self {
        let mut by_tool = BTreeMap::new();
        let mut works = BTreeSet::new();
        let mut on_nothing = 0;
        for item in items {
            *by_tool.entry(item.tool.clone()).or_insert(0) += 1;
            match &item.work_id {
                Some(id) => {
                    works.insert(id.clone());
                }
                None => on_nothing += 1,
            }
        }
        Self {
            count: items.len(),
            by_tool,
            works: works.len(),
            on_nothing,
        }
    }

    /// The answer the agent is handed.
    fn said(&self) -> String {
        let tools = self
            .by_tool
            .iter()
            .map(|(tool, count)| format!("{count} {tool}"))
            .collect::<Vec<_>>()
            .join(", ");
        let answer = json!({
            "proposed": self.count,
            "by_tool": self.by_tool,
            "works": self.works,
            "on_no_work": self.on_nothing,
        });
        format!(
            "Proposed {} thing{} in one card ({tools}) over {} work{}. It waits in the chat \
             named after you; the person keeps it whole or item by item, and one undo in kilna \
             takes back what they kept.\n{answer}",
            self.count,
            if self.count == 1 { "" } else { "s" },
            self.works,
            if self.works == 1 { "" } else { "s" },
        )
    }
}

/// The text the card's message carries: each item, where it lands, and the
/// first line of what it says - read where the card is not drawn.
fn render(items: &[BatchedProposal]) -> String {
    let mut out = String::new();
    for (index, item) in items.iter().enumerate() {
        let on = item.work_title.as_deref().unwrap_or("-");
        let first = item
            .body
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty())
            .unwrap_or_default();
        let first: String = first.chars().take(120).collect();
        out.push_str(&format!("{}. {} - {on}", index + 1, item.tool));
        if !first.is_empty() {
            out.push_str(&format!(": {first}"));
        }
        out.push('\n');
    }
    out.trim_end().to_owned()
}
