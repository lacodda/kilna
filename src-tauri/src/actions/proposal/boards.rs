//! What goes on a board of a work: ideas for its cover, trials of a lab,
//! cards of its conception.

use super::*;
use crate::actions;

/// What is wrong with ideas proposed for a board.
pub(super) fn check_ideas(on: &On<'_>, work_id: &str, ideas: &[Idea]) -> Result<Vec<Reason>> {
    let On {
        conn,
        config,
        chat,
        overrides,
    } = *on;
    let mut problems = Problems::default();
    let mut note = |outcome: Result<()>| problems.note(outcome);

    match work::get(conn, work_id)? {
        None => note(Err(Error::not_found("work", work_id))),
        Some(found) => {
            if !config.vocabulary(&found.kind).cover {
                note(Err(
                    Error::refused("idea.noCover").param("title", found.title.clone())
                ));
            }
            if overrides.nothing() || ideas.is_empty() {
                note(Err(Error::refused("proposal.nothingTaken")));
            }
            // What a brick deleted since the answer came would make of an
            // idea is said before any idea lands.
            for (index, idea) in ideas.iter().enumerate() {
                if overrides.takes("idea", index) {
                    note(crate::cover::check(conn, &chat.profile_id, &idea.concept));
                }
            }
        }
    }
    Ok(problems.0)
}

/// Put the ideas the person kept on their board.
pub(super) fn keep_ideas(
    on: &On<'_>,
    work_id: String,
    ideas: Vec<Idea>,
    outcome: &mut Outcome,
) -> Result<()> {
    let On {
        conn, overrides, ..
    } = *on;
    for (index, idea) in ideas.into_iter().enumerate() {
        if !overrides.takes("idea", index) {
            continue;
        }
        let made = actions::idea::create(conn, proposed_idea(&work_id, idea, &outcome.message_id))?;
        outcome.ideas.push(made.id);
    }
    outcome.work_id = Some(work_id);
    Ok(())
}

/// What is wrong with trials proposed for a board.
pub(super) fn check_trials(on: &On<'_>, work_id: &str, trials: &[Trial]) -> Result<Vec<Reason>> {
    let On {
        conn,
        config,
        overrides,
        ..
    } = *on;
    let mut problems = Problems::default();
    let mut note = |outcome: Result<()>| problems.note(outcome);

    match work::get(conn, work_id)? {
        None => note(Err(Error::not_found("work", work_id))),
        Some(found) => {
            if config.lab(&found.kind).is_none() {
                note(Err(
                    Error::refused("trial.noLab").param("title", found.title.clone())
                ));
            }
            if overrides.nothing() || trials.is_empty() {
                note(Err(Error::refused("proposal.nothingTaken")));
            }
        }
    }
    Ok(problems.0)
}

/// Put the trials the person kept on their board.
pub(super) fn keep_trials(
    on: &On<'_>,
    work_id: String,
    trials: Vec<Trial>,
    outcome: &mut Outcome,
) -> Result<()> {
    let On {
        conn, overrides, ..
    } = *on;
    outcome.trials = actions::trial::put(conn, &work_id, trials, |index| {
        overrides.takes("trial", index)
    })?;
    outcome.work_id = Some(work_id);
    Ok(())
}

/// What is wrong with cards proposed for a board.
pub(super) fn check_cards(
    on: &On<'_>,
    work_id: &str,
    board: &str,
    cards: &[Card],
) -> Result<Vec<Reason>> {
    let On {
        conn,
        config,
        overrides,
        ..
    } = *on;
    let mut problems = Problems::default();
    let mut note = |outcome: Result<()>| problems.note(outcome);

    match work::get(conn, work_id)? {
        None => note(Err(Error::not_found("work", work_id))),
        Some(found) => {
            // A board the kind no longer lays out, or a kind of card it no
            // longer holds since the answer came, is said before any card
            // lands.
            match config.require_board(&found.kind, board) {
                Err(refused) => note(Err(refused)),
                Ok(laid) => {
                    for (index, card) in cards.iter().enumerate() {
                        if overrides.takes("card", index) && laid.card(&card.kind).is_none() {
                            note(Err(Error::refused("board.notAKind")
                                .param("kind", card.kind.clone())
                                .param("board", laid.label.as_str())));
                        }
                    }
                }
            }
            if overrides.nothing() || cards.is_empty() {
                note(Err(Error::refused("proposal.nothingTaken")));
            }
        }
    }
    Ok(problems.0)
}

/// Put the cards the person kept on their board.
pub(super) fn keep_cards(
    on: &On<'_>,
    work_id: String,
    board: &str,
    cards: Vec<Card>,
    outcome: &mut Outcome,
) -> Result<()> {
    let On {
        conn, overrides, ..
    } = *on;
    for (index, card) in cards.into_iter().enumerate() {
        if !overrides.takes("card", index) {
            continue;
        }
        let made = actions::board::put(conn, &work_id, board, card)?;
        outcome.board_cards.push(made.id);
    }
    outcome.work_id = Some(work_id);
    Ok(())
}

/// An idea of a proposal as it goes on the board (v0.200): starred when the
/// assistant stood behind it - the person's own star, which they take back
/// as any other - and marked with the proposal it came with, so the board
/// can show the newest ideas apart from the ones already there.
pub(super) fn proposed_idea(
    work_id: &str,
    idea: crate::cover::idea::Packaged,
    message_id: &str,
) -> crate::cover::idea::NewIdea {
    crate::cover::idea::NewIdea {
        work_id: work_id.to_owned(),
        source: idea.source,
        from_work_id: None,
        angle: idea.angle,
        headline: idea.headline,
        concept: idea.concept,
        verdict: idea.starred.then_some(crate::cover::idea::Verdict::Star),
        proposal_message_id: Some(message_id.to_owned()),
    }
}
