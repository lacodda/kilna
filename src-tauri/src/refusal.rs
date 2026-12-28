//! kilna that cannot start says why (v1.38, ADR 0192).
//!
//! The reason worth a screen of its own is data a newer kilna has opened: an
//! alpha changes its shape, and the stable kilna put back over it cannot read
//! it. Nothing is changed, and the window shows that and nothing else (v1.40.1,
//! ADR 0309, [`crate::commands::refusal`]). Any other reason is said in a
//! message of the system's own, before there is a window.
//!
//! In the window's language: the page hands its words over while it runs
//! ([`crate::tray::set_tray_words`]), and they are kept beside the application
//! for a start that never gets as far as a page.

use std::path::Path;

use rfd::{MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

/// Where a newer kilna is taken from: the releases of both lines.
const RELEASES: &str = "https://github.com/lacodda/kilna/releases";

const FILE: &str = "refusal.json";

/// What is said when a start fails. `{version}` stands for this kilna, `{path}`
/// for the application's folder and `{cause}` for the reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(default)]
pub struct RefusalWords {
    /// The data is a newer kilna's: the title, and what can be done. Not said
    /// by this kilna, which has a screen for it, but by one from before v1.40.1
    /// put back over it, that reads this file.
    pub newer_title: String,
    pub newer: String,
    /// Any other reason.
    pub failed_title: String,
    pub failed: String,
    /// The two answers: to the page of the releases, and nothing.
    pub releases: String,
    pub close: String,
}

impl Default for RefusalWords {
    fn default() -> Self {
        Self {
            newer_title: "This data was opened by a newer kilna".into(),
            newer: "This is kilna {version}, which is older and cannot read it. Nothing was \
                    changed.\n\nInstall the newer kilna again and everything opens as it was. To \
                    stay on this one, put back the copies taken before the newer one: they are in \
                    the “backups” folder of each space and of {path}."
                .into(),
            failed_title: "kilna could not start".into(),
            failed: "{cause}\n\nThe log is in {path}.".into(),
            releases: "Open the releases".into(),
            close: "Close".into(),
        }
    }
}

/// What the last kilna that started leaves for one that cannot.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Left {
    #[serde(flatten)]
    words: RefusalWords,
    /// Its version, since v1.40.1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    version: Option<String>,
}

/// Keep the words for a start that has no page to ask, and which kilna it was
/// that had one.
pub fn keep(app_dir: &Path, said: &RefusalWords, version: &str) -> Result<()> {
    let left = Left {
        words: said.clone(),
        version: Some(version.to_owned()),
    };
    if kept(app_dir) == left {
        return Ok(());
    }
    std::fs::write(app_dir.join(FILE), serde_json::to_string_pretty(&left)?)?;
    Ok(())
}

/// The kilna that opened the data last, by its version, when it is a newer one
/// than `current`.
pub fn opened_by(app_dir: &Path, current: &str) -> Option<String> {
    kept(app_dir)
        .version
        .filter(|version| crate::releases::is_newer(version, current))
}

fn kept(app_dir: &Path) -> Left {
    std::fs::read_to_string(app_dir.join(FILE))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// The text for `cause`.
fn said(words: &RefusalWords, app_dir: &Path, cause: &Error) -> String {
    words
        .failed
        .replace("{path}", &app_dir.display().to_string())
        .replace("{cause}", &cause.to_string())
}

/// Say why kilna does not start, and wait for the answer. Called on the main
/// thread, before there is a window.
pub fn tell(app_dir: &Path, cause: &Error) {
    let words = kept(app_dir).words;
    let answer = MessageDialog::new()
        .set_level(MessageLevel::Warning)
        .set_title(&words.failed_title)
        .set_description(said(&words, app_dir, cause))
        .set_buttons(MessageButtons::OkCancelCustom(
            words.releases.clone(),
            words.close,
        ))
        .show();
    let asked = match answer {
        MessageDialogResult::Ok => true,
        MessageDialogResult::Custom(pressed) => pressed == words.releases,
        _ => false,
    };
    if asked && let Err(cause) = tauri_plugin_opener::open_url(RELEASES, None::<&str>) {
        crate::log::error("start", &format!("could not open {RELEASES}: {cause}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_start_that_failed_says_why() {
        let cause = Error::refused("space.noDatabase").param("path", "harbour");
        let text = said(&RefusalWords::default(), Path::new("data"), &cause);
        assert!(text.contains("harbour") && !text.contains('{'), "{text}");
    }

    #[test]
    fn the_words_are_kept_in_the_language_of_the_page_and_english_without_one() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(kept(dir.path()), Left::default());
        assert_eq!(opened_by(dir.path(), "1.40.0"), None);
        let said = RefusalWords {
            close: "Zu".into(),
            ..RefusalWords::default()
        };
        keep(dir.path(), &said, "2.0.0-alpha.3").unwrap();
        assert_eq!(kept(dir.path()).words, said);
        let opened = |by: &str| opened_by(dir.path(), by);
        assert_eq!(opened("1.40.0").as_deref(), Some("2.0.0-alpha.3"));
        assert_eq!(opened("2.0.0-alpha.3"), None, "it is this one");
        // A kilna from before v1.40.1 reads its words where they were.
        let text = std::fs::read_to_string(dir.path().join(FILE)).unwrap();
        let as_before: RefusalWords = serde_json::from_str(&text).unwrap();
        assert_eq!(as_before, said);
        // Words an older kilna never had are said in English, not left out.
        std::fs::write(dir.path().join(FILE), r#"{ "close": "Zu" }"#).unwrap();
        assert_eq!(kept(dir.path()).words, said);
    }
}
