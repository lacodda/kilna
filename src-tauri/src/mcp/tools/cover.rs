//! The cover of a publication and the ideas for it.

use serde_json::{Value, json};

use crate::assistant::apply;
use crate::assistant::proposal::Proposal;
use crate::error::{Error, Result};
use crate::mcp::call::{Call, arg, compact, find_work, lean, required};
use crate::mcp::deliver::deliver;
use crate::speech::Speech;

/// `cover`: the board of ideas for a publication's cover and everything an
/// idea is built from.
pub(super) fn cover(call: &Call) -> Result<String> {
    let Call {
        conn,
        profile,
        config,
        args,
        ..
    } = *call;
    let found = find_work(conn, &profile.id, required(args, "work")?)?;
    if !config.vocabulary(&found.kind).cover {
        return Err(Error::refused("idea.noCover").param("title", found.title.clone()));
    }
    let choices = crate::cover::idea::choices(conn, &found)?;
    let lists: serde_json::Map<String, Value> = choices
        .iter()
        .filter_map(|part| {
            let (name, count) = part.list.as_ref()?;
            Some((name.clone(), json!(count)))
        })
        .collect();
    if let Some(wanted) = args.get("choices").and_then(Value::as_array) {
        let wanted: Vec<&str> = wanted.iter().filter_map(Value::as_str).collect();
        if let Some(unknown) = wanted.iter().find(|name| !lists.contains_key(**name)) {
            return Err(Error::refused("mcp.unknownValue")
                .param("field", "choices")
                .param("value", *unknown)
                .param(
                    "known",
                    lists.keys().cloned().collect::<Vec<_>>().join(", "),
                ));
        }
        let read: String = choices
            .iter()
            .filter(|part| {
                part.list
                    .as_ref()
                    .is_some_and(|(name, _)| wanted.contains(&name.as_str()))
            })
            .map(|part| part.text.as_str())
            .collect();
        return compact(&json!({
            "work": found.id, "title": found.title, "choices": read.trim(),
        }));
    }
    let short = args.get("summary").and_then(Value::as_bool) != Some(false);
    let board = crate::cover::idea::board(conn, &found.id)?;
    let ideas: Vec<Value> = board
        .ideas
        .iter()
        .map(|card| {
            json!({
                "id": card.idea.id,
                "source": card.idea.source,
                "verdict": card.idea.verdict,
                "angle": card.idea.angle,
                "headline": card.idea.headline,
                "from": card.from_title,
                // The variant, or `none` for an idea of no mark (v0.200) -
                // what `propose_cover` takes back.
                "mark": idea_mark(&card.idea.concept.mark),
                // The proposal it came with; the ideas of one share it.
                "proposal": card.idea.proposal_message_id,
                "concept": told(&card.idea.concept, short),
            })
        })
        .collect();
    let siblings: Vec<Value> = board
        .siblings
        .iter()
        .map(|sibling| {
            json!({
                "work": sibling.work_id,
                "title": sibling.title,
                "kind": sibling.kind,
                "concept": told(&sibling.concept, short),
            })
        })
        .collect();
    let sheet: String = choices
        .iter()
        .filter(|part| !short || part.list.is_none())
        .map(|part| part.text.as_str())
        .collect();
    // How each shape's places set its title (v0.255): only the shapes whose
    // rules say something beyond the frame's own place.
    let formats = crate::cover::read::formats_of(conn, config, &found)?;
    let title_rules: serde_json::Map<String, Value> =
        crate::cover::idea::title_rules(config, &found, &formats)
            .into_iter()
            .filter(|(_, rules)| crate::cover::idea::rules_words(rules).is_some())
            .map(|(format, rules)| (format, json!(rules)))
            .collect();
    let mut answer = json!({
        "work": found.id,
        "title": found.title,
        "format": board.format,
        "title_rules": title_rules,
        "cover": found.cover,
        "ideas": ideas,
        "siblings": siblings,
        "choices": sheet.trim(),
    });
    if short {
        answer["cover"] = lean(answer["cover"].take());
        answer["lists"] = Value::Object(lists);
    }
    compact(&answer)
}

/// A concept beside others: whole, or by what it says and what it shows.
fn told(concept: &crate::cover::Cover, short: bool) -> Value {
    if short {
        lean(json!({ "idea": concept.idea, "scene": concept.scene }))
    } else {
        json!(concept)
    }
}

/// An idea's mark as `propose_cover` names it: a variant, `none`, or nothing
/// said.
fn idea_mark(mark: &crate::cover::MarkChoice) -> Value {
    if mark.place == crate::cover::MarkPlace::None {
        json!("none")
    } else {
        json!(mark.variant)
    }
}

/// `propose_cover`: ideas for the cover of a publication.
pub(super) fn propose_cover(call: &Call) -> Result<String> {
    let Call {
        conn,
        session,
        profile,
        config,
        args,
    } = *call;
    let found = find_work(conn, &profile.id, required(args, "work")?)?;
    if !config.vocabulary(&found.kind).cover {
        return Err(Error::refused("idea.noCover").param("title", found.title.clone()));
    }
    let raw = args
        .get("ideas")
        .filter(|raw| raw.as_array().is_some_and(|list| !list.is_empty()))
        .ok_or_else(|| Error::refused("mcp.ideasNotArray"))?;
    let read = crate::cover::idea::read(conn, &profile.id, config, raw, None)?;
    let count = read.ideas.len();
    let left_out: Vec<String> = read
        .dropped
        .iter()
        .map(|one| format!("idea {}: {} “{}”", one.idea, one.part, one.value))
        .collect();
    let body = apply::render_ideas(conn, &read.ideas, &read.dropped, Speech::ENGLISH);
    let proposal = Proposal::CoverIdeas {
        work_id: found.id.clone(),
        ideas: read.ideas,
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
        "Proposed {count} idea{plural} for the cover of “{}”. They wait in the chat on the work and above its board; one click puts them on the board.",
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
