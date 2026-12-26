//! A proposal as a person goes through it (v1.16, ADR 0173): what changes in
//! one phrase, then each part as it was and as it would become, by the key it
//! is kept by.
//!
//! The chat's card says what a proposal is; a queue of them, from every space,
//! has to say what each *does* before its chat is opened. Every kind answers
//! here in the same shape, so one screen reads them all - and a part that has
//! a key is a part [`apply`](super::apply) can be told to keep by itself.

use serde_json::json;

use super::*;
use crate::assistant::apply::{said_of_playlist, said_slot};
use crate::assistant::property;
use crate::canon::proposal::FactChange;
use crate::profile::config::{MetaFieldType, WorkKind};
use crate::speech::Speech;

/// A proposal gone through part by part.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct ProposalReview {
    /// What it is about, in a word: the work, the card, the brick.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
    /// Who proposed it, when it came from outside the window.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client: Option<String>,
    /// What accepting it changes, and what it leaves alone.
    pub plain: String,
    /// Why, as whoever proposed it said.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    pub parts: Vec<Part>,
    /// The parts are ways to say one thing: one is taken, not several.
    pub one_of: bool,
    /// Why it cannot be accepted as it stands, all of it.
    pub problems: Vec<String>,
}

/// One thing a proposal changes.
#[derive(Debug, Clone, Default, PartialEq, Serialize, ts_rs::TS)]
#[ts(rename = "ProposalPart")]
pub struct Part {
    /// What it is kept by; none for a part that goes with the whole.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    pub label: String,
    /// What stands now; none where there is nothing yet.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub was: Option<String>,
    /// What it becomes; none where it is taken away.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub now: Option<String>,
    /// What to know before taking it: a fact it contradicts, how sure the
    /// proposer is.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// What it is made of, for an item that is a proposal of its own.
    pub parts: Vec<Part>,
}

impl Part {
    fn new(label: impl Into<String>, now: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            now: filled(now.into()),
            ..Self::default()
        }
    }

    fn gone(label: impl Into<String>, was: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            was: filled(was.into()),
            ..Self::default()
        }
    }

    fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    fn at(self, sort: &str, index: usize) -> Self {
        self.key(format!("{sort}:{index}"))
    }

    fn was(mut self, was: Option<String>) -> Self {
        self.was = was.and_then(filled);
        self
    }

    fn note(mut self, note: Option<String>) -> Self {
        self.note = note.and_then(filled);
        self
    }

    fn of(mut self, parts: Vec<Part>) -> Self {
        self.parts = parts;
        self
    }
}

fn filled(text: String) -> Option<String> {
    (!text.trim().is_empty()).then(|| text.trim_end().to_owned())
}

fn joined(parts: &[&str]) -> String {
    let said: Vec<&str> = parts
        .iter()
        .copied()
        .filter(|part| !part.trim().is_empty())
        .collect();
    said.join(" · ")
}

/// What a proposal says of itself, before the message's own things are added.
#[derive(Default)]
struct Read {
    about: Option<String>,
    plain: String,
    why: Option<String>,
    parts: Vec<Part>,
    one_of: bool,
}

/// What a message proposes, part by part, in the language of the speech.
/// Refused for a message that proposes nothing, or that was answered.
pub fn review(conn: &Connection, message_id: &str, speech: Speech<'_>) -> Result<ProposalReview> {
    let message = assistant::message(conn, message_id)?
        .ok_or_else(|| Error::not_found("message", message_id))?;
    if message.meta.contains_key("applied") {
        return Err(Error::refused("proposal.alreadyApplied"));
    }
    if message.meta.contains_key(DISMISSED) {
        return Err(Error::refused("proposal.dismissed"));
    }
    let proposal = stored_proposal(&message.meta)?;
    let chat = assistant::get(conn, &message.chat_id)?
        .ok_or_else(|| Error::not_found("chat", &message.chat_id))?;
    let config = crate::profile::config_for(conn, &chat.profile_id)?;
    let whole = Overrides::default();
    let on = On {
        conn,
        config: &config,
        chat: &chat,
        overrides: &whole,
    };
    let reading = Reading {
        conn,
        config: &config,
        chat: &chat,
        body: &message.body,
        message_id: Some(message_id),
        speech,
    };
    let read = reading.read(&proposal)?;
    let said = |key: &str| {
        message
            .meta
            .get(key)
            .and_then(Value::as_str)
            .map(str::to_owned)
            .and_then(filled)
    };
    let work = match chat.work_id.as_deref() {
        Some(id) => work::get(conn, id)?.map(|work| work.title),
        None => None,
    };
    Ok(ProposalReview {
        about: read.about.or(work),
        client: said("client"),
        plain: read.plain,
        why: said("note").or(read.why),
        parts: read.parts,
        one_of: read.one_of,
        problems: check(&on, &proposal)?
            .iter()
            .map(|reason| speech.say_reason(reason))
            .collect(),
    })
}

struct Reading<'a> {
    conn: &'a Connection,
    config: &'a ProfileConfig,
    chat: &'a Chat,
    /// The text the proposal came with: a version's, a note's own words.
    body: &'a str,
    /// The message, for a proposal that is one; none for an item of a batch.
    message_id: Option<&'a str>,
    speech: Speech<'a>,
}

impl Reading<'_> {
    fn say(&self, key: &str) -> String {
        self.speech.say(key)
    }

    fn say_with(&self, key: &str, values: &[(&str, Value)]) -> String {
        self.speech.say_with(key, values)
    }

    /// The work the chat is on, and the words of its kind.
    fn work(&self) -> Result<Option<work::Work>> {
        match self.chat.work_id.as_deref() {
            Some(id) => work::get(self.conn, id),
            None => Ok(None),
        }
    }

    fn title_of(&self, work_id: &str) -> Result<Option<String>> {
        Ok(work::get(self.conn, work_id)?.map(|work| work.title))
    }

    fn role(&self, kind: &WorkKind, key: &str) -> String {
        kind.version_roles
            .iter()
            .find(|role| role.key == key)
            .map_or_else(
                || key.to_owned(),
                |role| self.speech.word(&role.label).to_owned(),
            )
    }

    /// A field of the overview by its word.
    fn field(&self, key: &str) -> String {
        self.config
            .work_meta_fields
            .iter()
            .find(|field| field.key == key)
            .map_or_else(
                || key.to_owned(),
                |field| self.speech.word(&field.label).to_owned(),
            )
    }

    /// The value of a field of the overview: a choice by its word, a list by
    /// its entries.
    fn value(&self, key: &str, value: &Value) -> String {
        let field = self
            .config
            .work_meta_fields
            .iter()
            .find(|field| field.key == key);
        match value {
            Value::Null => String::new(),
            Value::String(text) => field
                .and_then(|field| field.options.iter().find(|option| option.key == *text))
                .map_or_else(
                    || text.clone(),
                    |option| self.speech.word(&option.label).to_owned(),
                ),
            Value::Bool(yes) => self.say(if *yes {
                "proposalReview.yes"
            } else {
                "proposalReview.no"
            }),
            Value::Array(_) => match field.map(|field| field.field_type) {
                Some(MetaFieldType::Arc) => crate::assistant::prompt::arc_points(value)
                    .into_iter()
                    .map(|(section, emotion, level)| {
                        let level = level.map(|level| format!(" {level}")).unwrap_or_default();
                        format!("{section}: {emotion}{level}")
                    })
                    .collect::<Vec<_>>()
                    .join("\n"),
                _ => MetaFieldType::entries(value).join(", "),
            },
            other => other.to_string(),
        }
    }

    fn read(&self, proposal: &Proposal) -> Result<Read> {
        match proposal {
            Proposal::Version { role, label, from } => {
                self.version(role, label.as_deref(), from.as_deref())
            }
            Proposal::Score {
                axes, note, vibe, ..
            } => self.score(axes, note.as_deref(), vibe.as_ref()),
            Proposal::Note {
                title,
                attribution,
                shelf,
                ..
            } => {
                let label = title
                    .clone()
                    .and_then(filled)
                    .unwrap_or_else(|| self.say("proposalReview.part.note"));
                let note = joined(&[
                    attribution.as_deref().unwrap_or_default(),
                    shelf.as_deref().unwrap_or_default(),
                ]);
                Ok(Read {
                    plain: self.say("proposalReview.plain.note"),
                    parts: vec![Part::new(label, self.body).note(Some(note))],
                    ..Read::default()
                })
            }
            Proposal::Notes { notes } => Ok(self.notes(notes)),
            Proposal::Work(package) => self.package(package),
            Proposal::Profile { changes, .. } => Ok(Read {
                plain: self.say("proposalReview.plain.profile"),
                parts: changes
                    .iter()
                    .enumerate()
                    .map(|(index, change)| Part {
                        was: change.was.as_ref().map(document),
                        now: change.becomes.as_ref().map(document),
                        ..Part::new(change.path.clone(), "").at("change", index)
                    })
                    .collect(),
                ..Read::default()
            }),
            Proposal::Scenes { scenes, change } => self.scenes(scenes, *change),
            Proposal::Comment {
                channel,
                work_id,
                author,
                body,
                commented_on,
                about,
            } => {
                let under = match work_id {
                    Some(id) => self.title_of(id)?,
                    None => about.clone(),
                };
                Ok(Read {
                    about: under,
                    plain: self.say_with(
                        "proposalReview.plain.comment",
                        &[("channel", json!(channel))],
                    ),
                    parts: vec![Part::new(
                        joined(&[
                            author.as_deref().unwrap_or_default(),
                            commented_on.as_deref().unwrap_or_default(),
                        ])
                        .to_owned(),
                        body.clone(),
                    )]
                    .into_iter()
                    .map(|part| Part {
                        label: filled(part.label.clone())
                            .unwrap_or_else(|| self.say("proposalReview.part.comment")),
                        ..part
                    })
                    .collect(),
                    ..Read::default()
                })
            }
            Proposal::Reply {
                comment_id,
                variants,
                context,
                ..
            } => self.reply(comment_id, variants, context.clone()),
            Proposal::Description { style_id } => {
                let brick = crate::style_brick::get(self.conn, style_id)?;
                Ok(Read {
                    about: brick.as_ref().map(|brick| brick.name.clone()),
                    plain: self.say("proposalReview.plain.description"),
                    parts: vec![
                        Part::new(self.say("proposalReview.part.description"), self.body)
                            .was(brick.and_then(|brick| brick.description)),
                    ],
                    ..Read::default()
                })
            }
            Proposal::Canon { package } => self.canon(package),
            Proposal::Words { package } => Ok(self.words(package)),
            Proposal::Styles { package } => self.styles(package),
            Proposal::Bricks { package } => Ok(Read {
                plain: self.say("proposalReview.plain.bricks"),
                parts: package
                    .bricks
                    .iter()
                    .enumerate()
                    .map(|(index, brick)| {
                        Part::new(
                            brick.phrase.clone(),
                            self.speech.word(&brick.explanation).to_owned(),
                        )
                        .key(crate::phrase::proposal::item(index))
                        .note(brick.when.clone())
                    })
                    .collect(),
                ..Read::default()
            }),
            Proposal::Short {
                style,
                work_id,
                variant,
            } => self.short(style.as_deref(), work_id.as_deref(), variant.as_deref()),
            Proposal::CardPrompt { note_id, .. } => self.card(note_id, true),
            Proposal::CardNote { note_id } => self.card(note_id, false),
            Proposal::Release {
                release_id,
                fields,
                slot,
                ..
            } => self.release(release_id, fields, slot.as_ref()),
            Proposal::Discard(said) => Ok(Read {
                about: Some(said.work_title.clone()),
                plain: self.say("proposalReview.plain.discard"),
                why: Some(said.reason.clone()),
                parts: vec![Part::gone(
                    said.work_title.clone(),
                    crate::assistant::apply::render_discard(
                        &crate::assistant::proposal::ProposedDiscard {
                            reason: String::new(),
                            ..(**said).clone()
                        },
                        self.speech,
                    )
                    .trim(),
                )],
                ..Read::default()
            }),
            Proposal::Playlists { package } => Ok(self.playlists(package)),
            Proposal::CoverIdeas { work_id, ideas, .. } => Ok(Read {
                about: self.title_of(work_id)?,
                plain: self.say("proposalReview.plain.coverIdeas"),
                parts: self.ideas(ideas),
                ..Read::default()
            }),
            Proposal::Trials {
                work_id, trials, ..
            } => Ok(Read {
                about: self.title_of(work_id)?,
                plain: self.say("proposalReview.plain.trials"),
                parts: self.trials(trials),
                ..Read::default()
            }),
            Proposal::Cards {
                work_id,
                board,
                cards,
                ..
            } => {
                let name = self
                    .config
                    .board(board)
                    .map_or(board.as_str(), |board| self.speech.word(&board.label));
                Ok(Read {
                    about: self.title_of(work_id)?,
                    plain: self.say_with("proposalReview.plain.cards", &[("board", json!(name))]),
                    parts: cards
                        .iter()
                        .enumerate()
                        .map(|(index, card)| self.board_card(board, card).at("card", index))
                        .collect(),
                    ..Read::default()
                })
            }
            Proposal::Month {
                month,
                items,
                terms,
                ..
            } => self.month(month.clone(), items, terms),
            Proposal::Media { items } => Ok(Read {
                plain: self.say("proposalReview.plain.media"),
                parts: items
                    .iter()
                    .enumerate()
                    .map(|(index, item)| {
                        Part::new(item.work_title.clone(), item.path.clone())
                            .at("media", index)
                            .note(item.reason.clone())
                    })
                    .collect(),
                ..Read::default()
            }),
            Proposal::Batch { items } => self.batch(items),
        }
    }

    fn version(&self, role: &str, label: Option<&str>, from: Option<&str>) -> Result<Read> {
        let Some(found) = self.work()? else {
            return Ok(Read {
                parts: vec![Part::new(role, self.body)],
                ..Read::default()
            });
        };
        let name = self.role(self.config.vocabulary(&found.kind), role);
        // Against the text it was written from, else the one that stands for
        // the role now.
        let base = match from.or(self.chat.version_id.as_deref()) {
            Some(id) if version::in_line(self.conn, &found.id, role, id)? => {
                version::get(self.conn, id)?
            }
            _ => version::for_role(self.conn, &found.id, role)?,
        };
        let heading = joined(&[&name, label.unwrap_or_default()]);
        Ok(Read {
            plain: self.say_with("proposalReview.plain.version", &[("role", json!(name))]),
            parts: vec![Part::new(heading, self.body).was(base.map(|version| version.body))],
            ..Read::default()
        })
    }

    fn axes(&self, kind: &WorkKind, axes: &Map<String, Value>) -> Vec<Part> {
        axes.iter()
            .map(
                |(key, value)| match kind.axes.iter().find(|axis| axis.key == *key) {
                    Some(axis) => Part::new(
                        self.speech.word(&axis.label),
                        match value {
                            Value::Number(mark) => format!("{mark} / {}", axis.scale),
                            Value::String(text) => text.clone(),
                            other => other.to_string(),
                        },
                    ),
                    None => Part::new(key.clone(), value.to_string()),
                },
            )
            .collect()
    }

    fn vibe(&self, vibe: &work::Vibe) -> String {
        let said = property::say(
            &property::PropertyChange::Vibe {
                was: None,
                becomes: vibe.clone(),
            },
            self.config,
            "",
            self.speech,
        );
        said.becomes
    }

    fn score(
        &self,
        axes: &Map<String, Value>,
        note: Option<&str>,
        vibe: Option<&work::Vibe>,
    ) -> Result<Read> {
        let kind = self.work()?.map(|work| work.kind).unwrap_or_default();
        let mut parts = self.axes(self.config.vocabulary(&kind), axes);
        if let Some(vibe) = vibe {
            parts.push(Part::new(self.say("proposalBody.vibe"), self.vibe(vibe)));
        }
        Ok(Read {
            plain: self.say("proposalReview.plain.score"),
            why: note.map(str::to_owned),
            parts,
            ..Read::default()
        })
    }

    fn notes(&self, notes: &[ProposedNote]) -> Read {
        let fresh = notes.iter().filter(|note| note.note.is_none()).count();
        Read {
            plain: self.say_with(
                "proposalReview.plain.notes",
                &[
                    ("fresh", json!(fresh)),
                    ("changed", json!(notes.len() - fresh)),
                ],
            ),
            parts: notes
                .iter()
                .enumerate()
                .map(|(index, one)| self.note(one).at("note", index))
                .collect(),
            ..Read::default()
        }
    }

    fn note(&self, one: &ProposedNote) -> Part {
        let before = one.before.as_ref();
        let label = before
            .and_then(|before| before.title.clone())
            .or_else(|| one.title.clone())
            .and_then(filled)
            .unwrap_or_else(|| self.say("proposalReview.part.note"));
        let mut parts = Vec::new();
        if let Some(before) = before {
            let was = |text: &Option<String>| text.clone();
            if let Some(title) = one
                .title
                .clone()
                .filter(|title| before.title.as_ref() != Some(title))
            {
                parts.push(
                    Part::new(self.say("proposalBody.property.title"), title)
                        .was(was(&before.title)),
                );
            }
            if !one.tags.is_empty() && one.tags != before.tags {
                parts.push(
                    Part::new(self.say("proposalBody.property.tags"), one.tags.join(", "))
                        .was(Some(before.tags.join(", "))),
                );
            }
            if let Some(kind) = one
                .kind
                .as_ref()
                .filter(|kind| before.kind.as_ref() != Some(kind))
            {
                let word = |key: &str| {
                    self.config.note_kind(key).map_or_else(
                        || key.to_owned(),
                        |kind| self.speech.word(&kind.label).to_owned(),
                    )
                };
                parts.push(
                    Part::new(self.say("proposalReview.part.kind"), word(kind))
                        .was(before.kind.as_deref().map(word)),
                );
            }
            if one.off_work {
                parts.push(Part::gone(
                    self.say("proposalReview.part.work"),
                    before.work.clone().unwrap_or_default(),
                ));
            } else if let Some(home) = &one.to_work {
                parts.push(
                    Part::new(self.say("proposalReview.part.work"), home.clone())
                        .was(was(&before.work)),
                );
            }
        }
        let aside = joined(&[
            one.attribution.as_deref().unwrap_or_default(),
            one.shelf.as_deref().unwrap_or_default(),
        ]);
        Part::new(label, one.body.clone())
            .was(
                before
                    .filter(|_| !one.body.trim().is_empty())
                    .map(|before| before.body.clone()),
            )
            .note(Some(aside))
            .of(parts)
    }

    fn package(&self, package: &WorkPackage) -> Result<Read> {
        let found = self.work()?;
        let kind_key = found
            .as_ref()
            .map(|work| work.kind.clone())
            .or_else(|| package.work_kind.clone())
            .unwrap_or_default();
        let kind = self.config.vocabulary(&kind_key);
        let mut parts = Vec::new();
        for (index, change) in package.properties.iter().enumerate() {
            let said = property::say(change, self.config, &kind_key, self.speech);
            let label = joined(&[&said.label, said.of.as_deref().unwrap_or_default()]);
            parts.push(
                Part::new(label, said.becomes)
                    .was(said.was)
                    .at("property", index),
            );
        }
        for (key, value) in &package.fields {
            let was = found
                .as_ref()
                .and_then(|work| work.meta.get(key))
                .map(|was| self.value(key, was));
            parts.push(
                Part::new(self.field(key), self.value(key, value))
                    .was(was)
                    .key(format!("field:{key}")),
            );
        }
        // A vibe the author said is never written over by a suggestion.
        if let Some(vibe) = package
            .vibe
            .as_ref()
            .filter(|_| found.as_ref().is_none_or(|work| work.vibe.is_none()))
        {
            parts.push(Part::new(self.say("proposalBody.vibe"), self.vibe(vibe)).key("vibe"));
        }
        for (index, packaged) in package.versions.iter().enumerate() {
            let was = match &found {
                Some(work) => version::for_role(self.conn, &work.id, &packaged.role)?,
                None => None,
            };
            let role = self.role(kind, &packaged.role);
            parts.push(
                Part::new(
                    joined(&[&role, packaged.label.as_deref().unwrap_or_default()]),
                    packaged.body.clone(),
                )
                .was(was.map(|version| version.body))
                .at("version", index),
            );
        }
        if let Some(marks) = &package.score {
            parts.push(
                Part::new(
                    self.say("proposalBody.score"),
                    marks.note.clone().unwrap_or_default(),
                )
                .key("score")
                .of(self.axes(kind, &marks.axes)),
            );
        }
        for (index, note) in package.notes.iter().enumerate() {
            let label = note
                .title
                .clone()
                .and_then(filled)
                .unwrap_or_else(|| self.say("proposalReview.part.note"));
            parts.push(Part::new(label, note.body.clone()).at("note", index));
        }
        for (index, scene) in package.scenes.iter().enumerate() {
            parts.push(self.scene(kind, scene, None).at("scene", index));
        }
        for (index, release) in package.releases.iter().enumerate() {
            parts.push(self.planned(kind, release).at("release", index));
        }
        for (index, cut) in package.cuts.iter().enumerate() {
            parts.push(
                Part::new(
                    self.say_with(
                        "proposalReview.part.cut",
                        &[("title", json!(cut.source_title))],
                    ),
                    property::span(cut),
                )
                .at("cut", index),
            );
        }
        parts.extend(self.ideas(&package.ideas));
        for (index, item) in package.bank.iter().enumerate() {
            parts.push(
                Part::new(self.say("proposalBody.bank"), item.name.clone()).at("bank", index),
            );
        }
        parts.extend(self.trials(&package.trials));
        for (at, packaged) in package.boards.iter().enumerate() {
            for (index, card) in packaged.cards.iter().enumerate() {
                parts.push(
                    self.board_card(&packaged.board, card)
                        .key(format!("board:{at}:{index}")),
                );
            }
        }
        let title = package
            .title
            .clone()
            .or_else(|| package.from.as_ref().map(|from| from.made_title.clone()));
        Ok(match found {
            Some(work) => Read {
                plain: self.say_with(
                    "proposalReview.plain.package",
                    &[("title", json!(work.title))],
                ),
                parts,
                ..Read::default()
            },
            None => {
                let word = self
                    .config
                    .kind(&kind_key)
                    .map_or(kind_key.as_str(), |kind| self.speech.word(&kind.label));
                let title = title.unwrap_or_default();
                Read {
                    plain: match &package.from {
                        Some(from) => self.say_with(
                            "proposalReview.plain.madeWork",
                            &[("kind", json!(word)), ("source", json!(from.work_title))],
                        ),
                        None => {
                            self.say_with("proposalReview.plain.work", &[("kind", json!(word))])
                        }
                    },
                    about: Some(title),
                    parts,
                    ..Read::default()
                }
            }
        })
    }

    /// A release a package plans: when, and what it goes out under.
    fn planned(&self, kind: &WorkKind, release: &PackagedRelease) -> Part {
        let door = kind
            .release_kinds
            .iter()
            .find(|one| one.key == release.kind);
        let slot = release.slot();
        // What the release it has says now (v1.22).
        let standing = release
            .was
            .as_ref()
            .and_then(|_| self.work().ok().flatten())
            .and_then(|work| crate::release::of_work(self.conn, &work.id).ok().flatten())
            .map(|standing| standing.meta)
            .unwrap_or_default();
        let fields = release
            .fields
            .iter()
            .map(|(key, value)| {
                let label = door
                    .and_then(|door| door.fields.iter().find(|field| field.key == *key))
                    .map_or(key.as_str(), |field| self.speech.word(&field.label));
                Part::new(
                    label,
                    value
                        .as_str()
                        .map_or_else(|| value.to_string(), str::to_owned),
                )
                .was(standing.get(key).and_then(Value::as_str).map(str::to_owned))
            })
            .collect();
        Part::new(
            door.map_or(release.kind.as_str(), |door| self.speech.word(&door.label)),
            said_slot(&slot, self.speech),
        )
        .was(
            release
                .was
                .as_ref()
                .filter(|was| **was != slot)
                .map(|was| said_slot(was, self.speech)),
        )
        .of(fields)
    }

    fn scenes(&self, scenes: &[PackagedScene], change: BoardChange) -> Result<Read> {
        let found = self.work()?;
        let kind = self
            .config
            .vocabulary(found.as_ref().map_or("", |work| work.kind.as_str()));
        let standing = match &found {
            Some(work) => scene::for_work(self.conn, &work.id)?,
            None => Vec::new(),
        };
        let mut parts = Vec::new();
        for (index, packaged) in scenes.iter().enumerate() {
            let number = match change {
                BoardChange::Add => None,
                BoardChange::Replace => Some(packaged.position.unwrap_or(index as i64 + 1)),
                BoardChange::Revise => packaged.position,
            };
            let was = number.and_then(|number| standing.iter().find(|one| one.position == number));
            let part = self.scene(kind, packaged, was);
            // A board replaced is one decision: a scene left out of it would
            // go to the trash with the old ones.
            parts.push(if change == BoardChange::Replace {
                part
            } else {
                part.at("scene", index)
            });
        }
        if change == BoardChange::Replace {
            let numbers: Vec<i64> = scenes
                .iter()
                .enumerate()
                .map(|(index, one)| one.position.unwrap_or(index as i64 + 1))
                .collect();
            for left in standing
                .iter()
                .filter(|scene| !numbers.contains(&scene.position))
            {
                parts.push(Part::gone(
                    self.scene_name(Some(left.position)),
                    left.description.clone(),
                ));
            }
        }
        Ok(Read {
            plain: self.say(match change {
                BoardChange::Add => "proposalReview.plain.scenesAdd",
                BoardChange::Replace => "proposalReview.plain.scenesReplace",
                BoardChange::Revise => "proposalReview.plain.scenesRevise",
            }),
            parts,
            ..Read::default()
        })
    }

    fn scene_name(&self, number: Option<i64>) -> String {
        number.map_or_else(
            || self.say("proposalReview.part.scene"),
            |number| self.say_with("proposalBody.scene", &[("n", json!(number))]),
        )
    }

    fn scene(&self, kind: &WorkKind, packaged: &PackagedScene, was: Option<&scene::Scene>) -> Part {
        let label = |key: &str| {
            kind.scene_blocks
                .iter()
                .find(|block| block.key == key)
                .map_or_else(
                    || key.to_owned(),
                    |block| self.speech.word(&block.label).to_owned(),
                )
        };
        let blocks = packaged
            .blocks
            .iter()
            .map(|(key, text)| {
                Part::new(label(key), text.as_str().unwrap_or_default().to_owned()).was(
                    was.and_then(|scene| scene.blocks.get(key))
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                )
            })
            .collect();
        let span = match (packaged.starts_at, packaged.ends_at) {
            (Some(from), Some(to)) => {
                format!("{} - {}", scene::timecode(from), scene::timecode(to))
            }
            _ => String::new(),
        };
        Part::new(
            self.scene_name(packaged.position.or(was.map(|scene| scene.position))),
            packaged.description.clone(),
        )
        .was(
            was.filter(|_| !packaged.description.trim().is_empty())
                .map(|scene| scene.description.clone()),
        )
        .note(Some(joined(&[
            packaged.section.as_deref().unwrap_or_default(),
            &span,
        ])))
        .of(blocks)
    }

    fn reply(
        &self,
        comment_id: &str,
        variants: &[crate::assistant::proposal::ReplyVariant],
        context: Option<String>,
    ) -> Result<Read> {
        let comment = crate::comment::get(self.conn, comment_id)?;
        let (about, why) = match &comment {
            Some(comment) => (
                match comment.work_id.as_deref() {
                    Some(id) => self.title_of(id)?,
                    None => None,
                }
                .or_else(|| Some(comment.channel.clone())),
                context,
            ),
            None => (None, context),
        };
        let was = comment.as_ref().and_then(|comment| comment.reply.clone());
        let mut parts: Vec<Part> = variants
            .iter()
            .enumerate()
            .map(|(index, variant)| {
                Part::new(
                    self.say_with("proposalReview.part.variant", &[("n", json!(index + 1))]),
                    variant.reply.clone(),
                )
                .note(variant.translation.clone())
                .at("reply", index)
            })
            .collect();
        let one_of = parts.len() > 1;
        if parts.is_empty() {
            parts.push(Part::new(self.say("proposalReview.part.reply"), self.body).was(was));
        }
        Ok(Read {
            about,
            plain: match comment {
                Some(comment) => self.say_with(
                    "proposalReview.plain.reply",
                    &[
                        (
                            "author",
                            json!(comment.author.unwrap_or_else(|| comment.channel.clone())),
                        ),
                        ("text", json!(comment.body)),
                    ],
                ),
                None => String::new(),
            },
            why,
            parts,
            one_of,
        })
    }

    fn canon(&self, package: &crate::canon::proposal::Package) -> Result<Read> {
        let name = |id: &str| -> Result<String> {
            if let Some(card) = package.cards.iter().find(|card| card.handle == id) {
                return Ok(card.title.clone());
            }
            Ok(crate::note::get(self.conn, id)?
                .and_then(|card| card.title)
                .unwrap_or_else(|| id.to_owned()))
        };
        let mut parts = Vec::new();
        for (index, card) in package.cards.iter().enumerate() {
            let kind = self
                .config
                .note_kind(&card.kind)
                .map_or(card.kind.as_str(), |kind| self.speech.word(&kind.label));
            parts.push(
                Part::new(
                    self.say_with("proposalReview.part.newCard", &[("kind", json!(kind))]),
                    joined(&[&card.title, &card.aliases.join(", ")]),
                )
                .note(card.note.clone())
                .of(card
                    .cast
                    .iter()
                    .flat_map(|cast| cast.said(self.speech))
                    .map(|(label, words)| Part::new(label, words))
                    .collect())
                .at("card", index),
            );
        }
        let reviewed = crate::canon::proposal::review(self.conn, package)?;
        for (index, (fact, read)) in package.facts.iter().zip(reviewed).enumerate() {
            let label = joined(&[
                read.card_title.as_deref().unwrap_or_default(),
                read.section_label.as_deref().unwrap_or_default(),
            ]);
            let standing = read.target.as_ref().map(|fact| fact.body.clone());
            let said = fact.body.clone().unwrap_or_default();
            let part = match fact.change {
                FactChange::Add => Part::new(label, said),
                FactChange::Refine => Part::new(label, said).was(standing),
                FactChange::Retire | FactChange::Delete => {
                    Part::gone(label, standing.unwrap_or_default())
                }
                FactChange::Move => Part::new(
                    label,
                    self.say_with(
                        "proposalReview.part.movedTo",
                        &[(
                            "section",
                            json!(read.section_label.clone().unwrap_or_default()),
                        )],
                    ),
                )
                .was(standing),
            };
            let against: Vec<String> = read
                .contradicted
                .iter()
                .map(|fact| {
                    self.say_with(
                        "proposalReview.part.contradicts",
                        &[("fact", json!(fact.body))],
                    )
                })
                .chain(fact.similar_to.as_ref().map(|similar| {
                    self.say_with(
                        "proposalReview.part.similar",
                        &[("fact", json!(similar.text))],
                    )
                }))
                .chain(fact.reason.clone())
                .collect();
            parts.push(part.note(Some(against.join("\n"))).at("fact", index));
        }
        for (index, update) in package.card_updates.iter().enumerate() {
            let card = crate::note::get(self.conn, &update.card)?;
            let mut within = Vec::new();
            if let Some(title) = &update.title {
                within.push(
                    Part::new(self.say("proposalBody.property.title"), title.clone())
                        .was(Some(update.card_title.clone())),
                );
            }
            if let Some(note) = &update.note {
                within.push(
                    Part::new(self.say("proposalReview.part.summary"), note.clone())
                        .was(card.map(|card| card.body)),
                );
            }
            if let Some(aliases) = &update.aliases {
                within.push(Part::new(
                    self.say("proposalReview.part.aliases"),
                    aliases.join(", "),
                ));
            }
            if let Some(cast) = &update.cast {
                within.extend(
                    cast.said(self.speech)
                        .into_iter()
                        .map(|(label, words)| Part::new(label, words)),
                );
            }
            if let Some(home) = &update.work_id {
                let label = self.say("proposalReview.part.work");
                within.push(match home {
                    Some(id) => Part::new(label, self.title_of(id)?.unwrap_or_default()),
                    None => Part::gone(label, self.say("proposalReview.part.itsWork")),
                });
            }
            parts.push(
                Part::new(update.card_title.clone(), "")
                    .of(within)
                    .at("update", index),
            );
        }
        for (index, link) in package.links.iter().enumerate() {
            let ends = format!("{} - {}", name(&link.from)?, name(&link.to)?);
            let said = link.label.clone().unwrap_or_default();
            let label = self.say("proposalReview.part.relation");
            let text = if said.is_empty() {
                ends
            } else {
                format!("{ends}: {said}")
            };
            parts.push(
                if link.delete {
                    Part::gone(label, text)
                } else {
                    Part::new(label, text)
                }
                .at("relation", index),
            );
        }
        for (index, picture) in package.pictures.iter().enumerate() {
            parts.push(
                Part::new(
                    self.say_with(
                        "proposalReview.part.picture",
                        &[("card", json!(picture.card_title))],
                    ),
                    picture.path.clone(),
                )
                .at("picture", index),
            );
        }
        for (index, description) in package.descriptions.iter().enumerate() {
            parts.push(
                Part::new(
                    self.say_with(
                        "proposalReview.part.look",
                        &[("card", json!(description.card_title))],
                    ),
                    description.text.clone(),
                )
                .at("description", index),
            );
        }
        // One card's facts are named by the card.
        let mut cards: Vec<&str> = package
            .facts
            .iter()
            .filter_map(|fact| fact.card.as_deref())
            .collect();
        cards.dedup();
        let about = match cards.as_slice() {
            [one] => Some(name(one)?),
            _ => None,
        };
        Ok(Read {
            about,
            plain: self.say("proposalReview.plain.canon"),
            parts,
            ..Read::default()
        })
    }

    fn words(&self, package: &crate::register::proposal::WordsPackage) -> Read {
        use crate::register::proposal::{WordAction, item};
        let parts = package
            .words
            .iter()
            .enumerate()
            .map(|(index, word)| {
                let part = match word.action {
                    WordAction::Delete => Part::gone(word.word.clone(), word.word.clone()),
                    WordAction::Split => Part::new(word.word.clone(), word.into.join(", "))
                        .was(Some(word.word.clone())),
                    WordAction::Upsert if word.changes.is_empty() => Part::new(
                        word.word.clone(),
                        joined(&[&word.word, &word.forms.join(", ")]),
                    ),
                    WordAction::Upsert => Part::new(word.word.clone(), "").of(word
                        .changes
                        .iter()
                        .map(|change| {
                            Part::new(self.word_field(&change.field), change.becomes.clone())
                                .was(Some(change.was.clone()).filter(|was| !was.is_empty()))
                        })
                        .collect()),
                };
                part.note(word.note.clone()).key(item(index))
            })
            .collect();
        Read {
            plain: self.say("proposalReview.plain.words"),
            parts,
            ..Read::default()
        }
    }

    fn word_field(&self, field: &str) -> String {
        self.say(match field {
            "strictness" => "proposalReview.word.strictness",
            "forms" => "proposalReview.word.forms",
            "kind" => "proposalReview.part.kind",
            "topic" => "proposalReview.word.topic",
            "note" => "proposalReview.part.note",
            "sung" => "proposalReview.word.sung",
            "works" => "proposalReview.word.works",
            _ => return field.to_owned(),
        })
    }

    fn styles(&self, package: &crate::style_proposal::StylesPackage) -> Result<Read> {
        let mut parts = Vec::new();
        for (index, style) in package.styles.iter().enumerate() {
            let brick = match style.id.as_deref() {
                Some(id) => crate::style_brick::get(self.conn, id)?,
                None => None,
            };
            let name = style
                .was
                .clone()
                .or_else(|| style.name.clone())
                .unwrap_or_default();
            let mut within = Vec::new();
            if let (Some(before), Some(after)) = (&brick, &style.name)
                && before.name != *after
            {
                within.push(
                    Part::new(self.say("proposalBody.property.title"), after.clone())
                        .was(Some(before.name.clone())),
                );
            }
            if let Some(when) = &style.when {
                within.push(
                    Part::new(self.say("proposalReview.part.when"), when.clone())
                        .was(brick.as_ref().and_then(|brick| brick.when_to_use.clone())),
                );
            }
            if let Some(explanation) = &style.explanation {
                within.push(Part::new(
                    self.say("proposalReview.part.explanation"),
                    self.speech.word(explanation).to_owned(),
                ));
            }
            if let Some(colours) = &style.colours {
                within.push(
                    Part::new(self.say("proposalReview.part.colours"), colours.join(", "))
                        .was(brick.as_ref().map(|brick| brick.colours.join(", "))),
                );
            }
            parts.push(
                Part::new(name, style.description.clone().unwrap_or_default())
                    .was(
                        brick
                            .filter(|_| style.description.is_some())
                            .and_then(|brick| brick.description),
                    )
                    .of(within)
                    .key(crate::style_proposal::item(index)),
            );
        }
        Ok(Read {
            plain: self.say("proposalReview.plain.styles"),
            parts,
            ..Read::default()
        })
    }

    fn short(
        &self,
        style: Option<&ShortStyle>,
        work_id: Option<&str>,
        variant: Option<&str>,
    ) -> Result<Read> {
        let mut parts = Vec::new();
        let known = style.cloned().unwrap_or_else(|| self.config.short_style());
        if let Some(style) = style {
            let word = |style: &ShortStyle| {
                style
                    .variants
                    .iter()
                    .map(|one| one.label.clone())
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            parts.push(
                Part::new(self.say("proposalReview.part.shortStyle"), word(style))
                    .was(Some(word(&self.config.short_style()))),
            );
        }
        let mut about = None;
        if let (Some(id), Some(key)) = (work_id, variant) {
            let found = work::get(self.conn, id)?;
            let word = |key: &str| {
                known
                    .variant(key)
                    .map_or_else(|| key.to_owned(), |one| one.label.clone())
            };
            parts.push(
                Part::new(self.say("proposalReview.part.variantOfShort"), word(key)).was(
                    found
                        .as_ref()
                        .and_then(|work| work.meta.get(crate::short::VARIANT_KEY))
                        .and_then(Value::as_str)
                        .map(word),
                ),
            );
            about = found.map(|work| work.title);
        }
        Ok(Read {
            about,
            plain: self.say(if style.is_some() {
                "proposalReview.plain.shortStyle"
            } else {
                "proposalReview.plain.short"
            }),
            parts,
            ..Read::default()
        })
    }

    /// The text of a card: the one a picture generator is given, or its
    /// summary.
    fn card(&self, note_id: &str, look: bool) -> Result<Read> {
        let card = crate::note::get(self.conn, note_id)?;
        let was = card
            .as_ref()
            .filter(|_| !look)
            .map(|card| card.body.clone());
        let title = card.and_then(|card| card.title).unwrap_or_default();
        let label = if look {
            self.say_with("proposalReview.part.look", &[("card", json!(title))])
        } else {
            self.say("proposalReview.part.summary")
        };
        Ok(Read {
            about: Some(title),
            plain: self.say(if look {
                "proposalReview.plain.cardPrompt"
            } else {
                "proposalReview.plain.cardNote"
            }),
            parts: vec![Part::new(label, self.body).was(was)],
            ..Read::default()
        })
    }

    fn release(
        &self,
        release_id: &str,
        fields: &Map<String, Value>,
        slot: Option<&ProposedSlot>,
    ) -> Result<Read> {
        let mut parts = Vec::new();
        // As the release's own tab shows it: only what would change, with the
        // tails the place adds.
        let waiting = match self.message_id {
            Some(id) => crate::release_meta::pending(self.conn, release_id)?
                .into_iter()
                .find(|one| one.message_id == id),
            None => None,
        };
        let slot = match &waiting {
            Some(waiting) => waiting.slot.clone(),
            None => slot.cloned(),
        };
        if let Some(slot) = &slot {
            parts.push(
                Part::new(
                    self.say("proposalBody.release.goesOut"),
                    said_slot(&slot.becomes, self.speech),
                )
                .was(Some(said_slot(&slot.was, self.speech)))
                .key(SLOT),
            );
        }
        match waiting {
            Some(waiting) => parts.extend(waiting.fields.into_iter().map(|field| {
                Part::new(self.speech.word(&field.label), field.proposed.clone())
                    .was(Some(field.current))
                    .key(field.key)
            })),
            None => {
                for field in crate::release_meta::fields(self.conn, release_id)? {
                    let Some(text) = fields.get(&field.key).and_then(Value::as_str) else {
                        continue;
                    };
                    parts.push(
                        Part::new(self.speech.word(&field.label), text)
                            .was(Some(field.value))
                            .key(field.key),
                    );
                }
            }
        }
        let about = match crate::release::get(self.conn, release_id)? {
            Some(release) => self.title_of(&release.work_id)?,
            None => None,
        };
        Ok(Read {
            about,
            plain: self.say(if slot.is_some() {
                "proposalReview.plain.releaseMoved"
            } else {
                "proposalReview.plain.release"
            }),
            parts,
            ..Read::default()
        })
    }

    fn playlists(&self, package: &crate::playlist::proposal::PlaylistsPackage) -> Read {
        use crate::playlist::proposal::{add_item, order_item, remove_item, words_item};
        let mut parts = Vec::new();
        for (index, one) in package.playlists.iter().enumerate() {
            let named = one.playlist_id.is_some();
            let was = one
                .was
                .as_ref()
                .map_or_else(Vec::new, |was| said_of_playlist(was, named, self.speech));
            if let Some(becomes) = &one.becomes {
                let within: Vec<Part> = said_of_playlist(becomes, named, self.speech)
                    .into_iter()
                    .map(|(label, text)| {
                        let before = was
                            .iter()
                            .find(|(other, _)| *other == label)
                            .map(|(_, text)| text.clone());
                        Part::new(label, text).was(before)
                    })
                    .collect();
                let label = if named {
                    one.title.clone()
                } else {
                    joined(&[&one.title, &self.say("proposalBody.playlist.new")])
                };
                parts.push(Part::new(label, "").of(within).key(words_item(index)));
            }
            for (at, place) in one.add.iter().enumerate() {
                parts.push(
                    Part::new(
                        one.title.clone(),
                        self.say_with(
                            "proposalReview.part.goesIn",
                            &[("title", json!(place.title))],
                        ),
                    )
                    .key(add_item(index, at)),
                );
            }
            for (at, place) in one.remove.iter().enumerate() {
                parts.push(
                    Part::gone(one.title.clone(), place.title.clone()).key(remove_item(index, at)),
                );
            }
            if !one.by_hand.is_empty() {
                let titles: Vec<&str> = one
                    .by_hand
                    .iter()
                    .map(|place| place.title.as_str())
                    .collect();
                parts.push(
                    Part::new(
                        joined(&[&one.title, &self.say("proposalReview.part.order")]),
                        titles.join("\n"),
                    )
                    .key(order_item(index)),
                );
            }
        }
        Read {
            plain: self.say("proposalReview.plain.playlists"),
            parts,
            ..Read::default()
        }
    }

    fn ideas(&self, ideas: &[Idea]) -> Vec<Part> {
        ideas
            .iter()
            .enumerate()
            .map(|(index, idea)| {
                let label = if idea.headline.trim().is_empty() {
                    self.say_with(
                        "proposalBody.idea",
                        &[("n", json!((index + 1).to_string()))],
                    )
                } else {
                    idea.headline.clone()
                };
                let text = [idea.concept.idea.trim(), idea.concept.scene.trim()]
                    .into_iter()
                    .filter(|text| !text.is_empty())
                    .collect::<Vec<_>>()
                    .join("\n");
                Part::new(label, text)
                    .note(Some(idea.angle.clone()))
                    .at("idea", index)
            })
            .collect()
    }

    fn trials(&self, trials: &[Trial]) -> Vec<Part> {
        trials
            .iter()
            .enumerate()
            .map(|(index, trial)| {
                let label = joined(&[&trial.series, &trial.angle]);
                Part::new(
                    filled(label).unwrap_or_else(|| self.say("proposalReview.part.trial")),
                    trial.body.clone(),
                )
                .at("trial", index)
            })
            .collect()
    }

    fn board_card(&self, board: &str, card: &Card) -> Part {
        let laid = self
            .config
            .board(board)
            .and_then(|board| board.card(&card.kind));
        let said: Vec<(String, String)> = match laid {
            Some(kind) => kind
                .fields
                .iter()
                .filter_map(|field| {
                    Some((
                        self.speech.word(&field.label).to_owned(),
                        card.fields.get(&field.key)?.clone(),
                    ))
                })
                .collect(),
            None => card
                .fields
                .iter()
                .map(|(key, text)| (key.clone(), text.clone()))
                .collect(),
        };
        let mut said = said.into_iter();
        // A card that names a work of culture is called by it; any other by
        // its first field.
        let label = match card.entry.as_ref() {
            Some(entry) => entry.headline(),
            None => said.next().map(|(_, text)| text).unwrap_or_default(),
        };
        Part::new(label, card.topic.clone())
            .of(said.map(|(word, text)| Part::new(word, text)).collect())
    }

    fn month(
        &self,
        month: Option<String>,
        items: &[MonthItem],
        terms: &[MonthTerm],
    ) -> Result<Read> {
        let mut parts = Vec::new();
        for (index, item) in items.iter().enumerate() {
            let found = work::get(self.conn, &item.work_id)?;
            let kind = self
                .config
                .vocabulary(found.as_ref().map_or("", |work| work.kind.as_str()));
            let mut within = Vec::new();
            if let Some(title) = &item.title {
                within.push(
                    Part::new(self.say("proposalBody.property.title"), title.clone())
                        .was(Some(item.work_title.clone())),
                );
            }
            for (key, value) in &item.fields {
                within.push(
                    Part::new(self.field(key), self.value(key, value)).was(
                        found
                            .as_ref()
                            .and_then(|work| work.meta.get(key))
                            .map(|was| self.value(key, was)),
                    ),
                );
            }
            for packaged in &item.versions {
                let was = version::for_role(self.conn, &item.work_id, &packaged.role)?;
                within.push(
                    Part::new(self.role(kind, &packaged.role), packaged.body.clone())
                        .was(was.map(|version| version.body)),
                );
            }
            for id in &item.bank {
                if let Some(fact) = crate::canon::fact::get(self.conn, id)? {
                    within.push(Part::new(self.say("proposalBody.bank"), fact.body));
                }
            }
            parts.push(
                Part::new(item.work_title.clone(), "")
                    .of(within)
                    .at("work", index),
            );
        }
        for (index, term) in terms.iter().enumerate() {
            parts.push(
                Part::new(self.say("proposalReview.part.term"), term.word.clone())
                    .note(term.note.clone())
                    .at("term", index),
            );
        }
        Ok(Read {
            about: month,
            plain: self.say("proposalReview.plain.month"),
            parts,
            ..Read::default()
        })
    }

    fn batch(&self, items: &[BatchedProposal]) -> Result<Read> {
        let mut parts = Vec::new();
        for (index, item) in items.iter().enumerate() {
            let on = many::item_chat(self.chat, item);
            let inside = Reading {
                conn: self.conn,
                config: self.config,
                chat: &on,
                body: &item.body,
                message_id: None,
                speech: self.speech,
            }
            .read(&item.proposal)?;
            let label = item
                .work_title
                .clone()
                .or(inside.about)
                .and_then(filled)
                .unwrap_or_else(|| self.say("proposalReview.part.item"));
            parts.push(
                Part::new(label, "")
                    .note(item.note.clone().or(inside.why))
                    .of(inside
                        .parts
                        .into_iter()
                        // An item is kept whole: its own parts have no key.
                        .map(|part| Part { key: None, ..part })
                        .collect())
                    .at("item", index),
            );
        }
        Ok(Read {
            plain: self.say("proposalReview.plain.batch"),
            parts,
            ..Read::default()
        })
    }
}

/// A piece of the profile as a person reads it.
fn document(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => serde_json::to_string_pretty(other).unwrap_or_default(),
    }
}
