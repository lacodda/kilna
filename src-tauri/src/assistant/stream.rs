//! Reading one CLI turn as it happens.
//!
//! A run may take minutes, and a panel that waited for the whole answer would
//! show nothing until the end, so this module asks the CLI for `stream-json`
//! and turns each line it prints into an [`Event`] the panel can show while
//! the run is still going.

use std::io::{BufRead, BufReader};
use std::process::{Child, ChildStdout, Stdio};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::{Error, Result};

/// Something worth showing while a run is in flight.
///
/// Deliberately coarser than the CLI's own output: kilna shows blocks of an
/// answer and the names of tools being used, not every token. The shapes the
/// CLI prints grow over time, and everything unrecognised is ignored rather
/// than shown as noise.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Event {
    /// The CLI accepted the prompt and named the session, and the model that
    /// answers in it. Arrives first.
    Started {
        session_id: String,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model: Option<String>,
    },
    /// A block of the answer. Blocks arrive whole, in order.
    Text { body: String },
    /// The assistant is using a tool. `detail` is the most telling argument —
    /// a path for a file read, a pattern for a search — or empty when none of
    /// them is short enough to be worth a line.
    Tool { name: String, detail: String },
    /// The turn finished. Carries what the message row needs.
    Finished {
        body: String,
        #[ts(optional)]
        #[serde(skip_serializing_if = "Option::is_none")]
        cost_usd: Option<f64>,
        #[ts(optional)]
        #[serde(skip_serializing_if = "Option::is_none")]
        duration_ms: Option<u64>,
    },
    /// The turn ended badly. The CLI's own wording where there is one, and
    /// what it cost when the CLI said: an error result is priced like a
    /// finished one, and the tokens were spent all the same (v0.107).
    Failed {
        message: String,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cost_usd: Option<f64>,
    },
    /// The run was stopped by hand. Carries no words: this is not a failure,
    /// and the panel says it in the reader's language.
    Stopped,
}

/// Turn one line of `stream-json` into an event, if it says anything.
///
/// Unreadable lines are not errors: the CLI is free to print shapes this build
/// has never seen, and a run must not die because of one.
pub fn parse_line(line: &str) -> Option<Event> {
    let line = line.trim();
    if line.is_empty() {
        return None;
    }

    let value: Value = serde_json::from_str(line).ok()?;

    match value.get("type").and_then(Value::as_str)? {
        "system" if value.get("subtype").and_then(Value::as_str) == Some("init") => {
            let session_id = value.get("session_id").and_then(Value::as_str)?;
            Some(Event::Started {
                session_id: session_id.to_owned(),
                model: value
                    .get("model")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
            })
        }
        "assistant" => {
            // One assistant message may carry several blocks; the caller gets
            // the first that says something, which in practice is all there is
            // per line for text and per line for a tool call.
            let content = value.pointer("/message/content")?.as_array()?;
            content.iter().find_map(block_event)
        }
        "result" => Some(result_event(&value)),
        _ => None,
    }
}

fn block_event(block: &Value) -> Option<Event> {
    match block.get("type").and_then(Value::as_str)? {
        "text" => {
            let body = block.get("text").and_then(Value::as_str)?;
            (!body.trim().is_empty()).then(|| Event::Text {
                body: body.to_owned(),
            })
        }
        "tool_use" => {
            let name = block.get("name").and_then(Value::as_str)?;
            Some(Event::Tool {
                name: name.to_owned(),
                detail: tool_detail(block.get("input")),
            })
        }
        _ => None,
    }
}

/// The one argument worth putting next to a tool's name.
///
/// Preference order matches what a person scanning the panel wants to know:
/// which file, which pattern, which command. Long values are cut — this is a
/// caption, not a transcript.
fn tool_detail(input: Option<&Value>) -> String {
    const KEYS: [&str; 6] = ["file_path", "pattern", "command", "path", "query", "skill"];
    const LIMIT: usize = 80;

    let Some(Value::Object(input)) = input else {
        return String::new();
    };

    // An address is what a run opened (v1.36): a card's proof is held to it,
    // so it is kept whole.
    if let Some(url) = input.get("url").and_then(Value::as_str) {
        return url.trim().to_owned();
    }

    let Some(raw) = KEYS
        .iter()
        .find_map(|key| input.get(*key).and_then(Value::as_str))
    else {
        return String::new();
    };

    let detail: String = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if detail.chars().count() <= LIMIT {
        return detail;
    }

    let cut: String = detail.chars().take(LIMIT).collect();
    format!("{cut}…")
}

fn result_event(value: &Value) -> Event {
    let body = value
        .get("result")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();

    // A negative or non-finite price is no price: the column refuses it, and
    // a run must not fail at its very end over a number it only reports.
    let cost_usd = value
        .get("total_cost_usd")
        .and_then(Value::as_f64)
        .filter(|cost| cost.is_finite() && *cost >= 0.0);

    if value.get("is_error").and_then(Value::as_bool) == Some(true) {
        // The CLI puts its own diagnosis in `result`; pass it through rather
        // than replacing it with something vaguer.
        return Event::Failed {
            message: if body.trim().is_empty() {
                "Claude Code reported an error".into()
            } else {
                body
            },
            cost_usd,
        };
    }

    Event::Finished {
        body,
        cost_usd,
        duration_ms: value.get("duration_ms").and_then(Value::as_u64),
    }
}

/// What the CLI said a turn cost, from the event that ended it.
pub fn cost_of(event: &Event) -> Option<f64> {
    match event {
        Event::Finished { cost_usd, .. } | Event::Failed { cost_usd, .. } => *cost_usd,
        _ => None,
    }
}

/// The `meta` a finished turn leaves on its message row. The price is not in
/// it: that is the run's, kept on its row (v0.107).
pub fn finished_meta(duration_ms: Option<u64>) -> Map<String, Value> {
    let mut meta = Map::new();
    if let Some(duration) = duration_ms {
        meta.insert("duration_ms".into(), serde_json::json!(duration));
    }
    meta
}

/// A started CLI process whose output can be read line by line.
pub struct Stream {
    child: Child,
    lines: std::io::Lines<BufReader<ChildStdout>>,
    /// The file the method was handed over in, removed when the run is done.
    method_file: Option<std::path::PathBuf>,
    /// The methods of the space the run may reach for, removed with it.
    skills: Option<tempfile::TempDir>,
}

impl Drop for Stream {
    fn drop(&mut self) {
        if let Some(path) = self.method_file.take() {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// A way to stop a run that does not go through the reader.
///
/// Stopping and reading are separate on purpose, and this was learned the hard
/// way: with the kill living on [`Stream`], cancelling had to take the same
/// lock the reading loop holds while it waits for the next line — which is
/// exactly the whole time a run is going. Cancellation blocked until the CLI
/// finished on its own, which is the opposite of cancelling.
#[derive(Debug, Clone, Copy)]
pub struct Stopper {
    pid: u32,
}

impl Stopper {
    /// Stop the run now. Whatever it had already said stays.
    ///
    /// Killing the spawned process alone is not enough on Windows: the
    /// executable is `claude.cmd`, so what is spawned is a shell wrapper and
    /// the process doing the work is its child. Measured, not assumed — a run
    /// cancelled after two seconds went on to finish a 63-second essay. The
    /// whole tree goes instead; `taskkill /T` walks it.
    ///
    /// Elsewhere the CLI is the process itself, and killing it is the whole
    /// story.
    pub fn stop(self) {
        #[cfg(windows)]
        {
            let mut sweep = std::process::Command::new("taskkill");
            sweep.args(["/T", "/F", "/PID", &self.pid.to_string()]);

            // Without this the sweep flashes a console window of its own.
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            sweep.creation_flags(CREATE_NO_WINDOW);

            let _ = sweep.stdout(Stdio::null()).stderr(Stdio::null()).status();
        }

        #[cfg(not(windows))]
        {
            // `kill(1)` rather than a signal through libc: it saves a
            // dependency carried for one line, and the CLI there is the
            // process itself rather than a wrapper around one.
            let _ = std::process::Command::new("kill")
                .args(["-9", &self.pid.to_string()])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }
}

/// What a run that reads the web is started with (ADR 0066): the CLI's two
/// tools for the web as the only ones it has, both allowed without a
/// question nobody would be there to answer, and no MCP server - only those
/// a config names count, and none is named.
pub fn web_args() -> [&'static str; 5] {
    [
        "--tools",
        "WebSearch,WebFetch",
        "--allowedTools",
        "WebSearch,WebFetch",
        "--strict-mcp-config",
    ]
}

/// The folders the attached files live in, each once, in order of first
/// use. A file with no parent — a bare name — is skipped: it was checked to
/// exist against the process's own directory, which the CLI does not get.
pub fn folders_of(attachments: &[std::path::PathBuf]) -> Vec<std::path::PathBuf> {
    let mut folders: Vec<std::path::PathBuf> = Vec::new();
    for path in attachments {
        let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) else {
            continue;
        };
        if !folders.iter().any(|f| f == parent) {
            folders.push(parent.to_path_buf());
        }
    }
    folders
}

/// How one turn is started, everything but the prompt.
#[derive(Debug, Clone, Copy, Default)]
pub struct Launch<'a> {
    /// The conversation to continue, when there is one.
    pub session_id: Option<&'a str>,
    /// Where the CLI starts: the empty directory of ADR 0008.
    pub workdir: Option<&'a std::path::Path>,
    /// What is appended to the CLI's system prompt: the action's method (ADR
    /// 0021) and what the run may read. It goes through a file rather than an
    /// argument for the same `.cmd` reason as the prompt: a method is pages of
    /// text with newlines. The file lives in the system's temporary directory,
    /// not in `workdir` - that one is kept empty on purpose - and is removed
    /// when the stream is dropped.
    pub method: Option<&'a str>,
    /// Reference files the prompt names by path. The CLI reads only inside the
    /// directories it is given, so each file's folder is added with
    /// `--add-dir`; nothing is copied into `workdir`.
    pub attachments: &'a [std::path::PathBuf],
    /// Folders the run is given as they are: the work's own, when the person
    /// opened them to it (ADR 0074).
    pub folders: &'a [std::path::PathBuf],
    /// A run of an action that reads the web (ADR 0066): it has the two tools
    /// that search and open pages, allowed without asking, and nothing else -
    /// no file or shell tool, none of the person's MCP servers. A page is a
    /// stranger's words, and a run that read one must not be able to act on
    /// them.
    pub web: bool,
    /// The model to start with; none is what Claude Code itself is set to.
    pub model: Option<&'a str>,
    /// The folder the space's methods were written to as skills, for a chat no
    /// action opened (ADR 0202).
    pub skills: Option<&'a std::path::Path>,
}

impl Launch<'_> {
    /// The CLI's arguments for this turn, the method's file aside.
    ///
    /// Apart from starting it, so what a setting does to the command line can
    /// be read without a CLI to start.
    fn arguments(&self) -> Vec<std::ffi::OsString> {
        let mut args: Vec<std::ffi::OsString> = [
            "--print",
            "--output-format",
            "stream-json",
            // stream-json refuses to run without it.
            "--verbose",
        ]
        .map(Into::into)
        .to_vec();
        if self.web {
            args.extend(web_args().map(Into::into));
        }
        if let Some(model) = self.model {
            args.push("--model".into());
            args.push(model.into());
        }
        if let Some(skills) = self.skills {
            args.push("--plugin-dir".into());
            args.push(skills.into());
        }
        if let Some(session_id) = self.session_id {
            args.push("--resume".into());
            args.push(session_id.into());
        }
        let mut given: Vec<std::path::PathBuf> = self.folders.to_vec();
        for folder in folders_of(self.attachments) {
            if !given.contains(&folder) {
                given.push(folder);
            }
        }
        for folder in given {
            args.push("--add-dir".into());
            args.push(folder.into());
        }
        args
    }
}

impl Stream {
    /// Start a turn and return before it finishes.
    ///
    /// The prompt goes in over stdin: on Windows the executable is a `.cmd`,
    /// and Rust refuses to pass an argument containing a newline to a batch
    /// file - a deliberate guard against argument injection, and lyrics and
    /// chapters are full of newlines.
    pub fn start(prompt: &str, launch: &Launch<'_>) -> Result<Self> {
        let mut command = super::cli::command();
        command.args(launch.arguments());
        if let Some(dir) = launch.workdir {
            command.current_dir(dir);
        }

        let method_file = match launch.method {
            Some(method) => {
                let path =
                    std::env::temp_dir().join(format!("kilna-method-{}.md", uuid::Uuid::new_v4()));
                std::fs::write(&path, method).map_err(|error| {
                    Error::Assistant(format!("could not write the action's method: {error}"))
                })?;
                command.arg("--append-system-prompt-file").arg(&path);
                Some(path)
            }
            None => None,
        };

        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| match error.kind() {
                std::io::ErrorKind::NotFound => Error::Assistant(super::cli::MISSING.into()),
                _ => Error::Assistant(format!("could not run Claude Code: {error}")),
            })?;

        {
            use std::io::Write;
            let mut stdin = child
                .stdin
                .take()
                .ok_or_else(|| Error::Assistant("could not write to Claude Code".into()))?;
            stdin
                .write_all(prompt.as_bytes())
                .map_err(|error| Error::Assistant(format!("could not send the prompt: {error}")))?;
            // Dropping stdin closes it, which is what tells the CLI the prompt ended.
        }

        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| Error::Assistant("could not read from Claude Code".into()))?;

        Ok(Self {
            child,
            lines: BufReader::new(stdout).lines(),
            method_file,
            skills: None,
        })
    }

    /// Keep the folder of skills the run was started with for as long as it
    /// goes.
    pub fn keeping(mut self, skills: Option<tempfile::TempDir>) -> Self {
        self.skills = skills;
        self
    }

    /// The next event, or `None` when the CLI has stopped printing.
    pub fn next_event(&mut self) -> Option<Event> {
        loop {
            let line = self.lines.next()?.ok()?;
            if let Some(event) = parse_line(&line) {
                return Some(event);
            }
        }
    }

    /// A handle that can stop this run without waiting for the reader.
    pub fn stopper(&self) -> Stopper {
        Stopper {
            pid: self.child.id(),
        }
    }

    /// Reap the process so a finished run leaves nothing behind.
    pub fn wait(&mut self) {
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The word after a flag, in order, every time it stands.
    fn after_each(args: &[std::ffi::OsString], flag: &str) -> Vec<std::ffi::OsString> {
        args.windows(2)
            .filter(|pair| pair[0] == flag)
            .map(|pair| pair[1].clone())
            .collect()
    }

    /// The person's model reaches the command line, and a person who chose none
    /// leaves the CLI's own setting alone.
    #[test]
    fn a_turn_starts_with_the_chosen_model_or_says_nothing_of_one() {
        let chosen = Launch {
            model: Some("sonnet"),
            ..Launch::default()
        };
        assert_eq!(after_each(&chosen.arguments(), "--model"), ["sonnet"]);

        assert!(
            after_each(&Launch::default().arguments(), "--model").is_empty(),
            "no flag at all: the CLI's own setting stands"
        );
    }

    /// The methods of the space reach a run as a plugin of its own session.
    #[test]
    fn a_turn_is_given_the_skills_written_for_it() {
        let chosen = Launch {
            skills: Some(std::path::Path::new("temp/kilna-skills")),
            ..Launch::default()
        };
        assert_eq!(
            after_each(&chosen.arguments(), "--plugin-dir"),
            ["temp/kilna-skills"]
        );
        assert!(after_each(&Launch::default().arguments(), "--plugin-dir").is_empty());
    }

    /// The folders a run is given and those of its attachments reach it once
    /// each, and a run given neither has only its empty directory.
    #[test]
    fn a_turn_is_given_its_folders_each_once() {
        let folder = std::path::PathBuf::from("media-root/songs/tide");
        let attached = std::path::PathBuf::from("media/still.png");
        let beside = std::path::PathBuf::from("media-root/songs/tide/cover.png");
        let launch = Launch {
            folders: std::slice::from_ref(&folder),
            attachments: &[attached, beside],
            ..Launch::default()
        };

        assert_eq!(
            after_each(&launch.arguments(), "--add-dir"),
            [
                std::ffi::OsString::from("media-root/songs/tide"),
                "media".into()
            ]
        );
        assert!(after_each(&Launch::default().arguments(), "--add-dir").is_empty());
    }

    /// A run that reads the web has the CLI's two tools for it, allowed, and
    /// nothing else: no other built-in tool, and no MCP server of the
    /// person's - only a config would name one, and none is given.
    #[test]
    fn a_run_that_reads_the_web_has_the_web_and_nothing_else() {
        let args = web_args();
        let after = |flag: &str| {
            args.iter()
                .position(|arg| *arg == flag)
                .and_then(|at| args.get(at + 1))
                .copied()
        };
        assert_eq!(after("--tools"), Some("WebSearch,WebFetch"));
        assert_eq!(after("--allowedTools"), Some("WebSearch,WebFetch"));
        assert!(args.contains(&"--strict-mcp-config"));
        assert!(!args.contains(&"--mcp-config"));
    }

    // Shapes below are trimmed from real `stream-json` output (CLI 2.1.241).

    #[test]
    fn the_init_line_names_the_session_and_the_model() {
        let line = r#"{"type":"system","subtype":"init","session_id":"2f653af5","model":"claude-opus-5","tools":["Read"]}"#;

        assert_eq!(
            parse_line(line),
            Some(Event::Started {
                session_id: "2f653af5".into(),
                model: Some("claude-opus-5".into()),
            })
        );
    }

    #[test]
    fn a_text_block_becomes_a_text_event() {
        let line = r#"{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"Here is a verse."}]},"session_id":"x"}"#;

        assert_eq!(
            parse_line(line),
            Some(Event::Text {
                body: "Here is a verse.".into()
            })
        );
    }

    #[test]
    fn a_tool_call_is_named_with_its_most_telling_argument() {
        let line = r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Read","input":{"file_path":"/tmp/notes.md"}}]}}"#;

        assert_eq!(
            parse_line(line),
            Some(Event::Tool {
                name: "Read".into(),
                detail: "/tmp/notes.md".into()
            })
        );
    }

    #[test]
    fn a_tool_call_without_a_usable_argument_still_reports_its_name() {
        let line = r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Ponder","input":{"depth":3}}]}}"#;

        assert_eq!(
            parse_line(line),
            Some(Event::Tool {
                name: "Ponder".into(),
                detail: String::new()
            })
        );
    }

    #[test]
    fn a_long_detail_is_cut_rather_than_wrapped() {
        let long = "x".repeat(200);
        let block = serde_json::json!({
            "type": "assistant",
            "message": {"content": [{"type": "tool_use", "name": "Bash", "input": {"command": long}}]}
        });

        let Some(Event::Tool { detail, .. }) = parse_line(&block.to_string()) else {
            panic!("expected a tool event");
        };

        // 80 kept plus the ellipsis.
        assert_eq!(detail.chars().count(), 81);
        assert!(detail.ends_with('…'));
    }

    #[test]
    fn a_page_opened_keeps_its_whole_address() {
        let url = format!("https://example.org/{}", "a".repeat(200));
        let block = serde_json::json!({
            "type": "assistant",
            "message": {"content": [{"type": "tool_use", "name": "WebFetch",
                "input": {"url": url, "prompt": "the words"}}]}
        });
        assert_eq!(
            parse_line(&block.to_string()),
            Some(Event::Tool {
                name: "WebFetch".into(),
                detail: url
            })
        );
    }

    #[test]
    fn a_multiline_command_is_flattened_into_one_caption() {
        let block = serde_json::json!({
            "type": "assistant",
            "message": {"content": [{"type": "tool_use", "name": "Bash", "input": {"command": "git status\ngit diff"}}]}
        });

        assert_eq!(
            parse_line(&block.to_string()),
            Some(Event::Tool {
                name: "Bash".into(),
                detail: "git status git diff".into()
            })
        );
    }

    #[test]
    fn a_skill_is_told_by_its_name() {
        let line = r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Skill","input":{"skill":"kilna:score"}}]}}"#;

        assert_eq!(
            parse_line(line),
            Some(Event::Tool {
                name: "Skill".into(),
                detail: "kilna:score".into()
            })
        );
    }

    #[test]
    fn the_result_line_finishes_the_run_with_its_cost() {
        let line = r#"{"type":"result","subtype":"success","is_error":false,"result":"ping","total_cost_usd":0.39,"duration_ms":2065,"session_id":"x"}"#;

        assert_eq!(
            parse_line(line),
            Some(Event::Finished {
                body: "ping".into(),
                cost_usd: Some(0.39),
                duration_ms: Some(2065),
            })
        );
    }

    #[test]
    fn an_error_result_keeps_the_clis_own_wording() {
        let line =
            r#"{"type":"result","is_error":true,"result":"Not logged in · Please run /login"}"#;

        assert_eq!(
            parse_line(line),
            Some(Event::Failed {
                message: "Not logged in · Please run /login".into(),
                cost_usd: None,
            })
        );
    }

    /// A turn that ran out of turns still spent what it spent: the error
    /// result carries the price, and the failure keeps it (v0.107).
    #[test]
    fn an_error_result_keeps_its_cost() {
        let line = r#"{"type":"result","subtype":"error_max_turns","is_error":true,"result":"Reached the maximum number of turns","total_cost_usd":0.27}"#;

        assert_eq!(
            parse_line(line).as_ref().and_then(cost_of),
            Some(0.27),
            "the price of a failed turn is not dropped"
        );
    }

    /// A price the column could not hold is no price at all, rather than a
    /// failed write at the end of a run.
    #[test]
    fn a_negative_or_absent_price_is_none() {
        for line in [
            r#"{"type":"result","is_error":false,"result":"ok","total_cost_usd":-1}"#,
            r#"{"type":"result","is_error":false,"result":"ok"}"#,
            r#"{"type":"result","is_error":false,"result":"ok","total_cost_usd":"0.1"}"#,
        ] {
            assert_eq!(parse_line(line).as_ref().and_then(cost_of), None, "{line}");
        }
    }

    #[test]
    fn an_error_result_with_nothing_to_say_still_says_something() {
        let line = r#"{"type":"result","is_error":true,"result":""}"#;

        let Some(Event::Failed { message, .. }) = parse_line(line) else {
            panic!("expected a failure");
        };
        assert!(!message.trim().is_empty());
    }

    #[test]
    fn lines_this_build_does_not_understand_are_passed_over() {
        // The CLI prints more kinds than kilna shows, and gains new ones.
        for line in [
            r#"{"type":"rate_limit_event","rate_limit_info":{"status":"allowed"}}"#,
            r#"{"type":"user","message":{"content":[{"type":"tool_result","content":"ok"}]}}"#,
            r#"{"type":"brand_new_shape","payload":{"nested":true}}"#,
            "not json at all",
            "",
            "   ",
        ] {
            assert_eq!(parse_line(line), None, "`{line}` should say nothing");
        }
    }

    #[test]
    fn an_empty_text_block_is_not_shown() {
        let line = r#"{"type":"assistant","message":{"content":[{"type":"text","text":"  "}]}}"#;

        assert_eq!(parse_line(line), None);
    }

    #[test]
    fn a_finished_turn_without_a_duration_leaves_no_empty_fields() {
        let meta = finished_meta(None);

        assert!(meta.is_empty(), "absent numbers must not be stored as null");
    }

    /// The answer keeps how long it took; its price is the run's, on the run's
    /// row, and a second copy here is what v0.107 took away.
    #[test]
    fn a_finished_turn_records_its_duration_and_not_its_price() {
        let meta = finished_meta(Some(2756));

        assert_eq!(meta["duration_ms"], serde_json::json!(2756));
        assert!(meta.get("cost_usd").is_none(), "{meta:?}");
    }
}
