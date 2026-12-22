//! The canon: the world the works share, kept as facts on cards.

use rusqlite::Connection;
use serde_json::{Map, Value, json};

use crate::assistant::apply;
use crate::assistant::proposal::Proposal;
use crate::error::{Error, Result};
use crate::mcp::call::{Call, Page, arg, compact, find_work};
use crate::mcp::deliver::deliver;
use crate::mcp::schema::{Told, section_schema, text_arg};
use crate::profile::config::SectionShape;
use crate::speech::Speech;
use crate::{profile, search};

/// What a client is told of `canon`.
pub(super) fn canon_told() -> Told {
    Told::new(
        "The canon: the world the works share, kept as facts on cards — people, places, \
         objects, groups, events, themes, and one root card for the channel. Without \
         arguments: every card (id, kind, name, aliases, layer, the work it lives at, how \
         many facts, drafts and live zones) and the kinds of card with their sections. With \
         `card`: that card whole — its facts by section, each with its layer (`public`, \
         `internal`: take the detail never the name, date or address; `inWorks`: only inside \
         the works), its status, source and time in the world; its relations; its \
         pictures; where it appears; its description for a picture generator and whether \
         it is stale. `lens` narrows the card to what a task may read: `cover`, `work` or \
         `public`. `query` searches the facts; `timeline` lists the facts dated in the world, \
         earliest first. Without arguments it also says whether the space has its passport \
         (`has_root_card`, `root_card_id`) and `section_schemas`: what an entry of each \
         shape of section carries beside its words. A long card is read in parts: \
         `summary: true` gives its head, its summary and how many facts each section \
         holds; `section` and `status` narrow the facts; `limit` and `offset` page them \
         (`total_facts`, `has_more`). `card: \"root\"` is the passport; its section of \
         playlists says the space's own in `playlists`, each with what goes in it. Without `card` \
         the cards, the facts a `query` finds and the `timeline` come a page at a time \
         too (`total`, `limit`, `offset`, `has_more`), and `summary: true` gives the \
         cards by name alone - id, kind, title, layer - without the kinds and schemas. A \
         character - a card of a kind marked `character` - also says its `role` (the line \
         under its name), `part` (main, supporting, episodic), `being` (human, animal, other) \
         and the `groups` it is in; `group` keeps the characters of one, and the list says \
         every group in the owner's order in `groups`.",
        json!({
            "card": text_arg("A card: its id, its exact name or alias, or root for the passport"),
            "summary": { "type": "boolean", "description": "With `card`: its head, summary and counts by section, no facts. Without: the cards by name alone" },
            "section": text_arg("With `card`: only the facts of this section key"),
            "status": text_arg("With `card`: only facts in this state - canon, draft, open or retired"),
            "limit": { "type": "integer", "description": "At most this many: facts of `card`, or cards, found facts or dated facts without it (200 cards by default)" },
            "offset": { "type": "integer", "description": "Skip this many first" },
            "kind": text_arg("Only cards of this kind, as the list names them"),
            "group": text_arg("Only the characters of this group, by its name"),
            "lens": { "type": "string", "enum": ["cover", "work", "public"], "description": "Read the card as this task may: cover, work or public" },
            "query": text_arg("Search the facts for these words"),
            "timeline": { "type": "boolean", "description": "The facts dated in the world, earliest first; of `card` when given" },
        }),
        &[],
    )
}

/// `canon`: the world the works share, card by card.
pub(super) fn canon(call: &Call) -> Result<String> {
    let Call {
        conn,
        profile,
        config,
        args,
        ..
    } = *call;
    read_canon(conn, &profile.id, config, args)
}

/// The `canon` tool: the list of cards, one card through a lens, a search of
/// the facts, or the timeline.
fn read_canon(
    conn: &Connection,
    profile_id: &str,
    config: &profile::config::ProfileConfig,
    args: &Map<String, Value>,
) -> Result<String> {
    use crate::canon::{proposal::CardIndex, view};

    let lens = match arg(args, "lens") {
        Some(word) => Some(
            profile::config::Lens::parse(word)
                .ok_or_else(|| Error::refused("mcp.unknownLens").param("lens", word))?,
        ),
        None => None,
    };
    let index = CardIndex::of(conn, profile_id)?;
    let card = match arg(args, "card") {
        Some(named) => Some(
            index
                .find_or_root(named, config)
                .cloned()
                .ok_or_else(|| Error::refused("canon.unknownCard").param("card", named))?,
        ),
        None => None,
    };

    if args.get("timeline").and_then(Value::as_bool) == Some(true) {
        let dated = view::timeline(conn, profile_id, card.as_ref().map(|c| c.id.as_str()))?;
        let facts = dated
            .into_iter()
            .map(|one| {
                json!({
                    "card": one.fact.note_id, "card_title": one.card_title, "fact": one.fact.id,
                    "text": one.fact.body, "when": one.fact.when, "layer": one.fact.layer,
                    "status": one.fact.status, "read_by": one.lenses,
                })
            })
            .collect::<Vec<_>>();
        return compact(&Page::of(args, 200).cut("facts", facts));
    }

    if let Some(query) = arg(args, "query") {
        let needle = search::fold(query);
        let mut hits = Vec::new();
        for one in crate::canon::fact::for_profile(conn, profile_id)? {
            if !search::matches(&one.body, &needle) {
                continue;
            }
            let title = crate::note::get(conn, &one.note_id)?.and_then(|c| c.title);
            hits.push(json!({
                "fact": one.id, "card": one.note_id, "card_title": title, "section": one.section,
                "text": one.body, "layer": one.layer, "status": one.status, "when": one.when,
                "source": one.source,
            }));
        }
        return compact(&Page::of(args, 100).cut("facts", hits));
    }

    if let Some(card) = card {
        let seen = view::card(conn, &card.id)?;
        let kind = config.card_kind(&seen.card.kind);
        // The playlists a release can be put in, said with the section that
        // reads them (v0.251, ADR 0146): they are rows of their own, and an
        // agent that is to choose among them has to see them.
        let playlists = if kind.is_some_and(|k| {
            k.sections
                .iter()
                .any(|s| s.shape == crate::profile::config::SectionShape::Playlists)
        }) {
            crate::playlist::kept(conn, &seen.card.profile_id)?
        } else {
            Vec::new()
        };
        // A long card is read in parts (v0.144, FR-18 18.5): its head and
        // counts alone, one section, one state, a page of facts.
        if args.get("summary").and_then(Value::as_bool) == Some(true) {
            let counts: Vec<Value> = kind
                .map(|k| {
                    k.sections
                        .iter()
                        .map(|s| {
                            let held = seen.facts.iter().filter(|r| r.fact.section == s.key);
                            let mut counted = json!({
                                "key": s.key, "label": s.label, "shape": s.shape,
                                "facts": held.clone().count(),
                                "drafts": held.filter(|r| r.fact.status == crate::canon::FactStatus::Draft).count(),
                            });
                            if s.shape == crate::profile::config::SectionShape::Playlists {
                                counted["playlists"] = playlists.len().into();
                            }
                            counted
                        })
                        .collect()
                })
                .unwrap_or_default();
            return compact(&json!({
                "id": seen.card.id, "kind": seen.card.kind, "title": seen.card.title,
                "aliases": seen.card.aliases, "layer": seen.card.layer,
                "lives_at_work": seen.card.work_id, "note": seen.card.body,
                "total_facts": seen.facts.len(), "relations": seen.relations.len(),
                "sections": counts,
            }));
        }
        let wanted_section = arg(args, "section");
        let wanted_status = match arg(args, "status") {
            Some(word) => Some(
                crate::canon::FactStatus::from_word(word)
                    .ok_or_else(|| Error::refused("canon.unknownStatus").param("status", word))?,
            ),
            None => None,
        };
        let narrowed: Vec<&view::ReadFact> = seen
            .facts
            .iter()
            .filter(|read| lens.is_none_or(|lens| read.lenses.contains(&lens)))
            .filter(|read| wanted_section.is_none_or(|key| read.fact.section == key))
            .filter(|read| wanted_status.is_none_or(|status| read.fact.status == status))
            .collect();
        let total_facts = narrowed.len();
        let offset = args.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize;
        let limit = args
            .get("limit")
            .and_then(Value::as_u64)
            .map(|n| n as usize);
        let page: Vec<&&view::ReadFact> = narrowed
            .iter()
            .skip(offset)
            .take(limit.unwrap_or(usize::MAX))
            .collect();
        let has_more = offset + page.len() < total_facts;
        let facts: Vec<Value> = page
            .into_iter()
            .map(|read| {
                let one = &read.fact;
                json!({
                    "id": one.id, "section": one.section, "text": one.body, "layer": one.layer,
                    "status": one.status, "retired_because": one.retired_reason,
                    "source": one.source, "when": one.when, "only_for_work": one.scope_work_id,
                    "data": one.data, "read_by": read.lenses,
                })
            })
            .collect();
        let relations: Vec<Value> = seen
            .relations
            .iter()
            .filter(|relation| lens.is_none_or(|lens| relation.lenses.contains(&lens)))
            .map(|relation| {
                json!({
                    "card": relation.other_id, "title": relation.other_title,
                    "kind": relation.link.kind, "is": relation.label, "layer": relation.link.layer,
                    "section": relation.section,
                })
            })
            .collect();
        if lens.is_some_and(|lens| !seen.lenses.contains(&lens)) {
            return Ok(
                "This card is not seen through that lens: publicly it does not exist.".into(),
            );
        }
        return compact(&json!({
            "id": seen.card.id, "kind": seen.card.kind, "title": seen.card.title,
            "aliases": seen.card.aliases, "layer": seen.card.layer,
            "lives_at_work": seen.card.work_id, "note": seen.card.body,
            "role": seen.card.role, "part": seen.card.part, "being": seen.card.being,
            "groups": crate::canon::cast::groups_of(conn, &seen.card.id)?,
            "description_for_pictures": seen.card.prompt, "description_stale": seen.prompt_stale,
            "sections": kind.map(|k| k.sections.iter().map(|s| {
                let mut said = json!({
                    "key": s.key, "label": s.label, "shape": s.shape, "read_by": s.lenses,
                });
                if s.shape == crate::profile::config::SectionShape::Playlists
                    && wanted_section.is_none_or(|key| key == s.key)
                    && lens.is_none_or(|lens| s.read_by(lens))
                {
                    said["playlists"] = playlists.iter().map(|one| json!({
                        "title": one.title, "kind": one.kind, "topic": one.topic, "rule": one.rule,
                    })).collect();
                }
                said
            }).collect::<Vec<_>>()),
            "facts": facts,
            "total_facts": total_facts,
            "has_more": has_more,
            "relations": relations,
            "pictures": seen.pictures.iter().map(|p| json!({
                "role": p.kind, "path": p.path, "of_fact": p.canon_fact_id,
            })).collect::<Vec<_>>(),
            "appears_in": seen.appearances,
        }));
    }

    let groups = crate::shelf::views(conn, profile_id, crate::shelf::Holds::Characters)?;
    let only = match arg(args, "group") {
        Some(named) => Some(
            crate::shelf::find(conn, profile_id, crate::shelf::Holds::Characters, named)?
                .ok_or_else(|| Error::refused("shelf.groupUnknown").param("group", named))?,
        ),
        None => None,
    };
    let mut cards = view::cards(
        conn,
        profile_id,
        &view::CardFilter {
            kind: arg(args, "kind").map(str::to_owned),
            ..view::CardFilter::default()
        },
    )?;
    if let Some(only) = &only {
        cards.retain(|card| {
            groups
                .iter()
                .any(|group| group.shelf.id == only.id && group.note_ids.contains(&card.id))
        });
    }
    let characters: std::collections::BTreeMap<String, crate::canon::cast::Character> =
        crate::canon::cast::characters(conn, profile_id, false)?
            .into_iter()
            .map(|one| (one.card.id.clone(), one))
            .collect();
    // The cards a page at a time (v0.171): a world of five hundred cards is
    // walked, not swallowed. Short, they are their names alone - and the
    // vocabulary of kinds and shapes, said once, is left out.
    let page = Page::of(args, 200);
    let root = index.root(config);
    if page.summary {
        let mut answer = page.cut(
            "cards",
            cards
                .iter()
                .map(|c| json!({ "id": c.id, "kind": c.kind, "title": c.title, "layer": c.layer }))
                .collect(),
        );
        answer.insert("has_root_card".into(), json!(root.is_some()));
        answer.insert(
            "root_card_id".into(),
            json!(root.map(|card| card.id.clone())),
        );
        return compact(&answer);
    }
    // Whether the space has its passport, and what each shape of section
    // carries beside an entry's words (v0.144).
    let schemas: Map<String, Value> = [
        SectionShape::Facts,
        SectionShape::Slots,
        SectionShape::Playlists,
        SectionShape::Details,
        SectionShape::Palette,
        SectionShape::Marks,
        SectionShape::Styles,
        SectionShape::Bans,
        SectionShape::Branding,
        SectionShape::Quotas,
        SectionShape::Bank,
    ]
    .into_iter()
    .map(|shape| {
        let said = serde_json::to_value(shape).unwrap_or_default();
        let key = said.as_str().unwrap_or_default().to_owned();
        (key, section_schema(shape))
    })
    .collect();
    let listed = page.cut(
        "cards",
        cards
            .iter()
            .map(|c| {
                let mut said = json!({
                    "id": c.id, "kind": c.kind, "title": c.title, "aliases": c.aliases,
                    "layer": c.layer, "lives_at_work": c.work_title, "facts": c.facts,
                    "drafts": c.drafts, "open": c.open,
                });
                if let Some(one) = characters.get(&c.id) {
                    said["role"] = json!(one.role);
                    said["part"] = json!(one.part);
                    said["being"] = json!(one.being);
                    said["groups"] = groups
                        .iter()
                        .filter(|group| group.note_ids.contains(&c.id))
                        .map(|group| json!(group.shelf.name))
                        .collect();
                }
                said
            })
            .collect(),
    );
    let mut answer = json!({
        "has_root_card": root.is_some(),
        "root_card_id": root.map(|card| card.id.clone()),
        "section_schemas": schemas,
        "kinds": config.note_kinds.iter().filter(|k| k.is_card()).map(|k| json!({
            "key": k.key, "label": k.label, "root": k.root, "character": k.character,
            "sections": k.sections.iter().map(|s| json!({
                "key": s.key, "label": s.label, "shape": s.shape, "read_by": s.lenses,
            })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "relation_kinds": config.relation_kinds,
        "groups": groups.iter().map(|group| json!({
            "name": group.shelf.name, "characters": group.note_ids.len(),
        })).collect::<Vec<_>>(),
    });
    if let Some(object) = answer.as_object_mut() {
        object.extend(listed);
    }
    compact(&answer)
}

/// The keys a fact's data may hold, by the shape of its section: the list
/// the write is checked against, so the two cannot drift apart.
fn data_keys() -> String {
    format!(
        "What a section of another shape carries: {}",
        [
            SectionShape::Slots,
            SectionShape::Details,
            SectionShape::Palette,
            SectionShape::Marks,
            SectionShape::Styles,
        ]
        .into_iter()
        .map(|shape| crate::canon::fact::data_keys(shape).join("/"))
        .collect::<Vec<_>>()
        .join(", ")
    )
}

/// What a client is told of `propose_canon`.
pub(super) fn propose_canon_told() -> Told {
    Told::new(
        "Propose cards, facts and relations for the canon, applied with one click or item by \
         item. Read `canon` first: a fact the canon holds is not proposed again, a sharper \
         wording is a `refine` of its id, a fact no longer true is a `retire` with a reason, \
         and a fact that contradicts the canon says so in `contradicts` — the person sees \
         both before applying. Name cards by id, exact name, or the `handle` of a card \
         proposed in the same call. `work` is the work the facts were read from: each fact \
         with no other source cites it (quote the line in `line`), and a card with \
         `on_work: true` lives at it. Sections are the kind's keys (see `canon`); an item \
         the canon has no place for is named and left out. `pictures` attach files on this \
         machine to a card - or to one fact of it, an outfit - with a role; `descriptions` \
         write what a generator is told about a card, in English, from the facts it \
         holds (read the card first). `card_updates` rename a card, give it other names, a \
         layer or a summary (`note`) - `card: \"root\"` is the passport, and a second \
         passport proposed in `cards` updates the one standing. A fact can also be `move`d \
         to another section or `delete`d, and a `refine` with a `section` files it \
         elsewhere; a new fact the card nearly holds already comes back marked \
         `similar_to`. A character's card, new or updated, also takes a `role`, a `part`, a \
         `being` and its `groups` by name - the whole list, a group nobody has made is made. \
         A relation with `action: \"delete\"` is taken away. Nothing is \
         written until the person applies it.",
        json!({
            "work": text_arg("The work the facts were read from: its id or exact title, optional"),
            "cards": {
                "type": "array",
                "description": "New cards",
                "items": { "type": "object", "properties": {
                    "handle": text_arg("How facts and relations of this call name it: new-1"),
                    "kind": text_arg("A kind of card"),
                    "title": text_arg("Its name"),
                    "aliases": { "type": "array", "items": { "type": "string" }, "description": "Other forms of the name the texts use" },
                    "layer": text_arg("public, internal or inWorks: who may know the card exists"),
                    "on_work": { "type": "boolean", "description": "It lives only in `work` — a hero of that one work" },
                    "note": text_arg("Its free note, optional"),
                    "role": text_arg("For a character: the line under its name, short - who they are in the story"),
                    "part": { "type": "string", "enum": ["main", "supporting", "episodic"], "description": "For a character: how much of the story it carries" },
                    "being": { "type": "string", "enum": ["human", "animal", "other"], "description": "For a character: what it is" },
                    "groups": { "type": "array", "items": { "type": "string" }, "description": "For a character: every group it is in, by name" },
                }, "required": ["kind", "title"] },
            },
            "facts": {
                "type": "array",
                "description": "Facts to add, refine or retire",
                "items": { "type": "object", "properties": {
                    "change": { "type": "string", "enum": ["add", "refine", "retire", "move", "delete"] },
                    "card": text_arg("For `add`: a card id, name, handle, or root"),
                    "fact": text_arg("For `refine`, `retire`, `move` and `delete`: the fact's id"),
                    "section": text_arg("For `add` and `move`: a section key of the card's kind; for `refine`, where it is filed now"),
                    "text": text_arg("The fact, one short statement"),
                    "layer": text_arg("public, internal or inWorks"),
                    "status": text_arg("open for a live zone, left open on purpose; anything else is kept as a draft until the person settles it"),
                    "line": text_arg("The line of `work` it was read off, quoted"),
                    "document": text_arg("Or: the document it comes from, as named"),
                    "decision": text_arg("Or: the decision it comes from, as named"),
                    "when": text_arg("When it happened in the world, in words"),
                    "sort": text_arg("Where it sorts: YYYY, YYYY-MM or YYYY-MM-DD"),
                    "reason": text_arg("For `retire`: why it is no longer true"),
                    "data": { "type": "object", "description": data_keys(), "additionalProperties": true },
                    "contradicts": { "type": "array", "items": { "type": "object", "properties": {
                        "fact": text_arg("The id of a fact of the canon"),
                        "why": text_arg("One line"),
                    } } },
                } },
            },
            "relations": {
                "type": "array",
                "description": "Relations between cards; a pair already related is redrawn",
                "items": { "type": "object", "properties": {
                    "from": text_arg("A card id, name or handle"),
                    "to": text_arg("A card id, name or handle"),
                    "kind": text_arg("A kind of relation"),
                    "label": text_arg("What `to` is to `from`"),
                    "back_label": text_arg("What `from` is to `to`"),
                    "layer": text_arg("public, internal or inWorks"),
                    "action": { "type": "string", "enum": ["upsert", "delete"], "description": "delete takes the relation between the two away; upsert (the default) draws or redraws it" },
                }, "required": ["from", "to"] },
            },
            "card_updates": {
                "type": "array",
                "description": "Cards of the canon changed",
                "items": { "type": "object", "properties": {
                    "card": text_arg("A card id, name or alias, or root for the passport"),
                    "title": text_arg("Its new name"),
                    "aliases": { "type": "array", "items": { "type": "string" }, "description": "Its other names, the whole list" },
                    "layer": text_arg("public, internal or inWorks"),
                    "note": text_arg("Its summary, the card's free note, whole"),
                    "role": text_arg("For a character: the line under its name, short - who they are in the story"),
                    "part": { "type": "string", "enum": ["main", "supporting", "episodic"], "description": "For a character: how much of the story it carries" },
                    "being": { "type": "string", "enum": ["human", "animal", "other"], "description": "For a character: what it is" },
                    "groups": { "type": "array", "items": { "type": "string" }, "description": "For a character: every group it is in, by name" },
                    "on_work": { "type": "boolean", "description": "true: it lives at `work`; false: it lives at no work" },
                }, "required": ["card"] },
            },
            "pictures": {
                "type": "array",
                "description": "Pictures to attach, copied into the workspace when kept",
                "items": { "type": "object", "properties": {
                    "path": text_arg("The file: an absolute path on this machine, JPEG, PNG, WebP, GIF or AVIF"),
                    "card": text_arg("The card it shows: an id, name or handle"),
                    "fact": text_arg("Or: the id of the fact it shows - an outfit; the card is the fact's"),
                    "role": text_arg("portrait, reference, outfit, mood, still or mark; reference when absent. Portraits and references go to a generator with the card"),
                }, "required": ["path"] },
            },
            "descriptions": {
                "type": "array",
                "description": "What a generator is told about a card, replacing what it is told now",
                "items": { "type": "object", "properties": {
                    "card": text_arg("A card id or name"),
                    "text": text_arg("The description, in English, from the card's appearance facts"),
                }, "required": ["card", "text"] },
            },
        }),
        &[],
    )
}

/// `propose_canon`: cards, facts, relations, pictures and descriptions for
/// the canon.
pub(super) fn propose_canon(call: &Call) -> Result<String> {
    let Call {
        conn,
        session,
        profile,
        args,
        ..
    } = *call;
    let found = match arg(args, "work") {
        Some(named) => Some(find_work(conn, &profile.id, named)?),
        None => None,
    };
    let defaults = crate::canon::proposal::Defaults {
        card_id: None,
        work_id: found.as_ref().map(|w| w.id.clone()),
        version_id: found.as_ref().and_then(|w| w.current_version_id.clone()),
    };
    let package =
        crate::canon::proposal::read(conn, &profile.id, &Value::Object(args.clone()), &defaults)?;
    let body = apply::render_canon(conn, &package, Speech::ENGLISH);
    let summary = format!(
        "{} card(s), {} card update(s), {} fact(s), {} relation(s), {} picture(s), {} description(s)",
        package.cards.len(),
        package.card_updates.len(),
        package.facts.len(),
        package.links.len(),
        package.pictures.len(),
        package.descriptions.len()
    );
    // A new fact the card nearly holds is said back to the agent
    // (v0.144), beside what it proposed.
    let similar: Vec<String> = package
        .facts
        .iter()
        .enumerate()
        .filter_map(|(index, fact)| {
            fact.similar_to.as_ref().map(|held| {
                format!(
                    "fact {} is similar_to {} ({}): {}",
                    index + 1,
                    held.fact_id,
                    held.section,
                    held.text
                )
            })
        })
        .collect();
    let dropped: Vec<String> = package
        .dropped
        .iter()
        .map(|reason| {
            let code = reason.key.strip_prefix("refusal.").unwrap_or(&reason.key);
            crate::error::english(code, &reason.params)
        })
        .collect();
    deliver(
        conn,
        &profile.id,
        session,
        found.as_ref(),
        Proposal::Canon { package },
        &body,
        None,
    )?;
    let mut answer = format!(
        "Proposed {summary} for the canon. It waits in the chat {}; the person applies it whole or item by item.",
        if found.is_some() {
            "on the work"
        } else {
            "named after you"
        }
    );
    if !dropped.is_empty() {
        answer.push_str(&format!(" Left out: {}.", dropped.join("; ")));
    }
    if !similar.is_empty() {
        answer.push_str(&format!(" Marked: {}.", similar.join("; ")));
    }
    Ok(answer)
}
