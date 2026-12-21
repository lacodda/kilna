//! The tools as a client is told them: each by its name, what it is for and
//! the shape of its arguments.
//!
//! What a description promises, the function of the same name in
//! [`super::tools`] keeps: the two are read together when a tool changes.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use serde_json::{Map, Value, json};

use super::call::MOST;
use crate::error::{Error, Result};
use crate::profile::config::SectionShape;

/// One entry of the tool list, with the shape of its arguments.
fn tool(name: &str, description: &str, properties: Value, required: &[&str]) -> Value {
    // Every tool reads or proposes in one space: the one kilna last opened,
    // or the one `space` names (ADR 0077).
    let mut properties = properties;
    if let Some(map) = properties.as_object_mut() {
        map.insert(
            "space".into(),
            json!({
                "type": "string",
                "description": "A space by name, as `workspace` lists them; the one kilna last opened when left out",
            }),
        );
    }
    json!({
        "name": name,
        "description": description,
        "inputSchema": { "type": "object", "properties": properties, "required": required },
    })
}

/// Stretches of a source, each by its seconds.
fn stretches_arg(about: &str) -> Value {
    json!({
        "type": "array",
        "description": about,
        "items": { "type": "object", "properties": {
            "starts_at": { "type": "number", "description": "Seconds from the source's start" },
            "ends_at": { "type": "number", "description": "Seconds from the source's start, after `starts_at`" },
            "label": text_arg("What the stretch is, a few words, optional"),
            "source": text_arg("The work it is of, by id or exact title, when the work is made from several"),
        }, "required": ["starts_at", "ends_at"] },
    })
}

/// The layers above a picture's style, by name, each a brick id of the type
/// of that name (v0.174). An object of its own: an idea's `angle` is what
/// sets it apart, and the angle layer is a brick.
fn layers_arg() -> Value {
    let mut properties = serde_json::Map::new();
    for place in crate::cover::LAYERS {
        properties.insert(
            place.to_owned(),
            text_arg(&format!("A brick id of the `{place}` type")),
        );
    }
    json!({
        "type": "object",
        "description": "The layers above the style, by name: each a brick id of the type of its own name",
        "properties": properties,
    })
}

fn work_arg() -> Value {
    json!({ "type": "string", "description": "A work: its id, or its exact title" })
}

/// The schema of a list of scenes, the same for a package and a storyboard.
fn scenes_arg(description: &str) -> Value {
    json!({
        "type": "array",
        "description": description,
        "items": { "type": "object", "properties": {
            "position": { "type": "integer", "description": "The number on the board, from 1; after the last when omitted" },
            "section": text_arg("The part of the text it plays against: intro, verse 1, chorus"),
            "starts_at": { "type": "number", "description": "Seconds from the start of the video" },
            "ends_at": { "type": "number", "description": "Seconds from the start; not before `starts_at`" },
            "shot_type": text_arg("A key of the kind's `shot_types`"),
            "layer": text_arg("A key of the kind's `layers`"),
            "description": text_arg("What happens in the scene"),
            "blocks": { "type": "object", "description": "Prompt blocks by the kind's `scene_blocks` key, each the text a generator is given", "additionalProperties": { "type": "string" } },
            "cover_bricks": { "type": "object", "description": "The scene's own bricks over the clip's cover, by id from `styles`: style, background, composition, look, environment, angle, pose, layering, lighting, optics, grading - each a brick of the type of its own name" },
            "motion_bricks": { "type": "array", "items": { "type": "string" }, "description": "The movements of the shot, up to five brick ids of the Motion branch (`styles` with `branch`: motion); the ones the scene's picture cannot take by their contracts are left out of its loop" },
            "subject": text_arg("What the shot is of: person, object or none; left out, a person when the scene names a character and a thing otherwise"),
            "disc": { "type": "boolean", "description": "The clip's accent on a flat disc behind the subject; left out, as the clip's cover has it" },
            "ground": text_arg("What the scene's own background is to it: palette or flat; left out, palette"),
        } },
    })
}

/// How many of a long list to give at once.
fn limit_arg(default: usize) -> Value {
    json!({
        "type": "integer",
        "description": format!("At most this many; {default} by default, {MOST} at most")
    })
}

/// Where a page starts.
fn offset_arg() -> Value {
    json!({ "type": "integer", "description": "Skip this many: the `offset` of the page before plus its `limit`. 0 by default" })
}

/// The short form of a long list.
fn summary_arg(fields: &str) -> Value {
    json!({
        "type": "boolean",
        "description": format!("Leave the long texts out: only {fields}. Read one whole afterwards by its id")
    })
}

/// The short form of a reading that is short unless told otherwise.
fn short_arg(whole: &str) -> Value {
    json!({
        "type": "boolean",
        "description": format!("True unless given; false reads {whole}")
    })
}

fn text_arg(description: &str) -> Value {
    json!({ "type": "string", "description": description })
}

/// The arguments a tool takes, by its name, as its schema lists them.
static TAKES: LazyLock<BTreeMap<String, Vec<String>>> = LazyLock::new(|| {
    tools()
        .iter()
        .filter_map(|tool| {
            let name = tool["name"].as_str()?.to_owned();
            let given = tool["inputSchema"]["properties"].as_object()?;
            Some((name, given.keys().cloned().collect()))
        })
        .collect()
});

/// Refuses a call with an argument its tool does not take (v0.238), naming
/// those it does. One read past without a word was a filter that narrowed
/// nothing: `to` given to a `calendar` that had none answered with the whole
/// of it, and looked like an answer.
pub(super) fn check(tool: &str, args: &Map<String, Value>) -> Result<()> {
    let Some(takes) = TAKES.get(tool) else {
        return Ok(());
    };
    let strange: Vec<&str> = args
        .keys()
        .filter(|key| !takes.contains(key))
        .map(String::as_str)
        .collect();
    if strange.is_empty() {
        return Ok(());
    }
    Err(Error::refused("mcp.unknownArg")
        .param("tool", tool)
        .param("given", strange.join(", "))
        .param("takes", takes.join(", ")))
}

/// The tools, in the order a session uses them: learn the vocabulary, read,
/// then propose.
pub(super) fn tools() -> Vec<Value> {
    // The keys a fact's data may hold, by the shape of its section: the list
    // the write is checked against, so the two cannot drift apart.
    use crate::profile::config::SectionShape;
    let data_keys = format!(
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
    );
    vec![
        tool(
            "workspace",
            "The space served - its name, its kind, the other spaces `space` may name, and whether \
             another machine holds it, when proposals are refused - and its profile: the craft's \
             vocabulary, per kind of work. Each kind lists its \
             version roles and how each reads, its scoring axes with weights and scales, its \
             tiers, statuses and kinds of release (each with the fields a release of it goes out \
             under and the shape of its cover, 16:9 or 9:16), and, for a kind with a storyboard, \
             its kinds of shot and the prompt blocks a scene carries; whether its works go out \
             under a cover built in the constructor; whether they play under one frame (a \
             still and a loop). A kind with \
             no kind of release never goes out itself - its works go out as what is made from \
             them. Plus the overview fields, each with the kinds it belongs to, the kinds of \
             note (`note_kinds`: a phrase - `line`, one line - and a note; `material` is spent \
             by works; `library` is the library of works of culture the boards link to, with \
             the `media` an entry is in - a medium not `quoted` is never quoted), the boards \
             of a conception (`boards`: kinds of card, their fields and each field's `shape`) \
             and how many \
             works there are. Read this first: a work is judged and versioned in its own kind's \
             keys, and the other tools speak in those keys. Also the style types of the \
             dictionary (`style_types`: key, label, form, families) and the compositions \
             (`compose`): a role a composition writes - a song's style prompt - is picked from \
             phrases of the dictionary, block by block, each block with how many it takes and \
             its rule, and closes with the work's fields as the templates write them. The \
             answer is an outline (v0.238): the keys of everything, which is what the other \
             tools take, and nothing of what each says. Read a piece of it whole with `part`, a \
             kind of work whole - its roles, axes with their rubrics, tiers, statuses and \
             doors - with `kind`, or the lot with `summary: false`, which is long.",
            json!({
                "part": { "type": "string", "enum": super::tools::WORKSPACE_PARTS, "description": "One piece, whole" },
                "kind": text_arg("One kind of work, whole, by its key"),
                "summary": short_arg("everything whole: long, and `part` or `kind` is nearly always enough"),
            }),
            &[],
        ),
        tool(
            "guide",
            "The skills of this profile - its methods of critique, scoring, writing, video, covers, \
             styles, canon and release, each with when to use it. Without `skill`: the catalogue, \
             narrowed by `kind` and `scope`. With `skill`: the whole method, the message its button \
             sends, which `propose_*` tool its answer goes through, and the live context of the \
             space - each kind's axes with their rubrics, tiers, roles, statuses and doors, the \
             boards and the style types. Read the method before doing the work it describes.",
            json!({
                "skill": text_arg("A skill's key, as the catalogue lists it"),
                "work": text_arg("With `skill`: a work, by id or exact title - the skill's message written for it, and for a short its stretches, variant and build"),
                "version": text_arg("With `work`: a version of it by id, read as the body in place of the current one"),
                "scene": text_arg("With `work`: a scene of its storyboard, by number or id, for a skill about a scene"),
                "selection": text_arg("With `work`: the lines of the text a skill about a selection is about"),
                "styles": text_arg("With `work`: style bricks by id, separated by commas, for a skill that reads the styles picked"),
                "today": text_arg("With `work`: the person's day, YYYY-MM-DD, for a skill that reads the week"),
                "kind": text_arg("A work kind key: only the skills for it, and its context alone"),
                "scope": text_arg("What the skill is about: work, scene, selection, style, comment, canon, release, cover, phrases, lab, board"),
            }),
            &[],
        ),
        tool(
            "catalogue",
            "Every work in the profile with its verdict: id, title, kind, status, score total and \
             tier, whether the score is stale (the text changed since), releases out and scheduled, \
             whether the person starred it in the catalogue (`starred`, `starred_at`), when it was \
             last touched. Filter by a substring of the title, a kind, a status, or the star; \
             `query` is the line of the window's search box, so `harbour kind:audio tag:sea` \
             works in it as well. \
             The answer is a page: `works`, with `total`, `limit`, `offset` and `has_more` - ask \
             for the next with `offset`.",
            json!({
                "query": text_arg("Words of the title, in any case, and the box's fields among them: kind, status, tier, tag, stage, collection, mood, character, complexity, cover (when it last changed: 2026, 2026-12 or a day), starred - `kind:audio status:draft tag:\"by the sea\"`"),
                "kind": text_arg("A work kind key, as `workspace` lists them"),
                "status": text_arg("A status key, as `workspace` lists them"),
                "mood": text_arg("A mood key, as `workspace` lists them under `vibe`: the works that show it, their own or the one of what they were made from"),
                "character": text_arg("A character key, as `workspace` lists them under `vibe`"),
                "complexity": text_arg("A complexity key, as `workspace` lists them under `vibe`"),
                "starred": { "type": "boolean", "description": "true for only the works the person starred in the catalogue, false for only the others" },
                "limit": limit_arg(100),
                "offset": offset_arg(),
                "summary": summary_arg("id, title, kind, status, the star and when it was last touched"),
            }),
            &[],
        ),
        tool(
            "work",
            "One work as its card shows it: the fields and meta, tags, the catalogue's star \
             (`starred_at`, null when it has none), every version by role \
             (id, revision, label, length, which is current, `parent` - the id of the version \
             it was written from, when that is known), the latest score with its axes, \
             the releases, how many notes and scenes, the cover (the prompt written from its \
             concept - picture, negative and, when the title goes apart, typography - with the \
             concept itself), its `pictures` (the files a cover is picked from, the one that is \
             the cover first), for a short its stretches (`short.cuts`, each with the id and \
             the number `propose_work` corrects it by), the frame (for a kind that plays \
             under one: the still, built from the cover or written whole, the loop written \
             from its settings, the negative), \
             what it was made from (`sources`, with whether the source has moved on \
             since) and what was made from it (`derived`); for a work that never goes out \
             itself, its `publications` - everything made from it, with where each stands. \
             Bodies are not included — read one with `text`; the storyboard with `scenes`. \
             The versions come a page at a time (`limit`, `offset`; `total_versions`, \
             `has_more_versions`); `summary: true` gives the card's head alone - what it is, \
             where it stands, each role with how many versions it has and which is current, \
             and counts of the rest.",
            json!({
                "work": work_arg(),
                "limit": limit_arg(100),
                "offset": offset_arg(),
                "summary": summary_arg("id, title, kind, status, stage, tags, the star, each role with its count and current version, the latest total and counts of releases, notes, scenes, sources and derived"),
            }),
            &["work"],
        ),
        tool(
            "trials",
            "The board of an experiment - a work whose kind is a lab (see `workspace`: `lab`): \
             its anchors (what every trial keeps, word for word), and every trial by series, in \
             order - its id, `parent` (the trial it varies), `angle` (what it moves), `body` (the \
             text tried out), the bricks it was picked from, `reference` (who to listen to), \
             `outcome` (what came out once heard), `verdict` (keep, drop, or null - not judged), \
             `source` (the song's style it reworks), the anchors it has lost, how many takes it \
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
        ),
        tool(
            "text",
            "The body of a version: the current version of a role by default, or the version \
             named by id - which alone names its work too (v0.188). Plain roles come back \
             exactly as typed; markdown roles are markdown.",
            json!({
                "work": work_arg(),
                "role": text_arg("A version role key; the profile's first role when omitted"),
                "version": text_arg("A version id, to read a particular revision instead of the current one; with it, `work` may be left out"),
            }),
            &[],
        ),
        tool(
            "texts",
            "The texts of many works in one call (v0.188): the `works` named, or every work of a \
             `kind` - the oldest first, the newest with `newest: true` - each with its id, \
             title, kind, status and when it was made, the version \
             that stands for each of its roles (`text`'s answer: version, role, revision, \
             label, reads_as, created_at, body), and `missing`, the roles it has no version \
             of yet. `roles` keeps some roles only; `revisions: true` gives every version of \
             them, newest first, in place of the one that stands. It is paged by work - \
             `limit`, 50 unless given, and `offset` - for a script that reads a corpus.",
            json!({
                "works": { "type": "array", "items": { "type": "string" }, "description": "Works by id or exact title" },
                "kind": text_arg("Every work of this kind, instead of `works`"),
                "roles": { "type": "array", "items": { "type": "string" }, "description": "Only these version roles" },
                "revisions": { "type": "boolean", "description": "Every version of each role, newest first" },
                "newest": { "type": "boolean", "description": "With `kind`: the newest works first" },
                "limit": limit_arg(50),
                "offset": { "type": "integer", "description": "How many works to skip" },
            }),
            &[],
        ),
        tool(
            "scores",
            "The score history of a work, newest first: total, tier, the marks per axis, who \
             judged (empty is the author), the note, which version it judged.",
            json!({ "work": work_arg() }),
            &["work"],
        ),
        tool(
            "calendar",
            "The calendar. `releases`: every release with a date, in calendar order - what, of \
             which work, which kind, scheduled for when, released when, the link, who can still \
             see it when that is not everyone (`availability`: its `state` - unlisted, private, \
             deleted - `since` and `reason`), whether its \
             date is kept (`slot_pinned_at`); past releases included. `hour`: when it goes \
             out by the clock - `time`, `time_zone`, and `usual` when it is the rhythm's usual \
             hour for its kind and day rather than one set on the release \
             (`scheduled_time`). `closed`: the time off - \
             spans of days nothing should go out on, `starts_on`..`ends_on` both inside, and \
             why (`label`). Narrow it with `from` and `to`, both inside, or a `month`. The \
             releases come a page at a time (`total`, `limit`, `offset`, `has_more`); the rest \
             of the answer comes with the first page. A release is told short (v0.238) - what \
             it is, its day, its link, its work's tier, and `missing`, what it still lacks to \
             go out - and what is absent is empty; `summary: false` gives each whole, with the \
             texts it goes out under (`meta`). `cross_spaces` - `true` for \
             every other space, or a list of their names - adds `cross_spaces`: on the days this \
             space puts something out or plans it, what the neighbours put out or plan, in compact \
             fields only (space, date, title, cover idea, genre, mood) - to keep two channels' \
             pictures of one day apart without mixing their records. With it comes \
             `cross_spaces_queue`: what each neighbour means to put out and has given no day, \
             strongest first and no more than fifty a space, in the same fields with `month` - \
             the month of the collection it waits in, when that says one - in place of the date. \
             `what_worked`: what the space's numbers say for the next plan - by each field the \
             profile compares (a genre, a mood) and by the register's meanings, the values whose \
             releases were watched more than the usual of their door, best first, each with \
             `times` (1.8 is eighty hundredths over the usual) and `works`, how many works it \
             rests on; `releases` is how many releases have numbers, `read_at` when they were \
             last read, and `groups` is empty while there is too little to compare.",
            json!({
                "from": text_arg("The first day, YYYY-MM-DD"),
                "to": text_arg("The last day, YYYY-MM-DD"),
                "month": text_arg("A whole month, YYYY-MM, instead of `from` and `to`"),
                "limit": limit_arg(100),
                "offset": offset_arg(),
                "summary": short_arg("each release whole, with its title, description, tags and pinned comment"),
                "cross_spaces": {
                    "description": "true for every other space, or a list of their names",
                    "anyOf": [{ "type": "boolean" }, { "type": "array", "items": { "type": "string" } }],
                },
            }),
            &[],
        ),
        tool(
            "outgoing",
            "What goes out over a span of days (v0.188): each release planned for one of them, \
             in the order they go out, as the window's put-out-by-hand step gives it - \
             `release` (its id, kind, status, link, day, own time and zone, and `meta`, \
             playlists among it), `work_title`, `work_kind`, the `door` it goes out at and the \
             `links` an address of it looks like (`door_links`: its own door's alone, its usual \
             form first), `date`, `time` (its own, else the rhythm's \
             usual hour for its kind and day), `time_zone`, `offset`, `at` - the moment as an \
             instant in UTC - `takes` (what its place is handed: `video` or `audio`), `file` \
             (the work's finished file by its kind's rule, or one attached), `cover` (the \
             chosen cover), `folder`, `fields` (every field it goes out under, with its \
             value and limit) and `publisher` (v0.224: the plugin its door goes out \
             through, when one puts it out rather than a person). `skipped`: the releases of the span that are out already \
             (`released`) or lack what their place is handed (`noVideo`, `noAudio`), each with \
             its work, `release_id`, `release_kind`, `date` and its door's `links`. A span \
             is `from`..`to`, both inside, or a `month`; without either, 31 days from today \
             on the rhythm's clock. `out: true` reads the releases that are out as steps too - \
             their link, texts and cover - and `undated: true` adds the ones with no day yet, \
             after the rest; `every: true` is every release of the space, any day or none, out \
             or not, file or none. `door` keeps one kind of release, `works` some works. Paged like the \
             other long readings.",
            json!({
                "from": text_arg("The first day, YYYY-MM-DD; today when left out"),
                "to": text_arg("The last day, YYYY-MM-DD; 30 days after `from` when left out"),
                "month": text_arg("A whole month, YYYY-MM, instead of `from` and `to`"),
                "out": { "type": "boolean", "description": "The releases that are out, as steps too" },
                "undated": { "type": "boolean", "description": "The releases with no day yet, too" },
                "every": { "type": "boolean", "description": "Every release of the space, instead of a span, each read whether or not its file is here" },
                "door": text_arg("Only releases of this kind, by key (`short`, `youtube`)"),
                "works": { "type": "array", "items": { "type": "string" }, "description": "Only these works, by id or exact title" },
                "limit": limit_arg(100),
                "offset": { "type": "integer", "description": "How many to skip" },
            }),
            &[],
        ),
        tool(
            "propose_batch_prompts",
            "Propose a month's drafts written in one pass (v0.153): for each work its title, \
             its overview fields, its texts by role (a Suno prompt, a lyric) and the items of \
             the bank it takes, by name - one proposal into the chat named after you, which \
             the person applies whole after reading the checklist the space's quotas give over \
             the month as it would stand. Name the month with `collection` (an id or its exact \
             title) or `month` (YYYY-MM), so the checklist reads its works together. Read \
             `quotas`, the passport's bank and `register` first, and `calendar` for \
             `what_worked` - lean the month toward what did better than usual, a value resting \
             on two works weighed as two; a field the profile does not \
             have and a bank item it does not keep are named and left out, an unknown work or \
             role refuses the whole proposal. Nothing is written until the person applies it.",
            json!({
                "collection": text_arg("The month's collection, by id or exact title"),
                "month": text_arg("The month, YYYY-MM"),
                "works": {
                    "type": "array",
                    "description": "Each: {work (id or exact title), title?, fields?: {key: value}, versions?: [{role, body}], bank?: [item names]}",
                    "items": { "type": "object" },
                },
                "register": {
                    "type": "array",
                    "description": "Terms the month spends, kept in the register when it is applied: each {word, scope? (lyrics, title, visual_motif, sound_combo, all), note?}",
                    "items": { "type": "object" },
                },
            }),
            &["works"],
        ),
        tool(
            "propose_media",
            "Propose files you made beside kilna - takes from a music generator, pictures \
             from an image one, a rendered video - each for a work and as what (v0.156). One \
             proposal into the chat named after you; applied by the person, each file is \
             checked, moved into its work's folder (made if it is not there yet) under a name \
             of the work's, and given its role: `final_audio` and `video` become the work's \
             finished file where the kind's rule takes such a file, `final_cover` its cover, \
             `candidate_cover` a picture beside the cover to choose from, `candidate_audio` a \
             take kept in its folder's `candidates`, `asset` a file that only lies in its \
             folder. A path must be a whole path to a file on this machine; a file of the \
             wrong kind for its role refuses the whole proposal. Nothing moves until the \
             person applies it.",
            json!({
                "items": {
                    "type": "array",
                    "description": "Each: {work (id or exact title), path (whole), role: candidate_audio | final_audio | candidate_cover | final_cover | video | asset, rename_to_work?: true, reason?: why it is that work's, confidence?: 0..1}",
                    "items": { "type": "object" },
                },
            }),
            &["items"],
        ),
        tool(
            "quotas",
            "The space's rules checked over works (v0.151): the facts of the passport's quotas \
             section, each a machine predicate - a field, a metric, a comparison, the works it \
             reads, warn or error. Give `work` for one work, `collection` (an id or its exact \
             title) for a collection's works together, `month` (YYYY-MM) for the works going \
             out or planned that month and the ones with no day yet in a collection of it, or \
             nothing for the whole space. Returns how many rules \
             were asked and works measured, and each breach: the rule, the work (none for the \
             works together), what was measured, the value counted or the words found, and \
             what the rule wants. Check a month's drafts before proposing them.",
            json!({
                "work": work_arg(),
                "collection": text_arg("A collection, by id or exact title"),
                "month": text_arg("A month, YYYY-MM"),
            }),
            &[],
        ),
        tool(
            "notes",
            "Notes in the profile, newest first — all of them, or those of one work, or the \
             phrases of one shelf. A phrase and a note are notes of their kinds (see \
             `workspace`: `note_kinds`): a kind marked `line` is a phrase - a word, a line, a \
             quote with `attribution`, whose words it is - and comes with `shelves`, the \
             owner's shelves it stands on, `sung_in`, how many works already say it, and \
             `sung`, how its forms are sung where the record says so (the stress as a capital \
             vowel: write a lyric with these spellings, the plain ones in public text). A kind \
             marked `material` is spent by works, and each of its notes says where it stands \
             in `state`: fresh, used (by the work it names), parked or dropped. An entry of \
             the kind marked `library` is a work of culture: its `title`, its author as \
             `attribution`, its other titles as `aliases`, its `medium` and `year`. Without \
             arguments, also `shelves`: every shelf in the owner's order with how many \
             phrases it holds. The notes come a page at a time, in `notes`, with `total`, \
             `limit`, `offset` and `has_more`; `summary` leaves the bodies out; `note` reads \
             one note whole, by its id or its exact title; `tags` keeps the notes that carry \
             every one of the tags named.",
            json!({
                "work": work_arg(),
                "query": text_arg("A substring of the title, the body or whose words they are"),
                "kind": text_arg("Only notes of this kind, as `workspace` lists them"),
                "state": text_arg("Only notes in this state: fresh, used, parked or dropped"),
                "shelf": text_arg("Only the phrases on this shelf, by id or by name"),
                "tags": { "type": "array", "items": { "type": "string" }, "description": "Only the notes carrying every one of these tags" },
                "note": text_arg("One note, by its id or its exact title: read whole"),
                "limit": limit_arg(50),
                "offset": offset_arg(),
                "summary": summary_arg("id, title (or the first words), kind, state, tags, the length of the body and when it was last touched"),
            }),
            &[],
        ),
        tool(
            "register",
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
        ),
        tool(
            "styles",
            "The style dictionary: the bricks a prompt is built from. A brick of a type of \
             phrase (`form: phrase` in `workspace`) is one phrase the generator reads word for \
             word - `phrase` - with what it means for a person, `explanation` per language, and \
             when to take it. Each brick has its id, type, family, whether it is one of the \
             channel's house bricks, where it came from (the starter set, changed, or the \
             owner's own) and its status (only `ready` ones are offered for a prompt), whether \
             the owner starred it, and its `branch`: `picture` for what a still picture is built \
             from, `motion` for the movements of an animated frame (the form `motion`: what \
             moves, how much, how often, and what stays still), or the key of the composition \
             that writes a text out of it. Narrow by `branch`, by `type`, by `composition` (its \
             types, in its order) or by `query` (a substring of the name, the phrase or the \
             explanation, in any language). Without any of them: each type with its branch and \
             how many bricks it has. The bricks come a page at a time (`bricks`, with `total`, \
             `limit`, `offset`, `has_more`); `summary` leaves the phrases and explanations \
             out; `brick` reads one whole by its id.",
            json!({
                "brick": text_arg("One brick, by its id: read whole"),
                "limit": limit_arg(100),
                "offset": offset_arg(),
                "summary": summary_arg("id, type, name, family, status, branch, whether it is a house brick and starred"),
                "branch": text_arg("`picture`, `motion` or a composition key"),
                "type": text_arg("A style type key, as `workspace` lists them"),
                "composition": text_arg("A composition key, as `workspace` lists them"),
                "query": text_arg("A case-insensitive substring of the name, the phrase or the explanation"),
            }),
            &[],
        ),
        tool(
            "propose_words",
            "Propose words for the owner's record, applied in one click: a phrase to keep \
             (`phrase`: true; a `shelf` by name - made when there is none), how a word is sung \
             (`sung`: [{written, sung}] - the stress as a capital vowel, a respelling as a \
             changed letter; for a homograph, the reading the song means), a term for the \
             register (`strictness`: ban, limit or rare), and the works a meaning is in \
             (`works`: ids or exact titles, for an image or a scene the texts say in other \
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
        ),
        tool(
            "propose_short",
            "Propose what the space's shorts look like, the variant one short wears, or both - taken \
             in one click. `style` is laid over the style there (read it in `workspace` under \
             `short_style`): a block is changed by the keys it names and no others - `accent` and \
             `second` (#RRGGBB), `header` {on, title_upper, call, font}, `sign` {on, art, blink, size, \
             pulse, sway}, `ground` {color, pattern: plain|blots|dots|grid|stripes, seed, blots: \
             [{x, y, size, color: accent|second, shape: splat|drip|spray|smear}], motion}, `stamp` \
             {on, shape: stamp|plate, text, sub, art, color, angle, x, wear}, `wave` {on, kind: \
             solid|lines|bars, strip}, `karaoke` {on, font, size}, `effects` {zoom, grain, vignette, \
             glitch}, `tail` {on, seconds}. `variants` are changed by `key`, added when new, and \
             taken out by `remove_variants`; a variant names only what it replaces: label, accent, \
             second, sign_art, sign_blink, ground {pattern, seed, blots}, stamp_angle, stamp_x, wave. \
             A picture (`art`, `blink`, `sign_art`, `sign_blink`) is the text of an SVG or a data: \
             address; one read as `<kept: N chars>` stays as it is when sent back or left out. \
             `work` and `variant` propose the variant a short wears, by the variant's key - without \
             them a short wears the one the round gives the day it goes out. The frame's layout is \
             the same for every short and is not proposed. The build is started by the person.",
            json!({
                "style": {
                    "type": "object",
                    "description": "What changes of the space's short style: blocks by key, `variants`, `remove_variants`",
                },
                "work": text_arg("A short, by id or exact title: where the proposal waits, and the one `variant` is for"),
                "variant": text_arg("The key of the variant `work` is to wear"),
                "note": text_arg("One sentence on what was proposed and why, optional"),
            }),
            &[],
        ),
        tool(
            "propose_style",
            "Propose styles for the dictionary, kept in one click or one by one: new bricks of \
             any type (`type` and `name` needed) and rewrites of bricks it has (`id` from \
             `styles` - a rewrite changes only the fields it names). `description` is the words \
             a generator reads, in English; `family` a key of the type's families; `when` when \
             to reach for it; `explanation` what it gives, per language ({en, ru}); `colours` \
             #RRGGBB hex - for a lettering or a treatment of the title's letters, the one \
             ground its sample is drawn on; `sample` the CSS that sample is drawn with \
             (`font-family: 'Forum'; text-shadow: 3px 3px 0 #FF2E63`), for the eye only; `contract` when it can go into a picture: `needs` (`subject:person`, \
             `crop:min:bust` - crops run detail < head < bust < waist < full - `scenery:yes`, \
             `title:present`), `provides` (`color:mono`, `camera:moving`) and `conflicts` \
             (`camera:static`, `color:vivid`). A brick whose contract a picture does not meet is \
             left out of that picture's prompt and said, never erased. It waits in the chat on \
             `work` when one is named, or in the chat named after you.",
            json!({
                "styles": {
                    "type": "array",
                    "description": "The styles: {id?, type?, name?, description?, family?, when?, explanation?, colours?, sample?, contract?}",
                    "items": {}
                },
                "work": text_arg("The work they are for, by id or exact title; optional"),
                "note": text_arg("One sentence on what was proposed and why, optional"),
            }),
            &["styles"],
        ),
        tool(
            "scenes",
            "The storyboard of a work, in order: each scene's number, section, seconds, kind of \
             shot (a key of the kind's `shot_types`), layer (a key of the kind's `layers`), description and prompt blocks (by the kind's \
             `scene_blocks` key). The shared context is the current version of the `context` \
             role — read it with `text`. Empty for a kind with no storyboard. The scenes come \
             a page at a time (`scenes`, with `total`, `limit`, `offset`, `has_more`); `summary` \
             leaves the prompt blocks out; `scene` reads one whole by its number or id.",
            json!({
                "work": work_arg(),
                "scene": text_arg("One scene of the board, by its number or its id: read whole"),
                "limit": limit_arg(100),
                "offset": offset_arg(),
                "summary": summary_arg("id, number, section, seconds, kind of shot, layer, the first words of the description and how much is written"),
            }),
            &["work"],
        ),
        tool(
            "search",
            "Find anything by text: works by title, versions by body, notes, assistant replies, \
             comments, facts of the canon, words of the register. Each hit names the work it \
             belongs to, when it belongs to one.",
            json!({ "query": text_arg("What to look for") }),
            &["query"],
        ),
        tool(
            "propose_work",
            "Propose a whole work, or a package of changes to one, applied together with one \
             click. Without `work`: a NEW work — `kind` is required, and `title` unless it is \
             made `from` another, plus any of the rest. With `work`: a package for that work — \
             `kind` is ignored, the rest is added to it, and `title` changes its title. \
             `marks`, `tags`, `stage`, `vibe`, `star`, `status`, `tier`, `collection`, `plan` \
             and, with `work`, `current` and `cover` are its properties: each is shown as it is and as it \
             would become, kept one by one; what already stands is dropped, a word the space \
             does not have is left out and named. `from` makes a new work from another, as \
             the card makes one - a short from its clip, a clip from its song: the fields its kind \
             shares, the numbered title, the link, the release its kind goes out through (a \
             `releases` entry of that kind fills it). `cuts` are the stretches of its source \
             it is cut from, in seconds - a list adds them after the ones it has, and with `work` \
             `{revise}` corrects some and `{replace}` says the whole splice anew; `idea` or `ideas` the ideas for its cover, as \
             `propose_cover` takes them; `plan` the day in the plan for a work with no day of \
             its own - planning again moves it. `fields` are the overview fields of the profile (see \
             `workspace`: `fields`), by key — a premise, a mood, a tagline go here, not into a \
             note. `versions` are texts by role; on a new work the first of them in a role that is a draft becomes its text, and the rest wait beside it, each current of its own role, \
             on an existing one they wait beside the current. `score` is marks along the kind's \
             axes. `notes` are notes on the work. `releases` plans releases and says what each \
             goes out as — its title, its description, its tags, the comment pinned under it — \
             by the field keys the kind of release names (see `workspace`). `boards` puts cards \
             on the boards of its conception, as `propose_cards` does - a new song with its \
             research. `bank` names the items of the passport's bank the work takes: each is \
             marked used by it when the package is applied, on the day the work goes out. \
             Unknown fields, axes and items are named and left out; an unknown role or kind \
             refuses the whole package. Nothing is written until the person applies it.",
            json!({
                "work": text_arg("An existing work to package changes for: its id, or its exact title. Omit to propose a new work"),
                "title": text_arg("The title of the new work, required without `work` unless it is made `from` another - then its kind's numbered title is taken; with `work`, the work's new title"),
                "from": {
                    "description": "Without `work`: the work the new one is made from, by id or exact title - or `{work, role}`, where `role` is `donor`, the only one an agent makes. A short from its clip, a clip or an audio from its song",
                    "anyOf": [
                        { "type": "string" },
                        { "type": "object", "properties": {
                            "work": text_arg("The work it is made from: its id, or its exact title"),
                            "role": text_arg("`donor`"),
                        }, "required": ["work"] },
                    ],
                },
                "cuts": {
                    "description": "The stretches of its source it is cut from, in the order they are spliced: a list adds them after any it has. Of the work it is made `from`, or of the one work a work that is there was made from - else name the `source` of each. Within the source's duration when that is known. With `work`, `{revise}` corrects stretches it has and `{replace}` puts these in place of all of them - each shown as it is and as it would become. `work` lists the ones it has",
                    "anyOf": [
                        stretches_arg("Stretches to add after the last"),
                        { "type": "object", "properties": {
                            "add": stretches_arg("Stretches to add after the last"),
                            "revise": {
                                "type": "array",
                                "description": "Stretches it has, each corrected only in what is said of it",
                                "items": { "type": "object", "properties": {
                                    "cut": { "description": "The stretch: its id, or its number in the splice from 1", "anyOf": [{ "type": "string" }, { "type": "integer" }] },
                                    "starts_at": { "type": "number", "description": "Seconds from the source's start" },
                                    "ends_at": { "type": "number", "description": "Seconds from the source's start" },
                                    "label": { "type": ["string", "null"], "description": "What the stretch is; null takes it off" },
                                }, "required": ["cut"] },
                            },
                            "replace": stretches_arg("The whole splice, in order; not beside `add` or `revise`"),
                        } },
                    ],
                },
                "cover": text_arg("With `work`: a picture the work has, to be its cover - one attached to it by id, or a file of its folder by its place inside it (`covers/final.png`), its whole path, or its name when only one file is so called. For a picture that lies elsewhere use `propose_media`"),
                "idea": {
                    "type": "object",
                    "description": "One idea for its cover, shaped as an idea of `propose_cover` (`idea` and `scene` required); for a kind with a cover",
                    "additionalProperties": true,
                },
                "ideas": {
                    "type": "array",
                    "description": "Ideas for its cover, each shaped as in `propose_cover`",
                    "items": { "type": "object", "additionalProperties": true },
                },
                "plan": {
                    "type": ["string", "null"],
                    "description": "The day in the plan the work is meant to go out on, YYYY-MM-DD, for a work with no day of its own - one whose release has a day says it there; planning again moves it, null takes it off",
                },
                "vibe": {
                    "type": "object",
                    "description": "What the work feels like, a word on each of three lines as `workspace` lists them under `vibe`; leave out a line you cannot tell. On a work that is there, the lines said replace its own and the rest stay.",
                    "properties": {
                        "mood": text_arg("A mood key"),
                        "character": text_arg("A character key"),
                        "complexity": text_arg("A complexity key"),
                    },
                },
                "kind": text_arg("The kind of the new work, as `workspace` lists them; required without `work`"),
                "marks": {
                    "description": "Marks to raise, by the keys `workspace` lists under `marks` - a list, or `{add, remove}` to lower some too. The rest stay",
                    "anyOf": [
                        { "type": "array", "items": { "type": "string" } },
                        { "type": "object", "properties": {
                            "add": { "type": "array", "items": { "type": "string" } },
                            "remove": { "type": "array", "items": { "type": "string" } },
                        } },
                    ],
                },
                "tags": {
                    "description": "The author's tags to add - a list, or `{add, remove}` to take some off too. The rest stay",
                    "anyOf": [
                        { "type": "array", "items": { "type": "string" } },
                        { "type": "object", "properties": {
                            "add": { "type": "array", "items": { "type": "string" } },
                            "remove": { "type": "array", "items": { "type": "string" } },
                        } },
                    ],
                },
                "stage": {
                    "description": "How finished it is - a stage key `workspace` lists under `stages`, or 0, 25, 50, 75 or 100",
                    "anyOf": [{ "type": "string" }, { "type": "integer" }],
                },
                "star": { "type": "boolean", "description": "The catalogue's star on or off" },
                "status": {
                    "type": ["string", "null"],
                    "description": "A status the kind sets by hand (`derive` is manual in `workspace`), held until a person lets go; null hands the status back to kilna",
                },
                "tier": {
                    "type": ["object", "null"],
                    "description": "The tier to hold the work at over its score, and why; null lets the score speak again",
                    "properties": {
                        "tier": text_arg("A tier key of the work's kind"),
                        "reason": text_arg("Why it is held there - required"),
                    },
                },
                "collection": {
                    "type": ["string", "null"],
                    "description": "The collection to put it in - an album, a single, a cycle - by id or exact title; null takes it out",
                },
                "current": {
                    "type": "array",
                    "description": "With `work`: the version that stands for a role - the work's current for a role that is a draft, the role's main one otherwise",
                    "items": { "type": "object", "properties": {
                        "role": text_arg("The version role key"),
                        "version": { "description": "The version's id, or its revision number in the role", "anyOf": [{ "type": "string" }, { "type": "integer" }] },
                    }, "required": ["role", "version"] },
                },
                "fields": { "type": "object", "description": "Overview field key to value, as `workspace` lists the fields", "additionalProperties": true },
                "versions": {
                    "type": "array",
                    "description": "Texts by role, each stored exactly as given",
                    "items": { "type": "object", "properties": {
                        "role": text_arg("The version role key, as `workspace` lists them"),
                        "body": text_arg("The whole text of the version"),
                        "label": text_arg("A short name for the version, optional"),
                        "from": text_arg("The id of the work's version in the same role this text rewrites, optional; it becomes the new version's parent"),
                    }, "required": ["role", "body"] },
                },
                "score": {
                    "type": "object",
                    "description": "Marks along the kind's axes, with an optional note",
                    "properties": {
                        "axes": { "type": "object", "additionalProperties": { "type": "number" } },
                        "note": text_arg("One sentence on why, optional"),
                    },
                    "required": ["axes"],
                },
                "notes": {
                    "type": "array",
                    "description": "Notes on the work",
                    "items": { "type": "object", "properties": {
                        "kind": text_arg("The kind of note, as `workspace` lists it; optional"),
                        "title": text_arg("A title for the note, optional"),
                        "body": text_arg("The note itself"),
                        "attribution": text_arg("Whose words a phrase is; optional"),
                    }, "required": ["body"] },
                },
                "scenes": scenes_arg(
                    "The storyboard of a new video, or scenes added after the last of an \
                     existing one's board; only for a kind with a storyboard (see `workspace`: \
                     `shot_types`, `layers`, `scene_blocks`)"
                ),
                "trials": {
                    "type": "array",
                    "description": "Trials for the board of an experiment (a kind with `lab`), in the shape `propose_trials` takes",
                    "items": { "type": "object" },
                },
                "boards": {
                    "type": "array",
                    "description": "Cards for the boards of the work's conception - a song with its research - each board with its cards in the shape `propose_cards` takes",
                    "items": { "type": "object", "properties": {
                        "board": text_arg("The board, by its key: `research`, `scenarios`"),
                        "cards": { "type": "array", "items": { "type": "object" } },
                    }, "required": ["board", "cards"] },
                },
                "bank": {
                    "type": "array",
                    "description": "Items of the passport's bank the work takes, by name",
                    "items": { "type": "string" },
                },
                "releases": {
                    "type": "array",
                    "description": "Releases to plan for the work, each with what it goes out as",
                    "items": { "type": "object", "properties": {
                        "kind": text_arg("The kind of release, as `workspace` lists them for this kind of work"),
                        "scheduled_at": text_arg("The day it goes out, as 2026-10-02. Omit to leave it queued without a date"),
                        "scheduled_time": text_arg("The hour it goes out at, HH:MM; left out, the usual hour of its kind"),
                        "time_zone": text_arg("Whose clock the hour is on, an IANA name as Europe/Madrid; left out, the space's"),
                        "fields": { "type": "object", "description": "What it goes out as, by field key of this kind of release: a title, a description, tags, a comment to pin", "additionalProperties": true },
                    }, "required": ["kind"] },
                },
            }),
            &[],
        ),
        tool(
            "propose_trials",
            "Propose trials for an experiment's board, put on it with one click. Each trial is \
             its text (`body` - the line the generator reads, the most important phrase first), \
             `angle` (what it moves, or where on the field it stands), `series` (the group it \
             stands in), `bricks` (ids or exact phrases of the dictionary it uses), `reference` \
             (who to listen to - never in the body), and optionally `parent` (the id of a trial on \
             the board, or the number of an earlier trial in this list, that it varies), `source` \
             (the id of a song's style version it reworks), `outcome` and `verdict` (keep or drop) \
             for a trial already heard, and `run_first`. Every anchor of the experiment belongs \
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
                        "source": text_arg("The id of a song's style version it reworks"),
                        "outcome": text_arg("What came out, for a trial already heard"),
                        "verdict": text_arg("keep or drop, for a trial already judged"),
                        "run_first": { "type": "boolean", "description": "Where a run starts" },
                    }, "required": ["body"] },
                },
                "note": text_arg("One sentence on what was proposed and why, optional"),
            }),
            &["work", "trials"],
        ),
        tool(
            "propose_scenes",
            "Propose a storyboard for a work whose kind has one — a video, a short: a package \
             of scenes, each with its number, the section of the text it plays against, its \
             seconds, its kind of shot, a description and its prompt blocks. `change` says \
             what happens to the board that is there: `add` (the default) puts the scenes \
             after the last; `replace` makes them the whole board — a scene with the same \
             number is rewritten in place, the rest of the old board goes to the trash; \
             `revise` touches only the numbers named, and only in the fields given — a field \
             left out is kept, `blocks` are set together. Read `scenes` first when the board \
             is not empty, and the `context` and `plot` roles with `text` for what every \
             scene shares. The kind of shot and the block keys are the kind's own words (see \
             `workspace`); an unknown one refuses the whole package. The board lands in the \
             chat on the work, rendered as a table, with an *add to the board*, *replace the \
             board* or *revise the scenes* button; nothing is written until the person \
             applies it.",
            json!({
                "work": work_arg(),
                "scenes": scenes_arg("The scenes, in order"),
                "change": { "type": "string", "enum": ["add", "replace", "revise"], "description": "What happens to the board that is there: add after the last (default), replace the whole board, or revise only the numbered scenes" },
            }),
            &["work", "scenes"],
        ),
        tool(
            "propose_release",
            "Propose what one release goes out under: its title, its description, its tags, the \
             comment pinned under it - by the field keys its kind of release names (see \
             `workspace`). Read the work first, and what it was made from: an audio release, a \
             clip or a short goes out for a song, and its text and fields are the song's. Read \
             the root card of `canon` through the `public` lens for the channel's voice, \
             signature and rules, and the `calendar` for what went out lately - a new \
             description does not sign off or ask the way the last few did. A publication goes \
             out once, so the work names the release. A field said empty - `\"\"`, `[]` or \
             null - is cleared. `scheduled_at`, `scheduled_time` and `time_zone` say when it \
             goes out, while it has not gone yet. It all lands in the chat on the work, \
             each thing beside what stands now; the person takes them one by one or all at once. \
             Nothing is written until they do.",
            json!({
                "work": work_arg(),
                "fields": { "type": "object", "description": "What it goes out under, by field key of its kind of release; an empty one clears the field", "additionalProperties": true },
                "scheduled_at": { "type": ["string", "null"], "description": "The day to book it for, YYYY-MM-DD; null puts it back in the queue. Left out, its day stays" },
                "scheduled_time": { "type": ["string", "null"], "description": "The hour to book it for, HH:MM; null leaves it to the usual hour of its kind. Left out, its hour stays" },
                "time_zone": { "type": ["string", "null"], "description": "Whose clock the hour is on, an IANA name as Europe/Madrid; null is the space's. Left out, it stays" },
                "note": text_arg("One sentence on the choices made, optional"),
            }),
            &["work"],
        ),
        tool(
            "propose_discard",
            "Propose moving a work to the trash, with why: one recorded as out that its \
             platform never had, one entered twice. The person sees the reason, the day kilna \
             has it out on and what was made from it, and decides; what goes to the trash comes \
             back whole, with its texts, its release and its chats. Only for a work that should \
             not be there at all - a release that was closed or taken down did go out: say that \
             with `availability` of `record_release`. It waits in the chat named after you.",
            json!({
                "work": work_arg(),
                "reason": text_arg("Why it does not belong, in a sentence the person can check"),
            }),
            &["work", "reason"],
        ),
        tool(
            "playlists",
            "The playlists of the space: what the channel gathers its releases into. Without an \
             argument, each one it keeps, in the owner's order - its name as the platform shows \
             it, what it is for (`kind`: `theme` gathers by a subject, `season` for a part of \
             the year, `everything` holds every release, `start` is where a newcomer begins), \
             the topic it stands under, `rule` - what goes in it, in the owner's words - the \
             text it has on the platform, its page, the order it is read in, how many \
             `releases` are in it and how many of those are `closed`, so that nobody can watch \
             them; with `unsorted`, how many releases no playlist by theme holds, and \
             `set_aside`, how many playlists are out of use. `playlist` reads one with its \
             releases in order; `unsorted: true` the releases still to sort, the latest first; \
             `aside: true` the playlists out of use; `channel: true` where they differ from the \
             playlists on the platform, as it was last read in the window: words, releases only \
             here or only there, the order, playlists one side alone has - the person settles \
             each there, one way or the other. The channel's rules for all of them are in \
             the section of playlists on its card: see `canon`.",
            json!({
                "playlist": text_arg("One playlist, by id or name: read with the releases in it"),
                "unsorted": {
                    "type": "boolean",
                    "description": "The releases in no playlist by theme, instead of the playlists: out and open to everyone, or with a day to go out on"
                },
                "aside": {
                    "type": "boolean",
                    "description": "The playlists set aside, instead of the ones in use"
                },
                "channel": {
                    "type": "boolean",
                    "description": "Where the playlists differ from the channel's, instead of the playlists"
                },
                "limit": limit_arg(200),
                "offset": offset_arg(),
            }),
            &[],
        ),
        tool(
            "propose_playlists",
            "Propose playlists and what stands in them, all in one card the person keeps whole, \
             playlist by playlist or release by release. Each entry is one playlist: `playlist` \
             names one there is, by id or name, and only what the entry says changes; an entry \
             with a `title` no playlist has makes a new one. `title`, `kind` (theme, season, \
             everything, start), `topic`, `rule` (what goes in it: you and the owner choose by \
             it, it is never sent out), `description` (the text under it on the platform), \
             `hashtags`, `season` ({from, to} as `MM-DD`, both days in it, over the new year \
             when the end comes first), `order` (oldest, newest, hand), `url`, `aside` (out of \
             use: offered to no release) - null clears a text. `add` and `remove` are lists of \
             releases, each by its id or its work's id or exact title; `by_hand` puts the \
             playlist in order by hand with these releases first. What stands so already is \
             dropped, what names nothing the space has is left out and said in `left_out`. To \
             put one release in playlists while writing what it goes out under, name them in \
             its field of playlists with `propose_release`.",
            json!({
                "playlists": {
                    "type": "array",
                    "description": "The playlists: {playlist?, title?, kind?, topic?, rule?, description?, hashtags?, season?, order?, url?, aside?, add?, remove?, by_hand?}",
                    "items": {}
                },
                "note": text_arg("One sentence on what was proposed and why, optional"),
            }),
            &["playlists"],
        ),
        tool(
            "cover",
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
        ),
        tool(
            "propose_cover",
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
                        "style": text_arg("An image style brick id"),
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
        ),
        tool(
            "brief",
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
        ),
        tool(
            "propose_cards",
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
        ),
        tool(
            "propose_version",
            "Propose a new version of a work in a role — a rewritten lyric, a style prompt. The \
             text lands in a chat on the work with an *insert as version* button; the person \
             decides. Nothing is written to the work until they do. Say in `note` what you \
             changed and why, briefly: it is shown beside the text. For a role a composition \
             writes (`compose` in `workspace`), give `bricks` instead of `body`: the phrases \
             picked from the dictionary, by id or exact name, in the order they should be \
             written - kilna writes the text from them as its own constructor does, the work's \
             fields closing it.",
            json!({
                "work": work_arg(),
                "role": text_arg("The version role key, as `workspace` lists them"),
                "body": text_arg("The whole text of the proposed version, exactly as it should be stored; leave it out when `bricks` are given"),
                "bricks": { "type": "array", "items": { "type": "string" }, "description": "For a role a composition writes: the bricks the text is written from, by id or exact name, in order" },
                "label": text_arg("A short name for the version, optional"),
                "from": text_arg("The id of the version in the same role this text rewrites, as `work` lists them, optional; it becomes the new version's parent, so the history shows what it came from"),
                "note": text_arg("One or two sentences on what changed and why, optional"),
            }),
            &["work", "role"],
        ),
        tool(
            "propose_score",
            "Propose a score along the profile's axes. Use the axis keys and scales from \
             `workspace`; every axis, no others. The proposal is shown with the numbers and an \
             apply button; the person decides. Nothing is written until they do.",
            json!({
                "work": work_arg(),
                "axes": { "type": "object", "description": "Axis key to mark, within the axis scale", "additionalProperties": { "type": "number" } },
                "note": text_arg("One sentence on why, optional"),
            }),
            &["work", "axes"],
        ),
        tool(
            "propose_note",
            "Propose a note — on a work, or on nothing in particular. Lands in the chat with an \
             *add as note* button; the person decides. `kind` is the profile's kind of note (see \
             `workspace`: `note_kinds`): a phrase - one line, a quote with `attribution` - or a \
             note, the plain note when left out. A phrase may name the `shelf` it goes on, \
             made when there is none. A note can carry `tags` and a `layer` (who may read it). \
             `note` - the id or the exact title of a note that is there - proposes a CHANGE to \
             it rather than a second note: give only what changes (a new `body`, `title`, \
             `tags`), and the person reads was against becomes before agreeing. A change may \
             also move the note - `to_work` names the work it goes to, `off_work: true` takes \
             it off its work - and make it another `kind`; a card of the canon is neither \
             moved nor made another kind (`propose_canon` changes it). `notes` \
             proposes several at once, each an object of these same fields: they wait as one \
             proposal, kept whole or note by note.",
            json!({
                "work": work_arg(),
                "kind": text_arg("The kind of note, as `workspace` lists it; optional"),
                "title": text_arg("A title for the note, optional; a phrase has none"),
                "body": text_arg("The note itself"),
                "attribution": text_arg("Whose words a phrase is - the author, the film; optional"),
                "shelf": text_arg("The shelf a phrase goes on, by name; optional"),
                "origin_work": text_arg("The work a new note or phrase arose at, by id or exact title - it stays fresh and remembers it; optional"),
                "tags": { "type": "array", "items": { "type": "string" }, "description": "The note's tags; for a change, the tags it will have" },
                "layer": text_arg("Who may read it: public, internal or inWorks; optional"),
                "note": text_arg("A note that is there, by id or exact title: propose a change to it"),
                "to_work": text_arg("With `note`: the work the note is moved to, by id or exact title"),
                "off_work": { "type": "boolean", "description": "With `note`: take the note off its work, to stand on none" },
                "notes": {
                    "type": "array",
                    "description": "Several notes in one proposal: [{body, title?, kind?, attribution?, shelf?, tags?, layer?, note?, to_work?, off_work?}]",
                    "items": {}
                },
            }),
            &[],
        ),
        tool(
            "canon",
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
             cards by name alone - id, kind, title, layer - without the kinds and schemas.",
            json!({
                "card": text_arg("A card: its id, its exact name or alias, or root for the passport"),
                "summary": { "type": "boolean", "description": "With `card`: its head, summary and counts by section, no facts. Without: the cards by name alone" },
                "section": text_arg("With `card`: only the facts of this section key"),
                "status": text_arg("With `card`: only facts in this state - canon, draft, open or retired"),
                "limit": { "type": "integer", "description": "At most this many: facts of `card`, or cards, found facts or dated facts without it (200 cards by default)" },
                "offset": { "type": "integer", "description": "Skip this many first" },
                "kind": text_arg("Only cards of this kind, as the list names them"),
                "lens": { "type": "string", "enum": ["cover", "work", "public"], "description": "Read the card as this task may: cover, work or public" },
                "query": text_arg("Search the facts for these words"),
                "timeline": { "type": "boolean", "description": "The facts dated in the world, earliest first; of `card` when given" },
            }),
            &[],
        ),
        tool(
            "propose_canon",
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
             `similar_to`. A relation with `action: \"delete\"` is taken away. Nothing is \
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
                        "data": { "type": "object", "description": data_keys, "additionalProperties": true },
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
        ),
        tool(
            "propose_batch",
            "Propose many things over many works as one card (v0.184): each item a `propose_*` \
             tool and the arguments it takes, read and refused exactly as that call alone would \
             be. Instead of a card per item in a chat per work, the whole lands as one card in \
             the chat named after you, listed by work, which the person keeps whole or item by \
             item; what they keep is one gesture, and one undo in kilna takes all of it back. \
             When any item is refused, nothing is proposed and the answer names every refused \
             item by its place (from 1). Use it whenever one pass of yours proposes more than \
             a few things - notes on twenty works, a score for each of a month's songs. At \
             most 500 items; a batch carries no batch, and a record or a read is no item.",
            json!({
                "items": {
                    "type": "array",
                    "description": "The proposals, in the order the card lists them",
                    "items": { "type": "object", "properties": {
                        "tool": text_arg("A propose_* tool: propose_note, propose_version, propose_score, propose_work, ..."),
                        "args": {
                            "type": "object",
                            "description": "The arguments that tool takes, as you would give them to it",
                        },
                    }, "required": ["tool"] },
                },
                "note": text_arg("Why, in a line or two, shown beside the card"),
            }),
            &["items"],
        ),
        tool(
            "profile",
            "The space's profile - its document of kinds, statuses, marks, stages, fields, the \
             vibe's words, the skills (`prompts`, each with its `method`) and the rhythm - read a \
             piece at a time (v0.187). Without `path`: an outline, each part with the keys of \
             its entries. With `path`: the piece there, as `propose_profile` takes it. A path is \
             its steps joined by `/`: a field of an object by its name, an entry of a list by \
             its `key` - `prompts/critique/method`, `marks/for-shorts`, `rhythm/hours` - or, in \
             a list without keys, by its place from 0.",
            json!({
                "path": text_arg("The piece to read, e.g. `prompts/critique/method`; leave it out for the outline"),
            }),
            &[],
        ),
        tool(
            "propose_profile",
            "Propose changes of the space's profile, a piece at a time (v0.187): a skill's \
             method, the rhythm's hours, a field, the marks, the stages, the vibe's words. Each \
             change names a `path`, as `profile` reads it, and the `value` it becomes - the whole \
             piece, as `profile` shows it - or `null` to take the piece out; an entry new to a \
             list goes at its end with the key its path names. The document the changes make is \
             checked as the profile editor checks it: a problem refuses the call and is named. \
             The card shows each piece as it is and as it would become; the person keeps it \
             whole or change by change, as one edit of the profile one undo takes back. A piece \
             changed in the window meanwhile refuses the card: read it again and propose anew.",
            json!({
                "changes": {
                    "type": "array",
                    "description": "The changes, each a path and what is there after",
                    "items": { "type": "object", "properties": {
                        "path": text_arg("Where: steps joined by `/`, entries of a list by their `key`"),
                        "value": { "description": "The piece as it becomes; `null` or left out takes it out" },
                    }, "required": ["path"] },
                },
                "path": text_arg("One change's path, instead of `changes`"),
                "value": { "description": "That change's value, with `path`" },
                "note": text_arg("Why, a line the person reads above the card, optional"),
            }),
            &[],
        ),
        tool(
            "proposals",
            "What became of your proposals (v0.184): each one you made in this space, newest \
             first, with its kind, the work it is on and whether it is waiting, kept, kept in \
             part (with the items kept) or turned down. Read it before proposing again, so \
             what the person turned down is not proposed a second time and what waits is not \
             proposed twice. `status` narrows the list; it is paged like the other long \
             readings.",
            json!({
                "status": {
                    "type": "string",
                    "enum": ["waiting", "kept", "kept_in_part", "turned_down"],
                    "description": "Only the proposals in this state",
                },
                "work": work_arg(),
                "limit": { "type": "integer", "description": "At most this many, 50 when unsaid" },
                "offset": { "type": "integer", "description": "Skip this many first" },
            }),
            &[],
        ),
        tool(
            "record_release",
            "Record releases as they went out on their platforms: the link the platform gave \
             back, and the day it went out. Not a proposal: what happened elsewhere is a fact \
             kilna checks itself, and it is written at once - as the person's own mark would \
             be, the bank's items used on the day, a premiere's title tails settled, the work \
             and what it was made from restated. The link is held to the patterns of the \
             release's place; a link of another place the work goes out at moves the release \
             there, and a link of none is refused. With `out_on` the release is out on that \
             day; without it only its link is kept - booked and not out yet - and kilna marks \
             it out when its moment comes. A release already out takes a new link, and an \
             `out_on` of another day sets its day right: the calendar, the premiere's tails and \
             the bank's items follow (v0.250); for that, or of one whose link is kept, no `url` \
             is needed. `availability` says who can still see it there (v0.249): that it went out \
             stays true, and beside it stands `unlisted`, `private` or `deleted` with its day \
             and reason - or nothing, when it is `open`; a release out already needs no `url` \
             for it. Each release is checked on its own: one that cannot be recorded is listed \
             under `refused` with the reason, and the rest is recorded. The whole call is one \
             gesture with one line in the history naming you, which one undo in kilna takes \
             back. Give the releases as `releases`, or as `file`: the path of a JSON file \
             holding the same list, as a script that put the videos up wrote it - no link \
             retyped.",
            json!({
                "releases": {
                    "type": "array",
                    "description": "The releases as they went out",
                    "items": { "type": "object", "properties": {
                        "release": text_arg("The release, by id"),
                        "work": text_arg("Or the work it is the release of: its id, or its exact title"),
                        "url": text_arg("The link its platform gave back, with or without https://; left out, the one kept stands"),
                        "out_on": text_arg("The day it went out, YYYY-MM-DD - of one that is out already, the day it truly did; left out, one that is not out is booked there and not out yet"),
                        "door": text_arg("The place it went out at, a key of its kind's releases in `workspace`; left out, its own, or the one its link names"),
                        "availability": text_arg("Who can see it there now, of one that is out: open, unlisted, private or deleted"),
                        "since": text_arg("With `availability`: the day it became so, YYYY-MM-DD; left out, today"),
                        "reason": text_arg("With `availability`: why, in a few words"),
                    } },
                },
                "file": text_arg("Or: the path of a JSON file holding that list, absolute on this machine"),
            }),
            &[],
        ),
        tool(
            "record_analytics",
            "Record the numbers a platform counted: its export of a channel's videos as CSV - \
             the YouTube Studio table, with the video's id in `Content` and its title beside it. \
             Each row is matched to a release by the video's id in the release's link, else by \
             the exact title, and its numbers are kept on that release, read in the window \
             beside it. Not a proposal: written at once, as one gesture with one line in the \
             history naming you, which one undo in kilna takes back. The answer says how many \
             rows were matched and how, and lists those that were not.",
            json!({
                "file": text_arg("The CSV export: its path, absolute on this machine"),
            }),
            &["file"],
        ),
    ]
}

/// What an entry of a section of `shape` carries beside its words, as an
/// agent writes it in `propose_canon` (v0.144): the `data` keys the shape
/// reads, each said in a line.
pub(super) fn section_schema(shape: SectionShape) -> Value {
    let (text, data): (&str, Vec<(&str, &str)>) = match shape {
        SectionShape::Facts => ("one short statement", vec![]),
        SectionShape::Slots => ("the words of the slot", vec![("slot", "the slot's name")]),
        SectionShape::Playlists => (
            "a rule for all the playlists, what a release is put where by; the playlists \
             themselves are the space's own, read with the section and not written here",
            vec![],
        ),
        SectionShape::Details => (
            "the detail's name",
            vec![
                ("template", "how it is said on a cover or a frame"),
                ("places", "where it goes: a list of cover, frame"),
                ("on", "true when it is on by default"),
            ],
        ),
        SectionShape::Palette => ("what the colour is for", vec![("color", "#RRGGBB")]),
        SectionShape::Marks => (
            "the variant of the mark and what it means",
            vec![
                ("code", "its short code"),
                ("prompt", "how a generator is told to draw it"),
            ],
        ),
        SectionShape::Styles => (
            "optional: the style's name",
            vec![("styleId", "the id of a brick of the style dictionary")],
        ),
        SectionShape::Bans => ("what is never done or said", vec![]),
        SectionShape::Branding => (
            "the kit's name",
            vec![
                ("kind", "avatar, banner or watermark"),
                ("prompt", "how a generator is told to draw it, in English"),
                ("negative", "what the picture must not show, in English"),
                ("about", "the idea of it, in a line or two"),
                ("archived", "true for a kit of the look before a rebranding"),
                (
                    "active",
                    "the id of the picture in use, among the kit's own",
                ),
            ],
        ),
        SectionShape::Quotas => (
            "the rule's name, as a person reads it",
            vec![
                (
                    "field",
                    "what is measured: title, tags, cover, a text role (suno_prompt, lyrics), an overview field (genre), a release field (playlists, or youtube.title)",
                ),
                (
                    "metric",
                    "char_len, word_count, count_per_value, unique_count, match_count, share or forbidden_terms",
                ),
                (
                    "op",
                    "between, min, max or eq; not_contains for forbidden_terms",
                ),
                (
                    "value",
                    "a number, [low, high] for between, a percent for share, a list of words for forbidden_terms",
                ),
                (
                    "pattern",
                    "a regular expression, for match_count and optionally share",
                ),
                (
                    "filter",
                    "optional: {field, equals: [values], not?: true} - only the works whose field says one of them",
                ),
                (
                    "scope",
                    "item (each work), collection_period (a month's or a collection's works) or global",
                ),
                ("severity", "warn or error"),
                ("active", "false to keep the rule without checking it"),
            ],
        ),
        SectionShape::Bank => (
            "the item's name",
            vec![
                ("group", "the region, continent or rubric it belongs to"),
                ("attributes", "a list: instruments, devices, character"),
                ("cooldown_months", "how many months it rests after a use"),
                ("last_used_at", "YYYY-MM-DD of the last use"),
                ("used_in", "a list of {work_id, title, date}"),
                ("locked", "true for an item out of the pool for good"),
                ("note", "anything else"),
            ],
        ),
        SectionShape::Relations | SectionShape::Appearances => ("", vec![]),
    };
    debug_assert!(
        data.iter()
            .all(|(key, _)| crate::canon::fact::data_keys(shape).contains(key)),
        "a schema names a key the shape does not read"
    );
    json!({
        "text": text,
        "data": data.into_iter().map(|(key, said)| (key.to_owned(), json!(said))).collect::<Map<String, Value>>(),
    })
}
