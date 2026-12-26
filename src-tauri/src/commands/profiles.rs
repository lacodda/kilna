//! The registry of profiles other people made (v1.40, ADR 0213).
//!
//! A site is asked when the window asks for the list or for a profile of it,
//! and never by itself. No database is held while it answers.

use serde::Serialize;
use tauri::{AppHandle, State};

use super::packs::{AppCache, builtin};
use super::types::StylesOfKind;
use crate::error::Result;
use crate::packs::{Registry, SourceState};
use crate::profile::changes::{self, Change};
use crate::profile::config::ProfileConfig;
use crate::profile_registry::{self as profiles, ListedProfile, ProfileEntry};
use crate::space::types::SpaceType;
use crate::state::AppState;

/// The registry as it was read now.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct ProfileRegistry {
    /// Where it is, as a person reads it.
    pub address: String,
    pub profiles: Vec<ListedProfile>,
    /// Read where it is, from what was kept of it, or not at all.
    pub state: SourceState,
}

/// A profile of the registry, read whole.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct RegistryProfile {
    pub entry: ProfileEntry,
    /// What the shipped profile under it has: kinds of work and skills.
    pub work_kinds: usize,
    pub skills: usize,
    /// What it says otherwise than the shipped profile.
    pub changes: Vec<Change>,
    pub config: ProfileConfig,
    pub styles: Vec<StylesOfKind>,
}

/// The profiles the registry offers. One that cannot be read is answered with
/// why, since its address is changed on the same screen.
#[tauri::command(async)]
pub fn profile_registry(app: AppHandle, state: State<'_, AppState>) -> Result<ProfileRegistry> {
    let address = profiles::address(&state.app())?;
    let source = profiles::source_of(&address)?;
    let builtin = builtin(&app);
    let cache = AppCache(state.inner());
    let registry = Registry::new(&builtin, &cache);
    let entries = match profiles::index(&registry, &source) {
        Ok(entries) => entries,
        Err(cause) => {
            return Ok(ProfileRegistry {
                address,
                profiles: Vec::new(),
                state: SourceState::Failed {
                    cause: cause.to_string(),
                },
            });
        }
    };
    let read = registry
        .reads(
            std::slice::from_ref(&source),
            &std::collections::BTreeMap::new(),
        )
        .pop()
        .map_or(SourceState::Fresh, |read| read.state);
    Ok(ProfileRegistry {
        address,
        profiles: profiles::listed(&state.app(), entries)?,
        state: read,
    })
}

/// Read another registry from here on; an empty address is kilna's own.
#[tauri::command]
pub fn set_profile_registry(state: State<'_, AppState>, address: String) -> Result<()> {
    profiles::set_address(&state.app(), &address)
}

/// One profile, with what it says otherwise than the one kilna ships.
#[tauri::command(async)]
pub fn registry_profile(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<RegistryProfile> {
    let source = profiles::source_of(&profiles::address(&state.app())?)?;
    let builtin = builtin(&app);
    let cache = AppCache(state.inner());
    let registry = Registry::new(&builtin, &cache);
    let entry = profiles::entry(&registry, &source, &id)?;
    let document = profiles::document(&registry, &source, &entry)?;
    let base = profiles::base_of(&entry)?;
    Ok(RegistryProfile {
        work_kinds: base.work_kinds.len(),
        skills: base.prompts.len(),
        changes: changes::between(&base, &document.config)?,
        styles: super::types::by_kind(&document.config, &document.styles),
        config: document.config,
        entry,
    })
}

/// Keep a profile as a type of this machine, or bring the type it was taken
/// as up to the registry's version.
#[tauri::command(async)]
pub fn take_registry_profile(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    language: String,
) -> Result<SpaceType> {
    let source = profiles::source_of(&profiles::address(&state.app())?)?;
    let builtin = builtin(&app);
    let cache = AppCache(state.inner());
    let registry = Registry::new(&builtin, &cache);
    let entry = profiles::entry(&registry, &source, &id)?;
    let document = profiles::document(&registry, &source, &entry)?;
    let gathered = profiles::gather(&registry, &source, &document.styles);
    profiles::take(&state.app(), &entry, document, gathered, &language)
}
