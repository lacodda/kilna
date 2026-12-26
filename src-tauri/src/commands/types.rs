//! Types of space (v0.112, ADR 0079), and the profile as a document: kept as
//! what a new space is made of, written out to a file, read back from one.
//!
//! A type lives in the application's database - this machine's record, off a
//! space's operations log as the list of spaces is. Reading a document into
//! the open space's profile is not done here at all: the window takes the
//! document as the editor's draft, and it is saved by the gesture every edit
//! of the profile is (`profile.update`), or thrown away.

use rusqlite::Connection;
use serde::Serialize;
use tauri::State;

use crate::error::{Error, Result};
use crate::profile::changes::{self, Change};
use crate::profile::config::{Label, ProfileConfig};
use crate::profile::{Profile, follow};
use crate::space::registry;
use crate::space::type_styles::{self, Gathered, TypeStyle};
use crate::space::types::{self, ProfileDocument, SpaceType};
use crate::state::AppState;

/// The open space's profile as a document, whole, standing on the shipped
/// profile it grew from, with the styles a type would carry.
fn open_profile(conn: &Connection) -> Result<(ProfileDocument, Gathered)> {
    let profile =
        crate::profile::active(conn)?.ok_or_else(|| Error::refused("profile.noneActive"))?;
    let gathered = type_styles::gather(conn, &profile)?;
    let extends = crate::profile::shipped_profile(&profile.key)?.map(|shipped| shipped.key);
    let document = ProfileDocument {
        key: profile.key,
        name: profile.name,
        description: profile.description,
        extends,
        config: profile.config,
        styles: gathered.styles.clone(),
    };
    Ok((document, gathered))
}

/// Every type this machine keeps.
#[tauri::command]
pub fn list_space_types(state: State<'_, AppState>) -> Result<Vec<SpaceType>> {
    types::list(&state.app())
}

/// Keep the open space's profile as a type, under a name: what is stored,
/// not what the editor holds unsaved. Its own styles go along (v1.40).
#[tauri::command(async)]
pub fn save_space_type(state: State<'_, AppState>, name: String) -> Result<SpaceType> {
    let (mut document, gathered) = open_profile(&state.conn())?;
    document.name = name;
    types::add(&state.app(), document, &gathered.pictures)
}

/// Keep a document read from a file as a type.
#[tauri::command]
pub fn add_space_type(state: State<'_, AppState>, document: ProfileDocument) -> Result<SpaceType> {
    types::add(
        &state.app(),
        document,
        &std::collections::BTreeMap::default(),
    )
}

#[tauri::command]
pub fn rename_space_type(
    state: State<'_, AppState>,
    id: String,
    name: String,
) -> Result<SpaceType> {
    types::rename(&state.app(), &id, &name)
}

#[tauri::command]
pub fn delete_space_type(state: State<'_, AppState>, id: String) -> Result<()> {
    types::delete(&state.app(), &id)
}

/// Put back a type just let go (v1.9.2), where it stood in the list.
#[tauri::command]
pub fn restore_space_type(state: State<'_, AppState>, id: String) -> Result<SpaceType> {
    types::restore(&state.app(), &id)
}

/// How many styles of one kind a type would carry.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct StylesOfKind {
    pub label: Label,
    pub count: usize,
}

/// How many of these styles there are of each kind, in the profile's order.
pub(super) fn by_kind(config: &ProfileConfig, styles: &[TypeStyle]) -> Vec<StylesOfKind> {
    config
        .style_types
        .iter()
        .filter_map(|kind| {
            let count = styles
                .iter()
                .filter(|style| style.brick.type_key == kind.key)
                .count();
            (count > 0).then(|| StylesOfKind {
                label: kind.label.clone(),
                count,
            })
        })
        .collect()
}

/// The styles of a type beside the ones the space would give it.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct TypeStylesChange {
    pub was: usize,
    pub count: usize,
    pub of: Vec<StylesOfKind>,
    /// What their pictures weigh, in bytes.
    #[ts(type = "number")]
    pub bytes: u64,
    /// The space's read otherwise than the type's.
    pub changed: bool,
}

/// A space made of a type, and what a renewal of the type is to it.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct SpaceOfType {
    pub id: String,
    pub name: String,
    pub kind: Option<String>,
    pub colour: Option<String>,
    pub mark: Option<String>,
    /// The one open now.
    pub open: bool,
    /// Told not to follow the type.
    pub pinned: bool,
    /// How many things its owner has their own way: those stay theirs.
    pub own: usize,
}

/// What renewing a type from the open space would do (v1.40, ADR 0212).
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct TypeRenewal {
    #[serde(rename = "type")]
    #[ts(rename = "type")]
    pub renewed: SpaceType,
    pub changes: Vec<Change>,
    pub styles: TypeStylesChange,
    pub spaces: Vec<SpaceOfType>,
}

/// What a space made of `id` has its own way; none when it does not follow it.
fn follower(conn: &Connection, id: &str) -> Result<Option<(bool, usize)>> {
    let Some(profile) = crate::profile::active(conn)? else {
        return Ok(None);
    };
    let Some(followed) = follow::read(conn, &profile.id)?.filter(|one| one.words.id == id) else {
        return Ok(None);
    };
    let own = changes::between(&followed.words.whole()?, &profile.config)?.len();
    Ok(Some((followed.pinned, own)))
}

fn spaces_of(state: &AppState, id: &str) -> Result<Vec<SpaceOfType>> {
    let open = state.space_id();
    let spaces = registry::list(&state.app(), state.app_dir(), Some(&open))?;
    Ok(spaces
        .into_iter()
        .filter(|space| space.reachable && space.trashed_at.is_none())
        .filter_map(|space| {
            // A space of an older kilna has no such table, and follows nothing.
            let (pinned, own) = if space.id == open {
                follower(&state.conn(), id)
            } else {
                follower(&crate::space::peek(&space)?, id)
            }
            .ok()
            .flatten()?;
            Some(SpaceOfType {
                open: space.id == open,
                id: space.id,
                name: space.name,
                kind: space.kind,
                colour: space.colour,
                mark: space.mark,
                pinned,
                own,
            })
        })
        .collect())
}

/// Refuse to renew a type from a space of another craft: nearly nothing of one
/// is in the other, and what is would be lost.
fn of_one_kind(held: &ProfileDocument, open: &ProfileDocument) -> Result<()> {
    if held.kind()? == open.kind()? {
        return Ok(());
    }
    Err(Error::refused("space.typeOfOtherKind").param("name", held.name.clone()))
}

/// What the open space has otherwise than a type, thing by thing, and what
/// renewing the type would do to the spaces made of it.
#[tauri::command(async)]
pub fn space_type_renewal(state: State<'_, AppState>, id: String) -> Result<TypeRenewal> {
    let (renewed, held) = {
        let app = state.app();
        (types::get(&app, &id)?, types::document(&app, &id)?)
    };
    let (open, gathered) = open_profile(&state.conn())?;
    of_one_kind(&held, &open)?;
    Ok(TypeRenewal {
        changes: changes::between(&held.config, &open.config)?,
        styles: TypeStylesChange {
            was: held.styles.len(),
            count: gathered.styles.len(),
            of: by_kind(&open.config, &gathered.styles),
            bytes: gathered.bytes(),
            changed: serde_json::to_value(&held.styles)? != serde_json::to_value(&open.styles)?,
        },
        spaces: spaces_of(&state, &id)?,
        renewed,
    })
}

/// Renew a type from the open space: the things picked, and its styles when
/// asked for. The spaces made of the type take it as each is opened.
#[tauri::command(async)]
pub fn renew_space_type(
    state: State<'_, AppState>,
    id: String,
    picked: Vec<String>,
    styles: bool,
) -> Result<SpaceType> {
    let (open, gathered) = open_profile(&state.conn())?;
    let app = state.app();
    let held = types::document(&app, &id)?;
    of_one_kind(&held, &open)?;
    let next = changes::taking(&held.config, &open.config, &picked)?;
    types::renew(&app, &id, next, styles.then_some(gathered))
}

/// Put a type back as it was before it was last renewed.
#[tauri::command]
pub fn take_back_space_type(state: State<'_, AppState>, id: String) -> Result<SpaceType> {
    types::take_back(&state.app(), &id)
}

/// Whether the open space's profile goes on following its type.
#[tauri::command]
pub fn pin_profile_type(state: State<'_, AppState>, id: String, pinned: bool) -> Result<()> {
    let conn = state.conn();
    crate::actions::profile::pin_type(&conn, &id, pinned)?;
    if !pinned {
        types::catch_up(&state.app(), &conn, false)?;
    }
    Ok(())
}

/// Take what the space's type has and the space was told not to take.
#[tauri::command(async)]
pub fn take_profile_type(state: State<'_, AppState>) -> Result<Profile> {
    let conn = state.conn();
    types::catch_up(&state.app(), &conn, true)?;
    crate::profile::active(&conn)?.ok_or_else(|| Error::refused("profile.noneActive"))
}

/// A type's document as the text of a file, for the window to write where
/// the person says (`write_text_file`).
#[tauri::command]
pub fn space_type_document(state: State<'_, AppState>, id: String) -> Result<String> {
    types::document(&state.app(), &id)?.to_text()
}

/// The open space's profile as the text of a file.
#[tauri::command]
pub fn profile_document(state: State<'_, AppState>) -> Result<String> {
    open_profile(&state.conn())?.0.to_text()
}

/// Read a profile document from a file the person picked: checked, and
/// refused with every problem named when anything in it is wrong. The window
/// has no right to read files, and is not given one for this.
#[tauri::command(async)]
pub fn read_profile_document(path: String) -> Result<ProfileDocument> {
    types::read_document(std::path::Path::new(&path))
}

/// What is wrong with a profile as the editor holds it, each problem a
/// reason with its place: asked as the person edits, so a word that will not
/// save says so beside the field rather than at the Save button.
#[tauri::command]
pub fn check_profile_config(config: ProfileConfig) -> Vec<crate::error::Reason> {
    config.problems()
}
