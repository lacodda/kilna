//! The canon: cards, their facts and relations, their pictures, the timeline,
//! and a card read through the eyes of a task.

use tauri::State;

use super::active;
use crate::actions;
use crate::asset::{Asset, NewAsset};
use crate::canon::cast::{self, Character};
use crate::canon::quota::{QuotaReport, QuotaSubject};
use crate::canon::view::{self, CardFilter, CardSummary, CardView, Dated};
use crate::canon::{CanonLink, CanonLinkPatch, Fact, FactPatch, NewCanonLink, NewFact};
use crate::error::Result;
use crate::note::{NewNote, Note, NotePatch};
use crate::profile::config::Lens;
use crate::shelf::{self, Holds, Shelf, ShelfView};
use crate::state::AppState;
use crate::trash::Entity;

/// Every card of the profile, the root first, kind by kind.
#[tauri::command]
pub fn list_cards(
    state: State<'_, AppState>,
    filter: Option<CardFilter>,
) -> Result<Vec<CardSummary>> {
    let conn = state.conn();
    view::cards(&conn, &active(&conn)?, &filter.unwrap_or_default())
}

/// The characters: the cards that are somebody, with their roles, groups and
/// how far each has got (v1.20, ADR 0179). With `every_kind`, everything a
/// picture can be of - what a cover's heroes are picked from.
#[tauri::command]
pub fn list_characters(state: State<'_, AppState>, every_kind: bool) -> Result<Vec<Character>> {
    let conn = state.conn();
    cast::characters(&conn, &active(&conn)?, every_kind)
}

/// Change a character and, by name, the whole list of groups it is in - one
/// gesture. The fingerprint of its description is never the window's to set.
#[tauri::command]
pub fn set_character(
    state: State<'_, AppState>,
    id: String,
    mut patch: NotePatch,
    groups: Option<Vec<String>>,
) -> Result<Note> {
    patch.prompt_basis = None;
    actions::canon::set_character(&state.conn(), &id, patch, groups)
}

/// The groups of characters in the owner's order, each with who is in it.
#[tauri::command]
pub fn list_groups(state: State<'_, AppState>) -> Result<Vec<ShelfView>> {
    let conn = state.conn();
    shelf::views(&conn, &active(&conn)?, Holds::Characters)
}

/// Make a group of characters, last in the order. Renamed, moved and thrown
/// away as a shelf is.
#[tauri::command]
pub fn create_group(state: State<'_, AppState>, name: String) -> Result<Shelf> {
    actions::shelf::create(&state.conn(), Holds::Characters, &name)
}

/// Every relation between the cards of the profile - the graph of the canon
/// (v0.143, FR-18 18.4).
#[tauri::command]
pub fn canon_links(state: State<'_, AppState>) -> Result<Vec<crate::canon::CanonLink>> {
    let conn = state.conn();
    crate::canon::link::for_profile(&conn, &active(&conn)?)
}

/// One card whole: facts by section with the tasks that read each, relations,
/// pictures, where it appears, whether its description is stale.
#[tauri::command]
pub fn read_card(state: State<'_, AppState>, id: String) -> Result<CardView> {
    view::card(&state.conn(), &id)
}

/// A card as a task's prompt receives it - the text the assistant is handed.
#[tauri::command]
pub fn card_as_seen(state: State<'_, AppState>, id: String, lens: Lens) -> Result<String> {
    view::render(&state.conn(), &id, lens)
}

/// The facts dated inside the world, of one card or of the whole canon.
#[tauri::command]
pub fn canon_timeline(state: State<'_, AppState>, note_id: Option<String>) -> Result<Vec<Dated>> {
    let conn = state.conn();
    view::timeline(&conn, &active(&conn)?, note_id.as_deref())
}

/// A template with its `[[card:id]]` references as a generator reads them.
#[tauri::command]
pub fn expand_card_references(state: State<'_, AppState>, text: String) -> Result<String> {
    view::expand_cards(&state.conn(), &text)
}

#[tauri::command]
pub fn create_card(state: State<'_, AppState>, card: NewNote) -> Result<Note> {
    actions::canon::create_card(&state.conn(), card)
}

/// Write the description a picture generator is given for a card, by hand;
/// `None` clears it.
#[tauri::command]
pub fn describe_card(state: State<'_, AppState>, id: String, text: Option<String>) -> Result<Note> {
    actions::canon::describe(&state.conn(), &id, text, None)
}

/// Several facts at once, one gesture (v0.142).
#[tauri::command]
pub fn add_facts(state: State<'_, AppState>, facts: Vec<NewFact>) -> Result<Vec<Fact>> {
    actions::canon::add_facts(&state.conn(), facts)
}

#[tauri::command]
pub fn add_fact(state: State<'_, AppState>, fact: NewFact) -> Result<Fact> {
    actions::canon::add_fact(&state.conn(), fact)
}

#[tauri::command]
pub fn update_fact(state: State<'_, AppState>, id: String, patch: FactPatch) -> Result<Fact> {
    actions::canon::update_fact(&state.conn(), &id, patch)
}

/// The works of a subject checked against the space's rules (v0.151, FR-20
/// 20.2): one work, a collection, a month, or the whole space.
#[tauri::command]
pub fn check_quotas(state: State<'_, AppState>, subject: QuotaSubject) -> Result<QuotaReport> {
    crate::canon::quota::check(&state.conn(), &subject)
}

/// A proposal read against the space's quotas, its banks and its register as
/// things would stand with it applied (v0.153, FR-20 20.4): the checklist
/// shown before "Apply all" - of a month, and since v0.179 of one work.
#[tauri::command]
pub fn check_proposal(
    state: State<'_, AppState>,
    message_id: String,
) -> Result<crate::checklist::ProposalCheck> {
    let conn = state.conn();
    let message = crate::assistant::message(&conn, &message_id)?
        .ok_or_else(|| crate::error::Error::not_found("message", &message_id))?;
    let chat = crate::assistant::get(&conn, &message.chat_id)?
        .ok_or_else(|| crate::error::Error::not_found("chat", &message.chat_id))?;
    let proposal = actions::proposal::stored_proposal(&message.meta)?;
    crate::checklist::check(&conn, &chat, &proposal)
}

/// The items of the banks bound to an overview field, as a work is offered
/// them on the day it goes out: the free first (v0.179, FR-20 20.2).
#[tauri::command]
pub fn bank_offers(
    state: State<'_, AppState>,
    work_id: String,
    field: String,
) -> Result<Vec<crate::canon::pool::BankOffer>> {
    crate::canon::pool::offered(&state.conn(), &work_id, &field)
}

/// An item of a bank marked used by a work on a day (v0.151).
#[tauri::command]
pub fn use_bank_item(
    state: State<'_, AppState>,
    fact_id: String,
    work_id: String,
    date: String,
) -> Result<Fact> {
    actions::canon::use_bank_item(&state.conn(), &fact_id, &work_id, &date)
}

#[tauri::command]
pub fn retire_fact(state: State<'_, AppState>, id: String, reason: String) -> Result<Fact> {
    actions::canon::retire_fact(&state.conn(), &id, &reason)
}

#[tauri::command]
pub fn reorder_facts(
    state: State<'_, AppState>,
    note_id: String,
    section: String,
    ids: Vec<String>,
) -> Result<()> {
    actions::canon::reorder_facts(&state.conn(), &note_id, &section, &ids)
}

/// Make every draft of a card's section canon. Returns how many it settled.
#[tauri::command]
pub fn settle_section(
    state: State<'_, AppState>,
    note_id: String,
    section: String,
) -> Result<usize> {
    actions::canon::settle_section(&state.conn(), &note_id, &section)
}

/// Move a fact to the trash, with its pictures. Returns the trash entry.
#[tauri::command]
pub fn delete_fact(state: State<'_, AppState>, id: String) -> Result<String> {
    actions::trash::discard(&state.conn(), Entity::Fact, &id)
}

#[tauri::command]
pub fn relate_cards(state: State<'_, AppState>, link: NewCanonLink) -> Result<CanonLink> {
    actions::canon::relate(&state.conn(), link)
}

#[tauri::command]
pub fn update_relation(
    state: State<'_, AppState>,
    id: String,
    patch: CanonLinkPatch,
) -> Result<CanonLink> {
    actions::canon::update_relation(&state.conn(), &id, patch)
}

#[tauri::command]
pub fn unrelate_cards(state: State<'_, AppState>, id: String) -> Result<()> {
    actions::canon::unrelate(&state.conn(), &id)
}

/// A picture pasted straight onto a card, or onto one of its facts.
#[tauri::command(async)]
pub fn paste_card_picture(
    state: State<'_, AppState>,
    picture: NewAsset,
    bytes: Vec<u8>,
    name: String,
) -> Result<Asset> {
    let media = state.media_dir()?;
    actions::canon::paste_picture(&state.conn(), &media, picture, &bytes, &name)
}

/// Give a picture of a card another role.
#[tauri::command]
pub fn set_picture_role(state: State<'_, AppState>, id: String, role: String) -> Result<Asset> {
    actions::canon::set_picture_role(&state.conn(), &id, &role)
}

/// Every proposal for the canon nobody has answered, with the cards each
/// touches - what the Canon screen shows beside an open card.
#[tauri::command]
pub fn pending_canon_proposals(
    state: State<'_, AppState>,
    locale: Option<String>,
) -> Result<Vec<crate::assistant::apply::CanonProposal>> {
    let conn = state.conn();
    let speech = locale
        .as_deref()
        .map_or(crate::speech::Speech::ENGLISH, crate::speech::Speech::of);
    crate::assistant::apply::pending_canon(&conn, &active(&conn)?, speech)
}

/// A proposal for the canon read against the canon as it stands now: for each
/// fact, the card and section it lands in, the fact it changes, the facts it
/// contradicts, and whether the card already says the same.
#[tauri::command]
pub fn review_canon_proposal(
    state: State<'_, AppState>,
    message_id: String,
) -> Result<Vec<crate::canon::proposal::FactReview>> {
    let conn = state.conn();
    let message = crate::assistant::message(&conn, &message_id)?
        .ok_or_else(|| crate::Error::not_found("message", &message_id))?;
    let proposal = message
        .meta
        .get("proposal")
        .cloned()
        .map(serde_json::from_value::<crate::assistant::proposal::Proposal>)
        .transpose()?;
    match proposal {
        Some(crate::assistant::proposal::Proposal::Canon { package }) => {
            crate::canon::proposal::review(&conn, &package)
        }
        _ => Ok(Vec::new()),
    }
}
