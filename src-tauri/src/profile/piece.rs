//! A piece of a profile's document, named by a path (v0.187, ADR 0107).
//!
//! The document is the owner's: a list of statuses, the marks, a skill's
//! method, the hours of the rhythm. An agent changes a piece of it rather
//! than the whole - `rhythm/hours`, `prompts/critique/method`,
//! `marks/for-shorts` - so a proposal says exactly what moves, and keeping it
//! cannot carry back what someone changed elsewhere in the meantime.
//!
//! A path is its steps joined by `/`. A step into an object is a field's
//! name; a step into a list is the `key` of an entry, as every list the
//! profile keeps entries of is keyed - the same entry wherever it stands -
//! or, in a list of entries without keys, a place counted from 0.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::config::ProfileConfig;
use crate::error::{Error, Result};

/// One change of a profile's document: the piece at `path` as it stood when
/// proposed, and what it becomes. None on one side is a piece not there: an
/// entry added, or one taken out.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
pub struct ProfileChange {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "unknown")]
    pub was: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "unknown")]
    pub becomes: Option<Value>,
}

/// The steps of a path. Refused when it names nothing: empty, or with an
/// empty step.
pub fn steps(path: &str) -> Result<Vec<String>> {
    let trimmed = path.trim().trim_start_matches('/');
    let steps: Vec<String> = trimmed.split('/').map(str::to_owned).collect();
    if trimmed.is_empty() || steps.iter().any(|step| step.trim().is_empty()) {
        return Err(Error::refused("profile.badPath").param("path", path.to_owned()));
    }
    Ok(steps)
}

/// The piece at `path`, for a reader: refused with what is there instead
/// when the path names nothing.
pub fn read<'a>(document: &'a Value, path: &str) -> Result<&'a Value> {
    let steps = steps(path)?;
    let mut reached = document;
    for (depth, step) in steps.iter().enumerate() {
        reached = child(reached, step).ok_or_else(|| missing(&steps[..=depth], reached))?;
    }
    Ok(reached)
}

/// The piece at `steps`, when there is one.
pub fn get<'a>(document: &'a Value, steps: &[String]) -> Option<&'a Value> {
    steps
        .iter()
        .try_fold(document, |reached, step| child(reached, step))
}

/// Put `value` at `steps`, or take the piece there out when it is `None`.
///
/// Everything above the piece must be there: a path is a place in the
/// document as it is, not a shape to build. An entry new to a list is added
/// at its end, with the key its path names.
pub fn put(document: &mut Value, steps: &[String], value: Option<Value>) -> Result<()> {
    let (last, above) = steps
        .split_last()
        .ok_or_else(|| Error::refused("profile.badPath").param("path", ""))?;
    let mut reached = &mut *document;
    for (depth, step) in above.iter().enumerate() {
        if child(reached, step).is_none() {
            return Err(missing(&steps[..=depth], reached));
        }
        reached = child_mut(reached, step).expect("just found");
    }
    match reached {
        Value::Object(fields) => match value {
            Some(value) => {
                fields.insert(last.clone(), value);
            }
            None => {
                fields.remove(last);
            }
        },
        Value::Array(entries) => {
            let at = place(entries, last);
            match (at, value) {
                (Some(at), Some(value)) => {
                    entries[at] = keyed(value, last, entries_keyed(entries))?
                }
                (Some(at), None) => {
                    entries.remove(at);
                }
                // A new entry of a keyed list, by its key; of a list
                // without keys, at the place after its last. An empty list
                // says neither: a place is taken as a place, a name as a key.
                (None, Some(value)) => {
                    let next = last.parse::<usize>() == Ok(entries.len());
                    if entries_keyed(entries) || (entries.is_empty() && !next) {
                        entries.push(keyed(value, last, true)?);
                    } else if next {
                        entries.push(value);
                    } else {
                        return Err(missing(steps, reached));
                    }
                }
                (None, None) => {}
            }
        }
        _ => return Err(missing(steps, reached)),
    }
    Ok(())
}

/// The document with `changes` made, read back as a profile: refused when it
/// is not one, when it holds less than was said, or when the profile's rules
/// find something wrong with it - each problem said, as the editor says it.
///
/// Returns the document as the profile keeps it, and each change as it is
/// kept: what a path becomes is read back from the profile, so a change
/// shows what will be stored.
pub fn made(
    config: &ProfileConfig,
    changes: &[ProfileChange],
) -> Result<(ProfileConfig, Vec<ProfileChange>)> {
    let mut document = serde_json::to_value(config)?;
    for change in changes {
        put(&mut document, &steps(&change.path)?, change.becomes.clone())?;
    }
    let read: ProfileConfig = serde_json::from_value(document)
        .map_err(|why| Error::refused("profile.badShape").param("why", why.to_string()))?;
    super::check(&read)?;
    let kept = serde_json::to_value(&read)?;
    let mut said = Vec::with_capacity(changes.len());
    for change in changes {
        let steps = steps(&change.path)?;
        let stored = get(&kept, &steps).cloned();
        if let Some(becomes) = &change.becomes {
            let held = stored
                .as_ref()
                .and_then(|stored| lost(becomes, stored, &change.path));
            if let Some(at) = held.or_else(|| stored.is_none().then(|| change.path.clone())) {
                return Err(Error::refused("profile.notKept")
                    .param("path", change.path.clone())
                    .param("at", at));
            }
        }
        said.push(ProfileChange {
            path: change.path.clone(),
            was: change.was.clone(),
            becomes: stored,
        });
    }
    Ok((read, said))
}

/// Where `said` holds something `stored` does not - a field the profile has
/// no place for, a value it reads otherwise - as a path; none when all of
/// it is kept. What the profile adds of its own (a default) is not a loss.
fn lost(said: &Value, stored: &Value, at: &str) -> Option<String> {
    match (said, stored) {
        (Value::Object(said), Value::Object(stored)) => said.iter().find_map(|(key, value)| {
            let here = format!("{at}/{key}");
            match stored.get(key) {
                Some(kept) => lost(value, kept, &here),
                None if value.is_null() => None,
                None => Some(here),
            }
        }),
        (Value::Array(said), Value::Array(stored)) if said.len() == stored.len() => said
            .iter()
            .zip(stored)
            .enumerate()
            .find_map(|(index, (one, kept))| lost(one, kept, &format!("{at}/{index}"))),
        (Value::Number(said), Value::Number(stored)) => {
            (said.as_f64() != stored.as_f64()).then(|| at.to_owned())
        }
        _ => (said != stored).then(|| at.to_owned()),
    }
}

/// What a list or an object holds, as a path names it: the keys of its
/// entries, or its fields - for a refusal that says where to look.
fn names_at(document: &Value) -> Vec<String> {
    match document {
        Value::Object(fields) => fields.keys().cloned().collect(),
        Value::Array(entries) if entries_keyed(entries) => entries
            .iter()
            .filter_map(|entry| entry.get("key").and_then(Value::as_str).map(str::to_owned))
            .collect(),
        Value::Array(entries) => (0..entries.len()).map(|at| at.to_string()).collect(),
        _ => Vec::new(),
    }
}

fn child<'a>(reached: &'a Value, step: &str) -> Option<&'a Value> {
    match reached {
        Value::Object(fields) => fields.get(step),
        Value::Array(entries) => place(entries, step).map(|at| &entries[at]),
        _ => None,
    }
}

fn child_mut<'a>(reached: &'a mut Value, step: &str) -> Option<&'a mut Value> {
    match reached {
        Value::Object(fields) => fields.get_mut(step),
        Value::Array(entries) => place(entries, step).map(move |at| &mut entries[at]),
        _ => None,
    }
}

/// Where in a list the entry a step names stands: by its key in a list of
/// keyed entries, by its place in one without.
fn place(entries: &[Value], step: &str) -> Option<usize> {
    if entries_keyed(entries) {
        entries
            .iter()
            .position(|entry| entry.get("key").and_then(Value::as_str) == Some(step))
    } else {
        step.parse::<usize>().ok().filter(|at| *at < entries.len())
    }
}

/// A list of entries that each have a key.
fn entries_keyed(entries: &[Value]) -> bool {
    !entries.is_empty()
        && entries
            .iter()
            .all(|entry| entry.get("key").and_then(Value::as_str).is_some())
}

/// An entry put into a keyed list carries the key its path names: given it
/// when it says none, refused when it says another.
fn keyed(mut value: Value, step: &str, in_keyed: bool) -> Result<Value> {
    if !in_keyed {
        return Ok(value);
    }
    let Value::Object(fields) = &mut value else {
        return Ok(value);
    };
    match fields.get("key").and_then(Value::as_str) {
        None => {
            fields.insert("key".into(), Value::String(step.to_owned()));
        }
        Some(key) if key == step => {}
        Some(key) => {
            return Err(Error::refused("profile.keyNotPath")
                .param("key", key.to_owned())
                .param("step", step.to_owned()));
        }
    }
    Ok(value)
}

/// A path that names nothing at `steps`, with what `above` - the piece the
/// last step was taken from - holds instead.
fn missing(steps: &[String], above: &Value) -> Error {
    let known = names_at(above);
    if known.is_empty() {
        return Error::refused("profile.pathPastValue").param("path", steps.join("/"));
    }
    Error::refused("profile.noSuchPath")
        .param("path", steps.join("/"))
        .param("known", known.join(", "))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn at(path: &str) -> Vec<String> {
        steps(path).unwrap()
    }

    #[test]
    fn a_path_steps_into_objects_by_field_and_lists_by_key_or_place() {
        let document = json!({
            "marks": [{ "key": "priority", "label": "Priority" }],
            "rhythm": { "hours": [{ "time": "12:00" }, { "time": "18:00" }] },
        });

        assert_eq!(
            get(&document, &at("/marks/priority/label")),
            Some(&json!("Priority"))
        );
        assert_eq!(
            get(&document, &at("rhythm/hours/1/time")),
            Some(&json!("18:00"))
        );
        assert_eq!(get(&document, &at("marks/nothing")), None);
        assert_eq!(get(&document, &at("rhythm/hours/2")), None);
    }

    #[test]
    fn a_piece_is_put_replaced_added_and_taken_out() {
        let mut document = json!({
            "marks": [{ "key": "priority", "label": "Priority" }],
            "rhythm": { "every_days": 3 },
        });

        put(&mut document, &at("rhythm/every_days"), Some(json!(2))).unwrap();
        put(
            &mut document,
            &at("marks/new"),
            Some(json!({ "label": "New" })),
        )
        .unwrap();
        put(&mut document, &at("marks/priority"), None).unwrap();

        assert_eq!(
            document,
            json!({
                "marks": [{ "key": "new", "label": "New" }],
                "rhythm": { "every_days": 2 },
            })
        );
    }

    #[test]
    fn an_empty_list_takes_a_place_as_a_place_and_a_name_as_a_key() {
        let mut document = json!({ "hours": [], "marks": [] });

        put(
            &mut document,
            &at("hours/0"),
            Some(json!({ "time": "10:00" })),
        )
        .unwrap();
        put(
            &mut document,
            &at("hours/1"),
            Some(json!({ "time": "08:00" })),
        )
        .unwrap();
        put(
            &mut document,
            &at("marks/live"),
            Some(json!({ "label": "Live" })),
        )
        .unwrap();

        assert_eq!(
            document,
            json!({
                "hours": [{ "time": "10:00" }, { "time": "08:00" }],
                "marks": [{ "key": "live", "label": "Live" }],
            })
        );
        let refused = put(&mut document, &at("hours/5"), Some(json!({}))).unwrap_err();
        assert_eq!(refused.refusal().unwrap().code, "profile.noSuchPath");
    }

    #[test]
    fn a_path_is_a_place_that_is_there() {
        let mut document = json!({ "marks": [{ "key": "priority" }] });

        let refused = put(&mut document, &at("rhythm/hours"), Some(json!([]))).unwrap_err();
        assert_eq!(refused.refusal().unwrap().code, "profile.noSuchPath");
        assert_eq!(refused.refusal().unwrap().params["path"], "rhythm");

        let refused = put(
            &mut document,
            &at("marks/other"),
            Some(json!({ "key": "else" })),
        )
        .unwrap_err();
        assert_eq!(refused.refusal().unwrap().code, "profile.keyNotPath");

        for path in ["", "/", "marks//label"] {
            assert_eq!(
                steps(path).unwrap_err().refusal().unwrap().code,
                "profile.badPath",
                "{path:?}"
            );
        }
    }

    #[test]
    fn what_the_profile_has_no_place_for_is_named() {
        let said = json!({ "label": "x", "colour": "red", "nope": 1 });
        let stored = json!({ "label": "x", "colour": "red", "icon": "star" });

        assert_eq!(lost(&said, &stored, "marks/a"), Some("marks/a/nope".into()));
        assert_eq!(lost(&json!({ "label": "x" }), &stored, "marks/a"), None);
        assert_eq!(lost(&json!(3), &json!(3.0), "x"), None);
    }
}
