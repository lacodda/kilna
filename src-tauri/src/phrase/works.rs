//! The works a composition writes a text for, each with the text it has
//! (v1.32): the list the style editor's own section opens on.

use rusqlite::{Connection, params};
use serde::Serialize;

use crate::error::{Error, Result};

/// A work and its main style.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(optional_fields)]
pub struct StyledWork {
    pub work_id: String,
    pub title: String,
    pub status: String,
    /// The main text of the role, whole; none where nothing is written yet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// How many versions of it there are.
    pub versions: usize,
}

/// The works, the one touched last first.
pub fn of(conn: &Connection, profile_id: &str, composition_key: &str) -> Result<Vec<StyledWork>> {
    let config = crate::profile::config_for(conn, profile_id)?;
    let composition = config
        .composition(composition_key)
        .ok_or_else(|| Error::not_found("composition", composition_key))?;

    let mut statement = conn.prepare(
        "SELECT w.kind, w.id, w.title, w.status,
                (SELECT one.body FROM work_version one
                 WHERE one.work_id = w.id AND one.role = ?2
                 ORDER BY one.is_main DESC, one.revision DESC LIMIT 1),
                (SELECT COUNT(*) FROM work_version one
                 WHERE one.work_id = w.id AND one.role = ?2)
         FROM work w WHERE w.profile_id = ?1
         ORDER BY w.updated_at DESC, w.rowid",
    )?;
    let rows = statement
        .query_map(params![profile_id, composition.role], |row| {
            Ok((
                row.get::<_, String>(0)?,
                StyledWork {
                    work_id: row.get(1)?,
                    title: row.get(2)?,
                    status: row.get(3)?,
                    text: row
                        .get::<_, Option<String>>(4)?
                        .filter(|text| !text.trim().is_empty()),
                    versions: row.get::<_, i64>(5)?.try_into().unwrap_or_default(),
                },
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows
        .into_iter()
        .filter(|(kind, _)| composition.kinds.contains(kind))
        .map(|(_, work)| work)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::work::NewWork;
    use crate::work::version::NewVersion;

    #[test]
    fn every_song_is_there_with_its_main_style_and_nothing_else_is() {
        let (conn, profile_id) = fixtures::workspace();
        let work = |kind: &str, title: &str| {
            crate::work::create(
                &conn,
                &profile_id,
                NewWork {
                    kind: kind.into(),
                    title: title.into(),
                    ..Default::default()
                },
            )
            .unwrap()
            .id
        };
        let sung = work("song", "Paper lanterns");
        work("song", "Low tide");
        work("video", "Paper lanterns, the clip");
        let versions: Vec<String> = ["dream pop, warm pads", "techno"]
            .into_iter()
            .map(|body| {
                crate::actions::version::create(
                    &conn,
                    &sung,
                    NewVersion {
                        role: "style".into(),
                        body: body.into(),
                        ..Default::default()
                    },
                )
                .unwrap()
                .id
            })
            .collect();
        crate::actions::version::set_main(&conn, &sung, &versions[0]).unwrap();

        let mut listed = of(&conn, &profile_id, "sound").unwrap();
        listed.sort_by(|a, b| b.title.cmp(&a.title));
        let said: Vec<_> = listed
            .iter()
            .map(|one| (one.title.as_str(), one.text.as_deref(), one.versions))
            .collect();
        assert_eq!(
            said,
            [
                ("Paper lanterns", Some("dream pop, warm pads"), 2),
                ("Low tide", None, 0),
            ]
        );
    }
}
