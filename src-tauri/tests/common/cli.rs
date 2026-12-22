//! A stand-in for Claude Code, for rehearsing a pass from the process that is
//! spawned to what is kept of its answer.
//!
//! Where the CLI is taken from is the process's own setting, so a test binary
//! that stands one in holds one test: two would race for it.

use std::path::Path;
use std::sync::Arc;

use kilna_lib::assistant::run::{self, Emission, Runs, Sink};
use kilna_lib::assistant::settings::AssistantSettings;
use kilna_lib::assistant::task::Prepared;
use rusqlite::Connection;

/// Nobody is listening: the window is not part of this.
pub struct Quiet;

impl Sink for Quiet {
    fn emit(&self, _: &Emission) {}
}

/// Put a stand-in for the CLI in `dir`: it reads the prompt to its end, then
/// prints `answer` - lines of `stream-json` - or, given none, fails.
pub fn stand_in(dir: &Path, answer: Option<&str>) {
    if let Some(answer) = answer {
        std::fs::write(dir.join("answer.jsonl"), answer).unwrap();
    }
    #[cfg(windows)]
    {
        let said = match answer {
            Some(_) => "type \"%~dp0answer.jsonl\"\r\nexit /b 0\r\n",
            None => "exit /b 1\r\n",
        };
        std::fs::write(
            dir.join("claude.cmd"),
            format!("@echo off\r\nfindstr \"^\" >nul\r\n{said}"),
        )
        .unwrap();
    }
    #[cfg(not(windows))]
    {
        use std::os::unix::fs::PermissionsExt;
        let said = match answer {
            Some(_) => "cat \"$(dirname \"$0\")/answer.jsonl\"\n",
            None => "exit 1\n",
        };
        let path = dir.join("claude");
        std::fs::write(&path, format!("#!/bin/sh\ncat >/dev/null\n{said}")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}

/// The lines of `stream-json` a CLI prints when its whole answer is `text`:
/// the session, the words as they are written, the result.
pub fn said(text: &str) -> String {
    let lines = [
        serde_json::json!({"type": "system", "subtype": "init", "session_id": "rehearsal"}),
        serde_json::json!({"type": "assistant", "message": {
            "role": "assistant", "content": [{"type": "text", "text": text}]
        }}),
        serde_json::json!({
            "type": "result", "result": text, "total_cost_usd": 0.01, "duration_ms": 5
        }),
    ];
    lines.map(|line| format!("{line}\n")).concat()
}

/// Run a prepared task as a click does, and read its answer to the end.
pub fn run_to_its_end(conn: &Connection, database: &Path, prepared: &Prepared) {
    let runs = Arc::new(Runs::new());
    let (started, stream) = run::start(
        conn,
        &AssistantSettings::default(),
        &runs,
        &prepared.chat_id,
        &prepared.prompt,
        None,
        run::Asked::Task(prepared.key.clone()),
        &prepared.attachments,
    )
    .unwrap();
    let sink: Arc<dyn Sink> = Arc::new(Quiet);
    let path = database.to_path_buf();
    run::pump(&runs, &sink, &started, &stream, move || {
        Connection::open(&path).ok()
    });
}
