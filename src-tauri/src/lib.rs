// The arguments of `propose_work` are one `json!`, and it reads them one token
// a step.
#![recursion_limit = "256"]

pub mod actions;
pub mod activity;
pub mod ahead;
pub mod analytics;
pub mod as_webp;
pub mod asset;
pub mod assistant;
pub mod audience;
pub mod background;
pub mod batch;
pub mod board;
pub mod build;
pub mod calibration;
pub mod canon;
pub mod card;
pub mod checklist;
pub mod clock;
pub mod clone;
pub mod cloud;
pub mod collection;
pub mod commands;
pub mod comment;
pub mod conception;
pub mod cover;
pub mod cut;
pub mod cut_history;
pub mod db;
pub mod demo;
pub mod device;
pub mod diagnostics;
pub mod donor_map;
pub mod duplicates;
pub mod error;
pub mod exchange;
pub mod file_index;
#[doc(hidden)]
pub mod fixtures;
pub mod focus;
pub mod folder;
pub mod holders;
pub mod journal;
pub mod karaoke;
pub mod lab;
pub mod layout;
pub mod library;
pub mod lines;
pub mod link;
pub mod log;
pub mod margin;
pub mod matcher;
pub mod mcp;
pub mod media_facts;
pub mod media_kind;
pub mod minted;
pub mod mixtape;
pub mod naming;
pub mod news;
pub mod note;
pub mod notices;
pub mod operation;
pub mod ordinal;
pub mod origin;
pub mod packs;
pub mod pairing;
pub mod parts;
pub mod period;
pub mod phrase;
pub mod plan_import;
pub mod playlist;
pub mod plugin;
pub mod plugin_check;
pub mod profile;
pub mod profile_registry;
pub mod publication;
pub mod readiness;
pub mod receiver;
pub mod refusal;
pub mod register;
pub mod release;
pub mod release_meta;
pub mod releases;
pub mod replay;
pub mod report;
pub mod reversal;
pub mod scene;
pub mod scene_frame;
pub mod scene_note;
pub mod score;
pub mod search;
pub mod shelf;
pub mod short;
pub mod space;
pub mod speech;
pub mod state;
pub mod studio;
pub mod style_brick;
pub mod style_facet;
pub mod style_proposal;
pub mod style_set;
pub mod style_standard;
pub mod take;
pub mod telegram;
pub mod thumb;
pub mod time;
pub mod time_off;
pub mod tombstone;
pub mod trash;
pub mod tray;
pub mod trigger;
pub mod undo;
pub mod upkeep;
pub mod wikilinks;
pub mod words;
pub mod work;
pub mod work_files;
pub mod work_plan;

pub use error::{Error, Result};

use tauri::Manager;

/// Build and run the desktop application on the usual workspace.
pub fn run() {
    run_in(None, None, false)
}

/// The identifier an instance of kilna on another folder of data runs under:
/// the installed one's, marked with that folder - so the single instance,
/// the window's state and the webview's storage are the copy's own, and the
/// installed kilna and a portable copy run side by side.
pub fn instance_identifier(base: &str, folder: &std::path::Path) -> String {
    format!("{base}.{}", copy_mark(folder))
}

/// What marks a copy of kilna on another folder of data: `copy` and ten hex
/// digits of the folder, the same at every start on it. Its identifier and
/// the scheme of its links (v0.203) both carry it.
pub fn copy_mark(folder: &std::path::Path) -> String {
    let said = folder
        .canonicalize()
        .unwrap_or_else(|_| folder.to_path_buf())
        .display()
        .to_string()
        .to_lowercase();
    format!("copy{}", &origin::fingerprint(&said)[..10])
}

/// The event the window hears something to open by: a `space.kilna` double-
/// clicked or a `kilna://` link followed while kilna is already open.
pub const OPEN_EVENT: &str = "app:open";

/// Build and run the desktop application, on `workspace` - an application
/// directory - when one is given, opening `target` - a space's file or a link -
/// once it stands.
///
/// The override exists for the same reason `--mcp --workspace` does: a live
/// run on a *copy* of a real workspace, before a change that migrates it is
/// let near the original.
///
/// `quiet` starts it behind the tray, as the system does at sign-in.
pub fn run_in(workspace: Option<std::path::PathBuf>, target: Option<String>, quiet: bool) {
    let mut builder = tauri::Builder::default();
    // kilna started again while it is open - or waiting behind the tray -
    // brings that window forward instead of opening a second one on the same
    // folder of data (v0.107), and opens the space or the link it was started
    // on. First, as the plugin asks: the second process ends inside it. One
    // instance per folder of data (v0.130): a portable copy or a rehearsal on
    // another folder (`--workspace`) is an instance of its own, beside the
    // installed one, and a second start on the same folder comes to it.
    let copy = workspace.clone().or_else(space::portable_dir);
    {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            tray::show_main(app);
            // A link in the scheme the installer registered arrives through
            // the deep-link plugin, which the single instance hands it to; a
            // space's file, and a link in a portable copy's own scheme -
            // which the plugin does not know - arrive here.
            if let Some(target) = commands::spaces::target_in(&args)
                && !commands::spaces::delivered_by_plugin(&target)
            {
                use tauri::Emitter;
                let _ = app.emit(OPEN_EVENT, target);
            }
        }));
    }
    // What is said outside the window, where the system is asked through the
    // plugin; Windows is asked directly (`commands::messages`).
    #[cfg(not(windows))]
    {
        builder = builder.plugin(tauri_plugin_notification::init());
    }
    builder
        // `kilna://<space>/work/<id>` opens a work from anywhere a link can
        // be followed (#15); the scheme is registered by the installer, and a
        // portable copy's own by the copy as it starts (v0.203).
        .plugin(tauri_plugin_deep_link::init())
        // Needed by the data screen to pick a directory or a file.
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        // Size, position and whether it was maximised come back on the next
        // start. Visibility is left out on purpose: the window is created
        // hidden and shown by the page once it has painted, and a restored
        // "visible" would show it a moment early, white.
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(
                    tauri_plugin_window_state::StateFlags::all()
                        - tauri_plugin_window_state::StateFlags::VISIBLE,
                )
                .build(),
        )
        .manage(tray::Words::default())
        .manage(background::Outbox::default())
        .manage(commands::telegram::Telegram::default())
        .plugin(commands::background::autostart(copy.as_deref()))
        // Closed with something going, the window hides behind the tray.
        .on_window_event(tray::close_requested)
        // The small pictures tiles and chips draw instead of the originals
        // (v0.259, ADR 0154), of the files the window may see and no other.
        // Made off the thread that serves the window: a decoding takes a
        // tenth of a second, and a screen asks for forty.
        .register_asynchronous_uri_scheme_protocol(thumb::SCHEME, |ctx, request, responder| {
            let app = ctx.app_handle().clone();
            tauri::async_runtime::spawn_blocking(move || {
                let response = match thumb::cache() {
                    Some(cache) => {
                        let scope = app.asset_protocol_scope();
                        let known = request
                            .headers()
                            .get(tauri::http::header::IF_NONE_MATCH)
                            .and_then(|value| value.to_str().ok());
                        thumb::answer(
                            cache,
                            request.uri().path(),
                            request.uri().query(),
                            known,
                            |path| scope.is_allowed(path),
                        )
                    }
                    None => {
                        let mut refused = tauri::http::Response::new(Vec::new());
                        *refused.status_mut() = tauri::http::StatusCode::SERVICE_UNAVAILABLE;
                        refused
                    }
                };
                responder.respond(response);
            });
        })
        .setup(move |app| {
            // The application's own directory - beside the executable for a
            // portable copy, per-user data otherwise - unless the command
            // line named one.
            let data_dir = match &workspace {
                Some(dir) => dir.clone(),
                None => space::app_dir()?,
            };
            // First, so that anything the opening says lands in the file.
            log::init(&data_dir, log::APP_FILE);
            // The small pictures are kept where the system keeps what may be
            // thrown away - beside the folder of data for a portable copy or
            // a rehearsal on a folder of its own, which carry nothing out.
            thumb::start(match (&workspace, space::portable_dir()) {
                (None, None) => app
                    .path()
                    .app_cache_dir()
                    .unwrap_or_else(|_| data_dir.join("cache"))
                    .join("thumbs"),
                _ => data_dir.join("cache").join("thumbs"),
            });

            // A space's file the start was handed opens straight away; a link
            // waits for the window, which goes where it points.
            let mut link = target
                .clone()
                .filter(|target| commands::spaces::parse_link(target).is_some());
            let requested = target
                .as_deref()
                .filter(|target| commands::spaces::parse_link(target).is_none())
                .map(std::path::PathBuf::from);
            {
                use tauri_plugin_deep_link::DeepLinkExt;
                if link.is_none()
                    && let Ok(Some(urls)) = app.deep_link().get_current()
                {
                    link = urls.first().map(ToString::to_string);
                }
                // A portable copy has no installer to register the scheme
                // its links are written in: it does so itself, once per
                // folder it runs from, in the user's own part of the
                // registry. The installed kilna's `kilna` is never touched.
                #[cfg(windows)]
                if space::portable_dir().is_some() {
                    let scheme = commands::spaces::link_scheme();
                    if !app.deep_link().is_registered(&scheme).unwrap_or(false) {
                        match app.deep_link().register(&scheme) {
                            Ok(()) => log::info("link", &format!("{scheme}:// opens this copy")),
                            Err(cause) => log::error(
                                "link",
                                &format!("could not register {scheme}://: {cause}"),
                            ),
                        }
                    }
                }
                let handle = app.handle().clone();
                app.deep_link().on_open_url(move |event| {
                    use tauri::Emitter;
                    tray::show_main(&handle);
                    for url in event.urls() {
                        let _ = handle.emit(OPEN_EVENT, url.to_string());
                    }
                });
            }
            app.manage(commands::spaces::Launch(std::sync::Mutex::new(link)));

            let opened = match requested {
                Some(file) => state::AppState::start(&data_dir, Some(&file)).or_else(|cause| {
                    log::error(
                        "space",
                        &format!("could not open {}: {cause}", file.display()),
                    );
                    state::AppState::start(&data_dir, None)
                }),
                None => state::AppState::start(&data_dir, None),
            };
            // A start that fails here has nothing for the window to stand on:
            // without a word of the system's own, kilna would simply not come.
            // Over data of a newer kilna the window says what can be done
            // about it, and does nothing else (ADR 0309).
            let state = match opened {
                Ok(state) => state,
                Err(cause) => {
                    log::error("start", &format!("could not start: {cause}"));
                    if matches!(cause, error::Error::SchemaTooNew { .. }) {
                        app.manage(commands::refusal::Refused::at(&data_dir));
                        show_in_the_end(app.handle());
                        return Ok(());
                    }
                    refusal::tell(&data_dir, &cause);
                    std::process::exit(1);
                }
            };

            // The window may show the files the space holds, and only those -
            // and the media folders this machine keeps for it: a work's folder
            // on disk is looked at where it lies (ADR 0057). Granted here and
            // on every switch, because which folders those are is known only
            // once a space is open.
            commands::spaces::grant(app.handle(), &state);

            app.manage(state);
            // Started with the system, kilna waits behind the tray.
            if quiet && !tray::hide_main(app.handle()) {
                log::warn(
                    "tray",
                    "started in the background with no tray: the window is shown",
                );
            }
            // The runs and the queue say when they change, and the window
            // hears the count: its close button, its badge and the tray's.
            commands::activity::watch(app.handle());
            commands::notices::watch(app.handle());
            commands::updates::start(app.handle());
            commands::background::start(app.handle());
            commands::audience::start(app.handle());
            commands::telegram::start(app.handle());
            // Files on their way to the space's cloud and back go one at a
            // time, whatever the window shows (v0.193, ADR 0113).
            commands::cloud::start(app.handle());
            commands::pictures::start(app.handle());
            commands::cloud_pictures::start(app.handle());
            commands::cloud_copies::start(app.handle());
            #[cfg(not(windows))]
            commands::messages::listen(app.handle());

            // The window says, once a minute, that it still holds its space
            // (`kilna.lock`): another machine finding the hold fresh opens the
            // space for reading only.
            {
                let handle = app.handle().clone();
                std::thread::spawn(move || {
                    loop {
                        std::thread::sleep(space::lock::BEAT_EVERY);
                        handle.state::<state::AppState>().beat();
                    }
                });
            }

            show_in_the_end(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::refusal::start_refusal,
            commands::refusal::take_newer_kilna,
            commands::refusal::go_back_to_copies,
            commands::workspace::get_workspace,
            commands::spaces::list_spaces,
            commands::spaces::current_space,
            commands::spaces::create_space,
            commands::spaces::open_space,
            commands::spaces::rename_space,
            commands::spaces::restyle_space,
            commands::spaces::trash_space,
            commands::spaces::restore_space,
            commands::spaces::forget_space,
            commands::spaces::take_launch_target,
            commands::spaces::open_target,
            commands::types::list_space_types,
            commands::types::save_space_type,
            commands::types::add_space_type,
            commands::types::rename_space_type,
            commands::types::delete_space_type,
            commands::types::restore_space_type,
            commands::types::space_type_renewal,
            commands::types::renew_space_type,
            commands::types::take_back_space_type,
            commands::types::pin_profile_type,
            commands::types::take_profile_type,
            commands::types::space_type_document,
            commands::types::profile_document,
            commands::types::read_profile_document,
            commands::types::check_profile_config,
            commands::profiles::profile_registry,
            commands::profiles::set_profile_registry,
            commands::profiles::registry_profile,
            commands::profiles::take_registry_profile,
            commands::workspace::update_profile_config,
            commands::workspace::set_quiet,
            commands::workspace::shipped_offers,
            commands::workspace::shipped_standing,
            commands::workspace::preview_skill,
            commands::workspace::preview_question,
            commands::workspace::method_entities,
            commands::workspace::shipped_deleted,
            commands::workspace::restore_shipped,
            commands::workspace::profile_base,
            commands::workspace::profile_bases,
            commands::workspace::change_profile_base,
            commands::workspace::read_skill_set,
            commands::workspace::seed_demo,
            commands::spaces::welcome_space,
            commands::pairing::next_pair,
            commands::pairing::answer_pair,
            commands::pairing::work_places,
            commands::calibration::score_calibration,
            commands::packs::style_packs,
            commands::packs::style_pack,
            commands::packs::install_style_pack,
            commands::packs::add_style_source,
            commands::packs::remove_style_source,
            commands::workspace::skill_triggers,
            commands::workspace::install_skill_trigger,
            commands::workspace::take_shipped,
            commands::workspace::keep_mine,
            commands::workspace::workspace_path,
            commands::workspace::log_path,
            commands::workspace::log_window_error,
            commands::activity::activity,
            commands::activity::batches,
            tray::set_tray_words,
            tray::show_painted,
            tray::is_behind_tray,
            commands::background::background_settings,
            commands::background::set_background_settings,
            commands::background::take_background_news,
            commands::background::quit,
            commands::messages::show_message,
            commands::audience::pins_by_themselves,
            commands::audience::set_pins_by_themselves,
            commands::works::list_works,
            commands::works::get_work,
            commands::works::create_work,
            commands::works::update_work,
            commands::works::cover_view,
            commands::works::frame_view,
            commands::works::status_drift,
            commands::works::resync_statuses,
            commands::works::unpin_status,
            commands::works::pin_tier,
            commands::works::unpin_tier,
            commands::works::delete_work,
            commands::works::delete_works,
            commands::works::set_works_status,
            commands::works::mark_works,
            commands::works::number_works,
            commands::works::work_tags,
            commands::works::catalogue,
            commands::works::shown_vibe,
            commands::works::card_counts,
            commands::works::forms_held,
            commands::works::work_timeline,
            commands::works::clone_work,
            commands::versions::list_versions,
            commands::versions::get_version,
            commands::versions::create_version,
            commands::versions::update_version_body,
            commands::versions::set_current_version,
            commands::versions::set_main_version,
            commands::versions::delete_version,
            commands::canon::list_cards,
            commands::canon::read_card,
            commands::canon::card_as_seen,
            commands::canon::canon_timeline,
            commands::canon::expand_card_references,
            commands::canon::create_card,
            commands::canon::describe_card,
            commands::canon::add_fact,
            commands::canon::add_facts,
            commands::canon::canon_links,
            commands::canon::list_characters,
            commands::canon::set_character,
            commands::canon::list_groups,
            commands::canon::create_group,
            commands::canon::update_fact,
            commands::canon::check_quotas,
            commands::canon::check_proposal,
            commands::canon::bank_offers,
            commands::canon::use_bank_item,
            commands::canon::retire_fact,
            commands::canon::reorder_facts,
            commands::canon::settle_section,
            commands::canon::delete_fact,
            commands::canon::relate_cards,
            commands::canon::update_relation,
            commands::canon::unrelate_cards,
            commands::canon::paste_card_picture,
            commands::canon::set_picture_role,
            commands::canon::pending_canon_proposals,
            commands::canon::review_canon_proposal,
            commands::assistant::preview_card_task,
            commands::assistant::start_card_task,
            commands::assistant::preview_cover_task,
            commands::assistant::start_cover_task,
            commands::assistant::preview_lab_task,
            commands::assistant::start_lab_task,
            commands::assistant::preview_board_task,
            commands::assistant::start_board_task,
            commands::assistant::stop_task,
            commands::notes::list_notes,
            commands::notes::list_lines,
            commands::notes::convert_wikilinks,
            commands::notes::keep_lines,
            commands::playlists::list_playlists,
            commands::playlists::list_playlist_releases,
            commands::playlists::list_unsorted_releases,
            commands::playlists::create_playlist,
            commands::playlists::update_playlist,
            commands::playlists::move_playlist,
            commands::playlists::delete_playlist,
            commands::playlists::add_to_playlist,
            commands::playlists::remove_from_playlist,
            commands::playlists::move_in_playlist,
            commands::channel_playlists::list_channel_playlists,
            commands::channel_playlists::read_channel_playlists,
            commands::channel_playlists::set_channel_playlists,
            commands::channel_playlists::restore_channel_playlists,
            commands::channel_playlists::take_channel_playlists,
            commands::notes::list_shelves,
            commands::notes::create_shelf,
            commands::notes::rename_shelf,
            commands::notes::move_shelf,
            commands::notes::delete_shelf,
            commands::notes::add_to_shelf,
            commands::notes::remove_from_shelf,
            commands::notes::retag_notes,
            commands::notes::create_note,
            commands::notes::update_note,
            commands::notes::delete_note,
            commands::notes::delete_notes,
            commands::notes::shelve_notes,
            commands::notes::unshelve_notes,
            commands::notes::set_notes_state,
            commands::notes::promote_note,
            commands::notes::list_tags,
            commands::notes::resolve_links,
            commands::register::list_terms,
            commands::register::gathered_words,
            commands::register::recount_gathered,
            commands::register::gathered_card,
            commands::register::dismiss_gathered,
            commands::register::restore_gathered,
            commands::register::term_uses,
            commands::register::preview_term,
            commands::register::list_term_topics,
            commands::register::create_term,
            commands::register::update_term,
            commands::register::delete_term,
            commands::register::split_term,
            commands::register::merge_terms,
            commands::register::link_term,
            commands::register::unlink_term,
            commands::register::check_text,
            commands::register::clean_text,
            commands::register::words_from_texts,
            commands::register::keep_words,
            commands::register::repeat_marks,
            commands::register::work_repeats,
            commands::register::keep_repeat,
            commands::register::unkeep_repeat,
            commands::comments::list_comments,
            commands::comments::comment_channels,
            commands::comments::comment_state_counts,
            commands::comments::create_comment,
            commands::comments::update_comment,
            commands::comments::delete_comment,
            commands::ideas::cover_board,
            commands::ideas::add_own_idea,
            commands::ideas::judge_idea,
            commands::ideas::reword_idea,
            commands::ideas::judge_sibling_cover,
            commands::ideas::take_idea,
            commands::ideas::take_sibling_cover,
            commands::ideas::delete_idea,
            commands::boards::work_boards,
            commands::boards::add_own_card,
            commands::boards::update_card,
            commands::boards::judge_card,
            commands::boards::move_card,
            commands::boards::retopic_cards,
            commands::boards::delete_card,
            commands::boards::chip_to_phrase,
            commands::boards::quote_to_phrase,
            commands::boards::relink_card,
            commands::boards::merge_entries,
            commands::boards::entry_worked_in,
            commands::boards::conception_order,
            commands::trials::trial_board,
            commands::trials::create_trial,
            commands::trials::update_trial,
            commands::trials::rename_trial_series,
            commands::trials::arrange_trial_series,
            commands::trials::paste_trial_take,
            commands::trials::judge_trial,
            commands::trials::vary_trial,
            commands::trials::trial_from_version,
            commands::trials::delete_trial,
            commands::trials::harvest_trial,
            commands::trials::harvest_trial_phrase,
            commands::trials::harvest_trial_work,
            commands::trials::make_experiment,
            commands::styles::list_style_bricks,
            commands::styles::style_brick_counts,
            commands::styles::style_brick_references,
            commands::styles::create_style_brick,
            commands::styles::update_style_brick,
            commands::styles::paste_style_reference,
            commands::styles::delete_style_brick,
            commands::styles::restore_style_brick,
            commands::styles::style_brick_shipped,
            commands::styles::style_slot_values,
            commands::styles::house_styles,
            commands::styles::read_style_line,
            commands::styles::read_text_line,
            commands::styles::styled_works,
            commands::styles::write_style_line,
            commands::styles::channel_dna,
            commands::styles::take_out_of_dna,
            commands::styles::bring_back_to_dna,
            commands::styles::phrases_from_texts,
            commands::styles::set_phrases_aside,
            commands::styles::bring_phrases_back,
            commands::focus::dismissed_findings,
            commands::focus::dismiss_finding,
            commands::focus::restore_finding,
            commands::focus::list_focus_notes,
            commands::focus::week_report,
            commands::focus::since_visit,
            commands::focus::create_focus_note,
            commands::focus::update_focus_note,
            commands::focus::reorder_focus_notes,
            commands::focus::delete_focus_note,
            commands::scores::score_work,
            commands::scores::score_history,
            commands::scores::latest_score,
            commands::scores::kind_verdicts,
            commands::scores::delete_score,
            commands::releases::create_release,
            commands::releases::update_release,
            commands::releases::delete_release,
            commands::releases::release_fields,
            commands::releases::set_release_fields,
            commands::releases::preview_release_fields,
            commands::releases::generate_release_fields,
            commands::releases::generate_release_fields_batch,
            commands::releases::preview_schedule,
            commands::releases::preview_day,
            commands::releases::mark_released_batch,
            commands::releases::warn_unready_releases,
            commands::releases::schedule_release,
            commands::releases::set_slot_pin,
            commands::releases::unschedule_release,
            commands::releases::unschedule_works,
            commands::releases::mark_released,
            commands::releases::unmark_released,
            commands::releases::calendar,
            commands::releases::plan_layout,
            commands::releases::read_plan_import,
            commands::releases::apply_layout,
            commands::releases::plan_shift,
            commands::releases::apply_shift,
            commands::releases::pin_range,
            commands::telegram::telegram_state,
            commands::telegram::set_telegram_token,
            commands::telegram::new_telegram_code,
            commands::telegram::unbind_telegram,
            commands::telegram::try_telegram,
            commands::telegram::send_telegram_waiting,
            commands::telegram::set_telegram_sources,
            commands::telegram::set_telegram_space,
            commands::time_off::list_time_off,
            commands::work_plans::work_plans,
            commands::work_plans::plan_work,
            commands::work_plans::plan_period,
            commands::work_plans::lay_out_period,
            commands::work_plans::update_work_plan,
            commands::work_plans::delete_work_plan,
            commands::work_plans::fulfill_work_plan,
            commands::time_off::create_time_off,
            commands::time_off::update_time_off,
            commands::time_off::delete_time_off,
            commands::margin::list_margin_notes,
            commands::margin::create_margin_note,
            commands::margin::update_margin_note,
            commands::margin::delete_margin_note,
            commands::mixtapes::list_mixtapes,
            commands::mixtapes::create_mixtape,
            commands::mixtapes::update_mixtape,
            commands::mixtapes::delete_mixtape,
            commands::releases::release_queue,
            commands::releases::releases_for_work,
            commands::collections::list_collections,
            commands::collections::create_collection,
            commands::collections::update_collection,
            commands::collections::delete_collection,
            commands::collections::set_collection_contents,
            commands::collections::add_to_collection,
            commands::links::list_links,
            commands::links::create_link,
            commands::links::delete_link,
            commands::links::derive_work,
            commands::links::list_publications,
            commands::scenes::list_scenes,
            commands::scenes::create_scene,
            commands::scenes::update_scene,
            commands::scenes::delete_scene,
            commands::scenes::time_scenes,
            commands::scenes::renumber_scenes,
            commands::scenes::frame_scenes,
            commands::scenes::list_scene_notes,
            commands::scenes::attach_scene_note,
            commands::scenes::detach_scene_note,
            commands::scenes::list_scene_frames,
            commands::scenes::attach_scene_frame,
            commands::scenes::paste_scene_frame,
            commands::scenes::detach_scene_frame,
            commands::scenes::scene_frame_view,
            commands::scenes::select_scene_frame,
            commands::scenes::clear_scene_frame,
            commands::scenes::reorder_scene_frames,
            commands::cuts::list_cuts,
            commands::cuts::list_cuts_from,
            commands::cuts::create_cut,
            commands::cuts::update_cut,
            commands::cuts::reorder_cuts,
            commands::cuts::cuts_before,
            commands::cuts::bring_cuts_back,
            commands::cuts::delete_cut,
            commands::cuts::cut_shot_list,
            commands::cuts::cut_parts,
            commands::cuts::short_view,
            commands::cuts::stage_short_layers,
            commands::cuts::short_style_default,
            commands::assets::attach_asset,
            commands::assets::list_work_assets,
            commands::assets::list_release_assets,
            commands::assets::list_covers,
            commands::assets::detach_asset,
            commands::assets::paste_asset,
            commands::assets::choose_cover,
            commands::assets::choose_cover_file,
            commands::assets::relink_asset,
            commands::assets::mark_candidates,
            commands::assets::rename_asset,
            commands::assets::move_asset_to_folder,
            commands::assets::asset_bytes,
            commands::assets::save_picture,
            commands::folders::media_root,
            commands::folders::set_media_root,
            commands::folders::media_move_plan,
            commands::folders::move_media_folder,
            commands::cloud::cloud_storages,
            commands::cloud::work_cloud,
            commands::cloud::cloud_send,
            commands::cloud::cloud_fetch,
            commands::cloud::cloud_send_everything,
            commands::cloud::cloud_take_stock,
            commands::cloud::cloud_check,
            commands::cloud::cloud_only_there,
            commands::cloud::cloud_transfers,
            commands::cloud::storage_summary,
            commands::cloud::cloud_cancel,
            commands::cloud::cloud_retry,
            commands::cloud::cloud_status,
            commands::cloud::cloud_pause,
            commands::cloud::cloud_cancel_all,
            commands::cloud::cloud_try_now,
            commands::cloud::cloud_outside_works,
            commands::cloud_pictures::cloud_pictures_first,
            commands::cloud_pictures::cloud_picture,
            commands::folders::work_folder,
            commands::folders::open_work_folder,
            commands::folders::read_text_file,
            commands::folders::read_media_facts,
            commands::folders::save_file_copy,
            commands::folders::work_files,
            commands::folders::rename_work_file,
            commands::folders::move_work_files,
            commands::folders::drag_files_out,
            commands::folders::found_again,
            commands::folders::find_duplicates,
            commands::folders::merge_files,
            commands::folders::rename_plan,
            commands::folders::rename_by_template,
            commands::folders::rename_chosen,
            commands::folders::name_example,
            commands::folders::window_language,
            commands::folders::files_config_default,
            commands::folders::trash_folder_file,
            commands::folders::work_folder_moves,
            commands::folders::move_work_folders,
            commands::folders::media_directory,
            commands::folders::open_media,
            commands::search::search,
            commands::search::works_matching,
            commands::journal::list_journal,
            commands::journal::mark_journal_read,
            commands::notices::list_notices,
            commands::updates::list_updates,
            commands::updates::update_channel,
            commands::updates::set_update_channel,
            commands::self_update::new_kilna,
            commands::self_update::update_kilna,
            commands::notices::see_notices,
            commands::notices::quiet_notices,
            commands::notices::quieted_notices,
            commands::trash::list_deletions,
            commands::trash::restore_deletion,
            commands::trash::purge_deletion,
            commands::trash::restore_deletions,
            commands::trash::purge_deletions,
            commands::trash::empty_trash,
            commands::pictures::pictures_state,
            commands::pictures::pictures_estimate,
            commands::pictures::pictures_set_webp,
            commands::pictures::held_originals,
            commands::pictures::restore_original,
            commands::pictures::restore_originals,
            commands::pictures::purge_originals,
            commands::pictures::empty_originals,
            commands::trash::last_undoable,
            commands::trash::undo_last,
            commands::trash::last_undone,
            commands::trash::redo_last,
            commands::trash::work_changes,
            commands::trash::undo_change,
            commands::assistant::assistant_status,
            commands::assistant::assistant_settings,
            commands::assistant::set_parallel_runs,
            commands::assistant::set_auto_score,
            commands::assistant::score_unscored,
            commands::assistant::set_run_model,
            commands::assistant::set_run_sees,
            commands::assistant::run_sight,
            commands::assistant::question_sight,
            commands::assistant::waiting_scores,
            commands::assistant::mcp_registration,
            commands::assistant::list_chat_summaries,
            commands::assistant::create_chat,
            commands::assistant::rename_chat,
            commands::assistant::get_transcript,
            commands::assistant::delete_chat,
            commands::assistant::star_answer,
            commands::assistant::starred_answers,
            commands::assistant::apply_proposal,
            commands::assistant::apply_pending_proposals,
            commands::assistant::pending_proposals,
            commands::assistant::pending_comment_proposals,
            commands::assistant::answer_link,
            commands::assistant::dismiss_proposal,
            commands::assistant::restore_proposal,
            commands::assistant::proposal_queue,
            commands::assistant::review_proposal,
            commands::assistant::start_run,
            commands::assistant::cancel_run,
            commands::assistant::list_runs,
            commands::assistant::active_runs,
            commands::assistant::start_task,
            commands::assistant::preview_task,
            commands::assistant::preview_style_task,
            commands::assistant::start_style_task,
            commands::assistant::preview_phrases_task,
            commands::assistant::start_phrases_task,
            commands::assistant::preview_comment_task,
            commands::assistant::start_comment_task,
            commands::assistant::preview_release_task,
            commands::assistant::start_release_task,
            commands::assistant::release_proposals,
            commands::assistant::start_screenshot_tasks,
            commands::assistant::waiting_chats,
            commands::assistant::clear_waiting,
            commands::assistant::restore_waiting,
            commands::assistant::active_tasks,
            commands::assistant::start_tasks,
            commands::assistant::task_queue,
            commands::assistant::clear_task_queue,
            commands::assistant::render_prompt,
            commands::assistant::assistant_spend,
            commands::assistant::action_costs,
            commands::assistant::check_spend,
            commands::assistant::set_weekly_budget,
            commands::data::write_text_file,
            commands::data::export_markdown,
            commands::data::chat_markdown,
            commands::data::work_markdown,
            commands::data::parcel_file_name,
            commands::data::export_parcel,
            commands::data::survey_intake,
            commands::data::bring_intake,
            commands::data::export_package,
            commands::data::can_export_package,
            commands::data::backup_workspace,
            commands::data::suggested_backup_name,
            commands::data::import_legacy,
            commands::upkeep::restore_backup,
            commands::cloud_copies::space_copies,
            commands::cloud_copies::space_copies_listed,
            commands::cloud_copies::restore_cloud_copy,
            commands::cloud_copies::space_copies_retry,
            commands::upkeep::storage_report,
            commands::upkeep::compact_workspace,
            commands::upkeep::examine_workspace,
            commands::upkeep::set_aside_strays,
            commands::upkeep::put_back_set_aside,
            commands::upkeep::hand_back_file,
            commands::upkeep::history_keeping,
            commands::upkeep::set_history_days,
            commands::plugins::list_plugins,
            commands::plugins::plugins_folder,
            commands::plugins::set_plugin_enabled,
            commands::plugins::set_plugin_setting,
            commands::plugins::run_plugin,
            commands::plugins::run_plugin_on_files,
            commands::plugins::cancel_plugin,
            commands::plugins::work_takes,
            commands::plugins::keep_take,
            commands::plugins::dismiss_take,
            commands::plugins::run_plugin_batch,
            commands::plugins::plugin_quotas,
            commands::receiver::receiver_settings,
            commands::receiver::set_receiver_settings,
            commands::receiver::armed_receiver,
            commands::receiver::arm_receiver,
            commands::receiver::disarm_receiver,
            commands::receiver::take_received,
            commands::matcher::match_media,
            commands::matcher::matcher_answers,
            commands::matcher::media_preview,
            commands::matcher::take_media_batch,
            commands::publish::release_step,
            commands::publish::publish_release,
            commands::publish::check_publisher,
            commands::publish::sign_in_publisher,
            commands::publish::find_links,
            commands::publish::keep_links,
            commands::numbers::refresh_numbers,
            commands::comments::read_comments,
            commands::comments::post_reply,
            commands::availability::check_availability,
            commands::availability::change_availability,
            commands::pins::look_pins,
            commands::pins::put_pins,
            commands::studio::studio_pack,
            commands::studio::studio_link,
            commands::analytics::read_analytics,
            commands::analytics::keep_analytics,
            commands::checks::work_checks,
            commands::checks::run_check,
            commands::finds::read_through_plugin,
            commands::finds::survey_finds,
            commands::finds::bring_finds,
            commands::finds::write_through_plugin,
            commands::analytics::what_worked,
            commands::diagnostics::diagnostics,
            commands::diagnostics::diagnostics_text,
            commands::diagnostics::check_update,
            commands::assistant::active_task_times,
            commands::works::works_media,
            commands::plugins::build_sources,
            commands::plugins::build_endings,
            commands::plugins::track_length,
        ])
        .build({
            let mut context = tauri::generate_context!();
            if let Some(copy) = &copy {
                let identifier = instance_identifier(&context.config().identifier, copy);
                context.config_mut().identifier = identifier;
            }
            context
        })
        .expect("failed to start kilna")
        .run(|app, event| {
            // Assistant runs are separate processes, and they outlive the
            // window unless they are stopped: a run left going answers into a
            // workspace nobody is reading, on the user's tokens. Exit is the
            // last chance to end them.
            // The icon in the dock is the door on macOS, where a window that
            // was closed is asked for by a click on it.
            #[cfg(target_os = "macos")]
            if matches!(event, tauri::RunEvent::Reopen { .. }) {
                tray::show_main(app);
            }
            if matches!(event, tauri::RunEvent::ExitRequested { .. }) {
                leave(app);
            }
        });
}

/// Show the window by the clock, should its page not do it.
///
/// The page shows the window as soon as it has painted. Should it never get
/// that far - a broken bundle, a webview that failed to load - the window must
/// still appear, or the app would be running with nothing to close. Three
/// seconds is longer than any healthy start and shorter than a person's
/// patience. A window closed behind the tray in those seconds stays there (wish
/// 6659).
fn show_in_the_end(app: &tauri::AppHandle) {
    let handle = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(3));
        if let Some(window) = handle.get_webview_window("main")
            && tray::watchdog_shows(window.is_visible().unwrap_or(true), tray::put_away())
        {
            let _ = window.show();
        }
    });
}

/// What is put right as kilna ends, whoever ends it.
pub(crate) fn leave(app: &tauri::AppHandle) {
    // The bot first: what it was asked to do is done while the space is held.
    commands::telegram::stop(app);
    // The space is let go, so another machine need not wait for the hold to
    // go stale.
    let Some(state) = app.try_state::<state::AppState>() else {
        return;
    };
    state.release();
    let stopped = state.runs().stop_all();
    if stopped > 0 {
        log::info(
            "assistant",
            &format!("stopped {stopped} run(s) still going at exit"),
        );
    }
}

#[cfg(test)]
mod instance_tests {
    use super::*;

    #[test]
    fn a_copy_on_another_folder_runs_under_an_identifier_of_its_own() {
        let one = tempfile::tempdir().unwrap();
        let two = tempfile::tempdir().unwrap();
        let first = instance_identifier("com.lacodda.kilna", one.path());
        assert!(first.starts_with("com.lacodda.kilna.copy"), "{first}");
        assert_eq!(
            first,
            instance_identifier("com.lacodda.kilna", one.path()),
            "the same folder, the same instance"
        );
        assert_ne!(first, instance_identifier("com.lacodda.kilna", two.path()));
        assert!(
            first
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-'),
            "a reverse-domain identifier: {first}"
        );
    }
}
