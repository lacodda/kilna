//! The banks of a space as a work takes from them (v0.179, FR-20 20.2).
//!
//! [`bank`](super::bank) says what one item is and how long it rests; this
//! reads every bank of the space beside one work: which items it may take on
//! the day it goes out, which are resting then, and which another work that
//! has not gone out yet already names. Nothing here is stored - a claim is
//! the other work's own field, read - and nothing is refused: an item that is
//! not free is offered with the reason, and the person decides.

use std::collections::{BTreeSet, HashMap};

use rusqlite::{Connection, params};
use serde::Serialize;

use super::bank::{self, BankState, When};
use super::{Fact, FactStatus};
use crate::error::{Error, Result};
use crate::profile::config::{CanonSection, ProfileConfig, SectionShape};
use crate::work::Work;

/// A work that names an item and has not gone out with it yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct BankClaim {
    pub work_id: String,
    pub title: String,
}

/// An item of a bank as a work is offered it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct BankOffer {
    pub fact_id: String,
    /// What the work's field says when it takes the item.
    pub name: String,
    pub group: Option<String>,
    pub attributes: Vec<String>,
    /// Where the item stands on the day the work goes out - today, for a
    /// work with no day. The work's own use of it does not count against it.
    pub state: BankState,
    /// Resting: the month it is free again, `YYYY-MM`.
    pub until: Option<String>,
    /// Another work that has not gone out names it.
    pub claimed_by: Option<BankClaim>,
}

/// Every bank of the space: the kind of card it is kept on and its section.
fn banks(config: &ProfileConfig) -> impl Iterator<Item = (&str, &CanonSection)> {
    config
        .note_kinds
        .iter()
        .filter(|kind| kind.is_card())
        .flat_map(|kind| {
            kind.sections
                .iter()
                .filter(|section| section.shape == SectionShape::Bank)
                .map(|section| (kind.key.as_str(), section))
        })
}

/// The items of one bank as the passport lists them, the retired left out.
fn items(
    conn: &Connection,
    profile_id: &str,
    kind: &str,
    section: &CanonSection,
) -> Result<Vec<Fact>> {
    let mut statement = conn.prepare(
        "SELECT f.id FROM canon_fact f JOIN note n ON n.id = f.note_id
          WHERE f.profile_id = ?1 AND n.kind = ?2 AND f.section = ?3
          ORDER BY n.created_at, f.position, f.rowid",
    )?;
    let ids = statement
        .query_map(params![profile_id, kind, section.key], |row| {
            row.get::<_, String>(0)
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut out = Vec::with_capacity(ids.len());
    for id in ids {
        if let Some(fact) = super::fact::get(conn, &id)?
            && fact.status != FactStatus::Retired
        {
            out.push(fact);
        }
    }
    Ok(out)
}

/// An item's name as two spellings of it are compared.
fn same(name: &str) -> String {
    name.trim().to_lowercase()
}

/// The items of the space's banks by the names they are called, to find the
/// ones an agent names: each name once, the first item of it.
pub fn by_name(
    conn: &Connection,
    config: &ProfileConfig,
    profile_id: &str,
) -> Result<HashMap<String, String>> {
    let mut out = HashMap::new();
    for (kind, section) in banks(config) {
        for fact in items(conn, profile_id, kind, section)? {
            out.entry(same(&fact.body)).or_insert(fact.id);
        }
    }
    Ok(out)
}

/// The items `names` call, by id, and the names no bank of the space knows.
pub fn find(
    known: &HashMap<String, String>,
    names: impl IntoIterator<Item = String>,
) -> (Vec<String>, Vec<String>) {
    let (mut found, mut unknown) = (Vec::new(), Vec::new());
    for name in names {
        match known.get(&same(&name)) {
            Some(id) if found.contains(id) => {}
            Some(id) => found.push(id.clone()),
            None => unknown.push(name.trim().to_owned()),
        }
    }
    (found, unknown)
}

/// The items a work takes by what its fields say: every bank that names a
/// field of the works (`binds`), and in it the items that field calls by
/// name. `values` reads a field - of a work as it stands, or as a proposal
/// would leave it.
pub fn bound(
    conn: &Connection,
    config: &ProfileConfig,
    profile_id: &str,
    mut values: impl FnMut(&str) -> Result<Vec<String>>,
) -> Result<Vec<Fact>> {
    let mut out = Vec::new();
    for (kind, section) in banks(config) {
        let Some(field) = section.binds.as_deref() else {
            continue;
        };
        let named: Vec<String> = values(field)?.iter().map(|value| same(value)).collect();
        if named.is_empty() {
            continue;
        }
        out.extend(
            items(conn, profile_id, kind, section)?
                .into_iter()
                .filter(|item| named.contains(&same(&item.body))),
        );
    }
    Ok(out)
}

/// The day a work stands on: the day its own release went out or is booked
/// for, else the day it is planned for, else the first day something made
/// from it is booked for. None for a work with no day at all.
pub fn day_of(conn: &Connection, work_id: &str) -> Result<Option<String>> {
    let own: Option<String> = conn.query_row(
        "SELECT min(substr(coalesce(released_at, scheduled_at), 1, 10))
           FROM release WHERE work_id = ?1",
        params![work_id],
        |row| row.get(0),
    )?;
    if own.is_some() {
        return Ok(own);
    }
    if let Some(plan) = crate::work_plan::of_work(conn, work_id)? {
        return Ok(Some(plan.scheduled_at));
    }
    Ok(conn.query_row(
        "SELECT min(substr(coalesce(r.released_at, r.scheduled_at), 1, 10))
           FROM release r JOIN work_link l ON l.work_id = r.work_id
          WHERE l.source_id = ?1 AND l.role <> ?2",
        params![work_id, crate::link::LAB],
        |row| row.get(0),
    )?)
}

/// The day an item is asked about for a work: the work's own, or any day
/// from today on for one that has none.
pub fn when(day: Option<&str>) -> When {
    day.and_then(bank::day)
        .map_or_else(|| When::From(bank::today()), When::On)
}

/// The work and everything on its line: what it is made from and what is made
/// from it. One idea goes out as all of them, so a use by one is not a use
/// by another work.
pub fn family(conn: &Connection, work_id: &str) -> Result<BTreeSet<String>> {
    let mut line = BTreeSet::from([work_id.to_owned()]);
    line.extend(crate::link::ancestors(conn, work_id)?);
    for id in line.clone() {
        line.extend(
            crate::link::descendants(conn, &id)?
                .into_iter()
                .map(|(id, _)| id),
        );
    }
    Ok(line)
}

/// The items of the banks bound to `field`, as `work_id` is offered them:
/// the free ones first, then those another work names, the resting and the
/// locked, each in the order the passport keeps them.
pub fn offered(conn: &Connection, work_id: &str, field: &str) -> Result<Vec<BankOffer>> {
    let work = crate::work::get(conn, work_id)?.ok_or_else(|| Error::not_found("work", work_id))?;
    let config = crate::profile::config_for(conn, &work.profile_id)?;
    let mut facts = Vec::new();
    for (kind, section) in banks(&config) {
        if section.binds.as_deref() == Some(field) {
            facts.extend(items(conn, &work.profile_id, kind, section)?);
        }
    }
    if facts.is_empty() {
        return Ok(Vec::new());
    }
    let line = family(conn, work_id)?;
    let claims = claims(conn, &config, &work, &line, field)?;
    let when = when(day_of(conn, work_id)?.as_deref());
    let mut out: Vec<BankOffer> = facts
        .into_iter()
        .map(|fact| {
            let (state, until) = bank::state_for(&fact.data, &line, when);
            let text = |key: &str| {
                fact.data
                    .get(key)
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned)
            };
            BankOffer {
                claimed_by: claims.get(&same(&fact.body)).cloned(),
                group: text("group"),
                attributes: fact
                    .data
                    .get("attributes")
                    .map(crate::profile::config::MetaFieldType::entries)
                    .unwrap_or_default(),
                name: fact.body.trim().to_owned(),
                fact_id: fact.id,
                state,
                until,
            }
        })
        .collect();
    out.sort_by_key(|offer| match (offer.state, &offer.claimed_by) {
        (BankState::Available, None) => 0,
        (BankState::Available, Some(_)) => 1,
        (BankState::Cooldown, _) => 2,
        (BankState::Locked, _) => 3,
    });
    Ok(out)
}

/// Which other work names each item in `field`, before it goes out. A work
/// made from another carries the field on and claims nothing of its own; one
/// that went out has used its item, which the item's rest says.
fn claims(
    conn: &Connection,
    config: &ProfileConfig,
    work: &Work,
    line: &BTreeSet<String>,
    field: &str,
) -> Result<HashMap<String, BankClaim>> {
    let mut statement = conn.prepare(
        "SELECT w.id FROM work w
          WHERE w.profile_id = ?1
            AND NOT EXISTS (SELECT 1 FROM work_link l
                             WHERE l.work_id = w.id AND l.role <> ?2)
          ORDER BY w.created_at, w.rowid",
    )?;
    let ids = statement
        .query_map(params![work.profile_id, crate::link::LAB], |row| {
            row.get::<_, String>(0)
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let out = went_out(conn, &work.profile_id)?;
    let mut claims = HashMap::new();
    for id in ids {
        if line.contains(&id) || out.contains(&id) {
            continue;
        }
        let Some(other) = crate::work::get(conn, &id)? else {
            continue;
        };
        for value in super::quota::values_of(conn, config, &other, field)? {
            claims.entry(same(&value)).or_insert_with(|| BankClaim {
                work_id: other.id.clone(),
                title: other.title.clone(),
            });
        }
    }
    Ok(claims)
}

/// The works that went out, themselves or through what is made from them.
fn went_out(conn: &Connection, profile_id: &str) -> Result<BTreeSet<String>> {
    let mut statement = conn.prepare(
        "SELECT DISTINCT r.work_id FROM release r JOIN work w ON w.id = r.work_id
          WHERE w.profile_id = ?1 AND r.status = ?2",
    )?;
    let mut out = statement
        .query_map(params![profile_id, crate::release::RELEASED], |row| {
            row.get::<_, String>(0)
        })?
        .collect::<rusqlite::Result<BTreeSet<_>>>()?;
    let up = crate::link::ancestors_by_work(conn, profile_id)?;
    for id in out.clone() {
        out.extend(up.get(&id).into_iter().flatten().cloned());
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
