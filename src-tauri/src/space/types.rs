//! Types of space (v0.112, ADR 0079): a profile kept as what a new space is
//! made of, and a profile as a document that travels in a file.
//!
//! A type is a profile's document under a name, kept in the application's
//! database. It is made by saving the profile of the open space, or by
//! reading a document from a file; a space made from it starts with that
//! vocabulary rather than with the shipped one. The document a type holds and
//! the document a file holds are one shape - the shape kilna's own profiles
//! ship in - so a profile exported from one machine is a type on another.
//!
//! Since v1.40 (ADR 0212) a type carries the space's own styles too, is
//! renewed from the space that outgrew it, and is followed by the spaces made
//! of it.

use std::collections::BTreeMap;
use std::path::Path;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::error::{Error, Result};
use crate::profile::config::ProfileConfig;
use crate::profile::{BuiltinProfile, follow, over};
use crate::profile_registry::Taken;
use crate::space::type_styles::{self, Gathered, TypeStyle};
use crate::time::now;

/// A profile as a document: what a file holds, and what a type is made of.
///
/// The shape of a shipped profile's file, so the four crafts kilna ships, a
/// profile exported from a space and one written by hand are read by one
/// parser - which also brings a document written in an older format to the
/// current one (`RawProfileConfig`).
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
pub struct ProfileDocument {
    /// The shipped profile the document grew from. A key kilna does not
    /// ship - a document from a build that shipped another craft, or one
    /// written by hand - grows from the empty type.
    pub key: String,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    /// The shipped profile the document stands on (v1.40, ADR 0209): its file
    /// then holds only what differs from it. `config` here is whole either
    /// way - what a file leaves to the base is filled in as it is read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub extends: Option<String>,
    pub config: ProfileConfig,
    /// The styles that come with it (v1.40, ADR 0212). A file holds their
    /// words; their pictures stay with the type on the machine it was made on.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<TypeStyle>>")]
    pub styles: Vec<TypeStyle>,
}

/// The shipped profile of a key.
fn shipped(key: &str) -> Result<Option<BuiltinProfile>> {
    crate::profile::shipped_profile(key.trim())
}

/// The shipped profile a document says it extends, refused by the name it
/// gave when this build does not ship it: half of the document is not here.
fn base_of(name: &str) -> Result<BuiltinProfile> {
    shipped(name)?.ok_or_else(|| Error::refused("profile.unknownBase").param("base", name))
}

/// The lists that belong to a kind of work.
const OF_A_KIND: [&str; 5] = [
    "axes",
    "tiers",
    "version_roles",
    "release_kinds",
    "statuses",
];

impl ProfileDocument {
    /// The document as the text of its file: indented, ending in a newline,
    /// its words as they are rather than escaped. One that grew from a
    /// profile kilna ships is written over it - `extends`, and what is its
    /// own - so the file is read by a person in a minute and takes what the
    /// base has gained by the time it is opened.
    pub fn to_text(&self) -> Result<String> {
        let mut out = self.clone();
        for style in &mut out.styles {
            style.pictures.clear();
        }
        let mut file = serde_json::to_value(&out)?;
        let base = shipped(self.extends.as_deref().unwrap_or(&self.key))?;
        let own = match &base {
            Some(base) => over::own(&base.config, &self.config)?,
            None => None,
        };
        if let (Some(base), Some(own), Some(file)) = (base, own, file.as_object_mut()) {
            file.insert("extends".to_owned(), base.key.into());
            file.insert("config".to_owned(), own);
        } else if let Some(file) = file.as_object_mut() {
            file.remove("extends");
        }
        Ok(serde_json::to_string_pretty(&file)? + "\n")
    }

    /// A document out of the text of its file. One that extends a profile is
    /// filled in from it; one that extends a profile this build does not ship
    /// is refused by the name it gave, since half of it is not here.
    ///
    /// What a work is judged and sent out by belongs to its kind. A document
    /// that holds everything itself may still write such a list beside the
    /// kinds, for all of them; one that stands on a base may not: the base's
    /// kinds have lists of their own, and it would be laid over nothing.
    pub fn from_text(text: &str) -> Result<Self> {
        let mut file: Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))?;
        let base = file
            .get("extends")
            .and_then(Value::as_str)
            .map(str::to_owned);
        if let (Some(name), Some(fields)) = (base, file.as_object_mut()) {
            let base = base_of(&name)?;
            let own = fields.get("config").cloned().unwrap_or_default();
            if let Some(list) = OF_A_KIND.into_iter().find(|list| own.get(list).is_some()) {
                return Err(Error::refused("profile.listOutsideItsKind").param("list", list));
            }
            fields.insert("config".to_owned(), over::whole(&base.config, &own)?);
            fields.insert("extends".to_owned(), base.key.clone().into());
            fields
                .entry("key")
                .or_insert_with(|| base.key.clone().into());
        }
        Ok(serde_json::from_value(file)?)
    }

    /// The shipped kind a space made of this document is: the profile it
    /// extends, or its own key when kilna ships it, or the empty type's.
    pub fn kind(&self) -> Result<String> {
        for key in self.extends.iter().chain([&self.key]) {
            if let Some(found) = shipped(key)? {
                return Ok(found.key);
            }
        }
        Ok(crate::profile::BLANK_KIND.to_owned())
    }

    /// The document, held to what a profile must be: a name, and a
    /// vocabulary with nothing wrong in it. Refused whole, every problem
    /// named, the way a profile saved from the editor is.
    pub fn checked(mut self) -> Result<Self> {
        self.name = super::checked_name(&self.name)?;
        self.description = self
            .description
            .map(|text| text.trim().to_owned())
            .filter(|text| !text.is_empty());
        crate::profile::check(&self.config)?;
        Ok(self)
    }
}

/// Read a profile document from a file a person picked.
///
/// A file that is not there, is not JSON or is not a profile is refused with
/// the reason the parser gave: a document written by hand is fixed by reading
/// where it broke.
pub fn read_document(path: &Path) -> Result<ProfileDocument> {
    let unreadable = |cause: String| {
        Error::refused("profile.unreadable")
            .param("path", path.display().to_string())
            .param("cause", cause)
    };
    let raw = std::fs::read_to_string(path).map_err(|cause| unreadable(cause.to_string()))?;
    // A reason of its own - a base this build does not ship - is said as it is.
    let document = ProfileDocument::from_text(&raw).map_err(|cause| match cause.refusal() {
        Some(_) => cause,
        None => unreadable(cause.to_string()),
    })?;
    document.checked()
}

/// A type as the window lists it: what it is called and what it grew from.
/// The document itself is read only when a space is made of it or it goes
/// out to a file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct SpaceType {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    /// The shipped profile it grew from, and so the kind of a space made of
    /// it.
    pub kind: String,
    /// How many kinds of work it names, for the line under its name.
    pub work_kinds: usize,
    /// How many styles it carries.
    pub styles: usize,
    pub created_at: String,
    /// When it was last renewed from a space, or made.
    pub updated_at: String,
}

/// A type's row, read.
struct Row {
    id: String,
    name: String,
    description: Option<String>,
    kind: String,
    held: Held,
    created_at: String,
}

/// What a renewal changes in a type, and what taking it back puts there.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Held {
    extends: Option<String>,
    config: Value,
    styles: Vec<TypeStyle>,
    updated_at: String,
    /// What a registry said when the type was taken from it (ADR 0213).
    #[serde(default)]
    taken: Option<Taken>,
}

impl Held {
    /// The whole profile: all the row holds, or what it says over the shipped
    /// profile it extends.
    fn config(&self) -> Result<ProfileConfig> {
        let whole = match &self.extends {
            Some(name) => over::whole(&base_of(name)?.config, &self.config)?,
            None => self.config.clone(),
        };
        Ok(serde_json::from_value(whole)?)
    }

    /// The fingerprint a space tells a renewed type by.
    fn digest(&self) -> String {
        crate::origin::digest(&json!({
            "extends": self.extends,
            "own": self.config,
            "styles": self.styles,
        }))
    }
}

fn rows(app: &Connection, id: Option<&str>) -> Result<Vec<Row>> {
    let mut statement = app.prepare(
        "SELECT id, name, description, kind, extends, config, styles, created_at, updated_at,
                taken
           FROM space_type
          WHERE deleted_at IS NULL AND (?1 IS NULL OR id = ?1)
          ORDER BY created_at, rowid",
    )?;
    let raw = statement
        .query_map(params![id], |row| {
            Ok((
                Row {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    description: row.get(2)?,
                    kind: row.get(3)?,
                    created_at: row.get(7)?,
                    held: Held {
                        extends: row.get(4)?,
                        config: Value::Null,
                        styles: Vec::new(),
                        updated_at: row.get::<_, Option<String>>(8)?.unwrap_or(row.get(7)?),
                        taken: None,
                    },
                },
                row.get::<_, String>(5)?,
                row.get::<_, Option<String>>(6)?,
                row.get::<_, Option<String>>(9)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    raw.into_iter()
        .map(|(mut row, config, styles, taken)| {
            row.held.config = serde_json::from_str(&config)?;
            row.held.styles = styles
                .map(|styles| serde_json::from_str(&styles))
                .transpose()?
                .unwrap_or_default();
            row.held.taken = taken.map(|said| serde_json::from_str(&said)).transpose()?;
            Ok(row)
        })
        .collect()
}

fn row(app: &Connection, id: &str) -> Result<Row> {
    rows(app, Some(id))?
        .pop()
        .ok_or_else(|| Error::not_found("space type", id))
}

/// Every type this machine keeps, in the order they were made.
pub fn list(app: &Connection) -> Result<Vec<SpaceType>> {
    rows(app, None)?.into_iter().map(listed).collect()
}

fn listed(row: Row) -> Result<SpaceType> {
    Ok(SpaceType {
        work_kinds: row.held.config()?.work_kinds.len(),
        styles: row.held.styles.len(),
        updated_at: row.held.updated_at,
        id: row.id,
        name: row.name,
        description: row.description,
        kind: row.kind,
        created_at: row.created_at,
    })
}

/// What a document is kept as: what differs from the shipped profile it stands
/// on, so what its owner took out stays out and what ships later is not
/// missing - or all of it.
fn held(document: &ProfileDocument, styles: Vec<TypeStyle>, at: &str) -> Result<Held> {
    let own = match &document.extends {
        Some(base) => over::own(&base_of(base)?.config, &document.config)?,
        None => None,
    };
    let (extends, config) = match own {
        Some(own) => (document.extends.clone(), own),
        None => (None, serde_json::to_value(&document.config)?),
    };
    Ok(Held {
        extends,
        config,
        styles,
        updated_at: at.to_owned(),
        taken: None,
    })
}

/// Keep a document as a type, with the pictures of its styles. The same
/// document kept twice is two types: a type is named by the person, and two
/// names are two things to pick from.
pub fn add(
    app: &Connection,
    document: ProfileDocument,
    pictures: &BTreeMap<String, Vec<u8>>,
) -> Result<SpaceType> {
    keep(app, document, pictures, None)
}

/// Keep a profile of a registry as a type, with what the registry said.
pub fn add_taken(
    app: &Connection,
    document: ProfileDocument,
    pictures: &BTreeMap<String, Vec<u8>>,
    taken: Taken,
) -> Result<SpaceType> {
    keep(app, document, pictures, Some(taken))
}

fn keep(
    app: &Connection,
    document: ProfileDocument,
    pictures: &BTreeMap<String, Vec<u8>>,
    taken: Option<Taken>,
) -> Result<SpaceType> {
    let document = document.checked()?;
    let kind = document.kind()?;
    let at = now();
    let held = held(&document, document.styles.clone(), &at)?;
    let id = uuid::Uuid::new_v4().to_string();
    app.execute(
        "INSERT INTO space_type
             (id, name, description, kind, extends, config, styles, created_at, updated_at, taken)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8, ?9)",
        params![
            id,
            document.name,
            document.description,
            kind,
            held.extends,
            serde_json::to_string(&held.config)?,
            serde_json::to_string(&held.styles)?,
            at,
            taken.as_ref().map(serde_json::to_string).transpose()?,
        ],
    )?;
    keep_pictures(app, &id, pictures)?;
    get(app, &id)
}

fn keep_pictures(app: &Connection, id: &str, pictures: &BTreeMap<String, Vec<u8>>) -> Result<()> {
    for (name, body) in pictures {
        app.execute(
            "INSERT OR IGNORE INTO space_type_picture (type_id, name, body) VALUES (?1, ?2, ?3)",
            params![id, name, body],
        )?;
    }
    Ok(())
}

/// One type, as the window lists it.
pub fn get(app: &Connection, id: &str) -> Result<SpaceType> {
    listed(row(app, id)?)
}

/// The document a type holds: what a space is made of, and what goes out to
/// a file.
pub fn document(app: &Connection, id: &str) -> Result<ProfileDocument> {
    let row = row(app, id)?;
    Ok(ProfileDocument {
        config: row.held.config()?,
        key: row.kind,
        name: row.name,
        description: row.description,
        extends: row.held.extends,
        styles: row.held.styles,
    })
}

/// What a type says, for a profile to follow (ADR 0212); none for one that is
/// gone, and for one kept before v1.40 that does not say what it stands on.
pub fn words(app: &Connection, id: &str) -> Result<Option<follow::Words>> {
    Ok(rows(app, Some(id))?.pop().and_then(|row| {
        Some(follow::Words {
            digest: row.held.digest(),
            id: row.id,
            name: row.name,
            extends: row.held.extends?,
            own: row.held.config,
        })
    }))
}

/// The types taken from a registry, in the order they were made, each with
/// what the registry said.
pub fn taken(app: &Connection) -> Result<Vec<(SpaceType, Taken)>> {
    let mut found = Vec::new();
    for mut row in rows(app, None)? {
        if let Some(said) = row.held.taken.take() {
            found.push((listed(row)?, said));
        }
    }
    Ok(found)
}

/// Every type a profile can stand on, with its description.
pub fn to_stand_on(app: &Connection) -> Result<Vec<(follow::Words, Option<String>)>> {
    let mut found = Vec::new();
    for one in list(app)? {
        if let Some(words) = words(app, &one.id)? {
            found.push((words, one.description));
        }
    }
    Ok(found)
}

/// The styles a type carries, with their pictures.
pub fn styles(app: &Connection, id: &str) -> Result<Gathered> {
    let styles = row(app, id)?.held.styles;
    let mut statement =
        app.prepare("SELECT name, body FROM space_type_picture WHERE type_id = ?1")?;
    let pictures = statement
        .query_map(params![id], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Gathered { styles, pictures })
}

/// What a type says for a brick it gave a space; none when the type is gone or
/// has let go of the style.
pub fn shipped_style(
    app: &Connection,
    id: &str,
    brick: &crate::style_brick::StyleBrick,
) -> Result<Option<crate::style_set::Shipped>> {
    Ok(rows(app, Some(id))?
        .pop()
        .and_then(|row| type_styles::shipped(&row.held.styles, &row.id, &row.name, brick)))
}

/// Write a document over the one a type holds, and the styles over its own
/// when there are any to write. What stood there is kept for
/// [`take_back`]; what stood there before that is not.
pub fn renew(
    app: &Connection,
    id: &str,
    config: ProfileConfig,
    styles: Option<Gathered>,
) -> Result<SpaceType> {
    let row = row(app, id)?;
    let taken = row.held.taken.clone();
    put(app, row, config, styles, taken)
}

/// Bring a type up to the version its registry has now; goes back with
/// [`take_back`] like any renewal.
pub fn renew_taken(
    app: &Connection,
    id: &str,
    config: ProfileConfig,
    styles: Gathered,
    taken: Taken,
) -> Result<SpaceType> {
    put(app, row(app, id)?, config, Some(styles), Some(taken))
}

fn put(
    app: &Connection,
    row: Row,
    config: ProfileConfig,
    styles: Option<Gathered>,
    taken: Option<Taken>,
) -> Result<SpaceType> {
    let id = row.id;
    let document = ProfileDocument {
        // A type kept whole stands on the profile it grew from from here on.
        extends: Some(row.kind.clone()),
        key: row.kind,
        name: row.name,
        description: row.description,
        config,
        styles: Vec::new(),
    }
    .checked()?;
    let (styles, pictures) = match styles {
        Some(gathered) => (gathered.styles, gathered.pictures),
        None => (row.held.styles.clone(), BTreeMap::new()),
    };
    let next = Held {
        taken,
        ..held(&document, styles, &now())?
    };
    keep_pictures(app, &id, &pictures)?;
    write(app, &id, &next, Some(&row.held))?;
    forget_pictures(app, &id, &[&next, &row.held])?;
    get(app, &id)
}

fn write(app: &Connection, id: &str, held: &Held, before: Option<&Held>) -> Result<()> {
    app.execute(
        "UPDATE space_type
            SET extends = ?2, config = ?3, styles = ?4, updated_at = ?5, before = ?6, taken = ?7
          WHERE id = ?1",
        params![
            id,
            held.extends,
            serde_json::to_string(&held.config)?,
            serde_json::to_string(&held.styles)?,
            held.updated_at,
            before.map(serde_json::to_string).transpose()?,
            held.taken.as_ref().map(serde_json::to_string).transpose()?,
        ],
    )?;
    Ok(())
}

/// Let go of the pictures none of these versions of a type shows.
fn forget_pictures(app: &Connection, id: &str, versions: &[&Held]) -> Result<()> {
    let named: Vec<&str> = versions
        .iter()
        .flat_map(|held| type_styles::named(&held.styles))
        .collect();
    app.execute(
        "DELETE FROM space_type_picture
          WHERE type_id = ?1 AND name NOT IN (SELECT value FROM json_each(?2))",
        params![id, serde_json::to_string(&named)?],
    )?;
    Ok(())
}

/// Put a type back as it was before it was last renewed.
pub fn take_back(app: &Connection, id: &str) -> Result<SpaceType> {
    let before: Option<String> = app
        .query_row(
            "SELECT before FROM space_type WHERE id = ?1",
            params![id],
            |row| row.get(0),
        )
        .optional()?
        .flatten();
    let before: Held = before
        .map(|text| serde_json::from_str(&text))
        .transpose()?
        .ok_or_else(|| Error::refused("space.typeNotRenewed"))?;
    write(app, id, &before, None)?;
    forget_pictures(app, id, &[&before])?;
    get(app, id)
}

/// Call a type something else.
pub fn rename(app: &Connection, id: &str, name: &str) -> Result<SpaceType> {
    let name = super::checked_name(name)?;
    let changed = app.execute(
        "UPDATE space_type SET name = ?2 WHERE id = ?1",
        params![id, name],
    )?;
    if changed == 0 {
        return Err(Error::not_found("space type", id));
    }
    get(app, id)
}

/// Let a type go. The spaces made of it keep what they hold: each has had
/// its own copy since it was made. The row stays, marked, until the next
/// start, for [`restore`].
pub fn delete(app: &Connection, id: &str) -> Result<()> {
    mark_deleted(app, id, Some(&now()))
}

/// Put back a type just let go, where it stood in the list.
pub fn restore(app: &Connection, id: &str) -> Result<SpaceType> {
    mark_deleted(app, id, None)?;
    get(app, id)
}

fn mark_deleted(app: &Connection, id: &str, at: Option<&str>) -> Result<()> {
    let changed = app.execute(
        "UPDATE space_type SET deleted_at = ?2 WHERE id = ?1",
        params![id, at],
    )?;
    if changed == 0 {
        return Err(Error::not_found("space type", id));
    }
    Ok(())
}

/// Forget the types let go before this start.
pub fn sweep(app: &Connection) -> Result<usize> {
    Ok(app.execute("DELETE FROM space_type WHERE deleted_at IS NOT NULL", [])?)
}

/// Bring the profile of an open space up to the type it follows, when the
/// type was renewed since (ADR 0212), and say so in its journal. `asked` takes
/// what the space was told not to take by itself.
///
/// Answers whether anything in the space changed.
pub fn catch_up(app: &Connection, conn: &Connection, asked: bool) -> Result<bool> {
    let Some(profile) = crate::profile::active(conn)? else {
        return Ok(false);
    };
    let Some(followed) = follow::read(conn, &profile.id)? else {
        return Ok(false);
    };
    let Some(words) = words(app, &followed.words.id)? else {
        return Ok(false);
    };
    match follow::standing(&followed, &words) {
        follow::Standing::Newer => {}
        follow::Standing::Waits if asked => {}
        _ => return Ok(false),
    }
    let was = profile.config.clone();
    let renewed = crate::actions::profile::follow_type(conn, &profile.id, &words)?;
    let landed = lay_styles(conn, &profile, &words.id, &styles(app, &words.id)?)?;
    let changes = match &renewed {
        Some(now) => crate::profile::changes::between(&was, &now.config)?.len(),
        None => 0,
    };
    if changes + landed.wrote() == 0 {
        return Ok(renewed.is_some());
    }
    crate::journal::record(
        conn,
        &profile.id,
        crate::journal::Record::new("profile.renewed")
            .param("name", words.name)
            .param("count", changes + landed.wrote()),
    );
    Ok(true)
}

/// Give a space a type's styles, and write down what it was given of them.
pub fn lay_styles(
    conn: &Connection,
    profile: &crate::profile::Profile,
    id: &str,
    gathered: &Gathered,
) -> Result<type_styles::Landed> {
    let mut followed = follow::read(conn, &profile.id)?.filter(|one| one.words.id == id);
    let mut taken = followed
        .as_ref()
        .map(|one| one.styles.clone())
        .unwrap_or_default();
    let landed = type_styles::land(
        conn,
        profile,
        id,
        &gathered.styles,
        &gathered.pictures,
        &mut taken,
    )?;
    if let Some(followed) = &mut followed
        && followed.styles != taken
    {
        followed.styles = taken;
        follow::write(conn, &profile.id, Some(followed))?;
    }
    Ok(landed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::space::{self, NewSpace, SPACES_DIR};

    fn studio() -> ProfileDocument {
        let shipped = crate::profile::builtin()
            .unwrap()
            .into_iter()
            .find(|profile| profile.key == "music")
            .unwrap();
        ProfileDocument {
            key: shipped.key,
            name: "Night Shift".into(),
            description: Some("  Songs of the second channel.  ".into()),
            extends: None,
            config: shipped.config,
            styles: Vec::new(),
        }
    }

    #[test]
    fn a_document_kept_as_a_type_is_listed_and_read_back() {
        let app = crate::db::open_app_in_memory().unwrap();
        let mut document = studio();
        document.config.work_kinds[0].label = "Track".into();

        let kept = add(&app, document, &BTreeMap::new()).unwrap();

        assert_eq!(kept.name, "Night Shift");
        assert_eq!(kept.kind, "music");
        assert_eq!(
            kept.description.as_deref(),
            Some("Songs of the second channel.")
        );
        assert_eq!(list(&app).unwrap(), vec![kept.clone()]);
        let read = self::document(&app, &kept.id).unwrap();
        assert_eq!(read.config.work_kinds[0].label, "Track");
    }

    #[test]
    fn a_document_with_a_broken_vocabulary_is_not_kept() {
        let app = crate::db::open_app_in_memory().unwrap();
        let mut document = studio();
        document.config.work_kinds[0].statuses.clear();

        let refused = add(&app, document, &BTreeMap::new()).unwrap_err();

        assert_eq!(refused.refusal().unwrap().code, "profile.invalid");
        assert!(list(&app).unwrap().is_empty());
    }

    #[test]
    fn a_document_of_a_craft_kilna_does_not_ship_grows_from_the_empty_type() {
        let app = crate::db::open_app_in_memory().unwrap();
        let mut document = studio();
        document.key = "opera".into();

        assert_eq!(
            add(&app, document, &BTreeMap::new()).unwrap().kind,
            crate::profile::BLANK_KIND
        );
    }

    #[test]
    fn a_space_made_of_a_type_starts_with_its_vocabulary_and_is_of_its_kind() {
        let dir = tempfile::tempdir().unwrap();
        let app = crate::db::open_app_in_memory().unwrap();
        let mut document = studio();
        document.config.work_kinds[0].label = "Track".into();
        document
            .config
            .prompts
            .retain(|prompt| prompt.key != "titles");
        let kept = add(&app, document, &BTreeMap::new()).unwrap();

        let made = space::create(
            &app,
            dir.path(),
            &NewSpace {
                name: "Second channel".into(),
                kind: "blog".into(),
                colour: None,
                mark: None,
                type_id: Some(kept.id),
            },
            None,
        )
        .unwrap();

        assert_eq!(
            made.kind.as_deref(),
            Some("music"),
            "the kind is the type's, whatever the request named"
        );
        let folder = dir.path().join(SPACES_DIR).join("second-channel");
        let conn = crate::db::open(&folder.join(crate::db::DATABASE_FILE)).unwrap();
        let profiles = crate::profile::list(&conn).unwrap();
        assert_eq!(profiles.len(), 1);
        assert_eq!(profiles[0].key, "music");
        assert_eq!(profiles[0].name, "Night Shift");
        assert!(profiles[0].is_active);
        assert_eq!(profiles[0].config.work_kinds[0].label, "Track");
        assert!(
            profiles[0]
                .config
                .prompts
                .iter()
                .any(|prompt| prompt.key == "titles"),
            "a type is carried forward as its kind is: what it lacks of the shipped profile arrives"
        );
    }

    #[test]
    fn a_type_that_stands_on_a_shipped_profile_keeps_what_was_taken_out() {
        let dir = tempfile::tempdir().unwrap();
        let app = crate::db::open_app_in_memory().unwrap();
        let mut document = studio();
        document.extends = Some("music".into());
        document
            .config
            .prompts
            .retain(|prompt| prompt.key != "titles");
        let kept = add(&app, document, &BTreeMap::new()).unwrap();

        let (extends, stored): (Option<String>, String) = app
            .query_row("SELECT extends, config FROM space_type", [], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .unwrap();
        assert_eq!(extends.as_deref(), Some("music"));
        assert_eq!(
            serde_json::from_str::<Value>(&stored).unwrap(),
            serde_json::json!({ "prompts": [{ "key": "titles", "removed": true }] })
        );

        space::create(
            &app,
            dir.path(),
            &NewSpace {
                name: "Second channel".into(),
                kind: "music".into(),
                colour: None,
                mark: None,
                type_id: Some(kept.id),
            },
            None,
        )
        .unwrap();
        let folder = dir.path().join(SPACES_DIR).join("second-channel");
        let conn = crate::db::open(&folder.join(crate::db::DATABASE_FILE)).unwrap();
        crate::profile::seed(&conn, "music").unwrap();
        let profile = crate::profile::active(&conn).unwrap().unwrap();
        assert!(
            !profile.config.prompts.iter().any(|one| one.key == "titles"),
            "what the type took out stays out at every start"
        );
        let gone = crate::profile::shipped::deleted(&conn, &profile.id).unwrap();
        assert_eq!(gone.len(), 1, "and can be brought back");
        let wanted = crate::profile::shipped::OfferRef {
            collection: gone[0].collection.clone(),
            key: gone[0].key.clone(),
        };
        let back = crate::profile::shipped::restored(&conn, &profile.id, &wanted).unwrap();
        assert!(back.prompts.iter().any(|one| one.key == "titles"));
    }

    #[test]
    fn a_document_goes_out_to_a_file_and_comes_back_the_same() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("night-shift.kilna-profile.json");
        let document = studio().checked().unwrap();

        std::fs::write(&path, document.to_text().unwrap()).unwrap();
        let read = read_document(&path).unwrap();

        assert_eq!(read.name, document.name);
        assert_eq!(
            serde_json::to_value(&read.config).unwrap(),
            serde_json::to_value(&document.config).unwrap()
        );
    }

    #[test]
    fn a_file_holds_what_differs_from_the_profile_it_stands_on() {
        let mut document = studio();
        document.config.work_kinds[0].label = "Track".into();
        let kind = document.config.work_kinds[0].key.clone();

        let text = document.to_text().unwrap();
        let file: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(file["extends"], "music");
        assert_eq!(
            file["config"],
            serde_json::json!({ "work_kinds": [{ "key": kind, "label": "Track" }] })
        );

        let read = ProfileDocument::from_text(&text).unwrap();
        assert_eq!(read.extends.as_deref(), Some("music"));
        assert_eq!(read.kind().unwrap(), "music");
        assert_eq!(
            serde_json::to_value(&read.config).unwrap(),
            serde_json::to_value(&document.config).unwrap()
        );
    }

    #[test]
    fn a_list_of_a_kind_is_refused_beside_the_kinds_of_a_base() {
        for list in OF_A_KIND {
            let text = serde_json::json!({
                "key": "rap", "name": "Rap", "extends": "music",
                "config": { list: [{ "key": "hook", "label": "Hook" }] },
            });
            let refused = ProfileDocument::from_text(&text.to_string()).unwrap_err();
            let reason = refused.refusal().unwrap();
            assert_eq!(reason.code, "profile.listOutsideItsKind", "{list}");
        }
    }

    #[test]
    fn a_craft_written_by_hand_stands_on_a_shipped_one() {
        let read = ProfileDocument::from_text(
            r#"{ "key": "rap", "name": "Rap", "extends": "music",
                 "config": { "prompts": [{ "key": "titles", "removed": true }] } }"#,
        )
        .unwrap();
        assert_eq!(
            read.kind().unwrap(),
            "music",
            "it is carried forward as its base is"
        );
        assert!(!read.config.prompts.iter().any(|one| one.key == "titles"));
        assert!(!read.config.prompts.is_empty());

        let refused = ProfileDocument::from_text(
            r#"{ "key": "aria", "name": "Aria", "extends": "opera", "config": {} }"#,
        )
        .unwrap_err();
        assert_eq!(refused.refusal().unwrap().code, "profile.unknownBase");
    }

    #[test]
    fn a_file_that_is_not_a_profile_says_where_it_broke() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("notes.json");
        std::fs::write(&path, r#"{ "name": "Half a document" }"#).unwrap();

        let refused = read_document(&path).unwrap_err();

        assert_eq!(refused.refusal().unwrap().code, "profile.unreadable");
        assert!(
            read_document(&dir.path().join("nowhere.json"))
                .unwrap_err()
                .refusal()
                .is_some()
        );
    }

    #[test]
    fn a_type_is_renamed_and_let_go_without_touching_a_space() {
        let app = crate::db::open_app_in_memory().unwrap();
        let kept = add(&app, studio(), &BTreeMap::new()).unwrap();

        assert_eq!(
            rename(&app, &kept.id, " Late Shift ").unwrap().name,
            "Late Shift"
        );
        assert!(rename(&app, &kept.id, "  ").is_err());
        delete(&app, &kept.id).unwrap();
        assert!(list(&app).unwrap().is_empty());
        assert!(document(&app, &kept.id).is_err());
        assert_eq!(restore(&app, &kept.id).unwrap().name, "Late Shift");
        sweep(&app).unwrap();
        assert_eq!(
            list(&app).unwrap().len(),
            1,
            "only what was let go is swept"
        );
        delete(&app, &kept.id).unwrap();
        sweep(&app).unwrap();
        assert!(restore(&app, &kept.id).is_err());
    }
}
