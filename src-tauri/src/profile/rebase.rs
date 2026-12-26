//! A profile moved onto another base (v1.40, ADR 0209): what its owner wrote
//! goes with them, what they never touched is the new base's.
//!
//! Three documents are read side by side: the base the profile stands on, the
//! one it is moved to, and the profile as it is. An entry reading as the old
//! base has it was nobody's word and follows the new base - changed there,
//! or gone with it. One the owner changed, added or took out stays so.
//!
//! What the space has made is not left without a name: a status its works
//! stand at, a door they went out through, an axis they were judged on, a
//! kind of card it holds stays in the profile whichever base it came with.
//! A kind of work is more than a name - its actions, its board and its cards
//! are the craft's - so a base without a kind the space has works of is one
//! the profile cannot be moved to, and says which.

use std::collections::BTreeSet;

use rusqlite::{Connection, params};
use serde::Serialize;
use serde_json::{Map, Value};

use super::config::{Label, ProfileConfig};
use super::follow::{Followed, Words};
use super::{BuiltinProfile, Footing};
use crate::error::{Error, Result};

const KINDS: &str = "work_kinds";

/// The entries the space's rows name, each by the list it is in and its key:
/// `work_kinds`, `work_kinds/song/statuses`.
#[derive(Debug, Default)]
pub struct Used(BTreeSet<(String, String)>);

impl Used {
    fn has(&self, list: &str, key: &str) -> bool {
        self.0.contains(&(list.to_owned(), key.to_owned()))
    }

    /// What the rows of a profile's space name, list by list.
    pub fn of(conn: &Connection, profile_id: &str) -> Result<Self> {
        const NAMED: &[&str] = &[
            "SELECT DISTINCT 'work_kinds', kind FROM work WHERE profile_id = ?1",
            "SELECT DISTINCT 'work_kinds/' || kind || '/statuses', status
               FROM work WHERE profile_id = ?1",
            "SELECT DISTINCT 'work_kinds/' || w.kind || '/release_kinds', r.kind
               FROM release r JOIN work w ON w.id = r.work_id WHERE w.profile_id = ?1",
            "SELECT DISTINCT 'work_kinds/' || w.kind || '/version_roles', v.role
               FROM work_version v JOIN work w ON w.id = v.work_id WHERE w.profile_id = ?1",
            "SELECT DISTINCT 'work_kinds/' || w.kind || '/axes', a.key
               FROM work_score s JOIN work w ON w.id = s.work_id, json_each(s.axes) a
              WHERE w.profile_id = ?1",
            "SELECT DISTINCT 'marks', m.value
               FROM work w, json_each(w.marks) m WHERE w.profile_id = ?1",
            "SELECT DISTINCT 'note_kinds', kind FROM note WHERE profile_id = ?1",
            "SELECT DISTINCT 'collection_kinds', kind FROM collection WHERE profile_id = ?1",
            "SELECT DISTINCT 'relation_kinds', kind
               FROM canon_link WHERE profile_id = ?1 AND kind IS NOT NULL",
            "SELECT DISTINCT 'style_types', type_key FROM style_brick WHERE profile_id = ?1",
            "SELECT DISTINCT 'boards', board FROM board_card WHERE profile_id = ?1",
            "SELECT DISTINCT 'boards/' || board || '/cards', kind
               FROM board_card WHERE profile_id = ?1",
        ];
        let mut used = BTreeSet::new();
        for sql in NAMED {
            let mut statement = conn.prepare(sql)?;
            let rows = statement.query_map(params![profile_id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?))
            })?;
            for row in rows {
                let (list, key) = row?;
                used.extend(key.map(|key| (list, key)));
            }
        }
        Ok(Self(used))
    }
}

/// The kinds the space has works of that a base does not have, by their keys.
pub fn stranded(base: &ProfileConfig, used: &Used) -> Vec<String> {
    used.0
        .iter()
        .filter(|(list, key)| list == KINDS && !base.work_kinds.iter().any(|one| one.key == *key))
        .map(|(_, key)| key.clone())
        .collect()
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

fn keyed(list: &[Value]) -> bool {
    list.iter().all(|entry| key_of(entry).is_some())
}

/// `mine`, which stood on `old`, as it stands on `new`. `at` is where the
/// value is, for the entries in use.
fn moved(old: &Value, new: &Value, mine: &Value, at: &str, used: &Used) -> Value {
    let whole = |one: &Value| one.as_array().is_some_and(|list| keyed(list));
    match (old, new, mine) {
        // Lists before the shortcut below: an entry nobody touched may still
        // be one the space cannot do without.
        (_, Value::Array(new), Value::Array(mine)) if whole(old) && keyed(new) && keyed(mine) => {
            Value::Array(entries(
                old.as_array().map_or(&[], |l| l),
                new,
                mine,
                at,
                used,
            ))
        }
        (Value::Object(old), Value::Object(new), Value::Object(mine)) => {
            let mut out = new.clone();
            for field in mine.keys().chain(old.keys()) {
                let below = |one: &Map<String, Value>| one.get(field).cloned();
                let (was, stands, said) = (below(old), below(new), below(mine));
                let next = match (was, stands, said) {
                    (_, _, None) => None,
                    // A list only one of the bases has is a list the other
                    // has empty.
                    (was, stands, Some(Value::Array(said))) if keyed(&said) => {
                        let none = || Value::Array(Vec::new());
                        Some(moved(
                            &was.unwrap_or_else(none),
                            &stands.unwrap_or_else(none),
                            &Value::Array(said),
                            &format!("{at}{field}"),
                            used,
                        ))
                    }
                    (Some(was), stands, Some(said)) if was == said => stands,
                    (Some(was), Some(stands), Some(said)) => {
                        Some(moved(&was, &stands, &said, &format!("{at}{field}"), used))
                    }
                    (_, _, said) => said,
                };
                match next {
                    Some(next) => out.insert(field.clone(), next),
                    None => out.remove(field),
                };
            }
            Value::Object(out)
        }
        _ if old == mine => new.clone(),
        _ => mine.clone(),
    }
}

fn entries(old: &[Value], new: &[Value], mine: &[Value], at: &str, used: &Used) -> Vec<Value> {
    let mut out: Vec<Value> = new
        .iter()
        .filter(|entry| {
            // Taken out of the old base's list by the owner: out of this too.
            key_of(entry).is_none_or(|key| find(old, key).is_none() || find(mine, key).is_some())
        })
        .cloned()
        .collect();
    let mut before: Option<&str> = None;
    for said in mine {
        let Some(key) = key_of(said) else { continue };
        let was = find(old, key);
        let place = out.iter().position(|entry| key_of(entry) == Some(key));
        match (was, place) {
            (_, Some(place)) => {
                let was = was.cloned().unwrap_or(Value::Null);
                out[place] = moved(&was, &out[place], said, &format!("{at}/{key}/"), used);
            }
            // As the old base had it, gone with it - unless it is in use. A
            // kind of work goes with its craft however it was reworded: one
            // with works in it is not moved to begin with.
            (Some(was), None) if at == KINDS || (was == said && !used.has(at, key)) => {
                continue;
            }
            (_, None) => {
                let after = before
                    .and_then(|key| out.iter().position(|entry| key_of(entry) == Some(key)))
                    .map_or(out.len(), |place| place + 1);
                out.insert(after, said.clone());
            }
        }
        before = Some(key);
    }
    out
}

/// The profile `mine`, which stands on `old`, moved onto `new`.
pub fn onto(
    old: &ProfileConfig,
    new: &ProfileConfig,
    mine: &ProfileConfig,
    used: &Used,
) -> Result<ProfileConfig> {
    let next = moved(
        &serde_json::to_value(old)?,
        &serde_json::to_value(new)?,
        &serde_json::to_value(mine)?,
        "",
        used,
    );
    Ok(serde_json::from_value(next)?)
}

/// What a profile is moved onto: a profile kilna ships, or a type of the
/// person's, which stands on one.
#[derive(Debug, Clone, Copy)]
pub enum Onto<'a> {
    Shipped(&'a BuiltinProfile),
    Type(&'a Words, Option<&'a str>),
}

impl<'a> Onto<'a> {
    fn key(self) -> &'a str {
        match self {
            Self::Shipped(profile) => &profile.key,
            Self::Type(words, _) => &words.extends,
        }
    }

    fn name(self) -> &'a str {
        match self {
            Self::Shipped(profile) => &profile.name,
            Self::Type(words, _) => &words.name,
        }
    }

    fn description(self) -> Option<&'a str> {
        match self {
            Self::Shipped(profile) => Some(&profile.description),
            Self::Type(_, description) => description,
        }
    }

    fn whole(self) -> Result<ProfileConfig> {
        match self {
            Self::Shipped(profile) => Ok(profile.config.clone()),
            Self::Type(words, _) => words.whole(),
        }
    }

    /// Whether the profile stands on it now.
    fn under(self, now: &Footing) -> bool {
        match (self, &now.follows) {
            (Self::Shipped(profile), None) => profile.key == now.key,
            (Self::Type(words, _), Some(followed)) => words.id == followed.words.id,
            _ => false,
        }
    }
}

/// What a profile stands on now, whole: a type's document or a shipped one's.
/// One that grew from nothing kilna ships stands on the empty profile - all of
/// it is its owner's.
fn under(now: &Footing, shipped: &[BuiltinProfile]) -> Result<Option<ProfileConfig>> {
    if let Some(followed) = &now.follows
        && let Ok(whole) = followed.words.whole()
    {
        return Ok(Some(whole));
    }
    let find = |key: &str| shipped.iter().find(|one| one.key == key);
    Ok(find(&now.key)
        .or_else(|| find(super::BLANK_KIND))
        .map(|one| one.config.clone()))
}

/// A profile a space's could stand on, and what moving there does.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[ts(optional_fields)]
pub struct BaseChoice {
    /// The shipped profile it is, or stands on.
    pub key: String,
    /// The type of the person's, when it is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub type_id: Option<String>,
    pub name: String,
    pub description: String,
    /// The one it stands on now.
    pub current: bool,
    /// The kinds of work the space has works of and this base does not have:
    /// anything here, and the profile stays where it is.
    pub stranded: Vec<Label>,
    /// The kinds of work that come with it.
    pub brings: Vec<Label>,
    /// The kinds of work that go with the base it leaves.
    pub drops: Vec<Label>,
    /// Actions that come, and that go.
    pub brings_actions: usize,
    pub drops_actions: usize,
}

/// The profile's footing on another base, before it is written; none when it
/// stands there already.
pub fn footing(conn: &Connection, id: &str, to: Onto<'_>) -> Result<Option<Footing>> {
    let mut footing = Footing::of(conn, id)?;
    if to.under(&footing) {
        return Ok(None);
    }
    let shipped = super::builtin()?;
    let next = to.whole()?;
    let used = Used::of(conn, id)?;
    let stranded = labels(&footing.config, &stranded(&next, &used));
    if !stranded.is_empty() {
        return Err(Error::refused("profile.baseLacksKinds").param(
            "kinds",
            stranded
                .iter()
                .map(|label| label.as_str().to_owned())
                .collect::<Vec<_>>()
                .join(", "),
        ));
    }
    let old = under(&footing, &shipped)?.unwrap_or_else(|| next.clone());
    footing.config = onto(&old, &next, &footing.config, &used)?;
    footing.given = super::shipped::given_whole(&footing.config, &next)?;
    // Called by the base's name, it is called by the new one's; a name its
    // owner gave it stays.
    let called = match &footing.follows {
        Some(followed) => Some(followed.words.name.as_str()),
        None => shipped
            .iter()
            .find(|one| one.key == footing.key)
            .map(|one| one.name.as_str()),
    };
    if called == Some(footing.name.as_str()) {
        to.name().clone_into(&mut footing.name);
        footing.description = to.description().map(str::to_owned);
    }
    to.key().clone_into(&mut footing.key);
    footing.follows = match to {
        Onto::Shipped(_) => None,
        Onto::Type(words, _) => Some(Followed::of(words.clone())),
    };
    Ok(Some(footing))
}

/// Every profile kilna ships and every type of the person's, as what this one
/// could stand on.
pub fn choices(
    conn: &Connection,
    id: &str,
    types: &[(Words, Option<String>)],
) -> Result<Vec<BaseChoice>> {
    let now = Footing::of(conn, id)?;
    let used = Used::of(conn, id)?;
    let shipped = super::builtin()?;
    let old = under(&now, &shipped)?;
    let all = types
        .iter()
        .map(|(words, description)| Onto::Type(words, description.as_deref()))
        .chain(shipped.iter().map(Onto::Shipped));
    let mut choices = Vec::new();
    for to in all {
        // A type that cannot be read is no base to stand on.
        let Ok(base) = to.whole() else { continue };
        let mut choice = BaseChoice {
            key: to.key().to_owned(),
            type_id: match to {
                Onto::Shipped(_) => None,
                Onto::Type(words, _) => Some(words.id.clone()),
            },
            name: to.name().to_owned(),
            description: to.description().unwrap_or_default().to_owned(),
            current: to.under(&now),
            stranded: labels(&now.config, &stranded(&base, &used)),
            brings: Vec::new(),
            drops: Vec::new(),
            brings_actions: 0,
            drops_actions: 0,
        };
        if !choice.current && choice.stranded.is_empty() {
            let next = onto(old.as_ref().unwrap_or(&base), &base, &now.config, &used)?;
            let kinds = |config: &ProfileConfig, without: &ProfileConfig| -> Vec<Label> {
                config
                    .work_kinds
                    .iter()
                    .filter(|kind| !without.work_kinds.iter().any(|one| one.key == kind.key))
                    .map(|kind| kind.label.clone())
                    .collect()
            };
            let actions = |config: &ProfileConfig, without: &ProfileConfig| {
                config
                    .prompts
                    .iter()
                    .filter(|prompt| !without.prompts.iter().any(|one| one.key == prompt.key))
                    .count()
            };
            choice.brings = kinds(&next, &now.config);
            choice.drops = kinds(&now.config, &next);
            choice.brings_actions = actions(&next, &now.config);
            choice.drops_actions = actions(&now.config, &next);
        }
        choices.push(choice);
    }
    Ok(choices)
}

fn labels(config: &ProfileConfig, kinds: &[String]) -> Vec<Label> {
    kinds
        .iter()
        .map(|key| {
            config
                .work_kinds
                .iter()
                .find(|kind| kind.key == *key)
                .map_or_else(|| key.as_str().into(), |kind| kind.label.clone())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn used(rows: &[(&str, &str)]) -> Used {
        Used(
            rows.iter()
                .map(|(list, key)| ((*list).to_owned(), (*key).to_owned()))
                .collect(),
        )
    }

    #[test]
    fn what_nobody_touched_follows_the_new_base_and_the_owners_words_stay() {
        let old = json!({ "marks": [
            { "key": "hot", "label": "Hot" },
            { "key": "cold", "label": "Cold" },
            { "key": "old", "label": "Old" }
        ], "say": 1 });
        let new = json!({ "marks": [
            { "key": "hot", "label": "Burning", "colour": "red" },
            { "key": "cold", "label": "Cold" },
            { "key": "fresh", "label": "Fresh" }
        ], "say": 2 });
        let mine = json!({ "marks": [
            { "key": "hot", "label": "Mine" },
            { "key": "own", "label": "Own" },
            { "key": "old", "label": "Old" }
        ], "say": 1 });
        assert_eq!(
            moved(&old, &new, &mine, "", &used(&[])),
            json!({ "marks": [
                { "key": "hot", "label": "Mine", "colour": "red" },
                { "key": "own", "label": "Own" },
                { "key": "fresh", "label": "Fresh" }
            ], "say": 2 })
        );
        let kept = moved(&old, &new, &mine, "", &used(&[("marks", "old")]));
        assert_eq!(kept["marks"][2], json!({ "key": "old", "label": "Old" }));
    }

    /// Moved between any two crafts kilna ships, an untouched profile is the
    /// other craft's, word for word, and moved back is itself.
    #[test]
    fn an_untouched_profile_becomes_the_base_it_is_moved_to() {
        let shipped = crate::profile::builtin().unwrap();
        for from in &shipped {
            for to in &shipped {
                let next = onto(&from.config, &to.config, &from.config, &used(&[])).unwrap();
                assert_eq!(
                    serde_json::to_value(&next).unwrap(),
                    serde_json::to_value(&to.config).unwrap(),
                    "{} onto {}",
                    from.key,
                    to.key
                );
            }
        }
    }

    /// A space moved onto a craft it can be moved to holds a profile that
    /// saves; one without its kinds of work is named as what stands in the
    /// way.
    #[test]
    fn a_space_moves_to_a_craft_that_has_its_kinds_of_work() {
        let (conn, profile_id) = crate::fixtures::workspace();
        let mine = crate::profile::config_for(&conn, &profile_id).unwrap();
        let shipped = crate::profile::builtin().unwrap();
        let old = &shipped[0];
        assert_eq!(old.key, "music");
        // No works, and words of its own on a kind the other craft lacks.
        let mut reworded = mine.clone();
        reworded.work_kinds[0].label = "Track".into();
        let none = Used::of(&conn, &profile_id).unwrap();
        for to in &shipped {
            assert_eq!(stranded(&to.config, &none), Vec::<String>::new());
            let next = onto(&old.config, &to.config, &reworded, &none).unwrap();
            assert_eq!(next.problems(), [], "onto {}", to.key);
        }

        crate::fixtures::song(&conn, &profile_id, "Salt");
        let used = Used::of(&conn, &profile_id).unwrap();
        for to in &shipped {
            let has_song = to.config.work_kinds.iter().any(|kind| kind.key == "song");
            assert_eq!(
                stranded(&to.config, &used),
                if has_song {
                    vec![]
                } else {
                    vec!["song".to_owned()]
                }
            );
        }
    }
}
