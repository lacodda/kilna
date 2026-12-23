//! The playlists of the space: what a channel gathers its releases into
//! (v0.251, ADR 0146).
//!
//! A playlist is a row - a name, what goes in it, the text it stands under on
//! the platform - and a release in one is a row of the pair, with its place.
//! A release's field of playlists ([`ReleaseFieldType::Playlists`]) is not
//! text of the release: it reads these rows and writes them, so a name is
//! spelt in one place and what stands in a playlist can be read and put in
//! order.
//!
//! The order a playlist is read in is its own choice ([`PlaylistOrder`]): by
//! the day each release goes out, or by hand. The places by hand are kept
//! whichever is chosen.
//!
//! What an agent proposes of them is read and kept in [`proposal`].
//!
//! [`ReleaseFieldType::Playlists`]: crate::profile::config::ReleaseFieldType

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{Error, Result};
use crate::minted::Minted;
use crate::profile::config::ReleaseField;
use crate::release::{Availability, RELEASED};

pub mod channel;
pub mod checks;
pub mod proposal;

/// What a playlist is for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
pub enum PlaylistKind {
    /// Gathers by a subject, a mood, a sound.
    #[default]
    Theme,
    /// Gathers for a part of the year, and is brought forward in it.
    Season,
    /// Holds all that goes out, in order.
    Everything,
    /// The few a newcomer is sent to first.
    Start,
}

impl PlaylistKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Theme => "theme",
            Self::Season => "season",
            Self::Everything => "everything",
            Self::Start => "start",
        }
    }

    fn parse(raw: &str) -> Result<Self> {
        match raw {
            "theme" => Ok(Self::Theme),
            "season" => Ok(Self::Season),
            "everything" => Ok(Self::Everything),
            "start" => Ok(Self::Start),
            other => Err(Error::Internal(format!("unknown playlist kind `{other}`"))),
        }
    }
}

/// The order a playlist is read in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
pub enum PlaylistOrder {
    /// By the day each goes out, the first one first.
    #[default]
    Oldest,
    /// By the day each goes out, the latest first.
    Newest,
    /// As the owner put them.
    Hand,
}

impl PlaylistOrder {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Oldest => "oldest",
            Self::Newest => "newest",
            Self::Hand => "hand",
        }
    }

    fn parse(raw: &str) -> Result<Self> {
        match raw {
            "oldest" => Ok(Self::Oldest),
            "newest" => Ok(Self::Newest),
            "hand" => Ok(Self::Hand),
            other => Err(Error::Internal(format!("unknown playlist order `{other}`"))),
        }
    }
}

/// The part of the year a seasonal playlist is brought forward in, `MM-DD` to
/// `MM-DD`, both days in it. An end before its start goes over the new year.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(rename = "PlaylistSeason")]
pub struct Season {
    pub from: String,
    pub to: String,
}

impl Season {
    /// Both ends are days a year has: the 29th of February is one, in the
    /// year it comes.
    fn is_sound(&self) -> bool {
        [&self.from, &self.to]
            .into_iter()
            .all(|day| day.len() == 5 && crate::time::is_date(&format!("2024-{day}")))
    }
}

/// A playlist of the space.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct Playlist {
    pub id: String,
    pub profile_id: String,
    /// What it is called, as the platform shows it.
    pub title: String,
    pub kind: PlaylistKind,
    /// The owner's own grouping of the playlists, free text.
    pub topic: Option<String>,
    /// What goes in it: for the owner and the assistant, never sent out.
    pub rule: Option<String>,
    /// The text it stands under on the platform.
    pub description: Option<String>,
    /// Without their `#`.
    pub hashtags: Vec<String>,
    pub season: Option<Season>,
    pub ordering: PlaylistOrder,
    /// Its page on the platform.
    pub url: Option<String>,
    /// No longer kept: what is in it stays said, and it is offered for
    /// nothing new.
    pub aside: bool,
    /// Where it stands among the playlists, from 0.
    /// A release stands in one playlist of its topic and no more (v1.24): the
    /// same on every playlist of the topic.
    pub one_of_topic: bool,
    pub position: i64,
    pub created_at: String,
    pub updated_at: String,
}

impl Playlist {
    /// The playlist in one line, for a text that is to choose among them: its
    /// name, what it is for and what goes in it.
    pub fn line(&self) -> String {
        let mut about: Vec<String> = self.topic.iter().cloned().collect();
        match (self.kind, &self.season) {
            (PlaylistKind::Theme, None) => {}
            (PlaylistKind::Everything, _) => about.push("holds every release".into()),
            (PlaylistKind::Start, _) => about.push("where a newcomer starts".into()),
            (_, Some(Season { from, to })) => about.push(format!("seasonal, {from} to {to}")),
            (PlaylistKind::Season, None) => about.push("seasonal".into()),
        }
        let mut line = self.title.clone();
        if !about.is_empty() {
            line.push_str(&format!(" ({})", about.join("; ")));
        }
        if let Some(rule) = &self.rule {
            line.push_str(&format!(
                " - {}",
                rule.split_whitespace().collect::<Vec<_>>().join(" ")
            ));
        }
        line
    }
}

/// A playlist about to be made. Only the name is needed.
#[derive(Debug, Clone, Default, Serialize, Deserialize, ts_rs::TS)]
#[serde(default)]
pub struct NewPlaylist {
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub kind: Option<PlaylistKind>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub topic: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub rule: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub hashtags: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub season: Option<Season>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub ordering: Option<PlaylistOrder>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub aside: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub one_of_topic: Option<bool>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct PlaylistPatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<PlaylistKind>,
    #[serde(
        default,
        deserialize_with = "crate::reversal::nullable",
        skip_serializing_if = "Option::is_none"
    )]
    pub topic: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "crate::reversal::nullable",
        skip_serializing_if = "Option::is_none"
    )]
    pub rule: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "crate::reversal::nullable",
        skip_serializing_if = "Option::is_none"
    )]
    pub description: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hashtags: Option<Vec<String>>,
    #[serde(
        default,
        deserialize_with = "crate::reversal::nullable",
        skip_serializing_if = "Option::is_none"
    )]
    pub season: Option<Option<Season>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ordering: Option<PlaylistOrder>,
    #[serde(
        default,
        deserialize_with = "crate::reversal::nullable",
        skip_serializing_if = "Option::is_none"
    )]
    pub url: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aside: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub one_of_topic: Option<bool>,
}

/// A release in a playlist, or one that could be put in it, as a list of
/// them shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct PlaylistItem {
    pub release_id: String,
    pub work_id: String,
    /// The work's own title: what kilna calls it everywhere.
    pub title: String,
    pub work_kind: String,
    /// The door it goes out at.
    pub door: String,
    pub status: String,
    /// The day it went out, else the one it is booked for.
    pub day: Option<String>,
    /// Who can still see it, when not everyone can.
    pub availability: Option<Availability>,
}

impl PlaylistItem {
    /// The columns of a release and its work a row of a list is read from, in
    /// the order [`Self::read`] takes them.
    const COLUMNS: &'static str = "r.id, w.id, w.title, w.kind, r.kind, r.status, \
         substr(coalesce(r.released_at, r.scheduled_at), 1, 10), r.availability";

    fn read(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        let availability: Option<String> = row.get(7)?;
        Ok(Self {
            release_id: row.get(0)?,
            work_id: row.get(1)?,
            title: row.get(2)?,
            work_kind: row.get(3)?,
            door: row.get(4)?,
            status: row.get(5)?,
            day: row.get(6)?,
            availability: availability
                .map(|raw| serde_json::from_str(&raw))
                .transpose()
                .map_err(|e| {
                    rusqlite::Error::FromSqlConversionFailure(
                        7,
                        rusqlite::types::Type::Text,
                        Box::new(e),
                    )
                })?,
        })
    }
}

/// A playlist with what is in it, in the order it is read in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct PlaylistView {
    #[serde(flatten)]
    pub playlist: Playlist,
    pub items: Vec<PlaylistItem>,
}

const SELECT: &str = "SELECT id, profile_id, title, kind, topic, rule, description, hashtags, \
     season, ordering, url, aside, position, created_at, updated_at, one_of_topic FROM playlist";

/// A row before its words are read: the closure `query_map` takes can only
/// fail with the database's own errors.
struct Stored {
    playlist: Playlist,
    kind: String,
    hashtags: String,
    season: Option<String>,
    ordering: String,
}

impl Stored {
    fn read(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            kind: row.get(3)?,
            hashtags: row.get(7)?,
            season: row.get(8)?,
            ordering: row.get(9)?,
            playlist: Playlist {
                id: row.get(0)?,
                profile_id: row.get(1)?,
                title: row.get(2)?,
                kind: PlaylistKind::Theme,
                topic: row.get(4)?,
                rule: row.get(5)?,
                description: row.get(6)?,
                hashtags: Vec::new(),
                season: None,
                ordering: PlaylistOrder::Oldest,
                url: row.get(10)?,
                aside: row.get(11)?,
                position: row.get(12)?,
                created_at: row.get(13)?,
                updated_at: row.get(14)?,
                one_of_topic: row.get(15)?,
            },
        })
    }

    fn said(self) -> Result<Playlist> {
        Ok(Playlist {
            kind: PlaylistKind::parse(&self.kind)?,
            hashtags: serde_json::from_str(&self.hashtags)?,
            season: self
                .season
                .as_deref()
                .map(serde_json::from_str)
                .transpose()?,
            ordering: PlaylistOrder::parse(&self.ordering)?,
            ..self.playlist
        })
    }
}

/// A playlist's name as a viewer reads it: signs and emoji dropped, the case
/// folded, `&` and `and` one word. A plan writes "Deep Work" where the
/// channel shows "🖤 Deep Work", and they are one playlist.
pub fn name_key(name: &str) -> String {
    let kept: String = name
        .chars()
        .filter(|ch| ch.is_alphanumeric() || matches!(ch, ' ' | '&' | '-' | '/'))
        .collect();
    let key: String = kept
        .to_lowercase()
        .replace('&', " and ")
        .replace(['-', '/'], " ")
        .split_whitespace()
        .collect();
    if key.is_empty() {
        // A name of signs alone is known by its signs.
        return name.split_whitespace().collect();
    }
    key
}

fn titled(title: &str) -> Result<String> {
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    if title.is_empty() {
        return Err(Error::refused("playlist.needsTitle"));
    }
    Ok(title)
}

/// A text that says something, trimmed; blank is none.
fn words(text: Option<String>) -> Option<String> {
    text.map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty())
}

fn linked(url: Option<String>) -> Result<Option<String>> {
    let url = words(url);
    if let Some(url) = &url
        && !crate::profile::config::is_web_link(url)
    {
        return Err(Error::refused("playlist.badLink").param("value", url.as_str()));
    }
    Ok(url)
}

fn seasoned(season: Option<Season>) -> Result<Option<Season>> {
    if let Some(season) = &season
        && !season.is_sound()
    {
        return Err(Error::refused("playlist.badSeason")
            .param("from", season.from.as_str())
            .param("to", season.to.as_str()));
    }
    Ok(season)
}

/// Hashtags as they are kept: one word each, without its `#`, each once.
fn tagged(tags: Vec<String>) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    for tag in tags {
        for one in tag.split(|ch: char| ch.is_whitespace() || ch == ',' || ch == '#') {
            let twice = kept
                .iter()
                .any(|seen| seen.to_lowercase() == one.to_lowercase());
            if !one.is_empty() && !twice {
                kept.push(one.to_owned());
            }
        }
    }
    kept
}

/// Refuse a name another playlist of the space already goes by.
fn refuse_twin(
    conn: &Connection,
    profile_id: &str,
    title: &str,
    except: Option<&str>,
) -> Result<()> {
    let key = name_key(title);
    match list(conn, profile_id)?
        .into_iter()
        .find(|one| Some(one.id.as_str()) != except && name_key(&one.title) == key)
    {
        Some(twin) => Err(Error::refused("playlist.exists").param("title", twin.title)),
        None => Ok(()),
    }
}

/// Make a playlist, last in the order, with the id and moment already decided
/// (ADR 0014).
pub fn create_minted(
    conn: &Connection,
    profile_id: &str,
    new: NewPlaylist,
    minted: Minted,
) -> Result<Playlist> {
    let title = titled(&new.title)?;
    refuse_twin(conn, profile_id, &title, None)?;
    let url = linked(new.url)?;
    let season = seasoned(new.season)?;
    let topic = words(new.topic);
    let one_of_topic = topic.is_some() && new.one_of_topic.unwrap_or_default();
    conn.execute(
        "INSERT INTO playlist (id, profile_id, title, kind, topic, rule, description, hashtags,
                               season, ordering, url, aside, position, created_at, updated_at,
                               one_of_topic)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12,
                 (SELECT coalesce(max(position) + 1, 0) FROM playlist WHERE profile_id = ?2),
                 ?13, ?13, ?14)",
        params![
            minted.id(),
            profile_id,
            title,
            new.kind.unwrap_or_default().as_str(),
            topic,
            words(new.rule),
            words(new.description),
            serde_json::to_string(&tagged(new.hashtags.unwrap_or_default()))?,
            season.as_ref().map(serde_json::to_string).transpose()?,
            new.ordering.unwrap_or_default().as_str(),
            url,
            new.aside.unwrap_or_default(),
            minted.at(),
            one_of_topic
        ],
    )?;
    require(conn, minted.id())
}

pub fn get(conn: &Connection, id: &str) -> Result<Option<Playlist>> {
    conn.query_row(
        &format!("{SELECT} WHERE id = ?1"),
        params![id],
        Stored::read,
    )
    .optional()?
    .map(Stored::said)
    .transpose()
}

pub fn require(conn: &Connection, id: &str) -> Result<Playlist> {
    get(conn, id)?.ok_or_else(|| Error::not_found("playlist", id))
}

/// Every playlist of a space, in the owner's order, the ones set aside last.
pub fn list(conn: &Connection, profile_id: &str) -> Result<Vec<Playlist>> {
    let mut statement = conn.prepare(&format!(
        "{SELECT} WHERE profile_id = ?1 ORDER BY aside, position, created_at, rowid"
    ))?;
    let rows = statement
        .query_map(params![profile_id], Stored::read)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.into_iter().map(Stored::said).collect()
}

/// The playlists a release can be put in: the ones still kept.
pub fn kept(conn: &Connection, profile_id: &str) -> Result<Vec<Playlist>> {
    let mut all = list(conn, profile_id)?;
    all.retain(|one| !one.aside);
    Ok(all)
}

/// The playlist of a space a person or an agent names: by its id, or by its
/// name as a viewer reads it ([`name_key`]).
pub fn find(conn: &Connection, profile_id: &str, named: &str) -> Result<Option<Playlist>> {
    let key = name_key(named);
    Ok(list(conn, profile_id)?
        .into_iter()
        .find(|one| one.id == named.trim() || name_key(&one.title) == key))
}

/// A release where it stands in one playlist.
struct Placed {
    playlist_id: String,
    item: PlaylistItem,
    position: i64,
    time: Option<String>,
    created_at: String,
}

/// What is in the playlists `condition` picks, each playlist's together and
/// in its own order. `condition` is the code's own, never input.
fn placed(conn: &Connection, condition: &str, id: &str) -> Result<Vec<Placed>> {
    let mut statement = conn.prepare(&format!(
        "SELECT {columns}, i.playlist_id, i.position, r.scheduled_time, i.created_at, p.ordering
           FROM playlist_item i
           JOIN playlist p ON p.id = i.playlist_id
           JOIN release r ON r.id = i.release_id
           JOIN work w ON w.id = r.work_id
          WHERE {condition}
          ORDER BY i.playlist_id, i.position, i.created_at, i.rowid",
        columns = PlaylistItem::COLUMNS,
    ))?;
    let rows = statement
        .query_map(params![id], |row| {
            let placed = Placed {
                item: PlaylistItem::read(row)?,
                playlist_id: row.get(8)?,
                position: row.get(9)?,
                time: row.get(10)?,
                created_at: row.get(11)?,
            };
            let ordering: String = row.get(12)?;
            Ok((placed, ordering))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut out = Vec::with_capacity(rows.len());
    for (one, ordering) in rows {
        out.push((one, PlaylistOrder::parse(&ordering)?));
    }
    // Stable, so what the key says nothing about - two of one day and hour,
    // two with no day - stays as it was put there.
    out.sort_by(|(a, order), (b, _)| {
        a.playlist_id
            .cmp(&b.playlist_id)
            .then_with(|| in_order(*order, a, b))
    });
    Ok(out.into_iter().map(|(one, _)| one).collect())
}

/// How two releases of one playlist stand in its order. One with no day yet
/// comes after every one that has it, whichever way the days run: it is not
/// the first of anything.
fn in_order(order: PlaylistOrder, a: &Placed, b: &Placed) -> std::cmp::Ordering {
    let moment = |one: &Placed| (one.item.day.clone(), one.time.clone());
    let dated = a.item.day.is_none().cmp(&b.item.day.is_none());
    match order {
        PlaylistOrder::Hand => a
            .position
            .cmp(&b.position)
            .then_with(|| a.created_at.cmp(&b.created_at)),
        PlaylistOrder::Oldest => dated.then_with(|| moment(a).cmp(&moment(b))),
        PlaylistOrder::Newest => dated.then_with(|| moment(b).cmp(&moment(a))),
    }
}

/// Every playlist of a space with what is in it: the screen of playlists and
/// the choice on a release's card, in one answer.
pub fn views(conn: &Connection, profile_id: &str) -> Result<Vec<PlaylistView>> {
    let mut held: HashMap<String, Vec<PlaylistItem>> = HashMap::new();
    for one in placed(conn, "i.profile_id = ?1", profile_id)? {
        held.entry(one.playlist_id).or_default().push(one.item);
    }
    Ok(list(conn, profile_id)?
        .into_iter()
        .map(|playlist| PlaylistView {
            items: held.remove(&playlist.id).unwrap_or_default(),
            playlist,
        })
        .collect())
}

/// The releases of a space that can stand in a playlist - the ones that go
/// out at a door with a field of them - the latest first, and the ones with
/// no day after them.
pub fn can_hold(conn: &Connection, profile_id: &str) -> Result<Vec<PlaylistItem>> {
    let config = crate::profile::config_for(conn, profile_id)?;
    let mut statement = conn.prepare(&format!(
        "SELECT {columns}, coalesce(r.released_at, r.scheduled_at) AS moment
           FROM release r JOIN work w ON w.id = r.work_id
          WHERE w.profile_id = ?1
          ORDER BY moment IS NULL, moment DESC, r.created_at DESC, r.rowid DESC",
        columns = PlaylistItem::COLUMNS,
    ))?;
    let mut items = statement
        .query_map(params![profile_id], PlaylistItem::read)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    items.retain(|item| {
        config
            .vocabulary(&item.work_kind)
            .release_kinds
            .iter()
            .any(|door| door.key == item.door && door.fields.iter().any(ReleaseField::is_playlists))
    });
    Ok(items)
}

/// The releases no playlist by subject holds (v0.252), the latest first: the
/// ones out and open to everyone, and the ones with a day to go out on. The
/// playlists of everything, of where to start and of a season gather by
/// something else, and being in one of those is not being sorted.
///
/// Where a release stands in one playlist of a topic (v1.24), one in none of
/// that topic's, or in two, is left to sort as well, and the topic is said.
///
/// Nothing in a space with no playlist by subject: there is nowhere to sort
/// into. An excerpt - a short - is none of them, since no playlist is where
/// it is watched from.
pub fn unsorted(conn: &Connection, profile_id: &str) -> Result<Vec<UnsortedRelease>> {
    let by_subject: Vec<Playlist> = kept(conn, profile_id)?
        .into_iter()
        .filter(|one| one.kind == PlaylistKind::Theme)
        .collect();
    if by_subject.is_empty() {
        return Ok(Vec::new());
    }
    let mut statement = conn.prepare(
        "SELECT i.release_id, i.playlist_id FROM playlist_item i
           JOIN playlist p ON p.id = i.playlist_id
          WHERE p.profile_id = ?1 AND NOT p.aside AND p.kind = ?2",
    )?;
    let mut stands: HashMap<String, HashSet<String>> = HashMap::new();
    for row in statement.query_map(params![profile_id, PlaylistKind::Theme.as_str()], |row| {
        Ok((row.get(0)?, row.get(1)?))
    })? {
        let (release_id, playlist_id): (String, String) = row?;
        stands.entry(release_id).or_default().insert(playlist_id);
    }
    // The topics a release stands in one of, in the playlists' order, with
    // the playlists of each.
    let mut topics: Vec<(&str, Vec<&str>)> = Vec::new();
    for one in by_subject.iter().filter(|one| one.one_of_topic) {
        let Some(topic) = one.topic.as_deref() else {
            continue;
        };
        match topics.iter_mut().find(|(known, _)| *known == topic) {
            Some((_, playlists)) => playlists.push(&one.id),
            None => topics.push((topic, vec![&one.id])),
        }
    }
    let config = crate::profile::config_for(conn, profile_id)?;
    let mut items = can_hold(conn, profile_id)?;
    items.retain(|item| {
        item.availability.is_none()
            && (item.status == RELEASED || item.day.is_some())
            && !config.vocabulary(&item.work_kind).excerpt
    });
    let nowhere = HashSet::new();
    Ok(items
        .into_iter()
        .filter_map(|item| {
            let held = stands.get(&item.release_id).unwrap_or(&nowhere);
            let of = |wanted: fn(usize) -> bool| -> Vec<String> {
                topics
                    .iter()
                    .filter(|(_, playlists)| {
                        wanted(playlists.iter().filter(|id| held.contains(**id)).count())
                    })
                    .map(|(topic, _)| (*topic).to_owned())
                    .collect()
            };
            let (missing, twice) = (of(|count| count == 0), of(|count| count > 1));
            (held.is_empty() || !missing.is_empty() || !twice.is_empty()).then_some(
                UnsortedRelease {
                    item,
                    missing,
                    twice,
                },
            )
        })
        .collect())
}

/// A release left to sort, and by what.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct UnsortedRelease {
    #[serde(flatten)]
    pub item: PlaylistItem,
    /// The topics it stands in no playlist of and should in one (v1.24).
    pub missing: Vec<String>,
    /// The ones it stands in several playlists of, and should in one.
    pub twice: Vec<String>,
}

/// The playlists a release cannot stand in beside `playlist`: the others of
/// its topic, where a release stands in one of a topic (v1.24). None beside
/// one set aside, which holds what it held.
pub fn beside<'a>(
    known: &'a [Playlist],
    playlist: &'a Playlist,
) -> impl Iterator<Item = &'a Playlist> {
    let counts = |one: &Playlist| {
        one.one_of_topic && one.topic.is_some() && one.kind == PlaylistKind::Theme && !one.aside
    };
    known.iter().filter(move |one| {
        counts(playlist) && counts(one) && one.id != playlist.id && one.topic == playlist.topic
    })
}

/// Whether a release stands in one playlist of `topic`, as the playlists there
/// are say; nothing for a topic none has.
pub fn is_one_of_topic(known: &[Playlist], topic: &str) -> Option<bool> {
    let mut of = known
        .iter()
        .filter(|one| one.topic.as_deref() == Some(topic.trim()));
    let first = of.next()?;
    Some(first.one_of_topic || of.any(|one| one.one_of_topic))
}

/// The releases of a playlist, by id, in the order it is read in.
pub fn order_of(conn: &Connection, id: &str) -> Result<Vec<String>> {
    Ok(placed(conn, "i.playlist_id = ?1", id)?
        .into_iter()
        .map(|one| one.item.release_id)
        .collect())
}

/// The releases of a playlist as `ordering` would read them.
pub fn order_in(conn: &Connection, id: &str, ordering: PlaylistOrder) -> Result<Vec<String>> {
    let mut stood = placed(conn, "i.playlist_id = ?1", id)?;
    stood.sort_by(|a, b| in_order(ordering, a, b));
    Ok(stood.into_iter().map(|one| one.item.release_id).collect())
}

/// The playlists a release is in, in the playlists' own order.
pub fn of_release(conn: &Connection, release_id: &str) -> Result<Vec<Playlist>> {
    let mut statement = conn.prepare(&format!(
        "{SELECT} WHERE id IN (SELECT playlist_id FROM playlist_item WHERE release_id = ?1)
          ORDER BY aside, position, created_at, rowid"
    ))?;
    let rows = statement
        .query_map(params![release_id], Stored::read)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.into_iter().map(Stored::said).collect()
}

/// The names of the playlists each release of a space stands in, among the
/// ones it keeps, in one query - the calendar asks about every one at once. A
/// release in none is not there.
pub fn names(conn: &Connection, profile_id: &str) -> Result<HashMap<String, Vec<String>>> {
    let mut statement = conn.prepare(
        "SELECT i.release_id, p.title FROM playlist_item i JOIN playlist p ON p.id = i.playlist_id
          WHERE p.profile_id = ?1 AND NOT p.aside
          ORDER BY p.position, p.created_at, p.rowid",
    )?;
    let rows = statement
        .query_map(params![profile_id], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<Vec<(String, String)>>>()?;
    let mut held: HashMap<String, Vec<String>> = HashMap::new();
    for (release_id, title) in rows {
        held.entry(release_id).or_default().push(title);
    }
    Ok(held)
}

/// Playlists named in a line, comma by comma: how a release's field of them
/// is said wherever it is text.
pub fn said(playlists: &[Playlist]) -> String {
    playlists
        .iter()
        .map(|one| one.title.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

/// What a line or a list of names says: the playlists among `known` it names,
/// each once and in `known`'s order, and the names that are none of them.
///
/// A line is cut at its commas, and the longest run of pieces that is a name
/// is the name: "Sea Roads, Rain, Wind and Snow" names "Rain, Wind & Snow"
/// where the space has it.
pub fn read(known: &[Playlist], said: &Value) -> (Vec<Playlist>, Vec<String>) {
    let lines: Vec<String> = match said {
        Value::String(text) => text.lines().map(str::to_owned).collect(),
        Value::Array(items) => items
            .iter()
            .filter_map(|item| item.as_str().map(str::to_owned))
            .collect(),
        _ => Vec::new(),
    };
    let keys: Vec<String> = known.iter().map(|one| name_key(&one.title)).collect();
    let mut named = vec![false; known.len()];
    let mut unknown: Vec<String> = Vec::new();
    for line in lines {
        let pieces: Vec<&str> = line.split(',').collect();
        let mut at = 0;
        while at < pieces.len() {
            let found = (at + 1..=pieces.len()).rev().find_map(|end| {
                let run = pieces[at..end].join(",");
                if run.trim().is_empty() {
                    return None;
                }
                let key = name_key(&run);
                let hit = known
                    .iter()
                    .position(|one| one.id == run.trim())
                    .or_else(|| keys.iter().position(|one| *one == key))?;
                Some((hit, end))
            });
            if let Some((hit, end)) = found {
                named[hit] = true;
                at = end;
                continue;
            }
            let name = pieces[at].split_whitespace().collect::<Vec<_>>().join(" ");
            if !name.is_empty() && !unknown.contains(&name) {
                unknown.push(name);
            }
            at += 1;
        }
    }
    let found = known
        .iter()
        .zip(named)
        .filter(|(_, named)| *named)
        .map(|(one, _)| one.clone())
        .collect();
    (found, unknown)
}

/// What a playlist becomes by a patch, each thing said as it is kept; what
/// cannot be kept refused.
fn edited(found: &Playlist, patch: PlaylistPatch) -> Result<Playlist> {
    let topic = patch.topic.map_or_else(|| found.topic.clone(), words);
    Ok(Playlist {
        // Of no topic, there is none to stand in one of.
        one_of_topic: topic.is_some() && patch.one_of_topic.unwrap_or(found.one_of_topic),
        title: match patch.title {
            Some(title) => titled(&title)?,
            None => found.title.clone(),
        },
        kind: patch.kind.unwrap_or(found.kind),
        topic,
        rule: patch.rule.map_or_else(|| found.rule.clone(), words),
        description: patch
            .description
            .map_or_else(|| found.description.clone(), words),
        hashtags: patch
            .hashtags
            .map_or_else(|| found.hashtags.clone(), tagged),
        season: match patch.season {
            Some(season) => seasoned(season)?,
            None => found.season.clone(),
        },
        ordering: patch.ordering.unwrap_or(found.ordering),
        url: match patch.url {
            Some(url) => linked(url)?,
            None => found.url.clone(),
        },
        aside: patch.aside.unwrap_or(found.aside),
        ..found.clone()
    })
}

/// Edit a playlist, with the moment already decided.
pub fn update_at(conn: &Connection, id: &str, patch: PlaylistPatch, at: &str) -> Result<Playlist> {
    let found = require(conn, id)?;
    let next = edited(&found, patch)?;
    if next == found {
        return Ok(found);
    }
    if next.title != found.title {
        refuse_twin(conn, &found.profile_id, &next.title, Some(id))?;
    }
    conn.execute(
        "UPDATE playlist SET title = ?2, kind = ?3, topic = ?4, rule = ?5, description = ?6,
                hashtags = ?7, season = ?8, ordering = ?9, url = ?10, aside = ?11, updated_at = ?12,
                one_of_topic = ?13
          WHERE id = ?1",
        params![
            id,
            next.title,
            next.kind.as_str(),
            next.topic,
            next.rule,
            next.description,
            serde_json::to_string(&next.hashtags)?,
            next.season
                .as_ref()
                .map(serde_json::to_string)
                .transpose()?,
            next.ordering.as_str(),
            next.url,
            next.aside,
            at,
            next.one_of_topic
        ],
    )?;
    require(conn, id)
}

/// Put a playlist at `index` among those it stands with - the kept ones, or
/// the ones set aside - the others closing up around it. The order is written
/// whole, as the shelves' is.
pub fn move_to_at(conn: &Connection, id: &str, index: usize, at: &str) -> Result<()> {
    let found = require(conn, id)?;
    let (mut group, rest): (Vec<Playlist>, Vec<Playlist>) = list(conn, &found.profile_id)?
        .into_iter()
        .filter(|one| one.id != id)
        .partition(|one| one.aside == found.aside);
    group.insert(index.min(group.len()), found.clone());
    let order: Vec<Playlist> = if found.aside {
        rest.into_iter().chain(group).collect()
    } else {
        group.into_iter().chain(rest).collect()
    };
    for (position, one) in order.iter().enumerate() {
        let position = i64::try_from(position).unwrap_or(i64::MAX);
        if one.position != position {
            conn.execute(
                "UPDATE playlist SET position = ?2, updated_at = ?3 WHERE id = ?1",
                params![one.id, position, at],
            )?;
        }
    }
    Ok(())
}

/// Where a playlist stands among those it stands with, from 0.
pub fn index_of(conn: &Connection, id: &str) -> Result<usize> {
    let found = require(conn, id)?;
    Ok(list(conn, &found.profile_id)?
        .iter()
        .filter(|one| one.aside == found.aside)
        .position(|one| one.id == id)
        .unwrap_or(0))
}

/// Put a release in a playlist, last by hand unless a place is named. One
/// already there is not put there twice.
pub fn add_minted(
    conn: &Connection,
    playlist_id: &str,
    release_id: &str,
    position: Option<i64>,
    minted: Minted,
) -> Result<()> {
    let playlist = require(conn, playlist_id)?;
    let space: Option<String> = conn
        .query_row(
            "SELECT w.profile_id FROM release r JOIN work w ON w.id = r.work_id WHERE r.id = ?1",
            params![release_id],
            |row| row.get(0),
        )
        .optional()?;
    if space.as_deref() != Some(playlist.profile_id.as_str()) {
        return Err(Error::not_found("release", release_id));
    }
    conn.execute(
        "INSERT INTO playlist_item (id, profile_id, playlist_id, release_id, position, created_at)
         VALUES (?1, ?2, ?3, ?4,
                 coalesce(?5, (SELECT coalesce(max(position) + 1, 0) FROM playlist_item
                                WHERE playlist_id = ?3)), ?6)
         ON CONFLICT (playlist_id, release_id) DO NOTHING",
        params![
            minted.id(),
            playlist.profile_id,
            playlist_id,
            release_id,
            position,
            minted.at()
        ],
    )?;
    Ok(())
}

/// Put a release that has just come - in a parcel, out of the trash - in the
/// playlists `said` names, under ids drawn from its own: the same arrival
/// replayed makes the same rows (ADR 0014). The names of no playlist come
/// back.
pub fn stand_in(
    conn: &Connection,
    profile_id: &str,
    release: &Minted,
    said: &Value,
) -> Result<Vec<String>> {
    let (standing, unknown) = read(&kept(conn, profile_id)?, said);
    for playlist in standing {
        let row = release.drawn(&format!("playlist/{}", playlist.id));
        add_minted(conn, &playlist.id, release.id(), None, row)?;
    }
    Ok(unknown)
}

/// The row of a release in a playlist: its id, its place by hand and when it
/// was made - what an undo of its removal puts back.
pub fn row_of(
    conn: &Connection,
    playlist_id: &str,
    release_id: &str,
) -> Result<Option<(String, i64, String)>> {
    Ok(conn
        .query_row(
            "SELECT id, position, created_at FROM playlist_item
              WHERE playlist_id = ?1 AND release_id = ?2",
            params![playlist_id, release_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?)
}

/// Whether a release is in a playlist.
pub fn holds(conn: &Connection, playlist_id: &str, release_id: &str) -> Result<bool> {
    Ok(row_of(conn, playlist_id, release_id)?.is_some())
}

/// Take a release out of a playlist - it stays a release, and in its other
/// playlists.
pub fn remove(conn: &Connection, playlist_id: &str, release_id: &str) -> Result<()> {
    conn.execute(
        "DELETE FROM playlist_item WHERE playlist_id = ?1 AND release_id = ?2",
        params![playlist_id, release_id],
    )?;
    Ok(())
}

/// The releases of a playlist by hand, whatever order it is read in now.
pub fn by_hand(conn: &Connection, playlist_id: &str) -> Result<Vec<String>> {
    let mut statement = conn.prepare(
        "SELECT release_id FROM playlist_item WHERE playlist_id = ?1
          ORDER BY position, created_at, rowid",
    )?;
    let ids = statement
        .query_map(params![playlist_id], |row| row.get(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(ids)
}

/// Write the order by hand: `order` first, then whatever of the playlist it
/// does not name, as it stood. A release no longer in it is passed over, so
/// an order taken before one left still says what it says of the rest.
pub fn arrange(conn: &Connection, playlist_id: &str, order: &[String]) -> Result<()> {
    let stood = by_hand(conn, playlist_id)?;
    let named = order.iter().filter(|id| stood.contains(id));
    let rest = stood.iter().filter(|id| !order.contains(id));
    for (position, release_id) in named.chain(rest).enumerate() {
        conn.execute(
            "UPDATE playlist_item SET position = ?3
              WHERE playlist_id = ?1 AND release_id = ?2 AND position IS NOT ?3",
            params![
                playlist_id,
                release_id,
                i64::try_from(position).unwrap_or(i64::MAX)
            ],
        )?;
    }
    Ok(())
}

/// Put a release at `index` of the order by hand, the others closing up.
pub fn move_item(
    conn: &Connection,
    playlist_id: &str,
    release_id: &str,
    index: usize,
) -> Result<()> {
    let mut order = by_hand(conn, playlist_id)?;
    let Some(from) = order.iter().position(|id| id == release_id) else {
        return Err(Error::not_found(
            "playlist_item",
            format!("{playlist_id}/{release_id}"),
        ));
    };
    let moved = order.remove(from);
    order.insert(index.min(order.len()), moved);
    arrange(conn, playlist_id, &order)
}

#[cfg(test)]
mod tests;
