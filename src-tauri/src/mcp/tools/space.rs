//! The space itself: what it is and what is in it, found by its words.

use serde_json::{Value, json};

use crate::error::{Error, Result};
use crate::mcp::call::{Call, arg, compact, lean, required};
use crate::mcp::schema::{Told, short_arg, text_arg};
use crate::mcp::skills::guides;
use crate::search;

/// The pieces of `workspace` that can be read one at a time.
pub(in crate::mcp) const PARTS: [&str; 12] = [
    "fields",
    "marks",
    "work_kinds",
    "note_kinds",
    "style_types",
    "compose",
    "boards",
    "vibe",
    "short_style",
    "guides",
    "stages",
    "rhythm",
];

/// What a client is told of `workspace`.
pub(super) fn workspace_told() -> Told {
    Told::new(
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
            "part": { "type": "string", "enum": PARTS, "description": "One piece, whole" },
            "kind": text_arg("One kind of work, whole, by its key"),
            "summary": short_arg("everything whole: long, and `part` or `kind` is nearly always enough"),
        }),
        &[],
    )
}

/// `workspace`: the space served and the craft's vocabulary in it, per kind
/// of work - what every other tool speaks in. An outline of keys unless a
/// piece is asked for (v0.238): the whole is read first in every session, and
/// was a hundred thousand characters of it.
pub(super) fn workspace(call: &Call) -> Result<String> {
    let Call {
        conn,
        session,
        profile,
        config,
        args,
    } = *call;
    let works: i64 = conn.query_row(
        "SELECT count(*) FROM work WHERE profile_id = ?1",
        [&profile.id],
        |row| row.get(0),
    )?;
    // One entry per kind, each with its own vocabulary: the keys an
    // agent scores or proposes in belong to the work's kind.
    let fields: Vec<Value> = config
        .work_meta_fields
        .iter()
        .map(|f| {
            let mut field = json!({
                "key": f.key, "label": f.label, "type": f.field_type,
                "kinds": f.kinds, "options": f.options,
            });
            // A numbered field is given by kilna when a work is made:
            // an agent that proposes a work leaves it out.
            if let Some(first) = &f.numbered_from {
                field["numbered_from"] = json!(first);
            }
            field
        })
        .collect();
    let kinds: Vec<Value> = config
        .work_kinds
        .iter()
        .map(|kind| {
            json!({
                "key": kind.key,
                "label": kind.label,
                "version_roles": kind.version_roles,
                // Whole: the rubric's marks are the anchors a judge
                // places a work against (FR-17).
                "axes": kind.axes,
                "tiers": kind.tiers,
                "statuses": kind.statuses.iter().map(|s| json!({ "key": s.key, "label": s.label })).collect::<Vec<_>>(),
                "release_kinds": kind.release_kinds.iter().map(|k| json!({
                    "key": k.key, "label": k.label, "cover_format": k.cover_format,
                    "fields": k.fields.iter().map(|f| json!({
                        "key": f.key, "label": f.label, "type": f.field_type,
                        "hint": f.hint, "limit": f.limit,
                    })).collect::<Vec<_>>(),
                })).collect::<Vec<_>>(),
                "goes_out": kind.has_doors(),
                "shot_types": kind.shot_types,
                "layers": kind.layers,
                "scene_blocks": kind.scene_blocks,
                "cover": kind.cover,
                "frame": kind.frame,
                "lab": kind.lab,
                "conception": kind.conception,
            })
        })
        .collect();
    let style_types = style_types(config);
    // The kinds of note a work's material is kept as - a phrase, a
    // note (ADR 0064) - and the cards of the canon apart: those are
    // read through `canon`.
    let note_kinds: Vec<Value> = config
        .note_kinds
        .iter()
        .filter(|kind| !kind.is_card())
        .map(|kind| {
            let mut said = json!({
                "key": kind.key, "label": kind.label,
                "line": kind.line, "material": kind.material,
            });
            if kind.library {
                said["library"] = json!(true);
                said["media"] = json!(kind.media);
            }
            said
        })
        .collect();
    let whole = json!({
        "space": session.space,
        "profile": { "key": profile.key, "name": profile.name, "description": profile.description },
        "works": works,
        "fields": fields,
        "work_kinds": kinds,
        "note_kinds": note_kinds,
        "style_types": style_types,
        "compose": config.compose,
        "boards": config.boards,
        // The three lines a work's feel is said along (FR-02).
        "vibe": config.vibe(),
        // What the space's shorts look like (v0.168): the blocks of the
        // style and its variants, without their pictures.
        "short_style": super::shorts::style_sheet(call)?,
        // The skills of the profile, without their methods: what
        // `guide` opens one by one (FR-17).
        "guides": guides(config, None, None),
        "marks": config.marks,
        "stages": config.stages(),
        "rhythm": config.rhythm,
    });
    if let Some(wanted) = arg(args, "kind") {
        return match listed(&whole["work_kinds"])
            .iter()
            .find(|kind| kind["key"] == wanted)
        {
            Some(kind) => compact(kind),
            None => Err(Error::refused("mcp.unknownValue")
                .param("field", "kind")
                .param("value", wanted)
                .param("known", keys(&whole["work_kinds"]).join(", "))),
        };
    }
    if let Some(wanted) = arg(args, "part") {
        if !PARTS.contains(&wanted) {
            return Err(Error::refused("mcp.unknownValue")
                .param("field", "part")
                .param("value", wanted)
                .param("known", PARTS.join(", ")));
        }
        return compact(&json!({ wanted: whole[wanted] }));
    }
    if args.get("summary").and_then(Value::as_bool) == Some(false) {
        return compact(&whole);
    }
    compact(&outline(&whole))
}

fn listed(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

/// The keys of a list of entries, in its order.
fn keys(value: &Value) -> Vec<&str> {
    listed(value)
        .iter()
        .filter_map(|one| one["key"].as_str())
        .collect()
}

/// The workspace by its keys: what each thing is called to every other tool,
/// and what a kind of work can do.
fn outline(whole: &Value) -> Value {
    let kinds: Vec<Value> = listed(&whole["work_kinds"])
        .iter()
        .map(|kind| {
            let doors: Vec<Value> = listed(&kind["release_kinds"])
                .iter()
                .map(|door| {
                    json!({
                        "key": door["key"], "cover_format": door["cover_format"],
                        "fields": keys(&door["fields"]),
                    })
                })
                .collect();
            lean(json!({
                "key": kind["key"],
                "version_roles": keys(&kind["version_roles"]),
                "axes": keys(&kind["axes"]),
                "tiers": keys(&kind["tiers"]),
                "statuses": keys(&kind["statuses"]),
                "release_kinds": doors,
                "goes_out": kind["goes_out"],
                "shot_types": keys(&kind["shot_types"]),
                "layers": keys(&kind["layers"]),
                "scene_blocks": keys(&kind["scene_blocks"]),
                "cover": kind["cover"],
                "frame": kind["frame"],
                "lab": kind["lab"],
                "conception": kind["conception"],
            }))
        })
        .collect();
    let boards: Vec<Value> = listed(&whole["boards"])
        .iter()
        .map(|board| json!({ "key": board["key"], "cards": keys(&board["cards"]) }))
        .collect();
    let composed: Vec<Value> = listed(&whole["compose"])
        .iter()
        .map(|one| json!({ "key": one["key"], "role": one["role"], "kinds": one["kinds"] }))
        .collect();
    json!({
        "space": whole["space"],
        "profile": whole["profile"],
        "works": whole["works"],
        "fields": keys(&whole["fields"]),
        "marks": keys(&whole["marks"]),
        "stages": listed(&whole["stages"]).iter().map(|stage| &stage["percent"]).collect::<Vec<_>>(),
        "rhythm": whole["rhythm"],
        "work_kinds": kinds,
        "note_kinds": keys(&whole["note_kinds"]),
        "style_types": keys(&whole["style_types"]),
        "compose": composed,
        "boards": boards,
        "vibe": {
            "moods": keys(&whole["vibe"]["moods"]),
            "characters": keys(&whole["vibe"]["characters"]),
            "complexities": keys(&whole["vibe"]["complexities"]),
        },
        "short_style": { "variants": keys(&whole["short_style"]["variants"]) },
        "guides": keys(&whole["guides"]),
        "whole": format!(
            "These are keys. What each means: `kind` reads one kind of work whole, `part` one of {}.",
            PARTS.join(", ")
        ),
    })
}

/// The style types of the dictionary that are not retired, as an agent reads
/// them: each with its form and its families - in `workspace` and in a
/// skill's context alike.
pub(in crate::mcp) fn style_types(config: &crate::profile::config::ProfileConfig) -> Vec<Value> {
    config
        .style_types
        .iter()
        .filter(|style| style.retired.is_none())
        .map(|style| {
            json!({
                "key": style.key, "label": style.label, "form": style.form,
                "hint": style.hint,
                "standard": crate::style_standard::of(&style.key).map(crate::style_standard::Standard::told),
                "families": style.families.iter().map(|f| json!({ "key": f.key, "label": f.label })).collect::<Vec<_>>(),
            })
        })
        .collect()
}

/// What a client is told of `search`.
pub(super) fn search_told() -> Told {
    Told::new(
        "Find anything by text: works by title, versions by body, notes, assistant replies, \
         comments, facts of the canon, words of the register. Each hit names the work it \
         belongs to, when it belongs to one.",
        json!({ "query": text_arg("What to look for") }),
        &["query"],
    )
}

/// `search`: anything by its text, each hit with the work it belongs to.
pub(super) fn search(call: &Call) -> Result<String> {
    let Call {
        conn,
        profile,
        args,
        ..
    } = *call;
    compact(&search::find(conn, &profile.id, required(args, "query")?)?)
}
