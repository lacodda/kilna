//! What a package changes about a work that is there (v0.185, ADR 0105): its
//! title, marks, tags, stage, vibe, star, status, pinned tier, collection and
//! the version that stands for a role - each said as it is and as it would
//! become, read and kept one by one.
//!
//! An agent read these and could not touch them: a mark meant a script
//! driving the window, twelve songs meant twelve of those. Each change here is
//! the edit a hand makes on the card, so an undo takes it back like one.

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::{Error, Reason, Result};
use crate::profile::config::{Derive, ProfileConfig, STOPS};
use crate::speech::Speech;
use crate::work::{Vibe, Work, version};

/// One property of a work a package changes, with what it is now.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(tag = "property", rename_all = "snake_case")]
pub enum PropertyChange {
    Title {
        was: String,
        becomes: String,
    },
    /// Marks of the profile raised and lowered; the rest stay as they are.
    Marks {
        was: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(optional, as = "Option<Vec<String>>")]
        add: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(optional, as = "Option<Vec<String>>")]
        remove: Vec<String>,
    },
    /// The author's tags added and taken off; the rest stay.
    Tags {
        was: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(optional, as = "Option<Vec<String>>")]
        add: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(optional, as = "Option<Vec<String>>")]
        remove: Vec<String>,
    },
    /// How finished the work is, one of the five stops.
    Stage {
        was: i64,
        becomes: i64,
    },
    /// What the work feels like, over the author's word: a line left unsaid
    /// keeps the work's.
    Vibe {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        was: Option<Vibe>,
        becomes: Vibe,
    },
    /// The catalogue's star.
    Star {
        was: bool,
        becomes: bool,
    },
    /// A status of the kind's own that kilna never derives - set by hand,
    /// and held there; none hands the status back to kilna.
    Status {
        was: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        becomes: Option<String>,
    },
    /// The tier the work is held at over its score, with why; none lets the
    /// score speak again.
    Tier {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        was: Option<PinnedTier>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        becomes: Option<PinnedTier>,
    },
    /// The collection the work is in - an album, a single, a cycle; none
    /// takes it out.
    Collection {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        was: Option<Named>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        becomes: Option<Named>,
    },
    /// The day in the plan the work is meant to go out on, `YYYY-MM-DD`
    /// (v0.186): a slot on the calendar for a work with no release of its
    /// own yet. Planning again moves the slot; none takes it off.
    Plan {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        was: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        becomes: Option<String>,
    },
    /// The version that stands for a role: the work's current, for a role
    /// that is a draft; the role's main one, for a style or a brief.
    Current {
        role: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        was: Option<Revision>,
        becomes: Revision,
    },
}

/// A tier held by hand, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct PinnedTier {
    pub tier: String,
    pub reason: String,
}

/// A row named by its id and what it is called.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct Named {
    pub id: String,
    pub name: String,
}

/// A version as a person names it: its revision in its role.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct Revision {
    pub id: String,
    pub revision: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub label: Option<String>,
}

impl PropertyChange {
    /// What the change is of, as the agent names it.
    pub fn key(&self) -> &'static str {
        match self {
            Self::Title { .. } => "title",
            Self::Marks { .. } => "marks",
            Self::Tags { .. } => "tags",
            Self::Stage { .. } => "stage",
            Self::Vibe { .. } => "vibe",
            Self::Star { .. } => "star",
            Self::Status { .. } => "status",
            Self::Tier { .. } => "tier",
            Self::Collection { .. } => "collection",
            Self::Plan { .. } => "plan",
            Self::Current { .. } => "current",
        }
    }
}

/// The arguments of `propose_work` that change a work's properties.
pub const ARGUMENTS: [&str; 10] = [
    "marks",
    "tags",
    "stage",
    "vibe",
    "star",
    "status",
    "tier",
    "collection",
    "plan",
    "current",
];

/// What an agent said about a work's properties, read against the work as
/// it stands and the profile's words: the changes, and what was left out
/// with why. What already stands as said is no change and is left out
/// without a word. A shape kilna cannot read at all refuses the call.
///
/// A work the package makes (`fresh`, read against [`crate::work::unmade`])
/// is made with
/// what is said of it: its title and vibe are the package's own, and it has
/// no version yet to stand for a role.
pub fn read(
    conn: &Connection,
    config: &ProfileConfig,
    work: &Work,
    args: &Map<String, Value>,
    fresh: bool,
) -> Result<(Vec<PropertyChange>, Vec<Reason>)> {
    let mut changes = Vec::new();
    let mut left_out = Vec::new();
    let mut skip = |outcome: Result<Option<PropertyChange>>,
                    changes: &mut Vec<PropertyChange>|
     -> Result<()> {
        match outcome {
            Ok(Some(change)) => changes.push(change),
            Ok(None) => {}
            Err(Error::Refused(refusal)) if refusal.code.starts_with("property.") => {
                left_out.push(Error::Refused(refusal).reason());
            }
            Err(other) => return Err(other),
        }
        Ok(())
    };

    if let Some(said) = args.get("title").and_then(Value::as_str).filter(|_| !fresh) {
        let said = said.trim();
        if !said.is_empty() && said != work.title {
            changes.push(PropertyChange::Title {
                was: work.title.clone(),
                becomes: said.to_owned(),
            });
        }
    }
    if let Some(raw) = args.get("marks") {
        let (add, remove) = add_and_remove(raw, "marks")?;
        let known: Vec<&str> = config.marks.iter().map(|m| m.key.as_str()).collect();
        let mut kept_add = Vec::new();
        for key in add {
            if known.contains(&key.as_str()) {
                if !work.marks.contains(&key) && !kept_add.contains(&key) {
                    kept_add.push(key);
                }
            } else {
                skip(Err(unknown_mark(&key, &known)), &mut changes)?;
            }
        }
        let kept_remove: Vec<String> = remove
            .into_iter()
            .filter(|key| work.marks.contains(key))
            .collect();
        if !kept_add.is_empty() || !kept_remove.is_empty() {
            changes.push(PropertyChange::Marks {
                was: work.marks.clone(),
                add: kept_add,
                remove: kept_remove,
            });
        }
    }
    if let Some(raw) = args.get("tags") {
        let (add, remove) = add_and_remove(raw, "tags")?;
        let has = |tag: &str| {
            work.tags
                .iter()
                .any(|own| crate::search::fold(own) == crate::search::fold(tag))
        };
        let mut kept_add: Vec<String> = Vec::new();
        for tag in add {
            let tag = tag.trim().to_owned();
            if !tag.is_empty()
                && !has(&tag)
                && !kept_add
                    .iter()
                    .any(|one| crate::search::fold(one) == crate::search::fold(&tag))
            {
                kept_add.push(tag);
            }
        }
        let kept_remove: Vec<String> = work
            .tags
            .iter()
            .filter(|own| {
                remove
                    .iter()
                    .any(|tag| crate::search::fold(tag.trim()) == crate::search::fold(own))
            })
            .cloned()
            .collect();
        if !kept_add.is_empty() || !kept_remove.is_empty() {
            changes.push(PropertyChange::Tags {
                was: work.tags.clone(),
                add: kept_add,
                remove: kept_remove,
            });
        }
    }
    if let Some(raw) = args.get("stage") {
        let outcome = stage_of(config, raw).map(|becomes| {
            (becomes != work.stage).then_some(PropertyChange::Stage {
                was: work.stage,
                becomes,
            })
        });
        skip(outcome, &mut changes)?;
    }
    if let Some(raw) = args.get("vibe").filter(|raw| !raw.is_null() && !fresh) {
        let said: Vibe =
            serde_json::from_value(raw.clone()).map_err(|_| Error::refused("mcp.badVibe"))?;
        let was = work.vibe.clone();
        let own = was.clone().unwrap_or_default();
        let becomes = Vibe {
            mood: said.mood.filter(|s| !s.trim().is_empty()).or(own.mood),
            character: said
                .character
                .filter(|s| !s.trim().is_empty())
                .or(own.character),
            complexity: said
                .complexity
                .filter(|s| !s.trim().is_empty())
                .or(own.complexity),
        };
        let outcome = match config.vibe().check(&becomes) {
            Ok(()) => Ok(
                (Some(&becomes) != was.as_ref() && becomes != Vibe::default())
                    .then_some(PropertyChange::Vibe { was, becomes }),
            ),
            Err(cause) => Err(Error::refused("property.vibe").param("reason", cause.reason())),
        };
        skip(outcome, &mut changes)?;
    }
    if let Some(raw) = args.get("star") {
        let becomes = raw.as_bool().ok_or_else(|| {
            Error::refused("mcp.badProperty")
                .param("key", "star")
                .param("shape", "`true` | `false`")
        })?;
        let was = work.bookmarked_at.is_some();
        if becomes != was {
            changes.push(PropertyChange::Star { was, becomes });
        }
    }
    if let Some(raw) = args.get("status") {
        let outcome = match raw {
            Value::Null => Ok(work
                .status_pinned_at
                .is_some()
                .then(|| PropertyChange::Status {
                    was: work.status.clone(),
                    becomes: None,
                })),
            Value::String(said) => manual_status(config, &work.kind, said.trim()).map(|key| {
                (key != work.status || work.status_pinned_at.is_none()).then(|| {
                    PropertyChange::Status {
                        was: work.status.clone(),
                        becomes: Some(key),
                    }
                })
            }),
            _ => {
                return Err(Error::refused("mcp.badProperty")
                    .param("key", "status")
                    .param("shape", "`\"<status>\"` | `null`"));
            }
        };
        skip(outcome, &mut changes)?;
    }
    if let Some(raw) = args.get("tier") {
        let was = work.tier_pinned.as_ref().map(|tier| PinnedTier {
            tier: tier.clone(),
            reason: work.tier_pin_reason.clone().unwrap_or_default(),
        });
        let outcome = match raw {
            Value::Null => Ok(was.is_some().then(|| PropertyChange::Tier {
                was: was.clone(),
                becomes: None,
            })),
            Value::Object(said) => pinned_tier(config, &work.kind, said).map(|becomes| {
                (Some(&becomes) != was.as_ref()).then(|| PropertyChange::Tier {
                    was: was.clone(),
                    becomes: Some(becomes),
                })
            }),
            _ => {
                return Err(Error::refused("mcp.badProperty")
                    .param("key", "tier")
                    .param(
                        "shape",
                        "`{\"tier\": \"<tier>\", \"reason\": \"<why>\"}` | `null`",
                    ));
            }
        };
        skip(outcome, &mut changes)?;
    }
    if let Some(raw) = args.get("collection") {
        let was = match &work.collection_id {
            Some(id) => crate::collection::get(conn, id)?.map(|c| Named {
                id: c.id,
                name: c.title,
            }),
            None => None,
        };
        let outcome = match raw {
            Value::Null => Ok(was.is_some().then(|| PropertyChange::Collection {
                was: was.clone(),
                becomes: None,
            })),
            Value::String(said) => {
                collection_named(conn, &work.profile_id, said.trim()).map(|becomes| {
                    (Some(&becomes.id) != was.as_ref().map(|w| &w.id)).then(|| {
                        PropertyChange::Collection {
                            was: was.clone(),
                            becomes: Some(becomes),
                        }
                    })
                })
            }
            _ => {
                return Err(Error::refused("mcp.badProperty")
                    .param("key", "collection")
                    .param("shape", "`\"<collection>\"` | `null`"));
            }
        };
        skip(outcome, &mut changes)?;
    }
    if let Some(raw) = args.get("plan") {
        let was = if fresh {
            None
        } else {
            planned(conn, config, &work.id)?
        };
        let becomes = match raw {
            Value::Null => None,
            Value::String(day) if crate::comment::is_day(day.trim()) => Some(day.trim().to_owned()),
            _ => return Err(bad_plan()),
        };
        // A work with a day of its own has no use for a slot: the calendar
        // would read it as gone the moment it was made.
        let own = match (&becomes, fresh) {
            (Some(_), false) => crate::work_plan::own_day(conn, &work.id)?,
            _ => None,
        };
        match own {
            Some(Some(day)) => skip(
                Err(Error::refused("property.planBooked").param("day", day)),
                &mut changes,
            )?,
            Some(None) => skip(Err(Error::refused("property.planReleased")), &mut changes)?,
            None if becomes != was => changes.push(PropertyChange::Plan { was, becomes }),
            None => {}
        }
    }
    if let Some(raw) = args.get("current").filter(|raw| !raw.is_null()) {
        if fresh {
            return Err(Error::refused("mcp.propertyNeedsWork").param("key", "current"));
        }
        let said: Vec<&Map<String, Value>> = match raw {
            Value::Object(one) => vec![one],
            Value::Array(list) => list.iter().filter_map(Value::as_object).collect(),
            _ => Vec::new(),
        };
        if said.is_empty() {
            return Err(Error::refused("mcp.badProperty")
                .param("key", "current")
                .param(
                    "shape",
                    "`[{\"role\": \"<role>\", \"version\": \"<version>\"}]`",
                ));
        }
        for one in said {
            let outcome = current_of(conn, config, work, one);
            skip(outcome, &mut changes)?;
        }
    }
    Ok((changes, left_out))
}

/// The day a work's slot in the plan stands on, while it is open: a slot
/// its work has since gone out past is read as gone, as the calendar reads
/// it.
fn planned(conn: &Connection, config: &ProfileConfig, work_id: &str) -> Result<Option<String>> {
    let Some(slot) = crate::work_plan::of_work(conn, work_id)? else {
        return Ok(None);
    };
    if crate::work_plan::closed(conn, &slot, config.plan_window())? {
        return Ok(None);
    }
    Ok(Some(slot.scheduled_at))
}

fn bad_plan() -> Error {
    Error::refused("mcp.badProperty")
        .param("key", "plan")
        .param("shape", "`\"YYYY-MM-DD\"` | `null`")
}

/// A list said whole (`["a"]`, added) or as `{add, remove}`.
fn add_and_remove(raw: &Value, key: &str) -> Result<(Vec<String>, Vec<String>)> {
    let strings = |value: Option<&Value>| -> Option<Vec<String>> {
        match value {
            None | Some(Value::Null) => Some(Vec::new()),
            Some(Value::Array(list)) => list
                .iter()
                .map(|one| one.as_str().map(|s| s.trim().to_owned()))
                .collect(),
            Some(Value::String(one)) => Some(vec![one.trim().to_owned()]),
            Some(_) => None,
        }
    };
    let read = match raw {
        Value::Object(said) => strings(said.get("add")).zip(strings(said.get("remove"))),
        other => strings(Some(other)).map(|add| (add, Vec::new())),
    };
    read.map(|(add, remove)| {
        (
            add.into_iter().filter(|s| !s.is_empty()).collect(),
            remove.into_iter().filter(|s| !s.is_empty()).collect(),
        )
    })
    .ok_or_else(|| {
        Error::refused("mcp.badProperty").param("key", key).param(
            "shape",
            "`[\"...\"]` | `{\"add\": [...], \"remove\": [...]}`",
        )
    })
}

fn unknown_mark(key: &str, known: &[&str]) -> Error {
    Error::refused("property.unknownMark")
        .param("mark", key)
        .param("known", known.join(", "))
}

/// The stop a stage is said by: its key in the profile's stages, or the
/// percent itself.
fn stage_of(config: &ProfileConfig, raw: &Value) -> Result<i64> {
    let stages = config.stages();
    let found = match raw {
        Value::Number(n) => n.as_i64().filter(|p| STOPS.contains(p)),
        Value::String(said) => {
            let said = said.trim();
            stages
                .iter()
                .find(|stage| stage.key == said)
                .map(|stage| stage.percent)
                .or_else(|| said.parse::<i64>().ok().filter(|p| STOPS.contains(p)))
        }
        _ => None,
    };
    found.ok_or_else(|| {
        Error::refused("property.unknownStage")
            .param("stage", raw.to_string().trim_matches('"').to_owned())
            .param(
                "known",
                stages
                    .iter()
                    .map(|stage| stage.key.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
            )
    })
}

/// A status of the kind's own that is set by hand: one kilna derives from
/// what happened to the work would be held against the facts.
fn manual_status(config: &ProfileConfig, kind: &str, said: &str) -> Result<String> {
    let statuses = &config.vocabulary(kind).statuses;
    let manual: Vec<&str> = statuses
        .iter()
        .filter(|status| status.derive == Derive::Manual)
        .map(|status| status.key.as_str())
        .collect();
    match statuses.iter().find(|status| status.key == said) {
        Some(status) if status.derive == Derive::Manual => Ok(status.key.clone()),
        Some(status) => Err(Error::refused("property.derivedStatus")
            .param("status", status.key.clone())
            .param("known", manual.join(", "))),
        None => Err(Error::refused("property.unknownStatus")
            .param("status", said)
            .param("known", manual.join(", "))),
    }
}

/// A tier of the kind's, and why it is held there.
fn pinned_tier(
    config: &ProfileConfig,
    kind: &str,
    said: &Map<String, Value>,
) -> Result<PinnedTier> {
    let tiers = &config.vocabulary(kind).tiers;
    let tier = said
        .get("tier")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or_default();
    if !tiers.iter().any(|one| one.key == tier) {
        return Err(Error::refused("property.unknownTier")
            .param("tier", tier)
            .param(
                "known",
                tiers
                    .iter()
                    .map(|one| one.key.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
            ));
    }
    let reason = said
        .get("reason")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or_default();
    if reason.is_empty() {
        return Err(Error::refused("property.tierNeedsReason").param("tier", tier));
    }
    Ok(PinnedTier {
        tier: tier.to_owned(),
        reason: reason.to_owned(),
    })
}

/// A collection of the profile, by id or exact title; a title two share is
/// left out rather than guessed.
fn collection_named(conn: &Connection, profile_id: &str, said: &str) -> Result<Named> {
    let all = crate::collection::list(conn, profile_id)?;
    let found: Vec<_> = match all.iter().find(|c| c.id == said) {
        Some(one) => vec![one],
        None => all.iter().filter(|c| c.title == said).collect(),
    };
    match found.as_slice() {
        [one] => Ok(Named {
            id: one.id.clone(),
            name: one.title.clone(),
        }),
        [] => Err(Error::refused("property.unknownCollection").param("collection", said)),
        many => Err(Error::refused("property.ambiguousCollection")
            .param("collection", said)
            .param("count", many.len())),
    }
}

/// The version an agent said should stand for a role, by id or revision,
/// against the one that stands now.
fn current_of(
    conn: &Connection,
    config: &ProfileConfig,
    work: &Work,
    said: &Map<String, Value>,
) -> Result<Option<PropertyChange>> {
    let role = said
        .get("role")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or_default();
    if !config
        .vocabulary(&work.kind)
        .version_roles
        .iter()
        .any(|r| r.key == role)
    {
        return Err(Error::refused("property.unknownRole")
            .param("role", role)
            .param("kind", work.kind.clone()));
    }
    let named = match said.get("version") {
        Some(Value::String(s)) => s.trim().to_owned(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    };
    let versions: Vec<_> = version::list(conn, &work.id)?
        .into_iter()
        .filter(|v| v.role == role)
        .collect();
    let Some(found) = versions
        .iter()
        .find(|v| v.id == named || v.revision.to_string() == named)
    else {
        return Err(Error::refused("property.unknownVersion")
            .param("version", named)
            .param("role", role));
    };
    let draft = version::is_draft(conn, &work.id, role)?;
    let standing = if draft {
        work.current_version_id.as_deref().and_then(|id| {
            // The work's current may be of another draft role; it is still
            // the one this would replace.
            version::list(conn, &work.id)
                .ok()?
                .into_iter()
                .find(|v| v.id == id)
        })
    } else {
        versions.iter().find(|v| v.is_main).cloned()
    };
    let revision = |v: &version::VersionSummary| Revision {
        id: v.id.clone(),
        revision: v.revision,
        label: v.label.clone(),
    };
    if standing.as_ref().is_some_and(|v| v.id == found.id) {
        return Ok(None);
    }
    Ok(Some(PropertyChange::Current {
        role: role.to_owned(),
        was: standing.as_ref().map(revision),
        becomes: revision(found),
    }))
}

/// Whether a change can still be kept on the work as the profile stands:
/// what was read when it was proposed is read again, because the profile
/// may have lost a mark or a status since.
pub fn check(
    conn: &Connection,
    config: &ProfileConfig,
    work: &Work,
    change: &PropertyChange,
) -> Result<()> {
    match change {
        PropertyChange::Title { becomes, .. } if becomes.trim().is_empty() => {
            Err(Error::refused("property.blankTitle"))
        }
        PropertyChange::Marks { add, .. } => {
            let known: Vec<&str> = config.marks.iter().map(|m| m.key.as_str()).collect();
            match add.iter().find(|key| !known.contains(&key.as_str())) {
                Some(key) => Err(unknown_mark(key, &known)),
                None => Ok(()),
            }
        }
        PropertyChange::Stage { becomes, .. } if !STOPS.contains(becomes) => {
            Err(Error::refused("property.unknownStage")
                .param("stage", *becomes)
                .param("known", "0, 25, 50, 75, 100"))
        }
        PropertyChange::Vibe { becomes, .. } => config
            .vibe()
            .check(becomes)
            .map_err(|cause| Error::refused("property.vibe").param("reason", cause.reason())),
        PropertyChange::Status {
            becomes: Some(key), ..
        } => manual_status(config, &work.kind, key).map(|_| ()),
        PropertyChange::Tier {
            becomes: Some(pinned),
            ..
        } => {
            let mut said = Map::new();
            said.insert("tier".into(), Value::String(pinned.tier.clone()));
            said.insert("reason".into(), Value::String(pinned.reason.clone()));
            pinned_tier(config, &work.kind, &said).map(|_| ())
        }
        PropertyChange::Collection {
            becomes: Some(named),
            ..
        } => match crate::collection::get(conn, &named.id)? {
            Some(found) if found.profile_id == work.profile_id => Ok(()),
            _ => Err(Error::refused("property.unknownCollection")
                .param("collection", named.name.clone())),
        },
        PropertyChange::Plan {
            becomes: Some(day), ..
        } if !crate::comment::is_day(day) => Err(bad_plan()),
        PropertyChange::Current { .. } if work.id.is_empty() => {
            Err(Error::refused("mcp.propertyNeedsWork").param("key", "current"))
        }
        PropertyChange::Current { role, becomes, .. } => {
            version::check_belongs(conn, &work.id, &becomes.id)?;
            match version::get(conn, &becomes.id)? {
                Some(found) if found.role == *role => Ok(()),
                _ => Err(Error::refused("property.unknownVersion")
                    .param("version", becomes.revision)
                    .param("role", role.clone())),
            }
        }
        _ => Ok(()),
    }
}

/// The changes as the message carries them: a line each, what it is and
/// what it becomes, in the language of the speech.
pub fn render(
    changes: &[PropertyChange],
    config: &ProfileConfig,
    kind: &str,
    speech: Speech<'_>,
) -> String {
    if changes.is_empty() {
        return String::new();
    }
    let vocabulary = config.vocabulary(kind);
    let mark = |key: &String| {
        config
            .marks
            .iter()
            .find(|m| m.key == *key)
            .map_or(key.clone(), |m| speech.word(&m.label).to_owned())
    };
    let stage = |percent: i64| {
        config
            .stages()
            .iter()
            .find(|s| s.percent == percent)
            .map_or(format!("{percent}%"), |s| speech.word(&s.label).to_owned())
    };
    let status = |key: &str| {
        vocabulary
            .statuses
            .iter()
            .find(|s| s.key == key)
            .map_or(key.to_owned(), |s| speech.word(&s.label).to_owned())
    };
    let tier = |pinned: &PinnedTier| {
        let label = vocabulary
            .tiers
            .iter()
            .find(|t| t.key == pinned.tier)
            .map_or(pinned.tier.clone(), |t| speech.word(&t.label).to_owned());
        format!("{label} ({})", pinned.reason)
    };
    let vibe = |said: &Vibe| {
        let axes = config.vibe();
        [
            said.mood.as_ref().map(|key| {
                axes.moods
                    .iter()
                    .find(|m| m.key == *key)
                    .map_or(key.clone(), |m| speech.word(&m.label).to_owned())
            }),
            said.character.as_ref().map(|key| {
                axes.characters
                    .iter()
                    .find(|c| c.key == *key)
                    .map_or(key.clone(), |c| speech.word(&c.label).to_owned())
            }),
            said.complexity.as_ref().map(|key| {
                axes.complexities
                    .iter()
                    .find(|c| c.key == *key)
                    .map_or(key.clone(), |c| speech.word(&c.label).to_owned())
            }),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ")
    };
    let revision = |r: &Revision| {
        let number = speech.say_with(
            "proposalBody.property.revision",
            &[("revision", serde_json::json!(r.revision))],
        );
        match &r.label {
            Some(label) => format!("{number} - {label}"),
            None => number,
        }
    };
    let none = speech.say("proposalBody.property.none");
    let changed = |add: &[String], remove: &[String], name: &dyn Fn(&String) -> String| {
        add.iter()
            .map(|one| format!("+ {}", name(one)))
            .chain(remove.iter().map(|one| format!("- {}", name(one))))
            .collect::<Vec<_>>()
            .join(", ")
    };

    let mut out = format!("### {}\n\n", speech.say("proposalBody.properties"));
    for change in changes {
        let label = speech.say(label_key(change));
        let line = match change {
            PropertyChange::Title { was, becomes } => format!("{was} → {becomes}"),
            PropertyChange::Marks { add, remove, .. } => changed(add, remove, &mark),
            PropertyChange::Tags { add, remove, .. } => {
                changed(add, remove, &|tag: &String| tag.clone())
            }
            PropertyChange::Stage { was, becomes } => {
                format!("{} → {}", stage(*was), stage(*becomes))
            }
            PropertyChange::Vibe { was, becomes } => format!(
                "{} → {}",
                was.as_ref().map_or(none.clone(), &vibe),
                vibe(becomes)
            ),
            PropertyChange::Star { becomes, .. } => speech.say(if *becomes {
                "proposalBody.property.starred"
            } else {
                "proposalBody.property.unstarred"
            }),
            PropertyChange::Status { was, becomes } => format!(
                "{} → {}",
                status(was),
                becomes
                    .as_deref()
                    .map_or_else(|| speech.say("proposalBody.property.handedBack"), &status)
            ),
            PropertyChange::Tier { was, becomes } => format!(
                "{} → {}",
                was.as_ref().map_or(none.clone(), &tier),
                becomes
                    .as_ref()
                    .map_or_else(|| speech.say("proposalBody.property.scoreSpeaks"), &tier)
            ),
            PropertyChange::Collection { was, becomes } => format!(
                "{} → {}",
                was.as_ref().map_or(none.clone(), |c| c.name.clone()),
                becomes.as_ref().map_or(none.clone(), |c| c.name.clone())
            ),
            PropertyChange::Plan { was, becomes } => format!(
                "{} → {}",
                was.clone().unwrap_or_else(|| none.clone()),
                becomes
                    .clone()
                    .unwrap_or_else(|| speech.say("proposalBody.property.unplanned"))
            ),
            PropertyChange::Current { role, was, becomes } => {
                let role = vocabulary
                    .version_roles
                    .iter()
                    .find(|r| r.key == *role)
                    .map_or(role.clone(), |r| speech.word(&r.label).to_owned());
                format!(
                    "{role}: {} → {}",
                    was.as_ref().map_or(none.clone(), &revision),
                    revision(becomes)
                )
            }
        };
        out.push_str(&format!("- **{label}:** {line}\n"));
    }
    out.push('\n');
    out
}

/// The word a change is called by in the message: a literal per property,
/// so the locale gate reads each key out of the source.
fn label_key(change: &PropertyChange) -> &'static str {
    match change {
        PropertyChange::Title { .. } => "proposalBody.property.title",
        PropertyChange::Marks { .. } => "proposalBody.property.marks",
        PropertyChange::Tags { .. } => "proposalBody.property.tags",
        PropertyChange::Stage { .. } => "proposalBody.property.stage",
        PropertyChange::Vibe { .. } => "proposalBody.property.vibe",
        PropertyChange::Star { .. } => "proposalBody.property.star",
        PropertyChange::Status { .. } => "proposalBody.property.status",
        PropertyChange::Tier { .. } => "proposalBody.property.tier",
        PropertyChange::Collection { .. } => "proposalBody.property.collection",
        PropertyChange::Plan { .. } => "proposalBody.property.plan",
        PropertyChange::Current { .. } => "proposalBody.property.current",
    }
}
