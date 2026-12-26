//! The style dictionary: the bricks a prompt is built from.

use rusqlite::Connection;
use serde_json::{Map, Value, json};

use crate::assistant::proposal::Proposal;
use crate::error::{Error, Result};
use crate::mcp::call::{Call, Page, arg, compact, find_work};
use crate::mcp::deliver::deliver;
use crate::mcp::schema::{Told, limit_arg, offset_arg, summary_arg, text_arg};

/// What a client is told of `styles`.
pub(super) fn styles_told() -> Told {
    Told::new(
        "The style dictionary: the bricks a prompt is built from. A brick of a type of \
         phrase (`form: phrase` in `workspace`) is one phrase the generator reads word for \
         word - `phrase` - with what it means for a person, `explanation` per language, and \
         when to take it. Each brick has its id, type, family, whether it is one of the \
         channel's house bricks, where it came from (the starter set, changed, or the \
         owner's own) and its status (only `ready` ones are offered for a prompt), whether \
         the owner starred it, and its `branch`: `picture` for what a still picture is built \
         from, `motion` for the movements of an animated frame (the form `motion`: what \
         moves, how much, how often, and what stays still), `text` for how a text is built \
         (the form `rules`: the form of a poem, the format of a letter, named by a work's \
         field of the type `rules`), or the key of the composition that writes a text out of \
         it. Narrow by `branch`, by `type`, by `composition` (its \
         types, in its order) or by `query` (a substring of the name, the phrase or the \
         explanation, in any language). Without any of them: each type with its branch and \
         how many bricks it has. The bricks come a page at a time (`bricks`, with `total`, \
         `limit`, `offset`, `has_more`); `summary` leaves the phrases and explanations \
         out; `brick` reads one whole by its id. Every shipped style has its `facets`, \
         `axis:value` tags of its `era`, its `genre`, its `technique` and, for a lettering, \
         the `script` it holds in (`script:cyrillic` takes Russian words, `script:latin` does \
         not): `facets` narrows by them - any of the values named on an axis, and every axis \
         named - and the answer with no arguments lists the vocabulary.",
        json!({
            "brick": text_arg("One brick, by its id: read whole"),
            "limit": limit_arg(100),
            "offset": offset_arg(),
            "summary": summary_arg("id, type, name, family, status, branch, whether it is a house brick and starred"),
            "branch": text_arg("`picture`, `motion`, `text` or a composition key"),
            "type": text_arg("A style type key, as `workspace` lists them"),
            "composition": text_arg("A composition key, as `workspace` lists them"),
            "facets": {
                "type": "array",
                "description": "Facets to narrow by, `axis:value` each: any of one axis, all of the axes named",
                "items": { "type": "string" }
            },
            "query": text_arg("A case-insensitive substring of the name, the phrase or the explanation"),
        }),
        &[],
    )
}

/// `styles`: the dictionary a prompt is built from.
pub(super) fn styles(call: &Call) -> Result<String> {
    let Call {
        conn,
        profile,
        config,
        args,
        ..
    } = *call;
    read_styles(conn, &profile.id, config, args)
}

/// The dictionary as `styles` reads it.
fn read_styles(
    conn: &Connection,
    profile_id: &str,
    config: &crate::profile::config::ProfileConfig,
    args: &Map<String, Value>,
) -> Result<String> {
    let all = crate::style_brick::list(conn, profile_id, &Default::default())?;
    let type_key = arg(args, "type");
    let composition = match arg(args, "composition") {
        Some(key) => Some(
            config
                .composition(key)
                .ok_or_else(|| Error::not_found("composition", key))?,
        ),
        None => None,
    };
    let query = arg(args, "query").map(str::to_lowercase);
    let branch = arg(args, "branch");
    let brick = arg(args, "brick");
    let facets: Vec<String> = args
        .get("facets")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    let facets = crate::style_facet::checked(&facets)?;
    if let Some(named) = brick
        && !all.iter().any(|b| b.id == named)
    {
        return Err(Error::refused("mcp.unknownBrick").param("named", named));
    }
    if type_key.is_none()
        && composition.is_none()
        && query.is_none()
        && branch.is_none()
        && brick.is_none()
        && facets.is_empty()
    {
        let types: Vec<Value> = config
            .style_types
            .iter()
            .map(|style| {
                json!({
                    "type": style.key, "label": style.label, "form": style.form,
                    "branch": config.branch_of(&style.key),
                    "retired": style.retired.is_some(),
                    "bricks": all.iter().filter(|b| b.type_key == style.key).count(),
                })
            })
            .collect();
        let axes: Map<String, Value> = crate::style_facet::AXES
            .iter()
            .map(|(axis, values)| ((*axis).to_owned(), json!(values)))
            .collect();
        return compact(&json!({ "types": types, "compose": config.compose, "facets": axes }));
    }
    let house = crate::phrase::house(conn, profile_id)?;
    let mut rows: Vec<&crate::style_brick::StyleBrick> = all
        .iter()
        .filter(|b| brick.is_none_or(|id| b.id == id))
        .filter(|b| type_key.is_none_or(|key| b.type_key == key))
        .filter(|b| branch.is_none_or(|branch| config.branch_of(&b.type_key) == branch))
        .filter(|b| crate::style_facet::answers(&b.facets, &facets))
        .filter(|b| composition.is_none_or(|c| c.types().any(|key| key == b.type_key)))
        .filter(|b| {
            query.as_ref().is_none_or(|q| {
                b.name.to_lowercase().contains(q)
                    || b.description
                        .as_deref()
                        .is_some_and(|d| d.to_lowercase().contains(q))
                    || b.explanation
                        .as_ref()
                        .is_some_and(|l| l.words().iter().any(|w| w.to_lowercase().contains(q)))
            })
        })
        .collect();
    if let Some(composition) = composition {
        let place = |key: &str| {
            composition
                .types()
                .position(|t| t == key)
                .unwrap_or(usize::MAX)
        };
        rows.sort_by_key(|b| place(&b.type_key));
    }
    // A page of them, short or whole (v0.171): a dictionary of a thousand
    // phrases with their explanations is not read in one answer.
    let page = Page::of(args, 100);
    let out: Vec<Value> = rows
        .into_iter()
        .map(|b| {
            if page.summary && brick.is_none() {
                return json!({
                    "id": b.id, "type": b.type_key, "name": b.name, "family": b.family,
                    "house": house.contains(&b.id), "status": b.status,
                    "favorite": b.favorite, "branch": config.branch_of(&b.type_key),
                });
            }
            json!({
                "id": b.id, "type": b.type_key, "name": b.name, "family": b.family,
                "phrase": b.description, "explanation": b.explanation, "when": b.when_to_use,
                "facets": b.facets,
                "house": house.contains(&b.id), "origin": b.origin, "status": b.status,
                "favorite": b.favorite, "branch": config.branch_of(&b.type_key),
            })
        })
        .collect();
    // One brick whole, by its id: what a summary is read down to.
    if brick.is_some() {
        return compact(&out.into_iter().next());
    }
    compact(&page.cut("bricks", out))
}

/// The bricks an agent named for a composed text, by id or exact name - a
/// phrase is also its name - each of the composition's types. A name two
/// bricks share is refused with their ids, as a title is.
pub(super) fn brick_ids(
    conn: &Connection,
    profile_id: &str,
    composition: &crate::profile::config::Composition,
    named: &[String],
) -> Result<Vec<String>> {
    let bricks: Vec<crate::style_brick::StyleBrick> =
        crate::style_brick::list(conn, profile_id, &Default::default())?
            .into_iter()
            .filter(|brick| composition.types().any(|key| key == brick.type_key))
            .collect();
    let mut ids = Vec::with_capacity(named.len());
    for name in named {
        if let Some(brick) = bricks.iter().find(|b| b.id == *name) {
            ids.push(brick.id.clone());
            continue;
        }
        let key = crate::phrase::key_of(name);
        let matching: Vec<&crate::style_brick::StyleBrick> = bricks
            .iter()
            .filter(|b| {
                crate::phrase::key_of(&b.name) == key
                    || b.description
                        .as_deref()
                        .is_some_and(|d| crate::phrase::key_of(d) == key)
            })
            .collect();
        match matching.as_slice() {
            [one] => ids.push(one.id.clone()),
            [] => return Err(Error::refused("mcp.unknownBrick").param("named", name.clone())),
            many => {
                return Err(Error::refused("mcp.ambiguousBrick")
                    .param("named", name.clone())
                    .param(
                        "ids",
                        many.iter()
                            .map(|b| b.id.as_str())
                            .collect::<Vec<_>>()
                            .join(", "),
                    ));
            }
        }
    }
    Ok(ids)
}

/// What a client is told of `channel_dna`.
pub(super) fn channel_dna_told() -> Told {
    Told::new(
        "What the channel sounds like, read off its own works: the phrases of the main style \
         of every song, by the block each stands in, with how many songs say it, the most \
         widely said first. Read it before proposing a style, so a new song sounds like the \
         channel or leaves it on purpose. `out` are the phrases the owner took out - said \
         once and no longer the channel: do not propose them. A phrase with no `type` stands \
         in no block: it is the owner's own word, not in the dictionary. `least` keeps the \
         ones at least that many songs say.",
        json!({
            "composition": text_arg("A composition key, as `workspace` lists them; the first one when left out"),
            "least": { "type": "integer", "minimum": 1, "description": "Only the phrases at least this many works say" },
        }),
        &[],
    )
}

/// `channel_dna`: the phrases a channel's own works are made of.
pub(super) fn channel_dna(call: &Call) -> Result<String> {
    let Call {
        conn,
        profile,
        config,
        args,
        ..
    } = *call;
    let composition = match arg(args, "composition") {
        Some(key) => config
            .composition(key)
            .ok_or_else(|| Error::not_found("composition", key))?,
        None => config
            .compose
            .first()
            .ok_or_else(|| Error::refused("mcp.nothingComposed"))?,
    };
    let least = args.get("least").and_then(Value::as_u64).unwrap_or(1);
    let dna = crate::phrase::dna::of(conn, &profile.id, &composition.key)?;
    let mut blocks: Vec<Value> = Vec::new();
    for block in composition.types().map(Some).chain([None]) {
        let phrases: Vec<Value> = dna
            .phrases
            .iter()
            .filter(|one| one.type_key.as_deref() == block && one.works as u64 >= least)
            .map(|one| json!({ "phrase": one.phrase, "id": one.brick_id, "works": one.works }))
            .collect();
        if !phrases.is_empty() {
            blocks.push(json!({ "type": block, "phrases": phrases }));
        }
    }
    compact(&json!({
        "composition": composition.key,
        "works": dna.works,
        "blocks": blocks,
        "out": dna.out.iter().map(|one| &one.phrase).collect::<Vec<_>>(),
    }))
}

/// What a client is told of `propose_style`.
pub(super) fn propose_style_told() -> Told {
    Told::new(
        "Propose styles for the dictionary, kept in one click or one by one: new bricks of \
         any type (`type` and `name` needed) and rewrites of bricks it has (`id` from \
         `styles` - a rewrite changes only the fields it names). `description` is the words \
         a generator reads, in English - where its type has a `standard` in `workspace` (a \
         lettering, an image style and every layer of a picture have), every part of it under its label, or two pictures of the style will \
         not match; `family` a key of the type's families; `when` when \
         to reach for it; `explanation` what it gives, per language ({en, ru}); `colours` \
         #RRGGBB hex - for a lettering or a treatment of the title's letters, the one \
         ground its sample is drawn on; `sample` the CSS that sample is drawn with \
         (`font-family: 'Forum'; text-shadow: 3px 3px 0 #FF2E63`), for the eye only; `contract` when it can go into a picture: `needs` (`subject:person`, \
         `crop:min:bust` - crops run detail < head < bust < waist < full - `scenery:yes`, \
         `title:present`), `provides` (`color:mono`, `camera:moving`) and `conflicts` \
         (`camera:static`, `color:vivid`). A brick whose contract a picture does not meet is \
         left out of that picture's prompt and said, never erased. `facets` is what the style \
         is found by: `axis:value` tags of the vocabulary `styles` lists with no arguments - \
         give a new style its era, its genre and its technique, and a lettering its script. It waits in the chat on \
         `work` when one is named, or in the chat named after you.",
        json!({
            "styles": {
                "type": "array",
                "description": "The styles: {id?, type?, name?, description?, family?, when?, explanation?, colours?, sample?, contract?, facets?}",
                "items": {}
            },
            "work": text_arg("The work they are for, by id or exact title; optional"),
            "note": text_arg("One sentence on what was proposed and why, optional"),
        }),
        &["styles"],
    )
}

/// `propose_style`: new bricks for the dictionary and rewrites of those it
/// has.
pub(super) fn propose_style(call: &Call) -> Result<String> {
    let Call {
        conn,
        session,
        profile,
        config,
        args,
    } = *call;
    let found = match arg(args, "work") {
        Some(named) => Some(find_work(conn, &profile.id, named)?),
        None => None,
    };
    let raw = args
        .get("styles")
        .cloned()
        .ok_or_else(|| Error::refused("mcp.missingArg").param("key", "styles"))?;
    let package = crate::style_proposal::read(conn, &profile.id, config, &raw)?;
    if package.is_empty() {
        return Err(Error::refused("styles.noStyles"));
    }
    let body = crate::style_proposal::render(&package);
    let count = package.styles.len();
    let dropped = package.dropped.len();
    let below = below_standard(&package, conn)?;
    deliver(
        conn,
        &profile.id,
        session,
        found.as_ref(),
        Proposal::Styles { package },
        &body,
        arg(args, "note"),
    )?;
    let mut answer = format!(
        "Proposed {count} style{} for the dictionary. It waits in the chat {}; the person keeps it whole or style by style.",
        if count == 1 { "" } else { "s" },
        if found.is_some() {
            "on the work"
        } else {
            "named after you"
        }
    );
    if dropped > 0 {
        answer.push_str(&format!(" {dropped} left out - the chat says why."));
    }
    if !below.is_empty() {
        answer.push_str(&format!(
            " Below the standard of its type, so a generator will draw it differently each time: {}. \
             Propose it again with those parts said.",
            below.join("; ")
        ));
    }
    Ok(answer)
}

/// The proposed descriptions that leave out parts of their type's standard,
/// each with what it lacks. Told, never refused: the words are the person's
/// to keep or not.
fn below_standard(
    package: &crate::style_proposal::StylesPackage,
    conn: &Connection,
) -> Result<Vec<String>> {
    let mut below = Vec::new();
    for style in &package.styles {
        let Some(description) = style.description.as_deref() else {
            continue;
        };
        // A rewrite need not name its type or its name: the brick knows both.
        let brick = match &style.id {
            Some(id) => crate::style_brick::get(conn, id)?,
            None => None,
        };
        let type_key = style
            .type_key
            .as_deref()
            .or(brick.as_ref().map(|b| b.type_key.as_str()));
        let Some(standard) = type_key.and_then(crate::style_standard::of) else {
            continue;
        };
        let lacks = standard.lacks(description);
        if !lacks.is_empty() {
            let name = style
                .name
                .as_deref()
                .or(brick.as_ref().map(|b| b.name.as_str()))
                .unwrap_or_default();
            below.push(format!("{name} lacks {}", lacks.join(", ")));
        }
    }
    Ok(below)
}
