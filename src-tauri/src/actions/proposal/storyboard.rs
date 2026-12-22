//! A storyboard: scenes added, a board replaced, scenes revised in place.

use super::*;
use crate::actions;

/// What is wrong with a storyboard proposed for the chat's work.
pub(super) fn check(
    on: &On<'_>,
    scenes: &[PackagedScene],
    change: BoardChange,
) -> Result<Vec<Reason>> {
    let On {
        config, overrides, ..
    } = *on;
    let mut problems = Problems::default();
    let mut note = |outcome: Result<()>| problems.note(outcome);

    if overrides.nothing() {
        note(Err(Error::refused("proposal.nothingTaken")));
    }
    match on.work() {
        Ok(found) => {
            note(config.require_storyboard(&found.kind));
            if change == BoardChange::Revise {
                for (index, packaged) in scenes.iter().enumerate() {
                    if overrides.takes("scene", index) && packaged.position.is_none() {
                        note(Err(Error::refused("proposal.revisedSceneNeedsNumber")
                            .param("scene", index + 1)));
                    }
                }
            }
        }
        Err(cause) => note(Err(cause)),
    }
    Ok(problems.0)
}

/// The scenes the person took. A board replaced is one decision: a scene
/// left out of it would go to the trash with the old ones.
pub(super) fn taken(
    overrides: &Overrides,
    scenes: Vec<PackagedScene>,
    change: BoardChange,
) -> Vec<PackagedScene> {
    if change == BoardChange::Replace {
        scenes
    } else {
        overrides.only("scene", scenes)
    }
}

/// A proposed storyboard, written onto the board the way it says.
pub(super) fn keep(
    conn: &Connection,
    work_id: &str,
    scenes: Vec<PackagedScene>,
    change: BoardChange,
    outcome: &mut Outcome,
) -> Result<()> {
    match change {
        BoardChange::Replace => {
            // By number: the scene that already holds a number is rewritten in
            // place and keeps its id, what the new board does not number goes
            // to the trash, and a number nobody holds is a new row. A board
            // rebuilt from scratch would be a board whose every row is a
            // stranger to what pointed at it.
            let mut standing = scene::for_work(conn, work_id)?;
            for (index, packaged) in scenes.into_iter().enumerate() {
                let position = packaged.position.unwrap_or(index as i64 + 1);
                match standing.iter().position(|s| s.position == position) {
                    Some(at) => {
                        let existing = standing.remove(at);
                        outcome
                            .scenes
                            .push(rewrite_scene(conn, &existing.id, packaged, position)?);
                    }
                    None => {
                        outcome
                            .scenes
                            .push(add_scene(conn, work_id, packaged, Some(position))?)
                    }
                }
            }
            for leftover in standing {
                outcome.removed_scenes.push(actions::trash::discard(
                    conn,
                    Entity::Scene,
                    &leftover.id,
                )?);
            }
        }
        BoardChange::Revise => {
            // Only the numbers named, and only in what is said about them: the
            // rest of the board is not looked at. A number nobody holds is a
            // new row, as on a replaced board — a revision that adds scene 9
            // to a board of 8 is a revision, not a mistake.
            let standing = scene::for_work(conn, work_id)?;
            for packaged in scenes {
                let position = packaged
                    .position
                    .ok_or_else(|| Error::refused("proposal.revisedSceneNeedsNumber"))?;
                match standing.iter().find(|s| s.position == position) {
                    Some(existing) => {
                        outcome
                            .scenes
                            .push(revise_scene(conn, &existing.id, packaged)?)
                    }
                    None => {
                        outcome
                            .scenes
                            .push(add_scene(conn, work_id, packaged, Some(position))?)
                    }
                }
            }
        }
        BoardChange::Add => {
            for packaged in scenes {
                let position = packaged.position;
                outcome
                    .scenes
                    .push(add_scene(conn, work_id, packaged, position)?);
            }
        }
    }
    Ok(())
}

/// The row a packaged scene becomes, numbered as told or after the last.
pub(super) fn add_scene(
    conn: &Connection,
    work_id: &str,
    packaged: PackagedScene,
    position: Option<i64>,
) -> Result<String> {
    let created = actions::scene::create(
        conn,
        NewScene {
            work_id: work_id.to_owned(),
            position,
            section: packaged.section,
            starts_at: packaged.starts_at,
            ends_at: packaged.ends_at,
            shot_type: packaged.shot_type,
            layer: packaged.layer,
            description: Some(packaged.description),
            blocks: Some(packaged.blocks),
            bricks: packaged.cover_bricks,
            motion_bricks: packaged.motion_bricks,
            framing: None,
            staging: packaged.staging,
        },
    )?;
    Ok(created.id)
}

/// A scene rewritten whole by a replaced board: every field set, the blocks
/// as a set, so the log's `before` holds the row as it was and an undo puts
/// the whole row back.
fn rewrite_scene(
    conn: &Connection,
    id: &str,
    packaged: PackagedScene,
    position: i64,
) -> Result<String> {
    actions::scene::update(
        conn,
        id,
        ScenePatch {
            position: Some(position),
            section: Some(packaged.section),
            starts_at: Some(packaged.starts_at),
            ends_at: Some(packaged.ends_at),
            shot_type: Some(packaged.shot_type),
            layer: Some(packaged.layer),
            description: Some(packaged.description),
            blocks: Some(packaged.blocks),
            // A storyboard proposed whole says nothing about a scene's built
            // frame: the one the person set stays - nor of its bricks and
            // movements, unless it names them.
            framing: None,
            bricks: packaged.cover_bricks.map(Some),
            motion_bricks: packaged.motion_bricks,
            staging: packaged.staging,
        },
    )?;
    Ok(id.to_owned())
}

/// A scene revised in place: only what the proposal says about it changes.
/// A field left out is kept — a revision that brings the prompt blocks says
/// nothing about the seconds — and a block left out is kept too: the blocks
/// named are laid over the ones the scene holds, so an action aimed at one
/// block cannot delete the others (0.66). An emptied block is cleared.
fn revise_scene(conn: &Connection, id: &str, packaged: PackagedScene) -> Result<String> {
    let before = scene::get(conn, id)?;
    let blocks = (!packaged.blocks.is_empty()).then(|| {
        let mut merged = before
            .as_ref()
            .map(|scene| scene.blocks.clone())
            .unwrap_or_default();
        for (key, value) in packaged.blocks {
            let emptied = value.as_str().is_some_and(|text| text.trim().is_empty());
            if emptied {
                merged.remove(&key);
            } else {
                merged.insert(key, value);
            }
        }
        merged
    });
    actions::scene::update(
        conn,
        id,
        ScenePatch {
            position: None,
            section: packaged.section.map(Some),
            starts_at: packaged.starts_at.map(Some),
            ends_at: packaged.ends_at.map(Some),
            shot_type: packaged.shot_type.map(Some),
            layer: packaged.layer.map(Some),
            description: (!packaged.description.trim().is_empty()).then_some(packaged.description),
            blocks,
            framing: None,
            bricks: packaged.cover_bricks.map(Some),
            motion_bricks: packaged.motion_bricks,
            staging: packaged.staging,
        },
    )?;
    Ok(id.to_owned())
}
