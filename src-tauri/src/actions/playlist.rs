//! Gestures on the playlists: one made, edited, put elsewhere in the order,
//! and the releases put in it, taken out and arranged (v0.251, ADR 0146).
//! Throwing a playlist away is the trash's gesture, like every deletion.

use rusqlite::Connection;
use serde_json::Value;

use super::{active_profile_id, count, gesture};
use crate::error::{Error, Result};
use crate::playlist::channel::{self, Reading, Settled, Space, Taken};
use crate::playlist::{self, NewPlaylist, Playlist, PlaylistOrder, PlaylistPatch};

/// Make a playlist, last in the order. One made under a topic goes by what the
/// topic's others say of it.
pub fn create(conn: &Connection, mut new: NewPlaylist) -> Result<Playlist> {
    let known = playlist::list(conn, &active_profile_id(conn)?)?;
    let of_topic = new
        .topic
        .as_deref()
        .and_then(|topic| playlist::is_one_of_topic(&known, topic));
    if new.one_of_topic.is_none() {
        new.one_of_topic = of_topic.filter(|one| *one);
    }
    match (new.one_of_topic, of_topic) {
        (Some(said), Some(stands)) if said != stands => {}
        _ => return make(conn, new),
    }
    // Said otherwise than the topic stands, it is said of all of it.
    crate::db::unit::named(conn, "playlist.create", |conn| {
        let made = make(conn, new)?;
        agree(conn, &made)?;
        Ok(made)
    })
}

fn make(conn: &Connection, new: NewPlaylist) -> Result<Playlist> {
    gesture(conn, "playlist.create", |act| {
        act.json("playlist", &new)?;
        let minted = act.mint();
        playlist::create_minted(act, act.profile_id(), new, minted)
    })
}

/// Edit a playlist. Put in order by hand from an order by day, it starts from
/// the order it was read in: the rows a person sees are the rows they go on
/// to move.
///
/// That a release stands in one of its topic is said of the topic: every
/// playlist of it is told, and one put under another topic goes by that one.
pub fn update(conn: &Connection, id: &str, mut patch: PlaylistPatch) -> Result<Playlist> {
    let before = playlist::require(conn, id)?;
    if patch.one_of_topic.is_none()
        && let Some(topic) = &patch.topic
        && topic != &before.topic
    {
        let known = playlist::list(conn, &before.profile_id)?;
        let stands = topic
            .as_deref()
            .and_then(|topic| playlist::is_one_of_topic(&known, topic))
            // A topic none has yet is this one, renamed.
            .unwrap_or(before.one_of_topic && topic.is_some());
        patch.one_of_topic = (stands != before.one_of_topic).then_some(stands);
    }
    if patch.one_of_topic.is_some() {
        return crate::db::unit::named(conn, "playlist.update", |conn| {
            let updated = write(conn, id, patch)?;
            agree(conn, &updated)?;
            Ok(updated)
        });
    }
    write(conn, id, patch)
}

/// Have every playlist of a topic say what `playlist` says of it.
fn agree(conn: &Connection, playlist: &Playlist) -> Result<()> {
    for one in playlist::list(conn, &playlist.profile_id)? {
        if playlist.topic.is_some()
            && one.topic == playlist.topic
            && one.one_of_topic != playlist.one_of_topic
        {
            let patch = PlaylistPatch {
                one_of_topic: Some(playlist.one_of_topic),
                ..PlaylistPatch::default()
            };
            edit(conn, &one.id, patch)?;
        }
    }
    Ok(())
}

fn write(conn: &Connection, id: &str, patch: PlaylistPatch) -> Result<Playlist> {
    let before = playlist::require(conn, id)?;
    let to_hand =
        patch.ordering == Some(PlaylistOrder::Hand) && before.ordering != PlaylistOrder::Hand;
    if !to_hand {
        return edit(conn, id, patch);
    }
    crate::db::unit::named(conn, "playlist.update", |conn| {
        arrange(conn, id, &playlist::order_of(conn, id)?)?;
        edit(conn, id, patch)
    })
}

fn edit(conn: &Connection, id: &str, patch: PlaylistPatch) -> Result<Playlist> {
    gesture(conn, "playlist.update", |act| {
        let before = playlist::require(act, id)?;
        act.param("id", id);
        act.param("title", before.title.clone());
        act.json("patch", &patch)?;
        act.before(Some(&before), &patch)?;
        act.stamped();
        let updated = playlist::update_at(act, id, patch, act.at())?;
        if updated == before {
            act.unchanged();
        }
        Ok(updated)
    })
}

/// Put a playlist at `index` in the order. Where it already stands, nothing.
pub fn move_to(conn: &Connection, id: &str, index: usize) -> Result<()> {
    gesture(conn, "playlist.move", |act| {
        let from = playlist::index_of(act, id)?;
        if from == index {
            act.unchanged();
            return Ok(());
        }
        act.param("id", id);
        act.param("title", playlist::require(act, id)?.title);
        act.param("index", count(index));
        act.param("from", count(from));
        act.stamped();
        playlist::move_to_at(act, id, index, act.at())
    })
}

/// Put a release in a playlist. Already there, it changes nothing and records
/// nothing. Where a release stands in one playlist of a topic, it leaves the
/// one it stood in: that is what choosing another means (v1.24).
pub fn add(conn: &Connection, playlist_id: &str, release_id: &str) -> Result<()> {
    let playlist = playlist::require(conn, playlist_id)?;
    let mut leaves = Vec::new();
    if playlist.one_of_topic && !playlist::holds(conn, playlist_id, release_id)? {
        let known = playlist::kept(conn, &playlist.profile_id)?;
        for one in playlist::beside(&known, &playlist) {
            if playlist::holds(conn, &one.id, release_id)? {
                leaves.push(one.id.clone());
            }
        }
    }
    if leaves.is_empty() {
        return put(conn, playlist_id, release_id);
    }
    crate::db::unit::named(conn, "placeRelease", |conn| {
        crate::db::unit::describe(conn, "title", title_of(conn, release_id));
        for id in &leaves {
            remove(conn, id, release_id)?;
        }
        put(conn, playlist_id, release_id)
    })
}

fn put(conn: &Connection, playlist_id: &str, release_id: &str) -> Result<()> {
    gesture(conn, "playlist.add", |act| {
        if playlist::holds(act, playlist_id, release_id)? {
            act.unchanged();
            return Ok(());
        }
        act.param("playlistId", playlist_id);
        act.param("releaseId", release_id);
        act.param("playlist", playlist::require(act, playlist_id)?.title);
        act.param("title", title_of(act, release_id));
        let minted = act.mint();
        playlist::add_minted(act, playlist_id, release_id, None, minted)
    })
}

/// Take a release out of a playlist. The row goes outright: it is a fact
/// about two things. What it held goes into the log, so an undo puts back the
/// same row in the same place.
pub fn remove(conn: &Connection, playlist_id: &str, release_id: &str) -> Result<()> {
    gesture(conn, "playlist.remove", |act| {
        let Some((id, position, created_at)) = playlist::row_of(act, playlist_id, release_id)?
        else {
            return Err(Error::not_found(
                "playlist_item",
                format!("{playlist_id}/{release_id}"),
            ));
        };
        act.param("playlistId", playlist_id);
        act.param("releaseId", release_id);
        act.param("playlist", playlist::require(act, playlist_id)?.title);
        act.param("title", title_of(act, release_id));
        act.param("id", id);
        act.param("position", position);
        act.param("createdAt", created_at);
        playlist::remove(act, playlist_id, release_id)
    })
}

/// Put several releases in a playlist as one gesture: how many were not in
/// it already.
pub fn add_many(conn: &Connection, playlist_id: &str, release_ids: &[String]) -> Result<usize> {
    crate::db::unit::named(conn, "fillPlaylist", |conn| {
        crate::db::unit::describe(
            conn,
            "playlist",
            playlist::require(conn, playlist_id)?.title,
        );
        let mut put = 0;
        for release_id in release_ids {
            put += usize::from(!playlist::holds(conn, playlist_id, release_id)?);
            add(conn, playlist_id, release_id)?;
        }
        Ok(put)
    })
}

/// Take several releases out of a playlist as one gesture (v0.252): how many
/// were in it. One that is not there is passed over.
pub fn remove_many(conn: &Connection, playlist_id: &str, release_ids: &[String]) -> Result<usize> {
    crate::db::unit::named(conn, "thinPlaylist", |conn| {
        crate::db::unit::describe(
            conn,
            "playlist",
            playlist::require(conn, playlist_id)?.title,
        );
        let mut taken = 0;
        for release_id in release_ids {
            if playlist::holds(conn, playlist_id, release_id)? {
                remove(conn, playlist_id, release_id)?;
                taken += 1;
            }
        }
        Ok(taken)
    })
}

/// Put a release at `index` of a playlist put in order by hand. One ordered
/// by day says the place itself, and is not argued with.
pub fn move_item(
    conn: &Connection,
    playlist_id: &str,
    release_id: &str,
    index: usize,
) -> Result<()> {
    gesture(conn, "playlist.moveItem", |act| {
        let found = playlist::require(act, playlist_id)?;
        if found.ordering != PlaylistOrder::Hand {
            return Err(Error::refused("playlist.orderedByDay").param("title", found.title));
        }
        let from = playlist::by_hand(act, playlist_id)?
            .iter()
            .position(|id| id == release_id)
            .ok_or_else(|| {
                Error::not_found("playlist_item", format!("{playlist_id}/{release_id}"))
            })?;
        if from == index {
            act.unchanged();
            return Ok(());
        }
        act.param("playlistId", playlist_id);
        act.param("releaseId", release_id);
        act.param("playlist", found.title);
        act.param("title", title_of(act, release_id));
        act.param("index", count(index));
        act.param("from", count(from));
        playlist::move_item(act, playlist_id, release_id, index)
    })
}

/// Put a playlist in order by hand, `first` before the rest of it, which
/// follows as it is read now (v0.252).
pub fn stand_by_hand(conn: &Connection, id: &str, first: &[String]) -> Result<()> {
    crate::db::unit::named(conn, "playlist.update", |conn| {
        let stands = playlist::order_of(conn, id)?;
        let order: Vec<String> = first
            .iter()
            .filter(|one| stands.contains(one))
            .chain(stands.iter().filter(|one| !first.contains(one)))
            .cloned()
            .collect();
        arrange(conn, id, &order)?;
        let hand = PlaylistPatch {
            ordering: Some(PlaylistOrder::Hand),
            ..PlaylistPatch::default()
        };
        edit(conn, id, hand).map(|_| ())
    })
}

/// Write the whole order by hand. The order it stood in is in the log, so an
/// undo writes that one back.
fn arrange(conn: &Connection, id: &str, order: &[String]) -> Result<()> {
    gesture(conn, "playlist.arrange", |act| {
        let before = playlist::by_hand(act, id)?;
        if before == order {
            act.unchanged();
            return Ok(());
        }
        act.param("playlistId", id);
        act.param("playlist", playlist::require(act, id)?.title);
        act.json("order", &order)?;
        act.json("before", &before)?;
        playlist::arrange(act, id, order)
    })
}

/// Make a release stand in exactly the playlists `said` names, among those
/// still kept: the ones it names are added, the ones it leaves out are taken
/// from. What is in a playlist set aside stays there - that is history, and a
/// line written now says nothing of it. The names of no playlist come back.
///
/// This is how a release's field of playlists is written (ADR 0146), whoever
/// writes it: a proposal kept, a package applied, a file brought in.
pub fn place(conn: &Connection, release_id: &str, said: &Value) -> Result<Vec<String>> {
    let profile_id: String = conn.query_row(
        "SELECT w.profile_id FROM release r JOIN work w ON w.id = r.work_id WHERE r.id = ?1",
        rusqlite::params![release_id],
        |row| row.get(0),
    )?;
    let known = playlist::kept(conn, &profile_id)?;
    let (mut named, unknown) = playlist::read(&known, said);
    // Named beside another of a topic a release stands in one of, the one it
    // was not in yet is the choice.
    for new in named.clone() {
        if !playlist::holds(conn, &new.id, release_id)? {
            let gone: Vec<String> = playlist::beside(&known, &new)
                .map(|one| one.id.clone())
                .collect();
            named.retain(|one| !gone.contains(&one.id));
        }
    }
    crate::db::unit::named(conn, "placeRelease", |conn| {
        crate::db::unit::describe(conn, "title", title_of(conn, release_id));
        for one in &known {
            let wanted = named.iter().any(|playlist| playlist.id == one.id);
            match (wanted, playlist::holds(conn, &one.id, release_id)?) {
                (true, false) => add(conn, &one.id, release_id)?,
                (false, true) => remove(conn, &one.id, release_id)?,
                _ => {}
            }
        }
        Ok(())
    })?;
    Ok(unknown)
}

/// Write the channel's side of the playlists `asked` names here (v0.253, ADR
/// 0148): the words, the releases and the order that were ticked, all of it
/// one gesture. The playlists written, by id; one the channel has not is
/// passed over.
pub fn take(
    conn: &Connection,
    space: &Space,
    reading: &Reading,
    asked: &[Settled],
) -> Result<Vec<String>> {
    let taken: Vec<Taken> = asked
        .iter()
        .filter_map(|one| channel::taken(space, reading, one))
        .collect();
    crate::db::unit::named(conn, "takeChannelPlaylists", |conn| {
        taken.into_iter().map(|one| take_one(conn, one)).collect()
    })
}

fn take_one(conn: &Connection, taken: Taken) -> Result<String> {
    let id = match taken.playlist_id {
        None => {
            let (title, description, hashtags) = taken.words.unwrap_or_default();
            let new = NewPlaylist {
                title,
                description,
                hashtags: Some(hashtags),
                url: Some(taken.url),
                ..NewPlaylist::default()
            };
            create(conn, new)?.id
        }
        Some(id) => {
            if let Some((title, description, hashtags)) = taken.words {
                let patch = PlaylistPatch {
                    title: Some(title),
                    description: Some(description),
                    hashtags: Some(hashtags),
                    ..PlaylistPatch::default()
                };
                update(conn, &id, patch)?;
            }
            id
        }
    };
    for release_id in &taken.add {
        add(conn, &id, release_id)?;
    }
    for release_id in &taken.remove {
        remove(conn, &id, release_id)?;
    }
    if let Some(order) = taken.order {
        stand_as(conn, &id, &order)?;
    }
    Ok(id)
}

/// Put a playlist in the order `there`. An order that is by day already -
/// the oldest first, or the newest - is said as that, so the next release
/// finds its place by itself; any other is by hand.
fn stand_as(conn: &Connection, id: &str, there: &[String]) -> Result<()> {
    let now = playlist::require(conn, id)?.ordering;
    for ordering in [now, PlaylistOrder::Oldest, PlaylistOrder::Newest] {
        let mut stands = playlist::order_in(conn, id, ordering)?;
        stands.retain(|one| there.contains(one));
        if stands != there {
            continue;
        }
        if ordering != now {
            let patch = PlaylistPatch {
                ordering: Some(ordering),
                ..PlaylistPatch::default()
            };
            update(conn, id, patch)?;
        }
        return Ok(());
    }
    let stands = playlist::order_of(conn, id)?;
    stand_by_hand(conn, id, &channel::by_hand_as(there, &stands))
}

/// Keep the page each playlist has on the channel, in place of none or of one
/// gone from there (v0.253): how many were kept. A playlist gone while the plugin ran, or a
/// page that is no link, is passed over - it is found again at the next
/// reading, and nothing else the plugin said is lost for it.
pub fn keep_pages(conn: &Connection, pages: &[(String, String)]) -> Result<usize> {
    let mut told = Vec::new();
    for (id, url) in pages {
        let stands = playlist::get(conn, id)?.is_some_and(|one| one.url.as_ref() != Some(url));
        if stands && crate::profile::config::is_web_link(url) {
            told.push((id, url));
        }
    }
    crate::db::unit::named(conn, "keepPlaylistPages", |conn| {
        for (id, url) in &told {
            let patch = PlaylistPatch {
                url: Some(Some((*url).clone())),
                ..PlaylistPatch::default()
            };
            update(conn, id, patch)?;
        }
        Ok(told.len())
    })
}

/// The work a release is of, by its title, for the sentence in the history.
fn title_of(conn: &Connection, release_id: &str) -> String {
    conn.query_row(
        "SELECT w.title FROM release r JOIN work w ON w.id = r.work_id WHERE r.id = ?1",
        rusqlite::params![release_id],
        |row| row.get(0),
    )
    .unwrap_or_default()
}
