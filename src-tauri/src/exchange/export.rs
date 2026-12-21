use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde::Serialize;

use crate::asset;
use crate::comment::{self, CommentFilter};
use crate::error::Result;
use crate::note::{self, NoteFilter};
use crate::profile;
use crate::release;
use crate::score;
use crate::work::{self, WorkFilter, version};

/// The shape of an exported page. Written into every page's front matter.
///
/// 1 — the original: title, kind, status, dates, meta; versions by role;
///     scores as date, total, tier, axes; releases as kind, date, link.
/// 2 — v0.50: a page may carry a pinned tier and its reason, and a bookmark;
///     a revision names the revision it was written from; a score names who
///     gave it; a release carries its time of day and zone.
/// 3 — v0.93: a note's body may show pictures, `![](media/<name>)` in
///     `notes.md` and `![](../media/<name>)` on a page one folder down, and
///     the export carries each of them in `media/` beside the pages.
/// 4 — v0.95: a publication's page carries its cover - the concept in words,
///     what it is built from by name, the prompt as last copied - and the
///     ideas on its board; an experiment's page its trials, series by series,
///     each with its verdict, what came out and where it went; a version
///     taken from a trial says so.
/// 5 — v0.99: a work's page carries the boards of its conception, board by
///     board and topic by topic, each card with its fields, where it came
///     from and the person's verdict.
/// 6 — v0.100: a card of a board is called by the entry of the library it
///     links to, and an entry in `notes.md` says its medium and year.
/// 7 — v0.106: the conversations go out too, a page each in `chats/`: the
///     chat's name, its work and what it cost in the front matter, then each
///     question and answer under its heading, a starred answer marked, and
///     what an answer proposed with what became of it.
/// 8 — v0.113: a page can be read back. A version's body stands between two
///     marks, `<!-- kilna:body <id> lines=<n> -->` and `<!-- kilna:end -->`,
///     and the page ends with the work's parcel in a comment - its fields,
///     versions, scores, release, notes and board, exactly, without the
///     bodies. The tables above are for a person; the parcel and the bodies
///     are what comes back.
/// 9 - v0.230: the front matter is YAML as a parser reads it. A number, a
///     yes or no and a list are themselves (`bpm: 96`), a text is bare
///     unless something could read it otherwise and then quoted with every
///     escape, a text of several lines is a block under its key, and a
///     card's aliases are a list.
pub const FORMAT: u32 = 9;

/// What an export produced, so the user can be told rather than guess.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct ExportReport {
    pub directory: String,
    pub works: usize,
    pub files: usize,
}

/// Write everything in the active profile as markdown.
///
/// This is the "you are not locked in" promise made concrete: one directory of
/// plain files, readable without kilna, with the structural facts in YAML front
/// matter and the bodies underneath.
pub fn to_markdown(conn: &Connection, directory: &Path) -> Result<ExportReport> {
    let profile =
        profile::active(conn)?.ok_or_else(|| crate::Error::refused("profile.noneActive"))?;

    std::fs::create_dir_all(directory)?;
    let works_dir = directory.join("works");
    std::fs::create_dir_all(&works_dir)?;

    let works = work::list(conn, &profile.id, &WorkFilter::default())?;
    let mut files = 0;
    // The pictures the exported notes show, by the name they are stored
    // under: copied into `media/` once every page is written (format 3).
    let mut pictures = BTreeSet::new();

    // Every comment of the profile in every state, read once and handed out
    // by work below: a listing leaves the archived ones out unless asked.
    let mut comments = Vec::new();
    for state in comment::STATES {
        comments.extend(comment::list(
            conn,
            &profile.id,
            &CommentFilter {
                state: Some(state.to_owned()),
                ..CommentFilter::default()
            },
        )?);
    }

    for work in &works {
        let page = work_page(conn, &profile, work, &comments, &mut pictures)?;
        let path = works_dir.join(format!("{}.md", slug(&work.title, &work.id)));
        std::fs::write(&path, page)?;
        files += 1;
    }

    // Loose notes — those not attached to a work — would otherwise be lost.
    let loose: Vec<_> = note::list(
        conn,
        &profile.id,
        &NoteFilter {
            canon: Some(false),
            ..NoteFilter::default()
        },
    )?
    .into_iter()
    .filter(|note| note.work_id.is_none())
    .collect();
    if !loose.is_empty() {
        let mut page = String::from("# Notes\n\n");
        for note in &loose {
            if let Some(title) = &note.title {
                page.push_str(&format!("## {title}\n\n"));
            }
            pictures.extend(asset::linked_from(&note.body));
            page.push_str(&format!("{}\n", note.body));
            if let Some(whose) = &note.attribution {
                page.push_str(&format!("\n— {whose}\n"));
            }
            // An entry of the library: what it is in, and when it was made.
            let made: Vec<&str> = [note.medium.as_deref(), note.year.as_deref()]
                .into_iter()
                .flatten()
                .collect();
            if !made.is_empty() {
                page.push_str(&format!("\n{}\n", made.join(" · ")));
            }
            if !note.tags.is_empty() {
                page.push_str(&format!("\n_{}_\n", note.tags.join(", ")));
            }
            if is_material(&profile.config, &note.kind) {
                page.push_str(&format!("\n{}: {}\n", note.kind, note.state.as_str()));
            }
            push_shelves(conn, &mut page, &note.id, "\non: ")?;
            page.push('\n');
        }
        std::fs::write(directory.join("notes.md"), page)?;
        files += 1;
    }

    // Comments about no work in particular, which would otherwise be lost.
    let loose: Vec<_> = comments.iter().filter(|c| c.work_id.is_none()).collect();
    if !loose.is_empty() {
        let mut page = String::from("# Comments\n\n");
        for comment in loose {
            push_comment(&mut page, comment);
        }
        std::fs::write(directory.join("comments.md"), page)?;
        files += 1;
    }

    // The days the calendar is closed, one page: a plan read without them
    // reads as a month with holes in it (v0.96).
    let closed = crate::time_off::list(conn, &profile.id)?;
    if !closed.is_empty() {
        let mut page = String::from("# Time off\n\n");
        for span in &closed {
            if span.starts_on == span.ends_on {
                page.push_str(&format!("- {}: {}\n", span.starts_on, span.label));
            } else {
                page.push_str(&format!(
                    "- {} – {}: {}\n",
                    span.starts_on, span.ends_on, span.label
                ));
            }
        }
        std::fs::write(directory.join("time-off.md"), page)?;
        files += 1;
    }

    // The register of repeats, one page: what is spent, and how many works
    // carry each term at the moment of the export (ADR 0044).
    if let Some(page) = register_page(conn, &profile.id)? {
        std::fs::write(directory.join("register.md"), page)?;
        files += 1;
    }

    // The canon, a page per card: the facts by section with their layer,
    // status, source and time, the relations, and the free note.
    files += canon_pages(conn, &profile.id, &profile.config, directory, &mut pictures)?;

    // The conversations, a page each (format 7): what was asked and answered
    // is the person's as much as what was kept from it.
    files += super::chat::write_all(conn, &profile.id, &directory.join("chats"))?;

    // The pictures last, so that every page has said which it shows.
    files += carry_pictures(conn, &pictures, directory)?;

    // The profile itself, so the vocabulary the export speaks in is legible.
    std::fs::write(
        directory.join("profile.json"),
        serde_json::to_string_pretty(&profile.config)?,
    )?;
    files += 1;

    Ok(ExportReport {
        directory: directory.display().to_string(),
        works: works.len(),
        files,
    })
}

/// One work as a page: the front matter, every version in full, and what
/// has been said and done about it - with the work's parcel at its foot, so
/// the page kilna wrote is a page kilna reads back (format 8).
pub(super) fn work_page(
    conn: &Connection,
    profile: &profile::Profile,
    work: &work::Work,
    comments: &[comment::Comment],
    pictures: &mut BTreeSet<String>,
) -> Result<String> {
    let mut page = String::new();

    page.push_str("---\n");
    // The shape of the page, so a reader written against it can say
    // which one it understands. Bumped when a field changes meaning or
    // a section changes shape; adding a field is not a new format.
    page.push_str(&format!("format: {FORMAT}\n"));
    push_field(&mut page, "title", &work.title);
    push_field(&mut page, "kind", &work.kind);
    push_field(&mut page, "status", &work.status);
    push_field(&mut page, "created", &work.created_at);
    push_field(&mut page, "updated", &work.updated_at);
    if let Some(tier) = &work.tier_pinned {
        push_field(&mut page, "tier_pinned", tier);
        if let Some(reason) = &work.tier_pin_reason {
            push_field(&mut page, "tier_pin_reason", reason);
        }
    }
    if let Some(bookmarked) = &work.bookmarked_at {
        push_field(&mut page, "bookmarked", bookmarked);
    }
    super::yaml::value(&mut page, "stage", &work.stage.into());
    // Its number in its family and the file it is finished as (ADR 0070):
    // facts of the work a folder of its own is named and found by.
    if let Some(ordinal) = work.ordinal {
        super::yaml::value(&mut page, "number", &ordinal.into());
    }
    if let Some(file) = &work.file {
        push_field(&mut page, "finished_file", file);
    }
    for (key, value) in &work.meta {
        // As what it is: a number a number, a text of several lines a block.
        super::yaml::value(&mut page, key, value);
    }
    page.push_str("---\n\n");

    page.push_str(&format!("# {}\n", work.title));

    // Versions, newest first within each role, bodies in full.
    let versions = version::list(conn, &work.id)?;
    let mut current_role = String::new();
    for summary in &versions {
        if summary.role != current_role {
            current_role = summary.role.clone();
            page.push_str(&format!("\n## {current_role}\n"));
        }

        let Some(full) = version::get(conn, &summary.id)? else {
            continue;
        };
        // Named by revision number, not by id: the page is for a person,
        // and "from revision 3" is what the tree reads as.
        let parent = full
            .parent_version_id
            .as_deref()
            .and_then(|parent| versions.iter().find(|v| v.id == parent))
            .map(|parent| format!(" (from revision {})", parent.revision))
            .unwrap_or_default();
        // Taken from a trial of an experiment (ADR 0061): named by the
        // experiment, as the reader finds it among the pages.
        let parent = match full.trial_id.as_deref() {
            Some(trial) => match crate::lab::trial::get(conn, trial)? {
                Some(found) => match work::get(conn, &found.work_id)? {
                    Some(experiment) => {
                        format!("{parent} (from a trial of “{}”)", experiment.title)
                    }
                    None => parent,
                },
                None => parent,
            },
            None => parent,
        };
        // The body between two marks (format 8): a text may hold any
        // heading this page uses, and the marks are what tells the body
        // from the page when it is read back.
        page.push_str(&format!(
            "\n### Revision {}{}{}\n\n{}\n{}\n{BODY_END}\n",
            full.revision,
            if summary.is_current { " (current)" } else { "" },
            parent,
            body_mark(&full.id, &full.body),
            full.body
        ));
    }

    let scores = score::history(conn, &work.id)?;
    if !scores.is_empty() {
        page.push_str("\n## Scores\n\n");
        page.push_str("| Date | Total | Tier | Rater | Axes |\n|---|---|---|---|---|\n");
        for score in &scores {
            let axes = score
                .axes
                .iter()
                .map(|(key, value)| format!("{key} {value}"))
                .collect::<Vec<_>>()
                .join(", ");
            page.push_str(&format!(
                "| {} | {:.1} | {} | {} | {} |\n",
                &score.scored_at[..10.min(score.scored_at.len())],
                score.total,
                score.tier.as_deref().unwrap_or("—"),
                score.rater.as_deref().unwrap_or("—"),
                axes
            ));
        }
    }

    // The storyboard: the board as a table, then each scene's blocks in
    // full — a block is a prompt, and a prompt cut to a cell is no use.
    let scenes = crate::scene::for_work(conn, &work.id)?;
    if !scenes.is_empty() {
        page.push_str("\n## Scenes\n\n");
        // A Layer column only for a kind that names layers.
        let has_layers = !profile.config.vocabulary(&work.kind).layers.is_empty();
        page.push_str(if has_layers {
            "| # | Section | From | To | Shot | Layer | Description |\n|---|---|---|---|---|---|---|\n"
        } else {
            "| # | Section | From | To | Shot | Description |\n|---|---|---|---|---|---|\n"
        });
        for scene in &scenes {
            let layer = if has_layers {
                format!("{} | ", scene.layer.as_deref().unwrap_or("—"))
            } else {
                String::new()
            };
            page.push_str(&format!(
                "| {} | {} | {} | {} | {} | {}{} |\n",
                scene.position,
                scene.section.as_deref().unwrap_or("—"),
                scene.starts_at.map(seconds).unwrap_or_else(|| "—".into()),
                scene.ends_at.map(seconds).unwrap_or_else(|| "—".into()),
                scene.shot_type.as_deref().unwrap_or("—"),
                layer,
                scene.description.replace('\n', " ").replace('|', "\\|"),
            ));
        }
        for scene in &scenes {
            if scene.blocks.is_empty() {
                continue;
            }
            page.push_str(&format!("\n### Scene {}\n", scene.position));
            for (key, value) in &scene.blocks {
                let text = match value {
                    serde_json::Value::String(text) => text.clone(),
                    other => other.to_string(),
                };
                page.push_str(&format!("\n**{key}**\n\n{text}\n"));
            }
        }
    }

    push_cover(conn, &mut page, work)?;
    push_trials(conn, &mut page, &work.id)?;
    push_boards(conn, &mut page, work)?;

    let sources = crate::link::sources(conn, &work.id)?;
    if !sources.is_empty() {
        page.push_str("\n## Made from\n\n");
        for link in &sources {
            page.push_str(&format!(
                "- **{}** ({}, {}){}{}\n",
                link.source_title,
                link.source_kind,
                link.role,
                link.taken_revision
                    .map(|r| format!(" — taken at revision {r}"))
                    .unwrap_or_default(),
                if link.drifted {
                    " — changed since"
                } else {
                    ""
                }
            ));
        }
    }

    let releases = release::for_work(conn, &profile.id, &work.id)?;
    if !releases.is_empty() {
        page.push_str("\n## Releases\n\n");
        for entry in &releases {
            let release = &entry.release;
            // Its own hour, else the usual hour of its kind on its day
            // (v0.182): the moment it is booked for, as the calendar says it.
            let hour = entry.hour.as_ref();
            let when = match (
                hour.map(|hour| hour.time.as_str()),
                hour.map_or(release.time_zone.as_deref(), |hour| {
                    hour.time_zone.as_deref()
                }),
            ) {
                (Some(time), Some(zone)) => format!(" {time} {zone}"),
                (Some(time), None) => format!(" {time}"),
                (None, Some(zone)) => format!(" ({zone})"),
                (None, None) => String::new(),
            };
            page.push_str(&format!(
                "- **{}** — {}{}{}\n",
                release.kind,
                release
                    .released_at
                    .as_deref()
                    .or(release.scheduled_at.as_deref())
                    .unwrap_or("not scheduled"),
                when,
                release
                    .url
                    .as_deref()
                    .map(|url| format!(" — {url}"))
                    .unwrap_or_default()
            ));
        }
    }

    let notes = note::list(
        conn,
        &profile.id,
        &NoteFilter {
            work_id: Some(work.id.clone()),
            // A hero of the work is a card of the canon, with a page of
            // its own under `canon/`.
            canon: Some(false),
            ..Default::default()
        },
    )?;
    if !notes.is_empty() {
        page.push_str("\n## Notes\n\n");
        for note in &notes {
            pictures.extend(asset::linked_from(&note.body));
            page.push_str(&format!(
                "- {}",
                one_folder_down(&note.body).replace('\n', "\n  ")
            ));
            if let Some(whose) = &note.attribution {
                page.push_str(&format!(" — {whose}"));
            }
            if !note.tags.is_empty() {
                page.push_str(&format!(" _({})_", note.tags.join(", ")));
            }
            // A phrase says it was spent here (ADR 0045), and where it
            // stands (ADR 0064).
            if is_material(&profile.config, &note.kind) {
                page.push_str(&format!(" · {} {}", note.kind, note.state.as_str()));
            }
            push_shelves(conn, &mut page, &note.id, " · on ")?;
            page.push('\n');
        }
    }

    // What the audience said, archived included: an export is the whole
    // record, and "needs no reply" is a fact about a comment, not a reason
    // to lose it.
    let said: Vec<_> = comments
        .iter()
        .filter(|comment| comment.work_id.as_deref() == Some(work.id.as_str()))
        .collect();
    if !said.is_empty() {
        page.push_str("\n## Comments\n\n");
        for comment in said {
            push_comment(&mut page, comment);
        }
    }

    page.push_str(&parcel_foot(
        &super::parcel::of_work(conn, &work.id)?.without_bodies(),
    )?);

    Ok(page)
}

/// How the line before a version's body starts.
pub(super) const BODY_OPEN: &str = "<!-- kilna:body";

/// The line after a version's body.
pub(super) const BODY_END: &str = "<!-- kilna:end -->";

/// The line before a page's parcel.
pub(super) const PARCEL_OPEN: &str = "<!-- kilna:parcel";

/// The line before a version's body: whose body it is, and how many lines
/// of the page it takes. The count is what lets a body hold a line that
/// reads as the closing mark; a body somebody changed outside no longer
/// matches it and is read up to the closing mark instead.
fn body_mark(version_id: &str, body: &str) -> String {
    format!(
        "{BODY_OPEN} {version_id} lines={} -->",
        body.split('\n').count()
    )
}

/// The work's parcel as the last lines of its page, in a comment a reader of
/// the rendered page never sees: what the tables above say for a person,
/// said once more exactly. `>` is written as its escape, so nothing a person
/// typed can close the comment early.
fn parcel_foot(parcel: &super::parcel::Parcel) -> Result<String> {
    let json = serde_json::to_string(parcel)?.replace('>', "\\u003e");
    Ok(format!("\n{PARCEL_OPEN}\n{json}\n-->\n"))
}

/// One work's page by itself, as "Save as Markdown" and "Copy as Markdown"
/// hand it out: the page the workspace's export writes for it.
pub fn page_of(conn: &Connection, work_id: &str) -> Result<String> {
    let found =
        work::get(conn, work_id)?.ok_or_else(|| crate::Error::not_found("work", work_id))?;
    let profile = profile::list(conn)?
        .into_iter()
        .find(|one| one.id == found.profile_id)
        .ok_or_else(|| crate::Error::not_found("profile", found.profile_id.as_str()))?;
    let mut comments = Vec::new();
    for state in comment::STATES {
        comments.extend(comment::list(
            conn,
            &profile.id,
            &CommentFilter {
                state: Some(state.to_owned()),
                ..CommentFilter::default()
            },
        )?);
    }
    // The pictures its notes show stay behind: a page by itself has no
    // `media/` beside it, and the links say what was there.
    work_page(conn, &profile, &found, &comments, &mut BTreeSet::new())
}

/// The name one work's page is offered under.
pub fn page_name(conn: &Connection, work_id: &str) -> Result<String> {
    let found =
        work::get(conn, work_id)?.ok_or_else(|| crate::Error::not_found("work", work_id))?;
    Ok(format!("{}.md", slug(&found.title, &found.id)))
}

/// The shelves a phrase stands on, after `lead`, when it stands on any: an
/// export is the whole record, and the owner's sorting is part of it.
fn push_shelves(conn: &Connection, page: &mut String, note_id: &str, lead: &str) -> Result<()> {
    let shelves = crate::shelf::of_note(conn, note_id)?;
    if !shelves.is_empty() {
        page.push_str(&format!("{lead}{}", shelves.join(", ")));
        if lead.starts_with('\n') {
            page.push('\n');
        }
    }
    Ok(())
}

/// Whether notes of `kind` are material: spent by works, with a state.
fn is_material(config: &crate::profile::config::ProfileConfig, kind: &str) -> bool {
    config.note_kind(kind).is_some_and(|kind| kind.material)
}

/// The register as one page, strictest first; none when it is empty. The
/// counts are the moment's: they are read off the works, never stored.
fn register_page(conn: &Connection, profile_id: &str) -> Result<Option<String>> {
    use crate::register::{self, Strictness};
    let entries = register::entries(conn, profile_id)?;
    if entries.is_empty() {
        return Ok(None);
    }
    let mut page = String::from("# Register of repeats\n");
    for strictness in Strictness::ALL {
        let group: Vec<_> = entries
            .iter()
            .filter(|entry| entry.term.strictness == Some(strictness))
            .collect();
        if group.is_empty() {
            continue;
        }
        page.push_str(&format!("\n## {}\n\n", strictness.as_str()));
        for entry in group {
            let term = &entry.term;
            page.push_str(&format!("- **{}**", term.word));
            if !term.forms.is_empty() {
                page.push_str(&format!(" / {}", term.forms.join(" / ")));
            }
            page.push_str(&format!(" — {}", term.kind.as_str()));
            if let Some(topic) = &term.topic {
                page.push_str(&format!(" · {topic}"));
            }
            page.push_str(&format!(" · {} works", entry.uses));
            if let Some(note) = &term.note {
                page.push_str(&format!("\n  {}", note.replace('\n', "\n  ")));
            }
            // A meaning's works are the record itself: nothing else knows them.
            if !term.kind.is_wording() {
                let named: Vec<String> = register::uses(conn, &term.id)?
                    .into_iter()
                    .filter(|one| one.named)
                    .map(|one| one.title)
                    .collect();
                if !named.is_empty() {
                    page.push_str(&format!("\n  In: {}", named.join(", ")));
                }
            }
            page.push('\n');
        }
    }
    // A word that is not spent is in the record for how it is sung (ADR
    // 0052): the list below is the record of it.
    let sung: Vec<String> = entries
        .iter()
        .flat_map(|entry| entry.term.sung.iter())
        .map(|one| format!("- {} → {}", one.written, one.sung))
        .collect();
    if !sung.is_empty() {
        page.push_str(&format!("\n## sung\n\n{}\n", sung.join("\n")));
    }
    Ok(Some(page))
}

/// A body as a page one folder below the export's root reads it: its
/// pictures are in the root's `media/`, one step up.
fn one_folder_down(body: &str) -> String {
    body.replace(
        &format!("]({}", asset::BODY_PREFIX),
        &format!("](../{}", asset::BODY_PREFIX),
    )
}

/// Copy the pictures the pages show into the export's `media/`, and say how
/// many. A name whose file the workspace no longer has is said in the log
/// and skipped: the page still names it, as the note does.
fn carry_pictures(conn: &Connection, names: &BTreeSet<String>, directory: &Path) -> Result<usize> {
    if names.is_empty() {
        return Ok(0);
    }
    let media = crate::state::media_dir_of(conn)?;
    let target = directory.join(asset::BODY_PREFIX.trim_end_matches('/'));
    std::fs::create_dir_all(&target)?;
    let mut copied = 0;
    for name in names {
        let source = media.join(name);
        if !source.is_file() {
            crate::log::warn(
                "export",
                &format!("a note shows {name}, and the workspace has no such file"),
            );
            continue;
        }
        std::fs::copy(&source, target.join(name))?;
        copied += 1;
    }
    Ok(copied)
}

/// Write a page per card of the canon into `canon/`, and say how many.
fn canon_pages(
    conn: &Connection,
    profile_id: &str,
    config: &crate::profile::config::ProfileConfig,
    directory: &Path,
    pictures: &mut BTreeSet<String>,
) -> Result<usize> {
    let cards =
        crate::canon::view::cards(conn, profile_id, &crate::canon::view::CardFilter::default())?;
    if cards.is_empty() {
        return Ok(0);
    }
    let canon_dir = directory.join("canon");
    std::fs::create_dir_all(&canon_dir)?;
    for summary in &cards {
        let card = crate::canon::view::card(conn, &summary.id)?;
        let kind = config.card_kind(&card.card.kind);
        let title = card.card.title.clone().unwrap_or_default();
        let mut page = format!("---\nformat: {FORMAT}\n");
        push_field(&mut page, "kind", &card.card.kind);
        push_field(&mut page, "layer", card.card.layer.as_str());
        if !card.card.aliases.is_empty() {
            super::yaml::list(&mut page, "aliases", &card.card.aliases);
        }
        if let Some(work) = &card.work_title {
            push_field(&mut page, "work", work);
        }
        page.push_str(&format!("---\n\n# {title}\n\n"));
        if let Some(prompt) = &card.card.prompt {
            page.push_str(&format!("For pictures: {prompt}\n\n"));
        }
        let sections: Vec<(String, String)> = match kind {
            Some(kind) => kind
                .sections
                .iter()
                .map(|s| (s.key.clone(), s.label.as_str().to_owned()))
                .collect(),
            None => Vec::new(),
        };
        for (key, label) in &sections {
            let facts: Vec<_> = card
                .facts
                .iter()
                .filter(|f| &f.fact.section == key)
                .collect();
            let relations: Vec<_> = card
                .relations
                .iter()
                .filter(|r| r.section.as_deref() == Some(key.as_str()))
                .collect();
            if facts.is_empty() && relations.is_empty() {
                continue;
            }
            page.push_str(&format!("## {label}\n\n"));
            for read in facts {
                push_fact(&mut page, &read.fact);
            }
            for relation in relations {
                page.push_str(&format!(
                    "- {} [{}]{}\n",
                    relation.other_title.clone().unwrap_or_default(),
                    relation.link.layer.as_str(),
                    relation
                        .label
                        .as_deref()
                        .map(|label| format!(" — {label}"))
                        .unwrap_or_default()
                ));
            }
            page.push('\n');
        }
        // Facts under a section the profile no longer names are kept too.
        let orphans: Vec<_> = card
            .facts
            .iter()
            .filter(|f| !sections.iter().any(|(key, _)| key == &f.fact.section))
            .collect();
        if !orphans.is_empty() {
            page.push_str("## Other\n\n");
            for read in orphans {
                push_fact(&mut page, &read.fact);
            }
            page.push('\n');
        }
        if !card.card.body.trim().is_empty() {
            pictures.extend(asset::linked_from(&card.card.body));
            page.push_str(&format!(
                "## Note\n\n{}\n",
                one_folder_down(card.card.body.trim())
            ));
        }
        std::fs::write(
            canon_dir.join(format!("{}.md", slug(&title, &card.card.id))),
            page,
        )?;
    }
    Ok(cards.len())
}

/// One fact as a list item: the layer, the words, and what stands beside
/// them - its status, when it happened, where it came from.
/// A brick's name, or its id when it is gone.
fn brick_name(conn: &Connection, id: &str) -> Result<String> {
    Ok(crate::style_brick::get(conn, id)?.map_or_else(|| id.to_owned(), |brick| brick.name))
}

/// What a publication's cover is (ADR 0049): the idea and the scene in
/// words, what it is built from by name, the prompt as last copied - and the
/// ideas on its board with their verdicts (ADR 0050). Nothing for a work
/// whose cover holds nothing and whose board is empty.
fn push_cover(conn: &Connection, page: &mut String, work: &work::Work) -> Result<()> {
    let cover = &work.cover;
    let ideas = crate::cover::idea::for_work(conn, &work.id)?;
    if !cover.holds_anything() && ideas.is_empty() {
        return Ok(());
    }
    page.push_str("\n## Cover\n\n");
    if !cover.idea.trim().is_empty() {
        page.push_str(&format!("**Idea**\n\n{}\n\n", cover.idea.trim()));
    }
    if !cover.scene.trim().is_empty() {
        page.push_str(&format!("**Scene**\n\n{}\n\n", cover.scene.trim()));
    }
    if !cover.avoid.trim().is_empty() {
        page.push_str(&format!("**Keep out**\n\n{}\n\n", cover.avoid.trim()));
    }
    let mut built = Vec::new();
    if let Some(framing) = cover.framing {
        let layout = serde_json::to_value(framing.layout)
            .ok()
            .and_then(|value| value.as_str().map(str::to_owned))
            .unwrap_or_default();
        built.push(format!("- layout: {layout}"));
    }
    for hero in &cover.heroes {
        let name = crate::note::get(conn, &hero.card)?
            .and_then(|card| card.title)
            .unwrap_or_else(|| hero.card.clone());
        built.push(format!("- hero: {name}"));
    }
    for (place, id) in [
        ("style", cover.bricks.style.as_deref()),
        ("typography", cover.bricks.typography.as_deref()),
        ("treatment", cover.bricks.treatment.as_deref()),
        ("dressing", cover.bricks.dressing.as_deref()),
        ("background", cover.bricks.background_brick()),
    ] {
        if let Some(id) = id {
            built.push(format!("- {place}: {}", brick_name(conn, id)?));
        }
    }
    if let Some(ground) = cover.bricks.background_colour() {
        built.push(format!("- background: {}", ground.said()));
    }
    if let Some(accent) = &cover.accent {
        built.push(format!("- accent: {}", accent.said()));
    }
    if let Some(variant) = &cover.mark.variant {
        let fact = crate::canon::fact::get(conn, variant)?
            .map_or_else(|| variant.clone(), |fact| fact.body);
        built.push(format!(
            "- mark: {}",
            fact.lines().next().unwrap_or_default()
        ));
    }
    if let Some(title) = &cover.lettering.title {
        built.push(format!("- title: {title}"));
    }
    if !built.is_empty() {
        page.push_str(&built.join("\n"));
        page.push_str("\n\n");
    }
    if let Some(sent) = &cover.sent {
        page.push_str(&format!(
            "**Prompt, as copied {}**\n\n```\n{}\n```\n\n",
            sent.at,
            sent.picture.trim()
        ));
        if !sent.negative.trim().is_empty() {
            page.push_str(&format!(
                "**Negative**\n\n```\n{}\n```\n\n",
                sent.negative.trim()
            ));
        }
        if let Some(typography) = sent
            .typography
            .as_deref()
            .filter(|text| !text.trim().is_empty())
        {
            page.push_str(&format!(
                "**Lettering**\n\n```\n{}\n```\n\n",
                typography.trim()
            ));
        }
    }
    if !ideas.is_empty() {
        page.push_str("### Ideas\n\n");
        for idea in &ideas {
            let verdict = match idea.verdict {
                Some(crate::cover::idea::Verdict::Star) => " ★",
                Some(crate::cover::idea::Verdict::Rejected) => " ✗",
                None => "",
            };
            let head = [idea.headline.trim(), idea.angle.trim()]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" — ");
            let said = idea.concept.idea.trim().replace('\n', " ");
            page.push_str(&format!(
                "- {}{verdict} ({}){}\n",
                if head.is_empty() { &said } else { &head },
                idea.source.as_str(),
                if head.is_empty() || said.is_empty() {
                    String::new()
                } else {
                    format!(": {said}")
                }
            ));
        }
    }
    Ok(())
}

/// An experiment's board (ADR 0061): series by series, each trial with what
/// it moves, its text, who to listen to, what came out, its verdict, and
/// where a kept one went. Nothing for a work with no trials.
fn push_trials(conn: &Connection, page: &mut String, work_id: &str) -> Result<()> {
    let trials = crate::lab::trial::for_work(conn, work_id)?;
    if trials.is_empty() {
        return Ok(());
    }
    // Numbered in the order the page lists them, so a variation names its
    // parent by the number a reader sees.
    let number = |id: &str| {
        trials
            .iter()
            .position(|trial| trial.id == id)
            .map(|at| at + 1)
    };
    page.push_str("\n## Trials\n");
    let mut series: Option<&str> = None;
    for (index, trial) in trials.iter().enumerate() {
        if series != Some(trial.series.as_str()) {
            series = Some(trial.series.as_str());
            let name = if trial.series.is_empty() {
                "(no series)"
            } else {
                trial.series.as_str()
            };
            page.push_str(&format!("\n### {name}\n"));
        }
        let verdict = match trial.verdict {
            Some(crate::lab::Verdict::Keep) => " · kept",
            Some(crate::lab::Verdict::Drop) => " · dropped",
            None => "",
        };
        let mut head = format!("\n#### {}", index + 1);
        if !trial.angle.is_empty() {
            head.push_str(&format!(" {}", trial.angle));
        }
        head.push_str(verdict);
        if trial.run_first {
            head.push_str(" · run first");
        }
        if let Some(parent) = trial.parent_id.as_deref().and_then(number) {
            head.push_str(&format!(" (varies {parent})"));
        }
        page.push_str(&head);
        page.push_str(&format!("\n\n```\n{}\n```\n", trial.body.trim()));
        if !trial.reference.is_empty() {
            page.push_str(&format!("\nListen to: {}\n", trial.reference));
        }
        if !trial.outcome.trim().is_empty() {
            page.push_str(&format!("\n{}\n", trial.outcome.trim()));
        }
        for went in crate::lab::trial::harvest_of(conn, &trial.id)? {
            match went {
                crate::lab::trial::Harvest::Version {
                    title,
                    role,
                    revision,
                    ..
                } => page.push_str(&format!("\n→ {title}, {role} revision {revision}\n")),
                crate::lab::trial::Harvest::Brick { name, .. } => {
                    page.push_str(&format!("\n→ the dictionary: {name}\n"));
                }
            }
        }
    }
    Ok(())
}

/// The boards of a work's conception (ADR 0065): each under its name, its
/// cards topic by topic in the order they stand, each with its fields under
/// their words, where it came from and the verdict.
fn push_boards(conn: &Connection, page: &mut String, work: &work::Work) -> Result<()> {
    let views = crate::board::boards(conn, work)?;
    if views.iter().all(|view| view.cards.is_empty()) {
        return Ok(());
    }
    let config = profile::config_for(conn, &work.profile_id)?;
    for view in views.iter().filter(|view| !view.cards.is_empty()) {
        let board = config.board(&view.board);
        let name = board.map_or_else(|| view.board.clone(), |board| board.label.to_string());
        page.push_str(&format!("\n## {name}\n"));
        let mut topic: Option<&str> = None;
        for card in &view.cards {
            if topic != Some(card.topic.as_str()) {
                topic = Some(card.topic.as_str());
                if !card.topic.is_empty() {
                    page.push_str(&format!("\n### {}\n", card.topic));
                }
            }
            let verdict = match card.verdict {
                Some(crate::board::Verdict::Star) => " · ★",
                Some(crate::board::Verdict::Rejected) => " · turned down",
                None => "",
            };
            let source = match card.source {
                crate::board::Source::Own => " · own",
                crate::board::Source::Refined => " · refined",
                crate::board::Source::Ai => "",
            };
            page.push_str(&format!(
                "\n- **{}**{source}{verdict}\n",
                card.headline(board)
            ));
            let kind = board.and_then(|board| board.card(&card.kind));
            // The headline is the first field, unless the card is called by
            // the entry of the library it links to.
            let headline = usize::from(card.entry.is_none());
            let fields: Vec<(String, &String)> = match kind {
                Some(kind) => kind
                    .fields
                    .iter()
                    .skip(headline)
                    .filter_map(|field| {
                        Some((field.label.to_string(), card.fields.get(&field.key)?))
                    })
                    .collect(),
                None => card
                    .fields
                    .iter()
                    .skip(headline)
                    .map(|(key, text)| (key.clone(), text))
                    .collect(),
            };
            for (word, text) in fields {
                page.push_str(&format!("  - {word}: {}\n", text.trim().replace('\n', " ")));
            }
        }
    }
    Ok(())
}

fn push_fact(page: &mut String, fact: &crate::canon::Fact) {
    page.push_str(&format!("- [{}] {}", fact.layer.as_str(), fact.body));
    let mut beside = Vec::new();
    if fact.status != crate::canon::FactStatus::Canon {
        beside.push(fact.status.as_str().to_owned());
    }
    if let Some(reason) = &fact.retired_reason {
        beside.push(format!("because {reason}"));
    }
    if let Some(when) = &fact.when
        && let Some(words) = when.label.as_deref().or(when.sort.as_deref())
    {
        beside.push(words.to_owned());
    }
    if let Some(source) = &fact.source {
        let mut said = source.label.clone().unwrap_or_default();
        if let Some(line) = &source.line {
            said.push_str(&format!(": «{line}»"));
        }
        beside.push(said);
    }
    if !beside.is_empty() {
        page.push_str(&format!(" _({})_", beside.join("; ")));
    }
    page.push('\n');
}

// One comment as a list item: who, where, when, where it stands, the words
/// quoted, and the reply under them.
fn push_comment(page: &mut String, comment: &comment::Comment) {
    page.push_str(&format!(
        "- **{}** on {}",
        comment.author.as_deref().unwrap_or("someone"),
        comment.channel
    ));
    if let Some(day) = &comment.commented_on {
        page.push_str(&format!(", {day}"));
    }
    page.push_str(&format!(" — {}\n", comment.state));
    for line in comment.body.lines() {
        page.push_str(&format!("  > {line}\n"));
    }
    if let Some(reply) = comment.reply.as_deref().filter(|r| !r.trim().is_empty()) {
        page.push_str(&format!("\n  Reply: {}\n", reply.replace('\n', "\n  ")));
    }
    page.push('\n');
}

/// A file name from a title: readable, unique, and safe on every platform.
///
/// Non-ASCII is kept — a Cyrillic title should stay readable — but characters
/// a filesystem rejects are not. The id suffix keeps two works with the same
/// title from overwriting each other.
pub(super) fn slug(title: &str, id: &str) -> String {
    let cleaned: String = title
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\n' | '\r' | '\t' => '-',
            c if c.is_control() => '-',
            c => c,
        })
        .collect();

    let trimmed = cleaned.trim().trim_matches('.');
    let short = trimmed.chars().take(60).collect::<String>();
    let head = id.split('-').next().unwrap_or(id);

    if short.is_empty() {
        format!("untitled-{head}")
    } else {
        format!("{}-{head}", short.trim())
    }
}

/// Seconds as `m:ss`, the way the board shows them; a fraction is kept to
/// a tenth when there is one.
fn seconds(value: f64) -> String {
    let minutes = (value / 60.0).floor();
    let rest = value - minutes * 60.0;
    if (rest * 10.0).round() % 10.0 == 0.0 {
        format!("{}:{:02}", minutes as i64, rest.round() as i64)
    } else {
        format!("{}:{:04.1}", minutes as i64, rest)
    }
}

/// One field of a page's front matter, written as YAML reads it (format 9):
/// see [`super::yaml`].
pub(super) fn push_field(page: &mut String, key: &str, value: &str) {
    super::yaml::field(page, key, value);
}

/// Default directory to suggest for an export.
pub fn default_directory(documents: &Path) -> PathBuf {
    documents.join("kilna-export")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::note::NewNote;
    use crate::score::NewScore;
    use crate::work::NewWork;
    use crate::work::version::NewVersion;
    use serde_json::json;

    #[test]
    fn an_export_writes_one_file_per_work_plus_the_profile() {
        let (conn, profile_id) = fixtures::workspace();
        let dir = tempfile::tempdir().unwrap();
        work::create(
            &conn,
            &profile_id,
            NewWork {
                kind: "song".into(),
                title: "First".into(),
                ..NewWork::default()
            },
        )
        .unwrap();

        let report = to_markdown(&conn, dir.path()).unwrap();

        assert_eq!(report.works, 1);
        assert!(dir.path().join("profile.json").exists());
        let works: Vec<_> = std::fs::read_dir(dir.path().join("works"))
            .unwrap()
            .filter_map(std::result::Result::ok)
            .collect();
        assert_eq!(works.len(), 1);
    }

    /// A picture pasted into a note goes out with the export: the file in
    /// `media/`, and each page linking it from where the page stands.
    #[test]
    fn a_note_takes_its_pictures_into_the_export() {
        let (conn, profile_id, _workspace) = fixtures::workspace_on_disk();
        let media = crate::state::media_dir_of(&conn).unwrap();
        let work = fixtures::song(&conn, &profile_id, "Harbour lights");
        let loose = note::create(
            &conn,
            &profile_id,
            note::NewNote {
                body: "the board".into(),
                ..note::NewNote::default()
            },
        )
        .unwrap();
        let attached = note::create(
            &conn,
            &profile_id,
            note::NewNote {
                body: "the mix".into(),
                work_id: Some(work.id.clone()),
                ..note::NewNote::default()
            },
        )
        .unwrap();
        let picture = |note_id: &str| {
            asset::attach_bytes(
                &conn,
                &profile_id,
                &media,
                b"png",
                "pasted.png",
                asset::NewAsset {
                    note_id: Some(note_id.to_owned()),
                    kind: Some(asset::INLINE.into()),
                    ..asset::NewAsset::default()
                },
            )
            .unwrap()
        };
        let on_loose = picture(&loose.id);
        let on_work = picture(&attached.id);
        for (note, shown) in [(&loose, &on_loose), (&attached, &on_work)] {
            note::update(
                &conn,
                &note.id,
                note::NotePatch {
                    body: Some(format!("see ![]({})", asset::body_link(shown))),
                    ..note::NotePatch::default()
                },
            )
            .unwrap();
        }

        let dir = tempfile::tempdir().unwrap();
        to_markdown(&conn, dir.path()).unwrap();

        let stored = |asset: &asset::Asset| {
            PathBuf::from(&asset.path)
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        };
        for shown in [&on_loose, &on_work] {
            assert!(
                dir.path().join("media").join(stored(shown)).is_file(),
                "the picture travels with the text"
            );
        }
        let notes = std::fs::read_to_string(dir.path().join("notes.md")).unwrap();
        assert!(notes.contains(&format!("![](media/{})", stored(&on_loose))));
        let page = std::fs::read_dir(dir.path().join("works"))
            .unwrap()
            .flatten()
            .map(|entry| std::fs::read_to_string(entry.path()).unwrap())
            .find(|page| page.contains("Harbour lights"))
            .unwrap();
        assert!(
            page.contains(&format!("![](../media/{})", stored(&on_work))),
            "a page one folder down reaches up for it: {page}"
        );
    }

    #[test]
    fn a_page_carries_the_bodies_scores_and_notes() {
        let (conn, profile_id) = fixtures::workspace();
        let dir = tempfile::tempdir().unwrap();
        let work = work::create(
            &conn,
            &profile_id,
            NewWork {
                kind: "song".into(),
                title: "Harbour lights".into(),
                meta: json!({ "bpm": 96, "language": "English" })
                    .as_object()
                    .cloned(),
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
        score::create(
            &conn,
            &work.id,
            NewScore {
                axes: json!({ "hook": 8 }).as_object().cloned().unwrap(),
                version_id: None,
                note: None,
                rater: None,
            },
        )
        .unwrap();
        note::create(
            &conn,
            &profile_id,
            NewNote {
                body: "a thought".into(),
                kind: None,
                title: None,
                work_id: Some(work.id.clone()),
                tags: vec!["idea".into()],
                ..Default::default()
            },
        )
        .unwrap();

        to_markdown(&conn, dir.path()).unwrap();

        let page = std::fs::read_dir(dir.path().join("works"))
            .unwrap()
            .filter_map(std::result::Result::ok)
            .map(|entry| std::fs::read_to_string(entry.path()).unwrap())
            .next()
            .unwrap();

        // Format 9: a text bare when nothing could misread it, a number as
        // a number.
        assert!(page.contains("title: Harbour lights\n"), "{page}");
        assert!(page.contains("bpm: 96\n"), "{page}");
        // A JSON string must not arrive carrying its own quotes.
        assert!(
            page.contains("language: English\n"),
            "expected a plain value, got:\n{page}"
        );
        assert!(
            page.contains("the cranes go still"),
            "the body must be there in full"
        );
        assert!(page.contains("## Scores"));
        assert!(page.contains("a thought"));
        assert!(page.contains("idea"));
    }

    #[test]
    fn comments_go_out_with_their_work_and_the_loose_ones_on_their_own() {
        let (conn, profile_id) = fixtures::workspace();
        let work = crate::work::create(
            &conn,
            &profile_id,
            crate::work::NewWork {
                kind: "video".into(),
                title: "Harbour lights".into(),
                ..crate::work::NewWork::default()
            },
        )
        .unwrap();
        let about = comment::create_minted(
            &conn,
            &profile_id,
            comment::NewComment {
                channel: "main".into(),
                body: "loved the bridge".into(),
                author: Some("anna".into()),
                reply: Some("thank you!".into()),
                work_id: Some(work.id.clone()),
                ..Default::default()
            },
            crate::minted::Minted::fresh(),
        )
        .unwrap();
        comment::update_at(
            &conn,
            &about.id,
            comment::CommentPatch {
                state: Some(comment::ARCHIVED.into()),
                ..Default::default()
            },
            "2026-09-22T00:00:00Z",
        )
        .unwrap();
        comment::create_minted(
            &conn,
            &profile_id,
            comment::NewComment {
                channel: "main".into(),
                body: "love the channel".into(),
                ..Default::default()
            },
            crate::minted::Minted::fresh(),
        )
        .unwrap();
        let dir = tempfile::tempdir().unwrap();

        to_markdown(&conn, dir.path()).unwrap();

        let page = std::fs::read_dir(dir.path().join("works"))
            .unwrap()
            .map(|entry| std::fs::read_to_string(entry.unwrap().path()).unwrap())
            .find(|page| page.contains("Harbour lights"))
            .unwrap();
        assert!(page.contains("## Comments"));
        assert!(
            page.contains("> loved the bridge"),
            "an archived comment is still exported"
        );
        assert!(page.contains("Reply: thank you!"));
        let loose = std::fs::read_to_string(dir.path().join("comments.md")).unwrap();
        assert!(loose.contains("love the channel"));
    }

    #[test]
    fn the_closed_days_go_out_as_a_page_of_their_own() {
        let (conn, profile_id) = fixtures::workspace();
        for (from, to, label) in [
            ("2026-12-31", "2026-12-31", "New Year's Eve"),
            ("2026-10-20", "2026-10-27", "Away"),
        ] {
            crate::time_off::create_minted(
                &conn,
                &profile_id,
                crate::time_off::NewTimeOff {
                    starts_on: from.into(),
                    ends_on: to.into(),
                    label: label.into(),
                },
                crate::minted::Minted::fresh(),
            )
            .unwrap();
        }
        let dir = tempfile::tempdir().unwrap();

        to_markdown(&conn, dir.path()).unwrap();

        let page = std::fs::read_to_string(dir.path().join("time-off.md")).unwrap();
        assert_eq!(
            page,
            "# Time off\n\n- 2026-10-20 – 2026-10-27: Away\n- 2026-12-31: New Year's Eve\n"
        );
    }

    #[test]
    fn the_register_goes_out_with_its_counts_and_named_works() {
        let (conn, profile_id) = fixtures::workspace();
        let song = work::create(
            &conn,
            &profile_id,
            work::NewWork {
                kind: "song".into(),
                title: "Harbour lights".into(),
                ..work::NewWork::default()
            },
        )
        .unwrap();
        let image = crate::register::create(
            &conn,
            &profile_id,
            crate::register::NewTerm {
                word: "a light left on".into(),
                kind: Some(crate::register::TermKind::Image),
                strictness: Some(crate::register::Strictness::Ban),
                note: Some("every other song".into()),
                ..crate::register::NewTerm::default()
            },
        )
        .unwrap();
        crate::register::link(&conn, &image.id, &song.id).unwrap();
        let dir = tempfile::tempdir().unwrap();

        to_markdown(&conn, dir.path()).unwrap();

        let page = std::fs::read_to_string(dir.path().join("register.md")).unwrap();
        assert!(page.contains("## ban"), "{page}");
        assert!(
            page.contains(
                "- **a light left on** — image · 1 works\n  every other song\n  In: Harbour lights"
            ),
            "{page}"
        );
    }

    #[test]
    fn loose_notes_are_not_lost() {
        let (conn, profile_id) = fixtures::workspace();
        let dir = tempfile::tempdir().unwrap();
        note::create(
            &conn,
            &profile_id,
            NewNote {
                body: "unattached".into(),
                kind: None,
                title: Some("Stray".into()),
                work_id: None,
                tags: vec![],
                ..Default::default()
            },
        )
        .unwrap();

        to_markdown(&conn, dir.path()).unwrap();

        let notes = std::fs::read_to_string(dir.path().join("notes.md")).unwrap();
        assert!(notes.contains("unattached"));
    }

    #[test]
    fn a_title_that_is_not_a_filename_still_produces_one() {
        assert!(!slug("Who? / What: \"this\"", "abcdef12-0000").contains('/'));
        assert!(!slug("a\nb", "abcdef12-0000").contains('\n'));
        assert!(slug("", "abcdef12-0000").starts_with("untitled-"));
    }

    #[test]
    fn two_works_with_the_same_title_do_not_overwrite_each_other() {
        assert_ne!(slug("Same", "aaaaaaaa-0000"), slug("Same", "bbbbbbbb-0000"));
    }

    #[test]
    fn a_cyrillic_title_stays_readable() {
        let name = slug("Старый маяк", "abcdef12-0000");

        assert!(name.starts_with("Старый маяк-"), "got {name}");
    }

    #[test]
    fn a_page_names_its_format_and_the_new_facts() {
        let (conn, profile_id) = fixtures::workspace();
        let dir = tempfile::tempdir().unwrap();
        let created = work::create(
            &conn,
            &profile_id,
            NewWork {
                kind: "song".into(),
                title: "Traced".into(),
                ..NewWork::default()
            },
        )
        .unwrap();
        let first = version::create(
            &conn,
            &created.id,
            crate::work::version::NewVersion {
                role: "lyrics".into(),
                body: "one".into(),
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
            &created.id,
            crate::work::version::NewVersion {
                role: "lyrics".into(),
                body: "two".into(),
                label: None,
                meta: None,
                make_current: true,
                parent_version_id: Some(first.id.clone()),
                trial_id: None,
            },
        )
        .unwrap();
        score::create(
            &conn,
            &created.id,
            crate::score::NewScore {
                axes: serde_json::json!({ "hook": 7 })
                    .as_object()
                    .cloned()
                    .unwrap(),
                version_id: None,
                note: None,
                rater: Some("the producer".into()),
            },
        )
        .unwrap();
        work::pin_tier(&conn, &created.id, "clip", "already booked").unwrap();
        let planned = release::create(
            &conn,
            release::NewRelease {
                work_id: created.id.clone(),
                kind: "clip".into(),
                scheduled_at: Some("2026-10-01".into()),
                meta: None,
                scheduled_time: Some("18:30".into()),
                time_zone: Some("Europe/Lisbon".into()),
            },
        )
        .unwrap();
        assert_eq!(planned.scheduled_time.as_deref(), Some("18:30"));

        to_markdown(&conn, dir.path()).unwrap();
        let page = std::fs::read_dir(dir.path().join("works"))
            .unwrap()
            .filter_map(std::result::Result::ok)
            .map(|entry| std::fs::read_to_string(entry.path()).unwrap())
            .next()
            .unwrap();

        assert!(
            page.starts_with(&format!("---\nformat: {FORMAT}\n")),
            "{page}"
        );
        assert!(page.contains("tier_pinned: clip\n"), "{page}");
        assert!(page.contains("tier_pin_reason: already booked\n"), "{page}");
        assert!(
            page.contains("### Revision 2 (current) (from revision 1)"),
            "{page}"
        );
        assert!(
            page.contains("| Date | Total | Tier | Rater | Axes |"),
            "{page}"
        );
        assert!(page.contains("| the producer |"), "{page}");
        assert!(page.contains("2026-10-01 18:30 Europe/Lisbon"), "{page}");
    }
    /// Format 4: an experiment's page carries its trials series by series,
    /// a variation naming its parent's number and a kept one where it went;
    /// a song's version taken from a trial says so; a publication's page
    /// carries its cover in words and the ideas on its board.
    #[test]
    fn a_page_carries_the_trials_and_the_cover() {
        let (conn, profile_id) = fixtures::workspace();
        let dir = tempfile::tempdir().unwrap();
        let song = fixtures::song(&conn, &profile_id, "Harbour lights");
        let lab = fixtures::work(&conn, &profile_id, "experiment", "Breaks under guitars");
        let core = crate::actions::trial::create(
            &conn,
            crate::lab::NewTrial {
                work_id: lab.id.clone(),
                series: Some("sweep".into()),
                angle: Some("core".into()),
                body: Some("amen break, fuzz bass".into()),
                ..crate::lab::NewTrial::default()
            },
        )
        .unwrap();
        let slower = crate::actions::trial::vary(&conn, &core.id, "slower", None).unwrap();
        crate::actions::trial::judge(&conn, &slower.id, Some(crate::lab::Verdict::Keep)).unwrap();
        crate::actions::trial::harvest_into(&conn, &slower.id, &song.id, None, false).unwrap();

        let audio = fixtures::work(&conn, &profile_id, "audio", "Harbour lights (audio)");
        crate::actions::idea::add_own(&conn, &audio.id, "the harbour at dawn").unwrap();

        to_markdown(&conn, dir.path()).unwrap();
        let read = |title: &str| {
            std::fs::read_dir(dir.path().join("works"))
                .unwrap()
                .filter_map(std::result::Result::ok)
                .map(|entry| std::fs::read_to_string(entry.path()).unwrap())
                .find(|page| page.contains(&format!("# {title}\n")))
                .unwrap()
        };
        let page = read("Breaks under guitars");
        assert!(
            page.starts_with(&format!("---\nformat: {FORMAT}\n")),
            "{page}"
        );
        assert!(page.contains("## Trials"), "{page}");
        assert!(page.contains("### sweep"), "{page}");
        assert!(page.contains("#### 2 slower · kept (varies 1)"), "{page}");
        assert!(
            page.contains("→ Harbour lights, style revision 1"),
            "{page}"
        );

        let page = read("Harbour lights");
        assert!(
            page.contains("(from a trial of “Breaks under guitars”)"),
            "{page}"
        );

        let page = read("Harbour lights (audio)");
        assert!(page.contains("## Cover"), "{page}");
        assert!(page.contains("### Ideas"), "{page}");
        assert!(page.contains("the harbour at dawn (own)"), "{page}");
    }
}
