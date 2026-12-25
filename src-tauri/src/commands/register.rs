//! The register of repeats, and a text checked against it (ADR 0044).

use tauri::State;

use super::active;
use crate::actions;
use crate::error::Result;
use crate::register::check::{self, TextCheck};
use crate::register::gathered::{self, GatheredCard, Gathering};
use crate::register::proposal::WordsPackage;
use crate::register::{self, NewTerm, RegisterEntry, Term, TermPatch, TermUse};
use crate::state::AppState;
use crate::trash::Entity;

/// Every term of the register, with how many works carry it now.
#[tauri::command]
pub fn list_terms(state: State<'_, AppState>) -> Result<Vec<RegisterEntry>> {
    let conn = state.conn();
    register::entries(&conn, &active(&conn)?)
}

/// What the register gathered by itself, less the words spoken of (ADR 0196).
#[tauri::command]
pub fn gathered_words(state: State<'_, AppState>) -> Result<Gathering> {
    let conn = state.conn();
    gathered::read(&conn, &active(&conn)?, &crate::time::now())
}

/// Read the texts again now, and say what they lean on.
#[tauri::command]
pub fn recount_gathered(state: State<'_, AppState>) -> Result<Gathering> {
    let conn = state.conn();
    let (profile_id, now) = (active(&conn)?, crate::time::now());
    gathered::recount(&conn, &profile_id, &now)?;
    gathered::read(&conn, &profile_id, &now)
}

/// How a gathered word is said, and in which works.
#[tauri::command]
pub fn gathered_card(state: State<'_, AppState>, word: String) -> Result<GatheredCard> {
    let conn = state.conn();
    gathered::card(&conn, &active(&conn)?, &word)
}

/// "Not a repeat": the word is not gathered again.
#[tauri::command]
pub fn dismiss_gathered(state: State<'_, AppState>, word: String) -> Result<()> {
    actions::register::dismiss_gathered(&state.conn(), &word)
}

#[tauri::command]
pub fn restore_gathered(state: State<'_, AppState>, word: String) -> Result<()> {
    actions::register::restore_gathered(&state.conn(), &word)
}

/// The works a term is in: found in their current text, or named.
#[tauri::command]
pub fn term_uses(state: State<'_, AppState>, id: String) -> Result<Vec<TermUse>> {
    register::uses(&state.conn(), &id)
}

/// How many works these words are in, before they are a term.
#[tauri::command]
pub fn preview_term(
    state: State<'_, AppState>,
    word: String,
    forms: Option<Vec<String>>,
) -> Result<usize> {
    let conn = state.conn();
    register::preview(&conn, &active(&conn)?, &word, &forms.unwrap_or_default())
}

/// The topics the register groups by, with how many terms each groups.
#[tauri::command]
pub fn list_term_topics(state: State<'_, AppState>) -> Result<Vec<(String, i64)>> {
    let conn = state.conn();
    register::topics(&conn, &active(&conn)?)
}

#[tauri::command]
pub fn create_term(state: State<'_, AppState>, term: NewTerm) -> Result<Term> {
    actions::register::create(&state.conn(), term)
}

#[tauri::command]
pub fn update_term(state: State<'_, AppState>, id: String, patch: TermPatch) -> Result<Term> {
    actions::register::update(&state.conn(), &id, patch)
}

/// Throw a term away - into the trash, with the works it named.
#[tauri::command]
pub fn delete_term(state: State<'_, AppState>, id: String) -> Result<String> {
    actions::trash::discard(&state.conn(), Entity::Term, &id)
}

/// Make one word of the record into several: each part with what the one
/// held, the one itself to the trash.
#[tauri::command]
pub fn split_term(state: State<'_, AppState>, id: String, into: Vec<String>) -> Result<Vec<Term>> {
    actions::register::split(&state.conn(), &id, &into)
}

/// Make two words of the record one: `id` becomes a form of `into_id` and
/// goes to the trash, the works named for it named for the other.
#[tauri::command]
pub fn merge_terms(state: State<'_, AppState>, id: String, into_id: String) -> Result<Term> {
    actions::register::merge(&state.conn(), &id, &into_id)
}

#[tauri::command]
pub fn link_term(state: State<'_, AppState>, term_id: String, work_id: String) -> Result<()> {
    actions::register::link(&state.conn(), &term_id, &work_id)
}

#[tauri::command]
pub fn unlink_term(state: State<'_, AppState>, term_id: String, work_id: String) -> Result<()> {
    actions::register::unlink(&state.conn(), &term_id, &work_id)
}

/// A text checked against itself and the register: the words it leans on,
/// the terms it takes, and where to mark both - and, for a text that is
/// `sung`, where its stresses fall (ADR 0053). A version's text names its
/// work and role: a role a composition writes is read against the
/// dictionary instead (v0.94).
#[tauri::command]
pub fn check_text(
    state: State<'_, AppState>,
    text: String,
    sung: Option<bool>,
    work_id: Option<String>,
    role: Option<String>,
) -> Result<TextCheck> {
    let conn = state.conn();
    let profile_id = active(&conn)?;
    let sung = sung.unwrap_or(false);
    match (work_id, role) {
        (Some(work_id), Some(role)) => {
            let work = crate::work::get(&conn, &work_id)?
                .ok_or_else(|| crate::error::Error::not_found("work", work_id))?;
            check::version_text(&conn, &profile_id, &text, sung, &work, &role)
        }
        _ => check::text(&conn, &profile_id, &text, sung),
    }
}

/// A sung text as the public reads it: the stress marks taken off and the
/// owner's respellings put back (ADR 0053).
#[tauri::command]
pub fn clean_text(state: State<'_, AppState>, text: String) -> Result<String> {
    let conn = state.conn();
    let forms = register::sung_forms(&conn, &active(&conn)?)?;
    Ok(crate::words::sung::clean(&text, &forms))
}

/// The mark every work wears from the guard of repeats on `today`
/// (`YYYY-MM-DD`, the window's own day): a song its own, a publication its
/// song's (ADR 0054).
#[tauri::command]
pub fn repeat_marks(
    state: State<'_, AppState>,
    today: String,
) -> Result<Vec<crate::register::guard::RepeatMark>> {
    let conn = state.conn();
    crate::register::guard::marks(&conn, &active(&conn)?, &today)
}

/// What the guard says about the song a work is, or is made from.
#[tauri::command]
pub fn work_repeats(
    state: State<'_, AppState>,
    work_id: String,
    today: String,
) -> Result<Option<crate::register::guard::Repeats>> {
    crate::register::guard::of_work(&state.conn(), &work_id, &today)
}

/// "I know, I am keeping it" on a word of a song.
#[tauri::command]
pub fn keep_repeat(state: State<'_, AppState>, work_id: String, word: String) -> Result<()> {
    actions::register::keep_repeat(&state.conn(), &work_id, &word)
}

/// Take "I am keeping it" back.
#[tauri::command]
pub fn unkeep_repeat(state: State<'_, AppState>, work_id: String, word: String) -> Result<()> {
    actions::register::unkeep_repeat(&state.conn(), &work_id, &word)
}

/// What the owner's sung texts already say about singing - capital vowels
/// the language pack cannot give, respellings - proposed for the record.
#[tauri::command]
pub fn words_from_texts(state: State<'_, AppState>) -> Result<WordsPackage> {
    let conn = state.conn();
    crate::register::proposal::from_texts(&conn, &active(&conn)?)
}

/// Keep a package of words - whole, or the items named (`word:N`) - in one
/// unit. The ids of the words written, then of the phrases kept.
#[tauri::command]
pub fn keep_words(
    state: State<'_, AppState>,
    package: WordsPackage,
    items: Option<Vec<String>>,
) -> Result<Vec<String>> {
    let conn = state.conn();
    crate::db::unit::named(&conn, "keepWords", |conn| {
        let kept = crate::register::proposal::keep(conn, package, items.as_deref())?;
        let mut written = kept.terms;
        written.extend(kept.phrases);
        Ok(written)
    })
}
