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
use crate::mcp::schema::{Told, text_arg};
use crate::mcp::{Session, ToolMode};

/// The most items one batch carries: a month of a channel's works with a
/// note or two each, and a card a person can still read down.
pub(super) const MOST_ITEMS: usize = 500;

/// The most failed items a refusal names one by one; the rest are counted.
const NAMED_FAILURES: usize = 20;

/// What a client is told of `propose_batch`.
pub(super) fn propose_batch_told() -> Told {
    Told::new(
        "Propose many things over many works as one card (v0.184): each item a `propose_*` \
         tool and the arguments it takes, read and refused exactly as that call alone would \
         be. Instead of a card per item in a chat per work, the whole lands as one card in \
         the chat named after you, listed by work, which the person keeps whole or item by \
         item; what they keep is one gesture, and one undo in kilna takes all of it back. \
         When any item is refused, nothing is proposed and the answer names every refused \
         item by its place (from 1). Use it whenever one pass of yours proposes more than \
         a few things - notes on twenty works, a score for each of a month's songs. At \
         most 500 items; a batch carries no batch, and a record or a read is no item.",
        json!({
            "items": {
                "type": "array",
                "description": "The proposals, in the order the card lists them",
                "items": { "type": "object", "properties": {
                    "tool": text_arg("A propose_* tool: propose_note, propose_version, propose_score, propose_work, ..."),
                    "args": {
                        "type": "object",
                        "description": "The arguments that tool takes, as you would give them to it",
                    },
                }, "required": ["tool"] },
            },
            "note": text_arg("Why, in a line or two, shown beside the card"),
        }),
        &["items"],
    )
}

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
    // A work already as the item says is passed over, not a failure: "mark
    // these twelve" over three already marked proposes nine (v0.185).
    let mut passed: Vec<(usize, crate::error::Reason)> = Vec::new();
    let mut left_out: Vec<Value> = Vec::new();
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
            Ok(tool) => items.extend(gathered.into_iter().map(|one| {
                if let Proposal::Work(package) = &one.proposal
                    && !package.properties_left_out.is_empty()
                {
                    left_out.push(json!({
                        "item": number,
                        "left_out": package.properties_left_out
                            .iter()
                            .map(crate::error::Reason::english)
                            .collect::<Vec<_>>(),
                    }));
                }
                BatchedProposal {
                    work_id: one.work_id,
                    work_title: one.work_title,
                    tool: tool.clone(),
                    proposal: Box::new(one.proposal),
                    body: one.body,
                    note: one.note,
                }
            })),
            Err(cause) if passes_over(&cause) => passed.push((number, cause.reason())),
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
    if items.is_empty() {
        let named: Vec<Value> = passed
            .into_iter()
            .take(NAMED_FAILURES)
            .map(|(number, reason)| {
                crate::error::Reason::of("refusal.mcp.batchItem")
                    .param("item", number)
                    .param("reason", reason)
                    .into()
            })
            .collect();
        return Err(Error::refused("mcp.batchNothing")
            .param("count", raw.len())
            .param("passed", named));
    }

    let mut summary = Summary::of(&items);
    summary.passed = passed
        .into_iter()
        .map(|(number, reason)| json!({ "item": number, "why": reason.english() }))
        .collect();
    summary.left_out = left_out;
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

/// Whether an item was refused only because its work already stands as it
/// says, or what it said is not in the space: passed over and named, not a
/// failure of the batch.
fn passes_over(cause: &Error) -> bool {
    cause.refusal().is_some_and(|refusal| {
        matches!(
            refusal.code,
            "mcp.nothingToChange" | "mcp.nothingToChangeLeftOut"
        )
    })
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
    // `arguments` for `args` was read past, and the tool then said its own
    // argument was missing (v0.238).
    if let Some(strange) = item
        .keys()
        .find(|key| !["tool", "args"].contains(&key.as_str()))
    {
        return Err(Error::refused("mcp.batchItemKey").param("key", strange.clone()));
    }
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
    /// The items passed over, by their place, and why.
    passed: Vec<Value>,
    /// What items proposed with something left out left out, and why.
    left_out: Vec<Value>,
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
            passed: Vec::new(),
            left_out: Vec::new(),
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
        let mut answer = json!({
            "proposed": self.count,
            "by_tool": self.by_tool,
            "works": self.works,
            "on_no_work": self.on_nothing,
        });
        let mut aside = String::new();
        if !self.passed.is_empty() {
            aside.push_str(&format!(
                " {} item{} passed over: nothing in {} to change.",
                self.passed.len(),
                if self.passed.len() == 1 {
                    " was"
                } else {
                    "s were"
                },
                if self.passed.len() == 1 { "it" } else { "them" },
            ));
            answer["passed_over"] = json!(self.passed);
        }
        if !self.left_out.is_empty() {
            aside.push_str(&format!(
                " {} item{} left something out; `left_out` says what and why.",
                self.left_out.len(),
                if self.left_out.len() == 1 { "" } else { "s" },
            ));
            answer["left_out"] = json!(self.left_out);
        }
        format!(
            "Proposed {} thing{} in one card ({tools}) over {} work{}.{aside} It waits in the \
             chat named after you; the person keeps it whole or item by item, and one undo in \
             kilna takes back what they kept.\n{answer}",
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
        let first: String = gist(&item.body).chars().take(120).collect();
        out.push_str(&format!("{}. {} - {on}", index + 1, item.tool));
        if !first.is_empty() {
            out.push_str(&format!(": {first}"));
        }
        out.push('\n');
    }
    out.trim_end().to_owned()
}

/// What an item says in a line: the first one with words in it, since a
/// heading only names a part. A body that goes field by field - the words of
/// a release - says each field with what becomes of it: a name alone says
/// that something changes, and not what (v0.250).
fn gist(body: &str) -> String {
    let name_of = |line: &str| -> Option<String> {
        let inside = line.strip_prefix("**")?.strip_suffix("**")?;
        (!inside.is_empty() && !inside.contains('*')).then(|| inside.to_owned())
    };
    let lines: Vec<&str> = body
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect();
    let Some(first) = lines.first() else {
        return String::new();
    };
    if name_of(first).is_none() {
        return (*first).to_owned();
    }
    let said: Vec<String> = lines
        .iter()
        .enumerate()
        .filter_map(|(index, line)| {
            let name = name_of(line)?;
            Some(match lines.get(index + 1) {
                Some(value) if name_of(value).is_none() => format!("{name}: {value}"),
                _ => name,
            })
        })
        .collect();
    said.join(" · ")
}
