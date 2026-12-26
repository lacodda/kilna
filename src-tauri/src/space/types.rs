//! Types of space (v0.112, ADR 0079): a profile kept as what a new space is
//! made of, and a profile as a document that travels in a file.
//!
//! A type is a profile's document under a name, kept in the application's
//! database. It is made by saving the profile of the open space, or by
//! reading a document from a file; a space made from it starts with that
//! vocabulary rather than with the shipped one. The document a type holds and
//! the document a file holds are one shape - the shape kilna's own profiles
//! ship in - so a profile exported from one machine is a type on another.

use std::path::Path;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{Error, Result};
use crate::profile::config::ProfileConfig;
use crate::profile::{BuiltinProfile, over};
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
}

/// The shipped profile of a key.
fn shipped(key: &str) -> Result<Option<BuiltinProfile>> {
    Ok(crate::profile::builtin()?
        .into_iter()
        .find(|profile| profile.key == key.trim()))
}

/// The shipped profile a document says it extends, refused by the name it
/// gave when this build does not ship it: half of the document is not here.
fn base_of(name: &str) -> Result<BuiltinProfile> {
    shipped(name)?.ok_or_else(|| Error::refused("profile.unknownBase").param("base", name))
}

impl ProfileDocument {
    /// The document as the text of its file: indented, ending in a newline,
    /// its words as they are rather than escaped. One that grew from a
    /// profile kilna ships is written over it - `extends`, and what is its
    /// own - so the file is read by a person in a minute and takes what the
    /// base has gained by the time it is opened.
    pub fn to_text(&self) -> Result<String> {
        let mut file = serde_json::to_value(self)?;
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
    pub fn from_text(text: &str) -> Result<Self> {
        let mut file: Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))?;
        let base = file
            .get("extends")
            .and_then(Value::as_str)
            .map(str::to_owned);
        if let (Some(name), Some(fields)) = (base, file.as_object_mut()) {
            let base = base_of(&name)?;
            let own = fields.get("config").cloned().unwrap_or_default();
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
    pub created_at: String,
}

/// Every type this machine keeps, in the order they were made.
pub fn list(app: &Connection) -> Result<Vec<SpaceType>> {
    let mut statement = app.prepare(
        "SELECT id, name, description, kind, extends, config, created_at
           FROM space_type ORDER BY created_at, rowid",
    )?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, String>(6)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.into_iter()
        .map(
            |(id, name, description, kind, extends, config, created_at)| {
                let config = read_config(extends.as_deref(), &config)?;
                Ok(SpaceType {
                    id,
                    name,
                    description,
                    kind,
                    work_kinds: config.work_kinds.len(),
                    created_at,
                })
            },
        )
        .collect()
}

/// The whole profile of a type, out of what its row holds: all of it, or what
/// differs from the shipped profile it extends.
fn read_config(extends: Option<&str>, config: &str) -> Result<ProfileConfig> {
    let own: Value = serde_json::from_str(config)?;
    let whole = match extends {
        Some(name) => over::whole(&base_of(name)?.config, &own)?,
        None => own,
    };
    Ok(serde_json::from_value(whole)?)
}

/// Keep a document as a type. The same document kept twice is two types:
/// a type is named by the person, and two names are two things to pick from.
pub fn add(app: &Connection, document: ProfileDocument) -> Result<SpaceType> {
    add_at(app, document, &now())
}

/// Keep a document as a type made at `created_at`: the moment is its place in
/// the list.
pub fn add_at(app: &Connection, document: ProfileDocument, created_at: &str) -> Result<SpaceType> {
    let document = document.checked()?;
    let kind = document.kind()?;
    // One that stands on a shipped profile is kept as what differs from it:
    // what its owner took out stays out, and what ships later is not missing.
    let own = match &document.extends {
        Some(base) => over::own(&base_of(base)?.config, &document.config)?,
        None => None,
    };
    let (extends, config) = match own {
        Some(own) => (document.extends, own),
        None => (None, serde_json::to_value(&document.config)?),
    };
    let id = uuid::Uuid::new_v4().to_string();
    app.execute(
        "INSERT INTO space_type (id, name, description, kind, extends, config, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            id,
            document.name,
            document.description,
            kind,
            extends,
            serde_json::to_string(&config)?,
            created_at,
        ],
    )?;
    get(app, &id)
}

/// One type, as the window lists it.
pub fn get(app: &Connection, id: &str) -> Result<SpaceType> {
    list(app)?
        .into_iter()
        .find(|known| known.id == id)
        .ok_or_else(|| Error::not_found("space type", id))
}

/// The document a type holds: what a space is made of, and what goes out to
/// a file.
pub fn document(app: &Connection, id: &str) -> Result<ProfileDocument> {
    type Row = (String, Option<String>, String, Option<String>, String);
    let row: Option<Row> = app
        .query_row(
            "SELECT name, description, kind, extends, config FROM space_type WHERE id = ?1",
            params![id],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            },
        )
        .optional()?;
    let (name, description, kind, extends, config) =
        row.ok_or_else(|| Error::not_found("space type", id))?;
    Ok(ProfileDocument {
        key: kind,
        name,
        description,
        config: read_config(extends.as_deref(), &config)?,
        extends,
    })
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
/// its own copy since it was made. Answers what it held, to be put back.
pub fn delete(app: &Connection, id: &str) -> Result<ProfileDocument> {
    let held = document(app, id)?;
    let changed = app.execute("DELETE FROM space_type WHERE id = ?1", params![id])?;
    if changed == 0 {
        return Err(Error::not_found("space type", id));
    }
    Ok(held)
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
        }
    }

    #[test]
    fn a_document_kept_as_a_type_is_listed_and_read_back() {
        let app = crate::db::open_app_in_memory().unwrap();
        let mut document = studio();
        document.config.work_kinds[0].label = "Track".into();

        let kept = add(&app, document).unwrap();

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

        let refused = add(&app, document).unwrap_err();

        assert_eq!(refused.refusal().unwrap().code, "profile.invalid");
        assert!(list(&app).unwrap().is_empty());
    }

    #[test]
    fn a_document_of_a_craft_kilna_does_not_ship_grows_from_the_empty_type() {
        let app = crate::db::open_app_in_memory().unwrap();
        let mut document = studio();
        document.key = "opera".into();

        assert_eq!(
            add(&app, document).unwrap().kind,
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
        let kept = add(&app, document).unwrap();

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
        let kept = add(&app, document).unwrap();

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
        let kept = add(&app, studio()).unwrap();

        assert_eq!(
            rename(&app, &kept.id, " Late Shift ").unwrap().name,
            "Late Shift"
        );
        assert!(rename(&app, &kept.id, "  ").is_err());
        delete(&app, &kept.id).unwrap();
        assert!(list(&app).unwrap().is_empty());
        assert!(delete(&app, &kept.id).is_err());
    }
}
