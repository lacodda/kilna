//! The space's profile, read and changed a piece at a time (v0.187, ADR 0107).

use serde_json::{Map, Value, json};

use crate::assistant::apply;
use crate::assistant::proposal::Proposal;
use crate::error::{Error, Result};
use crate::mcp::call::{Call, arg, compact};
use crate::mcp::deliver::deliver;
use crate::mcp::schema::{Told, text_arg};
use crate::profile::piece::{self, ProfileChange};
use crate::speech::Speech;

/// What a client is told of `profile`.
pub(super) fn profile_told() -> Told {
    Told::new(
        "The space's profile - its document of kinds, statuses, marks, stages, fields, the \
         vibe's words, the skills (`prompts`, each with its `method`) and the rhythm - read a \
         piece at a time (v0.187). Without `path`: an outline, each part with the keys of \
         its entries. With `path`: the piece there, as `propose_profile` takes it. A path is \
         its steps joined by `/`: a field of an object by its name, an entry of a list by \
         its `key` - `prompts/critique/method`, `marks/for-shorts`, `rhythm/hours` - or, in \
         a list without keys, by its place from 0.",
        json!({
            "path": text_arg("The piece to read, e.g. `prompts/critique/method`; leave it out for the outline"),
        }),
        &[],
    )
}

/// `profile`: the piece of the profile's document at `path`, or without one
/// an outline of it - each part with the keys of its entries - since the
/// whole document, every skill's method in it, is far more than a reader
/// needs to find the piece it is after.
pub(super) fn profile(call: &Call) -> Result<String> {
    let Call {
        profile,
        config,
        args,
        ..
    } = *call;
    let document = serde_json::to_value(config)?;
    match arg(args, "path") {
        Some(path) => compact(&json!({
            "profile": profile.name,
            "path": piece::steps(path)?.join("/"),
            "value": piece::read(&document, path)?,
        })),
        None => compact(&json!({
            "profile": profile.name,
            "outline": outline(&document),
        })),
    }
}

/// Each part of the document: a list of keyed entries as their keys, an
/// object as its fields, a value as itself.
fn outline(document: &Value) -> Map<String, Value> {
    let Value::Object(parts) = document else {
        return Map::new();
    };
    parts
        .iter()
        .map(|(name, part)| {
            let shown = match part {
                Value::Array(entries)
                    if entries
                        .iter()
                        .all(|entry| entry.get("key").and_then(Value::as_str).is_some()) =>
                {
                    Value::Array(
                        entries
                            .iter()
                            .filter_map(|entry| entry.get("key").cloned())
                            .collect(),
                    )
                }
                Value::Array(entries) => json!(format!("{} entries", entries.len())),
                Value::Object(fields) => {
                    Value::Array(fields.keys().cloned().map(Value::String).collect())
                }
                other => other.clone(),
            };
            (name.clone(), shown)
        })
        .collect()
}

/// What a client is told of `propose_profile`.
pub(super) fn propose_profile_told() -> Told {
    Told::new(
        "Propose changes of the space's profile, a piece at a time (v0.187): a skill's \
         method, the rhythm's hours, a field, the marks, the stages, the vibe's words. Each \
         change names a `path`, as `profile` reads it, and the `value` it becomes - the whole \
         piece, as `profile` shows it - or `null` to take the piece out; an entry new to a \
         list goes at its end with the key its path names. The document the changes make is \
         checked as the profile editor checks it: a problem refuses the call and is named. \
         The card shows each piece as it is and as it would become; the person keeps it \
         whole or change by change, as one edit of the profile one undo takes back. A piece \
         changed in the window meanwhile refuses the card: read it again and propose anew.",
        json!({
            "changes": {
                "type": "array",
                "description": "The changes, each a path and what is there after",
                "items": { "type": "object", "properties": {
                    "path": text_arg("Where: steps joined by `/`, entries of a list by their `key`"),
                    "value": { "description": "The piece as it becomes; `null` or left out takes it out" },
                }, "required": ["path"] },
            },
            "path": text_arg("One change's path, instead of `changes`"),
            "value": { "description": "That change's value, with `path`" },
            "note": text_arg("Why, a line the person reads above the card, optional"),
        }),
        &[],
    )
}

/// `propose_profile`: changes of the profile's document, each the piece at a
/// path and what it becomes - or `null`, to take the piece out.
pub(super) fn propose_profile(call: &Call) -> Result<String> {
    let Call {
        conn,
        session,
        profile,
        config,
        args,
    } = *call;
    let said = said_changes(args)?;
    let document = serde_json::to_value(config)?;
    let mut changes = Vec::with_capacity(said.len());
    for (path, becomes) in said {
        let steps = piece::steps(&path)?;
        let path = steps.join("/");
        // One piece, one change: a path said twice, or one inside another,
        // would leave what is kept to the order of the list.
        if let Some(other) = changes
            .iter()
            .find(|one: &&ProfileChange| overlap(&one.path, &path))
        {
            return Err(if other.path == path {
                Error::refused("mcp.profileSamePath").param("path", path)
            } else {
                Error::refused("mcp.profileOverlap")
                    .param("path", path)
                    .param("other", other.path.clone())
            });
        }
        changes.push(ProfileChange {
            was: piece::get(&document, &steps).cloned(),
            becomes,
            path,
        });
    }
    // Read back as the profile keeps them: refused when the document they
    // make is not a profile, holds less than was said, or breaks its rules.
    let (_, read) = piece::made(config, &changes)?;
    let changes: Vec<ProfileChange> = read
        .into_iter()
        .filter(|change| change.was != change.becomes)
        .collect();
    if changes.is_empty() {
        return Err(Error::refused("mcp.profileNoChange"));
    }

    let count = changes.len();
    let paths: Vec<String> = changes
        .iter()
        .map(|one| format!("`{}`", one.path))
        .collect();
    let body = apply::render_profile(&changes, Speech::ENGLISH);
    let proposal = Proposal::Profile {
        profile_id: profile.id.clone(),
        changes,
    };
    deliver(
        conn,
        &profile.id,
        session,
        None,
        proposal,
        &body,
        arg(args, "note"),
    )?;
    let plural = if count == 1 { "" } else { "s" };
    Ok(format!(
        "Proposed {count} change{plural} of the profile “{}”: {}. It waits in the chat named \
         after you; the person keeps it whole or change by change, as one edit of the profile \
         that one undo takes back.",
        profile.name,
        paths.join(", ")
    ))
}

/// Whether two paths name the same piece, or one a piece inside the other.
fn overlap(one: &str, other: &str) -> bool {
    let inside = |outer: &str, inner: &str| {
        inner
            .strip_prefix(outer)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    };
    inside(one, other) || inside(other, one)
}

/// What the call said to change: `changes`, a list of `{path, value}`, or
/// one `path` and its `value`. A value left out or `null` takes the piece
/// out.
fn said_changes(args: &Map<String, Value>) -> Result<Vec<(String, Option<Value>)>> {
    let one = |item: &Map<String, Value>| -> Result<(String, Option<Value>)> {
        let path = item
            .get("path")
            .and_then(Value::as_str)
            .ok_or_else(|| Error::refused("mcp.profileChangeShape"))?;
        let value = item.get("value").filter(|value| !value.is_null()).cloned();
        Ok((path.to_owned(), value))
    };
    match args.get("changes") {
        Some(Value::Array(list)) if !list.is_empty() => list
            .iter()
            .map(|item| {
                item.as_object()
                    .ok_or_else(|| Error::refused("mcp.profileChangeShape"))
                    .and_then(one)
            })
            .collect(),
        Some(Value::Array(_)) | None if args.contains_key("path") => Ok(vec![one(args)?]),
        _ => Err(Error::refused("mcp.profileChangeShape")),
    }
}
