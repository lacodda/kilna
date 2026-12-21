//! What happened outside kilna, recorded: a release as it went out on its
//! platform, the numbers its platform counted (v0.183, ADR 0103).
//!
//! The only tools that write. What they write is not made by anyone - a link
//! the platform gave back, a day, a column of views - and kilna checks it
//! itself before it lands, as one gesture the person can take back with one
//! undo.

use std::path::Path;

use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::actions::record::{self, Openness, ReleaseFact};
use crate::error::{Error, Result};
use crate::mcp::call::{Call, arg, compact, find_work, required};
use crate::mcp::deliver::UNNAMED_CLIENT;
use crate::mcp::schema::{Told, text_arg};
use crate::release::Closed;

/// The most unmatched rows of an export an answer lists by name.
const UNMATCHED_SHOWN: usize = 100;

/// One release as an agent says it went out: named by its id, or by the
/// work it is the release of - a publication goes out once (ADR 0051).
#[derive(Debug, Deserialize)]
struct Said {
    release: Option<String>,
    work: Option<String>,
    url: Option<String>,
    out_on: Option<String>,
    door: Option<String>,
    /// Who can see it there now: `open`, `unlisted`, `private`, `deleted`.
    availability: Option<String>,
    /// Since when, and why.
    since: Option<String>,
    reason: Option<String>,
}

/// Who says so: the client's name from `initialize`.
fn client(call: &Call) -> String {
    call.session
        .client
        .clone()
        .unwrap_or_else(|| UNNAMED_CLIENT.to_owned())
}

/// What a client is told of `record_release`.
pub(super) fn record_release_told() -> Told {
    Told::new(
        "Record releases as they went out on their platforms: the link the platform gave \
         back, and the day it went out. Not a proposal: what happened elsewhere is a fact \
         kilna checks itself, and it is written at once - as the person's own mark would \
         be, the bank's items used on the day, a premiere's title tails settled, the work \
         and what it was made from restated. The link is held to the patterns of the \
         release's place; a link of another place the work goes out at moves the release \
         there, and a link of none is refused. With `out_on` the release is out on that \
         day; without it only its link is kept - booked and not out yet - and kilna marks \
         it out when its moment comes. A release already out takes a new link, and an \
         `out_on` of another day sets its day right: the calendar, the premiere's tails and \
         the bank's items follow (v0.250); for that, or of one whose link is kept, no `url` \
         is needed. `availability` says who can still see it there (v0.249): that it went out \
         stays true, and beside it stands `unlisted`, `private` or `deleted` with its day \
         and reason - or nothing, when it is `open`; a release out already needs no `url` \
         for it. Each release is checked on its own: one that cannot be recorded is listed \
         under `refused` with the reason, and the rest is recorded. The whole call is one \
         gesture with one line in the history naming you, which one undo in kilna takes \
         back. Give the releases as `releases`, or as `file`: the path of a JSON file \
         holding the same list, as a script that put the videos up wrote it - no link \
         retyped.",
        json!({
            "releases": {
                "type": "array",
                "description": "The releases as they went out",
                "items": { "type": "object", "properties": {
                    "release": text_arg("The release, by id"),
                    "work": text_arg("Or the work it is the release of: its id, or its exact title"),
                    "url": text_arg("The link its platform gave back, with or without https://; left out, the one kept stands"),
                    "out_on": text_arg("The day it went out, YYYY-MM-DD - of one that is out already, the day it truly did; left out, one that is not out is booked there and not out yet"),
                    "door": text_arg("The place it went out at, a key of its kind's releases in `workspace`; left out, its own, or the one its link names"),
                    "availability": text_arg("Who can see it there now, of one that is out: open, unlisted, private or deleted"),
                    "since": text_arg("With `availability`: the day it became so, YYYY-MM-DD; left out, today"),
                    "reason": text_arg("With `availability`: why, in a few words"),
                } },
            },
            "file": text_arg("Or: the path of a JSON file holding that list, absolute on this machine"),
        }),
        &[],
    )
}

/// `record_release`: releases as they went out on their platforms.
pub(super) fn record_release(call: &Call) -> Result<String> {
    let said = said_of(call.args)?;
    let given = said.len();
    let mut facts = Vec::new();
    // Where each fact stood among those given, to say a refusal by it.
    let mut stood = Vec::new();
    let mut refused = Vec::new();
    for (index, one) in said.into_iter().enumerate() {
        match fact_of(call, one) {
            Ok(fact) => {
                facts.push(fact);
                stood.push(index);
            }
            Err(cause) => refused.push(json!({ "index": index, "reason": cause.to_string() })),
        }
    }
    let done = record::releases(call.conn, &client(call), &facts)?;
    for one in &done.refused {
        refused.push(json!({
            "index": stood[one.index],
            "release": one.release,
            "reason": one.reason,
        }));
    }
    refused.sort_by_key(|one| one["index"].as_u64());
    let counts = done.counts();
    let record::Counts {
        out,
        linked,
        redated,
        stood,
        unchanged,
    } = counts;
    let said = if counts.changed() == 0 {
        format!(
            "Nothing changed: of {given} given, {unchanged} already stood so and {} could not be recorded.",
            refused.len()
        )
    } else {
        format!(
            "Recorded as one gesture: {out} out, {linked} with a link only, {redated} given the day they went out, {stood} closed or opened, {unchanged} already so, {} refused. One undo in kilna takes it back.",
            refused.len()
        )
    };
    compact(&json!({
        "said": said,
        "recorded": done.recorded,
        "refused": refused,
    }))
}

/// The releases a call names: the list given, or the list in its file - a
/// facts file the script that put them up wrote, so no link is retyped.
fn said_of(args: &Map<String, Value>) -> Result<Vec<Said>> {
    let mut said: Vec<Said> = match args.get("releases") {
        None | Some(Value::Null) => Vec::new(),
        Some(list) => {
            serde_json::from_value(list.clone()).map_err(|_| Error::refused("mcp.factsNotArray"))?
        }
    };
    if let Some(path) = arg(args, "file") {
        let text = read_file(path)?;
        let from_file: Vec<Said> = serde_json::from_str(&text).map_err(|why| {
            Error::refused("mcp.factsUnread")
                .param("path", path)
                .param("why", why.to_string())
        })?;
        said.extend(from_file);
    }
    if said.is_empty() {
        return Err(Error::refused("mcp.factsNotArray"));
    }
    Ok(said)
}

/// A file an agent named, as text.
fn read_file(path: &str) -> Result<String> {
    let bytes = std::fs::read(Path::new(path)).map_err(|cause| {
        Error::refused("mcp.fileUnread")
            .param("path", path)
            .param("cause", cause.to_string())
    })?;
    Ok(crate::plan_import::text_of(&bytes))
}

/// One release named, as the fact kilna checks.
fn fact_of(call: &Call, said: Said) -> Result<ReleaseFact> {
    let given = |value: Option<String>| {
        value
            .map(|text| text.trim().to_owned())
            .filter(|text| !text.is_empty())
    };
    let url = given(said.url);
    let availability = given(said.availability);
    let out_on = given(said.out_on);
    if url.is_none() && availability.is_none() && out_on.is_none() {
        return Err(Error::refused("mcp.missingArg").param("key", "url"));
    }
    let openness = availability
        .map(|word| {
            Ok::<_, Error>(Openness {
                closed: Closed::read(&word).ok_or_else(|| {
                    Error::refused("release.badAvailability").param("value", word.as_str())
                })?,
                since: given(said.since),
                seen: super::calendar::today_for(call.config).to_string(),
                reason: given(said.reason),
            })
        })
        .transpose()?;
    let release_id = match (given(said.release), given(said.work)) {
        (Some(id), _) => id,
        (None, Some(named)) => {
            let work = find_work(call.conn, &call.profile.id, &named)?;
            crate::release::of_work(call.conn, &work.id)?
                .ok_or_else(|| {
                    Error::refused("mcp.workHasNothingToRecord").param("title", work.title.clone())
                })?
                .id
        }
        (None, None) => return Err(Error::refused("mcp.factNamesNothing")),
    };
    Ok(ReleaseFact {
        release_id,
        url,
        out_on,
        door: given(said.door),
        openness,
    })
}

/// What a client is told of `record_analytics`.
pub(super) fn record_analytics_told() -> Told {
    Told::new(
        "Record the numbers a platform counted: its export of a channel's videos as CSV - \
         the YouTube Studio table, with the video's id in `Content` and its title beside it. \
         Each row is matched to a release by the video's id in the release's link, else by \
         the exact title, and its numbers are kept on that release, read in the window \
         beside it. Not a proposal: written at once, as one gesture with one line in the \
         history naming you, which one undo in kilna takes back. The answer says how many \
         rows were matched and how, and lists those that were not.",
        json!({
            "file": text_arg("The CSV export: its path, absolute on this machine"),
        }),
        &["file"],
    )
}

/// `record_analytics`: a platform's export of numbers, kept on the releases
/// its rows are matched to - by the video's id in a release's link, else by
/// the exact title.
pub(super) fn record_analytics(call: &Call) -> Result<String> {
    let path = required(call.args, "file")?;
    let text = read_file(path)?;
    let import = crate::analytics::read(call.conn, &call.profile.id, &text)?;
    let kept = record::analytics(call.conn, &client(call), &import)?;
    let by = |how: &str| {
        import
            .rows
            .iter()
            .filter(|row| row.by.as_deref() == Some(how))
            .count()
    };
    let unmatched: Vec<Value> = import
        .rows
        .iter()
        .filter(|row| row.release_id.is_none())
        .map(|row| json!({ "line": row.line, "video": row.video_id, "title": row.title }))
        .collect();
    compact(&json!({
        "said": if kept == 0 {
            "No row was matched to a release: nothing was kept.".to_owned()
        } else {
            format!(
                "Kept the numbers of {kept} release{} as one gesture. One undo in kilna takes it back.",
                if kept == 1 { "" } else { "s" }
            )
        },
        "kept": kept,
        "columns": import.columns,
        "rows": import.rows.len(),
        "matched_by_id": by("id"),
        "matched_by_title": by("title"),
        "unmatched_total": unmatched.len(),
        "unmatched": unmatched.into_iter().take(UNMATCHED_SHOWN).collect::<Vec<_>>(),
    }))
}
