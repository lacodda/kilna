//! A work's property changed as a package proposed it (v0.185, ADR 0105):
//! each through the edit a hand makes on the card, so an undo takes it back
//! like one.

use rusqlite::Connection;

use crate::assistant::property::PropertyChange;
use crate::error::{Error, Result};
use crate::work::{self, WorkPatch, version};

/// Write one change to a work. Marks and tags are read as they stand now and
/// changed by what the change raises and lowers, so a mark set since it was
/// proposed is not taken back with it.
pub(super) fn keep(conn: &Connection, work_id: &str, change: PropertyChange) -> Result<()> {
    let found = work::get(conn, work_id)?.ok_or_else(|| Error::not_found("work", work_id))?;
    let patch = |patch: WorkPatch| super::work::update(conn, work_id, patch).map(|_| ());
    match change {
        PropertyChange::Title { becomes, .. } => patch(WorkPatch {
            title: Some(becomes.trim().to_owned()),
            ..WorkPatch::default()
        }),
        PropertyChange::Marks { add, remove, .. } => {
            let mut marks: Vec<String> = found
                .marks
                .into_iter()
                .filter(|key| !remove.contains(key))
                .collect();
            for key in add {
                if !marks.contains(&key) {
                    marks.push(key);
                }
            }
            patch(WorkPatch {
                marks: Some(marks),
                ..WorkPatch::default()
            })
        }
        PropertyChange::Tags { add, remove, .. } => {
            let fold = crate::search::fold;
            let mut tags: Vec<String> = found
                .tags
                .into_iter()
                .filter(|own| !remove.iter().any(|tag| fold(tag) == fold(own)))
                .collect();
            for tag in add {
                if !tags.iter().any(|own| fold(own) == fold(&tag)) {
                    tags.push(tag);
                }
            }
            patch(WorkPatch {
                tags: Some(tags),
                ..WorkPatch::default()
            })
        }
        PropertyChange::Stage { becomes, .. } => patch(WorkPatch {
            stage: Some(Some(becomes)),
            ..WorkPatch::default()
        }),
        PropertyChange::Vibe { becomes, .. } => patch(WorkPatch {
            vibe: Some(Some(becomes)),
            ..WorkPatch::default()
        }),
        PropertyChange::Star { becomes, .. } => patch(WorkPatch {
            bookmarked: Some(becomes),
            ..WorkPatch::default()
        }),
        PropertyChange::Status {
            becomes: Some(key), ..
        } => patch(WorkPatch {
            status: Some(key),
            ..WorkPatch::default()
        }),
        PropertyChange::Status { becomes: None, .. } => {
            if found.status_pinned_at.is_some() {
                super::work::unpin_status(conn, work_id)?;
            }
            Ok(())
        }
        PropertyChange::Tier {
            becomes: Some(pinned),
            ..
        } => super::work::pin_tier(conn, work_id, &pinned.tier, &pinned.reason).map(|_| ()),
        PropertyChange::Tier { becomes: None, .. } => {
            if found.tier_pinned.is_some() {
                super::work::unpin_tier(conn, work_id)?;
            }
            Ok(())
        }
        PropertyChange::Collection {
            becomes: Some(named),
            ..
        } => {
            if found.collection_id.as_deref() != Some(named.id.as_str()) {
                super::collection::add(conn, &named.id, &[work_id.to_owned()])?;
            }
            Ok(())
        }
        PropertyChange::Collection { becomes: None, .. } => {
            if let Some(from) = found.collection_id {
                let rest: Vec<String> = crate::collection::members(conn, &from)?
                    .into_iter()
                    .filter(|id| id != work_id)
                    .collect();
                super::collection::set_contents(conn, &from, &rest)?;
            }
            Ok(())
        }
        PropertyChange::Plan {
            becomes: Some(day), ..
        } => super::work_plan::plan(
            conn,
            crate::work_plan::NewWorkPlan {
                work_id: work_id.to_owned(),
                scheduled_at: day,
                note: None,
            },
        )
        .map(|_| ()),
        PropertyChange::Plan { becomes: None, .. } => {
            if let Some(slot) = crate::work_plan::of_work(conn, work_id)? {
                super::work_plan::delete(conn, &slot.id)?;
            }
            Ok(())
        }
        PropertyChange::Current { role, becomes, .. } => {
            if version::is_draft(conn, work_id, &role)? {
                super::work::set_current_version(conn, work_id, &becomes.id).map(|_| ())
            } else {
                super::version::set_main(conn, work_id, &becomes.id).map(|_| ())
            }
        }
    }
}
