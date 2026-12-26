//! The assistant: chats, runs of the CLI, background tasks and their queue,
//! and the proposals they bring back.
//!
//! This is the one part of the command layer with machinery of its own: a
//! run is a process the window started, pumped on a thread of its own, and
//! the queue is drained when one ends. None of it writes the workspace - a
//! run writes its chat, which is this device's conversation - and what a
//! proposal says is kept through [`crate::actions::proposal`].

use std::sync::Arc;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use super::{active, desk};
use crate::actions;
use crate::assistant::run::{self as assistant_run, Emission, Run, Sink};
use crate::assistant::settings::{self, AssistantSettings, RunSees};
use crate::assistant::{self, Chat, NewChat, Transcript, cli, prompt};
use crate::error::{Error, Result};
use crate::profile;
use crate::speech::Speech;
use crate::state::AppState;

/// Whether the AI panel can work on this machine. Never an error: "not
/// installed" is something the panel shows, and the rest of kilna is
/// unaffected. Off the main thread: it starts a program, which is a second the
/// window would otherwise stand still for.
#[tauri::command(async)]
pub fn assistant_status() -> cli::Availability {
    cli::probe()
}

/// What the person decided about the assistant on this workspace.
#[tauri::command]
pub fn assistant_settings(state: State<'_, AppState>) -> Result<AssistantSettings> {
    settings::read(&state.app())
}

/// Set how many runs may go at once. A higher limit has room at once, so what
/// the queue holds starts now rather than when the next run ends; a lower one
/// stops nothing and starts nothing more until there is room under it.
#[tauri::command]
pub fn set_parallel_runs(
    app: AppHandle,
    state: State<'_, AppState>,
    runs: usize,
) -> Result<AssistantSettings> {
    let settings = settings::set_parallel_runs(&state.app(), runs)?;
    state.runs().set_limit(settings.parallel_runs);
    // One task per call: an ending frees one slot, and a higher limit may have
    // freed several. Each call takes at least one task off the line, so this
    // ends when the slots or the line do.
    while state.runs().has_slot() && !state.queue().is_empty() {
        drain_queue(&app);
    }
    Ok(settings)
}

/// Set the model a run starts with, or clear it with nothing.
#[tauri::command]
pub fn set_run_model(
    state: State<'_, AppState>,
    model: Option<String>,
) -> Result<AssistantSettings> {
    settings::set_model(&state.app(), model.as_deref())
}

/// Set what a run may read beyond what its prompt carries.
#[tauri::command]
pub fn set_run_sees(state: State<'_, AppState>, sees: RunSees) -> Result<AssistantSettings> {
    settings::set_run_sees(&state.app(), sees)
}

/// What a run on this work may read beyond its prompt, as the setting stands:
/// the paths its brief names, for the window to show before a task starts.
/// Empty when the setting opens nothing, or the work has no files to open.
#[tauri::command]
pub fn run_sight(state: State<'_, AppState>, work_id: String) -> Result<Vec<String>> {
    if settings::read(&state.app())?.run_sees == RunSees::Nothing {
        return Ok(Vec::new());
    }
    Ok(settings::work_sight(&state.conn(), &work_id)?.named)
}

/// The command that registers this build with Claude Code, for the settings
/// screen to show. Read-only: it names this executable, nothing more.
#[tauri::command]
pub fn mcp_registration() -> Result<String> {
    crate::mcp::registration_command()
}

/// Chats of the active profile as the list draws them — named, priced, tied
/// to their work. `work_id` narrows to one work's chats.
#[tauri::command]
pub fn list_chat_summaries(
    state: State<'_, AppState>,
    work_id: Option<String>,
) -> Result<Vec<assistant::ChatSummary>> {
    let conn = state.conn();
    assistant::summaries(&conn, &active(&conn)?, work_id.as_deref())
}

#[tauri::command]
pub fn create_chat(state: State<'_, AppState>, chat: NewChat) -> Result<Chat> {
    let conn = state.conn();
    assistant::create(&conn, &active(&conn)?, chat)
}

/// Name a chat, or clear the name with `None` so it borrows its first
/// question again.
#[tauri::command]
pub fn rename_chat(state: State<'_, AppState>, id: String, title: Option<String>) -> Result<()> {
    assistant::rename(&state.conn(), &id, title.as_deref())
}

#[tauri::command]
pub fn get_transcript(
    state: State<'_, AppState>,
    chat_id: String,
    locale: Option<String>,
) -> Result<Option<Transcript>> {
    let speech = speech_of(locale.as_deref());
    assistant::transcript_in(&state.conn(), &chat_id, speech)
}

#[tauri::command]
pub fn delete_chat(state: State<'_, AppState>, id: String) -> Result<()> {
    assistant::delete(&state.conn(), &id)
}

/// Star an answer to come back to, or take the star away; the moment it was
/// starred comes back, or nothing once it is not (v0.106).
#[tauri::command]
pub fn star_answer(
    state: State<'_, AppState>,
    message_id: String,
    starred: bool,
) -> Result<Option<String>> {
    assistant::star(&state.conn(), &message_id, starred)
}

/// The starred answers of the active profile, newest star first; `work_id`
/// narrows to the chats about one work.
#[tauri::command]
pub fn starred_answers(
    state: State<'_, AppState>,
    work_id: Option<String>,
) -> Result<Vec<assistant::StarredAnswer>> {
    let conn = state.conn();
    assistant::starred(&conn, &active(&conn)?, work_id.as_deref())
}

/// Keep what a message proposes — a version, a score, a note, a whole
/// package — and mark the message applied, all as one unit. `space` names
/// another space the message is in (v1.16): what it proposes lands there.
#[tauri::command(async)]
pub fn apply_proposal(
    app: AppHandle,
    state: State<'_, AppState>,
    message_id: String,
    overrides: Option<actions::proposal::Overrides>,
    space: Option<String>,
) -> Result<actions::proposal::Outcome> {
    let overrides = overrides.unwrap_or_default();
    let open = state.space_id();
    let space = space.unwrap_or_else(|| open.clone());
    let outcome = {
        let conn = desk::to_write(&state, &space)?;
        actions::proposal::apply(&conn, &message_id, overrides)?
    };
    // A text of another space is scored by itself when that space is open.
    if space == open {
        kept_touched(&app, std::slice::from_ref(&outcome));
    }
    Ok(outcome)
}

/// Every proposal of this machine's spaces nobody has answered, newest first
/// (v1.16, ADR 0173).
#[tauri::command(async)]
pub fn proposal_queue(
    state: State<'_, AppState>,
    locale: Option<String>,
) -> Result<Vec<QueuedProposal>> {
    let speech = speech_of(locale.as_deref());
    let mut found = waiting_in(&state.conn(), &state.space_id(), None, speech)?;
    for space in crate::background::others(state.inner()) {
        // A space that cannot be read now keeps its proposals to itself, as
        // it does its notices.
        if let Some(conn) = crate::space::peek(&space) {
            found.extend(
                waiting_in(&conn, &space.id, Some(&space.name), speech).unwrap_or_default(),
            );
        }
    }
    found.sort_by(|left, right| right.created_at.cmp(&left.created_at));
    Ok(found)
}

/// One proposal of a space, part by part: what changes, why, and what each
/// part is kept by.
#[tauri::command(async)]
pub fn review_proposal(
    state: State<'_, AppState>,
    space: String,
    message_id: String,
    locale: Option<String>,
) -> Result<actions::proposal::ProposalReview> {
    let conn = desk::to_read(&state, &space)?;
    actions::proposal::review(&conn, &message_id, speech_of(locale.as_deref()))
}

fn speech_of(locale: Option<&str>) -> Speech<'_> {
    locale.map_or(Speech::ENGLISH, Speech::of)
}

/// A proposal waiting for an answer, as the queue lists it.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct QueuedProposal {
    pub space_id: String,
    /// The space's name; none for the open one, which the window names.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub space: Option<String>,
    pub message_id: String,
    pub chat_id: String,
    pub kind: String,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub work_id: Option<String>,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
    /// What its parts are called, in their order, each once.
    pub parts: Vec<String>,
    pub created_at: String,
}

/// The proposals waiting in one space. One that cannot be read is still
/// listed, by its kind: it waits, and can be turned down.
fn waiting_in(
    conn: &rusqlite::Connection,
    space_id: &str,
    space: Option<&str>,
    speech: Speech<'_>,
) -> Result<Vec<QueuedProposal>> {
    Ok(assistant::apply::pending(conn, &active(conn)?)?
        .into_iter()
        .map(|pending| {
            let review = actions::proposal::review(conn, &pending.message_id, speech).ok();
            let (about, parts) = review.map_or_else(
                || (pending.chat_title.clone(), Vec::new()),
                |review| {
                    let mut names: Vec<String> = Vec::new();
                    for part in review.parts {
                        if !names.contains(&part.label) {
                            names.push(part.label);
                        }
                    }
                    (review.about, names)
                },
            );
            QueuedProposal {
                space_id: space_id.to_owned(),
                space: space.map(str::to_owned),
                message_id: pending.message_id,
                chat_id: pending.chat_id,
                kind: pending.kind,
                work_id: pending.work_id,
                about,
                parts,
                created_at: pending.created_at,
            }
        })
        .collect())
}

/// What was kept may be a reason to score a text (v0.170): a version made
/// the current one, a work made with its text, a stage raised by a field -
/// whoever proposed it, the window's assistant or an agent over MCP, whose
/// edits reach a work no other way. Asked once per work, and only for what
/// changed a work: a kept score or a kept note is no reason.
pub(super) fn kept_touched(app: &AppHandle, outcomes: &[actions::proposal::Outcome]) {
    let mut asked: Vec<&str> = Vec::new();
    for outcome in outcomes {
        let changed =
            outcome.created_work || !outcome.versions.is_empty() || !outcome.fields.is_empty();
        if let Some(work_id) = outcome.work_id.as_deref()
            && changed
            && !asked.contains(&work_id)
        {
            asked.push(work_id);
            text_touched(app, work_id, Asked::Now);
        }
    }
}

/// Keep every proposal in a chat nobody has answered yet — one click for a
/// week of an agent's suggestions.
#[tauri::command]
pub fn apply_pending_proposals(
    app: AppHandle,
    state: State<'_, AppState>,
    chat_id: String,
) -> Result<Vec<actions::proposal::Outcome>> {
    let outcomes = actions::proposal::apply_pending(&state.conn(), &chat_id)?;
    kept_touched(&app, &outcomes);
    Ok(outcomes)
}

/// Every proposal waiting for an answer, across every chat of the profile:
/// what the bell reads.
#[tauri::command]
pub fn pending_proposals(state: State<'_, AppState>) -> Result<Vec<assistant::apply::Pending>> {
    let conn = state.conn();
    assistant::apply::pending(&conn, &active(&conn)?)
}

/// The scores proposed for a work that wait for an answer, for its Score tab.
#[tauri::command]
pub fn waiting_scores(
    state: State<'_, AppState>,
    work_id: String,
) -> Result<Vec<assistant::apply::WaitingScore>> {
    assistant::apply::waiting_scores(&state.conn(), &work_id)
}

/// Every comment read off a screenshot and every drafted reply that waits for
/// the person, with what each says.
#[tauri::command]
pub fn pending_comment_proposals(
    state: State<'_, AppState>,
) -> Result<Vec<assistant::apply::CommentProposal>> {
    let conn = state.conn();
    assistant::apply::pending_comments(&conn, &active(&conn)?)
}

/// Say yes or no to one link of a proposal of words (v1.39, ADR 0208).
#[tauri::command(async)]
pub fn answer_link(
    state: State<'_, AppState>,
    message_id: String,
    item: String,
    yes: bool,
) -> Result<()> {
    actions::proposal::answer_link(&state.conn(), &message_id, &item, yes)
}

/// Turn a proposal down. The answer stays in the chat; it stops waiting.
/// `space` names another space the message is in.
#[tauri::command(async)]
pub fn dismiss_proposal(
    state: State<'_, AppState>,
    message_id: String,
    space: Option<String>,
) -> Result<()> {
    let space = space.unwrap_or_else(|| state.space_id());
    let conn = desk::to_write(&state, &space)?;
    assistant::apply::dismiss(&conn, &message_id)
}

/// Take back turning a proposal down (v1.9.2): it waits as it did.
#[tauri::command(async)]
pub fn restore_proposal(
    state: State<'_, AppState>,
    message_id: String,
    space: Option<String>,
) -> Result<()> {
    let space = space.unwrap_or_else(|| state.space_id());
    let conn = desk::to_write(&state, &space)?;
    assistant::apply::take_up_again(&conn, &message_id)
}

/// What the runs have cost since the window's midnight and since its Monday,
/// and the week's budget (v0.107). The moments are the window's, as it
/// writes them: its day is not UTC's.
#[tauri::command]
pub fn assistant_spend(
    state: State<'_, AppState>,
    day_from: String,
    week_from: String,
) -> Result<assistant::spend::Spend> {
    state.auto_score().week_began(&week_from);
    let conn = state.conn();
    let others = crate::space::others_to_count(&state.app(), state.app_dir(), &state.space_id());
    let spaces: Vec<&rusqlite::Connection> = std::iter::once(&*conn).chain(others.iter()).collect();
    assistant::spend::read(
        &spaces,
        &state.app(),
        assistant::spend::Since {
            day: &day_from,
            week: &week_from,
        },
    )
}

/// The same, and the week's crossing of its budget written into the history
/// the first time it is seen - asked when a run ends and at startup.
#[tauri::command]
pub fn check_spend(
    state: State<'_, AppState>,
    day_from: String,
    week_from: String,
) -> Result<assistant::spend::SpendCheck> {
    state.auto_score().week_began(&week_from);
    let conn = state.conn();
    let others = crate::space::others_to_count(&state.app(), state.app_dir(), &state.space_id());
    let spaces: Vec<&rusqlite::Connection> = std::iter::once(&*conn).chain(others.iter()).collect();
    assistant::spend::check(
        &spaces,
        &state.app(),
        &active(&conn)?,
        assistant::spend::Since {
            day: &day_from,
            week: &week_from,
        },
    )
}

/// Set what a week of runs may cost, or clear it with nothing.
#[tauri::command]
pub fn set_weekly_budget(state: State<'_, AppState>, budget: Option<f64>) -> Result<Option<f64>> {
    assistant::spend::set_budget(&state.app(), budget)
}

/// What an action's runs have cost and how long they took lately, by model.
#[tauri::command]
pub fn action_costs(
    state: State<'_, AppState>,
    action: String,
) -> Result<Vec<assistant::spend::ModelCost>> {
    assistant::spend::by_model(&state.conn(), &action)
}

/// Sends run events to the window.
///
/// A failed emit is not worth failing a run over: the panel replays from the
/// stored events whenever it comes back.
struct WindowSink(AppHandle);

impl Sink for WindowSink {
    fn emit(&self, emission: &Emission) {
        let _ = self.0.emit(assistant_run::EVENT, emission);
    }
}

/// What a question typed in the panel can take with it (v1.39).
#[tauri::command]
pub fn question_sight(
    state: State<'_, AppState>,
    work_id: Option<String>,
    version_id: Option<String>,
) -> Result<assistant::told::QuestionSight> {
    assistant::told::sight(&state.conn(), work_id.as_deref(), version_id.as_deref())
}

/// Start a run and return before the CLI answers.
///
/// The run belongs to the chat from here on: navigating away, closing the
/// panel or opening another work leaves it going. What it says arrives as
/// `assistant:run` events, and is stored as it arrives so a panel that was
/// elsewhere can replay it.
///
/// `action` is the key of the action that wrote the prompt, when the person
/// only sent it. `told` is what they chose to go with the question, kept for the
/// ones after it.
#[tauri::command]
pub fn start_run(
    app: AppHandle,
    state: State<'_, AppState>,
    chat_id: String,
    prompt: String,
    action: Option<String>,
    told: Option<Vec<String>>,
) -> Result<Run> {
    let runs = Arc::clone(state.runs());
    let workdir = state.assistant_dir();

    let chosen = settings::read(&state.app())?;
    let (run, stream) = {
        let conn = state.conn();
        if let Some(told) = &told {
            assistant::tell(&conn, &chat_id, told)?;
        }
        assistant_run::start(
            &conn,
            &chosen,
            &runs,
            &chat_id,
            &prompt,
            workdir.as_deref(),
            action.map_or(assistant_run::Asked::Typed, assistant_run::Asked::Prepared),
            &[],
        )?
    };
    let alongside = state.alongside();

    let sink: Arc<dyn Sink> = Arc::new(WindowSink(app.clone()));
    let started = run.clone();

    // A thread rather than an async task: the CLI is read with blocking IO,
    // and a run holds its thread for as long as the answer takes.
    std::thread::spawn(move || {
        let open = || alongside.open();
        assistant_run::pump(&runs, &sink, &started, &stream, open);
    });

    Ok(run)
}

/// Stop a run. Whatever it had already said stays in the chat. A run that
/// finished between the click and the call has nothing to stop, and nothing
/// worth telling a person.
#[tauri::command]
pub fn cancel_run(state: State<'_, AppState>, id: String) -> Result<()> {
    state.runs().cancel(&id);
    Ok(())
}

/// Runs of a chat, newest first — the panel's replay.
#[tauri::command]
pub fn list_runs(state: State<'_, AppState>, chat_id: String) -> Result<Vec<Run>> {
    assistant_run::list(&state.conn(), &chat_id)
}

/// Which chats are working right now, for the panel's badge.
#[tauri::command]
pub fn active_runs(state: State<'_, AppState>) -> Vec<String> {
    state.runs().active_chats()
}

/// What a task is about, as the window sends it.
///
/// One argument rather than four: the version, the scene, the block and the
/// reference files travel together everywhere else, and a command with eight
/// parameters is one where a caller swaps two of the same type without the
/// compiler noticing.
#[derive(Default, serde::Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields)]
pub struct TaskAbout {
    #[serde(default)]
    pub version_id: Option<String>,
    /// The version standing beside it, for an action about two.
    #[serde(default)]
    pub against_id: Option<String>,
    #[serde(default)]
    pub scene_id: Option<String>,
    /// One prompt block of that scene, when the action is aimed at one.
    #[serde(default)]
    pub block: Option<String>,
    #[serde(default)]
    pub attachments: Option<Vec<String>>,
    /// The style bricks picked for this run, in the order they were picked.
    #[serde(default)]
    pub style_brick_ids: Option<Vec<String>>,
    /// The lines selected in the text, for an action about a selection.
    #[serde(default)]
    pub selection: Option<String>,
    /// The person's day, as a date: the week `{week}` reads is the one it
    /// falls in.
    #[serde(default)]
    pub today: Option<String>,
}

impl TaskAbout {
    /// The borrowed form the task module reads.
    fn as_about<'a>(
        &'a self,
        attachments: &'a [String],
        style_brick_ids: &'a [String],
    ) -> assistant::task::About<'a> {
        assistant::task::About {
            version_id: self.version_id.as_deref(),
            against_id: self.against_id.as_deref(),
            scene_id: self.scene_id.as_deref(),
            block: self.block.as_deref(),
            attachments,
            style_brick_ids,
            selection: self.selection.as_deref(),
            today: self.today.as_deref(),
        }
    }
}

/// What a started task tells the card: where it went, and what it is.
#[derive(serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct StartedTask {
    pub chat_id: String,
    pub run_id: String,
    /// The key the card disables its button by.
    pub task_key: String,
    /// The chat's name, so a toast can say where the answer will be.
    pub title: String,
}

/// Run a profile action against a work without opening the panel.
///
/// The action is rendered, given a chat of its own, and started — the call
/// returns as soon as the CLI is spawned, like [`start_run`]. Nothing is
/// inserted anywhere by the run itself: the answer lands in its chat, and what
/// the card does with it is the card's decision.
#[tauri::command]
pub fn start_task(
    app: AppHandle,
    state: State<'_, AppState>,
    work_id: String,
    action: String,
    about: Option<TaskAbout>,
) -> Result<StartedTask> {
    let about = about.unwrap_or_default();
    let attachments = about.attachments.clone().unwrap_or_default();
    let styles = about.style_brick_ids.clone().unwrap_or_default();
    spawn_task(
        &app,
        state.inner(),
        &work_id,
        &action,
        about.as_about(&attachments, &styles),
        false,
    )
}

/// What a task would send, without sending it: the prompt and the method,
/// composed by the very call that starts one, so the preview and the run
/// cannot part.
#[tauri::command]
pub fn preview_task(
    state: State<'_, AppState>,
    work_id: String,
    action: String,
    about: Option<TaskAbout>,
) -> Result<assistant::task::Composed> {
    let about = about.unwrap_or_default();
    let attachments = about.attachments.clone().unwrap_or_default();
    let styles = about.style_brick_ids.clone().unwrap_or_default();
    assistant::task::compose(
        &state.conn(),
        &work_id,
        &action,
        about.as_about(&attachments, &styles),
    )
}

/// What describing a brick would send, without sending it.
#[tauri::command]
pub fn preview_style_task(
    state: State<'_, AppState>,
    id: String,
    action: String,
) -> Result<assistant::task::Composed> {
    assistant::task::compose_for_style(&state.conn(), &id, &action).map(|(composed, _)| composed)
}

/// Describe a brick from its references: the same machinery a work's action
/// uses, aimed at the dictionary instead of a card.
#[tauri::command]
pub fn start_style_task(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    action: String,
) -> Result<StartedTask> {
    let state = state.inner();
    // Checked before the chat is opened, for the reason `spawn_task` checks
    // first: a refused duplicate must not leave an empty chat behind for
    // every impatient second click.
    if state
        .runs()
        .task_running(&assistant::task::style_key(&action, &id))
    {
        return Err(Error::AlreadyRunning);
    }
    let prepared = assistant::task::prepare_for_style(&state.conn(), &id, &action)?;
    launch(&app, state, prepared, None)
}

/// What explaining phrases would send, without sending it: every batch the
/// list is cut into (v1.39), since each is a message of its own.
#[derive(serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct PhrasesPreview {
    pub batches: Vec<PhraseBatch>,
    /// How many of them would start at once; the rest wait for a slot.
    pub slots: usize,
}

/// One batch of phrases, as it would be sent.
#[derive(serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct PhraseBatch {
    pub composed: assistant::task::Composed,
    pub phrases: usize,
    pub first: String,
    pub last: String,
}

/// The batches a list of phrases is explained in, less the ones already being
/// explained or waiting to be. Asked by the preview and by the start alike, so
/// what was read is what goes.
fn phrase_batches<'a>(
    state: &AppState,
    composition: &str,
    phrases: &'a [assistant::task::PhraseAsked],
    action: &str,
) -> Vec<&'a [assistant::task::PhraseAsked]> {
    phrases
        .chunks(assistant::task::PHRASES_AT_ONCE)
        .filter(|batch| {
            let key = assistant::task::phrases_key(action, composition, batch);
            !state.runs().task_running(&key) && !state.queue().holds(&key)
        })
        .collect()
}

/// The phrases of a list that say something.
fn said(phrases: Vec<assistant::task::PhraseAsked>) -> Vec<assistant::task::PhraseAsked> {
    phrases
        .into_iter()
        .filter(|asked| !asked.phrase.trim().is_empty())
        .collect()
}

#[tauri::command]
pub fn preview_phrases_task(
    state: State<'_, AppState>,
    composition: String,
    phrases: Vec<assistant::task::PhraseAsked>,
    action: String,
) -> Result<PhrasesPreview> {
    let state = state.inner();
    let phrases = said(phrases);
    let conn = state.conn();
    if phrases.is_empty() {
        // Refused in the words of the action, as the start refuses it.
        assistant::task::compose_for_phrases(&conn, &composition, &phrases, &action)?;
    }
    let batches = phrase_batches(state, &composition, &phrases, &action)
        .into_iter()
        .map(|batch| {
            let (composed, _) =
                assistant::task::compose_for_phrases(&conn, &composition, batch, &action)?;
            let named = |one: Option<&assistant::task::PhraseAsked>| {
                one.map(|asked| asked.phrase.trim().to_owned())
                    .unwrap_or_default()
            };
            Ok(PhraseBatch {
                composed,
                phrases: batch.len(),
                first: named(batch.first()),
                last: named(batch.last()),
            })
        })
        .collect::<Result<Vec<_>>>()?;
    if batches.is_empty() {
        return Err(Error::AlreadyRunning);
    }
    Ok(PhrasesPreview {
        batches,
        slots: state.runs().free_slots(),
    })
}

/// What explaining phrases started: a task per batch the slots had room
/// for, and how many batches wait for one (v0.175).
#[derive(serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct PhraseTasks {
    pub started: Vec<StartedTask>,
    pub queued: usize,
}

/// Explain phrases the dictionary does not know: an action about phrases,
/// answered with bricks to keep (v0.94). A list longer than one task takes
/// is explained in batches of [`assistant::task::PHRASES_AT_ONCE`] (v0.175):
/// as many start as there are slots, and the rest wait in the line a bulk
/// action of works waits in.
#[tauri::command]
pub fn start_phrases_task(
    app: AppHandle,
    state: State<'_, AppState>,
    composition: String,
    phrases: Vec<assistant::task::PhraseAsked>,
    action: String,
) -> Result<PhraseTasks> {
    let state = state.inner();
    let phrases = said(phrases);
    if phrases.is_empty() {
        // Refused in the words of the action, as a single task is.
        assistant::task::compose_for_phrases(&state.conn(), &composition, &phrases, &action)?;
    }
    let chunks = phrase_batches(state, &composition, &phrases, &action);
    // Followed as one (v0.178), each task named by its first phrase.
    let followed = uuid::Uuid::new_v4().to_string();
    if chunks.len() > 1 {
        state.batches().open(
            &followed,
            crate::batch::BatchOf::Action {
                action: action.clone(),
            },
            chunks
                .iter()
                .map(|batch| crate::batch::Asked {
                    key: assistant::task::phrases_key(&action, &composition, batch),
                    work_id: None,
                    title: batch
                        .first()
                        .map(|one| one.phrase.clone())
                        .unwrap_or_default(),
                })
                .collect(),
        );
    }
    let mut started = Vec::new();
    let mut queued = 0;
    for (at, batch) in chunks.iter().enumerate() {
        let went = if state.runs().has_slot() {
            assistant::task::prepare_for_phrases(&state.conn(), &composition, batch, &action)
                .and_then(|prepared| launch(&app, state, prepared, None))
                .map(|one| started.push(one))
        } else {
            let pushed = state.queue().push(assistant::queue::Pending {
                subject: assistant::queue::Subject::Phrases {
                    composition: composition.clone(),
                    phrases: batch.to_vec(),
                },
                action: action.clone(),
                today: None,
                background: false,
            });
            if pushed {
                queued += 1;
            } else {
                let key = assistant::task::phrases_key(&action, &composition, batch);
                state.batches().forget(&followed, &key);
            }
            Ok(())
        };
        // What could not start ends the gesture, as it did before batches
        // were followed: what never started leaves the batch with it.
        if let Err(cause) = went {
            for rest in &chunks[at..] {
                let key = assistant::task::phrases_key(&action, &composition, rest);
                state.batches().forget(&followed, &key);
            }
            return Err(cause);
        }
    }
    if started.is_empty() && queued == 0 {
        return Err(Error::AlreadyRunning);
    }
    if queued > 0 {
        let _ = app.emit(TASK_QUEUE_EVENT, queue_state(state));
    }
    Ok(PhraseTasks { started, queued })
}

/// What an action on a card of the canon would send, without sending it.
#[tauri::command]
pub fn preview_card_task(
    state: State<'_, AppState>,
    id: String,
    action: String,
) -> Result<assistant::task::Composed> {
    assistant::task::compose_for_card(&state.conn(), &id, &action).map(|(composed, _)| composed)
}

/// Gather a card's facts out of its note, or describe it for a picture
/// generator: the same machinery a work's action uses, aimed at the canon.
#[tauri::command]
pub fn start_card_task(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    action: String,
) -> Result<StartedTask> {
    let state = state.inner();
    if state
        .runs()
        .task_running(&assistant::task::card_key(&action, &id))
    {
        return Err(Error::AlreadyRunning);
    }
    let prepared = assistant::task::prepare_for_card(&state.conn(), &id, &action)?;
    launch(&app, state, prepared, None)
}

/// What writing a release's metadata would send, without sending it.
#[tauri::command]
pub fn preview_release_task(
    state: State<'_, AppState>,
    id: String,
    action: String,
) -> Result<assistant::task::Composed> {
    assistant::task::compose_for_release(&state.conn(), &id, &action).map(|(composed, _)| composed)
}

/// Write what a release goes out under, in the background (v0.86). The
/// fields nobody has written yet are filled when the answer comes; the ones
/// already started wait beside it as a proposal.
#[tauri::command]
pub fn start_release_task(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    action: String,
) -> Result<StartedTask> {
    let state = state.inner();
    if state
        .runs()
        .task_running(&assistant::task::release_key(&action, &id))
    {
        return Err(Error::AlreadyRunning);
    }
    let prepared = assistant::task::prepare_for_release(&state.conn(), &id, &action)?;
    launch(&app, state, prepared, None)
}

/// What asking a cover's board for ideas would send, without sending it.
#[tauri::command]
pub fn preview_cover_task(
    state: State<'_, AppState>,
    id: String,
    action: String,
    request: crate::cover::idea::IdeaRequest,
) -> Result<assistant::task::Composed> {
    assistant::task::compose_for_cover(&state.conn(), &id, &action, &request)
        .map(|(composed, _)| composed)
}

/// Ask for ideas for a publication's cover, in the background (v0.89). They
/// land on its board as soon as the answer comes (ADR 0050).
#[tauri::command]
pub fn start_cover_task(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    action: String,
    request: crate::cover::idea::IdeaRequest,
) -> Result<StartedTask> {
    let state = state.inner();
    if state
        .runs()
        .task_running(&assistant::task::cover_key(&action, &id))
    {
        return Err(Error::AlreadyRunning);
    }
    let prepared = assistant::task::prepare_for_cover(&state.conn(), &id, &action, &request)?;
    launch(&app, state, prepared, None)
}

/// What asking an experiment's board for trials would send, without sending
/// it.
#[tauri::command]
pub fn preview_lab_task(
    state: State<'_, AppState>,
    id: String,
    action: String,
    request: crate::lab::answer::TrialRequest,
) -> Result<assistant::task::Composed> {
    assistant::task::compose_for_lab(&state.conn(), &id, &action, &request)
        .map(|(composed, _)| composed)
}

/// Ask for trials for an experiment's board, in the background (v0.95). They
/// land on the board as soon as the answer comes (ADR 0061).
#[tauri::command]
pub fn start_lab_task(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    action: String,
    request: crate::lab::answer::TrialRequest,
) -> Result<StartedTask> {
    let state = state.inner();
    if state
        .runs()
        .task_running(&assistant::task::lab_key(&action, &id, &request))
    {
        return Err(Error::AlreadyRunning);
    }
    let prepared = assistant::task::prepare_for_lab(&state.conn(), &id, &action, &request)?;
    launch(&app, state, prepared, None)
}

/// What asking a board of a work's conception for cards would send, without
/// sending it.
#[tauri::command]
pub fn preview_board_task(
    state: State<'_, AppState>,
    id: String,
    action: String,
    request: crate::board::answer::CardRequest,
) -> Result<assistant::task::Composed> {
    assistant::task::compose_for_board(&state.conn(), &id, &action, &request)
        .map(|(composed, _)| composed)
}

/// Ask a board of a work's conception for cards, in the background (v0.99).
/// They land on the board as soon as the answer comes (ADR 0065). One run
/// at a time per board.
#[tauri::command]
pub fn start_board_task(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    action: String,
    board: String,
    request: crate::board::answer::CardRequest,
) -> Result<StartedTask> {
    let state = state.inner();
    if assistant::task::board_running(state.runs(), &action, &id, &board) {
        return Err(Error::AlreadyRunning);
    }
    let prepared = assistant::task::prepare_for_board(&state.conn(), &id, &action, &request)?;
    launch(&app, state, prepared, None)
}

/// Stop a task by what it is rather than by which run carries it: the board
/// that asked for ideas did not necessarily start the run - "Make…" may have.
/// Says whether there was one to stop.
#[tauri::command]
pub fn stop_task(state: State<'_, AppState>, key: String) -> bool {
    state.runs().cancel_task(&key)
}

/// The proposals for one release that still wait, each field beside what is
/// written now.
#[tauri::command]
pub fn release_proposals(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<crate::release_meta::ReleaseProposal>> {
    crate::release_meta::pending(&state.conn(), &id)
}

/// What drafting a reply to a comment would send, without sending it.
#[tauri::command]
pub fn preview_comment_task(
    state: State<'_, AppState>,
    id: String,
    action: String,
    language: Option<String>,
) -> Result<assistant::task::Composed> {
    assistant::task::compose_for_comment(&state.conn(), &id, &action, language.as_deref())
        .map(|(composed, _)| composed)
}

/// Draft a reply to a comment in the background, in the voice of its channel.
/// The answer arrives as a proposal the comment shows; nothing is written
/// until the person keeps it.
#[tauri::command]
pub fn start_comment_task(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    action: String,
    language: Option<String>,
) -> Result<StartedTask> {
    draft_reply(&app, state.inner(), &id, &action, language.as_deref())
}

/// Draft a reply to a comment of the open space: asked for in the window, or
/// from the phone.
pub(super) fn draft_reply(
    app: &AppHandle,
    state: &AppState,
    id: &str,
    action: &str,
    language: Option<&str>,
) -> Result<StartedTask> {
    if state
        .runs()
        .task_running(&assistant::task::comment_key(action, id))
    {
        return Err(Error::AlreadyRunning);
    }
    let prepared = assistant::task::prepare_for_comment(&state.conn(), id, action, language)?;
    launch(app, state, prepared, None)
}

/// How long a pasted screenshot is kept in the temporary folder. Long
/// enough for its run to finish and be retried; after that the comment, if
/// one was kept, is its text, and the picture is not what anyone needs.
const SCREENSHOT_LIFETIME: std::time::Duration = std::time::Duration::from_secs(24 * 60 * 60);

/// One picture of a batch pasted together, as the window read it.
#[derive(serde::Deserialize, ts_rs::TS)]
pub struct PastedShot {
    pub bytes: Vec<u8>,
    /// Its name as it came: the extension it is kept under.
    pub name: String,
}

/// Read pasted screenshots of comments in the background, one reading per
/// picture.
///
/// The pictures go to a temporary folder outside the workspace - they are a
/// way in, not something to keep (migration 0027) - and each is read by the
/// profile's action into a proposal the comments screen offers to keep. The
/// channel and the work are where they were pasted.
///
/// As many start as there are free slots, and the rest wait in the line a
/// bulk action of works waits in (v0.178): until then the window sent one
/// picture at a time, and the fourth of a batch with three slots came back
/// as "the machine is busy". More than one picture is a batch, followed as
/// one ([`crate::batch`]), which "Running now" counts.
#[tauri::command]
#[allow(clippy::too_many_arguments, clippy::needless_pass_by_value)]
pub fn start_screenshot_tasks(
    app: AppHandle,
    state: State<'_, AppState>,
    shots: Vec<PastedShot>,
    channel: String,
    work_id: Option<String>,
    action: String,
    today: String,
) -> Result<StartedBatch> {
    if shots.is_empty() || shots.iter().any(|shot| shot.bytes.is_empty()) {
        return Err(Error::refused("comment.clipboardEmpty"));
    }
    let state = state.inner();

    let not_kept = |cause: std::io::Error| {
        Error::refused("comment.screenshotNotKept").param("cause", cause.to_string())
    };
    let folder = std::env::temp_dir().join("kilna-comment-screenshots");
    std::fs::create_dir_all(&folder).map_err(not_kept)?;
    sweep_screenshots(&folder);
    let mut kept: Vec<(std::path::PathBuf, String)> = Vec::new();
    for shot in &shots {
        let extension = std::path::Path::new(&shot.name)
            .extension()
            .and_then(|ext| ext.to_str())
            .filter(|ext| ext.chars().all(|c| c.is_ascii_alphanumeric()) && ext.len() <= 5)
            .unwrap_or("png")
            .to_ascii_lowercase();
        let path = folder.join(format!("{}.{extension}", uuid::Uuid::new_v4()));
        if let Err(cause) = std::fs::write(&path, &shot.bytes) {
            for (written, _) in &kept {
                let _ = std::fs::remove_file(written);
            }
            return Err(not_kept(cause));
        }
        kept.push((path, shot.name.clone()));
    }
    let screenshot = |path| assistant::task::Screenshot {
        path,
        channel: &channel,
        work_id: work_id.as_deref(),
        today: &today,
    };

    // Refused as a whole before anything starts: an action that cannot read
    // a screenshot, or no channel, is a mistake about every picture.
    let first = assistant::task::compose_for_screenshot(
        &state.conn(),
        &action,
        &screenshot(kept[0].0.as_path()),
    );
    if let Err(cause) = first {
        for (written, _) in &kept {
            let _ = std::fs::remove_file(written);
        }
        return Err(cause);
    }

    let batch = uuid::Uuid::new_v4().to_string();
    if kept.len() > 1 {
        state.batches().open(
            &batch,
            crate::batch::BatchOf::Action {
                action: action.clone(),
            },
            kept.iter()
                .map(|(path, name)| crate::batch::Asked {
                    key: assistant::task::screenshot_key_of(&action, &channel, path),
                    work_id: None,
                    title: name.clone(),
                })
                .collect(),
        );
    }

    let (mut started, mut queued) = (0usize, 0usize);
    let mut skipped: Vec<actions::Skipped> = Vec::new();
    for (path, name) in &kept {
        let key = assistant::task::screenshot_key_of(&action, &channel, path);
        let went = if state.runs().has_slot() {
            let prepared = assistant::task::prepare_for_screenshot(
                &state.conn(),
                &action,
                &screenshot(path.as_path()),
            );
            let launched = prepared.and_then(|prepared| launch(&app, state, prepared, None));
            if launched.is_ok() {
                started += 1;
            }
            launched.map(drop)
        } else if state.queue().push(assistant::queue::Pending {
            subject: assistant::queue::Subject::Screenshot {
                path: path.clone(),
                channel: channel.clone(),
                work_id: work_id.clone(),
            },
            action: action.clone(),
            today: Some(today.clone()),
            background: false,
        }) {
            queued += 1;
            Ok(())
        } else {
            Err(Error::AlreadyRunning)
        };
        // A picture that could not start takes nothing with it: the others
        // are other comments.
        if let Err(cause) = went {
            state.batches().forget(&batch, &key);
            let _ = std::fs::remove_file(path);
            skipped.push(actions::Skipped {
                id: key,
                title: Some(name.clone()),
                reason: cause.reason(),
            });
        }
    }
    if queued > 0 {
        let _ = app.emit(TASK_QUEUE_EVENT, queue_state(state));
    }
    Ok(StartedBatch {
        started,
        queued,
        skipped,
    })
}

/// Remove screenshots older than their lifetime. Best effort: a file that
/// cannot be removed now will be tried again at the next paste.
fn sweep_screenshots(folder: &std::path::Path) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let stale = entry
            .metadata()
            .and_then(|meta| meta.modified())
            .ok()
            .and_then(|at| at.elapsed().ok())
            .is_some_and(|age| age > SCREENSHOT_LIFETIME);
        if stale {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// Start a prepared task and put a thread on it: the run is recorded, the CLI
/// spawned, and the call returns while it answers. What the style, the
/// comment and the screenshot tasks share; a work's task has its own path
/// because the queue starts it too.
fn launch(
    app: &AppHandle,
    state: &AppState,
    prepared: assistant::task::Prepared,
    // The work whose text is being scored by itself, when that is what
    // this is: what it says is dealt with when the run ends.
    scored_alone: Option<String>,
) -> Result<StartedTask> {
    let runs = Arc::clone(state.runs());
    let workdir = state.assistant_dir();
    let chosen = settings::read(&state.app())?;
    let (run, stream) = assistant_run::start(
        &state.conn(),
        &chosen,
        &runs,
        &prepared.chat_id,
        &prepared.prompt,
        workdir.as_deref(),
        assistant_run::Asked::Task(prepared.key.clone()),
        &prepared.attachments,
    )?;
    // A task of a batch is going now; one of no batch changes nothing (v0.178).
    state.batches().task_started(&prepared.key);

    let sink: Arc<dyn Sink> = Arc::new(WindowSink(app.clone()));
    let started = run.clone();
    let handle = app.clone();
    let alongside = state.alongside();
    let chat_id = prepared.chat_id.clone();
    let batches = Arc::clone(state.batches());
    let key = prepared.key.clone();

    std::thread::spawn(move || {
        let ended = {
            let open = move || alongside.open();
            assistant_run::pump(&runs, &sink, &started, &stream, open)
        };
        batches.task_ended(&key, batch_end(ended));
        if let Some(work_id) = scored_alone {
            let state = handle.state::<AppState>();
            let gone = assistant::auto_score::forget_if_nothing_said(&state.conn(), &chat_id);
            match gone {
                Ok(true) => {
                    let _ = handle.emit(SCORED_ALONE_EVENT, &work_id);
                }
                Ok(false) => scored_alone_done(&handle, &work_id, &chat_id),
                Err(cause) => crate::log::warn(
                    "assistant",
                    &format!("a run that scored {work_id} could not be looked at: {cause}"),
                ),
            }
        }
        drain_queue(&handle);
    });

    Ok(StartedTask {
        chat_id: prepared.chat_id,
        run_id: run.id,
        task_key: prepared.key,
        title: prepared.title,
    })
}

/// How a run's ending counts in the batch its task belongs to: stopped by
/// hand is not a failure; why one failed is in its chat, where the batch's
/// line points.
fn batch_end(ended: assistant_run::RunState) -> crate::batch::End {
    use crate::batch::End;
    match ended {
        assistant_run::RunState::Done => End::Done(None),
        assistant_run::RunState::Cancelled => End::Stopped,
        assistant_run::RunState::Failed
        | assistant_run::RunState::Broken
        | assistant_run::RunState::Running => {
            End::Failed(crate::error::Reason::of("error.runFailed"))
        }
    }
}

/// Start one task and put a thread on it.
///
/// Shared by the single-task command and by whatever picks the queue up, so
/// that a task started third in line is started exactly the way a clicked one
/// is. The thread it spawns outlives the call: when the run ends, it looks for
/// the next waiting task itself.
fn spawn_task(
    app: &AppHandle,
    state: &AppState,
    work_id: &str,
    action: &str,
    about: assistant::task::About<'_>,
    background: bool,
) -> Result<StartedTask> {
    // Checked before the chat is opened: a refused duplicate must not leave an
    // empty chat behind for every impatient second click.
    let key = match about.scene_id {
        Some(scene_id) => assistant::task::scene_key(action, work_id, scene_id),
        None => assistant::task::key(action, work_id),
    };
    if state.runs().task_running(&key) {
        return Err(Error::AlreadyRunning);
    }

    let prepared = assistant::task::prepare(&state.conn(), work_id, action, about)?;
    launch(app, state, prepared, background.then(|| work_id.to_owned()))
}

/// Whether a task nobody asked for may start now: only while a slot would
/// still be free after it. With one slot in all there is nothing to leave
/// free, and it starts when nothing else is going.
fn room_for_background(state: &AppState) -> bool {
    let (active, limit) = (state.runs().active(), state.runs().limit());
    if limit <= 1 {
        active == 0
    } else {
        active + 1 < limit
    }
}

/// Start waiting tasks until the slots are full or nothing is left.
///
/// A task that cannot start is dropped rather than put back: the reasons it
/// fails here — the work is gone, the profile no longer has the action — do not
/// get better by waiting, and a queue that retries them forever would spawn a
/// process per attempt. What is lost is a task nobody could have run; the log
/// keeps the record.
fn drain_queue(app: &AppHandle) {
    loop {
        let state = app.state::<AppState>();
        let state = state.inner();

        if !state.runs().has_slot() {
            return;
        }

        let Some(next) = state.queue().pop_within(room_for_background(state)) else {
            return;
        };

        // A task that cannot start takes nothing with it; only a failure keeps
        // this loop going, and only to reach the next task that might work.
        let outcome = match &next.subject {
            assistant::queue::Subject::Work(work_id) => spawn_task(
                app,
                state,
                work_id,
                &next.action,
                assistant::task::About {
                    today: next.today.as_deref(),
                    ..assistant::task::About::default()
                },
                next.background,
            ),
            // A batch of phrases (v0.175): prepared, then launched, the
            // space let go between the two.
            assistant::queue::Subject::Phrases {
                composition,
                phrases,
            } => {
                let prepared = assistant::task::prepare_for_phrases(
                    &state.conn(),
                    composition,
                    phrases,
                    &next.action,
                );
                prepared.and_then(|prepared| launch(app, state, prepared, None))
            }
            // A picture of a screenshot batch (v0.178), read as one pasted
            // alone is.
            assistant::queue::Subject::Screenshot {
                path,
                channel,
                work_id,
            } => {
                let prepared = assistant::task::prepare_for_screenshot(
                    &state.conn(),
                    &next.action,
                    &assistant::task::Screenshot {
                        path,
                        channel,
                        work_id: work_id.as_deref(),
                        today: next.today.as_deref().unwrap_or_default(),
                    },
                );
                prepared.and_then(|prepared| launch(app, state, prepared, None))
            }
        };
        let _ = app.emit(TASK_QUEUE_EVENT, queue_state(state));

        match outcome {
            Ok(_) => return,
            Err(cause) => {
                crate::log::warn(
                    "assistant",
                    &format!("a queued task {} could not start: {cause}", next.key()),
                );
                state
                    .batches()
                    .task_ended(&next.key(), crate::batch::End::Failed(cause.reason()));
            }
        }
    }
}

/// When a change to a work asks for its text to be scored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    /// At once: a version made or chosen, a stage raised.
    Now,
    /// Once the text has been left alone: an edit.
    AfterSilence,
}

/// How often the works waiting for their silence are looked at.
const TICK: std::time::Duration = std::time::Duration::from_secs(20);

/// Something about a work changed that may be a reason to score its text
/// (FR-01). Does nothing unless the person turned scoring-by-itself on -
/// and never fails the edit it follows: what cannot be scored is said in
/// the log.
pub fn text_touched(app: &AppHandle, work_id: &str, asked: Asked) {
    let state = app.state::<AppState>();
    let state = state.inner();
    let chosen = match settings::read(&state.app()) {
        Ok(chosen) if chosen.auto_score => chosen,
        _ => return,
    };
    match asked {
        Asked::Now => {
            score_alone(app, state, &chosen, work_id);
        }
        Asked::AfterSilence => {
            state.auto_score().put_off(
                work_id,
                std::time::Duration::from_secs(u64::from(chosen.auto_score_debounce_min) * 60),
            );
            watch_silences(app);
        }
    }
}

/// The thread that looks at the waiting works: started with the first edit
/// that waits, and living as long as the window does. With the window, not
/// a screen: leaving a card cancels nothing.
fn watch_silences(app: &AppHandle) {
    static STARTED: std::sync::Once = std::sync::Once::new();
    let app = app.clone();
    STARTED.call_once(move || {
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(TICK);
                let state = app.state::<AppState>();
                let state = state.inner();
                let due = state.auto_score().take_due(std::time::Instant::now());
                if due.is_empty() {
                    continue;
                }
                // Read when they are due, not when they were put off: turned
                // off meanwhile, nothing is scored.
                let Ok(chosen) = settings::read(&state.app()) else {
                    continue;
                };
                if !chosen.auto_score {
                    continue;
                }
                for work_id in due {
                    score_alone(&app, state, &chosen, &work_id);
                }
            }
        });
    });
}

/// Ask for a work's text to be scored, if it is one to score now. Answers
/// whether it joined the line.
///
/// Quiet about everything that stops it: the work is not one to score, the
/// CLI is not there, the week's budget is spent. Nobody asked, so nobody is
/// told - the catalogue says a score is stale, and the button is there.
fn score_alone(
    app: &AppHandle,
    state: &AppState,
    chosen: &AssistantSettings,
    work_id: &str,
) -> bool {
    use assistant::auto_score::{self, ACTION};
    let key = assistant::task::key(ACTION, work_id);
    let ready = {
        let conn = state.conn();
        (|| -> Result<Option<String>> {
            let Some(work) = crate::work::get(&conn, work_id)? else {
                return Ok(None);
            };
            let config = profile::config_for(&conn, &work.profile_id)?;
            let seen = state.auto_score().seen(work_id);
            let Ok(version_id) =
                auto_score::standing(&conn, &config, chosen, &work, seen.as_deref())?
            else {
                return Ok(None);
            };
            let others =
                crate::space::others_to_count(&state.app(), state.app_dir(), &state.space_id());
            let spaces: Vec<&rusqlite::Connection> =
                std::iter::once(&*conn).chain(others.iter()).collect();
            let week = state.auto_score().week();
            if assistant::spend::over_lately(&spaces, &state.app(), week.as_deref())? {
                return Ok(None);
            }
            Ok(crate::work::version::get(&conn, &version_id)?.map(|version| version.body))
        })()
    };
    let body = match ready {
        Ok(Some(body)) => body,
        Ok(None) => return false,
        Err(cause) => {
            crate::log::warn(
                "assistant",
                &format!("could not look at {work_id} to score it: {cause}"),
            );
            return false;
        }
    };
    // Being scored this minute, and changed again: what the run judges is
    // no longer what stands, so it is scored once more when the run ends.
    if state.runs().task_running(&key) {
        state.auto_score().score_again(work_id);
        return false;
    }
    if state.queue().holds(&key) || !cli::probe_lately().available {
        return false;
    }
    state.auto_score().saw(work_id, &body);
    let joined = state.queue().push(assistant::queue::Pending {
        subject: assistant::queue::Subject::Work(work_id.to_owned()),
        action: ACTION.to_owned(),
        today: None,
        background: true,
    });
    if joined {
        drain_queue(app);
        let _ = app.emit(TASK_QUEUE_EVENT, queue_state(state));
    }
    joined
}

/// A text scored by itself has been scored: keep what was said, when the
/// person asked for that, and score it again if it changed meanwhile.
///
/// Kept as the assistant's opinion (`auto`), never as the author's: where
/// the author has scored this text themselves, theirs still stands. Left as
/// a proposal otherwise - what the assistant says waits for a person.
fn scored_alone_done(app: &AppHandle, work_id: &str, chat_id: &str) {
    let state = app.state::<AppState>();
    let state = state.inner();
    let Ok(chosen) = settings::read(&state.app()) else {
        return;
    };
    let again = state.auto_score().take_again(work_id);
    // What a run judged is kept only when it is still what stands.
    if chosen.auto_score_apply && !again {
        let kept = actions::proposal::apply_pending_as(
            &state.conn(),
            chat_id,
            Some(assistant::auto_score::RATER),
        );
        match kept {
            Ok(_) => {
                let _ = app.emit(SCORED_ALONE_EVENT, work_id);
            }
            Err(cause) => crate::log::warn(
                "assistant",
                &format!("a score of {work_id} could not be kept by itself: {cause}"),
            ),
        }
    }
    if again && chosen.auto_score {
        score_alone(app, state, &chosen, work_id);
    }
}

/// Told when a text scored by itself has had its score kept, with the work:
/// the window reads the work's scores again.
pub const SCORED_ALONE_EVENT: &str = "assistant:scored-alone";

/// How a text is scored by itself: whether, after how long a silence, from
/// which stage, and whether what is said is kept at once. Turning it off
/// forgets every text that was waiting for its silence.
#[tauri::command]
pub fn set_auto_score(
    state: State<'_, AppState>,
    wanted: settings::AutoScore,
) -> Result<AssistantSettings> {
    let chosen = settings::set_auto_score(&state.app(), wanted)?;
    if !chosen.auto_score {
        state.auto_score().clear();
    }
    Ok(chosen)
}

/// What a catch-up asked for: how many texts joined the line, and how many
/// were not ones to score.
#[derive(serde::Serialize, Clone, Copy, ts_rs::TS)]
pub struct CaughtUp {
    #[ts(type = "number")]
    pub queued: usize,
    #[ts(type = "number")]
    pub skipped: usize,
}

/// Score every text of the open profile that has no score describing it,
/// now (FR-01): turning scoring-by-itself on scores nothing that was there
/// before, and this is the button for what was. Asked for by a person, so
/// the texts wait in line as a batch does, ahead of anything nobody asked
/// for - and the stage and the other conditions hold as they do for any.
#[tauri::command]
pub fn score_unscored(app: AppHandle, state: State<'_, AppState>) -> Result<CaughtUp> {
    use assistant::auto_score::{self, ACTION};
    let inner = state.inner();
    let chosen = settings::read(&inner.app())?;
    let ready: Vec<(String, String)> = {
        let conn = inner.conn();
        let profile_id = active(&conn)?;
        let config = profile::config_for(&conn, &profile_id)?;
        let mut ready = Vec::new();
        for work in crate::work::list(&conn, &profile_id, &crate::work::WorkFilter::default())? {
            if let Ok(version_id) = auto_score::standing(&conn, &config, &chosen, &work, None)?
                && let Some(version) = crate::work::version::get(&conn, &version_id)?
            {
                ready.push((work.id, version.body));
            }
        }
        ready
    };
    let total = {
        let conn = inner.conn();
        let profile_id = active(&conn)?;
        crate::work::list(&conn, &profile_id, &crate::work::WorkFilter::default())?.len()
    };

    // The texts it asks for, followed as one batch before the first starts
    // (v0.178): a catch-up of forty is what "Running now" counts down.
    let asked: Vec<&(String, String)> = ready
        .iter()
        .filter(|(work_id, _)| {
            let key = assistant::task::key(ACTION, work_id);
            !inner.runs().task_running(&key) && !inner.queue().holds(&key)
        })
        .collect();
    if asked.len() > 1 {
        let titles = {
            let conn = inner.conn();
            asked
                .iter()
                .map(|(work_id, _)| crate::journal::work_title(&conn, work_id).unwrap_or_default())
                .collect::<Vec<_>>()
        };
        inner.batches().open(
            &uuid::Uuid::new_v4().to_string(),
            crate::batch::BatchOf::Action {
                action: ACTION.to_owned(),
            },
            asked
                .iter()
                .zip(titles)
                .map(|((work_id, _), title)| crate::batch::Asked {
                    key: assistant::task::key(ACTION, work_id),
                    work_id: Some(work_id.clone()),
                    title,
                })
                .collect(),
        );
    }

    let mut queued = 0usize;
    for (work_id, body) in asked {
        inner.auto_score().saw(work_id, body);
        if inner.queue().push(assistant::queue::Pending {
            subject: assistant::queue::Subject::Work(work_id.clone()),
            action: ACTION.to_owned(),
            today: None,
            background: false,
        }) {
            queued += 1;
        }
    }
    while inner.runs().has_slot() && !inner.queue().is_empty() {
        let before = inner.queue().len();
        drain_queue(&app);
        if inner.queue().len() == before {
            break;
        }
    }
    let _ = app.emit(TASK_QUEUE_EVENT, queue_state(inner));
    Ok(CaughtUp {
        queued,
        skipped: total - queued,
    })
}

/// The event carrying how much of a batch is left.
pub const TASK_QUEUE_EVENT: &str = "assistant:queue";

/// What is waiting and what is going, as one answer.
///
/// Both halves travel together because a button asks one question — "is this
/// action busy?" — and a running task and a queued one are both a yes.
#[derive(serde::Serialize, Clone, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct TaskQueue {
    /// Keys of tasks with a process alive.
    pub running: Vec<String>,
    /// Keys of tasks waiting for a slot.
    pub waiting: Vec<String>,
}

fn queue_state(state: &AppState) -> TaskQueue {
    TaskQueue {
        running: state.runs().active_tasks(),
        waiting: state.queue().keys(),
    }
}

/// Chats holding a question a background task asked, oldest first - findable
/// from every screen, because a task was left alone and came back with a
/// question.
#[tauri::command]
pub fn waiting_chats(state: State<'_, AppState>) -> Result<Vec<assistant::ChatSummary>> {
    let conn = state.conn();
    assistant::waiting(&conn, &active(&conn)?)
}

/// Clear a chat's question — answered, or dismissed by hand.
#[tauri::command]
pub fn clear_waiting(state: State<'_, AppState>, chat_id: String) -> Result<()> {
    assistant::clear_waiting(&state.conn(), &chat_id)
}

/// Take back clearing a chat's question by hand (v1.9.2).
#[tauri::command]
pub fn restore_waiting(state: State<'_, AppState>, chat_id: String, since: String) -> Result<()> {
    assistant::wait_again(&state.conn(), &chat_id, &since)
}

/// Which profile actions are running or waiting right now, as task keys: a
/// card asks on mount, because a run started before this screen existed still
/// owns its button.
#[tauri::command]
pub fn active_tasks(state: State<'_, AppState>) -> Vec<String> {
    let mut keys = state.runs().active_tasks();
    keys.extend(state.queue().keys());
    keys.sort();
    keys.dedup();
    keys
}

/// When each task going right now began, by its key (v0.163): a queued one
/// has not begun and is not named.
#[tauri::command]
pub fn active_task_times(state: State<'_, AppState>) -> std::collections::BTreeMap<String, String> {
    state.runs().task_times()
}

/// What a batch became: started, queued, and each work passed over with why.
#[derive(serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct StartedBatch {
    /// Works whose run is already going.
    pub started: usize,
    /// Works waiting for a slot.
    pub queued: usize,
    /// Works passed over — already asked for, or unable to start.
    pub skipped: Vec<actions::Skipped>,
}

/// Run one profile action against many works.
///
/// The slots are filled and the rest queued, because the alternative — three
/// runs and a row of "the machine is busy" errors — is the feature not
/// working. Returns what the batch became so the catalogue can say it in one
/// sentence rather than one toast per work.
#[tauri::command]
pub fn start_tasks(
    app: AppHandle,
    state: State<'_, AppState>,
    work_ids: Vec<String>,
    action: String,
    today: Option<String>,
) -> Result<StartedBatch> {
    let inner = state.inner();

    // Refused before anything is started rather than once per work: an action
    // the profile does not have is a mistake about the whole batch. The label
    // comes from the same read — the feed is written for a person, and
    // `critique` is not what the button said.
    let label = {
        let conn = inner.conn();
        let profile =
            profile::active(&conn)?.ok_or_else(|| Error::refused("profile.noneActive"))?;
        profile
            .config
            .prompts
            .iter()
            .find(|prompt| prompt.key == action)
            .ok_or_else(|| {
                Error::refused("assistant.unknownAction").param("action", action.as_str())
            })?
            .label
            .clone()
    };

    let mut started = 0usize;
    let mut queued = 0usize;
    let mut skipped: Vec<actions::Skipped> = Vec::new();
    let title_of = |work_id: &str| crate::journal::work_title(&inner.conn(), work_id);

    // What this batch asks for: every work not already asked for, whether it
    // is running or waiting, once. In a batch, "that one was already going"
    // is not an error, it is the reason the number is smaller.
    let mut asked: Vec<&String> = Vec::new();
    for work_id in &work_ids {
        let key = assistant::task::key(&action, work_id);
        if inner.runs().task_running(&key) || inner.queue().holds(&key) || asked.contains(&work_id)
        {
            skipped.push(actions::Skipped {
                id: work_id.clone(),
                title: title_of(work_id),
                reason: crate::error::Reason::of("skip.alreadyAsked"),
            });
            continue;
        }
        asked.push(work_id);
    }

    // Followed as one before its first run starts (v0.178): a batch of one
    // is a task, and "Running now" says it as one.
    let batch = uuid::Uuid::new_v4().to_string();
    if asked.len() > 1 {
        inner.batches().open(
            &batch,
            crate::batch::BatchOf::Action {
                action: action.clone(),
            },
            asked
                .iter()
                .map(|work_id| crate::batch::Asked {
                    key: assistant::task::key(&action, work_id),
                    work_id: Some((*work_id).clone()),
                    title: title_of(work_id).unwrap_or_default(),
                })
                .collect(),
        );
    }

    for work_id in asked {
        let key = assistant::task::key(&action, work_id);
        if inner.runs().has_slot() {
            match spawn_task(
                &app,
                inner,
                work_id,
                &action,
                assistant::task::About {
                    today: today.as_deref(),
                    ..assistant::task::About::default()
                },
                false,
            ) {
                Ok(_) => started += 1,
                // One work failing must not take the batch with it: the others
                // are unrelated, and a half-run batch is more useful than none.
                Err(cause) => {
                    inner.batches().forget(&batch, &key);
                    skipped.push(actions::Skipped {
                        id: work_id.clone(),
                        title: title_of(work_id),
                        reason: cause.reason(),
                    });
                }
            }
        } else if inner.queue().push(assistant::queue::Pending {
            subject: assistant::queue::Subject::Work(work_id.clone()),
            action: action.clone(),
            today: today.clone(),
            background: false,
        }) {
            queued += 1;
        } else {
            inner.batches().forget(&batch, &key);
            skipped.push(actions::Skipped {
                id: work_id.clone(),
                title: title_of(work_id),
                reason: crate::error::Reason::of("skip.queueFull"),
            });
        }
    }

    if started + queued > 0 {
        let conn = inner.conn();
        let profile_id = active(&conn)?;
        crate::journal::record(
            &conn,
            &profile_id,
            crate::journal::Record::new("assistant.batchStarted")
                // The word as it was, not the label: a journal line is a record
                // of a past event, and it reads the same tomorrow whichever
                // language the window is in then.
                .param("action", label.as_str())
                .param("count", actions::count(started + queued)),
        );
    }

    let _ = app.emit(TASK_QUEUE_EVENT, queue_state(inner));

    Ok(StartedBatch {
        started,
        queued,
        skipped,
    })
}

/// What is running and what is waiting.
#[tauri::command]
pub fn task_queue(state: State<'_, AppState>) -> TaskQueue {
    queue_state(state.inner())
}

/// Drop everything still waiting, leaving the runs already going alone.
///
/// A person who queued forty works and changed their mind wants the forty
/// stopped, not the three already talking to the CLI killed mid-answer.
#[tauri::command]
pub fn clear_task_queue(app: AppHandle, state: State<'_, AppState>) -> usize {
    let dropped = state.queue().clear();
    // Dropped from the line is stopped in the batch it belonged to (v0.178).
    for key in &dropped {
        state.batches().task_ended(key, crate::batch::End::Stopped);
    }
    let _ = app.emit(TASK_QUEUE_EVENT, queue_state(state.inner()));
    dropped.len()
}

/// Fill a profile prompt template with a work's details. `today` is the
/// person's day, for a template that reads the week.
#[tauri::command]
pub fn render_prompt(
    state: State<'_, AppState>,
    work_id: String,
    template: String,
    today: Option<String>,
) -> Result<String> {
    prompt::for_work(
        &state.conn(),
        &work_id,
        &template,
        prompt::Context {
            today: today.as_deref(),
            ..prompt::Context::default()
        },
    )
}
