//! A work prepared before it is written: the order and its boards.

use serde_json::{Value, json};

use crate::assistant::apply;
use crate::assistant::proposal::Proposal;
use crate::error::{Error, Result};
use crate::mcp::call::{Call, arg, compact, find_work, required};
use crate::mcp::deliver::deliver;
use crate::mcp::schema::{Told, text_arg, work_arg};
use crate::profile;
use crate::speech::Speech;

/// What a client is told of `brief`.
pub(super) fn brief_told() -> Told {
    Told::new(
        "The order a writer works from, for a work prepared on a conception - a song, a \
         chapter, an episode (`conception` of its kind in `workspace`). `order` is the whole \
         order in markdown, the same text the person copies out of kilna: the idea, the \
         brief in the author's words, the texts it keeps to (a song's style prompt), the \
         fields, each board as its rule reads it - the scenario to write by, those to \
         choose from or combine, or every one not turned down - the notes and phrases \
         attached with how each is sung, the channel's voice and the canon the work is \
         about, and the register of what is worn out. `order` is null while nothing of the \
         conception is written. `boards` are the boards themselves: each card with its id, \
         kind, topic, where it came from (own, refined, ai), the person's verdict (star: \
         wanted; rejected: not that; none), the entry of the library it links to and its \
         fields; the directions the last run offered; and `elsewhere`, the other works each \
         entry already worked in. In `order` a quote stands word for word only with where \
         it was checked. Write from `order`, and answer with `propose_version` - the text \
         in the role it is written in - or `propose_work` given `work`.",
        json!({ "work": work_arg() }),
        &["work"],
    )
}

/// `brief`: the order a writer works from, and the boards it was laid out
/// on.
pub(super) fn brief(call: &Call) -> Result<String> {
    let Call {
        conn,
        profile,
        config,
        args,
        ..
    } = *call;
    let found = find_work(conn, &profile.id, required(args, "work")?)?;
    let conception = config.require_conception(&found.kind)?;
    // Nothing written yet is a conception still to be written, not a
    // mistake: the boards are there to read all the same.
    let order = match crate::conception::order(conn, &found) {
        Ok(order) => Value::from(order),
        Err(error)
            if error
                .refusal()
                .is_some_and(|r| r.code == "conception.empty") =>
        {
            Value::Null
        }
        Err(error) => return Err(error),
    };
    let boards: Vec<Value> = crate::board::boards(conn, &found)?
        .into_iter()
        .map(|view| {
            let laid = config.board(&view.board);
            json!({
                "key": view.board,
                "label": laid.map(|board| &board.label),
                "rule": laid.map(|board| board.rule),
                "cards": view.cards.iter().map(|card| json!({
                    "id": card.id,
                    "kind": card.kind,
                    "topic": card.topic,
                    "source": card.source,
                    "verdict": card.verdict,
                    "entry": card.entry,
                    "fields": card.fields,
                })).collect::<Vec<_>>(),
                "directions": view.directions,
                "elsewhere": view.elsewhere,
            })
        })
        .collect();
    // The author's key, entry by entry, with the rule it is kept by
    // (v0.146, FR-10 10.1).
    let anchors: Vec<String> = config
        .fields_of(&found.kind)
        .into_iter()
        .filter(|field| field.protected)
        .filter_map(|field| found.meta.get(&field.key))
        .flat_map(profile::config::MetaFieldType::entries)
        .collect();
    compact(&json!({
        "work": found.id,
        "title": found.title,
        "kind": found.kind,
        "brief_role": conception.brief,
        "idea_field": conception.idea,
        "order": order,
        "anchors": anchors,
        "anchors_rule": "Keep every anchor as it is: do not change, move or drop one unless the author asks.",
        "boards": boards,
    }))
}

/// What a client is told of `propose_cards`.
pub(super) fn propose_cards_told() -> Told {
    Told::new(
        "Propose cards onto a board of a work's conception - the research it draws on, the \
         scenarios to write it by, and whatever else the craft lays out (`boards` in \
         `workspace`, and the boards a kind's `conception` names). Each card names its \
         `kind`, which may be left out on a board of one kind, its `fields` by the keys of \
         that kind, and optionally a `topic` to group it under - one of the board's topics, \
         or a new one of a few words. A kind marked `library` names its work of culture \
         under `entry` - `title`, `author`, `year`, `medium` (a key of the library's \
         `media` in `workspace`), `original` - and links to the entry of the library of \
         that name, written into it when there is none. A field of the shape `quote` is \
         somebody else's words, word for word; `proof` is the link where they were read, \
         and a quote without one reaches the writer only as its sense; a work of a medium \
         that is not `quoted` (a song) gives no quote at all; `chips` are short things to \
         keep, parted by semicolons. `starred: true` carries over a choice the person \
         already made - research they took from before. Give two to four `directions`: \
         where the next run could dig, a few words each, shown on the board to click. Read \
         `brief` first: do not repeat what stands on the board, take the starred cards as \
         the direction and keep away from the turned-down ones. A kind or a field the board \
         does not have is left out and said in the answer, the rest lands. The cards wait \
         in the chat on the work and above its board; one click puts them on the board.",
        json!({
            "work": work_arg(),
            "board": text_arg("The board, by its key: `research`, `scenarios`"),
            "cards": {
                "type": "array",
                "description": "The cards, each in the fields of a kind of the board",
                "items": { "type": "object", "properties": {
                    "kind": text_arg("A kind of card of the board; may be left out on a board of one kind"),
                    "topic": text_arg("What it is grouped under, a few words, or leave it out"),
                    "entry": {
                        "type": "object",
                        "description": "For a kind marked `library`: the work of culture the card is about",
                        "properties": {
                            "title": text_arg("Its title as it is known in the language of the work being written"),
                            "author": text_arg("Who made it, optional"),
                            "year": text_arg("When it was made, as said: 1913, c. 1308, 1880-83; optional"),
                            "medium": text_arg("A key of the library's media, optional"),
                            "original": text_arg("Its title in the language it was made in, when that differs; optional"),
                        },
                        "required": ["title"],
                    },
                    "fields": { "type": "object", "description": "What the card says, by the field keys of its kind", "additionalProperties": { "type": "string" } },
                    "starred": { "type": "boolean", "description": "The person already chose it; optional" },
                } },
            },
            "directions": { "type": "array", "description": "Two to four places the next run could dig, a few words each", "items": { "type": "string" } },
            "note": text_arg("One sentence on the choices made, optional"),
        }),
        &["work", "board", "cards"],
    )
}

/// `propose_cards`: cards onto a board of a work's conception.
pub(super) fn propose_cards(call: &Call) -> Result<String> {
    let Call {
        conn,
        session,
        profile,
        config,
        args,
    } = *call;
    let found = find_work(conn, &profile.id, required(args, "work")?)?;
    let board = config.require_board(&found.kind, required(args, "board")?)?;
    let cards = args
        .get("cards")
        .filter(|raw| raw.as_array().is_some_and(|list| !list.is_empty()))
        .ok_or_else(|| Error::refused("mcp.cardsNotArray"))?;
    let mut raw = json!({ "cards": cards });
    if let Some(directions) = args.get("directions") {
        raw["directions"] = directions.clone();
    }
    let read = crate::board::answer::read(board, config.library(), &raw, None)?;
    let count = read.cards.len();
    let left_out: Vec<String> = read
        .dropped
        .iter()
        .map(|one| format!("card {}: {} “{}”", one.card, one.part, one.value))
        .collect();
    let body = apply::render_cards(
        board,
        &read.cards,
        &read.directions,
        &read.dropped,
        Speech::ENGLISH,
    );
    let proposal = Proposal::Cards {
        work_id: found.id.clone(),
        board: board.key.clone(),
        cards: read.cards,
        directions: read.directions,
        dropped: read.dropped,
        pages: Vec::new(),
        unopened: Vec::new(),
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
        "Proposed {count} card{plural} for the board “{}” of “{}”. They wait in the chat on the work and above its board; one click puts them on the board.",
        board.label, found.title
    );
    if !left_out.is_empty() {
        said.push_str(&format!(
            " Left out, not on the board: {}.",
            left_out.join("; ")
        ));
    }
    Ok(said)
}
