//! An experiment's board of trials.

use serde_json::{Value, json};

use crate::assistant::apply;
use crate::assistant::proposal::Proposal;
use crate::error::{Error, Result};
use crate::mcp::call::{Call, Page, arg, compact, find_work, length_of, required};
use crate::mcp::deliver::deliver;
use crate::mcp::schema::{Told, limit_arg, offset_arg, summary_arg, text_arg, work_arg};
use crate::speech::Speech;

/// What a client is told of `trials`.
pub(super) fn trials_told() -> Told {
    Told::new(
        "The board of an experiment - a work whose kind is a lab (see `workspace`: `lab`): \
         its anchors (what every trial keeps, word for word), and every trial by series, in \
         order - its id, `parent` (the trial it varies), `angle` (what it moves), `body` (the \
         text tried out), the bricks it was picked from, `reference` (who to listen to), \
         `outcome` (what came out once heard or read), `verdict` (keep, drop, or null - not judged), \
         `source` (the version of a work it reworks), the anchors it has lost, how many takes it \
         has, and where a kept one went. Plus `choices`: the phrases of the dictionary a \
         trial is written from, with their ids. The trials come a page at a time \
         (`total`, `limit`, `offset`, `has_more`); `summary` leaves the texts out; `trial` \
         reads one trial whole by its id.",
        json!({
            "work": work_arg(),
            "trial": text_arg("One trial of the board, by its id: read whole"),
            "limit": limit_arg(50),
            "offset": offset_arg(),
            "summary": summary_arg("id, series, parent, angle, verdict, the length of the text and how many takes"),
        }),
        &["work"],
    )
}

/// `trials`: the board of an experiment, a page at a time, or one trial
/// whole.
pub(super) fn trials(call: &Call) -> Result<String> {
    let Call {
        conn,
        profile,
        args,
        ..
    } = *call;
    let found = find_work(conn, &profile.id, required(args, "work")?)?;
    let board = crate::lab::trial::board(conn, &found.id)?;
    let page = Page::of(args, 50);
    let one = arg(args, "trial");
    let summary = page.summary && one.is_none();
    let trials: Vec<Value> = board
        .trials
        .iter()
        .filter(|card| one.is_none_or(|id| card.trial.id == id))
        .map(|card| {
            if summary {
                return json!({
                    "id": card.trial.id,
                    "series": card.trial.series,
                    "parent": card.trial.parent_id,
                    "angle": card.trial.angle,
                    "verdict": card.trial.verdict,
                    "length": length_of(&card.trial.body),
                    "takes": card.takes.len(),
                });
            }
            json!({
                "id": card.trial.id,
                "series": card.trial.series,
                "parent": card.trial.parent_id,
                "angle": card.trial.angle,
                "body": card.trial.body,
                "bricks": card.trial.bricks,
                "reference": card.trial.reference,
                "outcome": card.trial.outcome,
                "verdict": card.trial.verdict,
                "run_first": card.trial.run_first,
                "source": card.source.as_ref().map(|source| json!({
                    "work": source.work_id, "title": source.title,
                    "version": source.version_id, "revision": source.revision,
                })),
                "lost_anchors": card.lost_anchors,
                "takes": card.takes.len(),
                "harvest": card.harvest,
            })
        })
        .collect();
    // One trial, by its id: whole, and nothing of the board around it.
    if let Some(id) = one {
        let whole = trials
            .into_iter()
            .next()
            .ok_or_else(|| Error::refused("mcp.unknownTrial").param("trial", id))?;
        return compact(&whole);
    }
    let mut answer = page.cut("trials", trials);
    answer.insert("work".into(), json!(found.id));
    answer.insert("title".into(), json!(found.title));
    answer.insert("anchors".into(), json!(board.anchors));
    answer.insert("harvest_role".into(), json!(board.harvest_role));
    answer.insert("harvest_kinds".into(), json!(board.harvest_kinds));
    answer.insert("judged".into(), json!(board.judged));
    answer.insert("series".into(), json!(board.series));
    // The phrases a trial is written from are the long half of the
    // board: left out of a summary, like the texts.
    if !page.summary {
        answer.insert(
            "choices".into(),
            serde_json::to_value(crate::lab::answer::choices_sheet(conn, &found)?)?,
        );
    }
    compact(&answer)
}

/// What a client is told of `propose_trials`.
pub(super) fn propose_trials_told() -> Told {
    Told::new(
        "Propose trials for an experiment's board, put on it with one click. Each trial is \
         its text (`body` - in a lab whose trials are heard, the line the generator reads, the \
         most important phrase first; in one whose trials are read (`judged` of the board), \
         the text itself, whole), \
         `angle` (what it moves, or where on the field it stands), `series` (the group it \
         stands in), `bricks` (ids or exact phrases of the dictionary it uses), `reference` \
         (who to listen to - never in the body), and optionally `parent` (the id of a trial on \
         the board, or the number of an earlier trial in this list, that it varies), `source` \
         (the id of the version of a work it reworks), `outcome` and `verdict` (keep or drop) \
         for a trial already tried, and `run_first`. Every anchor of the experiment belongs \
         in every body. What is not in the workspace is left out and said.",
        json!({
            "work": work_arg(),
            "trials": {
                "type": "array",
                "description": "The trials, in order",
                "items": { "type": "object", "properties": {
                    "body": text_arg("The text tried out"),
                    "angle": text_arg("What it moves, a few words"),
                    "series": text_arg("The series it stands in"),
                    "bricks": { "type": "array", "items": { "type": "string" }, "description": "Ids or exact phrases of the dictionary it uses" },
                    "reference": text_arg("Who to listen to; never part of the body"),
                    "parent": { "description": "The trial it varies: an id on the board, or the number (from 1) of an earlier trial in this list" },
                    "source": text_arg("The id of the version of a work it reworks"),
                    "outcome": text_arg("What came out, for a trial already tried"),
                    "verdict": text_arg("keep or drop, for a trial already judged"),
                    "run_first": { "type": "boolean", "description": "Where a run starts" },
                }, "required": ["body"] },
            },
            "note": text_arg("One sentence on what was proposed and why, optional"),
        }),
        &["work", "trials"],
    )
}

/// `propose_trials`: trials for an experiment's board.
pub(super) fn propose_trials(call: &Call) -> Result<String> {
    let Call {
        conn,
        session,
        profile,
        config,
        args,
    } = *call;
    let found = find_work(conn, &profile.id, required(args, "work")?)?;
    if config.lab(&found.kind).is_none() {
        return Err(Error::refused("trial.noLab").param("title", found.title.clone()));
    }
    let raw = args
        .get("trials")
        .filter(|raw| raw.as_array().is_some_and(|list| !list.is_empty()))
        .ok_or_else(|| Error::refused("mcp.trialsNotArray"))?;
    let read = crate::lab::answer::read(
        conn,
        config,
        crate::lab::answer::For::work(&found),
        raw,
        None,
    )?;
    let count = read.trials.len();
    let left_out: Vec<String> = read
        .dropped
        .iter()
        .map(|one| format!("trial {}: {} “{}”", one.trial, one.part, one.value))
        .collect();
    let body = apply::render_trials(&read.trials, &read.dropped, Speech::ENGLISH);
    let proposal = Proposal::Trials {
        work_id: found.id.clone(),
        trials: read.trials,
        dropped: read.dropped,
    };
    deliver(
        conn,
        &profile.id,
        session,
        Some(&found),
        proposal,
        &body,
        arg(args, "note"),
    )?;
    let plural = if count == 1 { "" } else { "s" };
    let mut said = format!(
        "Proposed {count} trial{plural} for the board of “{}”. They wait in the chat on the work and above its board; one click puts them on the board.",
        found.title
    );
    if !left_out.is_empty() {
        said.push_str(&format!(
            " Left out, not in the workspace: {}.",
            left_out.join("; ")
        ));
    }
    Ok(said)
}
