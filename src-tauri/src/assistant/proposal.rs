//! Reading a structured result out of an answer.
//!
//! An action can ask for something the application knows how to act on — a
//! score along the profile's axes, say — rather than for prose. The assistant
//! still answers in text; what changes is that part of that text is a fenced
//! JSON block this module knows how to find.
//!
//! **The assistant never writes to the workspace.** It proposes, kilna shows
//! what was proposed, and a person applies it. That rule is the reason this is
//! a parser and not a writer: everything here turns text into something the
//! frontend can display next to an "apply" button, and nothing here touches the
//! database. Decided in v0.28 for versions, and it holds unchanged for scores.
//! What a person applies becomes rows in [`super::apply`] — the one place a
//! proposal is written, and the place that marks it applied.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::profile::config::{Label, ProfileConfig, WorkKind};

mod instruction;
mod read;

pub use instruction::*;
pub use read::*;

/// A proposal as a message stored it, read as it was meant - the one place
/// that knows the shapes older versions wrote.
///
/// Whatever was added to a shape since takes its default through serde; what
/// was renamed is put back here. A storyboard stored by v0.62 carried
/// `replace: true` where v0.64 writes `change: "replace"`, and is read as a
/// replacement, not as `add`.
pub fn read_stored(mut value: Value) -> serde_json::Result<Proposal> {
    if value.get("kind").and_then(Value::as_str) == Some("scenes")
        && value.get("replace").and_then(Value::as_bool) == Some(true)
        && value.get("change").is_none()
        && let Some(object) = value.as_object_mut()
    {
        object.insert("change".into(), Value::from("replace"));
    }
    serde_json::from_value(value)
}

/// One note of a [`Proposal::Notes`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct ProposedNote {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub title: Option<String>,
    /// The note itself. May be empty for a change that leaves the body as
    /// it is.
    #[serde(default)]
    pub body: String,
    /// The profile's kind of note; the plain note when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub attribution: Option<String>,
    /// The shelf a phrase goes on, by name; made when there is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub shelf: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// Who may read it: public, internal, or only inside the works.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub layer: Option<crate::canon::Layer>,
    /// The note this changes, by id. Absent, a new note.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub note: Option<String>,
    /// The work a new note arose at, by id (v0.145, FR-09 9.3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub origin_work_id: Option<String>,
    /// The work a note that is there is moved to, by id (v0.171).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub to_work_id: Option<String>,
    /// That work's title, for a person to read. Shown, never read back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub to_work: Option<String>,
    /// A note that is there is taken off its work, to stand on none.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub off_work: bool,
    /// What that note held when the change was proposed, for a person to
    /// read was against becomes. Shown, never read back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub before: Option<NoteBefore>,
}

/// A note as it stood when a change to it was proposed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct NoteBefore {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub title: Option<String>,
    pub body: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// Its kind then (v0.171): what a change of kind is read against.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub kind: Option<String>,
    /// The title of the work it stood on then; none for a note on no work.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub work: Option<String>,
}

/// What an answer proposed, if anything.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Proposal {
    /// Values along the profile's scoring axes.
    Score {
        /// Axis key to value, already checked against the profile.
        axes: Map<String, Value>,
        /// The assistant's reasoning, when it gave any.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        note: Option<String>,
        /// Axes the answer named that the profile does not have, and axes of
        /// the profile the answer skipped. Shown rather than hidden: a
        /// proposal that only half fits is worth applying, but not silently.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        unknown: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        missing: Vec<String>,
        /// What the work feels like, as the answer read it (FR-02): words of
        /// the profile's lines, kept only where the author said nothing.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        vibe: Option<crate::work::Vibe>,
        /// The words the answer said of the vibe that the profile does not
        /// have (v0.169): left out of `vibe`, and named rather than dropped
        /// in silence.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(optional, as = "Option<Vec<String>>")]
        vibe_dropped: Vec<String>,
    },
    /// A new version in a role. The text itself is the message body — that
    /// is what *insert as version* keeps, verbatim — so the proposal carries
    /// only where it goes. Made by an agent outside the window (`kilna --mcp`).
    Version {
        role: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        /// The version the text was written from, when the agent rewrote one
        /// (ADR 0055): kept as the new version's parent if it is still a
        /// version of the work in the role the text lands in.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<String>,
    },
    /// A note, on the chat's work or on nothing in particular; the body is
    /// the message body. Made by an agent outside the window. Its kind is the
    /// profile's - a phrase or a note (ADR 0064) - the plain note when it
    /// says none; a phrase may say whose words it is and the shelf it goes
    /// on, made when there is none.
    Note {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        /// Named apart from the proposal's own `kind`, its tag.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        note_kind: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        attribution: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        shelf: Option<String>,
    },
    /// Notes, several at once or one that says more than its words: tags,
    /// a layer, or a note it changes rather than a new one (v0.116, FR-08
    /// 8.2). Kept whole or note by note (`note:N`). Made by an agent outside
    /// the window; the message body is a rendering of them a person reads.
    Notes { notes: Vec<ProposedNote> },
    /// A whole work, or a package of changes to one: the fields of the
    /// overview, versions by role, a score, notes — applied together with one
    /// click. Made by an agent outside the window.
    ///
    /// Which of the two it is comes from the chat the message is in: a chat
    /// on a work receives packages for that work, a chat on nothing receives
    /// new works, which then need `title` and `kind`. The texts travel here
    /// rather than in the message body, because there are several; the body
    /// is a rendering of the package a person reads before applying it.
    Work(Box<WorkPackage>),
    /// Changes of the space's profile, piece by piece (v0.187, ADR 0107):
    /// each the piece at a path as it stood when proposed and what it
    /// becomes, kept one by one (`change:N`) as one edit of the profile. Made
    /// by an agent outside the window.
    Profile {
        profile_id: String,
        changes: Vec<crate::profile::piece::ProfileChange>,
    },
    /// A storyboard for the chat's work: scenes added after the last, the
    /// whole board replaced, or numbered scenes revised in place. Made by
    /// an agent outside the window, or by an action of the Scenes tab.
    ///
    /// Its own variant rather than a package with only scenes, because the
    /// decision is different: *add to the board* keeps what is there,
    /// *replace the board* takes the rest to the trash, *revise* touches
    /// only the numbers it names — and the button has to say which. The
    /// body is a rendering of the board a person reads first.
    Scenes {
        scenes: Vec<PackagedScene>,
        /// What the proposal does to the board that is there.
        #[serde(default)]
        change: BoardChange,
    },
    /// A comment read off a screenshot, waiting to be kept. The channel and
    /// the work come from where the screenshot was pasted, not from the
    /// answer: the picture cannot say which channel it is, and a model asked
    /// to repeat a word back is a model that can repeat it wrong.
    Comment {
        channel: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        work_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        author: Option<String>,
        body: String,
        /// The day it was written, when the picture showed one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        commented_on: Option<String>,
        /// What the picture says it was written under — a video's title —
        /// when no work was given: a hint for choosing one, never a key.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        about: Option<String>,
    },
    /// A reply to one comment; the text is the message body, the way a
    /// version's is - or, since v0.162 (FR-22 22.3), three ways to answer
    /// in the commenter's language, each with its translation into the
    /// window's, the comment's own translation and what in it is cultural.
    Reply {
        comment_id: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(optional, as = "Option<Vec<ReplyVariant>>")]
        variants: Vec<ReplyVariant>,
        /// The comment in the window's language.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        translation: Option<String>,
        /// Sarcasm, slang, a reference - what a literal reading misses.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        context: Option<String>,
        /// The commenter's language, as the answer named it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        language: Option<String>,
    },
    /// A style brick's description; the text is the message body.
    Description { style_id: String },
    /// Cards, facts and relations for the canon (ADR 0043), read and checked
    /// against the profile and the canon as it stood - from a work's text,
    /// from selected lines, from a card's own note, or from an agent. Kept
    /// whole or item by item.
    Canon {
        package: crate::canon::proposal::Package,
    },
    /// Words for the record (ADR 0052): for the bank and its blocks, ways of
    /// singing, terms for the register, the works a meaning is in - from an
    /// agent, an action, or kilna reading the owner's texts. Kept whole or
    /// word by word.
    Words {
        package: crate::register::proposal::WordsPackage,
    },
    /// Bricks for the dictionary (v0.94): phrases a text says that the
    /// dictionary did not know, each with its type and what it means - from
    /// "Explain". Kept whole or brick by brick.
    /// Styles of any type for the dictionary, new and rewritten, with their
    /// contracts (v0.134): an agent's `propose_style`.
    Styles {
        package: crate::style_proposal::StylesPackage,
    },
    Bricks {
        package: crate::phrase::proposal::BricksPackage,
    },
    /// What the space's shorts look like - the style whole, to stand in
    /// place of the one there - or the variant one short is to wear, or both
    /// (v0.168): an agent's `propose_short`.
    Short {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional, as = "Option<crate::profile::config::ShortStyle>")]
        style: Option<Box<crate::profile::config::ShortStyle>>,
        /// The short whose variant is proposed, with the variant's key.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        work_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        variant: Option<String>,
    },
    /// The description a picture generator is given for a card; the text is
    /// the message body. `basis` is the fingerprint of the facts it was
    /// written against, so facts changed while it was written show it stale.
    CardPrompt {
        note_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        basis: Option<String>,
    },
    /// The summary of a card, gathered from its facts (v0.142); the text is
    /// the message body, kept as the card's free note.
    CardNote { note_id: String },
    /// What a release goes out under - its title, description, tags, the
    /// comment pinned under it - by the release kind's field keys, already
    /// held to the fields the kind names and tidied to their shape (v0.86).
    /// Written by the release's own action, or by an agent outside the
    /// window (`propose_release`).
    Release {
        release_id: String,
        fields: Map<String, Value>,
        /// Keys the answer named that the release kind does not have, shown
        /// rather than dropped silently.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        unknown: Vec<String>,
        /// Names the answer gave for playlists that are none of the space's
        /// (v0.251): said, since a release is put only where there is a
        /// playlist to put it in.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(optional, as = "Option<Vec<String>>")]
        unknown_playlists: Vec<String>,
        /// When it goes out, booked otherwise than it stands - its day, its
        /// hour, whose clock the hour is on (v0.250). One thing to keep,
        /// named [`SLOT`] beside the fields.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        slot: Option<ProposedSlot>,
    },
    /// A work to move to the trash, with why (v0.250): made by an agent
    /// outside the window (`propose_discard`), into the chat named after it
    /// rather than one on the work - a chat on a work goes to the trash with
    /// it, and the answer has to outlive what it was about.
    Discard(Box<ProposedDiscard>),
    /// Playlists made, changed and filled (v0.252, ADR 0147): an agent's
    /// `propose_playlists`, into the chat named after it. Kept whole or in
    /// part, down to one release in one playlist.
    Playlists {
        package: crate::playlist::proposal::PlaylistsPackage,
    },
    /// Ideas for a publication's cover, each a concept already read against
    /// the workspace (v0.89, ADR 0050). Written by the board's own action -
    /// and then put on the board as soon as it comes - or by an agent outside
    /// the window (`propose_cover`), which waits for the person.
    CoverIdeas {
        work_id: String,
        ideas: Vec<crate::cover::idea::Packaged>,
        /// What the answer named that the workspace does not have, left out
        /// of its idea and said rather than dropped silently.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        dropped: Vec<crate::cover::idea::Dropped>,
    },
    /// Trials for an experiment's board, each already read against the
    /// workspace (v0.95, ADR 0061). Written by the board's own action - and
    /// then put on the board as soon as it comes - or by an agent outside the
    /// window (`propose_trials`), which waits for the person.
    Trials {
        work_id: String,
        trials: Vec<crate::lab::answer::Packaged>,
        /// What the answer named that the workspace does not have, left out
        /// of its trial and said rather than dropped silently.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        dropped: Vec<crate::lab::answer::Dropped>,
    },
    /// Cards for a board of a work's conception - scenarios, sources - each
    /// in the fields of a kind the board holds (v0.99, ADR 0065). Written by
    /// the board's own action - and then put on the board as soon as it
    /// comes - or by an agent outside the window (`propose_cards`), which
    /// waits for the person.
    Cards {
        work_id: String,
        /// The board, by its key in the profile.
        board: String,
        cards: Vec<crate::board::answer::Packaged>,
        /// Where the answer says the next run could dig, shown on the board
        /// as words to click.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        directions: Vec<String>,
        /// What the answer named that the board does not have, left out of
        /// its card and said rather than dropped silently.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        dropped: Vec<crate::board::answer::Dropped>,
        /// The pages the run opened on the way (v1.36). None for an agent's
        /// proposal: what it read is not kilna's to know.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pages: Vec<String>,
        /// Proofs taken off the cards: the run never opened them.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        unopened: Vec<String>,
    },
    /// A month's drafts written in one pass (v0.153, FR-20 20.4): for each
    /// work its title, its fields and its texts, and the items of the bank
    /// it takes - read against the space's quotas before it is applied, and
    /// applied together, one undo. Made by an agent outside the window
    /// (`propose_batch_prompts`), into the chat named after it.
    Month {
        /// The collection the month gathers in, when it has one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        collection_id: Option<String>,
        /// The month itself, `YYYY-MM`, when the works are read by their days.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        month: Option<String>,
        items: Vec<MonthItem>,
        /// Terms the month spends, for the register: a title word, a motif
        /// of a cover, a sound - kept when the month is applied.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(optional, as = "Option<Vec<MonthTerm>>")]
        terms: Vec<MonthTerm>,
    },
    /// Files an assistant beside kilna made - takes from a music generator,
    /// pictures from an image one - each for a work and as what (v0.156,
    /// FR-21 21.1 p.4). Applied, each is checked, moved into its work's
    /// folder under a name of the work's and given its role. Made by
    /// `propose_media`, into the chat named after the agent.
    Media { items: Vec<MediaItem> },
    /// Many proposals in one, each on its own work or on none (v0.184, ADR
    /// 0104): an agent's `propose_batch`, into the chat named after it.
    /// Applied whole - one gesture, one undo - or item by item (`item:N`),
    /// the items left out turned down with it.
    Batch { items: Vec<BatchedProposal> },
}

/// One proposal of a [`Proposal::Batch`]: what its own tool would have put in
/// a chat on its work, kept here instead.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
pub struct BatchedProposal {
    /// The work it is on; none for a new work, a note on nothing, the canon.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub work_id: Option<String>,
    /// That work's title, for the card. Shown, never read back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub work_title: Option<String>,
    /// The tool that proposed it: `propose_note`, `propose_version`.
    pub tool: String,
    pub proposal: Box<Proposal>,
    /// The text its message would have carried: a version's or a note's own
    /// words, kept verbatim; a rendering of a package a person reads.
    pub body: String,
    /// The agent's word on it, when it gave one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub note: Option<String>,
}

/// What a person keeps a proposed slot of a release by, beside the keys of
/// its fields: a field's key is a word of the profile's and has no colon.
pub const SLOT: &str = "release:slot";

/// When a release goes out, as it is booked and as it would be (v0.250).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct ProposedSlot {
    pub was: crate::release::ReleaseSlot,
    pub becomes: crate::release::ReleaseSlot,
}

/// A work an agent says belongs in the trash, with what a person weighs it
/// by: whether kilna has it out, and what was made from it (v0.250).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct ProposedDiscard {
    pub work_id: String,
    pub work_title: String,
    pub work_kind: String,
    /// Why, in the agent's words.
    pub reason: String,
    /// The day kilna has it out on, when it does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub out_on: Option<String>,
    /// The link its release keeps.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub url: Option<String>,
    /// The titles of the works made from it, which stay.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<String>>")]
    pub source_of: Vec<String>,
}

/// One file of a media proposal.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
pub struct MediaItem {
    pub work_id: String,
    /// What the work is called, for the card that shows the proposal.
    pub work_title: String,
    /// Where the file lies now, whole.
    pub path: String,
    pub role: crate::actions::media::MediaRole,
    /// Given a name of the work's; kept as it is named otherwise.
    #[serde(default = "yes")]
    pub rename: bool,
    /// Why the file is this work's - what a picture shows that its cover
    /// prompt asks for (v0.157).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub reason: Option<String>,
    /// How sure the one who matched it is, from 0 to 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub confidence: Option<f64>,
}

fn yes() -> bool {
    true
}

/// A term a month's proposal adds to the register.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
pub struct MonthTerm {
    pub word: String,
    /// Where it is looked for: the lyric unless said.
    #[serde(default)]
    #[ts(optional, as = "Option<crate::register::TermScope>")]
    pub scope: crate::register::TermScope,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub note: Option<String>,
}

/// One work of a month's proposal.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
pub struct MonthItem {
    pub work_id: String,
    /// What the work is called now, for the card that shows the proposal.
    pub work_title: String,
    /// The title it is given, when it is renamed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub title: Option<String>,
    /// Overview field key to value, checked against the profile.
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub fields: Map<String, Value>,
    /// Texts by role - a Suno prompt, a lyric - each the role's current.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub versions: Vec<PackagedVersion>,
    /// The items of the space's banks it takes, by fact id: each marked used
    /// by the work on its planned day when the month is applied.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bank: Vec<String>,
}

impl MonthItem {
    /// What the item would write, by field as the quotas name fields: its
    /// title, its fields, its texts by role.
    pub fn proposed(&self) -> Map<String, Value> {
        let mut out = self.fields.clone();
        if let Some(title) = &self.title {
            out.insert("title".into(), Value::String(title.clone()));
        }
        for version in &self.versions {
            out.insert(version.role.clone(), Value::String(version.body.clone()));
        }
        out
    }
}

/// What a scenes proposal does to the board already on the work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
pub enum BoardChange {
    /// The scenes go after the last; the board is otherwise untouched.
    #[default]
    Add,
    /// The scenes are the whole board: a scene with the same number is
    /// rewritten in place, the rest of the old board goes to the trash, and
    /// numbers without a scene yet are created.
    Replace,
    /// Only the scenes named by number change, and only in what the
    /// proposal says about them: a field left out is kept, the blocks are
    /// set together when given. The rest of the board is untouched.
    Revise,
}

impl BoardChange {
    /// The value as it is written in `produces` and in the tool's argument.
    pub fn as_str(self) -> &'static str {
        match self {
            BoardChange::Add => "add",
            BoardChange::Replace => "replace",
            BoardChange::Revise => "revise",
        }
    }

    /// `add`, `replace` or `revise`; anything else is none.
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim() {
            "add" => Some(BoardChange::Add),
            "replace" => Some(BoardChange::Replace),
            "revise" => Some(BoardChange::Revise),
            _ => None,
        }
    }
}

/// A scene inside a proposal: the fields of a row, already checked against
/// the kind's words — the shot type, the layer and the block keys are the kind's, and
/// the span is a span.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
pub struct PackagedScene {
    /// The number on the board; after the last when omitted on an added
    /// scene, and in order from 1 on a replaced board.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starts_at: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ends_at: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shot_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Prompt blocks by the kind's `scene_blocks` key.
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub blocks: Map<String, Value>,
    /// The scene's own bricks over the clip's cover, by id (v0.134).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub cover_bricks: Option<crate::cover::Bricks>,
    /// The movements of the shot, by brick id (v0.134).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub motion_bricks: Option<Vec<String>>,
    /// What the shot is of, and what its accent and ground are to it
    /// (v0.174): said by `subject`, `disc` and `ground`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub staging: Option<crate::scene::SceneStaging>,
}

/// An item of a bank inside a package.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct PackagedItem {
    pub fact_id: String,
    /// What the item is called, for a person to read. Shown, never read back.
    pub name: String,
}

/// A version inside a package: the text travels with it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
pub struct PackagedVersion {
    pub role: String,
    pub body: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// The version of the work this text was written from, as on a single
    /// version proposal (ADR 0055).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
}

/// A release inside a package: the kind it ships as, when, and what it says
/// about itself.
///
/// The fields are checked against the release kind's own, so a package cannot
/// leave a value under a key no box will ever show. A date is optional: a
/// release with none is queued, which is what "plan this, I will find it a
/// day" means.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
pub struct PackagedRelease {
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scheduled_at: Option<String>,
    /// `HH:MM` it goes out at, and whose clock it is on (v0.250).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub scheduled_time: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub time_zone: Option<String>,
    /// The work has its release already, booked so when this was proposed:
    /// what is said here is written into it, and what is not stays (v1.22).
    /// None plans a release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub was: Option<crate::release::ReleaseSlot>,
    /// Field key to value, already checked against the release kind.
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub fields: Map<String, Value>,
    /// Field keys the package named that this release kind does not have.
    /// Shown rather than hidden, the way a work's unknown fields are: a
    /// proposal that only half fits is worth applying, but not silently.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unknown_fields: Vec<String>,
    /// Names it gave for playlists that are none of the space's (v0.251).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<String>>")]
    pub unknown_playlists: Vec<String>,
}

impl PackagedRelease {
    /// When the release goes out once this is kept: what is said, over what
    /// it is booked for when the work has it already.
    pub fn slot(&self) -> crate::release::ReleaseSlot {
        let was = self.was.clone().unwrap_or_default();
        crate::release::ReleaseSlot {
            day: self.scheduled_at.clone().or(was.day),
            time: self.scheduled_time.clone().or(was.time),
            zone: self.time_zone.clone().or(was.zone),
        }
    }
}

/// What a package holds (ADR 0016): a whole work, or changes to one. Boxed
/// in [`Proposal::Work`] since v0.186: it is many times the size of any other
/// proposal, and a proposal is passed whole wherever it goes.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ts_rs::TS)]
pub struct WorkPackage {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The kind of the new work. Not `kind`: that name is the tag that
    /// says which variant this is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work_kind: Option<String>,
    /// Overview field key to value, already checked against the profile.
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub fields: Map<String, Value>,
    /// Field keys the package named that the profile does not have.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unknown_fields: Vec<String>,
    /// What the work feels like (FR-02). On a new work it is its own; on
    /// one that has a vibe the author said, it is left alone. Boxed: a
    /// package is the largest proposal there is, and most carry none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<crate::work::Vibe>")]
    pub vibe: Option<Box<crate::work::Vibe>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub versions: Vec<PackagedVersion>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score: Option<Marks>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<PackagedNote>,
    /// The storyboard of a new video, or scenes added to an existing
    /// one's board. Only for a kind that has a storyboard.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scenes: Vec<PackagedScene>,
    /// Releases to plan, with what each goes out as. An agent that has
    /// just written a video's board is the one that knows what its
    /// description should say, and making it propose the release
    /// separately would mean a second round trip for one half of one
    /// thought.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub releases: Vec<PackagedRelease>,
    /// Trials for an experiment's board, by series, each naming the one
    /// it varies (v0.95, ADR 0061). Only for a kind that is a lab.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub trials: Vec<crate::lab::answer::Packaged>,
    /// Cards for the boards of the work's conception, board by board -
    /// a new song arrives with its research (v0.100, ADR 0066). Only on
    /// boards the kind lays out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub boards: Vec<PackagedBoard>,
    /// The items of the space's banks the work takes, each marked used
    /// by it on the day it stands on when the package is applied
    /// (v0.179) - as a month's items are.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<PackagedItem>>")]
    pub bank: Vec<PackagedItem>,
    /// What the package changes about the work that is there - its title,
    /// marks, tags, stage, vibe, star, status, tier, collection, the
    /// version that stands for a role - each as it is and as it would
    /// become, kept one by one (`property:N`, v0.185, ADR 0105).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<super::property::PropertyChange>>")]
    pub properties: Vec<super::property::PropertyChange>,
    /// What the agent said about those that kilna left out, and why: a
    /// mark or a stage the profile does not have, a status kilna derives.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<crate::error::Reason>>")]
    pub properties_left_out: Vec<crate::error::Reason>,
    /// The work a new work is made from, and as what - a short from its
    /// clip, a clip from its song (v0.186, ADR 0106). Made as **Make
    /// from** makes it: the fields its kind shares, the numbered title,
    /// the link, and the release its kind goes out through.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub from: Option<PackagedFrom>,
    /// The stretches of a source the work is cut from, in seconds on the
    /// source's timeline, in the order they are spliced (v0.186).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<PackagedCut>>")]
    pub cuts: Vec<PackagedCut>,
    /// Ideas for the work's cover, read as `propose_cover` reads them
    /// (v0.186).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<crate::cover::idea::Packaged>>")]
    pub ideas: Vec<crate::cover::idea::Packaged>,
    /// What those ideas named that the workspace does not have, left out
    /// and said.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<crate::cover::idea::Dropped>>")]
    pub ideas_dropped: Vec<crate::cover::idea::Dropped>,
}

/// The work a new work is made from, inside a package (v0.186).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct PackagedFrom {
    pub work_id: String,
    pub work_title: String,
    /// What the link says the source is to it: `donor` unless said.
    pub role: String,
    /// The title the new work is given when the package names none - the
    /// kind's made title as it reads when proposed; numbered again when
    /// kept.
    pub made_title: String,
}

/// A stretch of a source a work is cut from, inside a package (v0.186).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
pub struct PackagedCut {
    pub source_id: String,
    pub source_title: String,
    /// Seconds on the source's timeline, from its start.
    pub starts_at: f64,
    pub ends_at: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub label: Option<String>,
}

/// Cards for one board of a work's conception, inside a package.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
pub struct PackagedBoard {
    /// The board, by its key in the profile.
    pub board: String,
    pub cards: Vec<crate::board::answer::Packaged>,
}

/// A note inside a package: a note or a phrase of the work (ADR 0064).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
pub struct PackagedNote {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub body: String,
    /// The profile's kind of note; the plain note when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub kind: Option<String>,
    /// Whose words a phrase is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub attribution: Option<String>,
}

/// Marks along the axes, checked against the kind — the inside of a score
/// proposal, reused by a package.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
pub struct Marks {
    pub axes: Map<String, Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unknown: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub missing: Vec<String>,
}

/// One way to answer a comment (v0.162).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
pub struct ReplyVariant {
    /// The reply, in the commenter's language.
    pub reply: String,
    /// It in the window's language.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub translation: Option<String>,
}

#[cfg(test)]
mod instruction_tests;
#[cfg(test)]
mod tests;
