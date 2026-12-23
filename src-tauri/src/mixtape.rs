//! A queue of the player kept under a name (v1.34, ADR 0189).
//!
//! Called a mixtape and not a playlist: a playlist is the channel's, and
//! people see it. This is an order to listen in, for the person at this desk.

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::minted::Minted;

/// One thing to play: a work, by the sound of it that was chosen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct MixtapeItem {
    pub work_id: String,
    /// The name of the file that was chosen. Left out, or gone since, it is
    /// the newest sound the work has when its turn comes. A name and not a
    /// path: a work's folder moves, and the queue goes on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub file: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct Mixtape {
    pub id: String,
    pub profile_id: String,
    pub name: String,
    /// In the order they play. A work in the trash keeps its place.
    pub items: Vec<MixtapeItem>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ts_rs::TS)]
pub struct NewMixtape {
    pub name: String,
    pub items: Vec<MixtapeItem>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ts_rs::TS)]
pub struct MixtapePatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub items: Option<Vec<MixtapeItem>>,
}

const SELECT: &str = "SELECT id, profile_id, name, items, created_at, updated_at FROM mixtape";

/// Keep a list under a name. An empty one is refused: there is nothing in it
/// to come back to.
pub fn create_minted(
    conn: &Connection,
    profile_id: &str,
    new: NewMixtape,
    minted: Minted,
) -> Result<Mixtape> {
    let name = named(conn, profile_id, &new.name, None)?;
    if new.items.is_empty() {
        return Err(Error::refused("mixtape.empty"));
    }
    conn.execute(
        "INSERT INTO mixtape (id, profile_id, name, items, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
        params![
            minted.id(),
            profile_id,
            name,
            serde_json::to_string(&new.items)?,
            minted.at(),
        ],
    )?;
    get(conn, minted.id())?
        .ok_or_else(|| Error::Internal("the mixtape vanished after insert".into()))
}

/// Rename it, or put another list in its place. A patch that changes nothing
/// writes nothing, so it leaves no trace for synchronisation to settle.
pub fn update_at(conn: &Connection, id: &str, patch: MixtapePatch, at: &str) -> Result<Mixtape> {
    let found = get(conn, id)?.ok_or_else(|| unknown(id))?;
    let name = match patch.name {
        Some(name) => named(conn, &found.profile_id, &name, Some(id))?,
        None => found.name.clone(),
    };
    let items = patch.items.unwrap_or_else(|| found.items.clone());
    if items.is_empty() {
        return Err(Error::refused("mixtape.empty"));
    }
    if name == found.name && items == found.items {
        return Ok(found);
    }
    conn.execute(
        "UPDATE mixtape SET name = ?2, items = ?3, updated_at = ?4 WHERE id = ?1",
        params![id, name, serde_json::to_string(&items)?, at],
    )?;
    get(conn, id)?.ok_or_else(|| unknown(id))
}

/// Let it go. Nothing hangs off one, so the undo puts the same row back from
/// the copy the operation recorded.
pub fn delete(conn: &Connection, id: &str) -> Result<()> {
    if conn.execute("DELETE FROM mixtape WHERE id = ?1", params![id])? == 0 {
        return Err(unknown(id));
    }
    Ok(())
}

pub fn get(conn: &Connection, id: &str) -> Result<Option<Mixtape>> {
    Ok(conn
        .query_row(&format!("{SELECT} WHERE id = ?1"), params![id], read)
        .optional()?)
}

/// Every mixtape of a profile, by name.
pub fn list(conn: &Connection, profile_id: &str) -> Result<Vec<Mixtape>> {
    let mut statement = conn.prepare(&format!("{SELECT} WHERE profile_id = ?1"))?;
    let mut rows = statement
        .query_map(params![profile_id], read)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.sort_by_key(|one| (crate::words::plain(&one.name), one.created_at.clone()));
    Ok(rows)
}

/// A name, trimmed. Two mixtapes of one name are one the person cannot tell
/// from the other, whatever the case.
fn named(conn: &Connection, profile_id: &str, name: &str, except: Option<&str>) -> Result<String> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() {
        return Err(Error::refused("mixtape.needsName"));
    }
    let wanted = crate::words::plain(&name);
    let taken = list(conn, profile_id)?
        .into_iter()
        .find(|one| Some(one.id.as_str()) != except && crate::words::plain(&one.name) == wanted);
    match taken {
        Some(one) => Err(Error::refused("mixtape.exists").param("name", one.name)),
        None => Ok(name),
    }
}

fn unknown(id: &str) -> Error {
    Error::not_found("mixtape", id)
}

fn read(row: &rusqlite::Row<'_>) -> rusqlite::Result<Mixtape> {
    let items: String = row.get(3)?;
    Ok(Mixtape {
        id: row.get(0)?,
        profile_id: row.get(1)?,
        name: row.get(2)?,
        items: serde_json::from_str(&items).map_err(|cause| {
            rusqlite::Error::FromSqlConversionFailure(
                3,
                rusqlite::types::Type::Text,
                Box::new(cause),
            )
        })?,
        created_at: row.get(4)?,
        updated_at: row.get(5)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;

    fn item(work_id: &str) -> MixtapeItem {
        MixtapeItem {
            work_id: work_id.into(),
            file: None,
        }
    }

    fn keep(conn: &Connection, profile_id: &str, name: &str) -> Result<Mixtape> {
        let items = vec![item("one"), item("two")];
        create_minted(
            conn,
            profile_id,
            NewMixtape {
                name: name.into(),
                items,
            },
            Minted::fresh(),
        )
    }

    #[test]
    fn a_name_is_said_once_and_an_empty_list_is_no_mixtape() {
        let (conn, profile_id) = fixtures::workspace();
        let evening = keep(&conn, &profile_id, "  Evening   walk ").unwrap();
        assert_eq!(evening.name, "Evening walk");
        assert!(keep(&conn, &profile_id, "evening WALK").is_err());
        assert!(keep(&conn, &profile_id, " ").is_err());

        let other = keep(&conn, &profile_id, "Morning").unwrap();
        let rename = |id: &str, name: &str| {
            let patch = MixtapePatch {
                name: Some(name.into()),
                items: None,
            };
            update_at(&conn, id, patch, "2026-12-23T10:00:00Z")
        };
        assert!(rename(&other.id, "Evening walk").is_err());
        // Its own name in another case is no clash with itself.
        assert_eq!(
            rename(&evening.id, "Evening Walk").unwrap().name,
            "Evening Walk"
        );
        let emptied = MixtapePatch {
            name: None,
            items: Some(vec![]),
        };
        assert!(update_at(&conn, &other.id, emptied, "2026-12-23T10:00:00Z").is_err());
        let names: Vec<_> = list(&conn, &profile_id)
            .unwrap()
            .into_iter()
            .map(|one| one.name)
            .collect();
        assert_eq!(names, ["Evening Walk", "Morning"]);
    }

    #[test]
    fn a_patch_that_says_the_same_writes_nothing() {
        let (conn, profile_id) = fixtures::workspace();
        let kept = keep(&conn, &profile_id, "Evening").unwrap();
        let same = MixtapePatch {
            name: Some("Evening".into()),
            items: Some(kept.items.clone()),
        };
        assert_eq!(
            update_at(&conn, &kept.id, same, "2030-01-01T00:00:00Z").unwrap(),
            kept
        );
    }
}
