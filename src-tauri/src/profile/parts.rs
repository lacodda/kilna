//! The parts of a shipped profile that an upgrade fills in where they are
//! missing, remembered once a space has had them (v1.40, ADR 0211).
//!
//! An upgrade's steps read a blank as a space made before the part shipped,
//! and fill it: a kind without a cover gets one. They could not tell it from
//! a part its owner took out, so a cover switched off was back at the next
//! start. Each part a space holds is now written down beside the entries it
//! was given ([`super::shipped::Ledger`]); one written down and missing was
//! taken out, and the steps are shown a shipped profile without it.

use serde_json::Value;

use super::config::ProfileConfig;
use super::shipped::Ledger;
use crate::error::Result;
use crate::origin::Given;

/// The name the parts stand under in the ledger, their way as the key:
/// `work_kinds/video/cover`.
const PARTS: &str = "parts";

/// What a kind of work says by itself or leaves unsaid.
const OF_A_KIND: [&str; 11] = [
    "cover",
    "frame",
    "excerpt",
    "conception",
    "lab",
    "shot_types",
    "layers",
    "scene_blocks",
    "made_title",
    "folder",
    "file",
];

/// The shipped profile as a space's upgrade is to read it: without the parts
/// the space has had and its owner took out.
pub(super) fn left_in(
    shipped: &ProfileConfig,
    stored: &ProfileConfig,
    ledger: &Ledger,
) -> Result<ProfileConfig> {
    let held = parts(&serde_json::to_value(stored)?);
    let mut ship = serde_json::to_value(shipped)?;
    let mut taken_out: Vec<String> = parts(&ship)
        .into_iter()
        .filter(|part| ledger.get(PARTS, part).is_some() && !held.contains(part))
        .collect();
    if taken_out.is_empty() {
        return Ok(shipped.clone());
    }
    // A rule is a path inside the folder it was written for.
    let rules: Vec<String> = taken_out
        .iter()
        .filter_map(|part| part.strip_suffix("/folder"))
        .map(|kind| format!("{kind}/file"))
        .collect();
    taken_out.extend(rules);
    for part in &taken_out {
        let way: Vec<&str> = part.split('/').collect();
        take_out(&mut ship, &way);
    }
    Ok(serde_json::from_value(ship)?)
}

/// Write down the shipped parts a space holds; in a `whole` document - a type
/// of its maker's, a profile stood on another base - the ones it lacks too,
/// since it lacks them on purpose.
pub(super) fn note(
    ledger: &mut Ledger,
    stored: &ProfileConfig,
    shipped: &ProfileConfig,
    whole: bool,
) -> Result<()> {
    let held = parts(&serde_json::to_value(stored)?);
    for part in parts(&serde_json::to_value(shipped)?) {
        if whole || held.contains(&part) {
            ledger.set(
                PARTS,
                &part,
                Some(Given {
                    digest: String::new(),
                    kept: None,
                }),
            );
        }
    }
    Ok(())
}

/// Every part a document has, by the way to it.
fn parts(doc: &Value) -> Vec<String> {
    let mut out: Vec<String> = keyed(doc, "boards")
        .map(|(key, _)| format!("boards/{key}"))
        .collect();
    for (key, kind) in keyed(doc, "work_kinds") {
        let at = format!("work_kinds/{key}");
        for field in OF_A_KIND {
            if kind.get(field).is_some_and(says) {
                out.push(format!("{at}/{field}"));
            }
        }
        for (role, _) in keyed(kind, "version_roles") {
            out.push(format!("{at}/version_roles/{role}"));
        }
        for board in kind
            .pointer("/conception/boards")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            out.push(format!("{at}/conception/boards/{board}"));
        }
        for (door, release_kind) in keyed(kind, "release_kinds") {
            for (field, _) in keyed(release_kind, "fields") {
                out.push(format!("{at}/release_kinds/{door}/fields/{field}"));
            }
        }
        out.push(at);
    }
    out
}

/// The entries of a list that name themselves, with their keys.
fn keyed<'a>(doc: &'a Value, list: &str) -> impl Iterator<Item = (&'a str, &'a Value)> {
    doc.get(list)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|entry| Some((entry.get("key")?.as_str()?, entry)))
}

/// Whether a value says anything: an empty list and a flag that is off are
/// what a document without the field reads as.
fn says(value: &Value) -> bool {
    match value {
        Value::Null | Value::Bool(false) => false,
        Value::Array(entries) => !entries.is_empty(),
        _ => true,
    }
}

/// Take what stands at the end of `way` out of a document. A way that leads
/// nowhere - through a part taken out before it - takes nothing.
fn take_out(doc: &mut Value, way: &[&str]) {
    let Some((step, rest)) = way.split_first() else {
        return;
    };
    match doc {
        Value::Object(fields) if rest.is_empty() => {
            fields.remove(*step);
        }
        Value::Object(fields) => {
            if let Some(next) = fields.get_mut(*step) {
                take_out(next, rest);
            }
        }
        Value::Array(entries) => {
            let named = |entry: &Value| {
                entry.as_str() == Some(step)
                    || entry.get("key").and_then(Value::as_str) == Some(step)
            };
            let Some(at) = entries.iter().position(named) else {
                return;
            };
            if rest.is_empty() {
                entries.remove(at);
            } else {
                take_out(&mut entries[at], rest);
            }
        }
        _ => {}
    }
}
