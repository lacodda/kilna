use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use super::proposal::BoardChange;
use crate::error::{Error, Result};
use crate::link;
use crate::profile::config::{Label, Lens, ProfileConfig, WorkKind};
use crate::scene::{self, Scene};
use crate::work::{self, version};

/// A named action the panel offers, defined by the profile.
///
/// A template is a string with `{placeholders}` filled from the work in
/// context, so "Critique the lyrics" means the right thing in a music profile
/// and something else entirely in a novel one.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
pub struct PromptTemplate {
    pub key: String,
    pub label: Label,
    /// The message a button sends, `{placeholders}` filled from what it is
    /// started on. May be empty for a skill that is only a method - a
    /// playbook an agent reads (v0.126, FR-17) - and is kept when the button
    /// is hidden, so turning it back on loses nothing.
    #[serde(default)]
    pub template: String,
    /// Whether the window offers it as a button. Off: a playbook for an
    /// agent and the assistant, read by its method, never a button on a card.
    /// Written only when off, so every action stored before it reads the
    /// same and keeps its fingerprint (ADR 0087).
    #[serde(default = "shown", skip_serializing_if = "is_shown")]
    #[ts(optional, as = "Option<bool>")]
    pub show_in_ui: bool,
    /// When to reach for it, and how it differs from the ones beside it: what
    /// an agent picking among skills reads first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<Label>,
    /// The group it is shown in among the skills: `writing`, `critique`,
    /// `scoring`, `video`, `cover`, `styles`, `canon`, `release`, `workflow`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<Label>,
    /// Name of the glyph the button is drawn with, from the fixed set the
    /// window knows. Carried, never read here: which picture goes with an
    /// action is a question for the screen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// What the action asks the assistant to produce, beyond prose.
    ///
    /// Absent means an ordinary action: the answer is text and the reader
    /// decides what to do with it. `"score"` asks for values along the
    /// profile's axes, `"version:<role>"` for a text kept in that role,
    /// `"scenes"` for a storyboard — which kilna can offer to apply, with a
    /// confirmation, because the assistant never writes to the workspace
    /// itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub produces: Option<String>,
    /// How the action is done: the role the assistant takes, what it checks
    /// and in what order, the shape of the answer, what it must never say.
    /// A method is the craft's own and lives in the profile so it ships with
    /// it and is edited with it; it reaches the model as a system
    /// instruction, not as part of the message. See ADR 0021.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub method: Option<String>,
    /// The kinds of work the action is for; empty means every kind. An
    /// action that reads `{role:lyrics}` is for the kinds that have lyrics,
    /// and a button for it on a video would send a prompt with a hole in it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kinds: Vec<String>,
    /// What the action is about: `work` (absent) or `scene`. A scene action
    /// is started from a row of the storyboard, reads it as `{scene}`, and
    /// proposes a revision of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,
    /// The action reads the web: its run may search and open pages, and does
    /// nothing else - no file, no shell, none of the person's other tools
    /// (v0.100, ADR 0066). A page is a stranger's words, and an answer
    /// written from them must not be able to act on them. Research checks
    /// its quotes this way. Absent: the run as every other.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub web: bool,
    /// The model the action's runs start with (v1.38, ADR 0201): an alias or
    /// a full name, as in Settings. A page of ideas and a mark along the axes
    /// do not ask for the same one. Absent: the one the person set for every
    /// run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}

/// Read a set of skills from a file: what Settings exported - marked as
/// kilna's skills - or a bare list of them. Checked against a profile when it
/// is saved, as anything typed is.
pub fn read_set(path: &std::path::Path) -> Result<Vec<PromptTemplate>> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Set {
        Marked {
            kilna: String,
            skills: Vec<PromptTemplate>,
        },
        Bare(Vec<PromptTemplate>),
    }
    let shown_path = path.display().to_string();
    let text = std::fs::read_to_string(path).map_err(|cause| {
        Error::refused("skills.unreadable")
            .param("path", shown_path.as_str())
            .param("cause", cause.to_string())
    })?;
    match serde_json::from_str::<Set>(&text) {
        Ok(Set::Marked { kilna, skills }) if kilna == "skills" => Ok(skills),
        Ok(Set::Bare(skills)) => Ok(skills),
        _ => Err(Error::refused("skills.notASet").param("path", shown_path.as_str())),
    }
}

fn shown() -> bool {
    true
}

fn is_shown(shown: &bool) -> bool {
    *shown
}

/// The groups the skills are shown in, in their order (FR-17).
pub const CATEGORIES: [&str; 9] = [
    "writing", "critique", "scoring", "video", "cover", "styles", "canon", "release", "workflow",
];

/// What an action asks the answer to be, read off `produces`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Produces {
    /// Text, for a person to read.
    Prose,
    /// Marks along the kind's axes, in a block the application reads.
    Score,
    /// The whole answer, kept as a version in this role.
    Version(String),
    /// Scenes for the storyboard, in a block the application reads, doing
    /// this to the board that is there.
    Scenes(BoardChange),
    /// A comment read off a screenshot, in a block the application reads:
    /// who wrote it, what they wrote, when.
    Comment,
    /// The whole answer, kept as the reply to the comment the action was
    /// started on.
    Reply,
    /// The whole answer, kept as the description of the style brick the
    /// action was started on.
    Description,
    /// Cards, facts and relations for the canon, in a block the application
    /// reads (ADR 0043).
    Canon,
    /// The whole answer, kept as the description a picture generator is
    /// given for the card the action was started on.
    CardPrompt,
    /// The whole answer, kept as the summary of the card the action was
    /// started on - its free note, read at the top of the card (v0.142,
    /// FR-18 18.3).
    CardNote,
    /// What a release goes out under - its title, its description, its
    /// tags - field by field, in a block the application reads (v0.86).
    Release,
    /// Ideas for a publication's cover, each a concept the constructor
    /// shows, in a block the application reads (v0.89, ADR 0050).
    CoverIdeas,
    /// Words for the record - meanings and the works they are in, words for
    /// the bank, ways of singing - in a block the application reads (v0.90,
    /// ADR 0052).
    Words,
    /// Bricks for the dictionary - a phrase, its type, what it means - in a
    /// block the application reads (v0.94).
    Bricks,
    /// What the work is filed under - its title, tags, marks, tier, vibe,
    /// collection - in a block the application reads (v1.39, ADR 0205).
    Properties,
    /// Trials for an experiment's board - a series, what each moves, its
    /// text - in a block the application reads (v0.95, ADR 0061).
    Trials,
    /// Cards for the board of a work's conception the key names - scenarios,
    /// sources - in a block the application reads (v0.99, ADR 0065).
    Cards(String),
    /// The idea and the brief, refined, in a block the application reads:
    /// proposed as the idea's field and a revision of the brief (v0.99, ADR
    /// 0065).
    Conception,
}

/// What an action is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// The work as it stands, or one of its versions.
    Work,
    /// One scene of the work's storyboard.
    Scene,
    /// One brick of the workspace's style dictionary. Not about a work at
    /// all — so an action of this scope is offered on the dictionary and
    /// nowhere else (ADR 0031).
    Style,
    /// A comment from the audience, or a screenshot of one: offered on the
    /// comments and nowhere else (ADR 0032).
    Comment,
    /// A card of the canon: offered on the card and nowhere else (ADR 0043).
    Canon,
    /// Lines a person selected in a work's text, read as `{selection}`:
    /// offered on a selection and nowhere else - a button for it on the
    /// panel would send a prompt with nothing selected in it.
    Selection,
    /// One release of a work, read as `{release}`: offered on the release
    /// and nowhere else (v0.86).
    Release,
    /// The board of ideas for a publication's cover, read as `{ideas}` and
    /// `{choices}`: offered on the board and nowhere else (v0.89).
    Cover,
    /// Phrases a text says that the dictionary does not know, read as
    /// `{phrases}`, with the types they may be filed under as `{types}`:
    /// offered where the phrases are found and nowhere else (v0.94).
    Phrases,
    /// The board of trials of an experiment, read as `{trials}` and
    /// `{choices}`: offered on the board and nowhere else (v0.95).
    Lab,
    /// A board of a work's conception, read as `{cards}`: offered on the
    /// board and nowhere else (v0.99).
    Board,
    /// Two versions of one role held against each other, read as
    /// `{version:a}` and `{version:b}`: offered where two stand side by side
    /// and nowhere else (v1.38, ADR 0194).
    Compare,
}

/// The value of `scope` that names a scene action.
pub const SCENE_SCOPE: &str = "scene";

/// The value of `scope` that names an action about a style brick.
pub const STYLE_SCOPE: &str = "style";

/// The value of `scope` that names an action about a comment.
pub const COMMENT_SCOPE: &str = "comment";

/// The value of `scope` that names an action about a card of the canon.
pub const CANON_SCOPE: &str = "canon";

/// The value of `scope` that names an action about selected lines.
pub const SELECTION_SCOPE: &str = "selection";

/// The value of `scope` that names an action about one release.
pub const RELEASE_SCOPE: &str = "release";

/// The value of `scope` that names an action about a cover's board of ideas.
pub const COVER_SCOPE: &str = "cover";

/// The value of `produces` that names ideas for a cover.
pub const COVER_IDEAS: &str = "cover-ideas";

/// The value of `scope` that names an action about unknown phrases.
pub const PHRASES_SCOPE: &str = "phrases";

/// The value of `produces` that names bricks for the dictionary.
pub const BRICKS: &str = "bricks";

/// The value of `scope` that names an action about an experiment's board.
pub const LAB_SCOPE: &str = "lab";

/// The value of `produces` that names trials for an experiment's board.
pub const TRIALS: &str = "trials";

/// The value of `scope` that names an action about a board of a conception.
pub const BOARD_SCOPE: &str = "board";

/// The value of `scope` that names an action about two versions.
pub const COMPARE_SCOPE: &str = "compare";

/// The version an action about two is started on: the one open.
pub const VERSION_A: &str = "version:a";

/// The version it is held against: the one standing beside it.
pub const VERSION_B: &str = "version:b";

/// The value of `produces` that names a conception refined.
pub const CONCEPTION: &str = "conception";

impl PromptTemplate {
    /// `produces` as the application understands it. An unknown value reads
    /// as prose rather than failing: a profile written for a later kilna
    /// still loads, and its answer is still an answer. (Saving a profile is
    /// stricter — see `ProfileConfig::validate`.)
    pub fn produces(&self) -> Produces {
        match self.produces.as_deref().map(str::trim) {
            Some("score") => Produces::Score,
            Some("scenes") => Produces::Scenes(BoardChange::Replace),
            Some("comment") => Produces::Comment,
            Some("reply") => Produces::Reply,
            Some("description") => Produces::Description,
            Some("canon") => Produces::Canon,
            Some("card-prompt") => Produces::CardPrompt,
            Some("card-note") => Produces::CardNote,
            Some("release") => Produces::Release,
            Some(COVER_IDEAS) => Produces::CoverIdeas,
            Some("words") => Produces::Words,
            Some(super::filing::PROPERTIES) => Produces::Properties,
            Some(BRICKS) => Produces::Bricks,
            Some(TRIALS) => Produces::Trials,
            Some(CONCEPTION) => Produces::Conception,
            Some(value) => {
                if let Some(board) = value.strip_prefix("cards:") {
                    return if board.trim().is_empty() {
                        Produces::Prose
                    } else {
                        Produces::Cards(board.trim().to_owned())
                    };
                }
                if let Some(role) = value.strip_prefix("version:") {
                    return if role.trim().is_empty() {
                        Produces::Prose
                    } else {
                        Produces::Version(role.trim().to_owned())
                    };
                }
                match value.strip_prefix("scenes:").and_then(BoardChange::parse) {
                    Some(change) => Produces::Scenes(change),
                    None => Produces::Prose,
                }
            }
            None => Produces::Prose,
        }
    }

    /// Whether `produces` names something this build knows.
    pub fn produces_is_known(&self) -> bool {
        match self.produces.as_deref().map(str::trim) {
            None | Some("") => true,
            Some(_) => self.produces() != Produces::Prose,
        }
    }

    /// The method, when the action states one worth sending: blank is none.
    /// Whether a button can send it: it has a message to send.
    pub fn sends(&self) -> bool {
        !self.template.trim().is_empty()
    }

    /// The model its runs start with, when it names one.
    pub fn model(&self) -> Option<&str> {
        self.model
            .as_deref()
            .map(str::trim)
            .filter(|model| !model.is_empty())
    }

    pub fn method(&self) -> Option<&str> {
        self.method
            .as_deref()
            .map(str::trim)
            .filter(|method| !method.is_empty())
    }

    /// What the action is about. Anything but `scene` is the work.
    pub fn scope(&self) -> Scope {
        match self.scope.as_deref().map(str::trim) {
            Some(SCENE_SCOPE) => Scope::Scene,
            Some(STYLE_SCOPE) => Scope::Style,
            Some(COMMENT_SCOPE) => Scope::Comment,
            Some(CANON_SCOPE) => Scope::Canon,
            Some(SELECTION_SCOPE) => Scope::Selection,
            Some(RELEASE_SCOPE) => Scope::Release,
            Some(COVER_SCOPE) => Scope::Cover,
            Some(PHRASES_SCOPE) => Scope::Phrases,
            Some(LAB_SCOPE) => Scope::Lab,
            Some(BOARD_SCOPE) => Scope::Board,
            Some(COMPARE_SCOPE) => Scope::Compare,
            _ => Scope::Work,
        }
    }

    /// Whether the action names this kind, or names none and so all. Whether
    /// it is offered there is asked of the profile, which knows what the kind
    /// has: [`ProfileConfig::offers`](crate::profile::config::ProfileConfig::offers).
    pub fn applies_to(&self, kind: &str) -> bool {
        self.kinds.is_empty() || self.kinds.iter().any(|k| k == kind)
    }

    /// Whether a kind has what the action reads and answers into: the forms -
    /// a storyboard, a cover, a board of trials, a conception and the board
    /// its cards land on (v1.40, ADR 0211) - and the texts, by their roles
    /// (ADR 0214). The window's `lacksFor`.
    pub fn held_by(&self, kind: &crate::profile::config::WorkKind) -> bool {
        let reads = self.placeholders();
        let reads = |wanted: &[&str]| reads.iter().any(|name| wanted.contains(&name.as_str()));
        let produces = self.produces();
        let storyboard = matches!(produces, Produces::Scenes(_)) || reads(&["scenes", "scene"]);
        let conception = matches!(produces, Produces::Conception)
            || reads(&["conception", "prepared", "starred", "order"])
            || self
                .placeholders()
                .iter()
                .any(|name| name.starts_with("starred:"));
        let written = match &produces {
            Produces::Version(role) => Some(role.as_str()),
            _ => None,
        };
        let texts = self.placeholders();
        let texts = texts
            .iter()
            .filter_map(|name| name.strip_prefix("role:"))
            .chain(written)
            .all(|role| kind.version_roles.iter().any(|one| one.key == role));
        texts
            && (!storyboard || kind.has_storyboard())
            && (!conception || kind.conception.is_some())
            && (self.scope() != Scope::Cover || kind.cover)
            && (self.scope() != Scope::Lab || kind.lab.is_some())
            && match &produces {
                Produces::Cards(board) => kind
                    .conception
                    .as_ref()
                    .is_some_and(|conception| conception.boards.contains(board)),
                _ => true,
            }
    }

    /// The placeholders the template reads, as written between the braces.
    pub fn placeholders(&self) -> Vec<String> {
        placeholders(&self.template)
    }
}

/// The placeholders a template reads: `{title}`, `{role:lyrics}`, …
///
/// Only what looks like a placeholder counts — a short name, optionally
/// with a `:` argument — so a brace in prose is prose. Each is reported
/// once.
pub fn placeholders(template: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        rest = &rest[open + 1..];
        let Some(close) = rest.find('}') else { break };
        let inner = &rest[..close];
        let looks_like_one = !inner.is_empty()
            && inner
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == ':')
            && inner.chars().next().is_some_and(|c| c.is_ascii_lowercase());
        if looks_like_one && !found.iter().any(|f| f == inner) {
            found.push(inner.to_owned());
        }
        rest = &rest[close + 1..];
    }
    found
}

/// Whether a placeholder is one the renderer fills. `{role:x}` and
/// `{donor:x}` are checked against a vocabulary elsewhere; here only the
/// name is judged.
pub fn is_known_placeholder(name: &str) -> bool {
    matches!(
        name,
        "title"
            | "kind"
            | "status"
            | "body"
            | "scenes"
            | "scene"
            | "donor"
            | "styles"
            | "style_library"
            | "canon"
            | "selection"
            | "register"
            | "neighbours"
            | "fields"
            | "source"
            | "origin"
            | "released"
            | "cover_prompt"
            | "stress"
            | "syllables"
            | "margin"
            | "release"
            | "releases"
            | "ideas"
            | "choices"
            | "phrases"
            | "types"
            | "trials"
            | "cards"
            | "conception"
            | "prepared"
            | "starred"
            | "notes"
            | "order"
            | "score"
            | "previous_version"
            | "collection"
            | WEEK
            | VERSION_A
            | VERSION_B
    ) || name.strip_prefix("role:").is_some_and(|r| !r.is_empty())
        || name
            .strip_prefix("starred:")
            .is_some_and(|b| !b.trim().is_empty())
        || name.strip_prefix("donor:").is_some_and(|r| !r.is_empty())
        || collection_role(name).is_some()
        || name == "lines"
        || name
            .strip_prefix("lines:")
            .is_some_and(|b| !b.trim().is_empty())
        || canon_lens(name).is_some()
}

/// The role a `{collection:<role>}` placeholder reads the other works of the
/// collection in (v1.39).
pub fn collection_role(name: &str) -> Option<&str> {
    name.strip_prefix("collection:")
        .filter(|role| !role.is_empty())
}

/// The lens a `{canon…}` placeholder reads the canon through: `{canon}` is the
/// work's own, every layer; `{canon:cover}` and `{canon:public}` are what a
/// picture and a public text may see (ADR 0043).
pub fn canon_lens(name: &str) -> Option<Lens> {
    match name {
        "canon" => Some(Lens::Work),
        "canon:cover" => Some(Lens::Cover),
        "canon:public" => Some(Lens::Public),
        _ => None,
    }
}

/// Placeholders a template may use.
///
/// Unknown placeholders are left as written rather than blanked: a visible
/// `{typo}` in the prompt is easier to diagnose than a silent gap.
pub fn render(template: &str, values: &[(&str, String)]) -> String {
    let mut rendered = template.to_owned();
    for (key, value) in values {
        rendered = rendered.replace(&format!("{{{key}}}"), value);
    }
    rendered
}

/// What a prompt is rendered against, beyond the work: the version open on
/// the versions tab, and the scene the action was started on.
#[derive(Debug, Clone, Copy, Default)]
pub struct Context<'a> {
    /// The version the action is about — the one open on the versions tab.
    /// It stands in for `{body}` and for `{role:<its role>}`; without it the
    /// work's current version is `{body}` and every role reads its latest
    /// revision, which is what an action started from the overview means.
    pub version_id: Option<&'a str>,
    /// The version standing beside it, for `{version:b}`. Without it, the one
    /// it follows - what the versions tab compares it with by itself.
    pub against_id: Option<&'a str>,
    /// The scene the action is about, for `{scene}`.
    pub scene_id: Option<&'a str>,
    /// The style bricks the person picked, in the order they picked them, for
    /// `{styles}`. Chosen at the moment the action is started rather than
    /// stored on the work: which parts a picture is built from is the
    /// question being asked, and it is a different answer every time.
    pub style_brick_ids: &'a [String],
    /// The lines a person selected in the text, for `{selection}`.
    pub selection: Option<&'a str>,
    /// The person's day, as a date, for `{week}`: the week is the one it
    /// falls in. Given by the window, which knows the person's clock - the
    /// backend knows only UTC, and a Sunday evening west of Greenwich is
    /// already Monday there (v0.106).
    pub today: Option<&'a str>,
}

/// The value of a placeholder that only an action about a work reads with
/// the person's day in hand.
pub const WEEK: &str = "week";

/// Build the prompt for `template` in the context of `work_id`.
///
/// Fails when the template reads a donor the work does not have: an action
/// "from the source" on a work made from nothing would otherwise send a
/// prompt with a silent hole where the source should be.
pub fn for_work(
    conn: &Connection,
    work_id: &str,
    template: &str,
    context: Context<'_>,
) -> Result<String> {
    let work = work::get(conn, work_id)?.ok_or_else(|| Error::not_found("work", work_id))?;
    let config = crate::profile::config_for(conn, &work.profile_id)?;
    let kind = config.vocabulary(&work.kind);
    let wanted = placeholders(template);
    let wants = |name: &str| wanted.iter().any(|w| w == name);

    // The named version, or the current one: what the user is looking at.
    // Roles beyond it are fetched by name so a template can ask for the style
    // as well as the text.
    let named = match context.version_id {
        Some(id) => {
            let found = version::get(conn, id)?.ok_or_else(|| Error::not_found("version", id))?;
            if found.work_id != work.id {
                return Err(Error::refused("link.versionNotOfSource")
                    .param("version", id)
                    .param("title", work.title.clone()));
            }
            Some(found)
        }
        None => None,
    };
    let current = match (&named, &work.current_version_id) {
        (Some(named), _) => Some(named.clone()),
        (None, Some(id)) => version::get(conn, id)?,
        (None, None) => None,
    };

    let mut values: Vec<(&str, String)> = vec![
        ("title", work.title.clone()),
        ("kind", work.kind.clone()),
        ("status", work.status.clone()),
        (
            "body",
            current.as_ref().map(|v| v.body.clone()).unwrap_or_default(),
        ),
    ];

    // The board and the scene: read only when asked for, since a board is
    // pages of text and most actions never look at it.
    if wants("scenes") {
        let scenes = scene::for_work(conn, work_id)?;
        values.push(("scenes", board_table(&scenes, kind)));
    }
    if wants("scene") {
        let rendered = match context.scene_id {
            Some(id) => {
                let found = scene::get(conn, id)?.ok_or_else(|| Error::not_found("scene", id))?;
                if found.work_id != work.id {
                    return Err(Error::refused("prompt.sceneNotOfWork")
                        .param("scene", id)
                        .param("title", work.title.clone()));
                }
                let mut sheet = scene_sheet(&found, kind);
                let cast = scene_cast(conn, &found.id)?;
                if !cast.is_empty() {
                    sheet.push_str("\n\n");
                    sheet.push_str(&cast);
                }
                sheet
            }
            None => String::new(),
        };
        values.push(("scene", rendered));
    }

    // The canon the work draws on: through the work's own eyes, every layer
    // with each fact saying what its layer allows; through a cover's or a
    // public text's, only what they may see (ADR 0043).
    for name in &wanted {
        if let Some(lens) = canon_lens(name) {
            let seen = canon_through(conn, &work, current.as_ref(), lens)?;
            values.push((name.as_str(), seen));
        }
    }
    // The register of repeats, with what this text already takes from it,
    // and the works whose words stand closest - read only when asked for:
    // both walk every work of the workspace (ADR 0044).
    let text = current.as_ref().map(|v| v.body.as_str());
    if wants("register") {
        values.push((
            "register",
            crate::register::sheet::register(conn, &work.profile_id, text)?,
        ));
    }
    if wants("neighbours") {
        let found = crate::register::neighbours::of_text(
            conn,
            &work.profile_id,
            Some(&work.id),
            text.unwrap_or_default(),
            crate::register::sheet::NEIGHBOURS,
        )?;
        values.push(("neighbours", crate::register::sheet::neighbours(&found)));
    }
    // What a singer could get wrong in the text the action reads (ADR 0053).
    if wants("stress") {
        let forms = crate::register::sung_forms(conn, &work.profile_id)?;
        values.push((
            "stress",
            crate::words::sung::sheet(text.unwrap_or_default(), &forms),
        ));
    }
    // What its author noted beside its lines (v1.38, ADR 0195).
    if wants("margin") {
        values.push(("margin", crate::margin::sheet(conn, current.as_ref())?));
    }
    // Which of its lines will not fit the tune (v1.38).
    if wants("syllables") {
        values.push((
            "syllables",
            crate::words::syllables::sheet(text.unwrap_or_default()),
        ));
    }
    // The cover's prompt as it is copied out (v0.135): what a check of the
    // prompt reads - the picture, what to keep out, the second prompt.
    if wants("cover_prompt") {
        let built = crate::cover::read::view(conn, &work.id, None)?.prompts;
        let mut sheet = format!("PICTURE:\n{}", built.picture.trim());
        if !built.negative.trim().is_empty() {
            sheet.push_str(&format!("\n\nNEGATIVE:\n{}", built.negative.trim()));
        }
        if let Some(typography) = built.typography.filter(|text| !text.trim().is_empty()) {
            sheet.push_str(&format!("\n\nSECOND PROMPT:\n{}", typography.trim()));
        }
        values.push(("cover_prompt", sheet));
    }
    // The works that went out, with their words: what a work is held
    // against for a meaning told in other words (ADR 0054).
    if wants("released") {
        values.push((
            "released",
            crate::register::guard::released_sheet(conn, &work.profile_id, &work.id)?,
        ));
    }
    // The lines the owner keeps (ADR 0064): the work's own, or one shelf's by
    // name, each with whose words it is and how it is sung.
    for name in &wanted {
        if name == "lines" || name.starts_with("lines:") {
            let shelf = name.strip_prefix("lines:").map(str::trim);
            values.push((
                name.as_str(),
                crate::lines::sheet(conn, &work.profile_id, &work.id, shelf)?,
            ));
        }
    }
    // The conception (ADR 0065): the idea and the brief, what is starred on
    // its boards, the notes attached, and the whole order a writer works
    // from - each read only when asked for.
    if wants("conception") {
        values.push(("conception", crate::conception::sheet(conn, &work)?));
    }
    if wants("prepared") {
        values.push(("prepared", crate::conception::prepared(conn, &work)?));
    }
    for name in &wanted {
        if name == "starred" || name.starts_with("starred:") {
            let board = name.strip_prefix("starred:").map(str::trim);
            values.push((
                name.as_str(),
                crate::conception::starred(conn, &work, board)?,
            ));
        }
    }
    if wants("notes") {
        values.push(("notes", crate::conception::notes(conn, &work)?));
    }
    if wants("order") {
        values.push(("order", crate::conception::order(conn, &work)?));
    }
    if wants("selection") {
        values.push((
            "selection",
            context.selection.map(str::to_owned).unwrap_or_default(),
        ));
    }
    // The work's own overview fields, each under its word: the facts a text
    // about the work stands on - its mood, its tempo, its idea.
    if wants("fields") {
        values.push(("fields", fields_sheet(&config, &work)));
    }
    // What the work was made from, whole: the song an audio release, a clip
    // or a short goes out as (v0.86). A work made from nothing says so rather
    // than refusing - an action about a standalone video still has a video to
    // write about - which is the difference from `{donor}`.
    if wants("source") {
        values.push(("source", source_sheet(conn, &config, &work.id)?));
    }
    // The title of what it is all made from: the song, for its clip, its
    // audio and a short cut from the clip - what a release's title reads,
    // where the publication's own name ("Song (audio)") is kilna's word for
    // it and not the audience's (v0.90).
    if wants("origin") {
        values.push((
            "origin",
            crate::publication::origin_title(conn, &config, &work)?,
        ));
    }
    // The context a judgement and a revision are made in (v0.106): how the
    // text was judged, what it was before, what it stands among, and what
    // the week has come to - each read only when asked for.
    if wants("score") {
        values.push((
            "score",
            score_sheet(conn, &config, &work, named.as_ref(), current.as_ref())?,
        ));
    }
    if wants("previous_version") {
        values.push((
            "previous_version",
            previous_sheet(conn, kind, current.as_ref())?,
        ));
    }
    if wants(VERSION_A) || wants(VERSION_B) {
        let (open, beside) = compared(conn, &work, current.as_ref(), context.against_id)?;
        let current = work.current_version_id.as_deref();
        values.push((VERSION_A, version_sheet(&open, current)));
        values.push((VERSION_B, version_sheet(&beside, current)));
    }
    if wants("collection") {
        values.push(("collection", collection_sheet(conn, &config, &work)?));
    }
    if wants(WEEK) {
        let today = context
            .today
            .ok_or_else(|| Error::refused("prompt.weekWithoutDay"))?;
        values.push((WEEK, week_sheet(conn, &work.profile_id, today)?));
    }

    // The bricks the person picked, each with the word of the craft that says
    // what it contributes. Read in the order they were picked: a person who
    // names the character first and the place second has said something about
    // which matters more, and re-sorting it would throw that away.
    if wants("styles") {
        let mut bricks = Vec::with_capacity(context.style_brick_ids.len());
        for id in context.style_brick_ids {
            let brick =
                crate::style_brick::get(conn, id)?.ok_or_else(|| Error::not_found("style", id))?;
            if brick.profile_id != work.profile_id {
                return Err(
                    Error::refused("asset.styleOtherWorkspace").param("name", brick.name.clone())
                );
            }
            bricks.push(brick);
        }
        let slots = crate::style_set::channel_slots(conn, &work.profile_id)?;
        values.push(("styles", brick_sheet(&bricks, &config, &slots)));
    }

    // The whole dictionary, for whoever picks bricks rather than writes with
    // them: each ready brick with when to take it.
    if wants("style_library") {
        let bricks = crate::style_brick::list(
            conn,
            &work.profile_id,
            &crate::style_brick::StyleBrickFilter {
                ready_only: true,
                ..Default::default()
            },
        )?
        .into_iter()
        .filter(|brick| crate::style_brick::offered(&config, brick))
        .collect::<Vec<_>>();
        values.push(("style_library", library_sheet(&bricks, &config)));
    }

    let mut rendered = render(template, &values);

    // Every role the work has, as {role:lyrics} and friends: the version that
    // stands for the role - the current draft, the main style prompt - and
    // the newest where nothing is chosen (v0.100.3).
    let roles = version::list(conn, work_id)?;
    let mut seen: Vec<String> = Vec::new();
    for summary in roles {
        if seen.contains(&summary.role) {
            continue;
        }
        seen.push(summary.role.clone());
    }
    for role in &seen {
        // The named version is its role's text, whatever revision is latest:
        // a critique of revision 2 must read revision 2.
        if let Some(named) = named.as_ref().filter(|named| named.role == *role) {
            rendered = rendered.replace(&format!("{{role:{role}}}"), &named.body);
            continue;
        }
        if let Some(standing) = version::for_role(conn, work_id, role)? {
            rendered = rendered.replace(&format!("{{role:{role}}}"), &standing.body);
        }
    }
    // A role of the kind the work has no version in yet is refused, not
    // rendered empty: a critique of nothing is not a critique, and the
    // person is told what to write first. A role the kind does not name
    // stays visible in the prompt, as any unknown placeholder does.
    for name in wanted.iter().filter_map(|w| w.strip_prefix("role:")) {
        if seen.iter().any(|role| role == name) {
            continue;
        }
        if let Some(role) = kind.version_roles.iter().find(|r| r.key == name) {
            return Err(Error::refused("prompt.roleEmpty")
                .param("title", work.title.clone())
                .param(
                    "role",
                    serde_json::to_value(&role.label).unwrap_or_default(),
                ));
        }
    }

    for name in wanted.iter() {
        if let Some(role) = collection_role(name) {
            let texts = collection_texts(conn, &config, &work, role)?;
            rendered = rendered.replace(&format!("{{{name}}}"), &texts);
        }
    }

    // The donor: the first work this one was made from. Refused when the
    // template reads one and there is none, rather than rendered empty.
    if wanted
        .iter()
        .any(|w| w == "donor" || w.starts_with("donor:"))
    {
        let donor = link::sources(conn, work_id)?
            .into_iter()
            .find(|source| source.role == link::DONOR)
            .ok_or_else(|| Error::refused("prompt.noDonor").param("title", work.title.clone()))?;
        rendered = rendered.replace(
            "{donor}",
            &format!("“{}” ({})", donor.source_title, donor.source_kind),
        );
        for name in wanted.iter().filter_map(|w| w.strip_prefix("donor:")) {
            let body = version::for_role(conn, &donor.source_id, name)?
                .map(|v| v.body)
                .unwrap_or_default();
            rendered = rendered.replace(&format!("{{donor:{name}}}"), &body);
        }
    }

    Ok(rendered)
}

/// The board as a table — number, section, seconds, kind of shot, layer,
/// description — for a prompt that reads `{scenes}`. The blocks stay out:
/// a board of fifty scenes with three prompts each is not what an action
/// about the board's shape needs to read. An empty board says so.
pub fn board_table(scenes: &[Scene], kind: &WorkKind) -> String {
    if scenes.is_empty() {
        return "(the board is empty)".to_owned();
    }
    let has_shots = !kind.shot_types.is_empty();
    let has_layers = !kind.layers.is_empty();
    let mut out = String::from(if has_shots {
        "| # | Section | Time | Shot |"
    } else {
        "| # | Section | Time |"
    });
    out.push_str(if has_layers { " Layer |" } else { "" });
    out.push_str(" Description |\n| --- | --- | ---");
    out.push_str(if has_shots { " | ---" } else { "" });
    out.push_str(if has_layers { " | ---" } else { "" });
    out.push_str(" | --- |\n");
    for scene in scenes {
        let cell = |text: &str| text.replace('|', "\\|").replace('\n', " ");
        let mut row = vec![
            scene.position.to_string(),
            cell(scene.section.as_deref().unwrap_or("")),
            span(scene.starts_at, scene.ends_at),
        ];
        if has_shots {
            row.push(cell(
                &scene
                    .shot_type
                    .as_deref()
                    .map_or(String::new(), |key| shot_label(kind, key)),
            ));
        }
        if has_layers {
            row.push(cell(
                &scene
                    .layer
                    .as_deref()
                    .map_or(String::new(), |key| layer_label(kind, key)),
            ));
        }
        row.push(cell(&scene.description));
        out.push_str(&format!("| {} |\n", row.join(" | ")));
    }
    out.trim_end().to_owned()
}

/// One scene whole — its fields and every block it holds — for a prompt
/// that reads `{scene}`.
pub fn scene_sheet(scene: &Scene, kind: &WorkKind) -> String {
    let mut out = format!("Scene {}", scene.position);
    if let Some(section) = scene.section.as_deref().filter(|s| !s.is_empty()) {
        out.push_str(&format!(" · {section}"));
    }
    let time = span(scene.starts_at, scene.ends_at);
    if !time.is_empty() {
        out.push_str(&format!(" · {time}"));
    }
    if let Some(shot) = scene.shot_type.as_deref() {
        out.push_str(&format!(" · {}", shot_label(kind, shot)));
    }
    if let Some(layer) = scene.layer.as_deref() {
        out.push_str(&format!(" · {}", layer_label(kind, layer)));
    }
    out.push('\n');
    if !scene.description.trim().is_empty() {
        out.push_str(&format!("\n{}\n", scene.description.trim()));
    }
    for block in &kind.scene_blocks {
        let Some(text) = scene
            .blocks
            .get(&block.key)
            .and_then(serde_json::Value::as_str)
            .filter(|t| !t.trim().is_empty())
        else {
            continue;
        };
        out.push_str(&format!(
            "\n{} (`{}`):\n{}\n",
            block.label,
            block.key,
            text.trim()
        ));
    }
    out.trim_end().to_owned()
}

/// Who and what a scene is about, as a generator needs them: by description,
/// not by name (ADR 0043). A generator does not know who "Otto" is; it knows
/// "a 27-year-old woman with clay under her nails". A card not described yet
/// is still named, and says so - a silent gap would read as "nobody is here".
pub fn scene_cast(conn: &Connection, scene_id: &str) -> Result<String> {
    let cast = crate::scene_note::for_scene(conn, scene_id)?;
    if cast.is_empty() {
        return Ok(String::new());
    }
    let mut out = String::from("Who and where, as a picture is told:\n");
    for one in cast {
        let Some(card) = crate::note::get(conn, &one.note_id)? else {
            continue;
        };
        let name = card.title.clone().unwrap_or_default();
        match card.prompt.as_deref() {
            Some(prompt) => out.push_str(&format!("- {name}: {prompt}\n")),
            None => out.push_str(&format!("- {name} (not described yet)\n")),
        }
    }
    Ok(out.trim_end().to_owned())
}

/// What is read where the space has no canon.
pub(super) const NO_CANON: &str = "(the canon is empty)";

/// The canon as a work's text reads it (ADR 0043).
pub fn canon_of_work(
    conn: &Connection,
    work: &work::Work,
    current: Option<&crate::work::version::Version>,
) -> Result<String> {
    canon_through(conn, work, current, Lens::Work)
}

/// The canon about a work, as `lens` may read it.
///
/// Every card by name and id, so the answer can name the one it means; and
/// in full the cards the work is about - its own heroes, the cards on its
/// board and the cards its text names. A canon of a hundred cards read whole
/// would bury the text it is meant to serve. A cover and a public text also
/// read the root card whole - the channel's voice, marks and bans are about
/// every work - and neither is told a card exists that is not public.
pub fn canon_through(
    conn: &Connection,
    work: &work::Work,
    current: Option<&crate::work::version::Version>,
    lens: Lens,
) -> Result<String> {
    let cards: Vec<_> = crate::canon::view::cards(
        conn,
        &work.profile_id,
        &crate::canon::view::CardFilter::default(),
    )?
    .into_iter()
    .filter(|card| lens == Lens::Work || card.layer == crate::canon::Layer::Public)
    .collect();
    if cards.is_empty() {
        return Ok(NO_CANON.to_owned());
    }
    let config = crate::profile::config_for(conn, &work.profile_id)?;
    let on_board: Vec<String> = crate::scene_note::for_work(conn, &work.id)?
        .into_iter()
        .map(|one| one.note_id)
        .collect();
    let text = current.map(|v| v.body.as_str()).unwrap_or_default();

    // The banks on these cards are read on the day this work goes out.
    let reading = crate::canon::view::Reading::of_work(conn, &work.id)?;

    let mut index = String::from("Every card, by name:\n");
    let mut full = Vec::new();
    for card in &cards {
        let kind = config
            .note_kind(&card.kind)
            .map_or(card.kind.clone(), |k| k.label.as_str().to_owned());
        let name = card.title.clone().unwrap_or_default();
        index.push_str(&format!("- {name} ({kind}, card `{}`)", card.id));
        if !card.aliases.is_empty() {
            index.push_str(&format!(" — also {}", card.aliases.join(", ")));
        }
        index.push('\n');

        let named = std::iter::once(&name)
            .chain(card.aliases.iter())
            .any(|one| crate::canon::appearances::names_word(text, one));
        let root = lens != Lens::Work && config.card_kind(&card.kind).is_some_and(|kind| kind.root);
        if card.work_id.as_deref() == Some(work.id.as_str())
            || on_board.contains(&card.id)
            || named
            || root
        {
            let seen = crate::canon::view::render_for(conn, &card.id, lens, &reading)?;
            if !seen.is_empty() {
                full.push(seen);
            }
        }
    }
    if full.is_empty() {
        return Ok(index.trim_end().to_owned());
    }
    Ok(format!(
        "{}\n\nThe cards this work is about:\n\n{}",
        index.trim_end(),
        full.join("\n\n")
    ))
}

/// The picked bricks, each under the craft's word for what it contributes.
///
/// The type's label leads the line because that is the whole of what makes a
/// dictionary of parts different from a heap of paragraphs: an assistant told
/// «Environment: a flooded car park at dusk» knows the sentence is the place
/// and not the person, and can therefore write one prompt rather than glue
/// three together. A brick with no description is still listed, by name: a
/// silent gap would read as "there is no character", and the person picked it
/// on purpose.
///
/// The type's `hint` is deliberately absent. It says what to write *about* a
/// brick, which is a question already answered by the time one is being used;
/// carrying it here would ask the generator to take notes.
///
/// A description's `{slots}` are filled from `slots` - the captions of the
/// channel - and a phrase whose caption is empty drops out (`style_set::fill`).
pub fn brick_sheet(
    bricks: &[crate::style_brick::StyleBrick],
    config: &ProfileConfig,
    slots: &crate::style_set::SlotValues,
) -> String {
    let mut out = String::new();
    for brick in bricks {
        let label = config
            .style_type(&brick.type_key)
            .map_or(brick.type_key.clone(), |kind| {
                kind.label.as_str().to_owned()
            });
        // A phrase is its own words: given as written, with what it means -
        // the generator reads the phrase, the writer needs the meaning.
        let phrase = config
            .style_type(&brick.type_key)
            .is_some_and(|kind| kind.form == crate::profile::config::StyleForm::Phrase);
        if phrase && let Some(text) = brick.description.as_deref().map(str::trim) {
            out.push_str(&format!("{label} — “{text}”\n"));
            if let Some(meaning) = &brick.explanation {
                out.push_str(&format!("What it gives: {}\n", meaning.as_str().trim()));
            }
            out.push('\n');
            continue;
        }
        out.push_str(&format!("{} — {}", label, brick.name));
        match brick.description.as_deref().map(str::trim) {
            Some(text) if !text.is_empty() => {
                let text = crate::style_set::fill(text, slots);
                out.push_str(&format!("\n{text}\n\n"));
            }
            _ => out.push_str("\n(not described yet)\n\n"),
        }
    }
    out.trim_end().to_owned()
}

/// Every ready brick, under its type, with its family and when to take it -
/// for `{style_library}`. A retired type is left out: nothing is to be built
/// from it any more. What a brick says is not listed: a picker chooses by
/// name and occasion, and ninety descriptions would bury both.
pub fn library_sheet(bricks: &[crate::style_brick::StyleBrick], config: &ProfileConfig) -> String {
    let mut out = String::new();
    let mut last_type: Option<&str> = None;
    for brick in bricks {
        let style = config.style_type(&brick.type_key);
        if style.is_some_and(|s| s.retired.is_some()) {
            continue;
        }
        if last_type != Some(brick.type_key.as_str()) {
            let label = style.map_or(brick.type_key.as_str(), |s| s.label.as_str());
            out.push_str(&format!("\n## {label}\n"));
            last_type = Some(&brick.type_key);
        }
        out.push_str(&format!("- {} (brick `{}`)", brick.name, brick.id));
        let family = brick
            .family
            .as_deref()
            .and_then(|key| style.and_then(|s| s.families.iter().find(|f| f.key == key)));
        if let Some(family) = family {
            out.push_str(&format!(", {}", family.label.as_str()));
        }
        if let Some(when) = brick
            .when_to_use
            .as_deref()
            .map(str::trim)
            .filter(|w| !w.is_empty())
        {
            out.push_str(&format!(": {when}"));
        }
        out.push('\n');
    }
    if out.is_empty() {
        return "(the style dictionary is empty)".to_owned();
    }
    out.trim().to_owned()
}

/// A work's filled overview fields, one per line under its word, for
/// `{fields}`. A choice reads as the option's word rather than its key, and a
/// yes or no as the word: the model is told what the field says, not how it
/// is stored.
pub fn fields_sheet(config: &ProfileConfig, work: &work::Work) -> String {
    let mut out = String::new();
    for field in config.fields_of(&work.kind) {
        let Some(value) = work.meta.get(&field.key) else {
            continue;
        };
        let text = value_text(field, value);
        if text.is_empty() {
            continue;
        }
        out.push_str(&format!("- {}: {}\n", field.label, text.replace('\n', " ")));
    }
    if out.is_empty() {
        return "(no fields filled in)".to_owned();
    }
    out.trim_end().to_owned()
}

/// A field's value as a line of text: a choice by its word, a list by its
/// entries, an arc section by section - `Verse: longing 3; Chorus: anger 8`.
fn value_text(field: &crate::profile::config::MetaField, value: &serde_json::Value) -> String {
    use serde_json::Value;
    match value {
        Value::String(text) => field
            .options
            .iter()
            .find(|option| option.key == *text)
            .map_or_else(|| text.trim().to_owned(), |option| option.label.to_string()),
        Value::Bool(yes) => (if *yes { "yes" } else { "no" }).to_owned(),
        Value::Null => String::new(),
        Value::Array(_) if field.field_type == crate::profile::config::MetaFieldType::Arc => {
            arc_points(value)
                .into_iter()
                .map(|(section, emotion, intensity)| match intensity {
                    Some(level) => format!("{section}: {emotion} {level}"),
                    None => format!("{section}: {emotion}"),
                })
                .collect::<Vec<_>>()
                .join("; ")
        }
        Value::Array(_) => crate::profile::config::MetaFieldType::entries(value).join("; "),
        other => other.to_string(),
    }
}

/// The points of an arc as `(section, emotion, intensity)`, the ones that say
/// a section or an emotion at all.
pub fn arc_points(value: &serde_json::Value) -> Vec<(String, String, Option<i64>)> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|point| {
            let text = |key: &str| {
                point
                    .get(key)
                    .and_then(serde_json::Value::as_str)
                    .map(|said| said.trim().to_owned())
                    .unwrap_or_default()
            };
            let (section, emotion) = (text("section"), text("emotion"));
            let intensity = point.get("intensity").and_then(serde_json::Value::as_i64);
            (!section.is_empty() || !emotion.is_empty()).then_some((section, emotion, intensity))
        })
        .collect()
}

/// The author's key of a work (v0.146, FR-10 10.1): every field marked
/// `protected` that holds something - a song's anchors - with the rule that
/// keeps it. None when there is nothing to keep.
pub fn protected_block(config: &ProfileConfig, work: &work::Work) -> Option<String> {
    let mut lines = String::new();
    for field in config
        .fields_of(&work.kind)
        .into_iter()
        .filter(|f| f.protected)
    {
        let Some(value) = work.meta.get(&field.key) else {
            continue;
        };
        for entry in crate::profile::config::MetaFieldType::entries(value) {
            lines.push_str(&format!("- {entry}\n"));
        }
    }
    if lines.is_empty() {
        return None;
    }
    Some(format!(
        "\n\nThe author's anchors - the hooks and devices this work keeps. Keep each as it is: \
         do not change, move or drop any of them unless the author asks you to.\n{}",
        lines.trim_end()
    ))
}

/// The rules a work is written by (v1.40, ADR 0215): for every field of its
/// kind that names an entry of the dictionary - the form of a poem, the
/// format of a letter - the field's word, the entry's name and what it asks
/// for. A word the dictionary has no entry for, and an entry not described
/// yet, say no more than the field itself, which `{fields}` gives.
pub fn rules_of(
    conn: &Connection,
    config: &ProfileConfig,
    work: &work::Work,
) -> Result<Vec<(String, String)>> {
    let mut out = Vec::new();
    for field in config.fields_of(&work.kind) {
        let (Some(of), Some(said)) = (
            field.names_rules_of(),
            work.meta
                .get(&field.key)
                .and_then(serde_json::Value::as_str),
        ) else {
            continue;
        };
        let Some(brick) = crate::style_brick::named(conn, &work.profile_id, of, said)? else {
            continue;
        };
        let Some(rules) = brick
            .description
            .as_deref()
            .map(str::trim)
            .filter(|rules| !rules.is_empty())
        else {
            continue;
        };
        out.push((format!("{}: {}", field.label, brick.name), rules.to_owned()));
    }
    Ok(out)
}

/// Add the rules a work is written by to what an action asks of it, unless
/// the action has them already - `{order}` gives them in their place.
pub fn push_rules(
    conn: &Connection,
    config: &ProfileConfig,
    work: &work::Work,
    prompt: &mut String,
) -> Result<()> {
    for (heading, rules) in rules_of(conn, config, work)? {
        if !prompt.contains(&rules) {
            prompt.push_str(&format!("\n\n{heading}. {RULES_ARE_KEPT}\n{rules}"));
        }
    }
    Ok(())
}

/// What the rules of a text are to whoever reads or writes it.
pub const RULES_ARE_KEPT: &str = "The author chose it: write and judge by its rules, and where \
     you would break one, say so and say what it gives.";

/// What a work was made from, for `{source}`: the donor's title and kind, its
/// fields, and the text of every role that is the work itself - the lyrics,
/// not the critique of them nor the style prompt. Each role reads the version
/// that stands for it: the donor's current version, the one marked main, the
/// newest where nothing is chosen.
pub fn source_sheet(conn: &Connection, config: &ProfileConfig, work_id: &str) -> Result<String> {
    let Some(donor) = link::sources(conn, work_id)?
        .into_iter()
        .find(|source| source.role == link::DONOR)
    else {
        return Ok("(this work was not made from another)".to_owned());
    };
    let Some(source) = work::get(conn, &donor.source_id)? else {
        return Ok("(this work was not made from another)".to_owned());
    };
    let kind = config.vocabulary(&source.kind);
    let kind_word = config
        .kind(&source.kind)
        .map_or(source.kind.clone(), |known| known.label.to_string());
    let mut out = format!(
        "“{}” ({kind_word})\n\n{}",
        source.title,
        fields_sheet(config, &source)
    );
    for role in kind
        .version_roles
        .iter()
        .filter(|role| role.counts_as_a_version())
    {
        let body = version::for_role(conn, &source.id, &role.key)?.map(|standing| standing.body);
        let Some(body) = body.filter(|body| !body.trim().is_empty()) else {
            continue;
        };
        out.push_str(&format!("\n\n{}:\n{}", role.label, body.trim()));
    }
    Ok(out)
}

/// The score that speaks for the text an action reads, for `{score}`
/// (v0.106): the newest score of the version the action was started on, and
/// otherwise the work's own - its current version's, or its strongest, by
/// the catalogue's rule ([`crate::score::speaking_score_for`]). Each axis of
/// the kind under its word, with its value against its scale, then the note.
/// A score given to another version than the text read says so: a judgement
/// of revision 2 is not one of revision 3, and a prompt that let it pass for
/// one would have the assistant defend a mark the text no longer earns.
pub fn score_sheet(
    conn: &Connection,
    config: &ProfileConfig,
    work: &work::Work,
    named: Option<&version::Version>,
    reading: Option<&version::Version>,
) -> Result<String> {
    let id: Option<String> = match named {
        Some(version) => conn
            .query_row(
                "SELECT id FROM work_score WHERE version_id = ?1 \
                 ORDER BY scored_at DESC, rowid DESC LIMIT 1",
                params![version.id],
                |row| row.get(0),
            )
            .optional()?,
        None => conn.query_row(
            &format!("SELECT {}", crate::score::speaking_score_for("?1")),
            params![work.id],
            |row| row.get(0),
        )?,
    };
    let Some(score) = id
        .map(|id| crate::score::get(conn, &id))
        .transpose()?
        .flatten()
    else {
        return Ok(match named {
            Some(version) => format!("(revision {} is not scored yet)", version.revision),
            None => "(the work is not scored yet)".to_owned(),
        });
    };

    let kind = config.vocabulary(&work.kind);
    let mut head = format!("Total {} of 100", number(score.total));
    if let Some(key) = &score.tier {
        let tier = kind
            .tiers
            .iter()
            .find(|tier| tier.key == *key)
            .map_or_else(|| key.clone(), |tier| tier.label.to_string());
        head.push_str(&format!(", tier {tier}"));
    }
    head.push_str(&format!(", scored {}", day_of(&score.scored_at)));
    if let Some(rater) = &score.rater {
        head.push_str(&format!(" by {rater}"));
    }
    if let Some(read) = reading
        && score.version_id.as_deref() != Some(read.id.as_str())
    {
        match score.revision {
            Some(revision) => head.push_str(&format!(
                "; given to revision {revision}, not to the text read here"
            )),
            None => head.push_str("; given to a version that is gone, not to the text read here"),
        }
    }

    let mut lines = vec![head];
    for axis in &kind.axes {
        if let Some(stored) = score.axes.get(&axis.key) {
            lines.push(format!("- {}: {}", axis.label, axis_value(axis, stored)));
        }
    }
    // An axis the kind no longer has: the snapshot keeps it, and so does the
    // sheet, under its key - a profile changed does not unsay a judgement.
    for (key, stored) in &score.axes {
        if !kind.axes.iter().any(|axis| axis.key == *key) {
            lines.push(format!("- {key}: {}", plain(stored)));
        }
    }
    if let Some(note) = score
        .note
        .as_deref()
        .map(str::trim)
        .filter(|note| !note.is_empty())
    {
        lines.push(format!("Note: {note}"));
    }
    Ok(lines.join("\n"))
}

/// One stored answer along an axis, as the axis says it: a mark against its
/// scale, yes or no, or the chosen option's word with what it is worth.
fn axis_value(axis: &crate::profile::config::Axis, stored: &serde_json::Value) -> String {
    use crate::profile::config::AxisKind;
    match axis.kind {
        AxisKind::Flag => match axis.value_of(stored) {
            Some(value) if value > 0.0 => "yes".to_owned(),
            Some(_) => "no".to_owned(),
            None => plain(stored),
        },
        AxisKind::Choice => match stored {
            serde_json::Value::String(key) => axis
                .options
                .iter()
                .find(|option| option.key == *key)
                .map_or_else(
                    || key.clone(),
                    |option| {
                        format!(
                            "{} ({} of {})",
                            option.label,
                            number(option.value),
                            number(axis.scale)
                        )
                    },
                ),
            other => axis.value_of(other).map_or_else(
                || plain(other),
                |value| format!("{} of {}", number(value), number(axis.scale)),
            ),
        },
        AxisKind::Scale => axis.value_of(stored).map_or_else(
            || plain(stored),
            |value| format!("{} of {}", number(value), number(axis.scale)),
        ),
    }
}

/// A stored value as text: a string without its quotes.
fn plain(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// A number as a person writes one: `8`, `7.5`, `77.83` - never `8.0`.
fn number(value: f64) -> String {
    let text = format!("{value:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// The day of a stored moment, `2026-10-20` of `2026-10-20T08:15:00.000Z`.
fn day_of(stamp: &str) -> &str {
    stamp.get(..10).unwrap_or(stamp)
}

/// The version before the text an action reads, for `{previous_version}`
/// (v0.106): its body whole, as `{body}` is, by the rule the Versions tab
/// compares by ([`version::before`]). The first version of its role, or a
/// work with no version at all, says so in words rather than leaving a hole
/// a model would read as an empty text.
pub fn previous_sheet(
    conn: &Connection,
    kind: &WorkKind,
    reading: Option<&version::Version>,
) -> Result<String> {
    let Some(reading) = reading else {
        return Ok("(the work has no version yet, so none came before it)".to_owned());
    };
    if let Some(before) = version::before(conn, reading)? {
        return Ok(before.body);
    }
    let role = kind
        .version_roles
        .iter()
        .find(|role| role.key == reading.role)
        .map_or_else(|| reading.role.clone(), |role| role.label.to_string());
    Ok(format!(
        "(nothing came before revision {} of the {role})",
        reading.revision
    ))
}

/// The two versions an action compares (v1.38): the one read, and the one
/// named beside it or, with none named, the one it follows.
///
/// Refused where there is no second one, and where the two are of different
/// roles: a lyric held against a style prompt differs in every line and says
/// nothing.
pub fn compared(
    conn: &Connection,
    work: &work::Work,
    reading: Option<&version::Version>,
    against_id: Option<&str>,
) -> Result<(version::Version, version::Version)> {
    let nothing = || Error::refused("prompt.nothingToCompare").param("title", work.title.clone());
    let open = reading.ok_or_else(nothing)?;
    let beside = match against_id {
        Some(id) => {
            let found = version::get(conn, id)?.ok_or_else(|| Error::not_found("version", id))?;
            if found.work_id != work.id {
                return Err(Error::refused("link.versionNotOfSource")
                    .param("version", id)
                    .param("title", work.title.clone()));
            }
            if found.role != open.role {
                return Err(
                    Error::refused("prompt.versionsOfTwoRoles").param("title", work.title.clone())
                );
            }
            found
        }
        None => version::before(conn, open)?.ok_or_else(nothing)?,
    };
    if beside.id == open.id {
        return Err(nothing());
    }
    Ok((open.clone(), beside))
}

/// A version under its number and its name, the way the list of versions
/// calls it: an answer about two texts has to say which one a line is from.
pub(super) fn version_sheet(version: &version::Version, current: Option<&str>) -> String {
    let mut out = format!("v{}", version.revision);
    if let Some(label) = version.label.as_deref().filter(|l| !l.trim().is_empty()) {
        out.push_str(&format!(" - “{}”", label.trim()));
    }
    if current == Some(version.id.as_str()) {
        out.push_str(" (the current one)");
    }
    format!("{out}\n\n{}", version.body)
}

/// The collection a work stands in, for `{collection}` (v0.106): its title
/// and kind, how many works it holds and is meant to, when it is due, what it
/// is about, and its works in order with this one marked - what a track is
/// judged against when the question is where it goes on the album.
pub fn collection_sheet(
    conn: &Connection,
    config: &ProfileConfig,
    work: &work::Work,
) -> Result<String> {
    let Some(found) = work
        .collection_id
        .as_deref()
        .map(|id| crate::collection::get(conn, id))
        .transpose()?
        .flatten()
    else {
        return Ok("(the work is in no collection)".to_owned());
    };
    let kind_word = config
        .collection_kinds
        .iter()
        .find(|kind| kind.key == found.kind)
        .map_or_else(|| found.kind.clone(), |kind| kind.label.to_string());
    let mut out = format!(
        "“{}” ({kind_word}), {} works",
        found.title,
        found.work_ids.len()
    );
    if let Some(target) = found.target_size {
        out.push_str(&format!(" of {target} planned"));
    }
    if let Some(due) = &found.due_on {
        out.push_str(&format!(", due {due}"));
    }
    if let Some(description) = found
        .description
        .as_deref()
        .map(str::trim)
        .filter(|description| !description.is_empty())
    {
        out.push_str(&format!("\n{description}"));
    }
    // What the collection says in the fields of its kind (v0.179): the month
    // it is, how the month moves - what a track of it is written into.
    for field in config
        .collection_kinds
        .iter()
        .find(|kind| kind.key == found.kind)
        .into_iter()
        .flat_map(|kind| &kind.fields)
    {
        let text = found
            .meta
            .get(&field.key)
            .map(|value| value_text(field, value))
            .unwrap_or_default();
        if !text.is_empty() {
            out.push_str(&format!("\n{}: {text}", field.label));
        }
    }
    out.push('\n');
    for (index, id) in found.work_ids.iter().enumerate() {
        let title = work::get(conn, id)?.map_or_else(|| id.clone(), |member| member.title);
        let mark = if *id == work.id { " - this work" } else { "" };
        out.push_str(&format!("\n{}. {title}{mark}", index + 1));
    }
    Ok(out)
}

/// How many letters of its neighbours' texts one prompt carries: an album of
/// songs whole, and a month of publications not.
const COLLECTION_TEXTS: usize = 40_000;

/// The other works of the collection a work stands in, each with its text in
/// `role`, for `{collection:<role>}` (v1.39): what a song is written against
/// when the record already has nine. In the collection's order, by the number
/// each has there. Where they are more than [`COLLECTION_TEXTS`], the ones
/// standing nearest to this work are read whole and the rest are named.
pub fn collection_texts(
    conn: &Connection,
    config: &ProfileConfig,
    work: &work::Work,
    role: &str,
) -> Result<String> {
    Ok(match collection_others(conn, config, work, role)? {
        None => "(the work is in no collection)".to_owned(),
        Some(others) if others.count() == 0 => {
            "(no other work of the collection has such a text)".to_owned()
        }
        Some(others) => others.sheet(),
    })
}

/// The other works of a collection, as [`collection_texts`] reads them.
pub(super) struct Others {
    /// Where the work itself stands among them.
    here: usize,
    /// Where each stands, its title, and its text once there is one.
    works: Vec<(usize, String, Option<String>)>,
}

/// None for a work in no collection.
pub(super) fn collection_others(
    conn: &Connection,
    config: &ProfileConfig,
    work: &work::Work,
    role: &str,
) -> Result<Option<Others>> {
    let Some(collection) = work
        .collection_id
        .as_deref()
        .map(|id| crate::collection::get(conn, id))
        .transpose()?
        .flatten()
    else {
        return Ok(None);
    };
    let here = collection
        .work_ids
        .iter()
        .position(|id| *id == work.id)
        .unwrap_or(0);
    let mut others: Vec<(usize, String, Option<String>)> = Vec::new();
    for (at, id) in collection.work_ids.iter().enumerate() {
        if *id == work.id {
            continue;
        }
        let Some(member) = work::get(conn, id)? else {
            continue;
        };
        // A clip on the record has no lyrics, and is not short of them.
        if !config
            .vocabulary(&member.kind)
            .version_roles
            .iter()
            .any(|known| known.key == role)
        {
            continue;
        }
        let text = version::for_role(conn, id, role)?
            .map(|version| version.body.trim().to_owned())
            .filter(|text| !text.is_empty());
        others.push((at, member.title, text));
    }
    Ok(Some(Others {
        here,
        works: others,
    }))
}

impl Others {
    pub(super) fn count(&self) -> usize {
        self.works.len()
    }

    pub(super) fn sheet(&self) -> String {
        let others = &self.works;
        let mut nearest: Vec<usize> = (0..others.len()).collect();
        nearest.sort_by_key(|&index| others[index].0.abs_diff(self.here));
        let mut room = COLLECTION_TEXTS;
        let mut whole = vec![true; others.len()];
        for (rank, &index) in nearest.iter().enumerate() {
            let length = others[index].2.as_deref().map_or(0, |t| t.chars().count());
            // The nearest one is read whatever its length.
            whole[index] = rank == 0 || length <= room;
            room = if whole[index] {
                room.saturating_sub(length)
            } else {
                0
            };
        }
        let sheets: Vec<String> = others
            .iter()
            .zip(whole)
            .map(|((at, title, text), whole)| {
                let body = match text {
                    None => "(not written yet)",
                    Some(_) if !whole => "(left out: the texts of the collection are too long)",
                    Some(text) => text,
                };
                format!("### {}. {title}\n\n{body}", at + 1)
            })
            .collect();
        sheets.join("\n\n")
    }
}

/// The week so far, for `{week}` (v0.106): from the Monday of the person's
/// day, read from the operations log by the report the history writes out
/// as Markdown (v0.105) - works made, versions written, scores given and
/// releases out, each work by its title with how many times, then the notes
/// and trials besides. The facts are the report's; the words are the
/// prompt's, as every sheet's are.
pub fn week_sheet(conn: &Connection, profile_id: &str, today: &str) -> Result<String> {
    let format = time::macros::format_description!("[year]-[month]-[day]");
    let day = time::Date::parse(today, &format)
        .map_err(|_| Error::refused("report.badDate").param("value", today))?;
    let monday = day - time::Duration::days(i64::from(day.weekday().number_days_from_monday()));
    let from = format!(
        "{:04}-{:02}-{:02}",
        monday.year(),
        u8::from(monday.month()),
        monday.day()
    );
    let report = crate::report::week(conn, profile_id, &from)?;
    let line = |heading: &str, touched: &[crate::report::Touched]| {
        let count: i64 = touched.iter().map(|work| work.count).sum();
        let works = if touched.is_empty() {
            "none".to_owned()
        } else {
            touched
                .iter()
                .map(|work| {
                    if work.count > 1 {
                        format!("“{}” ×{}", work.title, work.count)
                    } else {
                        format!("“{}”", work.title)
                    }
                })
                .collect::<Vec<_>>()
                .join(", ")
        };
        format!("- {heading} ({count}): {works}")
    };
    Ok([
        format!("The week from Monday {from} to {today}:"),
        line("Works made", &report.made),
        line("Versions written", &report.versions),
        line("Scores given", &report.scored),
        line("Releases out", &report.released),
        format!(
            "- Notes written: {}; trials: {}",
            report.notes, report.trials
        ),
    ]
    .join("\n"))
}

fn shot_label(kind: &WorkKind, key: &str) -> String {
    kind.shot_types
        .iter()
        .find(|s| s.key == key)
        .map_or(key.to_owned(), |s| s.label.as_str().to_owned())
}

fn layer_label(kind: &WorkKind, key: &str) -> String {
    kind.layers
        .iter()
        .find(|l| l.key == key)
        .map_or(key.to_owned(), |l| l.label.as_str().to_owned())
}

fn span(starts_at: Option<f64>, ends_at: Option<f64>) -> String {
    match (starts_at, ends_at) {
        (Some(from), Some(to)) => format!("{}–{}", scene::timecode(from), scene::timecode(to)),
        (Some(from), None) => format!("{}–", scene::timecode(from)),
        (None, Some(to)) => format!("–{}", scene::timecode(to)),
        (None, None) => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_set_of_skills_is_read_marked_or_bare_and_anything_else_refused() {
        let folder = tempfile::tempdir().unwrap();
        let marked = folder.path().join("marked.json");
        std::fs::write(
            &marked,
            r#"{"kilna": "skills", "version": 1, "skills": [{"key": "a", "label": "A", "template": "Read {title}"}]}"#,
        )
        .unwrap();
        let read = read_set(&marked).unwrap();
        assert_eq!(read.len(), 1);
        assert!(read[0].show_in_ui);

        let bare = folder.path().join("bare.json");
        std::fs::write(
            &bare,
            r#"[{"key": "p", "label": "P", "show_in_ui": false, "method": "Do it in order."}]"#,
        )
        .unwrap();
        let read = read_set(&bare).unwrap();
        assert!(!read[0].show_in_ui);
        assert_eq!(read[0].template, "");

        let other = folder.path().join("other.json");
        std::fs::write(&other, r#"{"kilna": "profile", "skills": []}"#).unwrap();
        assert_eq!(
            read_set(&other).unwrap_err().refusal().map(|r| r.code),
            Some("skills.notASet")
        );
        assert_eq!(
            read_set(&folder.path().join("missing.json"))
                .unwrap_err()
                .refusal()
                .map(|r| r.code),
            Some("skills.unreadable")
        );
    }
    use crate::fixtures;
    use crate::link::{self, NewLink};
    use crate::scene::{self, NewScene};
    use crate::work::NewWork;
    use crate::work::version::NewVersion;

    #[test]
    fn placeholders_are_replaced() {
        let rendered = render(
            "Rewrite {title} in {kind}",
            &[("title", "Harbour lights".into()), ("kind", "song".into())],
        );

        assert_eq!(rendered, "Rewrite Harbour lights in song");
    }

    #[test]
    fn an_unknown_placeholder_is_left_visible() {
        let rendered = render("Check {typo}", &[("title", "x".into())]);

        assert_eq!(
            rendered, "Check {typo}",
            "a visible placeholder is easier to diagnose than a silent gap"
        );
    }

    /// The point of a typed dictionary: the assistant is told what each part
    /// contributes, so it can write one prompt instead of gluing three.
    #[test]
    fn picked_styles_reach_the_prompt_under_the_word_for_what_they_are() {
        let (conn, profile_id) = fixtures::workspace();
        let work = work::create(
            &conn,
            &profile_id,
            NewWork {
                kind: "video".into(),
                title: "Harbour lights".into(),
                ..NewWork::default()
            },
        )
        .unwrap();

        let place = crate::style_brick::create(
            &conn,
            &profile_id,
            crate::style_brick::NewStyleBrick {
                type_key: "environment".into(),
                name: "Flooded car park".into(),
                description: Some("Standing water to the ankles, sodium light.".into()),
                hint: Some("only the ground floor".into()),
                ..crate::style_brick::NewStyleBrick::default()
            },
        )
        .unwrap();
        let who = crate::style_brick::create(
            &conn,
            &profile_id,
            crate::style_brick::NewStyleBrick {
                type_key: "character".into(),
                name: "The keeper".into(),
                description: Some("Sixty, weathered, a long grey coat.".into()),
                hint: None,
                ..crate::style_brick::NewStyleBrick::default()
            },
        )
        .unwrap();

        let picked = [place.id.clone(), who.id.clone()];
        let prompt = for_work(
            &conn,
            &work.id,
            "Parts:

{styles}",
            Context {
                style_brick_ids: &picked,
                ..Default::default()
            },
        )
        .unwrap();

        assert!(
            prompt.contains("Environment — Flooded car park"),
            "the type's label leads the part: {prompt}"
        );
        assert!(
            prompt.contains("Standing water to the ankles, sodium light."),
            "the description goes in verbatim: {prompt}"
        );
        assert!(
            prompt.contains("Character — The keeper"),
            "every picked part is there: {prompt}"
        );
        assert!(
            !prompt.contains("only the ground floor"),
            "the author's steer is about writing the description, not about the picture —              carrying it would ask the generator to take notes: {prompt}"
        );
        assert!(
            prompt.find("Flooded car park").unwrap() < prompt.find("The keeper").unwrap(),
            "the order picked is the order of importance, and is kept: {prompt}"
        );
    }

    /// A part with nothing written is still named. A silent gap would read as
    /// "there is no character", and the person picked it on purpose.
    #[test]
    fn a_style_with_no_description_is_listed_as_undescribed_rather_than_dropped() {
        let (conn, profile_id) = fixtures::workspace();
        let work = work::create(
            &conn,
            &profile_id,
            NewWork {
                kind: "video".into(),
                title: "Harbour lights".into(),
                ..NewWork::default()
            },
        )
        .unwrap();
        let bare = crate::style_brick::create(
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

        let picked = [bare.id.clone()];
        let prompt = for_work(
            &conn,
            &work.id,
            "{styles}",
            Context {
                style_brick_ids: &picked,
                ..Default::default()
            },
        )
        .unwrap();

        assert!(prompt.contains("Character — The keeper"), "{prompt}");
        assert!(prompt.contains("not described yet"), "{prompt}");
    }

    /// Reading the dictionary costs a query per brick, so a template that
    /// never asks for it must not pay — the same rule the board follows.
    #[test]
    fn a_template_that_never_asks_for_styles_does_not_refuse_a_missing_one() {
        let (conn, profile_id) = fixtures::workspace();
        let work = work::create(
            &conn,
            &profile_id,
            NewWork {
                kind: "video".into(),
                title: "Harbour lights".into(),
                ..NewWork::default()
            },
        )
        .unwrap();

        let nonsense = ["no such brick".to_owned()];
        let prompt = for_work(
            &conn,
            &work.id,
            "About {title}.",
            Context {
                style_brick_ids: &nonsense,
                ..Default::default()
            },
        )
        .unwrap();

        assert_eq!(prompt, "About Harbour lights.");
    }

    /// A picked brick that is not there is a refusal, not a hole: the person
    /// chose it, and a prompt quietly missing a part is worse than none.
    #[test]
    fn a_style_that_is_not_there_is_refused() {
        let (conn, profile_id) = fixtures::workspace();
        let work = work::create(
            &conn,
            &profile_id,
            NewWork {
                kind: "video".into(),
                title: "Harbour lights".into(),
                ..NewWork::default()
            },
        )
        .unwrap();

        let nonsense = ["no such brick".to_owned()];
        let error = for_work(
            &conn,
            &work.id,
            "{styles}",
            Context {
                style_brick_ids: &nonsense,
                ..Default::default()
            },
        )
        .unwrap_err();

        assert!(error.to_string().contains("no such brick"), "{error}");
    }

    #[test]
    fn a_work_prompt_carries_the_title_and_the_current_body() {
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
                body: "the cranes go still".into(),
                label: None,
                meta: None,
                make_current: true,
                parent_version_id: None,
                trial_id: None,
            },
        )
        .unwrap();

        let prompt = for_work(
            &conn,
            &work.id,
            "About {title}:\n{body}",
            Context::default(),
        )
        .unwrap();

        assert_eq!(prompt, "About Harbour lights:\nthe cranes go still");
    }

    #[test]
    fn a_prompt_can_ask_for_a_role_the_work_is_not_currently_on() {
        let (conn, profile_id) = fixtures::workspace();
        let work = work::create(
            &conn,
            &profile_id,
            NewWork {
                kind: "song".into(),
                title: "Subject".into(),
                ..NewWork::default()
            },
        )
        .unwrap();
        version::create(
            &conn,
            &work.id,
            NewVersion {
                role: "lyrics".into(),
                body: "the words".into(),
                label: None,
                meta: None,
                make_current: true,
                parent_version_id: None,
                trial_id: None,
            },
        )
        .unwrap();
        version::create(
            &conn,
            &work.id,
            NewVersion {
                role: "style".into(),
                body: "slow indie folk".into(),
                label: None,
                meta: None,
                make_current: false,
                parent_version_id: None,
                trial_id: None,
            },
        )
        .unwrap();

        let prompt = for_work(
            &conn,
            &work.id,
            "Text: {role:lyrics}\nStyle: {role:style}",
            Context::default(),
        )
        .unwrap();

        assert_eq!(prompt, "Text: the words\nStyle: slow indie folk");
    }

    /// `{role:style}` is the style prompt the song is made with: the one
    /// marked main, not a newer one written to try something (ADR 0069).
    #[test]
    fn a_role_reads_its_main_version_over_a_newer_one() {
        let (conn, profile_id) = fixtures::workspace();
        let song = fixtures::song(&conn, &profile_id, "Subject");
        let style = |body: &str| {
            version::create(
                &conn,
                &song.id,
                NewVersion {
                    role: "style".into(),
                    body: body.into(),
                    ..NewVersion::default()
                },
            )
            .unwrap()
        };
        let sung = style("slow indie folk");
        style("a faster try");
        version::set_main_at(&conn, &song.id, &sung.id, "2026-10-25T00:00:00Z").unwrap();

        let prompt = for_work(&conn, &song.id, "Style: {role:style}", Context::default()).unwrap();

        assert_eq!(prompt, "Style: slow indie folk");
    }

    #[test]
    fn a_work_without_versions_renders_an_empty_body_rather_than_failing() {
        let (conn, profile_id) = fixtures::workspace();
        let work = work::create(
            &conn,
            &profile_id,
            NewWork {
                kind: "song".into(),
                title: "Empty".into(),
                ..NewWork::default()
            },
        )
        .unwrap();

        let prompt = for_work(&conn, &work.id, "{title}:{body}", Context::default()).unwrap();

        assert_eq!(prompt, "Empty:");
    }

    #[test]
    fn an_unknown_work_fails() {
        let (conn, _) = fixtures::workspace();

        assert!(for_work(&conn, "nope", "{title}", Context::default()).is_err());
    }

    #[test]
    fn placeholders_are_found_once_and_prose_braces_are_not() {
        assert_eq!(
            placeholders("{title} and {role:lyrics}, {title} again; a set {1, 2} and {Not one}"),
            vec!["title".to_owned(), "role:lyrics".to_owned()]
        );
        assert!(is_known_placeholder("donor:lyrics"));
        assert!(is_known_placeholder("scenes"));
        assert!(!is_known_placeholder("typo"));
        assert!(!is_known_placeholder("role:"));
    }

    #[test]
    fn produces_reads_scenes_and_what_they_do_to_the_board() {
        let action = |produces: &str| PromptTemplate {
            show_in_ui: true,
            when: None,
            category: None,
            key: "k".into(),
            label: "K".into(),
            template: String::new(),
            description: None,
            icon: None,
            produces: Some(produces.into()),
            method: None,
            kinds: Vec::new(),
            scope: None,
            web: false,
            model: None,
        };
        assert_eq!(
            action("scenes").produces(),
            Produces::Scenes(BoardChange::Replace)
        );
        assert_eq!(
            action("scenes:add").produces(),
            Produces::Scenes(BoardChange::Add)
        );
        assert_eq!(
            action("scenes:revise").produces(),
            Produces::Scenes(BoardChange::Revise)
        );
        assert_eq!(action("scenes:later").produces(), Produces::Prose);
        assert!(!action("scenes:later").produces_is_known());
        assert!(action("scenes:revise").produces_is_known());
    }

    fn video(conn: &Connection, profile_id: &str, title: &str) -> String {
        work::create(
            conn,
            profile_id,
            NewWork {
                kind: "video".into(),
                title: title.into(),
                ..NewWork::default()
            },
        )
        .unwrap()
        .id
    }

    #[test]
    fn the_board_and_a_scene_render_for_a_video() {
        let (conn, profile_id) = fixtures::workspace();
        let video_id = video(&conn, &profile_id, "The clip");
        let mut blocks = serde_json::Map::new();
        blocks.insert("still".into(), serde_json::json!("cranes, fog, 35mm"));
        let first = scene::create(
            &conn,
            &profile_id,
            NewScene {
                work_id: video_id.clone(),
                section: Some("intro".into()),
                starts_at: Some(0.0),
                ends_at: Some(4.5),
                shot_type: Some("wide".into()),
                layer: Some("story".into()),
                description: Some("the harbour at dawn".into()),
                blocks: Some(blocks),
                ..NewScene::default()
            },
        )
        .unwrap();
        scene::create(
            &conn,
            &profile_id,
            NewScene {
                work_id: video_id.clone(),
                description: Some("a face | turned".into()),
                ..NewScene::default()
            },
        )
        .unwrap();

        let board = for_work(&conn, &video_id, "{scenes}", Context::default()).unwrap();
        assert!(
            board.contains("| 1 | intro | 0:00–0:04.5 | Wide | Story | the harbour at dawn |"),
            "{board}"
        );
        assert!(
            board.contains("| 2 |  |  |  |  | a face \\| turned |"),
            "{board}"
        );
        assert!(
            !board.contains("35mm"),
            "the table leaves the blocks out: {board}"
        );

        let sheet = for_work(
            &conn,
            &video_id,
            "{scene}",
            Context {
                version_id: None,
                scene_id: Some(&first.id),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(
            sheet.starts_with("Scene 1 · intro · 0:00–0:04.5 · Wide · Story\n"),
            "{sheet}"
        );
        assert!(sheet.contains("the harbour at dawn"), "{sheet}");
        assert!(
            sheet.contains("Still frame (`still`):\ncranes, fog, 35mm"),
            "{sheet}"
        );

        let bare = video(&conn, &profile_id, "Bare");
        assert_eq!(
            for_work(&conn, &bare, "{scenes}", Context::default()).unwrap(),
            "(the board is empty)"
        );
        let err = for_work(
            &conn,
            &bare,
            "{scene}",
            Context {
                version_id: None,
                scene_id: Some(&first.id),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert_eq!(err.refusal().map(|r| r.code), Some("prompt.sceneNotOfWork"));
    }

    #[test]
    fn a_donor_is_read_and_its_absence_is_refused() {
        let (conn, profile_id) = fixtures::workspace();
        let song = work::create(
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
            &song.id,
            NewVersion {
                role: "lyrics".into(),
                body: "the cranes go still".into(),
                label: None,
                meta: None,
                make_current: true,
                parent_version_id: None,
                trial_id: None,
            },
        )
        .unwrap();
        let video_id = video(&conn, &profile_id, "The clip");

        let refused = for_work(&conn, &video_id, "from {donor}", Context::default()).unwrap_err();
        assert_eq!(refused.refusal().map(|r| r.code), Some("prompt.noDonor"));

        link::create(
            &conn,
            &profile_id,
            NewLink {
                work_id: video_id.clone(),
                source_id: song.id.clone(),
                role: None,
                source_version_id: None,
            },
        )
        .unwrap();
        let rendered = for_work(
            &conn,
            &video_id,
            "from {donor}:\n{donor:lyrics}|{donor:style}",
            Context::default(),
        )
        .unwrap();
        assert_eq!(
            rendered,
            "from “Harbour lights” (song):\nthe cranes go still|"
        );
    }

    #[test]
    fn a_role_the_kind_names_but_the_work_lacks_is_refused_not_blanked() {
        let (conn, profile_id) = fixtures::workspace();
        let video_id = video(&conn, &profile_id, "The clip");

        let refused = for_work(&conn, &video_id, "{role:plot}", Context::default()).unwrap_err();
        assert_eq!(refused.refusal().map(|r| r.code), Some("prompt.roleEmpty"));

        // A role the kind does not name stays visible, as any unknown
        // placeholder does: the save-time check is what catches it.
        assert_eq!(
            for_work(&conn, &video_id, "{role:lyrics}", Context::default()).unwrap(),
            "{role:lyrics}"
        );
    }
}

#[cfg(test)]
mod version_tests {
    use super::*;
    use crate::fixtures;
    use crate::work::NewWork;
    use crate::work::version::NewVersion;

    /// An action started on revision 1 reads revision 1 — as `{body}` and as
    /// `{role:lyrics}` — while the work has moved on to revision 2. Another
    /// role still reads its latest, and a version of another work is refused.
    #[test]
    fn a_named_version_is_what_the_template_reads() {
        let (mut conn, profile_id) = fixtures::workspace();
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
        let make = |conn: &mut Connection, role: &str, body: &str| {
            version::create(
                conn,
                &work.id,
                NewVersion {
                    role: role.into(),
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
        let first = make(&mut conn, "lyrics", "first draft");
        make(&mut conn, "lyrics", "second draft");
        make(&mut conn, "style", "warm tape");

        let rendered = for_work(
            &conn,
            &work.id,
            "B:{body}|L:{role:lyrics}|S:{role:style}",
            Context {
                version_id: Some(&first),
                scene_id: None,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(rendered, "B:first draft|L:first draft|S:warm tape");

        let latest = for_work(&conn, &work.id, "L:{role:lyrics}", Context::default()).unwrap();
        assert_eq!(latest, "L:second draft", "without a version, the latest");

        let other = work::create(
            &conn,
            &profile_id,
            NewWork {
                kind: "song".into(),
                title: "Other".into(),
                ..NewWork::default()
            },
        )
        .unwrap();
        let err = for_work(
            &conn,
            &other.id,
            "{body}",
            Context {
                version_id: Some(&first),
                scene_id: None,
                ..Default::default()
            },
        )
        .unwrap_err();
        assert_eq!(
            err.refusal().map(|r| r.code),
            Some("link.versionNotOfSource")
        );
    }

    #[test]
    fn produces_is_read_as_the_application_understands_it() {
        let action = |produces: Option<&str>| PromptTemplate {
            show_in_ui: true,
            when: None,
            category: None,
            key: "k".into(),
            label: "K".into(),
            template: String::new(),
            description: None,
            icon: None,
            produces: produces.map(str::to_owned),
            method: None,
            kinds: Vec::new(),
            scope: None,
            web: false,
            model: None,
        };
        assert_eq!(action(None).produces(), Produces::Prose);
        assert_eq!(action(Some("score")).produces(), Produces::Score);
        assert_eq!(
            action(Some("version:critique")).produces(),
            Produces::Version("critique".into())
        );
        assert_eq!(action(Some("version:")).produces(), Produces::Prose);
        assert_eq!(
            action(Some("something-later")).produces(),
            Produces::Prose,
            "an unknown value is prose, not a refusal"
        );
    }

    #[test]
    fn a_scene_names_who_is_in_it_by_description_not_by_name() {
        let (conn, profile_id) = fixtures::workspace();
        let video = fixtures::video(&conn, &profile_id, "The clip");
        let scene = crate::scene::create(
            &conn,
            &profile_id,
            crate::scene::NewScene {
                work_id: video.id.clone(),
                description: Some("at the kiln".into()),
                ..crate::scene::NewScene::default()
            },
        )
        .unwrap();
        let otto = fixtures::card(&conn, &profile_id, "character", "Otto");
        crate::actions::canon::describe(
            &conn,
            &otto.id,
            Some("a woman of 27 with clay on her hands".into()),
            None,
        )
        .unwrap();
        let nobody = fixtures::card(&conn, &profile_id, "character", "Ferris");
        crate::scene_note::attach(&conn, &scene.id, &otto.id).unwrap();
        crate::scene_note::attach(&conn, &scene.id, &nobody.id).unwrap();

        let sheet = for_work(
            &conn,
            &video.id,
            "{scene}",
            Context {
                scene_id: Some(&scene.id),
                ..Context::default()
            },
        )
        .unwrap();
        assert!(
            sheet.contains("a woman of 27 with clay on her hands"),
            "{sheet}"
        );
        assert!(sheet.contains("Ferris (not described yet)"), "{sheet}");
    }
}

/// The context placeholders of v0.106: `{score}`, `{previous_version}`,
/// `{collection}` and `{week}`.
#[cfg(test)]
mod context_tests {
    use super::*;
    use crate::fixtures;
    use crate::work::version::NewVersion;
    use serde_json::json;

    fn render(conn: &Connection, work_id: &str, template: &str, context: Context<'_>) -> String {
        for_work(conn, work_id, template, context).unwrap()
    }

    /// The score of the text read speaks for it; a score of an older
    /// revision still speaks for the work, and says it judged another text.
    #[test]
    fn the_score_says_which_text_it_judged() {
        let (conn, profile_id) = fixtures::workspace();
        let song = fixtures::song(&conn, &profile_id, "Tide");
        assert_eq!(
            render(&conn, &song.id, "{score}", Context::default()),
            "(the work is not scored yet)"
        );

        let first = fixtures::version(&conn, &song.id, "lyrics", "one");
        crate::score::create(
            &conn,
            &song.id,
            crate::score::NewScore {
                axes: json!({ "hook": 8, "lyrics": 7.5, "gone": "kept" })
                    .as_object()
                    .cloned()
                    .unwrap(),
                version_id: None,
                note: Some("  the chorus lands ".into()),
                rater: None,
            },
        )
        .unwrap();

        let own = render(
            &conn,
            &song.id,
            "{score}",
            Context {
                version_id: Some(&first.id),
                ..Context::default()
            },
        );
        assert!(own.starts_with("Total "), "{own}");
        assert!(!own.contains("not to the text read here"), "{own}");
        assert!(
            own.contains("\n- Hook: 8 of 10\n- Lyrics: 7.5 of 10\n"),
            "{own}"
        );
        assert!(
            own.contains("- gone: kept"),
            "an axis the kind no longer has stays readable: {own}"
        );
        assert!(own.ends_with("Note: the chorus lands"), "{own}");

        let second = fixtures::version(&conn, &song.id, "lyrics", "two");
        let moved_on = render(&conn, &song.id, "{score}", Context::default());
        assert!(
            moved_on.contains("given to revision 1, not to the text read here"),
            "{moved_on}"
        );
        assert_eq!(
            render(
                &conn,
                &song.id,
                "{score}",
                Context {
                    version_id: Some(&second.id),
                    ..Context::default()
                },
            ),
            "(revision 2 is not scored yet)"
        );
    }

    /// The version before is the one written from, while it is there in its
    /// role, and the revision before otherwise - the Versions tab's rule.
    #[test]
    fn the_previous_version_is_the_parent_or_the_revision_before() {
        let (conn, profile_id) = fixtures::workspace();
        let song = fixtures::song(&conn, &profile_id, "Tide");
        assert_eq!(
            render(&conn, &song.id, "{previous_version}", Context::default()),
            "(the work has no version yet, so none came before it)"
        );
        let first = fixtures::version(&conn, &song.id, "lyrics", "one");
        let second = fixtures::version(&conn, &song.id, "lyrics", "two");
        version::create(
            &conn,
            &song.id,
            NewVersion {
                role: "lyrics".into(),
                body: "three".into(),
                parent_version_id: Some(first.id.clone()),
                ..NewVersion::default()
            },
        )
        .unwrap();

        let about = |id: &str| {
            render(
                &conn,
                &song.id,
                "{previous_version}",
                Context {
                    version_id: Some(id),
                    ..Context::default()
                },
            )
        };
        assert_eq!(
            render(&conn, &song.id, "{previous_version}", Context::default()),
            "one",
            "the current third was written from the first"
        );
        assert_eq!(about(&second.id), "one", "the second follows the first");
        assert_eq!(
            about(&first.id),
            "(nothing came before revision 1 of the Lyrics)"
        );
    }

    /// A work in a collection reads it in order, itself marked; a loose one
    /// says it is loose.
    #[test]
    fn the_collection_is_read_in_order_with_the_work_marked() {
        let (conn, profile_id) = fixtures::workspace();
        let first = fixtures::song(&conn, &profile_id, "Harbour lights");
        let second = fixtures::song(&conn, &profile_id, "Tide");
        assert_eq!(
            render(&conn, &second.id, "{collection}", Context::default()),
            "(the work is in no collection)"
        );
        let album = crate::collection::create(
            &conn,
            &profile_id,
            crate::collection::NewCollection {
                kind: "album".into(),
                title: "Night ferries".into(),
                description: Some("Crossings after dark.".into()),
                meta: None,
                target_size: Some(4),
                due_on: Some("2026-12-01".into()),
            },
        )
        .unwrap();
        crate::collection::set_contents(&conn, &album.id, &[first.id.clone(), second.id.clone()])
            .unwrap();

        assert_eq!(
            render(&conn, &second.id, "{collection}", Context::default()),
            "“Night ferries” (Album), 2 works of 4 planned, due 2026-12-01\n\
             Crossings after dark.\n\n\
             1. Harbour lights\n\
             2. Tide - this work"
        );
    }

    /// The other works are read in their order; one of a kind without the role
    /// is not missed, one with nothing written says so, and where there is no
    /// room for all the nearest are read.
    #[test]
    fn the_texts_of_the_collection_are_read_around_the_work() {
        let (conn, profile_id) = fixtures::workspace();
        let read = |id: &str| render(&conn, id, "{collection:lyrics}", Context::default());
        let songs: Vec<String> = ["Harbour lights", "Tide", "Rope", "Pier"]
            .iter()
            .map(|title| fixtures::song(&conn, &profile_id, title).id)
            .collect();
        assert_eq!(read(&songs[1]), "(the work is in no collection)");

        let clip = fixtures::video(&conn, &profile_id, "Tide, the clip");
        let album = crate::collection::create(
            &conn,
            &profile_id,
            crate::collection::NewCollection {
                kind: "album".into(),
                title: "Night ferries".into(),
                description: None,
                meta: None,
                target_size: None,
                due_on: None,
            },
        )
        .unwrap();
        let order = [&songs[0], &songs[1], &clip.id, &songs[2], &songs[3]].map(Clone::clone);
        crate::collection::set_contents(&conn, &album.id, &order).unwrap();
        fixtures::version(&conn, &songs[0], "lyrics", "The lamps go out");
        fixtures::version(&conn, &songs[1], "lyrics", "The water comes in");
        fixtures::version(&conn, &songs[3], "lyrics", "Nobody on the pier");
        assert_eq!(
            read(&songs[1]),
            "### 1. Harbour lights\n\nThe lamps go out\n\n\
             ### 4. Rope\n\n(not written yet)\n\n\
             ### 5. Pier\n\nNobody on the pier"
        );

        let long = "la ".repeat(COLLECTION_TEXTS / 4);
        for id in [&songs[0], &songs[2], &songs[3]] {
            fixtures::version(&conn, id, "lyrics", &long);
        }
        let told = read(&songs[1]);
        assert_eq!(told.matches("(left out").count(), 2, "one fits, not three");
        assert!(told.starts_with("### 1. Harbour lights\n\nla la"));
    }

    /// The week runs from the Monday of the person's day, and is read from
    /// the operations log.
    #[test]
    fn the_week_is_counted_from_the_monday_of_the_persons_day() {
        let (conn, _) = fixtures::workspace();
        let song = crate::actions::work::create(
            &conn,
            crate::work::NewWork {
                kind: "song".into(),
                title: "Tide".into(),
                ..Default::default()
            },
        )
        .unwrap();
        for body in ["first", "second"] {
            crate::actions::version::create(
                &conn,
                &song.id,
                NewVersion {
                    role: "lyrics".into(),
                    body: body.into(),
                    ..NewVersion::default()
                },
            )
            .unwrap();
        }
        let today = crate::time::now()[..10].to_owned();

        let week = render(
            &conn,
            &song.id,
            "{week}",
            Context {
                today: Some(&today),
                ..Context::default()
            },
        );
        assert!(week.contains("- Works made (1): “Tide”"), "{week}");
        assert!(week.contains("- Versions written (2): “Tide” ×2"), "{week}");
        assert!(week.contains("- Scores given (0): none"), "{week}");

        // A Sunday belongs to the week that began six days before it.
        let sunday = render(
            &conn,
            &song.id,
            "{week}",
            Context {
                today: Some("2026-11-01"),
                ..Context::default()
            },
        );
        assert!(
            sunday.starts_with("The week from Monday 2026-10-26 to 2026-11-01:"),
            "{sunday}"
        );
    }

    /// Without the person's day the week is refused, not guessed from UTC.
    #[test]
    fn the_week_without_a_day_is_refused() {
        let (conn, profile_id) = fixtures::workspace();
        let song = fixtures::song(&conn, &profile_id, "Tide");
        let refused = for_work(&conn, &song.id, "{week}", Context::default()).unwrap_err();
        assert_eq!(
            refused.refusal().map(|r| r.code),
            Some("prompt.weekWithoutDay")
        );
    }

    #[test]
    fn numbers_are_written_as_a_person_writes_them() {
        assert_eq!(number(8.0), "8");
        assert_eq!(number(7.5), "7.5");
        assert_eq!(number(77.833), "77.83");
        assert_eq!(number(100.0), "100");
        assert_eq!(number(0.0), "0");
    }
}
