//! Gestures on the trash: putting something in, taking it back out, and
//! letting it go for good. And undo, which takes the last gesture back.

use rusqlite::Connection;

use super::{BulkOutcome, Skipped, gesture};
use crate::error::Result;
use crate::journal::Record;
use crate::trash::{self, Entity};

/// Move something to the trash and write one line about it.
///
/// Every deletion in the application is this gesture with a different entity,
/// for the reason `announceDeleted` is one function in the window: several
/// near-copies are several chances for one of them to stop recording and
/// nobody to notice. Returns the trash entry, which is what an undo needs.
///
/// The label is read before the deletion, while there is still something to
/// read; which work it belonged to comes from the entry, which has just
/// snapshotted it.
pub fn discard(conn: &Connection, entity: Entity, id: &str) -> Result<String> {
    gesture(conn, "entity.discard", |act| {
        act.param("entity", entity.as_str());
        act.param("entityId", id);
        // Minted here so the entry a restore names is the same one after a
        // rebuild (ADR 0014).
        let minted = act.mint();
        // What a work was made from, read while its links still stand: they
        // go into the trash with it, and a song whose status was its clip's
        // has to be asked again once the clip is gone (v0.86).
        let sources = if entity == Entity::Work {
            crate::link::ancestors(act, id)?
        } else {
            Vec::new()
        };
        let entry_id = trash::discard_minted(act, entity, id, minted)?;
        for source in &sources {
            act.restate(source);
        }

        let described = trash::list(act, act.profile_id())?
            .into_iter()
            .find(|entry| entry.id == entry_id);

        // What the undo of it is said by: the work a part came from, or the
        // thing itself (v0.232).
        if let Some(entry) = described.as_ref() {
            act.param(
                "name",
                entry.origin.clone().unwrap_or_else(|| entry.label.clone()),
            );
        }

        // The key follows the entity — `score` deleted is `score.deleted` — so
        // the deletions cannot each invent their own wording, and the gate that
        // checks every recorded key has a sentence has one place to look.
        let mut record = Record::new(format!("{}.deleted", entity.as_str())).param(
            "label",
            described
                .as_ref()
                .map_or_else(|| id.to_owned(), |entry| entry.label.clone()),
        );
        // Filed under the work it came from, so the card's History tab shows
        // what was taken out of it — a deleted score is part of that work's
        // story.
        if let Some(origin) = described.as_ref().and_then(|entry| entry.origin.clone()) {
            record = record.param("origin", origin);
        }
        let behind = work_behind(act, entity, id);
        if let Some(work_id) = behind.clone() {
            record = record.about("work", work_id);
        }
        act.journal(record);

        // Deleting the last score, or the release that held the slot, changes
        // what the work's status should say. The work itself is exempt: it is
        // in the trash, and restating a row nobody can see would only make
        // noise.
        if entity != Entity::Work
            && let Some(work_id) = behind
        {
            act.restate(&work_id);
        }
        Ok(entry_id)
    })
}

/// The work a just-deleted child belonged to, read from the trash snapshot.
///
/// The live row is gone by now, so the snapshot is the only place left that
/// still knows.
fn work_behind(conn: &Connection, entity: Entity, entity_id: &str) -> Option<String> {
    match entity {
        Entity::Work => Some(entity_id.to_owned()),
        // Neither hangs off a work: a collection holds works, and a style is
        // the workspace's own dictionary.
        Entity::Collection | Entity::Style => None,
        _ => trash::snapshot_work_id(conn, entity, entity_id),
    }
}

/// Put a trashed entry back where it came from.
pub fn restore(conn: &Connection, id: &str) -> Result<()> {
    gesture(conn, "trash.restore", |act| {
        act.param("id", id);
        // What it was, read before the restore spends the entry.
        let described = trash::list(act, act.profile_id())?
            .into_iter()
            .find(|entry| entry.id == id);
        // What an undo puts back in the trash, and what it is said by
        // (v0.239): the entry itself is spent by the restore.
        if let Some(entry) = described.as_ref() {
            act.param("entity", entry.entity.as_str());
            act.param("entityId", entry.entity_id.clone());
            act.param(
                "name",
                entry.origin.clone().unwrap_or_else(|| entry.label.clone()),
            );
        }
        trash::restore(act, id)?;

        if let Some(entry) = described {
            let mut record = Record::new("trash.restored").param("label", entry.label);
            let behind = work_behind(act, entry.entity, &entry.entity_id);
            if let Some(work_id) = behind.clone() {
                record = record.about("work", work_id);
            }
            act.journal(record);

            // A restored score or release is a fact again, and the status has
            // to answer for it — including for a work that came back whole.
            if let Some(work_id) = behind {
                act.restate(&work_id);
            }
        }
        Ok(())
    })
}

/// Put several entries back as one gesture (v0.239).
///
/// A version whose work is in the trash cannot come back before it, so what
/// was refused is tried again for as long as something new has come back:
/// ticked together, they return together, whatever order they were ticked in.
pub fn restore_many(conn: &Connection, ids: &[String]) -> Result<BulkOutcome> {
    crate::db::unit::named(conn, "restoreMany", |conn| {
        let mut waiting = ids.to_vec();
        let mut changed = 0;
        loop {
            let mut skipped = Vec::new();
            for id in &waiting {
                match restore(conn, id) {
                    Ok(()) => changed += 1,
                    Err(cause) => skipped.push(Skipped {
                        id: id.clone(),
                        title: None,
                        reason: cause.reason(),
                    }),
                }
            }
            if skipped.is_empty() || skipped.len() == waiting.len() {
                return Ok(BulkOutcome { changed, skipped });
            }
            waiting = skipped.into_iter().map(|one| one.id).collect();
        }
    })
}

/// Drop several entries for good, as one gesture: how many are gone. An entry
/// that left with the work it hung off a moment ago is gone as well.
pub fn purge_many(conn: &Connection, ids: &[String]) -> Result<usize> {
    crate::db::unit::named(conn, "purgeMany", |conn| {
        for id in ids {
            if trash::entry_exists(conn, id)? {
                purge(conn, id)?;
            }
        }
        Ok(ids.len())
    })
}

/// Move several notes to the trash as one gesture: the entries an undo names.
pub fn discard_notes(conn: &Connection, ids: &[String]) -> Result<Vec<String>> {
    crate::db::unit::named(conn, "discardNotes", |conn| {
        ids.iter()
            .map(|id| discard(conn, Entity::Note, id))
            .collect()
    })
}

/// Drop one entry for good.
pub fn purge(conn: &Connection, id: &str) -> Result<()> {
    gesture(conn, "trash.purge", |act| {
        act.param("id", id);
        trash::purge(act, id)
    })
}

/// Empty the active profile's trash. Returns how many entries went.
pub fn empty(conn: &Connection) -> Result<usize> {
    gesture(conn, "trash.empty", |act| {
        trash::empty(act, act.profile_id())
    })
}

/// Take back the operation the offer names, and say so in the history.
///
/// The id travels back rather than being implied, so an offer read a moment
/// ago cannot silently reverse something newer — [`crate::undo::undo`]
/// refuses when they disagree, and records the undo as its own operation.
pub fn undo(conn: &Connection, operation: &str) -> Result<crate::undo::Undoable> {
    crate::db::unit::atomically(conn, |conn| {
        let taken = crate::undo::undo(conn, operation)?;
        note_it(conn, &taken, false);
        Ok(taken)
    })
}

/// Take back one change from the middle, and say so in the history (v1.9.3).
pub fn undo_change(conn: &Connection, operation: &str) -> Result<crate::undo::Undoable> {
    crate::db::unit::atomically(conn, |conn| {
        let taken = crate::undo::aside::undo(conn, operation)?;
        note_it(conn, &taken, false);
        Ok(taken)
    })
}

/// Do again what the last undo took back, and say so in the history (v1.9.3).
pub fn redo(conn: &Connection, operation: &str) -> Result<crate::undo::Undoable> {
    crate::db::unit::atomically(conn, |conn| {
        let done = crate::undo::again::again(conn, operation)?;
        note_it(conn, &done, true);
        Ok(done)
    })
}

/// The history's line of an undo, or of what was done again.
fn note_it(conn: &Connection, gesture: &crate::undo::Undoable, again: bool) {
    let Ok(profile_id) = super::active_profile_id(conn) else {
        return;
    };
    let name = gesture.params.get("name").and_then(|name| name.as_str());
    let line = match (name.filter(|name| !name.is_empty()), again) {
        (Some(name), false) => Record::new("undo.doneAbout").param("name", name.to_owned()),
        (None, false) => Record::new("undo.done"),
        (Some(name), true) => Record::new("undo.againAbout").param("name", name.to_owned()),
        (None, true) => Record::new("undo.again"),
    };
    crate::journal::record(
        conn,
        &profile_id,
        line.param("action", gesture.action.clone()),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{fixtures, operation};

    /// A purge that rolls back with the gesture around it leaves the file on
    /// disk: the file goes only once the purge is committed.
    #[test]
    fn a_purge_rolled_back_keeps_the_file() {
        let (conn, profile_id, media) = fixtures::workspace_with_media();
        let work = fixtures::song(&conn, &profile_id, "Harbour lights");
        let file = fixtures::file(media.path(), "cover.png");
        let attached = crate::asset::attach(
            &conn,
            &profile_id,
            media.path(),
            &file,
            crate::asset::NewAsset {
                work_id: Some(work.id.clone()),
                ..Default::default()
            },
        )
        .unwrap();
        let entry = discard(&conn, Entity::Work, &work.id).unwrap();
        let copied = std::path::PathBuf::from(&attached.path);
        assert!(copied.exists());

        let failed = crate::db::unit::atomically(&conn, |c| {
            purge(c, &entry)?;
            Err::<(), _>(crate::Error::Internal("the larger gesture failed".into()))
        });
        assert!(failed.is_err());
        assert!(
            copied.exists(),
            "the file outlived the purge that never happened"
        );

        purge(&conn, &entry).unwrap();
        assert!(!copied.exists(), "a committed purge lets the file go");
    }

    /// Ticked together, a work and a version thrown away before it come back
    /// together, the version named first: alone it is refused.
    #[test]
    fn a_batch_comes_back_whatever_its_order() {
        let (conn, profile_id) = fixtures::workspace();
        let song = fixtures::song(&conn, &profile_id, "Harbour lights").id;
        let draft = fixtures::version(&conn, &song, "lyrics", "one line").id;
        let part = discard(&conn, Entity::Version, &draft).unwrap();
        let whole = discard(&conn, Entity::Work, &song).unwrap();
        assert!(restore(&conn, &part).is_err());

        let done = restore_many(&conn, &[part, whole, "nobody".into()]).unwrap();
        assert_eq!(done.changed, 2);
        assert_eq!(done.skipped.len(), 1);
        assert!(crate::work::get(&conn, &song).unwrap().is_some());
        assert!(trash::list(&conn, &profile_id).unwrap().is_empty());
    }

    /// A work dropped for good takes what hung off it along, and a batch that
    /// named both is not stopped by the second being gone.
    #[test]
    fn a_batch_dropped_for_good_survives_what_left_with_its_work() {
        let (conn, profile_id) = fixtures::workspace();
        let song = fixtures::song(&conn, &profile_id, "Harbour lights").id;
        let draft = fixtures::version(&conn, &song, "lyrics", "one line").id;
        let part = discard(&conn, Entity::Version, &draft).unwrap();
        let whole = discard(&conn, Entity::Work, &song).unwrap();
        assert_eq!(purge_many(&conn, &[whole, part]).unwrap(), 2);
        assert!(trash::list(&conn, &profile_id).unwrap().is_empty());
    }

    #[test]
    fn an_undo_is_one_operation_and_one_line() {
        let (conn, profile_id) = fixtures::workspace();
        let work = super::super::work::create(
            &conn,
            crate::work::NewWork {
                kind: "song".into(),
                title: "Harbour lights".into(),
                ..Default::default()
            },
        )
        .unwrap();
        let offer = crate::undo::last(&conn).unwrap().unwrap();

        undo(&conn, &offer.operation_id).unwrap();

        assert!(crate::work::get(&conn, &work.id).unwrap().is_none());
        let written = operation::latest(&conn, 1).unwrap().remove(0);
        assert_eq!(written.kind, "undo.work.create");
        assert!(
            crate::journal::list(&conn, &profile_id)
                .unwrap()
                .iter()
                .any(|entry| entry.action == "undo.doneAbout"
                    && entry.params["name"] == "Harbour lights")
        );
    }
}
