//! Files a person attaches: a cover, a reference, a picture of the thing.
//!
//! The bytes live on disk and the row holds the path (ADR 0002): binaries in
//! the database bloat every backup and every future sync of it. The file is
//! *copied* into the workspace's own `media/` directory rather than pointed
//! at where it lies, so that one folder is the whole workspace — a backup
//! takes it with the database, and moving a workspace is moving a folder.
//! Pointing at a file elsewhere on the machine would make a cover that works
//! until the day you tidy your downloads.
//!
//! Inside `media/` a file is named by the asset's id and the extension it
//! arrived with. Nothing outside can rename it into a collision, and nothing
//! inside has to ask what to do when two people attach `cover.png`. The name
//! it arrived under is kept in the row and shown: it is what a person
//! recognises, and what a generator wrote in it.

use std::path::{Component, Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::minted::Minted;
use crate::profile::config::{Bringing, Subfolders};

pub mod home;

/// What an asset is for, as the application reads it.
///
/// A word rather than a vocabulary of the profile: unlike a kind of shot or a
/// kind of note, this is not the craft's word for something it judges — it is
/// how the application decides what to *show*. A cover goes in the header, a
/// reference goes in the gallery.
pub const COVER: &str = "cover";

/// A picture a generator gave back for a work's cover and not chosen - or
/// chosen once and set aside since (v0.88). The Cover tab shows them beside
/// the final one; the catalogue, the calendar and the header show only the
/// cover.
pub const CANDIDATE: &str = "candidate";

/// A picture written into a note's body - pasted into the text, and named
/// there by the file it was stored as: `![](media/<id>.png)` (v0.93, ADR
/// 0058). It belongs to the note, goes to the trash with it, and is not one
/// of a card's pictures: the gallery of a card shows what the card *is*, the
/// body shows what was written about it.
pub const INLINE: &str = "inline";

/// How a note's body names a file of the workspace: the folder the files are
/// kept in, relative to the workspace, before the stored name.
pub const BODY_PREFIX: &str = "media/";

/// A file attached to a work, a release, a style brick or a card of the
/// canon.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
pub struct Asset {
    pub id: String,
    pub profile_id: String,
    pub work_id: Option<String>,
    pub release_id: Option<String>,
    /// What it is for: `cover`, or a plain attachment.
    pub kind: String,
    /// Where the bytes are, absolute, inside the workspace's `media/`.
    pub path: String,
    /// What a person calls it. The original file name when they called it
    /// nothing.
    pub label: Option<String>,
    /// The name the file arrived under — what the world outside calls it.
    pub original_name: Option<String>,
    /// The style brick it is a reference for, when it is one (ADR 0031).
    pub style_brick_id: Option<String>,
    /// The card of the canon it is a picture of (ADR 0043). Its role -
    /// portrait, reference, outfit - is `kind`.
    pub note_id: Option<String>,
    /// The one fact of that card it shows: an outfit, a variant of a mark.
    pub canon_fact_id: Option<String>,
    /// The trial of an experiment it is a take of: what a generator gave
    /// when the trial was run, heard to judge it (ADR 0061).
    pub trial_id: Option<String>,
    pub created_at: String,
    /// How large the stored file is, in bytes - read off the disk when the
    /// row is, never kept: the file is the fact, and a number beside it
    /// would be a second one (FR-14). Nought when the file is not there.
    #[serde(default)]
    pub size_bytes: u64,
    /// When the stored file last changed, as RFC 3339; absent when the
    /// system does not say or the file is not there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub modified_at: Option<String>,
}

/// What to attach, and to what.
#[derive(Debug, Clone, Default, Serialize, Deserialize, ts_rs::TS)]
#[ts(optional_fields)]
pub struct NewAsset {
    #[serde(default)]
    pub work_id: Option<String>,
    #[serde(default)]
    pub release_id: Option<String>,
    /// The style brick this is a reference for.
    #[serde(default)]
    pub style_brick_id: Option<String>,
    /// The card of the canon this is a picture of.
    #[serde(default)]
    pub note_id: Option<String>,
    /// The fact of the card it shows. Names the card by itself: a picture of
    /// an outfit is a picture of the person wearing it.
    #[serde(default)]
    pub canon_fact_id: Option<String>,
    /// The trial this is a take of.
    #[serde(default)]
    pub trial_id: Option<String>,
    /// `attachment` when omitted; on a card, one of its picture roles
    /// (`reference` when omitted).
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub label: Option<String>,
}

/// The kind an asset takes when nothing says otherwise.
const ATTACHMENT: &str = "attachment";

/// The role a picture of a card takes when nothing says otherwise: what a
/// generator is handed beside the description.
const REFERENCE: &str = "reference";

const SELECT: &str = "SELECT id, profile_id, work_id, release_id, kind, path, label, \
     original_name, style_brick_id, note_id, canon_fact_id, created_at, trial_id FROM asset";

/// Copy a file into the workspace and record it.
pub fn attach(
    conn: &Connection,
    profile_id: &str,
    media_dir: &Path,
    source: &Path,
    new: NewAsset,
) -> Result<Asset> {
    attach_minted(conn, profile_id, media_dir, source, new, Minted::fresh())
}

/// Copy and record with the id and moment already decided — the seam a
/// replay comes back through, see ADR 0014.
///
/// The copy happens before the row: a row pointing at a file that was never
/// written is a broken cover, while a file with no row is a stray byte in a
/// directory nobody reads. Of the two, the stray byte is the one a person
/// never notices.
pub fn attach_minted(
    conn: &Connection,
    profile_id: &str,
    media_dir: &Path,
    source: &Path,
    new: NewAsset,
    minted: Minted,
) -> Result<Asset> {
    arrive(
        conn,
        profile_id,
        media_dir,
        Arrival::File(source),
        new,
        minted,
    )
}

/// Record a file brought as `name` for a work as a hard link of `twin`, a
/// file of the space's media folder that holds the same bytes (v0.191): a
/// name of its own in the work's folder, and no more bytes on the disk.
/// Where the disk makes no link, the bytes are copied.
pub fn attach_linked_minted(
    conn: &Connection,
    profile_id: &str,
    media_dir: &Path,
    name: &str,
    twin: &Path,
    new: NewAsset,
    minted: Minted,
) -> Result<Asset> {
    arrive(
        conn,
        profile_id,
        media_dir,
        Arrival::Linked { name, twin },
        new,
        minted,
    )
}

/// Where the bytes of a file being attached come from.
#[derive(Debug, Clone, Copy)]
enum Arrival<'a> {
    /// A file on the disk: copied or moved in, or named where it lies.
    File(&'a Path),
    /// A file the space holds, linked in under the name of the one brought.
    Linked { name: &'a str, twin: &'a Path },
}

fn arrive(
    conn: &Connection,
    profile_id: &str,
    media_dir: &Path,
    arrival: Arrival<'_>,
    new: NewAsset,
    minted: Minted,
) -> Result<Asset> {
    // The name the file is brought by, and the file its bytes are read from.
    let (source, bytes) = match arrival {
        Arrival::File(path) => (path, path),
        Arrival::Linked { name, twin } => (Path::new(name), twin),
    };
    let mut new = new;
    // A picture of a fact is a picture of its card: the card is what the
    // trash takes it with and what the gallery shows it on.
    if let Some(fact_id) = new.canon_fact_id.as_deref() {
        let fact = crate::canon::fact::get(conn, fact_id)?
            .ok_or_else(|| Error::not_found("fact", fact_id))?;
        if new.note_id.as_deref().is_some_and(|id| id != fact.note_id) {
            return Err(Error::refused("asset.factOfAnotherCard"));
        }
        new.note_id = Some(fact.note_id);
    }
    // A file belongs to something. Left hanging on nothing it is a byte in a
    // directory with no screen that shows it and no deletion that takes it.
    if new.work_id.is_none()
        && new.release_id.is_none()
        && new.style_brick_id.is_none()
        && new.note_id.is_none()
        && new.trial_id.is_none()
    {
        return Err(Error::refused("asset.needsOwner"));
    }
    if let Some(note_id) = new.note_id.as_deref() {
        let card =
            crate::note::get(conn, note_id)?.ok_or_else(|| Error::not_found("note", note_id))?;
        if card.profile_id != profile_id {
            return Err(Error::refused("asset.cardOtherWorkspace")
                .param("title", card.title.unwrap_or_default()));
        }
        let role = new
            .kind
            .as_deref()
            .map(str::trim)
            .filter(|role| !role.is_empty())
            .unwrap_or(REFERENCE)
            .to_owned();
        // A picture in the body of any note, a card's included, is the
        // note's own; a role is what a picture of a card has.
        if role != INLINE {
            check_role(&role)?;
        }
        new.kind = Some(role);
    } else if new.kind.as_deref().map(str::trim) == Some(INLINE) {
        // Written into a body, and only a note has one that shows it.
        return Err(Error::refused("asset.inlineNeedsNote"));
    }
    if let Some(work_id) = new.work_id.as_deref() {
        let work =
            crate::work::get(conn, work_id)?.ok_or_else(|| Error::not_found("work", work_id))?;
        if work.profile_id != profile_id {
            return Err(Error::refused("asset.workOtherWorkspace").param("title", work.title));
        }
    }
    if let Some(brick_id) = new.style_brick_id.as_deref() {
        let brick = crate::style_brick::get(conn, brick_id)?
            .ok_or_else(|| Error::not_found("style", brick_id))?;
        if brick.profile_id != profile_id {
            return Err(Error::refused("asset.styleOtherWorkspace").param("name", brick.name));
        }
    }
    if let Some(trial_id) = new.trial_id.as_deref() {
        crate::lab::trial::get(conn, trial_id)?
            .filter(|trial| trial.profile_id == profile_id)
            .ok_or_else(|| Error::not_found("trial", trial_id))?;
    }

    if !bytes.is_file() {
        return Err(Error::refused("asset.fileMissing").param("path", bytes.display().to_string()));
    }
    let original_name = source
        .file_name()
        .map(|name| name.to_string_lossy().into_owned());
    let kind = new
        .kind
        .clone()
        .map(|kind| kind.trim().to_owned())
        .filter(|kind| !kind.is_empty())
        .unwrap_or_else(|| ATTACHMENT.to_owned());

    // A work's file goes to the work's folder under the media folder, and a
    // file already under it is named where it lies (v0.164, FR-04 4.3);
    // what has no folder there - a style's picture, a card's, a work of a
    // space with no media folder - is copied into the space's own `media/`,
    // in a folder of its owner's under the name it came by (v0.258, ADR
    // 0153). A picture written into a text stays at the top, by its id: the
    // text links it there.
    let (stored, landed) = match placement(conn, profile_id, &new, &kind, source) {
        Some(Placement::InPlace(path)) => (path, Landed::InPlace),
        Some(Placement::Into(path)) => {
            let landed = match arrival {
                Arrival::File(source) => bring_into(conn, profile_id, source, &path)?,
                Arrival::Linked { twin, .. } => link_into(twin, &path)?,
            };
            (path, landed)
        }
        None => {
            let home = home::of(
                conn,
                home::Owners {
                    profile_id,
                    kind: &kind,
                    work_id: new.work_id.as_deref(),
                    release_id: new.release_id.as_deref(),
                    style_brick_id: new.style_brick_id.as_deref(),
                    note_id: new.note_id.as_deref(),
                    trial_id: new.trial_id.as_deref(),
                },
                &mut home::Cards::default(),
            )?;
            let stored = match &home {
                Some(home) => home::place_for(
                    conn,
                    media_dir,
                    home,
                    original_name.as_deref().unwrap_or_default(),
                )?,
                None => media_dir.join(stored_name(minted.id(), source)),
            };
            // Never over a file that is already there. In a thing's folder
            // the name was made free; at the top the name is the asset's id,
            // so a collision means this id is taken — by a row being
            // replayed, or by a mistake — and copying over it would destroy
            // bytes another row points at. Found by the test that refuses the
            // same id twice.
            if stored.exists() {
                return Err(Error::Internal(format!(
                    "the workspace already holds a file for `{}`",
                    minted.id()
                )));
            }
            if let Err(cause) = std::fs::copy(bytes, &stored) {
                // A copy cut short is no file of anyone's, and the folder
                // made for it holds nothing then.
                let _ = std::fs::remove_file(&stored);
                home::prune(media_dir, &stored);
                return Err(Error::refused("asset.copyFailed")
                    .param("path", bytes.display().to_string())
                    .param("cause", cause.to_string()));
            }
            (stored, Landed::Copied)
        }
    };
    let label = new
        .label
        .map(|label| label.trim().to_owned())
        .filter(|label| !label.is_empty());

    let written = conn.execute(
        "INSERT INTO asset (id, profile_id, work_id, release_id, kind, path, label, original_name,
             style_brick_id, note_id, canon_fact_id, created_at, trial_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        params![
            minted.id(),
            profile_id,
            new.work_id,
            new.release_id,
            kind,
            stored.to_string_lossy(),
            label,
            original_name,
            new.style_brick_id,
            new.note_id,
            new.canon_fact_id,
            minted.at(),
            new.trial_id
        ],
    );
    if let Err(cause) = written {
        // The row is what makes the copy an asset; without it the file is
        // litter, and litter in the workspace's own directory is litter a
        // backup carries forever. A file named where it lay is the
        // person's, and stays; a file moved in goes back where it was.
        match landed {
            // A link taken away is one name of the file: the other stays.
            Landed::Copied | Landed::Linked => {
                let _ = std::fs::remove_file(&stored);
                // A thing's folder made for it goes too; outside the
                // space's own `media/` this leaves everything be.
                home::prune(media_dir, &stored);
            }
            Landed::Moved => {
                let _ = crate::folder::move_file(&stored, source);
            }
            Landed::InPlace => {}
        }
        return Err(cause.into());
    }
    // Its small pictures are made now, off this thread: the chip and the
    // tile that show it first find them ready (v0.259).
    crate::thumb::warm(&stored);
    // A space that sends its new files sends this one a little after the
    // last of its batch (v0.261): a file in its own `media/` is no file of
    // the media folder's, and is let be there.
    crate::cloud::send_new::brought(&stored);

    // A cover attached is the cover chosen: the one before it is a
    // candidate from now on, as [`choose_cover`] leaves it (v0.189). Until
    // then the older cover kept its kind and only stood behind the newer,
    // and the Files tab drew it as a cover that was not one.
    if kind == COVER && new.work_id.is_some() {
        choose_cover(conn, minted.id(), minted.at())?;
    }
    // Whose idea it is a picture of is known now and never again: the next
    // idea taken into the constructor changes the cover (v1.0).
    if let Some(work_id) = new.work_id.as_deref()
        && (kind == COVER || kind == CANDIDATE)
    {
        crate::cover::idea::pictured(conn, work_id, minted.id())?;
    }

    get(conn, minted.id())?.ok_or_else(|| Error::not_found("asset", minted.id()))
}

/// Where a file attached to a work lands, when it is not the space's own
/// `media/`.
enum Placement {
    /// It already lies under the media folder: named where it is, no copy.
    InPlace(PathBuf),
    /// Copied into the work's folder, here - a name nothing else holds.
    Into(PathBuf),
}

/// The folder inside a work's folder a file of this kind goes to (FR-04
/// 4.2): the space's own for the role, since v0.191 - a clip and a sound
/// by what they are when they play no role. A step that climbs, or holds
/// what no folder name may, is passed over.
fn subfolder_for(dir: &Path, subfolders: &Subfolders, kind: &str, file_name: &str) -> PathBuf {
    use crate::media_kind::{MediaKind, by_name};
    let steps = match kind {
        COVER => &subfolders.cover,
        CANDIDATE => &subfolders.candidate,
        _ => match by_name(file_name) {
            MediaKind::Video => &subfolders.video,
            MediaKind::Audio => &subfolders.audio,
            _ => &subfolders.raw,
        },
    };
    steps
        .split(['/', '\\'])
        .map(crate::folder::as_name)
        .filter(|step| !step.is_empty() && step != "." && step != "..")
        .fold(dir.to_path_buf(), |path, step| path.join(step))
}

/// How a file came to be where its record names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Landed {
    /// Named where it lay.
    InPlace,
    Copied,
    /// Taken from where it was.
    Moved,
    /// A new name of a file the space holds.
    Linked,
}

/// Bring a file into a work's folder (v0.191): copied, or - where the space
/// moves what it brings in - moved, unless a record names it where it lies:
/// moving that one would take the file from under its record.
fn bring_into(conn: &Connection, profile_id: &str, source: &Path, to: &Path) -> Result<Landed> {
    let moving = crate::profile::config_for(conn, profile_id)?.files().bring == Bringing::Move
        && !recorded_at(conn, source)?;
    let done = if moving {
        crate::folder::move_file(source, to).map(|()| Landed::Moved)
    } else {
        std::fs::copy(source, to)
            .map(|_| Landed::Copied)
            .map_err(|cause| cause.to_string())
    };
    done.map_err(|cause| {
        Error::refused("asset.copyFailed")
            .param("path", source.display().to_string())
            .param("cause", cause)
    })
}

/// A hard link of `twin` at `to`, or a copy where the disk makes none - a
/// media folder spread over two drives.
fn link_into(twin: &Path, to: &Path) -> Result<Landed> {
    if std::fs::hard_link(twin, to).is_ok() {
        return Ok(Landed::Linked);
    }
    std::fs::copy(twin, to)
        .map(|_| Landed::Copied)
        .map_err(|cause| {
            Error::refused("asset.copyFailed")
                .param("path", twin.display().to_string())
                .param("cause", cause.to_string())
        })
}

/// Whether a record names the file at `path`.
fn recorded_at(conn: &Connection, path: &Path) -> Result<bool> {
    let paths: Vec<String> = conn
        .prepare("SELECT path FROM asset")?
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(paths
        .iter()
        .any(|one| crate::folder::same_place(Path::new(one), path)))
}

/// What a file is to its work, as its name says it.
fn role_of(kind: &str, file_name: &str) -> crate::naming::Role {
    use crate::media_kind::{MediaKind, by_name};
    use crate::naming::Role;
    match kind {
        COVER => Role::Cover,
        CANDIDATE => Role::Candidate,
        crate::scene_frame::FRAME => Role::Still,
        crate::scene_frame::VIDEO => Role::Clip,
        _ => match by_name(file_name) {
            MediaKind::Audio => Role::Audio,
            MediaKind::Video => Role::Video,
            MediaKind::Image => Role::Picture,
            MediaKind::Other => Role::File,
        },
    }
}

/// The work a file belongs to, for the folder it can lie in: the work it is
/// attached to, or the work of the release it is attached to. Nothing for a
/// file of no work - a style's picture, a card's: they have no folder.
fn owning_work(
    conn: &Connection,
    work_id: Option<&str>,
    release_id: Option<&str>,
) -> Result<Option<String>> {
    match (work_id, release_id) {
        (Some(id), _) => Ok(Some(id.to_owned())),
        (None, Some(release)) => Ok(crate::release::get(conn, release)?.map(|found| found.work_id)),
        _ => Ok(None),
    }
}

/// Where a file attached to a work goes on disk (v0.164): nowhere special
/// when the space has no media folder, the file belongs to no work, or the
/// work's folder cannot be named - the space's `media/` then, as before.
fn placement(
    conn: &Connection,
    profile_id: &str,
    new: &NewAsset,
    kind: &str,
    source: &Path,
) -> Option<Placement> {
    let work_id = owning_work(conn, new.work_id.as_deref(), new.release_id.as_deref()).ok()??;
    let root = crate::folder::root(conn, profile_id).ok()??;
    let root = Path::new(&root);
    if !root.is_dir() {
        return None;
    }
    if crate::folder::lies_under(source, root) {
        return Some(Placement::InPlace(source.to_path_buf()));
    }
    let name = source.file_name()?.to_string_lossy().into_owned();
    into_work_folder(conn, profile_id, &work_id, kind, &name)
        .ok()
        .map(Placement::Into)
}

/// The place in a work's folder a file of this kind called `file_name`
/// takes: the folder made when it is not there yet (FR-04), the subfolder
/// for the kind below it - or, in a folder many works share, the folder
/// itself with the file named after the work (v0.164) - and a name nothing
/// there holds yet.
///
/// One answer for a file arriving and for a file kilna kept in `media/`
/// sent to the folder afterwards, so the two never put the same take in two
/// different places. Refused as [`crate::folder::ensure`] refuses - no media
/// folder, a template the work cannot fill - so a person asking for the
/// move is told why there is nowhere to move to.
fn into_work_folder(
    conn: &Connection,
    profile_id: &str,
    work_id: &str,
    kind: &str,
    file_name: &str,
) -> Result<PathBuf> {
    let work = crate::work::get(conn, work_id)?.ok_or_else(|| Error::not_found("work", work_id))?;
    let config = crate::profile::config_for(conn, profile_id)?;
    let folder = crate::folder::ensure(conn, &config, &work)?;
    let dir = PathBuf::from(
        folder
            .path
            .ok_or_else(|| Error::refused("asset.noFolder"))?,
    );
    // A folder many works share names a work's files after it.
    if let Some(prefix) = crate::folder::named_prefix(conn, &config, &work) {
        made(&dir)?;
        return Ok(crate::folder::free_name(
            &dir,
            &crate::folder::name_after(&prefix, file_name),
        ));
    }
    let files = config.files();
    let dir = subfolder_for(&dir, &files.subfolders, kind, file_name);
    made(&dir)?;
    let path = Path::new(file_name);
    let filling = crate::naming::Filling::of(
        &config,
        &work,
        role_of(kind, file_name),
        &path
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default(),
    );
    let extension = path
        .extension()
        .map(|extension| extension.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(crate::naming::name_in(
        &dir,
        &files.naming,
        &filling,
        &extension,
    ))
}

/// A folder made, or the refusal that says why it could not be.
fn made(dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir).map_err(|cause| {
        Error::refused("folder.createFailed")
            .param("path", dir.display().to_string())
            .param("cause", cause.to_string())
    })
}

/// Whether kilna keeps these bytes itself - a copy in the space's own
/// `media/` - and so may remove them once nothing names them. A file in a
/// work's folder, or anywhere else, is the person's: taking a row off it
/// never touches the disk (v0.164, FR-04 4.3). A space held in memory has no
/// `media/` of its own; there every file is the test's copy.
pub fn kept_by_kilna(conn: &Connection, path: &str) -> bool {
    match crate::state::media_dir_of(conn) {
        Ok(media) => crate::folder::lies_under(Path::new(path), &media),
        Err(_) => true,
    }
}

/// Take a picture straight from the clipboard.
///
/// The same arrival as [`attach`], with the bytes written to a holding file
/// first so there is one path into the workspace rather than two: a pasted
/// reference is copied in, named by its id and remembered under the name it
/// came with, exactly as a chosen file is (ADR 0027).
pub fn attach_bytes(
    conn: &Connection,
    profile_id: &str,
    media_dir: &Path,
    bytes: &[u8],
    name: &str,
    new: NewAsset,
) -> Result<Asset> {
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

    attach(conn, profile_id, media_dir, &source, new)
}

/// How a note's body names this file: `media/<stored name>` - relative to
/// the workspace, so the text reads the same in an export that carries the
/// `media/` folder beside it.
pub fn body_link(asset: &Asset) -> String {
    let stored = Path::new(&asset.path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    format!("{BODY_PREFIX}{stored}")
}

/// The stored names a body links to with `media/<name>`: what an export has
/// to carry beside the text. Only a bare name counts - one that would step
/// out of `media/` names nothing the workspace keeps.
pub fn linked_from(body: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = body;
    let opening = format!("]({BODY_PREFIX}");
    while let Some(at) = rest.find(&opening) {
        rest = &rest[at + opening.len()..];
        let end = rest.find([')', ' ', '\n']).unwrap_or(rest.len());
        let name = &rest[..end];
        let bare = !name.is_empty() && !name.contains(['/', '\\']) && name != "." && name != "..";
        if bare && !found.iter().any(|have| have == name) {
            found.push(name.to_owned());
        }
        rest = &rest[end..];
    }
    found
}

/// The name a file takes inside `media/`: the asset's id, and the extension
/// it arrived with so that anything reading the directory still knows what it
/// is holding.
fn stored_name(id: &str, source: &Path) -> String {
    match source.extension().and_then(|ext| ext.to_str()) {
        Some(ext) if !ext.is_empty() => format!("{id}.{}", ext.to_lowercase()),
        _ => id.to_owned(),
    }
}

pub fn get(conn: &Connection, id: &str) -> Result<Option<Asset>> {
    let mut statement = conn.prepare(&format!("{SELECT} WHERE id = ?1"))?;
    let row = statement.query_row(params![id], read).optional()?;
    Ok(row)
}

/// Everything attached to a work, oldest first.
pub fn for_work(conn: &Connection, work_id: &str) -> Result<Vec<Asset>> {
    let mut statement = conn.prepare(&format!(
        "{SELECT} WHERE work_id = ?1 ORDER BY created_at, rowid"
    ))?;
    let rows = statement
        .query_map(params![work_id], read)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// The references of a style brick, oldest first — the pictures its
/// description was written from, and the ones handed to a generator with it.
/// The takes of a trial, oldest first: the order they came back in.
pub fn for_trial(conn: &Connection, trial_id: &str) -> Result<Vec<Asset>> {
    let mut statement = conn.prepare(&format!(
        "{SELECT} WHERE trial_id = ?1 ORDER BY created_at, rowid"
    ))?;
    let rows = statement
        .query_map(params![trial_id], read)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

pub fn for_style_brick(conn: &Connection, style_brick_id: &str) -> Result<Vec<Asset>> {
    let mut statement = conn.prepare(&format!(
        "{SELECT} WHERE style_brick_id = ?1 ORDER BY created_at, rowid"
    ))?;
    let rows = statement
        .query_map(params![style_brick_id], read)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// The pictures of a card of the canon, its facts' included, oldest first -
/// not the ones pasted into its body, which the body shows where they were
/// written.
pub fn for_card(conn: &Connection, note_id: &str) -> Result<Vec<Asset>> {
    let mut statement = conn.prepare(&format!(
        "{SELECT} WHERE note_id = ?1 AND kind <> ?2 ORDER BY created_at, rowid"
    ))?;
    let rows = statement
        .query_map(params![note_id, INLINE], read)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// The files written into the body of a note, oldest first.
pub fn in_body(conn: &Connection, note_id: &str) -> Result<Vec<Asset>> {
    let mut statement = conn.prepare(&format!(
        "{SELECT} WHERE note_id = ?1 AND kind = ?2 ORDER BY created_at, rowid"
    ))?;
    let rows = statement
        .query_map(params![note_id, INLINE], read)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// A role a picture of a card can have.
fn check_role(role: &str) -> Result<()> {
    if crate::canon::fact::PICTURE_ROLES.contains(&role) {
        return Ok(());
    }
    Err(Error::refused("asset.unknownRole").param("role", role))
}

/// Give a picture of a card another role - the reference that turned out to
/// be the portrait. Only a card's pictures have roles to change; a cover is a
/// cover by what it was attached as.
pub fn set_role(conn: &Connection, id: &str, role: &str) -> Result<Asset> {
    let found = get(conn, id)?.ok_or_else(|| Error::not_found("asset", id))?;
    if found.note_id.is_none() {
        return Err(Error::refused("asset.roleOnlyOnCards"));
    }
    let role = role.trim();
    check_role(role)?;
    conn.execute(
        "UPDATE asset SET kind = ?2 WHERE id = ?1",
        params![id, role],
    )?;
    get(conn, id)?.ok_or_else(|| Error::not_found("asset", id))
}

/// Make a picture of a work its cover: it becomes the work's one cover, and
/// every other cover of the work a candidate again.
///
/// One cover, not the newest of several: the final picture is a choice
/// among the candidates, and a choice that a later attachment silently
/// overrode would be no choice. Any picture of the work may be chosen
/// (v0.189) - a candidate, a still of a scene, a picture lying in its
/// folder - not only a candidate: the Files tab offers it on every picture,
/// and refusing most of them was an offer the backend did not keep.
/// Returns each picture whose kind changed with the kind it had, for the
/// undo. `at` is kept on the one chosen: the day the cover changed, which
/// the catalogue tells and the day the file came in does not (v0.235).
pub fn choose_cover(conn: &Connection, id: &str, at: &str) -> Result<Vec<(String, String)>> {
    let chosen = get(conn, id)?.ok_or_else(|| Error::not_found("asset", id))?;
    let Some(work_id) = chosen.work_id.as_deref() else {
        return Err(Error::refused("asset.coverOnlyOnWorks"));
    };
    if chosen.kind != COVER && chosen.kind != CANDIDATE && !is_picture(&chosen) {
        return Err(Error::refused("asset.notAPicture"));
    }
    let mut changed = Vec::new();
    for other in for_work(conn, work_id)? {
        let wanted = if other.id == chosen.id {
            COVER
        } else if other.kind == COVER {
            CANDIDATE
        } else {
            continue;
        };
        if other.kind != wanted {
            conn.execute(
                "UPDATE asset SET kind = ?2, chosen_at = iif(?2 = ?4, ?3, chosen_at)
                  WHERE id = ?1",
                params![other.id, wanted, at, COVER],
            )?;
            changed.push((other.id, other.kind));
        }
    }
    Ok(changed)
}

/// Put pictures back to the kinds they had: the undo of [`choose_cover`].
/// Any kind a work's file has - the still of a scene chosen as the cover is a
/// still again - and none a work's file never has: a note's inline picture,
/// a card's role. A picture that is no cover again forgets when it was made
/// one; the cover that comes back kept its moment while it was set aside.
pub fn restore_kinds(conn: &Connection, kinds: &[(String, String)]) -> Result<()> {
    for (id, kind) in kinds {
        if kind.trim().is_empty()
            || kind == INLINE
            || crate::canon::fact::PICTURE_ROLES.contains(&kind.as_str())
        {
            return Err(Error::refused("asset.notAPicture"));
        }
        conn.execute(
            "UPDATE asset SET kind = ?2, chosen_at = iif(?2 = ?3, chosen_at, NULL)
              WHERE id = ?1",
            params![id, kind, COVER],
        )?;
    }
    Ok(())
}

/// Call a file something (FR-14): what a person reads it as in every list
/// of files, while the name it arrived under stays beside it. Trimmed;
/// nothing, or only spaces, takes the label away, and the file is shown by
/// the name it came with again. The bytes are not touched - a label is the
/// workspace's word for a file, not its name on the disk.
pub fn set_label(conn: &Connection, id: &str, label: Option<&str>) -> Result<Asset> {
    get(conn, id)?.ok_or_else(|| Error::not_found("asset", id))?;
    let label = label.map(str::trim).filter(|label| !label.is_empty());
    conn.execute(
        "UPDATE asset SET label = ?2 WHERE id = ?1",
        params![id, label],
    )?;
    get(conn, id)?.ok_or_else(|| Error::not_found("asset", id))
}

/// The name a file is shown by: its label, else the name it arrived under,
/// else the name it is stored as.
pub fn shown_name(asset: &Asset) -> String {
    asset
        .label
        .clone()
        .or_else(|| asset.original_name.clone())
        .unwrap_or_else(|| {
            Path::new(&asset.path)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default()
        })
}

/// Whether a file is a picture by the ending of the name it arrived under,
/// or the one it is stored as: what a cover can be.
pub fn is_picture(asset: &Asset) -> bool {
    is_picture_name(asset.original_name.as_deref().unwrap_or(&asset.path))
}

/// Whether a file of this name is a picture, by its ending.
pub fn is_picture_name(name: &str) -> bool {
    Path::new(name)
        .extension()
        .and_then(|ending| ending.to_str())
        .is_some_and(|ending| {
            crate::scene_frame::PICTURES
                .iter()
                .any(|picture| picture.eq_ignore_ascii_case(ending))
        })
}

/// Point every row naming the file at `from` - and every row the trash keeps
/// that names it - at `to`, after it was renamed on disk or found again
/// somewhere else (v0.189). The rows of a cloned video share a file (v0.69),
/// and a rename that left one of them behind would break the other's
/// picture. Returns how many paths changed.
pub fn repoint_file(conn: &Connection, from: &Path, to: &Path) -> Result<usize> {
    Ok(repoint_file_recorded(conn, from, to)?.len())
}

/// The rows a repoint changed, by id: the records, and the trash's entries
/// with the places in each - so that it can be taken back exactly, and a row
/// that named the other file all along is left alone (v0.190).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Repointed {
    pub assets: Vec<String>,
    pub deletions: Vec<(String, Vec<usize>)>,
}

impl Repointed {
    pub fn len(&self) -> usize {
        self.assets.len()
            + self
                .deletions
                .iter()
                .map(|(_, rows)| rows.len())
                .sum::<usize>()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Point every row naming a file one of `moves` took away - live and in the
/// trash - at where it went, the tables read once for all of them: what
/// moving a space's files into their folders needs, where a reading a file
/// would be thousands (v0.258). How many paths changed.
pub fn repoint_files(conn: &Connection, moves: &[(PathBuf, PathBuf)]) -> Result<usize> {
    let went: std::collections::HashMap<Vec<String>, String> = moves
        .iter()
        .filter_map(|(from, to)| {
            Some((
                crate::folder::steps_of_path(from)?,
                to.to_string_lossy().into_owned(),
            ))
        })
        .collect();
    if went.is_empty() {
        return Ok(0);
    }
    let moved = |path: &str| {
        crate::folder::steps_of_path(Path::new(path)).and_then(|steps| went.get(&steps).cloned())
    };
    let mut changed = 0;
    let rows: Vec<(String, String)> = conn
        .prepare("SELECT id, path FROM asset")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (id, path) in rows {
        if let Some(here) = moved(&path) {
            conn.execute(
                "UPDATE asset SET path = ?2 WHERE id = ?1",
                params![id, here],
            )?;
            changed += 1;
        }
    }
    let entries: Vec<(String, String)> = conn
        .prepare(
            "SELECT id, snapshot FROM deletion \
              WHERE json_type(snapshot, '$.asset') = 'array'",
        )?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (id, raw) in entries {
        let mut snapshot: serde_json::Value = serde_json::from_str(&raw)?;
        let mut touched = false;
        if let Some(rows) = snapshot
            .get_mut("asset")
            .and_then(serde_json::Value::as_array_mut)
        {
            for row in rows {
                if let Some(here) = row
                    .get("path")
                    .and_then(serde_json::Value::as_str)
                    .and_then(moved)
                {
                    row["path"] = serde_json::Value::String(here);
                    touched = true;
                    changed += 1;
                }
            }
        }
        if touched {
            conn.execute(
                "UPDATE deletion SET snapshot = ?2 WHERE id = ?1",
                params![id, serde_json::to_string(&snapshot)?],
            )?;
        }
    }
    Ok(changed)
}

/// [`repoint_file`], saying which rows it changed.
pub fn repoint_file_recorded(conn: &Connection, from: &Path, to: &Path) -> Result<Repointed> {
    let to_text = to.to_string_lossy().into_owned();
    let same = |path: &str| crate::folder::same_place(Path::new(path), from);
    let mut changed = Repointed::default();
    let rows: Vec<(String, String)> = conn
        .prepare("SELECT id, path FROM asset")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (id, path) in rows {
        if same(&path) {
            conn.execute(
                "UPDATE asset SET path = ?2 WHERE id = ?1",
                params![id, to_text],
            )?;
            changed.assets.push(id);
        }
    }
    let entries: Vec<(String, String)> = conn
        .prepare(
            "SELECT id, snapshot FROM deletion \
              WHERE json_type(snapshot, '$.asset') = 'array'",
        )?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (id, raw) in entries {
        let mut snapshot: serde_json::Value = serde_json::from_str(&raw)?;
        let mut touched = Vec::new();
        if let Some(rows) = snapshot
            .get_mut("asset")
            .and_then(serde_json::Value::as_array_mut)
        {
            for (at, row) in rows.iter_mut().enumerate() {
                if row
                    .get("path")
                    .and_then(serde_json::Value::as_str)
                    .is_some_and(same)
                {
                    row["path"] = serde_json::Value::String(to_text.clone());
                    touched.push(at);
                }
            }
        }
        if !touched.is_empty() {
            conn.execute(
                "UPDATE deletion SET snapshot = ?2 WHERE id = ?1",
                params![id, serde_json::to_string(&snapshot)?],
            )?;
            changed.deletions.push((id, touched));
        }
    }
    Ok(changed)
}

/// Point the rows a repoint changed back at `to` - the undo of
/// [`repoint_file_recorded`]. A row since gone is passed over.
pub fn point_back(conn: &Connection, repointed: &Repointed, to: &Path) -> Result<()> {
    let to_text = to.to_string_lossy().into_owned();
    for id in &repointed.assets {
        conn.execute(
            "UPDATE asset SET path = ?2 WHERE id = ?1",
            params![id, to_text],
        )?;
    }
    for (id, rows) in &repointed.deletions {
        let raw: Option<String> = conn
            .query_row(
                "SELECT snapshot FROM deletion WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .optional()?;
        let Some(raw) = raw else { continue };
        let mut snapshot: serde_json::Value = serde_json::from_str(&raw)?;
        if let Some(listed) = snapshot
            .get_mut("asset")
            .and_then(serde_json::Value::as_array_mut)
        {
            for &at in rows {
                if let Some(row) = listed.get_mut(at) {
                    row["path"] = serde_json::Value::String(to_text.clone());
                }
            }
        }
        conn.execute(
            "UPDATE deletion SET snapshot = ?2 WHERE id = ?1",
            params![id, serde_json::to_string(&snapshot)?],
        )?;
    }
    Ok(())
}

/// Point one row at another place, its bytes untouched: a file that went
/// missing, found again (v0.189).
pub fn set_path(conn: &Connection, id: &str, path: &Path) -> Result<Asset> {
    conn.execute(
        "UPDATE asset SET path = ?2 WHERE id = ?1",
        params![id, path.to_string_lossy()],
    )?;
    get(conn, id)?.ok_or_else(|| Error::not_found("asset", id))
}

/// What a row calls its file after the file was renamed on disk (v0.189):
/// the new name is the name it is known by, and a label - the workspace's
/// word for a file of its own `media/` - is not kept beside it.
pub fn set_names(
    conn: &Connection,
    id: &str,
    original_name: Option<&str>,
    label: Option<&str>,
) -> Result<()> {
    conn.execute(
        "UPDATE asset SET original_name = ?2, label = ?3 WHERE id = ?1",
        params![id, original_name, label],
    )?;
    Ok(())
}

/// Where a file kilna keeps in the space's `media/` goes when it is sent to
/// its work's folder - the opposite of "copy into the workspace" (FR-14).
///
/// The place a file of its kind would have taken had it arrived with the
/// folder already there ([`into_work_folder`]), named as the space names
/// what comes in - from the name it arrived with, or the name it is stored
/// as when it came with none. Refused when
/// the bytes are not kilna's to move - a file already in a work's folder,
/// or named where it lay, is the person's - when the file belongs to no
/// work, and when the work has no folder to receive it, with the reason the
/// folder gives.
pub fn folder_destination(conn: &Connection, profile_id: &str, asset: &Asset) -> Result<PathBuf> {
    if !kept_by_kilna(conn, &asset.path) {
        return Err(Error::refused("asset.notInWorkspace"));
    }
    if !Path::new(&asset.path).is_file() {
        return Err(Error::refused("asset.fileMissing").param("path", asset.path.clone()));
    }
    let work_id = owning_work(conn, asset.work_id.as_deref(), asset.release_id.as_deref())?
        .ok_or_else(|| Error::refused("asset.noWork"))?;
    let name = asset
        .original_name
        .clone()
        .filter(|name| !name.trim().is_empty())
        .or_else(|| {
            Path::new(&asset.path)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
        })
        .ok_or_else(|| Error::refused("asset.noFolder"))?;
    into_work_folder(conn, profile_id, &work_id, &asset.kind, &name)
}

/// Whether anything but the row `id` names these bytes: another row - a
/// cloned video hangs its rows on the same files (v0.69) - or an entry of
/// the trash that will put one back.
fn named_elsewhere(conn: &Connection, id: &str, path: &str) -> Result<bool> {
    let count: i64 = conn.query_row(
        "SELECT (SELECT COUNT(*) FROM asset WHERE path = ?1 AND id <> ?2)
              + (SELECT COUNT(*) FROM deletion, json_each(deletion.snapshot, '$.asset') AS a
                 WHERE json_extract(a.value, '$.path') = ?1)",
        params![path, id],
        |row| row.get(0),
    )?;
    Ok(count > 0)
}

/// Send the bytes of a row to `to` and point the row there. Answers whether
/// they were copied rather than moved: bytes another row, or the trash,
/// still names stay where those find them, and this row takes a copy of its
/// own - moving them would break a picture somebody else is looking at.
///
/// The row is written first and the bytes go last, so a move that fails
/// takes the row's change back with the unit it is part of; a row pointing
/// at a place the bytes never reached is the broken picture this avoids.
pub fn relocate(conn: &Connection, asset: &Asset, to: &Path) -> Result<bool> {
    let from = Path::new(&asset.path);
    if !from.is_file() {
        return Err(Error::refused("asset.fileMissing").param("path", asset.path.clone()));
    }
    let shared = named_elsewhere(conn, &asset.id, &asset.path)?;
    conn.execute(
        "UPDATE asset SET path = ?2 WHERE id = ?1",
        params![asset.id, to.to_string_lossy()],
    )?;
    if shared {
        std::fs::copy(from, to).map_err(|cause| {
            Error::refused("asset.moveFailed")
                .param("path", asset.path.clone())
                .param("cause", cause.to_string())
        })?;
    } else {
        crate::folder::move_file(from, to).map_err(|cause| {
            Error::refused("asset.moveFailed")
                .param("path", asset.path.clone())
                .param("cause", cause)
        })?;
        // A thing's folder in `media/` its last file left goes too (v0.258).
        if let Ok(media) = crate::state::media_dir_of(conn) {
            home::prune(&media, from);
        }
    }
    Ok(shared)
}

/// Bring a file sent to its work's folder back to the place in `media/` it
/// left: the undo of [`relocate`].
///
/// The bytes are found where the row says they are now, which is where the
/// move put them unless the work's folder has followed a rename since. Moved,
/// they go back; copied, the copy is taken away once the undo is committed
/// and the row points at the bytes it shared again. Refused when the file
/// is not where the row says, or the place it left is taken - putting the
/// row back over somebody else's bytes would be worse than not putting it
/// back. A row that is not there - a workspace rebuilt from the log has no
/// files, and so no rows for them - has nothing to put back.
pub fn put_back(conn: &Connection, id: &str, from: &Path, copied: bool) -> Result<()> {
    let Some(found) = get(conn, id)? else {
        return Ok(());
    };
    let at = PathBuf::from(&found.path);
    if !at.is_file() {
        return Err(Error::refused("undo.fileMoved").param("path", found.path.clone()));
    }
    if copied {
        if !from.is_file() {
            return Err(
                Error::refused("undo.fileMoved").param("path", from.to_string_lossy().into_owned())
            );
        }
        conn.execute(
            "UPDATE asset SET path = ?2 WHERE id = ?1",
            params![id, from.to_string_lossy()],
        )?;
        crate::db::unit::after_commit(conn, move |conn| {
            // The copy this row took, unless a row has come to name it since.
            let named: rusqlite::Result<i64> = conn.query_row(
                "SELECT COUNT(*) FROM asset WHERE path = ?1",
                params![at.to_string_lossy()],
                |row| row.get(0),
            );
            if matches!(named, Ok(0))
                && let Err(cause) = std::fs::remove_file(&at)
            {
                crate::log::warn(
                    "asset",
                    &format!("could not remove {}: {cause}", at.display()),
                );
            }
        });
        return Ok(());
    }
    if from.exists() {
        return Err(
            Error::refused("undo.fileMoved").param("path", from.to_string_lossy().into_owned())
        );
    }
    conn.execute(
        "UPDATE asset SET path = ?2 WHERE id = ?1",
        params![id, from.to_string_lossy()],
    )?;
    crate::folder::move_file(&at, from).map_err(|cause| {
        Error::refused("asset.moveFailed")
            .param("path", found.path.clone())
            .param("cause", cause)
    })
}

/// Point every row - and every row the trash keeps - that names a file
/// under `from` at the same file under `to`, after a work's folder moved
/// there on disk (a rename of its title, see
/// [`crate::folder::move_after_rename`]). Returns how many paths changed.
///
/// Past the log, as [`rebase`] is: a row's path is where the bytes are on
/// this machine, and a replay rebuilds no asset row to point anywhere.
pub fn repoint(conn: &Connection, from: &Path, to: &Path) -> Result<usize> {
    let moved = |path: &str| -> Option<String> {
        let rest = Path::new(path).strip_prefix(from).ok()?;
        Some(to.join(rest).to_string_lossy().into_owned())
    };

    let mut changed = 0;
    let rows: Vec<(String, String)> = conn
        .prepare("SELECT id, path FROM asset")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (id, path) in rows {
        if let Some(here) = moved(&path) {
            conn.execute(
                "UPDATE asset SET path = ?2 WHERE id = ?1",
                params![id, here],
            )?;
            changed += 1;
        }
    }

    let entries: Vec<(String, String)> = conn
        .prepare(
            "SELECT id, snapshot FROM deletion \
              WHERE json_type(snapshot, '$.asset') = 'array'",
        )?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (id, raw) in entries {
        let mut snapshot: serde_json::Value = serde_json::from_str(&raw)?;
        let mut touched = false;
        if let Some(rows) = snapshot
            .get_mut("asset")
            .and_then(serde_json::Value::as_array_mut)
        {
            for row in rows {
                let Some(here) = row
                    .get("path")
                    .and_then(serde_json::Value::as_str)
                    .and_then(moved)
                else {
                    continue;
                };
                row["path"] = serde_json::Value::String(here);
                touched = true;
                changed += 1;
            }
        }
        if touched {
            conn.execute(
                "UPDATE deletion SET snapshot = ?2 WHERE id = ?1",
                params![id, serde_json::to_string(&snapshot)?],
            )?;
        }
    }
    Ok(changed)
}

/// Everything attached to a release, oldest first.
pub fn for_release(conn: &Connection, release_id: &str) -> Result<Vec<Asset>> {
    let mut statement = conn.prepare(&format!(
        "{SELECT} WHERE release_id = ?1 ORDER BY created_at, rowid"
    ))?;
    let rows = statement
        .query_map(params![release_id], read)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// The work's cover: the newest file attached to it as one.
///
/// Newest rather than one marked chosen: attaching a second cover is what a
/// person does to change the first, and a flag to keep in step would be a
/// second truth about the same thing.
pub fn cover_of(conn: &Connection, work_id: &str) -> Result<Option<Asset>> {
    let mut statement = conn.prepare(&format!(
        "{SELECT} WHERE work_id = ?1 AND kind = ?2 ORDER BY created_at DESC, rowid DESC LIMIT 1"
    ))?;
    let row = statement
        .query_row(params![work_id, COVER], read)
        .optional()?;
    Ok(row)
}

/// The covers of many works at once, by work id.
///
/// The catalogue draws two hundred rows and asking per row is the shape that
/// made the predecessor's screens slow.
pub fn covers_of(conn: &Connection, profile_id: &str) -> Result<Vec<(String, String)>> {
    let mut statement = conn.prepare(
        "SELECT a.work_id, a.path FROM asset a
         WHERE a.profile_id = ?1 AND a.kind = ?2 AND a.work_id IS NOT NULL
           AND a.created_at = (
             SELECT max(b.created_at) FROM asset b
             WHERE b.work_id = a.work_id AND b.kind = a.kind
           )
         ORDER BY a.work_id",
    )?;
    let rows = statement
        .query_map(params![profile_id, COVER], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// When each work's cover last changed, by work id: the moment it was chosen,
/// or came in as the cover (v0.235).
pub fn covers_changed(
    conn: &Connection,
    profile_id: &str,
) -> Result<std::collections::HashMap<String, String>> {
    let mut statement = conn.prepare(
        "SELECT a.work_id, max(coalesce(a.chosen_at, a.created_at)) FROM asset a
         WHERE a.profile_id = ?1 AND a.kind = ?2 AND a.work_id IS NOT NULL
         GROUP BY a.work_id",
    )?;
    let rows = statement
        .query_map(params![profile_id, COVER], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

/// Forget an asset and remove the file it copied in.
///
/// The row goes now; the file once the deletion is committed - a file removed
/// for a deletion that then rolled back, as part of a larger gesture, could
/// not be put back. While the row is there the file is an asset, and a row
/// pointing at a file that is already gone is the state a person sees as a
/// broken picture.
pub fn delete(conn: &Connection, id: &str) -> Result<()> {
    let Some(asset) = get(conn, id)? else {
        return Ok(());
    };
    conn.execute("DELETE FROM asset WHERE id = ?1", params![id])?;

    crate::db::unit::after_commit(conn, move |conn| {
        // The bytes go only when the last row pointing at them is gone. Since
        // v0.69 a cloned video hangs its own rows on the SAME files — the
        // second attempt usually reuses most of the first one's pictures, and
        // copying them would double the workspace on every clone. That makes a
        // path something more than one row may name, so deleting a row is no
        // longer proof that nobody is looking at the file.
        let still_used: rusqlite::Result<i64> = conn.query_row(
            "SELECT COUNT(*) FROM asset WHERE path = ?1",
            params![asset.path],
            |row| row.get(0),
        );
        match still_used {
            Ok(0) => {}
            Ok(_) => return,
            Err(cause) => {
                crate::log::error(
                    "asset",
                    &format!(
                        "could not tell whether {} is still used: {cause}",
                        asset.path
                    ),
                );
                return;
            }
        }
        // Only kilna's own copy goes: a file in a work's folder, or named
        // where it lay, is the person's (v0.164).
        if !kept_by_kilna(conn, &asset.path) {
            return;
        }
        let path = PathBuf::from(&asset.path);
        if let Err(cause) = std::fs::remove_file(&path) {
            // Said, not raised: the row is gone either way, and a file left
            // behind is not a reason to tell a person their deletion failed.
            crate::log::warn(
                "asset",
                &format!("could not remove {}: {cause}", path.display()),
            );
            return;
        }
        // A thing's folder its last file left goes too (v0.258).
        if let Ok(media) = crate::state::media_dir_of(conn) {
            home::prune(&media, &path);
        }
    });
    Ok(())
}

/// Point every row - and every row the trash keeps - at this space's own
/// `media/`, after its folder moved: copied to another machine, or carried
/// into a space by v0.109 (ADR 0077).
///
/// A row's path is whole, so that every comparison of two of them - is this
/// file still named, by a live row or an entry of the trash - compares one
/// form with the same form. A path that already lies in `media_dir` is left
/// alone; one that names a `media/` folder elsewhere is moved onto this one
/// when the file is here under the same name. A path that names neither is
/// left as it is: it is a file kilna does not keep, and pointing it anywhere
/// would be a guess.
///
/// Returns how many paths changed.
pub fn rebase(conn: &Connection, media_dir: &Path) -> Result<usize> {
    let moved = |path: &str| -> Option<String> {
        let path = Path::new(path);
        if path.starts_with(media_dir) {
            return None;
        }
        // The steps after a `media` folder - a name at its top, or a thing's
        // folder and a name since v0.258 - from the last such folder back,
        // the first that names a file here.
        let steps: Vec<_> = path.components().collect();
        (0..steps.len()).rev().find_map(|at| {
            let Component::Normal(step) = steps[at] else {
                return None;
            };
            if step != crate::state::MEDIA_DIR || at + 1 == steps.len() {
                return None;
            }
            let here = steps[at + 1..]
                .iter()
                .fold(media_dir.to_path_buf(), |here, step| here.join(step));
            here.is_file().then(|| here.to_string_lossy().into_owned())
        })
    };

    let mut changed = 0;
    let rows: Vec<(String, String)> = conn
        .prepare("SELECT id, path FROM asset")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (id, path) in rows {
        if let Some(here) = moved(&path) {
            conn.execute(
                "UPDATE asset SET path = ?2 WHERE id = ?1",
                params![id, here],
            )?;
            changed += 1;
        }
    }

    let entries: Vec<(String, String)> = conn
        .prepare(
            "SELECT id, snapshot FROM deletion \
              WHERE json_type(snapshot, '$.asset') = 'array'",
        )?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (id, raw) in entries {
        let mut snapshot: serde_json::Value = serde_json::from_str(&raw)?;
        let mut touched = false;
        if let Some(rows) = snapshot
            .get_mut("asset")
            .and_then(serde_json::Value::as_array_mut)
        {
            for row in rows {
                let Some(here) = row
                    .get("path")
                    .and_then(serde_json::Value::as_str)
                    .and_then(moved)
                else {
                    continue;
                };
                row["path"] = serde_json::Value::String(here);
                touched = true;
                changed += 1;
            }
        }
        if touched {
            conn.execute(
                "UPDATE deletion SET snapshot = ?2 WHERE id = ?1",
                params![id, serde_json::to_string(&snapshot)?],
            )?;
        }
    }
    Ok(changed)
}

fn read(row: &rusqlite::Row<'_>) -> rusqlite::Result<Asset> {
    Ok(measured(Asset {
        id: row.get(0)?,
        profile_id: row.get(1)?,
        work_id: row.get(2)?,
        release_id: row.get(3)?,
        kind: row.get(4)?,
        path: row.get(5)?,
        label: row.get(6)?,
        original_name: row.get(7)?,
        style_brick_id: row.get(8)?,
        note_id: row.get(9)?,
        canon_fact_id: row.get(10)?,
        created_at: row.get(11)?,
        trial_id: row.get(12)?,
        size_bytes: 0,
        modified_at: None,
    }))
}

/// An asset with what the disk says of its file.
fn measured(mut asset: Asset) -> Asset {
    if let Ok(found) = std::fs::metadata(&asset.path) {
        asset.size_bytes = found.len();
        asset.modified_at = found.modified().ok().and_then(crate::folder::stamp);
    }
    asset
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;

    fn workspace() -> (Connection, String, tempfile::TempDir) {
        fixtures::workspace_with_media()
    }

    fn a_work(conn: &Connection, profile_id: &str) -> String {
        fixtures::song(conn, profile_id, "Harbour lights").id
    }

    fn a_file(dir: &Path, name: &str) -> PathBuf {
        fixtures::file(dir, name)
    }

    /// A reference belongs to a style brick and to nothing else: a brick is
    /// not a work, and the guard that insists a file hangs on something has to
    /// count it.
    #[test]
    fn a_reference_hangs_on_a_style_with_no_work_and_goes_when_the_style_goes() {
        let (conn, profile_id, media) = workspace();
        let outside = tempfile::tempdir().unwrap();
        let source = a_file(outside.path(), "north-01.png");

        let brick = crate::style_brick::create(
            &conn,
            &profile_id,
            crate::style_brick::NewStyleBrick {
                type_key: "image-style".into(),
                name: "Cold north".into(),
                description: None,
                hint: None,
                ..crate::style_brick::NewStyleBrick::default()
            },
        )
        .unwrap();

        let reference = attach(
            &conn,
            &profile_id,
            media.path(),
            &source,
            NewAsset {
                style_brick_id: Some(brick.id.clone()),
                ..NewAsset::default()
            },
        )
        .unwrap();

        assert_eq!(reference.work_id, None);
        assert_eq!(reference.style_brick_id.as_deref(), Some(brick.id.as_str()));
        assert_eq!(
            for_style_brick(&conn, &brick.id).unwrap().len(),
            1,
            "the brick's screen reads its references from this end"
        );
        assert_eq!(
            crate::style_brick::get(&conn, &brick.id)
                .unwrap()
                .unwrap()
                .reference_count,
            1,
            "the count travels with the row, for a list drawn with covers"
        );

        // The schema's cascade, which is what the trash leans on when it
        // takes a brick away: the reference row goes with the brick.
        conn.execute("DELETE FROM style_brick WHERE id = ?1", params![brick.id])
            .unwrap();
        assert!(
            get(&conn, &reference.id).unwrap().is_none(),
            "a reference to a style that is gone is a broken picture, not a record"
        );
    }

    /// Hanging on nothing at all is still refused. The style brick widened the
    /// guard; it did not remove it.
    #[test]
    fn a_file_attached_to_nothing_is_still_refused() {
        let (conn, profile_id, media) = workspace();
        let outside = tempfile::tempdir().unwrap();
        let source = a_file(outside.path(), "stray.png");

        let refused = attach(
            &conn,
            &profile_id,
            media.path(),
            &source,
            NewAsset::default(),
        );

        assert!(refused.is_err());
    }

    /// The file is copied in under the asset's id, and the name it arrived
    /// under is kept: that is what a person recognises it by.
    #[test]
    fn a_file_is_copied_in_and_remembers_the_name_it_came_with() {
        let (conn, profile_id, media) = workspace();
        let outside = tempfile::tempdir().unwrap();
        let source = a_file(outside.path(), "scene-04-still-v3.PNG");
        let work_id = a_work(&conn, &profile_id);

        let asset = attach(
            &conn,
            &profile_id,
            media.path(),
            &source,
            NewAsset {
                work_id: Some(work_id.clone()),
                kind: Some(COVER.into()),
                ..NewAsset::default()
            },
        )
        .unwrap();

        assert_eq!(
            asset.original_name.as_deref(),
            Some("scene-04-still-v3.PNG")
        );
        assert_eq!(asset.kind, COVER);
        let stored = PathBuf::from(&asset.path);
        assert!(stored.is_file(), "the bytes are in the workspace");
        assert_eq!(
            stored,
            media
                .path()
                .join(home::WORKS)
                .join("song")
                .join("Harbour lights")
                .join("scene-04-still-v3.PNG"),
            "in its work's folder, under the name it came by (v0.258)"
        );
        assert!(source.is_file(), "the original is copied, not moved");

        // And the workspace can find it again, with what the disk says of
        // the file: how large it is and when it last changed (FR-14).
        let listed = for_work(&conn, &work_id).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(
            listed[0].size_bytes,
            std::fs::metadata(&source).unwrap().len()
        );
        assert!(listed[0].size_bytes > 0);
        assert!(listed[0].modified_at.is_some());
        // A file that is gone is a row with nothing to measure.
        std::fs::rename(&stored, stored.with_extension("gone")).unwrap();
        let gone = &for_work(&conn, &work_id).unwrap()[0];
        assert_eq!((gone.size_bytes, gone.modified_at.clone()), (0, None));
        std::fs::rename(stored.with_extension("gone"), &stored).unwrap();
        assert_eq!(
            cover_of(&conn, &work_id).unwrap().map(|a| a.id),
            Some(asset.id)
        );
    }

    /// Attaching a second cover is how a person changes the first: the newest
    /// is the cover, and no flag has to be kept in step.
    #[test]
    fn the_newest_cover_is_the_cover() {
        let (conn, profile_id, media) = workspace();
        let outside = tempfile::tempdir().unwrap();
        let work_id = a_work(&conn, &profile_id);

        let first = attach(
            &conn,
            &profile_id,
            media.path(),
            &a_file(outside.path(), "first.png"),
            NewAsset {
                work_id: Some(work_id.clone()),
                kind: Some(COVER.into()),
                ..NewAsset::default()
            },
        )
        .unwrap();
        let second = attach_minted(
            &conn,
            &profile_id,
            media.path(),
            &a_file(outside.path(), "second.png"),
            NewAsset {
                work_id: Some(work_id.clone()),
                kind: Some(COVER.into()),
                ..NewAsset::default()
            },
            Minted::of("second-asset", "2030-01-01T00:00:00.000Z"),
        )
        .unwrap();

        assert_eq!(
            cover_of(&conn, &work_id).unwrap().map(|a| a.id),
            Some(second.id.clone())
        );
        assert_eq!(
            for_work(&conn, &work_id).unwrap().len(),
            2,
            "the one it replaced is still attached, not destroyed"
        );

        let covers = covers_of(&conn, &profile_id).unwrap();
        assert_eq!(covers.len(), 1, "one cover per work, for the catalogue");
        assert_eq!(covers[0].0, work_id);
        assert_eq!(covers[0].1, second.path, "and it is the newest");
        let _ = first;
    }

    /// A file that is not there, and an attachment to nothing, are refused
    /// before anything is copied.
    #[test]
    fn what_cannot_be_attached_is_refused_before_it_is_copied() {
        let (conn, profile_id, media) = workspace();
        let work_id = a_work(&conn, &profile_id);

        let missing = attach(
            &conn,
            &profile_id,
            media.path(),
            Path::new("nowhere/at/all.png"),
            NewAsset {
                work_id: Some(work_id.clone()),
                ..NewAsset::default()
            },
        );
        assert!(missing.is_err(), "no file, no asset");

        let outside = tempfile::tempdir().unwrap();
        let orphan = attach(
            &conn,
            &profile_id,
            media.path(),
            &a_file(outside.path(), "x.png"),
            NewAsset::default(),
        )
        .unwrap_err();
        assert_eq!(
            orphan.refusal().map(|r| r.code),
            Some("asset.needsOwner"),
            "{orphan}"
        );

        assert_eq!(
            std::fs::read_dir(media.path()).unwrap().count(),
            0,
            "nothing was copied in"
        );
    }

    /// A refused attachment leaves nothing behind in the workspace.
    ///
    /// The copy happens before the row, so a row that cannot be written must
    /// take its copy back — otherwise every failed attach leaves a file in a
    /// directory the backup carries forever and nobody reads. Reached here by
    /// a release id that names nothing: the file copies, and the foreign key
    /// refuses the row.
    #[test]
    fn a_row_that_cannot_be_written_takes_its_copy_back() {
        let (conn, profile_id, media) = workspace();
        let outside = tempfile::tempdir().unwrap();
        let work_id = a_work(&conn, &profile_id);
        let source = a_file(outside.path(), "doomed.png");

        // A release that does not exist: the copy succeeds, the row does not.
        let refused = attach(
            &conn,
            &profile_id,
            media.path(),
            &source,
            NewAsset {
                release_id: Some("no-such-release".into()),
                ..NewAsset::default()
            },
        );
        assert!(refused.is_err(), "a row against nothing is refused");
        assert_eq!(
            std::fs::read_dir(media.path()).unwrap().count(),
            0,
            "and the copy it had already made is taken back"
        );

        // The same id twice cannot overwrite the bytes the first one holds.
        let minted = Minted::of("the-same-id", "2030-01-01T00:00:00.000Z");
        let about = || NewAsset {
            work_id: Some(work_id.clone()),
            ..NewAsset::default()
        };
        attach_minted(
            &conn,
            &profile_id,
            media.path(),
            &source,
            about(),
            minted.clone(),
        )
        .unwrap();
        let taken = attach_minted(&conn, &profile_id, media.path(), &source, about(), minted);
        assert!(taken.is_err(), "the id is taken");
        assert_eq!(
            std::fs::read_dir(media.path()).unwrap().count(),
            1,
            "and the file the first one copied in still stands"
        );
        assert_eq!(for_work(&conn, &work_id).unwrap().len(), 1);
    }

    /// A picture pasted into a note's body hangs on the note whatever its
    /// kind, is named in the text by the file it was stored as, and stays out
    /// of a card's gallery; a body picture on no note is refused.
    #[test]
    fn a_picture_in_a_body_belongs_to_its_note_and_not_to_a_gallery() {
        let (conn, profile_id, media) = workspace();
        let card = fixtures::card(&conn, &profile_id, "character", "The keeper");
        let inline = attach_bytes(
            &conn,
            &profile_id,
            media.path(),
            b"png",
            "Screenshot 1.PNG",
            NewAsset {
                note_id: Some(card.id.clone()),
                kind: Some(INLINE.into()),
                ..NewAsset::default()
            },
        )
        .unwrap();
        assert_eq!(inline.kind, INLINE, "no role is asked of a body's picture");
        assert_eq!(body_link(&inline), format!("media/{}.png", inline.id));
        assert!(
            for_card(&conn, &card.id).unwrap().is_empty(),
            "the gallery shows what the card is, not what was written about it"
        );

        let orphan = attach_bytes(
            &conn,
            &profile_id,
            media.path(),
            b"png",
            "x.png",
            NewAsset {
                work_id: Some(a_work(&conn, &profile_id)),
                kind: Some(INLINE.into()),
                ..NewAsset::default()
            },
        )
        .unwrap_err();
        assert_eq!(
            orphan.refusal().map(|r| r.code),
            Some("asset.inlineNeedsNote")
        );
    }

    /// What an export carries for a body: each bare name once, and nothing
    /// that would step out of the folder.
    #[test]
    fn a_body_names_its_pictures_by_their_stored_names() {
        let body = "Look ![one](media/a1.png) and ![](media/b2.jpg)\n\
                    again ![one](media/a1.png), not ![x](media/../db.sqlite) \
                    nor [link](https://example.com/media/c3.png) nor ![](media/)";
        assert_eq!(linked_from(body), ["a1.png", "b2.jpg"]);
    }

    /// Forgetting an asset takes its file with it.
    #[test]
    fn deleting_an_asset_removes_the_file_it_brought_in() {
        let (conn, profile_id, media) = workspace();
        let outside = tempfile::tempdir().unwrap();
        let work_id = a_work(&conn, &profile_id);
        let asset = attach(
            &conn,
            &profile_id,
            media.path(),
            &a_file(outside.path(), "gone.png"),
            NewAsset {
                work_id: Some(work_id.clone()),
                ..NewAsset::default()
            },
        )
        .unwrap();
        let stored = PathBuf::from(&asset.path);
        assert!(stored.is_file());

        delete(&conn, &asset.id).unwrap();
        assert!(get(&conn, &asset.id).unwrap().is_none());
        assert!(!stored.exists(), "the bytes go with the row");
        assert!(for_work(&conn, &work_id).unwrap().is_empty());
    }

    /// A space whose folder moved finds its files where they are now: the rows
    /// and the entries of the trash that named the old `media/` name this one,
    /// and a path kilna does not keep is left as it was.
    #[test]
    fn a_moved_space_points_its_rows_and_its_trash_at_its_own_media() {
        let (conn, profile_id, media) = workspace();
        let work_id = a_work(&conn, &profile_id);
        let old = Path::new("C:/before/kilna/media");
        std::fs::write(media.path().join("a1.png"), b"png").unwrap();
        std::fs::write(media.path().join("a2.png"), b"png").unwrap();
        // A thing's file in a folder of its own (v0.258).
        let nested = media.path().join("works").join("song").join("Tide");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::write(nested.join("take.wav"), b"wav").unwrap();
        for (id, path) in [
            ("a1", old.join("a1.png")),
            (
                "nested",
                old.join("works").join("song").join("Tide").join("take.wav"),
            ),
            ("kept", media.path().join("a2.png")),
            ("outside", Path::new("C:/downloads/a3.png").to_path_buf()),
            ("missing", old.join("a4.png")),
        ] {
            conn.execute(
                "INSERT INTO asset (id, profile_id, work_id, kind, path, created_at)
                 VALUES (?1, ?2, ?3, 'attachment', ?4, 't')",
                params![id, profile_id, work_id, path.to_string_lossy()],
            )
            .unwrap();
        }
        let trashed = serde_json::json!({
            "asset": [{ "id": "gone", "path": old.join("a2.png").to_string_lossy() }],
        });
        conn.execute(
            "INSERT INTO deletion (id, profile_id, entity, entity_id, label, snapshot, deleted_at)
             VALUES ('d', ?1, 'work', 'w', 'A work', ?2, 't')",
            params![profile_id, trashed.to_string()],
        )
        .unwrap();

        assert_eq!(rebase(&conn, media.path()).unwrap(), 3);

        let path = |id: &str| -> String {
            conn.query_row("SELECT path FROM asset WHERE id = ?1", [id], |row| {
                row.get(0)
            })
            .unwrap()
        };
        assert_eq!(path("a1"), media.path().join("a1.png").to_string_lossy());
        assert_eq!(path("nested"), nested.join("take.wav").to_string_lossy());
        assert_eq!(path("kept"), media.path().join("a2.png").to_string_lossy());
        assert_eq!(
            path("outside"),
            Path::new("C:/downloads/a3.png").to_string_lossy()
        );
        assert_eq!(
            path("missing"),
            old.join("a4.png").to_string_lossy(),
            "not here: no guess"
        );
        let snapshot: String = conn
            .query_row("SELECT snapshot FROM deletion WHERE id = 'd'", [], |row| {
                row.get(0)
            })
            .unwrap();
        let snapshot: serde_json::Value = serde_json::from_str(&snapshot).unwrap();
        assert_eq!(
            snapshot["asset"][0]["path"],
            media.path().join("a2.png").to_string_lossy().as_ref()
        );
        assert_eq!(
            rebase(&conn, media.path()).unwrap(),
            0,
            "a second open changes nothing"
        );
    }
}
