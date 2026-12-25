//! Works: the catalogue, a card, a text, the scores - and what is proposed
//! for a work or as a new one.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::{collections, cuts};
use crate::assistant::apply;
use crate::assistant::property::{self, PropertyChange};
use crate::assistant::proposal::{self, PackagedNote, PackagedVersion, Proposal, WorkPackage};
use crate::error::{Error, Result};
use crate::mcp::call::{Call, Page, arg, compact, find_work, required};
use crate::mcp::deliver::deliver;
use crate::mcp::query::Wanted;
use crate::mcp::schema::{
    Told, limit_arg, offset_arg, scenes_arg, stretches_arg, summary_arg, text_arg, work_arg,
};
use crate::speech::Speech;
use crate::work::version;
use crate::{link, release, scene, score, work};

/// How many of a work's pictures its card names: a folder of takes can hold
/// hundreds, and the total says when there are more.
const PICTURES_SHOWN: usize = 60;

/// What a client is told of `catalogue`.
pub(super) fn catalogue_told() -> Told {
    Told::new(
        "Every work in the profile with its verdict: id, title, kind, status, score total and \
         tier, whether the score is stale (the text changed since), releases out and scheduled, \
         the title of the `collection` it is in, \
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
    )
}

/// `catalogue`: every work with its verdict, a page at a time, narrowed as the
/// window's box narrows it ([`Wanted`]).
pub(super) fn catalogue(call: &Call) -> Result<String> {
    let Call {
        conn,
        profile,
        args,
        ..
    } = *call;
    let wanted = Wanted::read(call)?;
    let page = Page::of(args, 100);
    // The guard's mark, by work (ADR 0054): what a song that has not
    // gone out shares with songs that have.
    let today = crate::time::now();
    let marks: std::collections::HashMap<String, crate::register::guard::RepeatMark> =
        crate::register::guard::marks(conn, &profile.id, &today[..10])?
            .into_iter()
            .map(|mark| (mark.work_id.clone(), mark))
            .collect();
    let gathered: BTreeMap<String, String> = crate::collection::list(conn, &profile.id)?
        .into_iter()
        .map(|one| (one.id, one.title))
        .collect();
    let rows: Vec<Value> = score::catalogue(conn, &profile.id)?
        .into_iter()
        .filter(|row| wanted.takes(row))
        .map(|row| {
            if page.summary {
                json!({
                    "id": row.work_id, "title": row.title, "kind": row.kind, "status": row.status,
                    "starred": row.bookmarked_at.is_some(),
                    "updated_at": row.updated_at,
                })
            } else {
                json!({
                    "id": row.work_id, "title": row.title, "kind": row.kind, "status": row.status,
                    "total": row.total, "tier": row.tier, "tier_pinned": row.tier_pinned,
                    "stale": row.stale, "released": row.released, "scheduled": row.scheduled,
                    "scored_at": row.scored_at, "updated_at": row.updated_at,
                    "stage": row.stage,
                    // The album it is in (v1.37), whole in `collections`.
                    "collection": row.collection_id.as_ref().and_then(|id| gathered.get(id)),
                    // Starred in the catalogue, and when (v0.181).
                    "starred": row.bookmarked_at.is_some(), "starred_at": row.bookmarked_at,
                    // What it feels like, its own or taken from what it was
                    // made from (`from`), when anybody has said (FR-02).
                    "vibe": row.vibe,
                    "repeats": marks.get(&row.work_id).map(|mark| json!({
                        "level": mark.level, "count": mark.count, "word": mark.top.word,
                        "with": mark.top.neighbour_title, "day": mark.top.day,
                    })),
                })
            }
        })
        .collect();
    compact(&page.cut("works", rows))
}

/// What a client is told of `work`.
pub(super) fn work_told() -> Told {
    Told::new(
        "One work as its card shows it: the fields and meta, tags, the `collection` it is in \
         with its place there, the catalogue's star \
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
         and counts of the rest. `files: true` gives its files in place of the card: every one \
         attached to it or lying in its folder on this machine, by the name `propose_work` takes \
         one for its `cover` or its finished `file` by, with its size and when it changed, a page \
         at a time.",
        json!({
            "work": work_arg(),
            "files": { "type": "boolean", "description": "The files it has, attached or lying in its folder, instead of its card" },
            "limit": limit_arg(100),
            "offset": offset_arg(),
            "summary": summary_arg("id, title, kind, status, stage, tags, the star, each role with its count and current version, the latest total and counts of releases, notes, scenes, sources and derived"),
        }),
        &["work"],
    )
}

/// `work`: one work as its card shows it - everything but the bodies.
pub(super) fn work(call: &Call) -> Result<String> {
    let Call {
        conn,
        profile,
        config,
        args,
        ..
    } = *call;
    let found = find_work(conn, &profile.id, required(args, "work")?)?;
    if args.get("files").and_then(Value::as_bool) == Some(true) {
        return files(call, &found);
    }
    let versions = version::list(conn, &found.id)?;
    // The versions a page at a time (v0.171): a song rewritten sixty times
    // is sixty rows here. Short, the card is its head and its counts.
    let page = Page::of(args, 100);
    let total_versions = versions.len();
    if page.summary {
        let mut roles: BTreeMap<String, Value> = BTreeMap::new();
        for v in &versions {
            let role = roles
                .entry(v.role.clone())
                .or_insert_with(|| json!({ "versions": 0, "current": null, "length": null }));
            role["versions"] = json!(role["versions"].as_u64().unwrap_or(0) + 1);
            if v.is_current {
                role["current"] = json!(v.id);
                role["length"] = json!(v.length);
            }
        }
        let latest = score::latest(conn, &found.id)?;
        let links = link::for_work(conn, &found.id)?;
        let notes: i64 = conn.query_row(
            "SELECT count(*) FROM note WHERE work_id = ?1",
            [&found.id],
            |row| row.get(0),
        )?;
        return compact(&json!({
            "id": found.id, "title": found.title, "kind": found.kind, "status": found.status,
            "stage": found.stage, "tags": found.tags, "marks": found.marks,
            "vibe": found.vibe,
            "collection": collections::place_of(conn, &found)?,
            "starred_at": found.bookmarked_at,
            "created_at": found.created_at, "updated_at": found.updated_at,
            "roles": roles,
            "latest_score": latest.map(|one| json!({
                "total": one.total, "tier": one.tier, "rater": one.rater,
                "scored_at": one.scored_at,
            })),
            "releases": release::for_work(conn, &profile.id, &found.id)?.len(),
            "notes": notes,
            "scenes": scene::count(conn, &found.id)?,
            "sources": links.sources.len(),
            "derived": links.derived.len(),
        }));
    }
    let shown: Vec<_> = versions
        .into_iter()
        .skip(page.offset)
        .take(page.limit)
        .collect();
    let has_more_versions = page.offset + shown.len() < total_versions;
    let mut by_role: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for v in shown {
        by_role.entry(v.role.clone()).or_default().push(json!({
            "id": v.id, "revision": v.revision, "label": v.label, "length": v.length,
            "is_current": v.is_current, "is_main": v.is_main,
            "created_at": v.created_at, "parent": v.parent_version_id,
        }));
    }
    let latest = score::latest(conn, &found.id)?;
    let mut releases = release::for_work(conn, &profile.id, &found.id)?;
    let standing = crate::playlist::names(conn, &profile.id)?;
    for one in &mut releases {
        let names = standing.get(&one.release.id);
        crate::release_meta::tell(&mut one.release, names);
    }
    let links = link::for_work(conn, &found.id)?;
    let notes: i64 = conn.query_row(
        "SELECT count(*) FROM note WHERE work_id = ?1",
        [&found.id],
        |row| row.get(0),
    )?;
    let scenes = scene::count(conn, &found.id)?;
    let vocabulary = config.vocabulary(&found.kind);
    let frame = if vocabulary.frame {
        let view = crate::cover::read::frame_view(conn, &found.id)?;
        Some(json!({
            "still": view.prompts.still, "loop": view.prompts.loop_,
            "negative": view.prompts.negative, "built_from_cover": view.from_cover,
            "motion": found.frame.motion, "seconds": found.frame.seconds(),
            "still_camera": found.frame.still_camera, "seamless": found.frame.seamless,
        }))
    } else {
        None
    };
    // The cover as a generator gets it - the prompt written from the
    // concept - beside the concept itself.
    let cover = if vocabulary.cover || found.cover.holds_anything() {
        let view = crate::cover::read::view(conn, &found.id, None)?;
        Some(json!({
            "prompt": view.prompts, "format": view.format, "title": view.title,
            "concept": found.cover,
        }))
    } else {
        None
    };
    // The pictures it has, by the names `propose_work` takes one for the
    // cover by (v0.250).
    let mut pictures = property::pictures_of(conn, config, &found)?;
    let total_pictures = pictures.len();
    pictures.truncate(PICTURES_SHOWN);
    let lab = config.lab(&found.kind).is_some();
    let publications = if vocabulary.has_doors() || lab {
        None
    } else {
        Some(crate::publication::of(conn, config, &found.id)?)
    };
    let trials = if lab {
        Some(crate::lab::trial::counts(conn, &found.id)?)
    } else {
        None
    };
    compact(&json!({
        "id": found.id, "title": found.title, "kind": found.kind, "status": found.status,
        "meta": found.meta, "tags": found.tags, "marks": found.marks,
        // How finished the author says it is, 0..=100. Worth telling an
        // agent: a full lyric at stage 20 is a sketch to build on, not
        // a work to polish, and nothing else in this shape says so.
        "stage": found.stage,
        // What it feels like (FR-02): its own, as said for it, and the
        // one it shows - its own, or that of what it was made from.
        "vibe": found.vibe,
        "shown_vibe": crate::work::shown_vibes(conn, &profile.id)?.remove(&found.id),
        "tier_pinned": found.tier_pinned, "tier_pin_reason": found.tier_pin_reason,
        // The album it is in and its place there (v1.37).
        "collection": collections::place_of(conn, &found)?,
        // Starred in the catalogue, and when; null when it is not (v0.181).
        "starred_at": found.bookmarked_at,
        // The day it is planned for before anything of it can go out
        // (v0.138), when it is.
        "work_plan": crate::work_plan::of_work(conn, &found.id)?
            .filter(|plan| !crate::work_plan::closed(conn, plan, config.plan_window()).unwrap_or(true))
            .map(|plan| json!({ "id": plan.id, "scheduled_at": plan.scheduled_at, "note": plan.note })),
        "created_at": found.created_at, "updated_at": found.updated_at,
        "versions": by_role,
        "total_versions": total_versions,
        "has_more_versions": has_more_versions,
        "latest_score": latest,
        "releases": releases,
        "notes": notes,
        "scenes": scenes,
        "cover": cover,
        "pictures": pictures,
        "total_pictures": total_pictures,
        "frame": frame,
        "publications": publications,
        "trials": trials,
        // A short (v0.168): its stretches, the variant of the space's short
        // style it wears, and where its build stands.
        "short": crate::short::sheet(conn, &found.id)?,
        "sources": links.sources.iter().map(|l| json!({
            "work": l.source_id, "title": l.source_title, "kind": l.source_kind, "role": l.role,
            "taken_at_version": l.source_version_id, "drifted": l.drifted,
        })).collect::<Vec<_>>(),
        "derived": links.derived.iter().map(|d| json!({
            "work": d.work_id, "title": d.title, "kind": d.kind, "status": d.status, "role": d.role,
        })).collect::<Vec<_>>(),
    }))
}

/// `work` with `files`: what the work has on this machine (v1.37), attached to
/// it or lying in its folder - so an agent sees what was rendered, and names a
/// file as the tools that take one read it.
fn files(call: &Call, found: &work::Work) -> Result<String> {
    let Call {
        conn, config, args, ..
    } = *call;
    let folder = crate::folder::of_work(conn, config, found)?;
    let files = property::named_files(conn, config, found)?
        .into_iter()
        .map(|file| {
            let there = std::fs::metadata(&file.path).ok();
            json!({
                "name": file.name,
                "attached": file.id,
                "picture": file.picture,
                "cover": file.cover,
                // Null for a file recorded and not there: moved, deleted, or
                // on a drive that is not connected.
                "size": there.as_ref().map(std::fs::Metadata::len),
                "modified": there
                    .and_then(|meta| meta.modified().ok())
                    .and_then(crate::folder::stamp),
            })
        })
        .collect();
    let mut answer = Page::of(args, 100).cut("files", files);
    answer.insert("id".into(), json!(found.id));
    answer.insert("title".into(), json!(found.title));
    answer.insert(
        "folder".into(),
        json!({
            "state": folder.state, "path": folder.path, "unfilled": folder.unfilled,
            // More lie there than a listing goes to.
            "truncated": folder.truncated,
        }),
    );
    answer.insert("finished".into(), json!(folder.file));
    compact(&answer)
}

/// What a client is told of `texts`.
pub(super) fn texts_told() -> Told {
    Told::new(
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
    )
}

/// `text`: the body of a version - the one that stands for a role, or the
/// one named by id, which must be the work's own.
/// `texts`: the texts of many works in one call (v0.188, ADR 0108) - the
/// works named, or every work of a kind - each with the version that stands
/// for each of its roles, or with every version of them; for a script that
/// reads a corpus, which otherwise opens the database itself.
pub(super) fn texts(call: &Call) -> Result<String> {
    let Call {
        conn,
        profile,
        config,
        args,
        ..
    } = *call;
    let works: Vec<crate::work::Work> = match (args.get("works"), arg(args, "kind")) {
        (Some(_), Some(_)) => return Err(Error::refused("mcp.worksOrKind")),
        (Some(Value::Array(named)), None) => named
            .iter()
            .map(|one| {
                let name = one
                    .as_str()
                    .ok_or_else(|| Error::refused("mcp.worksNotArray"))?;
                find_work(conn, &profile.id, name.trim())
            })
            .collect::<Result<_>>()?,
        (Some(_), None) => return Err(Error::refused("mcp.worksNotArray")),
        (None, Some(kind)) => {
            if !config.work_kinds.iter().any(|one| one.key == kind) {
                return Err(Error::refused("mcp.unknownKind").param("kind", kind).param(
                    "known",
                    config
                        .work_kinds
                        .iter()
                        .map(|one| one.key.as_str())
                        .collect::<Vec<_>>()
                        .join(", "),
                ));
            }
            // A corpus is read the same way twice: by when each work was
            // made, the oldest first as its pages are walked, or the newest
            // first with `newest`. Works brought in together share their
            // second; the order they came in parts them, as an id would not.
            let newest = args.get("newest").and_then(Value::as_bool).unwrap_or(false);
            let ids: Vec<String> = conn
                .prepare(if newest {
                    "SELECT id FROM work WHERE profile_id = ?1 AND kind = ?2
                      ORDER BY created_at DESC, rowid DESC"
                } else {
                    "SELECT id FROM work WHERE profile_id = ?1 AND kind = ?2
                      ORDER BY created_at, rowid"
                })?
                .query_map(rusqlite::params![profile.id, kind], |row| row.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            ids.iter()
                .map(|id| crate::work::get(conn, id))
                .collect::<Result<Vec<_>>>()?
                .into_iter()
                .flatten()
                .collect()
        }
        (None, None) => return Err(Error::refused("mcp.textsNeedWorks")),
    };
    let roles: Option<Vec<String>> = match args.get("roles") {
        None | Some(Value::Null) => None,
        Some(Value::Array(roles)) => Some(
            roles
                .iter()
                .map(|one| {
                    one.as_str()
                        .map(|role| role.trim().to_owned())
                        .ok_or_else(|| Error::refused("mcp.rolesNotArray"))
                })
                .collect::<Result<_>>()?,
        ),
        Some(_) => return Err(Error::refused("mcp.rolesNotArray")),
    };
    if let Some(roles) = &roles {
        let kinds: std::collections::BTreeSet<&str> =
            works.iter().map(|one| one.kind.as_str()).collect();
        let known: std::collections::BTreeSet<String> = kinds
            .iter()
            .flat_map(|kind| {
                config
                    .vocabulary(kind)
                    .version_roles
                    .iter()
                    .map(|role| role.key.clone())
                    .collect::<Vec<_>>()
            })
            .collect();
        if let Some(stranger) = roles.iter().find(|role| !known.contains(*role)) {
            return Err(Error::refused("mcp.unknownTextRole")
                .param("role", stranger.clone())
                .param("known", known.into_iter().collect::<Vec<_>>().join(", ")));
        }
    }
    let every = args
        .get("revisions")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let page = Page::of(args, 50);

    // The bodies are read for the page alone: a corpus of a thousand works
    // is counted whole and read fifty at a time.
    let total = works.len();
    let mut shown = Vec::new();
    for found in works.iter().skip(page.offset).take(page.limit) {
        let vocabulary = config.vocabulary(&found.kind);
        let wanted: Vec<&crate::profile::config::VersionRole> = vocabulary
            .version_roles
            .iter()
            .filter(|role| roles.as_ref().is_none_or(|roles| roles.contains(&role.key)))
            .collect();
        let mut texts = Vec::new();
        let mut missing = Vec::new();
        for role in wanted {
            let reads = if role.reads_as_markdown() {
                "markdown"
            } else {
                "plain"
            };
            let versions: Vec<version::Version> = if every {
                version::list(conn, &found.id)?
                    .into_iter()
                    .filter(|one| one.role == role.key)
                    .map(|one| version::get(conn, &one.id))
                    .collect::<Result<Vec<_>>>()?
                    .into_iter()
                    .flatten()
                    .collect()
            } else {
                version::for_role(conn, &found.id, &role.key)?
                    .into_iter()
                    .collect()
            };
            if versions.is_empty() {
                missing.push(role.key.clone());
            }
            for one in versions {
                texts.push(json!({
                    "version": one.id, "role": one.role, "revision": one.revision,
                    "label": one.label, "reads_as": reads, "created_at": one.created_at,
                    "body": one.body,
                }));
            }
        }
        shown.push(json!({
            "id": found.id, "title": found.title, "kind": found.kind, "status": found.status,
            "created_at": found.created_at, "texts": texts, "missing": missing,
        }));
    }
    compact(&json!({
        "total": total, "limit": page.limit, "offset": page.offset,
        "has_more": page.offset + shown.len() < total, "works": shown,
    }))
}

/// What a client is told of `text`.
pub(super) fn text_told() -> Told {
    Told::new(
        "The body of a version: the current version of a role by default, or the version \
         named by id - which alone names its work too (v0.188). Plain roles come back \
         exactly as typed; markdown roles are markdown.",
        json!({
            "work": work_arg(),
            "role": text_arg("A version role key; the profile's first role when omitted"),
            "version": text_arg("A version id, to read a particular revision instead of the current one; with it, `work` may be left out"),
        }),
        &[],
    )
}

pub(super) fn text(call: &Call) -> Result<String> {
    let Call {
        conn,
        profile,
        config,
        args,
        ..
    } = *call;
    // A version names its work (v0.188): a script that kept the id of the
    // text it built from reads it again without the title.
    let found = match (arg(args, "work"), arg(args, "version")) {
        (Some(named), _) => find_work(conn, &profile.id, named)?,
        (None, Some(id)) => version::get(conn, id)?
            .map(|one| work::get(conn, &one.work_id))
            .transpose()?
            .flatten()
            .filter(|one| one.profile_id == profile.id)
            .ok_or_else(|| Error::not_found("version", id))?,
        (None, None) => return Err(Error::refused("mcp.missingArg").param("key", "work")),
    };
    let body = match arg(args, "version") {
        Some(id) => {
            let v = version::get(conn, id)?.ok_or_else(|| Error::not_found("version", id))?;
            if v.work_id != found.id {
                return Err(Error::refused("mcp.versionOtherWork").param("version", id));
            }
            v
        }
        None => {
            let vocabulary = config.vocabulary(&found.kind);
            let role = match arg(args, "role") {
                Some(role) => role.to_owned(),
                None => vocabulary
                    .version_roles
                    .first()
                    .map(|r| r.key.clone())
                    .ok_or_else(|| {
                        Error::refused("mcp.kindNoRoles").param("kind", found.kind.clone())
                    })?,
            };
            if !vocabulary.version_roles.iter().any(|r| r.key == role) {
                return Err(Error::refused("mcp.unknownVersionRole")
                    .param("role", role.clone())
                    .param("kind", found.kind.clone()));
            }
            // The version that stands for the role: the current one
            // when it is of this role, the one marked main, otherwise
            // the newest - the same answer the panel gives.
            version::for_role(conn, &found.id, &role)?.ok_or_else(|| {
                Error::refused("mcp.noVersionYet")
                    .param("title", found.title.clone())
                    .param("role", role.clone())
            })?
        }
    };
    let reads = config
        .vocabulary(&found.kind)
        .version_roles
        .iter()
        .find(|r| r.key == body.role)
        .map_or("plain", |r| {
            if r.reads_as_markdown() {
                "markdown"
            } else {
                "plain"
            }
        });
    compact(&json!({
        "version": body.id, "role": body.role, "revision": body.revision, "label": body.label,
        "reads_as": reads, "created_at": body.created_at, "body": body.body,
    }))
}

/// What a client is told of `scores`.
pub(super) fn scores_told() -> Told {
    Told::new(
        "The score history of a work, newest first: total, tier, the marks per axis, who \
         judged (empty is the author), the note, which version it judged.",
        json!({ "work": work_arg() }),
        &["work"],
    )
}

/// `scores`: the score history of a work, newest first.
pub(super) fn scores(call: &Call) -> Result<String> {
    let Call {
        conn,
        profile,
        args,
        ..
    } = *call;
    let found = find_work(conn, &profile.id, required(args, "work")?)?;
    compact(&score::history(conn, &found.id)?)
}

/// What a client is told of `propose_version`.
pub(super) fn propose_version_told() -> Told {
    Told::new(
        "Propose a new version of a work in a role — a rewritten lyric, a style prompt. The \
         text lands in a chat on the work with an *insert as version* button; the person \
         decides. Nothing is written to the work until they do. Say in `note` what you \
         changed and why, briefly: it is shown beside the text. For a role a composition \
         writes (`compose` in `workspace`), give `bricks` instead of `body`: the phrases \
         picked from the dictionary, by id or exact name, in the order they should be \
         written - kilna writes the text from them as its own constructor does, the work's \
         fields closing it. Such a text names no artist: the generator fails a style that \
         does, so one is refused here with the name it says.",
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
    )
}

/// `propose_version`: a new text in a role, given whole or as the bricks a
/// composition writes it from.
pub(super) fn propose_version(call: &Call) -> Result<String> {
    let Call {
        conn,
        session,
        profile,
        config,
        args,
    } = *call;
    let found = find_work(conn, &profile.id, required(args, "work")?)?;
    let role = required(args, "role")?;
    if !config
        .vocabulary(&found.kind)
        .version_roles
        .iter()
        .any(|r| r.key == role)
    {
        return Err(Error::refused("mcp.unknownVersionRole")
            .param("role", role)
            .param("kind", found.kind.clone()));
    }
    // A text written out of the dictionary is written by kilna, from
    // the bricks named - the same function the constructor uses - so
    // an agent and a person picking the same phrases get one text.
    let named: Vec<String> = args
        .get("bricks")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    let written;
    let mut said = String::new();
    let body = if named.is_empty() {
        required(args, "body")?
    } else {
        if arg(args, "body").is_some() {
            return Err(Error::refused("mcp.bodyAndBricks"));
        }
        let composition = config.composition_for(&found.kind, role).ok_or_else(|| {
            Error::refused("mcp.roleNotComposed")
                .param("role", role)
                .param("kind", found.kind.clone())
        })?;
        let bricks = super::styles::brick_ids(conn, &profile.id, composition, &named)?;
        let composed = crate::phrase::compose::write(
            conn,
            &profile.id,
            &crate::phrase::compose::ComposeRequest {
                composition: composition.key.clone(),
                bricks,
                work_id: Some(found.id.clone()),
            },
        )?;
        for problem in &composed.problems {
            said.push_str(&format!(
                " `{}`: {} picked, the composition takes {}{}.",
                problem.type_key,
                problem.picked,
                problem.min,
                problem
                    .max
                    .map(|max| format!("-{max}"))
                    .unwrap_or_else(|| "+".into())
            ));
        }
        if let Some(limit) = composed.limit
            && composed.length > limit as usize
        {
            said.push_str(&format!(
                " The text is {} characters, past the limit of {limit}.",
                composed.length
            ));
        }
        written = composed.text;
        written.as_str()
    };
    // A style with an artist's name in it is refused by the generator after
    // it was accepted here, and both its takes are lost: said to whoever can
    // still write it another way (v1.31).
    if config.composition_for(&found.kind, role).is_some()
        && let Some(name) = crate::phrase::artists::in_text(body)
    {
        return Err(Error::refused("mcp.styleNamesArtist").param("name", name));
    }
    // The version rewritten, said now rather than lost at apply time:
    // lineage stays inside a work and a role (ADR 0055).
    let from = arg(args, "from").map(str::to_owned);
    if let Some(from) = &from {
        version::check_line(conn, &found.id, role, from)?;
    }
    let proposal = Proposal::Version {
        role: role.to_owned(),
        label: arg(args, "label").map(str::to_owned),
        from,
    };
    deliver(
        conn,
        &profile.id,
        session,
        Some(&found),
        proposal,
        body,
        arg(args, "note"),
    )?;
    Ok(format!(
        "Proposed a `{role}` version for “{}”. It is in the chat on the work, waiting to be inserted — or not.{said}",
        found.title
    ))
}

/// What a client is told of `propose_score`.
pub(super) fn propose_score_told() -> Told {
    Told::new(
        "Propose a score along the profile's axes. Use the axis keys and scales from \
         `workspace`; every axis, no others. The proposal is shown with the numbers and an \
         apply button; the person decides. Nothing is written until they do.",
        json!({
            "work": work_arg(),
            "axes": { "type": "object", "description": "Axis key to mark, within the axis scale", "additionalProperties": { "type": "number" } },
            "note": text_arg("One sentence on why, optional"),
        }),
        &["work", "axes"],
    )
}

/// `propose_score`: marks along the axes of the work's kind.
pub(super) fn propose_score(call: &Call) -> Result<String> {
    let Call {
        conn,
        session,
        profile,
        config,
        args,
    } = *call;
    let found = find_work(conn, &profile.id, required(args, "work")?)?;
    let axes = args
        .get("axes")
        .and_then(Value::as_object)
        .cloned()
        .ok_or_else(|| Error::refused("mcp.axesNotObject"))?;
    let note = arg(args, "note").map(str::to_owned);
    let vocabulary = config.vocabulary(&found.kind);
    let proposal = proposal::score_from(axes, note.clone(), vocabulary).ok_or_else(|| {
        Error::refused("mcp.noKnownAxes")
            .param("kind", found.kind.clone())
            .param(
                "known",
                vocabulary
                    .axes
                    .iter()
                    .map(|a| a.key.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
            )
    })?;
    let summary = match &proposal {
        Proposal::Score {
            axes,
            unknown,
            missing,
            ..
        } => {
            let mut s = format!(
                "Proposed a score for “{}”: {}.",
                found.title,
                axes.iter()
                    .map(|(k, v)| format!("{k}={v}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            if !unknown.is_empty() {
                s.push_str(&format!(
                    " Ignored axes the profile does not have: {}.",
                    unknown.join(", ")
                ));
            }
            if !missing.is_empty() {
                s.push_str(&format!(" Left unjudged: {}.", missing.join(", ")));
            }
            s
        }
        _ => unreachable!("score_from makes scores"),
    };
    let body = note
        .clone()
        .unwrap_or_else(|| "A score, proposed from outside kilna.".into());
    deliver(
        conn,
        &profile.id,
        session,
        Some(&found),
        proposal,
        &body,
        None,
    )?;
    Ok(summary)
}

/// What a client is told of `propose_work`.
pub(super) fn propose_work_told() -> Told {
    Told::new(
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
                "description": "The work the new one is made from, by id or exact title - or `{work, role}`, where `role` is `donor`, or `lab` for an experiment - the one its kind has, so it may be left out. A short from its clip, a clip or an audio from its song, an experiment from the song whose text it reworks: that text becomes its first trial. With `work`, the work it is made from instead of the one it was: its stretches go along at the same seconds, or `cuts` says them anew",
                "anyOf": [
                    { "type": "string" },
                    { "type": "object", "properties": {
                        "work": text_arg("The work it is made from: its id, or its exact title"),
                        "role": text_arg("`donor`; `lab` for an experiment"),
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
                                "lines": { "description": "The sung lines it runs over, instead of seconds: a number of `timing`, or the first and the last as [3, 6]; an end said in seconds as well is taken as said", "anyOf": [{ "type": "integer" }, { "type": "array", "items": { "type": "integer" } }] },
                                "label": { "type": ["string", "null"], "description": "What the stretch is; null takes it off" },
                            }, "required": ["cut"] },
                        },
                        "replace": stretches_arg("The whole splice, in order; not beside `add` or `revise`"),
                    } },
                ],
            },
            "cover": text_arg("With `work`: a picture the work has, to be its cover - one attached to it by id, or a file of its folder by its place inside it (`covers/final.png`), its whole path, or its name when only one file is so called. For a picture that lies elsewhere use `propose_media`"),
            "file": text_arg("With `work`: the file of its folder that is its finished one (v1.23) - the video just rendered, the track sung again - named as `cover` is. The length the work says is set to the file's, so what is cut from it is held to the new one"),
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
                "description": "The release to plan for the work, with what it goes out as: a work goes out once. One that has its release takes what is said into that one - its day, hour and words - and what is left out stays",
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
    )
}

/// `propose_work`: a whole new work, or a package of changes to one, applied
/// together.
pub(super) fn propose_work(call: &Call) -> Result<String> {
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
    // What a new work is made from (v0.186, ADR 0106): it can take the title
    // its kind gives it. Of a work that is there it is a change, read with
    // its stretches below (v1.22).
    let from_said = args.get("from").filter(|raw| !raw.is_null());
    let (title, kind) = match &found {
        Some(w) => (None, w.kind.clone()),
        None => {
            let title = arg(args, "title")
                .map(str::trim)
                .filter(|title| !title.is_empty())
                .map(str::to_owned);
            if title.is_none() && from_said.is_none() {
                return Err(Error::refused("proposal.newWorkNeedsTitle"));
            }
            let kind =
                required(args, "kind").map_err(|_| Error::refused("proposal.newWorkNeedsKind"))?;
            (title, kind.to_owned())
        }
    };
    config.require_kind(&kind)?;
    let vocabulary = config.vocabulary(&kind);
    let from = match from_said {
        Some(raw) => Some(made_from(
            conn,
            config,
            &profile.id,
            &kind,
            found.is_none(),
            raw,
        )?),
        None => None,
    };
    let (from, another) = match &found {
        Some(_) => (None, from),
        None => (from, None),
    };

    let (fields, unknown_fields) = proposal::fields_from(
        args.get("fields")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default(),
        config,
    );

    // What the work feels like (FR-02), in the profile's words: a
    // word it does not have is refused with the ones it has.
    let vibe = match args.get("vibe") {
        // On a work that is there it is a change of the author's word, read
        // with the other properties below (v0.185).
        _ if found.is_some() => None,
        None | Some(Value::Null) => None,
        Some(raw) => {
            let said: crate::work::Vibe =
                serde_json::from_value(raw.clone()).map_err(|_| Error::refused("mcp.badVibe"))?;
            let said = said.kept();
            if let Some(said) = &said {
                config.vibe().check(said)?;
            }
            said
        }
    };

    let mut versions = Vec::new();
    for item in args
        .get("versions")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let item = item.as_object().cloned().unwrap_or_default();
        let role = required(&item, "role")?;
        if !vocabulary.version_roles.iter().any(|r| r.key == role) {
            return Err(Error::refused("mcp.unknownVersionRole")
                .param("role", role)
                .param("kind", kind.clone()));
        }
        // Only a work that exists has versions to have been written
        // from; a new work's text is written from nothing.
        let from = arg(&item, "from").map(str::to_owned);
        if let Some(from) = &from {
            match &found {
                Some(work) => version::check_line(conn, &work.id, role, from)?,
                None => {
                    return Err(Error::refused("version.parentNotSameRole")
                        .param("parent", from.clone())
                        .param("role", role));
                }
            }
        }
        versions.push(PackagedVersion {
            role: role.to_owned(),
            body: required(&item, "body")?.to_owned(),
            label: arg(&item, "label").map(str::to_owned),
            from,
        });
    }

    let score = match args.get("score").and_then(Value::as_object) {
        Some(raw) => {
            let axes = raw
                .get("axes")
                .and_then(Value::as_object)
                .cloned()
                .ok_or_else(|| Error::refused("mcp.scoreAxesNotObject"))?;
            let note = arg(raw, "note").map(str::to_owned);
            Some(proposal::marks_from(axes, note, vocabulary).ok_or_else(|| {
                Error::refused("mcp.noKnownScoreAxes")
                    .param("kind", kind.clone())
                    .param(
                        "known",
                        vocabulary
                            .axes
                            .iter()
                            .map(|a| a.key.as_str())
                            .collect::<Vec<_>>()
                            .join(", "),
                    )
            })?)
        }
        None => None,
    };

    let mut notes = Vec::new();
    for item in args
        .get("notes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let item = item.as_object().cloned().unwrap_or_default();
        notes.push(PackagedNote {
            title: arg(&item, "title").map(str::to_owned),
            body: required(&item, "body")?.to_owned(),
            kind: arg(&item, "kind").map(str::to_owned),
            attribution: arg(&item, "attribution").map(str::to_owned),
        });
    }

    let scenes = match args.get("scenes").and_then(Value::as_array) {
        Some(raw) if !raw.is_empty() => proposal::scenes_from(raw, vocabulary)?,
        _ => Vec::new(),
    };

    let mut releases = Vec::new();
    for item in args
        .get("releases")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let item = item.as_object().cloned().unwrap_or_default();
        let release_kind = required(&item, "kind")?;
        config.require_release_kind(&kind, release_kind)?;
        let defined = vocabulary
            .release_kinds
            .iter()
            .find(|k| k.key == release_kind)
            .expect("just checked by require_release_kind");
        let scheduled_at = arg(&item, "scheduled_at").map(str::to_owned);
        if let Some(date) = &scheduled_at
            && !crate::time::is_date(date)
        {
            return Err(Error::refused("mcp.badReleaseDate").param("value", date.clone()));
        }
        // The hour, and whose clock it is on (v0.250).
        let slot = crate::release::ReleaseSlot {
            day: None,
            time: arg(&item, "scheduled_time").map(str::to_owned),
            zone: arg(&item, "time_zone").map(str::to_owned),
        };
        slot.check()?;
        let standing = match &found {
            Some(work) => crate::release::of_work(conn, &work.id)?,
            None => None,
        };
        let (mut fields, unknown_fields) = proposal::release_fields_from(
            item.get("fields")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default(),
            defined,
        );
        let unknown_playlists =
            crate::release_meta::settle_playlists(conn, &profile.id, &defined.fields, &mut fields)?;
        let packaged = proposal::PackagedRelease {
            // The work has its release: what is said goes into it (v1.22).
            // One of another kind is a second, and refused as one.
            was: standing
                .as_ref()
                .filter(|standing| standing.kind == release_kind)
                .map(crate::release::ReleaseSlot::of),
            kind: release_kind.to_owned(),
            scheduled_at,
            scheduled_time: slot.time,
            time_zone: slot.zone,
            fields,
            unknown_fields,
            unknown_playlists,
        };
        // Booked so already, and nothing said of its words: no change.
        if packaged.was.as_ref() == Some(&packaged.slot())
            && packaged.fields.is_empty()
            && packaged.unknown_fields.is_empty()
            && packaged.unknown_playlists.is_empty()
        {
            continue;
        }
        releases.push(packaged);
    }

    let mut trials_left_out = Vec::new();
    let trials = match args.get("trials") {
        Some(raw) if raw.as_array().is_some_and(|list| !list.is_empty()) => {
            if config.lab(&kind).is_none() {
                return Err(Error::refused("trial.noLabKind").param("kind", kind.clone()));
            }
            let read = crate::lab::answer::read(
                conn,
                config,
                crate::lab::answer::For {
                    profile_id: &profile.id,
                    kind: &kind,
                    work_id: found.as_ref().map(|w| w.id.as_str()),
                },
                raw,
                None,
            )?;
            trials_left_out = read
                .dropped
                .iter()
                .map(|one| format!("trial {}: {} “{}”", one.trial, one.part, one.value))
                .collect();
            read.trials
        }
        _ => Vec::new(),
    };

    // Cards for the boards of the work's conception, read as
    // `propose_cards` reads them: a song arrives with its research.
    let mut cards_left_out = Vec::new();
    let mut boards = Vec::new();
    for item in args
        .get("boards")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let item = item.as_object().cloned().unwrap_or_default();
        let laid = config.require_board(&kind, required(&item, "board")?)?;
        let raw = json!({ "cards": item.get("cards").cloned().unwrap_or_else(|| json!([])) });
        let read = crate::board::answer::read(laid, config.library(), &raw, None)?;
        cards_left_out.extend(read.dropped.iter().map(|one| {
            format!(
                "{} card {}: {} “{}”",
                laid.label, one.card, one.part, one.value
            )
        }));
        boards.push(crate::assistant::proposal::PackagedBoard {
            board: laid.key.clone(),
            cards: read.cards,
        });
    }

    // The items of the space's banks the work takes, by name (v0.179): a
    // name no bank knows is said and left out, as a month's is.
    let names: Vec<String> = args
        .get("bank")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|name| !name.trim().is_empty())
        .map(str::to_owned)
        .collect();
    let mut bank = Vec::new();
    let mut bank_left_out = Vec::new();
    if !names.is_empty() {
        let known = crate::canon::pool::by_name(conn, config, &profile.id)?;
        let (ids, unknown) = crate::canon::pool::find(&known, names);
        bank_left_out = unknown;
        for id in ids {
            if let Some(fact) = crate::canon::fact::get(conn, &id)? {
                bank.push(proposal::PackagedItem {
                    fact_id: id,
                    name: fact.body.trim().to_owned(),
                });
            }
        }
    }

    // What it changes about a work that is there (v0.185): each property
    // read against the work as it stands; what already stands as said is no
    // change, and a word the profile does not have is left out and named. A
    // new work is made with them (v0.186), read against the work as it will
    // stand the moment it is made.
    let (mut properties, mut properties_left_out) = match &found {
        Some(work) => property::read(conn, config, work, args, false)?,
        None => property::read(
            conn,
            config,
            &crate::work::unmade(
                config,
                &profile.id,
                &kind,
                title.as_deref().unwrap_or_default(),
            ),
            args,
            true,
        )?,
    };
    // A day in the plan is for a work with no day of its own: one the
    // package books a release on has its day already.
    if let Some(day) = releases.iter().find_map(|r| r.scheduled_at.as_deref())
        && let Some(at) = properties.iter().position(|change| {
            matches!(
                change,
                PropertyChange::Plan {
                    becomes: Some(_),
                    ..
                }
            )
        })
    {
        properties.remove(at);
        properties_left_out.push(
            Error::refused("property.planBooked")
                .param("day", day.to_owned())
                .reason(),
        );
    }

    // The stretches of its source it is cut from (v0.186): of the work it
    // is made from, or of a work a work that is there was made from. Said as
    // a list they are added; a splice that is there is corrected, or said
    // anew, as a change of the work's (v0.250).
    let cuts_said = args.get("cuts").filter(|raw| !raw.is_null());
    let moved = match (&found, &another) {
        (Some(work), Some(from)) => {
            cuts::made_from_another(conn, &profile.id, work, from, cuts_said)?
        }
        _ => None,
    };
    let cuts = match cuts_said {
        // Said of the new source, and gone with it.
        _ if moved.is_some() => Vec::new(),
        Some(Value::Object(said)) => {
            let work = found
                .as_ref()
                .ok_or_else(|| Error::refused("mcp.cutsNeedWork"))?;
            let (added, changes) = cuts::recut(conn, &profile.id, work, said)?;
            for change in changes {
                match change {
                    Ok(change) => properties.push(change),
                    Err(reason) => properties_left_out.push(reason),
                }
            }
            added
        }
        Some(raw) => cuts::stretches(conn, &profile.id, found.as_ref(), from.as_ref(), raw)?,
        None => Vec::new(),
    };
    properties.extend(moved);

    // Ideas for its cover, read as `propose_cover` reads them (v0.186): a
    // short arrives with the idea of its cover.
    let ideas_said = match (args.get("ideas"), args.get("idea")) {
        (Some(Value::Array(list)), _) if !list.is_empty() => Some(Value::Array(list.clone())),
        (_, Some(one @ Value::Object(_))) => Some(Value::Array(vec![one.clone()])),
        (None | Some(Value::Null), None | Some(Value::Null)) => None,
        (Some(Value::Array(_)), None | Some(Value::Null)) => None,
        _ => return Err(Error::refused("mcp.ideasNotArray")),
    };
    let (ideas, ideas_dropped) = match ideas_said {
        Some(raw) => {
            if !vocabulary.cover {
                return Err(Error::refused("proposal.noCover").param("kind", kind.clone()));
            }
            let read = crate::cover::idea::read(conn, &profile.id, config, &raw, None)?;
            (read.ideas, read.dropped)
        }
        None => (Vec::new(), Vec::new()),
    };

    if found.is_some()
        && bank.is_empty()
        && fields.is_empty()
        && vibe.is_none()
        && versions.is_empty()
        && score.is_none()
        && notes.is_empty()
        && scenes.is_empty()
        && releases.is_empty()
        && trials.is_empty()
        && boards.is_empty()
        && properties.is_empty()
        && cuts.is_empty()
        && ideas.is_empty()
    {
        // Everything it said already stands, or was left out: nothing to
        // propose - said apart from an empty call, so a batch can pass over
        // a work that is already so.
        if property::ARGUMENTS
            .iter()
            .chain(&["title", "releases"])
            .any(|key| args.get(*key).is_some())
        {
            let title = found.as_ref().map(|w| w.title.clone()).unwrap_or_default();
            if properties_left_out.is_empty() {
                return Err(Error::refused("mcp.nothingToChange").param("title", title));
            }
            let left_out: Vec<Value> = properties_left_out.into_iter().map(Value::from).collect();
            return Err(Error::refused("mcp.nothingToChangeLeftOut")
                .param("title", title)
                .param("left_out", left_out));
        }
        return Err(Error::refused("mcp.emptyPackage"));
    }

    let proposal = Proposal::Work(Box::new(WorkPackage {
        vibe: vibe.map(Box::new),
        title,
        work_kind: Some(kind.clone()),
        fields,
        unknown_fields,
        versions,
        score,
        notes,
        scenes,
        releases,
        trials,
        boards,
        bank,
        properties,
        properties_left_out,
        from,
        cuts,
        ideas,
        ideas_dropped,
    }));
    let body = apply::render_package(conn, &proposal, config, &kind, Speech::ENGLISH);
    let changes_properties =
        matches!(&proposal, Proposal::Work(package) if !package.properties.is_empty());
    let mut summary = package_summary(&proposal);
    if !bank_left_out.is_empty() {
        summary.push_str(&format!(
            ", left out of the bank's items (no bank of the space has them): {}",
            bank_left_out.join(", ")
        ));
    }
    if !trials_left_out.is_empty() {
        summary.push_str(&format!(
            ", left out of trials (not in the workspace): {}",
            trials_left_out.join("; ")
        ));
    }
    if !cards_left_out.is_empty() {
        summary.push_str(&format!(
            ", left out of cards: {}",
            cards_left_out.join("; ")
        ));
    }
    deliver(
        conn,
        &profile.id,
        session,
        found.as_ref(),
        proposal,
        &body,
        None,
    )?;
    // A reason left out ends a sentence of its own.
    let summary = summary.trim_end_matches('.');
    Ok(match found {
        Some(w) if changes_properties => format!(
            "Proposed a package for “{}” — {summary}. It waits in the chat on the work; the \
             person keeps it whole or change by change, and one undo takes back what they kept.",
            w.title
        ),
        Some(w) => format!(
            "Proposed a package for “{}” — {summary}. It waits in the chat on the work; one click applies all of it.",
            w.title
        ),
        None => format!(
            "Proposed a new work — {summary}. It waits in the chat named after you; one click creates it with everything in it."
        ),
    })
}

/// The work a new work is made from, said as its title or id, or as
/// `{work, role}` (v0.186).
///
/// The role is `donor` - the work this one was made from, a short's clip or
/// a clip's song - and for a new experiment `lab` (v1.37): what it reworks,
/// whose text it starts from as its first trial. A kind has the one or the
/// other, so nobody has to say it.
fn made_from(
    conn: &rusqlite::Connection,
    config: &crate::profile::config::ProfileConfig,
    profile_id: &str,
    kind: &str,
    fresh: bool,
    raw: &Value,
) -> Result<proposal::PackagedFrom> {
    let (named, role) = match raw {
        Value::String(named) => (named.as_str(), None),
        Value::Object(said) => (required(said, "work")?, arg(said, "role")),
        _ => return Err(Error::refused("mcp.badFrom")),
    };
    let lab = config.lab(kind).filter(|_| fresh);
    let known = if lab.is_some() {
        link::LAB
    } else {
        link::DONOR
    };
    let role = role
        .map(str::trim)
        .filter(|role| !role.is_empty())
        .unwrap_or(known);
    if role != known {
        return Err(Error::refused("mcp.unknownLinkRole")
            .param("role", role.to_owned())
            .param("known", known)
            .param("kind", config.kind_named(kind)));
    }
    let source = find_work(conn, profile_id, named)?;
    if let Some(lab) = lab {
        let reworks = lab.harvest.as_deref().is_some_and(|role| {
            config
                .harvest_kinds(role, kind)
                .any(|target| target.key == source.kind)
        });
        if !reworks {
            return Err(Error::refused("trial.noLabFor").param("kind", source.kind));
        }
        // Called as the work it reworks, as the gesture of the card calls it.
        return Ok(proposal::PackagedFrom {
            made_title: source.title.clone(),
            work_id: source.id,
            work_title: source.title,
            role: role.to_owned(),
        });
    }
    let (made_title, _) = crate::publication::made_title(
        conn,
        config,
        kind,
        &source,
        crate::profile::config::SOURCE_LOCALE,
    )?;
    Ok(proposal::PackagedFrom {
        work_id: source.id,
        work_title: source.title,
        role: role.to_owned(),
        made_title,
    })
}

/// What a package holds, in one clause for the agent's answer.
fn package_summary(proposal: &Proposal) -> String {
    let Proposal::Work(package) = proposal else {
        return String::new();
    };
    let WorkPackage {
        title,
        fields,
        unknown_fields,
        versions,
        score,
        notes,
        scenes,
        releases,
        trials,
        boards,
        bank,
        properties,
        properties_left_out,
        from,
        cuts,
        ideas,
        ideas_dropped,
        ..
    } = &**package;
    let mut parts = Vec::new();
    if let Some(from) = from {
        parts.push(format!(
            "made from “{}”{}",
            from.work_title,
            if title.is_none() {
                format!(" as “{}”", from.made_title)
            } else {
                String::new()
            }
        ));
    }
    if !cuts.is_empty() {
        parts.push(format!(
            "{} stretch{} to cut ({})",
            cuts.len(),
            if cuts.len() == 1 { "" } else { "es" },
            cuts.iter()
                .map(|cut| format!(
                    "{}-{}",
                    scene::timecode(cut.starts_at),
                    scene::timecode(cut.ends_at)
                ))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if !ideas.is_empty() {
        parts.push(format!(
            "{} cover idea{}",
            ideas.len(),
            if ideas.len() == 1 { "" } else { "s" }
        ));
    }
    if !ideas_dropped.is_empty() {
        parts.push(format!(
            "left out of the cover's ideas (not in the workspace): {}",
            ideas_dropped
                .iter()
                .map(|one| format!("idea {}: {} “{}”", one.idea, one.part, one.value))
                .collect::<Vec<_>>()
                .join("; ")
        ));
    }
    if !properties.is_empty() {
        parts.push(format!(
            "changes of {}",
            properties
                .iter()
                .map(PropertyChange::key)
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if !properties_left_out.is_empty() {
        parts.push(format!(
            "left out: {}",
            properties_left_out
                .iter()
                .map(crate::error::Reason::english)
                .collect::<Vec<_>>()
                .join("; ")
        ));
    }
    if let Some(title) = title {
        parts.push(format!("“{title}”"));
    }
    if !versions.is_empty() {
        parts.push(format!(
            "{} version{} ({})",
            versions.len(),
            if versions.len() == 1 { "" } else { "s" },
            versions
                .iter()
                .map(|v| v.role.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if !fields.is_empty() {
        parts.push(format!(
            "fields {}",
            fields.keys().cloned().collect::<Vec<_>>().join(", ")
        ));
    }
    if let Some(marks) = score {
        parts.push(format!("a score on {} axes", marks.axes.len()));
        if !marks.unknown.is_empty() {
            parts.push(format!("axes ignored: {}", marks.unknown.join(", ")));
        }
    }
    if !notes.is_empty() {
        parts.push(format!(
            "{} note{}",
            notes.len(),
            if notes.len() == 1 { "" } else { "s" }
        ));
    }
    if !scenes.is_empty() {
        parts.push(format!(
            "{} scene{}",
            scenes.len(),
            if scenes.len() == 1 { "" } else { "s" }
        ));
    }
    if !trials.is_empty() {
        parts.push(format!(
            "{} trial{}",
            trials.len(),
            if trials.len() == 1 { "" } else { "s" }
        ));
    }
    for packaged in boards {
        parts.push(format!(
            "{} card{} for `{}`",
            packaged.cards.len(),
            if packaged.cards.len() == 1 { "" } else { "s" },
            packaged.board
        ));
    }
    if !releases.is_empty() {
        parts.push(format!(
            "{} release{} ({})",
            releases.len(),
            if releases.len() == 1 { "" } else { "s" },
            releases
                .iter()
                .map(|r| r.kind.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if !bank.is_empty() {
        parts.push(format!(
            "takes {} from the bank",
            bank.iter()
                .map(|item| format!("“{}”", item.name))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if !unknown_fields.is_empty() {
        parts.push(format!(
            "fields ignored (not in the profile): {}",
            unknown_fields.join(", ")
        ));
    }
    // Named per release rather than pooled: two releases may each ignore a
    // different key, and one merged list would not say which.
    for release in releases {
        if !release.unknown_fields.is_empty() {
            parts.push(format!(
                "`{}` fields ignored (not of that kind of release): {}",
                release.kind,
                release.unknown_fields.join(", ")
            ));
        }
    }
    parts.join(", ")
}
