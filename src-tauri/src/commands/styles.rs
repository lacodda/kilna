//! The style dictionary: bricks and the pictures they were described from.

use tauri::{AppHandle, State};

use super::active;
use crate::actions;
use crate::asset;
use crate::error::{Error, Result};
use crate::state::AppState;
use crate::style_brick;
// Named as the window names it, so a signature reads as the generated type.
use crate::style_set::Shipped as ShippedStyle;
use crate::trash::Entity;

/// The workspace's style dictionary, in the profile's order of types.
#[tauri::command]
pub fn list_style_bricks(
    state: State<'_, AppState>,
    filter: Option<style_brick::StyleBrickFilter>,
) -> Result<Vec<style_brick::StyleBrick>> {
    let conn = state.conn();
    style_brick::list(&conn, &active(&conn)?, &filter.unwrap_or_default())
}

/// How many bricks stand under each type, for the counts beside the filter.
#[tauri::command]
pub fn style_brick_counts(state: State<'_, AppState>) -> Result<Vec<(String, i64)>> {
    let conn = state.conn();
    style_brick::counts(&conn, &active(&conn)?)
}

/// The pictures a brick was described from.
#[tauri::command]
pub fn style_brick_references(state: State<'_, AppState>, id: String) -> Result<Vec<asset::Asset>> {
    asset::for_style_brick(&state.conn(), &id)
}

#[tauri::command]
pub fn create_style_brick(
    state: State<'_, AppState>,
    brick: style_brick::NewStyleBrick,
) -> Result<style_brick::StyleBrick> {
    actions::style::create(&state.conn(), brick)
}

#[tauri::command]
pub fn update_style_brick(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    patch: style_brick::StyleBrickPatch,
) -> Result<style_brick::StyleBrick> {
    let conn = state.conn();
    let brick = actions::style::update(&conn, &id, patch)?;
    // Called something else, its files' folder is too (v0.258, ADR 0153).
    let moved =
        crate::asset::home::follow_quietly(&conn, crate::asset::home::style_owner(&conn, &id));
    super::assets::tell_if_moved(&app, moved);
    Ok(brick)
}

/// A reference picture pasted straight onto a brick.
#[tauri::command(async)]
pub fn paste_style_reference(
    state: State<'_, AppState>,
    id: String,
    bytes: Vec<u8>,
    name: String,
) -> Result<asset::Asset> {
    let media = state.media_dir()?;
    actions::style::paste_reference(&state.conn(), &media, &id, &bytes, &name)
}

/// Move a brick to the trash, with the pictures it was described from - the
/// one road every other deletion takes.
#[tauri::command]
pub fn delete_style_brick(state: State<'_, AppState>, id: String) -> Result<String> {
    actions::trash::discard(&state.conn(), Entity::Style, &id)
}

/// What the set or the pack that gave a brick ships for it now (v0.175):
/// read beside the owner's own words when they changed them. Nothing for
/// the owner's own brick, or for a pack no registry this machine reads has.
#[tauri::command(async)]
pub fn style_brick_shipped(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<Option<ShippedStyle>> {
    let brick =
        style_brick::get(&state.conn(), &id)?.ok_or_else(|| Error::not_found("style", &id))?;
    shipped_of(&app, state.inner(), &brick)
}

/// Put a brick back the way its set or its pack has it (v0.175: a pack's
/// too): every field they speak for, written as the one edit a person makes,
/// so undo takes it back.
#[tauri::command(async)]
pub fn restore_style_brick(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<style_brick::StyleBrick> {
    let brick =
        style_brick::get(&state.conn(), &id)?.ok_or_else(|| Error::not_found("style", &id))?;
    let shipped = shipped_of(&app, state.inner(), &brick)?.ok_or_else(|| {
        match brick
            .source
            .as_deref()
            .and_then(|source| source.strip_prefix("pack:"))
        {
            Some(pack) => Error::refused("style.packGone")
                .param("name", brick.name.clone())
                .param("pack", pack),
            None if brick.source.is_some() => {
                Error::refused("style.typeGone").param("name", brick.name.clone())
            }
            None => Error::refused("style.notFromTheSet").param("name", brick.name.clone()),
        }
    })?;
    actions::style::restore(&state.conn(), &id, &shipped)
}

/// What ships for `brick`: its pack's words, read from the registries
/// without holding the space, or its set's.
fn shipped_of(
    app: &AppHandle,
    state: &AppState,
    brick: &style_brick::StyleBrick,
) -> Result<Option<ShippedStyle>> {
    if brick.source.is_none() {
        return crate::style_set::shipped(&state.conn(), brick);
    }
    if let Some(type_id) = crate::space::type_styles::type_of(brick) {
        return crate::space::types::shipped_style(&state.app(), type_id, brick);
    }
    let sources = crate::packs::sources(&state.app())?;
    let builtin = super::packs::builtin(app);
    let cache = super::packs::AppCache(state);
    let registry = crate::packs::Registry::new(&builtin, &cache);
    crate::packs::shipped(&registry, &sources, brick)
}

/// The captions the channel's card gives a dressing, by slot - so the editor
/// can say which of a dressing's slots will be filled and which will drop out.
#[tauri::command]
pub fn style_slot_values(
    state: State<'_, AppState>,
) -> Result<std::collections::BTreeMap<String, Vec<String>>> {
    let conn = state.conn();
    crate::style_set::channel_slots(&conn, &active(&conn)?)
}

/// The channel's house bricks, by id: the house styles of a picture and the
/// house sound, every brick a root card names in a section of styles.
#[tauri::command]
pub fn house_styles(state: State<'_, AppState>) -> Result<Vec<String>> {
    let conn = state.conn();
    Ok(crate::phrase::house(&conn, &active(&conn)?)?
        .into_iter()
        .collect())
}

/// The phrases of a version of a composed role, in its order (v1.31): what
/// the style editor opens it as.
#[tauri::command]
pub fn read_style_line(
    state: State<'_, AppState>,
    composition: String,
    version_id: String,
) -> Result<Vec<crate::phrase::line::LinePhrase>> {
    let conn = state.conn();
    crate::phrase::line::read(&conn, &active(&conn)?, &composition, &version_id)
}

/// The phrases of a text that is no version's - a trial's (v1.32).
#[tauri::command]
pub fn read_text_line(
    state: State<'_, AppState>,
    composition: String,
    text: String,
    work_id: Option<String>,
) -> Result<Vec<crate::phrase::line::LinePhrase>> {
    let conn = state.conn();
    crate::phrase::line::read_text(
        &conn,
        &active(&conn)?,
        &composition,
        &text,
        work_id.as_deref(),
    )
}

/// The works a composition writes a text for, each with the one it has
/// (v1.32).
#[tauri::command]
pub fn styled_works(
    state: State<'_, AppState>,
    composition: String,
) -> Result<Vec<crate::phrase::works::StyledWork>> {
    let conn = state.conn();
    crate::phrase::works::of(&conn, &active(&conn)?, &composition)
}

/// A line of phrases written out, with everything there is to say about it:
/// its length, its blocks out of bounds, the names in it, the phrases the
/// dictionary lacks (v1.31).
#[tauri::command]
pub fn write_style_line(
    state: State<'_, AppState>,
    request: crate::phrase::line::LineRequest,
) -> Result<crate::phrase::line::WrittenLine> {
    let conn = state.conn();
    crate::phrase::line::write(&conn, &active(&conn)?, &request)
}

/// What the channel sounds like: the phrases of its works' main texts, and
/// the ones the owner took out (v1.31).
#[tauri::command]
pub fn channel_dna(
    state: State<'_, AppState>,
    composition: String,
) -> Result<crate::phrase::dna::ChannelDna> {
    let conn = state.conn();
    crate::phrase::dna::of(&conn, &active(&conn)?, &composition)
}

/// These phrases are no longer the channel's sound (v1.31).
#[tauri::command]
pub fn take_out_of_dna(
    state: State<'_, AppState>,
    composition: String,
    phrases: Vec<String>,
) -> Result<()> {
    actions::phrase::take_out_of_dna(&state.conn(), &composition, &phrases)
}

/// They are, after all.
#[tauri::command]
pub fn bring_back_to_dna(
    state: State<'_, AppState>,
    composition: String,
    phrases: Vec<String>,
) -> Result<()> {
    actions::phrase::bring_back_to_dna(&state.conn(), &composition, &phrases)
}

/// Every phrase the texts of a composition's role say that the dictionary
/// does not know, most widely written first: the owner's own words, to be
/// explained and kept (v0.94).
#[tauri::command]
pub fn phrases_from_texts(
    state: State<'_, AppState>,
    composition: String,
) -> Result<Vec<crate::phrase::FoundPhrase>> {
    let conn = state.conn();
    crate::phrase::unknown_in_texts(&conn, &active(&conn)?, &composition)
}

/// These tags are not phrases for the dictionary (v0.241): no text says they
/// are unknown any more.
#[tauri::command]
pub fn set_phrases_aside(
    state: State<'_, AppState>,
    composition: String,
    phrases: Vec<String>,
) -> Result<()> {
    actions::phrase::set_aside(&state.conn(), &composition, &phrases)
}

/// Tags set aside, unknown again.
#[tauri::command]
pub fn bring_phrases_back(
    state: State<'_, AppState>,
    composition: String,
    phrases: Vec<String>,
) -> Result<()> {
    actions::phrase::bring_back(&state.conn(), &composition, &phrases)
}
