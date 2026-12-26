//! Packs of styles from a registry (v0.131, FR-06): a static index of packs and
//! a manifest per pack, read from a folder or a URL - the snapshot shipped
//! beside the application, a folder of the person's, or a site such as GitHub
//! Pages - and installed into the open space's style dictionary whole or one
//! brick at a time.
//!
//! A pack's brick is a shipped entry like any other (ADR 0087): its id is
//! decided by the profile, the pack and the brick, so installing twice makes
//! no second brick; one nobody touched takes the pack's newer wording; one its
//! owner changed keeps their words; one they deleted stays deleted unless they
//! install that very brick again - and then it comes back out of the trash,
//! the one brick under its one id (v0.175). Every brick is written by the
//! gestures a person's own are - `style.create`, `style.update`,
//! `trash.restore` - so the history says it and an undo takes it back.
//!
//! A site is read through a [`Registry`] (v0.175): every file read from it is
//! kept in the application's database, and a site that cannot be reached is
//! read from that copy, said with the moment it was kept. Being offline is
//! found, not switched.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use sha2::Digest;

use crate::error::{Error, Result};
use crate::profile::config::{Label, ProfileConfig};
use crate::style_brick::{self, Content, NewStyleBrick, StyleBrick, StyleBrickPatch};
use crate::style_set::{Shipped, ShippedFrom};

/// The registry's own folder in the snapshot shipped with the application.
pub const BUILTIN_DIR: &str = "style-registry";

/// The format of an index this build reads.
pub const FORMAT: u32 = 1;

/// The root of a registry.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
pub struct PackIndex {
    pub format_version: u32,
    pub packs: Vec<PackEntry>,
}

/// One pack as the index lists it.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
pub struct PackEntry {
    pub id: String,
    pub version: String,
    /// The SHA-256 of the pack's manifest, as hex: what it is checked against
    /// when it is read.
    pub digest: String,
    pub title: Label,
    pub description: Label,
    /// Which half of the dictionary it fills: `picture`, `motion`, `sound`.
    pub half: String,
    pub category: String,
    pub brick_count: u32,
    pub updated_at: String,
    /// Where its manifest is, relative to the index: `packs/<id>.json`.
    pub manifest_url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub preview_webp_url: Option<String>,
}

/// A pack's manifest: its bricks.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
pub struct PackManifest {
    pub id: String,
    pub version: String,
    pub bricks: Vec<PackBrick>,
}

/// One brick of a pack, in the schema of the starter set (`SetBrick`), with
/// its preview and what it needs, gives and cannot sit beside (FR-07).
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
pub struct PackBrick {
    pub key: String,
    /// A key of the profile's `style_types`.
    #[serde(rename = "type")]
    #[ts(rename = "type")]
    pub type_key: String,
    pub label: Label,
    /// The family it is filed under: the pack's own, registered on install.
    /// A type's style may stand under none (v1.40), said by an empty word.
    #[serde(default)]
    pub family: String,
    /// The words that go into a prompt, in English, naming no artist.
    pub description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub when: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub explanation: Option<Label>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<String>>")]
    pub colours: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub sample: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub preview_webp: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<String>>")]
    pub needs: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<String>>")]
    pub provides: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<String>>")]
    pub conflicts: Vec<String>,
    /// The frame it holds, for a type made of frames (v0.214): installed,
    /// it stands beside the eight layouts as a frame the owner saved does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub framing: Option<crate::cover::Framing>,
    /// What it is found by (v1.0); a word this version does not know is left
    /// out as the file is read.
    #[serde(
        default,
        deserialize_with = "crate::style_facet::known",
        skip_serializing_if = "Vec::is_empty"
    )]
    #[ts(optional, as = "Option<Vec<String>>")]
    pub facets: Vec<String>,
}

impl PackBrick {
    /// What the brick says, as the dictionary fingerprints a brick's words.
    fn content(&self) -> Content<'_> {
        Content {
            type_key: &self.type_key,
            name: self.label.as_str(),
            label: Some(&self.label),
            family: Some(self.family.as_str()).filter(|text| !text.is_empty()),
            description: Some(self.description.as_str()).filter(|text| !text.is_empty()),
            when_to_use: self.when.as_deref(),
            colours: &self.colours,
            sample: self.sample.as_deref(),
            explanation: self.explanation.as_ref(),
            needs: &self.needs,
            provides: &self.provides,
            conflicts: &self.conflicts,
            framing: self.framing.as_ref(),
            facets: &self.facets,
        }
    }

    /// The contract the brick carries into the dictionary.
    pub fn contract(&self) -> crate::style_brick::Contract {
        crate::style_brick::Contract {
            needs: self.needs.clone(),
            provides: self.provides.clone(),
            conflicts: self.conflicts.clone(),
        }
    }

    pub fn digest(&self) -> String {
        self.content().digest()
    }

    /// The brick as kilna ships it (v0.175), from `entry`'s pack; `given`
    /// is the fingerprint of the words the space's brick was last given.
    pub fn shipped(&self, entry: &PackEntry, given: Option<&str>) -> Shipped {
        self.said_by(
            ShippedFrom::Pack {
                id: entry.id.clone(),
                title: entry.title.clone(),
            },
            given,
        )
    }

    /// The same, from whoever gives it: a pack, or a type of space.
    pub fn said_by(&self, from: ShippedFrom, given: Option<&str>) -> Shipped {
        let digest = self.digest();
        Shipped {
            from,
            type_key: self.type_key.clone(),
            name: self.label.as_str().to_owned(),
            label: self.label.clone(),
            family: Some(self.family.clone()).filter(|text| !text.is_empty()),
            description: self.description.clone(),
            when_to_use: self.when.clone(),
            explanation: self.explanation.clone(),
            colours: self.colours.clone(),
            sample: self.sample.clone(),
            contract: self.contract(),
            facets: self.facets.clone(),
            framing: self.framing,
            newer: given.is_some_and(|given| given != digest),
            digest,
        }
    }

    /// The brick a space makes of it.
    pub fn arriving(&self, source: String) -> NewStyleBrick {
        NewStyleBrick {
            type_key: self.type_key.clone(),
            name: self.label.as_str().to_owned(),
            label: Some(self.label.clone()),
            description: Some(self.description.clone()).filter(|text| !text.is_empty()),
            family: Some(self.family.clone()).filter(|text| !text.is_empty()),
            when_to_use: self.when.clone(),
            colours: Some(self.colours.clone()),
            sample: self.sample.clone(),
            explanation: self.explanation.clone(),
            set_key: Some(self.key.clone()),
            set_digest: Some(self.digest()),
            source: Some(source),
            contract: Some(self.contract()),
            facets: Some(self.facets.clone()),
            framing: self.framing,
            ..NewStyleBrick::default()
        }
    }
}

/// Where a registry is read from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(tag = "kind", content = "location", rename_all = "snake_case")]
#[ts(rename = "PackSource")]
pub enum Source {
    /// The snapshot shipped beside the application.
    Builtin,
    /// A folder on this machine holding an `index.json`.
    Folder(String),
    /// A site serving an `index.json` - its URL, the index's own or its folder's.
    Url(String),
}

impl Source {
    /// A stable name for the source, as the window and the history say it.
    pub fn id(&self) -> String {
        match self {
            Source::Builtin => "builtin".into(),
            Source::Folder(path) => format!("folder:{path}"),
            Source::Url(url) => format!("url:{url}"),
        }
    }
}

/// Where the files read from a site are kept, so a site that cannot be
/// reached is still read as it last was (v0.175): the application's
/// database, or nowhere.
pub trait Cache {
    /// The file and the moment it was kept.
    fn get(&self, source: &str, path: &str) -> Option<(Vec<u8>, String)>;
    fn put(&self, source: &str, path: &str, body: &[u8], at: &str);
}

/// The application's database keeps them, in `registry_cache`.
impl Cache for Connection {
    fn get(&self, source: &str, path: &str) -> Option<(Vec<u8>, String)> {
        self.query_row(
            "SELECT body, fetched_at FROM registry_cache WHERE source = ?1 AND path = ?2",
            params![source, path],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .unwrap_or_else(|cause| {
            crate::log::warn(
                "packs",
                &format!("the kept copy could not be read: {cause}"),
            );
            None
        })
    }

    fn put(&self, source: &str, path: &str, body: &[u8], at: &str) {
        let kept = self.execute(
            "INSERT INTO registry_cache (source, path, body, fetched_at) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (source, path) DO UPDATE SET body = ?3, fetched_at = ?4",
            params![source, path, body, at],
        );
        if let Err(cause) = kept {
            crate::log::warn(
                "packs",
                &format!("a copy of {path} could not be kept: {cause}"),
            );
        }
    }
}

/// Keeps nothing: a site is read only while it can be reached.
pub struct NoCache;

impl Cache for NoCache {
    fn get(&self, _: &str, _: &str) -> Option<(Vec<u8>, String)> {
        None
    }

    fn put(&self, _: &str, _: &str, _: &[u8], _: &str) {}
}

/// How a source was read this time (v0.175).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(tag = "state", rename_all = "snake_case")]
#[ts(rename = "SourceState")]
pub enum SourceState {
    /// Read where it is.
    Fresh,
    /// A site that could not be reached, read from its copy kept `at`.
    Cached { at: String },
    /// Not read, and nothing of it kept: `cause` says why.
    Failed { cause: String },
}

/// A source and how it was read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct SourceRead {
    pub source: Source,
    pub state: SourceState,
}

/// What became of asking a site for a file.
enum Fetched {
    Bytes(Vec<u8>),
    /// The site answered, and not with the file: it is there, the file is not.
    Answered(String),
    /// Nothing answered: no network, no such host, no answer in time.
    Unreachable(String),
}

/// How long a site has to answer before it is taken for unreachable.
const CONNECT: std::time::Duration = std::time::Duration::from_secs(6);
/// How long a file may take to arrive whole.
const WHOLE: std::time::Duration = std::time::Duration::from_secs(20);
/// The largest file taken from a registry: a document or a small picture is
/// far under it, and what a site sends is not trusted to end.
const LARGEST: u64 = 16 * 1024 * 1024;

fn fetch(target: &str) -> Fetched {
    let response = ureq::get(target)
        .config()
        .timeout_connect(Some(CONNECT))
        .timeout_global(Some(WHOLE))
        .build()
        .call();
    let response = match response {
        Ok(response) => response,
        // A server that is down behind its front answers 5xx: as good as
        // unreachable, and its copy is read instead.
        Err(ureq::Error::StatusCode(code)) if code >= 500 => {
            return Fetched::Unreachable(format!("HTTP {code}"));
        }
        Err(ureq::Error::StatusCode(code)) => return Fetched::Answered(format!("HTTP {code}")),
        Err(cause) => return Fetched::Unreachable(cause.to_string()),
    };
    match response
        .into_body()
        .with_config()
        .limit(LARGEST)
        .read_to_vec()
    {
        Ok(bytes) => Fetched::Bytes(bytes),
        Err(cause @ ureq::Error::BodyExceedsLimit(_)) => Fetched::Answered(cause.to_string()),
        Err(cause) => Fetched::Unreachable(cause.to_string()),
    }
}

/// Whether a path an index gives is relative and stays in its folder. An
/// index is written by somebody else, and what it names is read by kilna.
pub fn within(relative: &str) -> bool {
    !relative.is_empty()
        && !relative.contains([':', '\\', '?', '#'])
        && Path::new(relative)
            .components()
            .all(|part| matches!(part, std::path::Component::Normal(_)))
}

/// The registries as one reading sees them (v0.175): the snapshot's folder,
/// where a site's files are kept, and what each source turned out to be. A
/// site found unreachable is not asked again in the same reading - every
/// file after its index comes from its copy.
pub struct Registry<'a> {
    builtin: &'a Path,
    cache: &'a dyn Cache,
    unreachable: RefCell<BTreeSet<String>>,
    states: RefCell<BTreeMap<String, SourceState>>,
}

impl<'a> Registry<'a> {
    pub fn new(builtin: &'a Path, cache: &'a dyn Cache) -> Self {
        Self {
            builtin,
            cache,
            unreachable: RefCell::default(),
            states: RefCell::default(),
        }
    }

    /// A file of a registry, by its path relative to the index.
    pub fn file(&self, source: &Source, relative: &str) -> Result<Vec<u8>> {
        let unreadable = |cause: String| {
            Error::refused("packs.unreadable")
                .param("source", source.id())
                .param("cause", cause)
        };
        if !within(relative) {
            return Err(unreadable(format!("`{relative}` is not a path of its own")));
        }
        let local = |folder: &Path| -> Result<Vec<u8>> {
            let bytes =
                std::fs::read(folder.join(relative)).map_err(|e| unreadable(e.to_string()))?;
            self.note(source, SourceState::Fresh);
            Ok(bytes)
        };
        match source {
            Source::Builtin => local(self.builtin),
            Source::Folder(folder) => local(Path::new(folder)),
            Source::Url(url) => {
                let id = source.id();
                let base = url
                    .strip_suffix("index.json")
                    .unwrap_or(url)
                    .trim_end_matches('/');
                let mut cause = String::new();
                if !self.unreachable.borrow().contains(&id) {
                    match fetch(&format!("{base}/{relative}")) {
                        Fetched::Bytes(bytes) => {
                            self.cache.put(&id, relative, &bytes, &crate::time::now());
                            self.note(source, SourceState::Fresh);
                            return Ok(bytes);
                        }
                        Fetched::Answered(said) => return Err(unreadable(said)),
                        Fetched::Unreachable(said) => {
                            self.unreachable.borrow_mut().insert(id.clone());
                            cause = said;
                        }
                    }
                }
                match self.cache.get(&id, relative) {
                    Some((bytes, at)) => {
                        self.note(source, SourceState::Cached { at });
                        Ok(bytes)
                    }
                    None if cause.is_empty() => Err(unreadable("not kept offline".into())),
                    None => Err(unreadable(cause)),
                }
            }
        }
    }

    /// The first word on a source is the one that stands: its index was
    /// read fresh, or from the copy kept on the day it was last reached.
    fn note(&self, source: &Source, state: SourceState) {
        self.states.borrow_mut().entry(source.id()).or_insert(state);
    }

    /// A site could not be reached in this reading.
    pub fn offline(&self) -> bool {
        !self.unreachable.borrow().is_empty()
    }

    /// How each of `sources` was read, with `failed` the ones that could not
    /// be read at all, by source id and cause.
    pub fn reads(&self, sources: &[Source], failed: &BTreeMap<String, String>) -> Vec<SourceRead> {
        let states = self.states.borrow();
        sources
            .iter()
            .map(|source| {
                let id = source.id();
                let state = match (failed.get(&id), states.get(&id)) {
                    (Some(cause), _) => SourceState::Failed {
                        cause: cause.clone(),
                    },
                    (None, Some(state)) => state.clone(),
                    (None, None) => SourceState::Fresh,
                };
                SourceRead {
                    source: source.clone(),
                    state,
                }
            })
            .collect()
    }
}

/// The index of a registry.
pub fn index(registry: &Registry<'_>, source: &Source) -> Result<PackIndex> {
    let bytes = registry.file(source, "index.json")?;
    let index: PackIndex = serde_json::from_slice(&bytes).map_err(|e| {
        Error::refused("packs.notAnIndex")
            .param("source", source.id())
            .param("cause", e.to_string())
    })?;
    if index.format_version > FORMAT {
        return Err(Error::refused("packs.newerFormat")
            .param("source", source.id())
            .param("format", index.format_version));
    }
    Ok(index)
}

/// A pack's manifest, checked against the digest its index gives.
pub fn manifest(
    registry: &Registry<'_>,
    source: &Source,
    entry: &PackEntry,
) -> Result<PackManifest> {
    let bytes = registry.file(source, &entry.manifest_url)?;
    let found = hex(&sha2::Sha256::digest(&bytes));
    if !entry.digest.eq_ignore_ascii_case(&found) {
        return Err(Error::refused("packs.digestMismatch").param("pack", entry.id.clone()));
    }
    serde_json::from_slice(&bytes).map_err(|e| {
        Error::refused("packs.notAManifest")
            .param("pack", entry.id.clone())
            .param("cause", e.to_string())
    })
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// One pack of a source, read: its entry in the index and its manifest.
pub fn read_pack(
    registry: &Registry<'_>,
    source: &Source,
    pack: &str,
) -> Result<(PackEntry, PackManifest)> {
    let entry = index(registry, source)?
        .packs
        .into_iter()
        .find(|entry| entry.id == pack)
        .ok_or_else(|| Error::not_found("pack", pack))?;
    let manifest = manifest(registry, source, &entry)?;
    Ok((entry, manifest))
}

/// The previews of the bricks an install may add, read before the space is
/// written - a site is not asked while the space waits on it.
pub fn previews(
    registry: &Registry<'_>,
    source: &Source,
    manifest: &PackManifest,
    only: Option<&[String]>,
) -> BTreeMap<String, Vec<u8>> {
    manifest
        .bricks
        .iter()
        .filter(|brick| only.is_none_or(|keys| keys.contains(&brick.key)))
        .filter_map(|brick| brick.preview_webp.as_deref())
        .filter_map(|relative| {
            registry
                .file(source, relative)
                .ok()
                .map(|bytes| (relative.to_owned(), bytes))
        })
        .collect()
}

/// The id a pack's brick has in a space: the same profile, pack and brick are
/// the same brick, so an install never doubles and a deletion is found again.
pub fn brick_id(profile_key: &str, pack: &str, brick: &str) -> String {
    const NAMESPACE: uuid::Uuid = uuid::uuid!("2c6e4f1a-8b3d-4e7a-9c15-7d0b3e5a6f21");
    uuid::Uuid::new_v5(
        &NAMESPACE,
        format!("style-pack:{profile_key}:{pack}:{brick}").as_bytes(),
    )
    .to_string()
}

/// What a pack's brick says it came from.
fn source_of(pack: &str) -> String {
    format!("pack:{pack}")
}

/// Where a pack's brick stands in a space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
pub enum BrickStanding {
    /// Not in the space.
    Absent,
    /// In the space, reading as the pack has it.
    Installed,
    /// In the space untouched, and the pack has newer words.
    Update,
    /// In the space with its owner's words.
    Changed,
    /// Installed and deleted since: stays out unless installed again by hand.
    Deleted,
    /// Of a type this space's profile does not have.
    Unfit,
}

/// Where a whole pack stands in a space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
pub enum PackStanding {
    Absent,
    Installed,
    Update,
    Unfit,
}

fn deleted(conn: &Connection, id: &str) -> Result<bool> {
    Ok(conn
        .query_row(
            "SELECT 1 FROM tombstone WHERE entity = 'style_brick' AND entity_id = ?1 AND restored_at IS NULL",
            params![id],
            |_| Ok(true),
        )
        .optional()?
        .unwrap_or(false))
}

/// The trash entry a deleted brick waits in, the newest if there are more.
fn deletion_of(conn: &Connection, id: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT id FROM deletion WHERE entity = ?1 AND entity_id = ?2
             ORDER BY deleted_at DESC, rowid DESC LIMIT 1",
            params![crate::trash::Entity::Style.as_str(), id],
            |row| row.get(0),
        )
        .optional()?)
}

/// Where one brick stands in the open space.
pub fn standing(conn: &Connection, pack: &str, brick: &PackBrick) -> Result<BrickStanding> {
    let profile =
        crate::profile::active(conn)?.ok_or_else(|| Error::refused("profile.noneActive"))?;
    standing_in(conn, &profile, pack, brick)
}

fn standing_in(
    conn: &Connection,
    profile: &crate::profile::Profile,
    pack: &str,
    brick: &PackBrick,
) -> Result<BrickStanding> {
    // A brick fits a type it names, and holds a frame exactly when the
    // type is made of frames: a frame elsewhere, or a frame type's brick
    // with none, would be refused or never offered (v0.214).
    let Some(kind) = profile.config.style_type(&brick.type_key) else {
        return Ok(BrickStanding::Unfit);
    };
    if brick.framing.is_some() != (kind.form == crate::profile::config::StyleForm::Framing) {
        return Ok(BrickStanding::Unfit);
    }
    let id = brick_id(&profile.key, pack, &brick.key);
    // A key names one brick of a profile. Under another's - the starter set
    // took the style over (v0.241), or another pack has one of that key - the
    // brick is not this pack's to renew or to add a second time.
    if let Some(holder) = style_brick::under_key(conn, &profile.id, &brick.key)?
        && holder.source.as_deref() != Some(source_of(pack).as_str())
    {
        return Ok(BrickStanding::Installed);
    }
    let Some(stored) = style_brick::get(conn, &id)? else {
        return Ok(if deleted(conn, &id)? {
            BrickStanding::Deleted
        } else {
            BrickStanding::Absent
        });
    };
    let shipped = brick.digest();
    let given = stored
        .set_digest
        .clone()
        .map(|digest| crate::origin::Given { digest, kept: None });
    Ok(
        match crate::origin::decide(Some(&stored.content().digest()), given.as_ref(), &shipped) {
            crate::origin::Verdict::Current | crate::origin::Verdict::Adopted => {
                BrickStanding::Installed
            }
            crate::origin::Verdict::Renewed => BrickStanding::Update,
            _ => BrickStanding::Changed,
        },
    )
}

/// Where a pack stands, by its bricks: absent when none is in, an update when
/// one untouched has newer words, installed otherwise.
pub fn pack_standing(standings: &[BrickStanding]) -> PackStanding {
    if !standings.is_empty() && standings.iter().all(|s| *s == BrickStanding::Unfit) {
        return PackStanding::Unfit;
    }
    if standings.contains(&BrickStanding::Update) {
        return PackStanding::Update;
    }
    let present = standings
        .iter()
        .any(|s| matches!(s, BrickStanding::Installed | BrickStanding::Changed));
    if present {
        PackStanding::Installed
    } else {
        PackStanding::Absent
    }
}

/// Whether the space has the pack's sets and every one of them is switched
/// off (v0.175): its bricks are in, and no picker offers them. A pack never
/// installed registered no set, and is not off - only absent.
pub fn switched_off(config: &ProfileConfig, manifest: &PackManifest) -> bool {
    let mut found = false;
    for brick in &manifest.bricks {
        let Some(family) = config
            .style_type(&brick.type_key)
            .and_then(|style| style.families.iter().find(|f| f.key == brick.family))
        else {
            continue;
        };
        if !family.off {
            return false;
        }
        found = true;
    }
    found
}

/// What an install did.
#[derive(Debug, Clone, Default, Serialize, ts_rs::TS)]
pub struct Installed {
    pub added: u32,
    pub renewed: u32,
    /// Left as they are: the owner's words, a deleted one, one already as the
    /// pack has it.
    pub kept: u32,
    /// Of a type this space does not have.
    pub unfit: u32,
    /// Previews kept as the first picture of a brick just added (v0.132).
    #[serde(default)]
    #[ts(optional, as = "Option<u32>")]
    pub previews: u32,
    /// Deleted bricks installed again by hand, brought back out of the
    /// trash with their pictures (v0.175).
    #[serde(default)]
    #[ts(optional, as = "Option<u32>")]
    pub restored: u32,
}

/// Install bricks of a pack into the open space: all of them, or only the
/// keys named. A pack installed whole leaves out what its owner deleted; a
/// brick named by hand comes back even so - the person asked for it - out of
/// the trash while it is there, so the trash never holds a second brick of
/// the same id.
pub fn install(
    conn: &Connection,
    manifest: &PackManifest,
    entry: &PackEntry,
    only: Option<&[String]>,
    preview_of: &dyn Fn(&str) -> Option<Vec<u8>>,
) -> Result<Installed> {
    let profile =
        crate::profile::active(conn)?.ok_or_else(|| Error::refused("profile.noneActive"))?;
    let chosen: Vec<&PackBrick> = manifest
        .bricks
        .iter()
        .filter(|brick| only.is_none_or(|keys| keys.contains(&brick.key)))
        .collect();
    if chosen.is_empty() {
        return Err(Error::refused("packs.nothingChosen").param("pack", entry.id.clone()));
    }
    let mut done = Installed::default();

    // The families the bricks are filed under, registered on their types
    // first: the dictionary files a brick only under a family its type has.
    register_families(conn, &profile, &chosen, &entry.title)?;
    let source = source_of(&entry.id);

    for brick in chosen {
        let id = brick_id(&profile.key, &entry.id, &brick.key);
        match standing(conn, &entry.id, brick)? {
            BrickStanding::Unfit => done.unfit += 1,
            found @ (BrickStanding::Installed | BrickStanding::Changed) => {
                // The words are the owner's; what the style is found by comes
                // with the pack where they said nothing of it (v1.0).
                if found == BrickStanding::Changed
                    && !brick.facets.is_empty()
                    && style_brick::get(conn, &id)?.is_some_and(|own| own.facets.is_empty())
                {
                    crate::actions::style::update(
                        conn,
                        &id,
                        StyleBrickPatch {
                            facets: Some(brick.facets.clone()),
                            ..StyleBrickPatch::default()
                        },
                    )?;
                }
                done.kept += 1;
            }
            BrickStanding::Deleted if only.is_none() => done.kept += 1,
            found @ (BrickStanding::Absent | BrickStanding::Deleted) => {
                // Asked for by hand while it waits in the trash: that very
                // brick comes back, with its pictures - a new one under its
                // id would leave the trash an entry nothing can restore.
                let waiting = if found == BrickStanding::Deleted {
                    deletion_of(conn, &id)?
                } else {
                    None
                };
                if let Some(deletion) = waiting {
                    crate::actions::trash::restore(conn, &deletion)?;
                    done.restored += 1;
                    // Back with the words it had: the owner's stay theirs,
                    // and untouched ones take what the pack says now.
                    if standing(conn, &entry.id, brick)? == BrickStanding::Update {
                        crate::actions::style::update(
                            conn,
                            &id,
                            brick.shipped(entry, None).restoring(),
                        )?;
                        done.renewed += 1;
                    }
                    continue;
                }
                crate::actions::style::create_given(conn, &id, brick.arriving(source.clone()))?;
                done.added += 1;
                // The pack's preview is the brick's first picture (FR-05
                // 5.2): kept in the space's own folder like any reference,
                // so it works offline and goes to the trash with the brick.
                // A preview that cannot be read leaves the brick without one.
                if let Some(relative) = &brick.preview_webp
                    && let Ok(media) = crate::state::media_dir_of(conn)
                    && let Some(bytes) = preview_of(relative)
                {
                    let name = format!("{}.webp", brick.key);
                    crate::actions::style::paste_reference(conn, &media, &id, &bytes, &name)?;
                    done.previews += 1;
                }
            }
            BrickStanding::Update => {
                crate::actions::style::update(conn, &id, brick.shipped(entry, None).restoring())?;
                done.renewed += 1;
            }
        }
    }
    Ok(done)
}

/// Give each type the families its bricks are filed under, named after the
/// pack: one change to the profile, logged as any other.
fn register_families(
    conn: &Connection,
    profile: &crate::profile::Profile,
    bricks: &[&PackBrick],
    title: &Label,
) -> Result<()> {
    let mut config = profile.config.clone();
    let mut changed = false;
    for brick in bricks {
        let Some(style) = config
            .style_types
            .iter_mut()
            .find(|t| t.key == brick.type_key)
        else {
            continue;
        };
        if style.families.iter().any(|f| f.key == brick.family) {
            continue;
        }
        style
            .families
            .push(crate::profile::config::StyleFamily::new(
                brick.family.clone(),
                title.clone(),
            ));
        changed = true;
    }
    if changed {
        crate::actions::profile::update_config(conn, &profile.id, &config)?;
    }
    Ok(())
}

/// The registries the application reads, in order: the snapshot first, then
/// the person's folders and sites.
pub fn sources(app: &Connection) -> Result<Vec<Source>> {
    let mut statement =
        app.prepare("SELECT kind, location FROM style_source ORDER BY created_at, rowid")?;
    let mut sources = vec![Source::Builtin];
    for row in statement.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })? {
        let (kind, location) = row?;
        sources.push(match kind.as_str() {
            "folder" => Source::Folder(location),
            _ => Source::Url(location),
        });
    }
    Ok(sources)
}

/// Add a folder or a site to read packs from.
pub fn add_source(app: &Connection, source: &Source) -> Result<()> {
    let (kind, location) = match source {
        Source::Builtin => return Ok(()),
        Source::Folder(path) => ("folder", path.trim()),
        Source::Url(url) => ("url", url.trim()),
    };
    if location.is_empty() {
        return Err(Error::refused("packs.emptySource"));
    }
    app.execute(
        "INSERT OR IGNORE INTO style_source (kind, location, created_at) VALUES (?1, ?2, ?3)",
        params![kind, location, crate::time::now()],
    )?;
    Ok(())
}

/// Stop reading a folder or a site, and forget what was kept of it.
pub fn remove_source(app: &Connection, source: &Source) -> Result<()> {
    if let Source::Folder(location) | Source::Url(location) = source {
        app.execute(
            "DELETE FROM style_source WHERE location = ?1",
            params![location],
        )?;
        app.execute(
            "DELETE FROM registry_cache WHERE source = ?1",
            params![source.id()],
        )?;
    }
    Ok(())
}

/// A pack as the catalogue shows it: where it comes from and where it stands.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct ListedPack {
    pub source: Source,
    pub entry: PackEntry,
    pub standing: PackStanding,
    /// Its sets are in the space and switched off (v0.175).
    pub off: bool,
}

/// One brick of a pack opened, and the space's own when it has one.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct OpenedBrick {
    pub brick: PackBrick,
    pub standing: BrickStanding,
    /// The brick as the space has it (v0.175): read beside the pack's words
    /// when its owner changed them.
    pub mine: Option<StyleBrick>,
    /// The frame a brick of a frame type holds, drawn as the constructor
    /// draws a layout (v0.214): a square picture with a title and a person.
    pub scheme: Option<crate::cover::Scheme>,
}

/// A pack opened: its bricks and where each stands.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct OpenedPack {
    pub source: Source,
    pub entry: PackEntry,
    pub bricks: Vec<OpenedBrick>,
    /// Its sets are in the space and switched off (v0.175).
    pub off: bool,
}

/// Every pack the sources offer, read before the space is: a source that
/// cannot be read is said (by its id), and the rest are still read.
pub struct Read {
    pub packs: Vec<(Source, PackEntry, Option<PackManifest>)>,
    pub failed: BTreeMap<String, String>,
}

pub fn read_all(registry: &Registry<'_>, sources: &[Source]) -> Read {
    let mut packs = Vec::new();
    let mut failed = BTreeMap::new();
    for source in sources {
        let index = match index(registry, source) {
            Ok(index) => index,
            Err(err) => {
                failed.insert(source.id(), err.to_string());
                continue;
            }
        };
        for entry in index.packs {
            let manifest = manifest(registry, source, &entry).ok();
            packs.push((source.clone(), entry, manifest));
        }
    }
    Read { packs, failed }
}

/// The packs read that are newer than the space's own of them, the ones
/// switched off left out: nobody waits for those.
pub fn newer(conn: &Connection, read: &Read) -> Result<Vec<PackEntry>> {
    let profile =
        crate::profile::active(conn)?.ok_or_else(|| Error::refused("profile.noneActive"))?;
    let mut found = Vec::new();
    for (_, entry, manifest) in &read.packs {
        let Some(manifest) = manifest else { continue };
        if switched_off(&profile.config, manifest) {
            continue;
        }
        for brick in &manifest.bricks {
            if standing_in(conn, &profile, &entry.id, brick)? == BrickStanding::Update {
                found.push(entry.clone());
                break;
            }
        }
    }
    Ok(found)
}

/// The packs read, each with where it stands in the open space.
pub fn catalogue(conn: &Connection, read: Read) -> Result<Vec<ListedPack>> {
    let profile =
        crate::profile::active(conn)?.ok_or_else(|| Error::refused("profile.noneActive"))?;
    let mut listed = Vec::with_capacity(read.packs.len());
    for (source, entry, manifest) in read.packs {
        let (standing, off) = match &manifest {
            Some(manifest) => {
                let standings = manifest
                    .bricks
                    .iter()
                    .map(|brick| standing_in(conn, &profile, &entry.id, brick))
                    .collect::<Result<Vec<_>>>()?;
                (
                    pack_standing(&standings),
                    switched_off(&profile.config, manifest),
                )
            }
            None => (PackStanding::Absent, false),
        };
        listed.push(ListedPack {
            source,
            entry,
            standing,
            off,
        });
    }
    Ok(listed)
}

/// A pack read, opened in the space: each brick with where it stands and the
/// space's own brick of it.
pub fn opened(
    conn: &Connection,
    source: Source,
    entry: PackEntry,
    manifest: PackManifest,
) -> Result<OpenedPack> {
    let profile =
        crate::profile::active(conn)?.ok_or_else(|| Error::refused("profile.noneActive"))?;
    let off = switched_off(&profile.config, &manifest);
    let bricks = manifest
        .bricks
        .into_iter()
        .map(|brick| {
            let standing = standing_in(conn, &profile, &entry.id, &brick)?;
            let mine = style_brick::get(conn, &brick_id(&profile.key, &entry.id, &brick.key))?;
            let scheme = brick.framing.map(|framing| {
                framing.scheme(crate::cover::framing::Drawing {
                    shape: crate::cover::Shape::SQUARE,
                    lettering: true,
                    colours: &crate::cover::framing::Colours::on(None, None),
                    subject: crate::cover::Subject::Person,
                    disc: false,
                    mark: None,
                    beside: &[],
                    room: crate::cover::framing::Rect::FULL,
                })
            });
            Ok(OpenedBrick {
                brick,
                standing,
                mine,
                scheme,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(OpenedPack {
        source,
        entry,
        bricks,
        off,
    })
}

/// One pack from a source, read and opened.
pub fn open(
    conn: &Connection,
    registry: &Registry<'_>,
    source: &Source,
    pack: &str,
) -> Result<OpenedPack> {
    let (entry, manifest) = read_pack(registry, source, pack)?;
    opened(conn, source.clone(), entry, manifest)
}

/// Install from a source by the pack's id.
pub fn install_from(
    conn: &Connection,
    registry: &Registry<'_>,
    source: &Source,
    pack: &str,
    only: Option<&[String]>,
) -> Result<Installed> {
    let (entry, manifest) = read_pack(registry, source, pack)?;
    let previews = previews(registry, source, &manifest, only);
    install(conn, &manifest, &entry, only, &|relative| {
        previews.get(relative).cloned()
    })
}

/// What the pack that gave `brick` ships for it now (v0.175): the first
/// source whose index lists the pack, its manifest, the brick by its key.
/// Nothing when no source the application reads has the pack, or the pack
/// no longer has the brick.
pub fn shipped(
    registry: &Registry<'_>,
    sources: &[Source],
    brick: &StyleBrick,
) -> Result<Option<Shipped>> {
    let (Some(pack), Some(key)) = (
        brick
            .source
            .as_deref()
            .and_then(|source| source.strip_prefix("pack:")),
        brick.set_key.as_deref(),
    ) else {
        return Ok(None);
    };
    for source in sources {
        let Ok(index) = index(registry, source) else {
            continue;
        };
        let Some(entry) = index.packs.into_iter().find(|entry| entry.id == pack) else {
            continue;
        };
        let manifest = manifest(registry, source, &entry)?;
        return Ok(manifest
            .bricks
            .iter()
            .find(|one| one.key == key)
            .map(|one| one.shipped(&entry, brick.set_digest.as_deref())));
    }
    Ok(None)
}

/// The snapshot's folder in the source tree, for tests and the development run.
pub fn snapshot_in_tree() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("resources")
        .join(BUILTIN_DIR)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{db, profile};

    static SNAPSHOT: std::sync::LazyLock<PathBuf> = std::sync::LazyLock::new(snapshot_in_tree);

    fn studio() -> Connection {
        let conn = db::open_in_memory().unwrap();
        profile::seed(&conn, profile::DEFAULT_KIND).unwrap();
        conn
    }

    /// The snapshot, with nothing kept of any site.
    fn registry() -> Registry<'static> {
        Registry::new(&SNAPSHOT, &NoCache)
    }

    fn entry(id: &str) -> PackEntry {
        index(&registry(), &Source::Builtin)
            .unwrap()
            .packs
            .into_iter()
            .find(|e| e.id == id)
            .unwrap()
    }

    fn manifest_of(id: &str) -> PackManifest {
        manifest(&registry(), &Source::Builtin, &entry(id)).unwrap()
    }

    fn install_builtin(conn: &Connection, pack: &str, only: Option<&[String]>) -> Installed {
        install_from(conn, &registry(), &Source::Builtin, pack, only).unwrap()
    }

    /// A folder registry holding `manifest` as its one pack, listed as
    /// `listed` says with the manifest's digest.
    fn folder_registry(folder: &Path, listed: &PackEntry, manifest: &PackManifest) {
        let text = serde_json::to_vec_pretty(manifest).unwrap();
        std::fs::create_dir_all(folder.join("packs")).unwrap();
        std::fs::write(folder.join(&listed.manifest_url), &text).unwrap();
        let mut listed = listed.clone();
        listed.digest = hex(&sha2::Sha256::digest(&text));
        let index = PackIndex {
            format_version: FORMAT,
            packs: vec![listed],
        };
        std::fs::write(
            folder.join("index.json"),
            serde_json::to_vec(&index).unwrap(),
        )
        .unwrap();
    }

    /// A key names one brick of a profile (v0.241): a pack that ships one the
    /// set already gave adds no second brick and takes nothing over.
    #[test]
    fn a_pack_leaves_a_style_the_set_holds_to_the_set() {
        let conn = studio();
        crate::style_set::seed(&conn).unwrap();
        let profile = profile::active(&conn).unwrap().unwrap();
        let mut listed = entry("film-photo");
        let mut theirs = manifest_of("film-photo");
        let set: String = conn
            .query_row(
                "SELECT set_key FROM style_brick
                 WHERE profile_id = ?1 AND type_key = ?2 AND set_key IS NOT NULL LIMIT 1",
                params![profile.id, theirs.bricks[0].type_key],
                |row| row.get(0),
            )
            .unwrap();
        theirs.bricks.truncate(2);
        theirs.bricks[0].key = set.clone();
        listed.brick_count = 2;
        let before = style_brick::under_key(&conn, &profile.id, &set)
            .unwrap()
            .unwrap();

        let done = install(&conn, &theirs, &listed, None, &|_| None).unwrap();
        assert_eq!((done.added, done.kept), (1, 1), "{done:?}");
        let after = style_brick::under_key(&conn, &profile.id, &set)
            .unwrap()
            .unwrap();
        assert_eq!(after.id, before.id);
        assert_eq!(after.description, before.description);
        assert_eq!(after.source, None);
    }

    #[test]
    fn the_shipped_snapshot_reads_whole_and_every_manifest_is_its_own() {
        let index = index(&registry(), &Source::Builtin).unwrap();
        assert!(index.packs.len() >= 4);
        let halves: Vec<&str> = index.packs.iter().map(|p| p.half.as_str()).collect();
        for half in ["picture", "motion", "sound"] {
            assert!(halves.contains(&half), "{half}");
        }
        for entry in &index.packs {
            let manifest = manifest(&registry(), &Source::Builtin, entry).unwrap();
            assert_eq!(
                manifest.bricks.len() as u32,
                entry.brick_count,
                "{}",
                entry.id
            );
            for brick in &manifest.bricks {
                assert!(
                    matches!(brick.label, Label::PerLocale(_)),
                    "{}: {}",
                    entry.id,
                    brick.key
                );
                assert_eq!(
                    brick.family, entry.id,
                    "a pack files its bricks under its own family"
                );
            }
        }
    }

    /// A pack stands in the half its styles fill, and a category in one half
    /// (v0.266). Eight packs of movements were listed under the picture, so
    /// "Motion" showed three of eleven; and `genres` named the genres of
    /// music and the schools of a picture alike, so one word in the window
    /// meant two lists.
    #[test]
    fn a_pack_stands_in_the_half_of_its_styles_and_a_category_in_one_half() {
        use crate::profile::config::StyleForm;
        use std::collections::{BTreeMap, BTreeSet};

        let shipped = profile::builtin().unwrap();
        let music = shipped
            .iter()
            .find(|profile| profile.key == "music")
            .expect("the music profile is shipped");
        let index = index(&registry(), &Source::Builtin).unwrap();
        let mut halves: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for entry in &index.packs {
            halves
                .entry(entry.category.as_str())
                .or_default()
                .insert(entry.half.as_str());
            for brick in manifest(&registry(), &Source::Builtin, entry)
                .unwrap()
                .bricks
            {
                let kind = music
                    .config
                    .style_type(&brick.type_key)
                    .unwrap_or_else(|| panic!("{}: no type `{}`", entry.id, brick.type_key));
                let half = match kind.form {
                    StyleForm::Motion => "motion",
                    StyleForm::Phrase => "sound",
                    _ => "picture",
                };
                assert_eq!(
                    entry.half, half,
                    "{}: `{}` is a `{}`",
                    entry.id, brick.key, brick.type_key
                );
            }
        }
        for (category, halves) in halves {
            assert_eq!(halves.len(), 1, "`{category}` is listed under {halves:?}");
        }
    }

    /// Whether `name` stands in `text` as words of its own: "moderate" does
    /// not name Moderat (v0.208).
    fn names_a_word(text: &str, name: &str) -> bool {
        text.match_indices(name).any(|(at, _)| {
            let before = text[..at].chars().next_back();
            let after = text[at + name.len()..].chars().next();
            !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
        })
    }

    #[test]
    fn a_name_is_found_as_a_word_and_not_inside_one() {
        assert!(names_a_word("in the style of moderat, cold", "moderat"));
        assert!(!names_a_word("a moderate wide-angle lens", "moderat"));
        assert!(!names_a_word("unmoderat", "moderat"));
    }

    /// A pack "in the spirit of" an artist names the artist in its title
    /// only (FR-06, the catalogue 2.2): the words a generator reads are
    /// production tags, never a person's name.
    #[test]
    fn no_description_in_the_snapshot_names_an_artist() {
        let index = index(&registry(), &Source::Builtin).unwrap();
        let mut names: Vec<String> = Vec::new();
        for entry in &index.packs {
            if entry.category != "artist-spirit" {
                continue;
            }
            let Label::PerLocale(words) = &entry.title else {
                panic!("{} has a title in one language", entry.id);
            };
            for title in words.values() {
                let named = title
                    .trim_start_matches("In the spirit of ")
                    .trim_start_matches("В духе ");
                for name in named.split('/') {
                    let name = name.trim().trim_start_matches("The ").to_lowercase();
                    if name.len() > 2 {
                        names.push(name);
                    }
                }
            }
        }
        assert!(names.len() >= 16, "{names:?}");
        for entry in &index.packs {
            for brick in manifest(&registry(), &Source::Builtin, entry)
                .unwrap()
                .bricks
            {
                let said = brick.description.to_lowercase();
                for name in &names {
                    assert!(
                        !names_a_word(&said, name),
                        "{}: {} names {name}: {}",
                        entry.id,
                        brick.key,
                        brick.description
                    );
                }
            }
        }
    }

    /// Every pack of the snapshot installs whole into Studio - no type it
    /// lacks, no name the starter set or another pack already has - and
    /// speaks only the resolver's tags.
    #[test]
    fn every_pack_of_the_snapshot_installs_into_studio() {
        let conn = studio();
        for entry in index(&registry(), &Source::Builtin).unwrap().packs {
            let done = install_from(&conn, &registry(), &Source::Builtin, &entry.id, None)
                .unwrap_or_else(|e| panic!("{}: {e:?}", entry.id));
            assert_eq!(
                (done.added, done.unfit),
                (entry.brick_count, 0),
                "{}",
                entry.id
            );
            // Read raw as well: a facet the vocabulary does not have is left
            // out on reading, and would be missed here otherwise (v1.0).
            let raw: serde_json::Value = serde_json::from_slice(
                &std::fs::read(snapshot_in_tree().join(&entry.manifest_url)).unwrap(),
            )
            .unwrap();
            for (at, brick) in manifest_of(&entry.id).bricks.into_iter().enumerate() {
                let written: Vec<String> =
                    serde_json::from_value(raw["bricks"][at]["facets"].clone()).unwrap_or_default();
                assert_eq!(
                    crate::style_facet::lacking(&brick.type_key, &written),
                    None,
                    "{}: {}",
                    entry.id,
                    brick.key
                );
                for tag in brick
                    .needs
                    .iter()
                    .chain(&brick.provides)
                    .chain(&brick.conflicts)
                {
                    let space = tag.split(':').next().unwrap_or_default();
                    assert!(
                        crate::cover::contract::NAMESPACES.contains(&space)
                            && crate::cover::contract::check_tag(tag).is_ok(),
                        "{}: {} speaks {tag}",
                        entry.id,
                        brick.key
                    );
                }
            }
        }
    }

    #[test]
    fn a_pack_installs_whole_under_its_family_once() {
        let conn = studio();
        let film = entry("film-photo");
        let done = install_builtin(&conn, "film-photo", None);
        assert_eq!(done.added, film.brick_count);
        let config = profile::active(&conn).unwrap().unwrap().config;
        assert!(
            config
                .style_type("image-style")
                .unwrap()
                .families
                .iter()
                .any(|f| f.key == "film-photo"),
            "the family is registered"
        );
        let opened = open(&conn, &registry(), &Source::Builtin, "film-photo").unwrap();
        assert!(
            opened
                .bricks
                .iter()
                .all(|one| one.standing == BrickStanding::Installed && one.mine.is_some())
        );
        let again = install_builtin(&conn, "film-photo", None);
        assert_eq!(
            (again.added, again.kept),
            (0, film.brick_count),
            "never doubled"
        );
        let logged: i64 = conn
            .query_row(
                "SELECT count(*) FROM operation WHERE kind = 'style.create'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(
            logged,
            i64::from(film.brick_count),
            "each brick is in the history"
        );
    }

    fn entry_keys() -> Vec<String> {
        manifest_of("film-photo")
            .bricks
            .into_iter()
            .map(|b| b.key)
            .collect()
    }

    #[test]
    fn a_newer_pack_renews_what_nobody_touched_and_keeps_the_owner_s_words() {
        let conn = studio();
        let folder = tempfile::tempdir().unwrap();
        let film = entry("film-photo");
        let copy = |description: &str| {
            let mut manifest = manifest_of("film-photo");
            manifest.bricks[0].description = description.into();
            manifest.bricks[1].description = format!("{description} too");
            folder_registry(folder.path(), &film, &manifest);
        };
        let source = Source::Folder(folder.path().display().to_string());
        copy("first words");
        install_from(&conn, &registry(), &source, "film-photo", None).unwrap();

        // The owner rewords the second brick; the pack then rewords both.
        let key = profile::active(&conn).unwrap().unwrap().key;
        let second = brick_id(&key, "film-photo", &entry_keys()[1]);
        crate::actions::style::update(
            &conn,
            &second,
            StyleBrickPatch {
                description: Some(Some("my own words".into())),
                ..StyleBrickPatch::default()
            },
        )
        .unwrap();
        // The reworded one came before there were facets.
        conn.execute(
            "UPDATE style_brick SET facets = NULL WHERE id = ?1",
            params![second],
        )
        .unwrap();
        copy("newer words");
        let done = install_from(&conn, &registry(), &source, "film-photo", None).unwrap();
        assert_eq!(done.renewed, 1, "{done:?}");
        let reworded = style_brick::get(&conn, &second).unwrap().unwrap();
        assert_eq!(reworded.description.as_deref(), Some("my own words"));
        assert_eq!(
            reworded.facets,
            manifest_of("film-photo").bricks[1].facets,
            "found as the pack's are, in its owner's words"
        );
        let first = brick_id(&key, "film-photo", &entry_keys()[0]);
        assert_eq!(
            style_brick::get(&conn, &first)
                .unwrap()
                .unwrap()
                .description
                .as_deref(),
            Some("newer words")
        );
        let mine = style_brick::get(&conn, &second).unwrap().unwrap();
        assert_eq!(mine.description.as_deref(), Some("my own words"));

        // The pack's newer words, read beside the owner's, and put back.
        let sources = [source.clone()];
        let shipped = shipped(&registry(), &sources, &mine).unwrap().unwrap();
        assert_eq!(shipped.description, "newer words too");
        assert!(shipped.newer, "newer than the words the brick was given");
        assert!(
            matches!(&shipped.from, ShippedFrom::Pack { id, .. } if id == "film-photo"),
            "{:?}",
            shipped.from
        );
        let back = crate::actions::style::restore(&conn, &second, &shipped).unwrap();
        assert_eq!(back.description.as_deref(), Some("newer words too"));
        assert_eq!(
            back.origin,
            style_brick::Origin::Set,
            "as the pack has it: untouched again"
        );
        let opened = open(&conn, &registry(), &source, "film-photo").unwrap();
        assert_eq!(opened.bricks[1].standing, BrickStanding::Installed);
        assert!(
            crate::style_set::restoring(&conn, &back).is_err(),
            "a pack's brick is never put back to the starter set's entry"
        );
    }

    #[test]
    fn a_pack_s_preview_is_the_first_picture_of_the_brick_it_adds() {
        let (conn, _, _dir) = crate::fixtures::workspace_on_disk();
        let folder = tempfile::tempdir().unwrap();
        let film = entry("film-photo");
        let mut manifest = manifest_of("film-photo");
        manifest.bricks[0].preview_webp = Some("previews/first.webp".into());
        manifest.bricks[1].preview_webp = Some("previews/missing.webp".into());
        folder_registry(folder.path(), &film, &manifest);
        std::fs::create_dir_all(folder.path().join("previews")).unwrap();
        std::fs::write(
            folder.path().join("previews/first.webp"),
            b"RIFF0000WEBPVP8 ",
        )
        .unwrap();

        let source = Source::Folder(folder.path().display().to_string());
        let done = install_from(&conn, &registry(), &source, "film-photo", None).unwrap();
        assert_eq!((done.added, done.previews), (5, 1), "{done:?}");
        let key = profile::active(&conn).unwrap().unwrap().key;
        let first = brick_id(&key, "film-photo", &manifest.bricks[0].key);
        let pictures = crate::asset::for_style_brick(&conn, &first).unwrap();
        assert_eq!(pictures.len(), 1);
        assert!(
            std::path::Path::new(&pictures[0].path).is_file(),
            "the bytes are in the space"
        );
        let brick = style_brick::get(&conn, &first).unwrap().unwrap();
        assert_eq!(brick.reference_count, 1);
        assert_eq!(
            brick.origin,
            style_brick::Origin::Set,
            "a picture is not a change of words"
        );
    }

    #[test]
    fn a_deleted_brick_stays_out_of_the_pack_and_comes_back_out_of_the_trash() {
        let conn = studio();
        install_builtin(&conn, "film-photo", None);
        let key = profile::active(&conn).unwrap().unwrap().key;
        let first = entry_keys()[0].clone();
        let id = brick_id(&key, "film-photo", &first);
        crate::actions::trash::discard(&conn, crate::trash::Entity::Style, &id).unwrap();

        let whole = install_builtin(&conn, "film-photo", None);
        assert_eq!((whole.added, whole.restored), (0, 0), "{whole:?}");
        assert!(style_brick::get(&conn, &id).unwrap().is_none());

        let one = install_builtin(&conn, "film-photo", Some(&[first]));
        assert_eq!((one.added, one.restored), (0, 1), "{one:?}");
        assert!(style_brick::get(&conn, &id).unwrap().is_some());
        let profile_id = profile::active(&conn).unwrap().unwrap().id;
        assert!(
            crate::trash::list(&conn, &profile_id)
                .unwrap()
                .iter()
                .all(|deletion| deletion.entity_id != id),
            "the trash holds no second brick of the same id"
        );
        let logged: i64 = conn
            .query_row(
                "SELECT count(*) FROM operation WHERE kind = 'trash.restore'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(logged, 1, "the history says it came back");
    }

    /// A frame fits only a type made of frames, and such a type takes only
    /// a brick that holds one (v0.214): either would be refused on install
    /// or never offered beside the layouts.
    #[test]
    fn a_frame_fits_only_a_type_made_of_frames() {
        let conn = studio();
        let profile = profile::active(&conn).unwrap().unwrap();
        let frame = manifest_of("grid-geometry").bricks[0].clone();
        let stands =
            |brick: &PackBrick| standing_in(&conn, &profile, "grid-geometry", brick).unwrap();
        assert_eq!(stands(&frame), BrickStanding::Absent);
        let elsewhere = PackBrick {
            type_key: "lighting".into(),
            ..frame.clone()
        };
        assert_eq!(stands(&elsewhere), BrickStanding::Unfit);
        let empty = PackBrick {
            framing: None,
            ..frame
        };
        assert_eq!(stands(&empty), BrickStanding::Unfit);
    }

    /// No frame a pack ships is one of the eight layouts, or a frame
    /// another brick ships: a tile beside the layouts that draws one of
    /// them is a tile too many.
    #[test]
    fn no_frame_a_pack_ships_repeats_a_layout_or_another() {
        let mut seen: Vec<crate::cover::Framing> = crate::cover::framing::Layout::ALL
            .iter()
            .map(|layout| layout.defaults())
            .collect();
        for entry in index(&registry(), &Source::Builtin).unwrap().packs {
            for brick in manifest_of(&entry.id).bricks {
                if let Some(framing) = brick.framing {
                    assert!(
                        !seen.contains(&framing),
                        "{}: {} repeats a frame",
                        entry.id,
                        brick.key
                    );
                    seen.push(framing);
                }
            }
        }
        assert!(seen.len() >= 8 + 16, "the snapshot ships its frames");
    }

    /// A frame a pack ships installs as a frame the owner saved, is drawn
    /// in the catalogue, and a newer frame renews one nobody touched.
    #[test]
    fn a_frame_a_pack_ships_installs_is_drawn_and_renews() {
        let conn = studio();
        let folder = tempfile::tempdir().unwrap();
        let listed = entry("dramatic-symmetry");
        let source = Source::Folder(folder.path().display().to_string());
        let mut manifest = manifest_of("dramatic-symmetry");
        folder_registry(folder.path(), &listed, &manifest);
        let done = install_from(&conn, &registry(), &source, "dramatic-symmetry", None).unwrap();
        assert_eq!((done.added, done.unfit), (4, 0));

        let profile = profile::active(&conn).unwrap().unwrap();
        let opened = open(&conn, &registry(), &source, "dramatic-symmetry").unwrap();
        for one in &opened.bricks {
            assert_eq!(one.standing, BrickStanding::Installed, "{}", one.brick.key);
            let mine = one.mine.as_ref().unwrap();
            assert_eq!(mine.framing, one.brick.framing, "{}", one.brick.key);
            assert!(
                style_brick::offered(&profile.config, mine),
                "{}",
                one.brick.key
            );
            assert!(one.scheme.is_some(), "{} is drawn", one.brick.key);
        }

        let first = manifest.bricks[0].framing.unwrap();
        let moved = crate::cover::Framing {
            depth: crate::cover::Depth::Back,
            ..first
        };
        assert_ne!(moved, first);
        manifest.bricks[0].framing = Some(moved);
        folder_registry(folder.path(), &listed, &manifest);
        let done = install_from(&conn, &registry(), &source, "dramatic-symmetry", None).unwrap();
        assert_eq!(done.renewed, 1, "{done:?}");
        let id = brick_id(&profile.key, "dramatic-symmetry", &manifest.bricks[0].key);
        assert_eq!(
            style_brick::get(&conn, &id).unwrap().unwrap().framing,
            Some(moved)
        );
    }

    #[test]
    fn a_pack_fits_where_its_type_is_and_is_unfit_elsewhere() {
        // Studio has the camera's own type of movement since v0.133.
        let conn = studio();
        let done = install_builtin(&conn, "camera-moves", None);
        assert_eq!((done.added, done.unfit), (5, 0));

        let novel = db::open_in_memory().unwrap();
        profile::seed(&novel, "novel").unwrap();
        let opened = open(&novel, &registry(), &Source::Builtin, "camera-moves").unwrap();
        let standings: Vec<_> = opened.bricks.iter().map(|one| one.standing).collect();
        assert_eq!(pack_standing(&standings), PackStanding::Unfit);
        let done = install_builtin(&novel, "camera-moves", None);
        assert_eq!((done.added, done.unfit), (0, 5));
    }

    #[test]
    fn a_pack_whose_sets_are_switched_off_says_so() {
        let conn = studio();
        let listed = |conn: &Connection| {
            let read = read_all(&registry(), &[Source::Builtin]);
            catalogue(conn, read)
                .unwrap()
                .into_iter()
                .find(|pack| pack.entry.id == "film-photo")
                .unwrap()
        };
        assert!(
            !listed(&conn).off,
            "a pack never installed is absent, not off"
        );
        install_builtin(&conn, "film-photo", None);
        assert!(!listed(&conn).off);

        let profile = profile::active(&conn).unwrap().unwrap();
        let mut config = profile.config.clone();
        for style in &mut config.style_types {
            for family in &mut style.families {
                family.off |= family.key == "film-photo";
            }
        }
        crate::actions::profile::update_config(&conn, &profile.id, &config).unwrap();
        let pack = listed(&conn);
        assert!(pack.off);
        assert_eq!(pack.standing, PackStanding::Installed, "its bricks are in");
        assert!(
            open(&conn, &registry(), &Source::Builtin, "film-photo")
                .unwrap()
                .off
        );
    }

    #[test]
    fn a_registry_is_a_folder_or_a_site_and_a_source_that_cannot_be_read_is_said() {
        let app = db::open_app_in_memory().unwrap();
        add_source(&app, &Source::Folder("C:/no-such-packs".into())).unwrap();
        add_source(&app, &Source::Url("https://example.org/registry/".into())).unwrap();
        let sources = sources(&app).unwrap();
        assert_eq!(sources.len(), 3);
        assert_eq!(sources[0], Source::Builtin);

        let folders = [Source::Builtin, sources[1].clone()];
        let reading = registry();
        let read = read_all(&reading, &folders);
        assert_eq!(
            read.failed.len(),
            1,
            "the missing folder is said: {:?}",
            read.failed
        );
        let reads = reading.reads(&folders, &read.failed);
        assert_eq!(reads[0].state, SourceState::Fresh);
        assert!(matches!(reads[1].state, SourceState::Failed { .. }));
        assert!(!reading.offline(), "a folder is never offline");

        remove_source(&app, &Source::Folder("C:/no-such-packs".into())).unwrap();
        assert_eq!(super::sources(&app).unwrap().len(), 2);
    }

    /// A site nobody answers for is read as it was last kept, and says when
    /// that was; one never kept is said to fail - and either way the reading
    /// knows it is offline without being told (v0.175).
    #[test]
    fn a_site_that_cannot_be_reached_is_read_from_its_copy() {
        let app = db::open_app_in_memory().unwrap();
        // Nothing listens on the discard port: the connection is refused.
        let site = Source::Url("http://127.0.0.1:9/registry/".into());
        let film = entry("film-photo");
        let manifest = serde_json::to_vec(&manifest_of("film-photo")).unwrap();
        let mut listed = film.clone();
        listed.digest = hex(&sha2::Sha256::digest(&manifest));
        let index = serde_json::to_vec(&PackIndex {
            format_version: FORMAT,
            packs: vec![listed],
        })
        .unwrap();
        app.put(&site.id(), "index.json", &index, "2026-12-01T10:00:00Z");
        app.put(
            &site.id(),
            &film.manifest_url,
            &manifest,
            "2026-12-01T10:00:00Z",
        );

        let reading = Registry::new(&SNAPSHOT, &app);
        let read = read_all(&reading, std::slice::from_ref(&site));
        assert!(read.failed.is_empty(), "{:?}", read.failed);
        assert_eq!(read.packs.len(), 1);
        assert!(read.packs[0].2.is_some(), "the manifest is the kept one");
        assert!(reading.offline());
        assert_eq!(
            reading.reads(std::slice::from_ref(&site), &read.failed)[0].state,
            SourceState::Cached {
                at: "2026-12-01T10:00:00Z".into()
            }
        );

        let never = Source::Url("http://127.0.0.1:9/elsewhere/".into());
        let reading = Registry::new(&SNAPSHOT, &app);
        let read = read_all(&reading, std::slice::from_ref(&never));
        assert_eq!(read.failed.len(), 1, "nothing kept of it");
        assert!(reading.offline());

        remove_source(&app, &site).unwrap();
        assert!(
            app.get(&site.id(), "index.json").is_none(),
            "a source let go takes its copy with it"
        );
    }
}
