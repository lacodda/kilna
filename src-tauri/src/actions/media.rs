//! A file taken into a work (v0.156, FR-21 21.1 p.4 and 21.2 p.1): what a
//! generator saved in Downloads, or what an assistant beside kilna made,
//! moved into the work's folder under a name of the work's and given the
//! role it was taken for.
//!
//! One way in for the armed receiver of the window and for `propose_media`
//! of the assistant: the file is checked against its role, the work's folder
//! is made when it is not there yet, the file is moved - never copied over
//! another, never left half-moved across drives - and then the role says
//! what it is to the work: its finished file, its cover, a take or a cover
//! to choose from, or a file that only lies in its folder.

use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::asset::{self, NewAsset};
use crate::error::{Error, Result};
use crate::folder::{self, FolderState};
use crate::media_kind::{self, MediaKind, extension};
use crate::profile::config::ProfileConfig;
use crate::work::Work;

/// What a file is taken into a work as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
pub enum MediaRole {
    /// A take of its track, kept beside the others to choose from.
    CandidateAudio,
    /// Its track: the work's finished file where the kind's rule takes it.
    FinalAudio,
    /// A picture for its cover, set beside the cover to choose from.
    CandidateCover,
    /// Its cover.
    FinalCover,
    /// Its video: the work's finished file where the kind's rule takes it.
    Video,
    /// A file of its, lying in its folder and nothing more.
    Asset,
}

impl MediaRole {
    /// What a file of this role is; none for any.
    pub fn kind(self) -> Option<MediaKind> {
        match self {
            Self::CandidateAudio | Self::FinalAudio => Some(MediaKind::Audio),
            Self::CandidateCover | Self::FinalCover => Some(MediaKind::Image),
            Self::Video => Some(MediaKind::Video),
            Self::Asset => None,
        }
    }

    /// Whether the file at `path` may be taken as this role: read from the
    /// file where its name cannot say - an `.mp4` of sound alone is a track
    /// (v0.177).
    pub fn fits(self, path: &Path) -> bool {
        self.kind()
            .is_none_or(|kind| media_kind::of_file(path) == kind)
    }

    /// Whether a file of this name could turn out to be of this role once it
    /// is read: a track may come in a video's box. What a download still
    /// being written is looked at by, before it can be read.
    pub fn may_fit(self, name: &str) -> bool {
        match (self.kind(), media_kind::by_name(name)) {
            (None, _) => true,
            (Some(MediaKind::Audio), MediaKind::Video) => true,
            (Some(kind), named) => kind == named,
        }
    }

    /// The role a further file of the same wait is taken as: the second take
    /// of a track is a take to choose from, the second picture a cover to
    /// choose from (v0.177).
    pub fn further(self) -> Self {
        match self {
            Self::FinalAudio => Self::CandidateAudio,
            Self::FinalCover => Self::CandidateCover,
            other => other,
        }
    }

    fn word(self) -> &'static str {
        match self {
            Self::CandidateAudio => "candidate_audio",
            Self::FinalAudio => "final_audio",
            Self::CandidateCover => "candidate_cover",
            Self::FinalCover => "final_cover",
            Self::Video => "video",
            Self::Asset => "asset",
        }
    }
}

/// Where a file went and what it became.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct TakenMedia {
    /// Where the file lies now, whole.
    pub path: String,
    /// Where it lies inside the work's folder.
    pub relative: String,
    /// It is the work's finished file now.
    pub finished: bool,
    /// The picture kept as its cover or a cover to choose from.
    pub asset_id: Option<String>,
}

/// A work's title as a file name: what no system refuses, and short.
fn name_of(title: &str) -> String {
    let kept: String = title
        .chars()
        .map(|c| if folder::is_forbidden(c) { ' ' } else { c })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let kept: String = kept.chars().take(80).collect();
    let kept = kept.trim_end_matches(['.', ' ']).to_owned();
    if kept.is_empty() {
        "work".to_owned()
    } else {
        kept
    }
}

/// The name a file is given inside the work's folder, before a free one is
/// looked for: the work's own for what it is finished as and its cover,
/// a numbered take for one to choose from, its own name otherwise.
///
/// In a folder many works share (`prefix`, the kind's `files_named`) every
/// name starts with the work's: a file called anything else would lie there
/// as nobody's (v0.180).
fn named(
    role: MediaRole,
    title: &str,
    prefix: Option<&str>,
    original: &str,
    rename: bool,
) -> String {
    let ext = extension(original);
    let dotted = if ext.is_empty() {
        String::new()
    } else {
        format!(".{ext}")
    };
    if let Some(prefix) = prefix {
        let candidates = folder::CANDIDATES;
        if !rename || role == MediaRole::Asset {
            return folder::name_beside(prefix, original);
        }
        return match role {
            MediaRole::FinalAudio | MediaRole::Video | MediaRole::FinalCover | MediaRole::Asset => {
                folder::name_after(prefix, original)
            }
            MediaRole::CandidateAudio => format!("{candidates}/{prefix} (take){dotted}"),
            MediaRole::CandidateCover => format!("{candidates}/{prefix} (cover){dotted}"),
        };
    }
    if !rename {
        return original.to_owned();
    }
    match role {
        MediaRole::FinalAudio | MediaRole::Video => format!("{}{dotted}", name_of(title)),
        MediaRole::FinalCover => format!("cover{dotted}"),
        MediaRole::CandidateAudio => format!("candidates/{} - take{dotted}", name_of(title)),
        MediaRole::CandidateCover => format!("candidates/cover{dotted}"),
        MediaRole::Asset => original.to_owned(),
    }
}

/// A place in `folder` for `relative` that holds nothing yet: `take.mp3`,
/// else `take (2).mp3`, and on.
fn free(folder: &Path, relative: &str) -> (PathBuf, String) {
    let place = |relative: &str| {
        relative
            .split('/')
            .fold(folder.to_path_buf(), |path, step| path.join(step))
    };
    if !place(relative).exists() {
        return (place(relative), relative.to_owned());
    }
    let (stem, dotted) = match relative.rfind('.') {
        Some(at) if at > relative.rfind('/').map_or(0, |slash| slash + 1) => {
            (&relative[..at], &relative[at..])
        }
        _ => (relative, ""),
    };
    (2..)
        .map(|n| format!("{stem} ({n}){dotted}"))
        .find(|candidate| !place(candidate).exists())
        .map(|candidate| (place(&candidate), candidate))
        .expect("some number is free")
}

/// Move the file at `source` into the work's folder, made when it is not
/// there, under the name its role gives it: where it lies now, whole and
/// inside the folder. One that lies there already stays where it is.
fn carry_in(
    conn: &Connection,
    config: &ProfileConfig,
    work: &Work,
    source: &Path,
    name: &str,
    role: MediaRole,
    rename: bool,
) -> Result<(PathBuf, String)> {
    let place = folder::ensure(conn, config, work)?;
    let at = match (place.state, place.path.as_deref()) {
        (FolderState::Found, Some(path)) => PathBuf::from(path),
        _ => return Err(Error::refused("media.noFolder").param("title", work.title.as_str())),
    };

    let prefix = folder::named_prefix(conn, config, work);

    // A file already in the work's folder stays where it is - in a shared
    // one, when it is called after the work.
    let inside = source
        .canonicalize()
        .ok()
        .zip(at.canonicalize().ok())
        .and_then(|(file, folder)| file.strip_prefix(folder).ok().map(Path::to_path_buf))
        .filter(|_| {
            prefix
                .as_deref()
                .is_none_or(|prefix| folder::is_named_after(name, prefix))
        });
    Ok(match inside {
        Some(relative) => (
            source.to_path_buf(),
            relative.to_string_lossy().replace('\\', "/"),
        ),
        None => {
            let (path, relative) = free(
                &at,
                &named(role, &work.title, prefix.as_deref(), name, rename),
            );
            folder::move_file(source, &path).map_err(|cause| {
                Error::refused("media.moveFailed")
                    .param("name", name)
                    .param("cause", cause)
            })?;
            (path, relative)
        }
    })
}

/// Bring what a generator made for a work into its folder (v0.240): a take lies
/// where its plugin left it - in kilna's own data, as a rule - and a work is
/// finished as a file of its folder. Sound and video take the work's name, a
/// picture joins its covers to choose from, anything else keeps its own name.
///
/// Answers with the files as they lie now, pictures left out, and the first
/// that could not be moved, if there is one: a take may have cost money, so it
/// is kept even where the work can have no folder.
pub fn bring_home(
    conn: &Connection,
    media: &Path,
    work_id: &str,
    files: Vec<String>,
) -> Result<(Vec<String>, Option<String>)> {
    let mut home = Vec::new();
    let mut outside = None;
    for file in files {
        let source = Path::new(&file);
        if source.is_file() {
            let role = [
                MediaRole::CandidateCover,
                MediaRole::FinalAudio,
                MediaRole::Video,
            ]
            .into_iter()
            .find(|role| role.fits(source))
            .unwrap_or(MediaRole::Asset);
            match crate::db::unit::atomically(conn, |conn| {
                if role == MediaRole::CandidateCover {
                    return take(conn, media, work_id, source, role, true).map(|_| None);
                }
                let work = crate::work::get(conn, work_id)?
                    .ok_or_else(|| Error::not_found("work", work_id))?;
                let config = crate::profile::config_for(conn, &work.profile_id)?;
                let name = source.file_name().unwrap_or_default().to_string_lossy();
                carry_in(conn, &config, &work, source, &name, role, true)
                    .map(|(path, _)| Some(path.to_string_lossy().into_owned()))
            }) {
                Ok(moved) => {
                    home.extend(moved);
                    continue;
                }
                Err(Error::Refused(_)) => {
                    outside.get_or_insert_with(|| file.clone());
                }
                Err(cause) => return Err(cause),
            }
        }
        home.push(file);
    }
    Ok((home, outside))
}

/// Take the file at `source` into the work as `role` (v0.156). `rename`
/// gives it a name of the work's; without it the file keeps its own.
pub fn take(
    conn: &Connection,
    media: &Path,
    work_id: &str,
    source: &Path,
    role: MediaRole,
    rename: bool,
) -> Result<TakenMedia> {
    let name = source
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| {
            Error::refused("media.notAFile").param("path", source.display().to_string())
        })?
        .to_owned();
    if !source.is_file() {
        return Err(Error::refused("media.notAFile").param("path", source.display().to_string()));
    }
    if !role.fits(source) {
        return Err(Error::refused("media.wrongKind")
            .param("name", name.as_str())
            .param("role", role.word()));
    }
    let work = crate::work::get(conn, work_id)?.ok_or_else(|| Error::not_found("work", work_id))?;
    let config = crate::profile::config_for(conn, &work.profile_id)?;
    let (path, relative) = carry_in(conn, &config, &work, source, &name, role, rename)?;
    let whole = path.to_string_lossy().into_owned();

    let mut taken = TakenMedia {
        path: whole.clone(),
        relative: relative.clone(),
        finished: false,
        asset_id: None,
    };
    match role {
        // What it is finished as - where the kind's rule takes a file like
        // this, or names none. A track's rule takes its video: its audio lies
        // beside it and is not chosen over it.
        MediaRole::FinalAudio | MediaRole::Video => {
            let rule = config.vocabulary(&work.kind).file.clone();
            if rule
                .as_deref()
                .is_none_or(|rule| folder::rule_takes(rule, &relative))
            {
                super::plugin::keep_files(conn, work_id, std::slice::from_ref(&whole))?;
                taken.finished = true;
            }
        }
        MediaRole::FinalCover | MediaRole::CandidateCover => {
            let kind = if role == MediaRole::FinalCover {
                asset::COVER
            } else {
                asset::CANDIDATE
            };
            let attached = super::asset::attach(
                conn,
                media,
                &whole,
                NewAsset {
                    work_id: Some(work_id.to_owned()),
                    kind: Some(kind.to_owned()),
                    ..NewAsset::default()
                },
            )?;
            taken.asset_id = Some(attached.id);
        }
        MediaRole::CandidateAudio | MediaRole::Asset => {}
    }
    Ok(taken)
}

#[cfg(test)]
mod tests;
