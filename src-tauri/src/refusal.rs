//! kilna that cannot start says why (v1.38, ADR 0192).
//!
//! The reason worth words of its own is data a newer kilna has opened: an
//! alpha changes its shape, and the stable kilna put back over it cannot read
//! it. Nothing is changed, and the window has nothing to stand on - so it is
//! said in a message of the system's own, before there is a window.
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
    /// The data is a newer kilna's: the title, and what can be done.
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

/// Keep the words for a start that has no page to ask.
pub fn keep(app_dir: &Path, said: &RefusalWords) -> Result<()> {
    if kept(app_dir) == *said {
        return Ok(());
    }
    std::fs::write(app_dir.join(FILE), serde_json::to_string_pretty(said)?)?;
    Ok(())
}

fn kept(app_dir: &Path) -> RefusalWords {
    std::fs::read_to_string(app_dir.join(FILE))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// The title and the text for `cause`.
fn said(words: &RefusalWords, app_dir: &Path, version: &str, cause: &Error) -> (String, String) {
    let (title, text) = match cause {
        Error::SchemaTooNew { .. } => (&words.newer_title, &words.newer),
        _ => (&words.failed_title, &words.failed),
    };
    let text = text
        .replace("{version}", version)
        .replace("{path}", &app_dir.display().to_string())
        .replace("{cause}", &cause.to_string());
    (title.clone(), text)
}

/// Say why kilna `version` does not start, and wait for the answer. Called on
/// the main thread, before there is a window.
pub fn tell(app_dir: &Path, version: &str, cause: &Error) {
    let words = kept(app_dir);
    let (title, text) = said(&words, app_dir, version, cause);
    let answer = MessageDialog::new()
        .set_level(MessageLevel::Warning)
        .set_title(title)
        .set_description(text)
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
    fn data_of_a_newer_kilna_is_told_from_a_start_that_failed() {
        let dir = Path::new("data");
        let words = RefusalWords::default();
        let (title, text) = said(
            &words,
            dir,
            "1.38.0",
            &Error::SchemaTooNew {
                found: 95,
                supported: 92,
            },
        );
        assert_eq!(title, words.newer_title);
        assert!(text.contains("kilna 1.38.0") && text.contains("of data."));

        let cause = Error::refused("space.noDatabase").param("path", "harbour");
        let (title, text) = said(&words, dir, "1.38.0", &cause);
        assert_eq!(title, words.failed_title);
        assert!(text.contains("harbour") && !text.contains('{'), "{text}");
    }

    #[test]
    fn the_words_are_kept_in_the_language_of_the_page_and_english_without_one() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(kept(dir.path()), RefusalWords::default());
        let said = RefusalWords {
            close: "Zu".into(),
            ..RefusalWords::default()
        };
        keep(dir.path(), &said).unwrap();
        assert_eq!(kept(dir.path()), said);
        // Words an older kilna never had are said in English, not left out.
        std::fs::write(dir.path().join(FILE), r#"{ "close": "Zu" }"#).unwrap();
        assert_eq!(kept(dir.path()), said);
    }
}
