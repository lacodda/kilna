//! Notes: one that is the answer itself, several at once, and the ones a
//! package brings.

use super::*;
use crate::actions;

/// A kind a proposed note may be: one of the profile's, and not a card of the
/// canon - a card is proposed through the canon, with its facts.
pub(super) fn plain_note_kind(config: &ProfileConfig, kind: &str) -> Result<()> {
    match config.note_kind(kind) {
        Some(found) if !found.is_card() => Ok(()),
        _ => Err(Error::refused("proposal.unknownNoteKind").param("kind", kind)),
    }
}

/// What is wrong with notes proposed together: a kind the profile lacks, a
/// note or a work gone since.
pub(super) fn check(on: &On<'_>, notes: &[ProposedNote]) -> Result<Vec<Reason>> {
    let On {
        conn,
        config,
        overrides,
        ..
    } = *on;
    let mut problems = Problems::default();
    let mut note = |outcome: Result<()>| problems.note(outcome);

    for (index, one) in notes.iter().enumerate() {
        if !overrides.takes("note", index) {
            continue;
        }
        if let Some(kind) = &one.kind {
            note(plain_note_kind(config, kind));
        }
        // A work to move to that has gone since it was proposed.
        if let Some(work_id) = &one.to_work_id
            && crate::work::get(conn, work_id)?.is_none()
        {
            note(Err(Error::not_found("work", work_id)));
        }
        // A note to change that has gone since it was proposed.
        if let Some(id) = &one.note
            && crate::note::get(conn, id)?.is_none()
        {
            note(Err(Error::refused("proposal.noteGone").param(
                "title",
                one.before
                    .as_ref()
                    .and_then(|before| before.title.clone())
                    .unwrap_or_else(|| id.clone()),
            )));
        }
    }
    Ok(problems.0)
}

/// Write the one note an answer is.
pub(super) fn keep_one(
    on: &On<'_>,
    packaged: PackagedNote,
    shelf: Option<String>,
    outcome: &mut Outcome,
) -> Result<()> {
    let On { conn, chat, .. } = *on;
    let made = note(conn, chat.work_id.as_deref(), packaged)?;
    shelve(conn, shelf.as_deref(), &made)?;
    outcome.notes.push(made);
    Ok(())
}

/// Write the notes the person kept: new ones, and changes of ones there.
pub(super) fn keep(on: &On<'_>, notes: Vec<ProposedNote>, outcome: &mut Outcome) -> Result<()> {
    let On {
        conn,
        chat,
        overrides,
        ..
    } = *on;
    for (index, one) in notes.into_iter().enumerate() {
        if !overrides.takes("note", index) {
            continue;
        }
        let said = |text: Option<String>| text.filter(|text| !text.trim().is_empty());
        let id = match one.note {
            // A change: only what the proposal says, the rest of the
            // note as it is.
            Some(id) => {
                // Another kind, another work or none (v0.171): said
                // only where it differs from what the note is.
                let now = crate::note::get(conn, &id)?;
                let kind = one
                    .kind
                    .filter(|kind| now.as_ref().is_some_and(|now| now.kind != *kind));
                let home = if one.off_work {
                    Some(None)
                } else {
                    one.to_work_id.map(Some)
                }
                .filter(|home| now.as_ref().is_some_and(|now| now.work_id != *home));
                let patch = crate::note::NotePatch {
                    title: said(one.title).map(Some),
                    body: Some(one.body).filter(|body| !body.trim().is_empty()),
                    attribution: said(one.attribution).map(Some),
                    tags: Some(one.tags).filter(|tags| !tags.is_empty()),
                    layer: one.layer,
                    kind,
                    work_id: home,
                    ..crate::note::NotePatch::default()
                };
                actions::note::update(conn, &id, patch)?.id
            }
            None => {
                actions::note::create(
                    conn,
                    NewNote {
                        body: one.body,
                        kind: one.kind,
                        attribution: said(one.attribution),
                        title: said(one.title),
                        work_id: chat.work_id.clone(),
                        tags: one.tags,
                        layer: one.layer,
                        origin_work_id: one.origin_work_id,
                        ..Default::default()
                    },
                )?
                .id
            }
        };
        shelve(conn, one.shelf.as_deref(), &id)?;
        outcome.notes.push(id);
    }
    Ok(())
}

/// Put a phrase on the shelf of that name, made when there is none.
fn shelve(conn: &Connection, shelf: Option<&str>, note_id: &str) -> Result<()> {
    let Some(name) = shelf.filter(|name| !name.trim().is_empty()) else {
        return Ok(());
    };
    let profile_id = actions::active_profile_id(conn)?;
    let found = match crate::shelf::find(conn, &profile_id, crate::shelf::Holds::Phrases, name)? {
        Some(found) => found,
        None => actions::shelf::create(conn, crate::shelf::Holds::Phrases, name)?,
    };
    actions::shelf::add(conn, &found.id, note_id)?;
    Ok(())
}

pub(super) fn note(
    conn: &Connection,
    work_id: Option<&str>,
    packaged: PackagedNote,
) -> Result<String> {
    let created = actions::note::create(
        conn,
        NewNote {
            body: packaged.body,
            kind: packaged.kind,
            attribution: packaged.attribution,
            title: packaged.title.filter(|title| !title.trim().is_empty()),
            work_id: work_id.map(str::to_owned),
            tags: Vec::new(),
            ..Default::default()
        },
    )?;
    Ok(created.id)
}
