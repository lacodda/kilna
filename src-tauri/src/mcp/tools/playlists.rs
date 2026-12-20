//! The playlists of the space: read, sorted into and changed by proposal
//! (v0.252, ADR 0147).

use serde_json::{Map, Value, json};

use crate::assistant::apply;
use crate::assistant::proposal::Proposal;
use crate::error::{Error, Reason, Result};
use crate::mcp::call::{Call, Page, arg, compact, lean};
use crate::mcp::deliver::deliver;
use crate::playlist::channel::{self, ChannelApart, PlaylistApart};
use crate::playlist::{self, PlaylistItem, PlaylistView, proposal};
use crate::release::Closed;
use crate::speech::Speech;

/// `playlists`: every playlist the space keeps with how much is in it, one
/// whole with its releases in order, the releases none by subject holds, or
/// where they differ from the channel's.
pub(super) fn playlists(call: &Call) -> Result<String> {
    let Call {
        conn,
        profile,
        args,
        ..
    } = *call;
    let flag = |key: &str| args.get(key).and_then(Value::as_bool) == Some(true);

    if let Some(named) = arg(args, "playlist") {
        let Some(found) = playlist::find(conn, &profile.id, named)? else {
            return Err(Error::refused("mcp.playlistsUnknown")
                .param("names", named)
                .param("known", super::calendar::playlists_said(conn, &profile.id)?));
        };
        let view = playlist::views(conn, &profile.id)?
            .into_iter()
            .find(|one| one.playlist.id == found.id)
            .ok_or_else(|| Error::not_found("playlist", &found.id))?;
        let mut out = Page::of(args, 200).cut("releases", places(&view.items));
        out.insert("playlist".into(), told(&view));
        return compact(&out);
    }

    let unsorted = playlist::unsorted(conn, &profile.id)?;
    if flag("unsorted") {
        return compact(&Page::of(args, 200).cut("releases", places(&unsorted)));
    }

    if flag("channel") {
        let apart = channel::apart(conn, &profile.id)?;
        if apart.is_empty() {
            return Err(Error::refused("playlist.channelNotRead"));
        }
        let said: Vec<Value> = apart.iter().map(against).collect();
        return compact(&json!({ "channels": said }));
    }

    let all = playlist::views(conn, &profile.id)?;
    let aside = all.iter().filter(|one| one.playlist.aside).count();
    let shown: Vec<Value> = all
        .iter()
        .filter(|one| one.playlist.aside == flag("aside"))
        .map(told)
        .collect();
    let mut out = Page::of(args, 200).cut("playlists", shown);
    out.insert("set_aside".into(), json!(aside));
    out.insert("unsorted".into(), json!(unsorted.len()));
    compact(&out)
}

/// Where the space's playlists and a channel's differ (v0.253, ADR 0148).
fn against(channel: &ChannelApart) -> Value {
    let differ: Vec<Value> = channel.apart.iter().map(apart).collect();
    json!({
        "plugin": channel.plugin,
        "read_at": channel.read_at,
        "same": channel.same,
        "differ": differ,
    })
}

fn apart(one: &PlaylistApart) -> Value {
    let only = match (&one.playlist_id, &one.page) {
        (None, _) => Some("channel"),
        (_, None) => Some("kilna"),
        _ => None,
    };
    let names = |items: &[PlaylistItem]| -> Vec<String> {
        items.iter().map(|item| item.title.clone()).collect()
    };
    let count = |n: usize| Some(n).filter(|n| *n > 0);
    lean(json!({
        "playlist": one.playlist_id,
        "title": one.title,
        "url": one.page.as_ref().map(|page| &page.url),
        "only_in": only,
        "words": one.words,
        "only_here": names(&one.here),
        "only_there": names(&one.there),
        "out_of_order": count(one.moves),
        "unknown_there": count(one.unknown),
        "not_out_yet": count(one.waiting),
    }))
}

/// A playlist as an agent reads it: what it says of itself, and how much is
/// in it - with how much of that no viewer can open, which is what a playlist
/// grown thin looks like from inside.
fn told(view: &PlaylistView) -> Value {
    let one = &view.playlist;
    let closed = view.items.iter().filter(|item| shut(item)).count();
    let mut told = json!({
        "id": one.id,
        "title": one.title,
        "kind": one.kind,
        "topic": one.topic,
        "rule": one.rule,
        "description": one.description,
        "hashtags": one.hashtags,
        "season": one.season,
        "order": one.ordering,
        "url": one.url,
    });
    told = lean(told);
    told["releases"] = json!(view.items.len());
    if closed > 0 {
        told["closed"] = json!(closed);
    }
    if one.aside {
        told["aside"] = json!(true);
    }
    told
}

/// Whether nobody but its owner can watch a release any more. One left to
/// those who have the link is watched from a playlist like any other.
fn shut(item: &PlaylistItem) -> bool {
    item.availability
        .as_ref()
        .is_some_and(|known| known.state != Closed::Unlisted)
}

fn places(items: &[PlaylistItem]) -> Vec<Value> {
    items
        .iter()
        .map(|item| {
            lean(json!({
                "release": item.release_id,
                "work": item.work_id,
                "title": item.title,
                "kind": item.work_kind,
                "door": item.door,
                "status": item.status,
                "day": item.day,
                "availability": item.availability,
            }))
        })
        .collect()
}

/// `propose_playlists`: new playlists, changes of the ones there are, and the
/// releases that go in each and out of it - one card.
pub(super) fn propose_playlists(call: &Call) -> Result<String> {
    let Call {
        conn,
        session,
        profile,
        args,
        ..
    } = *call;
    let raw = args
        .get("playlists")
        .ok_or_else(|| Error::refused("mcp.missingArg").param("key", "playlists"))?;
    let package = proposal::read(conn, &profile.id, raw)?;
    if package.playlists.is_empty() {
        return Err(nothing_of(&package.dropped));
    }
    let body = apply::render_playlists(&package, Speech::ENGLISH);
    let count = |of: fn(&proposal::ProposedPlaylist) -> usize| -> usize {
        package.playlists.iter().map(of).sum()
    };
    let new = count(|one| usize::from(one.playlist_id.is_none()));
    let mut answer = Map::new();
    answer.insert("proposed".into(), json!(package.playlists.len()));
    answer.insert("new".into(), json!(new));
    answer.insert("put_in".into(), json!(count(|one| one.add.len())));
    answer.insert("taken_out".into(), json!(count(|one| one.remove.len())));
    if !package.dropped.is_empty() {
        let left_out: Vec<String> = package.dropped.iter().map(Reason::english).collect();
        answer.insert("left_out".into(), json!(left_out));
    }
    deliver(
        conn,
        &profile.id,
        session,
        None,
        Proposal::Playlists { package },
        &body,
        arg(args, "note"),
    )?;
    answer.insert(
        "waits".into(),
        json!(
            "in the chat named after you: the person keeps it whole, playlist by playlist or release by release"
        ),
    );
    compact(&answer)
}

/// Why a package came to nothing: everything in it stands so already, or what
/// is wrong with each part.
fn nothing_of(dropped: &[Reason]) -> Error {
    let stands = |reason: &Reason| reason.key == "refusal.playlist.standsSo";
    if !dropped.is_empty() && dropped.iter().all(stands) {
        let titles: Vec<&str> = dropped
            .iter()
            .filter_map(|reason| reason.params.get("title").and_then(Value::as_str))
            .collect();
        return Error::refused("mcp.nothingToChange").param("title", titles.join(", "));
    }
    let problems: Vec<Value> = dropped.iter().cloned().map(Value::from).collect();
    Error::refused("mcp.playlistsNothing").param("problems", problems)
}
