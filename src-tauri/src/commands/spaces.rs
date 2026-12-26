//! Spaces (v0.109, ADR 0077): the folders this machine knows, and opening
//! another in the window without a restart.
//!
//! None of this writes a space's workspace: what a space is lives in its
//! `space.kilna`, and where it is lives in the application's database - this
//! machine's record, kept off the operations log as the open profile was.

use std::path::Path;
use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::error::{Error, Result};
use crate::space::lock::Holder;
use crate::space::{self, Folder, Manifest, NewSpace, Space, SpaceLook, registry};
use crate::state::AppState;

/// The space the window has open, with what the window says about it.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct CurrentSpace {
    pub space: Space,
    /// The machine that holds it, when another does: it is open for reading.
    pub held_by: Option<Holder>,
    /// This copy of kilna keeps its data beside its executable.
    pub portable: bool,
    /// The scheme this copy's links are written in: `kilna`, or a portable
    /// copy's own (v0.203).
    pub link_scheme: String,
}

/// What a link or a double-click asked the window to open, once the space it
/// names is open: where to go in it.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct Opened {
    pub current: CurrentSpace,
    /// The screen the link names - `/works/<id>` - or none for the space alone.
    pub route: Option<String>,
}

/// What kilna was started with that the window opens once it stands: a link
/// (`kilna://...`) handed to the first start.
#[derive(Debug, Default)]
pub struct Launch(pub Mutex<Option<String>>);

fn current(state: &AppState) -> Result<CurrentSpace> {
    let id = state.space_id();
    Ok(CurrentSpace {
        space: registry::get(&state.app(), state.app_dir(), &id, Some(&id))?,
        held_by: state.held_by(),
        portable: space::portable_dir().is_some(),
        link_scheme: link_scheme(),
    })
}

/// Let the window show the files of the open space, and of the media folders
/// it keeps on this machine: granted when a space opens, because which folder
/// that is is known only then.
pub fn grant(app: &AppHandle, state: &AppState) {
    match state.media_dir() {
        Ok(media) => {
            if let Err(cause) = app.asset_protocol_scope().allow_directory(&media, true) {
                crate::log::error(
                    "assets",
                    &format!("the window may not read {}: {cause}", media.display()),
                );
            }
        }
        Err(cause) => crate::log::error("assets", &format!("no directory for files: {cause}")),
    }
    match crate::folder::roots(&state.conn()) {
        Ok(roots) => {
            for root in roots {
                super::folders::allow(app, &root);
            }
        }
        Err(cause) => crate::log::error("folder", &format!("no media folders read: {cause}")),
    }
}

/// Refuse to leave a space while something is going in it: a run, a task in
/// line for a slot, a plugin. Each would finish into the space it began in
/// while the window showed another.
pub(super) fn nothing_going(state: &AppState) -> Result<()> {
    let going = state.runs().active() + state.queue().len() + super::plugins::running_count();
    if going > 0 {
        return Err(Error::refused("space.busy").param("count", going));
    }
    Ok(())
}

/// Every space this machine knows, the trashed ones too, the newest opened
/// first.
#[tauri::command]
pub fn list_spaces(state: State<'_, AppState>) -> Result<Vec<Space>> {
    registry::list(&state.app(), state.app_dir(), Some(&state.space_id()))
}

/// The space the window has open.
#[tauri::command]
pub fn current_space(state: State<'_, AppState>) -> Result<CurrentSpace> {
    current(&state)
}

/// Make a space: a name and a kind, a colour and a mark if chosen. Made and
/// listed, not opened - opening is its own gesture. Its folder stands beside
/// kilna's other spaces, or in the `folder` the person picked (v1.40).
#[tauri::command]
pub fn create_space(
    state: State<'_, AppState>,
    space: NewSpace,
    folder: Option<String>,
) -> Result<Space> {
    let parent = folder.map(space::checked_place).transpose()?;
    space::create(&state.app(), state.app_dir(), &space, parent.as_deref())
}

/// Open another space in the window.
#[tauri::command]
pub fn open_space(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<CurrentSpace> {
    if id != state.space_id() {
        nothing_going(&state)?;
        state.switch(&id)?;
        // The copy taken as it opened goes to its cloud (v0.222).
        super::cloud_copies::nudge();
        grant(&app, &state);
    }
    current(&state)
}

/// What the person chose for their first space (v0.129).
#[derive(Debug, Clone, serde::Deserialize, ts_rs::TS)]
pub struct WelcomeChoice {
    pub name: String,
    pub kind: String,
    #[serde(default)]
    #[ts(optional)]
    pub type_id: Option<String>,
    #[serde(default)]
    pub colour: Option<String>,
    #[serde(default)]
    pub mark: Option<String>,
}

/// Shape the first space of a new machine as the person chose. A Studio stays
/// the space kilna made, renamed and restyled; anything else is a new space,
/// opened, and the one kilna made - holding nothing yet - goes. Refused for a
/// space that is not being welcomed.
#[tauri::command]
pub fn welcome_space(
    app: AppHandle,
    state: State<'_, AppState>,
    choice: WelcomeChoice,
) -> Result<CurrentSpace> {
    let switched = welcome(&state, choice)?;
    if switched {
        grant(&app, &state);
    }
    current(&state)
}

/// The welcome without the window: returns whether another space is open now.
pub(crate) fn welcome(state: &AppState, choice: WelcomeChoice) -> Result<bool> {
    let id = state.space_id();
    let db = state.app();
    let placeholder = registry::get(&db, state.app_dir(), &id, Some(&id))?;
    if !placeholder.welcome {
        return Err(Error::refused("space.notWelcomed"));
    }
    let name = choice.name.trim();
    if name.is_empty() {
        return Err(Error::refused("space.noName"));
    }
    let look = SpaceLook {
        colour: choice.colour.clone(),
        mark: choice.mark.clone(),
    };
    let same =
        choice.type_id.is_none() && placeholder.kind.as_deref() == Some(choice.kind.as_str());
    if same {
        let folder = registry::folder(&db, state.app_dir(), &id)?;
        space::rename(&folder, name)?;
        space::restyle(&folder, &look)?;
        registry::welcomed(&db, &id)?;
        return Ok(false);
    }
    let made = space::create(
        &db,
        state.app_dir(),
        &NewSpace {
            name: name.to_owned(),
            kind: choice.kind.clone(),
            colour: choice.colour,
            mark: choice.mark,
            type_id: choice.type_id,
        },
        None,
    )?;
    let old_folder = registry::folder(&db, state.app_dir(), &id)?;
    drop(db);
    nothing_going(state)?;
    state.switch(&made.id)?;
    discard_untouched(state, &id, &old_folder);
    Ok(true)
}

/// Take away the space kilna made for a first start, once another stands in
/// its place - only while it holds nothing a person wrote. A folder that will
/// not go is left in the trash rather than lost track of.
fn discard_untouched(state: &AppState, id: &str, folder: &Folder) {
    let untouched = rusqlite::Connection::open(folder.database())
        .and_then(|conn| {
            // The passport kilna made with the space (v0.141) is nothing a
            // person wrote while it holds no word and no fact.
            conn.query_row(
                "SELECT (SELECT count(*) FROM work)
                      + (SELECT count(*) FROM note
                          WHERE trim(body) <> ''
                             OR EXISTS (SELECT 1 FROM canon_fact f WHERE f.note_id = note.id))",
                [],
                |row| row.get::<_, i64>(0),
            )
        })
        .is_ok_and(|held| held == 0);
    let db = state.app();
    if untouched && std::fs::remove_dir_all(folder.path()).is_ok() {
        if let Err(cause) = registry::remove(&db, id) {
            crate::log::warn("space", &format!("the first space stays listed: {cause}"));
        }
        return;
    }
    crate::log::warn(
        "space",
        &format!(
            "the first space at {} goes to the trash, not away",
            folder.path().display()
        ),
    );
    if let Err(cause) = registry::trash(&db, id, &state.space_id()) {
        crate::log::warn(
            "space",
            &format!("the first space stays on the list: {cause}"),
        );
    }
}

/// Name a space - and, for one kilna named, stop asking.
#[tauri::command]
pub fn rename_space(state: State<'_, AppState>, id: String, name: String) -> Result<Space> {
    let app = state.app();
    let folder = registry::folder(&app, state.app_dir(), &id)?;
    space::rename(&folder, &name)?;
    registry::named(&app, &id)?;
    registry::get(&app, state.app_dir(), &id, Some(&state.space_id()))
}

/// Give a space another colour or mark.
#[tauri::command]
pub fn restyle_space(state: State<'_, AppState>, id: String, look: SpaceLook) -> Result<Space> {
    let app = state.app();
    let folder = registry::folder(&app, state.app_dir(), &id)?;
    space::restyle(&folder, &look)?;
    registry::get(&app, state.app_dir(), &id, Some(&state.space_id()))
}

/// Put a space in the trash: off the switcher, its folder untouched.
#[tauri::command]
pub fn trash_space(state: State<'_, AppState>, id: String) -> Result<()> {
    registry::trash(&state.app(), &id, &state.space_id())
}

/// Take a space back out of the trash.
#[tauri::command]
pub fn restore_space(state: State<'_, AppState>, id: String) -> Result<()> {
    registry::restore(&state.app(), &id)
}

/// Forget a space in the trash. Its folder stays on disk.
#[tauri::command]
pub fn forget_space(state: State<'_, AppState>, id: String) -> Result<()> {
    registry::forget(&state.app(), &id)
}

/// The link the first start was handed, once: the window opens it when it
/// stands.
#[tauri::command]
pub fn take_launch_target(launch: State<'_, Launch>) -> Option<String> {
    launch
        .0
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()
}

/// Open what a link or a double-click names: a `space.kilna` (or its folder),
/// or `kilna://<space>/work/<id>` - the space opened when it is not, and the
/// screen to go to in it.
#[tauri::command]
pub fn open_target(app: AppHandle, state: State<'_, AppState>, target: String) -> Result<Opened> {
    let (id, route) = match parse_link(&target) {
        Some(link) => {
            let space = registry::by_name(&state.app(), state.app_dir(), &link.space)?;
            (space.id, link.route)
        }
        None => {
            let folder = Folder::of(Path::new(target.trim()));
            let manifest = Manifest::read(folder.path())?;
            let id = registry::add(&state.app(), state.app_dir(), &manifest.id, folder.path())?;
            registry::restore(&state.app(), &id)?;
            (id, None)
        }
    };
    if id != state.space_id() {
        nothing_going(&state)?;
        state.switch(&id)?;
        // The copy taken as it opened goes to its cloud (v0.222).
        super::cloud_copies::nudge();
        grant(&app, &state);
    }
    Ok(Opened {
        current: current(&state)?,
        route,
    })
}

/// A link into kilna, read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    /// The space, by its name.
    pub space: String,
    /// Where in it, as the window's address.
    pub route: Option<String>,
}

/// The scheme kilna's links are written in.
pub const SCHEME: &str = "kilna";

/// The scheme this copy of kilna writes its links in (v0.203): `kilna`,
/// which the installer registers, or - for a portable copy on Windows - one
/// of its own the copy registers as it starts, so a link it gave opens it
/// and not the installed kilna, which does not hold its spaces. Elsewhere a
/// copy cannot register one safely yet, and writes `kilna` too.
pub fn link_scheme() -> String {
    match space::portable_dir() {
        Some(folder) if cfg!(windows) => copy_scheme(&folder),
        _ => SCHEME.to_owned(),
    }
}

/// The scheme a copy of kilna on `folder` writes its links in.
pub fn copy_scheme(folder: &Path) -> String {
    format!("{SCHEME}-{}", crate::copy_mark(folder))
}

/// Whether `scheme` is one of kilna's: `kilna`, or a copy's `kilna-copy`
/// and its mark. Schemes are read without regard to case.
fn ours(scheme: &str) -> bool {
    let scheme = scheme.to_ascii_lowercase();
    scheme == SCHEME
        || scheme
            .strip_prefix(SCHEME)
            .and_then(|rest| rest.strip_prefix("-copy"))
            .is_some_and(|mark| !mark.is_empty() && mark.chars().all(|c| c.is_ascii_hexdigit()))
}

/// A link the deep-link plugin hands the window itself: one in the scheme
/// the installer registered. A copy's own scheme is not in the plugin's
/// configuration, and its links are passed on by hand.
pub fn delivered_by_plugin(target: &str) -> bool {
    parse_link(target).is_some()
        && target
            .trim()
            .split_once("://")
            .is_some_and(|(scheme, _)| scheme.eq_ignore_ascii_case(SCHEME))
}

/// Read `kilna://<space>/work/<id>[/<tab>]` (#15). The space is its name,
/// percent-encoded as a link must carry a space or a letter beyond ASCII;
/// what follows names a work, and anything else opens the space alone.
pub fn parse_link(target: &str) -> Option<Link> {
    let (scheme, rest) = target.trim().split_once("://")?;
    if !ours(scheme) {
        return None;
    }
    let (space, path) = rest.split_once('/').unwrap_or((rest, ""));
    let space = percent_decoded(space)?;
    if space.trim().is_empty() {
        return None;
    }
    let parts: Vec<&str> = path
        .split(['?', '#'])
        .next()
        .unwrap_or_default()
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();
    let safe = |part: &str| {
        part.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    };
    let route = match parts.as_slice() {
        ["work", id] if safe(id) => Some(format!("/works/{id}")),
        ["work", id, tab] if safe(id) && safe(tab) => Some(format!("/works/{id}/{tab}")),
        _ => None,
    };
    Some(Link {
        space: space.trim().to_owned(),
        route,
    })
}

/// `%XX` turned back into the bytes it stands for, read as UTF-8; none when
/// it is not.
fn percent_decoded(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        match bytes[at] {
            b'%' => {
                let hex = text.get(at + 1..at + 3)?;
                out.push(u8::from_str_radix(hex, 16).ok()?);
                at += 3;
            }
            b'+' => {
                out.push(b' ');
                at += 1;
            }
            byte => {
                out.push(byte);
                at += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

/// What in the arguments kilna was started with names something to open: a
/// link, or a `space.kilna` (or the folder holding one).
pub fn target_in(args: &[String]) -> Option<String> {
    let mut skip = false;
    for arg in args {
        if skip {
            skip = false;
            continue;
        }
        if arg == "--workspace" {
            skip = true;
            continue;
        }
        if arg.starts_with("--") {
            continue;
        }
        if parse_link(arg).is_some() {
            return Some(arg.clone());
        }
        let path = Path::new(arg);
        let names_a_space = path
            .file_name()
            .is_some_and(|name| name == space::MANIFEST_FILE)
            || path.join(space::MANIFEST_FILE).is_file();
        if names_a_space {
            return Some(arg.clone());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choice(kind: &str, name: &str) -> WelcomeChoice {
        WelcomeChoice {
            name: name.into(),
            kind: kind.into(),
            type_id: None,
            colour: Some("#5EC486".into()),
            mark: None,
        }
    }

    #[test]
    fn a_welcomed_studio_stays_the_space_kilna_made_named_and_coloured() {
        let dir = tempfile::tempdir().unwrap();
        let state = AppState::start(dir.path(), None).unwrap();
        let id = state.space_id();
        assert!(!welcome(&state, choice("music", "Harbour Songs")).unwrap());
        let space = registry::get(&state.app(), dir.path(), &id, Some(&id)).unwrap();
        assert_eq!(space.name, "Harbour Songs");
        assert_eq!(space.colour.as_deref(), Some("#5EC486"));
        assert!(!space.welcome);
        assert_eq!(
            welcome(&state, choice("music", "Again"))
                .unwrap_err()
                .refusal()
                .map(|r| r.code),
            Some("space.notWelcomed"),
            "welcomed once"
        );
    }

    #[test]
    fn a_welcome_into_another_kind_opens_a_new_space_and_the_first_one_goes() {
        let dir = tempfile::tempdir().unwrap();
        let state = AppState::start(dir.path(), None).unwrap();
        let first = state.space_id();
        let first_folder = state.folder().path().to_path_buf();
        assert!(welcome(&state, choice("blog", "Field Notes")).unwrap());
        assert_ne!(state.space_id(), first);
        let open = registry::get(&state.app(), dir.path(), &state.space_id(), None).unwrap();
        assert_eq!(open.kind.as_deref(), Some("blog"));
        assert!(!open.welcome);
        assert!(!first_folder.exists(), "the untouched first space is gone");
        let listed = registry::list(&state.app(), dir.path(), None).unwrap();
        assert_eq!(listed.len(), 1, "{listed:?}");
    }

    #[test]
    fn a_link_names_a_space_and_a_work_in_it() {
        assert_eq!(
            parse_link("kilna://Night%20Shift/work/abc-123"),
            Some(Link {
                space: "Night Shift".into(),
                route: Some("/works/abc-123".into()),
            })
        );
        assert_eq!(
            parse_link("kilna://%D0%91%D0%BB%D0%BE%D0%B3/work/w1/score"),
            Some(Link {
                space: "Блог".into(),
                route: Some("/works/w1/score".into()),
            })
        );
        assert_eq!(
            parse_link("kilna://Studio"),
            Some(Link {
                space: "Studio".into(),
                route: None,
            })
        );
        assert_eq!(
            parse_link("kilna://Studio/work/w1?from=mail")
                .unwrap()
                .route
                .as_deref(),
            Some("/works/w1")
        );
    }

    #[test]
    fn what_is_not_a_link_into_kilna_is_not_read_as_one() {
        for target in [
            "https://example.com/work/1",
            "kilna:/Studio",
            "kilna://",
            "kilna://%ZZ/work/1",
            "C:/spaces/blog/space.kilna",
        ] {
            assert_eq!(parse_link(target), None, "{target}");
        }
        assert_eq!(
            parse_link("kilna://Studio/work/../../etc").unwrap().route,
            None,
            "a path that would step out is no route"
        );
        assert_eq!(parse_link("kilna://Studio/work/a%2Fb").unwrap().route, None);
    }

    /// 8108 (v0.203): a portable copy's links are in a scheme of its own,
    /// which it reads as kilna's - and which the deep-link plugin does not
    /// deliver, so the copy passes them on itself.
    #[test]
    fn a_copy_s_links_are_in_a_scheme_of_its_own_and_read_as_kilna_s() {
        let folder = tempfile::tempdir().unwrap();
        let scheme = copy_scheme(folder.path());
        assert_eq!(
            scheme,
            copy_scheme(folder.path()),
            "the same at every start"
        );
        let other = tempfile::tempdir().unwrap();
        assert_ne!(scheme, copy_scheme(other.path()), "a folder of its own");
        assert!(
            scheme.starts_with("kilna-copy")
                && scheme
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
            "a scheme a URL can carry: {scheme}"
        );
        assert!(
            crate::instance_identifier("com.lacodda.kilna", folder.path())
                .ends_with(scheme.trim_start_matches("kilna-")),
            "the copy's identifier and scheme carry the same mark"
        );

        let link = format!("{scheme}://Night%20Shift/work/abc-123");
        assert_eq!(
            parse_link(&link),
            parse_link("kilna://Night%20Shift/work/abc-123")
        );
        assert_eq!(
            parse_link(&format!(
                "{}://Night%20Shift/work/abc-123",
                scheme.to_uppercase()
            )),
            parse_link(&link),
            "a scheme is read without regard to case"
        );
        assert!(!delivered_by_plugin(&link), "the copy passes it on itself");
        assert!(delivered_by_plugin("kilna://Studio/work/w1"));
        assert!(!delivered_by_plugin("C:/spaces/blog/space.kilna"));
        for foreign in [
            "kilnax://Studio/work/w1",
            "kilna-copy://Studio/work/w1",
            "kilna-copyzz12://Studio/work/w1",
            "kilna-other://Studio/work/w1",
        ] {
            assert_eq!(parse_link(foreign), None, "{foreign}");
        }
        assert_eq!(
            target_in(std::slice::from_ref(&link)),
            Some(link),
            "a start on a copy's link opens it"
        );
    }

    #[test]
    fn the_arguments_name_a_link_or_a_space_file() {
        let args = |list: &[&str]| list.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert_eq!(
            target_in(&args(&["--workspace", "D:/copy", "kilna://Studio/work/w1"])),
            Some("kilna://Studio/work/w1".into())
        );
        assert_eq!(
            target_in(&args(&["C:/spaces/blog/space.kilna"])),
            Some("C:/spaces/blog/space.kilna".into())
        );
        assert_eq!(target_in(&args(&["--workspace", "D:/copy"])), None);
        assert_eq!(target_in(&args(&["--mcp"])), None);
    }
}
