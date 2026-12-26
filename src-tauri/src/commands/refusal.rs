//! The screen of a kilna that finds data of a newer one (ADR 0309): what was
//! opened and by which kilna, and the two ways out of it. The window shows
//! nothing else, for there is no space behind it.

use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use super::self_update;
use crate::error::{Error, Result};
use crate::exchange::way_back::{self, Found};
use crate::refusal;
use crate::releases::{self, Channel};

/// Kept in place of the state of a kilna that started.
pub struct Refused {
    pub app_dir: PathBuf,
    found: Found,
}

impl Refused {
    /// Look at what is in `app_dir`. What cannot be found out is not offered.
    pub fn at(app_dir: &Path) -> Self {
        let found = way_back::find(app_dir).unwrap_or_else(|cause| {
            crate::log::warn("back", &format!("no way back was found: {cause}"));
            Found::default()
        });
        Self {
            app_dir: app_dir.to_path_buf(),
            found,
        }
    }
}

/// Why the window has no space in it.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct StartRefusal {
    /// The version of the kilna that opened the data last, when it said so.
    pub opened_by: Option<String>,
    /// Whether that one is an early build of the next major version.
    pub early: bool,
    /// The space that was to be opened, by its name.
    pub space: Option<String>,
    /// When the copies were taken that can be opened instead.
    pub copied_at: Option<String>,
    /// Whether this copy of kilna can put a newer one in its place.
    pub installs: bool,
}

/// None in a kilna that started.
#[tauri::command]
pub fn start_refusal(app: AppHandle) -> Option<StartRefusal> {
    let refused = app.try_state::<Refused>()?;
    let current = app.package_info().version.to_string();
    let opened_by = refusal::opened_by(&refused.app_dir, &current);
    let way = refused.found.way.as_ref();
    Some(StartRefusal {
        // Copies are taken before an early build and no other.
        early: opened_by
            .as_deref()
            .map_or(way.is_some(), releases::is_early),
        opened_by,
        space: refused.found.space.clone(),
        copied_at: way.map(|way| way.made_at.clone()),
        installs: self_update::installs(),
    })
}

/// Put the newer kilna back in this one's place, over the data it left. To an
/// early build the channel leads again.
#[tauri::command]
pub async fn take_newer_kilna(app: AppHandle, early: bool) -> Result<()> {
    if let Some(refused) = app.try_state::<Refused>()
        && early
    {
        releases::follow(&refused.app_dir, |kept| kept.channel = Channel::Alpha)?;
    }
    self_update::update_kilna(app).await
}

/// Put the copies in place of today's databases, which are kept beside them,
/// and start again on those.
#[tauri::command(async)]
pub fn go_back_to_copies(app: AppHandle, refused: State<'_, Refused>) -> Result<()> {
    let way = refused
        .found
        .way
        .as_ref()
        .ok_or_else(|| Error::refused("back.noCopies"))?;
    way_back::go(way, &crate::time::now())?;
    // The way back is to the stable line: the early builds are not offered to
    // it again the next minute.
    releases::follow(&refused.app_dir, |kept| kept.channel = Channel::Stable)?;
    crate::log::info("back", &format!("on the copies of {}", way.made_at));
    app.restart();
}
