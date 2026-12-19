//! The space's profile, read and changed a piece at a time (v0.187, ADR 0107).

use serde_json::{Map, Value, json};

use crate::assistant::apply;
use crate::assistant::proposal::Proposal;
use crate::error::{Error, Result};
use crate::mcp::call::{Call, arg, compact};
use crate::mcp::deliver::deliver;
use crate::profile::piece::{self, ProfileChange};
use crate::speech::Speech;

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
