//! The collections of the space - an album, a book, a season: what each
//! holds, in its order, and where it stands (v1.37).

use std::collections::HashMap;

use rusqlite::Connection;
use serde_json::{Value, json};

use crate::assistant::property::collection_named;
use crate::collection::{self, Collection};
use crate::error::{Error, Result};
use crate::mcp::call::{Call, Page, arg, compact, lean};
use crate::mcp::schema::{Told, limit_arg, offset_arg, text_arg};
use crate::score::{self, ScoredWork};
use crate::work::Work;

/// What a client is told of `collections`.
pub(super) fn collections_told() -> Told {
    Told::new(
        "The collections of the space - albums, singles, cycles, a month's pack - in the \
         person's order: each with its id, kind, title, description, the fields its kind keeps \
         (`meta`), how many `works` it holds, the goal (`target_size`, how many it is meant to \
         hold, and `due_on`, the day), and its verdict by the scores of what it holds: `scored`, \
         how many works have one, their `average`, the `weakest` and the `strongest`. What says \
         nothing is left out. `collection` reads one with its works in their order - `place`, id, \
         title, kind, status, stage, score, tier, releases out and planned - a page at a time. To \
         put a work into one, propose it with `propose_work` (`collection`).",
        json!({
            "collection": text_arg("One collection, by id or exact title: read with the works in it, in order"),
            "limit": limit_arg(100),
            "offset": offset_arg(),
        }),
        &[],
    )
}

/// `collections`: every collection with where it stands, or one whole with its
/// works in order.
pub(super) fn collections(call: &Call) -> Result<String> {
    let Call {
        conn,
        profile,
        args,
        ..
    } = *call;
    let rows: HashMap<String, ScoredWork> = score::catalogue(conn, &profile.id)?
        .into_iter()
        .map(|row| (row.work_id.clone(), row))
        .collect();
    let page = Page::of(args, 100);
    let Some(named) = arg(args, "collection") else {
        let all = collection::list(conn, &profile.id)?
            .iter()
            .map(|one| lean(standing(one, &rows)))
            .collect();
        return compact(&page.cut("collections", all));
    };
    let id = collection_named(conn, &profile.id, named)?.id;
    let one = collection::get(conn, &id)?.ok_or_else(|| Error::not_found("collection", &id))?;
    let works = one
        .work_ids
        .iter()
        .enumerate()
        .filter_map(|(at, id)| {
            let row = rows.get(id)?;
            Some(json!({
                "place": at + 1, "id": row.work_id, "title": row.title, "kind": row.kind,
                "status": row.status, "stage": row.stage, "total": row.total, "tier": row.tier,
                "stale": row.stale, "released": row.released, "scheduled": row.scheduled,
            }))
        })
        .collect();
    let mut answer = page.cut("works", works);
    answer.insert("collection".into(), lean(standing(&one, &rows)));
    compact(&answer)
}

/// A collection as the window's card says it. The verdict is worked out from
/// its works' own scores, on the terms of `standingOf` in the window: a work
/// nobody has judged counts towards nothing, one judged work is neither the
/// weakest nor the strongest, and of equals the earlier in the order is named.
fn standing(one: &Collection, rows: &HashMap<String, ScoredWork>) -> Value {
    let judged: Vec<(&ScoredWork, f64)> = one
        .work_ids
        .iter()
        .filter_map(|id| rows.get(id))
        .filter_map(|row| row.total.map(|total| (row, total)))
        .collect();
    #[allow(clippy::cast_precision_loss)]
    let average = (!judged.is_empty())
        .then(|| judged.iter().map(|(_, total)| total).sum::<f64>() / judged.len() as f64);
    let first = |better: fn(f64, f64) -> bool| {
        judged
            .iter()
            .copied()
            .reduce(|best, next| if better(next.1, best.1) { next } else { best })
    };
    let ends = first(|a, b| a < b)
        .zip(first(|a, b| a > b))
        .filter(|(weakest, strongest)| weakest.1 < strongest.1);
    let end = |(row, total): (&ScoredWork, f64)| json!({ "id": row.work_id, "title": row.title, "total": total });
    json!({
        "id": one.id, "kind": one.kind, "title": one.title, "description": one.description,
        "meta": one.meta, "works": one.work_ids.len(),
        "target_size": one.target_size, "due_on": one.due_on,
        "scored": judged.len(), "average": average,
        "weakest": ends.map(|(weakest, _)| end(weakest)),
        "strongest": ends.map(|(_, strongest)| end(strongest)),
    })
}

/// The collection a work is in and its place there, as the work's card says
/// it; none for a work in none.
pub(super) fn place_of(conn: &Connection, work: &Work) -> Result<Option<Value>> {
    let Some(id) = &work.collection_id else {
        return Ok(None);
    };
    Ok(collection::get(conn, id)?.map(|one| {
        json!({
            "id": one.id, "title": one.title, "kind": one.kind,
            "place": one.work_ids.iter().position(|id| *id == work.id).map(|at| at + 1),
            "of": one.work_ids.len(),
        })
    }))
}
