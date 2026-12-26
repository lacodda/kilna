//! What one whole profile says otherwise than another, thing by thing, and the
//! first of them with only some of it taken (v1.40, ADR 0212).
//!
//! A type is renewed from the space that outgrew it, and the person says which
//! of the differences go in. A difference is an entry of a list - added, taken
//! out, or reading otherwise - or a part of the profile that stands in no
//! list. An entry's own words and the entries inside it are told apart: a kind
//! of work renamed is one thing, a status added to it another.
//!
//! [`between`] names them and [`taking`] writes the named ones over the first
//! profile. Both walk the documents by one rule, so everything named and taken
//! makes the second profile, word for word.

use std::collections::BTreeSet;

use serde::Serialize;
use serde_json::{Map, Value};

use super::config::{Label, ProfileConfig};
use crate::error::Result;

/// What happened to a thing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
#[ts(rename = "DifferenceHow")]
pub enum How {
    Added,
    Changed,
    Removed,
    /// The entries both have stand in another order.
    Moved,
}

/// One difference between two profiles.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[ts(rename = "ProfileDifference")]
pub struct Change {
    /// What it is taken by.
    pub id: String,
    /// The list it is in - `prompts`, `work_kinds/song/axes` - and empty for a
    /// part of the profile that stands in no list.
    pub collection: String,
    /// The entry's key; for a part in no list, its field; empty for the order
    /// of a list.
    pub key: String,
    pub how: How,
    /// What it says in the first profile and in the second, without the lists
    /// inside it: those are told by themselves.
    #[ts(type = "Record<string, unknown> | null")]
    pub was: Option<Value>,
    #[ts(type = "Record<string, unknown> | null")]
    pub now: Option<Value>,
    /// The entry it stands after, for one that was added.
    pub after: Option<Label>,
}

fn key_of(entry: &Value) -> Option<&str> {
    entry
        .get("key")
        .or_else(|| entry.get("type"))
        .and_then(Value::as_str)
}

fn find<'a>(list: &'a [Value], key: &str) -> Option<&'a Value> {
    list.iter().find(|entry| key_of(entry) == Some(key))
}

/// A value as a list of entries that name themselves; a field that is not
/// there is such a list with nothing in it. `None` for anything else.
fn entries(value: Option<&Value>) -> Option<&[Value]> {
    match value {
        None => Some(&[]),
        Some(Value::Array(list)) if list.iter().all(|entry| key_of(entry).is_some()) => Some(list),
        Some(_) => None,
    }
}

/// Both values as lists of entries, when either of them holds one.
fn both_lists<'a>(
    was: Option<&'a Value>,
    now: Option<&'a Value>,
) -> Option<(&'a [Value], &'a [Value])> {
    let (was, now) = (entries(was)?, entries(now)?);
    (!was.is_empty() || !now.is_empty()).then_some((was, now))
}

/// An entry without the lists of entries inside it.
fn bare(entry: &Value) -> Value {
    match entry {
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .filter(|(_, value)| entries(Some(value)).is_none_or(<[Value]>::is_empty))
                .map(|(field, value)| (field.clone(), bare(value)))
                .collect(),
        ),
        other => other.clone(),
    }
}

fn called(entry: &Value) -> Option<Label> {
    ["label", "title", "name"]
        .into_iter()
        .find_map(|field| serde_json::from_value(entry.get(field)?.clone()).ok())
        .or_else(|| key_of(entry).map(Into::into))
}

/// The keys both lists have, in the order of the first.
fn shared<'a>(list: &'a [Value], other: &[Value]) -> Vec<&'a str> {
    list.iter()
        .filter_map(key_of)
        .filter(|key| find(other, key).is_some())
        .collect()
}

fn order_of(at: &str) -> String {
    format!("{at}/")
}

/// The fields of two objects, each once, in the order they are written.
fn fields<'a>(was: &'a Map<String, Value>, now: &'a Map<String, Value>) -> Vec<&'a String> {
    was.keys()
        .chain(now.keys().filter(|field| !was.contains_key(*field)))
        .collect()
}

/// The differences inside two values; whether anything outside the lists in
/// them differs is the answer, for whoever owns those words.
fn walk(was: &Value, now: &Value, at: &str, out: &mut Vec<Change>) -> bool {
    let (Value::Object(old), Value::Object(new)) = (was, now) else {
        return was != now;
    };
    let mut own = false;
    for field in fields(old, new) {
        let (was, now) = (old.get(field), new.get(field));
        if was == now {
            continue;
        }
        let way = if at.is_empty() {
            field.clone()
        } else {
            format!("{at}/{field}")
        };
        if let Some((was, now)) = both_lists(was, now) {
            walk_list(was, now, &way, out);
        } else if let (Some(was @ Value::Object(_)), Some(now @ Value::Object(_))) = (was, now) {
            own |= walk(was, now, &way, out);
        } else {
            own = true;
        }
    }
    own
}

fn walk_list(was: &[Value], now: &[Value], at: &str, out: &mut Vec<Change>) {
    let mut before: Option<&Value> = None;
    for entry in now {
        let Some(key) = key_of(entry) else { continue };
        let id = format!("{at}/{key}");
        match find(was, key) {
            None => out.push(Change {
                id,
                collection: at.to_owned(),
                key: key.to_owned(),
                how: How::Added,
                was: None,
                now: Some(bare(entry)),
                after: before.and_then(called),
            }),
            Some(old) => {
                let place = out.len();
                if walk(old, entry, &id, out) {
                    out.insert(
                        place,
                        Change {
                            id,
                            collection: at.to_owned(),
                            key: key.to_owned(),
                            how: How::Changed,
                            was: Some(bare(old)),
                            now: Some(bare(entry)),
                            after: None,
                        },
                    );
                }
            }
        }
        before = Some(entry);
    }
    for entry in was {
        let Some(key) = key_of(entry) else { continue };
        if find(now, key).is_none() {
            out.push(Change {
                id: format!("{at}/{key}"),
                collection: at.to_owned(),
                key: key.to_owned(),
                how: How::Removed,
                was: Some(bare(entry)),
                now: None,
                after: None,
            });
        }
    }
    if shared(was, now) != shared(now, was) {
        out.push(Change {
            id: order_of(at),
            collection: at.to_owned(),
            key: String::new(),
            how: How::Moved,
            was: None,
            now: None,
            after: None,
        });
    }
}

/// What `now` says otherwise than `was`, in the order the profile is written.
pub fn between(was: &ProfileConfig, now: &ProfileConfig) -> Result<Vec<Change>> {
    let (was, now) = (serde_json::to_value(was)?, serde_json::to_value(now)?);
    let (Value::Object(was), Value::Object(now)) = (&was, &now) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for field in fields(was, now) {
        let (old, new) = (was.get(field), now.get(field));
        if old == new {
            continue;
        }
        if let Some((old, new)) = both_lists(old, new) {
            walk_list(old, new, field, &mut out);
            continue;
        }
        let place = out.len();
        let nothing = Value::Null;
        if walk(
            old.unwrap_or(&nothing),
            new.unwrap_or(&nothing),
            field,
            &mut out,
        ) {
            let said = |value: Option<&Value>| {
                value.map(|value| Value::Object(Map::from_iter([(field.clone(), bare(value))])))
            };
            out.insert(
                place,
                Change {
                    id: field.clone(),
                    collection: String::new(),
                    key: field.clone(),
                    how: match (old, new) {
                        (None, _) => How::Added,
                        (_, None) => How::Removed,
                        _ => How::Changed,
                    },
                    was: said(old),
                    now: said(new),
                    after: None,
                },
            );
        }
    }
    Ok(out)
}

/// `was` with what is `picked` of `now`. `own` says whether the words outside
/// the lists are among it.
fn written(was: &Value, now: &Value, at: &str, own: bool, picked: &BTreeSet<&str>) -> Value {
    let (Value::Object(old), Value::Object(new)) = (was, now) else {
        return if own { now.clone() } else { was.clone() };
    };
    let mut out = old.clone();
    for field in fields(old, new) {
        let (was, now) = (old.get(field), new.get(field));
        if was == now {
            continue;
        }
        let way = if at.is_empty() {
            field.clone()
        } else {
            format!("{at}/{field}")
        };
        let next = if let Some((was, now)) = both_lists(was, now) {
            let next = written_list(was, now, &way, picked);
            // A list that was not there and stays empty is still not there.
            (!next.is_empty() || old.contains_key(field)).then_some(Value::Array(next))
        } else if let (Some(was @ Value::Object(_)), Some(now @ Value::Object(_))) = (was, now) {
            Some(written(was, now, &way, own, picked))
        } else if own {
            now.cloned()
        } else {
            was.cloned()
        };
        match next {
            Some(next) => out.insert(field.clone(), next),
            None => out.remove(field),
        };
    }
    Value::Object(out)
}

fn written_list(was: &[Value], now: &[Value], at: &str, picked: &BTreeSet<&str>) -> Vec<Value> {
    let taken = |key: &str| picked.contains(format!("{at}/{key}").as_str());
    let mut out: Vec<Value> = was
        .iter()
        .filter_map(|entry| {
            let key = key_of(entry)?;
            match find(now, key) {
                Some(next) => Some(written(
                    entry,
                    next,
                    &format!("{at}/{key}"),
                    taken(key),
                    picked,
                )),
                None if taken(key) => None,
                None => Some(entry.clone()),
            }
        })
        .collect();
    if picked.contains(order_of(at).as_str()) {
        out = ordered(out, now);
    }
    let mut before: Option<&str> = None;
    for entry in now {
        let Some(key) = key_of(entry) else { continue };
        if find(&out, key).is_none() && find(was, key).is_none() && taken(key) {
            let place = before
                .and_then(|key| out.iter().position(|one| key_of(one) == Some(key)))
                .map_or(0, |place| place + 1);
            out.insert(place, entry.clone());
        }
        if find(&out, key).is_some() {
            before = Some(key);
        }
    }
    out
}

/// A list with the entries `now` has too in the order they stand there; an
/// entry it does not have goes on following the one it followed.
fn ordered(list: Vec<Value>, now: &[Value]) -> Vec<Value> {
    let mut out: Vec<Value> = now
        .iter()
        .filter_map(|entry| find(&list, key_of(entry)?).cloned())
        .collect();
    let mut before: Option<&str> = None;
    for entry in &list {
        let Some(key) = key_of(entry) else { continue };
        if find(now, key).is_none() {
            let place = before
                .and_then(|key| out.iter().position(|one| key_of(one) == Some(key)))
                .map_or(0, |place| place + 1);
            out.insert(place, entry.clone());
        }
        before = Some(key);
    }
    out
}

/// `was` with the `picked` differences of `now` written into it.
pub fn taking(
    was: &ProfileConfig,
    now: &ProfileConfig,
    picked: &[String],
) -> Result<ProfileConfig> {
    let picked: BTreeSet<&str> = picked.iter().map(String::as_str).collect();
    let (old, new) = (serde_json::to_value(was)?, serde_json::to_value(now)?);
    let (Value::Object(old), Value::Object(new)) = (&old, &new) else {
        return Ok(was.clone());
    };
    let mut out = old.clone();
    for field in fields(old, new) {
        let nothing = Value::Null;
        let (was, now) = (old.get(field), new.get(field));
        if was == now {
            continue;
        }
        let next = match both_lists(was, now) {
            Some((was, now)) => Value::Array(written_list(was, now, field, &picked)),
            None => written(
                was.unwrap_or(&nothing),
                now.unwrap_or(&nothing),
                field,
                picked.contains(field.as_str()),
                &picked,
            ),
        };
        if next.is_null() {
            out.remove(field);
        } else {
            out.insert(field.clone(), next);
        }
    }
    Ok(serde_json::from_value(Value::Object(out))?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shipped() -> Vec<ProfileConfig> {
        crate::profile::builtin()
            .unwrap()
            .into_iter()
            .map(|profile| profile.config)
            .collect()
    }

    fn same(one: &ProfileConfig, other: &ProfileConfig) {
        assert_eq!(
            serde_json::to_value(one).unwrap(),
            serde_json::to_value(other).unwrap()
        );
    }

    /// Between any two crafts kilna ships: everything taken makes the second,
    /// nothing taken leaves the first, and what was taken is no difference
    /// any more.
    #[test]
    fn all_of_the_differences_make_the_second_profile_and_none_the_first() {
        let shipped = shipped();
        for was in &shipped {
            for now in &shipped {
                let all: Vec<String> = between(was, now)
                    .unwrap()
                    .into_iter()
                    .map(|change| change.id)
                    .collect();
                let distinct: BTreeSet<&String> = all.iter().collect();
                assert_eq!(distinct.len(), all.len(), "each has a name of its own");
                same(&taking(was, now, &all).unwrap(), now);
                same(&taking(was, now, &[]).unwrap(), was);
            }
        }
    }

    #[test]
    fn an_entry_and_what_stands_inside_it_are_taken_apart() {
        let was = shipped().remove(0);
        let mut now = was.clone();
        let song = now
            .work_kinds
            .iter_mut()
            .find(|kind| kind.key == "song")
            .unwrap();
        song.label = "Track".into();
        song.axes[1].weight += 5.0;
        let first = song.axes[0].label.clone();
        let mut own = song.axes[0].clone();
        own.key = "nerve".into();
        own.label = "Nerve".into();
        song.axes.insert(1, own);
        let gone = now.prompts.remove(0).key;

        let found = between(&was, &now).unwrap();
        let told: Vec<(&str, How)> = found
            .iter()
            .map(|change| (change.id.as_str(), change.how))
            .collect();
        let axis = format!("work_kinds/song/axes/{}", {
            let song = was
                .work_kinds
                .iter()
                .find(|kind| kind.key == "song")
                .unwrap();
            song.axes[1].key.clone()
        });
        let removed = format!("prompts/{gone}");
        for one in [
            ("work_kinds/song", How::Changed),
            ("work_kinds/song/axes/nerve", How::Added),
            (axis.as_str(), How::Changed),
            (removed.as_str(), How::Removed),
        ] {
            assert!(told.contains(&one), "{one:?} is not in {told:?}");
        }
        assert_eq!(told.len(), 4, "{told:?}");
        let added = found.iter().find(|one| one.key == "nerve").unwrap();
        assert_eq!(added.after, Some(first));

        let next = taking(&was, &now, &["work_kinds/song/axes/nerve".into()]).unwrap();
        let song = next
            .work_kinds
            .iter()
            .find(|kind| kind.key == "song")
            .unwrap();
        assert_eq!(song.axes[1].key, "nerve");
        assert_ne!(song.label, "Track");
        assert_eq!(next.prompts.len(), was.prompts.len());
    }

    #[test]
    fn an_order_of_its_own_is_one_difference() {
        let was = shipped().remove(0);
        let mut now = was.clone();
        let song = now
            .work_kinds
            .iter_mut()
            .find(|kind| kind.key == "song")
            .unwrap();
        song.axes.reverse();
        let found = between(&was, &now).unwrap();
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].how, How::Moved);
        same(&taking(&was, &now, &[found[0].id.clone()]).unwrap(), &now);
    }
}
