//! The type of space a profile follows (v1.40, ADR 0212).
//!
//! A profile stands on a shipped one (ADR 0209). One made of a type stands on
//! the type, which stands on the shipped one: what its owner never touched is
//! the type's, and is renewed when the type is, by the same rule and out of
//! the same ledger that carry kilna's own words (ADR 0087).
//!
//! What the type said when it was last taken is kept in the space
//! (`profile_type`), so the profile can be read - what is its owner's, what
//! waits - with the type gone or on another machine.

use std::borrow::Cow;
use std::collections::BTreeMap;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::config::ProfileConfig;
use super::rebase::{self, Used};
use super::{Footing, over, shipped};
use crate::error::{Error, Result};

/// What a type says, over the shipped profile it stands on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Words {
    pub id: String,
    pub name: String,
    pub extends: String,
    pub own: Value,
    /// The fingerprint of the type, styles and all.
    pub digest: String,
}

impl Words {
    /// The type's profile, whole, as this build ships what is under it.
    pub fn whole(&self) -> Result<ProfileConfig> {
        let base = super::shipped_profile(&self.extends)?.ok_or_else(|| {
            Error::refused("profile.unknownBase").param("base", self.extends.clone())
        })?;
        Ok(serde_json::from_value(over::whole(
            &base.config,
            &self.own,
        )?)?)
    }
}

/// The type a profile follows, as it was last taken.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Followed {
    pub words: Words,
    /// A type's fingerprint its owner took back: not taken again by itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept: Option<String>,
    #[serde(default)]
    pub pinned: bool,
    /// The fingerprint of every style last taken, by its key.
    #[serde(default)]
    pub styles: BTreeMap<String, String>,
    pub taken_at: String,
}

impl Followed {
    /// A type taken now, for the first time.
    pub fn of(words: Words) -> Self {
        Self {
            words,
            kept: None,
            pinned: false,
            styles: BTreeMap::new(),
            taken_at: crate::time::now(),
        }
    }
}

/// The type a profile follows; none for one made of a shipped profile, or in
/// a database from before there was anything to follow.
pub fn read(conn: &Connection, profile_id: &str) -> Result<Option<Followed>> {
    let row = conn
        .query_row(
            "SELECT type_id, name, extends, own, digest, kept, pinned, styles, taken_at
               FROM profile_type WHERE profile_id = ?1",
            params![profile_id],
            |row| {
                Ok((
                    (
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, String>(4)?,
                    ),
                    row.get::<_, Option<String>>(5)?,
                    row.get::<_, bool>(6)?,
                    row.get::<_, String>(7)?,
                    row.get::<_, String>(8)?,
                ))
            },
        )
        .optional()?;
    row.map(
        |((id, name, extends, own, digest), kept, pinned, styles, taken_at)| {
            Ok(Followed {
                words: Words {
                    id,
                    name,
                    extends,
                    own: serde_json::from_str(&own)?,
                    digest,
                },
                kept,
                pinned,
                styles: serde_json::from_str(&styles)?,
                taken_at,
            })
        },
    )
    .transpose()
}

/// Write down which type a profile follows, or that it follows none.
pub fn write(conn: &Connection, profile_id: &str, followed: Option<&Followed>) -> Result<()> {
    let Some(followed) = followed else {
        conn.execute(
            "DELETE FROM profile_type WHERE profile_id = ?1",
            params![profile_id],
        )?;
        return Ok(());
    };
    let Words {
        id,
        name,
        extends,
        own,
        digest,
    } = &followed.words;
    conn.execute(
        "INSERT INTO profile_type
             (profile_id, type_id, name, extends, own, digest, kept, pinned, styles, taken_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
         ON CONFLICT (profile_id) DO UPDATE SET type_id = ?2, name = ?3, extends = ?4, own = ?5,
             digest = ?6, kept = ?7, pinned = ?8, styles = ?9, taken_at = ?10",
        params![
            profile_id,
            id,
            name,
            extends,
            serde_json::to_string(own)?,
            digest,
            followed.kept,
            followed.pinned,
            serde_json::to_string(&followed.styles)?,
            followed.taken_at,
        ],
    )?;
    Ok(())
}

/// What a profile stands on: the type it follows, whole, or the shipped
/// profile it grew from. A type this build cannot read - it stands on a craft
/// not shipped any more - is said and passed over: a space opens all the same.
pub fn base_of<'a>(
    conn: &Connection,
    profile_id: &str,
    shipped: &'a ProfileConfig,
) -> Result<Cow<'a, ProfileConfig>> {
    let Some(followed) = read(conn, profile_id)? else {
        return Ok(Cow::Borrowed(shipped));
    };
    match followed.words.whole() {
        Ok(whole) => Ok(Cow::Owned(whole)),
        Err(cause) => {
            crate::log::warn(
                "profile",
                &format!(
                    "the type `{}` could not be read, the shipped profile is stood on: {cause}",
                    followed.words.name
                ),
            );
            Ok(Cow::Borrowed(shipped))
        }
    }
}

/// How a type stands to a profile that follows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// The profile has what the type says.
    Same,
    /// The type was renewed since, and the profile takes it.
    Newer,
    /// The type was renewed, and its owner took that back or pinned theirs.
    Waits,
}

pub fn standing(followed: &Followed, now: &Words) -> Standing {
    if followed.words.digest == now.digest {
        Standing::Same
    } else if followed.pinned || followed.kept.as_deref() == Some(now.digest.as_str()) {
        Standing::Waits
    } else {
        Standing::Newer
    }
}

/// The profile's footing on its type as the type reads now, before it is
/// written: the type's newer words where its owner said nothing, theirs where
/// they did - with the type's waiting beside them (`shipped::offers`).
pub fn renewed(conn: &Connection, id: &str, now: &Words) -> Result<Footing> {
    let mut footing = Footing::of(conn, id)?;
    let followed = footing
        .follows
        .take()
        .filter(|followed| followed.words.id == now.id)
        .ok_or_else(|| Error::refused("profile.followsNoType"))?;
    let used = Used::of(conn, id)?;
    let next = now.whole()?;
    let mut old = followed.words.whole()?;
    // A kind of work the type let go of and the space has works of is its
    // owner's from here on.
    let kept = rebase::stranded(&next, &used);
    old.work_kinds.retain(|kind| !kept.contains(&kind.key));
    footing.config = rebase::onto(&old, &next, &footing.config, &used)?;
    footing.given = shipped::given_again(&mut footing.config, &next, &footing.given)?;
    if footing.name == followed.words.name {
        footing.name.clone_from(&now.name);
    }
    footing.follows = Some(Followed {
        words: now.clone(),
        kept: None,
        taken_at: crate::time::now(),
        ..followed
    });
    Ok(footing)
}
