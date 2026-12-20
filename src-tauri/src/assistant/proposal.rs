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

/// The shape an answer is asked to produce.
#[derive(Debug, Clone, Deserialize)]
struct RawScore {
    #[serde(default)]
    axes: Map<String, Value>,
    #[serde(default)]
    note: Option<String>,
    #[serde(default)]
    vibe: Option<crate::work::Vibe>,
}

/// What a scoring action appends to its prompt.
///
/// Spelled out rather than left to the model's judgement: the block has to be
/// findable, and "reply with JSON" produces a different shape every time. The
/// axes are named with their scales because a number without its ceiling is
/// meaningless — 7 out of 10 and 7 out of 100 are different opinions. And
/// they are named with everything else the profile says about them — the
/// label, the question the axis asks, the marks of its rubric, its weight —
/// because that is the judgement the author wrote down, and a model handed
/// only `"hook": <0-10>` judges by its own. The tiers follow, so the answer
/// knows what its total means.
pub fn scoring_instruction(config: &ProfileConfig, kind: &str) -> String {
    let vocabulary = config.vocabulary(kind);

    let mut guide = String::new();
    for axis in &vocabulary.axes {
        guide.push_str(&format!(
            "- `{}` — {} (0 to {}, weight {})",
            axis.key, axis.label, axis.scale, axis.weight
        ));
        if let Some(description) = axis
            .description
            .as_ref()
            .map(Label::as_str)
            .filter(|d| !d.trim().is_empty())
        {
            guide.push_str(&format!(": {}", description.trim()));
        }
        guide.push('\n');
        if !axis.options.is_empty() {
            let options = axis
                .options
                .iter()
                .map(|option| format!("{} = {}", option.value, option.label))
                .collect::<Vec<_>>()
                .join("; ");
            guide.push_str(&format!("  answers: {options}\n"));
        }
        for mark in &axis.rubric {
            guide.push_str(&format!("  {} — {}\n", mark.at, mark.label));
        }
    }

    let tiers = if vocabulary.tiers.is_empty() {
        String::new()
    } else {
        let mut sorted: Vec<_> = vocabulary.tiers.iter().collect();
        sorted.sort_by(|a, b| {
            b.min
                .partial_cmp(&a.min)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        format!(
            "\nThe total is the weighted mean of the axes on a 0–100 scale; the tiers are: {}.\n",
            sorted
                .iter()
                .map(|tier| format!("{} from {}", tier.label, tier.min))
                .collect::<Vec<_>>()
                .join(", ")
        )
    };

    let shape = vocabulary
        .axes
        .iter()
        .map(|axis| format!("  \"{}\": <0-{}>", axis.key, axis.scale))
        .collect::<Vec<_>>()
        .join(",\n");

    // What it feels like (FR-02), asked beside the marks and never in
    // their place: the words of the profile's three lines, any of which may
    // be left out. Kept only where the author has said nothing themselves.
    let axes = config.vibe();
    let words = |keys: Vec<&str>| keys.join(" | ");
    let vibe_shape = format!(
        ",\n  \"vibe\": {{ \"mood\": \"{}\", \"character\": \"{}\", \"complexity\": \"{}\" }}",
        words(axes.moods.iter().map(|m| m.key.as_str()).collect()),
        words(axes.characters.iter().map(|c| c.key.as_str()).collect()),
        words(axes.complexities.iter().map(|c| c.key.as_str()).collect()),
    );

    format!(
        "\n\nJudge it along these axes, exactly as the profile defines them:\n\n{guide}{tiers}\n\
         End your reply with a fenced json block, exactly this shape and \
         nothing else inside it:\n\n```json\n{{\n  \"axes\": {{\n{shape}\n  }},\n  \
         \"note\": \"one sentence on why\"{vibe_shape}\n}}\n```\n\nSay whatever you like \
         above the block. Use every axis listed and no others. The `vibe` is what \
         the work feels like: one word from each list, or leave out a line you \
         cannot tell."
    )
}

/// What an action that refines a conception appends to its prompt: the idea
/// as one paragraph for its field, when the kind has one, and the brief set
/// straight under the headings it was written in (ADR 0065).
pub fn conception_instruction(idea: Option<&str>, brief: &str) -> String {
    let idea_line = match idea {
        Some(label) => format!("  \"idea\": \"the {label}, two to four sentences\",\n"),
        None => String::new(),
    };
    format!(
        "\n\nEnd your reply with a fenced json block, exactly this shape and nothing else \
         inside it:\n\n```json\n{{\n{idea_line}  \"brief\": \"the {brief}, set straight, in \
         markdown, under the headings it was written in\"\n}}\n```\n\nSay whatever you like \
         above the block."
    )
}

/// The idea and the brief a refining answer proposes: the fenced block's two
/// texts, either of which may be missing. None when the answer holds no
/// block, or the block says nothing.
pub fn read_conception(body: &str) -> Option<(Option<String>, Option<String>)> {
    let block = fenced_json(body)?;
    let raw: Value = serde_json::from_str(&block).ok()?;
    let text = |key: &str| {
        raw.get(key)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_owned)
    };
    let (idea, brief) = (text("idea"), text("brief"));
    (idea.is_some() || brief.is_some()).then_some((idea, brief))
}

/// What an action that produces a version appends to its prompt.
///
/// The whole answer is what gets kept, verbatim, so the model is told not to
/// wrap it: a preamble or a closing question would become part of the text.
pub fn version_instruction(role_label: &str) -> String {
    format!(
        "\n\nYour whole reply is kept as the {role_label}, word for word: write only it — no \
         preamble, no closing question, no fences around the whole."
    )
}

/// What an action that reads a comment off a screenshot appends to its prompt.
///
/// `today` is given because a screenshot says "3 weeks ago", and turning that
/// into a day needs to know which day it is now.
pub fn comment_instruction(today: &str) -> String {
    format!(
        "\n\nToday is {today}. End your reply with a fenced json block, exactly this shape and \
         nothing else inside it:\n\n```json\n{{\n  \"author\": \"<the name shown, or null>\",\n  \
         \"text\": \"<the comment, word for word, in its own language>\",\n  \
         \"day\": \"<YYYY-MM-DD it was written, or null>\",\n  \
         \"about\": \"<the title of what it was written under, if the picture shows it, or null>\"\n}}\n```\n\n\
         Copy the text exactly: do not translate it, correct it or shorten it. A relative time \
         (\"3 weeks ago\") becomes the day it means; leave `day` null when the picture shows none. \
         If the picture holds several comments, take the one that is not a reply."
    )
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

/// What a reply action appends to its prompt since v0.162 (FR-22 22.3): three
/// replies in the commenter's language, each translated into `language`, the
/// comment translated and its cultural context said - all in one block the
/// window lays out to choose from.
pub fn replies_instruction(language: &str) -> String {
    format!(
        "\n\nWrite three replies that answer the comment in different ways - each in the \
         language the comment is written in, as the channel speaks: live speech, no long \
         dashes, never repeating the commenter's words back at them. Then translate the \
         comment and each reply into {language}, and say in {language} what in the comment a \
         literal reading misses - sarcasm, slang, a reference - or leave it empty. Answer with \
         one ```json block and nothing else:\n\n```json\n{{\"language\": \"<the comment's \
         language>\", \"translation\": \"<the comment in {language}>\", \"context\": \"<what \
         is cultural, or empty>\", \"variants\": [{{\"reply\": \"<a reply>\", \"translation\": \
         \"<it in {language}>\"}}, {{...}}, {{...}}]}}\n```"
    )
}

/// The proposal a reply's answer makes: three replies when it holds the
/// block (v0.162), the whole answer as the one reply otherwise.
pub fn read_reply(body: &str, comment_id: &str) -> Proposal {
    let plain = || Proposal::Reply {
        comment_id: comment_id.to_owned(),
        variants: Vec::new(),
        translation: None,
        context: None,
        language: None,
    };
    let Some(block) = fenced_json(body) else {
        return plain();
    };
    let Ok(raw) = serde_json::from_str::<Map<String, Value>>(&block) else {
        return plain();
    };
    let text = |key: &str| {
        raw.get(key)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
    };
    let variants: Vec<ReplyVariant> = raw
        .get("variants")
        .and_then(Value::as_array)
        .map(|all| {
            all.iter()
                .filter_map(|one| {
                    let reply = one.get("reply").and_then(Value::as_str)?.trim().to_owned();
                    (!reply.is_empty()).then(|| ReplyVariant {
                        reply,
                        translation: one
                            .get("translation")
                            .and_then(Value::as_str)
                            .map(str::trim)
                            .filter(|said| !said.is_empty())
                            .map(str::to_owned),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    if variants.is_empty() {
        return plain();
    }
    Proposal::Reply {
        comment_id: comment_id.to_owned(),
        variants,
        translation: text("translation"),
        context: text("context"),
        language: text("language"),
    }
}

/// What an action that writes a release's metadata appends to its prompt.
///
/// Every field the release kind names is listed with its word, its hint and
/// its limit, in the order the profile gives them, because a key the kind
/// does not have is dropped on the way in and a model handed only `{}`
/// invents its own. The shape is the one `propose_release` takes from an
/// agent, so both arrive as the same proposal. The `playlists` are the
/// space's own, which a field of them chooses among.
pub fn release_instruction(
    fields: &[crate::profile::config::ReleaseField],
    playlists: &[crate::playlist::Playlist],
) -> String {
    let mut listed = String::new();
    for field in fields {
        // None to choose among, and nothing to ask.
        if field.is_playlists() && playlists.is_empty() {
            continue;
        }
        listed.push_str(&format!("- `{}`: {}", field.key, field.label));
        match field.field_type {
            crate::profile::config::ReleaseFieldType::Line => listed.push_str(" (one line)"),
            crate::profile::config::ReleaseFieldType::Text => listed.push_str(" (paragraphs)"),
            crate::profile::config::ReleaseFieldType::Tags => {
                listed.push_str(" (words separated by commas)");
            }
            crate::profile::config::ReleaseFieldType::Playlists => {
                listed.push_str(
                    " (names of the playlists below that it belongs in, separated by commas)",
                );
            }
        }
        if let Some(hint) = &field.hint {
            listed.push_str(&format!(" — {hint}"));
        }
        if let Some(limit) = field.limit {
            listed.push_str(&format!(" At most {limit} characters."));
        }
        listed.push('\n');
        if field.is_playlists() {
            for one in playlists {
                listed.push_str(&format!("  - {}\n", one.line()));
            }
        }
    }
    format!(
        "\n\nEnd your reply with a fenced json block, exactly this shape - one key per field \
         below, each holding the text it goes out under:\n\n```json\n{{\n  \"fields\": {{ \
         \"<key>\": \"<text>\" }}\n}}\n```\n\nThe fields:\n{}\nWrite every field. Write in the \
         language the work itself is in, not the language of these instructions.",
        listed.trim_end()
    )
}

/// Find what a release goes out under in an answer.
///
/// Accepts the block the instruction asks for - `{"fields": {...}}` - and the
/// bare object a model sometimes writes instead, since both say the same
/// thing. Only the kind's own keys are kept, each tidied to its shape (a line
/// stays one line, tags lose repeats); a key the kind does not name is listed
/// in `unknown`. An answer that fills no field at all is refused with the
/// reason: an empty proposal is a button that does nothing.
pub fn read_release(
    body: &str,
    release_id: &str,
    fields: &[crate::profile::config::ReleaseField],
) -> std::result::Result<Proposal, String> {
    let block = fenced_json(body).ok_or("the answer holds no json block")?;
    let raw: Value =
        serde_json::from_str(&block).map_err(|err| format!("the block is not JSON: {err}"))?;
    release_from_value(&raw, release_id, fields)
}

/// A release's fields read out of the value an answer gave. See
/// [`read_release`]. What it left empty it had nothing to say of.
fn release_from_value(
    raw: &Value,
    release_id: &str,
    fields: &[crate::profile::config::ReleaseField],
) -> std::result::Result<Proposal, String> {
    let (kept, unknown) = release_words(raw, fields, false)?;
    if kept.is_empty() {
        return Err("the block fills none of the release's fields".to_owned());
    }
    Ok(Proposal::Release {
        release_id: release_id.to_owned(),
        fields: kept,
        unknown,
        unknown_playlists: Vec::new(),
        slot: None,
    })
}

/// A release's fields as `raw` says them, each a text tidied to its shape,
/// and the keys its kind does not have. With `clears`, a field said empty -
/// `""`, `[]`, null - is kept as an empty text: an agent that names a field
/// and leaves it empty is clearing it (v0.250), where an answer that fills a
/// form leaves empty what it had no words for.
pub fn release_words(
    raw: &Value,
    fields: &[crate::profile::config::ReleaseField],
    clears: bool,
) -> std::result::Result<(Map<String, Value>, Vec<String>), String> {
    let object = raw
        .get("fields")
        .and_then(Value::as_object)
        .or_else(|| raw.as_object())
        .ok_or("the block is not an object of fields")?;
    let mut kept = Map::new();
    let mut unknown = Vec::new();
    for (key, value) in object {
        let Some(field) = fields.iter().find(|field| field.key == *key) else {
            unknown.push(key.clone());
            continue;
        };
        let text = match value {
            Value::String(text) => text.clone(),
            Value::Array(items) => items
                .iter()
                .map(|item| match item {
                    Value::String(text) => text.clone(),
                    other => other.to_string(),
                })
                .collect::<Vec<_>>()
                .join(", "),
            Value::Null => String::new(),
            other => other.to_string(),
        };
        let text = crate::release_meta::tidy(&text, field);
        if text.is_empty() && !clears {
            continue;
        }
        kept.insert(key.clone(), Value::String(text));
    }
    Ok((kept, unknown))
}

/// Find a comment in an answer to a screenshot.
///
/// `channel` and `work_id` are where the screenshot was pasted. An answer
/// with no block, or with a block that holds no text, is refused with the
/// reason rather than proposing an empty comment: a comment is its words.
pub fn read_comment(
    body: &str,
    channel: &str,
    work_id: Option<String>,
) -> std::result::Result<Proposal, String> {
    let block = fenced_json(body).ok_or("the answer holds no comment block")?;
    let raw: Map<String, Value> = serde_json::from_str(&block)
        .map_err(|err| format!("the comment block is not JSON: {err}"))?;
    let text = |key: &str| {
        raw.get(key)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty() && *value != "null")
            .map(str::to_owned)
    };
    let body = text("text").ok_or("the comment block holds no text")?;
    // A day that is not one is dropped rather than refusing the comment: the
    // words are what matter, and the day is a field the person can fill in.
    let commented_on = text("day").filter(|day| crate::comment::is_day(day));
    Ok(Proposal::Comment {
        channel: channel.to_owned(),
        work_id,
        author: text("author"),
        body,
        commented_on,
        about: text("about"),
    })
}

/// What an action that produces scenes appends to its prompt.
///
/// The kind's words are spelled out with their labels and hints, the way a
/// score's axes are, because a block under a key the kind does not name is
/// refused whole and a model handed only `"blocks": {}` invents its own. The
/// shape differs by what the action does to the board: a replaced board is
/// numbered from 1 in order, an added scene may leave its number out, and a
/// revision names the numbers it changes. `only` narrows a revision to one
/// scene — the one the action was started on — and `only_block` narrows it
/// further to one prompt block of that scene.
pub fn scenes_instruction(
    kind: &WorkKind,
    change: BoardChange,
    only: Option<i64>,
    only_block: Option<&str>,
) -> String {
    let shots = if kind.shot_types.is_empty() {
        String::new()
    } else {
        format!(
            "\nKinds of shot, by key: {}.\n",
            kind.shot_types
                .iter()
                .map(|shot| format!("`{}` = {}", shot.key, shot.label))
                .collect::<Vec<_>>()
                .join("; ")
        )
    };
    let layers = if kind.layers.is_empty() {
        String::new()
    } else {
        format!(
            "
Layers, by key - which strand of the piece a scene belongs to: {}.
",
            kind.layers
                .iter()
                .map(|layer| format!("`{}` = {}", layer.key, layer.label))
                .collect::<Vec<_>>()
                .join("; ")
        )
    };
    let blocks = if kind.scene_blocks.is_empty() {
        String::new()
    } else {
        let mut listed =
            String::from("\nPrompt blocks, by key — each is the text a generator is given:\n");
        for block in &kind.scene_blocks {
            listed.push_str(&format!("- `{}` — {}", block.key, block.label));
            if let Some(hint) = block
                .hint
                .as_ref()
                .map(Label::as_str)
                .filter(|hint| !hint.trim().is_empty())
            {
                listed.push_str(&format!(": {}", hint.trim()));
            }
            listed.push('\n');
        }
        listed
    };

    let numbering = match (change, only) {
        (BoardChange::Replace, _) => {
            "The scenes are the whole board, numbered from 1 in order; give every field you can."
        }
        (BoardChange::Add, _) => {
            "The scenes go after the last one on the board; leave `position` out."
        }
        (BoardChange::Revise, None) => {
            "Give only the scenes you change, each with its `position` as numbered on the board, and only the fields you change: a field left out is kept, `blocks` are set together."
        }
        (BoardChange::Revise, Some(_)) => {
            "Give this one scene only, with its `position` exactly as numbered on the board, and only the fields you change: a field left out is kept, `blocks` are set together."
        }
    };
    let only = match (only, only_block) {
        // Aimed at one block: the scene is given whole so its other prompts
        // are there to write against, but only this one comes back. The
        // others are not the answer's to touch — and an answer that brought
        // them would be laid over the scene, not put in its place.
        (Some(position), Some(block)) => format!(
            " The scene is number {position}. Give the `{block}` block only: leave every other block out, and change nothing else about the scene."
        ),
        (Some(position), None) => format!(" The scene is number {position}."),
        (None, _) => String::new(),
    };

    let shot_line = if kind.shot_types.is_empty() {
        String::new()
    } else {
        "      \"shot_type\": \"<a key from the kinds of shot>\",\n".to_owned()
    };
    let layer_line = if kind.layers.is_empty() {
        String::new()
    } else {
        "      \"layer\": \"<a key from the layers>\",
"
        .to_owned()
    };
    let block_lines = kind
        .scene_blocks
        .iter()
        .map(|block| format!("        \"{}\": \"<text>\"", block.key))
        .collect::<Vec<_>>()
        .join(",\n");
    let blocks_line = if kind.scene_blocks.is_empty() {
        String::new()
    } else {
        format!("      \"blocks\": {{\n{block_lines}\n      }}\n")
    };

    format!(
        "\n\nEnd your reply with a fenced json block, exactly this shape and nothing else \
         inside it:\n\n```json\n{{\n  \"scenes\": [\n    {{\n      \"position\": <number from 1>,\n      \
         \"section\": \"<the part of the text it plays against>\",\n      \"starts_at\": <seconds>,\n      \
         \"ends_at\": <seconds>,\n{shot_line}{layer_line}      \"description\": \"<what happens in the scene>\",\n{blocks_line}    }}\n  ]\n}}\n```\n\n\
         {numbering}{only} Leave out a field you have nothing for rather than inventing it.\n{shots}{layers}{blocks}\
         Say whatever you like above the block. Use only the keys listed."
    )
}

/// What reading a storyboard out of an answer came to.
#[derive(Debug, Clone, PartialEq)]
pub enum ReadScenes {
    /// No block: an answer to read.
    Nothing,
    /// A board, checked against the kind.
    Proposal(Box<Proposal>),
    /// A block that could not become a board, and why — said rather than
    /// dropped, because a button that never appears is a silent nothing.
    Refused(String),
}

/// Find a storyboard in an answer, if it holds one.
///
/// A block in the wrong words is not silently nothing: the answer is still
/// an answer, but the reason there is no button travels with it. `only`
/// narrows a revision to the scene the action was about — a revision that
/// numbers another scene is refused rather than applied to a stranger — and
/// `only_block` narrows it to one prompt block of that scene the same way.
pub fn read_scenes(
    body: &str,
    kind: &WorkKind,
    change: BoardChange,
    only: Option<i64>,
    only_block: Option<&str>,
) -> ReadScenes {
    let Some(block) = fenced_json(body) else {
        return ReadScenes::Nothing;
    };
    let raw: RawScenes = match serde_json::from_str(&block) {
        Ok(raw) => raw,
        Err(error) => {
            return ReadScenes::Refused(format!("the json block is not a board: {error}"));
        }
    };
    if raw.scenes.is_empty() {
        return ReadScenes::Refused("the json block names no scenes".into());
    }
    let scenes = match scenes_from(&raw.scenes, kind) {
        Ok(scenes) => scenes,
        Err(error) => return ReadScenes::Refused(error.to_string()),
    };
    if change == BoardChange::Revise {
        if let Some(missing) = scenes.iter().position(|scene| scene.position.is_none()) {
            return ReadScenes::Refused(format!(
                "scene {} of the revision has no `position`; a revision names the numbers it changes",
                missing + 1
            ));
        }
        if let Some(only) = only
            && let Some(other) = scenes
                .iter()
                .find(|scene| scene.position != Some(only))
                .and_then(|scene| scene.position)
        {
            return ReadScenes::Refused(format!(
                "the answer revised scene {other}; the action was about scene {only}"
            ));
        }
        // Aimed at one block, an answer that writes another is refused the
        // same way an answer about another scene is. It would be applied —
        // the blocks are laid over, not put in place — but it would still
        // rewrite a prompt nobody asked it to, and quietly.
        if let Some(only_block) = only_block
            && let Some(other) = scenes
                .iter()
                .flat_map(|scene| scene.blocks.keys())
                .find(|key| key.as_str() != only_block)
        {
            return ReadScenes::Refused(format!(
                "the answer wrote the `{other}` block; the action was about `{only_block}`"
            ));
        }
    }
    ReadScenes::Proposal(Box::new(Proposal::Scenes { scenes, change }))
}

#[derive(Deserialize)]
struct RawScenes {
    #[serde(default)]
    scenes: Vec<Value>,
}

/// Find a scoring proposal in an answer, if it holds one.
///
/// Returns `None` rather than an error when there is no block: an action can be
/// asked for a score and answer in prose anyway, and that is a reply to read,
/// not a failure to report.
pub fn read_score(body: &str, config: &ProfileConfig, kind: &str) -> Option<Proposal> {
    let raw: RawScore = serde_json::from_str(&fenced_json(body)?).ok()?;
    let mut proposal = score_from(raw.axes, raw.note, config.vocabulary(kind))?;
    if let Proposal::Score {
        vibe, vibe_dropped, ..
    } = &mut proposal
    {
        (*vibe, *vibe_dropped) = vibe_from(raw.vibe, config);
    }
    Some(proposal)
}

/// A vibe an answer or an agent proposed, as it can be kept: only the lines
/// said with a word of the profile's (FR-02). A word the profile does not
/// have is dropped rather than refusing the score it came with - the marks
/// are the answer, the vibe a suggestion beside them. The words dropped come
/// back beside it, in the order of the lines, to be named on the card.
pub fn vibe_from(
    raw: Option<crate::work::Vibe>,
    config: &ProfileConfig,
) -> (Option<crate::work::Vibe>, Vec<String>) {
    let axes = config.vibe();
    let Some(raw) = raw.and_then(crate::work::Vibe::kept) else {
        return (None, Vec::new());
    };
    let mut dropped = Vec::new();
    let mut known = |key: Option<String>, words: Vec<&str>| match key {
        Some(key) if words.contains(&key.as_str()) => Some(key),
        Some(key) => {
            dropped.push(key);
            None
        }
        None => None,
    };
    let kept = crate::work::Vibe {
        mood: known(
            raw.mood,
            axes.moods.iter().map(|m| m.key.as_str()).collect(),
        ),
        character: known(
            raw.character,
            axes.characters.iter().map(|c| c.key.as_str()).collect(),
        ),
        complexity: known(
            raw.complexity,
            axes.complexities.iter().map(|c| c.key.as_str()).collect(),
        ),
    }
    .kept();
    (kept, dropped)
}

/// A scoring proposal out of marks by axis key, checked against the profile.
///
/// The check the fenced block gets, and the same one an agent's `propose_score`
/// gets: unknown axes are named rather than dropped silently, marks are clamped
/// to the axis scale, and marks on no known axis at all are nothing to propose.
pub fn score_from(
    raw: Map<String, Value>,
    note: Option<String>,
    config: &WorkKind,
) -> Option<Proposal> {
    let Marks {
        axes,
        note,
        unknown,
        missing,
    } = marks_from(raw, note, config)?;
    Some(Proposal::Score {
        vibe: None,
        vibe_dropped: Vec::new(),
        axes,
        note,
        unknown,
        missing,
    })
}

/// Marks by axis key, checked against a kind — see [`score_from`].
pub fn marks_from(
    raw: Map<String, Value>,
    note: Option<String>,
    config: &WorkKind,
) -> Option<Marks> {
    let mut axes = Map::new();
    let mut unknown = Vec::new();

    for (key, value) in raw {
        match config.axes.iter().find(|axis| axis.key == key) {
            // Clamped rather than refused: an answer that says 11 out of 10
            // means "as high as it goes", and throwing the whole proposal away
            // over one number would waste the rest of it.
            Some(axis) => {
                if let Some(number) = value.as_f64() {
                    let bounded = number.clamp(0.0, axis.scale);
                    axes.insert(key, serde_json::json!(bounded));
                } else {
                    unknown.push(key);
                }
            }
            None => unknown.push(key),
        }
    }

    let missing: Vec<String> = config
        .axes
        .iter()
        .filter(|axis| !axes.contains_key(&axis.key))
        .map(|axis| axis.key.clone())
        .collect();

    // Nothing usable is nothing to propose. A block naming only axes the
    // profile dropped is not a score, and offering to apply it would be
    // offering to write an empty snapshot.
    if axes.is_empty() {
        return None;
    }

    unknown.sort();

    Some(Marks {
        axes,
        note: note.filter(|note| !note.trim().is_empty()),
        unknown,
        missing,
    })
}

/// Overview fields out of a map by key, checked against the profile.
///
/// The same bargain as the axes: a key the profile has no field for is named
/// rather than written — a value under an unknown key would sit in `meta`
/// where no screen shows it. Values are kept as given; the overview stores
/// what is typed and a number that is not one yet stays as typed there too.
/// Empty values are dropped: an agent that sends `""` for a field it has
/// nothing to say about must not blank what is there.
/// The fields of a proposed release, split into what the release kind has and
/// what it does not.
///
/// The same rule a work's overview fields follow: an unknown key is reported
/// rather than stored, and a blank value is dropped rather than written as an
/// empty box. The vocabulary is the release kind's, not the profile's — a
/// clip and a beta read are asked for different things, and a key belonging
/// to the other one is as unknown here as a key belonging to nothing.
pub fn release_fields_from(
    raw: Map<String, Value>,
    kind: &crate::profile::config::ReleaseKind,
) -> (Map<String, Value>, Vec<String>) {
    let mut fields = Map::new();
    let mut unknown = Vec::new();

    for (key, value) in raw {
        if !kind.fields.iter().any(|field| field.key == key) {
            unknown.push(key);
            continue;
        }
        let empty = match &value {
            Value::Null => true,
            Value::String(text) => text.trim().is_empty(),
            _ => false,
        };
        if !empty {
            fields.insert(key, value);
        }
    }

    unknown.sort();
    (fields, unknown)
}

pub fn fields_from(
    raw: Map<String, Value>,
    config: &ProfileConfig,
) -> (Map<String, Value>, Vec<String>) {
    let mut fields = Map::new();
    let mut unknown = Vec::new();

    for (key, value) in raw {
        if !config.work_meta_fields.iter().any(|field| field.key == key) {
            unknown.push(key);
            continue;
        }
        let empty = match &value {
            Value::Null => true,
            Value::String(text) => text.trim().is_empty(),
            _ => false,
        };
        if !empty {
            fields.insert(key, value);
        }
    }

    unknown.sort();
    (fields, unknown)
}

/// Scenes out of what an agent sent, checked against the kind — the check
/// the storyboard's own writer makes, made here so the package is refused
/// whole before it lands, the way an unknown role refuses a package.
///
/// A shot type or a block key the kind does not name is a refusal, not an
/// omission: a scene typed as `closeup` when the vocabulary says `close`
/// would never be found by the board's filter, and a block under a key no
/// template reads would never be shown. A kind with no storyboard at all
/// takes no scenes. Numbers, when given, start at 1; a scene cannot end
/// before it starts.
pub fn scenes_from(raw: &[Value], kind: &WorkKind) -> crate::error::Result<Vec<PackagedScene>> {
    use crate::error::Error;

    if kind.shot_types.is_empty() && kind.scene_blocks.is_empty() {
        return Err(Error::refused("scene.noStoryboard").param(
            "kind",
            serde_json::to_value(&kind.label).unwrap_or_default(),
        ));
    }
    let names = |keys: &mut dyn Iterator<Item = &str>| {
        let listed: Vec<String> = keys.map(|key| format!("`{key}`")).collect();
        if listed.is_empty() {
            "none".to_owned()
        } else {
            listed.join(", ")
        }
    };

    let mut scenes = Vec::with_capacity(raw.len());
    for (index, item) in raw.iter().enumerate() {
        let Some(item) = item.as_object() else {
            return Err(Error::refused("proposal.sceneNotObject").param("index", index + 1));
        };
        let text = |key: &str| {
            item.get(key)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
        };
        let number = |key: &str| item.get(key).and_then(Value::as_f64);

        let position = match item.get("position") {
            None | Some(Value::Null) => None,
            Some(value) => match value.as_i64() {
                Some(position) if position >= 1 => Some(position),
                _ => {
                    return Err(
                        Error::refused("proposal.sceneBadPosition").param("index", index + 1)
                    );
                }
            },
        };

        let shot_type = text("shot_type");
        if let Some(shot) = shot_type.as_deref()
            && !kind.shot_types.iter().any(|s| s.key == shot)
        {
            return Err(Error::refused("proposal.unknownShotType")
                .param("index", index + 1)
                .param("shot", shot)
                .param(
                    "kind",
                    serde_json::to_value(&kind.label).unwrap_or_default(),
                )
                .param(
                    "known",
                    names(&mut kind.shot_types.iter().map(|s| s.key.as_str())),
                ));
        }

        let layer = text("layer");
        if let Some(layer) = layer.as_deref()
            && !kind.layers.iter().any(|l| l.key == layer)
        {
            return Err(Error::refused("proposal.unknownLayer")
                .param("index", index + 1)
                .param("layer", layer)
                .param(
                    "kind",
                    serde_json::to_value(&kind.label).unwrap_or_default(),
                )
                .param(
                    "known",
                    names(&mut kind.layers.iter().map(|l| l.key.as_str())),
                ));
        }

        let mut blocks = Map::new();
        if let Some(given) = item.get("blocks") {
            let Some(given) = given.as_object() else {
                return Err(Error::refused("proposal.blocksNotObject").param("index", index + 1));
            };
            for (key, value) in given {
                if !kind.scene_blocks.iter().any(|b| b.key == *key) {
                    return Err(Error::refused("proposal.unknownBlock")
                        .param("index", index + 1)
                        .param("block", key.clone())
                        .param(
                            "kind",
                            serde_json::to_value(&kind.label).unwrap_or_default(),
                        )
                        .param(
                            "known",
                            names(&mut kind.scene_blocks.iter().map(|b| b.key.as_str())),
                        ));
                }
                // A block is text; a blank one is no block, so an agent that
                // sends "" for what it has nothing to say about leaves the box
                // empty rather than filling it with nothing.
                match value {
                    Value::String(body) if !body.trim().is_empty() => {
                        blocks.insert(key.clone(), Value::String(body.clone()));
                    }
                    Value::String(_) | Value::Null => {}
                    other => {
                        blocks.insert(key.clone(), Value::String(other.to_string()));
                    }
                }
            }
        }

        let starts_at = number("starts_at");
        let ends_at = number("ends_at");
        if let (Some(from), Some(to)) = (starts_at, ends_at)
            && to < from
        {
            return Err(Error::refused("proposal.badSpan")
                .param("index", index + 1)
                .param("from", from)
                .param("to", to));
        }
        for at in [starts_at, ends_at].into_iter().flatten() {
            if !(at.is_finite() && at >= 0.0) {
                return Err(Error::refused("proposal.negativeSeconds").param("index", index + 1));
            }
        }

        // The scene's own bricks and movements, by id (v0.134): checked
        // against the dictionary when the scene is kept.
        let cover_bricks = match item.get("cover_bricks") {
            None | Some(Value::Null) => None,
            Some(value) => Some(
                serde_json::from_value::<crate::cover::Bricks>(value.clone()).map_err(|why| {
                    Error::refused("proposal.sceneBadBricks")
                        .param("index", index + 1)
                        .param("why", why.to_string())
                })?,
            ),
        };
        let motion_bricks = match item.get("motion_bricks") {
            None | Some(Value::Null) => None,
            Some(Value::Array(list)) => Some(
                list.iter()
                    .filter_map(Value::as_str)
                    .map(str::trim)
                    .filter(|id| !id.is_empty())
                    .map(str::to_owned)
                    .collect(),
            ),
            Some(_) => {
                return Err(Error::refused("proposal.sceneBadBricks")
                    .param("index", index + 1)
                    .param("why", "motion_bricks is a list of ids"));
            }
        };
        // How the shot is staged (v0.174): each word the code's, or refused.
        let staging = scene_staging(item).map_err(|why| {
            Error::refused("proposal.sceneBadStaging")
                .param("index", index + 1)
                .param("why", why)
        })?;

        scenes.push(PackagedScene {
            position,
            section: text("section"),
            starts_at,
            ends_at,
            shot_type,
            layer,
            description: text("description").unwrap_or_default(),
            blocks,
            cover_bricks,
            motion_bricks,
            staging,
        });
    }
    Ok(scenes)
}

/// A scene's `subject`, `disc` and `ground`, as its own staging - or none
/// when it says none of them.
fn scene_staging(
    item: &Map<String, Value>,
) -> std::result::Result<Option<crate::scene::SceneStaging>, String> {
    fn word<T: serde::de::DeserializeOwned>(
        item: &Map<String, Value>,
        key: &str,
    ) -> std::result::Result<Option<T>, String> {
        match item.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(value) => serde_json::from_value(value.clone())
                .map(Some)
                .map_err(|_| format!("{key} is not one of its words: {value}")),
        }
    }
    let staging = crate::scene::SceneStaging {
        subject: word(item, "subject")?,
        disc: word(item, "disc")?,
        ground: word(item, "ground")?,
    };
    Ok((!staging.is_empty()).then_some(staging))
}

/// The contents of the last fenced json block in a body.
///
/// The last, not the first: an answer may show an example of the shape before
/// filling it in, and what it settled on is what comes last. The fence is
/// required — a bare object in prose is too easy to find by accident.
pub fn fenced_json(body: &str) -> Option<String> {
    let mut found: Option<String> = None;
    let mut current: Option<Vec<&str>> = None;

    for line in body.lines() {
        let trimmed = line.trim();
        match &mut current {
            None => {
                // ```json, ```JSON, or ``` json. Anything else — prose, or a
                // fence of another language — is skipped rather than ending
                // the search: the block worth reading usually comes after
                // several lines that are neither.
                if let Some(rest) = trimmed.strip_prefix("```")
                    && rest.trim().eq_ignore_ascii_case("json")
                {
                    current = Some(Vec::new());
                }
            }
            Some(collected) => {
                if trimmed.starts_with("```") {
                    found = Some(collected.join("\n"));
                    current = None;
                } else {
                    collected.push(line);
                }
            }
        }
    }

    found
}

#[cfg(test)]
mod tests {

    /// A reply's answer holding the block is three ways to answer; one
    /// without it is the reply itself (v0.162).
    #[test]
    fn a_replys_answer_is_three_ways_when_it_holds_the_block() {
        let body = "```json
{\"language\": \"Spanish\", \"translation\": \"что это за инструмент?\",                     \"context\": \"\", \"variants\": [{\"reply\": \"Es un charango.\", \"translation\":                     \"Это чаранго.\"}, {\"reply\": \"Un charango, ¡pequeño y ruidoso!\"}, {\"reply\": \"  \"}]}
```";
        let Proposal::Reply {
            variants,
            translation,
            context,
            language,
            ..
        } = read_reply(body, "c1")
        else {
            panic!("not a reply")
        };
        assert_eq!(variants.len(), 2, "an empty reply is no way to answer");
        assert_eq!(variants[0].translation.as_deref(), Some("Это чаранго."));
        assert_eq!(translation.as_deref(), Some("что это за инструмент?"));
        assert_eq!(context, None);
        assert_eq!(language.as_deref(), Some("Spanish"));

        let Proposal::Reply { variants, .. } = read_reply("Thank you, friend!", "c1") else {
            panic!("not a reply")
        };
        assert!(variants.is_empty());
    }

    use super::*;
    use crate::db;
    use crate::profile;

    fn config() -> ProfileConfig {
        let conn = db::open_in_memory().unwrap();
        profile::seed(&conn, profile::DEFAULT_KIND).unwrap();
        profile::active(&conn).unwrap().unwrap().config
    }

    fn block(inner: &str) -> String {
        format!("Here is what I think.\n\n```json\n{inner}\n```")
    }

    /// The instructions are prose a model reads: a run of spaces in the middle
    /// of a sentence is a line continuation that went wrong in the source —
    /// the class of damage a patch script did here once, which compiles and
    /// reads as garbage.
    #[test]
    fn the_comment_instructions_read_as_sentences() {
        for text in [
            comment_instruction("2026-09-22"),
            replies_instruction("Russian"),
        ] {
            assert!(!text.contains("   "), "a hole in the prose: {text:?}");
            assert!(
                text.starts_with("\n\n"),
                "set apart from the prompt above it"
            );
        }
        assert!(comment_instruction("2026-09-22").contains("```json\n{\n  \"author\""));
    }

    #[test]
    fn a_comment_is_read_out_of_its_block() {
        let answer = block(
            r#"{"author": "anna", "text": "  loved the bridge  ", "day": "2026-02-30", "about": "Harbour lights"}"#,
        );

        let Ok(Proposal::Comment {
            channel,
            body,
            author,
            commented_on,
            about,
            work_id,
        }) = read_comment(&answer, "main", Some("w1".into()))
        else {
            panic!("a comment should have been read");
        };

        assert_eq!(channel, "main");
        assert_eq!(work_id.as_deref(), Some("w1"));
        assert_eq!(body, "loved the bridge");
        assert_eq!(author.as_deref(), Some("anna"));
        assert_eq!(
            commented_on, None,
            "the 30th of February is dropped, not kept"
        );
        assert_eq!(about.as_deref(), Some("Harbour lights"));
    }

    #[test]
    fn a_comment_with_no_words_is_refused_with_the_reason() {
        assert!(read_comment("no block at all", "main", None).is_err());
        assert!(read_comment(&block(r#"{"author": "anna", "text": "  "}"#), "main", None).is_err());
        assert!(read_comment(&block(r#"{"text": null}"#), "main", None).is_err());
    }

    fn score_of(
        proposal: Proposal,
    ) -> (Map<String, Value>, Option<String>, Vec<String>, Vec<String>) {
        let Proposal::Score {
            axes,
            note,
            unknown,
            missing,
            ..
        } = proposal
        else {
            panic!("a fenced block reads as a score");
        };
        (axes, note, unknown, missing)
    }

    #[test]
    fn a_well_formed_block_is_read() {
        let config = config();
        let first = config.work_kinds[0].axes[0].key.clone();
        let body = block(&format!(
            r#"{{"axes": {{"{first}": 7}}, "note": "the chorus carries it"}}"#
        ));

        let (axes, note, _, _) = score_of(read_score(&body, &config, "song").unwrap());

        assert_eq!(axes.get(&first).and_then(Value::as_f64), Some(7.0));
        assert_eq!(note.as_deref(), Some("the chorus carries it"));
    }

    #[test]
    fn a_score_may_say_what_the_work_feels_like_in_the_profiles_words() {
        let config = config();
        let first = config.work_kinds[0].axes[0].key.clone();
        let body = block(&format!(
            r#"{{"axes": {{"{first}": 7}}, "note": "n",
                "vibe": {{"mood": "melancholy", "character": "sunny", "complexity": "complex"}}}}"#
        ));

        let Some(Proposal::Score {
            vibe, vibe_dropped, ..
        }) = read_score(&body, &config, "song")
        else {
            panic!("a score");
        };
        // A word the profile does not have is dropped, and named (v0.169);
        // the marks stand.
        assert_eq!(vibe_dropped, vec!["sunny".to_owned()]);
        assert_eq!(
            vibe,
            Some(crate::work::Vibe {
                mood: Some("melancholy".into()),
                character: None,
                complexity: Some("complex".into()),
            })
        );

        let without = block(&format!(r#"{{"axes": {{"{first}": 7}}}}"#));
        let Some(Proposal::Score {
            vibe, vibe_dropped, ..
        }) = read_score(&without, &config, "song")
        else {
            panic!("a score");
        };
        assert_eq!(vibe, None, "a score without a vibe proposes none");
        assert!(vibe_dropped.is_empty());
        // And the instruction asks for one, by the profile's words.
        let asked = scoring_instruction(&config, "song");
        assert!(asked.contains("\"vibe\""), "{asked}");
        assert!(asked.contains("melancholy"), "{asked}");
    }

    #[test]
    fn prose_without_a_block_proposes_nothing() {
        let config = config();

        assert_eq!(
            read_score("I would call it strong, maybe a 7.", &config, "song"),
            None,
            "an answer in prose is a reply to read, not a failure"
        );
    }

    #[test]
    fn an_axis_the_profile_does_not_have_is_named_not_applied() {
        let config = config();
        let first = config.work_kinds[0].axes[0].key.clone();
        let body = block(&format!(r#"{{"axes": {{"{first}": 5, "vibes": 9}}}}"#));

        let (axes, _, unknown, _) = score_of(read_score(&body, &config, "song").unwrap());

        assert!(!axes.contains_key("vibes"));
        assert_eq!(unknown, vec!["vibes".to_owned()]);
    }

    #[test]
    fn axes_the_answer_skipped_are_reported() {
        let config = config();
        let first = config.work_kinds[0].axes[0].key.clone();
        let body = block(&format!(r#"{{"axes": {{"{first}": 5}}}}"#));

        let (_, _, _, missing) = score_of(read_score(&body, &config, "song").unwrap());

        assert_eq!(missing.len(), config.work_kinds[0].axes.len() - 1);
        assert!(!missing.contains(&first));
    }

    #[test]
    fn a_value_past_the_scale_is_clamped_not_refused() {
        let config = config();
        let axis = config.work_kinds[0].axes[0].clone();
        let body = block(&format!(
            r#"{{"axes": {{"{}": {}}}}}"#,
            axis.key,
            axis.scale + 4.0
        ));

        let (axes, _, _, _) = score_of(read_score(&body, &config, "song").unwrap());

        assert_eq!(
            axes.get(&axis.key).and_then(Value::as_f64),
            Some(axis.scale),
            "\"as high as it goes\" is an opinion worth keeping"
        );
    }

    #[test]
    fn a_negative_value_is_clamped_to_zero() {
        let config = config();
        let first = config.work_kinds[0].axes[0].key.clone();
        let body = block(&format!(r#"{{"axes": {{"{first}": -3}}}}"#));

        let (axes, _, _, _) = score_of(read_score(&body, &config, "song").unwrap());

        assert_eq!(axes.get(&first).and_then(Value::as_f64), Some(0.0));
    }

    #[test]
    fn a_block_naming_only_unknown_axes_proposes_nothing() {
        let config = config();
        let body = block(r#"{"axes": {"vibes": 9, "energy": 4}}"#);

        assert_eq!(
            read_score(&body, &config, "song"),
            None,
            "an empty snapshot is not worth offering to write"
        );
    }

    #[test]
    fn the_last_block_wins_over_an_example() {
        let config = config();
        let axis = config.work_kinds[0].axes[0].key.clone();
        let body = format!(
            "The shape looks like this:\n\n```json\n{{\"axes\": {{\"{axis}\": 0}}}}\n```\n\n\
             And here is my actual answer:\n\n```json\n{{\"axes\": {{\"{axis}\": 8}}}}\n```"
        );

        let (axes, _, _, _) = score_of(read_score(&body, &config, "song").unwrap());

        assert_eq!(
            axes.get(&axis).and_then(Value::as_f64),
            Some(8.0),
            "what the answer settled on comes last"
        );
    }

    #[test]
    fn an_unfenced_object_is_not_a_proposal() {
        let config = config();
        let axis = config.work_kinds[0].axes[0].key.clone();
        let body = format!("I would write {{\"axes\": {{\"{axis}\": 7}}}} if you asked.");

        assert_eq!(read_score(&body, &config, "song"), None);
    }

    #[test]
    fn a_release_answer_keeps_the_kinds_fields_tidied_and_names_the_rest() {
        use crate::profile::config::{ReleaseField, ReleaseFieldType};
        let fields = vec![
            ReleaseField::new("title", "Title", ReleaseFieldType::Line),
            ReleaseField::new("tags", "Tags", ReleaseFieldType::Tags),
        ];
        let body = "Kept it short.\n\n```json\n{\"fields\": {\"title\": \"Harbour\\n  lights\", \"tags\": [\"sea\", \"Sea\", \"night\"], \"mood\": \"x\"}}\n```";

        let Ok(Proposal::Release {
            release_id,
            fields: kept,
            unknown,
            ..
        }) = read_release(body, "r-1", &fields)
        else {
            panic!("a release answer reads as one");
        };

        assert_eq!(release_id, "r-1");
        assert_eq!(kept.get("title"), Some(&Value::from("Harbour lights")));
        assert_eq!(kept.get("tags"), Some(&Value::from("sea, night")));
        assert_eq!(unknown, vec!["mood".to_owned()]);
        assert!(
            read_release("```json\n{\"fields\": {}}\n```", "r-1", &fields).is_err(),
            "an answer that fills nothing is refused with the reason"
        );
        assert!(
            read_release("```json\n{\"title\": \"bare\"}\n```", "r-1", &fields).is_ok(),
            "the bare object a model sometimes writes says the same thing"
        );
    }

    #[test]
    fn a_block_of_another_language_is_ignored() {
        let config = config();
        let axis = config.work_kinds[0].axes[0].key.clone();
        let body = format!("```python\n{{\"axes\": {{\"{axis}\": 7}}}}\n```");

        assert_eq!(read_score(&body, &config, "song"), None);
    }

    #[test]
    fn broken_json_inside_the_fence_proposes_nothing() {
        let config = config();

        assert_eq!(read_score(&block("{axes: oops"), &config, "song"), None);
    }

    #[test]
    fn an_unclosed_fence_proposes_nothing() {
        let config = config();
        let axis = config.work_kinds[0].axes[0].key.clone();
        let body = format!("```json\n{{\"axes\": {{\"{axis}\": 7}}}}");

        assert_eq!(
            read_score(&body, &config, "song"),
            None,
            "a block that never ended may be a truncated answer"
        );
    }

    #[test]
    fn a_blank_note_is_dropped_rather_than_stored_empty() {
        let config = config();
        let first = config.work_kinds[0].axes[0].key.clone();
        let body = block(&format!(r#"{{"axes": {{"{first}": 5}}, "note": "   "}}"#));

        let (_, note, _, _) = score_of(read_score(&body, &config, "song").unwrap());

        assert_eq!(note, None);
    }

    #[test]
    fn the_instruction_names_every_axis_with_its_scale() {
        let config = config();

        let instruction = scoring_instruction(&config, "song");

        for axis in &config.work_kinds[0].axes {
            assert!(
                instruction.contains(&axis.key),
                "every axis must be named: {}",
                axis.key
            );
        }
        assert!(
            instruction.contains("```json"),
            "the block has to be findable"
        );
    }

    #[test]
    fn fields_are_checked_against_the_profile_and_blanks_are_dropped() {
        let config = config();
        let first = config.work_meta_fields[0].key.clone();
        let mut raw = Map::new();
        raw.insert(first.clone(), Value::from("three"));
        raw.insert("colour".into(), Value::from("blue"));
        raw.insert("premise".into(), Value::from("   "));

        let (fields, unknown) = fields_from(raw, &config);

        assert_eq!(fields.get(&first).and_then(Value::as_str), Some("three"));
        assert!(
            !fields.contains_key("premise"),
            "a blank value must not blank a field"
        );
        assert_eq!(unknown, vec!["colour".to_owned()]);
    }

    #[test]
    fn a_stored_proposal_reads_back_as_it_was_written() {
        let proposal = Proposal::Work(Box::new(WorkPackage {
            vibe: None,
            title: Some("Harbour lights".into()),
            work_kind: Some("song".into()),
            fields: Map::new(),
            unknown_fields: Vec::new(),
            versions: vec![PackagedVersion {
                role: "lyrics".into(),
                body: "one line".into(),
                label: None,
                from: None,
            }],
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
        }));
        let stored = serde_json::to_value(&proposal).unwrap();
        assert_eq!(stored["kind"], "work");
        assert!(
            stored.get("fields").is_none(),
            "empty parts are not written"
        );
        let read: Proposal = serde_json::from_value(stored).unwrap();
        assert_eq!(read, proposal);
    }

    #[test]
    fn a_storyboard_block_is_read_and_a_wrong_word_is_refused_with_its_reason() {
        let config = config();
        let kind = config.vocabulary("video");

        let read = read_scenes(
            &block(
                r#"{"scenes": [{"section": "intro", "shot_type": "wide", "layer": "story", "description": "the harbour", "blocks": {"still": "cranes"}}]}"#,
            ),
            kind,
            BoardChange::Replace,
            None,
            None,
        );
        let ReadScenes::Proposal(boxed) = read else {
            panic!("a board is read: {read:?}");
        };
        let Proposal::Scenes { scenes, change } = *boxed else {
            panic!("a board");
        };
        assert_eq!(change, BoardChange::Replace);
        assert_eq!(scenes[0].shot_type.as_deref(), Some("wide"));
        assert_eq!(scenes[0].layer.as_deref(), Some("story"));
        assert_eq!(scenes[0].blocks["still"], "cranes");

        assert_eq!(
            read_scenes("only prose", kind, BoardChange::Replace, None, None),
            ReadScenes::Nothing
        );
        let ReadScenes::Refused(why) = read_scenes(
            &block(r#"{"scenes": [{"shot_type": "closeup"}]}"#),
            kind,
            BoardChange::Replace,
            None,
            None,
        ) else {
            panic!("a wrong word is refused with its reason");
        };
        assert!(why.contains("closeup"), "{why}");
        let ReadScenes::Refused(why) = read_scenes(
            &block(r#"{"scenes": [{"layer": "backdrop"}]}"#),
            kind,
            BoardChange::Replace,
            None,
            None,
        ) else {
            panic!("a wrong layer is refused with its reason");
        };
        assert!(why.contains("backdrop"), "{why}");
        let ReadScenes::Refused(why) = read_scenes(
            &block(r#"{"scenes": []}"#),
            kind,
            BoardChange::Add,
            None,
            None,
        ) else {
            panic!("an empty board is refused");
        };
        assert!(why.contains("names no scenes"), "{why}");
    }

    #[test]
    fn a_revision_names_its_numbers_and_holds_to_its_scene() {
        let config = config();
        let kind = config.vocabulary("video");

        let ReadScenes::Refused(why) = read_scenes(
            &block(r#"{"scenes": [{"blocks": {"still": "x"}}]}"#),
            kind,
            BoardChange::Revise,
            None,
            None,
        ) else {
            panic!("a revision without numbers is refused");
        };
        assert!(why.contains("has no `position`"), "{why}");

        let ReadScenes::Refused(why) = read_scenes(
            &block(r#"{"scenes": [{"position": 2, "blocks": {"still": "x"}}]}"#),
            kind,
            BoardChange::Revise,
            Some(1),
            None,
        ) else {
            panic!("a revision of another scene is refused");
        };
        assert!(
            why.contains("revised scene 2; the action was about scene 1"),
            "{why}"
        );

        let ReadScenes::Proposal(boxed) = read_scenes(
            &block(r#"{"scenes": [{"position": 1, "blocks": {"still": "x"}}]}"#),
            kind,
            BoardChange::Revise,
            Some(1),
            None,
        ) else {
            panic!("the scene's own revision is read");
        };
        let Proposal::Scenes { scenes, change } = *boxed else {
            panic!("a board");
        };
        assert_eq!(change, BoardChange::Revise);
        assert_eq!(scenes[0].position, Some(1));
    }

    /// An action aimed at one block says so, and holds the answer to it: a
    /// reply that rewrites another block is refused rather than applied
    /// quietly over a prompt nobody asked about.
    #[test]
    fn an_action_about_one_block_asks_for_it_and_holds_the_answer_to_it() {
        let config = config();
        let kind = config.vocabulary("video");

        let aimed = scenes_instruction(kind, BoardChange::Revise, Some(2), Some("motion"));
        assert!(aimed.contains("The scene is number 2."), "{aimed}");
        assert!(
            aimed.contains("`motion` block only"),
            "the instruction names the block: {aimed}"
        );
        assert!(
            aimed.contains("leave every other block out"),
            "and says what to leave alone: {aimed}"
        );
        // A continued line in Rust keeps the next line's indentation unless
        // the backslash eats it, and `cargo fmt` then joins the two with the
        // spaces still in. The sentence is read by a model and, in the
        // preview dialog, by a person; a run of spaces inside it is the tell.
        // Checked on the prose, not on the json example above it, which is
        // indented on purpose.
        let prose = aimed
            .rsplit("```")
            .next()
            .expect("the instruction carries its example");
        assert!(
            !prose.contains("  "),
            "the sentence carries a wrapped line's indentation: {prose:?}"
        );

        let read = read_scenes(
            &block(r#"{"scenes": [{"position": 2, "blocks": {"motion": "a slower push"}}]}"#),
            kind,
            BoardChange::Revise,
            Some(2),
            Some("motion"),
        );
        assert!(
            matches!(read, ReadScenes::Proposal(_)),
            "the block it was asked for is read"
        );

        let ReadScenes::Refused(why) = read_scenes(
            &block(
                r#"{"scenes": [{"position": 2, "blocks": {"motion": "ok", "still": "and this"}}]}"#,
            ),
            kind,
            BoardChange::Revise,
            Some(2),
            Some("motion"),
        ) else {
            panic!("an answer that writes another block is refused");
        };
        assert!(
            why.contains("`still` block") && why.contains("about `motion`"),
            "{why}"
        );
    }

    #[test]
    fn the_scenes_instruction_names_the_kinds_words_and_the_change() {
        let config = config();
        let kind = config.vocabulary("video");

        let whole = scenes_instruction(kind, BoardChange::Replace, None, None);
        assert!(whole.contains("`wide` = Wide"), "{whole}");
        assert!(
            whole.contains("- `still` — Still frame: The frame as a picture"),
            "{whole}"
        );
        assert!(whole.contains("numbered from 1 in order"), "{whole}");
        assert!(
            whole.contains("\"shot_type\": \"<a key from the kinds of shot>\""),
            "{whole}"
        );
        assert!(whole.contains("`story` = Story"), "{whole}");
        assert!(
            whole.contains("\"layer\": \"<a key from the layers>\""),
            "{whole}"
        );

        let one = scenes_instruction(kind, BoardChange::Revise, Some(3), None);
        assert!(one.contains("this one scene only"), "{one}");
        assert!(one.contains("The scene is number 3."), "{one}");

        let added = scenes_instruction(kind, BoardChange::Add, None, None);
        assert!(added.contains("leave `position` out"), "{added}");
    }
}

#[cfg(test)]
mod instruction_tests {
    use super::*;
    use crate::profile::config::{Axis, AxisKind, AxisMark, Tier, WorkKind};

    /// The model is told what the author wrote about each axis — the label,
    /// the question, the marks of the rubric, the weight — and what the
    /// total means; not only a key and a ceiling.
    #[test]
    fn the_scoring_instruction_carries_labels_rubrics_and_tiers() {
        let mut kind = WorkKind::new("song", "Song");
        kind.axes.push(Axis {
            key: "imagery".into(),
            label: "Imagery".into(),
            weight: 2.0,
            scale: 10.0,
            description: Some("Can the picture be seen?".into()),
            kind: AxisKind::Scale,
            options: Vec::new(),
            rubric: vec![
                AxisMark {
                    at: 3.0,
                    label: "worn images".into(),
                },
                AxisMark {
                    at: 8.0,
                    label: "one fresh image per verse".into(),
                },
            ],
        });
        kind.tiers.push(Tier {
            key: "hold".into(),
            label: "Hold".into(),
            min: 55.0,
        });
        kind.tiers.push(Tier {
            key: "clip".into(),
            label: "Clip".into(),
            min: 80.0,
        });
        let config = ProfileConfig {
            format: crate::profile::config::FORMAT,
            work_kinds: vec![kind],
            collection_kinds: Vec::new(),
            work_meta_fields: Vec::new(),
            marks: Vec::new(),
            stages: Vec::new(),
            vibe: None,
            cover_ideas: None,
            cover_references: None,
            guard: None,
            boards: Vec::new(),
            shorts: None,
            files: None,
            compose: Vec::new(),
            prompts: Vec::new(),
            rhythm: None,
            catalogue_columns: None,
            catalogue_columns_by_kind: None,
            note_kinds: Vec::new(),
            relation_kinds: Vec::new(),
            style_types: Vec::new(),
            overview: None,
        };

        let text = scoring_instruction(&config, "song");

        for expected in [
            "`imagery` — Imagery (0 to 10, weight 2)",
            "Can the picture be seen?",
            "3 — worn images",
            "8 — one fresh image per verse",
            "Clip from 80, Hold from 55",
            "\"imagery\": <0-10>",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in:\n{text}");
        }
    }

    #[test]
    fn a_version_instruction_names_the_role() {
        let text = version_instruction("Critique");
        assert!(text.contains("kept as the Critique"), "{text}");
    }
}
