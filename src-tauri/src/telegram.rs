//! What kilna keeps for its Telegram bot, and what it has to tell through it
//! (ADR 0303). The bot itself is a crate that knows nothing of kilna
//! ([`kilna_bot`], ADR 0300); its thread and the window's commands are in
//! [`crate::commands::telegram`].
//!
//! Three files beside the application's database, all of this machine alone:
//! `telegram-token`, the secret and the folder it is good in; `telegram.json`, what goes to
//! the phone; and the bot's own `telegram.db`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use kilna_bot::token::Token;
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::notices::Source;

pub mod arrival;
pub mod ask;
pub mod feed;
pub mod proposal;
pub mod reply;
pub mod words;

const TOKEN_FILE: &str = "telegram-token";
const SETTINGS_FILE: &str = "telegram.json";

fn token_file(app_dir: &Path) -> PathBuf {
    app_dir.join(TOKEN_FILE)
}

/// The folder a token is good in. A copy of kilna's data - to try something
/// out on, to look into elsewhere - would otherwise bring up a second bot of
/// the same token, and the two would take each other's messages. What stands
/// beside its program is carried about whole, and its token goes with it.
fn place(app_dir: &Path) -> String {
    if crate::space::portable_dir().is_some() {
        return String::from("portable");
    }
    std::fs::canonicalize(app_dir)
        .unwrap_or_else(|_| app_dir.to_path_buf())
        .display()
        .to_string()
}

/// The token of the bot, when there is one for this folder. A file that holds
/// none is as good as no file: what it does hold is said to nobody.
pub fn token(app_dir: &Path) -> Option<Token> {
    let text = std::fs::read_to_string(token_file(app_dir)).ok()?;
    let (token, kept_in) = text.split_once('\n')?;
    (kept_in == place(app_dir)).then(|| Token::parse(token))?
}

/// Keep a token in the place of the one before it, or keep none.
pub fn set_token(app_dir: &Path, token: Option<&Token>) -> Result<()> {
    let file = token_file(app_dir);
    let Some(token) = token else {
        return match std::fs::remove_file(file) {
            Err(cause) if cause.kind() != std::io::ErrorKind::NotFound => Err(cause.into()),
            _ => Ok(()),
        };
    };
    std::fs::create_dir_all(app_dir)?;
    // Written aside and put in its place: one cut off half way is no token.
    let aside = app_dir.join(format!("{TOKEN_FILE}.new"));
    write_own(&aside, &format!("{}\n{}", token.expose(), place(app_dir)))?;
    std::fs::rename(&aside, &file)?;
    Ok(())
}

/// A file only the person's own account reads, where the system tells accounts
/// apart by the file; on Windows the folder does.
fn write_own(file: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;

    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(file)?.write_all(text.as_bytes())
}

/// What goes to the phone, and nothing of what the bell shows: the two are
/// chosen apart.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Kept {
    /// By source, only where the person chose otherwise than kilna would: a
    /// source of a later version then comes with a choice of its own.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    notices: BTreeMap<String, bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    went_out: Option<bool>,
    /// The space that what is sent from the phone goes to, by its id.
    #[serde(skip_serializing_if = "Option::is_none")]
    space: Option<String>,
}

impl Kept {
    fn write(&self, app_dir: &Path) -> Result<()> {
        std::fs::create_dir_all(app_dir)?;
        std::fs::write(
            app_dir.join(SETTINGS_FILE),
            serde_json::to_string_pretty(self)?,
        )?;
        Ok(())
    }
}

/// The space chosen for what is sent from the phone; none until one is.
pub fn space(app_dir: &Path) -> Option<String> {
    kept(app_dir).space
}

pub fn set_space(app_dir: &Path, space: Option<&str>) -> Result<()> {
    Kept {
        space: space.map(str::to_owned),
        ..kept(app_dir)
    }
    .write(app_dir)
}

fn kept(app_dir: &Path) -> Kept {
    std::fs::read_to_string(app_dir.join(SETTINGS_FILE))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// What goes to the phone, as the settings show it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct TelegramSources {
    /// The sources of the bell whose notices are sent.
    pub notices: BTreeSet<Source>,
    /// A release that went out by itself is told of.
    pub went_out: bool,
}

/// Whether a source goes to the phone until the person says otherwise: what
/// waits for them or went wrong does. What is only good to know is read at the
/// desk, and a phone that buzzes for it is soon switched off.
fn is_sent_unasked(source: Source) -> bool {
    match source {
        Source::Comments
        | Source::Questions
        | Source::Proposals
        | Source::Canon
        | Source::Cloud
        | Source::Copies
        | Source::Releases
        | Source::Budget
        | Source::History
        | Source::Builds => true,
        Source::Drafts
        | Source::Packs
        | Source::Updates
        | Source::Methods
        | Source::Playlists
        | Source::Numbers => false,
    }
}

pub fn sources(app_dir: &Path) -> TelegramSources {
    let kept = kept(app_dir);
    TelegramSources {
        notices: Source::ALL
            .into_iter()
            .filter(|source| {
                kept.notices
                    .get(source.as_str())
                    .copied()
                    .unwrap_or_else(|| is_sent_unasked(*source))
            })
            .collect(),
        went_out: kept.went_out.unwrap_or(true),
    }
}

pub fn set_sources(app_dir: &Path, wanted: &TelegramSources) -> Result<()> {
    let mut kept = kept(app_dir);
    for source in Source::ALL {
        let on = wanted.notices.contains(&source);
        if on == is_sent_unasked(source) {
            kept.notices.remove(source.as_str());
        } else {
            kept.notices.insert(source.as_str().to_owned(), on);
        }
    }
    kept.went_out = (!wanted.went_out).then_some(false);
    kept.write(app_dir)
}

impl From<kilna_bot::Error> for Error {
    fn from(cause: kilna_bot::Error) -> Self {
        use kilna_bot::Error as Bot;

        match cause {
            Bot::Database(cause) => cause.into(),
            Bot::Io(cause) => cause.into(),
            Bot::Kept(cause) => cause.into(),
            Bot::Newer { .. } => Self::refused("telegram.newer"),
            other => Self::refused("telegram.failed").param("cause", other.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOKEN: &str = "123456789:AAExample_made-up-secret-0123456789";

    #[test]
    fn the_token_is_in_its_own_file_and_goes_with_it() {
        let dir = tempfile::tempdir().unwrap();
        assert!(token(dir.path()).is_none());
        let made_up = Token::parse(TOKEN).unwrap();
        set_token(dir.path(), Some(&made_up)).unwrap();
        assert_eq!(token(dir.path()).unwrap().expose(), TOKEN);
        set_sources(dir.path(), &sources(dir.path())).unwrap();
        let holding: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| std::fs::read_to_string(path).unwrap().contains("AAExample"))
            .collect();
        assert_eq!(holding, [dir.path().join(TOKEN_FILE)]);

        set_token(dir.path(), None).unwrap();
        set_token(dir.path(), None).unwrap();
        assert!(token(dir.path()).is_none());
        assert!(!dir.path().join(TOKEN_FILE).exists());
    }

    #[test]
    fn a_copy_of_the_folder_has_no_token() {
        let (own, copy) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        set_token(own.path(), Token::parse(TOKEN).as_ref()).unwrap();
        std::fs::copy(token_file(own.path()), token_file(copy.path())).unwrap();
        assert!(token(copy.path()).is_none());
        assert!(token(own.path()).is_some());
    }

    #[cfg(unix)]
    #[test]
    fn nobody_else_on_the_machine_reads_the_token() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        set_token(dir.path(), Token::parse(TOKEN).as_ref()).unwrap();
        let mode = std::fs::metadata(dir.path().join(TOKEN_FILE))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o077, 0);
    }

    #[test]
    fn only_a_choice_of_the_persons_own_is_written() {
        let dir = tempfile::tempdir().unwrap();
        let mut wanted = sources(dir.path());
        assert!(wanted.went_out);
        assert!(wanted.notices.contains(&Source::Comments));
        assert!(!wanted.notices.contains(&Source::Packs));
        set_sources(dir.path(), &wanted).unwrap();
        assert_eq!(kept(dir.path()), Kept::default());
        set_space(dir.path(), Some("harbour")).unwrap();

        wanted.notices.remove(&Source::Comments);
        wanted.notices.insert(Source::Packs);
        wanted.went_out = false;
        set_sources(dir.path(), &wanted).unwrap();
        assert_eq!(sources(dir.path()), wanted);
        assert_eq!(kept(dir.path()).notices.len(), 2);
        // The two are chosen on their own.
        assert_eq!(space(dir.path()).as_deref(), Some("harbour"));
        set_space(dir.path(), None).unwrap();
        assert_eq!(space(dir.path()), None);
        assert_eq!(sources(dir.path()), wanted);
    }
}
