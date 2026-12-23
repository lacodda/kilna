//! The channel's playlists as they stood when they were last read there
//! (v0.253, ADR 0148), and where they differ from the space's own.
//!
//! What was read is a record of the platform, kept whole under the plugin it
//! came through and replaced by the next reading: nobody edits it and no undo
//! touches it, as with the record of a cloud. The differences are worked out
//! from it each time, so an edit made here shows at once as something the
//! channel has not got.
//!
//! Neither side is right by itself. The person says which, a playlist at a
//! time or all of them, and which of the differences: [`desired`] is how the
//! channel is to stand, for the plugin to bring it there, and
//! [`crate::actions::playlist::take`] writes the channel's side here.

use std::collections::{BTreeMap, HashMap, HashSet};

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use super::{Playlist, PlaylistItem, PlaylistView, name_key, tagged, words};
use crate::error::Result;
use crate::plugin::publish::{ChannelItem, ChannelPlaylist};
use crate::release::Closed;

/// What a plugin read of the playlists of its platform.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    /// The plugin it was read through, by its file.
    pub plugin: String,
    pub read_at: String,
    /// As the platform lists them.
    pub playlists: Vec<ChannelPlaylist>,
    /// What each change costs there - `make`, `change`, `add`, `remove`,
    /// `move` - in the unit the plugin counts its allowance in.
    pub prices: BTreeMap<String, f64>,
}

/// The last reading through every plugin that made one.
pub fn readings(conn: &Connection, profile_id: &str) -> Result<Vec<Reading>> {
    let mut statement = conn.prepare(
        "SELECT plugin, read_at, playlists, prices FROM channel_playlists
          WHERE profile_id = ?1 ORDER BY plugin",
    )?;
    let rows = statement
        .query_map(params![profile_id], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })?
        .collect::<rusqlite::Result<Vec<(String, String, String, String)>>>()?;
    rows.into_iter()
        .map(|(plugin, read_at, playlists, prices)| {
            Ok(Reading {
                plugin,
                read_at,
                playlists: serde_json::from_str(&playlists)?,
                prices: serde_json::from_str(&prices)?,
            })
        })
        .collect()
}

/// The last reading through `plugin`.
pub fn reading(conn: &Connection, profile_id: &str, plugin: &str) -> Result<Option<Reading>> {
    Ok(readings(conn, profile_id)?
        .into_iter()
        .find(|one| one.plugin == plugin))
}

/// Keep a reading in place of the one before it.
pub fn keep_reading(conn: &Connection, profile_id: &str, reading: &Reading) -> Result<()> {
    conn.execute(
        "INSERT INTO channel_playlists (profile_id, plugin, read_at, playlists, prices)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT (profile_id, plugin) DO UPDATE SET
           read_at = excluded.read_at, playlists = excluded.playlists, prices = excluded.prices",
        params![
            profile_id,
            reading.plugin,
            reading.read_at,
            serde_json::to_string(&reading.playlists)?,
            serde_json::to_string(&reading.prices)?,
        ],
    )?;
    Ok(())
}

/// Write over the last reading what a plugin said of some playlists since:
/// the ones it brought up to date, the ones a release was put in. A playlist
/// said without what is in it keeps what was read, with `came` put where the
/// plugin was told to put it. Nothing for a channel never read.
pub fn learn(
    conn: &Connection,
    profile_id: &str,
    plugin: &str,
    said: &[ChannelPlaylist],
    came: Option<(&ChannelItem, &HashSet<String>)>,
) -> Result<()> {
    let Some(mut reading) = reading(conn, profile_id, plugin)? else {
        return Ok(());
    };
    for one in said {
        let mut next = one.clone();
        let place = reading.playlists.iter().position(|old| old.id == one.id);
        // Not looked for again by a change of the playlist: as it was read.
        if next.featured.is_none() {
            next.featured = place.and_then(|at| reading.playlists[at].featured);
        }
        if next.items.is_none() {
            let mut items = place
                .and_then(|at| reading.playlists[at].items.clone())
                .unwrap_or_default();
            if let Some((item, first)) = came
                && !items.iter().any(|old| old.url == item.url)
            {
                let at_its_top = one.playlist.as_ref().is_some_and(|id| first.contains(id));
                items.insert(if at_its_top { 0 } else { items.len() }, item.clone());
            }
            next.items = Some(items);
        }
        match place {
            Some(at) => reading.playlists[at] = next,
            None => reading.playlists.push(next),
        }
    }
    keep_reading(conn, profile_id, &reading)
}

/// The text a playlist stands under on the platform: its description, and its
/// hashtags on a line of their own after it.
pub fn text_of(playlist: &Playlist) -> String {
    let tags = playlist
        .hashtags
        .iter()
        .map(|tag| format!("#{tag}"))
        .collect::<Vec<_>>()
        .join(" ");
    [playlist.description.clone().unwrap_or_default(), tags]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// A text from the platform, taken apart: the lines of hashtags alone at its
/// end are the playlist's hashtags.
pub fn read_text(text: &str) -> (Option<String>, Vec<String>) {
    let text = text.replace("\r\n", "\n");
    let mut lines: Vec<&str> = text.lines().collect();
    let mut tags: Vec<String> = Vec::new();
    while let Some(last) = lines.last() {
        let said: Vec<&str> = last.split_whitespace().collect();
        if !said
            .iter()
            .all(|word| word.len() > 1 && word.starts_with('#'))
        {
            break;
        }
        tags.splice(0..0, said.iter().map(|word| (*word).to_owned()));
        lines.pop();
    }
    (words(Some(lines.join("\n"))), tagged(tags))
}

/// A text as two are told apart by: a platform folds blank lines and the
/// spaces at the ends of the others.
fn plain(text: &str) -> Vec<String> {
    text.lines()
        .map(|line| line.trim_end().to_owned())
        .filter(|line| !line.is_empty())
        .collect()
}

/// A playlist's page on the platform.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct ChannelPage {
    /// The platform's own id of it.
    pub id: String,
    pub url: String,
    pub title: String,
    /// Closed to everyone, or open by its link alone: not a thing kilna
    /// changes, but worth knowing of one that should be found.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub closed: Option<Closed>,
}

/// The words of a playlist that are said otherwise on the platform.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct WordsApart {
    pub title_here: String,
    pub title_there: String,
    /// The text under it, hashtags and all.
    pub text_here: String,
    pub text_there: String,
}

/// One playlist that is not the same here and there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct PlaylistApart {
    /// kilna's; none for one only the channel has.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub playlist_id: Option<String>,
    /// What it is called: here, or there when it is only there.
    pub title: String,
    /// The channel's; none for one only kilna has.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub page: Option<ChannelPage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub words: Option<WordsApart>,
    /// Releases that are in it here and not there.
    pub here: Vec<PlaylistItem>,
    /// Releases that are in it there and not here.
    pub there: Vec<PlaylistItem>,
    /// How many would have to be moved for the two to stand in one order.
    pub moves: usize,
    /// Videos in it there that are no release of the space. They are left as
    /// they stand, whichever side is taken.
    pub unknown: usize,
    /// Releases in it here that are not on the channel yet: each goes in as
    /// it is uploaded.
    pub waiting: usize,
}

impl PlaylistApart {
    fn differs(&self) -> bool {
        self.playlist_id.is_none()
            || self.page.is_none()
            || self.words.is_some()
            || !self.here.is_empty()
            || !self.there.is_empty()
            || self.moves > 0
    }
}

/// Where the space's playlists and the channel's differ, as of the last
/// reading.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct ChannelApart {
    /// The plugin the channel was read through, by its file.
    pub plugin: String,
    pub read_at: String,
    /// How many are the same on both sides.
    pub same: usize,
    /// The ones that are not: kilna's in their order, then the ones only the
    /// channel has.
    pub apart: Vec<PlaylistApart>,
    /// What each change costs there.
    pub prices: BTreeMap<String, f64>,
}

/// The space as a channel is held against it.
pub struct Space {
    pub views: Vec<PlaylistView>,
    /// Every release that can stand in a playlist, by id.
    pub releases: HashMap<String, PlaylistItem>,
    /// The releases that are on the channel, by their links.
    pub linked: HashSet<String>,
}

impl Space {
    /// The space against the channel `plugin` puts its releases out on.
    pub fn read(conn: &Connection, profile_id: &str, plugin: &str) -> Result<Self> {
        Self::with(conn, profile_id, linked(conn, profile_id, plugin)?)
    }

    fn with(conn: &Connection, profile_id: &str, linked: HashSet<String>) -> Result<Self> {
        Ok(Self {
            views: super::views(conn, profile_id)?,
            releases: super::can_hold(conn, profile_id)?
                .into_iter()
                .map(|item| (item.release_id.clone(), item))
                .collect(),
            linked,
        })
    }

    /// Whether a release could be put in a playlist there: it is on the
    /// channel, and somebody can open it.
    fn can_go(&self, item: &PlaylistItem) -> bool {
        self.linked.contains(&item.release_id)
            && !item
                .availability
                .as_ref()
                .is_some_and(|one| one.state != Closed::Unlisted)
    }
}

/// The releases of a space with a link, at a door `plugin` puts out: the ones
/// that are videos of its channel - out, or booked there to go out.
fn linked(conn: &Connection, profile_id: &str, plugin: &str) -> Result<HashSet<String>> {
    let config = crate::profile::config_for(conn, profile_id)?;
    let mut statement = conn.prepare(
        "SELECT r.id, w.kind, r.kind FROM release r JOIN work w ON w.id = r.work_id
          WHERE w.profile_id = ?1 AND trim(coalesce(r.url, '')) <> ''",
    )?;
    let out = statement
        .query_map(params![profile_id], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })?
        .collect::<rusqlite::Result<Vec<(String, String, String)>>>()?;
    Ok(out
        .into_iter()
        .filter(|(_, work_kind, door)| {
            let doors = &config.vocabulary(work_kind).release_kinds;
            doors
                .iter()
                .any(|one| one.key == *door && one.publisher.as_deref() == Some(plugin))
        })
        .map(|(id, _, _)| id)
        .collect())
}

/// One way a playlist of kilna's and one of the channel's are the same.
type Same = dyn Fn(&Playlist, &ChannelPlaylist) -> bool;

/// Which of the channel's playlists each of kilna's is, by the place of the
/// channel's: the one the plugin told by its page, the one whose page kilna
/// keeps, the one of its name.
pub fn pairs(views: &[PlaylistView], seen: &[ChannelPlaylist]) -> HashMap<String, usize> {
    let mut paired: HashMap<String, usize> = HashMap::new();
    let mut taken: HashSet<usize> = HashSet::new();
    let ways: [&Same; 3] = [
        &|here, there| there.playlist.as_deref() == Some(here.id.as_str()),
        &|here, there| here.url.as_deref() == Some(there.url.as_str()),
        &|here, there| name_key(&here.title) == name_key(&there.title),
    ];
    for same in ways {
        for view in views {
            if paired.contains_key(&view.playlist.id) {
                continue;
            }
            let found = seen
                .iter()
                .enumerate()
                .find(|(at, there)| !taken.contains(at) && same(&view.playlist, there));
            if let Some((at, _)) = found {
                paired.insert(view.playlist.id.clone(), at);
                taken.insert(at);
            }
        }
    }
    paired
}

/// Whether each playlist stands on its channel's front page, as it was last
/// read there (v1.24): by its id, and only the ones a plugin looked for.
pub fn featured(
    conn: &Connection,
    profile_id: &str,
    views: &[PlaylistView],
) -> Result<HashMap<String, bool>> {
    let mut out: HashMap<String, bool> = HashMap::new();
    for reading in readings(conn, profile_id)? {
        for (id, at) in pairs(views, &reading.playlists) {
            if let Some(there) = reading.playlists[at].featured {
                // On the page of one of two channels is on a page.
                *out.entry(id).or_default() |= there;
            }
        }
    }
    Ok(out)
}

/// The releases of the space in a playlist of the channel, in its order, each
/// once.
pub fn releases_in<'a>(space: &Space, there: &'a ChannelPlaylist) -> Vec<&'a str> {
    let mut met = HashSet::new();
    there
        .items
        .iter()
        .flatten()
        .filter_map(|item| item.release.as_deref())
        .filter(|id| space.releases.contains_key(*id) && met.insert(*id))
        .collect()
}

/// Where the space's playlists and each channel's read so far differ: one
/// answer per plugin that read its channel.
pub fn apart(conn: &Connection, profile_id: &str) -> Result<Vec<ChannelApart>> {
    readings(conn, profile_id)?
        .into_iter()
        .map(|reading| {
            let space = Space::read(conn, profile_id, &reading.plugin)?;
            Ok(compare(&space, &reading))
        })
        .collect()
}

/// Where a reading and the space differ.
pub fn compare(space: &Space, reading: &Reading) -> ChannelApart {
    let paired = pairs(&space.views, &reading.playlists);
    let mut apart = Vec::new();
    let mut same = 0;
    for view in space.views.iter().filter(|view| !view.playlist.aside) {
        let there = paired
            .get(&view.playlist.id)
            .map(|at| &reading.playlists[*at]);
        let one = held_against(space, view, there);
        if one.differs() {
            apart.push(one);
        } else {
            same += 1;
        }
    }
    let known: HashSet<usize> = paired.into_values().collect();
    for (at, there) in reading.playlists.iter().enumerate() {
        if known.contains(&at) {
            continue;
        }
        let inside = releases_in(space, there);
        apart.push(PlaylistApart {
            playlist_id: None,
            title: there.title.clone(),
            page: Some(page_of(there)),
            words: None,
            here: Vec::new(),
            there: inside
                .iter()
                .map(|id| space.releases[*id].clone())
                .collect(),
            moves: 0,
            unknown: strangers(space, there),
            waiting: 0,
        });
    }
    ChannelApart {
        plugin: reading.plugin.clone(),
        read_at: reading.read_at.clone(),
        same,
        apart,
        prices: reading.prices.clone(),
    }
}

fn page_of(there: &ChannelPlaylist) -> ChannelPage {
    ChannelPage {
        id: there.id.clone(),
        url: there.url.clone(),
        title: there.title.clone(),
        closed: Closed::read(&there.state).flatten(),
    }
}

/// How many videos of a playlist there are no release of the space.
fn strangers(space: &Space, there: &ChannelPlaylist) -> usize {
    let items = there.items.iter().flatten();
    items
        .filter(|item| {
            !item
                .release
                .as_ref()
                .is_some_and(|id| space.releases.contains_key(id))
        })
        .count()
}

/// One playlist of kilna's against the channel's, when the channel has it.
fn held_against(
    space: &Space,
    view: &PlaylistView,
    there: Option<&ChannelPlaylist>,
) -> PlaylistApart {
    let playlist = &view.playlist;
    let inside = there.map(|one| releases_in(space, one)).unwrap_or_default();
    let held: HashSet<&str> = inside.iter().copied().collect();
    let mine: HashSet<&str> = view
        .items
        .iter()
        .map(|item| item.release_id.as_str())
        .collect();
    let waiting = view
        .items
        .iter()
        .filter(|item| !space.linked.contains(&item.release_id))
        .filter(|item| !held.contains(item.release_id.as_str()))
        .count();
    PlaylistApart {
        playlist_id: Some(playlist.id.clone()),
        title: playlist.title.clone(),
        page: there.map(page_of),
        words: there.and_then(|one| words_apart(playlist, one)),
        here: view
            .items
            .iter()
            .filter(|item| !held.contains(item.release_id.as_str()) && space.can_go(item))
            .cloned()
            .collect(),
        there: inside
            .iter()
            .filter(|id| !mine.contains(*id))
            .map(|id| space.releases[*id].clone())
            .collect(),
        moves: moves(view, &inside),
        unknown: there.map_or(0, |one| strangers(space, one)),
        waiting,
    }
}

fn words_apart(playlist: &Playlist, there: &ChannelPlaylist) -> Option<WordsApart> {
    let text = text_of(playlist);
    let one_title = playlist.title.trim() == there.title.trim();
    if one_title && plain(&text) == plain(&there.description) {
        return None;
    }
    Some(WordsApart {
        title_here: playlist.title.clone(),
        title_there: there.title.clone(),
        text_here: text,
        text_there: there.description.clone(),
    })
}

/// How many of the releases both sides hold stand out of the order they have
/// here: the fewest that would have to be moved.
fn moves(view: &PlaylistView, inside: &[&str]) -> usize {
    let places: HashMap<&str, usize> = view
        .items
        .iter()
        .enumerate()
        .map(|(at, item)| (item.release_id.as_str(), at))
        .collect();
    let both: Vec<usize> = inside
        .iter()
        .filter_map(|id| places.get(id).copied())
        .collect();
    // The longest run that already rises, by the last of the best run of
    // each length.
    let mut tails: Vec<usize> = Vec::new();
    for place in &both {
        let at = tails.partition_point(|tail| tail < place);
        if at == tails.len() {
            tails.push(*place);
        } else {
            tails[at] = *place;
        }
    }
    both.len() - tails.len()
}

/// Which differences of a playlist a person settles, and which playlist:
/// kilna's, or the channel's for one only it has.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, ts_rs::TS)]
#[serde(default)]
#[ts(rename = "PlaylistSettled")]
pub struct Settled {
    #[ts(optional)]
    pub playlist_id: Option<String>,
    /// The channel's id of it.
    #[ts(optional)]
    pub page: Option<String>,
    pub words: bool,
    /// The releases that are here and not there.
    pub here: bool,
    /// The releases that are there and not here.
    pub there: bool,
    pub order: bool,
}

/// How one playlist is to stand on the platform, for the plugin to bring it
/// there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(rename = "PlaylistDesired")]
pub struct Desired {
    pub playlist: String,
    pub title: String,
    /// Its page; none makes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub url: Option<String>,
    /// The text under it; none leaves its words as they are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub description: Option<String>,
    /// The releases it is to hold, in their order; none leaves them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub items: Option<Vec<String>>,
    pub order: bool,
}

/// How the channel's playlist is to stand once the differences `asked` names
/// are settled kilna's way. None for a playlist kilna has not.
pub fn desired(space: &Space, reading: &Reading, asked: &Settled) -> Option<Desired> {
    let view = space
        .views
        .iter()
        .find(|view| Some(&view.playlist.id) == asked.playlist_id.as_ref())?;
    let there = pairs(&space.views, &reading.playlists)
        .get(&view.playlist.id)
        .map(|at| &reading.playlists[*at]);
    let playlist = &view.playlist;
    let mut wanted = Desired {
        playlist: playlist.id.clone(),
        title: playlist.title.clone(),
        url: there.map(|one| one.url.clone()),
        description: None,
        items: None,
        order: asked.order,
    };
    if asked.words || there.is_none() {
        wanted.description = Some(text_of(playlist));
    } else if let Some(there) = there {
        wanted.title.clone_from(&there.title);
    }
    if !(asked.here || asked.there || asked.order) && there.is_some() {
        return Some(wanted);
    }
    let inside = there.map(|one| releases_in(space, one)).unwrap_or_default();
    let items: Vec<String> = view
        .items
        .iter()
        .filter(|item| {
            inside.contains(&item.release_id.as_str())
                || ((asked.here || there.is_none()) && space.can_go(item))
        })
        .map(|item| item.release_id.clone())
        .collect();
    wanted.items = Some(if asked.there {
        items
    } else {
        woven(items, inside.iter().copied())
    });
    Some(wanted)
}

/// How the playlists `wanted` changes stood in `reading`, each as it is to
/// stand to be put back (v1.9.2): only what the change touches, so what was
/// done there meanwhile to the rest stays. One the channel had not is not
/// among them - kilna deletes nothing there.
pub fn stood(space: &Space, reading: &Reading, wanted: &[Desired]) -> Vec<Desired> {
    wanted
        .iter()
        .filter_map(|one| {
            let there = reading
                .playlists
                .iter()
                .find(|there| Some(&there.url) == one.url.as_ref())?;
            Some(Desired {
                playlist: one.playlist.clone(),
                title: there.title.clone(),
                url: one.url.clone(),
                description: one.description.as_ref().map(|_| there.description.clone()),
                items: one.items.as_ref().map(|_| {
                    releases_in(space, there)
                        .into_iter()
                        .map(str::to_owned)
                        .collect()
                }),
                order: one.order,
            })
        })
        .collect()
}

/// `first` in its order, with what only `also` holds set in, each after the
/// one it follows there.
fn woven<'a>(mut first: Vec<String>, also: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut before: Option<&str> = None;
    for id in also {
        if !first.iter().any(|one| one == id) {
            let at = before
                .and_then(|before| first.iter().position(|one| one == before))
                .map_or(0, |at| at + 1);
            first.insert(at, id.to_owned());
        }
        before = Some(id);
    }
    first
}

/// What the channel's side of a playlist writes here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Taken {
    /// kilna's playlist; none makes one.
    pub playlist_id: Option<String>,
    pub url: String,
    /// Its name, its description and its hashtags, when they are taken.
    pub words: Option<(String, Option<String>, Vec<String>)>,
    pub add: Vec<String>,
    pub remove: Vec<String>,
    /// The releases in the channel's order, when the order is taken.
    pub order: Option<Vec<String>>,
}

/// What settling the differences `asked` names the channel's way writes here.
/// None for a playlist the channel has not: there is nothing of it to take.
pub fn taken(space: &Space, reading: &Reading, asked: &Settled) -> Option<Taken> {
    let paired = pairs(&space.views, &reading.playlists);
    let view = space
        .views
        .iter()
        .find(|view| Some(&view.playlist.id) == asked.playlist_id.as_ref());
    let there = match view {
        Some(view) => &reading.playlists[*paired.get(&view.playlist.id)?],
        None => reading
            .playlists
            .iter()
            .find(|one| Some(&one.id) == asked.page.as_ref())?,
    };
    let says = || {
        let (description, hashtags) = read_text(&there.description);
        (there.title.clone(), description, hashtags)
    };
    let inside: Vec<String> = releases_in(space, there)
        .into_iter()
        .map(str::to_owned)
        .collect();
    let Some(view) = view else {
        return Some(Taken {
            playlist_id: None,
            url: there.url.clone(),
            words: Some(says()),
            add: inside.clone(),
            remove: Vec::new(),
            order: Some(inside),
        });
    };
    let apart = held_against(space, view, Some(there));
    let ids = |items: &[PlaylistItem], ticked: bool| -> Vec<String> {
        let items = items.iter().filter(|_| ticked);
        items.map(|item| item.release_id.clone()).collect()
    };
    Some(Taken {
        playlist_id: Some(view.playlist.id.clone()),
        url: there.url.clone(),
        words: (asked.words && apart.words.is_some()).then(says),
        add: ids(&apart.there, asked.there),
        remove: ids(&apart.here, asked.here),
        order: asked.order.then_some(inside),
    })
}

/// The order by hand of a playlist that stands here as `stands` and is to
/// stand as `there`: what the channel has not yet keeps its place by the one
/// it follows here.
pub fn by_hand_as(there: &[String], stands: &[String]) -> Vec<String> {
    woven(there.to_vec(), stands.iter().map(String::as_str))
}

/// The page each of kilna's playlists has on the channel, where it keeps
/// none, or keeps one the channel no longer has: a playlist deleted there and
/// made again, by a person or by the plugin, is the same playlist at a new
/// address. A page the channel still has is never replaced.
pub fn pages(space: &Space, reading: &Reading) -> Vec<(String, String)> {
    let paired = pairs(&space.views, &reading.playlists);
    let standing = |url: &str| reading.playlists.iter().any(|there| there.url == url);
    space
        .views
        .iter()
        .filter(|view| {
            view.playlist
                .url
                .as_deref()
                .is_none_or(|url| !standing(url))
        })
        .filter_map(|view| {
            let at = paired.get(&view.playlist.id)?;
            Some((view.playlist.id.clone(), reading.playlists[*at].url.clone()))
        })
        .collect()
}

#[cfg(test)]
#[path = "channel_tests.rs"]
mod tests;
