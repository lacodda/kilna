//! What an answer says of the work its chat is on: a text, a score, a vibe.

use super::*;
use crate::actions;

/// Write the answer as a version of the work the chat is on.
pub(super) fn version(
    on: &On<'_>,
    body: &str,
    role: String,
    label: Option<String>,
    from: Option<String>,
    outcome: &mut Outcome,
) -> Result<()> {
    let On {
        conn,
        chat,
        overrides,
        ..
    } = *on;
    let work_id = on.work_id()?;
    let role = overrides.role.clone().unwrap_or(role);
    let read = about_version(conn, chat, &work_id);
    // Written from the version the agent named, or from the one the
    // chat was started on when the text lands in its role: a rewrite
    // of revision 2 is revision 2's child (ADR 0055). A text the
    // person moved to another role has no parent there - lineage
    // does not cross roles.
    let mut parent = None;
    for candidate in [from.as_deref(), read.as_deref()].into_iter().flatten() {
        if version::in_line(conn, &work_id, &role, candidate)? {
            parent = Some(candidate.to_owned());
            break;
        }
    }
    // A commentary is about the version its chat was started on: the
    // critique of revision 2 says so, and the versions tab shows it
    // beside revision 2 rather than beside whichever revision shares
    // its number. A rewrite in the same role is its child instead.
    let meta = read.filter(|_| parent.is_none()).map(|about| {
        let mut meta = Map::new();
        meta.insert("about".into(), Value::String(about));
        // And of a comparison, the other one (v1.38): it is about both.
        if let Some(against) = version_of(conn, chat.against_id.as_deref(), &work_id) {
            meta.insert("against".into(), Value::String(against));
        }
        // And the chat it was said in, to go on talking about it there.
        meta.insert("chat".into(), Value::String(chat.id.clone()));
        meta
    });
    let version = actions::version::create(
        conn,
        &work_id,
        NewVersion {
            role,
            body: body.to_owned(),
            label: overrides
                .label
                .clone()
                .or(label)
                .filter(|label| !label.trim().is_empty()),
            meta,
            // Not current unless the person said so: an answer worth
            // keeping is not yet an answer worth standing behind.
            make_current: overrides.make_current.unwrap_or(false),
            parent_version_id: parent,
            trial_id: None,
        },
    )?;
    outcome.versions.push(version.id);
    Ok(())
}

/// Write a score of the work the chat is on, and the vibe read with it.
pub(super) fn judgement(
    on: &On<'_>,
    axes: Map<String, Value>,
    note: Option<String>,
    vibe: Option<crate::work::Vibe>,
    client: Option<String>,
    outcome: &mut Outcome,
) -> Result<()> {
    let work_id = on.work_id()?;
    keep_vibe(on.conn, &work_id, vibe)?;
    // Tied to the version the chat is about, when it is about one: a score
    // judged revision 2 is a snapshot of revision 2.
    let version_id = about_version(on.conn, on.chat, &work_id);
    outcome.score = Some(score(
        on.conn,
        &work_id,
        version_id,
        Marks {
            axes,
            note,
            unknown: Vec::new(),
            missing: Vec::new(),
        },
        on.overrides.rater.clone().or(client),
    )?);
    Ok(())
}

/// The version a chat is about, when it still is: the one the action was
/// started on, if it belongs to this work and has not been deleted since.
/// Anything else binds to nothing, which the score reads as "the current
/// version" — the same answer a chat started from the overview gives.
fn about_version(conn: &Connection, chat: &Chat, work_id: &str) -> Option<String> {
    version_of(conn, chat.version_id.as_deref(), work_id)
}

/// The version of this work an id names, while there is one.
fn version_of(conn: &Connection, id: Option<&str>, work_id: &str) -> Option<String> {
    let found = version::get(conn, id?).ok()??;
    (found.work_id == work_id).then_some(found.id)
}

/// A proposed vibe, kept only where nobody has said one (FR-02): an answer
/// or an agent suggests what a work feels like, and the author's own word,
/// once said, is never written over by a suggestion. Written as the edit a
/// hand makes, so an undo takes it back with the rest of what was kept.
pub(super) fn keep_vibe(
    conn: &Connection,
    work_id: &str,
    vibe: Option<crate::work::Vibe>,
) -> Result<()> {
    let Some(vibe) = vibe.and_then(crate::work::Vibe::kept) else {
        return Ok(());
    };
    let found = work::get(conn, work_id)?.ok_or_else(|| Error::not_found("work", work_id))?;
    if found.vibe.is_some() {
        return Ok(());
    }
    actions::work::update(
        conn,
        work_id,
        WorkPatch {
            vibe: Some(Some(vibe)),
            ..WorkPatch::default()
        },
    )?;
    Ok(())
}

pub(super) fn score(
    conn: &Connection,
    work_id: &str,
    version_id: Option<String>,
    marks: Marks,
    rater: Option<String>,
) -> Result<String> {
    let created = actions::score::create(
        conn,
        work_id,
        NewScore {
            axes: marks.axes,
            version_id,
            note: marks.note,
            rater,
        },
    )?;
    Ok(created.id)
}
