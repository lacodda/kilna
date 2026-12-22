//! The registries of style packs, and installing from them (v0.131, FR-06).
//!
//! A site is read without holding the space (v0.175): the files are fetched
//! first - or taken from what was kept of a site that cannot be reached - and
//! only then is the space asked where each pack stands, so a slow site never
//! keeps the rest of the window waiting on the database.

use std::path::PathBuf;

use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::error::Result;
use crate::packs::{self, Cache, Installed, ListedPack, OpenedPack, Registry, Source, SourceRead};
use crate::state::AppState;

/// The snapshot shipped beside the application: in its resources once
/// installed, in the source tree in a development run.
pub(crate) fn builtin(app: &AppHandle) -> PathBuf {
    app.path()
        .resource_dir()
        .map(|dir| dir.join(packs::BUILTIN_DIR))
        .ok()
        .filter(|dir| dir.join("index.json").is_file())
        .unwrap_or_else(packs::snapshot_in_tree)
}

/// What is kept of the sites, in the application's database - taken for
/// each file rather than for the whole reading, so the application's other
/// settings are never held while a site answers.
pub(crate) struct AppCache<'a>(pub &'a AppState);

impl Cache for AppCache<'_> {
    fn get(&self, source: &str, path: &str) -> Option<(Vec<u8>, String)> {
        self.0.app().get(source, path)
    }

    fn put(&self, source: &str, path: &str, body: &[u8], at: &str) {
        self.0.app().put(source, path, body, at);
    }
}

/// What the catalogue of packs shows.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct PackCatalogue {
    pub packs: Vec<ListedPack>,
    /// The sources that could not be read, each said.
    pub failed: Vec<String>,
    pub sources: Vec<Source>,
    /// How each source was read this time: where it is, or from what was
    /// kept of a site that could not be reached, and when (v0.175).
    pub reads: Vec<SourceRead>,
    /// A site could not be reached: found, not switched (v0.175).
    pub offline: bool,
}

#[tauri::command(async)]
pub fn style_packs(app: AppHandle, state: State<'_, AppState>) -> Result<PackCatalogue> {
    let sources = packs::sources(&state.app())?;
    let builtin = builtin(&app);
    let cache = AppCache(state.inner());
    let registry = Registry::new(&builtin, &cache);
    let read = packs::read_all(&registry, &sources);
    let failed = read.failed.clone();
    let listed = packs::catalogue(&state.conn(), read)?;
    Ok(PackCatalogue {
        packs: listed,
        failed: failed.values().cloned().collect(),
        reads: registry.reads(&sources, &failed),
        offline: registry.offline(),
        sources,
    })
}

#[tauri::command(async)]
pub fn style_pack(
    app: AppHandle,
    state: State<'_, AppState>,
    source: Source,
    pack: String,
) -> Result<OpenedPack> {
    let builtin = builtin(&app);
    let cache = AppCache(state.inner());
    let registry = Registry::new(&builtin, &cache);
    let (entry, manifest) = packs::read_pack(&registry, &source, &pack)?;
    packs::opened(&state.conn(), source, entry, manifest)
}

/// Install a pack into the open space: whole, or only the bricks named.
#[tauri::command(async)]
pub fn install_style_pack(
    app: AppHandle,
    state: State<'_, AppState>,
    source: Source,
    pack: String,
    only: Option<Vec<String>>,
) -> Result<Installed> {
    let builtin = builtin(&app);
    let cache = AppCache(state.inner());
    let registry = Registry::new(&builtin, &cache);
    let (entry, manifest) = packs::read_pack(&registry, &source, &pack)?;
    let previews = packs::previews(&registry, &source, &manifest, only.as_deref());
    packs::install(
        &state.conn(),
        &manifest,
        &entry,
        only.as_deref(),
        &|relative| previews.get(relative).cloned(),
    )
}

#[tauri::command]
pub fn add_style_source(state: State<'_, AppState>, source: Source) -> Result<()> {
    packs::add_source(&state.app(), &source)?;
    super::updates::look_again();
    Ok(())
}

#[tauri::command]
pub fn remove_style_source(state: State<'_, AppState>, source: Source) -> Result<()> {
    packs::remove_source(&state.app(), &source)?;
    super::updates::look_again();
    Ok(())
}
