//! What goes out and when: the calendar, the rules a month is checked by, a
//! month's drafts and the text a release goes out under.

use std::collections::{BTreeMap, BTreeSet};

use rusqlite::Connection;
use serde_json::{Map, Value, json};

use crate::assistant::apply;
use crate::assistant::proposal::{self, PackagedVersion, Proposal};
use crate::error::{Error, Result};
use crate::mcp::call::{Call, Page, arg, compact, find_work, lean, required};
use crate::mcp::deliver::deliver;
use crate::mcp::schema::{Told, limit_arg, offset_arg, short_arg, text_arg, work_arg};
use crate::speech::Speech;
use crate::work;
use crate::{profile, release};

/// What a client is told of `calendar`.
pub(super) fn calendar_told() -> Told {
    Told::new(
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
         last read, and `groups` is empty while there is too little to compare. \
         `expected` (v1.23): releases nobody has booked yet that the space's habit puts on \
         a day - the short that has followed most of the last clips the day after - each \
         with its `date`, `kind`, the work it follows and `days_after`. `free_days`: the days \
         ahead a release could be given, by the rhythm, with nothing booked, planned, \
         expected or closed on them; of the days asked for, else of the next thirty. Plan on \
         these.",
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
    )
}

/// `calendar`: the releases with a date, the days closed, the planned slots
/// and, when asked, what the neighbouring spaces put out on the same days.
pub(super) fn calendar(call: &Call) -> Result<String> {
    let Call {
        conn,
        session,
        profile,
        config,
        args,
    } = *call;
    let (from, to) = days_named(args)?;
    let ahead = days_ahead(config, from, to)?;
    let from = from.map(|day| day.to_string());
    let to = to.map(|day| day.to_string());
    let within = |at: &str| {
        from.as_deref().is_none_or(|day| at >= day) && to.as_deref().is_none_or(|day| at <= day)
    };
    let mut releases: Vec<release::ScheduledRelease> = release::calendar(conn, &profile.id)?
        .into_iter()
        .filter(|r| r.release.scheduled_at.as_deref().is_some_and(within))
        .collect();
    let standing = crate::playlist::names(conn, &profile.id)?;
    for one in &mut releases {
        let names = standing.get(&one.release.id);
        crate::release_meta::tell(&mut one.release, names);
    }
    let page = Page::short(args, 100);
    let lines = releases
        .iter()
        .map(|one| {
            if page.summary {
                Ok(told_short(one))
            } else {
                serde_json::to_value(one)
            }
        })
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut answer = page.cut("releases", lines);
    // What stands beside the releases is read once, with the first of them.
    if page.offset > 0 {
        return compact(&answer);
    }
    // A span still running on `from` is part of what lies ahead.
    let closed: Vec<crate::time_off::TimeOff> = crate::time_off::list(conn, &profile.id)?
        .into_iter()
        .filter(|span| {
            from.as_deref()
                .is_none_or(|day| span.ends_on.as_str() >= day)
                && to
                    .as_deref()
                    .is_none_or(|day| span.starts_on.as_str() <= day)
        })
        .collect();
    // The planned slots (v0.138): a work meant for a day before
    // anything of it can go out.
    let window = config.plan_window();
    let mut plans = Vec::new();
    for plan in crate::work_plan::open(conn, &profile.id, window)? {
        if !within(plan.scheduled_at.as_str()) {
            continue;
        }
        let Some(work) = work::get(conn, &plan.work_id)? else {
            continue;
        };
        let made = crate::link::derived(conn, &work.id)?.len();
        plans.push(json!({
            "id": plan.id, "work_id": work.id, "title": work.title, "kind": work.kind,
            "stage": work.stage, "scheduled_at": plan.scheduled_at, "note": plan.note,
            "derivative_count": made,
        }));
    }
    // The neighbours on the same days (v0.151, FR-20 20.2).
    let mut days: BTreeSet<String> = releases
        .iter()
        .filter_map(|r| r.release.scheduled_at.as_deref())
        .map(|at| at.get(..10).unwrap_or(at).to_owned())
        .collect();
    days.extend(
        plans
            .iter()
            .filter_map(|plan| plan["scheduled_at"].as_str().map(str::to_owned)),
    );
    let wanted: Option<Vec<String>> = match args.get("cross_spaces") {
        Some(Value::Bool(true)) => Some(Vec::new()),
        Some(Value::Array(names)) => Some(
            names
                .iter()
                .filter_map(Value::as_str)
                .map(|name| name.trim().to_owned())
                .collect(),
        ),
        _ => None,
    };
    // What did better than the usual of its door (v0.200, wish 9724): the
    // dashboard's "What worked", for an agent planning the next month. Each
    // value says how many works it rests on, so two is weighed as two.
    let worked = crate::analytics::what_worked(conn, config, &profile.id)?;
    // What no row says yet: the shorts the habit brings, and the days left.
    let mut expected = crate::ahead::expected(conn, &profile.id, config, ahead.today)?;
    let free = crate::ahead::free(
        conn,
        &profile.id,
        config,
        ahead.first,
        ahead.last,
        &expected,
    )?;
    expected.retain(|one| within(one.date.as_str()));
    answer.insert("expected".into(), serde_json::to_value(expected)?);
    if let Some(free) = free {
        answer.insert("free_days".into(), json!(free));
    }
    answer.insert("closed".into(), serde_json::to_value(closed)?);
    answer.insert("work_plans".into(), Value::Array(plans));
    answer.insert("what_worked".into(), serde_json::to_value(worked)?);
    if let Some(wanted) = wanted {
        let neighbours = session
            .space
            .as_ref()
            .map(|space| space.neighbours.clone())
            .unwrap_or_default();
        let mut found = Vec::new();
        let mut queued = Vec::new();
        for (name, database) in neighbours
            .iter()
            .filter(|(name, _)| wanted.is_empty() || wanted.contains(name))
        {
            let read = neighbour(name, database, &days)?;
            found.extend(read.dated);
            queued.extend(read.queued);
        }
        answer.insert("cross_spaces".into(), Value::Array(found));
        answer.insert("cross_spaces_queue".into(), Value::Array(queued));
    }
    compact(&answer)
}

/// The days `calendar` looks for free ones among.
struct DaysAhead {
    today: time::Date,
    first: time::Date,
    last: time::Date,
}

/// The days asked for, none before tomorrow: today is already under way. With
/// no end said, thirty days.
fn days_ahead(
    config: &crate::profile::config::ProfileConfig,
    from: Option<jiff::civil::Date>,
    to: Option<jiff::civil::Date>,
) -> Result<DaysAhead> {
    let day = |day: jiff::civil::Date| crate::layout::parse_date(&day.to_string());
    let today = day(today_for(config))?;
    let tomorrow = today + time::Duration::DAY;
    let first = from.map(day).transpose()?.unwrap_or(tomorrow).max(tomorrow);
    let last = match to {
        Some(to) => day(to)?,
        None => first + time::Duration::days(29),
    };
    Ok(DaysAhead { today, first, last })
}

/// A release as `calendar` tells it unless asked for the whole (v0.238): what
/// it is, when, where it went, and what it still lacks. The texts it goes out
/// under were most of the answer - half a million characters of a year - and
/// a plan is made without them. The names are the whole release's, so a
/// reader of one reads the other.
fn told_short(one: &release::ScheduledRelease) -> Value {
    use crate::readiness::Need;
    let planned = &one.release;
    let missing: Vec<String> = if planned.released_at.is_some() {
        Vec::new()
    } else {
        one.readiness
            .checks
            .iter()
            .filter(|check| !check.done)
            .map(|check| match &check.need {
                Need::Role { key } => format!("text: {key}"),
                Need::Score => "score".into(),
                Need::Cover => "cover".into(),
                Need::Field { key } => format!("field: {key}"),
                Need::Check { key } => format!("check: {key}"),
            })
            .collect()
    };
    lean(json!({
        "id": planned.id, "kind": planned.kind, "status": planned.status,
        "work_id": planned.work_id, "work_title": one.work_title, "work_kind": one.work_kind,
        "scheduled_at": planned.scheduled_at, "hour": one.hour,
        "slot_pinned_at": planned.slot_pinned_at,
        "released_at": planned.released_at, "url": planned.url,
        "availability": planned.availability,
        "total": one.total, "tier": one.tier,
        "missing": missing,
    }))
}

/// What a client is told of `outgoing`.
pub(super) fn outgoing_told() -> Told {
    Told::new(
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
         after the rest; `title` keeps what is called so, or made from what is; `every: true` is every release of the space, any day or none, out \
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
            "title": text_arg("Only works whose title holds this, or that are made from one whose title does: a song's name gives its clip and its shorts"),
            "limit": limit_arg(100),
            "offset": { "type": "integer", "description": "How many to skip" },
        }),
        &[],
    )
}

/// `outgoing`: what goes out over a span of days (v0.188, ADR 0108) - each
/// release as the window's put-out-by-hand step gives it: the file its
/// place is handed, the cover, the fields and the meta it goes out under,
/// its door's label and link patterns, and the moment, on its clock and as
/// an instant. What cannot go out yet, or is out already, comes apart with
/// why. A span is `from`..`to` or a `month`; without either, the next 31
/// days from today on the rhythm's clock. `out` reads what is out already
/// as steps too, `undated` adds what has no day yet, and `every` is every
/// release of the space - what a script that links a channel reads.
pub(super) fn outgoing(call: &Call) -> Result<String> {
    let Call {
        conn,
        profile,
        config,
        args,
        ..
    } = *call;
    let today = today_for(config);
    let flag = |key: &str| args.get(key).and_then(Value::as_bool).unwrap_or(false);
    let every = flag("every");
    if every
        && ["from", "to", "month"]
            .iter()
            .any(|key| args.contains_key(*key))
    {
        return Err(Error::refused("mcp.everyOrSpan"));
    }
    let span = if every {
        None
    } else {
        Some(span(args, today)?)
    };
    let reach = crate::studio::Reach {
        span: span.clone(),
        out: every || flag("out"),
        undated: every || flag("undated"),
        fileless: every,
    };
    let today = today.to_string();
    let door = arg(args, "door");
    if let Some(door) = door
        && !config.all_release_kinds().iter().any(|one| one.key == door)
    {
        let known: Vec<String> = config
            .all_release_kinds()
            .iter()
            .map(|one| one.key.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        return Err(Error::refused("mcp.unknownDoor")
            .param("door", door)
            .param("known", known.join(", ")));
    }
    let works: Option<BTreeSet<String>> = match args.get("works") {
        None | Some(Value::Null) => None,
        Some(Value::Array(named)) => Some(
            named
                .iter()
                .map(|one| {
                    let name = one
                        .as_str()
                        .ok_or_else(|| Error::refused("mcp.worksNotArray"))?;
                    Ok(find_work(conn, &profile.id, name.trim())?.id)
                })
                .collect::<Result<_>>()?,
        ),
        Some(_) => return Err(Error::refused("mcp.worksNotArray")),
    };
    let called = match arg(args, "title")
        .map(str::trim)
        .filter(|said| !said.is_empty())
    {
        Some(said) => Some(called(conn, &profile.id, said)?),
        None => None,
    };
    let of_these = |work_id: &String| {
        works.as_ref().is_none_or(|works| works.contains(work_id))
            && called.as_ref().is_none_or(|works| works.contains(work_id))
    };
    let keep = |release: &release::Release| {
        door.is_none_or(|door| release.kind == door) && of_these(&release.work_id)
    };
    let mut pack = crate::studio::outgoing(conn, &profile.id, &reach, &today)?;
    pack.items.retain(|item| keep(&item.release));
    pack.skipped.retain(|skip| {
        of_these(&skip.work_id)
            && door.is_none_or(|door| skip.release_kind.as_deref() == Some(door))
    });
    let items = pack
        .items
        .iter()
        .map(serde_json::to_value)
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut answer = Page::of(args, 100).cut("items", items);
    if let Some((from, to)) = span {
        answer.insert("from".into(), json!(from));
        answer.insert("to".into(), json!(to));
    }
    answer.insert("skipped".into(), serde_json::to_value(&pack.skipped)?);
    compact(&answer)
}

/// The works whose title holds `said`, in any case, and everything made from
/// them (v1.23): asked by a song's name, its clip and its shorts answer.
fn called(conn: &Connection, profile_id: &str, said: &str) -> Result<BTreeSet<String>> {
    let wanted = crate::search::fold(said);
    let mut found: BTreeSet<String> = conn
        .prepare("SELECT id, title FROM work WHERE profile_id = ?1")?
        .query_map([profile_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?
        .into_iter()
        .filter(|(_, title)| crate::search::fold(title).contains(&wanted))
        .map(|(id, _)| id)
        .collect();
    for (work_id, above) in crate::link::ancestors_by_work(conn, profile_id)? {
        if above.iter().any(|source| found.contains(source)) {
            found.insert(work_id);
        }
    }
    Ok(found)
}

/// Today on the rhythm's clock, the day a channel lives by; on this
/// machine's when the rhythm names no zone.
pub(super) fn today_for(config: &crate::profile::config::ProfileConfig) -> jiff::civil::Date {
    let zone = config
        .rhythm
        .as_ref()
        .and_then(|rhythm| rhythm.timezone.as_deref())
        .and_then(|name| jiff::tz::TimeZone::get(name).ok())
        .unwrap_or_else(jiff::tz::TimeZone::system);
    jiff::Timestamp::now().to_zoned_datetime(zone).date()
}

/// The days `outgoing` reads: `from`..`to`, both inside, or a `month`; the
/// 31 days from `today` when neither is given.
fn span(
    args: &serde_json::Map<String, Value>,
    today: jiff::civil::Date,
) -> Result<(String, String)> {
    let (from, to) = days_named(args)?;
    let from = from.unwrap_or(today);
    let to = match to {
        Some(to) => to,
        None => from.checked_add(jiff::Span::new().days(30)).map_err(|_| {
            Error::refused("mcp.badDay")
                .param("key", "from")
                .param("value", from.to_string())
        })?,
    };
    forwards(from, to)?;
    Ok((from.to_string(), to.to_string()))
}

/// The days a call names: `from` and `to`, either left out, or the first and
/// the last of a `month`.
fn days_named(
    args: &serde_json::Map<String, Value>,
) -> Result<(Option<jiff::civil::Date>, Option<jiff::civil::Date>)> {
    let day = |key: &str| -> Result<Option<jiff::civil::Date>> {
        arg(args, key)
            .map(|value| {
                value.parse::<jiff::civil::Date>().map_err(|_| {
                    Error::refused("mcp.badDay")
                        .param("key", key)
                        .param("value", value)
                })
            })
            .transpose()
    };
    if let Some(month) = arg(args, "month") {
        if args.contains_key("from") || args.contains_key("to") {
            return Err(Error::refused("mcp.monthOrSpan"));
        }
        let first = format!("{month}-01")
            .parse::<jiff::civil::Date>()
            .ok()
            .filter(|_| month.len() == 7)
            .ok_or_else(|| Error::refused("mcp.badMonth").param("value", month))?;
        return Ok((Some(first), Some(first.last_of_month())));
    }
    let (from, to) = (day("from")?, day("to")?);
    if let (Some(from), Some(to)) = (from, to) {
        forwards(from, to)?;
    }
    Ok((from, to))
}

fn forwards(from: jiff::civil::Date, to: jiff::civil::Date) -> Result<()> {
    if to < from {
        return Err(Error::refused("mcp.backwardsSpan")
            .param("from", from.to_string())
            .param("to", to.to_string()));
    }
    Ok(())
}

/// The most works of one neighbour's queue `calendar` names, strongest first:
/// enough to keep two channels apart, and not a catalogue.
const QUEUE_NAMED: usize = 50;

/// What a neighbouring space says of itself to `calendar`.
#[derive(Default)]
struct Neighbour {
    /// What it puts out or plans on the days asked about.
    dated: Vec<Value>,
    /// What it means to put out and has given no day.
    queued: Vec<Value>,
}

/// What a neighbouring space puts out or plans on `days`, and what waits in
/// its queue with no day yet (v0.179), in the compact fields `calendar`'s
/// `cross_spaces` gives (v0.151, FR-20 20.2): the space, the day, the title,
/// the cover's idea, the genre and the mood - nothing of its texts, its canon
/// or its people. Read from its database opened for reading only; a space
/// that cannot be read says nothing.
fn neighbour(name: &str, database: &std::path::Path, days: &BTreeSet<String>) -> Result<Neighbour> {
    let Ok(conn) = crate::db::open_read_only(database) else {
        return Ok(Neighbour::default());
    };
    let Some(profile) = profile::active(&conn)? else {
        return Ok(Neighbour::default());
    };
    let mut dated: Vec<(String, String)> = Vec::new();
    for entry in release::calendar(&conn, &profile.id)? {
        if let Some(at) = entry.release.scheduled_at.as_deref() {
            dated.push((
                at.get(..10).unwrap_or(at).to_owned(),
                entry.release.work_id.clone(),
            ));
        }
    }
    let config = profile::config_for(&conn, &profile.id)?;
    for plan in crate::work_plan::open(&conn, &profile.id, config.plan_window())? {
        dated.push((plan.scheduled_at.clone(), plan.work_id.clone()));
    }
    let said = |work: &work::Work| {
        let text = |key: &str| {
            work.meta
                .get(key)
                .and_then(Value::as_str)
                .map(str::to_owned)
        };
        let cover_idea = text("cover_idea")
            .or_else(|| (!work.cover.idea.trim().is_empty()).then(|| work.cover.idea.clone()));
        json!({
            "space_name": name,
            "title": work.title,
            "cover_idea": cover_idea,
            "genre": text("genre"),
            "mood": text("mood"),
        })
    };
    // A work in the queue that holds a planned slot has its day already.
    let placed: BTreeSet<&String> = dated.iter().map(|(_, work_id)| work_id).collect();
    let months = crate::collection::months(&conn, &config, &profile.id)?;
    let mut queued = Vec::new();
    for entry in release::queue(&conn, &profile.id)? {
        let work_id = &entry.release.work_id;
        if placed.contains(work_id) || queued.len() == QUEUE_NAMED {
            continue;
        }
        let Some(work) = work::get(&conn, work_id)? else {
            continue;
        };
        let mut line = said(&work);
        // The month of the collection it waits in, when that says one.
        line["month"] = months.get(work_id).map_or(Value::Null, |(year, month)| {
            json!(format!("{year:04}-{:02}", u8::from(*month)))
        });
        queued.push(line);
    }
    let mut out = Vec::new();
    for (day, work_id) in &dated {
        if !days.contains(day) {
            continue;
        }
        let Some(work) = work::get(&conn, work_id)? else {
            continue;
        };
        let mut line = said(&work);
        line["date"] = json!(day);
        out.push(line);
    }
    Ok(Neighbour { dated: out, queued })
}

/// What a client is told of `quotas`.
pub(super) fn quotas_told() -> Told {
    Told::new(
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
    )
}

/// `quotas`: the space's rules checked over a work, a collection, a month or
/// the whole space.
pub(super) fn quotas(call: &Call) -> Result<String> {
    let Call {
        conn,
        profile,
        args,
        ..
    } = *call;
    let work_id = match arg(args, "work") {
        Some(named) => Some(find_work(conn, &profile.id, named)?.id),
        None => None,
    };
    let collection_id = match arg(args, "collection") {
        Some(named) => {
            let named = named.trim();
            let found = crate::collection::list(conn, &profile.id)?
                .into_iter()
                .find(|one| one.id == named || one.title.trim() == named)
                .ok_or_else(|| Error::not_found("collection", named))?;
            Some(found.id)
        }
        None => None,
    };
    let subject = crate::canon::quota::QuotaSubject {
        work_id,
        collection_id,
        month: arg(args, "month").map(str::to_owned),
    };
    compact(&crate::canon::quota::check(conn, &subject)?)
}

/// What a client is told of `propose_batch_prompts`.
pub(super) fn propose_batch_prompts_told() -> Told {
    Told::new(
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
    )
}

/// `propose_batch_prompts`: a month's drafts written in one pass, as one
/// proposal.
pub(super) fn propose_batch_prompts(call: &Call) -> Result<String> {
    let Call {
        conn,
        session,
        profile,
        config,
        args,
    } = *call;
    let collection_id = match arg(args, "collection") {
        Some(named) => {
            let named = named.trim();
            let found = crate::collection::list(conn, &profile.id)?
                .into_iter()
                .find(|one| one.id == named || one.title.trim() == named)
                .ok_or_else(|| Error::not_found("collection", named))?;
            Some(found.id)
        }
        None => None,
    };
    let month = arg(args, "month").map(|month| month.trim().to_owned());
    if let Some(month) = &month {
        crate::period::month_of(month)?;
    }
    let bank_items = crate::canon::pool::by_name(conn, config, &profile.id)?;
    let mut items = Vec::new();
    let mut left_out: Vec<String> = Vec::new();
    let mut body = String::new();
    for raw in args
        .get("works")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let raw = raw.as_object().cloned().unwrap_or_default();
        let found = find_work(conn, &profile.id, required(&raw, "work")?)?;
        let (fields, unknown) = proposal::fields_from(
            raw.get("fields")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default(),
            config,
        );
        left_out.extend(
            unknown
                .into_iter()
                .map(|key| format!("{} ({key})", found.title)),
        );
        let mut versions = Vec::new();
        for version in raw
            .get("versions")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let version = version.as_object().cloned().unwrap_or_default();
            let role = required(&version, "role")?;
            config.require_role(&found.kind, role)?;
            versions.push(PackagedVersion {
                role: role.to_owned(),
                body: required(&version, "body")?.to_owned(),
                label: None,
                from: None,
            });
        }
        let (bank, unknown) = crate::canon::pool::find(
            &bank_items,
            raw.get("bank")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_owned),
        );
        left_out.extend(
            unknown
                .into_iter()
                .map(|name| format!("{} (bank: {name})", found.title)),
        );
        let title = arg(&raw, "title").map(str::to_owned);
        body.push_str(&format!(
            "### {}\n",
            title.as_deref().unwrap_or(&found.title)
        ));
        for (key, value) in &fields {
            let said = value
                .as_str()
                .map_or_else(|| value.to_string(), str::to_owned);
            body.push_str(&format!("- {key}: {said}\n"));
        }
        for version in &versions {
            body.push_str(&format!(
                "\n{}:\n\n```\n{}\n```\n",
                version.role, version.body
            ));
        }
        body.push('\n');
        items.push(proposal::MonthItem {
            work_id: found.id.clone(),
            work_title: found.title.clone(),
            title,
            fields,
            versions,
            bank,
        });
    }
    if items.is_empty() {
        return Err(Error::refused("proposal.monthEmpty"));
    }
    let mut terms = Vec::new();
    for raw in args
        .get("register")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let raw = raw.as_object().cloned().unwrap_or_default();
        let word = required(&raw, "word")?.trim().to_owned();
        let scope = match arg(&raw, "scope") {
            None => crate::register::TermScope::Lyrics,
            Some(said) => serde_json::from_value(Value::String(said.to_owned()))
                .map_err(|_| Error::refused("mcp.badTermScope").param("scope", said))?,
        };
        terms.push(proposal::MonthTerm {
            word,
            scope,
            note: arg(&raw, "note").map(str::to_owned),
        });
    }
    let count = items.len();
    deliver(
        conn,
        &profile.id,
        session,
        None,
        Proposal::Month {
            collection_id,
            month,
            items,
            terms,
        },
        body.trim_end(),
        None,
    )?;
    let mut said = format!(
        "Proposed {count} works of the month in one proposal. It waits in the chat named after you, with the checklist the quotas give; one click applies all of it."
    );
    if !left_out.is_empty() {
        said.push_str(&format!(" Left out: {}.", left_out.join("; ")));
    }
    Ok(said)
}

/// What a client is told of `propose_release`.
pub(super) fn propose_release_told() -> Told {
    Told::new(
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
    )
}

/// `propose_release`: what one release goes out under, field by field - a
/// field said empty is cleared (v0.250) - and when it goes out.
pub(super) fn propose_release(call: &Call) -> Result<String> {
    let Call {
        conn,
        session,
        profile,
        args,
        ..
    } = *call;
    let found = find_work(conn, &profile.id, required(args, "work")?)?;
    // A publication goes out once (ADR 0051): the work names its
    // release.
    let chosen = release::of_work(conn, &found.id)?.ok_or_else(|| {
        Error::refused("mcp.workHasNoRelease").param("title", found.title.clone())
    })?;
    let declared = crate::release_meta::declared(conn, &chosen.id)?;
    let known = declared
        .iter()
        .map(|field| field.key.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let slot = slot_of(args, &chosen, &found.title)?;
    let raw = args.get("fields").filter(|raw| !raw.is_null());
    if raw.is_none() && slot.is_none() && !SLOT_ARGUMENTS.iter().any(|key| args.contains_key(*key))
    {
        return Err(Error::refused("mcp.missingArg").param("key", "fields"));
    }
    // None of them its kind's: the ones it has, rather than "nothing was
    // filled" (v0.238) - `name` for `title` is found in one call.
    if let Some(given) = raw.and_then(Value::as_object)
        && !given.is_empty()
        && !given
            .keys()
            .any(|key| declared.iter().any(|field| field.key == *key))
    {
        return Err(Error::refused("mcp.releaseFieldsUnknown")
            .param("title", found.title.clone())
            .param("kind", chosen.kind.clone())
            .param(
                "given",
                given.keys().cloned().collect::<Vec<_>>().join(", "),
            )
            .param("known", known));
    }
    let (mut fields, unknown) = match raw {
        Some(raw) => proposal::release_words(raw, &declared, true)
            .map_err(|why| Error::refused("mcp.releaseFieldsUnread").param("why", why))?,
        None => (Map::new(), Vec::new()),
    };
    let unknown_playlists =
        crate::release_meta::settle_playlists(conn, &profile.id, &declared, &mut fields)?;
    // What already stands as said is no change, as a package's is none: a
    // field cleared that was empty, a text proposed word for word.
    let mut stands = BTreeMap::new();
    for field in &declared {
        stands.insert(
            field.key.clone(),
            crate::release_meta::holds(conn, &chosen, field)?,
        );
    }
    fields.retain(|key, said| {
        let stands = stands.get(key).map(String::as_str).unwrap_or_default();
        said.as_str().unwrap_or_default() != stands.trim()
    });
    if fields.is_empty() && slot.is_none() {
        // Nothing of it but names of no playlist: which there are, rather
        // than that nothing would change.
        if !unknown_playlists.is_empty() {
            return Err(no_playlists(conn, &profile.id, &unknown_playlists)?);
        }
        return Err(Error::refused("mcp.nothingToChange").param("title", found.title.clone()));
    }
    let proposal = crate::release_meta::public(
        conn,
        Proposal::Release {
            release_id: chosen.id.clone(),
            fields,
            unknown: unknown.clone(),
            unknown_playlists: unknown_playlists.clone(),
            slot: slot.clone(),
        },
    )?;
    let Proposal::Release { fields, .. } = &proposal else {
        return Err(Error::Internal(
            "a release proposal read as something else".into(),
        ));
    };
    let body = apply::render_release(fields, slot.as_ref(), &declared, Speech::ENGLISH);
    let cleared: Vec<&str> = declared
        .iter()
        .filter(|field| fields.get(&field.key).and_then(Value::as_str) == Some(""))
        .map(|field| field.key.as_str())
        .collect();
    let mut parts = Vec::new();
    let written = fields.len() - cleared.len();
    if written > 0 {
        parts.push(format!(
            "{written} field{}",
            if written == 1 { "" } else { "s" }
        ));
    }
    if !cleared.is_empty() {
        parts.push(format!("clearing {}", cleared.join(", ")));
    }
    if let Some(slot) = &slot {
        parts.push(format!(
            "going out {}",
            apply::said_slot(&slot.becomes, Speech::ENGLISH)
        ));
    }
    let parts = parts.join(", ");
    deliver(
        conn,
        &profile.id,
        session,
        Some(&found),
        proposal,
        &body,
        arg(args, "note"),
    )?;
    let mut said = format!(
        "Proposed for the {} release of “{}”: {parts}; it waits in the chat on the work, each thing beside what stands now.",
        chosen.kind, found.title
    );
    if !unknown.is_empty() {
        said.push_str(&format!(
            " Left out, as the kind of release has no such field: {}; its fields are {known}.",
            unknown.join(", ")
        ));
    }
    if !unknown_playlists.is_empty() {
        said.push_str(&format!(
            " Left out, as the space has no such playlist: {}; it has {}.",
            unknown_playlists.join(", "),
            playlists_said(conn, &profile.id)?
        ));
    }
    Ok(said)
}

/// The refusal of names that are none of the space's playlists, with the ones
/// that are.
fn no_playlists(conn: &Connection, profile_id: &str, names: &[String]) -> Result<Error> {
    Ok(Error::refused("mcp.playlistsUnknown")
        .param("names", names.join(", "))
        .param("known", playlists_said(conn, profile_id)?))
}

/// The playlists a release can be put in, as a call names them.
pub(super) fn playlists_said(conn: &Connection, profile_id: &str) -> Result<String> {
    let kept = crate::playlist::kept(conn, profile_id)?;
    Ok(if kept.is_empty() {
        "none".to_owned()
    } else {
        crate::playlist::said(&kept)
    })
}

/// The arguments of `propose_release` that say when it goes out.
const SLOT_ARGUMENTS: [&str; 3] = ["scheduled_at", "scheduled_time", "time_zone"];

/// When a release would go out, as a call says it over when it does (v0.250):
/// none when it says nothing of it, or just what is booked. A part left out
/// stays; null takes it off. The day of a release that is out is a fact, and
/// `record_release` is what sets that right.
fn slot_of(
    args: &Map<String, Value>,
    chosen: &release::Release,
    title: &str,
) -> Result<Option<proposal::ProposedSlot>> {
    let was = release::ReleaseSlot::of(chosen);
    let said = |key: &str, stands: &Option<String>| -> Result<Option<String>> {
        match args.get(key) {
            None => Ok(stands.clone()),
            Some(Value::Null) => Ok(None),
            Some(Value::String(text)) => {
                let text = text.trim();
                Ok((!text.is_empty()).then(|| text.to_owned()))
            }
            Some(_) => Err(Error::refused("mcp.badProperty")
                .param("key", key)
                .param("shape", "`\"...\"` | `null`")),
        }
    };
    let becomes = release::ReleaseSlot {
        day: said("scheduled_at", &was.day)?,
        time: said("scheduled_time", &was.time)?,
        zone: said("time_zone", &was.zone)?,
    };
    if becomes == was {
        return Ok(None);
    }
    if chosen.status == release::RELEASED {
        return Err(Error::refused("release.slotAfterOut").param("title", title));
    }
    becomes.check()?;
    Ok(Some(proposal::ProposedSlot { was, becomes }))
}
