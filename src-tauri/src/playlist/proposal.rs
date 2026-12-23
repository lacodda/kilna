//! Playlists proposed by an agent (v0.252, ADR 0147).
//!
//! `propose_playlists` brings a package: new playlists, changes of ones the
//! space has, and the releases to put in each, take out and stand by hand.
//! Ninety songs sorted over eight playlists are one card, read against the
//! space as it stands, and kept whole or in part - what is said of a playlist
//! (`playlist:N`), a release put in it (`add:N:M`) or taken out
//! (`remove:N:M`), the order by hand (`order:N`) - because one song in the
//! wrong place must not cost the others theirs.
//!
//! What is kept goes through the gestures of the playlists' own screen, so an
//! undo takes it back and the history says it. What already stands as said is
//! dropped on reading, and what names nothing the space has is left out and
//! said.

use std::collections::HashMap;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{NewPlaylist, Playlist, PlaylistItem, PlaylistKind, PlaylistOrder, PlaylistPatch};
use crate::actions;
use crate::error::{Error, Reason, Result};
use crate::words::folded;

/// A release a package names, with the words its card says it by.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct ProposedPlace {
    pub release_id: String,
    pub work_id: String,
    pub title: String,
    /// The day it went out, else the one it is booked for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub day: Option<String>,
}

impl From<&PlaylistItem> for ProposedPlace {
    fn from(item: &PlaylistItem) -> Self {
        Self {
            release_id: item.release_id.clone(),
            work_id: item.work_id.clone(),
            title: item.title.clone(),
            day: item.day.clone(),
        }
    }
}

/// One playlist as it is proposed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct ProposedPlaylist {
    /// The playlist it changes. Absent, a new one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub playlist_id: Option<String>,
    /// What the playlist is called now, or the name a new one gets.
    pub title: String,
    /// What is said of it that does not stand so already.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub becomes: Option<PlaylistPatch>,
    /// The same things as they stood when proposed; nothing for a new one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub was: Option<PlaylistPatch>,
    /// Releases to put in it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<ProposedPlace>>")]
    pub add: Vec<ProposedPlace>,
    /// Releases to take out of it. They stay releases.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<ProposedPlace>>")]
    pub remove: Vec<ProposedPlace>,
    /// The first of its releases, in the order they are to stand by hand;
    /// the rest follow as they stood.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<ProposedPlace>>")]
    pub by_hand: Vec<ProposedPlace>,
}

impl ProposedPlaylist {
    fn is_empty(&self) -> bool {
        self.becomes.is_none()
            && self.add.is_empty()
            && self.remove.is_empty()
            && self.by_hand.is_empty()
    }
}

/// What was proposed, and what of it was left out on reading.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ts_rs::TS)]
pub struct PlaylistsPackage {
    pub playlists: Vec<ProposedPlaylist>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dropped: Vec<Reason>,
}

/// One entry as an agent writes it. A key it does not have refuses the entry
/// with the ones it has: a `name` read past would leave a playlist unnamed.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Said {
    playlist: Option<String>,
    title: Option<String>,
    kind: Option<PlaylistKind>,
    #[serde(deserialize_with = "crate::reversal::nullable")]
    topic: Option<Option<String>>,
    #[serde(deserialize_with = "crate::reversal::nullable")]
    rule: Option<Option<String>>,
    #[serde(deserialize_with = "crate::reversal::nullable")]
    description: Option<Option<String>>,
    hashtags: Option<Vec<String>>,
    #[serde(deserialize_with = "crate::reversal::nullable")]
    season: Option<Option<super::Season>>,
    order: Option<PlaylistOrder>,
    #[serde(deserialize_with = "crate::reversal::nullable")]
    url: Option<Option<String>>,
    aside: Option<bool>,
    one_of_topic: Option<bool>,
    add: Option<Vec<String>>,
    remove: Option<Vec<String>>,
    by_hand: Option<Vec<String>>,
}

/// The keys an apply names the parts of the `index`-th playlist by.
pub fn words_item(index: usize) -> String {
    format!("playlist:{index}")
}
pub fn add_item(index: usize, at: usize) -> String {
    format!("add:{index}:{at}")
}
pub fn remove_item(index: usize, at: usize) -> String {
    format!("remove:{index}:{at}")
}
pub fn order_item(index: usize) -> String {
    format!("order:{index}")
}

fn taken(items: Option<&[String]>, item: &str) -> bool {
    items.is_none_or(|items| items.iter().any(|one| one == item))
}

/// The releases of a space a package can name.
struct Releases {
    items: Vec<PlaylistItem>,
    by_id: HashMap<String, usize>,
}

impl Releases {
    fn of(conn: &Connection, profile_id: &str) -> Result<Self> {
        let items = super::can_hold(conn, profile_id)?;
        // A publication goes out once (ADR 0051), so its work names it too.
        let by_id = items
            .iter()
            .enumerate()
            .flat_map(|(at, item)| [(item.release_id.clone(), at), (item.work_id.clone(), at)])
            .collect();
        Ok(Self { items, by_id })
    }

    /// The release a package names: by its id, its work's, or its work's
    /// title - as it stands, or but for case and punctuation.
    fn named(&self, conn: &Connection, named: &str) -> std::result::Result<&PlaylistItem, Reason> {
        let named = named.trim();
        if let Some(at) = self.by_id.get(named) {
            return Ok(&self.items[*at]);
        }
        let mut found: Vec<&PlaylistItem> = self
            .items
            .iter()
            .filter(|item| item.title == named)
            .collect();
        if found.is_empty() {
            let wanted = folded(named);
            found = self
                .items
                .iter()
                .filter(|item| !wanted.is_empty() && folded(&item.title) == wanted)
                .collect();
        }
        match found.as_slice() {
            [one] => Ok(one),
            [] => Err(match elsewhere(conn, named) {
                Some(title) => Reason::of("refusal.playlist.cannotStand").param("title", title),
                None => Reason::of("refusal.playlist.releaseUnknown").param("named", named),
            }),
            many => Err(Reason::of("refusal.mcp.ambiguousTitle")
                .param("count", many.len())
                .param("named", named)
                .param(
                    "ids",
                    many.iter()
                        .map(|item| item.work_id.as_str())
                        .collect::<Vec<_>>()
                        .join(", "),
                )),
        }
    }
}

/// The title of a work or a release that is there and goes out at no door a
/// playlist is filled from.
fn elsewhere(conn: &Connection, id: &str) -> Option<String> {
    conn.query_row(
        "SELECT w.title FROM work w
          WHERE w.id = ?1 OR w.id = (SELECT work_id FROM release WHERE id = ?1)",
        rusqlite::params![id],
        |row| row.get(0),
    )
    .ok()
}

/// Read a package from what an agent sent - `{"playlists": [...]}` or the
/// list itself - against the space as it stands.
pub fn read(conn: &Connection, profile_id: &str, value: &Value) -> Result<PlaylistsPackage> {
    let list = match value {
        Value::Array(list) => list,
        Value::Object(object) => match object.get("playlists") {
            Some(Value::Array(list)) => list,
            _ => return Err(Error::refused("playlist.noPlaylists")),
        },
        _ => return Err(Error::refused("playlist.noPlaylists")),
    };
    let mut reading = Reading {
        conn,
        profile_id,
        releases: Releases::of(conn, profile_id)?,
        known: super::list(conn, profile_id)?,
        package: PlaylistsPackage::default(),
    };
    for (index, raw) in list.iter().enumerate() {
        match serde_json::from_value::<Said>(raw.clone()) {
            Ok(said) => reading.take(index + 1, said)?,
            Err(why) => reading.drop(
                Reason::of("refusal.playlist.unread")
                    .param("index", index + 1)
                    .param("why", why.to_string()),
            ),
        }
    }
    reading.leave_the_others()?;
    Ok(reading.package)
}

/// A package as it is being read.
struct Reading<'a> {
    conn: &'a Connection,
    profile_id: &'a str,
    releases: Releases,
    known: Vec<Playlist>,
    package: PlaylistsPackage,
}

impl Reading<'_> {
    fn drop(&mut self, why: Reason) {
        self.package.dropped.push(why);
    }

    /// The playlist an entry is about: the one it names, or the one that goes
    /// by the name it gives. None is a new one.
    fn found(&self, index: usize, said: &Said) -> std::result::Result<Option<Playlist>, Reason> {
        let called = |named: &str| {
            let key = super::name_key(named);
            self.known
                .iter()
                .find(|one| one.id == named.trim() || super::name_key(&one.title) == key)
                .cloned()
        };
        match (said.playlist.as_deref(), said.title.as_deref()) {
            (Some(named), _) => match called(named) {
                Some(found) => Ok(Some(found)),
                None => Err(Reason::of("refusal.playlist.unknown")
                    .param("named", named)
                    .param("known", self.names())),
            },
            (_, Some(title)) if !title.trim().is_empty() => Ok(called(title)),
            _ => Err(Reason::of("refusal.playlist.proposalNeedsTitle").param("index", index)),
        }
    }

    fn names(&self) -> String {
        let kept: Vec<Playlist> = self.known.iter().filter(|p| !p.aside).cloned().collect();
        if kept.is_empty() {
            "-".to_owned()
        } else {
            super::said(&kept)
        }
    }

    /// A release put in one playlist of a topic it stands in one of leaves the
    /// other (v1.24): the card says so, rather than the playlist losing it
    /// unsaid.
    fn leave_the_others(&mut self) -> Result<()> {
        let mut leaves: Vec<(Playlist, ProposedPlace)> = Vec::new();
        for one in &self.package.playlists {
            if one.add.is_empty() {
                continue;
            }
            let stands = one
                .playlist_id
                .as_ref()
                .and_then(|id| self.known.iter().find(|known| &known.id == id).cloned())
                .unwrap_or_else(|| blank(self.profile_id));
            let mut next = super::edited(&stands, one.becomes.clone().unwrap_or_default())?;
            if let Some(topic) = &next.topic
                && super::is_one_of_topic(&self.known, topic) == Some(true)
            {
                next.one_of_topic = true;
            }
            for other in super::beside(&self.known, &next) {
                let held = super::order_of(self.conn, &other.id)?;
                leaves.extend(
                    one.add
                        .iter()
                        .filter(|place| held.contains(&place.release_id))
                        .map(|place| (other.clone(), place.clone())),
                );
            }
        }
        for (from, place) in leaves {
            let entry = self
                .package
                .playlists
                .iter_mut()
                .find(|one| one.playlist_id.as_ref() == Some(&from.id));
            match entry {
                Some(entry) => {
                    let said = entry.remove.iter().chain(&entry.add);
                    if !said
                        .into_iter()
                        .any(|one| one.release_id == place.release_id)
                    {
                        entry.remove.push(place);
                    }
                }
                None => self.package.playlists.push(ProposedPlaylist {
                    playlist_id: Some(from.id.clone()),
                    title: from.title.clone(),
                    remove: vec![place],
                    ..ProposedPlaylist::default()
                }),
            }
        }
        Ok(())
    }

    /// The releases a list names, each once, and the names of none said.
    fn places(&mut self, called: &str, named: Option<Vec<String>>) -> Vec<ProposedPlace> {
        let mut out: Vec<ProposedPlace> = Vec::new();
        for name in named.unwrap_or_default() {
            match self.releases.named(self.conn, &name) {
                Ok(item) if out.iter().any(|one| one.release_id == item.release_id) => {}
                Ok(item) => out.push(item.into()),
                Err(why) => {
                    let why = Reason::of("refusal.playlist.inPlaylist")
                        .param("title", called)
                        .param("reason", why);
                    self.drop(why);
                }
            }
        }
        out
    }

    fn take(&mut self, index: usize, mut said: Said) -> Result<()> {
        said.playlist = said.playlist.filter(|named| !named.trim().is_empty());
        let found = match self.found(index, &said) {
            Ok(found) => found,
            Err(why) => {
                self.drop(why);
                return Ok(());
            }
        };
        // Found by its title, the title is its name and not a new one: an
        // emoji left off it is no wish to take the emoji off.
        let title = said
            .title
            .filter(|_| found.is_none() || said.playlist.is_some());
        let patch = PlaylistPatch {
            title,
            kind: said.kind,
            topic: said.topic,
            rule: said.rule,
            description: said.description,
            hashtags: said.hashtags,
            season: said.season,
            ordering: said.order,
            url: said.url,
            aside: said.aside,
            one_of_topic: said.one_of_topic,
        };
        let stands = found.clone().unwrap_or_else(|| blank(self.profile_id));
        let next = super::edited(&stands, patch).and_then(|next| {
            if next.title != stands.title {
                super::refuse_twin(
                    self.conn,
                    self.profile_id,
                    &next.title,
                    found.as_ref().map(|one| one.id.as_str()),
                )?;
            }
            Ok(next)
        });
        let next = match next {
            Ok(next) => next,
            Err(why) => {
                let called = if stands.title.is_empty() {
                    index.to_string()
                } else {
                    stands.title
                };
                self.drop(
                    Reason::of("refusal.playlist.inPlaylist")
                        .param("title", called)
                        .param("reason", why.reason()),
                );
                return Ok(());
            }
        };
        let called = if found.is_some() {
            stands.title.clone()
        } else {
            next.title.clone()
        };

        let mut add = self.places(&called, said.add);
        let mut remove = self.places(&called, said.remove);
        let mut by_hand = self.places(&called, said.by_hand);
        let held = match &found {
            Some(found) => super::order_of(self.conn, &found.id)?,
            None => Vec::new(),
        };
        add.retain(|one| !held.contains(&one.release_id));
        remove.retain(|one| {
            held.contains(&one.release_id) && !add.iter().any(|a| a.release_id == one.release_id)
        });
        // Only what will be in it has a place in it.
        by_hand.retain(|one| {
            (held.contains(&one.release_id)
                && !remove.iter().any(|r| r.release_id == one.release_id))
                || add.iter().any(|a| a.release_id == one.release_id)
        });
        if add.is_empty()
            && let Some(found) = &found
            && found.ordering == PlaylistOrder::Hand
            && by_hand
                .iter()
                .map(|one| &one.release_id)
                .eq(held.iter().take(by_hand.len()))
        {
            by_hand.clear();
        }

        let (was, becomes) = differences(&stands, &next);
        let one = ProposedPlaylist {
            playlist_id: found.as_ref().map(|one| one.id.clone()),
            title: called.clone(),
            was: was.filter(|_| found.is_some()),
            becomes,
            add,
            remove,
            by_hand,
        };
        if one.is_empty() {
            self.drop(Reason::of("refusal.playlist.standsSo").param("title", called));
        } else {
            self.package.playlists.push(one);
        }
        Ok(())
    }
}

/// A playlist nothing has been said of yet.
fn blank(profile_id: &str) -> Playlist {
    Playlist {
        id: String::new(),
        profile_id: profile_id.to_owned(),
        title: String::new(),
        kind: PlaylistKind::default(),
        topic: None,
        rule: None,
        description: None,
        hashtags: Vec::new(),
        season: None,
        ordering: PlaylistOrder::default(),
        url: None,
        aside: false,
        one_of_topic: false,
        position: 0,
        created_at: String::new(),
        updated_at: String::new(),
    }
}

/// What differs between two standings of a playlist, said from each side;
/// nothing when they are one.
fn differences(was: &Playlist, next: &Playlist) -> (Option<PlaylistPatch>, Option<PlaylistPatch>) {
    let side = |of: &Playlist| {
        fn differ<T: PartialEq + Clone>(one: &T, a: &T, b: &T) -> Option<T> {
            (a != b).then(|| one.clone())
        }
        PlaylistPatch {
            title: differ(&of.title, &was.title, &next.title),
            kind: differ(&of.kind, &was.kind, &next.kind),
            topic: differ(&of.topic, &was.topic, &next.topic),
            rule: differ(&of.rule, &was.rule, &next.rule),
            description: differ(&of.description, &was.description, &next.description),
            hashtags: differ(&of.hashtags, &was.hashtags, &next.hashtags),
            season: differ(&of.season, &was.season, &next.season),
            ordering: differ(&of.ordering, &was.ordering, &next.ordering),
            url: differ(&of.url, &was.url, &next.url),
            aside: differ(&of.aside, &was.aside, &next.aside),
            one_of_topic: differ(&of.one_of_topic, &was.one_of_topic, &next.one_of_topic),
        }
    };
    let (before, after) = (side(was), side(next));
    if after == PlaylistPatch::default() {
        (None, None)
    } else {
        (Some(before), Some(after))
    }
}

/// What is wrong with keeping the items named, as the space stands now.
pub fn check(
    conn: &Connection,
    profile_id: &str,
    package: &PlaylistsPackage,
    items: Option<&[String]>,
) -> Result<Vec<Reason>> {
    let mut problems = Vec::new();
    let mut anything = false;
    for (index, one) in package.playlists.iter().enumerate() {
        let words = taken(items, &words_item(index));
        let places: Vec<&ProposedPlace> = chosen(&one.add, items, |at| add_item(index, at))
            .chain(chosen(&one.remove, items, |at| remove_item(index, at)))
            .collect();
        let order = !one.by_hand.is_empty() && taken(items, &order_item(index));
        if !(words && one.becomes.is_some()) && places.is_empty() && !order {
            continue;
        }
        anything = true;
        match &one.playlist_id {
            Some(id) => {
                let found = super::get(conn, id)?.filter(|found| found.profile_id == profile_id);
                if found.is_none() {
                    problems.push(
                        Reason::of("refusal.playlist.gone").param("title", one.title.clone()),
                    );
                    continue;
                }
            }
            // Made by hand since, or by another card: which of the two it is
            // to be is the person's to say.
            None => {
                if let Err(why) = super::refuse_twin(conn, profile_id, &one.title, None) {
                    problems.push(why.reason());
                }
            }
        }
        if words
            && let (Some(id), Some(title)) = (
                &one.playlist_id,
                one.becomes.as_ref().and_then(|said| said.title.as_ref()),
            )
            && let Err(why) = super::refuse_twin(conn, profile_id, title, Some(id))
        {
            problems.push(why.reason());
        }
        for place in places {
            if crate::release::get(conn, &place.release_id)?.is_none() {
                problems.push(
                    Reason::of("refusal.playlist.releaseGone").param("title", place.title.clone()),
                );
            }
        }
    }
    if !anything {
        problems.push(Reason::of("refusal.proposal.nothingTaken"));
    }
    Ok(problems)
}

/// The places of a list the person kept.
fn chosen<'a>(
    places: &'a [ProposedPlace],
    items: Option<&'a [String]>,
    item: impl Fn(usize) -> String + 'a,
) -> impl Iterator<Item = &'a ProposedPlace> {
    places
        .iter()
        .enumerate()
        .filter(move |(at, _)| taken(items, &item(*at)))
        .map(|(_, place)| place)
}

/// Keep the items named, or all of them, each by the playlists' own gestures:
/// the ids of the playlists written to. A new playlist is made when anything
/// of it is kept, since a release has to have something to stand in.
pub fn keep(
    conn: &Connection,
    package: PlaylistsPackage,
    items: Option<&[String]>,
) -> Result<Vec<String>> {
    let mut written = Vec::new();
    for (index, one) in package.playlists.into_iter().enumerate() {
        let words = taken(items, &words_item(index));
        let order = !one.by_hand.is_empty() && taken(items, &order_item(index));
        let add: Vec<&ProposedPlace> = chosen(&one.add, items, |at| add_item(index, at)).collect();
        let remove: Vec<&ProposedPlace> =
            chosen(&one.remove, items, |at| remove_item(index, at)).collect();
        let said = one.becomes.clone().filter(|_| words);
        if said.is_none() && add.is_empty() && remove.is_empty() && !order {
            continue;
        }
        let id = match one.playlist_id.clone() {
            Some(id) => {
                if let Some(patch) = said {
                    actions::playlist::update(conn, &id, patch)?;
                }
                id
            }
            None => {
                let said = said.unwrap_or_default();
                let new = NewPlaylist {
                    title: one.title.clone(),
                    kind: said.kind,
                    topic: said.topic.flatten(),
                    rule: said.rule.flatten(),
                    description: said.description.flatten(),
                    hashtags: said.hashtags,
                    season: said.season.flatten(),
                    ordering: said.ordering,
                    url: said.url.flatten(),
                    aside: said.aside,
                    one_of_topic: said.one_of_topic,
                };
                actions::playlist::create(conn, new)?.id
            }
        };
        for place in remove {
            if super::holds(conn, &id, &place.release_id)? {
                actions::playlist::remove(conn, &id, &place.release_id)?;
            }
        }
        for place in add {
            actions::playlist::add(conn, &id, &place.release_id)?;
        }
        if order {
            let first: Vec<String> = one
                .by_hand
                .iter()
                .map(|place| place.release_id.clone())
                .collect();
            actions::playlist::stand_by_hand(conn, &id, &first)?;
        }
        written.push(id);
    }
    Ok(written)
}

#[cfg(test)]
#[path = "proposal_tests.rs"]
mod tests;
