//! A package: a whole work, or changes to one (ADR 0016).

use super::*;
use crate::actions;

/// What is wrong with a package, all of it: against the work it is for, or
/// against the kind the new work is to be.
pub(super) fn check(on: &On<'_>, package: &WorkPackage) -> Result<Vec<Reason>> {
    let On {
        conn,
        config,
        chat,
        overrides,
    } = *on;
    let mut problems = Problems::default();
    let mut note = |outcome: Result<()>| problems.note(outcome);

    let WorkPackage {
        title,
        work_kind,
        versions,
        scenes,
        releases,
        trials,
        boards,
        properties,
        from,
        cuts,
        ideas,
        ..
    } = &only_taken(overrides, package.clone());
    if overrides.nothing() && chat.work_id.is_some() {
        note(Err(Error::refused("proposal.nothingTaken")));
    }
    // What it changes about the work, read again against the profile
    // as it stands now (v0.185); a work the package makes, against
    // the work as it will stand when made (v0.186).
    if !properties.is_empty() {
        let standing = match &chat.work_id {
            Some(_) => on.work().ok(),
            None => Some(crate::work::unmade(
                config,
                &chat.profile_id,
                work_kind.as_deref().unwrap_or_default(),
                title.as_deref().unwrap_or_default(),
            )),
        };
        if let Some(standing) = standing {
            for (index, change) in properties.iter().enumerate() {
                if overrides.takes("property", index) {
                    note(crate::assistant::property::check(
                        conn, config, &standing, change,
                    ));
                }
            }
        }
    }
    // What a new work is made from is still there to make it from,
    // in this space (v0.186).
    if let Some(from) = from {
        match &chat.work_id {
            Some(_) => note(Err(Error::refused("proposal.fromNeedsNewWork"))),
            None => {
                match work::get(conn, &from.work_id)? {
                    Some(source) if source.profile_id == chat.profile_id => {}
                    _ => note(Err(Error::refused("proposal.sourceGone")
                        .param("title", from.work_title.clone()))),
                }
            }
        }
    }
    // Each stretch is of a work this one is made from, and within
    // it as far as its length is known.
    if !cuts.is_empty() {
        let sources: Vec<String> = match (&chat.work_id, from) {
            (None, Some(from)) => vec![from.work_id.clone()],
            (None, None) => Vec::new(),
            (Some(work_id), _) => crate::link::sources(conn, work_id)?
                .into_iter()
                .map(|link| link.source_id)
                .collect(),
        };
        for packaged in cuts {
            note(crate::assistant::property::check_stretch(
                conn, &sources, packaged,
            ));
        }
    }
    // A package on a work adds to it; one in a chat on nothing is a
    // new work and has to say what it is - its title, unless it is
    // made from another and takes the title its kind gives it.
    let kind = match &chat.work_id {
        Some(_) => match on.work() {
            Ok(found) => Some(found.kind),
            Err(cause) => {
                note(Err(cause));
                None
            }
        },
        None => {
            if from.is_none() && title.as_deref().is_none_or(|title| title.trim().is_empty()) {
                note(Err(Error::refused("proposal.newWorkNeedsTitle")));
            }
            match work_kind.as_deref().filter(|kind| !kind.trim().is_empty()) {
                Some(kind) => Some(kind.to_owned()),
                None => {
                    note(Err(Error::refused("proposal.newWorkNeedsKind")));
                    None
                }
            }
        }
    };
    if let Some(kind) = kind {
        match config.require_kind(&kind) {
            Ok(_) => {
                for packaged in versions {
                    note(config.require_role(&kind, &packaged.role));
                }
                if !scenes.is_empty() {
                    note(config.require_storyboard(&kind));
                }
                for packaged in releases {
                    note(config.require_release_kind(&kind, &packaged.kind));
                }
                release::check_planned(on, title.as_deref(), releases, &mut note)?;
                if !ideas.is_empty() && !config.vocabulary(&kind).cover {
                    note(Err(
                        Error::refused("proposal.noCover").param("kind", kind.clone())
                    ));
                }
                if !trials.is_empty() && config.lab(&kind).is_none() {
                    note(Err(
                        Error::refused("trial.noLabKind").param("kind", kind.clone())
                    ));
                }
                // Cards land only on a board the kind lays out, and in
                // a kind of card it still holds.
                for packaged in boards {
                    match config.require_board(&kind, &packaged.board) {
                        Err(refused) => note(Err(refused)),
                        Ok(laid) => {
                            for card in &packaged.cards {
                                if laid.card(&card.kind).is_none() {
                                    note(Err(Error::refused("board.notAKind")
                                        .param("kind", card.kind.clone())
                                        .param("board", laid.label.as_str())));
                                }
                            }
                        }
                    }
                }
            }
            Err(cause) => note(Err(cause)),
        }
    }
    Ok(problems.0)
}

/// The package without what the person left out. Its properties and trials
/// stay whole: those are kept by their place in the list, which what was kept
/// is told by and a trial names the one it varies by.
fn only_taken(overrides: &Overrides, package: WorkPackage) -> WorkPackage {
    let mut package = package;
    package
        .fields
        .retain(|key, _| overrides.takes_key(&format!("field:{key}")));
    package.vibe = package.vibe.filter(|_| overrides.takes_key("vibe"));
    package.score = package.score.filter(|_| overrides.takes_key("score"));
    package.versions = overrides.only("version", package.versions);
    package.notes = overrides.only("note", package.notes);
    package.scenes = overrides.only("scene", package.scenes);
    package.releases = overrides.only("release", package.releases);
    package.cuts = overrides.only("cut", package.cuts);
    package.ideas = overrides.only("idea", package.ideas);
    package.bank = overrides.only("bank", package.bank);
    for (at, board) in package.boards.iter_mut().enumerate() {
        board.cards = overrides.only(&format!("board:{at}"), std::mem::take(&mut board.cards));
    }
    package.boards.retain(|board| !board.cards.is_empty());
    package
}

/// Make the work a package holds, or write the package onto the one it is
/// for.
pub(super) fn keep(
    on: &On<'_>,
    package: WorkPackage,
    client: Option<String>,
    outcome: &mut Outcome,
) -> Result<()> {
    let On {
        conn,
        config,
        chat,
        overrides,
    } = *on;
    let WorkPackage {
        title,
        work_kind,
        fields,
        versions,
        score: marks,
        notes,
        scenes,
        releases,
        trials,
        boards,
        vibe,
        bank,
        properties,
        from,
        cuts,
        ideas,
        ..
    } = only_taken(overrides, package);
    let mut releases = releases;
    let (work_id, kind, fresh) = match (&chat.work_id, from) {
        (Some(id), _) => {
            let found = work::get(conn, id)?.ok_or_else(|| Error::not_found("work", id))?;
            (found.id, found.kind, false)
        }
        // An experiment as the card's gesture starts one (v1.37): linked by
        // the lab to the work it reworks, whose text is its first trial, in
        // the series the proposed ones open with.
        (None, Some(from)) if from.role == crate::link::LAB => {
            let kind = work_kind.unwrap_or_default();
            let series = trials.first().map_or("", |trial| trial.series.as_str());
            let (made, _) = actions::trial::experiment_as(
                conn,
                &from.work_id,
                Some(&kind),
                title.as_deref().unwrap_or_default(),
                series,
            )?;
            if !fields.is_empty() {
                outcome.fields = fields.keys().cloned().collect();
                actions::work::update(
                    conn,
                    &made.id,
                    WorkPatch {
                        meta: Some(fields.clone()),
                        ..WorkPatch::default()
                    },
                )?;
            }
            (made.id, kind, true)
        }
        // Made from another as the card's *Make … from this* makes
        // it (v0.186): the fields its kind shares, the numbered title
        // unless one is given, the link, and the release its kind
        // goes out through - filled by the package's first release
        // rather than planning a second (a work has one, ADR 0051).
        (None, Some(from)) => {
            let kind = work_kind.unwrap_or_default();
            let door = releases.first().map(|packaged| packaged.kind.clone());
            let made = actions::work::derive_as(
                conn,
                &from.work_id,
                &kind,
                title.as_deref(),
                None,
                door.as_deref(),
                Some(&from.role),
            )?;
            if let Some(release_id) = made.release_id {
                if !releases.is_empty() {
                    release::fill(conn, &release_id, releases.remove(0))?;
                }
                outcome.releases.push(release_id);
            }
            if !fields.is_empty() {
                outcome.fields = fields.keys().cloned().collect();
                actions::work::update(
                    conn,
                    &made.work.id,
                    WorkPatch {
                        meta: Some(fields.clone()),
                        ..WorkPatch::default()
                    },
                )?;
            }
            (made.work.id, kind, true)
        }
        (None, None) => {
            let kind = work_kind.unwrap_or_default();
            let created = actions::work::create(
                conn,
                NewWork {
                    kind: kind.clone(),
                    title: title.unwrap_or_default().trim().to_owned(),
                    meta: Some(fields.clone()),
                    ..NewWork::default()
                },
            )?;
            outcome.fields = fields.keys().cloned().collect();
            (created.id, kind, true)
        }
    };

    text::keep_vibe(conn, &work_id, vibe.map(|vibe| *vibe))?;

    if !fresh && !fields.is_empty() {
        outcome.fields = fields.keys().cloned().collect();
        // Only the fields the package names: the patch merges them
        // into the work's by key, and its undo takes back these and
        // no others.
        actions::work::update(
            conn,
            &work_id,
            WorkPatch {
                meta: Some(fields),
                ..WorkPatch::default()
            },
        )?;
    }

    // A work has one current version, and the score judges it. On a
    // new work it is the package's version in the vocabulary's first
    // role — the lyrics, not the style prompt — or its first version
    // when no role matches; the rest are read as the newest of their
    // role, as the card reads them. On a work that has versions, a
    // package's wait beside the current one like any proposal's.
    let leading = fresh
        .then(|| {
            config
                .vocabulary(&kind)
                .version_roles
                .iter()
                .find_map(|role| versions.iter().position(|v| v.role == role.key))
                .or(if versions.is_empty() { None } else { Some(0) })
        })
        .flatten();
    for (index, packaged) in versions.into_iter().enumerate() {
        // The version it was written from, while that is still a
        // version of this work in this role (ADR 0055); a new work
        // has none to name.
        let parent = match packaged.from {
            Some(from) if version::in_line(conn, &work_id, &packaged.role, &from)? => Some(from),
            _ => None,
        };
        let created = actions::version::create(
            conn,
            &work_id,
            NewVersion {
                role: packaged.role,
                body: packaged.body,
                label: packaged.label,
                meta: None,
                make_current: leading == Some(index),
                parent_version_id: parent,
                trial_id: None,
            },
        )?;
        outcome.versions.push(created.id);
    }
    if let Some(marks) = marks {
        outcome.score = Some(text::score(conn, &work_id, None, marks, client)?);
    }
    for packaged in notes {
        outcome
            .notes
            .push(notes::note(conn, Some(&work_id), packaged)?);
    }
    // A package adds its scenes after the last; replacing a board
    // is the scenes proposal's own decision, not a package's.
    for packaged in scenes {
        let position = packaged.position;
        outcome
            .scenes
            .push(storyboard::add_scene(conn, &work_id, packaged, position)?);
    }
    // Last, because a release is about the finished thing: the
    // versions it requires and the board it describes have to be on
    // the work before it makes sense to plan shipping it.
    for packaged in releases {
        outcome
            .releases
            .push(release::put(conn, &work_id, packaged)?);
    }
    // A new work cut from another is rendered next, and its folder waits for
    // the file (v1.23). On disk only once the rows are there for good.
    if fresh && !cuts.is_empty() {
        let made = work_id.clone();
        crate::db::unit::after_commit(conn, move |conn| {
            // Best effort: the short is made whether or not its folder is.
            let _ = crate::folder::ensure_for_render(conn, &made);
        });
    }
    // The stretches it is cut from, after the last it has (v0.186).
    for packaged in cuts {
        let made = actions::cut::create(
            conn,
            crate::cut::NewCut {
                work_id: work_id.clone(),
                source_id: packaged.source_id,
                starts_at: packaged.starts_at,
                ends_at: packaged.ends_at,
                position: None,
                label: packaged.label,
            },
        )?;
        outcome.cuts.push(made.id);
    }
    // Ideas for its cover, on its board as the cover's own would be.
    for idea in ideas {
        let made = actions::idea::create(
            conn,
            boards::proposed_idea(&work_id, idea, &outcome.message_id),
        )?;
        outcome.ideas.push(made.id);
    }
    // After the releases: the day an item is used on is the day the
    // package books, when it books one.
    let taken: Vec<String> = bank.into_iter().map(|item| item.fact_id).collect();
    outcome
        .facts
        .extend(actions::canon::take_bank_items(conn, &work_id, &taken)?);
    if !trials.is_empty() {
        outcome
            .trials
            .extend(actions::trial::put(conn, &work_id, trials, |index| {
                overrides.takes("trial", index)
            })?);
    }
    // The boards of its conception: a song arrives with its research.
    for packaged in boards {
        for card in packaged.cards {
            let made = actions::board::put(conn, &work_id, &packaged.board, card)?;
            outcome.board_cards.push(made.id);
        }
    }
    // What it changes about the work (v0.185): the ones the person
    // kept, each the edit a hand makes on the card.
    for (index, change) in properties.into_iter().enumerate() {
        if !overrides.takes("property", index) {
            continue;
        }
        actions::property::keep(conn, &work_id, change)?;
        outcome
            .properties
            .push(u32::try_from(index).unwrap_or(u32::MAX));
    }
    outcome.created_work = fresh;
    outcome.work_id = Some(work_id);
    Ok(())
}
