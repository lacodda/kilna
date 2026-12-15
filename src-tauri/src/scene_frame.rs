//! The material drawn for a scene, in order, and the one it is cut from.
//!
//! A generator answers a prompt with four pictures, not one, and choosing
//! between them *is* the work. So a scene keeps them all: four rows, an
//! order, and at most one of them marked as the scene's own.
//!
//! Since 0022 a row also says what it IS — a still, or the video animated
//! from one. The two have the same life, so they share the table and the code
//! rather than one of them getting a twin; what the kind buys is that they are
//! counted, ordered and chosen separately. A scene with its still picked AND
//! its clip picked is the ordinary end state, and the schema says so.
//!
//! A frame points at an asset rather than repeating it. The bytes were
//! already copied into the workspace by `asset` (v0.67) and named by their
//! id there; this table says only whose frame that file is and where it
//! stands. What the schema adds over `scene_note` is what a link never
//! needed — a position, and a mark — and the mark is kept honest by a
//! partial unique index rather than by remembering to check.

use std::path::Path;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::asset::{self, NewAsset};
use crate::error::{Error, Result};
use crate::minted::Minted;

/// What an asset is for when it arrives as a frame of a scene.
///
/// A word of the application, like `cover`: it decides what gets shown where,
/// not what the craft judges.
pub const FRAME: &str = "frame";

/// The same, for the video animated from a still.
pub const VIDEO: &str = "video";

/// The kinds of material a scene holds, in the order the board shows them:
/// the picture is decided first, and the animation comes from it.
pub const KINDS: [&str; 2] = [FRAME, VIDEO];

/// The endings a still arrives as - what a generator hands back, and what the
/// window's picker offers for the stills.
pub const PICTURES: [&str; 6] = ["png", "jpg", "jpeg", "webp", "gif", "avif"];

/// The endings a clip arrives as.
pub const CLIPS: [&str; 4] = ["mp4", "webm", "mov", "m4v"];

/// Refuse a file that is not the material its strip holds.
///
/// Without this a picture dropped on the clips strip was stored as a video and
/// drawn as a broken player for good; the window routes a drop to the strip
/// under the pointer now, but a strip is only ever asked, and the answer is
/// kept here, where every way in - the picker, a drop, a paste - passes.
fn check_material(kind: &str, source: &Path) -> Result<()> {
    let ending = source
        .extension()
        .and_then(|ending| ending.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let (allowed, what): (&[&str], &str) = if kind == VIDEO {
        (&CLIPS, "clip")
    } else {
        (&PICTURES, "picture")
    };
    if allowed.contains(&ending.as_str()) {
        return Ok(());
    }
    Err(Error::refused("frame.badExtension")
        .param("what", what)
        .param("allowed", allowed.join(", "))
        .param("ending", ending))
}

/// Refuse a kind the board has no column for, rather than writing a row
/// nothing will ever read back.
fn check_kind(kind: &str) -> Result<()> {
    if KINDS.contains(&kind) {
        return Ok(());
    }
    Err(Error::refused("frame.badKind").param("kind", kind))
}

/// A picture drawn for a scene, as the board shows it.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
pub struct SceneFrame {
    pub id: String,
    pub scene_id: String,
    pub asset_id: String,
    /// What this is: a still, or the video animated from one.
    pub kind: String,
    /// Its place among the scene's material OF THAT KIND, from 1.
    pub position: i64,
    /// Whether the video is cut from this one.
    pub is_selected: bool,
    /// Where the bytes are — the board draws the picture without a second read.
    pub path: String,
    /// The name the file arrived under: `scene-04-still-v3.png` is what the
    /// person recognises among four near-identical pictures.
    pub original_name: Option<String>,
    pub created_at: String,
}

const SELECT: &str = "SELECT f.id, f.scene_id, f.asset_id, f.kind, f.position, f.is_selected, \
     a.path, a.original_name, f.created_at \
     FROM scene_frame f JOIN asset a ON a.id = f.asset_id";

/// Copy a picture or a clip into the workspace and hang it on a scene.
pub fn attach(
    conn: &Connection,
    media_dir: &Path,
    scene_id: &str,
    kind: &str,
    source: &Path,
) -> Result<SceneFrame> {
    attach_minted(conn, media_dir, scene_id, kind, source, Minted::fresh())
}

/// Copy and hang with the id and moment already decided — the seam a replay
/// comes back through, see ADR 0014.
///
/// The asset is minted from the same moment: one act of the person is one id
/// to replay, and a frame whose asset was minted separately would come back
/// as a frame pointing at nothing.
pub fn attach_minted(
    conn: &Connection,
    media_dir: &Path,
    scene_id: &str,
    kind: &str,
    source: &Path,
    minted: Minted,
) -> Result<SceneFrame> {
    check_kind(kind)?;
    check_material(kind, source)?;
    let scene =
        crate::scene::get(conn, scene_id)?.ok_or_else(|| Error::not_found("scene", scene_id))?;

    let stored = asset::attach_minted(
        conn,
        &scene.profile_id,
        media_dir,
        source,
        NewAsset {
            work_id: Some(scene.work_id.clone()),
            kind: Some(kind.to_owned()),
            ..NewAsset::default()
        },
        minted.clone(),
    )?;

    // It goes last among its OWN kind: the order a person sees is the order
    // the pictures arrived in, until they say otherwise, and a clip arriving
    // must not push the stills along.
    let next = next_position(conn, scene_id, kind)?;
    let frame_id = format!("{}-frame", minted.id());
    conn.execute(
        "INSERT INTO scene_frame (id, profile_id, scene_id, asset_id, kind, position, is_selected, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, ?7)",
        params![
            frame_id,
            scene.profile_id,
            scene_id,
            stored.id,
            kind,
            next,
            minted.at()
        ],
    )?;

    get(conn, &frame_id)?.ok_or_else(|| Error::not_found("scene_frame", &frame_id))
}

/// Hang a picture that arrived as bytes rather than as a file — a paste.
///
/// The clipboard hands the window pixels, not a path, and the window has no
/// business writing to the disk itself: it would need a filesystem plugin and
/// the permissions that come with it, for one picture on its way into a
/// directory this process already owns. So the bytes come here, land in a
/// temporary file, and take exactly the same road as a picked file — one copy
/// path, not two, and nothing to keep in step later.
pub fn attach_bytes(
    conn: &Connection,
    media_dir: &Path,
    scene_id: &str,
    kind: &str,
    bytes: &[u8],
    name: &str,
) -> Result<SceneFrame> {
    let safe = Path::new(name)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "pasted.png".to_owned());

    let holding = tempfile::Builder::new()
        .prefix("kilna-paste-")
        .tempdir()
        .map_err(|cause| Error::Internal(format!("could not hold the pasted picture: {cause}")))?;
    let source = holding.path().join(&safe);
    std::fs::write(&source, bytes)
        .map_err(|cause| Error::Internal(format!("could not write the pasted picture: {cause}")))?;

    attach(conn, media_dir, scene_id, kind, &source)
}

/// Hang a copy of an existing row on another scene, pointing at the same
/// bytes.
///
/// For cloning a board (v0.69). The asset row is the clone's own — it belongs
/// to the clone's work and carries the clone's kind — while `path` is the one
/// already in the workspace: the second attempt reuses the first one's
/// pictures, and copying two hundred files per click would buy nothing but
/// disk. `asset::delete` knows the path may be shared and takes the bytes
/// only with the last row naming them.
///
/// The verdict travels too. A clone of a board that had chosen its stills is
/// a board that has chosen its stills; making the person pick all fifty again
/// would be the copy pretending to be less finished than what it copied.
pub fn hang_existing(
    conn: &Connection,
    scene_id: &str,
    source: &SceneFrame,
    profile_id: &str,
    work_id: &str,
    minted: Minted,
) -> Result<SceneFrame> {
    check_kind(&source.kind)?;
    let asset_id = format!("{}-asset", minted.id());
    conn.execute(
        "INSERT INTO asset (id, profile_id, work_id, release_id, kind, path, label, original_name, created_at)
         VALUES (?1, ?2, ?3, NULL, ?4, ?5, NULL, ?6, ?7)",
        params![
            asset_id,
            profile_id,
            work_id,
            source.kind,
            source.path,
            source.original_name,
            minted.at()
        ],
    )?;

    let frame_id = format!("{}-frame", minted.id());
    conn.execute(
        "INSERT INTO scene_frame (id, profile_id, scene_id, asset_id, kind, position, is_selected, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            frame_id,
            profile_id,
            scene_id,
            asset_id,
            source.kind,
            source.position,
            i64::from(source.is_selected),
            minted.at()
        ],
    )?;

    get(conn, &frame_id)?.ok_or_else(|| Error::not_found("scene_frame", &frame_id))
}

/// Take a frame off a scene, bytes and all.
///
/// Irreversible, and for the reason ADR 0027 gives about detaching: a row
/// restored beside deleted bytes is a broken picture, not an undo.
pub fn detach(conn: &Connection, id: &str) -> Result<()> {
    let Some(frame) = get(conn, id)? else {
        return Ok(());
    };
    // Deleting the asset takes the frame with it — the schema cascades — and
    // takes the bytes, which is what `asset::delete` is for.
    asset::delete(conn, &frame.asset_id)?;
    Ok(())
}

/// Make this the scene's own — and no other OF ITS KIND.
///
/// The old mark is cleared first: the schema allows one chosen row per kind
/// per scene, and setting the new one before clearing the old would collide
/// with the index rather than replace it.
///
/// The kind is in that clearing, and it is the whole point. Choosing which
/// clip the montage uses must leave the chosen still alone: they are two
/// verdicts about one scene, not two answers to one question.
pub fn select(conn: &Connection, id: &str) -> Result<SceneFrame> {
    let frame = get(conn, id)?.ok_or_else(|| Error::not_found("scene_frame", id))?;
    conn.execute(
        "UPDATE scene_frame SET is_selected = 0 \
         WHERE scene_id = ?1 AND kind = ?2 AND is_selected = 1",
        params![frame.scene_id, frame.kind],
    )?;
    conn.execute(
        "UPDATE scene_frame SET is_selected = 1 WHERE id = ?1",
        params![id],
    )?;
    get(conn, id)?.ok_or_else(|| Error::not_found("scene_frame", id))
}

/// Take back the verdict on one kind of this scene's material: four
/// candidates and no choice is the ordinary middle of the work, and a person
/// may go back to it.
///
/// One kind, not both, for the reason `select` gives: unchoosing a clip is
/// not a statement about the still it was animated from.
pub fn clear_selection(conn: &Connection, scene_id: &str, kind: &str) -> Result<()> {
    check_kind(kind)?;
    conn.execute(
        "UPDATE scene_frame SET is_selected = 0 WHERE scene_id = ?1 AND kind = ?2",
        params![scene_id, kind],
    )?;
    Ok(())
}

/// Put the scene's frames in the order given, first to last.
///
/// Positions are rewritten from 1 rather than swapped: a list the person
/// dragged into shape is the answer, and arithmetic on neighbours is how
/// gaps and duplicates get in.
pub fn reorder(
    conn: &Connection,
    scene_id: &str,
    kind: &str,
    ids: &[String],
) -> Result<Vec<SceneFrame>> {
    check_kind(kind)?;
    // One kind at a time: the stills and the clips are two lists on the
    // screen, and a reorder of one that had to name the other would be a
    // caller obliged to send back rows it never showed.
    let known: Vec<String> = of_kind(conn, scene_id, kind)?
        .into_iter()
        .map(|frame| frame.id)
        .collect();
    if ids.len() != known.len() || !known.iter().all(|id| ids.contains(id)) {
        return Err(Error::refused("frame.orderIncomplete"));
    }
    for (index, id) in ids.iter().enumerate() {
        conn.execute(
            "UPDATE scene_frame SET position = ?1 WHERE id = ?2 AND scene_id = ?3 AND kind = ?4",
            params![index as i64 + 1, id, scene_id, kind],
        )?;
    }
    of_kind(conn, scene_id, kind)
}

/// One frame.
pub fn get(conn: &Connection, id: &str) -> Result<Option<SceneFrame>> {
    let mut statement = conn.prepare(&format!("{SELECT} WHERE f.id = ?1"))?;
    let row = statement.query_row(params![id], read).optional()?;
    Ok(row)
}

/// Everything one scene holds, stills first and then clips, each in order.
pub fn for_scene(conn: &Connection, scene_id: &str) -> Result<Vec<SceneFrame>> {
    let mut statement = conn.prepare(&format!(
        "{SELECT} WHERE f.scene_id = ?1 ORDER BY f.kind, f.position, f.rowid"
    ))?;
    let rows = statement
        .query_map(params![scene_id], read)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// One kind of one scene's material, in order — the stills, or the clips.
pub fn of_kind(conn: &Connection, scene_id: &str, kind: &str) -> Result<Vec<SceneFrame>> {
    check_kind(kind)?;
    let mut statement = conn.prepare(&format!(
        "{SELECT} WHERE f.scene_id = ?1 AND f.kind = ?2 ORDER BY f.position, f.rowid"
    ))?;
    let rows = statement
        .query_map(params![scene_id, kind], read)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// What the scene is cut from, of one kind: its chosen still, or its chosen
/// clip. `None` while the verdict is still out, which is ordinary.
pub fn selected(conn: &Connection, scene_id: &str, kind: &str) -> Result<Option<SceneFrame>> {
    check_kind(kind)?;
    let mut statement = conn.prepare(&format!(
        "{SELECT} WHERE f.scene_id = ?1 AND f.kind = ?2 AND f.is_selected = 1"
    ))?;
    let row = statement
        .query_row(params![scene_id, kind], read)
        .optional()?;
    Ok(row)
}

/// The frames of every scene of a board, in one read: fifty scenes drawn with
/// fifty queries is the shape that made the predecessor's screens slow.
pub fn for_work(conn: &Connection, work_id: &str) -> Result<Vec<SceneFrame>> {
    let mut statement = conn.prepare(&format!(
        "{SELECT} JOIN scene s ON s.id = f.scene_id
         WHERE s.work_id = ?1 ORDER BY s.position, f.kind, f.position, f.rowid"
    ))?;
    let rows = statement
        .query_map(params![work_id], read)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// The scene a frame belongs to — the board answers from the frame's end too,
/// which is what the predecessor could not do.
pub fn scene_of(conn: &Connection, asset_id: &str) -> Result<Option<String>> {
    let row = conn
        .query_row(
            "SELECT scene_id FROM scene_frame WHERE asset_id = ?1",
            params![asset_id],
            |row| row.get::<_, String>(0),
        )
        .optional()?;
    Ok(row)
}

fn next_position(conn: &Connection, scene_id: &str, kind: &str) -> Result<i64> {
    let last: Option<i64> = conn.query_row(
        "SELECT MAX(position) FROM scene_frame WHERE scene_id = ?1 AND kind = ?2",
        params![scene_id, kind],
        |row| row.get(0),
    )?;
    Ok(last.unwrap_or(0) + 1)
}

fn read(row: &rusqlite::Row<'_>) -> rusqlite::Result<SceneFrame> {
    Ok(SceneFrame {
        id: row.get(0)?,
        scene_id: row.get(1)?,
        asset_id: row.get(2)?,
        kind: row.get(3)?,
        position: row.get(4)?,
        is_selected: row.get::<_, i64>(5)? == 1,
        path: row.get(6)?,
        original_name: row.get(7)?,
        created_at: row.get(8)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::scene;

    fn workspace() -> (Connection, String, tempfile::TempDir) {
        fixtures::workspace_with_media()
    }

    fn a_scene(conn: &Connection, profile_id: &str) -> (String, String) {
        let work_id = fixtures::video(conn, profile_id, "Harbour lights").id;
        let scene_id = scene::create(
            conn,
            profile_id,
            scene::NewScene {
                work_id: work_id.clone(),
                ..scene::NewScene::default()
            },
        )
        .unwrap()
        .id;
        (work_id, scene_id)
    }

    /// A picture on the clips strip, or a clip on the stills strip, is refused
    /// before anything is copied - it used to be stored and drawn as a broken
    /// player or a broken picture for good.
    #[test]
    fn a_strip_takes_only_its_own_material() {
        let (conn, profile_id, media) = workspace();
        let (_, scene_id) = a_scene(&conn, &profile_id);
        let source = tempfile::tempdir().unwrap();

        let picture = fixtures::file(source.path(), "still.PNG");
        let clip = fixtures::file(source.path(), "take.mp4");
        assert!(attach(&conn, media.path(), &scene_id, VIDEO, &picture).is_err());
        assert!(attach(&conn, media.path(), &scene_id, FRAME, &clip).is_err());
        assert_eq!(
            std::fs::read_dir(media.path()).unwrap().count(),
            0,
            "nothing is copied in for a refusal"
        );

        // The ending is read without regard to case: a camera writes .PNG.
        attach(&conn, media.path(), &scene_id, FRAME, &picture).unwrap();
        attach(&conn, media.path(), &scene_id, VIDEO, &clip).unwrap();
        assert_eq!(for_scene(&conn, &scene_id).unwrap().len(), 2);
    }

    /// Four pictures for one prompt: all four are kept, in the order they
    /// arrived, and the board reads them from either end.
    #[test]
    fn a_scene_keeps_every_picture_drawn_for_it() {
        let (conn, profile_id, media) = workspace();
        let (work_id, scene_id) = a_scene(&conn, &profile_id);
        let source = tempfile::tempdir().unwrap();

        for n in 1..=4 {
            let file = fixtures::file(source.path(), &format!("still-v{n}.png"));
            attach(&conn, media.path(), &scene_id, FRAME, &file).unwrap();
        }

        let frames = for_scene(&conn, &scene_id).unwrap();
        assert_eq!(frames.len(), 4);
        assert_eq!(
            frames.iter().map(|f| f.position).collect::<Vec<_>>(),
            vec![1, 2, 3, 4],
            "the order is the order they arrived in"
        );
        assert_eq!(
            frames[0].original_name.as_deref(),
            Some("still-v1.png"),
            "the name a generator wrote is what the person recognises"
        );
        assert_eq!(for_work(&conn, &work_id).unwrap().len(), 4);
        assert_eq!(
            scene_of(&conn, &frames[0].asset_id).unwrap().as_deref(),
            Some(scene_id.as_str()),
            "a frame names its scene, not only the other way round"
        );
    }

    /// One chosen frame per scene. Choosing a second one moves the mark
    /// rather than adding it — and the schema would not allow otherwise.
    #[test]
    fn choosing_a_second_frame_moves_the_mark() {
        let (conn, profile_id, media) = workspace();
        let (_, scene_id) = a_scene(&conn, &profile_id);
        let source = tempfile::tempdir().unwrap();
        let first = attach(
            &conn,
            media.path(),
            &scene_id,
            FRAME,
            &fixtures::file(source.path(), "a.png"),
        )
        .unwrap();
        let second = attach(
            &conn,
            media.path(),
            &scene_id,
            FRAME,
            &fixtures::file(source.path(), "b.png"),
        )
        .unwrap();

        select(&conn, &first.id).unwrap();
        select(&conn, &second.id).unwrap();

        let chosen: Vec<_> = for_scene(&conn, &scene_id)
            .unwrap()
            .into_iter()
            .filter(|frame| frame.is_selected)
            .collect();
        assert_eq!(chosen.len(), 1, "one scene, one verdict");
        assert_eq!(chosen[0].id, second.id);

        clear_selection(&conn, &scene_id, FRAME).unwrap();
        assert!(
            for_scene(&conn, &scene_id)
                .unwrap()
                .iter()
                .all(|frame| !frame.is_selected),
            "no verdict is an ordinary state to go back to"
        );
    }

    /// The database refuses two chosen frames even when nothing asks politely:
    /// the mark is kept by the schema, not by this module remembering to
    /// clear it. Mutating `select` to skip the clearing must break this.
    #[test]
    fn two_chosen_frames_are_not_a_state_the_schema_allows() {
        let (conn, profile_id, media) = workspace();
        let (_, scene_id) = a_scene(&conn, &profile_id);
        let source = tempfile::tempdir().unwrap();
        let first = attach(
            &conn,
            media.path(),
            &scene_id,
            FRAME,
            &fixtures::file(source.path(), "a.png"),
        )
        .unwrap();
        let second = attach(
            &conn,
            media.path(),
            &scene_id,
            FRAME,
            &fixtures::file(source.path(), "b.png"),
        )
        .unwrap();

        conn.execute(
            "UPDATE scene_frame SET is_selected = 1 WHERE id = ?1",
            params![first.id],
        )
        .unwrap();
        let refused = conn.execute(
            "UPDATE scene_frame SET is_selected = 1 WHERE id = ?1",
            params![second.id],
        );
        assert!(
            refused.is_err(),
            "a second chosen frame must not be writable at all"
        );
    }

    /// Dragging the list into shape rewrites the order; naming a frame twice,
    /// or leaving one out, is refused rather than half-applied.
    #[test]
    fn frames_are_reordered_by_naming_all_of_them() {
        let (conn, profile_id, media) = workspace();
        let (_, scene_id) = a_scene(&conn, &profile_id);
        let source = tempfile::tempdir().unwrap();
        let a = attach(
            &conn,
            media.path(),
            &scene_id,
            FRAME,
            &fixtures::file(source.path(), "a.png"),
        )
        .unwrap();
        let b = attach(
            &conn,
            media.path(),
            &scene_id,
            FRAME,
            &fixtures::file(source.path(), "b.png"),
        )
        .unwrap();

        let reordered = reorder(&conn, &scene_id, FRAME, &[b.id.clone(), a.id.clone()]).unwrap();
        assert_eq!(reordered[0].id, b.id);
        assert_eq!(reordered[0].position, 1);
        assert_eq!(reordered[1].position, 2);

        assert!(
            reorder(&conn, &scene_id, FRAME, std::slice::from_ref(&a.id)).is_err(),
            "a list missing a frame is refused"
        );
        assert!(
            reorder(&conn, &scene_id, FRAME, &[a.id.clone(), a.id.clone()]).is_err(),
            "a list naming one twice is refused"
        );
    }

    /// Taking a frame off takes its bytes: a row restored beside deleted
    /// bytes would be a broken picture, not an undo.
    #[test]
    fn detaching_a_frame_takes_the_file_with_it() {
        let (conn, profile_id, media) = workspace();
        let (_, scene_id) = a_scene(&conn, &profile_id);
        let source = tempfile::tempdir().unwrap();
        let frame = attach(
            &conn,
            media.path(),
            &scene_id,
            FRAME,
            &fixtures::file(source.path(), "a.png"),
        )
        .unwrap();
        let stored = std::path::PathBuf::from(&frame.path);
        assert!(stored.is_file(), "the copy is in the workspace");

        detach(&conn, &frame.id).unwrap();
        assert!(for_scene(&conn, &scene_id).unwrap().is_empty());
        assert!(!stored.exists(), "and the bytes are gone with the row");
    }

    /// Three stills on a scene, the middle one chosen: what the trash tests
    /// take off and put back.
    fn three_stills(
        conn: &Connection,
        media: &std::path::Path,
        scene_id: &str,
    ) -> (SceneFrame, SceneFrame, SceneFrame) {
        let source = tempfile::tempdir().unwrap();
        let mut stills = ["a.png", "b.png", "c.png"].map(|name| {
            attach(
                conn,
                media,
                scene_id,
                FRAME,
                &fixtures::file(source.path(), name),
            )
            .unwrap()
        });
        stills[1] = select(conn, &stills[1].id).unwrap();
        let [a, b, c] = stills;
        (a, b, c)
    }

    /// The scene's stills as (file name, chosen), in their order.
    fn stills_of(conn: &Connection, scene_id: &str) -> Vec<(String, bool)> {
        for_scene(conn, scene_id)
            .unwrap()
            .into_iter()
            .map(|frame| (frame.original_name.unwrap_or_default(), frame.is_selected))
            .collect()
    }

    /// A frame taken off waits in the trash with its file, and an undo puts
    /// it back where it stood among the others, chosen as it was (v0.219,
    /// 8039 p.3) - before, it went for good.
    #[test]
    fn a_frame_taken_off_waits_in_the_trash_and_comes_back_where_it_stood() {
        let (conn, profile_id, media) = workspace();
        let (_, scene_id) = a_scene(&conn, &profile_id);
        let (_, b, _) = three_stills(&conn, media.path(), &scene_id);
        let bytes = std::path::PathBuf::from(&b.path);

        crate::actions::scene::detach_frame(&conn, &b.id).unwrap();
        assert_eq!(
            stills_of(&conn, &scene_id),
            [("a.png".into(), false), ("c.png".into(), false)]
        );
        assert!(bytes.is_file(), "the file waits with the entry");
        let entry = crate::trash::list(&conn, &profile_id)
            .unwrap()
            .into_iter()
            .find(|entry| entry.entity_id == b.asset_id)
            .expect("the frame's file is in the trash");
        assert_eq!(entry.label, "b.png");

        let offer = crate::undo::last(&conn).unwrap().expect("offered");
        crate::undo::undo(&conn, &offer.operation_id).unwrap();
        assert_eq!(
            stills_of(&conn, &scene_id),
            [
                ("a.png".into(), false),
                ("b.png".into(), true),
                ("c.png".into(), false)
            ]
        );
    }

    /// One chosen since stays chosen: the frame put back is a candidate.
    #[test]
    fn a_frame_put_back_after_another_was_chosen_is_a_candidate() {
        let (conn, profile_id, media) = workspace();
        let (_, scene_id) = a_scene(&conn, &profile_id);
        let (a, b, _) = three_stills(&conn, media.path(), &scene_id);

        crate::actions::scene::detach_frame(&conn, &b.id).unwrap();
        select(&conn, &a.id).unwrap();
        let entry = crate::trash::list(&conn, &profile_id).unwrap().remove(0);
        crate::trash::restore(&conn, &entry.id).unwrap();

        assert_eq!(
            stills_of(&conn, &scene_id),
            [
                ("a.png".into(), true),
                ("b.png".into(), false),
                ("c.png".into(), false)
            ]
        );
    }

    /// A scene thrown away comes back with its frames, and so does a work
    /// with its scenes' - the schema's cascade took the rows, and a restore
    /// lost them until v0.219.
    #[test]
    fn a_scene_and_a_work_restored_have_their_frames_again() {
        use crate::trash::Entity;
        let (conn, profile_id, media) = workspace();
        let (work_id, scene_id) = a_scene(&conn, &profile_id);
        three_stills(&conn, media.path(), &scene_id);
        let all = stills_of(&conn, &scene_id);

        for (entity, id) in [(Entity::Scene, &scene_id), (Entity::Work, &work_id)] {
            crate::actions::trash::discard(&conn, entity, id).unwrap();
            assert!(for_scene(&conn, &scene_id).unwrap().is_empty());
            let entry = crate::trash::list(&conn, &profile_id).unwrap().remove(0);
            crate::trash::restore(&conn, &entry.id).unwrap();
            assert_eq!(stills_of(&conn, &scene_id), all, "{entity:?}");
        }
    }

    /// A frame put back while its scene is in the trash goes with the scene,
    /// and comes back when the scene does.
    #[test]
    fn a_frame_whose_scene_is_gone_comes_back_with_the_scene() {
        use crate::trash::Entity;
        let (conn, profile_id, media) = workspace();
        let (_, scene_id) = a_scene(&conn, &profile_id);
        let (_, b, _) = three_stills(&conn, media.path(), &scene_id);
        crate::actions::scene::detach_frame(&conn, &b.id).unwrap();
        let file = crate::trash::list(&conn, &profile_id).unwrap().remove(0);
        crate::actions::trash::discard(&conn, Entity::Scene, &scene_id).unwrap();

        crate::trash::restore(&conn, &file.id).unwrap();
        assert!(
            crate::asset::get(&conn, &b.asset_id).unwrap().is_some(),
            "the file is back"
        );
        let scene = crate::trash::list(&conn, &profile_id)
            .unwrap()
            .into_iter()
            .find(|entry| entry.entity == Entity::Scene)
            .expect("the scene waits");
        crate::trash::restore(&conn, &scene.id).unwrap();

        assert_eq!(
            stills_of(&conn, &scene_id),
            [
                ("a.png".into(), false),
                ("b.png".into(), true),
                ("c.png".into(), false)
            ]
        );
    }

    /// Deleting the scene takes its frames; deleting the asset takes the
    /// frame that pointed at it. Neither leaves a frame pointing at nothing.
    #[test]
    fn a_frame_does_not_outlive_its_scene_or_its_file() {
        let (conn, profile_id, media) = workspace();
        let (_, scene_id) = a_scene(&conn, &profile_id);
        let source = tempfile::tempdir().unwrap();
        let frame = attach(
            &conn,
            media.path(),
            &scene_id,
            FRAME,
            &fixtures::file(source.path(), "a.png"),
        )
        .unwrap();

        asset::delete(&conn, &frame.asset_id).unwrap();
        assert!(
            get(&conn, &frame.id).unwrap().is_none(),
            "the frame goes with the file it pointed at"
        );

        let again = attach(
            &conn,
            media.path(),
            &scene_id,
            FRAME,
            &fixtures::file(source.path(), "b.png"),
        )
        .unwrap();
        scene::delete(&conn, &scene_id).unwrap();
        assert!(
            get(&conn, &again.id).unwrap().is_none(),
            "and with the scene it was drawn for"
        );
    }

    /// The whole point of the kind: a scene reaches an end state where its
    /// still is chosen AND its clip is chosen. The pair of verdicts is not a
    /// collision, and choosing one must not take back the other.
    #[test]
    fn a_scene_chooses_a_still_and_a_clip_without_either_unseating_the_other() {
        let (conn, profile_id, media) = workspace();
        let (_, scene_id) = a_scene(&conn, &profile_id);
        let source = tempfile::tempdir().unwrap();

        let still = attach(
            &conn,
            media.path(),
            &scene_id,
            FRAME,
            &fixtures::file(source.path(), "still.png"),
        )
        .unwrap();
        let clip = attach(
            &conn,
            media.path(),
            &scene_id,
            VIDEO,
            &fixtures::file(source.path(), "clip.mp4"),
        )
        .unwrap();

        select(&conn, &still.id).unwrap();
        select(&conn, &clip.id).unwrap();

        assert_eq!(
            selected(&conn, &scene_id, FRAME).unwrap().map(|one| one.id),
            Some(still.id.clone()),
            "choosing the clip left the chosen still alone"
        );
        assert_eq!(
            selected(&conn, &scene_id, VIDEO).unwrap().map(|one| one.id),
            Some(clip.id.clone()),
        );

        // And taking back one verdict is not a statement about the other.
        clear_selection(&conn, &scene_id, VIDEO).unwrap();
        assert!(selected(&conn, &scene_id, VIDEO).unwrap().is_none());
        assert_eq!(
            selected(&conn, &scene_id, FRAME).unwrap().map(|one| one.id),
            Some(still.id),
            "unchoosing the clip is not unchoosing the still"
        );
    }

    /// Each kind is numbered from 1 on its own. A clip arriving must not push
    /// the stills along, or the board would renumber pictures nobody touched.
    #[test]
    fn the_two_kinds_are_ordered_separately() {
        let (conn, profile_id, media) = workspace();
        let (_, scene_id) = a_scene(&conn, &profile_id);
        let source = tempfile::tempdir().unwrap();

        for name in ["a.png", "b.png"] {
            attach(
                &conn,
                media.path(),
                &scene_id,
                FRAME,
                &fixtures::file(source.path(), name),
            )
            .unwrap();
        }
        let clip = attach(
            &conn,
            media.path(),
            &scene_id,
            VIDEO,
            &fixtures::file(source.path(), "take.mp4"),
        )
        .unwrap();

        assert_eq!(clip.position, 1, "the first clip is the first clip");
        assert_eq!(
            of_kind(&conn, &scene_id, FRAME)
                .unwrap()
                .iter()
                .map(|one| one.position)
                .collect::<Vec<_>>(),
            vec![1, 2],
            "the stills kept their own numbering"
        );
        assert_eq!(of_kind(&conn, &scene_id, VIDEO).unwrap().len(), 1);
    }

    /// A kind the board has no column for is refused at the door rather than
    /// written as a row nothing will read back.
    #[test]
    fn a_kind_the_board_does_not_know_is_refused() {
        let (conn, profile_id, media) = workspace();
        let (_, scene_id) = a_scene(&conn, &profile_id);
        let source = tempfile::tempdir().unwrap();

        assert!(
            attach(
                &conn,
                media.path(),
                &scene_id,
                "audio",
                &fixtures::file(source.path(), "hum.wav"),
            )
            .is_err(),
            "a scene holds stills and clips, and says so"
        );
    }
}
