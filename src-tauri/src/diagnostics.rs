//! What to send when something went wrong (v0.162): the version, the system,
//! the assistant's CLI and the last errors of the log - as one text to paste
//! into an issue.
//!
//! No telemetry: nothing here leaves the machine by itself. The text goes to
//! the clipboard on a press. A path in a log line that names the person's home
//! is written `~`, so a pasted report does not carry their user name.

use std::path::Path;

use serde::Serialize;

/// How many of the log's last errors a report carries.
const ERRORS: usize = 20;
/// How much of the end of the log is read for them.
const TAIL_BYTES: u64 = 256 * 1024;

/// What a report says about this machine and this kilna.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct Diagnostics {
    pub version: String,
    pub os: String,
    pub arch: String,
    /// The WebView the window is drawn by.
    pub webview: Option<String>,
    /// The assistant's CLI, as it answered `--version`.
    pub cli: Option<String>,
    /// The log's last errors, oldest first, the home written `~`.
    pub errors: Vec<String>,
}

/// A line with the person's home written `~`, however its slashes run.
pub fn redact(line: &str, home: Option<&Path>) -> String {
    let Some(home) = home.map(|home| home.to_string_lossy().into_owned()) else {
        return line.to_owned();
    };
    if home.len() < 3 {
        return line.to_owned();
    }
    let forward = home.replace('\\', "/");
    let back = home.replace('/', "\\");
    line.replace(&back, "~").replace(&forward, "~")
}

/// The last errors of a log file, oldest first.
pub fn recent_errors(log: &Path, home: Option<&Path>) -> Vec<String> {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut file) = std::fs::File::open(log) else {
        return Vec::new();
    };
    let length = file.metadata().map(|meta| meta.len()).unwrap_or(0);
    let _ = file.seek(SeekFrom::Start(length.saturating_sub(TAIL_BYTES)));
    let mut bytes = Vec::new();
    if file.read_to_end(&mut bytes).is_err() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&bytes);
    let errors: Vec<String> = text
        .lines()
        .filter(|line| line.split(' ').nth(1) == Some("ERROR"))
        .map(|line| redact(line, home))
        .collect();
    errors[errors.len().saturating_sub(ERRORS)..].to_vec()
}

/// A report as text to paste into an issue.
pub fn text(found: &Diagnostics) -> String {
    let mut out = format!(
        "kilna {}\nSystem: {} ({})\nWebView: {}\nClaude Code: {}\n",
        found.version,
        found.os,
        found.arch,
        found.webview.as_deref().unwrap_or("unknown"),
        found.cli.as_deref().unwrap_or("not found"),
    );
    if found.errors.is_empty() {
        out.push_str("\nNo errors in the log.\n");
    } else {
        out.push_str("\nLast errors:\n```\n");
        for line in &found.errors {
            out.push_str(line);
            out.push('\n');
        }
        out.push_str("```\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_home_in_a_line_is_written_as_a_tilde_however_its_slashes_run() {
        let home = Path::new("C:\\Users\\someone");
        assert_eq!(
            redact(
                "could not open C:\\Users\\someone\\media\\a.mp4",
                Some(home)
            ),
            "could not open ~\\media\\a.mp4"
        );
        assert_eq!(
            redact("could not open C:/Users/someone/media/a.mp4", Some(home)),
            "could not open ~/media/a.mp4"
        );
        assert_eq!(redact("nothing personal", None), "nothing personal");
    }

    #[test]
    fn only_the_last_errors_of_the_log_are_taken() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("kilna.log");
        let mut text = String::new();
        for n in 0..30 {
            text.push_str(&format!(
                "2026-11-19T10:00:{n:02}.000Z ERROR trash: failed {n}\n"
            ));
            text.push_str(&format!(
                "2026-11-19T10:00:{n:02}.500Z INFO trash: fine {n}\n"
            ));
        }
        std::fs::write(&log, text).unwrap();
        let errors = recent_errors(&log, None);
        assert_eq!(errors.len(), ERRORS);
        assert!(errors[0].ends_with("failed 10"));
        assert!(errors.last().unwrap().ends_with("failed 29"));
        assert!(recent_errors(&dir.path().join("missing.log"), None).is_empty());
    }

    #[test]
    fn a_report_reads_as_text_to_paste() {
        let report = text(&Diagnostics {
            version: "0.162.0".into(),
            os: "windows".into(),
            arch: "x86_64".into(),
            webview: Some("131.0".into()),
            cli: None,
            errors: vec!["2026-11-19T10:00:00.000Z ERROR trash: failed".into()],
        });
        assert!(report.starts_with("kilna 0.162.0\n"));
        assert!(report.contains("Claude Code: not found"));
        assert!(report.contains("```\n2026-11-19T10:00:00.000Z ERROR trash: failed\n```"));
    }
}
