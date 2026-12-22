//! Gestures on the stretches a short is cut from.

use rusqlite::Connection;

use super::gesture;
use crate::cut::{self, Cut, CutPatch, NewCut};
use crate::error::{Error, Result};
use crate::journal::Record;
use crate::trash::{self, Entity};

/// Take a stretch of a source into a short.
pub fn create(conn: &Connection, new: NewCut) -> Result<Cut> {
    gesture(conn, "cut.create", |act| {
        act.json("cut", &new)?;
        let minted = act.mint();
        let created = cut::create_minted(act, act.profile_id(), new, minted)?;
        act.journal(
            Record::new("cut.created")
                .param("title", act.title_of(&created.work_id))
                .param("source", created.source_title.clone())
                .about("work", created.work_id.clone()),
        );
        Ok(created)
    })
}

/// Move an end of a stretch, renumber it, or name it.
pub fn update(conn: &Connection, id: &str, patch: CutPatch) -> Result<Cut> {
    gesture(conn, "cut.update", |act| {
        let before = cut::get(act, id)?;
        act.param("id", id);
        act.json("patch", &patch)?;
        act.before(before.as_ref(), &patch)?;
        cut::update(act, id, patch)
    })
}

/// Put a splice in the order given, 1..N, in one change.
///
/// The whole order travels rather than one stretch and a target number: both
/// gestures the screen offers are the same thing said twice, and the list says
/// it once. The order the splice held travels too, so the undo is this same
/// call with it.
pub fn reorder(conn: &Connection, work_id: &str, ids: &[String]) -> Result<Vec<Cut>> {
    gesture(conn, "cut.reorder", |act| {
        let before: Vec<String> = cut::for_work(act, work_id)?
            .into_iter()
            .map(|cut| cut.id)
            .collect();
        act.param("workId", work_id);
        act.json("ids", &ids)?;
        act.json("before", &before)?;
        cut::reorder(act, work_id, ids)
    })
}

/// Bring a short's stretches back to how they stood before the change
/// `operation` names (v1.9.3), whatever was done to them since.
///
/// One gesture made of ordinary edits: a stretch that is there still is moved,
/// one that was taken off comes out of the trash, one that came later goes
/// into it. So one undo takes the return back, and nothing is lost by trying.
pub fn bring_back(conn: &Connection, work_id: &str, operation: &str) -> Result<Vec<Cut>> {
    crate::db::unit::named(conn, "restoreCuts", |conn| {
        let wanted = crate::cut_history::of_work(conn, work_id)?
            .into_iter()
            .find(|state| state.until.operation_id == operation)
            .ok_or_else(|| Error::refused("undo.stale"))?
            .cuts;

        for extra in cut::for_work(conn, work_id)? {
            if !wanted.iter().any(|one| one.id == extra.id) {
                super::trash::discard(conn, Entity::Cut, &extra.id)?;
            }
        }
        let mut order = Vec::with_capacity(wanted.len());
        for one in &wanted {
            if cut::get(conn, &one.id)?.is_none()
                && let Some(entry) = trash::entry_of(conn, Entity::Cut, &one.id)?
            {
                super::trash::restore(conn, &entry)?;
            }
            let Some(now) = cut::get(conn, &one.id)? else {
                // Purged since: the same stretch, taken anew.
                let made = create(
                    conn,
                    NewCut {
                        work_id: one.work_id.clone(),
                        source_id: one.source_id.clone(),
                        starts_at: one.starts_at,
                        ends_at: one.ends_at,
                        position: None,
                        label: one.label.clone(),
                    },
                )?;
                order.push(made.id);
                continue;
            };
            let patch = CutPatch {
                starts_at: (now.starts_at != one.starts_at).then_some(one.starts_at),
                ends_at: (now.ends_at != one.ends_at).then_some(one.ends_at),
                position: None,
                label: (now.label != one.label).then(|| one.label.clone()),
            };
            if patch.starts_at.is_some() || patch.ends_at.is_some() || patch.label.is_some() {
                update(conn, &one.id, patch)?;
            }
            order.push(now.id);
        }
        let stands: Vec<String> = cut::for_work(conn, work_id)?
            .into_iter()
            .map(|cut| cut.id)
            .collect();
        if stands != order {
            reorder(conn, work_id, &order)?;
        }
        cut::for_work(conn, work_id)
    })
}
