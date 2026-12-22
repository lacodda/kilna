// A console window would appear behind the app on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // `kilna --mcp` is the same build without a window: the spaces served to
    // an agent on stdin/stdout. `--workspace <dir>` points it at another
    // application directory — a test's, or a copy kept for a rehearsal.
    let args: Vec<String> = std::env::args().skip(1).collect();
    // `kilna --holders <path>` names, as JSON, the programs holding a
    // folder a move failed on (v0.264): the window asks a process of its
    // own, for the search may stop a thread mid-way (`holders.rs`).
    if let Some(at) = args.iter().position(|arg| arg == "--holders") {
        let path = args.get(at + 1).map(std::path::PathBuf::from);
        let found = path
            .map(|path| kilna_lib::holders::search(&path))
            .unwrap_or_default();
        println!(
            "{}",
            serde_json::to_string(&found).unwrap_or_else(|_| "[]".into())
        );
        std::process::exit(0);
    }
    if args.iter().any(|arg| arg == "--mcp") {
        std::process::exit(match serve_mcp(&args) {
            Ok(()) => 0,
            Err(err) => {
                // Both: the file for later, and stderr for the agent's host,
                // which shows a server's stderr when it will not start.
                kilna_lib::log::error("mcp", &err.to_string());
                eprintln!("kilna --mcp: {err}");
                1
            }
        });
    }
    // `kilna --rehome-media` moves a space's folders on disk to where its
    // profile's templates now put them (FR-04): a plan and a report unless
    // `--apply` is said; `--also <dir>` names a folder outside the media
    // folder to look into, `--space <name>` a space other than the last open.
    if args.iter().any(|arg| arg == "--rehome-media") {
        std::process::exit(match rehome(&args) {
            Ok(report) => {
                println!("{}", report.display());
                0
            }
            Err(err) => {
                eprintln!("kilna --rehome-media: {err}");
                1
            }
        });
    }
    // `kilna --import-ideas <file>` brings a bank of phrases kept as markdown
    // into a space (FR-09 9.3), and with `--documents-tagged <a,b>` marks the
    // notes carrying those tags as documents: a plan and a report unless
    // `--apply` is said; `--space <name>` a space other than the last open.
    if args.iter().any(|arg| arg == "--import-ideas") {
        std::process::exit(match import_ideas(&args) {
            Ok(report) => {
                println!("{}", report.display());
                0
            }
            Err(err) => {
                eprintln!("kilna --import-ideas: {err}");
                1
            }
        });
    }
    // `kilna --convert-notes <rules.json>` turns notes brought in from a vault
    // into what kilna keeps them as (v0.147): places into cards, banners into
    // the channel's kits, reviews into documents on their works - a plan and
    // a report unless `--apply` is said; `--remove-notes` puts the notes
    // converted in the trash.
    if args.iter().any(|arg| arg == "--convert-notes") {
        std::process::exit(match convert_notes(&args) {
            Ok(report) => {
                println!("{}", report.display());
                0
            }
            Err(err) => {
                eprintln!("kilna --convert-notes: {err}");
                1
            }
        });
    }
    // `kilna --import-songs <dir>` brings the folders of songs a previous
    // system kept (FR-10 10.1): the sections of each `info.md` and its pages
    // as notes on the work, the section `--images-heading <name>` names as
    // phrases - a plan and a report unless `--apply` is said.
    if args.iter().any(|arg| arg == "--import-songs") {
        std::process::exit(match import_songs(&args) {
            Ok(report) => {
                println!("{}", report.display());
                0
            }
            Err(err) => {
                eprintln!("kilna --import-songs: {err}");
                1
            }
        });
    }
    // `kilna --import-channel <dir>` brings a channel's folder - its README,
    // its register of repeats, its bank, its plan and its month packs - into
    // a space made from the music channel profile (v0.154, FR-20 20.5): a
    // plan and a report unless `--apply` is said.
    if args.iter().any(|arg| arg == "--import-channel") {
        std::process::exit(match import_channel(&args) {
            Ok(report) => {
                println!("{}", report.display());
                0
            }
            Err(err) => {
                eprintln!("kilna --import-channel: {err}");
                1
            }
        });
    }
    // `kilna --settle-media` settles the files a space kept as copies of its
    // own (v0.164): each copy of a work's file pointed at the same file
    // already under the media folder, or moved into the work's folder - a
    // plan and a report unless `--apply` is said.
    if args.iter().any(|arg| arg == "--settle-media") {
        std::process::exit(match settle_media(&args) {
            Ok(report) => {
                println!("{}", report.display());
                0
            }
            Err(err) => {
                eprintln!("kilna --settle-media: {err}");
                1
            }
        });
    }
    // `kilna --demo-all` makes a demo stand in the application folder (or the
    // one `--workspace` names): a space of every shipped craft with its demo,
    // wiped and made again on the next call. `kilna --seed-demo` fills one
    // space while it holds no works - `--space <name>`, or the only one.
    if args.iter().any(|arg| arg == "--demo-all") {
        std::process::exit(match demo_all(&args) {
            Ok(made) => {
                for (name, report) in made {
                    println!(
                        "{name}: {} works, {} notes, {} releases",
                        report.works, report.notes, report.releases
                    );
                }
                0
            }
            Err(err) => {
                eprintln!("kilna --demo-all: {err}");
                1
            }
        });
    }
    if args.iter().any(|arg| arg == "--seed-demo") {
        std::process::exit(match seed_demo(&args) {
            Ok((name, report)) => {
                println!(
                    "{name}: {} works, {} notes, {} releases",
                    report.works, report.notes, report.releases
                );
                0
            }
            Err(err) => {
                eprintln!("kilna --seed-demo: {err}");
                1
            }
        });
    }
    // A `space.kilna` double-clicked, or a `kilna://` link followed, arrives
    // as an argument (ADR 0077).
    let target = kilna_lib::commands::spaces::target_in(&args);
    // `--background`: started by the system at sign-in, behind the tray.
    let quiet = target.is_none() && args.iter().any(|arg| arg == "--background");
    kilna_lib::run_in(workspace_arg(&args), target, quiet)
}

/// The directory `--workspace <dir>` names, when it does.
///
/// `--workspace=<dir>` says the same in one word, for a caller that does not
/// keep arguments in the order they were given: a WebDriver hands a window
/// its arguments as a set of switches, and a flag parted from its value there
/// names nothing.
fn workspace_arg(args: &[String]) -> Option<std::path::PathBuf> {
    workspace_in(args).map(std::path::PathBuf::from)
}

fn workspace_in(args: &[String]) -> Option<&str> {
    args.iter().enumerate().find_map(|(at, arg)| {
        if arg == "--workspace" {
            args.get(at + 1).map(String::as_str)
        } else {
            arg.strip_prefix("--workspace=")
                .filter(|dir| !dir.is_empty())
        }
    })
}

/// Every value given after `flag`, one for each time it is said.
fn values_of<'a>(args: &'a [String], flag: &str) -> Vec<&'a String> {
    args.windows(2)
        .filter(|pair| pair[0] == flag)
        .map(|pair| &pair[1])
        .collect()
}

fn import_ideas(args: &[String]) -> kilna_lib::Result<std::path::PathBuf> {
    let app_dir = match workspace_arg(args) {
        Some(dir) => dir,
        None => kilna_lib::space::app_dir()?,
    };
    let file = values_of(args, "--import-ideas")
        .first()
        .map(std::path::PathBuf::from)
        .ok_or_else(|| kilna_lib::Error::refused("import.noFile"))?;
    let tagged: Vec<String> = values_of(args, "--documents-tagged")
        .into_iter()
        .flat_map(|list| list.split(',').map(|tag| tag.trim().to_owned()))
        .filter(|tag| !tag.is_empty())
        .collect();
    let space = values_of(args, "--space").first().map(|name| name.as_str());
    kilna_lib::exchange::ideas::run(
        &app_dir,
        space,
        &file,
        &tagged,
        args.iter().any(|arg| arg == "--apply"),
    )
}

fn convert_notes(args: &[String]) -> kilna_lib::Result<std::path::PathBuf> {
    let app_dir = match workspace_arg(args) {
        Some(dir) => dir,
        None => kilna_lib::space::app_dir()?,
    };
    let rules = values_of(args, "--convert-notes")
        .first()
        .map(std::path::PathBuf::from)
        .ok_or_else(|| kilna_lib::Error::refused("import.noFile"))?;
    let space = values_of(args, "--space").first().map(|name| name.as_str());
    kilna_lib::exchange::convert::run(
        &app_dir,
        space,
        &rules,
        args.iter().any(|arg| arg == "--apply"),
        args.iter().any(|arg| arg == "--remove-notes"),
    )
}

fn import_songs(args: &[String]) -> kilna_lib::Result<std::path::PathBuf> {
    let app_dir = match workspace_arg(args) {
        Some(dir) => dir,
        None => kilna_lib::space::app_dir()?,
    };
    let root = values_of(args, "--import-songs")
        .first()
        .map(std::path::PathBuf::from)
        .ok_or_else(|| kilna_lib::Error::refused("import.noFile"))?;
    let images = values_of(args, "--images-heading")
        .first()
        .map(|name| name.as_str());
    let space = values_of(args, "--space").first().map(|name| name.as_str());
    kilna_lib::exchange::songs::run(
        &app_dir,
        space,
        &root,
        images,
        args.iter().any(|arg| arg == "--apply"),
    )
}

fn import_channel(args: &[String]) -> kilna_lib::Result<std::path::PathBuf> {
    let app_dir = match workspace_arg(args) {
        Some(dir) => dir,
        None => kilna_lib::space::app_dir()?,
    };
    let dir = values_of(args, "--import-channel")
        .first()
        .map(std::path::PathBuf::from)
        .ok_or_else(|| kilna_lib::Error::refused("import.noFile"))?;
    let space = values_of(args, "--space").first().map(|name| name.as_str());
    let media = values_of(args, "--media")
        .first()
        .map(std::path::PathBuf::from);
    // Where the channel's files live (v0.164): `--root <dir>` is the media
    // folder they are named under, `--archive <list>` the list of what went
    // out before the plan, its files numbered beside it.
    let root = values_of(args, "--root")
        .first()
        .map(std::path::PathBuf::from);
    let archive = values_of(args, "--archive")
        .first()
        .map(std::path::PathBuf::from);
    kilna_lib::exchange::channel::run(
        &app_dir,
        space,
        &dir,
        media.as_deref(),
        kilna_lib::exchange::channel::Files {
            root: root.as_deref(),
            archive: archive.as_deref(),
        },
        args.iter().any(|arg| arg == "--apply"),
    )
}

fn settle_media(args: &[String]) -> kilna_lib::Result<std::path::PathBuf> {
    let app_dir = match workspace_arg(args) {
        Some(dir) => dir,
        None => kilna_lib::space::app_dir()?,
    };
    let space = values_of(args, "--space").first().map(|name| name.as_str());
    kilna_lib::exchange::settle::run(&app_dir, space, args.iter().any(|arg| arg == "--apply"))
}

fn rehome(args: &[String]) -> kilna_lib::Result<std::path::PathBuf> {
    let app_dir = match workspace_arg(args) {
        Some(dir) => dir,
        None => kilna_lib::space::app_dir()?,
    };
    let also: Vec<std::path::PathBuf> = values_of(args, "--also")
        .into_iter()
        .map(std::path::PathBuf::from)
        .collect();
    let space = values_of(args, "--space").first().map(|name| name.as_str());
    kilna_lib::exchange::rehome::run(
        &app_dir,
        space,
        args.iter().any(|arg| arg == "--apply"),
        &also,
    )
}

fn demo_all(args: &[String]) -> kilna_lib::Result<Vec<(String, kilna_lib::demo::DemoReport)>> {
    let app_dir = match workspace_arg(args) {
        Some(dir) => dir,
        None => kilna_lib::space::app_dir()?,
    };
    kilna_lib::demo::stand(&app_dir)
}

fn seed_demo(args: &[String]) -> kilna_lib::Result<(String, kilna_lib::demo::DemoReport)> {
    let app_dir = match workspace_arg(args) {
        Some(dir) => dir,
        None => kilna_lib::space::app_dir()?,
    };
    let space = values_of(args, "--space").first().map(|name| name.as_str());
    kilna_lib::demo::seed_space(&app_dir, space)
}

fn serve_mcp(args: &[String]) -> kilna_lib::Result<()> {
    let app_dir = match workspace_arg(args) {
        Some(dir) => dir,
        None => kilna_lib::space::app_dir()?,
    };
    kilna_lib::log::init(&app_dir, kilna_lib::log::MCP_FILE);
    kilna_lib::mcp::serve(&app_dir)
}

#[cfg(test)]
mod tests {
    use super::workspace_in;

    fn said(args: &[&str]) -> Vec<String> {
        args.iter().map(|arg| (*arg).to_owned()).collect()
    }

    #[test]
    fn a_workspace_is_named_in_two_words_or_in_one() {
        assert_eq!(
            workspace_in(&said(&["--mcp", "--workspace", "stand"])),
            Some("stand")
        );
        assert_eq!(
            workspace_in(&said(&["--workspace=stand", "--mcp"])),
            Some("stand")
        );
        assert_eq!(workspace_in(&said(&["--mcp"])), None);
        // A flag with nothing after it names no folder, and neither does an
        // empty one: both fall back to the application's own.
        assert_eq!(workspace_in(&said(&["--workspace"])), None);
        assert_eq!(workspace_in(&said(&["--workspace="])), None);
    }
}
