//! The cover of a publication and the ideas for it.

use serde_json::{Value, json};

use crate::assistant::apply;
use crate::assistant::proposal::Proposal;
use crate::error::{Error, Result};
use crate::mcp::call::{Call, arg, compact, find_work, lean, required};
use crate::mcp::deliver::deliver;
use crate::mcp::schema::{Told, layers_arg, short_arg, text_arg, work_arg};
use crate::speech::Speech;

/// What a client is told of `cover`.
pub(super) fn cover_told() -> Told {
    Told::new(
        "The board of ideas for the cover of a publication - a clip, an audio release, a \
         short - and everything an idea is built from. `cover` is the concept as it stands \
         (the idea, the scene, the hero, the built frame, the bricks of the style \
         dictionary by id, the accent, the mark); `ideas` are the ideas on the board, each \
         with where it came from (own, refined, ai, sibling), the person's verdict (star: \
         on the shortlist; rejected: not that; none), its angle, headline and concept; \
         `siblings` are the covers of the other publications of the same song, fitted to \
         this one's shape; `choices` is the text an idea chooses from - the layouts and \
         the five settings of the frame, the bricks with their ids and when to use them \
         (the channel's house styles marked), the palette, the variants of the mark with \
         what each means, the heroes of the canon, and what a picture of the channel never \
         shows. Read it before `propose_cover`. `title_rules` says, by shape, how the \
         places the cover goes out to set its title (v0.255) - the band it stands in, what \
         a feed cuts off, how many lines, how its lines run: kilna says them in every \
         prompt, so an idea leaves them out of its words. The ideas and the siblings are told short \
         (v0.238), and the long lists of the dictionary by how many each holds, in \
         `lists`: name the ones you choose from in `choices` - `[\"style\", \
         \"layers.lighting\"]` - to read them whole. `summary: false` gives every concept \
         and every list at once.",
        json!({
            "work": work_arg(),
            "choices": { "type": "array", "items": { "type": "string" }, "description": "Lists to read whole, by the names `lists` gives; the answer is then those alone" },
            "summary": short_arg("every concept and every list: long"),
        }),
        &["work"],
    )
}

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

/// What a client is told of `propose_cover`.
pub(super) fn propose_cover_told() -> Told {
    Told::new(
        "Propose ideas for the cover of a publication - a clip, an audio release, a short. \
         Each idea is a concept the constructor shows: `idea` (what the cover says, in the \
         language of the work) and `scene` (what the picture shows, in English) are \
         required; `angle` (what sets it apart) and `headline` (what its card is called); \
         `avoid`, what this scene must keep out beyond the channel's bans, in English - \
         it goes with the scene into the negative; `heroes`, up to four cards from the \
         heroes, the first the one the frame places and each after it a card id or \
         {card, column, row, scale} for where it stands (scale: same, smaller or far - \
         against the first; left out, a free third beside the first); `subject` \
         (person, object or none - what the picture is of when no hero is named), `disc` (the accent on a flat disc behind the subject) and `ground` \
         (palette or flat: what the background is to the picture); `layout` and \
         optionally `column`, `row`, `size`, `crop`, `place`, `depth` to move its frame; \
         `style`, `typography`, `dressing`, brick ids, and `layers`, the layers above the \
         style by name - composition, environment, look, pose, angle, layering, lighting, \
         optics, grading - each a brick id of the type of its own name; `background`, \
         a ground brick id or a colour #RRGGBB or a name of the palette; `accent`, a \
         colour #RRGGBB or a name of the palette; `title_colour`, contrast, harmonious or \
         a colour; `mark`, a variant id whose meaning fits the song, or `none` for a cover \
         with no mark - left out, the publication keeps the mark it has; `captions`, lines \
         by slot of the dressing; `starred`, true to put it on the board starred, for the \
         ideas you stand behind. Read `cover` first for the ids: a name that is not in the \
         workspace is left out of its idea and said in the answer, the rest lands. \
         Vary the ideas by angle - the hero close or small, from below, in a vast space - \
         reach for the house styles, never propose what the channel bans, and do not \
         repeat the ideas on the board: a rejected one shows what is not wanted. The \
         ideas wait in the chat on the work and above its board; one click puts them on \
         the board, where the person stars them, turns them down or takes one into the \
         constructor.",
        json!({
            "work": work_arg(),
            "ideas": {
                "type": "array",
                "description": "The ideas, each a concept",
                "items": { "type": "object", "properties": {
                    "angle": text_arg("What sets it apart, a few words"),
                    "headline": text_arg("What its card is called"),
                    "idea": text_arg("What the cover says, in the language of the work"),
                    "scene": text_arg("What the picture shows, in English, for a generator"),
                    "avoid": text_arg("What this scene must keep out beyond the channel's bans, in English, or leave it out"),
                    "heroes": {
                        "type": "array",
                        "description": "Up to four cards from the heroes of `cover`, the first the one the frame places; or leave it out",
                        "items": { "type": "object", "properties": {
                            "card": text_arg("A card id (a bare id in place of the object is read the same)"),
                            "column": text_arg("Where it stands, for one after the first: left, centre or right"),
                            "row": text_arg("top, middle or bottom"),
                            "scale": text_arg("How big against the first: same, smaller or far"),
                        }, "required": ["card"] },
                    },
                    "layout": text_arg("One of the layouts of `cover`"),
                    "column": text_arg("left, centre or right"),
                    "row": text_arg("top, middle or bottom"),
                    "size": text_arg("small, emblem, large, full, over or macro"),
                    "crop": text_arg("full, waist, bust, head or detail"),
                    "place": text_arg("Where the title goes: topLeft, top, topRight, left, centre, right, bottomLeft, bottom, bottomRight, vertical, diagonal, chaotic or poster"),
                    "depth": text_arg("Where the title stands against the subject: front, middle (beside it) or back (behind it - only where there is a subject)"),
                    "style": text_arg("An image style brick id, from the `style` list of `cover` - a light, a look or a lens goes under `layers`, and named here it is left out"),
                    "typography": text_arg("A lettering brick id"),
                    "treatment": text_arg("A treatment brick id: how the title's letters are worked over the lettering - a material, an outline, drips, depth. Left out, the letters are plain"),
                    "subject": text_arg("What the picture is of when no hero is named: person, object or none"),
                    "disc": { "type": "boolean", "description": "The accent on a flat disc behind the subject; off unless asked for" },
                    "ground": text_arg("What the background is to the picture: palette (its colours and mood) or flat (the whole ground, no scenery)"),
                    "layers": layers_arg(),
                    "dressing": text_arg("A dressing brick id"),
                    "background": text_arg("A ground brick id, or a colour #RRGGBB or a name of the channel's palette"),
                    "accent": text_arg("A colour #RRGGBB, or a name of the channel's palette"),
                    "title_colour": text_arg("The title's colour: contrast (reads on the ground), harmonious (the picture's palette), or a colour #RRGGBB or a name of the palette"),
                    "mark": text_arg("A variant id of the channel's mark, or `none` for a cover with no mark. Left out, the publication keeps the mark it has"),
                    "captions": { "type": "object", "description": "Lines by slot of the dressing", "additionalProperties": { "type": "array", "items": { "type": "string" } } },
                    "starred": { "type": "boolean", "description": "Put it on the board starred - the person's own star, which they take back as any other. For the ideas you stand behind; off unless asked for" },
                }, "required": ["idea", "scene"] },
            },
            "note": text_arg("One sentence on the choices made, optional"),
        }),
        &["work", "ideas"],
    )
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
