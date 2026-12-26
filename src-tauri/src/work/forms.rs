//! What works already hold of each form a kind may have (v1.40).
//!
//! The profile's editor switches a form of a kind on and off - its
//! storyboard, its cover, its frame. Switching one off takes nothing from the
//! works that have something in it, and the editor says how many those are:
//! they keep it, and the tab that shows it.

use std::collections::BTreeMap;

use rusqlite::{Connection, params};
use serde::Serialize;

use super::frame::Frame;
use crate::cover::Cover;
use crate::error::Result;

/// How many works of one kind hold something in each form.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct FormsHeld {
    pub storyboard: usize,
    pub cover: usize,
    pub frame: usize,
    /// Notes attached to the work, or cards on a board of its conception.
    pub conception: usize,
    pub lab: usize,
}

/// The works of a profile, counted by kind. A kind none of whose works holds
/// anything is left out.
pub fn held(conn: &Connection, profile_id: &str) -> Result<BTreeMap<String, FormsHeld>> {
    let mut statement = conn.prepare(
        "SELECT w.kind, w.cover, w.frame,
                EXISTS (SELECT 1 FROM scene WHERE work_id = w.id),
                EXISTS (SELECT 1 FROM note WHERE work_id = w.id)
                  OR EXISTS (SELECT 1 FROM board_card WHERE work_id = w.id),
                EXISTS (SELECT 1 FROM trial WHERE work_id = w.id)
           FROM work w WHERE w.profile_id = ?1",
    )?;
    let mut rows = statement.query(params![profile_id])?;
    let mut held: BTreeMap<String, FormsHeld> = BTreeMap::new();
    while let Some(row) = rows.next()? {
        let kind: String = row.get(0)?;
        let cover: Cover = parsed(row.get::<_, Option<String>>(1)?)?;
        let frame: Frame = parsed(row.get::<_, Option<String>>(2)?)?;
        let one = FormsHeld {
            storyboard: usize::from(row.get::<_, bool>(3)?),
            cover: usize::from(cover.holds_anything()),
            frame: usize::from(frame != Frame::default()),
            conception: usize::from(row.get::<_, bool>(4)?),
            lab: usize::from(row.get::<_, bool>(5)?),
        };
        if one == FormsHeld::default() {
            continue;
        }
        let sum = held.entry(kind).or_default();
        sum.storyboard += one.storyboard;
        sum.cover += one.cover;
        sum.frame += one.frame;
        sum.conception += one.conception;
        sum.lab += one.lab;
    }
    Ok(held)
}

fn parsed<T: Default + serde::de::DeserializeOwned>(raw: Option<String>) -> Result<T> {
    Ok(match raw {
        Some(raw) => serde_json::from_str(&raw)?,
        None => T::default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{self, NewScene};
    use crate::{fixtures, work};

    #[test]
    fn works_are_counted_by_what_they_hold_in_each_form() {
        let (conn, profile_id) = fixtures::workspace();
        fixtures::work(&conn, &profile_id, "video", "Empty");
        let shot = fixtures::work(&conn, &profile_id, "video", "Shot").id;
        for place in ["harbour", "pier"] {
            scene::create(
                &conn,
                &profile_id,
                NewScene {
                    work_id: shot.clone(),
                    description: Some(place.into()),
                    ..NewScene::default()
                },
            )
            .unwrap();
        }
        let track = fixtures::work(&conn, &profile_id, "audio", "Track").id;
        work::update(
            &conn,
            &track,
            work::WorkPatch {
                frame: Some(Frame {
                    still: "A lamp on a pier".into(),
                    ..Frame::default()
                }),
                ..work::WorkPatch::default()
            },
        )
        .unwrap();

        let held = held(&conn, &profile_id).unwrap();
        assert_eq!(
            held["video"],
            FormsHeld {
                storyboard: 1,
                ..FormsHeld::default()
            },
            "two scenes are one work"
        );
        assert_eq!(held["audio"].frame, 1);
        assert_eq!(held["audio"].cover, 0);
        assert!(!held.contains_key("song"));
    }
}
