//! The workspace itself: its profiles, and where it lives on disk.

use tauri::State;

use crate::actions;
use crate::error::{Error, Result};
use crate::profile::{self, Profile, Workspace};
use crate::state::AppState;

/// Everything the status screen needs in one round trip.
#[tauri::command]
pub fn get_workspace(state: State<'_, AppState>) -> Result<Workspace> {
    profile::workspace(&state.conn())
}

#[tauri::command]
pub fn update_profile_config(
    state: State<'_, AppState>,
    id: String,
    config: profile::config::ProfileConfig,
) -> Result<Profile> {
    let conn = state.conn();
    let updated = actions::profile::update_config(&conn, &id, &config)?;
    // Another cloud may be named now: the files' marks speak of it at once.
    crate::cloud::place::settle(&conn, &id, &updated.config)?;
    Ok(updated)
}

/// What the space's profile stands on, whole - the type it was made of, or a
/// shipped profile: what the editor reads each entry against.
#[tauri::command]
pub fn profile_base(
    state: State<'_, AppState>,
    id: String,
) -> Result<Option<profile::shipped::ProfileBase>> {
    let followed = profile::follow::read(&state.conn(), &id)?;
    let now = match followed {
        Some(followed) => crate::space::types::words(&state.app(), &followed.words.id)?,
        None => None,
    };
    profile::shipped::base(&state.conn(), &id, now.as_ref())
}

/// The profiles the space's could stand on - the person's types and the
/// shipped ones - and what moving there does.
#[tauri::command(async)]
pub fn profile_bases(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<profile::rebase::BaseChoice>> {
    let types = crate::space::types::to_stand_on(&state.app())?;
    profile::rebase::choices(&state.conn(), &id, &types)
}

/// Stand the profile on another base, its owner's words with it: a shipped
/// profile by its key, or a type of the person's by its id.
#[tauri::command(async)]
pub fn change_profile_base(
    state: State<'_, AppState>,
    id: String,
    key: String,
    type_id: Option<String>,
) -> Result<Profile> {
    use crate::profile::rebase::Onto;
    use crate::space::types;

    let unknown = |base: &str| Error::refused("profile.unknownBase").param("base", base);
    let of_type = type_id
        .as_deref()
        .map(|type_id| -> Result<_> {
            let app = state.app();
            let words = types::words(&app, type_id)?.ok_or_else(|| unknown(type_id))?;
            Ok((
                words,
                types::get(&app, type_id)?.description,
                types::styles(&app, type_id)?,
            ))
        })
        .transpose()?;
    let shipped = profile::shipped_profile(&key)?;
    let moved = {
        let conn = state.conn();
        let to = match (&of_type, &shipped) {
            (Some((words, description, _)), _) => Onto::Type(words, description.as_deref()),
            (None, Some(shipped)) => Onto::Shipped(shipped),
            (None, None) => return Err(unknown(&key)),
        };
        let moved = actions::profile::change_base(&conn, &id, to)?;
        // The new base's styles, as a space of its kind is given them.
        crate::style_set::seed(&conn)?;
        if let Some((words, _, styles)) = &of_type {
            types::lay_styles(&conn, &moved, &words.id, styles)?;
        }
        crate::cloud::place::settle(&conn, &id, &moved.config)?;
        moved
    };
    state.name_kind(&moved.key)?;
    Ok(moved)
}

/// Whether works of a kind are reminded of a need (v0.268).
#[tauri::command]
pub fn set_quiet(
    state: State<'_, AppState>,
    kind: String,
    need: crate::readiness::Need,
    quiet: bool,
) -> Result<Profile> {
    actions::profile::set_quiet(&state.conn(), &kind, &need, quiet)
}

/// The versions kilna ships waiting beside the owner's entries of a profile
/// (ADR 0087): what Settings offers to be kept or taken.
#[tauri::command]
pub fn shipped_offers(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<profile::shipped::ShippedOffer>> {
    profile::shipped::offers(&state.conn(), &id)
}

/// Where each shipped entry of one list stands in a profile, with the
/// version a reset puts back.
#[tauri::command]
pub fn shipped_standing(
    state: State<'_, AppState>,
    id: String,
    collection: String,
) -> Result<Vec<profile::shipped::EntryStanding>> {
    profile::shipped::standing(&state.conn(), &id, &collection)
}

/// A skill as the assistant would be handed it, for a kind of work: read
/// from the action and the profile as they stand in the editor, saved or not.
/// The draft is the whole of what is read - an axis added and not saved yet
/// is in a score's rubric, as the person expects of a preview (FR-17).
#[tauri::command]
pub fn preview_skill(
    config: profile::config::ProfileConfig,
    kind: String,
    action: crate::assistant::prompt::PromptTemplate,
) -> crate::assistant::task::SkillPreview {
    crate::assistant::task::preview(&config, &kind, &action)
}

/// What a question typed in the panel is answered with, read from a draft.
#[tauri::command]
pub fn preview_question(
    config: profile::config::ProfileConfig,
) -> crate::assistant::task::QuestionPreview {
    crate::assistant::task::preview_question(&config)
}

/// The tools a skill's method may name, as the MCP server serves them: what
/// the method editor offers and marks (FR-17).
#[tauri::command]
pub fn method_entities() -> Vec<crate::mcp::MethodEntity> {
    crate::mcp::entities()
}

/// The skills a file holds, to be laid over the profile's draft.
#[tauri::command]
pub fn read_skill_set(path: String) -> Result<Vec<crate::assistant::prompt::PromptTemplate>> {
    crate::assistant::prompt::read_set(std::path::Path::new(&path))
}

/// Put the demo of the space's craft into the open space, when it holds no
/// works yet (FR-16).
#[tauri::command]
pub fn seed_demo(
    state: State<'_, AppState>,
    language: Option<String>,
) -> Result<crate::demo::DemoReport> {
    crate::demo::seed_in(&state.conn(), language.as_deref().unwrap_or("en"))
}

/// The thin trigger each agent is given, and where it goes (FR-17).
#[tauri::command]
pub fn skill_triggers() -> Vec<crate::trigger::TriggerFile> {
    let home = crate::trigger::home();
    crate::trigger::Client::ALL
        .into_iter()
        .map(|client| crate::trigger::file(client, home.as_deref()))
        .collect()
}

/// Write an agent's trigger: in its own place under the home, or where the
/// person picked for a client that reads it from a project. A file already
/// there is replaced only when `replace` says so.
#[tauri::command]
pub fn install_skill_trigger(
    client: crate::trigger::Client,
    path: Option<String>,
    replace: bool,
) -> Result<String> {
    let target = match path {
        Some(path) => std::path::PathBuf::from(path),
        None => crate::trigger::home()
            .and_then(|home| client.place(&home))
            .ok_or_else(|| crate::error::Error::refused("trigger.noPlace"))?,
    };
    crate::trigger::install(client, &target, replace).map(|path| path.display().to_string())
}

/// Take the shipped version of one entry over the owner's.
#[tauri::command]
pub fn take_shipped(
    state: State<'_, AppState>,
    id: String,
    offer: profile::shipped::OfferRef,
) -> Result<Profile> {
    profile::shipped::take(&state.conn(), &id, &offer)
}

/// The shipped entries a profile no longer has, to be brought back.
#[tauri::command]
pub fn shipped_deleted(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<profile::shipped::DeletedEntry>> {
    profile::shipped::deleted(&state.conn(), &id)
}

/// Bring a deleted shipped entry back as this build ships it.
#[tauri::command]
pub fn restore_shipped(
    state: State<'_, AppState>,
    id: String,
    entry: profile::shipped::OfferRef,
) -> Result<Profile> {
    actions::profile::restore_shipped(&state.conn(), &id, &entry)
}

/// Keep the owner's entries over the shipped versions waiting beside them.
#[tauri::command]
pub fn keep_mine(
    state: State<'_, AppState>,
    id: String,
    offers: Vec<profile::shipped::OfferRef>,
) -> Result<()> {
    profile::shipped::keep(&state.conn(), &id, &offers)
}

/// Where the workspace file lives, so the person can find or replace it.
#[tauri::command]
pub fn workspace_path(state: State<'_, AppState>) -> String {
    state.path().display().to_string()
}

/// Where the application's log is being written, when it is: what to attach
/// to a report of "something odd happened yesterday".
#[tauri::command]
pub fn log_path() -> Option<String> {
    crate::log::path().map(|path| path.display().to_string())
}

/// Write a failure the window caught into the application's log.
///
/// A screen that stopped working used to leave its detail only in the
/// window's console, which a release build does not show; the error boundary
/// sends it here so it lands beside everything else that went wrong.
#[tauri::command]
pub fn log_window_error(message: String) {
    crate::log::error("window", &message);
}
