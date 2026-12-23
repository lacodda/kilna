//! What a client is told of the tools: each by its name, what it is for and
//! the shape of its arguments.
//!
//! What is said of a tool is written beside the function that keeps it, in
//! [`super::tools`], as a function of the tool's name with `_told` after it.
//! Here are the words those share - the arguments many tools take - and the
//! list a client is given, read from the one table of the tools.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use serde_json::{Map, Value, json};

use super::call::MOST;
use super::tools::TOOLS;
use crate::error::{Error, Result};
use crate::profile::config::SectionShape;

/// What a client is told of one tool: what it is for, and the shape of its
/// arguments.
pub(in crate::mcp) struct Told {
    description: String,
    properties: Value,
    required: &'static [&'static str],
}

impl Told {
    /// What a client is told of a tool, as its function's neighbour writes it.
    pub(in crate::mcp) fn new(
        description: &str,
        properties: Value,
        required: &'static [&'static str],
    ) -> Self {
        Self {
            description: description.to_owned(),
            properties,
            required,
        }
    }

    /// The entry of the tool list, under the name the table gives the tool.
    fn listed(self, name: &str) -> Value {
        // Every tool reads or proposes in one space: the one kilna last opened,
        // or the one `space` names (ADR 0077).
        let mut properties = self.properties;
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
            "description": self.description,
            "inputSchema": { "type": "object", "properties": properties, "required": self.required },
        })
    }
}

/// Stretches of a source, each by its seconds.
pub(in crate::mcp) fn stretches_arg(about: &str) -> Value {
    json!({
        "type": "array",
        "description": about,
        "items": { "type": "object", "properties": {
            "starts_at": { "type": "number", "description": "Seconds from the source's start; needed, as `ends_at` is, unless `lines` says them" },
            "ends_at": { "type": "number", "description": "Seconds from the source's start, after `starts_at`" },
            "lines": { "description": "The sung lines it runs over, instead of seconds: a number of `timing`, or the first and the last as [3, 6]; an end said in seconds as well is taken as said", "anyOf": [{ "type": "integer" }, { "type": "array", "items": { "type": "integer" } }] },
            "label": text_arg("What the stretch is, a few words, optional"),
            "source": text_arg("The work it is of, by id or exact title, when the work is made from several"),
        } },
    })
}

/// The layers above a picture's style, by name, each a brick id of the type
/// of that name (v0.174). An object of its own: an idea's `angle` is what
/// sets it apart, and the angle layer is a brick.
pub(in crate::mcp) fn layers_arg() -> Value {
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

pub(in crate::mcp) fn work_arg() -> Value {
    json!({ "type": "string", "description": "A work: its id, or its exact title" })
}

/// The schema of a list of scenes, the same for a package and a storyboard.
pub(in crate::mcp) fn scenes_arg(description: &str) -> Value {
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
pub(in crate::mcp) fn limit_arg(default: usize) -> Value {
    json!({
        "type": "integer",
        "description": format!("At most this many; {default} by default, {MOST} at most")
    })
}

/// Where a page starts.
pub(in crate::mcp) fn offset_arg() -> Value {
    json!({ "type": "integer", "description": "Skip this many: the `offset` of the page before plus its `limit`. 0 by default" })
}

/// The short form of a long list.
pub(in crate::mcp) fn summary_arg(fields: &str) -> Value {
    json!({
        "type": "boolean",
        "description": format!("Leave the long texts out: only {fields}. Read one whole afterwards by its id")
    })
}

/// The short form of a reading that is short unless told otherwise.
pub(in crate::mcp) fn short_arg(whole: &str) -> Value {
    json!({
        "type": "boolean",
        "description": format!("True unless given; false reads {whole}")
    })
}

pub(in crate::mcp) fn text_arg(description: &str) -> Value {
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

/// The tools as a client is given them, in the order of the table: the order
/// a session uses them in.
pub(super) fn tools() -> Vec<Value> {
    TOOLS
        .iter()
        .map(|tool| (tool.told)().listed(tool.name))
        .collect()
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
