//! Runs that outlive the request that started them.
//!
//! A run belongs to its chat, not to the call that asked for it: starting one
//! returns as soon as the CLI is spawned, and everything it says afterwards
//! reaches the panel as events. Leaving the work, closing the panel, opening
//! another chat — none of it touches a run in flight.
//!
//! What is stored and what is held in memory are deliberately different. The
//! `chat_run` row is the durable record: the prompt, how it ended, and every
//! event it produced, so a panel returning to a chat can replay the run
//! instead of finding a gap. The registry in [`Runs`] is only what is needed to
//! talk to a live process — a handle to kill it, and the events so far.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::error::{Error, Result};
use crate::time::now;

use super::settings::{self, DEFAULT_PARALLEL_RUNS};
use super::stream::{self, Event, Launch, Stream};

/// Where a run got to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum RunState {
    Running,
    Done,
    Failed,
    Cancelled,
    /// The application stopped while this run was going. Nothing is left to
    /// wait for: the process died with the parent.
    Broken,
}

impl RunState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Done => "done",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
            Self::Broken => "broken",
        }
    }

    fn from_str(raw: &str) -> Self {
        match raw {
            "running" => Self::Running,
            "done" => Self::Done,
            "failed" => Self::Failed,
            "cancelled" => Self::Cancelled,
            _ => Self::Broken,
        }
    }

    pub fn is_over(self) -> bool {
        self != Self::Running
    }
}

/// One run, as the panel sees it.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct Run {
    pub id: String,
    pub chat_id: String,
    pub prompt: String,
    pub state: RunState,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// Everything the run has said so far, oldest first.
    pub events: Vec<Event>,
    /// What this run is, when it was started as a named task. Held in memory
    /// only: a restart breaks every run in flight, so a stored key would name
    /// a button nothing can still be waiting on.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
    pub started_at: String,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<String>,
}

/// What the frontend is handed for each event as it happens.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct Emission {
    pub run_id: String,
    pub chat_id: String,
    /// The task key, when this run was started as one. What lets a listener
    /// that is nowhere near the chat — the launcher, a card's action bar —
    /// recognise the run as the button it disabled, and say so when it ends.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
    pub event: Event,
}

/// The channel events go out on. One name for every run: the panel filters by
/// `chat_id`, and a per-run event name would leave listeners to clean up.
pub const EVENT: &str = "assistant:run";

/// Somewhere to send events. Tauri's app handle in the application, a collector
/// in tests — the run loop itself does not care.
pub trait Sink: Send + Sync + 'static {
    fn emit(&self, emission: &Emission);
}

/// A live run, kept only so it can be stopped.
///
/// What is held is a way to stop it rather than the process itself: the loop
/// reading the output owns that, and the registry has no other use for it.
struct Live {
    chat_id: String,
    stop: Arc<dyn Fn() + Send + Sync>,
    /// Set when someone asked for it to stop, so the loop can tell a kill from
    /// a crash when the output ends.
    cancelled: bool,
    /// What this run is, for a run started as a named task — "this action on
    /// this work". Set only for tasks; a typed prompt is never a duplicate of
    /// anything.
    task: Option<String>,
    /// When it began (v0.163): what a timer beside the task counts from.
    started_at: String,
}

/// The runs this process is carrying.
pub struct Runs {
    live: Mutex<HashMap<String, Live>>,
    /// How many may be alive at once: the person's setting
    /// ([`super::settings`]), read when the workspace opens and told again
    /// when it changes. Held here because every start asks, and the queue asks
    /// from threads with no connection in hand.
    limit: AtomicUsize,
    /// Told whenever a run comes or goes, so the window's count follows
    /// (v0.107, [`crate::activity`]).
    watcher: crate::activity::Watcher,
}

impl Default for Runs {
    fn default() -> Self {
        Self {
            live: Mutex::default(),
            limit: AtomicUsize::new(DEFAULT_PARALLEL_RUNS),
            watcher: crate::activity::Watcher::default(),
        }
    }
}

impl Runs {
    pub fn new() -> Self {
        Self::default()
    }

    /// How many runs may be alive at once.
    pub fn limit(&self) -> usize {
        self.limit.load(Ordering::SeqCst)
    }

    /// Change how many may be alive at once. What is running is left to finish:
    /// a lower limit starts nothing more until there is room under it.
    pub fn set_limit(&self, limit: usize) {
        self.limit.store(limit, Ordering::SeqCst);
    }

    /// Who to tell when a run comes or goes.
    pub fn watch(&self, hook: crate::activity::Hook) {
        self.watcher.set(hook);
    }

    fn live(&self) -> MutexGuard<'_, HashMap<String, Live>> {
        self.live
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// How many processes are alive.
    pub fn active(&self) -> usize {
        self.live().len()
    }

    /// Whether another run may start right now.
    ///
    /// Asked rather than derived from [`Self::active`] by everyone who needs
    /// it: the queue and the start path have to agree on what "full" means,
    /// and two comparisons against the same constant is how they drift apart.
    pub fn has_slot(&self) -> bool {
        self.free_slots() > 0
    }

    /// How many more runs may start right now.
    pub fn free_slots(&self) -> usize {
        self.limit().saturating_sub(self.active())
    }

    /// Ids of the chats currently running something, for the panel's badge.
    pub fn active_chats(&self) -> Vec<String> {
        let mut chats: Vec<String> = self
            .live()
            .values()
            .map(|live| live.chat_id.clone())
            .collect();
        chats.sort();
        chats.dedup();
        chats
    }

    fn insert(
        &self,
        run_id: String,
        chat_id: String,
        stop: Arc<dyn Fn() + Send + Sync>,
        task: Option<String>,
    ) {
        self.live().insert(
            run_id,
            Live {
                chat_id,
                stop,
                cancelled: false,
                task,
                started_at: crate::time::now(),
            },
        );
        self.watcher.changed();
    }

    /// Whether a task by this key is already going.
    ///
    /// The check lives here rather than in the frontend because a disabled
    /// button is only as durable as the screen holding it: closing the card
    /// and opening it again brings the button back enabled while the run is
    /// still going. The registry outlives the screen.
    pub fn task_running(&self, key: &str) -> bool {
        self.live()
            .values()
            .any(|live| live.task.as_deref() == Some(key))
    }

    /// Keys of the tasks going right now, so a reopened card can show which of
    /// its actions are already working.
    pub fn active_tasks(&self) -> Vec<String> {
        let mut keys: Vec<String> = self
            .live()
            .values()
            .filter_map(|live| live.task.clone())
            .collect();
        keys.sort();
        keys.dedup();
        keys
    }

    /// When each task going right now began, by its key (v0.163).
    pub fn task_times(&self) -> std::collections::BTreeMap<String, String> {
        self.live()
            .values()
            .filter_map(|live| {
                live.task
                    .clone()
                    .map(|task| (task, live.started_at.clone()))
            })
            .collect()
    }

    fn remove(&self, run_id: &str) -> bool {
        let removed = self.live().remove(run_id);
        if removed.is_some() {
            self.watcher.changed();
        }
        removed.map(|live| live.cancelled) == Some(true)
    }

    /// Stop every run this process is carrying, and say how many there were.
    ///
    /// Called when the application is closing. Without it the spawned CLIs
    /// outlive kilna and keep working — measured: three runs killed with the
    /// window were still going afterwards, spending the user's tokens on
    /// answers nothing would ever read.
    pub fn stop_all(&self) -> usize {
        let stops: Vec<_> = {
            let mut live = self.live();
            live.values_mut()
                .map(|entry| {
                    entry.cancelled = true;
                    Arc::clone(&entry.stop)
                })
                .collect()
        };

        for stop in &stops {
            stop();
        }
        stops.len()
    }

    /// Stop the run carrying a task, by the task's key. Returns whether
    /// there was one to stop.
    pub fn cancel_task(&self, key: &str) -> bool {
        let run_id = self
            .live()
            .iter()
            .find(|(_, live)| live.task.as_deref() == Some(key))
            .map(|(id, _)| id.clone());
        run_id.is_some_and(|id| self.cancel(&id))
    }

    /// Stop a run. Returns whether there was one to stop.
    ///
    /// The registry lock is given back before the process is touched: killing a
    /// process tree takes about half a second on Windows, and everything else
    /// that asks what is running would queue behind it.
    pub fn cancel(&self, run_id: &str) -> bool {
        let stop = {
            let mut live = self.live();
            let Some(entry) = live.get_mut(run_id) else {
                return false;
            };
            entry.cancelled = true;
            Arc::clone(&entry.stop)
        };

        stop();
        true
    }
}

/// Whose words a run's prompt is: what a conversation draws in full, and what
/// it folds away under a name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
    /// The person's own.
    Typed,
    /// Written by kilna for the person to send - an action's template filled
    /// in, an order a button of the window composes - by what wrote it.
    Prepared(String),
    /// A named task, by its key: "this action on this work". The same task is
    /// never started twice at once.
    Task(String),
}

impl Asked {
    /// What wrote the prompt, when it was not the person.
    fn action(&self) -> Option<&str> {
        match self {
            Self::Typed => None,
            Self::Prepared(action) => Some(action),
            // A task's key opens with its action.
            Self::Task(key) => key.split(':').next(),
        }
    }

    fn task(self) -> Option<String> {
        match self {
            Self::Task(key) => Some(key),
            Self::Typed | Self::Prepared(_) => None,
        }
    }
}

/// Start a run in `chat_id` and return before the CLI answers, refusing if it
/// is a named task that is already going.
///
/// The prompt is recorded as a user message first, so a run that fails — or a
/// crash mid-answer — still leaves what was asked. The stream comes back with
/// the run so the caller can pump it on a thread of its own.
///
/// A task's key is what the run *is* rather than which run it is: the same action on
/// the same work produces the same key every time, which is what makes a
/// second click a duplicate instead of a second opinion.
#[allow(clippy::too_many_arguments)]
pub fn start(
    conn: &Connection,
    chosen: &settings::AssistantSettings,
    runs: &Arc<Runs>,
    chat_id: &str,
    prompt: &str,
    workdir: Option<&std::path::Path>,
    asked: Asked,
    attachments: &[std::path::PathBuf],
) -> Result<(Run, Arc<Mutex<Stream>>)> {
    let chat = super::get(conn, chat_id)?.ok_or_else(|| Error::not_found("chat", chat_id))?;

    // Checked before the parallel limit: telling someone their own click is
    // already running is more useful than telling them the machine is busy.
    if let Asked::Task(key) = &asked
        && runs.task_running(key)
    {
        return Err(Error::AlreadyRunning);
    }

    if !runs.has_slot() {
        return Err(Error::Busy(runs.limit()));
    }

    let id = uuid::Uuid::new_v4().to_string();
    record_asked(conn, chat_id, prompt, &id, asked.action())?;
    let task = asked.task();

    // Saying something in a chat that was waiting is the answer to whatever it
    // asked. Done here rather than in the command so it holds however a run is
    // started, and before the CLI is spawned so the banner clears at once
    // rather than minutes later when the reply lands.
    let _ = super::clear_waiting(conn, chat_id);

    let mut cast = cast_for(conn, chat.action.as_deref());
    cast.brief = [cast.brief, told_of(conn, &chat)]
        .into_iter()
        .flatten()
        .reduce(|who, what| format!("{who}\n\n{what}"));
    let web = cast.web;
    let decided = decided_for(conn, chosen, &chat, cast);
    let skills = skills_for(conn, &chat);
    let stream = Stream::start(
        prompt,
        &Launch {
            session_id: chat.session_id.as_deref(),
            workdir,
            method: decided.brief.as_deref(),
            attachments,
            folders: &decided.folders,
            web,
            model: decided.model.as_deref(),
            skills: skills.as_ref().map(tempfile::TempDir::path),
        },
    )?
    .keeping(skills);

    let started_at = now();
    conn.execute(
        "INSERT INTO chat_run (id, chat_id, prompt, state, events, started_at)
         VALUES (?1, ?2, ?3, 'running', '[]', ?4)",
        params![id, chat_id, prompt, started_at],
    )?;

    // The stopper is taken before the stream is locked away, so cancelling
    // never has to wait for the loop that is reading it.
    let stopper = stream.stopper();
    let stream = Arc::new(Mutex::new(stream));
    runs.insert(
        id.clone(),
        chat_id.to_owned(),
        Arc::new(move || {
            stopper.stop();
        }),
        task.clone(),
    );

    let run = Run {
        id,
        chat_id: chat_id.to_owned(),
        prompt: prompt.to_owned(),
        state: RunState::Running,
        detail: None,
        events: Vec::new(),
        task,
        started_at,
        ended_at: None,
    };

    Ok((run, stream))
}

/// What the profile says of a turn.
#[derive(Debug, Default)]
struct Cast {
    /// Who answers, and the action's method.
    brief: Option<String>,
    /// The model the action asks for.
    model: Option<String>,
    /// Whether the action reads the web, and with it nothing else (ADR 0066).
    web: bool,
}

/// Read what the active profile says of a turn in a chat `action` opened, or
/// that a person did. Read at every turn rather than sent once: a follow-up in
/// a critique chat is still a critique, a follow-up in one of research still
/// reads the web, and the CLI keeps no system prompt across resumes.
fn cast_for(conn: &Connection, action: Option<&str>) -> Cast {
    let Some(profile) = crate::profile::active(conn).ok().flatten() else {
        return Cast::default();
    };
    let action = action.and_then(|key| {
        profile
            .config
            .prompts
            .iter()
            .find(|prompt| prompt.key == key)
    });
    Cast {
        brief: profile.config.brief(action),
        model: action.and_then(|action| action.model()).map(str::to_owned),
        web: action.is_some_and(|action| action.web),
    }
}

/// What a chat no action opened is told of the work it is about (ADR 0203): an
/// action's message carries what the action needs. Read at every turn, so a
/// text rewritten between two questions is the one the second is answered by.
fn told_of(conn: &Connection, chat: &super::Chat) -> Option<String> {
    if chat.action.is_some() {
        return None;
    }
    let work_id = chat.work_id.as_deref()?;
    super::told::sheet(
        conn,
        work_id,
        chat.version_id.as_deref(),
        chat.told.as_deref(),
    )
    .inspect_err(|cause| {
        crate::log::warn(
            "assistant",
            &format!("a run goes without its work being told: {cause}"),
        );
    })
    .ok()
}

/// The methods of the space, for a chat no action opened: an action's run has
/// the one it needs, and a person may have taken them away. A run goes without
/// them rather than not at all.
fn skills_for(conn: &Connection, chat: &super::Chat) -> Option<tempfile::TempDir> {
    if chat.action.is_some() || !super::told::has_methods(chat.told.as_deref()) {
        return None;
    }
    let profile = crate::profile::active(conn).ok().flatten()?;
    let kind = chat
        .work_id
        .as_deref()
        .and_then(|id| crate::work::get(conn, id).ok().flatten())
        .map(|work| work.kind);
    super::skills::write(&profile.config, kind.as_deref()).unwrap_or_else(|cause| {
        crate::log::warn(
            "assistant",
            &format!("a run goes without the space's methods: {cause}"),
        );
        None
    })
}

/// What the person decided about a turn in one chat.
#[derive(Debug, Default, PartialEq, Eq)]
struct Decided {
    /// Who answers, the action's method and what the run may read, as one
    /// brief.
    brief: Option<String>,
    folders: Vec<std::path::PathBuf>,
    model: Option<String>,
}

/// Read what the person decided for a turn: the model, and what the run may read
/// besides its prompt. Read at every turn for the reason [`cast_for`] is: a
/// follow-up sees what the first saw. The model an action asks for stands over
/// the one set for every run.
fn decided_for(
    conn: &Connection,
    chosen: &settings::AssistantSettings,
    chat: &super::Chat,
    cast: Cast,
) -> Decided {
    let sight = settings::sight(conn, chat, chosen.run_sees, cast.web);
    let brief = match (cast.brief, sight.brief) {
        (Some(brief), Some(sight)) => Some(format!("{brief}\n\n{sight}")),
        (brief, sight) => brief.or(sight),
    };
    Decided {
        brief,
        folders: sight.folders,
        model: cast.model.or_else(|| chosen.model.clone()),
    }
}

/// Where a run's events come from.
///
/// The application reads a CLI process; a test reads a script of events. The
/// loop below is the part worth testing, and it has no business knowing which
/// it is talking to.
pub trait Source {
    /// The next event, or `None` when there is nothing more coming.
    fn next_event(&mut self) -> Option<Event>;
    /// Called once the source has run dry, to release whatever it held.
    fn finish(&mut self) {}
}

impl Source for Stream {
    fn next_event(&mut self) -> Option<Event> {
        Stream::next_event(self)
    }

    fn finish(&mut self) {
        self.wait();
    }
}

/// Read a started run to its end, emitting as it goes, and answer how it
/// ended - what a batch it belongs to counts (v0.178).
///
/// Meant to be called on a thread of its own. `open` hands back a connection
/// per write rather than holding one for the length of the run: a run can take
/// minutes, and the rest of the application must keep writing meanwhile.
pub fn pump<S, F>(
    runs: &Arc<Runs>,
    sink: &Arc<dyn Sink>,
    run: &Run,
    source: &Arc<Mutex<S>>,
    open: F,
) -> RunState
where
    S: Source,
    F: Fn() -> Option<Connection>,
{
    let mut events: Vec<Event> = Vec::new();
    let mut outcome: Option<(RunState, Option<String>)> = None;
    let mut cost: Option<f64> = None;
    // Whether the run was already taken off the registry, and whether it had
    // been cancelled when it was.
    let mut released: Option<bool> = None;

    loop {
        let next = source
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .next_event();

        let Some(event) = next else { break };

        // Persist before emitting: a panel told about an event must be able to
        // find it in the replay, and the reverse order can lose one to a crash
        // in between.
        events.push(event.clone());
        if let Some(conn) = open() {
            let _ = store_events(&conn, &run.id, &events);
            if let Event::Started { session_id, model } = &event {
                let _ = remember_session(&conn, &run.chat_id, session_id);
                if let Some(model) = model {
                    let _ = remember_model(&conn, &run.id, model);
                }
            }
            if let Event::Finished {
                body, duration_ms, ..
            } = &event
            {
                let mut meta = stream::finished_meta(*duration_ms);
                meta.insert("run_id".into(), json!(run.id));

                // A structured result travels with the message it came in, so
                // a panel replaying the chat offers the same thing it offered
                // live. Parsed here rather than in the frontend because the
                // profile it is checked against lives on this side.
                match proposed(&conn, run, body) {
                    Read::Proposal(proposal) => {
                        meta.insert("proposal".into(), proposal);
                    }
                    Read::Refused(why) => {
                        meta.insert("proposal_refused".into(), json!(why));
                    }
                    Read::Nothing => {}
                }

                let kind = meta
                    .get("proposal")
                    .and_then(|proposal| proposal.get("kind"))
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                let fills = kind.as_deref() == Some("release");
                let lands = matches!(kind.as_deref(), Some("coverIdeas" | "trials" | "cards"));
                let appended = super::append(&conn, &run.chat_id, super::ASSISTANT, body, meta);

                // What a release goes out under, asked for by the person from
                // the release itself: the fields nobody has written yet are
                // filled at once, and only the ones already started wait as a
                // proposal (v0.86). An agent outside the window never gets
                // here - it has no task - and so only ever proposes.
                if fills
                    && let Ok(message) = &appended
                    && let Err(cause) =
                        crate::actions::release::fill_from_proposal(&conn, &message.id)
                {
                    crate::log::error(
                        "assistant",
                        &format!("could not fill the release from its answer: {cause}"),
                    );
                }

                // Ideas for a cover, asked for from the board (or by making
                // the publication): they land on the board at once - the
                // board is where a person judges them, and nothing about the
                // work changes until one is taken into the constructor
                // (ADR 0050). An agent's ideas never get here; they wait.
                if lands
                    && let Ok(message) = &appended
                    && let Err(cause) = crate::actions::proposal::apply(
                        &conn,
                        &message.id,
                        crate::actions::proposal::Overrides::default(),
                    )
                {
                    crate::log::error(
                        "assistant",
                        &format!("could not put the ideas on the board: {cause}"),
                    );
                }

                // Only a task is read for a question. A prompt typed in the
                // panel was asked by someone looking at the reply, and telling
                // them about a question on their own screen is noise; a task
                // was left alone on purpose, and its question would otherwise
                // sit unread.
                if run.task.is_some()
                    && super::waiting::read(body) == super::waiting::Ending::Waiting
                {
                    let _ = super::mark_waiting(&conn, &run.chat_id);
                }
            }
        }

        match &event {
            Event::Finished { .. } => outcome = Some((RunState::Done, None)),
            Event::Failed { message, .. } => {
                outcome = Some((RunState::Failed, Some(message.clone())));
            }
            _ => {}
        }
        // The price comes with the event that ends the turn, finished or
        // failed alike, and the row keeps it beside the state (v0.107).
        if let Some(price) = stream::cost_of(&event) {
            cost = Some(price);
        }

        // Off the registry before the end is announced: a window that hears
        // "finished" asks which tasks are still going, and a task still listed
        // then kept its button spinning after its answer had landed — seen on
        // the comments screen, and true of every task button.
        if matches!(event, Event::Finished { .. } | Event::Failed { .. }) && released.is_none() {
            released = Some(runs.remove(&run.id));
        }

        sink.emit(&Emission {
            run_id: run.id.clone(),
            chat_id: run.chat_id.clone(),
            task: run.task.clone(),
            event,
        });
    }

    source
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .finish();

    let cancelled = match released {
        Some(cancelled) => cancelled,
        None => runs.remove(&run.id),
    };

    // A run whose output stopped ended one of three ways: it reported a result,
    // someone cancelled it, or the CLI died without saying anything. A result
    // that arrived before the kill landed counts as an answer — the reply is in
    // the chat either way, and calling that "cancelled" would contradict it.
    let (state, detail) = match (outcome, cancelled) {
        (Some(outcome), _) => outcome,
        (None, true) => (RunState::Cancelled, None),
        (None, false) => (
            RunState::Failed,
            Some("Claude Code stopped without answering".into()),
        ),
    };

    // A cancelled run gets its own event rather than a failure carrying the
    // word "cancelled": the panel has to be told the run is over, and a
    // sentence written here would put English into a Russian interface — which
    // is exactly what it did the first time.
    let closing = match state {
        RunState::Cancelled => Some(Event::Stopped),
        RunState::Failed
            if detail.is_some() && !matches!(events.last(), Some(Event::Failed { .. })) =>
        {
            detail.clone().map(|message| Event::Failed {
                message,
                cost_usd: None,
            })
        }
        _ => None,
    };

    if let Some(conn) = open() {
        if let Some(event) = &closing {
            events.push(event.clone());
            let _ = store_events(&conn, &run.id, &events);
        }
        let _ = finish(&conn, &run.id, state, detail.as_deref(), cost);
    }

    if let Some(event) = closing {
        sink.emit(&Emission {
            run_id: run.id.clone(),
            chat_id: run.chat_id.clone(),
            task: run.task.clone(),
            event,
        });
    }
    state
}

/// The pages the runs of a chat opened, each once and in the order they were:
/// a second turn may stand on what the first one read. None when a page was
/// opened and its address is not known, so nothing can be held to the list.
fn pages_opened(conn: &Connection, chat_id: &str) -> Option<Vec<String>> {
    let runs = {
        let mut statement = conn
            .prepare("SELECT id FROM chat_run WHERE chat_id = ?1 ORDER BY started_at, rowid")
            .ok()?;
        statement
            .query_map([chat_id], |row| row.get::<_, String>(0))
            .ok()?
            .collect::<rusqlite::Result<Vec<_>>>()
            .ok()?
    };
    let mut pages: Vec<String> = Vec::new();
    for id in runs {
        for event in get(conn, &id).ok()??.events {
            if let Event::Tool { name, detail } = event
                && name == "WebFetch"
            {
                if detail.is_empty() {
                    return None;
                }
                if !pages.contains(&detail) {
                    pages.push(detail);
                }
            }
        }
    }
    Some(pages)
}

/// What reading an answer for a proposal came to.
enum Read {
    /// Nothing to act on: prose, or a typed prompt.
    Nothing,
    /// A proposal, as `meta.proposal`.
    Proposal(Value),
    /// The action asked for something and the answer's block could not be
    /// read as it: said on the message rather than dropped, because a
    /// button that never appears is a silent nothing.
    Refused(String),
}

/// What this run's answer proposed, when its action asked for something the
/// application can act on.
///
/// Nothing is proposed for a typed prompt: only a profile action declares what
/// it produces, and only a task carries the key that names the action.
fn proposed(conn: &Connection, run: &Run, body: &str) -> Read {
    let Some(task_key) = run.task.as_deref() else {
        return Read::Nothing;
    };
    let Some(template) = super::task::action_of_key(conn, task_key) else {
        return Read::Nothing;
    };
    let Some(profile) = crate::profile::active(conn).ok().flatten() else {
        return Read::Nothing;
    };
    let value = |proposal: super::proposal::Proposal| match serde_json::to_value(proposal) {
        Ok(value) => Read::Proposal(value),
        Err(error) => Read::Refused(error.to_string()),
    };

    match template.produces() {
        super::prompt::Produces::Prose => Read::Nothing,
        // The whole answer is the version; the proposal only says where it
        // goes. Bound to the version the chat is about by `apply`, which
        // reads the chat.
        super::prompt::Produces::Version(role) => value(super::proposal::Proposal::Version {
            role,
            label: None,
            from: None,
        }),
        super::prompt::Produces::Score => {
            // The answer is handed in rather than read off the run: `run` is
            // the snapshot taken when the run started, and its event list is
            // empty. Reading it there returned nothing, always — caught by
            // the test that expected a proposal and found none.
            // Read against the work's own kind: the axes a score names are its.
            let Some(work) = work_of_chat(conn, &run.chat_id) else {
                return Read::Nothing;
            };
            match super::proposal::read_score(body, &profile.config, &work.kind) {
                Some(proposal) => value(proposal),
                None => Read::Nothing,
            }
        }
        // The channel is read out of the key, where the paste put it; the
        // work is the chat's, which is where the paste was made.
        super::prompt::Produces::Comment => {
            let Some(channel) = super::task::channel_of_key(task_key) else {
                return Read::Nothing;
            };
            let work_id = super::get(conn, &run.chat_id)
                .ok()
                .flatten()
                .and_then(|chat| chat.work_id);
            match super::proposal::read_comment(body, &channel, work_id) {
                Ok(proposal) => value(proposal),
                Err(why) => Read::Refused(why),
            }
        }
        // The whole answer is the reply; the proposal says whose.
        super::prompt::Produces::Reply => match super::task::comment_of_key(task_key) {
            Some(comment_id) => value(super::proposal::read_reply(body, comment_id)),
            None => Read::Nothing,
        },
        // The whole answer is the description; the proposal says of which
        // brick, read out of the key the dictionary started the task with.
        super::prompt::Produces::Description => match super::task::style_of_key(task_key) {
            Some(style_id) => value(super::proposal::Proposal::Description {
                style_id: style_id.to_owned(),
            }),
            None => Read::Nothing,
        },
        // Cards, facts and relations, read against the canon as it stands.
        // The card a task about a card was started on is where a fact with no
        // card goes; the work and version the chat is about are where a fact
        // with no source was read (ADR 0043).
        super::prompt::Produces::Canon => {
            let chat = super::get(conn, &run.chat_id).ok().flatten();
            let defaults = crate::canon::proposal::Defaults {
                card_id: super::task::card_of_key(task_key).map(str::to_owned),
                work_id: chat.as_ref().and_then(|c| c.work_id.clone()),
                version_id: chat.as_ref().and_then(|c| c.version_id.clone()),
            };
            let Some(block) = super::proposal::fenced_json(body) else {
                return Read::Nothing;
            };
            let raw: Value = match serde_json::from_str(&block) {
                Ok(raw) => raw,
                Err(error) => {
                    return Read::Refused(format!("the json block is not a proposal: {error}"));
                }
            };
            match crate::canon::proposal::read(conn, &profile.id, &raw, &defaults) {
                Ok(package) => value(super::proposal::Proposal::Canon { package }),
                Err(error) => Read::Refused(error.to_string()),
            }
        }
        // Words for the record: meanings and the works they are in, read
        // against the workspace as it stands (ADR 0052).
        super::prompt::Produces::Words => {
            let Some(block) = super::proposal::fenced_json(body) else {
                return Read::Nothing;
            };
            let raw: Value = match serde_json::from_str(&block) {
                Ok(raw) => raw,
                Err(error) => {
                    return Read::Refused(format!("the json block is not a proposal: {error}"));
                }
            };
            match crate::register::proposal::read(conn, &profile.id, &raw) {
                Ok(mut package) => {
                    // A link that is there already is no proposal.
                    package.words.retain(|word| !word.says_nothing_new());
                    if package.is_empty() {
                        Read::Nothing
                    } else {
                        value(super::proposal::Proposal::Words { package })
                    }
                }
                Err(error) => Read::Refused(error.to_string()),
            }
        }
        // What the work is filed under, read as an agent's package is and
        // kept change by change (ADR 0205). No block is an answer: all of it
        // should stay.
        super::prompt::Produces::Properties => {
            let Some(work) = work_of_chat(conn, &run.chat_id) else {
                return Read::Nothing;
            };
            let Some(block) = super::proposal::fenced_json(body) else {
                return Read::Nothing;
            };
            let raw: Value = match serde_json::from_str(&block) {
                Ok(raw) => raw,
                Err(error) => {
                    return Read::Refused(format!("the json block is not a proposal: {error}"));
                }
            };
            match super::filing::read(conn, &profile.config, &work, &raw) {
                Ok(Some(package)) => value(super::proposal::Proposal::Work(Box::new(package))),
                Ok(None) => Read::Nothing,
                Err(error) => Read::Refused(error.to_string()),
            }
        }
        // The whole answer is the description; the proposal says of which
        // card, and which facts it answers to as they stand now.
        super::prompt::Produces::CardPrompt => match super::task::card_of_key(task_key) {
            Some(note_id) => value(super::proposal::Proposal::CardPrompt {
                note_id: note_id.to_owned(),
                basis: crate::canon::view::basis_for(conn, note_id).ok().flatten(),
            }),
            None => Read::Nothing,
        },
        // The whole answer is the card's summary (v0.142).
        super::prompt::Produces::CardNote => match super::task::card_of_key(task_key) {
            Some(note_id) => value(super::proposal::Proposal::CardNote {
                note_id: note_id.to_owned(),
            }),
            None => Read::Nothing,
        },
        // What a release goes out under, held to the fields its kind names,
        // read out of the key the release's own action was started with.
        super::prompt::Produces::Release => {
            let Some(release_id) = super::task::release_of_key(task_key) else {
                return Read::Nothing;
            };
            let fields = match crate::release_meta::declared(conn, release_id) {
                Ok(fields) => fields,
                Err(error) => return Read::Refused(error.to_string()),
            };
            match super::proposal::read_release(body, release_id, &fields)
                .map_err(|why| why.to_string())
                .and_then(|read| {
                    crate::release_meta::public(conn, read).map_err(|why| why.to_string())
                }) {
                Ok(proposal) => value(proposal),
                Err(why) => Read::Refused(why),
            }
        }
        // Ideas for the cover of the publication the key names, read
        // against the workspace as it stands.
        super::prompt::Produces::CoverIdeas => {
            let Some(work_id) = super::task::cover_of_key(task_key) else {
                return Read::Nothing;
            };
            let Some(block) = super::proposal::fenced_json(body) else {
                return Read::Refused("the answer holds no ```json block of ideas".into());
            };
            let raw: Value = match serde_json::from_str(&block) {
                Ok(raw) => raw,
                Err(error) => {
                    return Read::Refused(format!(
                        "the json block is not a list of ideas: {error}"
                    ));
                }
            };
            match crate::cover::idea::read(conn, &profile.id, &profile.config, &raw, None) {
                Ok(read) => value(super::proposal::Proposal::CoverIdeas {
                    work_id: work_id.to_owned(),
                    ideas: read.ideas,
                    dropped: read.dropped,
                }),
                Err(error) => Read::Refused(error.to_string()),
            }
        }
        // Trials for the board of the experiment the key names, read against
        // the workspace and held to what was asked: a variation or a fix is
        // the child of the trial asked about, whatever the answer says.
        super::prompt::Produces::Trials => {
            let Some((work_id, request)) = super::task::lab_of_key(task_key) else {
                return Read::Nothing;
            };
            let Some(work) = crate::work::get(conn, &work_id).ok().flatten() else {
                return Read::Nothing;
            };
            let Some(block) = super::proposal::fenced_json(body) else {
                return Read::Refused("the answer holds no ```json block of trials".into());
            };
            let raw: Value = match serde_json::from_str(&block) {
                Ok(raw) => raw,
                Err(error) => {
                    return Read::Refused(format!(
                        "the json block is not a list of trials: {error}"
                    ));
                }
            };
            match crate::lab::answer::read(
                conn,
                &profile.config,
                crate::lab::answer::For::work(&work),
                &raw,
                Some(&request),
            ) {
                Ok(read) => value(super::proposal::Proposal::Trials {
                    work_id,
                    trials: read.trials,
                    dropped: read.dropped,
                }),
                Err(error) => Read::Refused(error.to_string()),
            }
        }
        // Bricks for the dictionary, read against the types of the
        // composition the key names and the dictionary as it stands.
        super::prompt::Produces::Bricks => {
            let Some(key) = super::task::phrases_of_key(task_key) else {
                return Read::Nothing;
            };
            let types: Vec<String> = profile
                .config
                .composition(key)
                .map(|c| c.types().map(str::to_owned).collect())
                .unwrap_or_default();
            let Some(block) = super::proposal::fenced_json(body) else {
                return Read::Refused("the answer holds no ```json block of bricks".into());
            };
            let raw: Value = match serde_json::from_str(&block) {
                Ok(raw) => raw,
                Err(error) => {
                    return Read::Refused(format!("the json block is not a proposal: {error}"));
                }
            };
            match crate::phrase::proposal::read(conn, &profile.id, &profile.config, &types, &raw) {
                Ok(package) if package.is_empty() && package.dropped.is_empty() => Read::Nothing,
                Ok(package) => value(super::proposal::Proposal::Bricks { package }),
                Err(error) => Read::Refused(error.to_string()),
            }
        }
        super::prompt::Produces::Scenes(change) => {
            let Some(work) = work_of_chat(conn, &run.chat_id) else {
                return Read::Nothing;
            };
            // A scene action's key names its scene; the answer is held to
            // that number so a revision cannot land on a stranger. A key
            // that names a block holds it to that block too.
            let only = super::task::scene_of_key(task_key)
                .and_then(|id| crate::scene::get(conn, id).ok().flatten())
                .map(|scene| scene.position);
            let only_block = super::task::block_of_key(task_key);
            let vocabulary = profile.config.vocabulary(&work.kind);
            match super::proposal::read_scenes(body, vocabulary, change, only, only_block) {
                super::proposal::ReadScenes::Nothing => Read::Nothing,
                super::proposal::ReadScenes::Proposal(proposal) => value(*proposal),
                super::proposal::ReadScenes::Refused(why) => Read::Refused(why),
            }
        }
        // Cards for the board the key names, read against its kinds of card;
        // one says it was worked out from the person's own only when the key
        // asked for that.
        super::prompt::Produces::Cards(_) => {
            let Some((work_id, board_key, refines)) = super::task::board_of_key(task_key) else {
                return Read::Nothing;
            };
            let Some(board) = profile.config.board(&board_key) else {
                return Read::Refused(format!("the profile names no board `{board_key}`"));
            };
            let Some(block) = super::proposal::fenced_json(body) else {
                return Read::Refused("the answer holds no ```json block of cards".into());
            };
            let raw: Value = match serde_json::from_str(&block) {
                Ok(raw) => raw,
                Err(error) => {
                    return Read::Refused(format!(
                        "the json block is not a list of cards: {error}"
                    ));
                }
            };
            let request = crate::board::answer::CardRequest {
                refine: refines.then(|| "-".to_owned()),
                ..crate::board::answer::CardRequest::default()
            };
            match crate::board::answer::read(board, profile.config.library(), &raw, Some(&request))
            {
                Ok(mut read) => {
                    let opened = pages_opened(conn, &run.chat_id);
                    let web =
                        super::task::action_of_key(conn, task_key).is_some_and(|action| action.web);
                    let unopened = match &opened {
                        Some(pages) if web => read.hold_to(board, pages),
                        _ => Vec::new(),
                    };
                    value(super::proposal::Proposal::Cards {
                        work_id,
                        board: board_key,
                        cards: read.cards,
                        directions: read.directions,
                        dropped: read.dropped,
                        pages: opened.unwrap_or_default(),
                        unopened,
                    })
                }
                Err(error) => Read::Refused(error.to_string()),
            }
        }
        // The idea and the brief, refined: proposed as a package for the
        // chat's work - its idea's field, and a revision of the brief written
        // from the one it refines (ADR 0055) - which the person applies, or
        // not.
        super::prompt::Produces::Conception => {
            let Some(work) = work_of_chat(conn, &run.chat_id) else {
                return Read::Nothing;
            };
            let Some(conception) = profile.config.conception(&work.kind) else {
                return Read::Nothing;
            };
            let Some((idea, brief)) = super::proposal::read_conception(body) else {
                return Read::Refused(
                    "the answer holds no ```json block with the idea and the brief".into(),
                );
            };
            let mut fields = Map::new();
            if let (Some(key), Some(idea)) = (conception.idea.as_deref(), idea) {
                fields.insert(key.to_owned(), Value::from(idea));
            }
            let from = crate::work::version::for_role(conn, &work.id, &conception.brief)
                .ok()
                .flatten()
                .map(|version| version.id);
            let versions = brief
                .map(|body| super::proposal::PackagedVersion {
                    role: conception.brief.clone(),
                    body,
                    label: None,
                    from,
                })
                .into_iter()
                .collect::<Vec<_>>();
            if fields.is_empty() && versions.is_empty() {
                return Read::Nothing;
            }
            value(super::proposal::Proposal::Work(Box::new(
                super::proposal::WorkPackage {
                    vibe: None,
                    title: None,
                    work_kind: None,
                    fields,
                    unknown_fields: Vec::new(),
                    versions,
                    score: None,
                    notes: Vec::new(),
                    scenes: Vec::new(),
                    releases: Vec::new(),
                    trials: Vec::new(),
                    boards: Vec::new(),
                    bank: Vec::new(),
                    properties: Vec::new(),
                    properties_left_out: Vec::new(),
                    from: None,
                    cuts: Vec::new(),
                    ideas: Vec::new(),
                    ideas_dropped: Vec::new(),
                },
            )))
        }
    }
}

fn work_of_chat(conn: &Connection, chat_id: &str) -> Option<crate::work::Work> {
    let chat = super::get(conn, chat_id).ok()??;
    crate::work::get(conn, chat.work_id.as_deref()?).ok()?
}

/// Record what was asked, tied to the run that will answer it.
///
/// The tie is what lets the panel pair the stored message with the run's
/// events instead of guessing by text. What wrote the prompt, when it was not
/// the person, is kept beside it: a conversation folds such a question away.
fn record_asked(
    conn: &Connection,
    chat_id: &str,
    prompt: &str,
    run_id: &str,
    action: Option<&str>,
) -> Result<()> {
    let mut meta = Map::new();
    meta.insert("run_id".into(), json!(run_id));
    if let Some(action) = action {
        meta.insert("action".into(), json!(action));
    }
    super::append(conn, chat_id, super::USER, prompt, meta)?;
    Ok(())
}

fn store_events(conn: &Connection, run_id: &str, events: &[Event]) -> Result<()> {
    conn.execute(
        "UPDATE chat_run SET events = ?2 WHERE id = ?1",
        params![run_id, serde_json::to_string(events)?],
    )?;
    Ok(())
}

/// The model that answers, as the CLI named it: what an action's runs cost is
/// read by it (`spend::by_model`).
fn remember_model(conn: &Connection, run_id: &str, model: &str) -> Result<()> {
    conn.execute(
        "UPDATE chat_run SET model = ?2 WHERE id = ?1",
        params![run_id, model],
    )?;
    Ok(())
}

fn remember_session(conn: &Connection, chat_id: &str, session_id: &str) -> Result<()> {
    conn.execute(
        "UPDATE chat SET session_id = ?2, updated_at = ?3 WHERE id = ?1",
        params![chat_id, session_id, now()],
    )?;
    Ok(())
}

fn finish(
    conn: &Connection,
    run_id: &str,
    state: RunState,
    detail: Option<&str>,
    cost: Option<f64>,
) -> Result<()> {
    conn.execute(
        "UPDATE chat_run SET state = ?2, detail = ?3, ended_at = ?4, cost_usd = ?5 WHERE id = ?1",
        params![run_id, state.as_str(), detail, now(), cost],
    )?;
    Ok(())
}

/// Runs of a chat, newest first. This is what the panel replays.
pub fn list(conn: &Connection, chat_id: &str) -> Result<Vec<Run>> {
    let mut statement = conn.prepare(
        "SELECT id, chat_id, prompt, state, detail, events, started_at, ended_at
         FROM chat_run WHERE chat_id = ?1 ORDER BY started_at DESC, rowid DESC",
    )?;
    let rows = statement.query_map(params![chat_id], read_run)?;
    rows.collect::<rusqlite::Result<Vec<_>>>()?
        .into_iter()
        .map(hydrate)
        .collect()
}

pub fn get(conn: &Connection, id: &str) -> Result<Option<Run>> {
    let row = conn
        .query_row(
            "SELECT id, chat_id, prompt, state, detail, events, started_at, ended_at
             FROM chat_run WHERE id = ?1",
            params![id],
            read_run,
        )
        .optional()?;

    row.map(hydrate).transpose()
}

/// Mark runs left `running` by a previous life of the application as broken.
///
/// Called at startup. The processes died with the parent, so there is nothing
/// to adopt — the only honest thing is to stop showing them as alive.
pub fn sweep(conn: &Connection) -> Result<usize> {
    let swept = conn.execute(
        "UPDATE chat_run
         SET state = 'broken', detail = ?2, ended_at = ?1
         WHERE state = 'running'",
        params![now(), "kilna closed while this run was going"],
    )?;
    Ok(swept)
}

type RawRun = (
    String,
    String,
    String,
    String,
    Option<String>,
    String,
    String,
    Option<String>,
);

fn read_run(row: &rusqlite::Row<'_>) -> rusqlite::Result<RawRun> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
        row.get(5)?,
        row.get(6)?,
        row.get(7)?,
    ))
}

fn hydrate(raw: RawRun) -> Result<Run> {
    let (id, chat_id, prompt, state, detail, events, started_at, ended_at) = raw;

    // An unreadable event log must not hide the run itself: what it was and how
    // it ended is worth more than the blow-by-blow.
    let events = serde_json::from_str::<Vec<Value>>(&events)
        .ok()
        .map(|raw| {
            raw.into_iter()
                .filter_map(|value| serde_json::from_value(value).ok())
                .collect()
        })
        .unwrap_or_default();

    Ok(Run {
        id,
        chat_id,
        prompt,
        state: RunState::from_str(&state),
        detail,
        events,
        task: None,
        started_at,
        ended_at,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistant::NewChat;
    use crate::fixtures;
    use crate::profile;

    fn chat(conn: &Connection, profile_id: &str) -> String {
        super::super::create(
            conn,
            profile_id,
            NewChat {
                work_id: None,
                title: None,
                ..NewChat::default()
            },
        )
        .unwrap()
        .id
    }

    fn record(conn: &Connection, chat_id: &str, state: &str) -> String {
        let id = uuid::Uuid::new_v4().to_string();
        conn.execute(
            "INSERT INTO chat_run (id, chat_id, prompt, state, events, started_at)
             VALUES (?1, ?2, 'ask', ?3, '[]', ?4)",
            params![id, chat_id, state, now()],
        )
        .unwrap();
        id
    }

    #[test]
    fn a_run_that_survived_a_crash_is_swept_at_startup() {
        let (conn, profile_id) = fixtures::workspace();
        let chat_id = chat(&conn, &profile_id);
        let orphan = record(&conn, &chat_id, "running");
        let finished = record(&conn, &chat_id, "done");

        assert_eq!(sweep(&conn).unwrap(), 1);

        assert_eq!(
            get(&conn, &orphan).unwrap().unwrap().state,
            RunState::Broken
        );
        assert_eq!(
            get(&conn, &finished).unwrap().unwrap().state,
            RunState::Done,
            "a run that ended before the crash must be left alone"
        );
    }

    #[test]
    fn sweeping_twice_changes_nothing_the_second_time() {
        let (conn, profile_id) = fixtures::workspace();
        let chat_id = chat(&conn, &profile_id);
        record(&conn, &chat_id, "running");

        assert_eq!(sweep(&conn).unwrap(), 1);
        assert_eq!(sweep(&conn).unwrap(), 0);
    }

    #[test]
    fn a_swept_run_says_why_it_ended() {
        let (conn, profile_id) = fixtures::workspace();
        let chat_id = chat(&conn, &profile_id);
        let orphan = record(&conn, &chat_id, "running");

        sweep(&conn).unwrap();

        let run = get(&conn, &orphan).unwrap().unwrap();
        assert!(run.detail.is_some(), "a broken run must explain itself");
        assert!(run.ended_at.is_some());
    }

    #[test]
    fn runs_come_back_newest_first() {
        let (conn, profile_id) = fixtures::workspace();
        let chat_id = chat(&conn, &profile_id);

        // Written in the other order than they ran, so the moment decides
        // and not the order of the rows: set, not slept for.
        let ran_later = record(&conn, &chat_id, "done");
        let ran_earlier = record(&conn, &chat_id, "done");
        for (id, at) in [
            (&ran_later, "2026-01-01T09:00:00.000Z"),
            (&ran_earlier, "2026-01-01T08:00:00.000Z"),
        ] {
            conn.execute(
                "UPDATE chat_run SET started_at = ?2 WHERE id = ?1",
                params![id, at],
            )
            .unwrap();
        }

        let ids: Vec<_> = list(&conn, &chat_id)
            .unwrap()
            .into_iter()
            .map(|run| run.id)
            .collect();
        assert_eq!(ids, vec![ran_later, ran_earlier]);
    }

    #[test]
    fn a_runs_events_are_replayed_in_order() {
        let (conn, profile_id) = fixtures::workspace();
        let chat_id = chat(&conn, &profile_id);
        let run_id = record(&conn, &chat_id, "running");

        let events = vec![
            Event::Started {
                session_id: "s".into(),
                model: None,
            },
            Event::Tool {
                name: "Read".into(),
                detail: "notes.md".into(),
            },
            Event::Text {
                body: "here".into(),
            },
        ];
        store_events(&conn, &run_id, &events).unwrap();

        assert_eq!(get(&conn, &run_id).unwrap().unwrap().events, events);
    }

    #[test]
    fn a_corrupt_event_log_does_not_hide_the_run() {
        let (conn, profile_id) = fixtures::workspace();
        let chat_id = chat(&conn, &profile_id);
        let run_id = record(&conn, &chat_id, "failed");
        conn.execute(
            "UPDATE chat_run SET events = 'not json' WHERE id = ?1",
            params![run_id],
        )
        .unwrap();

        let run = get(&conn, &run_id).unwrap().unwrap();

        assert_eq!(run.state, RunState::Failed);
        assert!(run.events.is_empty());
    }

    #[test]
    fn an_event_shape_from_a_newer_build_is_skipped_not_fatal() {
        let (conn, profile_id) = fixtures::workspace();
        let chat_id = chat(&conn, &profile_id);
        let run_id = record(&conn, &chat_id, "done");
        conn.execute(
            r#"UPDATE chat_run SET events = '[{"kind":"text","body":"kept"},{"kind":"telepathy"}]' WHERE id = ?1"#,
            params![run_id],
        )
        .unwrap();

        let run = get(&conn, &run_id).unwrap().unwrap();

        assert_eq!(
            run.events,
            vec![Event::Text {
                body: "kept".into()
            }]
        );
    }

    #[test]
    fn deleting_a_chat_takes_its_runs_with_it() {
        let (conn, profile_id) = fixtures::workspace();
        let chat_id = chat(&conn, &profile_id);
        record(&conn, &chat_id, "done");

        super::super::delete(&conn, &chat_id).unwrap();

        let left: i64 = conn
            .query_row("SELECT count(*) FROM chat_run", [], |row| row.get(0))
            .unwrap();
        assert_eq!(left, 0);
    }

    #[test]
    fn the_schema_refuses_a_state_the_code_does_not_know() {
        let (conn, profile_id) = fixtures::workspace();
        let chat_id = chat(&conn, &profile_id);

        let invented = conn.execute(
            "INSERT INTO chat_run (id, chat_id, prompt, state, events, started_at)
             VALUES ('x', ?1, 'ask', 'pondering', '[]', ?2)",
            params![chat_id, now()],
        );

        assert!(invented.is_err());
    }

    #[test]
    fn every_state_survives_a_round_trip_through_the_database() {
        let (conn, profile_id) = fixtures::workspace();
        let chat_id = chat(&conn, &profile_id);

        for state in [
            RunState::Running,
            RunState::Done,
            RunState::Failed,
            RunState::Cancelled,
            RunState::Broken,
        ] {
            let id = record(&conn, &chat_id, state.as_str());
            assert_eq!(
                get(&conn, &id).unwrap().unwrap().state,
                state,
                "`{}` did not come back as itself",
                state.as_str()
            );
        }
    }

    #[test]
    fn only_a_running_run_is_unfinished() {
        assert!(!RunState::Running.is_over());
        for state in [
            RunState::Done,
            RunState::Failed,
            RunState::Cancelled,
            RunState::Broken,
        ] {
            assert!(state.is_over(), "`{}` is over", state.as_str());
        }
    }

    /// A scripted run: hands out the events it was given, in order.
    struct Script(std::vec::IntoIter<Event>);

    impl Source for Script {
        fn next_event(&mut self) -> Option<Event> {
            self.0.next()
        }
    }

    /// Collects what the panel would have been told.
    #[derive(Default)]
    struct Collector(Mutex<Vec<Emission>>);

    impl Sink for Collector {
        fn emit(&self, emission: &Emission) {
            self.0.lock().unwrap().push(emission.clone());
        }
    }

    /// A workspace on disk, so the run loop can open its own connections the
    /// way it does in the application and the test can still read the rows.
    fn on_disk() -> (tempfile::TempDir, std::path::PathBuf, Connection, String) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("workspace.db");
        let conn = fixtures::workspace_file(&path);
        profile::seed(&conn, profile::DEFAULT_KIND).unwrap();
        let profile_id = profile::active(&conn).unwrap().unwrap().id;
        (dir, path, conn, profile_id)
    }

    /// Run `events` through the loop against a real workspace.
    fn pumped(
        script: Vec<Event>,
        before: impl Fn(&Arc<Runs>, &Run),
    ) -> (Run, Vec<Emission>, Connection, tempfile::TempDir) {
        let (dir, path, conn, profile_id) = on_disk();
        let chat_id = chat(&conn, &profile_id);
        let runs = Arc::new(Runs::new());

        let run_id = record(&conn, &chat_id, "running");
        let run = get(&conn, &run_id).unwrap().unwrap();

        // Registered as `start` would have, so cancellation has something to
        // find. A scripted source has no process to kill, so stopping it only
        // has to mark the run.
        runs.insert(run_id.clone(), chat_id.clone(), Arc::new(|| {}), None);
        before(&runs, &run);

        let collector: Arc<Collector> = Arc::new(Collector::default());
        let sink: Arc<dyn Sink> = collector.clone();
        let source = Arc::new(Mutex::new(Script(script.into_iter())));

        pump(&runs, &sink, &run, &source, || Connection::open(&path).ok());

        let emitted = collector.0.lock().unwrap().clone();
        (get(&conn, &run_id).unwrap().unwrap(), emitted, conn, dir)
    }

    #[test]
    fn a_finished_run_records_the_answer_and_ends_as_done() {
        let (run, emitted, conn, _dir) = pumped(
            vec![
                Event::Started {
                    session_id: "sess-1".into(),
                    model: Some("claude-haiku".into()),
                },
                Event::Tool {
                    name: "Read".into(),
                    detail: "notes.md".into(),
                },
                Event::Text {
                    body: "A verse.".into(),
                },
                Event::Finished {
                    body: "A verse.".into(),
                    cost_usd: Some(0.12),
                    duration_ms: Some(900),
                },
            ],
            |_, _| {},
        );

        assert_eq!(run.state, RunState::Done);
        assert!(run.ended_at.is_some());
        assert_eq!(run.events.len(), 4, "every event is kept for the replay");
        assert_eq!(emitted.len(), 4, "and every one reached the panel");

        let (body, meta): (String, String) = conn
            .query_row(
                "SELECT body, meta FROM chat_message WHERE role = 'assistant'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(body, "A verse.");

        let meta: Value = serde_json::from_str(&meta).unwrap();
        assert_eq!(
            meta["run_id"],
            json!(run.id),
            "the answer must name the run that wrote it"
        );
        assert!(
            meta.get("cost_usd").is_none(),
            "the price is the run's, not a second copy on the answer: {meta}"
        );
        assert_eq!(cost_of_run(&conn, &run.id), Some(0.12));
        let model: Option<String> = conn
            .query_row(
                "SELECT model FROM chat_run WHERE id = ?1",
                params![run.id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(model.as_deref(), Some("claude-haiku"));
    }

    fn cost_of_run(conn: &Connection, run_id: &str) -> Option<f64> {
        conn.query_row(
            "SELECT cost_usd FROM chat_run WHERE id = ?1",
            params![run_id],
            |row| row.get(0),
        )
        .unwrap()
    }

    /// A turn the CLI ended with an error still spent its tokens, and the run
    /// keeps the price it was told - v0.107 found it dropped (no answer was
    /// written for it to ride on).
    #[test]
    fn a_failed_run_keeps_what_it_cost() {
        let (run, _emitted, conn, _dir) = pumped(
            vec![Event::Failed {
                message: "Reached the maximum number of turns".into(),
                cost_usd: Some(0.27),
            }],
            |_, _| {},
        );

        assert_eq!(run.state, RunState::Failed);
        assert_eq!(cost_of_run(&conn, &run.id), Some(0.27));
    }

    /// A run stopped by hand says no price, and none is invented for it.
    #[test]
    fn a_run_that_reported_no_price_has_none() {
        let (run, _emitted, conn, _dir) = pumped(
            vec![Event::Text {
                body: "half a th".into(),
            }],
            |runs, run| {
                runs.cancel(&run.id);
            },
        );

        assert_eq!(run.state, RunState::Cancelled);
        assert_eq!(cost_of_run(&conn, &run.id), None);
    }

    #[test]
    fn what_was_asked_is_tied_to_its_run() {
        let (conn, profile_id) = fixtures::workspace();
        let chat_id = chat(&conn, &profile_id);

        record_asked(&conn, &chat_id, "hello", "run-9", None).unwrap();

        let meta: String = conn
            .query_row(
                "SELECT meta FROM chat_message WHERE role = 'user'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        let meta: Value = serde_json::from_str(&meta).unwrap();
        assert_eq!(meta["run_id"], json!("run-9"));
        assert!(
            meta.get("action").is_none(),
            "typed by hand, and nobody's prompt"
        );
    }

    /// What wrote a prompt is kept beside it: a task by the action its key
    /// opens with, a prompt the window prepared by the name it gave.
    #[test]
    fn a_prompt_nobody_typed_says_what_wrote_it() {
        assert_eq!(Asked::Typed.action(), None);
        assert_eq!(Asked::Task("critique:w1".into()).action(), Some("critique"));
        assert_eq!(
            Asked::Prepared("critique".into()).action(),
            Some("critique")
        );

        let (conn, profile_id) = fixtures::workspace();
        let chat_id = chat(&conn, &profile_id);
        record_asked(&conn, &chat_id, "Read this", "run-9", Some("critique")).unwrap();
        let read = super::super::transcript(&conn, &chat_id).unwrap().unwrap();
        assert_eq!(read.messages[0].meta["action"], json!("critique"));
    }

    #[test]
    fn every_event_is_stored_before_the_panel_hears_about_it() {
        // A panel told about an event must be able to find it in the replay.
        // The check runs from inside the sink, mid-run: by then the row must
        // already carry what is being emitted.
        let (dir, path, conn, profile_id) = on_disk();
        let chat_id = chat(&conn, &profile_id);
        let run_id = record(&conn, &chat_id, "running");
        let run = get(&conn, &run_id).unwrap().unwrap();
        let runs = Arc::new(Runs::new());
        runs.insert(run_id.clone(), chat_id, Arc::new(|| {}), None);

        struct Watcher {
            path: std::path::PathBuf,
            missed: Mutex<Vec<String>>,
        }

        impl Sink for Watcher {
            fn emit(&self, emission: &Emission) {
                let conn = Connection::open(&self.path).unwrap();
                let stored = get(&conn, &emission.run_id).unwrap().unwrap();
                if !stored.events.contains(&emission.event) {
                    self.missed
                        .lock()
                        .unwrap()
                        .push(format!("{:?}", emission.event));
                }
            }
        }

        let watcher = Arc::new(Watcher {
            path: path.clone(),
            missed: Mutex::new(Vec::new()),
        });
        let sink: Arc<dyn Sink> = watcher.clone();
        let source = Arc::new(Mutex::new(Script(
            vec![
                Event::Started {
                    session_id: "s".into(),
                    model: None,
                },
                Event::Text { body: "one".into() },
                Event::Finished {
                    body: "one".into(),
                    cost_usd: None,
                    duration_ms: None,
                },
            ]
            .into_iter(),
        )));

        pump(&runs, &sink, &run, &source, || Connection::open(&path).ok());

        let missed = watcher.missed.lock().unwrap().clone();
        assert!(missed.is_empty(), "emitted before storing: {missed:?}");
        drop(dir);
    }

    #[test]
    fn the_session_is_remembered_as_soon_as_the_cli_names_it() {
        let (run, _, conn, _dir) = pumped(
            vec![Event::Started {
                session_id: "sess-2".into(),
                model: None,
            }],
            |_, _| {},
        );

        let session: Option<String> = conn
            .query_row(
                "SELECT session_id FROM chat WHERE id = ?1",
                params![run.chat_id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(
            session.as_deref(),
            Some("sess-2"),
            "a run cut short must still leave the chat resumable"
        );
    }

    #[test]
    fn a_run_whose_output_just_stops_is_a_failure_that_says_so() {
        let (run, emitted, _conn, _dir) = pumped(
            vec![Event::Started {
                session_id: "sess-3".into(),
                model: None,
            }],
            |_, _| {},
        );

        assert_eq!(run.state, RunState::Failed);
        assert!(run.detail.is_some(), "silence must be explained");
        assert!(
            matches!(emitted.last().map(|e| &e.event), Some(Event::Failed { .. })),
            "and the panel must be told rather than left waiting"
        );
    }

    #[test]
    fn a_reported_failure_is_not_repeated_to_the_panel_twice() {
        let (run, emitted, _conn, _dir) = pumped(
            vec![Event::Failed {
                message: "Not logged in".into(),
                cost_usd: None,
            }],
            |_, _| {},
        );

        assert_eq!(run.state, RunState::Failed);
        assert_eq!(run.detail.as_deref(), Some("Not logged in"));
        assert_eq!(emitted.len(), 1, "the CLI already said it");
    }

    #[test]
    fn a_cancelled_run_ends_as_cancelled_and_leaves_no_answer() {
        let (run, emitted, conn, _dir) = pumped(
            vec![Event::Text {
                body: "half a th".into(),
            }],
            |runs, run| {
                runs.cancel(&run.id);
            },
        );

        assert_eq!(run.state, RunState::Cancelled);
        assert!(
            matches!(emitted.last().map(|e| &e.event), Some(Event::Stopped)),
            "the panel must be told it is over, and told without an English sentence"
        );

        let answers: i64 = conn
            .query_row(
                "SELECT count(*) FROM chat_message WHERE role = 'assistant'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(answers, 0);
    }

    #[test]
    fn an_answer_that_arrived_before_the_kill_landed_still_counts() {
        // Killing a process is not instant: the CLI can finish in the gap.
        // Calling that "cancelled" would contradict the reply sitting in the chat.
        let (run, _, conn, _dir) = pumped(
            vec![Event::Finished {
                body: "done in time".into(),
                cost_usd: None,
                duration_ms: None,
            }],
            |runs, run| {
                runs.cancel(&run.id);
            },
        );

        assert_eq!(run.state, RunState::Done);
        let answers: i64 = conn
            .query_row(
                "SELECT count(*) FROM chat_message WHERE role = 'assistant'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(answers, 1);
    }

    #[test]
    fn a_finished_run_gives_its_slot_back() {
        let (conn, profile_id) = fixtures::workspace();
        let chat_id = chat(&conn, &profile_id);
        let runs = Arc::new(Runs::new());
        let run_id = record(&conn, &chat_id, "running");
        let run = get(&conn, &run_id).unwrap().unwrap();
        runs.insert(run_id, chat_id, Arc::new(|| {}), None);

        assert_eq!(runs.active(), 1);
        assert_eq!(runs.active_chats().len(), 1);

        let sink: Arc<dyn Sink> = Arc::new(Collector::default());
        let source = Arc::new(Mutex::new(Script(Vec::new().into_iter())));
        pump(&runs, &sink, &run, &source, || None);

        assert_eq!(runs.active(), 0, "the slot must go back to the limit");
        assert!(runs.active_chats().is_empty());
    }

    #[test]
    fn a_run_survives_a_database_that_will_not_open() {
        // Storage failing mid-run must not take the process down: the answer is
        // still worth showing, and the panel is the only place left to show it.
        let (conn, profile_id) = fixtures::workspace();
        let chat_id = chat(&conn, &profile_id);
        let runs = Arc::new(Runs::new());
        let run_id = record(&conn, &chat_id, "running");
        let run = get(&conn, &run_id).unwrap().unwrap();
        runs.insert(run_id, chat_id, Arc::new(|| {}), None);

        let collector: Arc<Collector> = Arc::new(Collector::default());
        let sink: Arc<dyn Sink> = collector.clone();
        let source = Arc::new(Mutex::new(Script(
            vec![Event::Finished {
                body: "kept".into(),
                cost_usd: None,
                duration_ms: None,
            }]
            .into_iter(),
        )));

        pump(&runs, &sink, &run, &source, || None);

        assert_eq!(collector.0.lock().unwrap().len(), 1);
    }

    #[test]
    fn the_limit_refuses_a_fourth_run_rather_than_spawning_it() {
        let (conn, profile_id) = fixtures::workspace();
        let chat_id = chat(&conn, &profile_id);
        let runs = Arc::new(Runs::new());

        for index in 0..DEFAULT_PARALLEL_RUNS {
            runs.insert(
                format!("run-{index}"),
                chat_id.clone(),
                Arc::new(|| {}),
                None,
            );
        }

        let Err(refused) = start(
            &conn,
            &settings::AssistantSettings::default(),
            &runs,
            &chat_id,
            "one more",
            None,
            Asked::Typed,
            &[],
        ) else {
            panic!("the limit must refuse a fourth run");
        };

        // Its own kind rather than `Assistant`: the window answers that one
        // with "check that Claude Code is installed", which is the wrong
        // diagnosis for a machine that is merely busy.
        assert!(
            matches!(refused, Error::Busy(_)),
            "the panel needs its own sentence for a busy machine, got {refused:?}"
        );
        // Nothing was written: no message, no row, no process.
        let asked: i64 = conn
            .query_row("SELECT count(*) FROM chat_message", [], |row| row.get(0))
            .unwrap();
        assert_eq!(asked, 0);
        let rows: i64 = conn
            .query_row("SELECT count(*) FROM chat_run", [], |row| row.get(0))
            .unwrap();
        assert_eq!(rows, 0);
    }

    /// The limit is the person's: a higher one has room at once, and a lower one
    /// stops nothing and starts nothing more until there is room under it.
    #[test]
    fn the_limit_can_be_moved_and_moving_it_stops_nothing() {
        let (conn, profile_id) = fixtures::workspace();
        let chat_id = chat(&conn, &profile_id);
        let runs = Arc::new(Runs::new());
        let stopped = Arc::new(Mutex::new(0));
        for index in 0..DEFAULT_PARALLEL_RUNS {
            let stopped = Arc::clone(&stopped);
            runs.insert(
                format!("run-{index}"),
                chat_id.clone(),
                Arc::new(move || {
                    if let Ok(mut count) = stopped.lock() {
                        *count += 1;
                    }
                }),
                None,
            );
        }
        assert!(!runs.has_slot());

        runs.set_limit(DEFAULT_PARALLEL_RUNS + 1);
        assert!(runs.has_slot(), "a higher limit has room at once");

        runs.set_limit(1);
        assert!(!runs.has_slot(), "under the runs going, there is no room");
        assert_eq!(
            runs.active(),
            DEFAULT_PARALLEL_RUNS,
            "and none of them ended"
        );
        assert_eq!(*stopped.lock().unwrap(), 0, "and none of them was stopped");

        let Err(refused) = start(
            &conn,
            &settings::AssistantSettings::default(),
            &runs,
            &chat_id,
            "one more",
            None,
            Asked::Typed,
            &[],
        ) else {
            panic!("the lower limit must refuse a run");
        };
        assert!(
            matches!(refused, Error::Busy(1)),
            "the refusal says the limit that stands: {refused:?}"
        );
    }

    /// What was decided in Settings reaches the turn: the model, and the work's
    /// files beside the action's method, in every chat about a work.
    #[test]
    fn a_turn_starts_with_what_the_person_decided() {
        let (conn, profile_id) = fixtures::workspace();
        let root = tempfile::tempdir().unwrap();
        crate::folder::set_root(
            &conn,
            &profile_id,
            Some(&root.path().to_string_lossy()),
            "2026-11-05T00:00:00.000Z",
        )
        .unwrap();
        let song = fixtures::song(&conn, &profile_id, "Tide");
        let folder = root.path().join("songs").join(&song.id);
        std::fs::create_dir_all(&folder).unwrap();
        let on_the_song = super::super::create(
            &conn,
            &profile_id,
            crate::assistant::NewChat {
                work_id: Some(song.id.clone()),
                ..crate::assistant::NewChat::default()
            },
        )
        .unwrap();

        let app = crate::db::open_app_in_memory().unwrap();
        let chosen = || settings::read(&app).unwrap();
        let method = |web: bool| Cast {
            brief: Some("The method.".into()),
            web,
            ..Cast::default()
        };

        // Left alone: the method and nothing else.
        assert_eq!(
            decided_for(&conn, &chosen(), &on_the_song, method(false)),
            Decided {
                brief: Some("The method.".into()),
                folders: Vec::new(),
                model: None,
            }
        );

        settings::set_model(&app, Some("sonnet")).unwrap();
        settings::set_run_sees(&app, settings::RunSees::Work).unwrap();

        let decided = decided_for(&conn, &chosen(), &on_the_song, method(false));
        assert_eq!(decided.model.as_deref(), Some("sonnet"));
        assert_eq!(decided.folders, vec![folder.clone()]);
        let brief = decided.brief.unwrap();
        assert!(brief.starts_with("The method.\n\n"), "{brief}");
        assert!(brief.contains(&folder.display().to_string()), "{brief}");

        let without_a_method = decided_for(&conn, &chosen(), &on_the_song, Cast::default());
        assert!(
            without_a_method
                .brief
                .is_some_and(|brief| brief.contains(&folder.display().to_string())),
            "a question typed in the panel is told the same"
        );

        let reading_the_web = decided_for(&conn, &chosen(), &on_the_song, method(true));
        assert_eq!(reading_the_web.brief.as_deref(), Some("The method."));
        assert!(reading_the_web.folders.is_empty());
        assert_eq!(
            reading_the_web.model.as_deref(),
            Some("sonnet"),
            "the model is the person's for every run"
        );

        let asked = Cast {
            model: Some("haiku".into()),
            ..Cast::default()
        };
        let its_own = decided_for(&conn, &chosen(), &on_the_song, asked);
        assert_eq!(
            its_own.model.as_deref(),
            Some("haiku"),
            "but for an action that asks for one"
        );
    }

    /// A question typed in the panel has the methods of its work's kind at
    /// hand; a run of an action has its own and no other.
    #[test]
    fn a_typed_question_has_the_methods_and_an_action_has_its_own() {
        let (conn, profile_id) = fixtures::workspace();
        let song = fixtures::song(&conn, &profile_id, "Tide");
        let chat = |action: Option<&str>| {
            super::super::create(
                &conn,
                &profile_id,
                crate::assistant::NewChat {
                    work_id: Some(song.id.clone()),
                    action: action.map(str::to_owned),
                    ..crate::assistant::NewChat::default()
                },
            )
            .unwrap()
        };
        let given = skills_for(&conn, &chat(None)).expect("the space has methods");
        assert!(given.path().join("skills/score/SKILL.md").is_file());
        assert!(skills_for(&conn, &chat(Some("score"))).is_none());
        assert!(told_of(&conn, &chat(None)).unwrap().contains("“Tide”"));
        assert!(
            told_of(&conn, &chat(Some("score"))).is_none(),
            "its message says what it is about"
        );

        let bare = chat(None);
        super::super::tell(&conn, &bare.id, &["canon".to_owned()]).unwrap();
        let bare = super::super::get(&conn, &bare.id).unwrap().unwrap();
        assert_eq!(bare.told.as_deref(), Some(&["canon".to_owned()][..]));
        assert!(skills_for(&conn, &bare).is_none(), "they were taken away");
    }

    /// The profile says who answers, whatever is asked; an action adds how, by
    /// which model and whether the web is read.
    #[test]
    fn a_turn_is_cast_by_the_profile_and_the_action() {
        let (conn, _) = fixtures::workspace();
        assert_eq!(cast_for(&conn, None).brief, None, "nothing is made up");
        let method = cast_for(&conn, Some("critique")).brief.unwrap();
        conn.execute(
            "UPDATE profile SET config = json_set(config,
                '$.persona', '  An editor who sings.  ',
                '$.prompts[' || (SELECT each.key FROM profile p, json_each(p.config, '$.prompts') each
                                  WHERE each.value ->> 'key' = 'critique' LIMIT 1) || '].model', 'opus')",
            [],
        )
        .unwrap();

        let typed = cast_for(&conn, None);
        assert_eq!(typed.brief.as_deref(), Some("An editor who sings."));
        assert_eq!((typed.model, typed.web), (None, false));
        let critique = cast_for(&conn, Some("critique"));
        assert_eq!(
            critique.brief,
            Some(format!("An editor who sings.\n\n{method}"))
        );
        assert_eq!(critique.model.as_deref(), Some("opus"));
        // An action the profile no longer has is a chat like any other.
        assert_eq!(
            cast_for(&conn, Some("gone")).brief.as_deref(),
            Some("An editor who sings.")
        );
    }

    /// The one question the queue asks the registry. It has to answer the same
    /// thing the start path acts on, or a batch queues work into slots that
    /// were free — or fills slots that were not.
    #[test]
    fn a_slot_is_free_until_the_limit_is_reached_and_not_after() {
        let (conn, profile_id) = fixtures::workspace();
        let chat_id = chat(&conn, &profile_id);
        let runs = Arc::new(Runs::new());

        for index in 0..DEFAULT_PARALLEL_RUNS {
            assert!(
                runs.has_slot(),
                "run {index} of {DEFAULT_PARALLEL_RUNS} must find room"
            );
            runs.insert(
                format!("run-{index}"),
                chat_id.clone(),
                Arc::new(|| {}),
                None,
            );
        }

        assert!(!runs.has_slot(), "the limit is reached");

        // What the queue relies on: a slot comes back when a run is removed,
        // which is what `pump` does before it drains.
        runs.remove("run-0");
        assert!(runs.has_slot(), "a finished run frees its slot");
    }

    #[test]
    fn every_event_of_a_task_carries_its_key() {
        let (dir, path, conn, profile_id) = on_disk();
        let chat_id = chat(&conn, &profile_id);
        let runs = Arc::new(Runs::new());

        let run_id = record(&conn, &chat_id, "running");
        let mut run = get(&conn, &run_id).unwrap().unwrap();
        run.task = Some("critique:w1".into());
        runs.insert(run_id, chat_id, Arc::new(|| {}), Some("critique:w1".into()));

        let collector: Arc<Collector> = Arc::new(Collector::default());
        let sink: Arc<dyn Sink> = collector.clone();
        let source = Arc::new(Mutex::new(Script(
            vec![
                Event::Text {
                    body: "half".into(),
                },
                Event::Finished {
                    body: "done".into(),
                    cost_usd: None,
                    duration_ms: None,
                },
            ]
            .into_iter(),
        )));

        pump(&runs, &sink, &run, &source, || Connection::open(&path).ok());

        let emitted = collector.0.lock().unwrap().clone();
        assert!(!emitted.is_empty());
        assert!(
            emitted
                .iter()
                .all(|emission| emission.task.as_deref() == Some("critique:w1")),
            "a listener far from the chat recognises the run only by its key"
        );
        drop(dir);
    }

    #[test]
    fn a_typed_prompt_emits_without_a_task_key() {
        let (run, emitted, _conn, _dir) = pumped(
            vec![Event::Finished {
                body: "done".into(),
                cost_usd: None,
                duration_ms: None,
            }],
            |_, _| {},
        );

        assert_eq!(run.state, RunState::Done);
        assert!(
            emitted.iter().all(|emission| emission.task.is_none()),
            "nothing typed by hand is a task, and no button is waiting on it"
        );
    }

    /// A finished task that asked something leaves the chat marked, so a
    /// question nobody was watching for is still found.
    #[test]
    fn a_task_that_ends_by_asking_marks_its_chat() {
        let (dir, path, conn, profile_id) = on_disk();
        let chat_id = chat(&conn, &profile_id);
        let runs = Arc::new(Runs::new());

        let run_id = record(&conn, &chat_id, "running");
        let mut run = get(&conn, &run_id).unwrap().unwrap();
        run.task = Some("critique:w1".into());
        runs.insert(
            run_id,
            chat_id.clone(),
            Arc::new(|| {}),
            Some("critique:w1".into()),
        );

        let collector: Arc<Collector> = Arc::new(Collector::default());
        let sink: Arc<dyn Sink> = collector.clone();
        let source = Arc::new(Mutex::new(Script(
            vec![Event::Finished {
                body: "Two readings work here.

Which one do you want?"
                    .into(),
                cost_usd: None,
                duration_ms: None,
            }]
            .into_iter(),
        )));

        pump(&runs, &sink, &run, &source, || Connection::open(&path).ok());

        let chat = super::super::get(&conn, &chat_id).unwrap().unwrap();
        assert!(
            chat.waiting_since.is_some(),
            "a task that ended by asking must leave the question findable"
        );
        drop(dir);
    }

    #[test]
    fn a_task_that_reports_leaves_the_chat_alone() {
        let (dir, path, conn, profile_id) = on_disk();
        let chat_id = chat(&conn, &profile_id);
        let runs = Arc::new(Runs::new());

        let run_id = record(&conn, &chat_id, "running");
        let mut run = get(&conn, &run_id).unwrap().unwrap();
        run.task = Some("critique:w1".into());
        runs.insert(
            run_id,
            chat_id.clone(),
            Arc::new(|| {}),
            Some("critique:w1".into()),
        );

        let collector: Arc<Collector> = Arc::new(Collector::default());
        let sink: Arc<dyn Sink> = collector.clone();
        let source = Arc::new(Mutex::new(Script(
            vec![Event::Finished {
                body: "I tightened the second verse and left the chorus alone.".into(),
                cost_usd: None,
                duration_ms: None,
            }]
            .into_iter(),
        )));

        pump(&runs, &sink, &run, &source, || Connection::open(&path).ok());

        let chat = super::super::get(&conn, &chat_id).unwrap().unwrap();
        assert!(
            chat.waiting_since.is_none(),
            "a banner on finished work is noise"
        );
        drop(dir);
    }

    /// A question asked in the panel is already on the asker's screen.
    #[test]
    fn a_typed_prompt_that_ends_by_asking_marks_nothing() {
        let (dir, path, conn, profile_id) = on_disk();
        let chat_id = chat(&conn, &profile_id);
        let runs = Arc::new(Runs::new());

        let run_id = record(&conn, &chat_id, "running");
        let run = get(&conn, &run_id).unwrap().unwrap();
        runs.insert(run_id, chat_id.clone(), Arc::new(|| {}), None);

        let collector: Arc<Collector> = Arc::new(Collector::default());
        let sink: Arc<dyn Sink> = collector.clone();
        let source = Arc::new(Mutex::new(Script(
            vec![Event::Finished {
                body: "Which verse should go?".into(),
                cost_usd: None,
                duration_ms: None,
            }]
            .into_iter(),
        )));

        pump(&runs, &sink, &run, &source, || Connection::open(&path).ok());

        let chat = super::super::get(&conn, &chat_id).unwrap().unwrap();
        assert!(
            chat.waiting_since.is_none(),
            "the person who typed it is looking at the reply"
        );
        drop(dir);
    }

    /// A scoring action's answer arrives with the proposal already read, so
    /// the panel offers the same thing live and on replay.
    #[test]
    fn a_scoring_task_attaches_what_it_proposed() {
        let (dir, path, conn, profile_id) = on_disk();
        // A scoring task is always about a work: the axes a proposal is read
        // against are the work's kind's, so the chat has to name one.
        let work_id = crate::work::create(
            &conn,
            &profile_id,
            crate::work::NewWork {
                kind: "song".into(),
                title: "Judged".into(),
                ..crate::work::NewWork::default()
            },
        )
        .unwrap()
        .id;
        let chat_id = super::super::create(
            &conn,
            &profile_id,
            NewChat {
                work_id: Some(work_id),
                title: None,
                ..NewChat::default()
            },
        )
        .unwrap()
        .id;
        let runs = Arc::new(Runs::new());

        let config = crate::profile::active(&conn).unwrap().unwrap().config;
        let axis = config.work_kinds[0].axes[0].key.clone();

        let run_id = record(&conn, &chat_id, "running");
        let mut run = get(&conn, &run_id).unwrap().unwrap();
        run.task = Some(format!("score:{chat_id}"));
        runs.insert(run_id, chat_id.clone(), Arc::new(|| {}), run.task.clone());

        let collector: Arc<Collector> = Arc::new(Collector::default());
        let sink: Arc<dyn Sink> = collector.clone();
        let source = Arc::new(Mutex::new(Script(
            vec![Event::Finished {
                body: format!("It holds up.\n\n```json\n{{\"axes\": {{\"{axis}\": 8}}}}\n```"),
                cost_usd: None,
                duration_ms: None,
            }]
            .into_iter(),
        )));

        pump(&runs, &sink, &run, &source, || Connection::open(&path).ok());

        let transcript = super::super::transcript(&conn, &chat_id).unwrap().unwrap();
        let answer = transcript
            .messages
            .iter()
            .find(|message| message.role == super::super::ASSISTANT)
            .expect("the run must leave an answer");

        let proposal = answer
            .meta
            .get("proposal")
            .expect("a scoring action must arrive with its proposal read");
        assert_eq!(proposal.get("kind").and_then(|k| k.as_str()), Some("score"));
        assert_eq!(
            proposal
                .get("axes")
                .and_then(|axes| axes.get(&axis))
                .and_then(serde_json::Value::as_f64),
            Some(8.0)
        );
        drop(dir);
    }

    /// An action that produces a version attaches a version proposal in
    /// its role: the whole answer, offered as a critique beside the text.
    #[test]
    fn a_version_producing_task_attaches_a_version_proposal() {
        let (dir, path, conn, profile_id) = on_disk();
        let work_id = crate::work::create(
            &conn,
            &profile_id,
            crate::work::NewWork {
                kind: "song".into(),
                title: "Judged".into(),
                ..crate::work::NewWork::default()
            },
        )
        .unwrap()
        .id;
        let chat_id = super::super::create(
            &conn,
            &profile_id,
            NewChat {
                work_id: Some(work_id),
                title: None,
                action: Some("critique".into()),
                ..NewChat::default()
            },
        )
        .unwrap()
        .id;
        let runs = Arc::new(Runs::new());

        let run_id = record(&conn, &chat_id, "running");
        let mut run = get(&conn, &run_id).unwrap().unwrap();
        run.task = Some(format!("critique:{chat_id}"));
        runs.insert(run_id, chat_id.clone(), Arc::new(|| {}), run.task.clone());

        let collector: Arc<Collector> = Arc::new(Collector::default());
        let sink: Arc<dyn Sink> = collector.clone();
        let source = Arc::new(Mutex::new(Script(
            vec![Event::Finished {
                body: "## CRITIQUE

The second verse is the weak one."
                    .into(),
                cost_usd: None,
                duration_ms: None,
            }]
            .into_iter(),
        )));

        pump(&runs, &sink, &run, &source, || Connection::open(&path).ok());

        let transcript = super::super::transcript(&conn, &chat_id).unwrap().unwrap();
        let answer = transcript
            .messages
            .iter()
            .find(|message| message.role == super::super::ASSISTANT)
            .unwrap();
        let proposal = answer.meta.get("proposal").expect("a version is proposed");
        assert_eq!(proposal["kind"], "version");
        assert_eq!(proposal["role"], "critique");
        drop(dir);
    }

    /// A window that hears "finished" asks which tasks are still going; the
    /// finished one must not be among them by then, or its button keeps
    /// spinning over the answer it already has.
    #[test]
    fn a_task_is_off_the_list_by_the_time_its_end_is_heard() {
        struct Asker {
            runs: Arc<Runs>,
            key: String,
            heard: Mutex<Vec<bool>>,
        }
        impl Sink for Asker {
            fn emit(&self, emission: &Emission) {
                if matches!(emission.event, Event::Finished { .. }) {
                    self.heard
                        .lock()
                        .unwrap()
                        .push(self.runs.task_running(&self.key));
                }
            }
        }

        let (dir, path, conn, profile_id) = on_disk();
        let chat_id = chat(&conn, &profile_id);
        let runs = Arc::new(Runs::new());
        let run_id = record(&conn, &chat_id, "running");
        let mut run = get(&conn, &run_id).unwrap().unwrap();
        run.task = Some("critique:w1".into());
        runs.insert(run_id, chat_id.clone(), Arc::new(|| {}), run.task.clone());

        let asker = Arc::new(Asker {
            runs: Arc::clone(&runs),
            key: "critique:w1".into(),
            heard: Mutex::new(Vec::new()),
        });
        let sink: Arc<dyn Sink> = asker.clone();
        let source = Arc::new(Mutex::new(Script(
            vec![Event::Finished {
                body: "done".into(),
                cost_usd: None,
                duration_ms: None,
            }]
            .into_iter(),
        )));

        pump(&runs, &sink, &run, &source, || Connection::open(&path).ok());

        assert_eq!(*asker.heard.lock().unwrap(), vec![false]);
        drop(dir);
    }

    /// A screenshot's answer is read into a comment on the channel its key
    /// names and the work its chat is on — never a channel the answer names.
    #[test]
    fn a_screenshot_task_proposes_a_comment_on_the_pasted_channel() {
        let (dir, path, conn, profile_id) = on_disk();
        let chat_id = super::super::create(
            &conn,
            &profile_id,
            NewChat {
                action: Some("read-comment".into()),
                ..NewChat::default()
            },
        )
        .unwrap()
        .id;
        let runs = Arc::new(Runs::new());

        let run_id = record(&conn, &chat_id, "running");
        let mut run = get(&conn, &run_id).unwrap().unwrap();
        run.task = Some(crate::assistant::task::screenshot_key(
            "read-comment",
            "second: live",
            "shot-1",
        ));
        runs.insert(run_id, chat_id.clone(), Arc::new(|| {}), run.task.clone());

        let collector: Arc<Collector> = Arc::new(Collector::default());
        let sink: Arc<dyn Sink> = collector.clone();
        let source = Arc::new(Mutex::new(Script(
            vec![Event::Finished {
                body: "One comment, from anna.\n\n```json\n{\"author\": \"anna\", \"text\": \"loved the bridge\", \"day\": \"2026-09-01\", \"channel\": \"somewhere else\"}\n```".into(),
                cost_usd: None,
                duration_ms: None,
            }]
            .into_iter(),
        )));

        pump(&runs, &sink, &run, &source, || Connection::open(&path).ok());

        let transcript = super::super::transcript(&conn, &chat_id).unwrap().unwrap();
        let answer = transcript
            .messages
            .iter()
            .find(|message| message.role == super::super::ASSISTANT)
            .unwrap();
        let proposal = answer.meta.get("proposal").expect("a comment is proposed");
        assert_eq!(proposal["kind"], "comment");
        assert_eq!(
            proposal["channel"], "second: live",
            "the channel is the paste's, not the answer's"
        );
        assert_eq!(proposal["body"], "loved the bridge");
        assert_eq!(proposal["author"], "anna");
        assert_eq!(
            proposal["commentedOn"]
                .as_str()
                .or(proposal["commented_on"].as_str()),
            Some("2026-09-01")
        );
        drop(dir);
    }

    /// A screenshot whose answer holds no comment says so on the message,
    /// rather than proposing nothing in silence.
    #[test]
    fn an_unreadable_screenshot_is_refused_aloud() {
        let (dir, path, conn, profile_id) = on_disk();
        let chat_id = chat(&conn, &profile_id);
        let runs = Arc::new(Runs::new());

        let run_id = record(&conn, &chat_id, "running");
        let mut run = get(&conn, &run_id).unwrap().unwrap();
        run.task = Some(crate::assistant::task::screenshot_key(
            "read-comment",
            "main",
            "shot-2",
        ));
        runs.insert(run_id, chat_id.clone(), Arc::new(|| {}), run.task.clone());

        let collector: Arc<Collector> = Arc::new(Collector::default());
        let sink: Arc<dyn Sink> = collector.clone();
        let source = Arc::new(Mutex::new(Script(
            vec![Event::Finished {
                body: "The picture is too blurry to read.".into(),
                cost_usd: None,
                duration_ms: None,
            }]
            .into_iter(),
        )));

        pump(&runs, &sink, &run, &source, || Connection::open(&path).ok());

        let transcript = super::super::transcript(&conn, &chat_id).unwrap().unwrap();
        let answer = transcript
            .messages
            .iter()
            .find(|message| message.role == super::super::ASSISTANT)
            .unwrap();
        assert!(answer.meta.get("proposal").is_none());
        assert!(
            answer.meta.contains_key("proposal_refused"),
            "meta: {:?}",
            answer.meta
        );
        drop(dir);
    }

    /// A reply task's answer is proposed as the reply to the comment its key
    /// names.
    #[test]
    fn a_reply_task_proposes_a_reply_to_its_comment() {
        let (dir, path, conn, profile_id) = on_disk();
        let chat_id = chat(&conn, &profile_id);
        let runs = Arc::new(Runs::new());

        let run_id = record(&conn, &chat_id, "running");
        let mut run = get(&conn, &run_id).unwrap().unwrap();
        run.task = Some(crate::assistant::task::comment_key(
            "reply-to-comment",
            "c-42",
        ));
        runs.insert(run_id, chat_id.clone(), Arc::new(|| {}), run.task.clone());

        let collector: Arc<Collector> = Arc::new(Collector::default());
        let sink: Arc<dyn Sink> = collector.clone();
        let source = Arc::new(Mutex::new(Script(
            vec![Event::Finished {
                body: "Thank you — the bridge was the last thing written.".into(),
                cost_usd: None,
                duration_ms: None,
            }]
            .into_iter(),
        )));

        pump(&runs, &sink, &run, &source, || Connection::open(&path).ok());

        let transcript = super::super::transcript(&conn, &chat_id).unwrap().unwrap();
        let answer = transcript
            .messages
            .iter()
            .find(|message| message.role == super::super::ASSISTANT)
            .unwrap();
        let proposal = answer.meta.get("proposal").expect("a reply is proposed");
        assert_eq!(proposal["kind"], "reply");
        assert_eq!(
            proposal["commentId"]
                .as_str()
                .or(proposal["comment_id"].as_str()),
            Some("c-42")
        );
        drop(dir);
    }

    /// A style task's answer is proposed as the description of the brick its
    /// key names - kept later with one button, like a reply.
    /// A card's gathering answers with a block, and the facts it names land
    /// on the card the task was started on, with no source of their own - a
    /// card's note is not a work (ADR 0043).
    #[test]
    fn a_card_task_proposes_the_facts_of_its_block_onto_that_card() {
        let (dir, path, conn, profile_id) = on_disk();
        let card = crate::fixtures::card(&conn, &profile_id, "character", "Wren");
        let chat_id = chat(&conn, &profile_id);
        let runs = Arc::new(Runs::new());

        let run_id = record(&conn, &chat_id, "running");
        let mut run = get(&conn, &run_id).unwrap().unwrap();
        run.task = Some(crate::assistant::task::card_key("gather-card", &card.id));
        runs.insert(run_id, chat_id.clone(), Arc::new(|| {}), run.task.clone());

        let collector: Arc<Collector> = Arc::new(Collector::default());
        let sink: Arc<dyn Sink> = collector.clone();
        let body = "Two facts.\n\n```json\n{ \"facts\": [\n  { \"section\": \"looks\", \"text\": \"Freckles.\" },\n  { \"section\": \"nowhere\", \"text\": \"x\" }\n] }\n```";
        let source = Arc::new(Mutex::new(Script(
            vec![Event::Finished {
                body: body.into(),
                cost_usd: None,
                duration_ms: None,
            }]
            .into_iter(),
        )));

        pump(&runs, &sink, &run, &source, || Connection::open(&path).ok());

        let transcript = super::super::transcript(&conn, &chat_id).unwrap().unwrap();
        let answer = transcript
            .messages
            .iter()
            .find(|message| message.role == super::super::ASSISTANT)
            .unwrap();
        let proposal: crate::assistant::proposal::Proposal = serde_json::from_value(
            answer
                .meta
                .get("proposal")
                .expect("facts are proposed")
                .clone(),
        )
        .unwrap();
        let crate::assistant::proposal::Proposal::Canon { package } = proposal else {
            panic!("not a proposal for the canon");
        };
        assert_eq!(package.facts.len(), 1);
        assert_eq!(package.facts[0].card.as_deref(), Some(card.id.as_str()));
        assert_eq!(package.facts[0].source, None);
        assert_eq!(package.dropped.len(), 1);
        drop(dir);
    }

    #[test]
    fn a_style_task_proposes_its_answer_as_the_bricks_description() {
        let (dir, path, conn, profile_id) = on_disk();
        let chat_id = chat(&conn, &profile_id);
        let runs = Arc::new(Runs::new());

        let run_id = record(&conn, &chat_id, "running");
        let mut run = get(&conn, &run_id).unwrap().unwrap();
        run.task = Some(crate::assistant::task::style_key("describe-style", "b-7"));
        runs.insert(run_id, chat_id.clone(), Arc::new(|| {}), run.task.clone());

        let collector: Arc<Collector> = Arc::new(Collector::default());
        let sink: Arc<dyn Sink> = collector.clone();
        let source = Arc::new(Mutex::new(Script(
            vec![Event::Finished {
                body: "Low sun, long reflections, teal against amber.".into(),
                cost_usd: None,
                duration_ms: None,
            }]
            .into_iter(),
        )));

        pump(&runs, &sink, &run, &source, || Connection::open(&path).ok());

        let transcript = super::super::transcript(&conn, &chat_id).unwrap().unwrap();
        let answer = transcript
            .messages
            .iter()
            .find(|message| message.role == super::super::ASSISTANT)
            .unwrap();
        let proposal = answer
            .meta
            .get("proposal")
            .expect("a description is proposed");
        assert_eq!(proposal["kind"], "description");
        assert_eq!(
            proposal["styleId"]
                .as_str()
                .or(proposal["style_id"].as_str()),
            Some("b-7")
        );
        drop(dir);
    }

    /// "Explain" answers with bricks for the dictionary: the block is read
    /// against the composition's types and the dictionary as it stands, and
    /// the message carries the package to keep.
    #[test]
    fn a_phrases_task_proposes_bricks_for_the_dictionary() {
        let (dir, path, conn, profile_id) = on_disk();
        let chat_id = chat(&conn, &profile_id);
        let runs = Arc::new(Runs::new());

        let run_id = record(&conn, &chat_id, "running");
        let mut run = get(&conn, &run_id).unwrap().unwrap();
        let asked = [crate::assistant::task::PhraseAsked {
            phrase: "noise guitar bursts".into(),
            count: 3,
        }];
        run.task = Some(crate::assistant::task::phrases_key(
            "explain-phrases",
            "sound",
            &asked,
        ));
        runs.insert(run_id, chat_id.clone(), Arc::new(|| {}), run.task.clone());

        let collector: Arc<Collector> = Arc::new(Collector::default());
        let sink: Arc<dyn Sink> = collector.clone();
        let body = "Nothing left out.\n\n```json\n{\"bricks\": [{\"type\": \"knob\", \"phrase\": \"noise guitar bursts\", \"explanation\": {\"en\": \"Grit.\", \"ru\": \"Грязь.\"}, \"family\": null}, {\"type\": \"image-style\", \"phrase\": \"grain\", \"explanation\": {\"en\": \"Grain.\", \"ru\": \"Зерно.\"}}]}\n```";
        let source = Arc::new(Mutex::new(Script(
            vec![Event::Finished {
                body: body.into(),
                cost_usd: None,
                duration_ms: None,
            }]
            .into_iter(),
        )));

        pump(&runs, &sink, &run, &source, || Connection::open(&path).ok());

        let transcript = super::super::transcript(&conn, &chat_id).unwrap().unwrap();
        let answer = transcript
            .messages
            .iter()
            .find(|message| message.role == super::super::ASSISTANT)
            .unwrap();
        let proposal = answer.meta.get("proposal").expect("bricks are proposed");
        assert_eq!(proposal["kind"], "bricks");
        let bricks = proposal["package"]["bricks"].as_array().unwrap();
        assert_eq!(bricks.len(), 1, "a picture's type is no type of sound");
        assert_eq!(bricks[0]["phrase"], "noise guitar bursts");
        assert_eq!(
            proposal["package"]["dropped"].as_array().map(Vec::len),
            Some(1),
            "what was left out is said"
        );
        drop(dir);
    }

    /// Ideas asked for from a board land on it as soon as the answer comes:
    /// the message carries the proposal and the mark of it applied, and the
    /// board holds them.
    #[test]
    fn a_cover_task_puts_its_ideas_on_the_board_at_once() {
        let (dir, path, conn, profile_id) = on_disk();
        let audio = fixtures::work(&conn, &profile_id, "audio", "Harbour lights — audio");
        let chat_id = super::super::create(
            &conn,
            &profile_id,
            NewChat {
                work_id: Some(audio.id.clone()),
                ..NewChat::default()
            },
        )
        .unwrap()
        .id;
        let runs = Arc::new(Runs::new());
        let run_id = record(&conn, &chat_id, "running");
        let mut run = get(&conn, &run_id).unwrap().unwrap();
        run.task = Some(crate::assistant::task::cover_key("cover-ideas", &audio.id));
        runs.insert(run_id, chat_id.clone(), Arc::new(|| {}), run.task.clone());

        let body = "Two angles.\n\n```json\n{\"ideas\": [\n  {\"angle\": \"close\", \"idea\": \"Огни гавани\", \"scene\": \"a keeper's face lit by the lamp\", \"layout\": \"closeUp\"},\n  {\"angle\": \"far\", \"idea\": \"Один на молу\", \"scene\": \"a small figure at the end of a pier\", \"layout\": \"figure\", \"style\": \"No such style\"}\n]}\n```";
        let collector: Arc<Collector> = Arc::new(Collector::default());
        let sink: Arc<dyn Sink> = collector.clone();
        let source = Arc::new(Mutex::new(Script(
            vec![Event::Finished {
                body: body.into(),
                cost_usd: None,
                duration_ms: None,
            }]
            .into_iter(),
        )));
        pump(&runs, &sink, &run, &source, || Connection::open(&path).ok());

        let transcript = super::super::transcript(&conn, &chat_id).unwrap().unwrap();
        let answer = transcript
            .messages
            .iter()
            .find(|message| message.role == super::super::ASSISTANT)
            .unwrap();
        assert_eq!(answer.meta["proposal"]["kind"], "coverIdeas");
        assert_eq!(answer.meta["proposal"]["dropped"][0]["part"], "style");
        assert_eq!(
            answer.meta["applied"]["ideas"].as_array().map(Vec::len),
            Some(2),
            "the ideas landed and the message says so"
        );
        let board = crate::cover::idea::for_work(&conn, &audio.id).unwrap();
        assert_eq!(board.len(), 2);
        assert!(
            board
                .iter()
                .all(|idea| idea.source == crate::cover::idea::Source::Ai)
        );
        assert_eq!(board[1].concept.bricks.style, None);
        drop(dir);
    }

    /// Variations asked for around a trial land on its board as its
    /// children, whatever the answer says of parents; a brick named by its
    /// phrase is found, one the dictionary lacks is left out and said.
    #[test]
    fn a_lab_task_puts_its_trials_on_the_board_as_children() {
        let (dir, path, conn, profile_id) = on_disk();
        crate::style_set::seed(&conn).unwrap();
        let lab = fixtures::work(&conn, &profile_id, "experiment", "Breaks under guitars");
        let core = crate::actions::trial::create(
            &conn,
            crate::lab::NewTrial {
                work_id: lab.id.clone(),
                series: Some("sweep".into()),
                body: Some("amen break, fuzz bass".into()),
                ..crate::lab::NewTrial::default()
            },
        )
        .unwrap();
        let chat_id = super::super::create(
            &conn,
            &profile_id,
            NewChat {
                work_id: Some(lab.id.clone()),
                ..NewChat::default()
            },
        )
        .unwrap()
        .id;
        let runs = Arc::new(Runs::new());
        let run_id = record(&conn, &chat_id, "running");
        let mut run = get(&conn, &run_id).unwrap().unwrap();
        let request = crate::lab::answer::TrialRequest {
            count: 2,
            series: "around the core".into(),
            around: Some(core.id.clone()),
            fix: false,
        };
        run.task = Some(crate::assistant::task::lab_key(
            "propose-trials",
            &lab.id,
            &request,
        ));
        runs.insert(run_id, chat_id.clone(), Arc::new(|| {}), run.task.clone());

        let body = "Two moves.

```json
{\"trials\": [
  {\"angle\": \"denser\", \"body\": \"amen break, fuzz bass, wall of sound\", \"bricks\": [\"chopped amen break\", \"no such phrase\"], \"parent\": 7},
  {\"angle\": \"slower\", \"body\": \"amen break, fuzz bass, 80 bpm\"}
]}
```";
        let collector: Arc<Collector> = Arc::new(Collector::default());
        let sink: Arc<dyn Sink> = collector.clone();
        let source = Arc::new(Mutex::new(Script(
            vec![Event::Finished {
                body: body.into(),
                cost_usd: None,
                duration_ms: None,
            }]
            .into_iter(),
        )));
        pump(&runs, &sink, &run, &source, || Connection::open(&path).ok());

        let transcript = super::super::transcript(&conn, &chat_id).unwrap().unwrap();
        let answer = transcript
            .messages
            .iter()
            .find(|message| message.role == super::super::ASSISTANT)
            .unwrap();
        assert_eq!(answer.meta["proposal"]["kind"], "trials");
        assert_eq!(answer.meta["proposal"]["dropped"][0]["part"], "brick");
        assert_eq!(
            answer.meta["applied"]["trials"].as_array().map(Vec::len),
            Some(2),
            "the trials landed and the message says so"
        );
        let board = crate::lab::trial::for_work(&conn, &lab.id).unwrap();
        let children: Vec<_> = board
            .iter()
            .filter(|trial| trial.parent_id.as_deref() == Some(core.id.as_str()))
            .collect();
        assert_eq!(children.len(), 2);
        assert!(
            children
                .iter()
                .all(|trial| trial.series == "around the core")
        );
        assert_eq!(children[0].bricks.len(), 1, "the phrase it named is found");
        drop(dir);
    }

    /// An answer whose block cannot be read as ideas says why, under the
    /// answer, and nothing lands.
    #[test]
    fn a_cover_task_without_a_block_says_why() {
        let (dir, path, conn, profile_id) = on_disk();
        let audio = fixtures::work(&conn, &profile_id, "audio", "Harbour lights — audio");
        let chat_id = chat(&conn, &profile_id);
        let runs = Arc::new(Runs::new());
        let run_id = record(&conn, &chat_id, "running");
        let mut run = get(&conn, &run_id).unwrap().unwrap();
        run.task = Some(crate::assistant::task::cover_key("cover-ideas", &audio.id));
        runs.insert(run_id, chat_id.clone(), Arc::new(|| {}), run.task.clone());
        let collector: Arc<Collector> = Arc::new(Collector::default());
        let sink: Arc<dyn Sink> = collector.clone();
        let source = Arc::new(Mutex::new(Script(
            vec![Event::Finished {
                body: "I could not think of anything.".into(),
                cost_usd: None,
                duration_ms: None,
            }]
            .into_iter(),
        )));
        pump(&runs, &sink, &run, &source, || Connection::open(&path).ok());

        let transcript = super::super::transcript(&conn, &chat_id).unwrap().unwrap();
        let answer = transcript
            .messages
            .iter()
            .find(|message| message.role == super::super::ASSISTANT)
            .unwrap();
        assert!(answer.meta.get("proposal").is_none());
        assert!(answer.meta["proposal_refused"].is_string());
        assert!(
            crate::cover::idea::for_work(&conn, &audio.id)
                .unwrap()
                .is_empty()
        );
        drop(dir);
    }

    /// An ordinary action answers in prose, and nothing is proposed.
    #[test]
    fn a_plain_task_attaches_no_proposal() {
        let (dir, path, conn, profile_id) = on_disk();
        let chat_id = chat(&conn, &profile_id);
        let runs = Arc::new(Runs::new());

        let run_id = record(&conn, &chat_id, "running");
        let mut run = get(&conn, &run_id).unwrap().unwrap();
        // `polish` answers in prose; `critique` has produced a version since
        // v0.61 and is covered below.
        run.task = Some(format!("polish:{chat_id}"));
        runs.insert(run_id, chat_id.clone(), Arc::new(|| {}), run.task.clone());

        let collector: Arc<Collector> = Arc::new(Collector::default());
        let sink: Arc<dyn Sink> = collector.clone();
        let source = Arc::new(Mutex::new(Script(
            vec![Event::Finished {
                body: "The second verse is the weak one.".into(),
                cost_usd: None,
                duration_ms: None,
            }]
            .into_iter(),
        )));

        pump(&runs, &sink, &run, &source, || Connection::open(&path).ok());

        let transcript = super::super::transcript(&conn, &chat_id).unwrap().unwrap();
        let answer = transcript
            .messages
            .iter()
            .find(|message| message.role == super::super::ASSISTANT)
            .unwrap();

        assert!(answer.meta.get("proposal").is_none());
        drop(dir);
    }

    #[test]
    fn a_task_already_going_is_refused_a_second_time() {
        let (conn, profile_id) = fixtures::workspace();
        let chat_id = chat(&conn, &profile_id);
        let runs = Arc::new(Runs::new());

        runs.insert(
            "live".into(),
            chat_id.clone(),
            Arc::new(|| {}),
            Some("critique:w1".into()),
        );

        let Err(refused) = start(
            &conn,
            &settings::AssistantSettings::default(),
            &runs,
            &chat_id,
            "again",
            None,
            Asked::Task("critique:w1".into()),
            &[],
        ) else {
            panic!("the same task must not run twice at once");
        };

        assert!(
            matches!(refused, Error::AlreadyRunning),
            "a second click is told to wait, not sent to check the install: {refused:?}"
        );
        // Refused before anything was written: a duplicate must not leave a
        // question in the transcript that no run will ever answer.
        let asked: i64 = conn
            .query_row("SELECT count(*) FROM chat_message", [], |row| row.get(0))
            .unwrap();
        assert_eq!(asked, 0);
    }

    #[test]
    fn the_duplicate_check_is_by_task_not_by_chat_or_work() {
        let (conn, profile_id) = fixtures::workspace();
        let chat_id = chat(&conn, &profile_id);
        let runs = Arc::new(Runs::new());

        runs.insert(
            "live".into(),
            chat_id,
            Arc::new(|| {}),
            Some("critique:w1".into()),
        );

        assert!(runs.task_running("critique:w1"));
        assert!(
            !runs.task_running("critique:w2"),
            "the same action on another work is not the same task"
        );
        assert!(
            !runs.task_running("score:w1"),
            "another action on the same work is not the same task"
        );
    }

    #[test]
    fn a_finished_task_frees_its_key() {
        let runs = Arc::new(Runs::new());
        runs.insert(
            "live".into(),
            "chat".into(),
            Arc::new(|| {}),
            Some("critique:w1".into()),
        );

        runs.remove("live");

        assert!(
            !runs.task_running("critique:w1"),
            "a key held past the run would lock the button forever"
        );
        assert!(runs.active_tasks().is_empty());
    }

    #[test]
    fn typed_prompts_never_count_as_duplicates_of_each_other() {
        let (conn, profile_id) = fixtures::workspace();
        let chat_id = chat(&conn, &profile_id);
        let runs = Arc::new(Runs::new());

        runs.insert("live".into(), chat_id.clone(), Arc::new(|| {}), None);
        runs.insert("other".into(), chat_id, Arc::new(|| {}), None);

        assert!(runs.active_tasks().is_empty());
        let _ = conn;
    }

    #[test]
    fn active_tasks_lists_each_key_once() {
        let runs = Arc::new(Runs::new());
        runs.insert(
            "a".into(),
            "chat".into(),
            Arc::new(|| {}),
            Some("score:w1".into()),
        );
        runs.insert(
            "b".into(),
            "chat".into(),
            Arc::new(|| {}),
            Some("critique:w1".into()),
        );
        runs.insert("c".into(), "chat".into(), Arc::new(|| {}), None);

        assert_eq!(runs.active_tasks(), vec!["critique:w1", "score:w1"]);
    }

    /// A run that never started answered nothing, so the question stands.
    #[test]
    fn a_refused_run_leaves_the_question_standing() {
        let (conn, profile_id) = fixtures::workspace();
        let chat_id = chat(&conn, &profile_id);
        let runs = Arc::new(Runs::new());
        super::super::mark_waiting(&conn, &chat_id).unwrap();

        // The limit refuses this before any process is spawned, which is all
        // this test needs: clearing happens before that check is reached.
        for index in 0..DEFAULT_PARALLEL_RUNS {
            runs.insert(
                format!("run-{index}"),
                chat_id.clone(),
                Arc::new(|| {}),
                None,
            );
        }
        let _ = start(
            &conn,
            &settings::AssistantSettings::default(),
            &runs,
            &chat_id,
            "here is your answer",
            None,
            Asked::Typed,
            &[],
        );

        assert!(
            super::super::get(&conn, &chat_id)
                .unwrap()
                .unwrap()
                .waiting_since
                .is_some(),
            "a refused run answered nothing, so the question stands"
        );
    }

    #[test]
    fn starting_a_run_in_a_chat_that_is_gone_touches_nothing() {
        let (conn, _) = fixtures::workspace();
        let runs = Arc::new(Runs::new());

        assert!(matches!(
            start(
                &conn,
                &settings::AssistantSettings::default(),
                &runs,
                "no-such-chat",
                "hello",
                None,
                Asked::Typed,
                &[],
            ),
            Err(Error::NotFound { .. })
        ));
        assert_eq!(runs.active(), 0);
    }

    #[test]
    fn cancelling_reaches_the_process_while_the_reader_is_still_blocked() {
        // The defect this guards against was found live, not here: the kill
        // used to live on the stream, so cancelling had to take the lock the
        // reading loop holds while it waits for the next line — which is the
        // whole time a run is going. Cancellation blocked until the CLI
        // finished by itself, and a run cancelled after two seconds went on to
        // write for another minute.
        //
        // What is asserted is the thing that was broken: the stop reaches the
        // process while the reader is inside `next_event`, not after it.
        let (conn, profile_id) = fixtures::workspace();
        let chat_id = chat(&conn, &profile_id);
        let runs = Arc::new(Runs::new());
        let run_id = record(&conn, &chat_id, "running");
        let run = get(&conn, &run_id).unwrap().unwrap();

        /// A source that stays inside `next_event` until it is stopped, the way
        /// a CLI that is thinking keeps the reader waiting on a line.
        struct Blocking {
            stopped: Arc<std::sync::atomic::AtomicBool>,
            reading: Arc<std::sync::atomic::AtomicBool>,
        }

        impl Source for Blocking {
            fn next_event(&mut self) -> Option<Event> {
                self.reading
                    .store(true, std::sync::atomic::Ordering::SeqCst);
                while !self.stopped.load(std::sync::atomic::Ordering::SeqCst) {
                    std::thread::sleep(std::time::Duration::from_millis(2));
                }
                None
            }
        }

        let stopped = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let reading = Arc::new(std::sync::atomic::AtomicBool::new(false));

        let by_cancel = Arc::clone(&stopped);
        runs.insert(
            run_id.clone(),
            chat_id,
            Arc::new(move || {
                by_cancel.store(true, std::sync::atomic::Ordering::SeqCst);
            }),
            None,
        );

        let source = Arc::new(Mutex::new(Blocking {
            stopped: Arc::clone(&stopped),
            reading: Arc::clone(&reading),
        }));
        let pumping = {
            let runs = Arc::clone(&runs);
            let source = Arc::clone(&source);
            std::thread::spawn(move || {
                let sink: Arc<dyn Sink> = Arc::new(Silent);
                pump(&runs, &sink, &run, &source, || None);
            })
        };

        // Wait until the reader is genuinely inside `next_event`, so the
        // cancellation below happens against a blocked reader rather than
        // before the loop has started.
        let entered = std::time::Instant::now();
        while !reading.load(std::sync::atomic::Ordering::SeqCst) {
            assert!(
                entered.elapsed() < std::time::Duration::from_secs(5),
                "the reading loop never started"
            );
            std::thread::sleep(std::time::Duration::from_millis(2));
        }

        // Cancelled on a thread of its own with a deadline, because the way
        // this failed was a wait with no end: asserting on elapsed time after
        // the call would never be reached.
        let cancelling = {
            let runs = Arc::clone(&runs);
            let run_id = run_id.clone();
            std::thread::spawn(move || runs.cancel(&run_id))
        };

        let deadline = std::time::Instant::now();
        while !cancelling.is_finished() {
            assert!(
                deadline.elapsed() < std::time::Duration::from_secs(5),
                "cancelling never returned — it queued behind the reader"
            );
            std::thread::sleep(std::time::Duration::from_millis(5));
        }

        assert!(cancelling.join().unwrap());
        assert!(
            stopped.load(std::sync::atomic::Ordering::SeqCst),
            "cancelling must reach the process, not just mark the run"
        );

        pumping.join().unwrap();
    }

    /// A sink for tests that only care that the loop finished.
    struct Silent;

    impl Sink for Silent {
        fn emit(&self, _: &Emission) {}
    }

    #[test]
    fn closing_the_application_stops_every_run_it_was_carrying() {
        // Runs are separate processes and outlive the window unless stopped —
        // measured: three runs killed with the window were still working
        // afterwards, spending tokens on answers nothing would read.
        let runs = Arc::new(Runs::new());
        let stopped = Arc::new(std::sync::atomic::AtomicUsize::new(0));

        for index in 0..3 {
            let counted = Arc::clone(&stopped);
            runs.insert(
                format!("run-{index}"),
                format!("chat-{index}"),
                Arc::new(move || {
                    counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                }),
                None,
            );
        }

        assert_eq!(runs.stop_all(), 3);
        assert_eq!(stopped.load(std::sync::atomic::Ordering::SeqCst), 3);
    }

    #[test]
    fn closing_with_nothing_running_stops_nothing() {
        assert_eq!(Runs::new().stop_all(), 0);
    }

    #[test]
    fn cancelling_something_that_is_not_running_is_not_an_error() {
        let runs = Arc::new(Runs::new());

        assert!(!runs.cancel("nothing"));
    }

    #[test]
    fn an_empty_registry_carries_nothing() {
        let runs = Runs::new();

        assert_eq!(runs.active(), 0);
        assert!(runs.active_chats().is_empty());
    }

    /// The window's count of what is going follows the registry (v0.107):
    /// a run coming and going is said, and the hook can already read the
    /// count it was told about - it is called with the registry's lock let go.
    #[test]
    fn the_registry_says_when_a_run_comes_and_goes() {
        let runs = Arc::new(Runs::new());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let (reader, record) = (Arc::downgrade(&runs), Arc::clone(&seen));
        runs.watch(Arc::new(move || {
            let active = reader.upgrade().map_or(usize::MAX, |runs| runs.active());
            record.lock().unwrap().push(active);
        }));

        runs.insert("r1".into(), "c1".into(), Arc::new(|| {}), None);
        runs.insert("r2".into(), "c2".into(), Arc::new(|| {}), None);
        runs.remove("r1");
        runs.remove("r1");

        assert_eq!(
            *seen.lock().unwrap(),
            vec![1, 2, 1],
            "each change once, with the count after it; a second removal is no change"
        );
    }

    /// Run `body` as the answer of a task under `key` in a chat on `work_id`,
    /// and give back the answer as the chat stored it.
    fn answered(
        path: &std::path::Path,
        conn: &Connection,
        profile_id: &str,
        work_id: &str,
        key: String,
        body: &str,
    ) -> super::super::Message {
        let chat_id = super::super::create(
            conn,
            profile_id,
            NewChat {
                work_id: Some(work_id.to_owned()),
                ..NewChat::default()
            },
        )
        .unwrap()
        .id;
        let runs = Arc::new(Runs::new());
        let run_id = record(conn, &chat_id, "running");
        let mut run = get(conn, &run_id).unwrap().unwrap();
        run.task = Some(key);
        runs.insert(run_id, chat_id.clone(), Arc::new(|| {}), run.task.clone());
        let collector: Arc<Collector> = Arc::new(Collector::default());
        let sink: Arc<dyn Sink> = collector.clone();
        let source = Arc::new(Mutex::new(Script(
            vec![Event::Finished {
                body: body.into(),
                cost_usd: None,
                duration_ms: None,
            }]
            .into_iter(),
        )));
        let path = path.to_path_buf();
        pump(&runs, &sink, &run, &source, || Connection::open(&path).ok());
        let transcript = super::super::transcript(conn, &chat_id).unwrap().unwrap();
        transcript
            .messages
            .into_iter()
            .find(|message| message.role == super::super::ASSISTANT)
            .unwrap()
    }

    /// Cards asked for from a board land on it at once (ADR 0065): a kind or
    /// a field the board does not have is left out and said, the directions
    /// the answer offers are kept with it, and a card says it was worked out
    /// from the person's own only when the task asked for that.
    #[test]
    fn a_board_task_puts_its_cards_on_the_board_at_once() {
        let (dir, path, conn, profile_id) = on_disk();
        let song = fixtures::song(&conn, &profile_id, "Harbour lights");
        let body = "Three ways.\n\n```json\n{\"cards\": [\n  {\"source\": \"refined\", \"topic\": \"Sea\", \"fields\": {\"line\": \"A keeper counts the ships\", \"image\": \"the lamp\", \"mood\": \"grey\"}},\n  {\"kind\": \"poem\", \"fields\": {\"line\": \"x\"}},\n  {\"line\": \"A boat repainted every spring\", \"ending\": \"it sinks\"}\n],\n\"directions\": [\"the sea as a border\", \"old maps\"]}\n```";
        let answer = answered(
            &path,
            &conn,
            &profile_id,
            &song.id,
            crate::assistant::task::board_key("scenarios", &song.id, "scenarios", false),
            body,
        );
        assert_eq!(answer.meta["proposal"]["kind"], "cards");
        assert_eq!(
            answer.meta["applied"]["board_cards"]
                .as_array()
                .map(Vec::len),
            Some(2),
            "the cards landed and the message says so"
        );
        let board = crate::board::for_board(&conn, &song.id, "scenarios").unwrap();
        assert_eq!(board.len(), 2);
        assert!(
            board
                .iter()
                .all(|card| card.source == crate::board::Source::Ai),
            "nothing was asked to be worked out"
        );
        assert_eq!(board[0].topic, "Sea");
        assert_eq!(board[0].fields.get("mood"), None);
        assert_eq!(
            crate::board::directions(&conn, &song.id, "scenarios").unwrap(),
            ["the sea as a border", "old maps"]
        );
        let parts: Vec<&str> = answer.meta["proposal"]["dropped"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|one| one["part"].as_str())
            .collect();
        assert_eq!(parts, ["field", "kind"]);
        drop(dir);
    }

    #[test]
    fn the_pages_of_a_chat_are_those_every_turn_of_it_opened() {
        let (dir, _path, conn, profile_id) = on_disk();
        let chat_id = chat(&conn, &profile_id);
        let page = |url: &str| Event::Tool {
            name: "WebFetch".into(),
            detail: url.into(),
        };
        let first = record(&conn, &chat_id, "done");
        store_events(
            &conn,
            &first,
            &[
                page("https://example.org/a"),
                Event::Tool {
                    name: "WebSearch".into(),
                    detail: "old maps".into(),
                },
                page("https://example.org/a"),
            ],
        )
        .unwrap();
        let second = record(&conn, &chat_id, "running");
        store_events(&conn, &second, &[page("https://example.org/b")]).unwrap();
        assert_eq!(
            pages_opened(&conn, &chat_id).unwrap(),
            ["https://example.org/a", "https://example.org/b"]
        );

        // A run stored before addresses were kept says nothing of its pages.
        store_events(&conn, &second, &[page("")]).unwrap();
        assert_eq!(pages_opened(&conn, &chat_id), None);
        drop(dir);
    }

    /// "Refine" proposes; it does not write: the idea for its field and the
    /// brief set straight, as a package for the work, its brief written from
    /// the brief it refines (ADR 0055) - waiting for the person to apply it.
    #[test]
    fn a_refined_conception_waits_as_a_package_for_the_work() {
        let (dir, path, conn, profile_id) = on_disk();
        let song = fixtures::song(&conn, &profile_id, "Harbour lights");
        let brief = fixtures::version(&conn, &song.id, "brief", "## What it is about\nthe harbour");
        let body = "Here it is.\n\n```json\n{\"idea\": \"Telling a vigil from a habit.\", \"brief\": \"## What it is about\\nA vigil kept long after the ships stopped.\"}\n```";
        let answer = answered(
            &path,
            &conn,
            &profile_id,
            &song.id,
            crate::assistant::task::key("refine", &song.id),
            body,
        );
        let proposal = &answer.meta["proposal"];
        assert_eq!(proposal["kind"], "work");
        assert_eq!(
            proposal["fields"]["premise"],
            "Telling a vigil from a habit."
        );
        assert_eq!(proposal["versions"][0]["role"], "brief");
        assert_eq!(proposal["versions"][0]["from"], json!(brief.id));
        assert!(
            answer.meta.get("applied").is_none(),
            "a refinement waits for the person"
        );
        let work = crate::work::get(&conn, &song.id).unwrap().unwrap();
        assert_eq!(work.meta.get("premise"), None);
        drop(dir);
    }
}
