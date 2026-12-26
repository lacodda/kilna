//! Keeping a proposal: the one place a proposal becomes rows.
//!
//! A proposal — the panel's fenced score, an agent's version, note or whole
//! package — is a message with `meta.proposal`. Keeping it writes the rows a
//! hand would write, through the same actions a hand goes through, so a replay
//! cannot tell a proposal applied from a thing typed; and it stamps
//! `meta.applied` on the message with what it made, so the mark survives a
//! refetch and *apply all* is a loop over a chat.
//!
//! A proposal is kept whole or not at all (ADR 0040). Until v0.83 each row
//! was its own transaction, and a package that failed at its board left the
//! work and its versions behind, unmarked, so the next click made a second
//! work. Now everything - the rows, their log entries, their journal lines,
//! the mark - is one unit. And everything that can be known wrong before a
//! row is written is checked first, all of it at once: a package with a role
//! the profile lacks and a release kind the work does not ship is refused
//! with both, not with the first and then, on the next try, the second.
//!
//! This file keeps what every kind shares - what a person took, what was made,
//! the unit, the mark - and sends each kind to the module that checks and
//! writes it.
//!
//! Nothing here is reached by an agent. `kilna --mcp` writes the proposal;
//! the window calls this when a person clicks. See ADR 0018.

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::active_profile_id;
use crate::assistant::proposal::{
    BatchedProposal, BoardChange, Marks, MediaItem, MonthItem, MonthTerm, PackagedNote,
    PackagedRelease, PackagedScene, Proposal, ProposedNote, ProposedSlot, SLOT, WorkPackage,
};
use crate::assistant::{self, Chat, apply::DISMISSED, apply::is_pending};
use crate::board::answer::Packaged as Card;
use crate::cover::idea::Packaged as Idea;
use crate::error::{Error, Reason, Result};
use crate::lab::answer::Packaged as Trial;
use crate::note::NewNote;
use crate::profile::config::{ProfileConfig, ShortStyle};
use crate::scene::{self, NewScene, ScenePatch};
use crate::score::NewScore;
use crate::trash::Entity;
use crate::work::version::{self, NewVersion};
use crate::work::{self, NewWork, WorkPatch};

mod boards;
mod links;
mod many;
mod notes;
mod package;
mod release;
mod review;
mod short;
mod storyboard;
mod text;

pub(crate) use links::kept as links_kept;
pub use links::{LINKS, answer_link};
pub use review::{Part, ProposalReview, review};

/// What a person may change about a proposal on the way in: the dialog lets
/// them pick a version's role, name it and make it current, and correct a
/// comment or a reply before keeping it.
#[derive(Debug, Clone, Default, Deserialize, ts_rs::TS)]
#[ts(optional_fields)]
pub struct Overrides {
    /// Who a kept score is by, when it is kept by nobody: a text scored by
    /// itself is the assistant's opinion (`auto`), whoever the chat says
    /// proposed it. Never the window's to say.
    #[serde(skip)]
    #[ts(skip)]
    pub rater: Option<String>,
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub make_current: Option<bool>,
    /// A comment read off a screenshot, as the person corrected it before
    /// keeping: the words fixed, the work chosen, the channel moved. Kept
    /// instead of what was read.
    #[serde(default)]
    pub comment: Option<crate::comment::NewComment>,
    /// A drafted reply, as the person edited it before keeping.
    #[serde(default)]
    pub reply: Option<String>,
    /// The items of a proposal the person kept: for the canon `card:0`,
    /// `fact:2`, `relation:1`; for a release the keys of the fields taken,
    /// and `release:slot` for when it goes out; for a package every part of
    /// it - `property:0`, `field:<key>`, `version:1`, `score`, `vibe`,
    /// `note:0`, `scene:3`, `release:0`, `cut:0`, `idea:0`, `bank:0`,
    /// `trial:0`, `board:<board>:<card>` (v1.16).
    /// Every item when absent. A proposal of twelve facts is read one by
    /// one, and one wrong fact must not cost the eleven right ones - nor a
    /// description the person had already written cost them the title.
    #[serde(default)]
    pub items: Option<Vec<String>>,
}

impl Overrides {
    /// Whether the person took the part of that name: every part when they
    /// named none.
    fn takes_key(&self, key: &str) -> bool {
        self.items
            .as_ref()
            .is_none_or(|items| items.iter().any(|item| item == key))
    }

    /// Whether the person took the part at `index` of its sort: `note:2`.
    fn takes(&self, sort: &str, index: usize) -> bool {
        self.takes_key(&format!("{sort}:{index}"))
    }

    /// The things of one sort the person took, in their order.
    fn only<T>(&self, sort: &str, things: Vec<T>) -> Vec<T> {
        let mut index = 0..;
        things
            .into_iter()
            .filter(|_| index.next().is_some_and(|index| self.takes(sort, index)))
            .collect()
    }

    /// Whether the person named the parts and took none.
    fn nothing(&self) -> bool {
        self.items.as_ref().is_some_and(Vec::is_empty)
    }
}

/// What a proposal is read against and written into, whatever its kind.
struct On<'a> {
    conn: &'a Connection,
    config: &'a ProfileConfig,
    /// The chat it came in: the work it is about, when it is about one.
    chat: &'a Chat,
    overrides: &'a Overrides,
}

impl On<'_> {
    /// The work the chat is about, when a proposal needs one.
    fn work(&self) -> Result<work::Work> {
        let id = self.work_id()?;
        work::get(self.conn, &id)?.ok_or_else(|| Error::not_found("work", id))
    }

    fn work_id(&self) -> Result<String> {
        self.chat
            .work_id
            .clone()
            .ok_or_else(|| Error::refused("proposal.needsWork"))
    }
}

/// What is wrong with a proposal, gathered rather than stopped at.
#[derive(Default)]
struct Problems(Vec<Reason>);

impl Problems {
    fn note(&mut self, outcome: Result<()>) {
        if let Err(cause) = outcome {
            self.0.push(cause.reason());
        }
    }
}

/// What applying made. Returned to the caller and stamped on the message as
/// `meta.applied`, so the chat shows the mark and the work it points at.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, ts_rs::TS)]
pub struct Outcome {
    pub message_id: String,
    pub at: String,
    /// Answered in the batch matcher rather than applied as it stood: its
    /// files were placed there, row by row, as the person chose (v0.177).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sorted: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work_id: Option<String>,
    /// True when the package created the work rather than adding to one.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub created_work: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub versions: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    /// The overview fields written, by key.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<String>,
    /// Scenes written onto the board: created, or rewritten in place when
    /// a board was replaced.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scenes: Vec<String>,
    /// Scenes a replaced board sent to the trash, by trash entry.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub removed_scenes: Vec<String>,
    /// Releases planned by the package.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub releases: Vec<String>,
    /// The style brick an answer was written onto, when it was one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style_brick: Option<String>,
    /// The comment kept from a screenshot, or whose reply was written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
    /// Cards of the canon made, or described.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cards: Vec<String>,
    /// Facts written, refined or retired.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub facts: Vec<String>,
    /// Relations drawn or redrawn.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub relations: Vec<String>,
    /// Pictures attached to cards, by asset id.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pictures: Vec<String>,
    /// The fields of a release written, by key.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub release_fields: Vec<String>,
    /// Ideas put on a cover's board.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ideas: Vec<String>,
    /// Trials put on an experiment's board.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub trials: Vec<String>,
    /// Cards put on a board of a work's conception (ADR 0065).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub board_cards: Vec<String>,
    /// Words of the record written: made, or given a facet (ADR 0052).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub terms: Vec<String>,
    /// Bricks of the dictionary made (v0.94).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub style_bricks: Vec<String>,
    /// What was kept in part: a field of a word the register would not take,
    /// with the word, the field and why (v0.116). The rest was written;
    /// "kept" never covers a field that was not.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unapplied: Vec<crate::error::Reason>,
    /// The items the person kept, when they kept only some (v0.184): the
    /// keys the card sent. Absent, the proposal was kept whole.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen: Option<Vec<String>>,
    /// The items of a batch kept, by their place in it (v0.184).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub batch_items: Vec<u32>,
    /// The works a batch wrote to or made, each once, in the order reached.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub works: Vec<String>,
    /// The changes of a package's properties that were kept, by their place
    /// in its list (v0.185, ADR 0105).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub properties: Vec<u32>,
    /// The stretches a package cut its work from (v0.186).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cuts: Vec<String>,
    /// The changes of the profile that were kept, by their place in the
    /// proposal (v0.187, ADR 0107).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub profile_changes: Vec<u32>,
    /// The works sent to the trash, by trash entry (v0.250).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<String>>")]
    pub discarded: Vec<String>,
    /// The playlists made or written to (v0.252).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<String>>")]
    pub playlists: Vec<String>,
}

impl Outcome {
    /// Take in what one item of a batch made.
    fn absorb(&mut self, one: Outcome) {
        if let Some(work_id) = one.work_id
            && !self.works.contains(&work_id)
        {
            self.works.push(work_id);
        }
        self.versions.extend(one.versions);
        if one.score.is_some() {
            self.score = one.score;
        }
        self.notes.extend(one.notes);
        self.fields.extend(one.fields);
        self.scenes.extend(one.scenes);
        self.removed_scenes.extend(one.removed_scenes);
        self.releases.extend(one.releases);
        self.cards.extend(one.cards);
        self.facts.extend(one.facts);
        self.relations.extend(one.relations);
        self.pictures.extend(one.pictures);
        self.release_fields.extend(one.release_fields);
        self.ideas.extend(one.ideas);
        self.trials.extend(one.trials);
        self.board_cards.extend(one.board_cards);
        self.terms.extend(one.terms);
        self.style_bricks.extend(one.style_bricks);
        self.unapplied.extend(one.unapplied);
        self.properties.extend(one.properties);
        self.cuts.extend(one.cuts);
        self.profile_changes.extend(one.profile_changes);
        self.discarded.extend(one.discarded);
        self.playlists.extend(one.playlists);
    }
}

/// Keep the proposal a message carries, and mark the message - as one unit.
pub fn apply(conn: &Connection, message_id: &str, overrides: Overrides) -> Result<Outcome> {
    crate::db::unit::named(conn, "keepProposal", |conn| {
        let profile_id = active_profile_id(conn)?;
        let message = assistant::message(conn, message_id)?
            .ok_or_else(|| Error::not_found("message", message_id))?;
        if message.meta.contains_key("applied") {
            return Err(Error::refused("proposal.alreadyApplied"));
        }
        if message.meta.contains_key(DISMISSED) {
            return Err(Error::refused("proposal.dismissed"));
        }
        let proposal = stored_proposal(&message.meta)?;
        // What the person kept, as they said it, before kilna fills in what
        // they did not have to say.
        let chosen = overrides.items.clone();
        // What the application already wrote of a release's proposal - the
        // fields that were empty when the answer came - is not offered twice.
        let mut overrides = overrides;
        if let Proposal::Release { fields, slot, .. } = &proposal
            && overrides.items.is_none()
        {
            let filled = filled_of(&message.meta);
            overrides.items = Some(
                fields
                    .keys()
                    .filter(|key| !filled.contains(key))
                    .cloned()
                    .chain(slot.is_some().then(|| SLOT.to_owned()))
                    .collect(),
            );
        }
        // Links answered one by one are not asked about again (v1.39).
        if let Proposal::Words { package } = &proposal
            && overrides.items.is_none()
        {
            overrides.items = links::left(&message.meta, package);
        }
        let chat = assistant::get(conn, &message.chat_id)?
            .ok_or_else(|| Error::not_found("chat", &message.chat_id))?;
        if chat.profile_id != profile_id {
            return Err(Error::refused("proposal.otherProfile"));
        }
        let config = crate::profile::config_for(conn, &profile_id)?;

        let on = On {
            conn,
            config: &config,
            chat: &chat,
            overrides: &overrides,
        };
        let problems = check(&on, &proposal)?;
        if !problems.is_empty() {
            let problems: Vec<Value> = problems.into_iter().map(Value::from).collect();
            return Err(Error::refused("proposal.invalid").param("problems", problems));
        }

        // Who proposed, when it was an agent outside the window: a score it
        // proposed is judged by it, not by the author, and the history says so.
        let client = message
            .meta
            .get("client")
            .and_then(Value::as_str)
            .map(str::to_owned);

        let mut outcome = Outcome {
            message_id: message_id.to_owned(),
            at: crate::time::now(),
            work_id: chat.work_id.clone(),
            chosen,
            ..Outcome::default()
        };
        keep(&on, &message.body, proposal, client, &mut outcome)?;

        // The status follows the facts, as after any hand-made version or score.
        if let Some(work_id) = &outcome.work_id {
            super::restate(conn, &profile_id, work_id);
        }

        let mut meta = message.meta;
        meta.insert("applied".into(), serde_json::to_value(&outcome)?);
        assistant::set_meta(conn, message_id, &meta)?;
        Ok(outcome)
    })
}

/// Mark a proposal of files answered in the batch matcher (v0.177, wish 8231
/// p.3): its files were read into the matcher's table and placed there, as
/// the person chose row by row, so the chat no longer offers to move them a
/// second time. One already answered is left as it is.
pub fn sorted_in_matcher(conn: &Connection, message_id: &str) -> Result<()> {
    let message = assistant::message(conn, message_id)?
        .ok_or_else(|| Error::not_found("message", message_id))?;
    if message.meta.contains_key("applied") || message.meta.contains_key(DISMISSED) {
        return Ok(());
    }
    if !matches!(stored_proposal(&message.meta)?, Proposal::Media { .. }) {
        return Err(Error::refused("proposal.notMedia"));
    }
    let outcome = Outcome {
        message_id: message_id.to_owned(),
        at: crate::time::now(),
        sorted: true,
        ..Outcome::default()
    };
    let mut meta = message.meta;
    meta.insert("applied".into(), serde_json::to_value(&outcome)?);
    assistant::set_meta(conn, message_id, &meta)
}

/// Keep every proposal in a chat nobody has answered yet, oldest first.
///
/// Each proposal is its own unit - they are separate answers, and one that
/// cannot be kept says nothing about the others before it. Stops at the first
/// that fails and says which it was, with the ones before it kept and marked:
/// the person sees where it stopped rather than a chat where nothing happened.
pub fn apply_pending(conn: &Connection, chat_id: &str) -> Result<Vec<Outcome>> {
    apply_pending_as(conn, chat_id, None)
}

/// [`apply_pending`], with every score kept as `rater`'s when one is named:
/// how a text scored by itself is kept without a person (FR-01).
pub fn apply_pending_as(
    conn: &Connection,
    chat_id: &str,
    rater: Option<&str>,
) -> Result<Vec<Outcome>> {
    let transcript =
        assistant::transcript(conn, chat_id)?.ok_or_else(|| Error::not_found("chat", chat_id))?;
    let mut outcomes = Vec::new();
    for message in transcript.messages.iter().filter(|m| is_pending(m)) {
        let overrides = Overrides {
            rater: rater.map(str::to_owned),
            ..Overrides::default()
        };
        match apply(conn, &message.id, overrides) {
            Ok(outcome) => outcomes.push(outcome),
            Err(cause) => {
                return Err(Error::refused("proposal.stoppedAfter")
                    .param("applied", outcomes.len())
                    .param("reason", cause.reason()));
            }
        }
    }
    Ok(outcomes)
}

/// The fields of a release's proposal the application already wrote when the
/// answer came, by key.
pub fn filled_of(meta: &Map<String, Value>) -> Vec<String> {
    meta.get(FILLED)
        .and_then(Value::as_array)
        .map(|keys| {
            keys.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

/// Where a message records the fields of a release's proposal written on
/// arrival: the ones that were empty (v0.86).
pub const FILLED: &str = "filled";

/// The proposal as stored, read as it was meant.
pub fn stored_proposal(meta: &Map<String, Value>) -> Result<Proposal> {
    let Some(value) = meta.get("proposal").cloned() else {
        return Err(Error::refused("proposal.nothing"));
    };
    Ok(crate::assistant::proposal::read_stored(value)?)
}

/// Refuse a proposal that could not be kept, before it is put in front of a
/// person (v1.22, ADR 0180): read as keeping it whole would read it, on the
/// work it is about, or on nothing. `Ok` says it can be kept as things stand.
pub fn refuse_unkeepable(
    conn: &Connection,
    profile_id: &str,
    work_id: Option<&str>,
    proposal: &Proposal,
) -> Result<()> {
    let config = crate::profile::config_for(conn, profile_id)?;
    let chat = Chat {
        id: String::new(),
        profile_id: profile_id.to_owned(),
        work_id: work_id.map(str::to_owned),
        title: None,
        session_id: None,
        waiting_since: None,
        action: None,
        version_id: None,
        against_id: None,
        told: None,
        created_at: String::new(),
        updated_at: String::new(),
    };
    let on = On {
        conn,
        config: &config,
        chat: &chat,
        overrides: &Overrides::default(),
    };
    let problems = check(&on, proposal)?;
    if problems.is_empty() {
        return Ok(());
    }
    let problems: Vec<Value> = problems.into_iter().map(Value::from).collect();
    Err(Error::refused("proposal.couldNotKeep").param("problems", problems))
}

/// Everything that can be known wrong about a proposal before a row is
/// written, all of it. Empty when it can be kept.
///
/// What is left to find out while writing - a comment the channel rules
/// refuse, a row that vanished a moment ago - still refuses the whole
/// proposal, because the writes are one unit; this list is so that the
/// ordinary mistakes are named together rather than one per click.
fn check(on: &On<'_>, proposal: &Proposal) -> Result<Vec<Reason>> {
    let On {
        conn,
        config,
        chat,
        overrides,
    } = *on;
    let items = overrides.items.as_deref();
    let one = |outcome: Result<()>| {
        let mut problems = Problems::default();
        problems.note(outcome);
        Ok(problems.0)
    };

    match proposal {
        Proposal::Version { role, .. } => one(on.work().and_then(|found| {
            let role = overrides.role.as_deref().unwrap_or(role);
            config.require_role(&found.kind, role).map(|_| ())
        })),
        Proposal::Score { .. } => one(on.work().map(|_| ())),
        Proposal::Note { note_kind, .. } => one(match note_kind {
            Some(kind) => notes::plain_note_kind(config, kind),
            None => Ok(()),
        }),
        Proposal::Notes { notes } => notes::check(on, notes),
        Proposal::Work(package) => package::check(on, package),
        Proposal::Scenes { scenes, change } => storyboard::check(on, scenes, *change),
        Proposal::Release {
            release_id,
            fields,
            slot,
            ..
        } => release::check(on, release_id, fields, slot.as_ref()),
        Proposal::Short {
            style,
            work_id,
            variant,
        } => short::check(on, style.as_deref(), work_id.as_ref(), variant.as_ref()),
        Proposal::CoverIdeas { work_id, ideas, .. } => boards::check_ideas(on, work_id, ideas),
        Proposal::Trials {
            work_id, trials, ..
        } => boards::check_trials(on, work_id, trials),
        Proposal::Cards {
            work_id,
            board,
            cards,
            ..
        } => boards::check_cards(on, work_id, board, cards),
        Proposal::Batch { items } => many::check_batch(on, items),
        Proposal::Media { items } => many::check_media(on, items),
        Proposal::Month { items, .. } => many::check_month(on, items),
        // The profile as it is now (v0.187): each piece kept still as it was
        // proposed against, and the whole still a profile.
        Proposal::Profile {
            profile_id,
            changes,
        } => one(if *profile_id == chat.profile_id {
            profile_kept(conn, profile_id, changes, overrides).map(|_| ())
        } else {
            Err(Error::refused("proposal.otherProfile"))
        }),
        Proposal::Comment { .. } => Ok(Vec::new()),
        Proposal::Reply { comment_id, .. } => one(match crate::comment::get(conn, comment_id)? {
            Some(_) => Ok(()),
            None => Err(Error::not_found("comment", comment_id)),
        }),
        Proposal::Description { style_id } => one(match crate::style_brick::get(conn, style_id)? {
            Some(_) => Ok(()),
            None => Err(Error::not_found("style", style_id)),
        }),
        Proposal::CardPrompt { note_id, .. } | Proposal::CardNote { note_id } => {
            one(crate::canon::fact::card_of(conn, config, note_id).map(|_| ()))
        }
        Proposal::Discard(said) => one(match work::get(conn, &said.work_id)? {
            Some(found) if found.profile_id == chat.profile_id => Ok(()),
            _ => Err(Error::refused("proposal.workGone").param("title", said.work_title.clone())),
        }),
        Proposal::Words { package } => crate::register::proposal::check(conn, package, items),
        Proposal::Bricks { package } => crate::phrase::proposal::check(conn, package, items),
        Proposal::Styles { package } => crate::style_proposal::check(conn, package, items),
        Proposal::Canon { package } => super::canon::check_package(conn, config, package, items),
        Proposal::Playlists { package } => {
            crate::playlist::proposal::check(conn, &chat.profile_id, package, items)
        }
    }
}

/// The profile with the changes the person kept made on it as it is now,
/// and which they were, by place. A piece that moved since it was proposed
/// refuses the card: keeping what was proposed against another state would
/// quietly undo whoever moved it.
fn profile_kept(
    conn: &Connection,
    profile_id: &str,
    changes: &[crate::profile::piece::ProfileChange],
    overrides: &Overrides,
) -> Result<(crate::profile::config::ProfileConfig, Vec<u32>)> {
    use crate::profile::piece;
    let config = crate::profile::config_for(conn, profile_id)?;
    let document = serde_json::to_value(&config)?;
    let mut taken = Vec::new();
    let mut kept = Vec::new();
    for (index, change) in changes.iter().enumerate() {
        if !overrides.takes("change", index) {
            continue;
        }
        if piece::get(&document, &piece::steps(&change.path)?) != change.was.as_ref() {
            return Err(Error::refused("proposal.profileMoved").param("path", change.path.clone()));
        }
        taken.push(change.clone());
        kept.push(u32::try_from(index).unwrap_or(u32::MAX));
    }
    let (made, _) = piece::made(&config, &taken)?;
    Ok((made, kept))
}

/// Write what a checked proposal says, through the actions a hand uses.
fn keep(
    on: &On<'_>,
    body: &str,
    proposal: Proposal,
    client: Option<String>,
    outcome: &mut Outcome,
) -> Result<()> {
    let On {
        conn, overrides, ..
    } = *on;
    let items = overrides.items.as_deref();
    match proposal {
        Proposal::Version { role, label, from } => {
            text::version(on, body, role, label, from, outcome)?;
        }
        Proposal::Score {
            axes, note, vibe, ..
        } => text::judgement(on, axes, note, vibe, client, outcome)?,
        Proposal::Note {
            title,
            note_kind,
            attribution,
            shelf,
        } => {
            let packaged = PackagedNote {
                title,
                body: body.to_owned(),
                kind: note_kind,
                attribution,
            };
            notes::keep_one(on, packaged, shelf, outcome)?;
        }
        Proposal::Notes { notes } => notes::keep(on, notes, outcome)?,
        Proposal::Work(package) => package::keep(on, *package, client, outcome)?,
        Proposal::Scenes { scenes, change } => {
            let scenes = storyboard::taken(overrides, scenes, change);
            storyboard::keep(conn, &on.work_id()?, scenes, change, outcome)?;
        }
        Proposal::Release {
            release_id,
            fields,
            slot,
            ..
        } => release::keep(on, release_id, fields, slot, outcome)?,
        Proposal::Short {
            style,
            work_id,
            variant,
        } => short::keep(on, style, work_id, variant, outcome)?,
        Proposal::CoverIdeas { work_id, ideas, .. } => {
            boards::keep_ideas(on, work_id, ideas, outcome)?;
        }
        Proposal::Trials {
            work_id, trials, ..
        } => boards::keep_trials(on, work_id, trials, outcome)?,
        Proposal::Cards {
            work_id,
            board,
            cards,
            ..
        } => boards::keep_cards(on, work_id, &board, cards, outcome)?,
        Proposal::Batch { items } => many::keep_batch(on, items, client, outcome)?,
        Proposal::Media { items } => many::keep_media(on, items)?,
        Proposal::Month { items, terms, .. } => many::keep_month(on, items, terms, outcome)?,
        Proposal::Comment {
            channel,
            work_id,
            author,
            body,
            commented_on,
            ..
        } => {
            let new = overrides
                .comment
                .clone()
                .unwrap_or(crate::comment::NewComment {
                    channel,
                    body,
                    work_id,
                    author,
                    commented_on,
                    ..crate::comment::NewComment::default()
                });
            outcome.work_id = new.work_id.clone();
            outcome.comment = Some(super::comment::create(conn, new)?.id);
        }
        Proposal::Reply {
            comment_id,
            variants,
            ..
        } => {
            // The reply the person chose or wrote, else the first of the
            // three, else the whole answer (v0.162).
            let text = overrides
                .reply
                .clone()
                .or_else(|| {
                    overrides
                        .only("reply", variants)
                        .into_iter()
                        .next()
                        .map(|one| one.reply)
                })
                .unwrap_or_else(|| body.to_owned());
            super::comment::reply(conn, &comment_id, text.trim())?;
            outcome.comment = Some(comment_id);
        }
        // One edit of the profile, whatever was kept of it: the same
        // `profile.update` the editor makes, which one undo takes back.
        Proposal::Profile {
            profile_id,
            changes,
        } => {
            let (config, kept) = profile_kept(conn, &profile_id, &changes, overrides)?;
            if !kept.is_empty() {
                super::profile::update_config(conn, &profile_id, &config)?;
            }
            outcome.profile_changes = kept;
        }
        Proposal::Description { style_id } => {
            super::style::describe(conn, &style_id, body.trim())?;
            outcome.style_brick = Some(style_id);
        }
        Proposal::Canon { package } => {
            super::canon::keep_package(conn, package, items, outcome)?;
        }
        Proposal::Words { package } => {
            let kept = crate::register::proposal::keep(conn, package, items)?;
            outcome.terms = kept.terms;
            outcome.notes.extend(kept.phrases);
            outcome.unapplied = kept.unapplied;
        }
        Proposal::Bricks { package } => {
            outcome.style_bricks = crate::phrase::proposal::keep(conn, package, items)?;
        }
        Proposal::Styles { package } => {
            outcome.style_bricks = crate::style_proposal::keep(conn, package, items)?;
        }
        Proposal::CardPrompt { note_id, basis } => {
            super::canon::describe(conn, &note_id, Some(body.to_owned()), basis)?;
            outcome.cards.push(note_id);
        }
        // The summary becomes the card's free note (v0.142).
        Proposal::CardNote { note_id } => {
            super::note::update(
                conn,
                &note_id,
                crate::note::NotePatch {
                    body: Some(body.trim().to_owned()),
                    ..crate::note::NotePatch::default()
                },
            )?;
            outcome.cards.push(note_id);
        }
        // Into the trash, whence it comes back whole (v0.250). The work is
        // left out of the outcome: there is nothing to open or restate.
        Proposal::Discard(said) => {
            outcome
                .discarded
                .push(super::trash::discard(conn, Entity::Work, &said.work_id)?);
            outcome.work_id = None;
        }
        Proposal::Playlists { package } => {
            outcome.playlists = crate::playlist::proposal::keep(conn, package, items)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod batch_tests;
#[cfg(test)]
mod property_tests;
#[cfg(test)]
mod review_tests;
#[cfg(test)]
pub(crate) mod tests;
#[cfg(test)]
mod version_tests;
