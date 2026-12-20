//! The checklist a proposal is read against before "Apply all" (v0.153,
//! FR-20 20.4; of one work since v0.179): the space's quotas over the works
//! as they would stand, the bank's items they take that are not free, and the
//! register's spent terms their texts say - each read from this space's own
//! data, no number of any channel in the code.

use std::collections::{BTreeMap, BTreeSet};

use rusqlite::Connection;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::assistant::Chat;
use crate::assistant::proposal::{MonthItem, PackagedVersion, Proposal, WorkPackage};
use crate::canon::bank::{self, BankState};
use crate::canon::pool;
use crate::canon::quota::{self, QuotaReport, QuotaSubject};
use crate::error::{Error, Result};
use crate::profile::config::{MetaFieldType, ProfileConfig};
use crate::register::TermScope;
use crate::register::matching::{Matcher, Stems};
use crate::work::Work;

/// An item of the bank a proposed work takes while it is not free.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct BankTaken {
    pub work_id: String,
    pub title: String,
    pub item: String,
    pub state: BankState,
    /// Resting: the month it is free again.
    pub until: Option<String>,
    /// Another work of the same proposal that takes it first: an item that
    /// rests after a use is one work's, though it is free to both of them
    /// today (v0.180).
    pub also: Option<String>,
}

/// A spent term of the register a proposed text says, in the place it is
/// looked for in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct TermSaid {
    pub work_id: String,
    pub title: String,
    pub word: String,
    pub scope: TermScope,
}

/// What a proposal is read against before it is applied.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct ProposalCheck {
    pub quotas: QuotaReport,
    pub bank: Vec<BankTaken>,
    pub register: Vec<TermSaid>,
}

/// One work as a proposal would write it.
struct Draft<'a> {
    /// The work as it stands - or, of one not made yet, as it would be made.
    work: Work,
    /// The title it is given, when the proposal gives one.
    renamed: Option<&'a str>,
    fields: &'a Map<String, Value>,
    versions: &'a [PackagedVersion],
    /// The items of the banks it takes by name, by fact id.
    bank: Vec<&'a str>,
    /// The day it would stand on; none while it has no day.
    day: Option<String>,
}

impl Draft<'_> {
    fn title(&self) -> &str {
        self.renamed.unwrap_or(&self.work.title)
    }
}

/// Read a proposal: a month's, or a package for one work - the work of the
/// chat it waits in, or one it would make. Anything else has nothing here to
/// be read against.
pub fn check(conn: &Connection, chat: &Chat, proposal: &Proposal) -> Result<ProposalCheck> {
    match proposal {
        Proposal::Month {
            collection_id,
            month,
            items,
            ..
        } => month_check(conn, collection_id.clone(), month.clone(), items),
        Proposal::Work(_) => package_check(conn, chat, proposal),
        _ => Err(Error::refused("proposal.nothingToCheck")),
    }
}

fn month_check(
    conn: &Connection,
    collection_id: Option<String>,
    month: Option<String>,
    items: &[MonthItem],
) -> Result<ProposalCheck> {
    let proposed: quota::Proposed = items
        .iter()
        .map(|item| (item.work_id.clone(), item.proposed()))
        .collect();
    let quotas = quota::check_with(
        conn,
        &QuotaSubject {
            work_id: None,
            collection_id,
            month,
        },
        &proposed,
    )?;
    let mut drafts = Vec::new();
    for item in items {
        let Some(work) = crate::work::get(conn, &item.work_id)? else {
            continue;
        };
        drafts.push(Draft {
            day: pool::day_of(conn, &work.id)?,
            work,
            renamed: item.title.as_deref(),
            fields: &item.fields,
            versions: &item.versions,
            bank: item.bank.iter().map(String::as_str).collect(),
        });
    }
    let profile_id = crate::actions::active_profile_id(conn)?;
    read(conn, &profile_id, quotas, &drafts)
}

fn package_check(conn: &Connection, chat: &Chat, proposal: &Proposal) -> Result<ProposalCheck> {
    let Proposal::Work(package) = proposal else {
        return Err(Error::refused("proposal.nothingToCheck"));
    };
    let WorkPackage {
        title,
        work_kind,
        fields,
        versions,
        releases,
        bank,
        ..
    } = &**package;
    let config = crate::profile::config_for(conn, &chat.profile_id)?;
    let work = match &chat.work_id {
        Some(id) => crate::work::get(conn, id)?.ok_or_else(|| Error::not_found("work", id))?,
        None => crate::work::unmade(
            &config,
            &chat.profile_id,
            work_kind.as_deref().unwrap_or_default(),
            title.as_deref().unwrap_or_default(),
        ),
    };
    let mut proposed = fields.clone();
    for version in versions {
        proposed.insert(version.role.clone(), Value::String(version.body.clone()));
    }
    let playlists = crate::playlist::kept(conn, &chat.profile_id)?;
    for release in releases {
        quota::propose_release(
            &config,
            &playlists,
            &work.kind,
            &release.kind,
            &release.fields,
            &mut proposed,
        );
    }
    // The day it would stand on once applied: the first the package books,
    // beside the one the work has.
    let booked = releases
        .iter()
        .filter_map(|release| release.scheduled_at.clone())
        .min();
    let day = match pool::day_of(conn, &work.id)? {
        Some(has) => Some(booked.map_or(has.clone(), |booked| booked.min(has))),
        None => booked,
    };
    // The month it stands in, by the one rule: its day's, or with no day the
    // one its collection is meant for.
    let month = match day.as_deref().and_then(|day| day.get(..7)) {
        Some(month) => Some(month.to_owned()),
        None => crate::collection::months(conn, &config, &chat.profile_id)?
            .get(&work.id)
            .map(|(year, month)| format!("{year:04}-{:02}", u8::from(*month))),
    };
    let quotas = quota::check_work(conn, &config, &work, proposed, month.as_deref())?;
    let draft = Draft {
        // A new work's title is proposed as much as its texts are.
        renamed: title.as_deref().filter(|_| chat.work_id.is_none()),
        work,
        fields,
        versions,
        bank: bank.iter().map(|item| item.fact_id.as_str()).collect(),
        day,
    };
    read(conn, &chat.profile_id, quotas, &[draft])
}

/// The banks and the register, read for every draft, beside what the quotas
/// already said.
fn read(
    conn: &Connection,
    profile_id: &str,
    quotas: QuotaReport,
    drafts: &[Draft<'_>],
) -> Result<ProposalCheck> {
    let config = crate::profile::config_for(conn, profile_id)?;
    let mut bank = Vec::new();
    // Who takes each item first, in the order the proposal lists its works.
    let mut first: BTreeMap<String, &Draft<'_>> = BTreeMap::new();
    for draft in drafts {
        bank.extend(taken(conn, &config, profile_id, draft, &mut first)?);
    }
    Ok(ProposalCheck {
        quotas,
        bank,
        register: said(conn, &config, profile_id, drafts)?,
    })
}

/// The items a draft takes that are not free on the day it stands on: the
/// ones it names outright, and the ones a field bound to a bank calls by
/// name - with the ones a work before it in the proposal takes already.
fn taken<'a>(
    conn: &Connection,
    config: &ProfileConfig,
    profile_id: &str,
    draft: &'a Draft<'a>,
    first: &mut BTreeMap<String, &'a Draft<'a>>,
) -> Result<Vec<BankTaken>> {
    let mut facts = Vec::new();
    for id in &draft.bank {
        facts.extend(crate::canon::fact::get(conn, id)?);
    }
    facts.extend(pool::bound(conn, config, profile_id, |field| {
        Ok(match draft.fields.get(field) {
            Some(Value::String(text)) => vec![text.clone()],
            Some(list) => MetaFieldType::entries(list),
            None => Vec::new(),
        })
    })?);
    let line = pool::family(conn, &draft.work.id)?;
    let when = pool::when(draft.day.as_deref());
    let mut seen = BTreeSet::new();
    Ok(facts
        .into_iter()
        .filter(|fact| seen.insert(fact.id.clone()))
        .filter_map(|fact| {
            let (state, until) = bank::state_for(&fact.data, &line, when);
            // A song and its clip are one idea, and one use.
            let also = match first.get(&fact.id) {
                Some(other) if !line.contains(&other.work.id) && bank::rests(&fact.data) => {
                    Some(other.title().to_owned())
                }
                Some(_) => None,
                None => {
                    first.insert(fact.id.clone(), draft);
                    None
                }
            };
            (state != BankState::Available || also.is_some()).then(|| BankTaken {
                work_id: draft.work.id.clone(),
                title: draft.title().to_owned(),
                item: fact.body,
                state,
                until,
                also,
            })
        })
        .collect())
}

/// The spent terms the drafts say, each in the place the register reads it:
/// the title, a sung role, a composition's role, a field marked for a place.
fn said(
    conn: &Connection,
    config: &ProfileConfig,
    profile_id: &str,
    drafts: &[Draft<'_>],
) -> Result<Vec<TermSaid>> {
    let spent = crate::register::spent(conn, profile_id)?;
    let mut stems = Stems::default();
    let matcher = Matcher::new(&spent, &mut stems);
    let mut found: Vec<TermSaid> = Vec::new();
    for draft in drafts {
        let mut texts: Vec<(TermScope, String)> = Vec::new();
        if let Some(renamed) = draft.renamed {
            texts.push((TermScope::Title, renamed.to_owned()));
        }
        let kind = config.vocabulary(&draft.work.kind);
        for version in draft.versions {
            if kind
                .version_roles
                .iter()
                .any(|role| role.key == version.role && role.sung)
            {
                texts.push((TermScope::Lyrics, version.body.clone()));
            }
            if config.compose.iter().any(|one| {
                one.role == version.role
                    && (one.kinds.is_empty() || one.kinds.contains(&draft.work.kind))
            }) {
                texts.push((TermScope::SoundCombo, version.body.clone()));
            }
        }
        for field in config.fields_of(&draft.work.kind) {
            let (Some(place), Some(value)) = (field.register, draft.fields.get(&field.key)) else {
                continue;
            };
            texts.push((
                place,
                match value {
                    Value::String(text) => text.clone(),
                    list => MetaFieldType::entries(list).join("\n"),
                },
            ));
        }
        for (place, text) in texts {
            for hit in matcher.find(&text, &mut stems) {
                let term = &spent[hit.term];
                if !term.scope.reads(place) {
                    continue;
                }
                let one = TermSaid {
                    work_id: draft.work.id.clone(),
                    title: draft.title().to_owned(),
                    word: term.word.clone(),
                    scope: place,
                };
                if !found.contains(&one) {
                    found.push(one);
                }
            }
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests;
