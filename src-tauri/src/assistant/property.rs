//! What a package changes about a work that is there (v0.185, ADR 0105): its
//! title, marks, tags, stage, vibe, star, status, pinned tier, collection,
//! the version that stands for a role, the picture that is its cover and the
//! stretches it is cut from (v0.250) - each said as it is and as it would
//! become, read and kept one by one.
//!
//! An agent read these and could not touch them: a mark meant a script
//! driving the window, twelve songs meant twelve of those. Each change here is
//! the edit a hand makes on the card, so an undo takes it back like one.

use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::proposal::PackagedCut;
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
    /// A picture the work has - attached to it, or lying in its folder - as
    /// its cover; the cover it replaces is a candidate again (v0.250).
    Cover {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        was: Option<CoverFile>,
        becomes: CoverFile,
    },
    /// A file of the work's folder as its finished one (v1.23): the video a
    /// short is cut from, the track a clip is made on. With how long it runs,
    /// when that is not the length the work says.
    File {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        was: Option<String>,
        /// Its place inside the work's folder, `/` between the steps.
        becomes: String,
        /// Seconds.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        duration: Option<f64>,
    },
    /// The work it is made from, another than it was (v1.22): a short cut
    /// from the new clip. Its stretches go with it, since a stretch is of a
    /// source: these, in this order, of the new one.
    Source {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        was: Option<Named>,
        becomes: Named,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(optional, as = "Option<Vec<PackagedCut>>")]
        cuts: Vec<PackagedCut>,
    },
    /// One stretch the work is cut from: an end moved, or its label (v0.250).
    Cut {
        id: String,
        /// Where it stands in the splice, from 1.
        number: usize,
        was: PackagedCut,
        becomes: PackagedCut,
    },
    /// The whole splice: these stretches, in this order, in place of the ones
    /// it has (v0.250).
    Cuts {
        was: Vec<PackagedCut>,
        becomes: Vec<PackagedCut>,
    },
}

/// A picture as a person knows it, and where it lies.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct CoverFile {
    /// Its place inside the work's folder, `/` between the steps; for a copy
    /// kilna keeps elsewhere, the name it arrived under.
    pub name: String,
    pub path: String,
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
            Self::Cover { .. } => "cover",
            Self::File { .. } => "file",
            Self::Source { .. } => "from",
            Self::Cut { .. } | Self::Cuts { .. } => "cuts",
        }
    }
}

/// The arguments of `propose_work` that change a work's properties.
pub const ARGUMENTS: [&str; 14] = [
    "file",
    "from",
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
    "cover",
    "cuts",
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
    if let Some(raw) = args.get("cover").filter(|raw| !raw.is_null()) {
        if fresh {
            return Err(Error::refused("mcp.propertyNeedsWork").param("key", "cover"));
        }
        let said = raw.as_str().map(str::trim).unwrap_or_default();
        if said.is_empty() {
            return Err(Error::refused("mcp.badProperty")
                .param("key", "cover")
                .param("shape", "`\"<file>\"`"));
        }
        skip(cover_of(conn, config, work, said), &mut changes)?;
    }
    if let Some(raw) = args.get("file").filter(|raw| !raw.is_null()) {
        if fresh {
            return Err(Error::refused("mcp.propertyNeedsWork").param("key", "file"));
        }
        let said = raw.as_str().map(str::trim).unwrap_or_default();
        if said.is_empty() {
            return Err(Error::refused("mcp.badProperty")
                .param("key", "file")
                .param("shape", "`\"<file>\"`"));
        }
        skip(finished_of(conn, config, work, said), &mut changes)?;
    }
    Ok((changes, left_out))
}

/// One file a work has, attached to it or lying in its folder, with the ways
/// it can be named.
struct Known {
    file: CoverFile,
    /// The id it is attached by; none for one that only lies in the folder.
    asset_id: Option<String>,
    /// What it was called before kilna filed it.
    original: Option<String>,
    picture: bool,
    cover: bool,
}

/// Every file `work` has: the attached ones, then the ones only lying in its
/// folder.
fn files_of(conn: &Connection, config: &ProfileConfig, work: &Work) -> Result<Vec<Known>> {
    let located = crate::folder::of_work(conn, config, work)?;
    let folder = (located.state == crate::folder::FolderState::Found)
        .then_some(located.path.as_deref())
        .flatten()
        .map(Path::new);
    let mut known: Vec<Known> = crate::asset::for_work(conn, &work.id)?
        .into_iter()
        .map(|asset| Known {
            file: CoverFile {
                name: name_of(
                    folder,
                    Path::new(&asset.path),
                    asset.original_name.as_deref(),
                ),
                path: asset.path.clone(),
            },
            picture: crate::asset::is_picture(&asset),
            cover: asset.kind == crate::asset::COVER,
            original: asset.original_name,
            asset_id: Some(asset.id),
        })
        .collect();
    known.extend(located.files.into_iter().map(|lying| Known {
        picture: crate::asset::is_picture_name(&lying.path),
        file: CoverFile {
            name: lying.relative,
            path: lying.path,
        },
        asset_id: None,
        original: None,
        cover: false,
    }));
    Ok(known)
}

/// A picture a work has, as an agent names one for its cover (v0.250).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NamedPicture {
    pub name: String,
    /// What it is attached by, when it is: two copies kilna keeps may have
    /// arrived under one name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Whether it is the cover now.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub cover: bool,
}

/// A file a work has, as an agent names one for its cover or for its finished
/// file (v1.37).
pub struct NamedFile {
    pub name: String,
    pub path: String,
    /// What it is attached by; none for one that only lies in the folder.
    pub id: Option<String>,
    pub picture: bool,
    pub cover: bool,
}

/// Every file a work has: the attached ones, then the ones lying in its
/// folder.
pub fn named_files(
    conn: &Connection,
    config: &ProfileConfig,
    work: &Work,
) -> Result<Vec<NamedFile>> {
    Ok(files_of(conn, config, work)?
        .into_iter()
        .map(|known| NamedFile {
            name: known.file.name,
            path: known.file.path,
            id: known.asset_id,
            picture: known.picture,
            cover: known.cover,
        })
        .collect())
}

/// The pictures a work has, the cover first and the rest by name.
pub fn pictures_of(
    conn: &Connection,
    config: &ProfileConfig,
    work: &Work,
) -> Result<Vec<NamedPicture>> {
    let mut pictures: Vec<NamedPicture> = files_of(conn, config, work)?
        .into_iter()
        .filter(|known| known.picture)
        .map(|known| NamedPicture {
            name: known.file.name,
            id: known.asset_id,
            cover: known.cover,
        })
        .collect();
    pictures.sort_by(|a, b| (!a.cover, &a.name).cmp(&(!b.cover, &b.name)));
    Ok(pictures)
}

/// The picture an agent said should be the work's cover, against the one
/// that is. Said exactly - an attached file's id, a whole path, a place
/// inside the work's folder - it is that one; said by a bare name, it is the
/// only file of the work so called, and two of them are left out rather than
/// guessed between.
fn cover_of(
    conn: &Connection,
    config: &ProfileConfig,
    work: &Work,
    said: &str,
) -> Result<Option<PropertyChange>> {
    let files = files_of(conn, config, work)?;
    let chosen = named_file(&files, said)?;
    if !chosen.picture {
        return Err(Error::refused("property.coverNotPicture").param("cover", said));
    }
    let was = files
        .iter()
        .find(|known| known.cover)
        .map(|known| known.file.clone());
    let becomes = chosen.file.clone();
    Ok((was.as_ref() != Some(&becomes)).then_some(PropertyChange::Cover { was, becomes }))
}

/// The file an agent said is the work's finished one (v1.23), named as a cover
/// is, against the one kilna reads now. It has to lie in the work's folder,
/// where the finished file is looked for. Its length goes with it: what is cut
/// from the work is held to the length it says, and a file made anew runs
/// longer or shorter than the last.
fn finished_of(
    conn: &Connection,
    config: &ProfileConfig,
    work: &Work,
    said: &str,
) -> Result<Option<PropertyChange>> {
    let files = files_of(conn, config, work)?;
    let path = PathBuf::from(&named_file(&files, said)?.file.path);
    let located = crate::folder::locate(conn, config, work)?;
    let becomes = located
        .path
        .as_deref()
        .and_then(|folder| crate::work_files::relative_in(&path, Path::new(folder)))
        .ok_or_else(|| Error::refused("property.fileOutside").param("file", said))?;
    let timed = config
        .work_meta_fields
        .iter()
        .any(|field| field.key == crate::scene::DURATION && field.applies_to(&work.kind));
    let duration = crate::media_facts::read(&path)
        .ok()
        .and_then(|facts| facts.duration_ms)
        .filter(|_| timed)
        // To the tenth: nobody cuts finer, and a header's milliseconds would
        // read as a change of every file.
        .map(|ms| (ms as f64 / 100.0).round() / 10.0)
        .filter(|seconds| {
            crate::scene::duration_of(work).is_none_or(|own| (own - seconds).abs() >= 1.0)
        });
    let was = located.file.relative;
    Ok(
        (was.as_ref() != Some(&becomes) || duration.is_some()).then_some(PropertyChange::File {
            was,
            becomes,
            duration,
        }),
    )
}

/// The file of the work an agent named: exactly - by the id it is attached
/// under, its whole path, its place inside the folder - or by a bare name only
/// one of them has.
fn named_file<'a>(files: &'a [Known], said: &str) -> Result<&'a Known> {
    let place = said.replace('\\', "/");
    let exact = files.iter().find(|known| {
        known.asset_id.as_deref() == Some(said)
            || crate::folder::same_place(Path::new(&known.file.path), Path::new(said))
            || (place.contains('/') && known.file.name.eq_ignore_ascii_case(&place))
    });
    match exact {
        Some(known) => Ok(known),
        None => {
            let mut called = files.iter().filter(|known| {
                let own = Path::new(&known.file.path)
                    .file_name()
                    .map(|name| name.to_string_lossy());
                own.is_some_and(|name| name.eq_ignore_ascii_case(said))
                    || known
                        .original
                        .as_deref()
                        .is_some_and(|name| name.eq_ignore_ascii_case(said))
            });
            match (called.next(), called.count()) {
                (Some(known), 0) => Ok(known),
                (Some(_), more) => Err(Error::refused("property.ambiguousFile")
                    .param("file", said)
                    .param("count", more + 1)),
                (None, _) => Err(Error::refused("property.unknownFile").param("file", said)),
            }
        }
    }
}

/// What a file of a work is called: its place inside the work's folder, `/`
/// between the steps; a copy kilna keeps elsewhere by the name it arrived
/// under, since the one it is kept under is an id.
fn name_of(folder: Option<&Path>, path: &Path, original: Option<&str>) -> String {
    let inside = folder
        .and_then(|folder| path.strip_prefix(folder).ok())
        .map(|inside| {
            inside
                .iter()
                .map(|step| step.to_string_lossy())
                .collect::<Vec<_>>()
                .join("/")
        })
        .filter(|inside| !inside.is_empty());
    inside
        .or_else(|| original.map(str::to_owned))
        .unwrap_or_else(|| {
            path.file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default()
        })
}

/// A stretch the work is cut from, as a package says one.
pub fn stretch(cut: &crate::cut::Cut) -> PackagedCut {
    PackagedCut {
        source_id: cut.source_id.clone(),
        source_title: cut.source_title.clone(),
        starts_at: cut.starts_at,
        ends_at: cut.ends_at,
        label: cut.label.clone(),
    }
}

/// Whether `work` can be made from the work `source_id` names: one of its
/// space, that is not itself and was not made from it.
pub fn check_source(conn: &Connection, work: &Work, source_id: &str, name: &str) -> Result<()> {
    match crate::work::get(conn, source_id)? {
        Some(source) if source.profile_id == work.profile_id => {}
        _ => return Err(Error::refused("proposal.sourceGone").param("title", name)),
    }
    if source_id == work.id
        || crate::link::descendants(conn, &work.id)?
            .iter()
            .any(|(id, _)| id == source_id)
    {
        return Err(Error::refused("proposal.sourceIsOwn")
            .param("source", name)
            .param("title", work.title.clone()));
    }
    Ok(())
}

/// Whether a stretch can be cut from a work made from `sources`: of one of
/// them, still there, and within it as far as its length is known.
pub fn check_stretch(conn: &Connection, sources: &[String], cut: &PackagedCut) -> Result<()> {
    if !sources.contains(&cut.source_id) {
        return Err(
            Error::refused("proposal.cutNotFromSource").param("title", cut.source_title.clone())
        );
    }
    match crate::work::get(conn, &cut.source_id)? {
        Some(source) => crate::cut::check(&source, cut.starts_at, cut.ends_at),
        None => Err(Error::refused("proposal.sourceGone").param("title", cut.source_title.clone())),
    }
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
pub(crate) fn collection_named(conn: &Connection, profile_id: &str, said: &str) -> Result<Named> {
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
        PropertyChange::Cover { becomes, .. } if !Path::new(&becomes.path).is_file() => {
            Err(Error::refused("property.coverGone").param("cover", becomes.name.clone()))
        }
        PropertyChange::Cut {
            id,
            number,
            becomes,
            ..
        } => match crate::cut::get(conn, id)? {
            Some(cut) if cut.work_id == work.id => {
                check_stretch(conn, std::slice::from_ref(&cut.source_id), becomes)
            }
            _ => Err(Error::refused("property.cutGone").param("cut", *number)),
        },
        PropertyChange::File { becomes, .. } => {
            let located = crate::folder::locate(conn, config, work)?;
            let there = located
                .path
                .is_some_and(|folder| Path::new(&folder).join(becomes).is_file());
            if there {
                Ok(())
            } else {
                Err(Error::refused("property.fileGone").param("file", becomes.clone()))
            }
        }
        PropertyChange::Source { becomes, cuts, .. } => {
            check_source(conn, work, &becomes.id, &becomes.name)?;
            cuts.iter()
                .try_for_each(|cut| check_stretch(conn, std::slice::from_ref(&becomes.id), cut))
        }
        PropertyChange::Cuts { becomes, .. } => {
            let sources: Vec<String> = crate::link::sources(conn, &work.id)?
                .into_iter()
                .map(|link| link.source_id)
                .collect();
            becomes
                .iter()
                .try_for_each(|cut| check_stretch(conn, &sources, cut))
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
    let mut out = format!("### {}\n\n", speech.say("proposalBody.properties"));
    for change in changes {
        let said = say(change, config, kind, speech);
        let of = said.of.map(|of| format!("{of}: ")).unwrap_or_default();
        let line = match (said.delta, said.was) {
            (Some(delta), _) => delta,
            (None, Some(was)) => format!("{was} → {}", said.becomes),
            (None, None) => said.becomes,
        };
        out.push_str(&format!("- **{}:** {of}{line}\n", said.label));
    }
    out.push('\n');
    out
}

/// One change in words.
pub struct Said {
    /// What it is of: "Title".
    pub label: String,
    /// Which of them, where a work has several: the role, the stretch.
    pub of: Option<String>,
    /// What it is now; none where what it becomes says it all.
    pub was: Option<String>,
    pub becomes: String,
    /// Only what is added and taken off, for a list the rest of which stays.
    pub delta: Option<String>,
}

/// A change in the language of the speech and the words of the profile.
pub fn say(
    change: &PropertyChange,
    config: &ProfileConfig,
    kind: &str,
    speech: Speech<'_>,
) -> Said {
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

    let list = |of: Vec<String>| {
        if of.is_empty() {
            none.clone()
        } else {
            of.join(", ")
        }
    };
    // What a list is once the change is made: the rest of it stays.
    let after = |was: &[String], add: &[String], remove: &[String]| -> Vec<String> {
        was.iter()
            .filter(|one| !remove.contains(one))
            .chain(add.iter().filter(|one| !was.contains(one)))
            .cloned()
            .collect()
    };
    let (of, was, becomes, delta) = match change {
        PropertyChange::Title { was, becomes } => (None, Some(was.clone()), becomes.clone(), None),
        PropertyChange::Marks { was, add, remove } => (
            None,
            Some(list(was.iter().map(&mark).collect())),
            list(after(was, add, remove).iter().map(&mark).collect()),
            Some(changed(add, remove, &mark)),
        ),
        PropertyChange::Tags { was, add, remove } => (
            None,
            Some(list(was.clone())),
            list(after(was, add, remove)),
            Some(changed(add, remove, &|tag: &String| tag.clone())),
        ),
        PropertyChange::Stage { was, becomes } => (None, Some(stage(*was)), stage(*becomes), None),
        PropertyChange::Vibe { was, becomes } => (
            None,
            Some(was.as_ref().map_or(none.clone(), vibe)),
            vibe(becomes),
            None,
        ),
        PropertyChange::Star { becomes, .. } => (
            None,
            None,
            speech.say(if *becomes {
                "proposalBody.property.starred"
            } else {
                "proposalBody.property.unstarred"
            }),
            None,
        ),
        PropertyChange::Status { was, becomes } => (
            None,
            Some(status(was)),
            becomes
                .as_deref()
                .map_or_else(|| speech.say("proposalBody.property.handedBack"), status),
            None,
        ),
        PropertyChange::Tier { was, becomes } => (
            None,
            Some(was.as_ref().map_or(none.clone(), tier)),
            becomes
                .as_ref()
                .map_or_else(|| speech.say("proposalBody.property.scoreSpeaks"), tier),
            None,
        ),
        PropertyChange::Collection { was, becomes } => (
            None,
            Some(was.as_ref().map_or(none.clone(), |c| c.name.clone())),
            becomes.as_ref().map_or(none.clone(), |c| c.name.clone()),
            None,
        ),
        PropertyChange::Plan { was, becomes } => (
            None,
            Some(was.clone().unwrap_or_else(|| none.clone())),
            becomes
                .clone()
                .unwrap_or_else(|| speech.say("proposalBody.property.unplanned")),
            None,
        ),
        PropertyChange::Current { role, was, becomes } => (
            Some(
                vocabulary
                    .version_roles
                    .iter()
                    .find(|r| r.key == *role)
                    .map_or(role.clone(), |r| speech.word(&r.label).to_owned()),
            ),
            Some(was.as_ref().map_or(none.clone(), revision)),
            revision(becomes),
            None,
        ),
        PropertyChange::Cover { was, becomes } => (
            None,
            Some(was.as_ref().map_or(none.clone(), |file| file.name.clone())),
            becomes.name.clone(),
            None,
        ),
        PropertyChange::Cut {
            number,
            was,
            becomes,
            ..
        } => (
            Some(number.to_string()),
            Some(span(was)),
            span(becomes),
            None,
        ),
        PropertyChange::File {
            was,
            becomes,
            duration,
        } => (
            None,
            Some(was.clone().unwrap_or_else(|| none.clone())),
            match duration {
                Some(seconds) => format!("{becomes} ({})", crate::scene::timecode(*seconds)),
                None => becomes.clone(),
            },
            None,
        ),
        PropertyChange::Source { was, becomes, cuts } => (
            None,
            Some(was.as_ref().map_or(none.clone(), |was| was.name.clone())),
            if cuts.is_empty() {
                becomes.name.clone()
            } else {
                format!(
                    "{} ({})",
                    becomes.name,
                    list(cuts.iter().map(span).collect())
                )
            },
            None,
        ),
        PropertyChange::Cuts { was, becomes } => (
            None,
            Some(list(was.iter().map(span).collect())),
            list(becomes.iter().map(span).collect()),
            None,
        ),
    };
    Said {
        label: speech.say(label_key(change)),
        of,
        was,
        becomes,
        delta,
    }
}

/// A stretch in a line: its seconds, and what it is called.
pub fn span(cut: &PackagedCut) -> String {
    let seconds = format!(
        "{}-{}",
        crate::scene::timecode(cut.starts_at),
        crate::scene::timecode(cut.ends_at)
    );
    match &cut.label {
        Some(label) => format!("{seconds} · {label}"),
        None => seconds,
    }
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
        PropertyChange::Cover { .. } => "proposalBody.property.cover",
        PropertyChange::File { .. } => "proposalBody.property.file",
        PropertyChange::Source { .. } => "proposalBody.property.source",
        PropertyChange::Cut { .. } => "proposalBody.property.cut",
        PropertyChange::Cuts { .. } => "proposalBody.property.cuts",
    }
}
