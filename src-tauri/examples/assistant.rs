//! Runs one real turn through the installed Claude Code CLI.
//!
//!   cargo run --example assistant -- <path-to-kilna.db> [work title]
//!
//! Not a test: it costs money and needs a logged-in CLI. It exists to check the
//! integration by hand after changing how kilna talks to the CLI, and it goes
//! the way the window does - a streamed run, each event printed as it comes.

use std::sync::Arc;

use kilna_lib::assistant::run::{self, Emission, Runs, Sink};
use kilna_lib::assistant::{self, NewChat, cli};
use kilna_lib::work::WorkFilter;
use kilna_lib::{db, profile, work};

/// Prints what the window would be sent.
struct Printed;

impl Sink for Printed {
    fn emit(&self, emission: &Emission) {
        println!("event: {:?}", emission.event);
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let path = args.next().ok_or("usage: assistant <db> [work title]")?;
    let wanted = args.next();

    let availability = cli::probe();
    println!(
        "cli: {}",
        if availability.available {
            availability.version.unwrap_or_default()
        } else {
            availability.reason.unwrap_or_default()
        }
    );
    if !availability.available {
        return Ok(());
    }

    let conn = db::open(std::path::Path::new(&path))?;
    // The app does this on startup; a workspace opened directly needs it too,
    // or prompts shipped after the database was created are missing.
    profile::seed(&conn, profile::DEFAULT_KIND)?;
    let profile = profile::active(&conn)?.ok_or("no active profile")?;
    let profile_id = profile.id.clone();

    let works = work::list(
        &conn,
        &profile_id,
        &WorkFilter {
            search: wanted,
            ..Default::default()
        },
    )?;
    let target = works.first().ok_or("no work to talk about")?;
    println!("work: {}", target.title);

    let template = profile
        .config
        .prompts
        .first()
        .ok_or("the profile defines no prompts")?;
    println!("action: {}", template.label);

    let prompt = assistant::prompt::for_work(
        &conn,
        &target.id,
        &template.template,
        assistant::prompt::Context::default(),
    )?;
    println!("\n--- prompt ---\n{prompt}\n");

    let chat = assistant::create(
        &conn,
        &profile_id,
        NewChat {
            work_id: Some(target.id.clone()),
            title: Some(template.label.as_str().to_owned()),
            ..Default::default()
        },
    )?;

    // No working directory here: the example runs from wherever it was invoked.
    let runs = Arc::new(Runs::new());
    let chosen = assistant::settings::AssistantSettings::default();
    let (started, stream) = run::start(
        &conn,
        &chosen,
        &runs,
        &chat.id,
        &prompt,
        None,
        run::Asked::Prepared(template.key.clone()),
        &[],
    )?;
    let sink: Arc<dyn Sink> = Arc::new(Printed);
    let reopen = path.clone();
    run::pump(&runs, &sink, &started, &stream, move || {
        db::open(std::path::Path::new(&reopen)).ok()
    });

    let transcript = assistant::transcript(&conn, &chat.id)?.ok_or("the chat vanished")?;
    let reply = transcript.messages.last().ok_or("the run left no answer")?;
    println!("--- reply ---\n{}\n", reply.body);
    if let Some(cost) = reply.meta.get("cost_usd") {
        println!("cost: {cost}");
    }

    // The session id is what makes a second turn a continuation.
    let reloaded = assistant::get(&conn, &chat.id)?.ok_or("the chat vanished")?;
    println!("session: {}", reloaded.session_id.unwrap_or_default());

    Ok(())
}
