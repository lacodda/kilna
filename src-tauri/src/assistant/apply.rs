//! Proposals waiting for an answer, and how they read before they are kept.
//!
//! A proposal — the panel's fenced score, an agent's version, note or whole
//! package — is a message with `meta.proposal`. This module finds the ones
//! nobody has answered, turns one down, and renders a package or a board as
//! the text its message shows. Keeping one is a gesture, and lives with the
//! others: see [`crate::actions::proposal`].

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::assistant::proposal::{BoardChange, PackagedScene, Proposal, WorkPackage};
use crate::assistant::{ASSISTANT, Message};
use crate::error::{Error, Result};
use crate::profile;
use crate::speech::Speech;
use crate::time;

/// Whether a message carries a proposal nobody has applied yet.
pub fn is_pending(message: &Message) -> bool {
    message.role == ASSISTANT
        && message.meta.get("proposal").is_some_and(Value::is_object)
        && !message.meta.contains_key("applied")
        // A proposal turned down is answered, and "apply everything pending"
        // must not bring back what someone just refused.
        && !message.meta.contains_key(DISMISSED)
}

/// A proposal nobody has answered yet, with enough about it to be listed
/// away from the chat it arrived in.
///
/// The chat is where a proposal is read and applied; this is how it is
/// *noticed*. A proposal that came in over MCP while the window was on
/// another screen used to wait in a chat nobody had a reason to open — the
/// assistant had done the work and said so to an empty room.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct Pending {
    pub message_id: String,
    pub chat_id: String,
    /// What the chat is called, for a line that has to say where to go.
    pub chat_title: Option<String>,
    /// The work the chat is about, when it is about one.
    pub work_id: Option<String>,
    /// `version`, `score`, `note`, `scenes`, `work`, `package` — what kind of
    /// thing is being proposed, so the line can say so without reading it.
    pub kind: String,
    /// The board cards are proposed for, when they are (ADR 0065): a work
    /// lays out more than one, and each shows only what waits for it.
    pub board: Option<String>,
    /// What whoever proposed it said beside it: an agent's note was read
    /// only in the chat, while the ideas waited above their board (v0.242).
    pub note: Option<String>,
    pub created_at: String,
}

/// Every proposal of a profile that has been neither applied nor dismissed,
/// oldest first.
///
/// Oldest first for the reason the waiting questions are: the one that has
/// been sitting longest is the one holding something up.
pub fn pending(conn: &Connection, profile_id: &str) -> Result<Vec<Pending>> {
    let mut statement = conn.prepare(
        "SELECT m.id, m.chat_id, c.title, c.work_id, m.meta, m.created_at
           FROM chat_message m
           JOIN chat c ON c.id = m.chat_id
          WHERE c.profile_id = ?1 AND m.role = ?2
          ORDER BY m.created_at, m.rowid",
    )?;

    let rows = statement.query_map(params![profile_id, ASSISTANT], |row| {
        let raw: String = row.get(4)?;
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, Option<String>>(2)?,
            row.get::<_, Option<String>>(3)?,
            raw,
            row.get::<_, String>(5)?,
        ))
    })?;

    let mut out = Vec::new();
    for row in rows {
        let (message_id, chat_id, chat_title, work_id, raw, created_at) = row?;
        let meta: Map<String, Value> = serde_json::from_str(&raw).unwrap_or_default();

        // The same three conditions as `is_pending`, plus the dismissal: read
        // here from the stored row rather than from a `Message`, because the
        // whole point is not to load every transcript of every chat.
        let Some(proposal) = meta.get("proposal").and_then(Value::as_object) else {
            continue;
        };
        if meta.contains_key("applied") || meta.contains_key(DISMISSED) {
            continue;
        }

        out.push(Pending {
            message_id,
            chat_id,
            chat_title,
            work_id,
            kind: proposal
                .get("kind")
                .and_then(Value::as_str)
                .unwrap_or("proposal")
                .to_owned(),
            board: proposal
                .get("board")
                .and_then(Value::as_str)
                .map(str::to_owned),
            note: meta
                .get("note")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|note| !note.is_empty())
                .map(str::to_owned),
            created_at,
        });
    }
    Ok(out)
}

/// A proposal one proposer made from outside the window, as its message
/// stands (v0.184): read back by the agent that made it, so what the person
/// turned down is not proposed again and what waits is not proposed twice.
#[derive(Debug, Clone)]
pub struct Sent {
    pub message_id: String,
    pub chat_id: String,
    /// The work the chat is on; none for a chat on nothing.
    pub work_id: Option<String>,
    pub work_title: Option<String>,
    pub created_at: String,
    /// The message's meta: the proposal, and what was answered to it.
    pub meta: Map<String, Value>,
}

/// Every proposal `client` made in a profile, newest first.
pub fn sent_by(conn: &Connection, profile_id: &str, client: &str) -> Result<Vec<Sent>> {
    let mut statement = conn.prepare(
        "SELECT m.id, m.chat_id, c.work_id, w.title, m.meta, m.created_at
           FROM chat_message m
           JOIN chat c ON c.id = m.chat_id
           LEFT JOIN work w ON w.id = c.work_id
          WHERE c.profile_id = ?1 AND m.role = ?2
            AND json_extract(m.meta, '$.source') = 'mcp'
            AND json_extract(m.meta, '$.client') = ?3
            AND json_type(m.meta, '$.proposal') = 'object'
          ORDER BY m.created_at DESC, m.rowid DESC",
    )?;
    let rows = statement.query_map(params![profile_id, ASSISTANT, client], |row| {
        let raw: String = row.get(4)?;
        Ok(Sent {
            message_id: row.get(0)?,
            chat_id: row.get(1)?,
            work_id: row.get(2)?,
            work_title: row.get(3)?,
            created_at: row.get(5)?,
            meta: serde_json::from_str(&raw).unwrap_or_default(),
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// One file of a media proposal nobody has answered, for the batch matcher
/// whose files it places (v0.177, wish 8231 p.3): the assistant asked about
/// a batch's pictures answers in its chat, and the answer is read back into
/// the matcher's table, row by row, where the person decides.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct MediaAnswer {
    pub message_id: String,
    /// Which file of the proposal it is, from 0: `media:{index}`.
    pub index: u32,
    pub path: String,
    pub work_id: String,
    pub work_title: String,
    pub role: crate::actions::media::MediaRole,
    pub reason: Option<String>,
    pub confidence: Option<f64>,
}

/// Every file of the media proposals of a profile nobody has answered,
/// oldest first.
pub fn pending_media(conn: &Connection, profile_id: &str) -> Result<Vec<MediaAnswer>> {
    let mut statement = conn.prepare(
        "SELECT m.id, m.meta
           FROM chat_message m
           JOIN chat c ON c.id = m.chat_id
          WHERE c.profile_id = ?1 AND m.role = ?2
            AND json_extract(m.meta, '$.proposal.kind') = 'media'
          ORDER BY m.created_at, m.rowid",
    )?;
    let rows = statement
        .query_map(params![profile_id, ASSISTANT], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut out = Vec::new();
    for (message_id, raw) in rows {
        let meta: Map<String, Value> = serde_json::from_str(&raw).unwrap_or_default();
        if meta.contains_key("applied") || meta.contains_key(DISMISSED) {
            continue;
        }
        let Some(Ok(Proposal::Media { items })) = meta
            .get("proposal")
            .cloned()
            .map(crate::assistant::proposal::read_stored)
        else {
            continue;
        };
        for (index, item) in items.into_iter().enumerate() {
            out.push(MediaAnswer {
                message_id: message_id.clone(),
                index: u32::try_from(index).unwrap_or(u32::MAX),
                path: item.path,
                work_id: item.work_id,
                work_title: item.work_title,
                role: item.role,
                reason: item.reason,
                confidence: item.confidence,
            });
        }
    }
    Ok(out)
}

/// A comment or a reply waiting to be kept, with what it says: the comments
/// screen shows each where it belongs — a reply under its comment, a
/// comment read off a screenshot at the top of the inbox.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct CommentProposal {
    pub message_id: String,
    pub chat_id: String,
    /// The answer: the reply itself, or the text the comment was read from.
    pub body: String,
    pub proposal: Proposal,
    pub created_at: String,
}

/// Every comment and reply proposal of a profile nobody has answered, oldest
/// first — [`pending`] narrowed to the two kinds, with their contents.
pub fn pending_comments(conn: &Connection, profile_id: &str) -> Result<Vec<CommentProposal>> {
    let mut statement = conn.prepare(
        "SELECT m.id, m.chat_id, m.body, m.meta, m.created_at
           FROM chat_message m
           JOIN chat c ON c.id = m.chat_id
          WHERE c.profile_id = ?1 AND m.role = ?2
            AND json_extract(m.meta, '$.proposal.kind') IN ('comment', 'reply')
          ORDER BY m.created_at, m.rowid",
    )?;
    let rows = statement
        .query_map(params![profile_id, ASSISTANT], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    let mut out = Vec::new();
    for (message_id, chat_id, body, raw, created_at) in rows {
        let meta: Map<String, Value> = serde_json::from_str(&raw).unwrap_or_default();
        if meta.contains_key("applied") || meta.contains_key(DISMISSED) {
            continue;
        }
        let Some(proposal) = meta
            .get("proposal")
            .cloned()
            .and_then(|value| serde_json::from_value::<Proposal>(value).ok())
        else {
            continue;
        };
        out.push(CommentProposal {
            message_id,
            chat_id,
            body,
            proposal,
            created_at,
        });
    }
    Ok(out)
}

/// The mark that says a proposal was turned down.
///
/// Stored beside `applied` rather than as a second table, and for the same
/// reason `applied` is: what happened to a proposal is a fact about that
/// message, and a row elsewhere pointing at it would be a second place to
/// look and a second place to forget.
pub const DISMISSED: &str = "dismissed";

/// Turn a proposal down: it stops waiting, and nothing is written.
///
/// Kept rather than deleted. The answer is still worth reading after it has
/// been refused — a rejected revision often has one line in it — and a
/// transcript with holes in it is not a transcript.
pub fn dismiss(conn: &Connection, message_id: &str) -> Result<()> {
    let raw: Option<String> = conn
        .query_row(
            "SELECT meta FROM chat_message WHERE id = ?1",
            params![message_id],
            |row| row.get(0),
        )
        .optional()?;
    let raw = raw.ok_or_else(|| Error::not_found("message", message_id))?;

    let mut meta: Map<String, Value> = serde_json::from_str(&raw).unwrap_or_default();
    if meta.contains_key("applied") {
        return Err(Error::refused("proposal.alreadyApplied"));
    }
    match crate::actions::proposal::links_kept(message_id, &meta) {
        // Some of its links were kept one by one (v1.39): the rest is turned
        // down, and the proposal is one that was kept in part.
        Some(outcome) => meta.insert("applied".to_owned(), serde_json::to_value(outcome)?),
        // Twice is not a failure: two windows can show the same bell.
        None => meta.insert(DISMISSED.to_owned(), Value::String(time::now())),
    };

    conn.execute(
        "UPDATE chat_message SET meta = ?2 WHERE id = ?1",
        params![message_id, serde_json::to_string(&meta)?],
    )?;
    Ok(())
}

/// Beside [`DISMISSED`] on a proposal its own proposer took back (v1.22):
/// why, or nothing said. Nobody turned it down, and the card says so.
pub const WITHDRAWN: &str = "withdrawn";

/// Take a waiting proposal back, by the one who made it: it stops waiting,
/// as one turned down does, and stays to be read.
pub fn withdraw(conn: &Connection, message_id: &str, reason: Option<&str>) -> Result<()> {
    dismiss(conn, message_id)?;
    let mut meta = super::message(conn, message_id)?
        .ok_or_else(|| Error::not_found("message", message_id))?
        .meta;
    meta.insert(WITHDRAWN.into(), json!(reason.unwrap_or_default()));
    super::set_meta(conn, message_id, &meta)
}

/// A proposal turned down waits again (v1.9.2). Not an error when it was not
/// turned down: the way back can be pressed twice.
pub fn take_up_again(conn: &Connection, message_id: &str) -> Result<()> {
    let raw: Option<String> = conn
        .query_row(
            "SELECT meta FROM chat_message WHERE id = ?1",
            params![message_id],
            |row| row.get(0),
        )
        .optional()?;
    let raw = raw.ok_or_else(|| Error::not_found("message", message_id))?;
    let mut meta: Map<String, Value> = serde_json::from_str(&raw).unwrap_or_default();
    if meta.remove(DISMISSED).is_some() {
        meta.remove(WITHDRAWN);
        conn.execute(
            "UPDATE chat_message SET meta = ?2 WHERE id = ?1",
            params![message_id, serde_json::to_string(&meta)?],
        )?;
    }
    Ok(())
}

/// The message body a package is shown with: everything it would write,
/// readable before it is written.
///
/// Plain roles go in a fence so their lines stay lines — the same monospace
/// column the versions panel gives them; markdown roles are markdown. The
/// fence is chosen longer than any run of backticks in the text, so a lyric
/// with a code fence in it does not end the block early.
///
/// Written in a language (v0.112, ADR 0080): English for the body the
/// message is stored with, and the window's own when the window reads the
/// chat - the headings from the locale, the profile's words in that language.
pub fn render_package(
    conn: &Connection,
    proposal: &Proposal,
    config: &profile::config::ProfileConfig,
    kind: &str,
    speech: Speech<'_>,
) -> String {
    let Proposal::Work(package) = proposal else {
        return String::new();
    };
    let WorkPackage {
        title,
        fields,
        unknown_fields,
        versions,
        score,
        notes,
        scenes,
        releases,
        trials,
        boards,
        vibe,
        bank,
        properties,
        properties_left_out,
        from,
        cuts,
        ideas,
        ideas_dropped,
        ..
    } = &**package;
    let vocabulary = config.vocabulary(kind);
    let mut out = String::new();

    // A work made from another without a title of its own takes the one its
    // kind gives it (v0.186), numbered again when it is kept.
    if let Some(title) = title
        .as_deref()
        .or(from.as_ref().map(|from| from.made_title.as_str()))
    {
        let kind_label = config.kind(kind).map_or(kind, |k| speech.word(&k.label));
        out.push_str(&format!("## {title} · {kind_label}\n\n"));
    }
    if let Some(from) = from {
        out.push_str(&format!(
            "_{}_\n\n",
            speech.say_with(
                "proposalBody.madeFrom",
                &[("title", json!(from.work_title))]
            )
        ));
    }

    // What it changes about the work, first: the rest is added to it.
    out.push_str(&super::property::render(properties, config, kind, speech));
    for reason in properties_left_out {
        out.push_str(&format!(
            "_{}_\n\n",
            speech.say_with(
                "proposalBody.property.leftOut",
                &[("reason", Value::from(reason.clone()))]
            )
        ));
    }

    for packaged in versions {
        let role = vocabulary
            .version_roles
            .iter()
            .find(|r| r.key == packaged.role);
        let heading = role.map_or(packaged.role.as_str(), |r| speech.word(&r.label));
        match &packaged.label {
            Some(label) => out.push_str(&format!("### {heading} — {label}\n\n")),
            None => out.push_str(&format!("### {heading}\n\n")),
        }
        if role.is_some_and(|r| r.reads_as_markdown()) {
            out.push_str(packaged.body.trim_end());
            out.push_str("\n\n");
        } else {
            let fence = "`".repeat(longest_backtick_run(&packaged.body).max(2) + 1);
            out.push_str(&format!(
                "{fence}\n{}\n{fence}\n\n",
                packaged.body.trim_end()
            ));
        }
    }

    if !fields.is_empty() {
        out.push_str(&format!("### {}\n\n", speech.say("proposalBody.fields")));
        for (key, value) in fields {
            let label = config
                .work_meta_fields
                .iter()
                .find(|f| f.key == *key)
                .map_or(key.as_str(), |f| speech.word(&f.label));
            let shown = match value {
                Value::String(text) => text.clone(),
                // A list reads as its entries, not as the brackets it is
                // stored in.
                Value::Array(_) => profile::config::MetaFieldType::entries(value).join(", "),
                other => other.to_string(),
            };
            if shown.contains('\n') {
                out.push_str(&format!("**{label}**\n\n{}\n\n", shown.trim_end()));
            } else {
                out.push_str(&format!("- **{label}:** {shown}\n"));
            }
        }
        out.push('\n');
    }
    if let Some(vibe) = vibe {
        let axes = config.vibe();
        let words: Vec<&str> = [
            axes.moods
                .iter()
                .find(|m| Some(&m.key) == vibe.mood.as_ref())
                .map(|m| speech.word(&m.label)),
            axes.characters
                .iter()
                .find(|c| Some(&c.key) == vibe.character.as_ref())
                .map(|c| speech.word(&c.label)),
            axes.complexities
                .iter()
                .find(|c| Some(&c.key) == vibe.complexity.as_ref())
                .map(|c| speech.word(&c.label)),
        ]
        .into_iter()
        .flatten()
        .collect();
        if !words.is_empty() {
            out.push_str(&format!(
                "- **{}:** {}\n\n",
                speech.say("proposalBody.vibe"),
                words.join(" · ")
            ));
        }
    }
    if !bank.is_empty() {
        out.push_str(&format!(
            "- **{}:** {}\n\n",
            speech.say("proposalBody.bank"),
            bank.iter()
                .map(|item| item.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if !unknown_fields.is_empty() {
        out.push_str(&format!(
            "_{}_\n\n",
            speech.say_with(
                "proposalBody.notProfileFields",
                &[("fields", json!(unknown_fields.join(", ")))]
            )
        ));
    }

    if let Some(marks) = score {
        out.push_str(&format!("### {}\n\n", speech.say("proposalBody.score")));
        for (key, value) in &marks.axes {
            let axis = vocabulary.axes.iter().find(|a| a.key == *key);
            let label = axis.map_or(key.as_str(), |a| speech.word(&a.label));
            match axis {
                Some(axis) => out.push_str(&format!("- {label}: {value}/{}\n", axis.scale)),
                None => out.push_str(&format!("- {label}: {value}\n")),
            }
        }
        if let Some(note) = &marks.note {
            out.push_str(&format!("\n{note}\n"));
        }
        out.push('\n');
    }

    if !notes.is_empty() {
        out.push_str(&format!("### {}\n\n", speech.say("proposalBody.notes")));
        for packaged in notes {
            match &packaged.title {
                Some(t) => out.push_str(&format!("**{t}**\n\n{}\n\n", packaged.body.trim_end())),
                None => out.push_str(&format!("{}\n\n", packaged.body.trim_end())),
            }
        }
    }

    if !trials.is_empty() {
        out.push_str(&format!("### {}\n\n", speech.say("proposalBody.trials")));
        out.push_str(&render_trials(trials, &[], speech));
        out.push('\n');
    }

    for packaged in boards {
        let Some(board) = config.board(&packaged.board) else {
            continue;
        };
        out.push_str(&format!("### {}\n\n", speech.word(&board.label)));
        out.push_str(&render_cards(board, &packaged.cards, &[], &[], speech));
        out.push_str("\n\n");
    }

    if !scenes.is_empty() {
        out.push_str(&format!("### {}\n\n", speech.say("proposalBody.scenes")));
        out.push_str(&render_board(scenes, vocabulary, BoardChange::Add, speech));
        out.push_str("\n\n");
    }

    for packaged in releases {
        let kind = vocabulary
            .release_kinds
            .iter()
            .find(|k| k.key == packaged.kind);
        let heading = kind.map_or(packaged.kind.as_str(), |k| speech.word(&k.label));
        let slot = packaged.slot();
        match &packaged.was {
            // The release it has, booked anew (v1.22).
            Some(was) if *was != slot => out.push_str(&format!(
                "### {heading} — {} → {}\n\n",
                said_slot(was, speech),
                said_slot(&slot, speech)
            )),
            None if slot.day.is_some() => {
                out.push_str(&format!("### {heading} — {}\n\n", said_slot(&slot, speech)));
            }
            // No date is not a missing one: a release with none is queued,
            // which is what "plan this, I will find it a day" means.
            _ => out.push_str(&format!("### {heading}\n\n")),
        }
        for (key, value) in &packaged.fields {
            let label = kind
                .and_then(|k| k.fields.iter().find(|f| f.key == *key))
                .map_or(key.as_str(), |f| speech.word(&f.label));
            let shown = match value {
                Value::String(text) => text.clone(),
                other => other.to_string(),
            };
            if shown.contains('\n') {
                out.push_str(&format!("**{label}**\n\n{}\n\n", shown.trim_end()));
            } else {
                out.push_str(&format!("- **{label}:** {shown}\n"));
            }
        }
        out.push('\n');
        if !packaged.unknown_fields.is_empty() {
            out.push_str(&format!(
                "_{}_\n\n",
                speech.say_with(
                    "proposalBody.notReleaseFields",
                    &[("fields", json!(packaged.unknown_fields.join(", ")))]
                )
            ));
        }
        if !packaged.unknown_playlists.is_empty() {
            out.push_str(&format!(
                "_{}_\n\n",
                speech.say_with(
                    "proposalBody.noPlaylists",
                    &[("names", json!(packaged.unknown_playlists.join(", ")))]
                )
            ));
        }
    }

    // The stretches it is cut from (v0.186), in the order they are spliced.
    if !cuts.is_empty() {
        out.push_str(&format!("### {}\n\n", speech.say("proposalBody.cuts")));
        for cut in cuts {
            out.push_str(&format!(
                "- “{}” {}-{}",
                cut.source_title,
                crate::scene::timecode(cut.starts_at),
                crate::scene::timecode(cut.ends_at)
            ));
            if let Some(label) = &cut.label {
                out.push_str(&format!(" · {label}"));
            }
            out.push('\n');
        }
        out.push('\n');
    }

    if !ideas.is_empty() || !ideas_dropped.is_empty() {
        out.push_str(&format!(
            "### {}\n\n",
            speech.say("proposalBody.coverIdeas")
        ));
        out.push_str(&render_ideas(conn, ideas, ideas_dropped, speech));
        out.push_str("\n\n");
    }

    out.trim_end().to_owned()
}

/// The message body a proposed storyboard is shown with: the board as a
/// table — number, section, seconds, kind of shot, layer, description — and
/// under it each scene's prompt blocks in fences, readable before a row is
/// written. Numbers are the scenes' own when given, else their order, the
/// same rule the application follows on a replaced board; an added scene
/// without a number is shown as `+`, since where it lands is after the last
/// at the moment of applying.
pub fn render_board(
    scenes: &[PackagedScene],
    vocabulary: &profile::config::WorkKind,
    change: BoardChange,
    speech: Speech<'_>,
) -> String {
    let mut out = String::new();
    let has_shots = !vocabulary.shot_types.is_empty();
    let shot_label = |key: &str| {
        vocabulary
            .shot_types
            .iter()
            .find(|s| s.key == key)
            .map_or(key.to_owned(), |s| speech.word(&s.label).to_owned())
    };
    let has_layers = !vocabulary.layers.is_empty();
    let layer_label = |key: &str| {
        vocabulary
            .layers
            .iter()
            .find(|l| l.key == key)
            .map_or(key.to_owned(), |l| speech.word(&l.label).to_owned())
    };
    let number = |index: usize, scene: &PackagedScene| match scene.position {
        Some(position) => position.to_string(),
        None if change == BoardChange::Replace => (index + 1).to_string(),
        None => "+".to_owned(),
    };

    let mut heads = vec![
        "#".to_owned(),
        speech.say("proposalBody.colSection"),
        speech.say("proposalBody.colTime"),
    ];
    if has_shots {
        heads.push(speech.say("proposalBody.colShot"));
    }
    if has_layers {
        heads.push(speech.say("proposalBody.colLayer"));
    }
    heads.push(speech.say("proposalBody.colDescription"));
    out.push_str(&format!("| {} |\n", heads.join(" | ")));
    out.push_str(&format!("| {} |\n", vec!["---"; heads.len()].join(" | ")));
    for (index, scene) in scenes.iter().enumerate() {
        let time = match (scene.starts_at, scene.ends_at) {
            (Some(from), Some(to)) => format!("{}–{}", timecode(from), timecode(to)),
            (Some(from), None) => format!("{}–", timecode(from)),
            (None, Some(to)) => format!("–{}", timecode(to)),
            (None, None) => String::new(),
        };
        let cell = |text: &str| text.replace('|', "\\|").replace('\n', " ");
        let mut row = vec![
            number(index, scene),
            cell(scene.section.as_deref().unwrap_or("")),
            time,
        ];
        if has_shots {
            row.push(cell(
                &scene.shot_type.as_deref().map_or(String::new(), shot_label),
            ));
        }
        if has_layers {
            row.push(cell(
                &scene.layer.as_deref().map_or(String::new(), layer_label),
            ));
        }
        row.push(cell(&scene.description));
        out.push_str(&format!("| {} |\n", row.join(" | ")));
    }

    for (index, scene) in scenes.iter().enumerate() {
        let blocks: Vec<_> = vocabulary
            .scene_blocks
            .iter()
            .filter_map(|block| {
                scene
                    .blocks
                    .get(&block.key)
                    .and_then(Value::as_str)
                    .map(|text| (speech.word(&block.label), text))
            })
            .collect();
        if blocks.is_empty() {
            continue;
        }
        out.push_str(&format!(
            "\n**{}**\n",
            speech.say_with("proposalBody.scene", &[("n", json!(number(index, scene)))])
        ));
        for (label, text) in blocks {
            let fence = "`".repeat(longest_backtick_run(text).max(2) + 1);
            out.push_str(&format!(
                "\n_{label}_\n\n{fence}\n{}\n{fence}\n",
                text.trim_end()
            ));
        }
    }

    out.trim_end().to_owned()
}

use crate::scene::timecode;

fn longest_backtick_run(text: &str) -> usize {
    let mut longest = 0;
    let mut run = 0;
    for ch in text.chars() {
        if ch == '`' {
            run += 1;
            longest = longest.max(run);
        } else {
            run = 0;
        }
    }
    longest
}

/// The word for each part an answer may name and have left out - of a
/// trial, an idea for a cover, a card - by the name the answer gave it
/// (v0.181): a Russian window reads "герой", not `hero`. A part this table
/// lacks is said as it was named.
const PARTS: &[(&str, &str)] = &[
    ("accent", "proposalBody.part.accent"),
    ("angle", "proposalBody.part.angle"),
    ("background", "proposalBody.part.background"),
    ("brick", "proposalBody.part.brick"),
    ("card", "proposalBody.part.card"),
    ("column", "proposalBody.part.column"),
    ("composition", "proposalBody.part.composition"),
    ("crop", "proposalBody.part.crop"),
    ("depth", "proposalBody.part.depth"),
    ("disc", "proposalBody.part.disc"),
    ("dressing", "proposalBody.part.dressing"),
    ("entry", "proposalBody.part.entry"),
    ("environment", "proposalBody.part.environment"),
    ("field", "proposalBody.part.field"),
    ("grading", "proposalBody.part.grading"),
    ("ground", "proposalBody.part.ground"),
    ("hero", "proposalBody.part.hero"),
    ("heroes", "proposalBody.part.heroes"),
    ("idea", "proposalBody.part.idea"),
    ("kind", "proposalBody.part.kind"),
    ("layering", "proposalBody.part.layering"),
    ("layout", "proposalBody.part.layout"),
    ("lighting", "proposalBody.part.lighting"),
    ("look", "proposalBody.part.look"),
    ("mark", "proposalBody.part.mark"),
    ("medium", "proposalBody.part.medium"),
    ("optics", "proposalBody.part.optics"),
    ("parent", "proposalBody.part.parent"),
    ("place", "proposalBody.part.place"),
    ("pose", "proposalBody.part.pose"),
    ("proof", "proposalBody.part.proof"),
    ("quote", "proposalBody.part.quote"),
    ("row", "proposalBody.part.row"),
    ("scale", "proposalBody.part.scale"),
    ("size", "proposalBody.part.size"),
    ("source", "proposalBody.part.source"),
    ("style", "proposalBody.part.style"),
    ("subject", "proposalBody.part.subject"),
    ("title_colour", "proposalBody.part.title_colour"),
    ("treatment", "proposalBody.part.treatment"),
    ("trial", "proposalBody.part.trial"),
    ("typography", "proposalBody.part.typography"),
    ("verdict", "proposalBody.part.verdict"),
];

/// A part of an item, in the language of the body.
fn part_word(part: &str, speech: Speech<'_>) -> String {
    PARTS
        .iter()
        .find(|(name, _)| *name == part)
        .map_or_else(|| part.to_owned(), |(_, key)| speech.say(key))
}

/// A trial's verdict, in the language of the body.
fn verdict_word(verdict: crate::lab::trial::Verdict, speech: Speech<'_>) -> String {
    speech.say(match verdict {
        crate::lab::trial::Verdict::Keep => "proposalBody.keep",
        crate::lab::trial::Verdict::Drop => "proposalBody.drop",
    })
}

/// What was left out of a proposal, as its lines: which item, what part of
/// it, and the value the workspace does not have.
fn dropped_lines<'d>(
    out: &mut String,
    speech: Speech<'_>,
    heading: &str,
    line: &str,
    dropped: impl Iterator<Item = (usize, &'d str, &'d str)>,
) {
    let mut first = true;
    for (n, part, value) in dropped {
        if first {
            out.push_str(&speech.say(heading));
            out.push('\n');
            first = false;
        }
        out.push_str(&format!(
            "- {}\n",
            speech.say_with(
                line,
                &[
                    ("n", json!(n.to_string())),
                    ("part", json!(part_word(part, speech))),
                    ("value", json!(value)),
                ]
            )
        ));
    }
}

/// Trials as a person reads them before putting them on the board: by
/// series, each with what it moves, its text in a fence and who to listen
/// to; then what was left out, and why.
pub fn render_trials(
    trials: &[crate::lab::answer::Packaged],
    dropped: &[crate::lab::answer::Dropped],
    speech: Speech<'_>,
) -> String {
    let mut out = String::new();
    let mut series: Option<&str> = None;
    for (index, trial) in trials.iter().enumerate() {
        if series != Some(trial.series.as_str()) {
            series = Some(trial.series.as_str());
            if !trial.series.is_empty() {
                out.push_str(&format!("**{}**\n\n", trial.series));
            }
        }
        let mut head = format!("{}.", index + 1);
        if !trial.angle.is_empty() {
            head.push_str(&format!(" _{}_", trial.angle));
        }
        if let Some(crate::lab::answer::Parent::Earlier(earlier)) = &trial.parent {
            head.push_str(&format!(
                " ({})",
                speech.say_with(
                    "proposalBody.varies",
                    &[("n", json!((earlier + 1).to_string()))]
                )
            ));
        }
        if let Some(verdict) = trial.verdict {
            head.push_str(&format!(" · {}", verdict_word(verdict, speech)));
        }
        out.push_str(&head);
        out.push('\n');
        let fence = "`".repeat(longest_backtick_run(&trial.body).max(2) + 1);
        out.push_str(&format!("{fence}\n{}\n{fence}\n", trial.body.trim_end()));
        if !trial.reference.is_empty() {
            out.push_str(&speech.say_with(
                "proposalBody.listenTo",
                &[("reference", json!(trial.reference))],
            ));
            out.push('\n');
        }
        if !trial.outcome.is_empty() {
            out.push_str(
                &speech.say_with("proposalBody.heard", &[("outcome", json!(trial.outcome))]),
            );
            out.push('\n');
        }
        out.push('\n');
    }
    dropped_lines(
        &mut out,
        speech,
        "proposalBody.leftOutWorkspace",
        "proposalBody.droppedTrial",
        dropped
            .iter()
            .map(|one| (one.trial, one.part.as_str(), one.value.as_str())),
    );
    out.trim_end().to_owned()
}

/// Ideas for a cover as a person reads them before putting them on the
/// board: each with its headline and angle, what it says, and what it is
/// built from; then what was left out, and why.
pub fn render_ideas(
    conn: &rusqlite::Connection,
    ideas: &[crate::cover::idea::Packaged],
    dropped: &[crate::cover::idea::Dropped],
    speech: Speech<'_>,
) -> String {
    let mut out = String::new();
    for (index, idea) in ideas.iter().enumerate() {
        let headline = if idea.headline.is_empty() {
            speech.say_with(
                "proposalBody.idea",
                &[("n", json!((index + 1).to_string()))],
            )
        } else {
            idea.headline.clone()
        };
        let star = if idea.starred { "★ " } else { "" };
        out.push_str(&format!("{star}**{headline}**"));
        if !idea.angle.is_empty() {
            out.push_str(&format!(" · _{}_", idea.angle));
        }
        out.push('\n');
        if !idea.concept.idea.trim().is_empty() {
            out.push_str(&format!("\n{}\n", idea.concept.idea.trim()));
        }
        if !idea.concept.scene.trim().is_empty() {
            out.push_str(&format!("\n> {}\n", idea.concept.scene.trim()));
        }
        if !idea.concept.avoid.trim().is_empty() {
            out.push_str(&format!(
                "\n> {}\n",
                speech.say_with(
                    "proposalBody.avoid",
                    &[("avoid", json!(idea.concept.avoid.trim()))]
                )
            ));
        }
        let mut parts = Vec::new();
        if let Some(framing) = idea.concept.framing {
            parts.push(
                serde_json::to_value(framing.layout)
                    .ok()
                    .and_then(|value| value.as_str().map(str::to_owned))
                    .unwrap_or_default(),
            );
        }
        for id in [
            idea.concept.bricks.style.as_deref(),
            idea.concept.bricks.typography.as_deref(),
            idea.concept.bricks.dressing.as_deref(),
            idea.concept.bricks.background_brick(),
        ]
        .into_iter()
        .flatten()
        {
            if let Ok(Some(brick)) = crate::style_brick::get(conn, id) {
                parts.push(brick.name);
            }
        }
        if let Some(ground) = idea.concept.bricks.background_colour() {
            parts.push(ground.said());
        }
        if let Some(accent) = &idea.concept.accent {
            parts.push(accent.said());
        }
        if idea.concept.mark.place == crate::cover::MarkPlace::None {
            parts.push(speech.say("proposalBody.noMark"));
        }
        if !parts.is_empty() {
            out.push_str(&format!("\n{}\n", parts.join(" · ")));
        }
        out.push('\n');
    }
    dropped_lines(
        &mut out,
        speech,
        "proposalBody.leftOutWorkspace",
        "proposalBody.droppedIdea",
        dropped
            .iter()
            .map(|one| (one.idea, one.part.as_str(), one.value.as_str())),
    );
    out.trim_end().to_owned()
}

/// Cards for a board as a person reads them before putting them on it: each
/// field under its word, the topic it goes under, then where the next run
/// could dig, and what was left out.
pub fn render_cards(
    board: &crate::profile::config::Board,
    cards: &[crate::board::answer::Packaged],
    directions: &[String],
    dropped: &[crate::board::answer::Dropped],
    speech: Speech<'_>,
) -> String {
    let mut out = String::new();
    for card in cards {
        let kind = board.card(&card.kind);
        let ordered: Vec<(String, &String)> = match kind {
            Some(kind) => kind
                .fields
                .iter()
                .filter_map(|field| {
                    Some((
                        speech.word(&field.label).to_owned(),
                        card.fields.get(&field.key)?,
                    ))
                })
                .collect(),
            None => card
                .fields
                .iter()
                .map(|(key, text)| (key.clone(), text))
                .collect(),
        };
        // A card that names a work of culture is called by it; any other by
        // its first field.
        let entry = card.entry.as_ref().map(crate::library::Asked::headline);
        let star = if card.starred { "★ " } else { "" };
        let mut first = entry.is_none();
        if let Some(entry) = entry {
            out.push_str(&format!("{star}**{entry}**"));
            if !card.topic.is_empty() {
                out.push_str(&format!(" · _{}_", card.topic));
            }
            out.push('\n');
        }
        for (word, text) in ordered {
            if first {
                out.push_str(&format!("{star}**{}**", text.trim()));
                if !card.topic.is_empty() {
                    out.push_str(&format!(" · _{}_", card.topic));
                }
                out.push('\n');
                first = false;
            } else {
                out.push_str(&format!("\n{word}: {}\n", text.trim()));
            }
        }
        out.push('\n');
    }
    if !directions.is_empty() {
        out.push_str(&speech.say_with(
            "proposalBody.digNext",
            &[("directions", json!(directions.join(" · ")))],
        ));
        out.push_str("\n\n");
    }
    dropped_lines(
        &mut out,
        speech,
        "proposalBody.leftOutBoard",
        "proposalBody.droppedCard",
        dropped
            .iter()
            .map(|one| (one.card, one.part.as_str(), one.value.as_str())),
    );
    out.trim_end().to_owned()
}

/// Put a message into the window's own language (v0.112, ADR 0080): its body
/// when that is one kilna wrote out itself from a proposal an agent sent - the
/// package, the board, the trials, the ideas, the cards, the canon, the words
/// of a release - and the body of each such thing in a batch (v0.250). Every
/// other body is what somebody said and stays as said; nothing is touched in
/// the language bodies are stored in, and what is stored stays as written.
///
/// `work_kind` is the kind of the work the chat is on, when it is on one:
/// a package for an existing work names no kind of its own.
pub fn retell(
    conn: &Connection,
    config: &profile::config::ProfileConfig,
    work_kind: Option<&str>,
    message: &mut Message,
    speech: Speech<'_>,
) -> Result<()> {
    if speech.is_source() || message.meta.get("source").and_then(Value::as_str) != Some("mcp") {
        return Ok(());
    }
    let read = |value: &Value| serde_json::from_value::<Proposal>(value.clone()).ok();
    if let Some(body) = message
        .meta
        .get("proposal")
        .and_then(read)
        .and_then(|proposal| spoken(conn, config, work_kind, &proposal, speech))
    {
        message.body = body;
        return Ok(());
    }
    let Some(items) = message
        .meta
        .get_mut("proposal")
        .filter(|proposal| proposal.get("kind").and_then(Value::as_str) == Some("batch"))
        .and_then(|proposal| proposal.get_mut("items"))
        .and_then(Value::as_array_mut)
    else {
        return Ok(());
    };
    for item in items {
        let Some(proposal) = item.get("proposal").and_then(read) else {
            continue;
        };
        let on = match item.get("work_id").and_then(Value::as_str) {
            Some(id) => crate::work::get(conn, id)?.map(|work| work.kind),
            None => None,
        };
        if let Some(body) = spoken(conn, config, on.as_deref(), &proposal, speech) {
            item["body"] = json!(body);
        }
    }
    Ok(())
}

/// A proposal kilna writes out itself, in `speech`; none for one whose body
/// is what somebody wrote.
fn spoken(
    conn: &Connection,
    config: &profile::config::ProfileConfig,
    work_kind: Option<&str>,
    proposal: &Proposal,
    speech: Speech<'_>,
) -> Option<String> {
    match proposal {
        Proposal::Work(package) => {
            let kind = package.work_kind.as_deref().or(work_kind)?;
            Some(render_package(conn, proposal, config, kind, speech))
        }
        Proposal::Scenes { scenes, change } => Some(render_board(
            scenes,
            config.vocabulary(work_kind?),
            *change,
            speech,
        )),
        Proposal::Trials {
            trials, dropped, ..
        } => Some(render_trials(trials, dropped, speech)),
        Proposal::CoverIdeas { ideas, dropped, .. } => {
            Some(render_ideas(conn, ideas, dropped, speech))
        }
        Proposal::Cards {
            board,
            cards,
            directions,
            dropped,
            ..
        } => Some(render_cards(
            config.board(board)?,
            cards,
            directions,
            dropped,
            speech,
        )),
        Proposal::Canon { package } => Some(render_canon(conn, package, speech)),
        Proposal::Discard(said) => Some(render_discard(said, speech)),
        Proposal::Playlists { package } => Some(render_playlists(package, speech)),
        Proposal::Release {
            release_id,
            fields,
            slot,
            ..
        } => {
            let declared = crate::release_meta::declared(conn, release_id).ok()?;
            Some(render_release(fields, slot.as_ref(), &declared, speech))
        }
        Proposal::Profile { changes, .. } => Some(render_profile(changes, speech)),
        _ => None,
    }
}

/// When a release goes out, as a message says it: the day, the hour and the
/// zone the hour is in, as far as each is known.
pub fn said_slot(slot: &crate::release::ReleaseSlot, speech: Speech<'_>) -> String {
    let mut said = slot
        .day
        .clone()
        .unwrap_or_else(|| speech.say("proposalBody.release.noDay"));
    if let Some(time) = &slot.time {
        said.push_str(&format!(" {time}"));
        if let Some(zone) = &slot.zone {
            said.push_str(&format!(" ({zone})"));
        }
    }
    said
}

/// The message body the words a release goes out with are shown with: when it
/// goes out, when that changes, then each field in the order its kind of
/// release has them, a cleared one saying so (v0.250).
pub fn render_release(
    fields: &Map<String, Value>,
    slot: Option<&super::proposal::ProposedSlot>,
    declared: &[profile::config::ReleaseField],
    speech: Speech<'_>,
) -> String {
    let mut out = String::new();
    if let Some(slot) = slot {
        out.push_str(&format!(
            "**{}**\n\n{} → {}\n\n",
            speech.say("proposalBody.release.goesOut"),
            said_slot(&slot.was, speech),
            said_slot(&slot.becomes, speech)
        ));
    }
    for field in declared {
        let Some(text) = fields.get(&field.key).and_then(Value::as_str) else {
            continue;
        };
        let label = speech.word(&field.label);
        if text.is_empty() {
            let cleared = speech.say("proposalBody.release.cleared");
            out.push_str(&format!("**{label}**\n\n_{cleared}_\n\n"));
        } else {
            out.push_str(&format!("**{label}**\n\n{text}\n\n"));
        }
    }
    out.trim_end().to_owned()
}

/// The message body a work proposed for the trash is shown with (v0.250):
/// why, and what there is to weigh before it goes.
pub fn render_discard(said: &super::proposal::ProposedDiscard, speech: Speech<'_>) -> String {
    let mut out = format!("{}\n\n", said.reason.trim());
    if let Some(day) = &said.out_on {
        out.push_str(&format!(
            "- {}\n",
            speech.say_with("proposalBody.discard.out", &[("day", json!(day))])
        ));
    }
    if let Some(url) = &said.url {
        out.push_str(&format!("- {url}\n"));
    }
    if !said.source_of.is_empty() {
        out.push_str(&format!(
            "- {}\n",
            speech.say_with(
                "proposalBody.discard.sourceOf",
                &[("titles", json!(said.source_of.join(", ")))]
            )
        ));
    }
    out.trim_end().to_owned()
}

/// What a package says, as the message in the chat carries it: each playlist,
/// what is said of it, and the releases that go in and out.
pub fn render_playlists(
    package: &crate::playlist::proposal::PlaylistsPackage,
    speech: Speech<'_>,
) -> String {
    let mut out = String::new();
    for one in &package.playlists {
        out.push_str(&format!("### {}", one.title));
        if one.playlist_id.is_none() {
            out.push_str(&format!(" ({})", speech.say("proposalBody.playlist.new")));
        }
        out.push_str("\n\n");
        // The name a new one gets is its heading.
        let said = one.becomes.as_ref();
        for (label, text) in said.map_or_else(Vec::new, |said| {
            said_of_playlist(said, one.playlist_id.is_some(), speech)
        }) {
            out.push_str(&format!("- {label}: {text}\n"));
        }
        for (key, places) in [
            ("proposalBody.playlist.add", &one.add),
            ("proposalBody.playlist.remove", &one.remove),
            ("proposalBody.playlist.byHand", &one.by_hand),
        ] {
            if !places.is_empty() {
                let titles: Vec<&str> = places.iter().map(|one| one.title.as_str()).collect();
                let said = speech.say_with(key, &[("count", json!(places.len()))]);
                out.push_str(&format!("- {said}: {}\n", titles.join("; ")));
            }
        }
        out.push('\n');
    }
    if !package.dropped.is_empty() {
        out.push_str(&speech.say("proposalBody.leftOutWorkspace"));
        out.push_str("\n\n");
        for reason in &package.dropped {
            out.push_str(&format!("- {}\n", speech.say_reason(reason)));
        }
    }
    out.trim_end().to_owned()
}

/// What is said of a playlist, each thing by the name its field has in the
/// window; its name only where it is `named` as a thing of its own.
pub fn said_of_playlist(
    said: &crate::playlist::PlaylistPatch,
    named: bool,
    speech: Speech<'_>,
) -> Vec<(String, String)> {
    let none = || "-".to_owned();
    let mut out: Vec<(&str, String)> = Vec::new();
    if let Some(title) = said.title.as_ref().filter(|_| named) {
        out.push(("playlists.name", title.clone()));
    }
    if let Some(kind) = said.kind {
        let kind = speech.say(&format!("playlists.kinds.{}", kind.as_str()));
        out.push(("playlists.kind", kind));
    }
    for (label, text) in [
        ("playlists.topic", &said.topic),
        ("playlists.rule", &said.rule),
        ("playlists.description", &said.description),
        ("playlists.url", &said.url),
    ] {
        if let Some(text) = text {
            out.push((label, text.clone().unwrap_or_else(none)));
        }
    }
    if let Some(tags) = &said.hashtags {
        let tags: Vec<String> = tags.iter().map(|tag| format!("#{tag}")).collect();
        let tags = if tags.is_empty() {
            none()
        } else {
            tags.join(" ")
        };
        out.push(("playlists.hashtags", tags));
    }
    if let Some(season) = &said.season {
        let season = season
            .as_ref()
            .map_or_else(none, |season| format!("{} - {}", season.from, season.to));
        out.push(("playlists.season", season));
    }
    if let Some(order) = said.ordering {
        let order = speech.say(&format!("playlists.orders.{}", order.as_str()));
        out.push(("playlists.ordering", order));
    }
    if let Some(aside) = said.aside {
        let standing = if aside {
            "playlists.aside"
        } else {
            "playlists.inUse"
        };
        out.push(("playlists.standing", speech.say(standing)));
    }
    if let Some(one) = said.one_of_topic {
        let how = if one {
            "playlists.oneOfTopic"
        } else {
            "playlists.anyOfTopic"
        };
        out.push(("playlists.perTopic", speech.say(how)));
    }
    out.into_iter()
        .map(|(label, text)| (speech.say(label), text))
        .collect()
}

/// The message body proposed changes of the profile are shown with (v0.187):
/// each piece by its path, as it is and as it would become, in fences - a
/// skill's method is markdown of its own, and a list is read as the profile
/// keeps it.
pub fn render_profile(
    changes: &[crate::profile::piece::ProfileChange],
    speech: Speech<'_>,
) -> String {
    let shown = |value: &Option<Value>, none: &str| -> String {
        let Some(value) = value else {
            return format!("_{}_\n\n", speech.say(none));
        };
        let text = match value {
            Value::String(text) => text.clone(),
            other => serde_json::to_string_pretty(other).unwrap_or_default(),
        };
        let fence = "`".repeat(longest_backtick_run(&text).max(2) + 1);
        format!("{fence}\n{}\n{fence}\n\n", text.trim_end())
    };
    let mut out = String::new();
    for change in changes {
        out.push_str(&format!("### `{}`\n\n", change.path));
        out.push_str(&format!(
            "**{}**\n\n",
            speech.say("proposalBody.profileWas")
        ));
        out.push_str(&shown(&change.was, "proposalBody.profileNotThere"));
        out.push_str(&format!(
            "**{}**\n\n",
            speech.say("proposalBody.profileBecomes")
        ));
        out.push_str(&shown(&change.becomes, "proposalBody.profileTakenOut"));
    }
    out.trim_end().to_owned()
}

/// The message meta a proposal from outside the window is stored with.
pub fn proposal_meta(
    client: &str,
    proposal: &Proposal,
    note: Option<&str>,
) -> Result<Map<String, Value>> {
    let mut meta = Map::new();
    meta.insert("source".into(), json!("mcp"));
    meta.insert("client".into(), json!(client));
    meta.insert("proposal".into(), serde_json::to_value(proposal)?);
    if let Some(note) = note {
        meta.insert("note".into(), json!(note));
    }
    Ok(meta)
}

/// Put a proposal in the chat named after whoever makes it, on the work it is
/// about, and open that chat if this is the first: an agent over MCP, or a
/// plugin. One conversation per proposer per work, so what one of them has
/// proposed reads as one thread and a name in the chat list says who it was.
pub fn into_chat(
    conn: &Connection,
    profile_id: &str,
    client: &str,
    work_id: Option<&str>,
    proposal: &Proposal,
    body: &str,
    note: Option<&str>,
) -> Result<Message> {
    let existing = super::summaries(conn, profile_id, work_id)?
        .into_iter()
        .find(|chat| chat.work_id.as_deref() == work_id && chat.title.as_deref() == Some(client));
    let chat_id = match existing {
        Some(chat) => chat.id,
        None => {
            super::create(
                conn,
                profile_id,
                super::NewChat {
                    work_id: work_id.map(str::to_owned),
                    title: Some(client.to_owned()),
                    ..super::NewChat::default()
                },
            )?
            .id
        }
    };

    let meta = proposal_meta(client, proposal, note)?;
    super::append(conn, &chat_id, ASSISTANT, body, meta)
}

/// A score waiting to be kept, with what it says, for the Score tab of the work
/// it is about: a verdict waits where verdicts are given, not only in a chat
/// nobody has a reason to open.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct WaitingScore {
    pub message_id: String,
    pub chat_id: String,
    /// Who proposed it, when it came from outside the window.
    pub client: Option<String>,
    pub created_at: String,
    pub proposal: Proposal,
}

/// Every score proposed for a work that is neither kept nor turned down, oldest
/// first.
pub fn waiting_scores(conn: &Connection, work_id: &str) -> Result<Vec<WaitingScore>> {
    let mut statement = conn.prepare(
        "SELECT m.id
           FROM chat_message m
           JOIN chat c ON c.id = m.chat_id
          WHERE c.work_id = ?1 AND m.role = ?2
            AND json_extract(m.meta, '$.proposal.kind') = 'score'
          ORDER BY m.created_at, m.rowid",
    )?;
    let ids: Vec<String> = statement
        .query_map(params![work_id, ASSISTANT], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;

    let mut found = Vec::new();
    for id in ids {
        let Some(message) = super::message(conn, &id)? else {
            continue;
        };
        if !is_pending(&message) {
            continue;
        }
        let Some(proposal) = message
            .meta
            .get("proposal")
            .and_then(|raw| serde_json::from_value::<Proposal>(raw.clone()).ok())
        else {
            continue;
        };
        found.push(WaitingScore {
            client: message
                .meta
                .get("client")
                .and_then(Value::as_str)
                .map(str::to_owned),
            message_id: message.id,
            chat_id: message.chat_id,
            created_at: message.created_at,
            proposal,
        });
    }
    Ok(found)
}

/// A proposal for the canon waiting to be kept, with what it says: the Canon
/// screen shows each beside the cards it touches (ADR 0043).
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct CanonProposal {
    pub message_id: String,
    pub chat_id: String,
    pub chat_title: Option<String>,
    /// The work the facts were read from, when they were.
    pub work_id: Option<String>,
    /// A description's text; the answer's prose for a package.
    pub body: String,
    pub proposal: Proposal,
    /// Every card of the canon the proposal touches, by id: the cards its
    /// facts land on or change, the ends of its relations, the cards its
    /// pictures show and its descriptions describe, the card it describes.
    /// What the screen finds the proposals of an open card by.
    pub cards: Vec<String>,
    pub created_at: String,
}

/// Every proposal for the canon nobody has answered, oldest first - the body
/// of one an agent sent written out in the window's language (v0.112).
pub fn pending_canon(
    conn: &Connection,
    profile_id: &str,
    speech: Speech<'_>,
) -> Result<Vec<CanonProposal>> {
    let mut statement = conn.prepare(
        "SELECT m.id, m.chat_id, c.title, c.work_id, m.body, m.meta, m.created_at
           FROM chat_message m
           JOIN chat c ON c.id = m.chat_id
          WHERE c.profile_id = ?1 AND m.role = ?2
            AND json_extract(m.meta, '$.proposal.kind') IN ('canon', 'cardPrompt')
          ORDER BY m.created_at, m.rowid",
    )?;
    let rows = statement
        .query_map(params![profile_id, ASSISTANT], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, String>(6)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    let mut out = Vec::new();
    for (message_id, chat_id, chat_title, work_id, body, raw, created_at) in rows {
        let meta: Map<String, Value> = serde_json::from_str(&raw).unwrap_or_default();
        if meta.contains_key("applied") || meta.contains_key(DISMISSED) {
            continue;
        }
        let Some(proposal) = meta
            .get("proposal")
            .cloned()
            .and_then(|value| serde_json::from_value::<Proposal>(value).ok())
        else {
            continue;
        };
        let mut cards: Vec<String> = Vec::new();
        let mut touch = |id: &str| {
            if !id.is_empty() && !cards.iter().any(|known| known == id) {
                cards.push(id.to_owned());
            }
        };
        match &proposal {
            Proposal::Canon { package } => {
                for fact in &package.facts {
                    if let Some(card) = fact.card.as_deref() {
                        touch(card);
                    }
                }
                for link in &package.links {
                    touch(&link.from);
                    touch(&link.to);
                }
                for picture in &package.pictures {
                    touch(&picture.card);
                }
                for description in &package.descriptions {
                    touch(&description.card);
                }
            }
            Proposal::CardPrompt { note_id, .. } | Proposal::CardNote { note_id } => touch(note_id),
            _ => {}
        }
        // What kilna wrote out itself from an agent's package is written
        // again in the language of the window that reads it.
        let body = match (&proposal, speech.is_source()) {
            (Proposal::Canon { package }, false)
                if meta.get("source").and_then(Value::as_str) == Some("mcp") =>
            {
                render_canon(conn, package, speech)
            }
            _ => body,
        };
        out.push(CanonProposal {
            message_id,
            chat_id,
            chat_title,
            work_id,
            body,
            proposal,
            cards,
            created_at,
        });
    }
    Ok(out)
}

/// A proposal for the canon as a person reads it in a chat: the new cards,
/// the facts by card, the relations. The body of a message an agent's
/// proposal lands as, where there is no answer of the assistant's own to show.
pub fn render_canon(
    conn: &Connection,
    package: &crate::canon::proposal::Package,
    speech: Speech<'_>,
) -> String {
    use crate::canon::proposal::FactChange;

    let name = |id: &str| -> String {
        if let Some(card) = package.cards.iter().find(|c| c.handle == id) {
            return card.title.clone();
        }
        crate::note::get(conn, id)
            .ok()
            .flatten()
            .and_then(|card| card.title)
            .unwrap_or_else(|| id.to_owned())
    };
    let mut out = String::new();
    if !package.cards.is_empty() {
        out.push_str(&speech.say("proposalBody.newCards"));
        out.push('\n');
        for card in &package.cards {
            out.push_str(&format!("- {} ({})\n", card.title, card.kind));
            for (label, words) in card.cast.iter().flat_map(|cast| cast.said(speech)) {
                out.push_str(&format!("  - {label}: {words}\n"));
            }
        }
        out.push('\n');
    }
    if !package.facts.is_empty() {
        out.push_str(&speech.say("proposalBody.facts"));
        out.push('\n');
        for fact in &package.facts {
            let card = name(fact.card.as_deref().unwrap_or_default());
            match fact.change {
                FactChange::Add => out.push_str(&format!(
                    "- {card} · {}: {}\n",
                    fact.section.as_deref().unwrap_or_default(),
                    fact.body.as_deref().unwrap_or_default()
                )),
                FactChange::Refine => out.push_str(&format!(
                    "- {}\n",
                    speech.say_with(
                        "proposalBody.refined",
                        &[
                            ("card", json!(card)),
                            ("body", json!(fact.body.as_deref().unwrap_or_default())),
                        ]
                    )
                )),
                FactChange::Retire => out.push_str(&format!(
                    "- {}\n",
                    speech.say_with(
                        "proposalBody.retired",
                        &[
                            ("card", json!(card)),
                            ("reason", json!(fact.reason.as_deref().unwrap_or_default())),
                        ]
                    )
                )),
                FactChange::Move => out.push_str(&format!(
                    "- {}\n",
                    speech.say_with(
                        "proposalBody.moved",
                        &[
                            ("card", json!(card)),
                            (
                                "section",
                                json!(fact.section.as_deref().unwrap_or_default())
                            ),
                        ]
                    )
                )),
                FactChange::Delete => out.push_str(&format!(
                    "- {}\n",
                    speech.say_with("proposalBody.deleted", &[("card", json!(card))])
                )),
            }
        }
        out.push('\n');
    }
    if !package.card_updates.is_empty() {
        out.push_str(&speech.say("proposalBody.cardUpdates"));
        out.push('\n');
        for update in &package.card_updates {
            let mut said = Vec::new();
            if let Some(title) = &update.title {
                said.push(format!("→ {title}"));
            }
            if let Some(note) = &update.note {
                said.push(note.clone());
            }
            if let Some(cast) = &update.cast {
                said.extend(
                    cast.said(speech)
                        .into_iter()
                        .map(|(label, words)| format!("{label}: {words}")),
                );
            }
            out.push_str(&format!("- {}: {}\n", update.card_title, said.join(" · ")));
        }
        out.push('\n');
    }
    if !package.links.is_empty() {
        out.push_str(&speech.say("proposalBody.relations"));
        out.push('\n');
        for link in &package.links {
            if link.delete {
                out.push_str(&format!(
                    "- {}\n",
                    speech.say_with(
                        "proposalBody.relationDeleted",
                        &[
                            ("from", json!(name(&link.from))),
                            ("to", json!(name(&link.to)))
                        ]
                    )
                ));
                continue;
            }
            out.push_str(&format!("- {} — {}", name(&link.from), name(&link.to)));
            if let Some(label) = &link.label {
                out.push_str(&format!(": {label}"));
            }
            out.push('\n');
        }
        out.push('\n');
    }
    if !package.pictures.is_empty() {
        out.push_str(&speech.say("proposalBody.pictures"));
        out.push('\n');
        for picture in &package.pictures {
            let file = std::path::Path::new(&picture.path)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| picture.path.clone());
            let role = picture
                .role
                .clone()
                .unwrap_or_else(|| speech.say("proposalBody.reference"));
            out.push_str(&format!("- {} · {role}: {file}\n", picture.card_title));
        }
        out.push('\n');
    }
    if !package.descriptions.is_empty() {
        out.push_str(&speech.say("proposalBody.descriptions"));
        out.push('\n');
        for description in &package.descriptions {
            out.push_str(&format!(
                "- {}: {}\n",
                description.card_title, description.text
            ));
        }
    }
    out.trim_end().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lab::answer::{Dropped, Packaged};
    use crate::lab::trial::Verdict;

    /// A trial's verdict and the part of what was left out are words of the
    /// body's language, not the tokens the answer named them by (v0.181).
    #[test]
    fn a_trials_verdict_and_a_dropped_part_are_said_in_the_window_language() {
        let trials = [Packaged {
            series: "A".into(),
            angle: "darker".into(),
            body: "low strings".into(),
            verdict: Some(Verdict::Keep),
            ..Packaged::default()
        }];
        let dropped = [Dropped {
            trial: 1,
            part: "brick".into(),
            value: "No such brick".into(),
        }];
        let russian = render_trials(&trials, &dropped, Speech::of("ru"));
        assert!(russian.contains("· оставить"), "{russian}");
        assert!(russian.contains("кирпич «No such brick»"), "{russian}");
        assert!(!russian.contains("keep"), "{russian}");

        let english = render_trials(&trials, &dropped, Speech::ENGLISH);
        assert!(english.contains("· keep"), "{english}");
        assert!(english.contains("brick “No such brick”"), "{english}");
        // A part no table names is said as the answer named it.
        assert_eq!(part_word("somewhere", Speech::of("ru")), "somewhere");
    }
}
