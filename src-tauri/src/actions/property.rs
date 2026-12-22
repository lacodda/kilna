//! A work's property changed as a package proposed it (v0.185, ADR 0105):
//! each through the edit a hand makes on the card, so an undo takes it back
//! like one.

use std::path::Path;

use rusqlite::Connection;

use crate::assistant::property::{PropertyChange, stretch};
use crate::assistant::proposal::PackagedCut;
use crate::cut::{CutPatch, NewCut};
use crate::error::{Error, Result};
use crate::trash::Entity;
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
        // Chosen where it is recorded; a picture of the folder nothing
        // records yet is recorded where it lies, as the card's own menu does.
        PropertyChange::Cover { becomes, .. } => {
            let recorded = crate::asset::for_work(conn, work_id)?
                .into_iter()
                .find(|asset| {
                    crate::folder::same_place(Path::new(&asset.path), Path::new(&becomes.path))
                });
            match recorded {
                Some(asset) if asset.kind == crate::asset::COVER => Ok(()),
                Some(asset) => super::asset::choose_cover(conn, &asset.id).map(|_| ()),
                None => {
                    let media = crate::state::media_dir_of(conn)?;
                    super::asset::choose_cover_file(conn, &media, work_id, &becomes.path)
                        .map(|_| ())
                }
            }
        }
        PropertyChange::Cut {
            id, was, becomes, ..
        } => {
            // Only what the change says: an end a person moved since stays
            // where they put it.
            let moved = |now: f64, then: f64| (now != then).then_some(now);
            super::cut::update(
                conn,
                &id,
                CutPatch {
                    starts_at: moved(becomes.starts_at, was.starts_at),
                    ends_at: moved(becomes.ends_at, was.ends_at),
                    label: (becomes.label != was.label).then_some(becomes.label),
                    ..CutPatch::default()
                },
            )
            .map(|_| ())
        }
        PropertyChange::File {
            becomes, duration, ..
        } => patch(WorkPatch {
            file: Some(Some(becomes)),
            meta: duration.map(|seconds| {
                [(
                    crate::scene::DURATION.to_owned(),
                    serde_json::json!(seconds),
                )]
                .into_iter()
                .collect()
            }),
            ..WorkPatch::default()
        }),
        PropertyChange::Source { becomes, cuts, .. } => {
            // Whatever it is made from now gives way: the person may have
            // linked it anew since this was proposed.
            let mut linked = false;
            for link in crate::link::sources(conn, work_id)? {
                if link.role != crate::link::DONOR {
                    continue;
                }
                if link.source_id == becomes.id {
                    linked = true;
                } else {
                    super::link::delete(conn, &link.id)?;
                }
            }
            if !linked {
                super::link::create(
                    conn,
                    crate::link::NewLink {
                        work_id: work_id.to_owned(),
                        source_id: becomes.id,
                        role: Some(crate::link::DONOR.to_owned()),
                        source_version_id: None,
                    },
                )?;
            }
            splice(conn, work_id, cuts)
        }
        PropertyChange::Cuts { becomes, .. } => splice(conn, work_id, becomes),
    }
}

/// The whole splice of a work, said anew (v0.250).
///
/// Place by place, as a storyboard replaced is: the stretch that stands there
/// and is of the same source is moved and keeps its id, one of another source
/// and one past the last go to the trash, and a place nobody stands on is a
/// new stretch. A splice made from scratch would be a stranger to whatever
/// pointed at its stretches.
fn splice(conn: &Connection, work_id: &str, becomes: Vec<PackagedCut>) -> Result<()> {
    let mut standing = crate::cut::for_work(conn, work_id)?.into_iter();
    let mut order = Vec::new();
    for said in becomes {
        let there = standing.next();
        match there {
            Some(there) if there.source_id == said.source_id => {
                if stretch(&there) != said {
                    super::cut::update(
                        conn,
                        &there.id,
                        CutPatch {
                            starts_at: Some(said.starts_at),
                            ends_at: Some(said.ends_at),
                            label: Some(said.label),
                            ..CutPatch::default()
                        },
                    )?;
                }
                order.push(there.id);
            }
            other => {
                if let Some(other) = other {
                    super::trash::discard(conn, Entity::Cut, &other.id)?;
                }
                let made = super::cut::create(
                    conn,
                    NewCut {
                        work_id: work_id.to_owned(),
                        source_id: said.source_id,
                        starts_at: said.starts_at,
                        ends_at: said.ends_at,
                        position: None,
                        label: said.label,
                    },
                )?;
                order.push(made.id);
            }
        }
    }
    for leftover in standing {
        super::trash::discard(conn, Entity::Cut, &leftover.id)?;
    }
    let stands: Vec<String> = crate::cut::for_work(conn, work_id)?
        .into_iter()
        .map(|cut| cut.id)
        .collect();
    if stands != order {
        super::cut::reorder(conn, work_id, &order)?;
    }
    Ok(())
}
