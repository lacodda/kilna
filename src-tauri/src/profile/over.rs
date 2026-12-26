//! A profile written over another (v1.40, ADR 0209): a document that says
//! `extends` holds what is its own, and the rest is the base's.
//!
//! The rule is a JSON merge patch (RFC 7386) with one thing added: a list
//! whose entries name themselves is merged entry by entry, by the key.
//!
//! - A field is the document's when it says one, the base's when it does not,
//!   and gone when the document says `null`.
//! - An entry the base has too is merged into it in its place, so a renamed
//!   axis is its key and its new name. One the base does not have stands
//!   after the entry written before it, or at the end when it is the first.
//! - `{ "key": "melody", "removed": true }` takes an entry out.
//! - An entry of only its key changes nothing in it and says where it stands:
//!   entries written in an order of their own come out in that order.
//! - A list of anything else - answers, colours - is replaced whole.
//!
//! [`own`] is the way back: what a whole document says that its base does
//! not. It answers only what [`over`] reads back as the same document.

use serde_json::{Map, Value};

use super::config::ProfileConfig;
use crate::error::Result;

/// The word that takes an entry of the base out.
const REMOVED: &str = "removed";

/// What an entry of a list calls itself by: its key, or, for a block of a
/// composition, the type it is picked from.
fn name_of(entry: &Value) -> Option<(&'static str, &str)> {
    ["key", "type"]
        .into_iter()
        .find_map(|field| Some((field, entry.get(field)?.as_str()?)))
}

fn key_of(entry: &Value) -> Option<&str> {
    name_of(entry).map(|(_, key)| key)
}

/// Whether every entry of a list names itself. An empty list does too: it is
/// a list with nothing said about it.
fn keyed(list: &[Value]) -> bool {
    list.iter().all(|entry| key_of(entry).is_some())
}

fn position(list: &[Value], key: &str) -> Option<usize> {
    list.iter().position(|entry| key_of(entry) == Some(key))
}

/// `own` written over `base`.
pub fn over(base: &Value, own: &Value) -> Value {
    match (base, own) {
        (Value::Object(base), Value::Object(own)) => {
            let mut out = base.clone();
            for (field, said) in own {
                if said.is_null() {
                    out.remove(field);
                } else {
                    let below = base.get(field).unwrap_or(&Value::Null);
                    out.insert(field.clone(), over(below, said));
                }
            }
            Value::Object(out)
        }
        (Value::Array(base), Value::Array(own)) if keyed(base) && keyed(own) => {
            Value::Array(lists(base, own))
        }
        // A list the base does not have at all: nothing to merge into, and
        // the words of the merge are not left standing in it.
        (_, Value::Array(own)) if keyed(own) => Value::Array(lists(&[], own)),
        (_, Value::Object(own)) => over(&Value::Object(Map::new()), &Value::Object(own.clone())),
        _ => own.clone(),
    }
}

fn lists(base: &[Value], own: &[Value]) -> Vec<Value> {
    let mut out = base.to_vec();
    let mut before: Option<String> = None;
    for said in own {
        let Some(key) = key_of(said) else { continue };
        if said.get(REMOVED) == Some(&Value::Bool(true)) {
            out.retain(|entry| key_of(entry) != Some(key));
            continue;
        }
        let after = before.as_deref().and_then(|key| position(&out, key));
        match (position(&out, key), after) {
            (Some(at), after) => {
                out[at] = over(&out[at], said);
                if let Some(after) = after.filter(|after| at < *after) {
                    let entry = out.remove(at);
                    // Taken out from above it, the one it follows has moved up.
                    out.insert(after, entry);
                }
            }
            (None, Some(after)) => out.insert(after + 1, over(&Value::Null, said)),
            (None, None) => out.push(over(&Value::Null, said)),
        }
        before = Some(key.to_owned());
    }
    out
}

/// What `whole` says that `base` does not; `None` when they say the same.
fn apart(base: &Value, whole: &Value) -> Option<Value> {
    if base == whole {
        return None;
    }
    match (base, whole) {
        (Value::Object(base), Value::Object(whole)) => {
            let mut out = Map::new();
            for (field, said) in whole {
                match base.get(field) {
                    // `null` is how the document says "without it".
                    None if said.is_null() => {}
                    None => {
                        out.insert(field.clone(), said.clone());
                    }
                    Some(below) => {
                        if let Some(own) = apart(below, said) {
                            out.insert(field.clone(), own);
                        }
                    }
                }
            }
            for field in base.keys().filter(|field| !whole.contains_key(*field)) {
                out.insert(field.clone(), Value::Null);
            }
            Some(Value::Object(out))
        }
        (Value::Array(base), Value::Array(whole)) if keyed(base) && keyed(whole) => {
            let short = said_apart(base, whole, false);
            Some(Value::Array(if lists(base, &short) == *whole {
                short
            } else {
                // An order of its own: every entry named, in that order.
                said_apart(base, whole, true)
            }))
        }
        _ => Some(whole.clone()),
    }
}

/// The entries of a list that differ from the base's: changed, added - each
/// with the entry it stands after, when that one says nothing itself - and
/// taken out. `all` names every entry, for its place.
fn said_apart(base: &[Value], whole: &[Value], all: bool) -> Vec<Value> {
    let place = |entry: &Value| {
        name_of(entry).map(|(field, key)| {
            Value::Object(Map::from_iter([(
                field.to_owned(),
                Value::String(key.to_owned()),
            )]))
        })
    };
    let mut out: Vec<Value> = Vec::new();
    for entry in base {
        let Some(key) = key_of(entry) else { continue };
        if position(whole, key).is_none()
            && let Some(Value::Object(mut gone)) = place(entry)
        {
            gone.insert(REMOVED.to_owned(), Value::Bool(true));
            out.push(Value::Object(gone));
        }
    }
    let mut before: Option<&Value> = None;
    for entry in whole {
        let Some((field, key)) = name_of(entry) else {
            continue;
        };
        let below = position(base, key).map(|at| &base[at]);
        match below {
            None => {
                if let Some(before) = before {
                    let named = out.last().and_then(key_of) == key_of(before);
                    if !named {
                        out.extend(place(before));
                    }
                }
                out.push(entry.clone());
            }
            Some(below) => match apart(below, entry) {
                Some(Value::Object(mut own)) => {
                    own.insert(field.to_owned(), Value::String(key.to_owned()));
                    out.push(Value::Object(own));
                }
                _ if all => out.extend(place(entry)),
                _ => {}
            },
        }
        before = Some(entry);
    }
    out
}

/// What a whole profile says that its base does not, as the `config` of a
/// document that extends it. `None` when the rule cannot say it - a list
/// holding a key twice - and the document is then written whole.
pub fn own(base: &ProfileConfig, whole: &ProfileConfig) -> Result<Option<Value>> {
    let base = serde_json::to_value(base)?;
    let whole = serde_json::to_value(whole)?;
    let own = apart(&base, &whole).unwrap_or_else(|| Value::Object(Map::new()));
    let read: Option<ProfileConfig> = serde_json::from_value(over(&base, &own)).ok();
    let same = match read {
        Some(read) => serde_json::to_value(read)? == whole,
        None => false,
    };
    Ok(same.then_some(own))
}

/// A whole profile out of what a document says and the base it extends.
///
/// The document may be of an older format than the base, which is always this
/// build's: the parser then lifts both, and what is lifted already it leaves.
pub fn whole(base: &ProfileConfig, own: &Value) -> Result<Value> {
    Ok(over(&serde_json::to_value(base)?, own))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn shipped(key: &str) -> ProfileConfig {
        crate::profile::builtin()
            .unwrap()
            .into_iter()
            .find(|profile| profile.key == key)
            .unwrap()
            .config
    }

    #[test]
    fn what_is_not_said_is_the_bases_and_null_takes_away() {
        let base = json!({ "a": 1, "b": { "x": 1, "y": 2 }, "c": [1, 2] });
        assert_eq!(
            over(&base, &json!({ "b": { "x": 5, "y": null }, "c": [3] })),
            json!({ "a": 1, "b": { "x": 5 }, "c": [3] })
        );
        assert_eq!(over(&base, &json!({})), base);
    }

    #[test]
    fn entries_are_merged_by_their_keys_and_stand_where_they_are_written() {
        let base = json!([
            { "key": "idea", "label": "Idea" },
            { "key": "draft", "label": "Draft", "colour": "blue" },
            { "key": "ready", "label": "Ready" }
        ]);
        let own = json!([
            { "key": "ready", "removed": true },
            { "key": "idea" },
            { "key": "demo", "label": "Demo" },
            { "key": "draft", "label": "Writing" }
        ]);
        assert_eq!(
            over(&base, &own),
            json!([
                { "key": "idea", "label": "Idea" },
                { "key": "demo", "label": "Demo" },
                { "key": "draft", "label": "Writing", "colour": "blue" }
            ])
        );
        // The words of the merge do not stay in a list the base lacks.
        assert_eq!(
            over(
                &json!({}),
                &json!({ "l": [{ "key": "a", "removed": true }, { "key": "b", "n": null }] })
            ),
            json!({ "l": [{ "key": "b" }] })
        );
    }

    #[test]
    fn what_is_said_apart_is_short_and_reads_back() {
        let list = |keys: &[&str]| {
            Value::Array(
                keys.iter()
                    .map(|key| json!({ "key": key, "label": key }))
                    .collect(),
            )
        };
        let base = list(&["a", "b", "c", "d"]);
        for (keys, said) in [
            (&["a", "b", "new", "c", "d"][..], 2),
            (&["a", "c", "d"][..], 1),
            (&["a", "b", "c", "d", "new"][..], 2),
            // An order of its own names every entry.
            (&["d", "c", "b", "a"][..], 4),
            (&["new", "a", "b", "c", "d"][..], 5),
            (&[][..], 4),
        ] {
            let whole = list(keys);
            let own = apart(&base, &whole).unwrap();
            assert_eq!(over(&base, &own), whole, "{keys:?} through {own}");
            assert_eq!(own.as_array().unwrap().len(), said, "{keys:?} as {own}");
        }
        assert_eq!(apart(&base, &base), None);
    }

    /// Every craft kilna ships can be told over every other: the furthest two
    /// documents get from each other.
    #[test]
    fn every_shipped_profile_reads_back_over_any_other() {
        let shipped = crate::profile::builtin().unwrap();
        for base in &shipped {
            for whole in &shipped {
                let own = own(&base.config, &whole.config)
                    .unwrap()
                    .unwrap_or_else(|| panic!("{} over {}", whole.key, base.key));
                let read: ProfileConfig =
                    serde_json::from_value(super::whole(&base.config, &own).unwrap()).unwrap();
                assert_eq!(
                    serde_json::to_value(read).unwrap(),
                    serde_json::to_value(&whole.config).unwrap(),
                    "{} over {}",
                    whole.key,
                    base.key
                );
                if base.key == whole.key {
                    assert_eq!(own, json!({}));
                }
            }
        }
    }

    #[test]
    fn an_edited_profile_is_told_by_its_edits() {
        let base = shipped("music");
        let mut mine = base.clone();
        mine.work_kinds[0].label = "Track".into();
        let dropped = mine.work_kinds[0].axes.remove(0).key;
        let kind = mine.work_kinds[0].key.clone();

        let own = own(&base, &mine).unwrap().unwrap();

        assert_eq!(
            own,
            json!({ "work_kinds": [
                { "key": kind, "label": "Track", "axes": [{ "key": dropped, "removed": true }] }
            ] })
        );
    }
}
