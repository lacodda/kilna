//! Gestures on files: copied into the workspace, called something, sent to a
//! work's folder, and let go of.

use std::path::Path;

use rusqlite::Connection;

use super::gesture;
use crate::asset::{self, Asset, NewAsset};
use crate::error::{Error, Result};
use crate::journal::Record;

/// Copy a file into the workspace and attach it to a work, a release or a
/// style.
///
/// The path comes from the file picker, so it is a place on this machine; the
/// bytes are copied into the workspace's own `media/` directory and the row
/// holds where they landed.
pub fn attach(conn: &Connection, media: &Path, source: &str, new: NewAsset) -> Result<Asset> {
    gesture(conn, "asset.attach", |act| {
        act.param("source", source);
        act.json("asset", &new)?;
        let minted = act.mint();
        let attached =
            asset::attach_minted(act, act.profile_id(), media, Path::new(source), new, minted)?;

        let named = Record::new("asset.attached").param(
            "name",
            attached
                .original_name
                .clone()
                .or_else(|| attached.label.clone())
                .unwrap_or_default(),
        );
        // A file attached to a release belongs to no work, and the feed's
        // line is about the file either way.
        act.journal(match attached.work_id.as_deref() {
            Some(work_id) => named.about("work", work_id.to_owned()),
            None => named,
        });
        Ok(attached)
    })
}

/// Take a picture straight from the clipboard and attach it to a work - a
/// candidate for its cover, pasted from a generator's page.
pub fn paste(
    conn: &Connection,
    media: &Path,
    bytes: &[u8],
    name: &str,
    new: NewAsset,
) -> Result<Asset> {
    gesture(conn, "asset.attach", |act| {
        act.param("source", format!("<pasted: {name}>"));
        act.json("asset", &new)?;
        let attached = asset::attach_bytes(act, act.profile_id(), media, bytes, name, new)?;
        let named = Record::new("asset.attached").param(
            "name",
            attached
                .original_name
                .clone()
                .or_else(|| attached.label.clone())
                .unwrap_or_default(),
        );
        act.journal(match attached.work_id.as_deref() {
            Some(work_id) => named.about("work", work_id.to_owned()),
            None => named,
        });
        Ok(attached)
    })
}

/// Make a picture the work's cover: the final one, shown in the catalogue,
/// the calendar and the header; the cover it replaces is a candidate again.
pub fn choose_cover(conn: &Connection, id: &str) -> Result<Asset> {
    gesture(conn, "asset.chooseCover", |act| {
        let chosen =
            asset::get(act, id)?.ok_or_else(|| crate::error::Error::not_found("asset", id))?;
        act.param("id", id);
        act.param(
            "title",
            chosen
                .work_id
                .as_deref()
                .map(|work_id| act.title_of(work_id))
                .unwrap_or_default(),
        );
        let before = asset::choose_cover(act, id)?;
        if before.is_empty() {
            act.unchanged();
        }
        act.json("before", &before)?;
        asset::get(act, id)?.ok_or_else(|| crate::error::Error::not_found("asset", id))
    })
}

/// Make a picture lying in its work's folder - one nothing records yet - the
/// work's cover (v0.189): recorded where it lies, never copied, and chosen,
/// in one gesture, so that one undo takes back both the choice and the
/// record it needed. Only a file of the work's own folder.
pub fn choose_cover_file(
    conn: &Connection,
    media: &Path,
    work_id: &str,
    path: &str,
) -> Result<Asset> {
    gesture(conn, "asset.chooseCover", |act| {
        let work =
            crate::work::get(act, work_id)?.ok_or_else(|| Error::not_found("work", work_id))?;
        let config = crate::profile::config_for(act, &work.profile_id)?;
        let located = crate::folder::locate(act, &config, &work)?;
        let source = Path::new(path);
        let inside = matches!(
            (located.state, located.path.as_deref()),
            (crate::folder::FolderState::Found, Some(dir))
                if crate::folder::lies_under(source, Path::new(dir))
        );
        if !inside {
            return Err(Error::refused("folder.fileOutside").param("path", path));
        }
        let minted = act.mint();
        let attached = asset::attach_minted(
            act,
            act.profile_id(),
            media,
            source,
            NewAsset {
                work_id: Some(work_id.to_owned()),
                kind: Some(asset::CANDIDATE.to_owned()),
                ..NewAsset::default()
            },
            minted,
        )?;
        if !asset::is_picture(&attached) {
            return Err(Error::refused("asset.notAPicture"));
        }
        act.param("attached", attached.id.clone());
        act.param("title", act.title_of(work_id));
        let before = asset::choose_cover(act, &attached.id)?;
        act.json("before", &before)?;
        asset::get(act, &attached.id)?.ok_or_else(|| Error::not_found("asset", &attached.id))
    })
}

/// Point a record whose file is not there any more at the file it is now
/// (v0.189): a take renamed outside kilna, a copy's ` (2)` tidied away. The
/// bytes are not touched, and the place it named travels as `from`, so an
/// undo points it back.
///
/// Only at a file under the space's media folder or its own `media/`: the
/// window shows nothing from anywhere else, and a record pointed there would
/// be a broken picture by another name.
pub fn relink(conn: &Connection, id: &str, path: &str) -> Result<Asset> {
    gesture(conn, "asset.relink", |act| {
        let found = asset::get(act, id)?.ok_or_else(|| Error::not_found("asset", id))?;
        if Path::new(&found.path).is_file() {
            return Err(Error::refused("asset.notMissing").param("name", asset::shown_name(&found)));
        }
        let to = Path::new(path);
        if !to.is_file() {
            return Err(Error::refused("asset.fileMissing").param("path", path));
        }
        let under_root = crate::folder::root(act, act.profile_id())?
            .is_some_and(|root| crate::folder::lies_under(to, Path::new(&root)));
        if !under_root && !asset::kept_by_kilna(act, path) {
            return Err(Error::refused("asset.relinkOutside").param("path", path));
        }
        act.param("id", id);
        act.param("from", found.path.clone());
        act.param("to", path);
        act.param("title", asset::shown_name(&found));
        asset::set_path(act, id, to)
    })
}

/// Call a file something else, or take its label away and show it by the
/// name it arrived under again (FR-14). The bytes keep their name on disk.
///
/// The label it replaces travels as `before`, so an undo puts it back -
/// `null` when the file had none, which an undo puts back as none.
pub fn rename(conn: &Connection, id: &str, label: Option<&str>) -> Result<Asset> {
    gesture(conn, "asset.rename", |act| {
        let before = asset::get(act, id)?.ok_or_else(|| Error::not_found("asset", id))?;
        let after = asset::set_label(act, id, label)?;
        act.param("id", id);
        act.param("label", after.label.clone());
        act.param("before", before.label.clone());
        act.param("title", asset::shown_name(&before));
        if after.label == before.label {
            act.unchanged();
        }
        Ok(after)
    })
}

/// Send a file kilna keeps in the space's own `media/` to its work's
/// folder: the opposite of copying it into the workspace (FR-14). A file
/// attached before the space had a media folder stays in `media/` until it
/// is sent; from then on it lies with the work's other files, is the
/// person's like them, and taking it off the work never deletes it (v0.164,
/// FR-04 4.3).
///
/// The place it left travels as `from` and the place it took as `to`, so
/// an undo can bring it back; `copied` says the bytes were shared with
/// another row and stayed where that one finds them (see
/// [`asset::relocate`]).
pub fn move_to_folder(conn: &Connection, id: &str) -> Result<Asset> {
    gesture(conn, "asset.moveToFolder", |act| {
        let found = asset::get(act, id)?.ok_or_else(|| Error::not_found("asset", id))?;
        let to = asset::folder_destination(act, act.profile_id(), &found)?;
        act.param("id", id);
        act.param("from", found.path.clone());
        act.param("to", to.to_string_lossy().into_owned());
        act.param("title", asset::shown_name(&found));
        let copied = asset::relocate(act, &found, &to)?;
        act.param("copied", copied);
        asset::get(act, id)?.ok_or_else(|| Error::not_found("asset", id))
    })
}

/// Take a file off what it was attached to: into the trash, where it waits
/// with its bytes and comes back with them (v0.114).
///
/// Until then this forgot the row and removed the copy at once - "not the
/// trash, because a row restored beside bytes that are gone is a promise
/// broken". The trash has kept the bytes of what it holds since it learned
/// to hold a style's pictures (v0.76.1), so the promise can be kept, and a
/// reference taken off a style by a slip of the pointer is one undo away.
/// The original, wherever it came from, was never touched.
pub fn detach(conn: &Connection, id: &str) -> Result<()> {
    // Already gone is what was asked for.
    if asset::get(conn, id)?.is_none() {
        return Ok(());
    }
    super::trash::discard(conn, crate::trash::Entity::File, id).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;

    /// A file taken off a work waits in the trash with its bytes, comes back
    /// with them, and loses them only when the entry is deleted for good.
    #[test]
    fn a_file_taken_off_waits_in_the_trash_with_its_bytes() {
        let (conn, profile_id, dir) = fixtures::workspace_on_disk();
        let media = crate::state::media_dir_of(&conn).unwrap();
        let song = fixtures::song(&conn, &profile_id, "Harbour lights");
        let source = fixtures::file(dir.path(), "take.png");
        let kept = attach(
            &conn,
            &media,
            &source.display().to_string(),
            NewAsset {
                work_id: Some(song.id.clone()),
                ..NewAsset::default()
            },
        )
        .unwrap();
        let bytes = Path::new(&kept.path);

        detach(&conn, &kept.id).unwrap();
        assert!(asset::get(&conn, &kept.id).unwrap().is_none());
        assert!(bytes.is_file(), "the bytes went with the row");

        // One undo away, bytes and all.
        let offer = crate::undo::last(&conn).unwrap().expect("offered");
        assert_eq!(offer.action, "undo.entity.discard");
        crate::undo::undo(&conn, &offer.operation_id).unwrap();
        assert!(asset::get(&conn, &kept.id).unwrap().is_some());
        assert!(bytes.is_file());

        // Deleted for good, the copy goes: nothing names it any more.
        detach(&conn, &kept.id).unwrap();
        let entry = crate::trash::list(&conn, &profile_id)
            .unwrap()
            .into_iter()
            .find(|entry| entry.entity_id == kept.id)
            .expect("the file waits in the trash");
        assert_eq!(entry.entity, crate::trash::Entity::File);
        crate::actions::trash::purge(&conn, &entry.id).unwrap();
        assert!(!bytes.is_file(), "a purged file left its bytes behind");

        // And taking off what is already gone is no failure.
        detach(&conn, &kept.id).unwrap();
    }

    /// With a media folder, a work's file goes to the work's folder by its
    /// kind, a file already under the media folder is named where it lies,
    /// and taking either off - the trash emptied too - never deletes it
    /// (v0.164, FR-04 4.3).
    #[test]
    fn a_works_file_lands_in_its_folder_and_stays_the_persons() {
        let (conn, profile_id, dir) = fixtures::workspace_on_disk();
        let media = crate::state::media_dir_of(&conn).unwrap();
        let root = dir.path().join("library");
        std::fs::create_dir_all(&root).unwrap();
        crate::folder::set_root(
            &conn,
            &profile_id,
            Some(&root.to_string_lossy()),
            "2026-11-20T00:00:00Z",
        )
        .unwrap();
        let song = fixtures::song(&conn, &profile_id, "Harbour lights");
        let downloads = dir.path().join("downloads");
        std::fs::create_dir_all(&downloads).unwrap();
        let take = fixtures::file(&downloads, "take.wav");

        let dropped = attach(
            &conn,
            &media,
            &take.display().to_string(),
            NewAsset {
                work_id: Some(song.id.clone()),
                ..NewAsset::default()
            },
        )
        .unwrap();
        let landed = Path::new(&dropped.path).to_path_buf();
        assert!(
            crate::folder::lies_under(&landed, &root),
            "{}",
            dropped.path
        );
        assert!(
            dropped.path.contains("raw") && dropped.path.ends_with("take.wav"),
            "{}",
            dropped.path
        );
        assert!(take.is_file(), "the original stays where it was");

        let kept = root.join("cover.png");
        std::fs::write(&kept, b"png").unwrap();
        let named = attach(
            &conn,
            &media,
            &kept.display().to_string(),
            NewAsset {
                work_id: Some(song.id.clone()),
                kind: Some(crate::asset::COVER.to_owned()),
                ..NewAsset::default()
            },
        )
        .unwrap();
        assert_eq!(
            Path::new(&named.path),
            kept.as_path(),
            "named where it lies"
        );

        for id in [&dropped.id, &named.id] {
            detach(&conn, id).unwrap();
            let entry = crate::trash::list(&conn, &profile_id)
                .unwrap()
                .into_iter()
                .find(|entry| entry.entity_id == **id)
                .expect("the file waits in the trash");
            crate::actions::trash::purge(&conn, &entry.id).unwrap();
        }
        assert!(
            landed.is_file() && kept.is_file(),
            "the person's files stay"
        );
        assert!(
            std::fs::read_dir(&media).unwrap().next().is_none(),
            "nothing was copied into media/"
        );
    }

    /// A file is called something and shown by it; nothing, or only spaces,
    /// shows it by the name it came with again; calling it what it is
    /// already called records nothing.
    #[test]
    fn a_file_is_renamed_and_cleared_back_to_the_name_it_came_with() {
        let (conn, profile_id, media) = fixtures::workspace_with_media();
        let song = fixtures::song(&conn, &profile_id, "Harbour lights");
        let kept = attach(
            &conn,
            media.path(),
            &fixtures::file(media.path(), "suno-take.wav")
                .display()
                .to_string(),
            NewAsset {
                work_id: Some(song.id.clone()),
                ..NewAsset::default()
            },
        )
        .unwrap();
        assert_eq!(kept.label, None);

        let named = rename(&conn, &kept.id, Some("  The final take ")).unwrap();
        assert_eq!(named.label.as_deref(), Some("The final take"));
        assert_eq!(asset::shown_name(&named), "The final take");
        assert_eq!(named.path, kept.path, "the bytes keep their name on disk");
        let written = crate::operation::latest(&conn, 1).unwrap().remove(0);
        assert_eq!(written.kind, "asset.rename");
        assert_eq!(written.params["label"], "The final take");
        assert_eq!(written.params["before"], serde_json::Value::Null);
        assert_eq!(written.params["title"], "suno-take.wav");

        let before = crate::operation::count(&conn).unwrap();
        rename(&conn, &kept.id, Some("The final take")).unwrap();
        assert_eq!(
            crate::operation::count(&conn).unwrap(),
            before,
            "nothing changed, nothing recorded"
        );

        let cleared = rename(&conn, &kept.id, Some("   ")).unwrap();
        assert_eq!(cleared.label, None);
        assert_eq!(asset::shown_name(&cleared), "suno-take.wav");
        rename(&conn, &kept.id, Some("Again")).unwrap();
        assert_eq!(rename(&conn, &kept.id, None).unwrap().label, None);
    }

    /// A log played where the files never came - rows of files are not
    /// replayed - takes a role back by doing nothing (v0.180).
    #[test]
    fn the_role_of_a_file_that_is_not_here_is_taken_back_quietly() {
        let (conn, profile_id, media) = fixtures::workspace_with_media();
        let card = fixtures::card(&conn, &profile_id, "character", "Mara");
        let kept = attach(
            &conn,
            media.path(),
            &fixtures::file(media.path(), "mara.png")
                .display()
                .to_string(),
            NewAsset {
                note_id: Some(card.id.clone()),
                kind: Some("reference".into()),
                ..NewAsset::default()
            },
        )
        .unwrap();
        crate::actions::canon::set_picture_role(&conn, &kept.id, "portrait").unwrap();
        conn.execute("DELETE FROM asset WHERE id = ?1", [&kept.id])
            .unwrap();

        let offer = crate::undo::last(&conn).unwrap().unwrap();
        crate::undo::undo(&conn, &offer.operation_id).unwrap();
    }

    /// A file kilna kept in `media/` before the space had a media folder is
    /// sent to its work's folder by its kind: the bytes leave `media/`, a
    /// second send is refused, an undo brings it back, and once it lies
    /// with the work's files taking it off the work - the trash emptied
    /// too - never deletes it (FR-14).
    #[test]
    fn a_kept_file_moves_to_its_works_folder_and_stays_the_persons() {
        let (conn, profile_id, dir) = fixtures::workspace_on_disk();
        let media = crate::state::media_dir_of(&conn).unwrap();
        let song = fixtures::song(&conn, &profile_id, "Harbour lights");
        let downloads = dir.path().join("downloads");
        std::fs::create_dir_all(&downloads).unwrap();
        let take = fixtures::file(&downloads, "take.wav");
        let kept = attach(
            &conn,
            &media,
            &take.display().to_string(),
            NewAsset {
                work_id: Some(song.id.clone()),
                ..NewAsset::default()
            },
        )
        .unwrap();
        let in_media = Path::new(&kept.path).to_path_buf();
        assert!(crate::folder::lies_under(&in_media, &media), "no root yet");
        let refused = move_to_folder(&conn, &kept.id).unwrap_err();
        assert_eq!(
            refused.refusal().map(|r| r.code),
            Some("folder.noRoot"),
            "no folder to send it to, and why"
        );

        let root = dir.path().join("library");
        std::fs::create_dir_all(&root).unwrap();
        crate::folder::set_root(
            &conn,
            &profile_id,
            Some(&root.to_string_lossy()),
            "2026-11-20T00:00:00Z",
        )
        .unwrap();

        let moved = move_to_folder(&conn, &kept.id).unwrap();
        let landed = Path::new(&moved.path).to_path_buf();
        assert!(crate::folder::lies_under(&landed, &root), "{}", moved.path);
        assert!(
            moved.path.contains("raw") && moved.path.ends_with("take.wav"),
            "by its kind, under the name it came with: {}",
            moved.path
        );
        assert!(landed.is_file() && !in_media.exists(), "moved, not copied");
        assert!(
            std::fs::read_dir(&media).unwrap().next().is_none(),
            "media/ holds nothing of it"
        );
        let written = crate::operation::latest(&conn, 1).unwrap().remove(0);
        assert_eq!(written.kind, "asset.moveToFolder");
        assert_eq!(written.params["from"], kept.path.as_str());
        assert_eq!(written.params["to"], moved.path.as_str());
        assert_eq!(written.params["title"], "take.wav");

        let again = move_to_folder(&conn, &kept.id).unwrap_err();
        assert_eq!(
            again.refusal().map(|r| r.code),
            Some("asset.notInWorkspace")
        );

        // One undo away: back in media/ under the name it was kept by.
        let offer = crate::undo::last(&conn).unwrap().expect("offered");
        assert_eq!(offer.action, "undo.asset.moveToFolder");
        crate::undo::undo(&conn, &offer.operation_id).unwrap();
        let back = asset::get(&conn, &kept.id).unwrap().unwrap();
        assert_eq!(back.path, kept.path);
        assert!(in_media.is_file() && !landed.exists());

        // Sent again, and taken off: the person's file stays.
        let moved = move_to_folder(&conn, &kept.id).unwrap();
        let landed = Path::new(&moved.path).to_path_buf();
        detach(&conn, &kept.id).unwrap();
        let entry = crate::trash::list(&conn, &profile_id)
            .unwrap()
            .into_iter()
            .find(|entry| entry.entity_id == kept.id)
            .expect("the file waits in the trash");
        crate::actions::trash::purge(&conn, &entry.id).unwrap();
        assert!(
            landed.is_file(),
            "a purge never deletes a file of the folder"
        );
    }

    /// A file attached to nothing with a folder - a style's picture - has
    /// nowhere to go.
    #[test]
    fn a_file_of_no_work_has_no_folder_to_go_to() {
        let (conn, profile_id, dir) = fixtures::workspace_on_disk();
        let media = crate::state::media_dir_of(&conn).unwrap();
        crate::folder::set_root(
            &conn,
            &profile_id,
            Some(&dir.path().to_string_lossy()),
            "2026-11-20T00:00:00Z",
        )
        .unwrap();
        let brick = crate::style_brick::create(
            &conn,
            &profile_id,
            crate::style_brick::NewStyleBrick {
                type_key: "image-style".into(),
                name: "Cold north".into(),
                ..crate::style_brick::NewStyleBrick::default()
            },
        )
        .unwrap();
        let reference = attach(
            &conn,
            &media,
            &fixtures::file(dir.path(), "north.png")
                .display()
                .to_string(),
            NewAsset {
                style_brick_id: Some(brick.id.clone()),
                ..NewAsset::default()
            },
        )
        .unwrap();
        let refused = move_to_folder(&conn, &reference.id).unwrap_err();
        assert_eq!(refused.refusal().map(|r| r.code), Some("asset.noWork"));
    }
}
