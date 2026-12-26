pub mod forms;
pub mod frame;
pub mod media;
pub mod numbering;
pub mod status;
pub mod timeline;
pub mod version;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::{Error, Result};
use crate::minted::Minted;
use crate::time::now;

/// A work as the frontend sees it.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct Work {
    pub id: String,
    pub profile_id: String,
    pub collection_id: Option<String>,
    pub kind: String,
    pub title: String,
    pub status: String,
    /// Set when a person chose the status by hand. While it holds a value the
    /// automation leaves the work alone — see [`status`].
    pub status_pinned_at: Option<String>,
    pub meta: Map<String, Value>,
    /// The author's own words for what this is. Free text, completed from what
    /// the workspace already holds rather than chosen from a list.
    pub tags: Vec<String>,
    /// Keys into the profile's `marks`. A key the profile no longer defines is
    /// kept in the row but not drawn — renaming a mark never touches a work.
    pub marks: Vec<String>,
    pub current_version_id: Option<String>,
    pub position: i64,
    /// The tier a person is holding this work at, when the score's verdict
    /// was overruled. `None` means the score speaks. The pattern of the
    /// status pin, with one addition: a reason, because a pinned number
    /// nobody can argue with later is a number nobody trusts.
    pub tier_pinned: Option<String>,
    pub tier_pinned_at: Option<String>,
    pub tier_pin_reason: Option<String>,
    /// Set when the person marked this one to come back to.
    pub bookmarked_at: Option<String>,
    /// How finished the work is, as the author judges it: one of the five
    /// stops, 0, 25, 50, 75 or 100 (FR-03). A work starts at 0 - until
    /// v0.119 it started at nothing, "nobody has said", which drew like a
    /// bare idea and meant the same to anyone looking for what to pick up.
    /// The words at each stop are the profile's `stages`.
    pub stage: i64,
    /// What the work's cover is built from: the idea, the scene, the hero,
    /// the built frame, the bricks, the mark, the details, and the person's
    /// own words for each part of the prompt (v0.88, ADR 0049). A body
    /// rather than a field (which is why it is not in `meta`), and one per
    /// work (which is why it is not a scene). Empty for a kind with no cover,
    /// and for every work made before v0.73; the three blocks written before
    /// v0.88 read as its own words.
    pub cover: crate::cover::Cover,
    /// The still and the loop a work of a kind with a frame plays under for
    /// its whole length (v0.86, ADR 0046). A frame at its starting settings
    /// for every other work, and for every work made before it existed.
    pub frame: frame::Frame,
    /// Its number among the works of its kind made from the same origin -
    /// the 2 of "Song (short 2)" - given when it is made from another, past
    /// the greatest one already given (ADR 0070). `{n}` reads it in a title
    /// and in a folder. `None` for a work made from nothing.
    pub ordinal: Option<i64>,
    /// The finished file a person chose by hand, as a path inside the work's
    /// folder (`v1/video/v2.mp4`). `None` lets the kind's rule find it - the
    /// newest file its pattern matches (ADR 0070).
    pub file: Option<String>,
    /// What the work feels like, when somebody has said (FR-02): its mood,
    /// its character and how complex it is, each a key of the profile's
    /// `vibe`. Its own; what a clip made from it shows when it has none is
    /// worked out where the works are listed ([`effective_vibes`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub vibe: Option<Vibe>,
    pub created_at: String,
    pub updated_at: String,
}

/// Fields accepted when creating a work. Everything else is derived.
///
/// `Default` so a caller — a test, an importer — names only what it means and
/// is not rewritten every time the shape gains a field.
#[derive(Debug, Clone, Default, Serialize, Deserialize, ts_rs::TS)]
#[ts(optional_fields)]
pub struct NewWork {
    pub kind: String,
    pub title: String,
    // Not an `Option`, so `optional_fields` cannot reach these - said by hand.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub tags: Vec<String>,
    #[serde(default)]
    #[ts(optional = nullable)]
    pub marks: Vec<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub collection_id: Option<String>,
    #[serde(default)]
    pub meta: Option<Map<String, Value>>,
    /// Its number among the works of its kind made from the same origin.
    /// Given by `actions::work::derive` before the work is logged, so a
    /// replay writes the number the work was given rather than counting
    /// again (ADR 0070).
    #[serde(default)]
    pub ordinal: Option<i64>,
}

/// Fields that may be changed. A field left as `None` is untouched, which is
/// why every one of them is optional rather than defaulted.
#[derive(Debug, Clone, Default, Serialize, Deserialize, ts_rs::TS)]
pub struct WorkPatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(
        default,
        deserialize_with = "crate::reversal::nullable",
        skip_serializing_if = "Option::is_none"
    )]
    pub collection_id: Option<Option<String>>,
    /// The work's fields, merged by key rather than replaced: a key with a
    /// value sets that field, a key with `null` removes it, and a field the
    /// patch does not name is left as it is.
    ///
    /// Until v0.82 this replaced the whole object, so the screen sent every
    /// field to change one, and the log's `before` held all of them: undoing
    /// the tempo put back a key signature set a minute after it, and two
    /// edits racing each other lost one. Now a patch names the field it
    /// changes, the log records that field alone (`crate::reversal::Patch`),
    /// and an undo takes back one field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meta: Option<Map<String, Value>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marks: Option<Vec<String>>,
    #[serde(
        default,
        deserialize_with = "crate::reversal::nullable",
        skip_serializing_if = "Option::is_none"
    )]
    pub current_version_id: Option<Option<String>>,
    /// `Some(true)` stamps the bookmark, `Some(false)` clears it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bookmarked: Option<bool>,
    /// How finished the work is, 0..=100. Nullable on purpose: `Some(None)`
    /// takes the judgement back to "nobody has said", which a bare number
    /// cannot express.
    #[serde(
        default,
        deserialize_with = "crate::reversal::nullable",
        skip_serializing_if = "Option::is_none"
    )]
    pub stage: Option<Option<i64>>,
    /// Replaces the whole cover, the way `ScenePatch::blocks` replaces a
    /// scene's blocks and for the same reason: the screen changes one part
    /// and sends it all, so the log's `before` holds the cover as it was and
    /// an undo puts it back. A patch logged before v0.88 - three blocks of
    /// text - reads as the cover's own words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover: Option<crate::cover::Cover>,
    /// Replaces the whole frame, for the cover's reason: the screen sends it
    /// whole, so the log's `before` holds the frame as it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<frame::Frame>,
    /// The work's number among those of its kind made from the same origin;
    /// `Some(None)` takes it away. A number a sibling already has is
    /// refused: two works under one number would share one folder.
    #[serde(
        default,
        deserialize_with = "crate::reversal::nullable",
        skip_serializing_if = "Option::is_none"
    )]
    pub ordinal: Option<Option<i64>>,
    /// The finished file chosen by hand, inside the work's folder;
    /// `Some(None)` gives the choice back to the kind's rule.
    #[serde(
        default,
        deserialize_with = "crate::reversal::nullable",
        skip_serializing_if = "Option::is_none"
    )]
    pub file: Option<Option<String>>,
    /// What the work feels like (FR-02). The whole of it, as the picker
    /// sends it: a line left out of the object is a line unsaid, and `null`
    /// - or an object saying nothing - is "nobody has said".
    #[serde(
        default,
        deserialize_with = "crate::reversal::nullable",
        skip_serializing_if = "Option::is_none"
    )]
    pub vibe: Option<Option<Vibe>>,
}

/// Narrowing applied to a listing. Every field may be left out - serde
/// reads a missing `Option` as none - and the generated type says so.
#[derive(Debug, Clone, Default, Deserialize, ts_rs::TS)]
#[ts(optional_fields = nullable)]
pub struct WorkFilter {
    pub status: Option<String>,
    pub kind: Option<String>,
    pub collection_id: Option<String>,
    /// Case-insensitive substring of the title.
    pub search: Option<String>,
}

const SELECT_WORK: &str = "SELECT id, profile_id, collection_id, kind, title, status, \
     status_pinned_at, meta, tags, marks, current_version_id, position, created_at, updated_at, \
     tier_pinned, tier_pinned_at, tier_pin_reason, bookmarked_at, stage, cover, frame, ordinal, \
     file, vibe FROM work";

/// The vibe a work shows: its own, or - for one that has none - that of
/// what it was made from, however far back (FR-02). A clip of a song is the
/// song's mood on another surface; it says its own only when somebody said
/// one for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct ShownVibe {
    pub vibe: Vibe,
    /// The title of the work it is taken from, when it is not the work's
    /// own.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub from: Option<String>,
}

/// The vibe every work of a profile shows, by work. A work with none of its
/// own and none to take is left out.
///
/// Read in two queries and walked in memory: a catalogue of four hundred
/// works asked one by one up their chains is four hundred walks through the
/// database, for a mark in a column.
pub fn shown_vibes(
    conn: &Connection,
    profile_id: &str,
) -> Result<std::collections::HashMap<String, ShownVibe>> {
    use std::collections::HashMap;
    let mut own: HashMap<String, (String, Option<Vibe>)> = HashMap::new();
    let mut statement = conn.prepare("SELECT id, title, vibe FROM work WHERE profile_id = ?1")?;
    for row in statement.query_map(params![profile_id], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, Option<String>>(2)?,
        ))
    })? {
        let (id, title, vibe) = row?;
        own.insert(id, (title, Vibe::stored(vibe)));
    }
    // What each work was made from, the first link first: a work made from
    // two is the first one's on another surface.
    let mut made_from: HashMap<String, String> = HashMap::new();
    let mut statement = conn.prepare(
        "SELECT work_id, source_id FROM work_link WHERE profile_id = ?1 AND role != ?2
          ORDER BY created_at, rowid",
    )?;
    for row in statement.query_map(params![profile_id, crate::link::LAB], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })? {
        let (work, source) = row?;
        made_from.entry(work).or_insert(source);
    }

    let mut shown = HashMap::new();
    for (id, (_, vibe)) in &own {
        if let Some(vibe) = vibe {
            shown.insert(
                id.clone(),
                ShownVibe {
                    vibe: vibe.clone(),
                    from: None,
                },
            );
            continue;
        }
        // Up the chain, no further than a chain goes: a link that comes
        // round to where it began is followed once.
        let mut at = id;
        for _ in 0..8 {
            let Some(source) = made_from.get(at) else {
                break;
            };
            match own.get(source) {
                Some((title, Some(vibe))) => {
                    shown.insert(
                        id.clone(),
                        ShownVibe {
                            vibe: vibe.clone(),
                            from: Some(title.clone()),
                        },
                    );
                    break;
                }
                Some(_) => at = source,
                None => break,
            }
        }
    }
    Ok(shown)
}

/// The vibe one work shows (v0.169): its own, or the one of what it was made
/// from, however far back - the same answer [`shown_vibes`] gives for it,
/// walked for this work alone, so a card does not wait for a catalogue to
/// draw a mark it takes from its song.
pub fn shown_vibe(conn: &Connection, work_id: &str) -> Result<Option<ShownVibe>> {
    let read = |id: &str| -> Result<Option<(String, Option<Vibe>)>> {
        Ok(conn
            .query_row(
                "SELECT title, vibe FROM work WHERE id = ?1",
                params![id],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?)),
            )
            .optional()?
            .map(|(title, vibe)| (title, Vibe::stored(vibe))))
    };
    let Some((_, own)) = read(work_id)? else {
        return Ok(None);
    };
    if let Some(vibe) = own {
        return Ok(Some(ShownVibe { vibe, from: None }));
    }
    let mut at = work_id.to_owned();
    for _ in 0..8 {
        let source: Option<String> = conn
            .query_row(
                "SELECT source_id FROM work_link WHERE work_id = ?1 AND role != ?2
                  ORDER BY created_at, rowid LIMIT 1",
                params![at, crate::link::LAB],
                |row| row.get(0),
            )
            .optional()?;
        let Some(source) = source else {
            break;
        };
        match read(&source)? {
            Some((title, Some(vibe))) => {
                return Ok(Some(ShownVibe {
                    vibe,
                    from: Some(title),
                }));
            }
            Some(_) => at = source,
            None => break,
        }
    }
    Ok(None)
}

/// What a work feels like, along three lines (FR-02): each a key of the
/// profile's `vibe`, any of them left unsaid. The mark drawn for it is worked
/// out from the three and never set by hand.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct Vibe {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub mood: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub character: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub complexity: Option<String>,
}

impl Vibe {
    /// Whether nothing is said along any line - which is kept as no vibe at
    /// all, not as an empty one.
    pub fn is_empty(&self) -> bool {
        self.mood.is_none() && self.character.is_none() && self.complexity.is_none()
    }

    /// The vibe as it is kept: blank keys taken for unsaid, and nothing at
    /// all when none is left.
    pub fn kept(self) -> Option<Self> {
        let said = |key: Option<String>| key.filter(|key| !key.trim().is_empty());
        let vibe = Self {
            mood: said(self.mood),
            character: said(self.character),
            complexity: said(self.complexity),
        };
        (!vibe.is_empty()).then_some(vibe)
    }

    /// A vibe read out of its column: nothing for an empty column, for a
    /// value that is not one, and for one that says nothing.
    fn stored(raw: Option<String>) -> Option<Self> {
        serde_json::from_str::<Self>(&raw?).ok()?.kept()
    }
}

/// Create a work in the given profile.
///
/// The status defaults to the profile's first one, so a caller does not have to
/// know the vocabulary to add something.
pub fn create(conn: &Connection, profile_id: &str, new: NewWork) -> Result<Work> {
    create_minted(conn, profile_id, new, Minted::fresh())
}

/// Create a work with the id and timestamp already decided.
///
/// The seam a replay comes back through: live, `create` mints them; replaying,
/// the log supplies what the first run generated, so the work lands under the
/// id everything else already names. See ADR 0014.
pub fn create_minted(
    conn: &Connection,
    profile_id: &str,
    new: NewWork,
    minted: Minted,
) -> Result<Work> {
    let status = match new.status {
        Some(status) => status,
        None => default_status(conn, profile_id, &new.kind)?,
    };

    let timestamp = minted.at().to_owned();
    let id = minted.id().to_owned();
    let meta = Value::Object(new.meta.unwrap_or_default()).to_string();
    let tags = serde_json::to_string(&new.tags)?;
    let marks = serde_json::to_string(&new.marks)?;

    // New works go to the end of the profile's list - or of the collection
    // they are made in, whose order is the one `position` is read as there.
    let position: i64 = match &new.collection_id {
        Some(collection_id) => crate::collection::next_position(conn, collection_id)?,
        None => conn.query_row(
            "SELECT coalesce(max(position), -1) + 1 FROM work WHERE profile_id = ?1",
            params![profile_id],
            |row| row.get(0),
        )?,
    };

    conn.execute(
        "INSERT INTO work (id, profile_id, collection_id, kind, title, status, meta, tags, marks, position, created_at, updated_at, ordinal, stage)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?11, ?12, 0)",
        params![
            id,
            profile_id,
            new.collection_id,
            new.kind,
            new.title,
            status,
            meta,
            tags,
            marks,
            position,
            timestamp,
            new.ordinal,
        ],
    )?;

    get(conn, &id)?.ok_or_else(|| Error::Internal("the work vanished after insert".into()))
}

/// The status a work starts in: the profile's word for a draft.
///
/// Nothing has happened to a work at the moment it is created, and "nothing has
/// happened yet" is exactly what [`Derive::Draft`] means — so the automation
/// would derive this same value on its first pass. Falls back to the first
/// status in the list for a profile that names no draft, which is the older
/// behaviour and still the only sensible guess.
fn default_status(conn: &Connection, profile_id: &str, kind: &str) -> Result<String> {
    let config = crate::profile::config_for(conn, profile_id)?;

    config
        .vocabulary(kind)
        .starting_status()
        .map(|status| status.key.clone())
        .ok_or_else(|| Error::refused("work.kindNoStatuses").param("kind", kind))
}

pub fn get(conn: &Connection, id: &str) -> Result<Option<Work>> {
    let raw = conn
        .query_row(
            &format!("{SELECT_WORK} WHERE id = ?1"),
            params![id],
            read_row,
        )
        .optional()?;

    raw.map(RawWork::into_work).transpose()
}

/// Works in a profile, newest first, narrowed by `filter`.
pub fn list(conn: &Connection, profile_id: &str, filter: &WorkFilter) -> Result<Vec<Work>> {
    // Each clause is optional, so the SQL is assembled rather than fixed; the
    // values stay bound, never interpolated.
    let mut sql = format!("{SELECT_WORK} WHERE profile_id = ?1");
    let mut values: Vec<Box<dyn rusqlite::ToSql>> = vec![Box::new(profile_id.to_owned())];

    if let Some(status) = &filter.status {
        values.push(Box::new(status.clone()));
        sql.push_str(&format!(" AND status = ?{}", values.len()));
    }
    if let Some(kind) = &filter.kind {
        values.push(Box::new(kind.clone()));
        sql.push_str(&format!(" AND kind = ?{}", values.len()));
    }
    if let Some(collection_id) = &filter.collection_id {
        values.push(Box::new(collection_id.clone()));
        sql.push_str(&format!(" AND collection_id = ?{}", values.len()));
    }
    // The search is deliberately not a LIKE here: SQLite ignores case for ASCII
    // only, so filtering "Гавань" by "гавань" found nothing at all. Titles are
    // matched after the query instead, the same way the palette does it.

    sql.push_str(" ORDER BY updated_at DESC, title, rowid DESC");

    let mut statement = conn.prepare(&sql)?;
    let params = rusqlite::params_from_iter(values.iter().map(AsRef::as_ref));
    let raw = statement
        .query_map(params, read_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    let works: Vec<Work> = raw
        .into_iter()
        .map(RawWork::into_work)
        .collect::<Result<Vec<_>>>()?;

    let Some(search) = &filter.search else {
        return Ok(works);
    };
    let needle = search.trim().to_lowercase();
    if needle.is_empty() {
        return Ok(works);
    }

    Ok(works
        .into_iter()
        .filter(|work| crate::search::matches(&work.title, &needle))
        .collect())
}

/// Apply a patch. Returns the updated work.
pub fn update(conn: &Connection, id: &str, patch: WorkPatch) -> Result<Work> {
    update_at(conn, id, patch, &now())
}

/// Apply a patch with the change's timestamp already decided.
///
/// The seam a replay comes back through: live, `update` stamps `now()` for
/// both `status_pinned_at` and `updated_at`; replaying, the log supplies the
/// moment the first run recorded, so a status pin and the edit that caused it
/// land at the same replayed instant. See ADR 0014.
pub fn update_at(conn: &Connection, id: &str, patch: WorkPatch, at: &str) -> Result<Work> {
    let mut assignments: Vec<String> = Vec::new();
    let mut values: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();

    // Each present field contributes one assignment and one bound value; the
    // placeholder number is the value's position, so the two stay in step.
    fn set(
        assignments: &mut Vec<String>,
        values: &mut Vec<Box<dyn rusqlite::ToSql>>,
        column: &str,
        value: Box<dyn rusqlite::ToSql>,
    ) {
        values.push(value);
        assignments.push(format!("{column} = ?{}", values.len()));
    }

    if let Some(title) = patch.title {
        set(&mut assignments, &mut values, "title", Box::new(title));
    }
    // Choosing a status by hand is what pins it: there is no separate "pin"
    // gesture to forget. Passing the value the work already holds still pins,
    // and deliberately so — re-picking the current status is how a person says
    // "this one, keep it" when the automation disagrees.
    if let Some(status) = patch.status {
        set(&mut assignments, &mut values, "status", Box::new(status));
        set(
            &mut assignments,
            &mut values,
            "status_pinned_at",
            Box::new(at.to_owned()),
        );
    }
    let kind_after = patch.kind.clone();
    if let Some(kind) = patch.kind {
        set(&mut assignments, &mut values, "kind", Box::new(kind));
    }
    if let Some(collection_id) = patch.collection_id {
        // A work that joins a collection goes after its last work. The place
        // it held belonged to another list - the order works were made in, or
        // another album - and carried over it would land anywhere in this one.
        if let Some(joining) = &collection_id {
            let held: Option<String> = conn
                .query_row(
                    "SELECT collection_id FROM work WHERE id = ?1",
                    params![id],
                    |row| row.get(0),
                )
                .optional()?
                .flatten();
            if held.as_deref() != Some(joining.as_str()) {
                let position = crate::collection::next_position(conn, joining)?;
                set(
                    &mut assignments,
                    &mut values,
                    "position",
                    Box::new(position),
                );
            }
        }
        set(
            &mut assignments,
            &mut values,
            "collection_id",
            Box::new(collection_id),
        );
    }
    if let Some(tags) = patch.tags {
        // Trimmed, emptied entries dropped, and deduplicated case-insensitively
        // — "Winter" typed beside an existing "winter" is the same tag, and two
        // spellings of one word split a catalogue in half without saying so.
        let mut kept: Vec<String> = Vec::new();
        for tag in tags {
            let tag = tag.trim().to_owned();
            if tag.is_empty() {
                continue;
            }
            if !kept
                .iter()
                .any(|existing| crate::search::fold(existing) == crate::search::fold(&tag))
            {
                kept.push(tag);
            }
        }
        set(
            &mut assignments,
            &mut values,
            "tags",
            Box::new(serde_json::to_string(&kept)?),
        );
    }
    if let Some(marks) = patch.marks {
        set(
            &mut assignments,
            &mut values,
            "marks",
            Box::new(serde_json::to_string(&marks)?),
        );
    }
    if let Some(fields) = patch.meta {
        // Merged into the fields as they stand in this transaction, so an
        // edit of one field cannot carry a stale copy of its neighbours back
        // over whatever changed them since the screen last read the work.
        let mut meta = get(conn, id)?.ok_or_else(|| unknown_work(id))?.meta;
        merge_fields(&mut meta, fields);
        set(
            &mut assignments,
            &mut values,
            "meta",
            Box::new(Value::Object(meta).to_string()),
        );
    }
    if let Some(version_id) = patch.current_version_id {
        set(
            &mut assignments,
            &mut values,
            "current_version_id",
            Box::new(version_id),
        );
    }
    if let Some(bookmarked) = patch.bookmarked {
        set(
            &mut assignments,
            &mut values,
            "bookmarked_at",
            Box::new(bookmarked.then(now)),
        );
    }
    if let Some(stage) = patch.stage {
        // Put on the scale rather than refused: a caller that sends 140
        // means "finished", not "fail this edit" - and this is the door an
        // old line of the operation log comes back through on replay, with
        // a number from the seven-stop scale or with nothing at all, which
        // was how "nobody has said" was written until v0.119.
        set(
            &mut assignments,
            &mut values,
            "stage",
            Box::new(crate::profile::config::normalize_stage(stage)),
        );
    }
    if let Some(cover) = &patch.cover {
        // Judged against the kind the work will have when this edit lands,
        // not the one it has now: an edit that changes the kind and writes
        // the new kind's cover in one gesture is one gesture, and checking
        // against the old kind would refuse it. A cover with nothing in it
        // is no cover, and may be written anywhere: it is what clearing one
        // sends.
        let before = get(conn, id)?.ok_or_else(|| unknown_work(id))?;
        let kind = kind_after.as_deref().unwrap_or(&before.kind);
        let config = crate::profile::config_for(conn, &before.profile_id)?;
        let vocabulary = config.vocabulary(kind);
        if !vocabulary.cover && cover.holds_anything() {
            return Err(Error::refused("work.noCover").param(
                "kind",
                serde_json::to_value(&vocabulary.label).unwrap_or_default(),
            ));
        }
        crate::cover::check(conn, &before.profile_id, cover)?;
        set(
            &mut assignments,
            &mut values,
            "cover",
            Box::new(serde_json::to_string(cover)?),
        );
    }
    if let Some(frame) = &patch.frame {
        let profile_id = get(conn, id)?.ok_or_else(|| unknown_work(id))?.profile_id;
        crate::cover::check_layers(
            conn,
            &profile_id,
            frame.bricks.as_ref(),
            &frame.motion_bricks,
        )?;
        // Judged against the kind the work will have, as the cover is: a
        // frame on a kind that plays under no picture is a frame nothing
        // will ever show.
        let before = get(conn, id)?.ok_or_else(|| unknown_work(id))?;
        let kind = kind_after.as_deref().unwrap_or(&before.kind);
        let config = crate::profile::config_for(conn, &before.profile_id)?;
        let vocabulary = config.vocabulary(kind);
        if !vocabulary.frame {
            return Err(Error::refused("work.noFrame").param(
                "kind",
                serde_json::to_value(&vocabulary.label).unwrap_or_default(),
            ));
        }
        // Its own heroes are held to what a cover's are (v0.254): before,
        // a frame's own hero was not looked at at all.
        if let Some(heroes) = &frame.heroes {
            crate::cover::check_heroes(conn, &config, &before.profile_id, heroes)?;
        }
        set(
            &mut assignments,
            &mut values,
            "frame",
            Box::new(serde_json::to_string(frame)?),
        );
    }

    if let Some(ordinal) = patch.ordinal {
        if let Some(number) = ordinal {
            let before = get(conn, id)?.ok_or_else(|| unknown_work(id))?;
            crate::ordinal::check(conn, &before, number)?;
        }
        set(&mut assignments, &mut values, "ordinal", Box::new(ordinal));
    }
    if let Some(file) = patch.file {
        let file = match file {
            Some(path) => Some(crate::folder::inside(&path)?),
            None => None,
        };
        set(&mut assignments, &mut values, "file", Box::new(file));
    }
    if let Some(vibe) = patch.vibe {
        // Held to the profile's own words: a mood the profile does not have
        // is a mark nobody could draw.
        let vibe = vibe.and_then(Vibe::kept);
        if let Some(said) = &vibe {
            let before = get(conn, id)?.ok_or_else(|| unknown_work(id))?;
            let config = crate::profile::config_for(conn, &before.profile_id)?;
            config.vibe().check(said)?;
        }
        let stored = match &vibe {
            Some(said) => Some(serde_json::to_string(said)?),
            None => None,
        };
        set(&mut assignments, &mut values, "vibe", Box::new(stored));
    }

    if assignments.is_empty() {
        return get(conn, id)?.ok_or_else(|| unknown_work(id));
    }

    set(
        &mut assignments,
        &mut values,
        "updated_at",
        Box::new(at.to_owned()),
    );
    values.push(Box::new(id.to_owned()));

    let sql = format!(
        "UPDATE work SET {} WHERE id = ?{}",
        assignments.join(", "),
        values.len()
    );
    let params = rusqlite::params_from_iter(values.iter().map(AsRef::as_ref));
    let changed = conn.execute(&sql, params)?;

    if changed == 0 {
        return Err(unknown_work(id));
    }

    get(conn, id)?.ok_or_else(|| unknown_work(id))
}

/// Merge a patch's fields into a work's: a value sets the field, `null`
/// removes it, and a field the patch does not name stays as it is. See
/// [`WorkPatch::meta`].
pub fn merge_fields(meta: &mut Map<String, Value>, fields: Map<String, Value>) {
    for (key, value) in fields {
        if value.is_null() {
            meta.remove(&key);
        } else {
            meta.insert(key, value);
        }
    }
}

/// A work nobody has made yet, as a proposal would start it (v0.179): its
/// kind and its title, everything else as a new work has it, and no id - so
/// nothing stored is read for it. What a check reads a package against before
/// there is a work to read, and what a package's properties are read against
/// (v0.186). Its status is the one [`create`] gives a new work - the kind's
/// starting status, not merely its first.
pub fn unmade(
    config: &crate::profile::config::ProfileConfig,
    profile_id: &str,
    kind: &str,
    title: &str,
) -> Work {
    Work {
        id: String::new(),
        profile_id: profile_id.to_owned(),
        collection_id: None,
        kind: kind.to_owned(),
        title: title.trim().to_owned(),
        status: config
            .vocabulary(kind)
            .starting_status()
            .map(|status| status.key.clone())
            .unwrap_or_default(),
        status_pinned_at: None,
        meta: Map::new(),
        tags: Vec::new(),
        marks: Vec::new(),
        current_version_id: None,
        position: 0,
        tier_pinned: None,
        tier_pinned_at: None,
        tier_pin_reason: None,
        bookmarked_at: None,
        stage: 0,
        cover: crate::cover::Cover::default(),
        frame: frame::Frame::default(),
        ordinal: None,
        file: None,
        vibe: None,
        created_at: String::new(),
        updated_at: String::new(),
    }
}

/// A `meta` patch from a log written before v0.82, spelled out as the merge
/// it meant.
///
/// Those entries replaced the whole object and recorded it whole on both
/// sides: the patch held every field the work was left with, `before` every
/// field it had. Read as a merge, a field the edit removed would survive its
/// replay, and a field it added would survive its undo. So each side is given
/// the fields only the other names, as `null` - which the merge reads as
/// "remove it" - and the two agree again. An entry written since names the
/// same fields on both sides, and nothing is added to it.
pub fn spell_out_removals(fields: &mut Map<String, Value>, other_side: Option<&Value>) {
    let Some(other_side) = other_side.and_then(Value::as_object) else {
        return;
    };
    for key in other_side.keys() {
        fields.entry(key.clone()).or_insert(Value::Null);
    }
}

/// Delete a work along with everything that hangs off it.
/// Every tag in use in a profile, most used first.
///
/// This is what makes a free-text field converge on a vocabulary instead of
/// scattering: the box offers what the workspace already says, so the second
/// winter song is tagged from the list rather than retyped. Counted rather than
/// merely listed, because the tags worth offering first are the ones already
/// carrying weight.
pub fn tags(conn: &Connection, profile_id: &str) -> Result<Vec<(String, i64)>> {
    let mut statement = conn.prepare(
        "SELECT json_each.value AS tag, count(*) AS uses
         FROM work, json_each(work.tags)
         WHERE work.profile_id = ?1
         GROUP BY tag
         ORDER BY uses DESC, tag",
    )?;

    let rows = statement.query_map(params![profile_id], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

/// Hold a work at a tier by hand, and say why.
///
/// The tier must be one the profile names — a pin to a word that does not
/// exist is a verdict nothing can draw — and the reason must be there,
/// because the whole point of a pin over a score is that someone can read
/// later what the number was overruled for. The score itself is untouched:
/// the pin sits beside it, and "follow the facts" takes it off.
pub fn pin_tier(conn: &Connection, id: &str, tier: &str, reason: &str) -> Result<Work> {
    pin_tier_at(conn, id, tier, reason, &now())
}

/// Pin a tier with the change's timestamp already decided.
///
/// The seam a replay comes back through: live, `pin_tier` stamps `now()`;
/// replaying, the log supplies the moment the first run recorded. See ADR 0014.
pub fn pin_tier_at(
    conn: &Connection,
    id: &str,
    tier: &str,
    reason: &str,
    at: &str,
) -> Result<Work> {
    let work = get(conn, id)?.ok_or_else(|| unknown_work(id))?;
    let config = crate::profile::config_for(conn, &work.profile_id)?;
    if !config
        .vocabulary(&work.kind)
        .tiers
        .iter()
        .any(|known| known.key == tier)
    {
        return Err(Error::refused("work.unknownTier")
            .param("tier", tier)
            .param("kind", work.kind.clone()));
    }
    let reason = reason.trim();
    if reason.is_empty() {
        return Err(Error::refused("work.pinNeedsReason"));
    }

    conn.execute(
        "UPDATE work SET tier_pinned = ?2, tier_pinned_at = ?3, tier_pin_reason = ?4,
                         updated_at = ?3
          WHERE id = ?1",
        params![id, tier, at, reason],
    )?;
    get(conn, id)?.ok_or_else(|| unknown_work(id))
}

/// Let the score speak for the work again.
pub fn unpin_tier(conn: &Connection, id: &str) -> Result<Work> {
    unpin_tier_at(conn, id, &now())
}

/// Unpin a tier with the change's timestamp already decided.
///
/// The seam a replay comes back through: live, `unpin_tier` stamps `now()`;
/// replaying, the log supplies the moment the first run recorded. See ADR 0014.
pub fn unpin_tier_at(conn: &Connection, id: &str, at: &str) -> Result<Work> {
    let changed = conn.execute(
        "UPDATE work SET tier_pinned = NULL, tier_pinned_at = NULL, tier_pin_reason = NULL,
                         updated_at = ?2
          WHERE id = ?1",
        params![id, at],
    )?;
    if changed == 0 {
        return Err(unknown_work(id));
    }
    get(conn, id)?.ok_or_else(|| unknown_work(id))
}

pub fn delete(conn: &Connection, id: &str) -> Result<()> {
    // Versions, scores, releases, notes and assets go with it via ON DELETE CASCADE.
    let changed = conn.execute("DELETE FROM work WHERE id = ?1", params![id])?;

    if changed == 0 {
        return Err(unknown_work(id));
    }
    Ok(())
}

fn unknown_work(id: &str) -> Error {
    Error::not_found("work", id)
}

/// A row before its JSON columns are parsed.
struct RawWork {
    id: String,
    profile_id: String,
    collection_id: Option<String>,
    kind: String,
    title: String,
    status: String,
    status_pinned_at: Option<String>,
    meta: String,
    tags: String,
    marks: String,
    current_version_id: Option<String>,
    position: i64,
    created_at: String,
    updated_at: String,
    tier_pinned: Option<String>,
    tier_pinned_at: Option<String>,
    tier_pin_reason: Option<String>,
    bookmarked_at: Option<String>,
    stage: i64,
    cover: String,
    frame: String,
    ordinal: Option<i64>,
    file: Option<String>,
    vibe: Option<String>,
}

fn read_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<RawWork> {
    Ok(RawWork {
        id: row.get(0)?,
        profile_id: row.get(1)?,
        collection_id: row.get(2)?,
        kind: row.get(3)?,
        title: row.get(4)?,
        status: row.get(5)?,
        status_pinned_at: row.get(6)?,
        meta: row.get(7)?,
        tags: row.get(8)?,
        marks: row.get(9)?,
        current_version_id: row.get(10)?,
        position: row.get(11)?,
        created_at: row.get(12)?,
        updated_at: row.get(13)?,
        tier_pinned: row.get(14)?,
        tier_pinned_at: row.get(15)?,
        tier_pin_reason: row.get(16)?,
        bookmarked_at: row.get(17)?,
        // A row written before v0.119 by a path the migration did not see -
        // a space restored from an older copy is migrated first, so this is
        // a belt - still reads as a stop.
        stage: crate::profile::config::normalize_stage(row.get(18)?),
        cover: row.get(19)?,
        frame: row.get(20)?,
        ordinal: row.get(21)?,
        file: row.get(22)?,
        vibe: row.get(23)?,
    })
}

impl RawWork {
    fn into_work(self) -> Result<Work> {
        Ok(Work {
            meta: serde_json::from_str(&self.meta)?,
            tags: serde_json::from_str(&self.tags)?,
            marks: serde_json::from_str(&self.marks)?,
            cover: serde_json::from_str(&self.cover)?,
            frame: serde_json::from_str(&self.frame)?,
            id: self.id,
            profile_id: self.profile_id,
            collection_id: self.collection_id,
            kind: self.kind,
            title: self.title,
            status: self.status,
            status_pinned_at: self.status_pinned_at,
            current_version_id: self.current_version_id,
            position: self.position,
            tier_pinned: self.tier_pinned,
            tier_pinned_at: self.tier_pinned_at,
            tier_pin_reason: self.tier_pin_reason,
            bookmarked_at: self.bookmarked_at,
            stage: self.stage,
            ordinal: self.ordinal,
            file: self.file,
            vibe: Vibe::stored(self.vibe),
            created_at: self.created_at,
            updated_at: self.updated_at,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use serde_json::json;

    /// A workspace with the built-in profiles installed and one active.
    fn song(title: &str) -> NewWork {
        NewWork {
            kind: "song".into(),
            title: title.into(),
            ..NewWork::default()
        }
    }

    #[test]
    fn tags_are_trimmed_emptied_and_deduplicated_in_any_language() {
        let (conn, profile_id) = fixtures::workspace();
        let work = create(&conn, &profile_id, song("Winter road")).unwrap();

        let updated = update(
            &conn,
            &work.id,
            WorkPatch {
                tags: Some(vec![
                    "  winter ".into(),
                    "Winter".into(),
                    "".into(),
                    "   ".into(),
                    "зима".into(),
                    "ЗИМА".into(),
                ]),
                ..WorkPatch::default()
            },
        )
        .unwrap();

        // One "winter" and one "зима": a second spelling of the same word would
        // split the catalogue in half without ever saying so, and case folding
        // has to know Cyrillic for that to hold.
        assert_eq!(updated.tags, vec!["winter".to_owned(), "зима".to_owned()]);
    }

    #[test]
    fn the_first_spelling_of_a_tag_is_the_one_kept() {
        let (conn, profile_id) = fixtures::workspace();
        let work = create(&conn, &profile_id, song("Winter road")).unwrap();

        let updated = update(
            &conn,
            &work.id,
            WorkPatch {
                tags: Some(vec!["Winter".into(), "winter".into()]),
                ..WorkPatch::default()
            },
        )
        .unwrap();

        // Not lower-cased on the way in: the author's capitalisation is theirs,
        // and folding is for comparing, not for storing.
        assert_eq!(updated.tags, vec!["Winter".to_owned()]);
    }

    #[test]
    fn tags_and_marks_are_separate_lists() {
        let (conn, profile_id) = fixtures::workspace();
        let work = create(&conn, &profile_id, song("Winter road")).unwrap();

        let tagged = update(
            &conn,
            &work.id,
            WorkPatch {
                tags: Some(vec!["winter".into()]),
                marks: Some(vec!["on-fire".into()]),
                ..WorkPatch::default()
            },
        )
        .unwrap();
        assert_eq!(tagged.tags, vec!["winter".to_owned()]);
        assert_eq!(tagged.marks, vec!["on-fire".to_owned()]);

        // Taking the flag off leaves the vocabulary alone: a mark is about this
        // week, a tag is what the work is.
        let cleared = update(
            &conn,
            &work.id,
            WorkPatch {
                marks: Some(Vec::new()),
                ..WorkPatch::default()
            },
        )
        .unwrap();
        assert_eq!(cleared.tags, vec!["winter".to_owned()]);
        assert!(cleared.marks.is_empty());
    }

    #[test]
    fn a_patch_that_names_neither_leaves_both_alone() {
        let (conn, profile_id) = fixtures::workspace();
        let work = create(&conn, &profile_id, song("Winter road")).unwrap();
        update(
            &conn,
            &work.id,
            WorkPatch {
                tags: Some(vec!["winter".into()]),
                marks: Some(vec!["on-fire".into()]),
                ..WorkPatch::default()
            },
        )
        .unwrap();

        let renamed = update(
            &conn,
            &work.id,
            WorkPatch {
                title: Some("Winter road, again".into()),
                ..WorkPatch::default()
            },
        )
        .unwrap();

        assert_eq!(renamed.tags, vec!["winter".to_owned()]);
        assert_eq!(renamed.marks, vec!["on-fire".to_owned()]);
    }

    #[test]
    fn tags_are_counted_across_the_profile_most_used_first() {
        let (conn, profile_id) = fixtures::workspace();
        for (title, tags) in [
            ("One", vec!["winter", "quiet"]),
            ("Two", vec!["winter"]),
            ("Three", vec!["winter", "loud"]),
        ] {
            let work = create(&conn, &profile_id, song(title)).unwrap();
            update(
                &conn,
                &work.id,
                WorkPatch {
                    tags: Some(tags.into_iter().map(str::to_owned).collect()),
                    ..WorkPatch::default()
                },
            )
            .unwrap();
        }

        let counted = tags(&conn, &profile_id).unwrap();
        assert_eq!(counted.first(), Some(&("winter".to_owned(), 3)));
        // The rest sort by name once their counts tie, so the list is stable
        // rather than reordering itself between reads.
        let names: Vec<&str> = counted.iter().map(|(tag, _)| tag.as_str()).collect();
        assert_eq!(names, vec!["winter", "loud", "quiet"]);
    }

    #[test]
    fn create_falls_back_to_the_profiles_first_status() {
        let (conn, profile_id) = fixtures::workspace();

        let work = create(&conn, &profile_id, song("First light")).unwrap();

        assert_eq!(work.status, "draft");
        assert_eq!(work.title, "First light");
        assert!(work.current_version_id.is_none());
    }

    #[test]
    fn create_keeps_meta_as_a_json_object() {
        let (conn, profile_id) = fixtures::workspace();
        let mut new = song("Tempo test");
        new.meta = json!({ "bpm": 128, "key": "Am" }).as_object().cloned();

        let work = create(&conn, &profile_id, new).unwrap();

        assert_eq!(work.meta.get("bpm").unwrap(), &json!(128));
        // Round-trips through the database rather than only through the struct.
        let reloaded = get(&conn, &work.id).unwrap().unwrap();
        assert_eq!(reloaded.meta.get("key").unwrap(), &json!("Am"));
    }

    fn fields(value: Value) -> WorkPatch {
        WorkPatch {
            meta: value.as_object().cloned(),
            ..WorkPatch::default()
        }
    }

    /// A patch of one field changes that field: a value sets it, `null`
    /// removes it, and the fields it does not name stay as they were.
    #[test]
    fn fields_merge_by_key() {
        let (conn, profile_id) = fixtures::workspace();
        let mut new = song("Tempo test");
        new.meta = json!({ "bpm": 128, "key": "Am" }).as_object().cloned();
        let work = create(&conn, &profile_id, new).unwrap();

        let tempo = update(&conn, &work.id, fields(json!({ "bpm": 92 }))).unwrap();
        assert_eq!(
            Value::Object(tempo.meta),
            json!({ "bpm": 92, "key": "Am" }),
            "setting the tempo left the key alone"
        );

        let added = update(&conn, &work.id, fields(json!({ "mood": "dark" }))).unwrap();
        assert_eq!(
            Value::Object(added.meta),
            json!({ "bpm": 92, "key": "Am", "mood": "dark" })
        );

        let removed = update(&conn, &work.id, fields(json!({ "bpm": null }))).unwrap();
        assert_eq!(
            Value::Object(removed.meta),
            json!({ "key": "Am", "mood": "dark" }),
            "null removes the field rather than storing a null"
        );

        let reloaded = get(&conn, &work.id).unwrap().unwrap();
        assert_eq!(
            Value::Object(reloaded.meta),
            json!({ "key": "Am", "mood": "dark" })
        );
    }

    /// An entry logged before v0.82 held the whole object on both sides;
    /// each side is given what only the other names, as a removal. One
    /// written since names the same fields on both sides and is left as is.
    #[test]
    fn a_whole_object_patch_is_spelled_out_as_the_merge_it_meant() {
        let mut after = json!({ "bpm": 92 }).as_object().cloned().unwrap();
        spell_out_removals(&mut after, Some(&json!({ "bpm": 128, "key": "Am" })));
        assert_eq!(Value::Object(after), json!({ "bpm": 92, "key": null }));

        let mut sent = json!({ "bpm": 92 }).as_object().cloned().unwrap();
        spell_out_removals(&mut sent, Some(&json!({ "bpm": 128 })));
        assert_eq!(Value::Object(sent), json!({ "bpm": 92 }));

        let mut lone = json!({ "bpm": 92 }).as_object().cloned().unwrap();
        spell_out_removals(&mut lone, None);
        assert_eq!(Value::Object(lone), json!({ "bpm": 92 }));
    }

    #[test]
    fn works_are_positioned_in_order_of_creation() {
        let (conn, profile_id) = fixtures::workspace();

        let first = create(&conn, &profile_id, song("One")).unwrap();
        let second = create(&conn, &profile_id, song("Two")).unwrap();

        assert_eq!(first.position, 0);
        assert_eq!(second.position, 1);
    }

    /// A frame is written on a kind that plays under one picture, and read
    /// back whole; on any other kind it is refused, and the search finds the
    /// words it holds.
    #[test]
    fn a_frame_is_kept_only_where_a_work_plays_under_one() {
        let (conn, profile_id) = fixtures::workspace();
        let audio = fixtures::work(&conn, &profile_id, "audio", "Harbour lights — audio");
        let written = frame::Frame {
            still: "a lighthouse over wet slate roofs at dusk".into(),
            motion: "the beam turns".into(),
            seconds: 8,
            still_camera: true,
            seamless: false,
            negative: "no people".into(),
            ..frame::Frame::default()
        };

        let kept = update(
            &conn,
            &audio.id,
            WorkPatch {
                frame: Some(written.clone()),
                ..WorkPatch::default()
            },
        )
        .unwrap();
        assert_eq!(kept.frame, written);
        assert_eq!(get(&conn, &audio.id).unwrap().unwrap().frame, written);
        let found = crate::search::works_matching(&conn, &profile_id, "lighthouse").unwrap();
        assert!(found.contains(&audio.id), "the frame's words find the work");

        let song = fixtures::song(&conn, &profile_id, "Harbour lights");
        let refused = update(
            &conn,
            &song.id,
            WorkPatch {
                frame: Some(written),
                ..WorkPatch::default()
            },
        )
        .unwrap_err();
        assert_eq!(refused.refusal().map(|r| r.code), Some("work.noFrame"));
    }

    #[test]
    fn list_filters_by_status_kind_and_title() {
        let (conn, profile_id) = fixtures::workspace();
        create(&conn, &profile_id, song("Winter road")).unwrap();
        let mut clip = song("Winter theme");
        clip.kind = "video".into();
        create(&conn, &profile_id, clip).unwrap();
        let mut released = song("Old release");
        released.status = Some("released".into());
        create(&conn, &profile_id, released).unwrap();

        let all = list(&conn, &profile_id, &WorkFilter::default()).unwrap();
        assert_eq!(all.len(), 3);

        let songs = list(
            &conn,
            &profile_id,
            &WorkFilter {
                kind: Some("song".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(songs.len(), 2);

        let drafts = list(
            &conn,
            &profile_id,
            &WorkFilter {
                status: Some("draft".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(drafts.len(), 2);

        let winter = list(
            &conn,
            &profile_id,
            &WorkFilter {
                search: Some("winter".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(winter.len(), 2, "search is case-insensitive");
    }

    // SQLite's own LIKE would have failed this: it ignores case for ASCII and
    // nothing else, so a Russian title was unfindable unless typed exactly.
    #[test]
    fn search_ignores_case_in_russian_too() {
        let (conn, profile_id) = fixtures::workspace();
        create(&conn, &profile_id, song("Гавань огней")).unwrap();

        for query in ["гавань", "ГАВАНЬ", "огней"] {
            let found = list(
                &conn,
                &profile_id,
                &WorkFilter {
                    search: Some(query.into()),
                    ..Default::default()
                },
            )
            .unwrap();
            assert_eq!(found.len(), 1, "`{query}` should have found the work");
        }
    }

    #[test]
    fn list_is_scoped_to_one_profile() {
        let (conn, profile_id) = fixtures::workspace();
        create(&conn, &profile_id, song("Mine")).unwrap();
        conn.execute(
            "INSERT INTO profile (id, key, name, config, is_active, is_builtin, created_at, updated_at)
             SELECT 'other', 'other', 'Other', config, 0, 0, created_at, updated_at FROM profile LIMIT 1",
            [],
        )
        .unwrap();
        create(&conn, "other", song("Theirs")).unwrap();

        let mine = list(&conn, &profile_id, &WorkFilter::default()).unwrap();

        assert_eq!(mine.len(), 1);
        assert_eq!(mine[0].title, "Mine");
    }

    #[test]
    fn update_touches_only_the_given_fields() {
        let (conn, profile_id) = fixtures::workspace();
        let work = create(&conn, &profile_id, song("Working title")).unwrap();

        let updated = update(
            &conn,
            &work.id,
            WorkPatch {
                title: Some("Final title".into()),
                ..Default::default()
            },
        )
        .unwrap();

        assert_eq!(updated.title, "Final title");
        assert_eq!(updated.status, work.status, "status was not in the patch");
        assert_eq!(updated.kind, work.kind);
    }

    #[test]
    fn update_can_clear_a_nullable_field() {
        let (conn, profile_id) = fixtures::workspace();
        let mut new = song("Grouped");
        conn.execute(
            "INSERT INTO collection (id, profile_id, kind, title, created_at, updated_at)
             VALUES ('c1', ?1, 'album', 'Album', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
            params![profile_id],
        )
        .unwrap();
        new.collection_id = Some("c1".into());
        let work = create(&conn, &profile_id, new).unwrap();
        assert_eq!(work.collection_id.as_deref(), Some("c1"));

        let updated = update(
            &conn,
            &work.id,
            WorkPatch {
                collection_id: Some(None),
                ..Default::default()
            },
        )
        .unwrap();

        assert!(updated.collection_id.is_none());
    }

    #[test]
    fn a_work_that_joins_a_collection_goes_after_its_last_work() {
        let (conn, profile_id) = fixtures::workspace();
        let album = crate::collection::create(
            &conn,
            &profile_id,
            crate::collection::NewCollection {
                kind: "album".into(),
                title: "Album".into(),
                description: None,
                meta: None,
                target_size: None,
                due_on: None,
            },
        )
        .unwrap();
        // Made first, so its place in the order of making is the lowest.
        let late = create(&conn, &profile_id, song("Late")).unwrap();
        let mut inside = song("Inside");
        inside.collection_id = Some(album.id.clone());
        let inside = create(&conn, &profile_id, inside).unwrap();
        let mut second = song("Second");
        second.collection_id = Some(album.id.clone());
        let second = create(&conn, &profile_id, second).unwrap();

        let joined = WorkPatch {
            collection_id: Some(Some(album.id.clone())),
            ..Default::default()
        };
        update(&conn, &late.id, joined.clone()).unwrap();
        // Saying so again is no move: it stays where it went.
        update(&conn, &late.id, joined).unwrap();

        assert_eq!(
            crate::collection::members(&conn, &album.id).unwrap(),
            vec![inside.id, second.id, late.id]
        );
    }

    #[test]
    fn update_of_an_unknown_work_fails() {
        let (conn, _) = fixtures::workspace();

        let result = update(
            &conn,
            "nope",
            WorkPatch {
                title: Some("x".into()),
                ..Default::default()
            },
        );

        assert!(result.is_err());
    }

    #[test]
    fn deleting_a_work_takes_its_notes_with_it() {
        let (conn, profile_id) = fixtures::workspace();
        let work = create(&conn, &profile_id, song("Doomed")).unwrap();
        conn.execute(
            "INSERT INTO note (id, profile_id, work_id, body, created_at, updated_at)
             VALUES ('n1', ?1, ?2, 'a thought', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
            params![profile_id, work.id],
        )
        .unwrap();

        delete(&conn, &work.id).unwrap();

        let notes: i64 = conn
            .query_row("SELECT count(*) FROM note", [], |row| row.get(0))
            .unwrap();
        assert_eq!(notes, 0);
        assert!(get(&conn, &work.id).unwrap().is_none());
    }

    #[test]
    fn a_tier_is_pinned_with_its_reason_and_unpinned_whole() {
        let (conn, profile_id) = fixtures::workspace();
        let id = create(&conn, &profile_id, song("Held")).unwrap().id;

        let held = pin_tier(&conn, &id, "clip", "the label already booked the shoot").unwrap();
        assert_eq!(held.tier_pinned.as_deref(), Some("clip"));
        assert_eq!(
            held.tier_pin_reason.as_deref(),
            Some("the label already booked the shoot")
        );
        assert!(held.tier_pinned_at.is_some());

        let freed = unpin_tier(&conn, &id).unwrap();
        assert_eq!(freed.tier_pinned, None);
        assert_eq!(freed.tier_pinned_at, None);
        assert_eq!(freed.tier_pin_reason, None);
    }

    #[test]
    fn a_pin_needs_a_tier_the_profile_knows_and_a_reason() {
        let (conn, profile_id) = fixtures::workspace();
        let id = create(&conn, &profile_id, song("Held")).unwrap().id;

        let unknown = pin_tier(&conn, &id, "platinum", "because").unwrap_err();
        assert_eq!(unknown.refusal().map(|r| r.code), Some("work.unknownTier"));
        let silent = pin_tier(&conn, &id, "clip", "   ").unwrap_err();
        assert_eq!(
            silent.refusal().map(|r| r.code),
            Some("work.pinNeedsReason")
        );
        assert!(pin_tier(&conn, "nobody", "clip", "why").is_err());
        assert!(unpin_tier(&conn, "nobody").is_err());
    }

    #[test]
    fn a_bookmark_is_set_and_cleared_through_the_patch() {
        let (conn, profile_id) = fixtures::workspace();
        let id = create(&conn, &profile_id, song("Later")).unwrap().id;
        assert_eq!(get(&conn, &id).unwrap().unwrap().bookmarked_at, None);

        let marked = update(
            &conn,
            &id,
            WorkPatch {
                bookmarked: Some(true),
                ..WorkPatch::default()
            },
        )
        .unwrap();
        assert!(marked.bookmarked_at.is_some());

        let cleared = update(
            &conn,
            &id,
            WorkPatch {
                bookmarked: Some(false),
                ..WorkPatch::default()
            },
        )
        .unwrap();
        assert_eq!(cleared.bookmarked_at, None);
    }

    fn vibe(mood: Option<&str>, character: Option<&str>, complexity: Option<&str>) -> Vibe {
        Vibe {
            mood: mood.map(str::to_owned),
            character: character.map(str::to_owned),
            complexity: complexity.map(str::to_owned),
        }
    }

    #[test]
    fn a_vibe_is_said_along_one_two_or_three_lines_and_unsaid_whole() {
        let (conn, profile_id) = fixtures::workspace();
        let song = fixtures::song(&conn, &profile_id, "Tide");
        assert_eq!(song.vibe, None, "nobody has said");
        let set = |said: Option<Vibe>| {
            update(
                &conn,
                &song.id,
                WorkPatch {
                    vibe: Some(said),
                    ..WorkPatch::default()
                },
            )
        };

        // One line said, the others left: kept as said, nothing made up.
        let one = set(Some(vibe(Some("melancholy"), None, None))).unwrap();
        assert_eq!(one.vibe, Some(vibe(Some("melancholy"), None, None)));
        let all = set(Some(vibe(Some("dark"), Some("edgy"), Some("complex")))).unwrap();
        assert_eq!(
            get(&conn, &song.id).unwrap().unwrap().vibe,
            all.vibe,
            "read back as written"
        );
        // A free word under `meta.mood` is the person's and is not this.
        let with_word = update(
            &conn,
            &song.id,
            WorkPatch {
                meta: Some(
                    serde_json::json!({ "mood": "bittersweet, late autumn" })
                        .as_object()
                        .cloned()
                        .unwrap(),
                ),
                ..WorkPatch::default()
            },
        )
        .unwrap();
        assert_eq!(with_word.meta["mood"], "bittersweet, late autumn");
        assert_eq!(with_word.vibe, all.vibe);

        // A word the profile does not have is refused, with the ones it has.
        let refused = set(Some(vibe(Some("sunny"), None, None))).unwrap_err();
        assert_eq!(refused.refusal().map(|r| r.code), Some("work.unknownVibe"));
        assert_eq!(get(&conn, &song.id).unwrap().unwrap().vibe, all.vibe);

        // Nothing said along any line, and nothing at all, are the same: no
        // vibe, kept as an empty column.
        assert_eq!(set(Some(vibe(None, Some("  "), None))).unwrap().vibe, None);
        set(Some(vibe(Some("warm"), None, None))).unwrap();
        assert_eq!(set(None).unwrap().vibe, None);
        let stored: Option<String> = conn
            .query_row(
                "SELECT vibe FROM work WHERE id = ?1",
                params![song.id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(stored, None);
    }

    #[test]
    fn a_work_with_no_vibe_shows_the_one_of_what_it_was_made_from() {
        let (conn, profile_id) = fixtures::workspace();
        let song = fixtures::song(&conn, &profile_id, "Tide");
        let clip = crate::actions::work::derive(&conn, &song.id, "video", None, None, None)
            .unwrap()
            .work;
        let short = crate::actions::work::derive(&conn, &clip.id, "short", None, None, None)
            .unwrap()
            .work;
        let alone = fixtures::song(&conn, &profile_id, "Alone");
        let say = |id: &str, said: Option<Vibe>| {
            update(
                &conn,
                id,
                WorkPatch {
                    vibe: Some(said),
                    ..WorkPatch::default()
                },
            )
            .unwrap();
        };

        assert!(shown_vibes(&conn, &profile_id).unwrap().is_empty());

        say(&song.id, Some(vibe(Some("melancholy"), Some("calm"), None)));
        let shown = shown_vibes(&conn, &profile_id).unwrap();
        assert_eq!(shown[&song.id].from, None, "its own");
        // The clip, and the short cut from the clip, show the song's.
        for made in [&clip.id, &short.id] {
            assert_eq!(shown[made].vibe, shown[&song.id].vibe);
            assert_eq!(shown[made].from.as_deref(), Some("Tide"));
        }
        assert!(
            !shown.contains_key(&alone.id),
            "nothing to take, nothing shown"
        );

        // One said for the clip is the clip's, and the short takes the
        // nearest: the clip's, not the song's.
        say(&clip.id, Some(vibe(Some("joyful"), None, None)));
        let shown = shown_vibes(&conn, &profile_id).unwrap();
        assert_eq!(shown[&clip.id].from, None);
        assert_eq!(shown[&short.id].vibe.mood.as_deref(), Some("joyful"));
        assert_eq!(shown[&short.id].from.as_deref(), Some(clip.title.as_str()));

        // The catalogue's rows carry the same.
        let rows = crate::score::catalogue(&conn, &profile_id).unwrap();
        let row = |id: &str| rows.iter().find(|row| row.work_id == id).unwrap();
        assert_eq!(row(&short.id).vibe, Some(shown[&short.id].clone()));
        assert_eq!(row(&alone.id).vibe, None);

        // Asked for one work alone, the answer is the same (v0.169).
        for id in [&song.id, &clip.id, &short.id, &alone.id] {
            assert_eq!(shown_vibe(&conn, id).unwrap(), shown.get(id).cloned());
        }
        assert_eq!(shown_vibe(&conn, "no-such-work").unwrap(), None);
    }

    #[test]
    fn a_work_starts_at_the_first_stop_and_a_stage_is_kept_on_the_five() {
        let (conn, profile_id) = fixtures::workspace();
        let made = create(
            &conn,
            &profile_id,
            NewWork {
                kind: "song".into(),
                title: "Tide".into(),
                ..NewWork::default()
            },
        )
        .unwrap();
        // Not "nobody has said": a work begins as an idea (FR-03).
        assert_eq!(made.stage, 0);
        let stored: Option<i64> = conn
            .query_row(
                "SELECT stage FROM work WHERE id = ?1",
                params![made.id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(stored, Some(0), "written, not left empty");

        let set = |stage: Option<i64>| {
            update(
                &conn,
                &made.id,
                WorkPatch {
                    stage: Some(stage),
                    ..WorkPatch::default()
                },
            )
            .unwrap()
            .stage
        };
        assert_eq!(set(Some(75)), 75);
        // What an old line of the log holds: a stop of the seven, a number
        // off the dial, and nothing - which was how a stage was taken back.
        assert_eq!(set(Some(67)), 75);
        assert_eq!(set(Some(17)), 25);
        assert_eq!(set(Some(140)), 100);
        assert_eq!(set(None), 0);
    }
}
