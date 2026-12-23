//! The stretches of a source a work is cut from, as an agent says them: added
//! to a splice, one of them corrected, or the whole of it said anew (v0.186,
//! v0.250).

use serde_json::{Map, Value};

use crate::assistant::property::{self, PropertyChange};
use crate::assistant::proposal::{PackagedCut, PackagedFrom};
use crate::error::{Error, Reason, Result};
use crate::link;
use crate::mcp::call::{arg, find_work};
use crate::short::{SungLines, WordsState};

/// A change of a splice, or why one said was left out.
type Change = std::result::Result<PropertyChange, Reason>;

/// The stretches a package cuts its work from, each of a source the work is
/// made from: the work a new one is made from, or one a work that is there
/// was made from - the only one, unless the stretch names which (v0.186).
pub(super) fn stretches(
    conn: &rusqlite::Connection,
    profile_id: &str,
    found: Option<&crate::work::Work>,
    from: Option<&PackagedFrom>,
    raw: &Value,
) -> Result<Vec<PackagedCut>> {
    let list = raw
        .as_array()
        .filter(|list| !list.is_empty())
        .ok_or_else(|| Error::refused("mcp.cutsNotArray"))?;
    // What it can be cut from, as (id, title).
    let sources: Vec<(String, String)> = match (found, from) {
        (Some(work), _) => {
            let mut sources = Vec::new();
            for linked in link::sources(conn, &work.id)? {
                if linked.role == link::DONOR
                    && let Some(source) = crate::work::get(conn, &linked.source_id)?
                {
                    sources.push((source.id, source.title));
                }
            }
            sources
        }
        (None, Some(from)) => vec![(from.work_id.clone(), from.work_title.clone())],
        (None, None) => Vec::new(),
    };
    let title = found.map(|work| work.title.clone()).unwrap_or_default();
    let mut cuts = Vec::new();
    for (index, item) in list.iter().enumerate() {
        let item = item
            .as_object()
            .ok_or_else(|| Error::refused("mcp.cutsNotArray"))?;
        let source = match arg(item, "source") {
            Some(named) => {
                let named = find_work(conn, profile_id, named)?;
                sources
                    .iter()
                    .find(|(id, _)| *id == named.id)
                    .cloned()
                    .ok_or_else(|| {
                        Error::refused("proposal.cutNotFromSource").param("title", named.title)
                    })?
            }
            None => match sources.as_slice() {
                [only] => only.clone(),
                [] if found.is_some() => {
                    return Err(Error::refused("mcp.cutWithoutSource").param("title", title));
                }
                [] => return Err(Error::refused("mcp.cutNeedsFrom")),
                many => {
                    return Err(Error::refused("mcp.cutNeedsSource")
                        .param("title", title)
                        .param(
                            "sources",
                            many.iter()
                                .map(|(_, title)| format!("“{title}”"))
                                .collect::<Vec<_>>()
                                .join(", "),
                        ));
                }
            },
        };
        let seconds = |key: &str| -> Result<f64> {
            item.get(key).and_then(Value::as_f64).ok_or_else(|| {
                Error::refused("mcp.cutSeconds")
                    .param("index", index + 1)
                    .param("key", key.to_owned())
            })
        };
        let work = crate::work::get(conn, &source.0)?
            .ok_or_else(|| Error::not_found("work", &source.0))?;
        // An end said in seconds is the end, whatever the lines are: a
        // stretch often opens a breath before its first word.
        let (starts_at, ends_at) = match by_lines(conn, &work, item, index)? {
            Some((from, to)) => (
                item.get("starts_at")
                    .and_then(Value::as_f64)
                    .unwrap_or(from),
                item.get("ends_at").and_then(Value::as_f64).unwrap_or(to),
            ),
            None => (seconds("starts_at")?, seconds("ends_at")?),
        };
        crate::cut::check(&work, starts_at, ends_at)?;
        cuts.push(PackagedCut {
            source_id: source.0,
            source_title: source.1,
            starts_at,
            ends_at,
            label: arg(item, "label")
                .map(str::trim)
                .filter(|label| !label.is_empty())
                .map(str::to_owned),
        });
    }
    Ok(cuts)
}

/// The sung lines of a work, or why it has none.
pub(super) fn sung(
    conn: &rusqlite::Connection,
    config: &crate::profile::config::ProfileConfig,
    work: &crate::work::Work,
) -> Result<SungLines> {
    crate::short::sung_lines(conn, config, work)?.map_err(|state| {
        let title = work.title.clone();
        match state {
            WordsState::Unreadable { file } => Error::refused("mcp.timingUnreadable")
                .param("title", title)
                .param("file", file),
            WordsState::NoText => Error::refused("mcp.timingNoText").param("title", title),
            _ => Error::refused("mcp.timingNone").param("title", title),
        }
    })
}

/// The seconds of a stretch said by the lines sung in it (v1.36): `lines`, a
/// number of `timing` or the first and the last. None when it says none.
fn by_lines(
    conn: &rusqlite::Connection,
    source: &crate::work::Work,
    said: &Map<String, Value>,
    index: usize,
) -> Result<Option<(f64, f64)>> {
    let Some(raw) = said.get("lines").filter(|raw| !raw.is_null()) else {
        return Ok(None);
    };
    let number = |raw: &Value| raw.as_u64().and_then(|n| usize::try_from(n).ok());
    let ends = match raw {
        Value::Array(ends) => match ends.as_slice() {
            [only] => number(only).map(|n| (n, n)),
            [first, last] => number(first).zip(number(last)),
            _ => None,
        },
        one => number(one).map(|n| (n, n)),
    };
    let (first, last) = ends
        .filter(|(first, last)| *first >= 1 && first <= last)
        .ok_or_else(|| Error::refused("mcp.cutLines").param("index", index + 1))?;
    let config = crate::profile::config_for(conn, &source.profile_id)?;
    let told = sung(conn, &config, source)?;
    let line = |n: usize| told.lines.iter().find(|line| line.line == n);
    match (line(first), line(last)) {
        (Some(from), Some(to)) => Ok(Some((from.starts_at, to.ends_at))),
        _ => Err(Error::refused("mcp.cutNoSuchLine")
            .param("index", index + 1)
            .param("title", source.title.clone())
            .param("count", told.lines.len())),
    }
}

/// A work that is there made from another (v1.22): the change, with its
/// stretches taken along - the ones said, or the ones it has, at the same
/// seconds of the new source. None when it is made from that one already.
pub(super) fn made_from_another(
    conn: &rusqlite::Connection,
    profile_id: &str,
    work: &crate::work::Work,
    from: &PackagedFrom,
    said: Option<&Value>,
) -> Result<Option<PropertyChange>> {
    let donors: Vec<link::Link> = link::sources(conn, &work.id)?
        .into_iter()
        .filter(|linked| linked.role == link::DONOR)
        .collect();
    let was = match donors.as_slice() {
        [] => None,
        [only] if only.source_id == from.work_id => return Ok(None),
        [only] => Some(property::Named {
            id: only.source_id.clone(),
            name: only.source_title.clone(),
        }),
        many => {
            return Err(Error::refused("mcp.fromSeveral")
                .param("title", work.title.clone())
                .param(
                    "sources",
                    many.iter()
                        .map(|linked| format!("“{}”", linked.source_title))
                        .collect::<Vec<_>>()
                        .join(", "),
                ));
        }
    };
    property::check_source(conn, work, &from.work_id, &from.work_title)?;
    // Said as a list, or as `replace`: either is the whole splice, since
    // nothing of the old source can stand beside it.
    let whole = match said {
        Some(Value::Object(ways)) => {
            if ways.keys().any(|key| key != "replace") {
                return Err(Error::refused("mcp.cutsWithFrom"));
            }
            ways.get("replace")
        }
        other => other,
    };
    let cuts = match whole {
        Some(raw) => stretches(conn, profile_id, None, Some(from), raw)?,
        None => crate::cut::for_work(conn, &work.id)?
            .iter()
            .map(|cut| PackagedCut {
                source_id: from.work_id.clone(),
                source_title: from.work_title.clone(),
                ..property::stretch(cut)
            })
            .collect(),
    };
    for cut in &cuts {
        property::check_stretch(conn, std::slice::from_ref(&from.work_id), cut)?;
    }
    Ok(Some(PropertyChange::Source {
        was,
        becomes: property::Named {
            id: from.work_id.clone(),
            name: from.work_title.clone(),
        },
        cuts,
    }))
}

/// What `cuts` says of a splice that is there (v0.250): `add`, stretches after
/// the last; `revise`, one by one - by id, or by its number in the splice -
/// only in what is said of it; `replace`, the whole splice anew. A stretch
/// the work does not have is left out and named.
pub(super) fn recut(
    conn: &rusqlite::Connection,
    profile_id: &str,
    work: &crate::work::Work,
    said: &Map<String, Value>,
) -> Result<(Vec<PackagedCut>, Vec<Change>)> {
    if let Some(strange) = said
        .keys()
        .find(|key| !["add", "revise", "replace"].contains(&key.as_str()))
    {
        return Err(Error::refused("mcp.cutsUnknownWay").param("key", strange.clone()));
    }
    let way = |key: &str| said.get(key).filter(|raw| !raw.is_null());
    if way("replace").is_some() && (way("add").is_some() || way("revise").is_some()) {
        return Err(Error::refused("mcp.cutsReplaceAlone"));
    }
    let standing = crate::cut::for_work(conn, &work.id)?;
    let mut changes = Vec::new();
    if let Some(raw) = way("replace") {
        let becomes = stretches(conn, profile_id, Some(work), None, raw)?;
        let was: Vec<_> = standing.iter().map(property::stretch).collect();
        if was != becomes {
            changes.push(Ok(PropertyChange::Cuts { was, becomes }));
        }
        return Ok((Vec::new(), changes));
    }
    if let Some(raw) = way("revise") {
        let list = raw
            .as_array()
            .filter(|list| !list.is_empty())
            .ok_or_else(|| Error::refused("mcp.cutsNotArray"))?;
        for (index, one) in list.iter().enumerate() {
            let one = one
                .as_object()
                .ok_or_else(|| Error::refused("mcp.cutsNotArray"))?;
            match revised(conn, &standing, one, index) {
                Ok(Some(change)) => changes.push(Ok(change)),
                Ok(None) => {}
                Err(cause)
                    if cause
                        .refusal()
                        .is_some_and(|refusal| refusal.code.starts_with("property.")) =>
                {
                    changes.push(Err(cause.reason()));
                }
                Err(cause) => return Err(cause),
            }
        }
    }
    let added = match way("add") {
        Some(raw) => stretches(conn, profile_id, Some(work), None, raw)?,
        None => Vec::new(),
    };
    Ok((added, changes))
}

/// One stretch of a splice as an agent corrects it: the ends and the label
/// it names over the ones that stand, held to the source's length. None when
/// it stands so already.
fn revised(
    conn: &rusqlite::Connection,
    standing: &[crate::cut::Cut],
    said: &Map<String, Value>,
    index: usize,
) -> Result<Option<PropertyChange>> {
    let named = match said.get("cut") {
        Some(Value::String(text)) => text.trim().to_owned(),
        Some(Value::Number(number)) => number.to_string(),
        _ => return Err(Error::refused("mcp.cutNotNamed").param("index", index + 1)),
    };
    let Some((at, cut)) = standing
        .iter()
        .enumerate()
        .find(|(at, cut)| cut.id == named || (at + 1).to_string() == named)
    else {
        return Err(Error::refused("property.unknownCut")
            .param("cut", named)
            .param("count", standing.len()));
    };
    let was = property::stretch(cut);
    let mut becomes = was.clone();
    if said.get("lines").is_some_and(|raw| !raw.is_null()) {
        let source = crate::work::get(conn, &cut.source_id)?
            .ok_or_else(|| Error::not_found("work", &cut.source_id))?;
        if let Some((from, to)) = by_lines(conn, &source, said, index)? {
            becomes.starts_at = from;
            becomes.ends_at = to;
        }
    }
    for (key, end) in [
        ("starts_at", &mut becomes.starts_at),
        ("ends_at", &mut becomes.ends_at),
    ] {
        if let Some(raw) = said.get(key).filter(|raw| !raw.is_null()) {
            *end = raw.as_f64().ok_or_else(|| {
                Error::refused("mcp.cutSeconds")
                    .param("index", index + 1)
                    .param("key", key.to_owned())
            })?;
        }
    }
    if let Some(raw) = said.get("label") {
        becomes.label = raw
            .as_str()
            .map(str::trim)
            .filter(|label| !label.is_empty())
            .map(str::to_owned);
    }
    if becomes == was {
        return Ok(None);
    }
    property::check_stretch(conn, std::slice::from_ref(&cut.source_id), &becomes)?;
    Ok(Some(PropertyChange::Cut {
        id: cut.id.clone(),
        number: at + 1,
        was,
        becomes,
    }))
}
