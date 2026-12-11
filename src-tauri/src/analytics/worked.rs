//! What worked (v0.180, FR-22 22.1 p.3): which genres and themes the space's
//! releases did better with than its usual, for the next month's plan.
//!
//! Views alone say how big a place is, not how a work did: a short is watched
//! ten times as often as a clip on the same channel. So a release is measured
//! against the middle one of its own door, and what is compared is how many
//! times the usual it was watched. What a release is grouped by is the
//! profile's business (ADR 0001): the fields it marks `compared`, and the
//! meanings of the register its works are in.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use rusqlite::Connection;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::error::Result;
use crate::profile::config::{Label, MetaField, MetaFieldType, ProfileConfig};

/// How many releases of a door must have numbers before one of them is held
/// against their middle: with fewer, the middle is one of the two.
const ENOUGH_AT_A_DOOR: usize = 3;
/// How many works must share a value before it says something about the value
/// rather than about the work.
const ENOUGH_WORKS: usize = 2;
/// How many values of a group are named: the best few.
const MOST_VALUES: usize = 5;

/// A genre, a theme: how its releases did.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct WorkedValue {
    pub name: Label,
    /// How many times the usual of their doors its releases were watched:
    /// `1.8` is eighty hundredths more than the middle one.
    pub times: f64,
    /// How many works it rests on.
    pub works: u32,
}

/// What releases are compared by: a field of the works, or their meanings.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct WorkedGroup {
    /// The field, as the profile calls it; none for the register's meanings.
    pub label: Option<Label>,
    /// The values that did better than the usual, best first.
    pub values: Vec<WorkedValue>,
}

/// What the space's numbers say about the next plan.
#[derive(Debug, Clone, Default, PartialEq, Serialize, ts_rs::TS)]
pub struct WhatWorked {
    /// How many releases have numbers at all.
    pub releases: u32,
    /// When they were last read.
    pub read_at: Option<String>,
    /// Empty while there is too little to compare.
    pub groups: Vec<WorkedGroup>,
}

/// One release with numbers: its work, what that is all made from, and how
/// many times the usual of its door it was watched.
struct Measured {
    /// The song behind it - or itself, made from nothing.
    root: String,
    /// What the fields of the work say, the root's where it says nothing.
    fields: [Map<String, Value>; 2],
    themes: Vec<String>,
    times: f64,
}

/// The middle of some numbers.
fn median(numbers: &mut [f64]) -> f64 {
    numbers.sort_by(f64::total_cmp);
    let half = numbers.len() / 2;
    match numbers.len() {
        0 => 0.0,
        len if len % 2 == 1 => numbers[half],
        _ => f64::midpoint(numbers[half - 1], numbers[half]),
    }
}

/// Read the numbers of a profile's releases for what did better than usual.
pub fn what_worked(
    conn: &Connection,
    config: &ProfileConfig,
    profile_id: &str,
) -> Result<WhatWorked> {
    let mut statement = conn.prepare(
        "SELECT r.work_id, r.kind, json_extract(r.meta, '$.analytics.views'),
                json_extract(r.meta, '$.analytics.read_at')
           FROM release r JOIN work w ON w.id = r.work_id
          WHERE w.profile_id = ?1
            AND json_type(r.meta, '$.analytics.views') IN ('integer', 'real')
          ORDER BY r.rowid",
    )?;
    let watched: Vec<(String, String, f64, Option<String>)> = statement
        .query_map([profile_id], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut by_door: HashMap<&str, Vec<f64>> = HashMap::new();
    for (_, door, views, _) in &watched {
        by_door.entry(door).or_default().push(*views);
    }
    let usual: HashMap<&str, f64> = by_door
        .into_iter()
        .filter(|(_, views)| views.len() >= ENOUGH_AT_A_DOOR)
        .map(|(door, mut views)| (door, median(&mut views)))
        .filter(|(_, usual)| *usual > 0.0)
        .collect();

    let themes = themes(conn, profile_id)?;
    let mut measured = Vec::new();
    for (work_id, door, views, _) in &watched {
        let Some(usual) = usual.get(door.as_str()) else {
            continue;
        };
        let Some(work) = crate::work::get(conn, work_id)? else {
            continue;
        };
        let origin = crate::publication::origin(conn, config, work_id)?;
        let root = origin.as_ref().unwrap_or(&work).id.clone();
        let named: BTreeSet<&String> = [work_id, &root]
            .into_iter()
            .filter_map(|id| themes.get(id))
            .flatten()
            .collect();
        measured.push(Measured {
            themes: named.into_iter().cloned().collect(),
            fields: [
                work.meta,
                origin.map(|origin| origin.meta).unwrap_or_default(),
            ],
            times: views / usual,
            root,
        });
    }

    let mut groups: Vec<WorkedGroup> = config
        .work_meta_fields
        .iter()
        .filter(|field| field.is_compared())
        .map(|field| {
            group(
                Some(field.label.clone()),
                &measured,
                |one| said(field, one),
                |value| option_label(field, value),
            )
        })
        .collect();
    groups.push(group(None, &measured, |one| one.themes.clone(), as_written));
    groups.retain(|group| !group.values.is_empty());
    Ok(WhatWorked {
        releases: u32::try_from(watched.len()).unwrap_or(u32::MAX),
        read_at: watched.into_iter().filter_map(|(_, _, _, at)| at).max(),
        groups,
    })
}

/// The meanings of the register each work is tied to, as they are written.
fn themes(conn: &Connection, profile_id: &str) -> Result<HashMap<String, Vec<String>>> {
    let mut statement = conn.prepare(
        "SELECT l.work_id, t.word FROM term_work l JOIN term t ON t.id = l.term_id
          WHERE l.profile_id = ?1 ORDER BY t.word",
    )?;
    let mut out: HashMap<String, Vec<String>> = HashMap::new();
    let rows = statement.query_map([profile_id], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    for row in rows {
        let (work_id, word) = row?;
        out.entry(work_id).or_default().push(word);
    }
    Ok(out)
}

/// What a field says of a release: the work's own words, else those of what
/// it is made from. A line names several things between commas.
fn said(field: &MetaField, one: &Measured) -> Vec<String> {
    let read = |stored: &Value| -> Vec<String> {
        match (field.field_type, stored) {
            (MetaFieldType::Text, Value::String(text)) => text
                .split([',', ';'])
                .map(str::trim)
                .filter(|part| !part.is_empty())
                .map(str::to_owned)
                .collect(),
            _ => MetaFieldType::entries(stored),
        }
    };
    one.fields
        .iter()
        .filter_map(|meta| meta.get(&field.key))
        .map(read)
        .find(|values| !values.is_empty())
        .unwrap_or_default()
}

/// What a value is called: an option by its label, anything else by itself.
fn option_label(field: &MetaField, value: &str) -> Label {
    field
        .options
        .iter()
        .find(|option| option.key == value)
        .map_or_else(|| Label::from(value), |option| option.label.clone())
}

/// A value called by its own words: a term has no other.
fn as_written(value: &str) -> Label {
    Label::from(value)
}

fn group(
    label: Option<Label>,
    measured: &[Measured],
    values: impl Fn(&Measured) -> Vec<String>,
    name: impl Fn(&str) -> Label,
) -> WorkedGroup {
    // By the value without its case; called as it was first written.
    let mut found: BTreeMap<String, (String, BTreeMap<&str, Vec<f64>>)> = BTreeMap::new();
    for one in measured {
        for value in values(one) {
            found
                .entry(value.to_lowercase())
                .or_insert_with(|| (value, BTreeMap::new()))
                .1
                .entry(&one.root)
                .or_default()
                .push(one.times);
        }
    }
    let mut out: Vec<WorkedValue> = found
        .into_values()
        .filter(|(_, works)| works.len() >= ENOUGH_WORKS)
        .map(|(value, works)| {
            // A song is one voice, however many clips and shorts it has.
            let mut voices: Vec<f64> = works
                .into_values()
                .map(|mut times| median(&mut times))
                .collect();
            WorkedValue {
                name: name(&value),
                works: u32::try_from(voices.len()).unwrap_or(u32::MAX),
                times: median(&mut voices),
            }
        })
        .filter(|one| one.times > 1.0)
        .collect();
    out.sort_by(|a, b| b.times.total_cmp(&a.times).then(b.works.cmp(&a.works)));
    out.truncate(MOST_VALUES);
    WorkedGroup { label, values: out }
}
