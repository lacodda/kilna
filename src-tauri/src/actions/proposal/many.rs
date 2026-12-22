//! What touches many works at once: a batch, a month, files to take.

use super::*;
use crate::actions;

/// What is wrong with a batch: each item kept is checked as its own tool's
/// proposal would be in the chat on its work, and what is wrong is said with
/// the item it is wrong in.
pub(super) fn check_batch(on: &On<'_>, items: &[BatchedProposal]) -> Result<Vec<Reason>> {
    let On {
        conn,
        config,
        chat,
        overrides,
    } = *on;
    let mut problems = Problems::default();
    let mut note = |outcome: Result<()>| problems.note(outcome);

    if overrides.nothing() || items.is_empty() {
        note(Err(Error::refused("proposal.nothingTaken")));
    }
    // The works an item before gives their release: they take no second.
    let mut planned = std::collections::BTreeSet::new();
    for (index, item) in items.iter().enumerate() {
        if !overrides.takes("item", index) {
            continue;
        }
        if let (Some(work_id), Proposal::Work(package)) = (&item.work_id, &*item.proposal)
            && package.releases.iter().any(|release| release.was.is_none())
            && !planned.insert(work_id.clone())
        {
            let title = item.work_title.clone().unwrap_or_default();
            note(Err(Error::refused("proposal.inItem")
                .param("item", index + 1)
                .param("title", title.clone())
                .param(
                    "reason",
                    Error::refused("release.onePerPublication")
                        .param("title", title)
                        .reason(),
                )));
        }
        let on = item_chat(chat, item);
        let whole = Overrides::default();
        let on = On {
            conn,
            config,
            chat: &on,
            overrides: &whole,
        };
        for reason in check(&on, &item.proposal)? {
            note(Err(Error::refused("proposal.inItem")
                .param("item", index + 1)
                .param(
                    "title",
                    item.work_title.clone().unwrap_or_else(|| item.tool.clone()),
                )
                .param("reason", reason)));
        }
    }
    Ok(problems.0)
}

/// Keep the items of a batch the person took.
pub(super) fn keep_batch(
    on: &On<'_>,
    items: Vec<BatchedProposal>,
    client: Option<String>,
    outcome: &mut Outcome,
) -> Result<()> {
    let On {
        conn,
        config,
        chat,
        overrides,
    } = *on;
    let profile_id = actions::active_profile_id(conn)?;
    for (index, item) in items.into_iter().enumerate() {
        if !overrides.takes("item", index) {
            continue;
        }
        let on = item_chat(chat, &item);
        let mut one = Outcome {
            work_id: on.work_id.clone(),
            ..Outcome::default()
        };
        let whole = Overrides::default();
        let on = On {
            conn,
            config,
            chat: &on,
            overrides: &whole,
        };
        keep(&on, &item.body, *item.proposal, client.clone(), &mut one)?;
        if let Some(work_id) = &one.work_id {
            actions::restate(conn, &profile_id, work_id);
        }
        outcome.absorb(one);
        outcome
            .batch_items
            .push(u32::try_from(index).unwrap_or(u32::MAX));
    }
    Ok(())
}

/// What is wrong with files to take: every work still there, every file still
/// a file of the kind its role takes.
pub(super) fn check_media(on: &On<'_>, items: &[MediaItem]) -> Result<Vec<Reason>> {
    let On {
        conn, overrides, ..
    } = *on;
    let mut problems = Problems::default();
    let mut note = |outcome: Result<()>| problems.note(outcome);

    for (index, item) in items.iter().enumerate() {
        // A file the person did not tick is not taken, nor checked.
        if !overrides.takes("media", index) {
            continue;
        }
        if work::get(conn, &item.work_id)?.is_none() {
            note(Err(Error::not_found("work", &item.work_id)));
        }
        let path = std::path::Path::new(&item.path);
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        if !path.is_file() {
            note(Err(
                Error::refused("media.notAFile").param("path", item.path.clone())
            ));
        } else if !item.role.fits(path) {
            note(Err(Error::refused("media.wrongKind")
                .param("name", name)
                .param("role", serde_json::to_value(item.role)?)));
        }
    }
    Ok(problems.0)
}

/// Take the files the person ticked into their works.
pub(super) fn keep_media(on: &On<'_>, items: Vec<MediaItem>) -> Result<()> {
    let On {
        conn, overrides, ..
    } = *on;
    // The space's own folder of files is asked only for a picture:
    // a cover is kept there, a track or a video only in its work's.
    let covers = items.iter().any(|item| {
        matches!(
            item.role,
            actions::media::MediaRole::FinalCover | actions::media::MediaRole::CandidateCover
        )
    });
    let media = if covers {
        crate::state::media_dir_of(conn)?
    } else {
        std::path::PathBuf::new()
    };
    // The files the person ticked (v0.157), every file when unsaid.
    for (index, item) in items.into_iter().enumerate() {
        if !overrides.takes("media", index) {
            continue;
        }
        actions::media::take(
            conn,
            &media,
            &item.work_id,
            std::path::Path::new(&item.path),
            item.role,
            item.rename,
        )?;
    }
    Ok(())
}

/// What is wrong with a month: every work still there and of a kind that has
/// the roles it is written in, every bank item still an item.
pub(super) fn check_month(on: &On<'_>, items: &[MonthItem]) -> Result<Vec<Reason>> {
    let On {
        conn,
        config,
        overrides,
        ..
    } = *on;
    let mut problems = Problems::default();
    let mut note = |outcome: Result<()>| problems.note(outcome);

    if overrides.nothing() {
        note(Err(Error::refused("proposal.nothingTaken")));
    }
    for (index, item) in items.iter().enumerate() {
        if !overrides.takes("work", index) {
            continue;
        }
        match work::get(conn, &item.work_id)? {
            None => note(Err(Error::not_found("work", &item.work_id))),
            Some(found) => {
                for version in &item.versions {
                    note(config.require_role(&found.kind, &version.role));
                }
            }
        }
        for fact_id in &item.bank {
            if crate::canon::fact::get(conn, fact_id)?.is_none() {
                note(Err(Error::not_found("fact", fact_id)));
            }
        }
    }
    Ok(problems.0)
}

/// Write a month: each work renamed, its fields merged, its texts kept, and
/// the bank items it takes marked used on the day it is planned for.
pub(super) fn keep_month(
    on: &On<'_>,
    items: Vec<MonthItem>,
    terms: Vec<MonthTerm>,
    outcome: &mut Outcome,
) -> Result<()> {
    let On {
        conn, overrides, ..
    } = *on;
    // The register's new terms first: a word already kept is left as
    // it is.
    let profile_id = actions::active_profile_id(conn)?;
    for term in overrides.only("term", terms) {
        if crate::register::find_word(conn, &profile_id, &term.word, None)?.is_some() {
            continue;
        }
        actions::register::create(
            conn,
            crate::register::NewTerm {
                word: term.word,
                scope: term.scope,
                note: term.note,
                ..crate::register::NewTerm::default()
            },
        )?;
    }
    for item in overrides.only("work", items) {
        let mut patch = WorkPatch::default();
        if let Some(title) = item.title.clone().filter(|t| !t.trim().is_empty()) {
            patch.title = Some(title.trim().to_owned());
        }
        if !item.fields.is_empty() {
            outcome.fields.extend(item.fields.keys().cloned());
            patch.meta = Some(item.fields.clone());
        }
        if patch.title.is_some() || patch.meta.is_some() {
            actions::work::update(conn, &item.work_id, patch)?;
        }
        for packaged in item.versions {
            let created = actions::version::create(
                conn,
                &item.work_id,
                NewVersion {
                    role: packaged.role,
                    body: packaged.body,
                    label: packaged.label,
                    meta: None,
                    make_current: false,
                    parent_version_id: None,
                    trial_id: None,
                },
            )?;
            outcome.versions.push(created.id);
        }
        outcome.facts.extend(actions::canon::take_bank_items(
            conn,
            &item.work_id,
            &item.bank,
        )?);
    }
    Ok(())
}

/// The chat an item of a batch is read in: the batch's own, on the item's
/// work - what its tool would have put it in.
pub(super) fn item_chat(chat: &Chat, item: &BatchedProposal) -> Chat {
    Chat {
        work_id: item.work_id.clone(),
        version_id: None,
        ..chat.clone()
    }
}
