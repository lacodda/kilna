//! The trash: deletion moves rows aside instead of destroying them.
//!
//! A deleted row is captured verbatim — column names and values as they were —
//! and put in `deletion`. Restoring inserts it back under the same id, so
//! anything still pointing at it keeps pointing at it.
//!
//! The live tables are left untouched by this: no query anywhere has to filter
//! deleted rows out, because deleted rows are not there. That is the whole
//! reason for a snapshot table rather than a `deleted_at` column.

use rusqlite::types::{Value as SqlValue, ValueRef};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::db::unit::atomically;
use crate::error::{Error, Result};
use crate::minted::Minted;

/// What can be thrown away, and what each kind takes with it.
///
/// The strings are stored in the database and travel to the frontend, so they
/// are part of the format rather than an implementation detail.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum Entity {
    Work,
    Version,
    Score,
    Release,
    Note,
    Collection,
    Scene,
    Cut,
    Comment,
    /// A brick of the style dictionary, with the pictures it was described from.
    Style,
    /// A fact of a card of the canon, with the pictures of it (ADR 0043).
    Fact,
    /// A term of the register of repeats, with the works named as carrying
    /// it (ADR 0044).
    Term,
    /// An idea on a cover's board (ADR 0050).
    Idea,
    /// A shelf of phrases, with what stood on it (ADR 0064).
    Shelf,
    /// A playlist, with the releases that stood in it (ADR 0146).
    Playlist,
    /// A trial on an experiment's board, with its takes (ADR 0061).
    Trial,
    /// A card on a board of a work's conception (ADR 0065).
    Card,
    /// A file taken off what it was attached to - a reference of a style, a
    /// picture of a card, a cover, an attachment (v0.114). Its bytes stay on
    /// disk while the entry is in the trash, as a brick's pictures do.
    File,
    /// A line the person put on the dashboard (v1.9.2).
    FocusNote,
}

impl Entity {
    /// Every kind of thing the trash holds. What a gate iterates rather than
    /// a list of its own that someone has to remember to extend.
    pub const ALL: [Entity; 19] = [
        Entity::Work,
        Entity::Version,
        Entity::Score,
        Entity::Release,
        Entity::Note,
        Entity::Collection,
        Entity::Scene,
        Entity::Cut,
        Entity::Comment,
        Entity::Style,
        Entity::Fact,
        Entity::Term,
        Entity::Idea,
        Entity::Shelf,
        Entity::Playlist,
        Entity::Trial,
        Entity::Card,
        Entity::File,
        Entity::FocusNote,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Work => "work",
            Self::Version => "version",
            Self::Score => "score",
            Self::Release => "release",
            Self::Note => "note",
            Self::Collection => "collection",
            Self::Scene => "scene",
            Self::Cut => "cut",
            Self::Comment => "comment",
            Self::Style => "style",
            Self::Fact => "fact",
            Self::Term => "term",
            Self::Idea => "idea",
            Self::Shelf => "shelf",
            Self::Playlist => "playlist",
            Self::Trial => "trial",
            Self::Card => "card",
            Self::File => "file",
            Self::FocusNote => "focusNote",
        }
    }

    /// The entity a stored name means. Public because the operations log stores
    /// the same names and the replay has to read them back.
    pub fn parse(raw: &str) -> Result<Self> {
        match raw {
            "work" => Ok(Self::Work),
            "version" => Ok(Self::Version),
            "score" => Ok(Self::Score),
            "release" => Ok(Self::Release),
            "note" => Ok(Self::Note),
            "collection" => Ok(Self::Collection),
            "scene" => Ok(Self::Scene),
            "cut" => Ok(Self::Cut),
            "comment" => Ok(Self::Comment),
            "style" => Ok(Self::Style),
            "fact" => Ok(Self::Fact),
            "term" => Ok(Self::Term),
            "idea" => Ok(Self::Idea),
            "shelf" => Ok(Self::Shelf),
            "playlist" => Ok(Self::Playlist),
            "trial" => Ok(Self::Trial),
            "card" => Ok(Self::Card),
            "file" => Ok(Self::File),
            "focusNote" => Ok(Self::FocusNote),
            other => Err(Error::Internal(format!("unknown trash entity `{other}`"))),
        }
    }

    /// The table the entity itself lives in.
    fn table(self) -> &'static str {
        match self {
            Self::Work => "work",
            Self::Version => "work_version",
            Self::Score => "work_score",
            Self::Release => "release",
            Self::Note => "note",
            Self::Collection => "collection",
            Self::Scene => "scene",
            Self::Cut => "cut",
            Self::Comment => "comment",
            Self::Style => "style_brick",
            Self::Fact => "canon_fact",
            Self::Term => "term",
            Self::Idea => "cover_idea",
            Self::Shelf => "shelf",
            Self::Playlist => "playlist",
            Self::Trial => "trial",
            Self::Card => "board_card",
            Self::File => "asset",
            Self::FocusNote => "focus_note",
        }
    }
}

/// One entry in the trash, as the screen shows it.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct Deletion {
    pub id: String,
    pub entity: Entity,
    pub entity_id: String,
    /// What it was: a work's title, a note's opening words.
    pub label: String,
    /// For what is named by the profile's keys rather than by a person - a
    /// draft by its role, a release by its door, a score by its tier - the
    /// keys themselves, for the window to say in the profile's words
    /// (v0.198). The label was written once, at deletion, out of those keys:
    /// "lyrics 13", "short", "Scene 4". Read out of the snapshot, so entries
    /// trashed before this say it in words too.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<Naming>,
    /// Where it came from — the parent work's title, when it had one.
    pub origin: Option<String>,
    /// The work it is, or the work it belonged to: what the screen draws the
    /// entry's cover from, so a version sits beside its song in the song's
    /// colour. `None` for what hangs off no work - a style, a collection, a
    /// note about nothing in particular.
    pub work_id: Option<String>,
    /// `manual`, or the entity that took it down with it.
    pub reason: String,
    pub deleted_at: String,
    /// Whether restoring would work right now. A version whose work is itself in
    /// the trash cannot come back alone.
    pub restorable: bool,
}

/// The keys an entry is named by, when the profile's words name it.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[serde(tag = "type", rename_all = "lowercase")]
#[ts(rename = "DeletionName")]
pub enum Naming {
    /// A draft: its role and revision, and the name a person gave it.
    Version {
        role: String,
        revision: i64,
        label: Option<String>,
    },
    /// A score: the tier it reached and its total.
    Score { tier: Option<String>, total: f64 },
    /// A release: the door it goes out through.
    Release { kind: String },
    /// A scene: its number and the part it plays against.
    Scene {
        position: i64,
        section: Option<String>,
    },
}

/// Tables captured for an entity, parents before children.
///
/// Order matters on the way back: a version cannot be inserted before its work.
/// The same order reversed is not needed on the way out, because the snapshot is
/// taken before anything is removed.
fn cascade(entity: Entity) -> &'static [Capture] {
    match entity {
        // Everything that hangs off a work goes with it, and comes back with it.
        Entity::Work => &[
            Capture {
                table: "work",
                key: "id",
            },
            Capture {
                table: "work_version",
                key: "work_id",
            },
            Capture {
                table: "work_score",
                key: "work_id",
            },
            Capture {
                table: "release",
                key: "work_id",
            },
            Capture {
                table: "note",
                key: "work_id",
            },
            // A card living at the work - the hero of the song - goes with
            // the work, and so does everything the card knows (ADR 0043).
            // Before the assets: a picture of an outfit names its fact.
            Capture {
                table: "canon_fact",
                key: "note_id IN (SELECT id FROM note WHERE work_id = ?)",
            },
            Capture {
                table: "canon_link",
                key: "from_id IN (SELECT id FROM note WHERE work_id = ?)",
            },
            Capture {
                table: "canon_link",
                key: "to_id IN (SELECT id FROM note WHERE work_id = ?)",
            },
            Capture {
                table: "asset",
                key: "work_id",
            },
            Capture {
                table: "asset",
                key: "note_id IN (SELECT id FROM note WHERE work_id = ?)",
            },
            // The storyboard belongs to the work (ADR 0020) and goes with it.
            Capture {
                table: "scene",
                key: "work_id",
            },
            // And what those scenes are about goes with the scenes. Keyed
            // through the board rather than by a column of its own: the row
            // names a scene, and the scenes are the work's.
            Capture {
                table: "scene_note",
                key: "scene_id IN (SELECT id FROM scene WHERE work_id = ?)",
            },
            // And the scenes of other works a hero of this one stood in:
            // the cascade takes those rows down with the card.
            Capture {
                table: "scene_note",
                key: "note_id IN (SELECT id FROM note WHERE work_id = ?)",
            },
            // A link is about two works and cascades from either; the
            // snapshot takes it from both sides, so a video restored gets
            // its song back and a song restored gets its videos back.
            Capture {
                table: "work_link",
                key: "work_id",
            },
            Capture {
                table: "work_link",
                key: "source_id",
            },
            // The stretches of a splice, from both sides for the reason the
            // link gives: a short restored gets its cuts back, and a video
            // restored gets back the marks the shorts made in it.
            Capture {
                table: "cut",
                key: "work_id",
            },
            Capture {
                table: "cut",
                key: "source_id",
            },
            // What the audience said about it. The schema's cascade takes the
            // comments down with the work; captured so they come back with it.
            Capture {
                table: "comment",
                key: "work_id",
            },
            // What was said of it beside another work (v1.39), from both sides
            // for the reason the link gives.
            Capture {
                table: "pairing",
                key: "one_id",
            },
            Capture {
                table: "pairing",
                key: "other_id",
            },
            // What was noted in the margins of its versions, likewise.
            Capture {
                table: "margin_note",
                key: "work_id",
            },
            // The ideas on its cover's board, for the comments' reason.
            Capture {
                table: "cover_idea",
                key: "work_id",
            },
            // The trials on an experiment's board, and the takes they were
            // judged by - the trials first: a take names its trial.
            Capture {
                table: "trial",
                key: "work_id",
            },
            Capture {
                table: "asset",
                key: "trial_id IN (SELECT id FROM trial WHERE work_id = ?)",
            },
            // The takes a plugin offered on it and on its trials (v0.231),
            // after the trials: a take names its trial.
            Capture {
                table: "take",
                key: "work_id",
            },
            // The cards on the boards of its conception, for the comments'
            // reason.
            Capture {
                table: "board_card",
                key: "work_id",
            },
            // The frames of its scenes, after the scenes and the files they
            // join: the cascade took them down with the scenes, and a work
            // restored lost them (v0.219).
            Capture {
                table: "scene_frame",
                key: "scene_id IN (SELECT id FROM scene WHERE work_id = ?)",
            },
            // The terms of the register that named it. The schema's cascade
            // takes the rows down with the work; captured so a song restored
            // carries its images again.
            Capture {
                table: "term_work",
                key: "work_id",
            },
            // The playlists its releases stood in (v0.251): the cascade takes
            // the rows down with the releases.
            Capture {
                table: "playlist_item",
                key: "release_id IN (SELECT id FROM release WHERE work_id = ?)",
            },
        ],
        Entity::Version => &[Capture {
            table: "work_version",
            key: "id",
        }],
        Entity::Score => &[Capture {
            table: "work_score",
            key: "id",
        }],
        Entity::Release => &[
            Capture {
                table: "release",
                key: "id",
            },
            Capture {
                table: "asset",
                key: "release_id",
            },
            // The playlists it stood in (v0.251).
            Capture {
                table: "playlist_item",
                key: "release_id",
            },
        ],
        Entity::Note => &[
            Capture {
                table: "note",
                key: "id",
            },
            // What a scene said this note was in. Captured so a character
            // restored is back in the scenes that named them, rather than
            // coming back as a note nothing points at.
            Capture {
                table: "scene_note",
                key: "note_id",
            },
            // What a card knows, who it stands beside and what it looks like
            // come back with it (ADR 0043). The facts before the pictures: a
            // picture of an outfit names its fact.
            Capture {
                table: "canon_fact",
                key: "note_id",
            },
            Capture {
                table: "canon_link",
                key: "from_id",
            },
            Capture {
                table: "canon_link",
                key: "to_id",
            },
            Capture {
                table: "asset",
                key: "note_id",
            },
            // The shelves a phrase stood on: restored, it is back where the
            // owner put it (ADR 0064).
            Capture {
                table: "shelf_note",
                key: "note_id",
            },
        ],
        // A fact and the pictures of it: an outfit is recognised by them.
        Entity::Fact => &[
            Capture {
                table: "canon_fact",
                key: "id",
            },
            Capture {
                table: "asset",
                key: "canon_fact_id",
            },
        ],
        Entity::Scene => &[
            Capture {
                table: "scene",
                key: "id",
            },
            Capture {
                table: "scene_note",
                key: "scene_id",
            },
            // Its frames: the schema's cascade takes the rows down with the
            // scene, and their files stay among the work's - captured so a
            // scene restored has its pictures and clips again (v0.219).
            Capture {
                table: "scene_frame",
                key: "scene_id",
            },
        ],
        // A term and the works named as carrying it: a meaning is known by
        // them, so they come back with it.
        Entity::Term => &[
            Capture {
                table: "term",
                key: "id",
            },
            Capture {
                table: "term_work",
                key: "term_id",
            },
        ],
        // A shelf and what stood on it; the phrases themselves stay among the
        // phrases (ADR 0064).
        Entity::Shelf => &[
            Capture {
                table: "shelf",
                key: "id",
            },
            Capture {
                table: "shelf_note",
                key: "shelf_id",
            },
        ],
        // A playlist and what stood in it; the releases themselves stay where
        // they are (ADR 0146).
        Entity::Playlist => &[
            Capture {
                table: "playlist",
                key: "id",
            },
            Capture {
                table: "playlist_item",
                key: "playlist_id",
            },
        ],
        // A stretch of a splice is one row and hangs nothing off itself.
        Entity::Cut => &[Capture {
            table: "cut",
            key: "id",
        }],
        // A comment is one row and hangs nothing off itself.
        Entity::Comment => &[Capture {
            table: "comment",
            key: "id",
        }],
        // So is an idea on a cover's board.
        Entity::Idea => &[Capture {
            table: "cover_idea",
            key: "id",
        }],
        // And a line of the dashboard.
        Entity::FocusNote => &[Capture {
            table: "focus_note",
            key: "id",
        }],
        // And a card on a board of a conception.
        Entity::Card => &[Capture {
            table: "board_card",
            key: "id",
        }],
        // A file by itself: the row that names it. The bytes stay where
        // they are until the entry is purged (`forget_files`). A frame of a
        // scene is a file too, and its place on the scene - which and where
        // among the others, chosen or not - comes back with it (v0.219).
        Entity::File => &[
            Capture {
                table: "asset",
                key: "id",
            },
            Capture {
                table: "scene_frame",
                key: "asset_id",
            },
        ],
        // A trial and the takes it was judged by: they are what it is
        // remembered by, as a brick's pictures are.
        Entity::Trial => &[
            Capture {
                table: "trial",
                key: "id",
            },
            Capture {
                table: "asset",
                key: "trial_id",
            },
            // And the takes a plugin offered on it, with the links it was
            // heard at (v0.231).
            Capture {
                table: "take",
                key: "trial_id",
            },
        ],
        // A brick and the pictures it was described from. The pictures are
        // what the brick is recognised by, so they come back with it; their
        // files stay on disk while the entry is in the trash and go when it
        // is purged (`forget_files`).
        Entity::Style => &[
            Capture {
                table: "style_brick",
                key: "id",
            },
            Capture {
                table: "asset",
                key: "style_brick_id",
            },
        ],
        // Works are not deleted with a collection — they are only let go of. The
        // membership they lose is captured separately, under `members`.
        Entity::Collection => &[Capture {
            table: "collection",
            key: "id",
        }],
    }
}

/// Snapshot key holding the ids of works that belonged to a deleted collection.
///
/// Membership is a column on `work`, not a row of its own, so the generic
/// capture cannot see it: deleting a collection sets those columns to NULL and
/// the link is gone. Restoring puts each id back, skipping works that have since
/// been moved elsewhere or deleted.
const MEMBERS: &str = "members";

/// Snapshot key holding what the trials going to the trash became: the
/// versions and the bricks outside the entry that remember one (ADR 0061).
///
/// The memory is a column of theirs, set to nothing when the trial goes, so
/// the generic capture cannot see it. Restoring points each back at its
/// trial, unless it has since been pointed somewhere, or is gone.
const SPENT: &str = "spent";

/// Snapshot key saying the version was its work's current one, and which
/// version took its place: `{ "by": id or null }` (v0.232).
///
/// Being current is a column of the work, so the generic capture cannot see
/// it. Deleting the current text left its work standing on nothing, and a
/// restore brought the text back without its place.
const STOOD: &str = "stood";

/// The tables a harvest is remembered in, by the column naming the trial.
const SPENT_IN: [&str; 2] = ["work_version", "style_brick"];

/// Columns that name another row only to say where this one came from - its
/// parent, the trial it was taken from, the version it reworks - and are set
/// to nothing when that row goes (`ON DELETE SET NULL`). A row restored while
/// the one it names is still gone comes back naming nothing, rather than
/// failing on the foreign key; one that comes back in the same entry is named
/// again once both are in.
const SOFT: [(&str, &str, &str); 7] = [
    ("work_version", "parent_version_id", "work_version"),
    ("work_version", "trial_id", "trial"),
    ("style_brick", "trial_id", "trial"),
    ("trial", "parent_id", "trial"),
    ("trial", "source_version_id", "work_version"),
    ("cover_idea", "from_work_id", "work"),
    // A card of a work restored after the entry of the library it linked to
    // was deleted (ADR 0066): an entry a live card links to is never deleted.
    ("board_card", "note_id", "note"),
];

/// One table to snapshot, and the column that ties it to the entity being
/// deleted.
struct Capture {
    table: &'static str,
    /// The column the row is found by — or, where the tie is indirect, a
    /// whole condition naming the value once as `?`. A work's scenes are
    /// found by `work_id`; what those scenes are *about* is found through
    /// the board, because the row names a scene and not the work.
    key: &'static str,
}

impl Capture {
    /// The `WHERE` clause this capture reads and deletes by.
    fn condition(&self) -> String {
        if self.key.contains('?') {
            self.key.to_owned()
        } else {
            format!("{} = ?", self.key)
        }
    }
}

/// Delete an entity, keeping a snapshot of it and everything beneath it.
///
/// Returns the id of the trash entry, which is what an undo needs.
pub fn discard(conn: &Connection, entity: Entity, id: &str) -> Result<String> {
    discard_minted(conn, entity, id, Minted::fresh())
}

/// Move an entity to the trash with the entry's id and moment already decided.
///
/// The seam a replay comes back through: a restore names the trash entry by id,
/// so a rebuilt workspace has to bury the row under the same one. See ADR 0014.
///
/// One unit: the snapshot and the deletion land together, alone or inside the
/// gesture that discards - see [`crate::db::unit`].
pub fn discard_minted(
    conn: &Connection,
    entity: Entity,
    id: &str,
    minted: Minted,
) -> Result<String> {
    // A work's folder, found while the work still is. One that holds
    // nothing goes with the work (FR-04): it was made by opening it, and an
    // undo of the work's making should not leave it behind. One that holds a
    // file is never touched while it does - but the entry remembers where it
    // is, so that once the person has emptied it by hand a purge takes the
    // empty shell away (see `forget_folders`). Found by the work's template
    // it could not be: by then the work is no more than a snapshot.
    let folder = (entity == Entity::Work)
        .then(|| crate::folder::standing(conn, id))
        .flatten();
    let entry = atomically(conn, |tx| discard_in(tx, entity, id, &minted))?;
    if let Some(folder) = folder
        && !crate::folder::remove_if_empty(&folder)
    {
        conn.execute(
            "UPDATE deletion SET folder = ?2 WHERE id = ?1",
            params![entry, folder.to_string_lossy()],
        )?;
    }
    Ok(entry)
}

/// The body of a discard: the snapshot, the entry and the deletion.
fn discard_in(tx: &Connection, entity: Entity, id: &str, minted: &Minted) -> Result<String> {
    // An entry of the library a board still links to stays: its cards would
    // say what they are to a work of culture nobody could name (ADR 0066).
    if entity == Entity::Note {
        crate::library::refuse_while_linked(tx, id)?;
    }
    let (label, origin, profile_id) = describe(tx, entity, id)?;

    // Snapshot first, delete second: the rows have to be read while they exist.
    let mut snapshot = Map::new();
    for capture in cascade(entity) {
        let rows = read_rows(tx, capture.table, &capture.condition(), id)?;
        if rows.is_empty() {
            continue;
        }
        // A table captured from two sides lands under one key: the snapshot
        // is by table, and a restore reads it by table. A row both sides
        // reach - a scene of the work about the work's own hero - is kept
        // once, or the restore would insert it twice.
        match snapshot.get_mut(capture.table) {
            Some(Value::Array(existing)) => {
                for row in rows {
                    let id = row.get("id").cloned();
                    if id.is_none() || !existing.iter().any(|kept| kept.get("id") == id.as_ref()) {
                        existing.push(row);
                    }
                }
            }
            _ => {
                snapshot.insert(capture.table.to_owned(), Value::Array(rows));
            }
        }
    }

    // The row itself must have been there; the cascade tables may legitimately
    // be empty.
    if !snapshot.contains_key(entity.table()) {
        return Err(Error::not_found(entity_label(entity), id));
    }

    if entity == Entity::Collection {
        snapshot.insert(MEMBERS.to_owned(), Value::Array(members(tx, id)?));
    }
    let trials: Vec<String> = match snapshot.get("trial") {
        Some(Value::Array(rows)) => rows
            .iter()
            .filter_map(|row| row.get("id").and_then(Value::as_str).map(str::to_owned))
            .collect(),
        _ => Vec::new(),
    };
    if !trials.is_empty() {
        let spent = spent(tx, &trials, &snapshot)?;
        if !spent.is_empty() {
            snapshot.insert(SPENT.to_owned(), Value::Array(spent));
        }
    }

    let stood_on = match entity {
        Entity::Version => succeed_version(tx, id)?,
        _ => None,
    };
    if let Some((_, by)) = &stood_on {
        snapshot.insert(STOOD.to_owned(), serde_json::json!({ "by": by }));
    }

    let deletion_id = minted.id().to_owned();
    tx.execute(
        "INSERT INTO deletion (id, profile_id, entity, entity_id, label, origin, reason, snapshot, deleted_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'manual', ?7, ?8)",
        params![
            deletion_id,
            profile_id,
            entity.as_str(),
            id,
            label,
            origin,
            Value::Object(snapshot).to_string(),
            minted.at(),
        ],
    )?;

    // One delete; the schema's ON DELETE CASCADE takes the rest, exactly as it
    // did before the trash existed.
    tx.execute(
        &format!("DELETE FROM {} WHERE id = ?1", entity.table()),
        params![id],
    )?;
    if let Some((work_id, Some(by))) = &stood_on {
        crate::work::version::stand_on_at(tx, work_id, by, minted.at())?;
    }

    Ok(deletion_id)
}

/// The work a version is the current text of, and the version that takes its
/// place: the newest one left in the same role. `None` when the work stands on
/// another version, which the deletion does not touch.
fn succeed_version(tx: &Connection, id: &str) -> Result<Option<(String, Option<String>)>> {
    let current: Option<(String, String)> = tx
        .query_row(
            "SELECT w.id, v.role FROM work w JOIN work_version v ON v.id = w.current_version_id
              WHERE v.id = ?1",
            params![id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let Some((work_id, role)) = current else {
        return Ok(None);
    };
    let by = tx
        .query_row(
            "SELECT id FROM work_version WHERE work_id = ?1 AND role = ?2 AND id <> ?3
              ORDER BY revision DESC LIMIT 1",
            params![work_id, role, id],
            |row| row.get(0),
        )
        .optional()?;
    Ok(Some((work_id, by)))
}

/// Move several rows to the trash at once: a gesture that made several rows
/// is taken back as one gesture - the works of a batch, the frame a board was
/// built with - so the undo has one operation to write and the trash one
/// moment to group by.
///
/// Each still gets its own trash entry - an entry snapshots one entity, so
/// each stays separately restorable. Returns `(id, entry)` for every row
/// actually discarded, in the order given, and what could not be discarded
/// with the reason: one row failing (already gone, most likely) does not take
/// the others with it, and its half-written snapshot is rolled back alone.
pub fn discard_batch(
    conn: &Connection,
    entity: Entity,
    ids: &[String],
    minted_ids: &[Minted],
) -> Result<Discarded> {
    atomically(conn, |tx| {
        let mut discarded = Discarded::default();
        for (id, minted) in ids.iter().zip(minted_ids) {
            match discard_minted(tx, entity, id, minted.clone()) {
                Ok(entry_id) => discarded.done.push((id.clone(), entry_id)),
                Err(cause) => discarded.failed.push((id.clone(), cause)),
            }
        }
        Ok(discarded)
    })
}

/// What a batch discard did.
#[derive(Debug, Default)]
pub struct Discarded {
    /// `(id, trash entry)` for every row that went.
    pub done: Vec<(String, String)>,
    /// Every row that stayed, and why.
    pub failed: Vec<(String, Error)>,
}

/// Put a trashed entity back and forget the entry, as one unit - a restore
/// that failed halfway would leave rows back that the entry still claims.
pub fn restore(conn: &Connection, deletion_id: &str) -> Result<()> {
    atomically(conn, |tx| restore_in(tx, deletion_id))
}

/// The body of [`restore`].
fn restore_in(tx: &Connection, deletion_id: &str) -> Result<()> {
    let (entity, entity_id, snapshot): (String, String, String) = tx
        .query_row(
            "SELECT entity, entity_id, snapshot FROM deletion WHERE id = ?1",
            params![deletion_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?
        .ok_or_else(|| Error::not_found("deletion", deletion_id))?;

    let entity = Entity::parse(&entity)?;
    let snapshot: Map<String, Value> = serde_json::from_str(&snapshot)?;

    // Refuse rather than resurrect an orphan: if the work a version belongs to
    // is itself in the trash, the version has nowhere to go, and inserting it
    // would fail on a foreign key half-way through anyway.
    if let Some(missing) = missing_parent(tx, entity, &snapshot)? {
        return Err(Error::NotRestorable(missing));
    }

    let mut restored: std::collections::HashSet<&str> = std::collections::HashSet::new();
    // What a row named that is not back yet: named again once everything is.
    let mut renamed: Vec<(&str, &str, &str, String, Value)> = Vec::new();
    for capture in cascade(entity) {
        // A table captured from two sides was snapshotted once; it is put
        // back once.
        if !restored.insert(capture.table) {
            continue;
        }
        let Some(Value::Array(rows)) = snapshot.get(capture.table) else {
            continue;
        };
        for row in rows {
            let Value::Object(row) = row else {
                return Err(Error::Internal("a trashed row is not an object".into()));
            };
            // A link is about two works. One restored while the other is
            // still gone has nothing to point at, and inserting it would fail
            // on the foreign key; it is handed to the entry holding the other
            // work, and comes back with that one.
            if capture.table == "work_link" && !link_has_both_sides(tx, row)? {
                hand_over(
                    tx,
                    "work_link",
                    row,
                    [("work_id", "work"), ("source_id", "work")],
                )?;
                continue;
            }
            // And an answer about two works, which there may be several of: it
            // is not one of the `PAIRS` below, that are kept once.
            if capture.table == "pairing"
                && !(alive(tx, "work", row.get("one_id"))?
                    && alive(tx, "work", row.get("other_id"))?)
            {
                hand_over(
                    tx,
                    "pairing",
                    row,
                    [("one_id", "work"), ("other_id", "work")],
                )?;
                continue;
            }
            // The same for a relation between two cards, and for a scene
            // naming a card: each has two ends.
            if capture.table == "canon_link" && !relation_can_return(tx, row)? {
                hand_over(
                    tx,
                    "canon_link",
                    row,
                    [("from_id", "note"), ("to_id", "note")],
                )?;
                continue;
            }
            if capture.table == "scene_note"
                && !(alive(tx, "scene", row.get("scene_id"))?
                    && alive(tx, "note", row.get("note_id"))?)
            {
                hand_over(
                    tx,
                    "scene_note",
                    row,
                    [("scene_id", "scene"), ("note_id", "note")],
                )?;
                continue;
            }
            // And for a row that says one thing stands in another: what is put
            // back while its other end is in the trash goes with that end, and
            // one that stands there again already is not stood there twice.
            if let Some((_, ends)) = PAIRS.iter().find(|(table, _)| *table == capture.table) {
                if !(alive(tx, ends[0].1, row.get(ends[0].0))?
                    && alive(tx, ends[1].1, row.get(ends[1].0))?)
                {
                    hand_over(tx, capture.table, row, *ends)?;
                    continue;
                }
                if paired(tx, capture.table, *ends, row)? {
                    continue;
                }
            }
            // And for a frame: a scene's place for a file. A frame put back
            // while its scene is still in the trash goes with the scene, and
            // one whose file is goes with the file (v0.219).
            if capture.table == "scene_frame"
                && !(alive(tx, "scene", row.get("scene_id"))?
                    && alive(tx, "asset", row.get("asset_id"))?)
            {
                hand_over(
                    tx,
                    "scene_frame",
                    row,
                    [("scene_id", "scene"), ("asset_id", "asset")],
                )?;
                continue;
            }
            let mut row = row.clone();
            // A frame chosen when it went, while another of its kind was
            // chosen since: the scene keeps the one chosen now, and this one
            // comes back a candidate (v0.219).
            if capture.table == "scene_frame"
                && row.get("is_selected").and_then(Value::as_i64) == Some(1)
                && chosen_since(tx, &row)?
            {
                row.insert("is_selected".into(), Value::from(0));
            }
            for (table, column, target) in SOFT {
                if table != capture.table {
                    continue;
                }
                let named = row.get(column).cloned().unwrap_or(Value::Null);
                if named.is_string() && !alive(tx, target, Some(&named))? {
                    let id = row
                        .get("id")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned();
                    renamed.push((table, column, target, id, named));
                    row.insert(column.to_owned(), Value::Null);
                }
            }
            // A main version thrown away and brought back while another was
            // made main meanwhile comes back as one of the role's versions: a
            // restore returns the version, it does not overrule the choice
            // taken since - and the schema allows one main per role.
            if capture.table == "work_version"
                && row.get("is_main").and_then(Value::as_i64) == Some(1)
                && another_main(tx, &row)?
            {
                row.insert("is_main".to_owned(), Value::from(0));
            }
            insert_row(tx, capture.table, &row)?;
        }
    }

    if let Some(Value::Array(rows)) = snapshot.get("release") {
        for row in rows {
            stand_by_words(tx, row)?;
        }
    }

    for (table, column, target, id, named) in renamed {
        if alive(tx, target, Some(&named))? {
            // `table` and `column` come from `SOFT`, never from input.
            tx.execute(
                &format!("UPDATE {table} SET {column} = ?1 WHERE id = ?2 AND {column} IS NULL"),
                params![json_to_sql(&named)?, id],
            )?;
        }
    }

    if let Some(Value::Array(spent)) = snapshot.get(SPENT) {
        for entry in spent {
            let (Some(table), Some(id), Some(trial)) = (
                entry.get("table").and_then(Value::as_str),
                entry.get("id").and_then(Value::as_str),
                entry.get("trial_id").and_then(Value::as_str),
            ) else {
                continue;
            };
            if !SPENT_IN.contains(&table) {
                continue;
            }
            // `table` is one of `SPENT_IN`, checked just above.
            tx.execute(
                &format!(
                    "UPDATE {table} SET trial_id = ?1 WHERE id = ?2 AND trial_id IS NULL
                       AND EXISTS (SELECT 1 FROM trial WHERE id = ?1)"
                ),
                params![trial, id],
            )?;
        }
    }

    // The current text back in its place, unless the person has stood the work
    // on another version since: only the one that took its place gives way.
    if let Some(stood) = snapshot.get(STOOD) {
        let by = stood.get("by").and_then(Value::as_str);
        tx.execute(
            "UPDATE work SET current_version_id = ?1
              WHERE id = (SELECT work_id FROM work_version WHERE id = ?1)
                AND current_version_id IS ?2",
            params![entity_id, by],
        )?;
    }

    if let Some(Value::Array(members)) = snapshot.get(MEMBERS) {
        for member in members {
            let Value::String(work_id) = member else {
                continue;
            };
            // A work that was reassigned or deleted meanwhile keeps whatever it
            // has now: a restore returns the collection, it does not overrule
            // decisions taken since.
            tx.execute(
                "UPDATE work SET collection_id = ?1 WHERE id = ?2 AND collection_id IS NULL",
                params![entity_id, work_id],
            )?;
        }
    }

    tx.execute("DELETE FROM deletion WHERE id = ?1", params![deletion_id])?;

    Ok(())
}

/// The tables whose row says that one thing stands in another, with the
/// column and the table of each end. The schema keeps a pair once.
const PAIRS: [(&str, [(&str, &str); 2]); 3] = [
    ("shelf_note", [("shelf_id", "shelf"), ("note_id", "note")]),
    ("term_work", [("term_id", "term"), ("work_id", "work")]),
    (
        "playlist_item",
        [("playlist_id", "playlist"), ("release_id", "release")],
    ),
];

/// Whether the pair a trashed row names is there again: put in by hand while
/// one of the two was away.
fn paired(
    conn: &Connection,
    table: &str,
    ends: [(&str, &str); 2],
    row: &Map<String, Value>,
) -> Result<bool> {
    let end = |column: &str| row.get(column).and_then(Value::as_str);
    // `table` and the columns come from `PAIRS`, never from input.
    Ok(conn.query_row(
        &format!(
            "SELECT EXISTS (SELECT 1 FROM {table} WHERE {} = ?1 AND {} = ?2)",
            ends[0].0, ends[1].0
        ),
        params![end(ends[0].0), end(ends[1].0)],
        |found| found.get(0),
    )?)
}

/// A release thrown away while its playlists were still names among its words
/// (before v0.251) stands in them again by those names, as the ones that were
/// not in the trash do since the migration.
fn stand_by_words(conn: &Connection, row: &Value) -> Result<()> {
    let text = |key: &str| row.get(key).and_then(Value::as_str);
    let (Some(id), Some(made), Some(words)) = (text("id"), text("created_at"), text("meta")) else {
        return Ok(());
    };
    let mut words: Map<String, Value> = serde_json::from_str(words)?;
    let Some(field) = crate::release_meta::declared(conn, id)?
        .into_iter()
        .find(|field| field.is_playlists() && words.contains_key(&field.key))
    else {
        return Ok(());
    };
    let said = words.remove(&field.key).unwrap_or_default();
    let profile_id: String = conn.query_row(
        "SELECT w.profile_id FROM release r JOIN work w ON w.id = r.work_id WHERE r.id = ?1",
        params![id],
        |found| found.get(0),
    )?;
    crate::playlist::stand_in(conn, &profile_id, &Minted::of(id, made), &said)?;
    conn.execute(
        "UPDATE release SET meta = ?2 WHERE id = ?1",
        params![id, Value::Object(words).to_string()],
    )?;
    Ok(())
}

/// Give a two-ended row that cannot come back yet to the trash entry holding
/// its missing end.
///
/// A link goes into the trash with whichever of its two ends went first, and
/// is gone from the table by the time the second follows. Restoring the first
/// spends its entry; without this the row would be spent with it, and two
/// things deleted one after the other would come back as strangers. Handed
/// over, it comes back with the second.
fn hand_over(
    conn: &Connection,
    table: &str,
    row: &Map<String, Value>,
    ends: [(&str, &str); 2],
) -> Result<()> {
    for (end, parent) in ends {
        let Some(id) = row.get(end).and_then(Value::as_str) else {
            continue;
        };
        if alive(conn, parent, row.get(end))? {
            continue;
        }
        let holder: Option<(String, String)> = conn
            .query_row(
                &format!(
                    "SELECT d.id, d.snapshot FROM deletion d, json_each(d.snapshot, '$.{parent}') r
                      WHERE json_extract(r.value, '$.id') = ?1
                      ORDER BY d.deleted_at DESC, d.rowid DESC LIMIT 1"
                ),
                params![id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((holder_id, snapshot)) = holder else {
            continue;
        };
        let mut snapshot: Map<String, Value> = serde_json::from_str(&snapshot)?;
        let rows = snapshot
            .entry(table.to_owned())
            .or_insert_with(|| Value::Array(Vec::new()));
        if let Value::Array(rows) = rows
            && !rows.iter().any(|kept| kept.get("id") == row.get("id"))
        {
            rows.push(Value::Object(row.clone()));
        }
        conn.execute(
            "UPDATE deletion SET snapshot = ?2 WHERE id = ?1",
            params![holder_id, Value::Object(snapshot).to_string()],
        )?;
        return Ok(());
    }
    Ok(())
}

/// Whether a trashed relation can be put back: both its cards are here, and
/// neither it nor another relation of the same pair already is.
fn relation_can_return(conn: &Connection, row: &Map<String, Value>) -> Result<bool> {
    if !(alive(conn, "note", row.get("from_id"))? && alive(conn, "note", row.get("to_id"))?) {
        return Ok(false);
    }
    if alive(conn, "canon_link", row.get("id"))? {
        return Ok(false);
    }
    let (Some(from), Some(to)) = (
        row.get("from_id").and_then(Value::as_str),
        row.get("to_id").and_then(Value::as_str),
    ) else {
        return Ok(false);
    };
    Ok(crate::canon::link::between(conn, from, to)?.is_none())
}

/// Whether the row a trashed row names is there to be named. `table` comes
/// from the fixed checks above, never from input.
/// Whether the scene of a frame being put back has a frame of its kind
/// chosen now.
fn chosen_since(conn: &Connection, frame: &Map<String, Value>) -> Result<bool> {
    let (Some(scene), Some(kind)) = (
        frame.get("scene_id").and_then(Value::as_str),
        frame.get("kind").and_then(Value::as_str),
    ) else {
        return Ok(false);
    };
    Ok(conn
        .query_row(
            "SELECT 1 FROM scene_frame WHERE scene_id = ?1 AND kind = ?2 AND is_selected = 1",
            params![scene, kind],
            |_| Ok(true),
        )
        .optional()?
        .unwrap_or(false))
}

fn alive(conn: &Connection, table: &str, id: Option<&Value>) -> Result<bool> {
    let Some(id) = id.and_then(Value::as_str) else {
        return Ok(false);
    };
    Ok(conn
        .query_row(
            &format!("SELECT 1 FROM {table} WHERE id = ?1"),
            params![id],
            |_| Ok(true),
        )
        .optional()?
        .unwrap_or(false))
}

/// Whether the role a trashed version is of has another main version now.
fn another_main(conn: &Connection, row: &Map<String, Value>) -> Result<bool> {
    let (Some(work_id), Some(role)) = (
        row.get("work_id").and_then(Value::as_str),
        row.get("role").and_then(Value::as_str),
    ) else {
        return Ok(false);
    };
    Ok(conn
        .query_row(
            "SELECT 1 FROM work_version WHERE work_id = ?1 AND role = ?2 AND is_main = 1",
            params![work_id, role],
            |_| Ok(true),
        )
        .optional()?
        .unwrap_or(false))
}

/// Whether both works a trashed link joins are alive.
fn link_has_both_sides(conn: &Connection, row: &Map<String, Value>) -> Result<bool> {
    for side in ["work_id", "source_id"] {
        let Some(id) = row.get(side).and_then(Value::as_str) else {
            return Ok(false);
        };
        let alive: bool = conn
            .query_row("SELECT 1 FROM work WHERE id = ?1", params![id], |_| {
                Ok(true)
            })
            .optional()?
            .unwrap_or(false);
        if !alive {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The versions and bricks outside `snapshot` that remember one of `trials`:
/// what the trials became, to be pointed back when they come back.
fn spent(
    conn: &Connection,
    trials: &[String],
    snapshot: &Map<String, Value>,
) -> Result<Vec<Value>> {
    let mut out = Vec::new();
    for table in SPENT_IN {
        let inside: Vec<&Value> = match snapshot.get(table) {
            Some(Value::Array(rows)) => rows.iter().filter_map(|row| row.get("id")).collect(),
            _ => Vec::new(),
        };
        // `table` is one of `SPENT_IN`, never input.
        let mut statement = conn.prepare(&format!("SELECT id FROM {table} WHERE trial_id = ?1"))?;
        for trial in trials {
            let ids = statement
                .query_map(params![trial], |row| row.get::<_, String>(0))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            for id in ids {
                if inside.iter().any(|kept| kept.as_str() == Some(id.as_str())) {
                    continue;
                }
                out.push(serde_json::json!({ "table": table, "id": id, "trial_id": trial }));
            }
        }
    }
    Ok(out)
}

/// Ids of the works currently in a collection.
fn members(conn: &Connection, collection_id: &str) -> Result<Vec<Value>> {
    let mut statement = conn.prepare("SELECT id FROM work WHERE collection_id = ?1")?;
    let rows = statement.query_map(params![collection_id], |row| {
        Ok(Value::String(row.get::<_, String>(0)?))
    })?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

/// Drop one entry for good.
///
/// Purging a work also drops the entries that only made sense underneath it: a
/// version whose work will never come back can never be restored either, and
/// leaving it in the trash is dead weight that only ever grows.
///
/// The files the entries held are removed once the purge is committed - see
/// [`forget_files`].
pub fn purge(conn: &Connection, deletion_id: &str) -> Result<()> {
    atomically(conn, |tx| {
        let (entity, entity_id): (String, String) = tx
            .query_row(
                "SELECT entity, entity_id FROM deletion WHERE id = ?1",
                params![deletion_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?
            .ok_or_else(|| Error::not_found("deletion", deletion_id))?;

        // The files of everything this purge forgets, and the folders, read
        // while the entries that name them are still there.
        let mut files = snapshot_files(tx, "deletion.id = ?1", deletion_id)?;
        let mut folders = entry_folders(tx, "deletion.id = ?1", deletion_id)?;
        tx.execute("DELETE FROM deletion WHERE id = ?1", params![deletion_id])?;

        if Entity::parse(&entity)? == Entity::Work {
            files.extend(snapshot_files(tx, CHILDREN_OF_WORK, &entity_id)?);
            folders.extend(entry_folders(tx, CHILDREN_OF_WORK, &entity_id)?);
            tx.execute(
                &format!("DELETE FROM deletion WHERE {CHILDREN_OF_WORK}"),
                params![entity_id],
            )?;
        }
        // A card purged takes the facts of it waiting in the trash: they
        // could only ever be restored onto it.
        if Entity::parse(&entity)? == Entity::Note {
            files.extend(snapshot_files(tx, CHILDREN_OF_NOTE, &entity_id)?);
            folders.extend(entry_folders(tx, CHILDREN_OF_NOTE, &entity_id)?);
            tx.execute(
                &format!("DELETE FROM deletion WHERE {CHILDREN_OF_NOTE}"),
                params![entity_id],
            )?;
        }

        forget_files(tx, files);
        forget_folders(tx, folders);
        Ok(())
    })
}

/// The entries that hang off a purged card: its facts.
const CHILDREN_OF_NOTE: &str = "deletion.entity = 'fact'
     AND json_extract(deletion.snapshot, '$.canon_fact[0].note_id') = ?1";

/// The entries that hang off a purged work: they could only ever be restored
/// into it, so they go with it. Qualified by table, because it is also read
/// beside `json_each`, whose own columns include an `id`.
const CHILDREN_OF_WORK: &str =
    "deletion.entity IN ('version', 'score', 'release', 'note', 'comment', 'idea', 'trial', 'card')
     AND json_extract(deletion.snapshot, '$.' || (
         CASE deletion.entity
             WHEN 'version' THEN 'work_version'
             WHEN 'score' THEN 'work_score'
             WHEN 'release' THEN 'release'
             WHEN 'comment' THEN 'comment'
             WHEN 'idea' THEN 'cover_idea'
             WHEN 'trial' THEN 'trial'
             WHEN 'card' THEN 'board_card'
             ELSE 'note'
         END
     ) || '[0].work_id') = ?1";

/// Empty the trash for a profile. Returns how many entries went.
pub fn empty(conn: &Connection, profile_id: &str) -> Result<usize> {
    atomically(conn, |tx| {
        let files = snapshot_files(tx, "deletion.profile_id = ?1", profile_id)?;
        let folders = entry_folders(tx, "deletion.profile_id = ?1", profile_id)?;
        let gone = tx.execute(
            "DELETE FROM deletion WHERE profile_id = ?1",
            params![profile_id],
        )?;
        forget_files(tx, files);
        forget_folders(tx, folders);
        Ok(gone)
    })
}

/// The folders some entries remember: a work's folder that held a file when
/// the work was discarded, and so stayed (see [`discard_minted`]).
fn entry_folders(conn: &Connection, condition: &str, value: &str) -> Result<Vec<String>> {
    // `condition` comes from this file, never from input.
    let mut statement = conn.prepare(&format!(
        "SELECT folder FROM deletion WHERE ({condition}) AND folder IS NOT NULL"
    ))?;
    let folders = statement
        .query_map(params![value], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(folders)
}

/// Take away the folders a purge let go of that hold nothing now - emptied
/// by hand while their works waited in the trash - once the purge is
/// committed (FR-04).
///
/// Only [`crate::folder::remove_if_empty`]: a folder with one file anywhere
/// under it stays exactly as it stands, as it did when its work was
/// discarded. After the commit, for the reason [`forget_files`] gives.
fn forget_folders(conn: &Connection, folders: Vec<String>) {
    if folders.is_empty() {
        return;
    }
    crate::db::unit::after_commit(conn, move |_| {
        for folder in &folders {
            crate::folder::remove_if_empty(std::path::Path::new(folder));
        }
    });
}

/// The files the asset rows in some entries' snapshots point at.
///
/// A trashed work, release or style keeps its asset rows in the snapshot and
/// its files on disk, so that a restore puts back a picture rather than a
/// broken link. Those files are what purging has to account for.
fn snapshot_files(conn: &Connection, condition: &str, value: &str) -> Result<Vec<String>> {
    // `condition` comes from this file, never from input.
    let mut statement = conn.prepare(&format!(
        "SELECT json_extract(a.value, '$.path')
         FROM deletion, json_each(deletion.snapshot, '$.asset') AS a
         WHERE {condition}"
    ))?;
    let paths = statement
        .query_map(params![value], |row| row.get::<_, Option<String>>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(paths.into_iter().flatten().collect())
}

/// Remove the files a purge let go of, unless something still names them -
/// once the purge is committed.
///
/// Before this, purging only forgot the snapshot: the pictures of a purged
/// work, release or style stayed in `media/` with nothing pointing at them,
/// for good. A path is kept while a live asset row or another entry of the
/// trash still names it - a cloned video shares its files with the original,
/// and two entries can hold the same picture.
///
/// After the commit, because a file removed for a purge that then rolled back
/// could not be put back. `empty` used to remove them inside its transaction.
fn forget_files(conn: &Connection, paths: Vec<String>) {
    crate::db::unit::after_commit(conn, move |conn| {
        let mut seen = std::collections::BTreeSet::new();
        for path in &paths {
            if !seen.insert(path.as_str()) {
                continue;
            }
            let named: rusqlite::Result<i64> = conn.query_row(
                "SELECT (SELECT COUNT(*) FROM asset WHERE path = ?1)
                      + (SELECT COUNT(*) FROM deletion, json_each(deletion.snapshot, '$.asset') AS a
                         WHERE json_extract(a.value, '$.path') = ?1)",
                params![path],
                |row| row.get(0),
            );
            match named {
                Ok(0) => {}
                Ok(_) => continue,
                Err(cause) => {
                    crate::log::error(
                        "trash",
                        &format!("could not tell whether {path} is still named: {cause}"),
                    );
                    continue;
                }
            }
            // Only kilna's own copy goes: a file in a work's folder, or
            // named where it lay, is the person's (v0.164, FR-04 4.3).
            if !crate::asset::kept_by_kilna(conn, path) {
                continue;
            }
            match std::fs::remove_file(path) {
                // A thing's folder its last file left goes too (v0.258).
                Ok(()) => {
                    if let Ok(media) = crate::state::media_dir_of(conn) {
                        crate::asset::home::prune(&media, std::path::Path::new(path));
                    }
                }
                // Already gone is what was wanted.
                Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => {}
                // Said, not raised: the entry is gone either way, and a file
                // left behind is not a reason to tell a person the purge failed.
                Err(cause) => {
                    crate::log::warn("trash", &format!("could not remove {path}: {cause}"));
                }
            }
        }
    });
}

/// Whether the trash holds the entry `id`.
pub fn entry_exists(conn: &Connection, id: &str) -> Result<bool> {
    Ok(conn
        .query_row("SELECT 1 FROM deletion WHERE id = ?1", params![id], |_| {
            Ok(true)
        })
        .optional()?
        .unwrap_or(false))
}

/// The newest entry that holds the thing `id`, if the trash does.
pub fn entry_of(conn: &Connection, entity: Entity, id: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT id FROM deletion WHERE entity = ?1 AND entity_id = ?2
              ORDER BY deleted_at DESC, rowid DESC LIMIT 1",
            params![entity.as_str(), id],
            |row| row.get(0),
        )
        .optional()?)
}

/// Everything in a profile's trash, newest first.
pub fn list(conn: &Connection, profile_id: &str) -> Result<Vec<Deletion>> {
    let mut statement = conn.prepare(
        "SELECT id, entity, entity_id, label, origin, reason, snapshot, deleted_at
         FROM deletion WHERE profile_id = ?1 ORDER BY deleted_at DESC, rowid DESC",
    )?;

    let rows = statement
        .query_map(params![profile_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, String>(6)?,
                row.get::<_, String>(7)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    rows.into_iter()
        .map(
            |(id, entity, entity_id, label, origin, reason, snapshot, deleted_at)| {
                let entity = Entity::parse(&entity)?;
                let snapshot: Map<String, Value> = serde_json::from_str(&snapshot)?;
                let work_id = match entity {
                    Entity::Work => Some(entity_id.clone()),
                    _ => work_in(entity, &snapshot),
                };
                Ok(Deletion {
                    name: naming_in(entity, &snapshot),
                    restorable: missing_parent(conn, entity, &snapshot)?.is_none(),
                    id,
                    entity,
                    entity_id,
                    label,
                    origin,
                    work_id,
                    reason,
                    deleted_at,
                })
            },
        )
        .collect()
}

/// The work a trashed child belonged to, read out of its snapshot.
///
/// Once the row is deleted the snapshot is the only place that still knows, and
/// the journal needs it to file the entry under the right work. `None` when the
/// entity has no work — a standalone note — or when the entry is not there.
pub fn snapshot_work_id(conn: &Connection, entity: Entity, entity_id: &str) -> Option<String> {
    let snapshot: String = conn
        .query_row(
            "SELECT snapshot FROM deletion
              WHERE entity = ?1 AND entity_id = ?2
              ORDER BY deleted_at DESC, rowid DESC LIMIT 1",
            params![entity.as_str(), entity_id],
            |row| row.get(0),
        )
        .optional()
        .ok()
        .flatten()?;

    let snapshot: Map<String, Value> = serde_json::from_str(&snapshot).ok()?;
    work_in(entity, &snapshot)
}

/// The `work_id` of the row a snapshot captured, when it has one.
fn work_in(entity: Entity, snapshot: &Map<String, Value>) -> Option<String> {
    match snapshot.get(entity.table())?.as_array()?.first()? {
        Value::Object(row) => match row.get("work_id")? {
            Value::String(work_id) => Some(work_id.clone()),
            _ => None,
        },
        _ => None,
    }
}

/// The keys the captured row is named by, for the entities the profile's
/// words name. `None` for the rest, and for a snapshot missing what it needs:
/// the label written at deletion still says something.
fn naming_in(entity: Entity, snapshot: &Map<String, Value>) -> Option<Naming> {
    let Value::Object(row) = snapshot.get(entity.table())?.as_array()?.first()? else {
        return None;
    };
    let text = |key: &str| {
        row.get(key)
            .and_then(Value::as_str)
            .filter(|value| !value.trim().is_empty())
            .map(str::to_owned)
    };
    match entity {
        Entity::Version => Some(Naming::Version {
            role: text("role")?,
            revision: row.get("revision")?.as_i64()?,
            label: text("label"),
        }),
        Entity::Score => Some(Naming::Score {
            tier: text("tier"),
            total: row.get("total")?.as_f64()?,
        }),
        Entity::Release => Some(Naming::Release {
            kind: text("kind")?,
        }),
        Entity::Scene => Some(Naming::Scene {
            position: row.get("position")?.as_i64()?,
            section: text("section"),
        }),
        _ => None,
    }
}

/// The parent an entry needs, if that parent is not there.
///
/// Returns the sentence to refuse with, or `None` when the restore can proceed.
fn missing_parent(
    conn: &Connection,
    entity: Entity,
    snapshot: &Map<String, Value>,
) -> Result<Option<String>> {
    // The column that names the parent, and the table the parent lives in.
    let parents: &[(&str, &str)] = match entity {
        // These stand on their own; the profile they need is checked by the
        // insert itself.
        Entity::Work
        | Entity::Collection
        | Entity::Style
        | Entity::Term
        | Entity::Shelf
        | Entity::Playlist => {
            return Ok(None);
        }
        Entity::Version
        | Entity::Score
        | Entity::Release
        | Entity::Note
        | Entity::Scene
        | Entity::Comment
        | Entity::Idea
        | Entity::Trial
        | Entity::Card
        | Entity::FocusNote => &[("work_id", "work")],
        // A stretch of a splice names two works and needs both: without the
        // short it belongs to nothing, and without the video it is seconds of
        // nowhere. Either being gone is the same refusal.
        Entity::Cut => &[("work_id", "work"), ("source_id", "work")],
        // A fact is a fact of its card.
        Entity::Fact => &[("note_id", "note")],
        // A file hangs on one of these, and goes back to it.
        Entity::File => &[
            ("work_id", "work"),
            ("style_brick_id", "style_brick"),
            ("note_id", "note"),
            ("trial_id", "trial"),
        ],
    };

    let rows = match snapshot.get(entity.table()) {
        Some(Value::Array(rows)) => rows,
        _ => return Ok(None),
    };
    let Some(Value::Object(row)) = rows.first() else {
        return Ok(None);
    };

    for (column, table) in parents {
        // A note or a comment need not belong to a work at all.
        let Some(parent) = row.get(*column).filter(|value| value.is_string()) else {
            continue;
        };
        if !alive(conn, table, Some(parent))? {
            return Ok(Some(if *table == "note" {
                "the card this belonged to is gone — restore it first, or this has nowhere to go"
                    .to_owned()
            } else if *table != "work" {
                "what this was attached to is gone — restore it first, or this has nowhere to go"
                    .to_owned()
            } else {
                "the work this belonged to is gone — restore it first, or this has nowhere to go"
                    .to_owned()
            }));
        }
    }

    Ok(None)
}

/// A one-line name, where it came from, and the profile it belongs to.
fn describe(
    conn: &Connection,
    entity: Entity,
    id: &str,
) -> Result<(String, Option<String>, Option<String>)> {
    // Each entity is named by whatever it has that reads like a name, and placed
    // by its work's title when it hangs off one.
    let found = match entity {
        // Named by what a person called it, or the name it arrived under,
        // and placed by what it was attached to.
        Entity::File => conn
            .query_row(
                "SELECT coalesce(nullif(a.label, ''), a.original_name, 'file'),
                        coalesce(w.title, s.name, n.title), a.profile_id
                   FROM asset a
                   LEFT JOIN work w ON w.id = a.work_id
                   LEFT JOIN style_brick s ON s.id = a.style_brick_id
                   LEFT JOIN note n ON n.id = a.note_id
                  WHERE a.id = ?1",
                params![id],
                describe_row,
            )
            .optional()?,
        Entity::Work => conn
            .query_row(
                "SELECT title, NULL, profile_id FROM work WHERE id = ?1",
                params![id],
                describe_row,
            )
            .optional()?,
        Entity::Version => conn
            .query_row(
                "SELECT coalesce(v.label, v.role || ' ' || v.revision), w.title, w.profile_id
                 FROM work_version v JOIN work w ON w.id = v.work_id WHERE v.id = ?1",
                params![id],
                describe_row,
            )
            .optional()?,
        // Named by what it said, not by when it was said: `scored_at` is an RFC
        // 3339 instant, and a row reading "2026-08-17T20:06:45.0175882Z" tells
        // nobody which score they are about to put back.
        Entity::Score => conn
            .query_row(
                "SELECT coalesce(s.tier || ' · ', '') || cast(round(s.total, 1) AS TEXT),
                        w.title, w.profile_id
                 FROM work_score s JOIN work w ON w.id = s.work_id WHERE s.id = ?1",
                params![id],
                describe_row,
            )
            .optional()?,
        Entity::Release => conn
            .query_row(
                "SELECT r.kind, w.title, w.profile_id
                 FROM release r JOIN work w ON w.id = r.work_id WHERE r.id = ?1",
                params![id],
                describe_row,
            )
            .optional()?,
        Entity::Note => conn
            .query_row(
                "SELECT coalesce(n.title, substr(n.body, 1, 80)), w.title, n.profile_id
                 FROM note n LEFT JOIN work w ON w.id = n.work_id WHERE n.id = ?1",
                params![id],
                describe_row,
            )
            .optional()?,
        // Named by what was said and who said it: "Loved the bridge — @anna".
        Entity::Comment => conn
            .query_row(
                "SELECT substr(c.body, 1, 80) || coalesce(' — ' || nullif(c.author, ''), ''),
                        w.title, c.profile_id
                 FROM comment c LEFT JOIN work w ON w.id = c.work_id WHERE c.id = ?1",
                params![id],
                describe_row,
            )
            .optional()?,
        Entity::Collection => conn
            .query_row(
                "SELECT title, NULL, profile_id FROM collection WHERE id = ?1",
                params![id],
                describe_row,
            )
            .optional()?,
        // Named as the dictionary shows it: by its name, which is unique
        // within its type.
        Entity::Style => conn
            .query_row(
                "SELECT name, NULL, profile_id FROM style_brick WHERE id = ?1",
                params![id],
                describe_row,
            )
            .optional()?,
        // Named by its number and the part it plays against: "Scene 4 · chorus".
        Entity::Scene => conn
            .query_row(
                "SELECT 'Scene ' || s.position || coalesce(' · ' || nullif(s.section, ''), ''),
                        w.title, s.profile_id
                 FROM scene s JOIN work w ON w.id = s.work_id WHERE s.id = ?1",
                params![id],
                describe_row,
            )
            .optional()?,
        // Named by where it was taken from: "Harbour lights 0:48-1:01". The
        // person recognises a stretch by the video and the moment, which is
        // why the source's title is in the name and not only in the origin.
        Entity::Cut => conn
            .query_row(
                "SELECT src.title || ' ' ||
                        cast(cast(c.starts_at / 60 AS INTEGER) AS TEXT) || ':' ||
                        substr('0' || cast(cast(c.starts_at % 60 AS INTEGER) AS TEXT), -2) ||
                        '-' ||
                        cast(cast(c.ends_at / 60 AS INTEGER) AS TEXT) || ':' ||
                        substr('0' || cast(cast(c.ends_at % 60 AS INTEGER) AS TEXT), -2),
                        w.title, c.profile_id
                 FROM cut c JOIN work w ON w.id = c.work_id
                            JOIN work src ON src.id = c.source_id
                 WHERE c.id = ?1",
                params![id],
                describe_row,
            )
            .optional()?,
        // Named by what it says, placed by the work it was tied to.
        Entity::FocusNote => conn
            .query_row(
                "SELECT substr(f.body, 1, 80), w.title, f.profile_id
                 FROM focus_note f LEFT JOIN work w ON w.id = f.work_id WHERE f.id = ?1",
                params![id],
                describe_row,
            )
            .optional()?,
        // Named by its name, as the phrases show it.
        Entity::Shelf => conn
            .query_row(
                "SELECT name, NULL, profile_id FROM shelf WHERE id = ?1",
                params![id],
                describe_row,
            )
            .optional()?,
        // Named by its title, as the platform shows it.
        Entity::Playlist => conn
            .query_row(
                "SELECT title, NULL, profile_id FROM playlist WHERE id = ?1",
                params![id],
                describe_row,
            )
            .optional()?,
        // Named as the register reads it: by its word.
        Entity::Term => conn
            .query_row(
                "SELECT word, NULL, profile_id FROM term WHERE id = ?1",
                params![id],
                describe_row,
            )
            .optional()?,
        // Named by what it says, placed by the card it is a fact of.
        Entity::Fact => conn
            .query_row(
                "SELECT substr(f.body, 1, 80), n.title, f.profile_id
                 FROM canon_fact f JOIN note n ON n.id = f.note_id WHERE f.id = ?1",
                params![id],
                describe_row,
            )
            .optional()?,
        // Named by its headline, or by what it says when it has none, and
        // placed by the publication whose board it was on.
        Entity::Idea => conn
            .query_row(
                "SELECT substr(coalesce(nullif(trim(i.headline), ''),
                                       nullif(trim(json_extract(i.concept, '$.idea')), ''),
                                       i.angle), 1, 80),
                        w.title, i.profile_id
                 FROM cover_idea i JOIN work w ON w.id = i.work_id WHERE i.id = ?1",
                params![id],
                describe_row,
            )
            .optional()?,
        // Named by what it moves, or by its text when it says nothing of
        // that, and placed by the experiment whose board it was on.
        Entity::Trial => conn
            .query_row(
                "SELECT substr(coalesce(nullif(trim(t.angle), ''), t.body), 1, 80),
                        w.title, t.profile_id
                 FROM trial t JOIN work w ON w.id = t.work_id WHERE t.id = ?1",
                params![id],
                describe_row,
            )
            .optional()?,
        // Named by the first of its fields that says anything, and placed by
        // the work whose board it was on.
        Entity::Card => conn
            .query_row(
                "SELECT substr(coalesce((SELECT value FROM json_each(c.fields)
                                         WHERE type = 'text' AND trim(value) <> '' LIMIT 1), ''), 1, 80),
                        w.title, c.profile_id
                 FROM board_card c JOIN work w ON w.id = c.work_id WHERE c.id = ?1",
                params![id],
                describe_row,
            )
            .optional()?,
    };

    found.ok_or_else(|| Error::not_found(entity_label(entity), id))
}

fn describe_row(
    row: &rusqlite::Row<'_>,
) -> rusqlite::Result<(String, Option<String>, Option<String>)> {
    Ok((row.get(0)?, row.get(1)?, row.get(2)?))
}

/// The word used when saying something was not found.
fn entity_label(entity: Entity) -> &'static str {
    match entity {
        Entity::Work => "work",
        Entity::Version => "version",
        Entity::Score => "score",
        Entity::Release => "release",
        Entity::Note => "note",
        Entity::Collection => "collection",
        Entity::Scene => "scene",
        Entity::Cut => "cut",
        Entity::Comment => "comment",
        Entity::Style => "style",
        Entity::Fact => "fact",
        Entity::Term => "term",
        Entity::Idea => "idea",
        Entity::Shelf => "shelf",
        Entity::Playlist => "playlist",
        Entity::Trial => "trial",
        Entity::Card => "card",
        Entity::File => "file",
        Entity::FocusNote => "focus note",
    }
}

/// Read whole rows as JSON objects, keyed by their real column names.
///
/// Reading by name rather than by position means a column added in a later
/// migration lands in the snapshot without this function being told about it.
fn read_rows(conn: &Connection, table: &str, condition: &str, value: &str) -> Result<Vec<Value>> {
    // `table` and `condition` come from the fixed cascade table above, never
    // from input, which is why they can be formatted into the SQL. The
    // condition names the value once, as the single `?` it carries.
    let mut statement = conn.prepare(&format!("SELECT * FROM {table} WHERE {condition}"))?;
    let columns: Vec<String> = statement.column_names().map(str::to_owned).collect();

    let rows = statement.query_map(params![value], |row| {
        let mut object = Map::new();
        for (index, column) in columns.iter().enumerate() {
            object.insert(column.clone(), sql_to_json(row.get_ref(index)?));
        }
        Ok(Value::Object(object))
    })?;

    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

/// Put one snapshotted row back.
fn insert_row(tx: &Connection, table: &str, row: &Map<String, Value>) -> Result<()> {
    let columns: Vec<&String> = row.keys().collect();
    let placeholders: Vec<String> = (1..=columns.len()).map(|n| format!("?{n}")).collect();
    let values: Vec<SqlValue> = columns
        .iter()
        .map(|column| json_to_sql(&row[*column]))
        .collect::<Result<Vec<_>>>()?;

    let sql = format!(
        "INSERT INTO {table} ({}) VALUES ({})",
        columns
            .iter()
            .map(|c| c.as_str())
            .collect::<Vec<_>>()
            .join(", "),
        placeholders.join(", ")
    );

    tx.execute(&sql, rusqlite::params_from_iter(values.iter()))?;
    Ok(())
}

/// A stored value as JSON. The schema is STRICT, so the types are the five
/// SQLite has and nothing else.
fn sql_to_json(value: ValueRef<'_>) -> Value {
    match value {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(number) => Value::from(number),
        ValueRef::Real(number) => Value::from(number),
        ValueRef::Text(bytes) => Value::String(String::from_utf8_lossy(bytes).into_owned()),
        ValueRef::Blob(bytes) => Value::String(String::from_utf8_lossy(bytes).into_owned()),
    }
}

fn json_to_sql(value: &Value) -> Result<SqlValue> {
    Ok(match value {
        Value::Null => SqlValue::Null,
        Value::Bool(flag) => SqlValue::Integer(i64::from(*flag)),
        Value::String(text) => SqlValue::Text(text.clone()),
        Value::Number(number) => match (number.as_i64(), number.as_f64()) {
            (Some(int), _) => SqlValue::Integer(int),
            (None, Some(float)) => SqlValue::Real(float),
            _ => return Err(Error::Internal("a trashed number cannot be stored".into())),
        },
        other => {
            return Err(Error::Internal(format!(
                "a trashed value has an unexpected shape: {other}"
            )));
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collection;
    use crate::fixtures;
    use crate::note::{self, NewNote};
    use crate::work::version::{self, NewVersion};
    use crate::work::{self, NewWork};

    fn song(title: &str) -> NewWork {
        NewWork {
            kind: "song".into(),
            title: title.into(),
            ..NewWork::default()
        }
    }

    fn count(conn: &Connection, table: &str) -> i64 {
        conn.query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
            row.get(0)
        })
        .unwrap()
    }

    #[test]
    fn discarding_a_work_takes_its_children_and_gives_them_all_back() {
        let (conn, profile_id) = fixtures::workspace();
        let work = work::create(&conn, &profile_id, song("Winter road")).unwrap();
        version::create(
            &conn,
            &work.id,
            NewVersion {
                role: "lyrics".into(),
                body: "a first draft".into(),
                label: None,
                meta: None,
                make_current: true,
                parent_version_id: None,
                trial_id: None,
            },
        )
        .unwrap();
        note::create(
            &conn,
            &profile_id,
            NewNote {
                body: "a thought".into(),
                kind: None,
                title: None,
                work_id: Some(work.id.clone()),
                tags: vec![],
                ..Default::default()
            },
        )
        .unwrap();

        // Read back after the version was added: that is the state the trash
        // has to reproduce, not the one `create` returned.
        let before = work::get(&conn, &work.id).unwrap().unwrap();
        assert!(before.current_version_id.is_some());

        let entry = discard(&conn, Entity::Work, &work.id).unwrap();

        assert_eq!(count(&conn, "work"), 0);
        assert_eq!(count(&conn, "work_version"), 0, "the cascade took it");
        assert_eq!(count(&conn, "note"), 0);

        restore(&conn, &entry).unwrap();

        let back = work::get(&conn, &work.id)
            .unwrap()
            .expect("the work is back");
        assert_eq!(back.title, "Winter road");
        assert_eq!(
            back.current_version_id, before.current_version_id,
            "the pointer to the current version survived"
        );
        assert_eq!(count(&conn, "work_version"), 1);
        assert_eq!(count(&conn, "note"), 1);
        assert_eq!(count(&conn, "deletion"), 0, "the entry is spent");
    }

    #[test]
    fn a_restored_row_keeps_its_id_and_its_timestamps() {
        let (conn, profile_id) = fixtures::workspace();
        let work = work::create(&conn, &profile_id, song("Unchanged")).unwrap();

        let entry = discard(&conn, Entity::Work, &work.id).unwrap();
        restore(&conn, &entry).unwrap();

        let back = work::get(&conn, &work.id).unwrap().unwrap();
        assert_eq!(back.id, work.id);
        assert_eq!(back.created_at, work.created_at);
        assert_eq!(
            back.updated_at, work.updated_at,
            "a round trip through the trash is not an edit"
        );
        assert_eq!(back.position, work.position);
    }

    #[test]
    fn a_version_cannot_come_back_while_its_work_is_still_in_the_trash() {
        let (conn, profile_id) = fixtures::workspace();
        let work = work::create(&conn, &profile_id, song("Doomed")).unwrap();
        let draft = version::create(
            &conn,
            &work.id,
            NewVersion {
                role: "lyrics".into(),
                body: "words".into(),
                label: None,
                meta: None,
                make_current: false,
                parent_version_id: None,
                trial_id: None,
            },
        )
        .unwrap();

        let version_entry = discard(&conn, Entity::Version, &draft.id).unwrap();
        let work_entry = discard(&conn, Entity::Work, &work.id).unwrap();

        // The error has to be the one that explains itself, not a foreign-key
        // failure from an insert that was attempted anyway: the difference is
        // invisible to `is_err`, and it is the whole point of the check.
        let refused = restore(&conn, &version_entry).unwrap_err();
        assert!(
            matches!(refused, Error::NotRestorable(_)),
            "an orphan must be refused with a sentence, got: {refused}"
        );

        let listed = list(&conn, &profile_id).unwrap();
        let version_row = listed
            .iter()
            .find(|entry| entry.id == version_entry)
            .unwrap();
        assert!(!version_row.restorable, "and the screen says so beforehand");

        // With the work back, the version can follow.
        restore(&conn, &work_entry).unwrap();
        restore(&conn, &version_entry).unwrap();
        assert_eq!(count(&conn, "work_version"), 1);
    }

    #[test]
    fn the_trash_lists_what_each_entry_was_and_where_it_came_from() {
        let (conn, profile_id) = fixtures::workspace();
        let work = work::create(&conn, &profile_id, song("Winter road")).unwrap();
        let draft = version::create(
            &conn,
            &work.id,
            NewVersion {
                role: "lyrics".into(),
                body: "words".into(),
                label: Some("second attempt".into()),
                meta: None,
                make_current: false,
                parent_version_id: None,
                trial_id: None,
            },
        )
        .unwrap();

        discard(&conn, Entity::Version, &draft.id).unwrap();
        let listed = list(&conn, &profile_id).unwrap();

        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].label, "second attempt");
        assert_eq!(listed[0].origin.as_deref(), Some("Winter road"));
        assert_eq!(listed[0].entity, Entity::Version);
        assert!(listed[0].restorable);
    }

    #[test]
    fn an_entry_names_the_work_its_cover_is_drawn_from() {
        let (conn, profile_id) = fixtures::workspace();
        let work = work::create(&conn, &profile_id, song("Winter road")).unwrap();
        let draft = version::create(
            &conn,
            &work.id,
            NewVersion {
                role: "lyrics".into(),
                body: "words".into(),
                label: None,
                meta: None,
                make_current: false,
                parent_version_id: None,
                trial_id: None,
            },
        )
        .unwrap();

        // The version first and the work after it, so the version outlives
        // its work in the trash: the snapshot is then the only place that
        // still knows which work it was.
        discard(&conn, Entity::Version, &draft.id).unwrap();
        discard(&conn, Entity::Work, &work.id).unwrap();
        let listed = list(&conn, &profile_id).unwrap();

        let works: Vec<Option<&str>> = listed
            .iter()
            .map(|entry| entry.work_id.as_deref())
            .collect();
        assert_eq!(works, [Some(work.id.as_str()), Some(work.id.as_str())]);
    }

    #[test]
    fn a_trashed_score_is_named_by_what_it_said_not_when() {
        let (conn, profile_id) = fixtures::workspace();
        let work = work::create(&conn, &profile_id, song("Winter road")).unwrap();
        let scored = crate::score::create(
            &conn,
            &work.id,
            crate::score::NewScore {
                axes: serde_json::from_value(serde_json::json!({ "hook": 8, "text": 8 }))
                    .expect("axes are an object"),
                version_id: None,
                note: None,
                rater: None,
            },
        )
        .unwrap();

        discard(&conn, Entity::Score, &scored.id).unwrap();
        let label = list(&conn, &profile_id).unwrap()[0].label.clone();

        // The old label was `scored_at`, which reads as
        // `2026-08-17T20:06:45.0175882Z` on the trash screen and in the journal.
        assert!(
            !label.contains('T') || !label.contains('Z'),
            "a score must not be named by its timestamp, got `{label}`"
        );
        assert!(
            label.contains(&format!("{}", (scored.total * 10.0).round() / 10.0)),
            "a score should be named by its total, got `{label}`"
        );
    }

    #[test]
    fn a_version_without_a_label_is_named_by_its_role_and_revision() {
        let (conn, profile_id) = fixtures::workspace();
        let work = work::create(&conn, &profile_id, song("Nameless")).unwrap();
        let draft = version::create(
            &conn,
            &work.id,
            NewVersion {
                role: "lyrics".into(),
                body: "words".into(),
                label: None,
                meta: None,
                make_current: false,
                parent_version_id: None,
                trial_id: None,
            },
        )
        .unwrap();

        discard(&conn, Entity::Version, &draft.id).unwrap();

        let listed = &list(&conn, &profile_id).unwrap()[0];
        assert_eq!(listed.label, "lyrics 1");
        // And by the keys themselves, for the window to say in the
        // profile's words rather than as `lyrics 1` (v0.198).
        assert_eq!(
            listed.name,
            Some(Naming::Version {
                role: "lyrics".into(),
                revision: 1,
                label: None,
            })
        );
    }

    #[test]
    fn a_score_and_a_release_are_named_by_their_keys_for_the_window() {
        let (conn, profile_id) = fixtures::workspace();
        let work = work::create(&conn, &profile_id, song("Keyed")).unwrap();
        let scored = fixtures::score(&conn, &work.id, serde_json::json!({ "hook": 8 }));
        discard(&conn, Entity::Score, &scored.id).unwrap();

        match &list(&conn, &profile_id).unwrap()[0].name {
            Some(Naming::Score { tier, total }) => {
                assert_eq!(tier, &scored.tier);
                assert!((total - scored.total).abs() < 1e-9);
            }
            other => panic!("a score is named by its tier and total, got {other:?}"),
        }

        // What a person wrote names itself: a work has no keys to say.
        discard(&conn, Entity::Work, &work.id).unwrap();
        assert_eq!(list(&conn, &profile_id).unwrap()[0].name, None);
    }

    #[test]
    fn the_trash_is_scoped_to_its_profile() {
        let (conn, profile_id) = fixtures::workspace();
        let mine = work::create(&conn, &profile_id, song("Mine")).unwrap();
        conn.execute(
            "INSERT INTO profile (id, key, name, config, is_active, is_builtin, created_at, updated_at)
             SELECT 'other', 'other', 'Other', config, 0, 0, created_at, updated_at FROM profile LIMIT 1",
            [],
        )
        .unwrap();
        let theirs = work::create(&conn, "other", song("Theirs")).unwrap();

        discard(&conn, Entity::Work, &mine.id).unwrap();
        discard(&conn, Entity::Work, &theirs.id).unwrap();

        let listed = list(&conn, &profile_id).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].label, "Mine");
    }

    #[test]
    fn purge_drops_one_entry_and_empty_drops_the_profiles() {
        let (conn, profile_id) = fixtures::workspace();
        let first = work::create(&conn, &profile_id, song("One")).unwrap();
        let second = work::create(&conn, &profile_id, song("Two")).unwrap();
        let first_entry = discard(&conn, Entity::Work, &first.id).unwrap();
        discard(&conn, Entity::Work, &second.id).unwrap();

        purge(&conn, &first_entry).unwrap();
        assert_eq!(count(&conn, "deletion"), 1);
        assert!(
            restore(&conn, &first_entry).is_err(),
            "a purged entry is gone for good"
        );

        assert_eq!(empty(&conn, &profile_id).unwrap(), 1);
        assert_eq!(count(&conn, "deletion"), 0);
    }

    #[test]
    fn purging_a_work_takes_the_entries_that_needed_it() {
        let (conn, profile_id) = fixtures::workspace();
        let work = work::create(&conn, &profile_id, song("Doomed")).unwrap();
        let draft = version::create(
            &conn,
            &work.id,
            NewVersion {
                role: "lyrics".into(),
                body: "words".into(),
                label: None,
                meta: None,
                make_current: false,
                parent_version_id: None,
                trial_id: None,
            },
        )
        .unwrap();
        let survivor = work::create(&conn, &profile_id, song("Untouched")).unwrap();
        let survivor_note = note::create(
            &conn,
            &profile_id,
            NewNote {
                body: "belongs to the other work".into(),
                kind: None,
                title: None,
                work_id: Some(survivor.id.clone()),
                tags: vec![],
                ..Default::default()
            },
        )
        .unwrap();

        discard(&conn, Entity::Version, &draft.id).unwrap();
        discard(&conn, Entity::Note, &survivor_note.id).unwrap();
        let work_entry = discard(&conn, Entity::Work, &work.id).unwrap();
        assert_eq!(count(&conn, "deletion"), 3);

        purge(&conn, &work_entry).unwrap();

        // The version could never have come back once its work went for good,
        // so it goes too — but the note belonging to a different work stays.
        let left = list(&conn, &profile_id).unwrap();
        assert_eq!(left.len(), 1, "only the unrelated entry survives: {left:?}");
        assert_eq!(left[0].entity, Entity::Note);
        assert!(left[0].restorable);
    }

    #[test]
    fn a_restored_collection_gets_its_works_back() {
        let (conn, profile_id) = fixtures::workspace();
        let album = collection::create(
            &conn,
            &profile_id,
            collection::NewCollection {
                kind: "album".into(),
                title: "First album".into(),
                description: None,
                meta: None,
                target_size: None,
                due_on: None,
            },
        )
        .unwrap();
        let mut grouped = song("Track one");
        grouped.collection_id = Some(album.id.clone());
        let track = work::create(&conn, &profile_id, grouped).unwrap();

        let entry = discard(&conn, Entity::Collection, &album.id).unwrap();

        assert_eq!(count(&conn, "collection"), 0);
        assert!(
            work::get(&conn, &track.id)
                .unwrap()
                .unwrap()
                .collection_id
                .is_none(),
            "the work outlives the collection, unattached"
        );

        restore(&conn, &entry).unwrap();

        assert_eq!(
            work::get(&conn, &track.id).unwrap().unwrap().collection_id,
            Some(album.id),
            "and is put back in it"
        );
    }

    #[test]
    fn restoring_a_collection_does_not_overrule_a_later_move() {
        let (conn, profile_id) = fixtures::workspace();
        let new_collection = |title: &str| collection::NewCollection {
            kind: "album".into(),
            title: title.into(),
            description: None,
            meta: None,
            target_size: None,
            due_on: None,
        };
        let first = collection::create(&conn, &profile_id, new_collection("First")).unwrap();
        let second = collection::create(&conn, &profile_id, new_collection("Second")).unwrap();
        let mut grouped = song("Track one");
        grouped.collection_id = Some(first.id.clone());
        let track = work::create(&conn, &profile_id, grouped).unwrap();

        let entry = discard(&conn, Entity::Collection, &first.id).unwrap();
        // Meanwhile the work found a new home.
        work::update(
            &conn,
            &track.id,
            work::WorkPatch {
                collection_id: Some(Some(second.id.clone())),
                ..Default::default()
            },
        )
        .unwrap();

        restore(&conn, &entry).unwrap();

        assert_eq!(
            work::get(&conn, &track.id).unwrap().unwrap().collection_id,
            Some(second.id),
            "the decision taken since stands"
        );
    }

    #[test]
    fn discarding_something_that_is_not_there_fails() {
        let (conn, _) = fixtures::workspace();

        assert!(discard(&conn, Entity::Work, "nope").is_err());
        assert!(restore(&conn, "nope").is_err());
        assert!(purge(&conn, "nope").is_err());
    }

    #[test]
    fn a_note_without_a_work_survives_the_round_trip() {
        let (conn, profile_id) = fixtures::workspace();
        let note = note::create(
            &conn,
            &profile_id,
            NewNote {
                body: "an idea with no home".into(),
                kind: None,
                title: None,
                work_id: None,
                tags: vec!["idea".into()],
                ..Default::default()
            },
        )
        .unwrap();

        let entry = discard(&conn, Entity::Note, &note.id).unwrap();
        let listed = list(&conn, &profile_id).unwrap();
        assert_eq!(listed[0].label, "an idea with no home");
        assert!(listed[0].origin.is_none());
        assert!(
            listed[0].work_id.is_none(),
            "a note on nothing has no cover to borrow"
        );
        assert!(listed[0].restorable);

        restore(&conn, &entry).unwrap();
        let back = note::get(&conn, &note.id).unwrap().unwrap();
        assert_eq!(back.tags, vec!["idea".to_owned()], "the tags came back too");
    }

    /// A style brick with one reference picture, the picture copied into a
    /// media directory the test owns.
    fn a_style_with_a_reference(
        conn: &Connection,
        profile_id: &str,
        media: &std::path::Path,
    ) -> (crate::style_brick::StyleBrick, crate::asset::Asset) {
        let brick = crate::style_brick::create(
            conn,
            profile_id,
            crate::style_brick::NewStyleBrick {
                type_key: "image-style".into(),
                name: "Cold north".into(),
                description: Some("Grainy monochrome film.".into()),
                hint: None,
                ..crate::style_brick::NewStyleBrick::default()
            },
        )
        .unwrap();
        let outside = tempfile::tempdir().unwrap();
        let source = outside.path().join("north-01.png");
        std::fs::write(&source, b"not really a picture").unwrap();
        let reference = crate::asset::attach(
            conn,
            profile_id,
            media,
            &source,
            crate::asset::NewAsset {
                style_brick_id: Some(brick.id.clone()),
                ..crate::asset::NewAsset::default()
            },
        )
        .unwrap();
        (brick, reference)
    }

    /// Deleting a style used to be a plain DELETE: no entry, no undo, and the
    /// pictures gone with it. It is a trash entity now, and comes back whole.
    #[test]
    fn a_style_goes_to_the_trash_with_its_references_and_comes_back_whole() {
        let (conn, profile_id) = fixtures::workspace();
        let media = tempfile::tempdir().unwrap();
        let (brick, reference) = a_style_with_a_reference(&conn, &profile_id, media.path());

        let entry = discard(&conn, Entity::Style, &brick.id).unwrap();
        assert!(crate::style_brick::get(&conn, &brick.id).unwrap().is_none());
        assert!(crate::asset::get(&conn, &reference.id).unwrap().is_none());
        assert!(
            std::path::Path::new(&reference.path).exists(),
            "the picture stays on disk while its entry can still be restored"
        );

        let listed = list(&conn, &profile_id).unwrap();
        assert_eq!(listed[0].entity, Entity::Style);
        assert_eq!(listed[0].label, "Cold north");
        assert!(listed[0].restorable);

        restore(&conn, &entry).unwrap();
        let back = crate::style_brick::get(&conn, &brick.id).unwrap().unwrap();
        assert_eq!(back.description.as_deref(), Some("Grainy monochrome film."));
        assert_eq!(back.reference_count, 1, "the picture came back with it");

        // The tombstone the delete wrote is marked restored (migration 0028):
        // without it a restored brick still reads as deleted to anything that
        // trusts the tombstones.
        let restored: Option<String> = conn
            .query_row(
                "SELECT restored_at FROM tombstone WHERE entity = 'style_brick' AND entity_id = ?1",
                params![brick.id],
                |row| row.get(0),
            )
            .unwrap();
        assert!(restored.is_some(), "the tombstone knows the brick is back");
    }

    #[test]
    fn purging_a_style_removes_the_pictures_nothing_else_names() {
        let (conn, profile_id) = fixtures::workspace();
        let media = tempfile::tempdir().unwrap();
        let (brick, reference) = a_style_with_a_reference(&conn, &profile_id, media.path());

        let entry = discard(&conn, Entity::Style, &brick.id).unwrap();
        purge(&conn, &entry).unwrap();

        assert!(
            !std::path::Path::new(&reference.path).exists(),
            "a purged style's picture used to stay in media/ for good, named by nothing"
        );
    }

    #[test]
    fn emptying_the_trash_removes_the_pictures_it_held() {
        let (conn, profile_id) = fixtures::workspace();
        let media = tempfile::tempdir().unwrap();
        let (brick, reference) = a_style_with_a_reference(&conn, &profile_id, media.path());

        discard(&conn, Entity::Style, &brick.id).unwrap();
        empty(&conn, &profile_id).unwrap();

        assert!(!std::path::Path::new(&reference.path).exists());
    }

    /// A cloned video hangs its own rows on the same files, so a path can be
    /// named by more than one row. Purging one of them must not take the file
    /// from under the other.
    #[test]
    fn a_purged_picture_that_a_live_row_still_names_stays() {
        let (conn, profile_id) = fixtures::workspace();
        let media = tempfile::tempdir().unwrap();
        let (brick, reference) = a_style_with_a_reference(&conn, &profile_id, media.path());

        let work = work::create(&conn, &profile_id, song("Harbour lights")).unwrap();
        conn.execute(
            "INSERT INTO asset (id, profile_id, work_id, kind, path, created_at)
             VALUES ('shared', ?1, ?2, 'attachment', ?3, '2026-09-24T00:00:00Z')",
            params![profile_id, work.id, reference.path],
        )
        .unwrap();

        let entry = discard(&conn, Entity::Style, &brick.id).unwrap();
        purge(&conn, &entry).unwrap();

        assert!(
            std::path::Path::new(&reference.path).exists(),
            "the work still shows this picture"
        );
    }

    /// A work's folder that held a file when the work went to the trash
    /// stays, and its entry remembers where; emptied by hand while the work
    /// waits, the folder goes when the entry is deleted for good - by a
    /// purge, or by emptying the trash - and one still holding a file does
    /// not (FR-04).
    #[test]
    fn a_folder_emptied_while_its_work_waits_goes_when_the_trash_lets_go() {
        let (conn, profile_id) = fixtures::workspace();
        let dir = tempfile::tempdir().unwrap();
        crate::folder::set_root(
            &conn,
            &profile_id,
            Some(&dir.path().to_string_lossy()),
            "2030-01-01T00:00:00.000Z",
        )
        .unwrap();
        let mut config = crate::profile::config_for(&conn, &profile_id).unwrap();
        for kind in &mut config.work_kinds {
            kind.folder = Some("{kind}s/{id}".into());
        }
        crate::profile::update_config(&conn, &profile_id, &config).unwrap();
        let config = crate::profile::config_for(&conn, &profile_id).unwrap();

        let mut held = Vec::new();
        for title in ["Purged", "Emptied with the trash", "Still holds a take"] {
            let made = work::create(&conn, &profile_id, song(title)).unwrap();
            let folder = std::path::PathBuf::from(
                crate::folder::ensure(&conn, &config, &made)
                    .unwrap()
                    .path
                    .unwrap(),
            );
            std::fs::create_dir_all(folder.join("raw")).unwrap();
            std::fs::write(folder.join("raw").join("take.wav"), b"RIFF").unwrap();
            let entry = discard(&conn, Entity::Work, &made.id).unwrap();
            assert!(folder.is_dir(), "a folder holding a file stays");
            let remembered: Option<String> = conn
                .query_row(
                    "SELECT folder FROM deletion WHERE id = ?1",
                    params![entry],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(
                remembered,
                Some(folder.to_string_lossy().into_owned()),
                "and the entry remembers where it is"
            );
            held.push((entry, folder));
        }
        // Emptied by hand, the first two; the empty `raw/` stays behind, as
        // it does when a person drags the files out.
        for (_, folder) in &held[..2] {
            std::fs::remove_file(folder.join("raw").join("take.wav")).unwrap();
        }

        purge(&conn, &held[0].0).unwrap();
        assert!(!held[0].1.exists(), "an emptied folder goes at the purge");
        assert!(held[1].1.is_dir(), "the purge takes only its own entry's");

        empty(&conn, &profile_id).unwrap();
        assert!(!held[1].1.exists(), "emptying the trash takes it too");
        assert!(
            held[2].1.join("raw").join("take.wav").is_file(),
            "a folder holding a file is never removed"
        );
        assert!(
            dir.path().join("songs").is_dir(),
            "nor anything above a work's folder"
        );
    }
}
