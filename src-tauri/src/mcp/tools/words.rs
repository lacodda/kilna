//! The register of repeats and the words proposed for the record.

use serde_json::{Value, json};

use crate::assistant::proposal::Proposal;
use crate::error::{Error, Result};
use crate::mcp::call::{Call, Page, arg, compact, find_work};
use crate::mcp::deliver::deliver;
use crate::mcp::schema::{Told, limit_arg, offset_arg, short_arg, text_arg};
use crate::work::version;

/// What a client is told of `register`.
pub(super) fn register_told() -> Told {
    Told::new(
        "The register of repeats: what this body of work has already spent. Without \
         arguments: every word of the record — its word and forms, its kind (noun, adjective, \
         verb and phrase are wording, found in a text by stem; image, scene and pattern are \
         meanings, tied to the works that carry them by name), its strictness (ban, limit, \
         rare; null for a word that is not spent - only sung its own way), how it is \
         sung, topic and note, and `uses`: how many works carry it now. With `text` or \
         `work`: that text checked against it — the terms it takes word for word and how \
         often, and the words it leans on within itself; with `work`, also `guard`: the songs \
         out or booked that the work's song shares a spent term (orange) or a rare word \
         (red within 90 days, orange before) with, and the words kept on purpose. Read it \
         before writing or judging a text; a meaning told in other words is yours to catch. \
         The record comes a page at a time, in `terms`, with `total`, `limit`, `offset` and \
         `has_more`, each the word, its kind, its strictness and its uses; `summary: false` \
         gives them whole (v0.238); \
         `term` reads one word whole, by its id or the word itself, with the works that \
         carry it.",
        json!({
            "text": text_arg("A text to check against the register"),
            "work": text_arg("A work whose current text to check: its id, or its exact title"),
            "term": text_arg("One word of the record, by its id or the word itself: read whole"),
            "limit": limit_arg(100),
            "offset": offset_arg(),
            "summary": short_arg("each word whole: its forms, topic, note and how it is sung"),
        }),
        &[],
    )
}

/// `register`: the register of repeats (ADR 0044) - the whole of it, or a
/// text checked against it. The marks are the window's; an agent is given
/// what was found.
pub(super) fn register(call: &Call) -> Result<String> {
    let Call {
        conn,
        profile,
        args,
        ..
    } = *call;
    let text = match (arg(args, "text"), arg(args, "work")) {
        (Some(text), _) => Some(text.to_owned()),
        (None, Some(named)) => {
            let found = find_work(conn, &profile.id, named)?;
            let current = match found.current_version_id.as_deref() {
                Some(id) => version::get(conn, id)?,
                None => None,
            };
            Some(current.map(|v| v.body).unwrap_or_default())
        }
        (None, None) => None,
    };
    match text {
        Some(text) => {
            let checked = crate::register::check::text(conn, &profile.id, &text, false)?;
            // For a work, what the guard says too: the songs out or
            // booked it shares a spent term or a rare word with.
            let guard = match arg(args, "work") {
                Some(named) => {
                    let found = find_work(conn, &profile.id, named)?;
                    let today = crate::time::now();
                    crate::register::guard::of_work(conn, &found.id, &today[..10])?
                }
                None => None,
            };
            compact(&json!({
                "terms": checked.terms,
                "repeats": checked.repeats,
                "guard": guard,
            }))
        }
        None => {
            let entries = crate::register::entries(conn, &profile.id)?;
            // One word whole, with the works that carry it.
            if let Some(named) = arg(args, "term") {
                let entry = entries
                    .iter()
                    .find(|entry| entry.term.id == named)
                    .or_else(|| {
                        entries.iter().find(|entry| {
                            entry.term.word.to_lowercase() == named.trim().to_lowercase()
                        })
                    })
                    .ok_or_else(|| Error::refused("mcp.unknownTerm").param("term", named))?;
                let mut whole = serde_json::to_value(entry)?;
                if let Some(object) = whole.as_object_mut() {
                    object.insert(
                        "works".into(),
                        serde_json::to_value(crate::register::uses(conn, &entry.term.id)?)?,
                    );
                }
                return compact(&whole);
            }
            let page = Page::short(args, 100);
            let terms: Vec<Value> = entries
                .iter()
                .map(|entry| {
                    if page.summary {
                        Ok(json!({
                            "id": entry.term.id, "word": entry.term.word,
                            "kind": entry.term.kind,
                            "strictness": entry.term.strictness, "uses": entry.uses,
                        }))
                    } else {
                        serde_json::to_value(entry)
                    }
                })
                .collect::<std::result::Result<_, _>>()?;
            compact(&page.cut("terms", terms))
        }
    }
}

/// What a client is told of `timing`.
pub(super) fn timing_told() -> Told {
    Told::new(
        "When each line of a song is sung (v1.36): `lines`, each with its number, its text and \
         the seconds it starts and ends at. Ask it of the work you are cutting from - the \
         song, its clip, its audio release - and the seconds are on that work's own clock. \
         They come from the word alignment laid as `*.alignment.json` in the work's folder \
         or its song's, matched to the song's current text. `offset` is how far the \
         recording runs ahead of the work, taken off already; null means the file does not \
         say, and a video that opens later than its track is out by that much. The numbers \
         are what `lines` of a stretch in `propose_work` takes.",
        json!({ "work": text_arg("The work, by id or exact title") }),
        &["work"],
    )
}

/// `timing`: the lines of a song with the seconds they are sung at.
pub(super) fn timing(call: &Call) -> Result<String> {
    let Call {
        conn,
        profile,
        config,
        args,
        ..
    } = *call;
    let named = crate::mcp::call::required(args, "work")?;
    let work = find_work(conn, &profile.id, named)?;
    compact(&serde_json::to_value(super::cuts::sung(
        conn, config, &work,
    )?)?)
}

/// What a client is told of `propose_words`.
pub(super) fn propose_words_told() -> Told {
    Told::new(
        "Propose words for the owner's record, applied in one click: a phrase to keep \
         (`phrase`: true; a `shelf` by name - made when there is none), how a word is sung \
         (`sung`: [{written, sung}] - the stress as a capital vowel, a respelling as a \
         changed letter; for a homograph, the reading the song means), a term for the \
         register (`strictness`: ban, limit or rare), and the works a meaning is in \
         (`works`: ids, exact titles or `{title, line}` with the line that says it, for an image or a scene the texts say in other \
         words). A plain string is a phrase to keep. A word the record already keeps is \
         CHANGED by what is proposed: a `strictness` takes the place of the one it has \
         (`null` unspends it), `forms` join the ones it has (or take their place with \
         `replace_forms`: true), `kind`, `topic` and `note` are written over, `works` are \
         named for it - and the proposal says each change, was and becomes, for the person \
         to read. `action`: delete takes a word out of the record (into the trash); \
         `action`: split with `into`: [..] makes a word that is several into them, each \
         with what the one held. One `word` is one thing a text can say: synonyms go in \
         `forms`, and two things written as one with a comma or a slash are warned about. \
         A phrase already kept in the same words is not kept twice. It waits in the chat \
         on `work` when one is named, or in the chat named after you.",
        json!({
            "words": {
                "type": "array",
                "description": "The words: a string for a phrase to keep, or {word, action?, into?, forms?, replace_forms?, kind?, topic?, phrase?, shelf?, sung?, strictness?, works?, note?}",
                "items": {}
            },
            "work": text_arg("The work the words come from, by id or exact title; optional"),
            "note": text_arg("One sentence on what was proposed and why, optional"),
        }),
        &["words"],
    )
}

/// `propose_words`: words for the record - phrases to keep, ways of singing,
/// terms for the register.
pub(super) fn propose_words(call: &Call) -> Result<String> {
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
    let raw = args
        .get("words")
        .cloned()
        .ok_or_else(|| Error::refused("mcp.missingArg").param("key", "words"))?;
    let package = crate::register::proposal::read(conn, &profile.id, &raw)?;
    if package.is_empty() {
        return Err(Error::refused("words.noWords"));
    }
    let body = crate::register::proposal::render(&package);
    let count = package.words.len();
    let dropped = package.dropped.len();
    let changes = package.words.iter().filter(|word| word.known).count();
    let warned = package.warnings.len();
    deliver(
        conn,
        &profile.id,
        session,
        found.as_ref(),
        Proposal::Words { package },
        &body,
        arg(args, "note"),
    )?;
    let mut answer = format!(
        "Proposed {count} word{} for the record. It waits in the chat {}; the person keeps it whole or word by word.",
        if count == 1 { "" } else { "s" },
        if found.is_some() {
            "on the work"
        } else {
            "named after you"
        }
    );
    if changes > 0 {
        answer.push_str(&format!(
            " {changes} of them the record already keeps: the chat says what changes."
        ));
    }
    if warned > 0 {
        answer.push_str(&format!(
            " {warned} word(s) read as several, written with a comma or a slash: one \
             `word` is one thing - put synonyms in `forms`, or split them."
        ));
    }
    if dropped > 0 {
        answer.push_str(&format!(" {dropped} item(s) were left out: read the chat."));
    }
    Ok(answer)
}
