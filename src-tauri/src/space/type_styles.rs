//! The styles a type of space carries (v1.40, ADR 0212).
//!
//! A type held a space's vocabulary and none of what was written in it, so a
//! space made of it began with kilna's starter dictionary: the owner's own
//! voices, hands and lights were written again by hand. A type now carries
//! them - the bricks the owner wrote, the ones a pack gave, and the starter
//! set's where the owner reworded them - with their pictures.
//!
//! In a space made of the type each is a brick like any other. One nobody
//! touched takes the type's newer words; one its owner changed keeps theirs;
//! one they deleted stays deleted; one the type lets go of stays where it is,
//! since works may be made with it.

use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use sha2::Digest;

use crate::error::Result;
use crate::packs::PackBrick;
use crate::profile::Profile;
use crate::profile::config::{Label, StyleForm};
use crate::style_brick::{
    self, NewStyleBrick, Origin, StyleBrick, StyleBrickFilter, StyleBrickPatch,
};

/// The largest picture a type takes along: a reference is a picture to look
/// at, and one past this is a file kept beside the brick for another reason.
const PICTURE_LIMIT: u64 = 24 * 1024 * 1024;

/// What a type says its style is of, when it is kilna's starter set.
const OF_THE_SET: &str = "set";

/// One style of a type.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
pub struct TypeStyle {
    /// Its key is the id of the brick it was written as, or its key in the set
    /// or the pack it came from: the same style across every renewal.
    #[serde(flatten)]
    pub brick: PackBrick,
    /// Where it came from before the type: `set`, or `pack:<id>`; nothing for
    /// the owner's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub from: Option<String>,
    /// What the pack said when it gave the style, as a fingerprint: the style
    /// goes on being the pack's, changed or not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub given: Option<String>,
    /// Its pictures, by the names the type keeps them under.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<String>>")]
    pub pictures: Vec<String>,
}

/// The styles of a space as a type would carry them, with the bytes of their
/// pictures by name.
#[derive(Debug, Default, Clone)]
pub struct Gathered {
    pub styles: Vec<TypeStyle>,
    pub pictures: BTreeMap<String, Vec<u8>>,
}

impl Gathered {
    pub fn bytes(&self) -> u64 {
        self.pictures.values().map(|one| one.len() as u64).sum()
    }
}

/// Where a style of a type comes from, as a brick made of it says.
pub fn source_of(type_id: &str) -> String {
    format!("type:{type_id}")
}

/// The type a brick came from.
pub fn type_of(brick: &StyleBrick) -> Option<&str> {
    brick.source.as_deref()?.strip_prefix("type:")
}

/// The id a type's own style has in a space: the same profile, type and style
/// are the same brick, so nothing lands twice and a deletion is known again.
fn brick_id(profile_key: &str, type_id: &str, key: &str) -> String {
    const NAMESPACE: uuid::Uuid = uuid::uuid!("a4d0c7e2-5b16-4f3a-8d29-91e6c3f7b05a");
    uuid::Uuid::new_v5(
        &NAMESPACE,
        format!("type-style:{profile_key}:{type_id}:{key}").as_bytes(),
    )
    .to_string()
}

/// What a space's dictionary holds that is not kilna's own words: what a type
/// saved from it carries. A draft - a name and references with nothing written
/// yet - stays behind.
pub fn gather(conn: &Connection, profile: &Profile) -> Result<Gathered> {
    let ready = StyleBrickFilter {
        ready_only: true,
        ..StyleBrickFilter::default()
    };
    let mut gathered = Gathered::default();
    for brick in style_brick::list(conn, &profile.id, &ready)? {
        let (key, from, given) = match (&brick.set_key, brick.source.as_deref()) {
            (None, _) => (brick.id.clone(), None, None),
            (Some(key), Some(source)) if source.starts_with("type:") => (key.clone(), None, None),
            (Some(key), Some(source)) => (
                key.clone(),
                Some(source.to_owned()),
                brick.set_digest.clone(),
            ),
            (Some(_), None) if brick.origin == Origin::Set => continue,
            (Some(key), None) => (key.clone(), Some(OF_THE_SET.to_owned()), None),
        };
        let pictures = pictures_of(conn, &brick, &mut gathered.pictures)?;
        gathered.styles.push(TypeStyle {
            brick: PackBrick {
                key,
                type_key: brick.type_key,
                label: brick.label.unwrap_or(Label::One(brick.name)),
                family: brick.family.unwrap_or_default(),
                description: brick.description.unwrap_or_default(),
                when: brick.when_to_use,
                explanation: brick.explanation,
                colours: brick.colours,
                sample: brick.sample,
                preview_webp: None,
                needs: brick.contract.needs,
                provides: brick.contract.provides,
                conflicts: brick.contract.conflicts,
                framing: brick.framing,
                facets: brick.facets,
            },
            from,
            given,
            pictures,
        });
    }
    Ok(gathered)
}

/// A brick's pictures, read into `kept` by the digest of their bytes. One that
/// cannot be read is left behind: a style without its picture is still one.
fn pictures_of(
    conn: &Connection,
    brick: &StyleBrick,
    kept: &mut BTreeMap<String, Vec<u8>>,
) -> Result<Vec<String>> {
    if brick.reference_count == 0 {
        return Ok(Vec::new());
    }
    let mut names = Vec::new();
    for asset in crate::asset::for_style_brick(conn, &brick.id)? {
        let path = std::path::Path::new(&asset.path);
        let fits = std::fs::metadata(path).is_ok_and(|file| file.len() <= PICTURE_LIMIT);
        if !crate::asset::is_picture(&asset) || !fits {
            continue;
        }
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        let ending = path
            .extension()
            .map(|ending| ending.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let name = format!("{}.{ending}", hex(&sha2::Sha256::digest(&bytes)));
        kept.insert(name.clone(), bytes);
        if !names.contains(&name) {
            names.push(name);
        }
    }
    Ok(names)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// What landing a type's styles did.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Landed {
    pub added: usize,
    pub renewed: usize,
    /// Left as they are: the owner's words, a deleted one, a name the owner
    /// took for another style.
    pub kept: usize,
}

impl Landed {
    pub fn wrote(self) -> usize {
        self.added + self.renewed
    }
}

/// Give a space the styles of a type. `taken` is what it was given of them
/// before, by key, and what it has been given now afterwards.
pub fn land(
    conn: &Connection,
    profile: &Profile,
    type_id: &str,
    styles: &[TypeStyle],
    pictures: &BTreeMap<String, Vec<u8>>,
    taken: &mut BTreeMap<String, String>,
) -> Result<Landed> {
    let mut landed = Landed::default();
    let config = crate::profile::config_for(conn, &profile.id)?;
    for style in styles {
        let brick = &style.brick;
        // Of a type the profile lost, or a frame where frames are not kept.
        let fits = config
            .style_type(&brick.type_key)
            .is_some_and(|kind| brick.framing.is_some() == (kind.form == StyleForm::Framing));
        if !fits {
            continue;
        }
        let digest = brick.digest();
        let id = match style.from.as_deref() {
            None => brick_id(&profile.key, type_id, &brick.key),
            Some(from) => match from.strip_prefix("pack:") {
                Some(pack) => crate::packs::brick_id(&profile.key, pack, &brick.key),
                None => String::new(),
            },
        };
        let standing = match style_brick::under_key(conn, &profile.id, &brick.key)? {
            Some(found) => Some(found),
            // The space the style was written in has it as its owner's own.
            None if style.from.is_none() => match style_brick::get(conn, &brick.key)? {
                Some(_) => continue,
                None => style_brick::get(conn, &id)?,
            },
            None => None,
        };
        let Some(standing) = standing else {
            let known = taken.contains_key(&brick.key) || deleted(conn, &id)?;
            // A style of the set the space does not have is one it deleted.
            if known || style.from.as_deref() == Some(OF_THE_SET) {
                landed.kept += 1;
                continue;
            }
            match create(conn, type_id, &id, style, &digest) {
                Ok(()) => {
                    attach(conn, &id, brick, &style.pictures, pictures)?;
                    taken.insert(brick.key.clone(), digest);
                    landed.added += 1;
                }
                // The owner has another style of that name.
                Err(cause) if cause.refusal().is_some() => {
                    crate::log::info(
                        "style",
                        &format!("`{}` of a type was left out: {cause}", brick.label.as_str()),
                    );
                    landed.kept += 1;
                }
                Err(cause) => return Err(cause),
            }
            continue;
        };
        let current = standing.content().digest();
        let untouched = match taken.get(&brick.key) {
            Some(given) => *given == current,
            None => standing.origin == Origin::Set,
        };
        if current == digest {
            taken.insert(brick.key.clone(), digest);
        } else if untouched {
            crate::actions::style::update(conn, &standing.id, words(style))?;
            taken.insert(brick.key.clone(), digest);
            landed.renewed += 1;
        } else {
            landed.kept += 1;
            continue;
        }
        if standing.reference_count == 0 {
            attach(conn, &standing.id, brick, &style.pictures, pictures)?;
        }
    }
    Ok(landed)
}

fn create(
    conn: &Connection,
    type_id: &str,
    id: &str,
    style: &TypeStyle,
    digest: &str,
) -> Result<()> {
    let brick = &style.brick;
    let (source, given) = match &style.from {
        Some(pack) => (pack.clone(), style.given.clone()),
        None => (source_of(type_id), Some(digest.to_owned())),
    };
    crate::actions::style::create_given(
        conn,
        id,
        NewStyleBrick {
            set_digest: given,
            ..brick.arriving(source)
        },
    )?;
    Ok(())
}

/// The edit that gives a brick a style's words. The fingerprint goes along
/// only for the type's own: a style of the set or of a pack that reads
/// otherwise in the type is one its owner changed, here as there.
fn words(style: &TypeStyle) -> StyleBrickPatch {
    let brick = &style.brick;
    let mut patch = brick
        .said_by(crate::style_set::ShippedFrom::Set, None)
        .restoring();
    if brick.description.is_empty() {
        patch.description = Some(None);
    }
    if style.from.is_some() {
        patch.set_digest = None;
    }
    patch
}

/// Keep a style's pictures as the brick's references, in the space's own
/// folder. A space held in memory has nowhere to keep them.
fn attach(
    conn: &Connection,
    id: &str,
    brick: &PackBrick,
    names: &[String],
    pictures: &BTreeMap<String, Vec<u8>>,
) -> Result<()> {
    let Ok(media) = crate::state::media_dir_of(conn) else {
        return Ok(());
    };
    for (index, name) in names.iter().enumerate() {
        let Some(bytes) = pictures.get(name) else {
            continue;
        };
        let ending = name.rsplit_once('.').map_or("", |(_, ending)| ending);
        let shown = format!("{} {}.{ending}", brick.label.as_str(), index + 1);
        let safe: String = shown
            .chars()
            .map(|c| if r#"\/:*?"<>|"#.contains(c) { '-' } else { c })
            .collect();
        crate::actions::style::paste_reference(conn, &media, id, bytes, &safe)?;
    }
    Ok(())
}

fn deleted(conn: &Connection, id: &str) -> Result<bool> {
    Ok(conn
        .query_row(
            "SELECT 1 FROM tombstone
              WHERE entity = 'style_brick' AND entity_id = ?1 AND restored_at IS NULL",
            params![id],
            |_| Ok(true),
        )
        .optional()?
        .unwrap_or(false))
}

/// The names of the pictures some styles have.
pub fn named(styles: &[TypeStyle]) -> BTreeSet<&str> {
    styles
        .iter()
        .flat_map(|style| style.pictures.iter().map(String::as_str))
        .collect()
}

/// What a type says for a brick it gave (v1.40): read beside the owner's own
/// words when they changed them, and put back with one edit, as the set's and
/// a pack's are.
pub fn shipped(
    styles: &[TypeStyle],
    type_id: &str,
    type_name: &str,
    brick: &StyleBrick,
) -> Option<crate::style_set::Shipped> {
    let key = brick.set_key.as_deref()?;
    let style = styles
        .iter()
        .find(|one| one.from.is_none() && one.brick.key == key)?;
    Some(style.brick.said_by(
        crate::style_set::ShippedFrom::Type {
            id: type_id.to_owned(),
            title: type_name.to_owned(),
        },
        brick.set_digest.as_deref(),
    ))
}
