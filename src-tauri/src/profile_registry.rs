//! Profiles other people made, read from a registry (v1.40, ADR 0213).
//!
//! A registry is a folder of a site - or of this machine - with an
//! `index.json` that names profiles, and a document for each. It is reached
//! the way the registries of packs are (`packs::Registry`): a document is
//! checked against the digest its index gives, and a site that cannot be
//! reached is read as it was last.
//!
//! What is taken becomes a type of space of this machine, so everything a
//! type does it does too: a space is made of it and follows it. The type
//! remembers what the registry said when it was taken. A newer version is
//! then laid under what the person changed in the type meanwhile, by the
//! rule a profile is moved between bases with.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::Digest;

use crate::error::{Error, Result};
use crate::packs::{Registry, Source, within};
use crate::profile::config::{Label, ProfileConfig};
use crate::profile::{over, rebase};
use crate::space::type_styles::{Gathered, TypeStyle};
use crate::space::types::{self, ProfileDocument, SpaceType};

/// The registry kilna's own profiles by others are kept in, read unless the
/// person names another.
pub const HOME: &str = "https://github.com/lacodda/kilna-profiles";

/// The format of an index this build reads.
pub const FORMAT: u32 = 1;

/// The root of a registry of profiles.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileIndex {
    pub format_version: u32,
    pub profiles: Vec<ProfileEntry>,
}

/// One profile as the index lists it.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
pub struct ProfileEntry {
    pub id: String,
    pub version: u32,
    /// The SHA-256 of the document, as hex: what it is checked against when it
    /// is read.
    pub digest: String,
    pub name: Label,
    pub description: Label,
    pub author: String,
    /// The profile kilna ships that it stands on.
    pub extends: String,
    /// The oldest kilna that reads it, as `1.40`.
    pub kilna: String,
    /// `YYYY-MM-DD`.
    pub updated_at: String,
    /// Where its document is, relative to the index: `profiles/<id>.json`.
    pub document_url: String,
}

/// What a type remembers of the registry it was taken from.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Taken {
    /// The address, as the person reads it.
    pub registry: String,
    pub id: String,
    pub version: u32,
    pub digest: String,
    pub author: String,
    /// What the document said over the shipped profile, and its styles: what a
    /// newer version is compared with.
    pub extends: String,
    pub own: Value,
    #[serde(default)]
    pub styles: Vec<TypeStyle>,
}

/// The type a profile of a registry was taken as.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct HeldProfile {
    pub type_id: String,
    pub name: String,
    pub version: u32,
    /// The registry has another version now.
    pub newer: bool,
}

/// A profile in the list of a registry.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct ListedProfile {
    pub entry: ProfileEntry,
    /// This build reads it: it is of the version asked for, and ships the
    /// profile it stands on.
    pub fits: bool,
    pub held: Option<HeldProfile>,
}

/// The place an address names.
///
/// A repository is typed the way it is read in a browser, and its files are
/// served from elsewhere. A site is asked over `https` alone: the digests
/// stand in the index, and an index read in the open vouches for nothing.
pub fn source_of(address: &str) -> Result<Source> {
    let address = address.trim().trim_end_matches('/');
    let refused = || Error::refused("profiles.badAddress").param("address", address);
    if Path::new(address).is_absolute() {
        return Ok(Source::Folder(address.to_owned()));
    }
    let bare = address.strip_prefix("https://").unwrap_or(address);
    if let Some(path) = bare.strip_prefix("github.com/") {
        let parts: Vec<&str> = path.split('/').collect();
        let (owner, name, rest) = match parts.as_slice() {
            [owner, name, rest @ ..] if !owner.is_empty() && !name.is_empty() => {
                (*owner, name.trim_end_matches(".git"), rest)
            }
            _ => return Err(refused()),
        };
        let place = match rest {
            [] => "HEAD".to_owned(),
            ["tree", branch, folder @ ..] => {
                let mut place = vec![*branch];
                place.extend(folder);
                place.join("/")
            }
            _ => return Err(refused()),
        };
        return Ok(Source::Url(format!(
            "https://raw.githubusercontent.com/{owner}/{name}/{place}"
        )));
    }
    match address.strip_prefix("https://") {
        Some(host) if host.contains('.') && !host.contains(char::is_whitespace) => {
            Ok(Source::Url(address.to_owned()))
        }
        _ => Err(refused()),
    }
}

/// The address read now: the person's, or kilna's own registry.
pub fn address(app: &Connection) -> Result<String> {
    Ok(app
        .query_row("SELECT address FROM profile_registry", [], |row| row.get(0))
        .optional()?
        .unwrap_or_else(|| HOME.to_owned()))
}

/// Read another registry from here on; an empty address is kilna's own again.
/// What was kept of the one before is forgotten.
pub fn set_address(app: &Connection, wanted: &str) -> Result<()> {
    let wanted = wanted.trim().trim_end_matches('/');
    let before = address(app)?;
    if !wanted.is_empty() {
        source_of(wanted)?;
    }
    app.execute("DELETE FROM profile_registry", [])?;
    if !wanted.is_empty() && wanted != HOME {
        app.execute(
            "INSERT INTO profile_registry (one, address) VALUES (1, ?1)",
            params![wanted],
        )?;
    }
    if address(app)? != before {
        app.execute(
            "DELETE FROM registry_cache WHERE source = ?1",
            params![source_of(&before)?.id()],
        )?;
    }
    Ok(())
}

/// A version written `1.40` or `1.40.2`, as numbers to compare.
fn numbers(version: &str) -> Vec<u32> {
    version
        .split(['.', '-'])
        .map_while(|part| part.parse().ok())
        .collect()
}

/// Whether this build reads a profile.
fn fits(entry: &ProfileEntry) -> Result<bool> {
    let known = crate::profile::shipped_profile(&entry.extends)?.is_some();
    Ok(known && numbers(&entry.kilna) <= numbers(env!("CARGO_PKG_VERSION")))
}

/// The profiles a registry offers.
pub fn index(registry: &Registry<'_>, source: &Source) -> Result<Vec<ProfileEntry>> {
    let bytes = registry.file(source, "index.json")?;
    let not_one = |cause: String| {
        Error::refused("profiles.notAnIndex")
            .param("source", source.id())
            .param("cause", cause)
    };
    let index: Value = serde_json::from_slice(&bytes).map_err(|e| not_one(e.to_string()))?;
    let format = index.get("format_version").and_then(Value::as_u64);
    if format.is_some_and(|format| format > u64::from(FORMAT)) {
        return Err(Error::refused("packs.newerFormat")
            .param("source", source.id())
            .param("format", format.unwrap_or_default().to_string()));
    }
    let index: ProfileIndex = serde_json::from_value(index).map_err(|e| not_one(e.to_string()))?;
    Ok(index.profiles)
}

/// One profile of a registry, by its id.
pub fn entry(registry: &Registry<'_>, source: &Source, id: &str) -> Result<ProfileEntry> {
    index(registry, source)?
        .into_iter()
        .find(|entry| entry.id == id)
        .ok_or_else(|| Error::not_found("profile", id))
}

/// The profile kilna ships that one of a registry stands on.
pub fn base_of(entry: &ProfileEntry) -> Result<ProfileConfig> {
    Ok(crate::profile::shipped_profile(&entry.extends)?
        .ok_or_else(|| Error::refused("profile.unknownBase").param("base", entry.extends.clone()))?
        .config)
}

/// The profiles of a registry beside the types they were taken as.
pub fn listed(app: &Connection, entries: Vec<ProfileEntry>) -> Result<Vec<ListedProfile>> {
    let taken = types::taken(app)?;
    entries
        .into_iter()
        .map(|entry| {
            Ok(ListedProfile {
                fits: fits(&entry)?,
                held: held(&taken, &entry),
                entry,
            })
        })
        .collect()
}

/// The type a profile was taken as. Known by its id alone: a registry moved
/// to another address is the same registry.
fn held(taken: &[(SpaceType, Taken)], entry: &ProfileEntry) -> Option<HeldProfile> {
    let (kept, taken) = taken.iter().rev().find(|(_, taken)| taken.id == entry.id)?;
    Some(HeldProfile {
        type_id: kept.id.clone(),
        name: kept.name.clone(),
        version: taken.version,
        newer: taken.digest != entry.digest,
    })
}

/// The document of a profile, checked against its digest and held to what a
/// profile must be.
pub fn document(
    registry: &Registry<'_>,
    source: &Source,
    entry: &ProfileEntry,
) -> Result<ProfileDocument> {
    let broken = |cause: String| {
        Error::refused("profiles.notADocument")
            .param("profile", entry.id.clone())
            .param("cause", cause)
    };
    if !within(&entry.document_url) {
        return Err(broken(entry.document_url.clone()));
    }
    if !fits(entry)? {
        return Err(Error::refused("profiles.needsNewer")
            .param("version", entry.kilna.clone())
            .param("base", entry.extends.clone()));
    }
    let bytes = registry.file(source, &entry.document_url)?;
    if !entry.digest.eq_ignore_ascii_case(&hex(&bytes)) {
        return Err(Error::refused("profiles.digestMismatch").param("profile", entry.id.clone()));
    }
    let text = String::from_utf8(bytes).map_err(|e| broken(e.to_string()))?;
    let document = ProfileDocument::from_text(&text).map_err(|cause| match cause.refusal() {
        Some(_) => cause,
        None => broken(cause.to_string()),
    })?;
    if document.extends.as_deref() != Some(entry.extends.as_str()) {
        return Err(broken(format!("it does not extend `{}`", entry.extends)));
    }
    document.checked()
}

fn hex(bytes: &[u8]) -> String {
    sha2::Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The styles of a document with their pictures, read from the registry. One
/// that cannot be had is left behind: a style without its picture is still
/// one.
pub fn gather(registry: &Registry<'_>, source: &Source, styles: &[TypeStyle]) -> Gathered {
    let mut gathered = Gathered::default();
    for style in styles {
        let mut style = style.clone();
        style.pictures.clear();
        let picture = style
            .brick
            .preview_webp
            .take()
            .filter(|relative| within(relative) && relative.ends_with(".webp"))
            .and_then(|relative| registry.file(source, &relative).ok());
        if let Some(bytes) = picture {
            let name = format!("{}.webp", hex(&bytes));
            style.pictures.push(name.clone());
            gathered.pictures.insert(name, bytes);
        }
        gathered.styles.push(style);
    }
    gathered
}

/// Keep a profile of a registry as a type: a new one, or the one it was taken
/// as before, brought up to this version with the person's own words left in
/// it.
pub fn take(
    app: &Connection,
    entry: &ProfileEntry,
    document: ProfileDocument,
    gathered: Gathered,
    language: &str,
) -> Result<SpaceType> {
    let base = base_of(entry)?;
    let own = over::own(&base, &document.config)?.ok_or_else(|| {
        Error::refused("profile.unknownBase").param("base", entry.extends.clone())
    })?;
    let now = Taken {
        registry: address(app)?,
        id: entry.id.clone(),
        version: entry.version,
        digest: entry.digest.clone(),
        author: entry.author.clone(),
        extends: entry.extends.clone(),
        own,
        styles: gathered.styles.clone(),
    };
    let known = types::taken(app)?;
    let Some(before) = held(&known, entry) else {
        let document = ProfileDocument {
            name: entry.name.in_locale(language).to_owned(),
            description: Some(entry.description.in_locale(language).to_owned()),
            styles: gathered.styles,
            ..document
        };
        return types::add_taken(app, document, &gathered.pictures, now);
    };
    if !before.newer {
        return types::get(app, &before.type_id);
    }
    let was = known
        .into_iter()
        .rev()
        .find(|(kept, _)| kept.id == before.type_id)
        .map(|(_, taken)| taken)
        .ok_or_else(|| Error::not_found("space type", before.type_id.clone()))?;
    let mine = types::document(app, &before.type_id)?;
    let old = serde_json::from_value(over::whole(&base, &was.own)?)?;
    let next = rebase::onto(
        &old,
        &document.config,
        &mine.config,
        &rebase::Used::default(),
    )?;
    let styles = Gathered {
        styles: merged(&was.styles, gathered.styles, &mine.styles),
        pictures: gathered.pictures,
    };
    types::renew_taken(app, &before.type_id, next, styles, now)
}

/// The styles of a type under a newer version of the registry's: what the
/// person changed, added or took out stays so, the rest is the registry's.
fn merged(was: &[TypeStyle], now: Vec<TypeStyle>, mine: &[TypeStyle]) -> Vec<TypeStyle> {
    let by_key = |styles: &[TypeStyle]| -> BTreeMap<String, String> {
        styles
            .iter()
            .map(|style| (style.brick.key.clone(), style.brick.digest()))
            .collect()
    };
    let (was, held) = (by_key(was), by_key(mine));
    let untouched = |key: &str| was.get(key).is_some_and(|said| held.get(key) == Some(said));
    let known: BTreeSet<&String> = was.keys().chain(held.keys()).collect();
    let mut next: Vec<TypeStyle> = now
        .into_iter()
        .filter(|style| untouched(&style.brick.key) || !known.contains(&style.brick.key))
        .collect();
    next.extend(
        mine.iter()
            .filter(|style| !untouched(&style.brick.key))
            .cloned(),
    );
    next
}

#[cfg(test)]
mod tests;
