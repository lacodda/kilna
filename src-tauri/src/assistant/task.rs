//! Profile actions started as tasks rather than as conversation.
//!
//! The panel's own action buttons fill the composer and wait: what is about to
//! be sent — and paid for — is read first. That is right when the panel is
//! already open and the answer is the point. It is wrong for the other way an
//! action is used: from the card, hands on the work, wanting the thing done
//! and not wanting to move.
//!
//! A task is that second way. It renders the profile's template, opens a chat
//! of its own for it, and starts a run — all before returning, so the caller
//! has something to show at once. The chat is always new: dropping a task into
//! whatever conversation happened to be open would bury it in someone else's
//! thread and, worse, hand it that thread's session as context.
//!
//! What a task sends is composed once, by [`compose`], and the preview a card
//! offers is the same call without the chat: the preview and the run cannot
//! part, because there is only one text.

use std::path::{Path, PathBuf};

use rusqlite::Connection;

use crate::error::{Error, Result};
use crate::profile;
use crate::scene;
use crate::work;
use crate::work::version;

use super::prompt::{Context, Produces, PromptTemplate, Scope};

/// A task the caller asked for, before anything was started.
pub struct Prepared {
    /// The chat opened to hold it.
    pub chat_id: String,
    /// The rendered prompt.
    pub prompt: String,
    /// What this task is, for the duplicate check.
    pub key: String,
    /// The chat's name, so the list does not show a task as an untitled chat.
    pub title: String,
    /// Reference files the run may read, by path.
    pub attachments: Vec<PathBuf>,
}

/// What a task would send: the text, the method behind it, its name — read
/// before it is started, or started as it is.
#[derive(Debug, Clone, PartialEq, serde::Serialize, ts_rs::TS)]
pub struct Composed {
    /// The message, exactly as the run receives it.
    pub prompt: String,
    /// Who the profile has answer and the action's method, exactly as the run
    /// is briefed with them.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub method: Option<String>,
    /// What this task is, for the duplicate check.
    pub key: String,
    /// The chat's name.
    pub title: String,
    #[serde(skip)]
    pub attachments: Vec<PathBuf>,
}

/// The `produces` value naming a scoring action.
pub const SCORE: &str = "score";

/// What a skill hands the assistant, read before anything is run (FR-17):
/// its method, which goes as the system instruction, and the shape of the
/// answer it asks for, said with the profile's live vocabulary - the axes
/// with their rubrics, a role's name, the canon's kinds. For a kind of work,
/// since the axes and the roles are a kind's.
#[derive(Debug, Clone, serde::Serialize, ts_rs::TS)]
pub struct SkillPreview {
    /// Who answers in the space and the method, as they reach the model; none
    /// when neither is said.
    pub method: Option<String>,
    /// What is appended to its message so the answer comes back in a shape
    /// kilna reads; none for prose, or for an answer whose shape depends on
    /// what it is started on (a scene, a release, a board).
    pub answer: Option<String>,
    /// The placeholders its message reads.
    pub placeholders: Vec<String>,
}

/// Read a skill as the assistant would be handed it, for a kind of work.
pub fn preview(
    config: &crate::profile::config::ProfileConfig,
    kind: &str,
    action: &PromptTemplate,
) -> SkillPreview {
    let vocabulary = config.vocabulary(kind);
    let answer = match action.produces() {
        Produces::Score => Some(super::proposal::scoring_instruction(config, kind)),
        Produces::Version(role) => {
            let label = vocabulary
                .version_roles
                .iter()
                .find(|r| r.key == role)
                .map(|r| r.label.as_str().to_owned())
                .unwrap_or(role);
            Some(super::proposal::version_instruction(&label))
        }
        Produces::Scenes(change) if scene::kind_has_scenes(config, kind) => Some(
            super::proposal::scenes_instruction(vocabulary, change, None, None),
        ),
        Produces::Canon => Some(crate::canon::proposal::instruction(config)),
        Produces::Words => Some(crate::register::proposal::INSTRUCTION.to_owned()),
        Produces::Conception => config.conception(kind).map(|conception| {
            let idea = conception.idea.as_deref().and_then(|key| {
                config
                    .work_meta_fields
                    .iter()
                    .find(|field| field.key == key)
                    .map(|field| field.label.as_str().to_lowercase())
            });
            let brief = vocabulary
                .version_roles
                .iter()
                .find(|role| role.key == conception.brief)
                .map_or_else(
                    || "brief".to_owned(),
                    |role| role.label.as_str().to_lowercase(),
                );
            super::proposal::conception_instruction(idea.as_deref(), &brief)
        }),
        _ => None,
    };
    SkillPreview {
        method: config.brief(Some(action)),
        answer: answer.map(|text| text.trim().to_owned()),
        placeholders: action.placeholders(),
    }
}

/// What a question typed in the panel is answered with, as a profile's draft
/// says it (v1.39): who answers, and the methods it has at hand.
#[derive(Debug, Clone, serde::Serialize, ts_rs::TS)]
pub struct QuestionPreview {
    pub persona: Option<String>,
    /// A line for each: its name and when to reach for it.
    pub methods: Vec<String>,
}

/// Read a draft as a question typed in the panel would be handed it.
pub fn preview_question(config: &crate::profile::config::ProfileConfig) -> QuestionPreview {
    QuestionPreview {
        persona: config.brief(None),
        methods: super::skills::lines(config, None),
    }
}

/// An action as a task is started from: one with a message to send. A skill
/// that is only a method is read by an agent, never run as a button (FR-17).
fn sendable(action: &PromptTemplate) -> Result<&PromptTemplate> {
    if action.sends() {
        Ok(action)
    } else {
        Err(Error::refused("task.noMessage").param("action", action.label.as_str()))
    }
}

/// What a task is, as a key: this action, on this work.
///
/// Two clicks on the same button produce the same key; the same action on
/// another work does not. That is the whole rule — the key says what is being
/// done, never which run is doing it.
pub fn key(action: &str, work_id: &str) -> String {
    format!("{action}:{work_id}")
}

/// The key of a scene action: this action, on this work, on this scene.
/// The prompts of scene 2 can be written while scene 1's are still going.
pub fn scene_key(action: &str, work_id: &str, scene_id: &str) -> String {
    format!("{action}:{work_id}:{scene_id}")
}

/// The key of a task about one prompt block of one scene.
///
/// A fourth segment, so two blocks of the same scene run side by side and the
/// same block twice does not: the registry refuses by string equality, and
/// what a person means by "already running" is this block, not this scene.
pub fn block_key(action: &str, work_id: &str, scene_id: &str, block: &str) -> String {
    format!("{action}:{work_id}:{scene_id}:{block}")
}

/// The prompt blocks a kind names, for a refusal that says what was offered.
fn named_blocks(blocks: &[crate::profile::config::SceneBlock]) -> String {
    if blocks.is_empty() {
        return "none".to_owned();
    }
    blocks
        .iter()
        .map(|block| format!("`{}`", block.key))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The block a task key names, if it names one.
pub fn block_of_key(key: &str) -> Option<&str> {
    key.splitn(4, ':').nth(3)
}

/// The scene a task key names, when it names one.
///
/// Reads the third segment only: a key that also names a block has four, and
/// the scene is still the third. Splitting into three would hand back
/// `scene:block` as the scene id and find no scene at all.
pub fn scene_of_key(key: &str) -> Option<&str> {
    key.split(':').nth(2)
}

/// What a task is about, beyond the work.
#[derive(Debug, Clone, Copy, Default)]
pub struct About<'a> {
    /// The version the action is about — the one open on the versions tab.
    /// It is what the template reads and what the answer's proposal will
    /// bind to; without it the action is about the work as it stands.
    pub version_id: Option<&'a str>,
    /// The version standing beside it, for an action about two
    /// (`{version:b}`); without it, the one it follows.
    pub against_id: Option<&'a str>,
    /// The scene a scene action is about.
    pub scene_id: Option<&'a str>,
    /// One prompt block of that scene, when the action is about a single
    /// block rather than the whole scene: regenerating the animation without
    /// touching the still. A key of the kind's `scene_blocks`.
    pub block: Option<&'a str>,
    /// Reference files the run may read: images, documents, anything the
    /// method should look at. Listed in the prompt by path, and the run is
    /// given leave to read their folders.
    pub attachments: &'a [String],
    /// The style bricks the person picked for this run, in order, read by a
    /// template's `{styles}`. Picked at the moment the action is started, not
    /// kept on the work: which parts a picture is built from is the question
    /// being asked (ADR 0031).
    pub style_brick_ids: &'a [String],
    /// The lines a person selected in the text, for an action about a
    /// selection (`{selection}`).
    pub selection: Option<&'a str>,
    /// The person's day, for `{week}`.
    pub today: Option<&'a str>,
}

/// Compose `action` of the active profile against `work_id`: the prompt as
/// it will be sent, the method as it will be briefed.
///
/// Fails when the profile has no such action, when the action is not for
/// the work's kind, when a scene action has no scene, when a file does not
/// exist, or when the template reads a donor the work does not have: a
/// card offering a button the profile dropped is a card that has to be told,
/// not one that should quietly send an empty prompt.
pub fn compose(
    conn: &Connection,
    work_id: &str,
    action: &str,
    about: About<'_>,
) -> Result<Composed> {
    Ok(compose_with_pair(conn, work_id, action, about)?.0)
}

/// [`compose`], and for an action that compares two versions, which two it
/// came to: the open one and the one beside it, by id.
fn compose_with_pair(
    conn: &Connection,
    work_id: &str,
    action: &str,
    about: About<'_>,
) -> Result<(Composed, Option<(String, String)>)> {
    let profile = profile::active(conn)?.ok_or_else(|| Error::refused("profile.noneActive"))?;

    let template = profile
        .config
        .prompts
        .iter()
        .find(|prompt| prompt.key == action)
        .ok_or_else(|| Error::not_found("prompt", action))
        .and_then(sendable)?;

    let work = work::get(conn, work_id)?.ok_or_else(|| Error::not_found("work", work_id))?;
    if !profile.config.offers(template, &work.kind) {
        return Err(Error::refused("task.wrongKindForAction")
            .param("action", template.label.as_str())
            .param("kind", work.kind.clone()));
    }
    // Checked here rather than left to the render: a version of another work
    // must be refused before a chat is opened for it.
    if let Some(id) = about.version_id {
        let found = version::get(conn, id)?.ok_or_else(|| Error::not_found("version", id))?;
        if found.work_id != work.id {
            return Err(Error::refused("link.versionNotOfSource")
                .param("version", id)
                .param("title", work.title.clone()));
        }
    }
    // An action about a selection is nothing without one: its prompt would
    // read an empty `{selection}`.
    if template.scope() == Scope::Selection
        && about.selection.map(str::trim).is_none_or(str::is_empty)
    {
        return Err(Error::refused("task.needsSelection").param("action", template.label.as_str()));
    }
    let scene = match (template.scope(), about.scene_id) {
        (Scope::Scene, None) => {
            return Err(Error::refused("task.needsScene").param("action", template.label.as_str()));
        }
        (Scope::Scene, Some(id)) => {
            let found = scene::get(conn, id)?.ok_or_else(|| Error::not_found("scene", id))?;
            if found.work_id != work.id {
                return Err(Error::refused("prompt.sceneNotOfWork")
                    .param("scene", id)
                    .param("title", work.title.clone()));
            }
            Some(found)
        }
        // A work action started with a scene in hand is about the work: the
        // scene is not read, and the key does not name it. So is an action
        // about selected lines, or about two versions: they are the work's.
        (Scope::Work | Scope::Selection | Scope::Compare, _) => None,
        // Composed by `compose_for_card`, against a card of the canon.
        (Scope::Canon, _) => {
            return Err(
                Error::refused("task.isCanonAction").param("action", template.label.as_str())
            );
        }
        // A style action is not about a work at all — it is composed by
        // `compose_for_style` against a brick of the dictionary. Reaching
        // here means a caller aimed one at a card, which is a mistake worth
        // naming rather than a prompt worth sending.
        (Scope::Style, _) => {
            return Err(
                Error::refused("task.isStyleAction").param("action", template.label.as_str())
            );
        }
        // Composed by `compose_for_comment` or `compose_for_screenshot`.
        (Scope::Comment, _) => {
            return Err(
                Error::refused("task.isCommentAction").param("action", template.label.as_str())
            );
        }
        // Composed by `compose_for_release`, against one release.
        (Scope::Release, _) => {
            return Err(
                Error::refused("task.isReleaseAction").param("action", template.label.as_str())
            );
        }
        // Composed by `compose_for_cover`, against the board of ideas.
        (Scope::Cover, _) => {
            return Err(
                Error::refused("task.isCoverAction").param("action", template.label.as_str())
            );
        }
        // Composed by `compose_for_phrases`, against phrases a text says.
        (Scope::Phrases, _) => {
            return Err(
                Error::refused("task.isPhrasesAction").param("action", template.label.as_str())
            );
        }
        // Composed by `compose_for_lab`, against an experiment's board.
        (Scope::Lab, _) => {
            return Err(Error::refused("task.isLabAction").param("action", template.label.as_str()));
        }
        // Composed by `compose_for_board`, against a board of the conception.
        (Scope::Board, _) => {
            return Err(
                Error::refused("task.isBoardAction").param("action", template.label.as_str())
            );
        }
    };

    // One block of that scene, when the action is aimed at one. Refused
    // before a chat is opened: a block the kind does not name would be a
    // task whose answer nothing could apply, and a block without a scene is
    // a block of nothing.
    let vocabulary_for_block = profile.config.vocabulary(&work.kind);
    let block = match (&scene, about.block) {
        (_, None) => None,
        (None, Some(_)) => {
            return Err(
                Error::refused("task.needsSceneForBlock").param("action", template.label.as_str())
            );
        }
        (Some(_), Some(key)) => {
            if !vocabulary_for_block
                .scene_blocks
                .iter()
                .any(|block| block.key == key)
            {
                return Err(Error::refused("task.unknownActionBlock")
                    .param("block", key)
                    .param(
                        "kind",
                        serde_json::to_value(&vocabulary_for_block.label).unwrap_or_default(),
                    )
                    .param("known", named_blocks(&vocabulary_for_block.scene_blocks)));
            }
            Some(key)
        }
    };

    let mut prompt = super::prompt::for_work(
        conn,
        work_id,
        &template.template,
        Context {
            version_id: about.version_id,
            against_id: about.against_id,
            scene_id: scene.as_ref().map(|s| s.id.as_str()),
            style_brick_ids: about.style_brick_ids,
            selection: about.selection,
            today: about.today,
        },
    )?;

    // The author's key goes with every action on the work (v0.146, FR-10
    // 10.1): a critique, a polish, a rewrite all keep the anchors as they are.
    if let Some(block) = super::prompt::protected_block(&profile.config, &work) {
        prompt.push_str(&block);
    }
    // And so do the rules of the form it is written in (v1.40, ADR 0215): a
    // critique that knows a villanelle by its name alone judges by whatever
    // the model remembers of it.
    super::prompt::push_rules(conn, &profile.config, &work, &mut prompt)?;

    // An action that asks for something the application can act on says the
    // shape it needs. Ordinary actions say nothing and get prose.
    let vocabulary = profile.config.vocabulary(&work.kind);
    match template.produces() {
        Produces::Score => prompt.push_str(&super::proposal::scoring_instruction(
            &profile.config,
            &work.kind,
        )),
        Produces::Version(role) => {
            let label = vocabulary
                .version_roles
                .iter()
                .find(|r| r.key == role)
                .map(|r| r.label.as_str().to_owned())
                .unwrap_or(role);
            prompt.push_str(&super::proposal::version_instruction(&label));
        }
        Produces::Scenes(change) => {
            if !scene::kind_has_scenes(&profile.config, &work.kind) {
                return Err(Error::refused("task.actionNoStoryboard")
                    .param("kind", work.kind.clone())
                    .param("action", template.label.as_str()));
            }
            prompt.push_str(&super::proposal::scenes_instruction(
                vocabulary,
                change,
                scene.as_ref().map(|s| s.position),
                block,
            ));
        }
        Produces::Prose => {}
        // Only an action about a comment produces these, and it was refused
        // above; a profile that pairs them with a work does not validate.
        Produces::Comment | Produces::Reply => {
            return Err(Error::refused("task.actionAnswersComment")
                .param("action", template.label.as_str()));
        }
        // The same for an action about a style brick.
        Produces::Description => {
            return Err(
                Error::refused("task.actionAnswersStyle").param("action", template.label.as_str())
            );
        }
        Produces::Canon => prompt.push_str(&crate::canon::proposal::instruction(&profile.config)),
        Produces::Words => prompt.push_str(crate::register::proposal::INSTRUCTION),
        Produces::Properties => {
            prompt.push_str(&super::filing::instruction(conn, &profile.config, &work)?);
        }
        // Only an action about a card describes one, or sums it up.
        Produces::CardPrompt | Produces::CardNote => {
            return Err(
                Error::refused("task.actionAnswersCard").param("action", template.label.as_str())
            );
        }
        // Only an action about a release writes what it goes out under.
        Produces::Release => {
            return Err(Error::refused("task.actionAnswersRelease")
                .param("action", template.label.as_str()));
        }
        // Only an action about a cover's board proposes ideas for it.
        Produces::CoverIdeas => {
            return Err(
                Error::refused("task.actionAnswersCover").param("action", template.label.as_str())
            );
        }
        // Only an action about phrases proposes bricks for them.
        Produces::Bricks => {
            return Err(Error::refused("task.actionAnswersPhrases")
                .param("action", template.label.as_str()));
        }
        // Only an action about an experiment's board proposes trials for it.
        Produces::Trials => {
            return Err(
                Error::refused("task.actionAnswersLab").param("action", template.label.as_str())
            );
        }
        // Only an action about a board of the conception proposes its cards.
        Produces::Cards(_) => {
            return Err(
                Error::refused("task.actionAnswersBoard").param("action", template.label.as_str())
            );
        }
        // The idea and the brief, refined: only for a work prepared on a
        // conception, whose brief the answer rewrites.
        Produces::Conception => {
            let conception = profile.config.require_conception(&work.kind)?;
            let idea = conception.idea.as_deref().and_then(|key| {
                profile
                    .config
                    .work_meta_fields
                    .iter()
                    .find(|field| field.key == key)
                    .map(|field| field.label.as_str().to_lowercase())
            });
            let brief = vocabulary
                .version_roles
                .iter()
                .find(|role| role.key == conception.brief)
                .map_or_else(
                    || "brief".to_owned(),
                    |role| role.label.as_str().to_lowercase(),
                );
            prompt.push_str(&super::proposal::conception_instruction(
                idea.as_deref(),
                &brief,
            ));
        }
    }

    // Reference files: named in the prompt so the run knows they are there
    // and the chat shows what went. A path that is not a file is refused
    // now, not discovered by a run that reports "no such file" ten minutes
    // later.
    let attachments = attachments_of(about.attachments)?;
    if !attachments.is_empty() {
        prompt.push_str("\n\nReference files — read each of them before answering:\n");
        for path in &attachments {
            prompt.push_str(&format!("- {}\n", path.display()));
        }
        let trimmed = prompt.trim_end().len();
        prompt.truncate(trimmed);
    }

    // The instruction that lets the assistant mark its own question. Only
    // tasks carry it: a prompt typed in the panel is read before it is sent,
    // and appending words the person did not write would break that.
    let prompt = super::waiting::instruct(&prompt);

    // Which two, for an action that compares: the name says them, since the
    // next pair of the same work is another question, and the chat keeps them.
    let pair = if template.scope() == Scope::Compare {
        let open = about.version_id.or(work.current_version_id.as_deref());
        let open = open.map(|id| version::get(conn, id)).transpose()?.flatten();
        Some(super::prompt::compared(
            conn,
            &work,
            open.as_ref(),
            about.against_id,
        )?)
    } else {
        None
    };

    // Named on creation rather than left to borrow its first question: a
    // rendered template can open with pages of the work's own text, and a
    // chat list full of lyrics tells nobody which task produced what.
    let title = match (&scene, &pair) {
        (Some(scene), _) => format!("{} · {} · #{}", template.label, work.title, scene.position),
        (None, Some((open, beside))) => format!(
            "{} · {} · v{} / v{}",
            template.label, work.title, open.revision, beside.revision
        ),
        (None, None) => format!("{} · {}", template.label, work.title),
    };
    let key = match (&scene, block) {
        (Some(scene), Some(block)) => block_key(action, work_id, &scene.id, block),
        (Some(scene), None) => scene_key(action, work_id, &scene.id),
        (None, _) => key(action, work_id),
    };

    Ok((
        Composed {
            prompt,
            method: profile.config.brief(Some(template)),
            key,
            title,
            attachments,
        },
        pair.map(|(open, beside)| (open.id, beside.id)),
    ))
}

/// The files as paths, each checked to exist. Repeated paths are listed
/// once.
fn attachments_of(given: &[String]) -> Result<Vec<PathBuf>> {
    let mut paths: Vec<PathBuf> = Vec::new();
    for raw in given {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let path = Path::new(trimmed);
        if !path.is_file() {
            return Err(Error::refused("task.fileMissing").param("path", trimmed));
        }
        if !paths.iter().any(|p| p == path) {
            paths.push(path.to_path_buf());
        }
    }
    Ok(paths)
}

/// Render `action` of the active profile against `work_id` and open a chat for
/// it — [`compose`] with the chat.
pub fn prepare(
    conn: &Connection,
    work_id: &str,
    action: &str,
    about: About<'_>,
) -> Result<Prepared> {
    let (composed, pair) = compose_with_pair(conn, work_id, action, about)?;
    let profile = profile::active(conn)?.ok_or_else(|| Error::refused("profile.noneActive"))?;
    // A comparison is about both of its versions, named or found: what it
    // ends in says so, whoever started it.
    let (open, against_id) = pair.unzip();

    let chat = super::create(
        conn,
        &profile.id,
        super::NewChat {
            work_id: Some(work_id.to_owned()),
            title: Some(composed.title.clone()),
            action: Some(action.to_owned()),
            version_id: open.or_else(|| about.version_id.map(str::to_owned)),
            against_id,
        },
    )?;

    Ok(Prepared {
        chat_id: chat.id,
        prompt: composed.prompt,
        key: composed.key,
        title: composed.title,
        attachments: composed.attachments,
    })
}

/// What a task about a style brick is, as a key: this action, on this brick.
pub fn style_key(action: &str, brick_id: &str) -> String {
    format!("{action}:style:{brick_id}")
}

/// The brick a style task's key names - the other half of [`style_key`].
pub fn style_of_key(key: &str) -> Option<&str> {
    let mut parts = key.splitn(3, ':');
    parts.next()?;
    (parts.next()? == "style").then(|| parts.next()).flatten()
}

/// Compose `action` against a style brick rather than a work.
///
/// A brick is not a work and never will be — it belongs to the workspace, and
/// there is no title, no body and no board to read. So this is its own
/// composer rather than `compose` with the work made optional: the two have
/// almost nothing in common but the action, and threading an absent work
/// through a hundred lines of `for_work` would make both harder to read for
/// the sake of sharing the four that overlap.
///
/// The prompt carries the type's own `hint` — what to describe for a brick of
/// this type — and the author's steer, kept separate and labelled as such.
/// Those two are the whole reason the answer is worth having: without them the
/// model is looking at pictures and guessing which question it is answering.
pub fn compose_for_style(
    conn: &Connection,
    brick_id: &str,
    action: &str,
) -> Result<(Composed, String)> {
    let profile = profile::active(conn)?.ok_or_else(|| Error::refused("profile.noneActive"))?;
    let template = profile
        .config
        .prompts
        .iter()
        .find(|prompt| prompt.key == action)
        .ok_or_else(|| Error::not_found("prompt", action))
        .and_then(sendable)?;

    let brick = crate::style_brick::get(conn, brick_id)?
        .ok_or_else(|| Error::not_found("style", brick_id))?;
    let kind = profile.config.style_type(&brick.type_key);

    let mut prompt = String::new();
    prompt.push_str(&format!(
        "The style brick is “{}”, of the type {}.\n\n",
        brick.name,
        kind.map_or(brick.type_key.clone(), |k| k.label.as_str().to_owned())
    ));
    if let Some(hint) = kind.and_then(|k| k.hint.as_ref()) {
        prompt.push_str(&format!(
            "What to describe for this type:\n{}\n\n",
            hint.as_str()
        ));
    }
    // Where the type has a standard, the answer is held to it: said after the
    // question, since it is how the answer is laid out (v1.7).
    if let Some(standard) = crate::style_standard::of(&brick.type_key) {
        prompt.push_str(&format!(
            "How a description of this type is written - this outweighs any length or layout asked for elsewhere:\n{}\n\n",
            standard.told()
        ));
    }
    if let Some(steer) = brick
        .hint
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        prompt.push_str(&format!("The author's steer:\n{steer}\n\n"));
    }
    if let Some(existing) = brick
        .description
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        prompt.push_str(&format!(
            "What it says today, which you are rewriting:\n{existing}\n\n"
        ));
    }
    prompt.push_str(&template.template);

    // The references travel as the attachments an ordinary task's files do:
    // one way for a run to be given something to look at.
    let references = crate::asset::for_style_brick(conn, brick_id)?;
    let attachments: Vec<PathBuf> = references
        .iter()
        .map(|asset| PathBuf::from(&asset.path))
        .filter(|path| path.is_file())
        .collect();
    // Said by the composer rather than by the template, because only the
    // composer knows whether there are any. A template that claims pictures
    // are attached when none are sends the model looking for them, and what
    // comes back is a description of nothing.
    if attachments.is_empty() {
        prompt.push_str(
            "\n\nThere are no reference pictures. Write from the name and what is said above, and say in one line that you had nothing to look at.",
        );
    } else {
        prompt.push_str("\n\nThe reference pictures:\n");
        for path in &attachments {
            prompt.push_str(&format!("{}\n", path.display()));
        }
    }

    let prompt = super::waiting::instruct(&prompt);

    Ok((
        Composed {
            prompt,
            method: profile.config.brief(Some(template)),
            key: style_key(action, brick_id),
            title: format!("{} · {}", template.label.as_str(), brick.name),
            attachments,
        },
        profile.id,
    ))
}

/// [`compose_for_style`] with the chat it will be answered in.
pub fn prepare_for_style(conn: &Connection, brick_id: &str, action: &str) -> Result<Prepared> {
    let (composed, profile_id) = compose_for_style(conn, brick_id, action)?;

    // A chat on no work: a brick belongs to the workspace, so the answer does
    // not hang on anybody's card.
    let chat = super::create(
        conn,
        &profile_id,
        super::NewChat {
            work_id: None,
            title: Some(composed.title.clone()),
            action: Some(action.to_owned()),
            version_id: None,
            against_id: None,
        },
    )?;

    Ok(Prepared {
        chat_id: chat.id,
        prompt: composed.prompt,
        key: composed.key,
        title: composed.title,
        attachments: composed.attachments,
    })
}

/// What a task about a card of the canon is, as a key: this action, on this
/// card.
pub fn card_key(action: &str, note_id: &str) -> String {
    format!("{action}:card:{note_id}")
}

/// The card a task's key names - the other half of [`card_key`].
pub fn card_of_key(key: &str) -> Option<&str> {
    let mut parts = key.splitn(3, ':');
    parts.next()?;
    (parts.next()? == "card").then(|| parts.next()).flatten()
}

/// Compose `action` against a card of the canon rather than a work (ADR 0043).
///
/// Two things are asked of a card: its facts, gathered out of its own free
/// note, and its description for a picture generator, written from the facts
/// of the sections its kind says it is described from. Both read the card as
/// the work's lens reads it - every fact, so a gathered one is not proposed
/// twice - and the description reads only the settled public facts it will
/// answer to, with the card's pictures as references.
pub fn compose_for_card(
    conn: &Connection,
    note_id: &str,
    action: &str,
) -> Result<(Composed, String)> {
    let profile = profile::active(conn)?.ok_or_else(|| Error::refused("profile.noneActive"))?;
    let template = profile
        .config
        .prompts
        .iter()
        .find(|prompt| prompt.key == action)
        .ok_or_else(|| Error::not_found("prompt", action))
        .and_then(sendable)?;
    if template.scope() != Scope::Canon {
        return Err(Error::refused("task.notCanonAction").param("action", template.label.as_str()));
    }
    let (card, kind) = crate::canon::fact::card_of(conn, &profile.config, note_id)?;
    let title = card.title.clone().unwrap_or_default();

    let mut prompt = format!(
        "The card is “{title}”, a {} of the canon (card `{}`).\n\n",
        kind.label.as_str().to_lowercase(),
        card.id
    );
    let mut attachments: Vec<PathBuf> = Vec::new();
    match template.produces() {
        Produces::CardPrompt => {
            // A kind that is never drawn has no description for a picture
            // (v0.147): a competing channel is read, not shown.
            if kind.pictureless {
                return Err(Error::refused("canon.pictureless").param("title", title.clone()));
            }
            let settled = |note_id: &str| -> Result<String> {
                let mut facts = String::new();
                for key in &kind.describe_from {
                    for one in crate::canon::fact::in_section(conn, note_id, key)? {
                        if one.status == crate::canon::FactStatus::Canon
                            && one.layer == crate::canon::Layer::Public
                        {
                            // A slot says what it is: "palette: rust and fog".
                            match one.data.get("slot").and_then(serde_json::Value::as_str) {
                                Some(slot) => facts.push_str(&format!("- {slot}: {}\n", one.body)),
                                None => facts.push_str(&format!("- {}\n", one.body)),
                            }
                        }
                    }
                }
                Ok(facts)
            };
            let mut facts = settled(&card.id)?;
            // A variant of a place is drawn over its base (v0.147, FR-10
            // 10.2): what the base settles holds, unless the variant says
            // otherwise.
            for base in crate::canon::view::bases_of(conn, &card.id)? {
                let Some(found) = crate::note::get(conn, &base)? else {
                    continue;
                };
                let held = settled(&base)?;
                if !held.is_empty() {
                    facts.push_str(&format!(
                        "It is a variant of “{}”; what is settled about the base holds unless said above:\n{held}",
                        found.title.unwrap_or_default()
                    ));
                }
            }
            if facts.is_empty() {
                prompt.push_str(
                    "There are no settled public facts about how it looks yet. Write from its name and say in one line that you had nothing to go on.\n\n",
                );
            } else {
                prompt.push_str(&format!("What is settled about how it looks:\n{facts}\n"));
            }
            if let Some(existing) = card.prompt.as_deref() {
                prompt.push_str(&format!(
                    "What its description says today, which you are rewriting:\n{existing}\n\n"
                ));
            }
            attachments = crate::asset::for_card(conn, &card.id)?
                .into_iter()
                .filter(|picture| matches!(picture.kind.as_str(), "portrait" | "reference"))
                .map(|picture| PathBuf::from(picture.path))
                .filter(|path| path.is_file())
                .collect();
            prompt.push_str(&template.template);
            if !attachments.is_empty() {
                prompt.push_str("\n\nReference pictures of it:\n");
                for path in &attachments {
                    prompt.push_str(&format!("{}\n", path.display()));
                }
            }
        }
        // The summary is written from every fact the work may read, and
        // rewrites what the note says today (v0.142, FR-18 18.3).
        Produces::CardNote => {
            let seen =
                crate::canon::view::render(conn, &card.id, crate::profile::config::Lens::Work)?;
            prompt.push_str(&format!("What the card holds now:\n\n{seen}\n\n"));
            let note = card.body.trim();
            if !note.is_empty() {
                prompt.push_str(&format!(
                    "What its summary says today, which you are rewriting:\n\n{note}\n\n"
                ));
            }
            prompt.push_str(&template.template);
        }
        Produces::Canon => {
            let seen =
                crate::canon::view::render(conn, &card.id, crate::profile::config::Lens::Work)?;
            prompt.push_str(&format!("What the card holds now:\n\n{seen}\n\n"));
            let note = card.body.trim();
            if note.is_empty() {
                prompt.push_str("Its free note is empty.\n\n");
            } else {
                prompt.push_str(&format!("Its free note:\n\n{note}\n\n"));
            }
            prompt.push_str(&template.template);
            prompt.push_str(&crate::canon::proposal::instruction(&profile.config));
        }
        _ => {
            return Err(
                Error::refused("task.canonActionShape").param("action", template.label.as_str())
            );
        }
    }

    let prompt = super::waiting::instruct(&prompt);
    Ok((
        Composed {
            prompt,
            method: profile.config.brief(Some(template)),
            key: card_key(action, &card.id),
            title: format!("{} · {title}", template.label.as_str()),
            attachments,
        },
        profile.id,
    ))
}

/// [`compose_for_card`] with the chat it will be answered in: on no work, for
/// the reason a style's is - a card belongs to the workspace's world.
pub fn prepare_for_card(conn: &Connection, note_id: &str, action: &str) -> Result<Prepared> {
    let (composed, profile_id) = compose_for_card(conn, note_id, action)?;
    let chat = super::create(
        conn,
        &profile_id,
        super::NewChat {
            work_id: None,
            title: Some(composed.title.clone()),
            action: Some(action.to_owned()),
            version_id: None,
            against_id: None,
        },
    )?;
    Ok(Prepared {
        chat_id: chat.id,
        prompt: composed.prompt,
        key: composed.key,
        title: composed.title,
        attachments: composed.attachments,
    })
}

/// The key of a task about one comment: this action, on this comment. A
/// second click on the same comment is the same task; another comment's is
/// not.
pub fn comment_key(action: &str, comment_id: &str) -> String {
    format!("{action}:comment:{comment_id}")
}

/// The comment a task key names, when it names one.
pub fn comment_of_key(key: &str) -> Option<&str> {
    let mut parts = key.splitn(3, ':');
    parts.next()?;
    (parts.next()? == "comment").then(|| parts.next()).flatten()
}

/// The key of reading one screenshot: this action, on this channel, this
/// picture. The channel travels in the key because the answer is read back
/// against it — the picture cannot say which channel it is from — the way a
/// scene action's key carries its scene. A `:` or `%` in the channel's name
/// is escaped so the key still splits where it should.
pub fn screenshot_key(action: &str, channel: &str, shot: &str) -> String {
    let escaped = channel.replace('%', "%25").replace(':', "%3A");
    format!("{action}:channel:{escaped}:{shot}")
}

/// The key of reading the screenshot at `path`: [`screenshot_key`] with the
/// channel as it is read - trimmed - and the picture's name for the shot.
/// What a waiting picture is queued under and what its run carries, from
/// one place, so the two cannot drift apart (v0.178).
pub fn screenshot_key_of(action: &str, channel: &str, path: &Path) -> String {
    let shot = path.file_stem().map_or_else(
        || path.display().to_string(),
        |stem| stem.to_string_lossy().into_owned(),
    );
    screenshot_key(action, channel.trim(), &shot)
}

/// The channel a screenshot task's key names, when it names one.
pub fn channel_of_key(key: &str) -> Option<String> {
    let parts: Vec<&str> = key.splitn(4, ':').collect();
    let [_, "channel", escaped, _] = parts.as_slice() else {
        return None;
    };
    Some(escaped.replace("%3A", ":").replace("%25", "%"))
}

/// How many replies already posted on a channel are shown as its voice.
/// Enough to hear a manner in; few enough that the comment itself is not
/// buried under them.
/// The section of the passport a reply takes its persona from (v0.162).
const PERSONA: &str = "voice";

const VOICE_SAMPLES: usize = 8;

/// How much of a work's text travels with a reply draft. A reply is about
/// the work, not a critique of it: the opening is enough to know what the
/// commenter heard, and a whole chapter would drown the comment.
const WORK_EXCERPT: usize = 3000;

/// The active profile's action by key, held to be about a comment and to
/// produce what the caller is about to compose.
fn comment_action<'a>(
    profile: &'a crate::profile::Profile,
    action: &str,
    produces: Produces,
) -> Result<&'a PromptTemplate> {
    let template = profile
        .config
        .prompts
        .iter()
        .find(|prompt| prompt.key == action)
        .ok_or_else(|| Error::not_found("prompt", action))
        .and_then(sendable)?;
    if template.scope() != Scope::Comment {
        return Err(
            Error::refused("task.notCommentAction").param("action", template.label.as_str())
        );
    }
    if template.produces() != produces {
        return Err(match produces {
            Produces::Reply => Error::refused("task.actionReadsScreenshot")
                .param("action", template.label.as_str()),
            _ => Error::refused("task.actionDraftsReply").param("action", template.label.as_str()),
        });
    }
    Ok(template)
}

/// The action the craft of this space drafts replies by, if it has one.
pub fn reply_action(conn: &Connection) -> Result<Option<String>> {
    let Some(profile) = crate::profile::active(conn)? else {
        return Ok(None);
    };
    Ok(profile
        .config
        .prompts
        .iter()
        .find(|one| {
            one.sends() && one.scope() == Scope::Comment && one.produces() == Produces::Reply
        })
        .map(|one| one.key.clone()))
}

/// The name of a window's language for a prompt: `ru` is Russian. English
/// when the window said none.
pub fn language_name(code: Option<&str>) -> String {
    let code = code.unwrap_or("en").trim().to_lowercase();
    let base = code.split(['-', '_']).next().unwrap_or_default();
    match base {
        "ru" => "Russian",
        "en" => "English",
        "es" => "Spanish",
        "pt" => "Portuguese",
        "de" => "German",
        "fr" => "French",
        "uk" => "Ukrainian",
        _ => return code,
    }
    .to_owned()
}

/// Compose `action` against a comment: a reply, in the voice of its channel.
///
/// The voice is the replies already posted on the same channel, given as
/// examples — the channel is only a word, so there is no setting to keep a
/// voice in, and what was said there describes how the channel speaks better
/// than a setting would. The action's method says the rest (ADR 0021). The
/// translations are in the window's `language` (v0.162, FR-22 22.3).
pub fn compose_for_comment(
    conn: &Connection,
    comment_id: &str,
    action: &str,
    language: Option<&str>,
) -> Result<(Composed, String)> {
    let profile = profile::active(conn)?.ok_or_else(|| Error::refused("profile.noneActive"))?;
    let template = comment_action(&profile, action, Produces::Reply)?;
    let comment = crate::comment::get(conn, comment_id)?
        .ok_or_else(|| Error::not_found("comment", comment_id))?;

    let mut prompt = format!("A comment on the channel “{}”", comment.channel);
    if let Some(author) = &comment.author {
        prompt.push_str(&format!(", from {author}"));
    }
    if let Some(day) = &comment.commented_on {
        prompt.push_str(&format!(", written on {day}"));
    }
    prompt.push_str(":\n\n");
    for line in comment.body.lines() {
        prompt.push_str(&format!("> {line}\n"));
    }

    let under = match comment.work_id.as_deref() {
        Some(id) => work::get(conn, id)?,
        None => None,
    };
    if let Some(work) = under {
        let kind_of = |work: &work::Work| {
            profile
                .config
                .kind(&work.kind)
                .map_or(work.kind.clone(), |kind| kind.label.as_str().to_lowercase())
        };
        prompt.push_str(&format!(
            "\nIt was written under “{}”, a {}.",
            work.title,
            kind_of(&work)
        ));
        let current = current_text(conn, &work)?;
        if let Some(current) = current.as_ref() {
            prompt.push_str(&excerpt_of("Its text", &current.body));
        }
        // What the publication was made from: the song a clip, an audio
        // release or a short goes out for, which is what the audience heard
        // (v0.86). Its words are what a comment is usually about.
        let donor = crate::link::sources(conn, &work.id)?
            .into_iter()
            .find(|source| source.role == crate::link::DONOR)
            .map(|source| work::get(conn, &source.source_id))
            .transpose()?
            .flatten();
        let mut anchor = (work.clone(), current.clone());
        if let Some(source) = donor {
            prompt.push_str(&format!(
                "\nIt was made from “{}”, a {}.",
                source.title,
                kind_of(&source)
            ));
            let text = current_text(conn, &source)?;
            if let Some(text) = text.as_ref() {
                prompt.push_str(&excerpt_of("The text of that", &text.body));
            }
            anchor = (source, text);
        }
        // A reply is said in public: it is given the canon a public text may
        // see and nothing more - the internal layer never reaches it to be
        // repeated (ADR 0043). Read about what the audience heard: the work
        // the publication was made from, when it was made from one.
        if !crate::canon::view::cards(
            conn,
            &profile.id,
            &crate::canon::view::CardFilter::default(),
        )?
        .is_empty()
        {
            let seen = super::prompt::canon_through(
                conn,
                &anchor.0,
                anchor.1.as_ref(),
                crate::profile::config::Lens::Public,
            )?;
            prompt.push_str(&format!(
                "\n\nWhat may be said in public about the world of the channel:\n\n{seen}\n"
            ));
        }
    }

    // The channel's own voice as its passport says it (v0.162, FR-22 22.3):
    // each space answers as itself, whatever was posted before.
    let config = profile::config_for(conn, &profile.id)?;
    if let Some(root) = crate::note::root_card(conn, &profile.id, &config)? {
        let persona: Vec<String> = crate::canon::fact::in_section(conn, &root.id, PERSONA)?
            .into_iter()
            .filter(|fact| {
                matches!(
                    fact.status,
                    crate::canon::FactStatus::Canon | crate::canon::FactStatus::Open
                )
            })
            .map(|fact| one_line(&fact.body))
            .collect();
        if !persona.is_empty() {
            prompt.push_str("\nThe channel's voice, as its passport says - answer as it speaks:\n");
            for line in persona {
                prompt.push_str(&format!("- {line}\n"));
            }
        }
    }

    let voice = crate::comment::posted_on(
        conn,
        &profile.id,
        &comment.channel,
        &comment.id,
        VOICE_SAMPLES,
    )?;
    if voice.is_empty() {
        prompt.push_str(
            "\nNothing has been posted on this channel yet, so there is no voice to match: \
             write plainly and warmly, as the author would.\n",
        );
    } else {
        prompt.push_str(
            "\nReplies already posted on this channel, newest first — this is how the channel speaks:\n\n",
        );
        for (index, (said, answered)) in voice.iter().enumerate() {
            prompt.push_str(&format!(
                "{}. Comment: {}\n   Reply: {}\n",
                index + 1,
                one_line(said),
                one_line(answered)
            ));
        }
    }
    if let Some(draft) = comment.reply.as_deref().filter(|d| !d.trim().is_empty()) {
        prompt.push_str(&format!(
            "\nThe reply drafted so far, which you are rewriting:\n\n{draft}\n"
        ));
    }

    prompt.push('\n');
    prompt.push_str(&template.template);
    prompt.push_str(&super::proposal::replies_instruction(&language_name(
        language,
    )));
    let prompt = super::waiting::instruct(&prompt);

    let who = comment
        .author
        .clone()
        .unwrap_or_else(|| comment.body.chars().take(32).collect());
    Ok((
        Composed {
            prompt,
            method: profile.config.brief(Some(template)),
            key: comment_key(action, comment_id),
            title: format!("{} · {who}", template.label.as_str()),
            attachments: Vec::new(),
        },
        profile.id,
    ))
}

/// [`compose_for_comment`] with the chat it will be answered in: on the
/// comment's work, when it has one, so the answer is where the work is.
pub fn prepare_for_comment(
    conn: &Connection,
    comment_id: &str,
    action: &str,
    language: Option<&str>,
) -> Result<Prepared> {
    let (composed, profile_id) = compose_for_comment(conn, comment_id, action, language)?;
    let work_id = crate::comment::get(conn, comment_id)?.and_then(|comment| comment.work_id);
    prepared(conn, &profile_id, composed, work_id, action)
}

/// What reading a screenshot is about: the picture, and where it was pasted.
pub struct Screenshot<'a> {
    pub path: &'a Path,
    pub channel: &'a str,
    pub work_id: Option<&'a str>,
    /// Today in the person's own calendar, for turning "3 weeks ago" into a
    /// day. The backend knows only UTC, which after sunset is tomorrow.
    pub today: &'a str,
}

/// Compose `action` against a screenshot of a comment.
///
/// The picture travels as an attachment, the way a style's references do.
/// The channel is said in the prompt for context, and carried in the key for
/// the answer to be read back against — never taken from the answer.
pub fn compose_for_screenshot(
    conn: &Connection,
    action: &str,
    shot: &Screenshot<'_>,
) -> Result<(Composed, String)> {
    let profile = profile::active(conn)?.ok_or_else(|| Error::refused("profile.noneActive"))?;
    let template = comment_action(&profile, action, Produces::Comment)?;
    let channel = shot.channel.trim();
    if channel.is_empty() {
        return Err(Error::refused("task.needsChannel"));
    }
    if !shot.path.is_file() {
        return Err(
            Error::refused("task.screenshotMissing").param("path", shot.path.display().to_string())
        );
    }
    let under = match shot.work_id {
        Some(id) => Some(work::get(conn, id)?.ok_or_else(|| Error::not_found("work", id))?),
        None => None,
    };

    let mut prompt = format!("A screenshot of a comment from the channel “{channel}”");
    if let Some(work) = &under {
        prompt.push_str(&format!(", written under “{}”", work.title));
    }
    prompt.push_str(".\n\n");
    prompt.push_str(&template.template);
    prompt.push_str(&super::proposal::comment_instruction(shot.today));
    prompt.push_str(&format!("\n\nThe screenshot:\n{}\n", shot.path.display()));
    let prompt = super::waiting::instruct(&prompt);

    Ok((
        Composed {
            prompt,
            method: profile.config.brief(Some(template)),
            key: screenshot_key_of(action, channel, shot.path),
            title: format!("{} · {channel}", template.label.as_str()),
            attachments: vec![shot.path.to_path_buf()],
        },
        profile.id,
    ))
}

/// [`compose_for_screenshot`] with the chat it will be answered in.
pub fn prepare_for_screenshot(
    conn: &Connection,
    action: &str,
    shot: &Screenshot<'_>,
) -> Result<Prepared> {
    let (composed, profile_id) = compose_for_screenshot(conn, action, shot)?;
    prepared(
        conn,
        &profile_id,
        composed,
        shot.work_id.map(str::to_owned),
        action,
    )
}

/// The key of a task about one release: this action, on this release. A
/// second click while it runs is the same task; another release's is not.
pub fn release_key(action: &str, release_id: &str) -> String {
    format!("{action}:release:{release_id}")
}

/// The release a task key names, when it names one.
pub fn release_of_key(key: &str) -> Option<&str> {
    let mut parts = key.splitn(3, ':');
    parts.next()?;
    (parts.next()? == "release").then(|| parts.next()).flatten()
}

/// Compose `action` against one release: what it goes out under (v0.86).
///
/// The template is rendered against the release's work - so it reads the
/// work's fields, what it was made from and the canon a public text may see,
/// the way any action does - and two placeholders only a release has:
/// `{release}`, the fields to write and what is in them already, and
/// `{releases}`, what earlier releases went out under, so a new one does not
/// sign off or ask the way the last few did. The answer is asked for as a
/// block of fields, the same shape an agent's `propose_release` takes.
pub fn compose_for_release(
    conn: &Connection,
    release_id: &str,
    action: &str,
) -> Result<(Composed, String)> {
    let profile = profile::active(conn)?.ok_or_else(|| Error::refused("profile.noneActive"))?;
    let template = profile
        .config
        .prompts
        .iter()
        .find(|prompt| prompt.key == action)
        .ok_or_else(|| Error::not_found("prompt", action))
        .and_then(sendable)?;
    if template.scope() != Scope::Release || template.produces() != Produces::Release {
        return Err(
            Error::refused("task.notReleaseAction").param("action", template.label.as_str())
        );
    }
    let release = crate::release::get(conn, release_id)?
        .ok_or_else(|| Error::not_found("release", release_id))?;
    let work = work::get(conn, &release.work_id)?
        .ok_or_else(|| Error::not_found("work", &release.work_id))?;
    if !profile.config.offers(template, &work.kind) {
        return Err(Error::refused("task.wrongKindForAction")
            .param("action", template.label.as_str())
            .param("kind", work.kind.clone()));
    }
    let door = profile
        .config
        .vocabulary(&work.kind)
        .release_kinds
        .iter()
        .find(|kind| kind.key == release.kind)
        .ok_or_else(|| {
            Error::refused("release.unknownKind")
                .param("releaseKind", release.kind.clone())
                .param("kind", work.kind.clone())
                .param("known", "")
        })?;
    if door.fields.is_empty() {
        return Err(Error::refused("task.releaseHasNoFields").param(
            "releaseKind",
            serde_json::to_value(&door.label).unwrap_or_default(),
        ));
    }

    let rendered = super::prompt::for_work(
        conn,
        &work.id,
        &template.template,
        super::prompt::Context::default(),
    )?;
    // After the work's own placeholders, so the text already written into a
    // release - which may hold braces of its own - is not rendered a second
    // time as if it were a template.
    let mut prompt = rendered
        .replace(
            "{releases}",
            &crate::release_meta::history(conn, release_id, crate::release_meta::HISTORY)?,
        )
        .replace("{release}", &crate::release_meta::sheet(conn, release_id)?);
    prompt.push_str(&super::proposal::release_instruction(
        &door.fields,
        &crate::playlist::kept(conn, &work.profile_id)?,
    ));
    let prompt = super::waiting::instruct(&prompt);

    Ok((
        Composed {
            prompt,
            method: profile.config.brief(Some(template)),
            key: release_key(action, release_id),
            title: format!("{} · {} · {}", template.label, work.title, door.label),
            attachments: Vec::new(),
        },
        profile.id,
    ))
}

/// [`compose_for_release`] with the chat it will be answered in: on the
/// release's work, where the release is.
pub fn prepare_for_release(conn: &Connection, release_id: &str, action: &str) -> Result<Prepared> {
    let (composed, profile_id) = compose_for_release(conn, release_id, action)?;
    let work_id = crate::release::get(conn, release_id)?.map(|release| release.work_id);
    prepared(conn, &profile_id, composed, work_id, action)
}

/// The key of a task about a cover's board of ideas: this action, on this
/// publication's cover. One run at a time per board: a second click while
/// ideas are being written is the same task.
pub fn cover_key(action: &str, work_id: &str) -> String {
    format!("{action}:cover:{work_id}")
}

/// The publication whose board a task key names, when it names one.
pub fn cover_of_key(key: &str) -> Option<&str> {
    let mut parts = key.splitn(3, ':');
    parts.next()?;
    (parts.next()? == "cover").then(|| parts.next()).flatten()
}

/// Compose `action` against a publication's board of ideas (v0.89, ADR
/// 0050): the template is rendered against the work, the way any action is,
/// and two placeholders only a board has - `{ideas}`, what is asked and what
/// already stands on the board, and `{choices}`, everything an idea may be
/// built from, with the ids to name it by. The answer is asked for as a
/// block of concepts, the same shape an agent's `propose_cover` takes.
pub fn compose_for_cover(
    conn: &Connection,
    work_id: &str,
    action: &str,
    request: &crate::cover::idea::IdeaRequest,
) -> Result<(Composed, String)> {
    let profile = profile::active(conn)?.ok_or_else(|| Error::refused("profile.noneActive"))?;
    let template = profile
        .config
        .prompts
        .iter()
        .find(|prompt| prompt.key == action)
        .ok_or_else(|| Error::not_found("prompt", action))
        .and_then(sendable)?;
    if template.scope() != Scope::Cover || template.produces() != Produces::CoverIdeas {
        return Err(Error::refused("task.notCoverAction").param("action", template.label.as_str()));
    }
    let work = work::get(conn, work_id)?.ok_or_else(|| Error::not_found("work", work_id))?;
    if !profile.config.offers(template, &work.kind) {
        return Err(Error::refused("task.wrongKindForAction")
            .param("action", template.label.as_str())
            .param("kind", work.kind.clone()));
    }
    request.check()?;

    let rendered = super::prompt::for_work(conn, &work.id, &template.template, Context::default())?;
    // After the work's own placeholders, so the words already on the board -
    // which may hold braces of their own - are not rendered a second time.
    let mut prompt = rendered
        .replace(
            "{ideas}",
            &crate::cover::idea::request_sheet(conn, &work, request)?,
        )
        .replace(
            "{choices}",
            &crate::cover::idea::choices_sheet(conn, &work)?,
        );
    prompt.push_str(&crate::cover::idea::instruction(request));
    let prompt = super::waiting::instruct(&prompt);

    Ok((
        Composed {
            prompt,
            method: profile.config.brief(Some(template)),
            key: cover_key(action, &work.id),
            title: format!("{} · {}", template.label, work.title),
            attachments: Vec::new(),
        },
        profile.id,
    ))
}

/// [`compose_for_cover`] with the chat it will be answered in: on the
/// publication.
pub fn prepare_for_cover(
    conn: &Connection,
    work_id: &str,
    action: &str,
    request: &crate::cover::idea::IdeaRequest,
) -> Result<Prepared> {
    let (composed, profile_id) = compose_for_cover(conn, work_id, action, request)?;
    prepared(
        conn,
        &profile_id,
        composed,
        Some(work_id.to_owned()),
        action,
    )
}

/// The message `template` would send about a work, filled as its button fills
/// it and without the shape the button asks the answer in (v1.23): for an
/// agent, who answers through a tool of its own. What only the work's release,
/// its cover's board, its trials or a board of its conception can say is read
/// from there; a placeholder nothing about the work can fill stays as written.
pub fn message_about(
    conn: &Connection,
    work_id: &str,
    template: &super::prompt::PromptTemplate,
    context: Context<'_>,
) -> Result<String> {
    let work = work::get(conn, work_id)?.ok_or_else(|| Error::not_found("work", work_id))?;
    let config = profile::config_for(conn, &work.profile_id)?;
    let mut message = super::prompt::for_work(conn, work_id, &template.template, context)?;
    // After the work's own, so texts that hold braces are not read again.
    match template.scope() {
        Scope::Release => {
            if let Some(release) = crate::release::of_work(conn, work_id)? {
                message = message
                    .replace(
                        "{releases}",
                        &crate::release_meta::history(
                            conn,
                            &release.id,
                            crate::release_meta::HISTORY,
                        )?,
                    )
                    .replace("{release}", &crate::release_meta::sheet(conn, &release.id)?);
            }
        }
        Scope::Cover if config.vocabulary(&work.kind).cover => {
            let asked = crate::cover::idea::IdeaRequest {
                count: crate::cover::idea::ON_MAKE,
                ..Default::default()
            };
            message = message
                .replace(
                    "{ideas}",
                    &crate::cover::idea::request_sheet(conn, &work, &asked)?,
                )
                .replace(
                    "{choices}",
                    &crate::cover::idea::choices_sheet(conn, &work)?,
                );
        }
        Scope::Lab if config.lab(&work.kind).is_some() => {
            let asked = crate::lab::answer::TrialRequest {
                count: 3,
                ..Default::default()
            };
            message = message
                .replace(
                    "{trials}",
                    &crate::lab::answer::request_sheet(conn, &work, &asked)?,
                )
                .replace(
                    "{choices}",
                    &crate::lab::answer::choices_sheet(conn, &work)?,
                );
        }
        Scope::Board => {
            if let Produces::Cards(key) = template.produces()
                && let Ok(board) = config.require_board(&work.kind, &key)
            {
                let others = if board.links_the_library() {
                    crate::library::others_sheet(conn, &config, work_id, OTHERS_AT_MOST)?
                } else {
                    String::new()
                };
                message = message.replace(
                    "{cards}",
                    &crate::board::answer::request_sheet(
                        board,
                        config.library(),
                        &crate::board::for_board(conn, work_id, &board.key)?,
                        &crate::board::answer::CardRequest {
                            count: 3,
                            ..Default::default()
                        },
                        &others,
                    ),
                );
            }
        }
        _ => {}
    }
    Ok(message)
}

/// The key of a task about an experiment's board: this action, on this
/// board, asked this. What was asked travels in the key - the trial asked
/// about, whether it is a fix, the series - because the answer is read by
/// it: a variation is the child of the trial it varies, whatever the answer
/// says. The series comes last and may hold anything, colons included.
pub fn lab_key(action: &str, work_id: &str, request: &crate::lab::answer::TrialRequest) -> String {
    format!(
        "{action}:lab:{work_id}:{}:{}:{}",
        request.around.as_deref().unwrap_or("-"),
        if request.fix { "fix" } else { "vary" },
        request.series.trim()
    )
}

/// The board a task key names, with what it asked, when it names one.
pub fn lab_of_key(key: &str) -> Option<(String, crate::lab::answer::TrialRequest)> {
    let mut parts = key.splitn(7, ':');
    parts.next()?;
    if parts.next()? != "lab" {
        return None;
    }
    let work_id = parts.next()?.to_owned();
    let around = parts.next()?;
    let fix = parts.next()? == "fix";
    let series = parts.next().unwrap_or_default().to_owned();
    Some((
        work_id,
        crate::lab::answer::TrialRequest {
            count: 0,
            series,
            around: (around != "-").then(|| around.to_owned()),
            fix,
        },
    ))
}

/// Compose `action` against an experiment's board of trials (v0.95, ADR
/// 0061): the template is rendered against the work, the way any action is,
/// and two placeholders only a board has - `{trials}`, what is asked and
/// what stands on the board, and `{choices}`, the phrases a trial is written
/// from with the ids to name them by. The answer is asked for as a block of
/// trials, the same shape an agent's `propose_trials` takes.
pub fn compose_for_lab(
    conn: &Connection,
    work_id: &str,
    action: &str,
    request: &crate::lab::answer::TrialRequest,
) -> Result<(Composed, String)> {
    let profile = profile::active(conn)?.ok_or_else(|| Error::refused("profile.noneActive"))?;
    let template = profile
        .config
        .prompts
        .iter()
        .find(|prompt| prompt.key == action)
        .ok_or_else(|| Error::not_found("prompt", action))
        .and_then(sendable)?;
    if template.scope() != Scope::Lab || template.produces() != Produces::Trials {
        return Err(Error::refused("task.notLabAction").param("action", template.label.as_str()));
    }
    let work = work::get(conn, work_id)?.ok_or_else(|| Error::not_found("work", work_id))?;
    if !profile.config.offers(template, &work.kind) {
        return Err(Error::refused("task.wrongKindForAction")
            .param("action", template.label.as_str())
            .param("kind", work.kind.clone()));
    }
    request.check()?;

    let rendered = super::prompt::for_work(conn, &work.id, &template.template, Context::default())?;
    // After the work's own placeholders, so the words already on the board -
    // which may hold braces of their own - are not rendered a second time.
    let mut prompt = rendered
        .replace(
            "{trials}",
            &crate::lab::answer::request_sheet(conn, &work, request)?,
        )
        .replace(
            "{choices}",
            &crate::lab::answer::choices_sheet(conn, &work)?,
        );
    let judged = profile
        .config
        .lab(&work.kind)
        .map(|lab| lab.judged)
        .unwrap_or_default();
    prompt.push_str(&crate::lab::answer::instruction(request, judged));
    let prompt = super::waiting::instruct(&prompt);

    Ok((
        Composed {
            prompt,
            method: profile.config.brief(Some(template)),
            key: lab_key(action, &work.id, request),
            title: format!("{} · {}", template.label, work.title),
            attachments: Vec::new(),
        },
        profile.id,
    ))
}

/// [`compose_for_lab`] with the chat it will be answered in: on the
/// experiment.
pub fn prepare_for_lab(
    conn: &Connection,
    work_id: &str,
    action: &str,
    request: &crate::lab::answer::TrialRequest,
) -> Result<Prepared> {
    let (composed, profile_id) = compose_for_lab(conn, work_id, action, request)?;
    prepared(
        conn,
        &profile_id,
        composed,
        Some(work_id.to_owned()),
        action,
    )
}

/// The key of a task about a board of a work's conception: this action, on
/// this board, and whether the person's own card is worked out as one more -
/// what the answer is read by, since only then may a card of it say it was
/// refined. One run at a time per board, whichever of the two
/// ([`board_running`]).
pub fn board_key(action: &str, work_id: &str, board: &str, refines: bool) -> String {
    format!(
        "{action}:board:{work_id}:{}:{board}",
        if refines { "own" } else { "-" }
    )
}

/// The work and the board a task key names, and whether it refines one of
/// the person's own cards, when it names one. The board comes last and may
/// hold anything, colons included.
pub fn board_of_key(key: &str) -> Option<(String, String, bool)> {
    let mut parts = key.splitn(5, ':');
    parts.next()?;
    if parts.next()? != "board" {
        return None;
    }
    let work_id = parts.next()?.to_owned();
    let refines = parts.next()? == "own";
    let board = parts.next()?.to_owned();
    Some((work_id, board, refines))
}

/// Whether a run of `action` is already writing cards for this board, with
/// or without one of the person's own to work out.
pub fn board_running(runs: &super::run::Runs, action: &str, work_id: &str, board: &str) -> bool {
    [true, false]
        .into_iter()
        .any(|refines| runs.task_running(&board_key(action, work_id, board, refines)))
}

/// The most entries of the library a board's run is told other works drew
/// on: the most recent of them, a page rather than a catalogue.
const OTHERS_AT_MOST: usize = 40;

/// Compose `action` against a board of a work's conception (v0.99, ADR
/// 0065): the template is rendered against the work, the way any action is,
/// and one placeholder only a board has - `{cards}`, the board's kinds of
/// card, what is asked and what already stands on it. The answer is asked
/// for as a block of cards, the same shape an agent's `propose_cards` takes.
pub fn compose_for_board(
    conn: &Connection,
    work_id: &str,
    action: &str,
    request: &crate::board::answer::CardRequest,
) -> Result<(Composed, String)> {
    let profile = profile::active(conn)?.ok_or_else(|| Error::refused("profile.noneActive"))?;
    let template = profile
        .config
        .prompts
        .iter()
        .find(|prompt| prompt.key == action)
        .ok_or_else(|| Error::not_found("prompt", action))
        .and_then(sendable)?;
    let Produces::Cards(board_key_of) = template.produces() else {
        return Err(Error::refused("task.notBoardAction").param("action", template.label.as_str()));
    };
    if template.scope() != Scope::Board {
        return Err(Error::refused("task.notBoardAction").param("action", template.label.as_str()));
    }
    let work = work::get(conn, work_id)?.ok_or_else(|| Error::not_found("work", work_id))?;
    if !profile.config.offers(template, &work.kind) {
        return Err(Error::refused("task.wrongKindForAction")
            .param("action", template.label.as_str())
            .param("kind", work.kind.clone()));
    }
    let board = profile.config.require_board(&work.kind, &board_key_of)?;
    request.check()?;

    let rendered = super::prompt::for_work(conn, &work.id, &template.template, Context::default())?;
    let cards = crate::board::for_board(conn, &work.id, &board.key)?;
    // What the library already gave other works, so a run brings back the
    // film the last song drew on only on purpose (ADR 0066).
    let others = if board.links_the_library() {
        crate::library::others_sheet(conn, &profile.config, &work.id, OTHERS_AT_MOST)?
    } else {
        String::new()
    };
    // After the work's own placeholders, so the words already on the board -
    // which may hold braces of their own - are not rendered a second time.
    let mut prompt = rendered.replace(
        "{cards}",
        &crate::board::answer::request_sheet(
            board,
            profile.config.library(),
            &cards,
            request,
            &others,
        ),
    );
    super::prompt::push_rules(conn, &profile.config, &work, &mut prompt)?;
    prompt.push_str(&crate::board::answer::instruction(board, request));
    let prompt = super::waiting::instruct(&prompt);

    Ok((
        Composed {
            prompt,
            method: profile.config.brief(Some(template)),
            key: board_key(action, &work.id, &board.key, request.refined().is_some()),
            title: format!("{} · {}", template.label, work.title),
            attachments: Vec::new(),
        },
        profile.id,
    ))
}

/// [`compose_for_board`] with the chat it will be answered in: on the work.
pub fn prepare_for_board(
    conn: &Connection,
    work_id: &str,
    action: &str,
    request: &crate::board::answer::CardRequest,
) -> Result<Prepared> {
    let (composed, profile_id) = compose_for_board(conn, work_id, action, request)?;
    prepared(
        conn,
        &profile_id,
        composed,
        Some(work_id.to_owned()),
        action,
    )
}

/// What a task about phrases is, as a key: this action, on these phrases
/// of this composition. The phrases go in as a fingerprint - there may be
/// dozens - so the same list asked twice is the same task.
/// Read as the composer reads them: the blank ones left out, the first
/// [`PHRASES_AT_ONCE`] taken.
pub fn phrases_key(action: &str, composition: &str, phrases: &[PhraseAsked]) -> String {
    let text = phrases
        .iter()
        .filter(|p| !p.phrase.trim().is_empty())
        .take(PHRASES_AT_ONCE)
        .map(|p| crate::phrase::key_of(&p.phrase))
        .collect::<Vec<_>>()
        .join("\n");
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{action}:phrases:{composition}:{hash:016x}")
}

/// The composition a task about phrases was started for - the other half of
/// [`phrases_key`].
pub fn phrases_of_key(key: &str) -> Option<&str> {
    let mut parts = key.splitn(4, ':');
    parts.next()?;
    (parts.next()? == "phrases").then(|| parts.next()).flatten()
}

/// A phrase to be explained, and how often the texts write it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, ts_rs::TS)]
pub struct PhraseAsked {
    pub phrase: String,
    #[serde(default)]
    pub count: usize,
}

/// The most phrases one task explains: past it the answer is a page of
/// bricks nobody reads one by one.
pub const PHRASES_AT_ONCE: usize = 40;

/// Compose `action` against phrases a composition's texts say and the
/// dictionary does not know (v0.94).
///
/// Not about a work: the phrases may come from one style or from all of
/// them. The prompt is given the phrases, `{phrases}`, and the types they can
/// be filed under with what each asks to be described, `{types}` - the
/// composition's types, in its order, with their families.
pub fn compose_for_phrases(
    conn: &Connection,
    composition_key: &str,
    phrases: &[PhraseAsked],
    action: &str,
) -> Result<(Composed, String)> {
    let profile = profile::active(conn)?.ok_or_else(|| Error::refused("profile.noneActive"))?;
    let template = profile
        .config
        .prompts
        .iter()
        .find(|prompt| prompt.key == action)
        .ok_or_else(|| Error::not_found("prompt", action))
        .and_then(sendable)?;
    if template.scope() != Scope::Phrases {
        return Err(Error::refused("task.notAboutPhrases").param("action", template.label.as_str()));
    }
    let composition = profile
        .config
        .composition(composition_key)
        .ok_or_else(|| Error::not_found("composition", composition_key))?;
    let phrases: Vec<&PhraseAsked> = phrases
        .iter()
        .filter(|p| !p.phrase.trim().is_empty())
        .take(PHRASES_AT_ONCE)
        .collect();
    if phrases.is_empty() {
        return Err(Error::refused("task.needsPhrases").param("action", template.label.as_str()));
    }

    let listed = phrases
        .iter()
        .map(|p| {
            if p.count > 1 {
                format!("- {} (written {} times)", p.phrase.trim(), p.count)
            } else {
                format!("- {}", p.phrase.trim())
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    let mut types = String::new();
    for part in &composition.parts {
        let Some(style) = profile.config.style_type(&part.type_key) else {
            continue;
        };
        types.push_str(&format!("- `{}` - {}", style.key, style.label.as_str()));
        if let Some(hint) = &style.hint {
            types.push_str(&format!(": {}", hint.as_str()));
        }
        if !style.families.is_empty() {
            let families = style
                .families
                .iter()
                .map(|f| format!("`{}` ({})", f.key, f.label.as_str()))
                .collect::<Vec<_>>()
                .join(", ");
            types.push_str(&format!(" Families: {families}."));
        }
        types.push('\n');
    }
    let mut prompt = super::prompt::render(
        &template.template,
        &[("phrases", listed), ("types", types.trim_end().to_owned())],
    );
    prompt.push_str(crate::phrase::proposal::INSTRUCTION);
    let prompt = super::waiting::instruct(&prompt);

    let asked: Vec<PhraseAsked> = phrases.iter().map(|p| (*p).clone()).collect();
    Ok((
        Composed {
            prompt,
            method: profile.config.brief(Some(template)),
            key: phrases_key(action, composition_key, &asked),
            title: format!(
                "{} · {}",
                template.label.as_str(),
                asked
                    .iter()
                    .take(3)
                    .map(|p| p.phrase.trim())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            attachments: Vec::new(),
        },
        profile.id,
    ))
}

/// [`compose_for_phrases`] with the chat it will be answered in: on no work,
/// as a brick's is.
pub fn prepare_for_phrases(
    conn: &Connection,
    composition_key: &str,
    phrases: &[PhraseAsked],
    action: &str,
) -> Result<Prepared> {
    let (composed, profile_id) = compose_for_phrases(conn, composition_key, phrases, action)?;
    prepared(conn, &profile_id, composed, None, action)
}

/// A composed task with a new chat of its own.
fn prepared(
    conn: &Connection,
    profile_id: &str,
    composed: Composed,
    work_id: Option<String>,
    action: &str,
) -> Result<Prepared> {
    let chat = super::create(
        conn,
        profile_id,
        super::NewChat {
            work_id,
            title: Some(composed.title.clone()),
            action: Some(action.to_owned()),
            version_id: None,
            against_id: None,
        },
    )?;
    Ok(Prepared {
        chat_id: chat.id,
        prompt: composed.prompt,
        key: composed.key,
        title: composed.title,
        attachments: composed.attachments,
    })
}

/// A work's current version, when it has one.
fn current_text(conn: &Connection, work: &work::Work) -> Result<Option<version::Version>> {
    match work.current_version_id.as_deref() {
        Some(id) => version::get(conn, id),
        None => Ok(None),
    }
}

/// The opening of a text under a heading, cut where a reply stops needing
/// more of it. Nothing for an empty text.
fn excerpt_of(heading: &str, body: &str) -> String {
    let body = body.trim();
    if body.is_empty() {
        return String::new();
    }
    let excerpt: String = body.chars().take(WORK_EXCERPT).collect();
    let cut = if excerpt.len() < body.len() {
        "\n[…]"
    } else {
        ""
    };
    format!("\n\n{heading}:\n\n{excerpt}{cut}\n")
}

/// A text on one line, for a list of examples.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The action of the active profile a task key names, when the profile
/// still has it.
pub fn action_of_key(conn: &Connection, task_key: &str) -> Option<PromptTemplate> {
    let action = task_key.split(':').next()?;
    let profile = profile::active(conn).ok()??;
    profile
        .config
        .prompts
        .iter()
        .find(|prompt| prompt.key == action)
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::link::{self, NewLink};
    use crate::scene::NewScene;
    use crate::work::NewWork;
    use crate::work::version::{self, NewVersion};

    #[test]
    fn a_channel_survives_the_key_with_its_colons_and_percents() {
        let key = screenshot_key("read-comment", "live: 100% raw", "shot");
        assert_eq!(channel_of_key(&key).as_deref(), Some("live: 100% raw"));
        assert_eq!(action_of_key_str(&key), "read-comment");
        assert_eq!(channel_of_key("critique:work-1"), None);
    }

    #[test]
    fn a_comment_key_names_its_comment_and_nothing_else_does() {
        assert_eq!(
            comment_of_key(&comment_key("reply-to-comment", "c1")),
            Some("c1")
        );
        assert_eq!(comment_of_key("critique:work-1"), None);
        assert_eq!(comment_of_key("critique:work-1:scene-2"), None);
    }

    /// A skill that is only a method is read by an agent, never run as a
    /// button: a task refuses it by name (FR-17).
    #[test]
    fn a_playbook_is_not_run_as_a_button() {
        let (conn, profile_id) = fixtures::workspace();
        let song = fixtures::song(&conn, &profile_id, "Harbour lights");
        let mut config = profile::config_for(&conn, &profile_id).unwrap();
        let mut playbook = config.prompts[0].clone();
        playbook.key = "workflow".into();
        playbook.template = String::new();
        playbook.show_in_ui = false;
        playbook.method = Some("Go through the song in order.".into());
        config.prompts.push(playbook);
        profile::update_config(&conn, &profile_id, &config).unwrap();

        let refused = compose(&conn, &song.id, "workflow", About::default()).unwrap_err();
        assert_eq!(refused.refusal().map(|r| r.code), Some("task.noMessage"));
    }

    /// Read before it runs: the method, and the answer's shape in the
    /// profile's live words - a score names every axis with its rubric.
    #[test]
    fn a_skill_is_previewed_with_its_method_and_the_live_axes() {
        let (conn, profile_id) = fixtures::workspace();
        let config = profile::config_for(&conn, &profile_id).unwrap();
        let score = config
            .prompts
            .iter()
            .find(|p| p.produces.as_deref() == Some("score"))
            .expect("a scoring action")
            .clone();
        let seen = preview(&config, "song", &score);
        let answer = seen.answer.expect("a score says its shape");
        for axis in &config.vocabulary("song").axes {
            assert!(answer.contains(&format!("`{}`", axis.key)), "{answer}");
        }
        assert_eq!(seen.method.as_deref(), score.method());

        let mut prose = score.clone();
        prose.produces = None;
        prose.template = "Read {title} and {role:lyrics}".into();
        let seen = preview(&config, "song", &prose);
        assert!(seen.answer.is_none());
        assert_eq!(seen.placeholders, ["title", "role:lyrics"]);
    }

    fn action_of_key_str(key: &str) -> &str {
        key.split(':').next().unwrap_or_default()
    }

    /// Asking a board for ideas reads what is asked and what stands on it,
    /// everything an idea is built from, and the block to answer with; the
    /// key names the board, so a second ask while one runs is the same task.
    #[test]
    fn a_cover_task_reads_the_board_and_the_choices() {
        let (conn, profile_id) = fixtures::workspace();
        crate::style_set::seed(&conn).unwrap();
        let song = fixtures::song(&conn, &profile_id, "Harbour lights");
        let audio = fixtures::work(&conn, &profile_id, "audio", "Harbour lights — audio");
        link::create(
            &conn,
            &profile_id,
            NewLink {
                work_id: audio.id.clone(),
                source_id: song.id.clone(),
                role: None,
                source_version_id: None,
            },
        )
        .unwrap();
        let turned_down =
            crate::actions::idea::add_own(&conn, &audio.id, "a storm over the harbour").unwrap();
        crate::actions::idea::judge(
            &conn,
            &turned_down.id,
            Some(crate::cover::idea::Verdict::Rejected),
        )
        .unwrap();

        let request = crate::cover::idea::IdeaRequest {
            count: 2,
            refine: Some("the keeper asleep by the lamp".into()),
            more: false,
        };
        let (composed, _) = compose_for_cover(&conn, &audio.id, "cover-ideas", &request).unwrap();
        assert_eq!(composed.key, cover_key("cover-ideas", &audio.id));
        assert_eq!(cover_of_key(&composed.key), Some(audio.id.as_str()));
        assert!(composed.method.is_some());
        let prompt = &composed.prompt;
        assert!(prompt.contains("2 new ideas"), "{prompt}");
        assert!(prompt.contains("the keeper asleep by the lamp"));
        assert!(
            prompt.contains("a storm over the harbour"),
            "a turned-down idea is an anti-example"
        );
        assert!(
            prompt.contains("`emblemRight`"),
            "the layouts are listed by name"
        );
        assert!(
            prompt.contains("```json"),
            "the block to answer with is spelled out"
        );
        assert!(prompt.contains("exactly 3 ideas"));
        assert!(!prompt.contains("{ideas}") && !prompt.contains("{choices}"));
    }

    /// Asking a board for trials reads what is asked, the anchors, the board
    /// as it stands - kept trials as examples, dropped ones as anti-examples -
    /// and the phrases a trial is written from; the key carries what was
    /// asked, so the answer can be read by it.
    #[test]
    fn a_lab_task_reads_the_board_the_anchors_and_the_phrases() {
        let (conn, profile_id) = fixtures::workspace();
        crate::style_set::seed(&conn).unwrap();
        let lab = fixtures::work(&conn, &profile_id, "experiment", "Breaks under guitars");
        crate::actions::work::update(
            &conn,
            &lab.id,
            crate::work::WorkPatch {
                meta: Some(
                    serde_json::json!({ "anchors": "fuzz bass" })
                        .as_object()
                        .unwrap()
                        .clone(),
                ),
                ..crate::work::WorkPatch::default()
            },
        )
        .unwrap();
        let put = |body: &str, verdict: Option<crate::lab::Verdict>| {
            crate::actions::trial::create(
                &conn,
                crate::lab::NewTrial {
                    work_id: lab.id.clone(),
                    series: Some("sweep".into()),
                    body: Some(body.into()),
                    verdict,
                    ..crate::lab::NewTrial::default()
                },
            )
            .unwrap()
        };
        let core = put("amen break, fuzz bass", Some(crate::lab::Verdict::Keep));
        put("eurodance, fuzz bass", Some(crate::lab::Verdict::Drop));

        let request = crate::lab::answer::TrialRequest {
            count: 3,
            series: "around the core".into(),
            around: Some(core.id.clone()),
            fix: false,
        };
        let (composed, _) = compose_for_lab(&conn, &lab.id, "propose-trials", &request).unwrap();
        let (board, asked) = lab_of_key(&composed.key).unwrap();
        assert_eq!(board, lab.id);
        assert_eq!(asked.around.as_deref(), Some(core.id.as_str()));
        assert_eq!(asked.series, "around the core");
        assert!(composed.method.is_some());
        let prompt = &composed.prompt;
        assert!(prompt.contains("3 variations around a core"), "{prompt}");
        assert!(prompt.contains("- fuzz bass"), "the anchors are listed");
        assert!(
            prompt.contains("eurodance, fuzz bass"),
            "a dropped trial is an anti-example"
        );
        assert!(
            prompt.contains("chopped amen break"),
            "the phrases a trial is written from are listed"
        );
        assert!(prompt.contains("exactly 3 trials"));
        assert!(!prompt.contains("{trials}") && !prompt.contains("{choices}"));
    }

    /// The form a poem names goes with every action on it, by the rules its
    /// entry of the dictionary says (ADR 0215).
    #[test]
    fn a_poem_is_read_and_written_by_the_rules_of_its_form() {
        let (conn, profile_id) = fixtures::workspace_of("poetry");
        crate::style_set::seed(&conn).unwrap();
        let poem = fixtures::work(&conn, &profile_id, "poem", "Winter garden");
        fixtures::version(
            &conn,
            &poem.id,
            "draft",
            "The garden under snow recalls the summer.",
        );
        // What the scenarios are written from.
        fixtures::version(&conn, &poem.id, "brief", "A garden that remembers.");
        let say = |form: &str| {
            work::update(
                &conn,
                &poem.id,
                work::WorkPatch {
                    meta: serde_json::json!({ "form": form }).as_object().cloned(),
                    ..Default::default()
                },
            )
            .unwrap();
        };
        let rules = "Nineteen lines: five tercets and a closing quatrain.";
        let sent = |action: &str| {
            compose(&conn, &poem.id, action, About::default())
                .unwrap()
                .prompt
        };
        let researched = || {
            let request = crate::board::answer::CardRequest {
                count: 3,
                ..Default::default()
            };
            let (composed, _) = compose_for_board(&conn, &poem.id, "scenarios", &request).unwrap();
            composed.prompt
        };
        let told = || crate::assistant::told::sheet(&conn, &poem.id, None, None).unwrap();

        // Named in the window's language, and given once - to the action that
        // reads the whole order too.
        say("Вилланель");
        for asked in [sent("critique"), sent("write"), researched(), told()] {
            assert_eq!(asked.matches(rules).count(), 1, "{asked}");
            assert!(asked.contains("Form: Villanelle"), "{asked}");
        }

        // A form of the author's own is a word, and nothing is made up for it.
        say("nine lines of mine");
        for asked in [sent("critique"), sent("write"), researched(), told()] {
            assert!(
                !asked.contains(super::super::prompt::RULES_ARE_KEPT),
                "{asked}"
            );
        }
        assert!(told().contains("- Form: nine lines of mine"));
    }

    /// A lab whose trials are read asks for texts: the ones on the board stand
    /// in the request with their paragraphs, and nothing speaks of a generator
    /// or of who to listen to.
    #[test]
    fn a_lab_of_texts_asks_for_texts() {
        let (conn, profile_id) = fixtures::workspace_of("novel");
        let lab = fixtures::work(&conn, &profile_id, "experiment", "Whose eyes");
        let put = |body: &str, verdict: Option<crate::lab::Verdict>, outcome: &str| {
            crate::actions::trial::create(
                &conn,
                crate::lab::NewTrial {
                    work_id: lab.id.clone(),
                    series: Some("sweep".into()),
                    angle: Some("the keeper".into()),
                    body: Some(body.into()),
                    outcome: Some(outcome.into()),
                    verdict,
                    ..crate::lab::NewTrial::default()
                },
            )
            .unwrap()
        };
        let core = put(
            "He counted the stairs.\n\nThere was one more.",
            Some(crate::lab::Verdict::Keep),
            "the last line is too neat",
        );
        put("She never counted.", Some(crate::lab::Verdict::Drop), "");

        let six = crate::lab::answer::TrialRequest {
            count: 6,
            ..Default::default()
        };
        let (swept, _) = compose_for_lab(&conn, &lab.id, "propose-trials", &six).unwrap();
        let fix = crate::lab::answer::TrialRequest {
            around: Some(core.id.clone()),
            fix: true,
            ..Default::default()
        };
        let (fixed, _) = compose_for_lab(&conn, &lab.id, "propose-trials", &fix).unwrap();

        for prompt in [&swept.prompt, &fixed.prompt] {
            assert!(
                prompt.contains(
                    "(the keeper) - read, and: the last line is too neat\n\n  > He counted the stairs.\n  >\n  > There was one more.\n"
                ),
                "{prompt}"
            );
            assert!(prompt.contains("as it would stand in the work"));
            for word in ["generator", "listen", "heard", "band names", "bricks"] {
                assert!(!prompt.contains(word), "{word} in {prompt}");
            }
        }
        assert!(swept.prompt.contains("exactly 6 trials"));
        assert!(fixed.prompt.contains("The trial below was read"));
        assert!(fixed.prompt.contains("exactly 1 trial:"));
    }

    #[test]
    fn a_lab_task_is_refused_off_a_board_or_for_nothing() {
        let (conn, profile_id) = fixtures::workspace();
        let song = fixtures::song(&conn, &profile_id, "Harbour lights");
        let lab = fixtures::work(&conn, &profile_id, "experiment", "Breaks under guitars");
        let six = crate::lab::answer::TrialRequest {
            count: 6,
            ..Default::default()
        };
        let code = |result: Result<(Composed, String)>| {
            result.unwrap_err().refusal().map(|refusal| refusal.code)
        };
        assert_eq!(
            code(compose_for_lab(&conn, &song.id, "propose-trials", &six)),
            Some("task.wrongKindForAction")
        );
        assert_eq!(
            code(compose_for_lab(
                &conn,
                &lab.id,
                "propose-trials",
                &crate::lab::answer::TrialRequest::default()
            )),
            Some("trial.nothingAsked")
        );
        assert_eq!(
            code(compose_for_lab(&conn, &lab.id, "cover-ideas", &six)),
            Some("task.notLabAction")
        );
        assert_eq!(
            compose(&conn, &lab.id, "propose-trials", About::default())
                .unwrap_err()
                .refusal()
                .map(|refusal| refusal.code),
            Some("task.isLabAction")
        );
    }

    #[test]
    fn a_cover_task_is_refused_where_there_is_no_board_or_nothing_is_asked() {
        let (conn, profile_id) = fixtures::workspace();
        let song = fixtures::song(&conn, &profile_id, "Harbour lights");
        let audio = fixtures::work(&conn, &profile_id, "audio", "Harbour lights — audio");
        let three = crate::cover::idea::IdeaRequest {
            count: 3,
            ..Default::default()
        };
        let code = |result: Result<(Composed, String)>| {
            result.unwrap_err().refusal().map(|refusal| refusal.code)
        };
        assert_eq!(
            code(compose_for_cover(&conn, &song.id, "cover-ideas", &three)),
            Some("task.wrongKindForAction")
        );
        assert_eq!(
            code(compose_for_cover(
                &conn,
                &audio.id,
                "cover-ideas",
                &crate::cover::idea::IdeaRequest::default()
            )),
            Some("idea.nothingAsked")
        );
        assert_eq!(
            code(compose_for_cover(&conn, &audio.id, "release-meta", &three)),
            Some("task.notCoverAction")
        );
        // And a work action never composes one.
        assert_eq!(
            compose(&conn, &audio.id, "cover-ideas", About::default())
                .unwrap_err()
                .refusal()
                .map(|refusal| refusal.code),
            Some("task.isCoverAction")
        );
    }

    /// A clip made from a work, as the audience meets it.
    pub(super) fn clip_of(
        conn: &Connection,
        profile_id: &str,
        source_id: &str,
        title: &str,
    ) -> String {
        let clip = fixtures::video(conn, profile_id, title).id;
        crate::link::create(
            conn,
            profile_id,
            crate::link::NewLink {
                work_id: clip.clone(),
                source_id: source_id.to_owned(),
                role: None,
                source_version_id: None,
            },
        )
        .unwrap();
        clip
    }

    fn post(conn: &Connection, profile_id: &str, channel: &str, body: &str, reply: &str) {
        let kept = crate::comment::create_minted(
            conn,
            profile_id,
            crate::comment::NewComment {
                channel: channel.into(),
                body: body.into(),
                ..Default::default()
            },
            crate::minted::Minted::fresh(),
        )
        .unwrap();
        crate::comment::update_at(
            conn,
            &kept.id,
            crate::comment::CommentPatch {
                reply: Some(Some(reply.into())),
                state: Some(crate::comment::POSTED.into()),
                ..Default::default()
            },
            "2026-09-20T00:00:00Z",
        )
        .unwrap();
    }

    /// A reply speaks as its own space's passport says, and asks for three
    /// replies translated into the window's language (v0.162).
    #[test]
    fn a_reply_takes_the_passports_voice_and_the_windows_language() {
        let conn = crate::db::open_in_memory().unwrap();
        crate::profile::seed(&conn, "track-channel").unwrap();
        let profile_id = crate::profile::active(&conn).unwrap().unwrap().id;
        let channel = fixtures::card(&conn, &profile_id, "channel", "The channel");
        crate::canon::fact::create_minted(
            &conn,
            crate::canon::NewFact {
                note_id: channel.id.clone(),
                section: "voice".into(),
                body: "Dry, a little ironic, never a sales pitch.".into(),
                ..crate::canon::NewFact::default()
            },
            crate::minted::Minted::fresh(),
        )
        .unwrap();
        let comment = crate::comment::create_minted(
            &conn,
            &profile_id,
            crate::comment::NewComment {
                channel: "main".into(),
                body: "¿qué instrumento es ese?".into(),
                ..Default::default()
            },
            crate::minted::Minted::fresh(),
        )
        .unwrap();

        let (composed, _) =
            compose_for_comment(&conn, &comment.id, "reply-to-comment", Some("ru")).unwrap();

        assert!(
            composed
                .prompt
                .contains("The channel's voice, as its passport says")
        );
        assert!(
            composed
                .prompt
                .contains("- Dry, a little ironic, never a sales pitch.")
        );
        assert!(
            composed
                .prompt
                .contains("translate the comment and each reply into Russian")
        );
        assert!(composed.prompt.contains("Write three replies"));
        assert_eq!(language_name(None), "English");
        assert_eq!(language_name(Some("pt-BR")), "Portuguese");
    }

    /// The reply is drafted against the comment, the work it is under, and
    /// the replies already posted on that channel — and no other channel's.
    #[test]
    fn a_reply_is_composed_in_the_voice_of_its_own_channel() {
        let (conn, profile_id) = fixtures::workspace();
        let work_id = crate::work::create(
            &conn,
            &profile_id,
            NewWork {
                kind: "song".into(),
                title: "Harbour lights".into(),
                ..NewWork::default()
            },
        )
        .unwrap()
        .id;
        version::create(
            &conn,
            &work_id,
            NewVersion {
                role: "lyrics".into(),
                body: "the lights go down over the water".into(),
                label: None,
                meta: None,
                make_current: true,
                parent_version_id: None,
                trial_id: None,
            },
        )
        .unwrap();
        post(
            &conn,
            &profile_id,
            "main",
            "great song",
            "thank you, friend!",
        );
        post(
            &conn,
            &profile_id,
            "second",
            "nice",
            "OFFICIAL REPLY FROM THE TEAM",
        );
        // The audience comments under the clip made from the song; the
        // reply still reads the song's words, which is what it heard.
        let clip = clip_of(&conn, &profile_id, &work_id, "Harbour lights — clip");
        let comment = crate::comment::create_minted(
            &conn,
            &profile_id,
            crate::comment::NewComment {
                channel: "main".into(),
                body: "what is the bridge about?".into(),
                author: Some("anna".into()),
                work_id: Some(clip),
                ..Default::default()
            },
            crate::minted::Minted::fresh(),
        )
        .unwrap();

        let (composed, _) =
            compose_for_comment(&conn, &comment.id, "reply-to-comment", None).unwrap();

        assert!(composed.prompt.contains("> what is the bridge about?"));
        assert!(composed.prompt.contains("from anna"));
        assert!(composed.prompt.contains("under “Harbour lights — clip”"));
        assert!(composed.prompt.contains("made from “Harbour lights”"));
        assert!(
            composed
                .prompt
                .contains("the lights go down over the water")
        );
        assert!(
            composed.prompt.contains("thank you, friend!"),
            "the channel's own replies are its voice"
        );
        assert!(
            !composed.prompt.contains("OFFICIAL REPLY"),
            "another channel's replies are another voice"
        );
        assert_eq!(composed.key, comment_key("reply-to-comment", &comment.id));
        assert!(
            composed.method.is_some(),
            "the action's method travels with it"
        );
    }

    /// The release action reads the release and what is in it, the song the
    /// audio goes out for - its words and its fields - and what went out
    /// lately; and it asks for the fields back by key.
    #[test]
    fn the_release_action_reads_the_release_the_song_and_what_went_out() {
        let (conn, profile_id) = fixtures::workspace();
        let song = fixtures::song(&conn, &profile_id, "Harbour lights");
        fixtures::version(&conn, &song.id, "lyrics", "the lamps come on at four");
        crate::work::update(
            &conn,
            &song.id,
            crate::work::WorkPatch {
                meta: serde_json::json!({ "mood": "grey and warm" })
                    .as_object()
                    .cloned(),
                ..Default::default()
            },
        )
        .unwrap();
        let made =
            crate::actions::work::derive(&conn, &song.id, "audio", None, Some("en"), None).unwrap();
        let release_id = made.release_id.unwrap();
        crate::actions::release::set_fields(
            &conn,
            &release_id,
            &std::collections::BTreeMap::from([("tags".to_owned(), "sea".to_owned())]),
        )
        .unwrap();
        let earlier = fixtures::video(&conn, &profile_id, "Old clip");
        let gone = fixtures::release(&conn, &earlier.id, "youtube", Some("2026-09-01"));
        crate::actions::release::set_fields(
            &conn,
            &gone.id,
            &std::collections::BTreeMap::from([(
                "description".to_owned(),
                "Watching the sea, yours E.".to_owned(),
            )]),
        )
        .unwrap();
        crate::release::mark_released(&conn, &gone.id, None, None).unwrap();

        let (composed, _) = compose_for_release(&conn, &release_id, "release-meta").unwrap();

        for said in [
            "the lamps come on at four",
            "grey and warm",
            "Watching the sea, yours E.",
            "not planned for a day yet",
            "Tags (`tags`):\nsea",
            "`pinned`",
        ] {
            assert!(
                composed.prompt.contains(said),
                "missing {said:?}:\n{}",
                composed.prompt
            );
        }
        assert!(
            !composed.prompt.contains("{release"),
            "every placeholder is filled"
        );
        assert_eq!(composed.key, release_key("release-meta", &release_id));
        assert_eq!(release_of_key(&composed.key), Some(release_id.as_str()));
        assert!(composed.method.is_some());

        // The same action is not a work action.
        let refused = compose(&conn, &made.work.id, "release-meta", About::default()).unwrap_err();
        assert_eq!(
            refused.refusal().map(|r| r.code),
            Some("task.isReleaseAction")
        );
    }

    #[test]
    fn a_style_key_names_its_brick_and_nothing_else_does() {
        let key = style_key("describe-style", "b-7");
        assert_eq!(style_of_key(&key), Some("b-7"));
        assert_eq!(style_of_key("describe-style:comment:c-1"), None);
        assert_eq!(style_of_key("polish:w-1"), None);
    }

    #[test]
    fn a_comment_action_is_started_only_from_what_it_is_for() {
        let (conn, profile_id) = fixtures::workspace();
        let comment = crate::comment::create_minted(
            &conn,
            &profile_id,
            crate::comment::NewComment {
                channel: "main".into(),
                body: "hello".into(),
                ..Default::default()
            },
            crate::minted::Minted::fresh(),
        )
        .unwrap();
        let work_id = crate::work::create(
            &conn,
            &profile_id,
            NewWork {
                kind: "song".into(),
                title: "Any".into(),
                ..NewWork::default()
            },
        )
        .unwrap()
        .id;

        assert!(
            compose_for_comment(&conn, &comment.id, "read-comment", None).is_err(),
            "the reader reads screenshots, it does not draft replies"
        );
        assert!(compose_for_comment(&conn, &comment.id, "critique", None).is_err());
        assert!(
            compose(&conn, &work_id, "reply-to-comment", About::default()).is_err(),
            "an action about a comment is not a button on a work"
        );
    }

    #[test]
    fn a_screenshot_is_composed_as_an_attachment_on_its_channel() {
        let (conn, _) = fixtures::workspace();
        let dir = tempfile::tempdir().unwrap();
        let shot = dir.path().join("shot-7.png");
        std::fs::write(&shot, b"not really a png").unwrap();

        let (composed, _) = compose_for_screenshot(
            &conn,
            "read-comment",
            &Screenshot {
                path: &shot,
                channel: " main ",
                work_id: None,
                today: "2026-09-22",
            },
        )
        .unwrap();

        assert_eq!(composed.attachments, vec![shot.clone()]);
        assert!(composed.prompt.contains(&shot.display().to_string()));
        assert!(composed.prompt.contains("Today is 2026-09-22"));
        assert_eq!(channel_of_key(&composed.key).as_deref(), Some("main"));

        let nowhere = compose_for_screenshot(
            &conn,
            "read-comment",
            &Screenshot {
                path: &shot,
                channel: "  ",
                work_id: None,
                today: "2026-09-22",
            },
        );
        assert!(
            nowhere.is_err(),
            "a comment is filed under a channel, so one must be said"
        );
    }

    /// The type's own instruction reaches the model, the author's steer is
    /// kept apart and labelled, and neither is left to be guessed at.
    #[test]
    fn explaining_phrases_names_them_and_the_types_they_can_be() {
        let (conn, _) = fixtures::workspace();
        let asked = vec![
            PhraseAsked {
                phrase: "noise guitar bursts".into(),
                count: 3,
            },
            PhraseAsked {
                phrase: "  ".into(),
                count: 1,
            },
            PhraseAsked {
                phrase: "tape-warped choir".into(),
                count: 1,
            },
        ];
        let (composed, _) = compose_for_phrases(&conn, "sound", &asked, "explain-phrases").unwrap();
        assert!(
            composed
                .prompt
                .contains("- noise guitar bursts (written 3 times)\n- tape-warped choir"),
            "the phrases, with how often, the blank one left out: {}",
            composed.prompt
        );
        assert!(
            composed.prompt.contains("`groove` - Groove")
                && composed.prompt.contains("`breaks` (Breaks)"),
            "the types with their families: {}",
            composed.prompt
        );
        assert!(
            composed.prompt.contains("{\"bricks\":"),
            "the answer's shape is said"
        );
        assert!(!composed.prompt.contains("{phrases}") && !composed.prompt.contains("{types}"));
        assert_eq!(
            composed.key,
            phrases_key("explain-phrases", "sound", &asked),
            "the key the start checks for a duplicate is the composer's"
        );
        assert_eq!(phrases_of_key(&composed.key), Some("sound"));

        let none = compose_for_phrases(&conn, "sound", &[], "explain-phrases").unwrap_err();
        assert_eq!(none.refusal().map(|r| r.code), Some("task.needsPhrases"));
        let wrong = compose_for_phrases(&conn, "sound", &asked, "critique").unwrap_err();
        assert_eq!(
            wrong.refusal().map(|r| r.code),
            Some("task.notAboutPhrases")
        );
    }

    #[test]
    fn describing_a_brick_carries_the_types_question_and_the_authors_steer() {
        let (conn, profile_id) = fixtures::workspace();
        let brick = crate::style_brick::create(
            &conn,
            &profile_id,
            crate::style_brick::NewStyleBrick {
                type_key: "image-style".into(),
                name: "Cold north".into(),
                description: None,
                hint: Some("only the ground floor".into()),
                ..crate::style_brick::NewStyleBrick::default()
            },
        )
        .unwrap();

        let (composed, _) = compose_for_style(&conn, &brick.id, "describe-style").unwrap();

        assert!(
            composed.prompt.contains("Cold north"),
            "{}",
            composed.prompt
        );
        assert!(
            composed.prompt.contains("Image style"),
            "the type is named: {}",
            composed.prompt
        );
        assert!(
            composed.prompt.contains("Not what is in the picture"),
            "the type's own hint is what makes the answer worth having: {}",
            composed.prompt
        );
        assert!(
            composed.prompt.contains("only the ground floor"),
            "the author's steer reaches the model when describing: {}",
            composed.prompt
        );
        assert!(
            composed.method.is_some(),
            "the action ships a method and it is briefed"
        );
    }

    /// A type with a standard hands it to the model, part by part; a type
    /// without one says nothing of it.
    #[test]
    fn describing_a_lettering_carries_the_standard_of_its_type() {
        let (conn, profile_id) = fixtures::workspace();
        let asked = |type_key: &str| {
            let brick = crate::style_brick::create(
                &conn,
                &profile_id,
                crate::style_brick::NewStyleBrick {
                    type_key: type_key.into(),
                    name: "Harbour capitals".into(),
                    ..crate::style_brick::NewStyleBrick::default()
                },
            )
            .unwrap();
            compose_for_style(&conn, &brick.id, "describe-style")
                .unwrap()
                .0
                .prompt
        };
        let lettering = asked("typography");
        for part in crate::style_standard::of("typography").unwrap().parts {
            assert!(
                lettering.contains(&format!("`{}:`", part.label)),
                "{lettering}"
            );
        }
        assert!(!asked("character").contains("`Never:`"));
    }

    /// A prompt that claims pictures are attached when none are sends the
    /// model looking for them, and what comes back is a description of
    /// nothing. The composer knows, so the composer says.
    #[test]
    fn describing_a_brick_with_no_references_says_so_rather_than_claiming_some() {
        let (conn, profile_id) = fixtures::workspace();
        let brick = crate::style_brick::create(
            &conn,
            &profile_id,
            crate::style_brick::NewStyleBrick {
                type_key: "character".into(),
                name: "The keeper".into(),
                description: None,
                hint: None,
                ..crate::style_brick::NewStyleBrick::default()
            },
        )
        .unwrap();

        let (composed, _) = compose_for_style(&conn, &brick.id, "describe-style").unwrap();

        assert!(
            composed.prompt.contains("no reference pictures"),
            "{}",
            composed.prompt
        );
        assert!(
            !composed.prompt.contains("The reference pictures:"),
            "nothing is listed that is not there: {}",
            composed.prompt
        );
        assert!(composed.attachments.is_empty());
    }

    /// A style action is about a brick of the dictionary. Aimed at a card it
    /// is refused by name rather than sending a prompt about the wrong thing
    /// — and `actionsFor` in the window keeps it off the bar for the same
    /// reason, so this is the second lock on one door.
    #[test]
    fn a_style_action_aimed_at_a_work_is_refused() {
        let (mut conn, profile_id) = fixtures::workspace();
        let work_id = work_with_body(&mut conn, &profile_id, "Harbour lights", "the cranes");

        let refused = compose(&conn, &work_id, "describe-style", About::default()).unwrap_err();

        assert_eq!(
            refused.refusal().map(|r| r.code),
            Some("task.isStyleAction"),
            "{refused}"
        );
    }

    fn work_with_body(conn: &mut Connection, profile_id: &str, title: &str, body: &str) -> String {
        let work = work::create(
            conn,
            profile_id,
            NewWork {
                kind: "song".into(),
                title: title.into(),
                ..NewWork::default()
            },
        )
        .unwrap();
        version::create(
            conn,
            &work.id,
            NewVersion {
                role: "lyrics".into(),
                body: body.into(),
                label: None,
                meta: None,
                make_current: true,
                parent_version_id: None,
                trial_id: None,
            },
        )
        .unwrap();
        work.id
    }

    /// The first action the seeded profile offers, whatever it is called.
    fn some_action(conn: &Connection) -> crate::assistant::prompt::PromptTemplate {
        profile::active(conn)
            .unwrap()
            .unwrap()
            .config
            .prompts
            .first()
            .cloned()
            .expect("the seeded profile has actions")
    }

    #[test]
    fn a_task_gets_a_chat_of_its_own_tied_to_the_work() {
        let (mut conn, profile_id) = fixtures::workspace();
        let work_id = work_with_body(&mut conn, &profile_id, "Harbour lights", "the cranes");
        let action = some_action(&conn);

        let prepared = prepare(&conn, &work_id, &action.key, About::default()).unwrap();

        let chat = super::super::get(&conn, &prepared.chat_id)
            .unwrap()
            .unwrap();
        assert_eq!(chat.work_id.as_deref(), Some(work_id.as_str()));
        assert!(chat.session_id.is_none(), "a fresh chat carries no session");
    }

    #[test]
    fn every_task_opens_a_new_chat_rather_than_reusing_one() {
        let (mut conn, profile_id) = fixtures::workspace();
        let work_id = work_with_body(&mut conn, &profile_id, "Harbour lights", "the cranes");
        let action = some_action(&conn);

        let first = prepare(&conn, &work_id, &action.key, About::default()).unwrap();
        let second = prepare(&conn, &work_id, &action.key, About::default()).unwrap();

        assert_ne!(
            first.chat_id, second.chat_id,
            "a task must never land in a conversation already going"
        );
    }

    #[test]
    fn the_chat_is_named_after_the_action_and_the_work() {
        let (mut conn, profile_id) = fixtures::workspace();
        let work_id = work_with_body(&mut conn, &profile_id, "Harbour lights", "the cranes");
        let action = some_action(&conn);

        let prepared = prepare(&conn, &work_id, &action.key, About::default()).unwrap();

        let chat = super::super::get(&conn, &prepared.chat_id)
            .unwrap()
            .unwrap();
        let title = chat.title.expect("a task chat is named on creation");
        assert!(title.contains(action.label.as_str()), "{title}");
        assert!(title.contains("Harbour lights"), "{title}");
    }

    #[test]
    fn the_prompt_is_rendered_against_the_work() {
        let (mut conn, profile_id) = fixtures::workspace();
        let work_id = work_with_body(
            &mut conn,
            &profile_id,
            "Harbour lights",
            "the cranes go still",
        );
        let action = some_action(&conn);

        let prepared = prepare(&conn, &work_id, &action.key, About::default()).unwrap();

        assert!(
            !prepared.prompt.contains('{'),
            "an unrendered placeholder means the template never saw the work: {}",
            prepared.prompt
        );
        assert!(
            prepared.prompt.contains("the cranes go still"),
            "{}",
            prepared.prompt
        );
    }

    #[test]
    fn a_task_prompt_carries_the_marker_instruction() {
        let (mut conn, profile_id) = fixtures::workspace();
        let work_id = work_with_body(&mut conn, &profile_id, "Harbour lights", "the cranes");
        let action = some_action(&conn);

        let prepared = prepare(&conn, &work_id, &action.key, About::default()).unwrap();

        assert!(
            prepared.prompt.contains(crate::assistant::waiting::MARKER),
            "a task must be able to say it stopped to ask: {}",
            prepared.prompt
        );
        assert!(
            prepared.prompt.starts_with("Here are the lyrics"),
            "the instruction goes after the action, never in front of it"
        );
    }

    #[test]
    fn an_action_the_profile_does_not_have_fails() {
        let (mut conn, profile_id) = fixtures::workspace();
        let work_id = work_with_body(&mut conn, &profile_id, "Harbour lights", "the cranes");

        let refused = prepare(&conn, &work_id, "no-such-action", About::default());

        assert!(refused.is_err());
    }

    #[test]
    fn a_failed_task_leaves_no_chat_behind() {
        let (mut conn, profile_id) = fixtures::workspace();
        let work_id = work_with_body(&mut conn, &profile_id, "Harbour lights", "the cranes");

        let _ = prepare(&conn, &work_id, "no-such-action", About::default());

        let chats: i64 = conn
            .query_row("SELECT count(*) FROM chat", [], |row| row.get(0))
            .unwrap();
        assert_eq!(chats, 0, "the chat is opened only once there is a prompt");
        let _ = work_id;
    }

    #[test]
    fn an_unknown_work_fails() {
        let (conn, _) = fixtures::workspace();
        let action = some_action(&conn);

        assert!(prepare(&conn, "nope", &action.key, About::default()).is_err());
    }

    #[test]
    fn the_key_names_the_action_and_the_work_not_the_run() {
        assert_eq!(key("critique", "w1"), key("critique", "w1"));
        assert_ne!(key("critique", "w1"), key("critique", "w2"));
        assert_ne!(key("critique", "w1"), key("score", "w1"));
    }

    fn video(conn: &Connection, profile_id: &str) -> String {
        fixtures::video(conn, profile_id, "The clip").id
    }

    fn context(conn: &mut Connection, video_id: &str) {
        version::create(
            conn,
            video_id,
            NewVersion {
                role: "context".into(),
                body: "hero: a woman in a red coat".into(),
                label: None,
                meta: None,
                make_current: false,
                parent_version_id: None,
                trial_id: None,
            },
        )
        .unwrap();
    }

    #[test]
    fn the_preview_is_what_the_task_sends() {
        let (mut conn, profile_id) = fixtures::workspace();
        let work_id = work_with_body(&mut conn, &profile_id, "Harbour lights", "the cranes");

        let composed = compose(&conn, &work_id, "critique", About::default()).unwrap();
        let prepared = prepare(&conn, &work_id, "critique", About::default()).unwrap();

        assert_eq!(prepared.prompt, composed.prompt);
        assert_eq!(prepared.key, composed.key);
        assert_eq!(prepared.title, composed.title);
        assert!(
            composed.method.is_some(),
            "the critique ships with a method"
        );
        assert!(composed.prompt.contains("the cranes"));
    }

    #[test]
    fn an_action_not_for_the_kind_is_refused() {
        let (conn, profile_id) = fixtures::workspace();
        let video_id = video(&conn, &profile_id);

        let refused = compose(&conn, &video_id, "critique", About::default()).unwrap_err();

        assert_eq!(
            refused.refusal().map(|r| r.code),
            Some("task.wrongKindForAction"),
            "{refused}"
        );
    }

    /// A task about one prompt block carries the block in its key, so two
    /// blocks of the same scene go side by side and the same block twice does
    /// not — the registry refuses by string equality, and what a person means
    /// by "already running" is this block.
    ///
    /// A block the kind does not name is refused before a chat is opened, and
    /// so is a block on an action that is not about a scene at all.
    #[test]
    fn a_task_about_one_block_names_it_in_the_key_and_refuses_a_stranger() {
        let (mut conn, profile_id) = fixtures::workspace();
        let video_id = video(&conn, &profile_id);
        context(&mut conn, &video_id);
        let scene = crate::scene::create(
            &conn,
            &profile_id,
            NewScene {
                work_id: video_id.clone(),
                description: Some("she turns".into()),
                ..NewScene::default()
            },
        )
        .unwrap();

        let about = |block: Option<&'static str>| About {
            scene_id: Some(&scene.id),
            block,
            ..About::default()
        };

        let still = compose(&conn, &video_id, "prompts", about(Some("still"))).unwrap();
        let motion = compose(&conn, &video_id, "prompts", about(Some("motion"))).unwrap();
        assert_eq!(
            still.key,
            format!("prompts:{video_id}:{}:still", scene.id),
            "the block is the fourth segment"
        );
        assert_ne!(
            still.key, motion.key,
            "two blocks of one scene are two tasks"
        );
        assert_eq!(
            block_of_key(&still.key),
            Some("still"),
            "and the key reads back"
        );
        assert_eq!(block_of_key(&motion.key), Some("motion"));

        // The scene is still found in a key that also names a block.
        assert_eq!(scene_of_key(&still.key), Some(scene.id.as_str()));
        assert_eq!(
            block_of_key(&format!("prompts:{video_id}:{}", scene.id)),
            None
        );

        // The prompt asks for that block and nothing else.
        assert!(
            still.prompt.contains("`still` block only"),
            "{}",
            still.prompt
        );

        // A block the kind does not name, refused by name.
        let refused = compose(&conn, &video_id, "prompts", about(Some("grade"))).unwrap_err();
        assert_eq!(
            refused.refusal().map(|r| r.code),
            Some("task.unknownActionBlock"),
            "{refused}"
        );
        assert_eq!(
            refused.refusal().and_then(|r| r.params.get("block")),
            Some(&serde_json::Value::String("grade".into())),
            "names what was asked: {refused}"
        );

        // A block on an action that is not about a scene.
        let refused = compose(
            &conn,
            &video_id,
            "plot",
            About {
                block: Some("still"),
                ..About::default()
            },
        )
        .unwrap_err();
        assert_eq!(
            refused.refusal().map(|r| r.code),
            Some("task.needsSceneForBlock"),
            "{refused}"
        );
    }

    #[test]
    fn a_scene_action_needs_its_scene_and_names_it_in_the_key() {
        let (mut conn, profile_id) = fixtures::workspace();
        let video_id = video(&conn, &profile_id);
        context(&mut conn, &video_id);
        let scene = crate::scene::create(
            &conn,
            &profile_id,
            NewScene {
                work_id: video_id.clone(),
                description: Some("she turns".into()),
                ..NewScene::default()
            },
        )
        .unwrap();

        let refused = compose(&conn, &video_id, "prompts", About::default()).unwrap_err();
        assert_eq!(
            refused.refusal().map(|r| r.code),
            Some("task.needsScene"),
            "{refused}"
        );

        let composed = compose(
            &conn,
            &video_id,
            "prompts",
            About {
                scene_id: Some(&scene.id),
                ..About::default()
            },
        )
        .unwrap();
        assert_eq!(composed.key, format!("prompts:{video_id}:{}", scene.id));
        assert_eq!(scene_of_key(&composed.key), Some(scene.id.as_str()));
        assert_eq!(scene_of_key("critique:w1"), None);
        assert!(composed.title.ends_with("· #1"), "{}", composed.title);
        assert!(
            composed.prompt.contains("Scene 1\n\nshe turns"),
            "{}",
            composed.prompt
        );
        assert!(
            composed.prompt.contains("The scene is number 1."),
            "{}",
            composed.prompt
        );
        assert!(
            composed.prompt.contains("`still`"),
            "the instruction names the kind's blocks: {}",
            composed.prompt
        );

        // Started as a task, the chat is tied to the work and the key
        // refuses a second click on this scene, not on the board.
        let prepared = prepare(
            &conn,
            &video_id,
            "prompts",
            About {
                scene_id: Some(&scene.id),
                ..About::default()
            },
        )
        .unwrap();
        assert_eq!(prepared.key, composed.key);
    }

    #[test]
    fn a_storyboard_action_needs_the_plot_first() {
        let (conn, profile_id) = fixtures::workspace();
        let video_id = video(&conn, &profile_id);

        let refused = compose(&conn, &video_id, "storyboard", About::default()).unwrap_err();

        assert_eq!(
            refused.refusal().map(|r| r.code),
            Some("prompt.roleEmpty"),
            "{refused}"
        );
    }

    #[test]
    fn the_plot_action_reads_the_donor_and_refuses_without_one() {
        let (mut conn, profile_id) = fixtures::workspace();
        let song_id = work_with_body(
            &mut conn,
            &profile_id,
            "Harbour lights",
            "the cranes go still",
        );
        let video_id = video(&conn, &profile_id);

        let refused = compose(&conn, &video_id, "plot", About::default()).unwrap_err();
        assert_eq!(
            refused.refusal().map(|r| r.code),
            Some("prompt.noDonor"),
            "{refused}"
        );

        link::create(
            &conn,
            &profile_id,
            NewLink {
                work_id: video_id.clone(),
                source_id: song_id,
                role: None,
                source_version_id: None,
            },
        )
        .unwrap();
        let composed = compose(&conn, &video_id, "plot", About::default()).unwrap();
        assert!(
            composed
                .prompt
                .contains("made from “Harbour lights” (song)"),
            "{}",
            composed.prompt
        );
        assert!(composed.prompt.contains("the cranes go still"));
        assert!(
            composed.prompt.contains("kept as the Plot"),
            "a version instruction names the role: {}",
            composed.prompt
        );
    }

    #[test]
    fn reference_files_are_listed_and_a_missing_one_is_refused() {
        let (mut conn, profile_id) = fixtures::workspace();
        let work_id = work_with_body(&mut conn, &profile_id, "Harbour lights", "the cranes");
        let dir = std::env::temp_dir().join(format!("kilna-refs-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("hero.png");
        std::fs::write(&file, b"png").unwrap();
        let given = vec![
            file.display().to_string(),
            file.display().to_string(),
            "  ".into(),
        ];

        let composed = compose(
            &conn,
            &work_id,
            "critique",
            About {
                attachments: &given,
                ..About::default()
            },
        )
        .unwrap();
        assert_eq!(
            composed.attachments,
            vec![file.clone()],
            "once, and blanks dropped"
        );
        assert!(
            composed.prompt.contains(&format!(
                "Reference files — read each of them before answering:\n- {}",
                file.display()
            )),
            "{}",
            composed.prompt
        );
        assert_eq!(
            super::super::stream::folders_of(&composed.attachments),
            vec![dir.clone()]
        );

        let missing = vec![dir.join("nope.png").display().to_string()];
        let refused = compose(
            &conn,
            &work_id,
            "critique",
            About {
                attachments: &missing,
                ..About::default()
            },
        )
        .unwrap_err();
        assert_eq!(
            refused.refusal().map(|r| r.code),
            Some("task.fileMissing"),
            "{refused}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod version_tests {
    use super::*;
    use crate::fixtures;
    use crate::work::NewWork;
    use crate::work::version::{self, NewVersion};

    /// A task started on a version reads that version, remembers it on the
    /// chat with the action, and a task started on the work as a whole
    /// remembers the action alone.
    #[test]
    fn a_task_on_a_version_reads_it_and_the_chat_remembers_it() {
        let (conn, profile_id) = fixtures::workspace();
        let work = work::create(
            &conn,
            &profile_id,
            NewWork {
                kind: "song".into(),
                title: "Harbour lights".into(),
                ..NewWork::default()
            },
        )
        .unwrap();
        let make = |body: &str| {
            version::create(
                &conn,
                &work.id,
                NewVersion {
                    role: "lyrics".into(),
                    body: body.into(),
                    label: None,
                    meta: None,
                    make_current: true,
                    parent_version_id: None,
                    trial_id: None,
                },
            )
            .unwrap()
            .id
        };
        let first = make("the cranes go still");
        make("the cranes go on");

        let prepared = prepare(
            &conn,
            &work.id,
            "critique",
            About {
                version_id: Some(&first),
                ..About::default()
            },
        )
        .unwrap();
        assert!(
            prepared.prompt.contains("the cranes go still")
                && !prepared.prompt.contains("the cranes go on"),
            "{}",
            prepared.prompt
        );
        let chat = super::super::get(&conn, &prepared.chat_id)
            .unwrap()
            .unwrap();
        assert_eq!(chat.action.as_deref(), Some("critique"));
        assert_eq!(chat.version_id.as_deref(), Some(first.as_str()));

        let whole = prepare(&conn, &work.id, "critique", About::default()).unwrap();
        let chat = super::super::get(&conn, &whole.chat_id).unwrap().unwrap();
        assert_eq!(chat.action.as_deref(), Some("critique"));
        assert!(chat.version_id.is_none());
        assert!(whole.prompt.contains("the cranes go on"), "the latest");
    }

    /// The shipped critique produces a version in the `critique` role, and
    /// the prompt says so: the whole answer is what is kept.
    #[test]
    fn an_action_that_produces_a_version_says_so_in_the_prompt() {
        let (conn, profile_id) = fixtures::workspace();
        let work = work::create(
            &conn,
            &profile_id,
            NewWork {
                kind: "song".into(),
                title: "Harbour lights".into(),
                ..NewWork::default()
            },
        )
        .unwrap();
        version::create(
            &conn,
            &work.id,
            NewVersion {
                role: "lyrics".into(),
                body: "x".into(),
                label: None,
                meta: None,
                make_current: true,
                parent_version_id: None,
                trial_id: None,
            },
        )
        .unwrap();
        let prepared = prepare(&conn, &work.id, "critique", About::default()).unwrap();
        assert!(
            prepared.prompt.contains("kept as the Critique"),
            "{}",
            prepared.prompt
        );
        let scored = prepare(&conn, &work.id, "score", About::default()).unwrap();
        assert!(
            scored
                .prompt
                .contains("exactly as the profile defines them"),
            "{}",
            scored.prompt
        );
    }

    /// A song's anchors go with every action on it, with the rule that keeps
    /// them, and its arc reads section by section (v0.146, FR-10 10.1).
    #[test]
    fn every_action_keeps_the_anchors_and_reads_the_arc() {
        let (conn, profile_id) = fixtures::workspace();
        let song = fixtures::song(&conn, &profile_id, "Harbour lights");
        fixtures::version(
            &conn,
            &song.id,
            "lyrics",
            "The bell in bar one\nhush, then shout",
        );
        let mut meta = serde_json::Map::new();
        meta.insert(
            "anchors".into(),
            serde_json::json!(["the bell in bar one", "hush, then shout"]),
        );
        meta.insert(
            "emotional_arc".into(),
            serde_json::json!([
                { "section": "Verse", "emotion": "longing", "intensity": 3 },
                { "section": "Chorus", "emotion": "anger", "intensity": 8 }
            ]),
        );
        crate::work::update_at(
            &conn,
            &song.id,
            crate::work::WorkPatch {
                meta: Some(meta),
                ..crate::work::WorkPatch::default()
            },
            &crate::time::now(),
        )
        .unwrap();

        let composed = compose(&conn, &song.id, "critique", About::default()).unwrap();
        assert!(
            composed.prompt.contains("The author's anchors"),
            "{}",
            composed.prompt
        );
        assert!(composed.prompt.contains("- the bell in bar one"));
        let work = crate::work::get(&conn, &song.id).unwrap().unwrap();
        let config = crate::profile::config_for(&conn, &profile_id).unwrap();
        let sheet = super::super::prompt::fields_sheet(&config, &work);
        assert!(
            sheet.contains("Verse: longing 3; Chorus: anger 8"),
            "{sheet}"
        );
    }

    #[test]
    fn a_card_is_described_from_its_settled_public_looks_and_its_pictures() {
        let (conn, profile_id) = fixtures::workspace();
        let card = fixtures::card(&conn, &profile_id, "character", "Wren");
        fixtures::fact(&conn, &card.id, "looks", "Freckles across the nose.");
        fixtures::fact(&conn, &card.id, "bio", "Born in Lisbon.");

        let (composed, _) = compose_for_card(&conn, &card.id, "describe-card").unwrap();
        assert!(composed.prompt.contains("Freckles across the nose."));
        assert!(
            !composed.prompt.contains("Lisbon"),
            "the biography went to the generator"
        );
        assert_eq!(composed.key, card_key("describe-card", &card.id));
        assert_eq!(card_of_key(&composed.key), Some(card.id.as_str()));
        assert!(composed.method.is_some());

        let (gathering, _) = compose_for_card(&conn, &card.id, "gather-card").unwrap();
        assert!(
            gathering.prompt.contains("```json"),
            "the block to answer in is not asked for"
        );

        // The summary reads every fact the work may, the biography too
        // (v0.142).
        let (summing, _) = compose_for_card(&conn, &card.id, "summarize-card").unwrap();
        assert!(summing.prompt.contains("Born in Lisbon."));
        assert!(
            summing
                .prompt
                .contains("Write the summary of this card from its facts.")
        );
        assert!(!summing.prompt.contains("```json"));

        assert!(
            compose(
                &conn,
                &fixtures::song(&conn, &profile_id, "x").id,
                "gather-card",
                About::default()
            )
            .is_err(),
            "an action about a card was aimed at a work"
        );
    }

    /// The two are read whole, each under the number the list shows, and the
    /// chat is named by the pair.
    #[test]
    fn an_action_about_two_versions_reads_both_and_names_the_pair() {
        let (conn, profile_id) = fixtures::workspace();
        let song = fixtures::song(&conn, &profile_id, "Kiln");
        let first = fixtures::version(&conn, &song.id, "lyrics", "the lamp is out");
        let alone = compose(&conn, &song.id, "compare", About::default());
        assert!(alone.is_err(), "there is nothing to hold it against");

        let second = fixtures::version(&conn, &song.id, "lyrics", "the lamp is low");
        let third = fixtures::version(&conn, &song.id, "lyrics", "the lamp is lit");

        let named = compose(
            &conn,
            &song.id,
            "compare",
            About {
                version_id: Some(&third.id),
                against_id: Some(&first.id),
                ..About::default()
            },
        )
        .unwrap();
        assert!(
            named
                .prompt
                .contains("v3 (the current one)\n\nthe lamp is lit")
        );
        assert!(named.prompt.contains("v1\n\nthe lamp is out"));
        assert!(!named.prompt.contains("the lamp is low"));
        assert!(named.title.ends_with("Kiln · v3 / v1"), "{}", named.title);

        // The chat keeps the two, also where neither was named.
        let started = prepare(&conn, &song.id, "compare", About::default()).unwrap();
        let chat = super::super::get(&conn, &started.chat_id).unwrap().unwrap();
        assert_eq!(chat.version_id.as_deref(), Some(third.id.as_str()));
        assert_eq!(chat.against_id.as_deref(), Some(second.id.as_str()));

        // With none named: the one it follows, as the versions tab compares.
        let left_out = compose(&conn, &song.id, "compare", About::default()).unwrap();
        assert!(left_out.prompt.contains("v2\n\nthe lamp is low"));

        let style = fixtures::version(&conn, &song.id, "style_prompt", "slow waltz");
        for wrong in [&third.id, &style.id] {
            let about = About {
                version_id: Some(&third.id),
                against_id: Some(wrong),
                ..About::default()
            };
            assert!(compose(&conn, &song.id, "compare", about).is_err());
        }
        assert_ne!(second.id, third.id);
    }

    #[test]
    fn an_action_about_a_selection_reads_it_and_refuses_without_one() {
        let (conn, profile_id) = fixtures::workspace();
        let song = fixtures::song(&conn, &profile_id, "Kiln");
        fixtures::version(&conn, &song.id, "lyrics", "у Льва в подвале печь");
        let otto = fixtures::card(&conn, &profile_id, "character", "Лев");
        fixtures::fact(&conn, &otto.id, "identity", "A ceramicist.");

        assert!(compose(&conn, &song.id, "to-canon", About::default()).is_err());

        let composed = compose(
            &conn,
            &song.id,
            "to-canon",
            About {
                selection: Some("у Льва в подвале печь"),
                ..About::default()
            },
        )
        .unwrap();
        assert!(composed.prompt.contains("у Льва в подвале печь"));
        assert!(composed.prompt.contains("Лев"), "the canon was not given");
        assert!(
            composed.prompt.contains("\"facts\""),
            "the block to answer in is not asked for"
        );
    }

    #[test]
    fn the_canon_of_a_work_is_its_cards_by_name_and_in_full_those_it_is_about() {
        let (conn, profile_id) = fixtures::workspace();
        let song = fixtures::song(&conn, &profile_id, "Kiln");
        let lyric = fixtures::version(&conn, &song.id, "lyrics", "Otto lights the kiln");
        let otto = fixtures::card(&conn, &profile_id, "character", "Otto");
        fixtures::fact(&conn, &otto.id, "identity", "A ceramicist.");
        let other = fixtures::card(&conn, &profile_id, "character", "Ferris");
        fixtures::fact(&conn, &other.id, "identity", "A sound engineer.");

        let work = crate::work::get(&conn, &song.id).unwrap().unwrap();
        let canon = super::super::prompt::canon_of_work(&conn, &work, Some(&lyric)).unwrap();
        assert!(canon.contains("Ferris") && canon.contains("Otto"));
        assert!(
            canon.contains("A ceramicist."),
            "the card the text names was not given whole"
        );
        assert!(
            !canon.contains("A sound engineer."),
            "a card the work is not about was given whole"
        );
    }

    /// A card of the canon with one public fact and one internal one.
    fn otto_with_a_secret(conn: &Connection, profile_id: &str) -> crate::note::Note {
        let otto = fixtures::card(conn, profile_id, "character", "Otto");
        fixtures::fact(conn, &otto.id, "identity", "A ceramicist.");
        crate::canon::fact::create_minted(
            conn,
            crate::canon::NewFact {
                note_id: otto.id.clone(),
                section: "bio".into(),
                body: "Lives above the bakery on Mill Lane.".into(),
                layer: Some(crate::canon::Layer::Internal),
                ..crate::canon::NewFact::default()
            },
            crate::minted::Minted::fresh(),
        )
        .unwrap();
        otto
    }

    #[test]
    fn a_public_text_reads_the_canon_without_its_internal_layer() {
        let (conn, profile_id) = fixtures::workspace();
        let song = fixtures::song(&conn, &profile_id, "Kiln");
        let lyric = fixtures::version(&conn, &song.id, "lyrics", "Otto lights the kiln");
        crate::note::create(
            &conn,
            &profile_id,
            crate::note::NewNote {
                kind: Some("character".into()),
                title: Some("Nobody Knows".into()),
                layer: Some(crate::canon::Layer::Internal),
                ..crate::note::NewNote::default()
            },
        )
        .unwrap();
        otto_with_a_secret(&conn, &profile_id);
        let work = crate::work::get(&conn, &song.id).unwrap().unwrap();

        let rendered = super::super::prompt::for_work(
            &conn,
            &work.id,
            "{canon:public}",
            super::super::prompt::Context::default(),
        )
        .unwrap();
        assert!(rendered.contains("A ceramicist."), "{rendered}");
        assert!(!rendered.contains("Mill Lane"), "{rendered}");
        assert!(
            !rendered.contains("Nobody Knows"),
            "a card that publicly does not exist was named: {rendered}"
        );

        let own = super::super::prompt::canon_of_work(&conn, &work, Some(&lyric)).unwrap();
        assert!(
            own.contains("Mill Lane"),
            "the work reads every layer: {own}"
        );
    }

    #[test]
    fn a_reply_is_given_the_canon_a_public_text_may_see() {
        let (conn, profile_id) = fixtures::workspace();
        let song = fixtures::song(&conn, &profile_id, "Kiln");
        fixtures::version(&conn, &song.id, "lyrics", "Otto lights the kiln");
        otto_with_a_secret(&conn, &profile_id);
        let clip = super::tests::clip_of(&conn, &profile_id, &song.id, "Kiln — clip");
        let comment = crate::comment::create_minted(
            &conn,
            &profile_id,
            crate::comment::NewComment {
                channel: "main".into(),
                body: "who is Otto?".into(),
                work_id: Some(clip),
                ..Default::default()
            },
            crate::minted::Minted::fresh(),
        )
        .unwrap();

        let (composed, _) =
            compose_for_comment(&conn, &comment.id, "reply-to-comment", None).unwrap();

        assert!(
            composed.prompt.contains("A ceramicist."),
            "{}",
            composed.prompt
        );
        assert!(
            !composed.prompt.contains("Mill Lane"),
            "the internal layer reached a public reply: {}",
            composed.prompt
        );
    }

    /// A board's action reads the conception and the board: what is starred
    /// as the direction, what is turned down as what is not wanted, where to
    /// dig, and the block to answer in - under a key that says whether the
    /// person's own card is worked out.
    #[test]
    fn a_board_task_reads_the_conception_and_the_board() {
        let (conn, profile_id) = fixtures::workspace();
        let song = fixtures::song(&conn, &profile_id, "Harbour lights");
        version::create(
            &conn,
            &song.id,
            NewVersion {
                role: "brief".into(),
                body: "## What it is about\nthe harbour at night".into(),
                ..NewVersion::default()
            },
        )
        .unwrap();
        let card = |line: &str| {
            crate::actions::board::add_own(&conn, &song.id, "scenarios", None, line).unwrap()
        };
        let liked = card("A keeper counts the ships");
        let not = card("A storm sinks the town");
        crate::actions::board::judge(&conn, &liked.id, Some(crate::board::Verdict::Star)).unwrap();
        crate::actions::board::judge(&conn, &not.id, Some(crate::board::Verdict::Rejected))
            .unwrap();

        let request = crate::board::answer::CardRequest {
            count: 3,
            refine: Some("A letter never sent".into()),
            direction: Some("old maps".into()),
            more: true,
        };
        let (composed, _) = compose_for_board(&conn, &song.id, "scenarios", &request).unwrap();
        for said in [
            "the harbour at night",
            "Asked for: 3 new cards of your own, and the person's own card",
            "A letter never sent",
            "Where to dig this time: old maps",
            "Starred - examples of what is wanted:",
            "A keeper counts the ships",
            "NOT wanted",
            "A storm sinks the town",
            "```json",
            "\"directions\"",
        ] {
            assert!(
                composed.prompt.contains(said),
                "the prompt lacks {said:?}:\n{}",
                composed.prompt
            );
        }
        assert!(!composed.prompt.contains("{cards}"), "{}", composed.prompt);
        assert_eq!(
            board_of_key(&composed.key),
            Some((song.id.clone(), "scenarios".to_owned(), true))
        );

        let code = |result: Result<(Composed, String)>| {
            result.unwrap_err().refusal().map(|refusal| refusal.code)
        };
        let audio = fixtures::work(&conn, &profile_id, "audio", "Harbour lights (audio)");
        assert_eq!(
            code(compose_for_board(&conn, &audio.id, "scenarios", &request)),
            Some("task.wrongKindForAction")
        );
        assert_eq!(
            code(compose_for_board(
                &conn,
                &song.id,
                "scenarios",
                &crate::board::answer::CardRequest::default()
            )),
            Some("board.nothingAsked")
        );
        assert_eq!(
            compose(&conn, &song.id, "scenarios", About::default())
                .unwrap_err()
                .refusal()
                .map(|refusal| refusal.code),
            Some("task.isBoardAction")
        );
    }

    /// "Refine" and "Write from the brief" read the conception; the first
    /// asks for the idea and the brief as a block, the second for prose - and
    /// both are refused while nothing of the conception is written.
    #[test]
    fn the_conceptions_actions_read_it_and_refuse_nothing() {
        let (conn, profile_id) = fixtures::workspace();
        let song = fixtures::song(&conn, &profile_id, "Harbour lights");
        for action in ["refine", "write"] {
            assert_eq!(
                compose(&conn, &song.id, action, About::default())
                    .unwrap_err()
                    .refusal()
                    .map(|refusal| refusal.code),
                Some("conception.empty"),
                "{action}"
            );
        }
        version::create(
            &conn,
            &song.id,
            NewVersion {
                role: "brief".into(),
                body: "## What it is about\nthe harbour at night".into(),
                ..NewVersion::default()
            },
        )
        .unwrap();
        let refine = compose(&conn, &song.id, "refine", About::default()).unwrap();
        assert!(
            refine.prompt.contains("the harbour at night"),
            "{}",
            refine.prompt
        );
        assert!(refine.prompt.contains("\"idea\""), "{}", refine.prompt);
        assert!(
            refine.prompt.contains("(nothing is starred yet)"),
            "{}",
            refine.prompt
        );
        let write = compose(&conn, &song.id, "write", About::default()).unwrap();
        assert!(
            write.prompt.contains("# “Harbour lights”"),
            "{}",
            write.prompt
        );
        assert!(
            write.prompt.contains("Write the lyrics."),
            "{}",
            write.prompt
        );
    }
}
