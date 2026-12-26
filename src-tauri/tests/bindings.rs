//! The window's IPC types, generated from the Rust ones that cross it.
//!
//! `src/lib/api/types.ts` used to hand-write every shape the backend sends
//! and accepts, and nothing held the two sides together (ADR 0003) - they
//! drifted before. Here, every argument and return type of every
//! `#[tauri::command]`, and every event payload, is exported with
//! [`ts_rs`] together with everything it depends on, into a temporary
//! directory, and compared file by file against the committed
//! `src/lib/api/generated/`. A mismatch fails the test with the list of what
//! changed and this instruction:
//!
//!     KILNA_BLESS=1 cargo test --test bindings
//!
//! which rewrites `src/lib/api/generated/` to match - deleting it first, so a
//! type that stopped crossing the wire is actually removed rather than left
//! behind stale.
//!
//! `#[ts(export)]` is deliberately not used on the types themselves: it would
//! make every `cargo test` anywhere in the crate write into the tree. This is
//! the one place that exports, and only when asked to.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use ts_rs::{Config, TS};

/// Where the frontend keeps its copy.
fn generated_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("src-tauri always has a parent")
        .join("src/lib/api/generated")
}

/// Export every root type, and everything it depends on, into `dir`.
///
/// The list is every command's argument and return type
/// (`src-tauri/src/commands/*.rs`) and every event payload
/// (`assistant::run::Emission`, `commands::assistant::TaskQueue`) - not their
/// dependencies, which `TS::export_all` follows on its own.
fn export_all(dir: &Path) -> Result<(), ts_rs::ExportError> {
    let cfg = Config::from_env().with_out_dir(dir);

    macro_rules! export {
        ($($ty:ty),* $(,)?) => {
            $(<$ty as TS>::export_all(&cfg)?;)*
        };
    }

    export! {
        // workspace.rs
        kilna_lib::profile::Workspace,
        kilna_lib::profile::Profile,
        kilna_lib::profile::config::ProfileConfig,
        // spaces.rs
        kilna_lib::space::Space,
        kilna_lib::space::NewSpace,
        kilna_lib::space::SpaceLook,
        kilna_lib::commands::spaces::CurrentSpace,
        kilna_lib::commands::spaces::Opened,
        // types.rs
        kilna_lib::space::types::SpaceType,
        kilna_lib::space::types::ProfileDocument,
        kilna_lib::space::type_styles::TypeStyle,
        kilna_lib::commands::types::TypeRenewal,
        kilna_lib::commands::types::TypeStylesChange,
        kilna_lib::commands::types::StylesOfKind,
        kilna_lib::commands::types::SpaceOfType,
        kilna_lib::commands::profiles::ProfileRegistry,
        kilna_lib::commands::profiles::RegistryProfile,
        kilna_lib::profile_registry::ProfileEntry,
        kilna_lib::profile_registry::HeldProfile,
        kilna_lib::profile_registry::ListedProfile,
        kilna_lib::profile::changes::Change,
        kilna_lib::profile::changes::How,
        kilna_lib::profile::shipped::FollowedType,
        // works.rs
        kilna_lib::work::WorkFilter,
        kilna_lib::work::Work,
        kilna_lib::work::NewWork,
        kilna_lib::work::WorkPatch,
        kilna_lib::work::Vibe,
        kilna_lib::work::ShownVibe,
        kilna_lib::profile::config::VibeAxes,
        kilna_lib::profile::shipped::ShippedOffer,
        kilna_lib::profile::shipped::ProfileBase,
        kilna_lib::profile::rebase::BaseChoice,
        kilna_lib::profile::shipped::OfferRef,
        kilna_lib::profile::shipped::DeletedEntry,
        kilna_lib::profile::shipped::EntryStanding,
        kilna_lib::profile::shipped::Standing,
        kilna_lib::assistant::task::SkillPreview,
        kilna_lib::assistant::task::QuestionPreview,
        kilna_lib::mcp::MethodEntity,
        kilna_lib::trigger::TriggerFile,
        kilna_lib::trigger::Client,
        kilna_lib::demo::DemoReport,
        kilna_lib::commands::spaces::WelcomeChoice,
        kilna_lib::commands::packs::PackCatalogue,
        kilna_lib::packs::Source,
        kilna_lib::packs::PackEntry,
        kilna_lib::packs::PackBrick,
        kilna_lib::packs::ListedPack,
        kilna_lib::packs::OpenedPack,
        kilna_lib::packs::PackStanding,
        kilna_lib::packs::BrickStanding,
        kilna_lib::packs::Installed,
        kilna_lib::packs::OpenedBrick,
        kilna_lib::packs::SourceRead,
        kilna_lib::packs::SourceState,
        kilna_lib::profile::config::VibeMood,
        kilna_lib::profile::config::VibeCharacter,
        kilna_lib::profile::config::VibeGlyph,
        kilna_lib::profile::config::VibeComplexity,
        kilna_lib::profile::config::VibeLabels,
        kilna_lib::work::status::Change,
        kilna_lib::actions::work::Discarded,
        kilna_lib::actions::work::Made,
        kilna_lib::cover::read::CoverView,
        kilna_lib::cover::read::FrameView,
        // ideas.rs
        kilna_lib::cover::idea::CoverBoard,
        kilna_lib::cover::idea::CoverIdea,
        kilna_lib::actions::idea::IdeaWords,
        kilna_lib::cover::idea::Verdict,
        kilna_lib::cover::idea::IdeaRequest,
        // boards.rs
        kilna_lib::board::BoardView,
        kilna_lib::board::BoardCard,
        kilna_lib::board::CardPatch,
        kilna_lib::board::Verdict,
        kilna_lib::board::Source,
        kilna_lib::board::answer::CardRequest,
        kilna_lib::actions::board::RelinkTo,
        kilna_lib::library::WorkedIn,
        // trials.rs
        kilna_lib::lab::TrialBoard,
        kilna_lib::lab::Trial,
        kilna_lib::lab::NewTrial,
        kilna_lib::lab::TrialPatch,
        kilna_lib::lab::Verdict,
        kilna_lib::lab::answer::TrialRequest,
        kilna_lib::commands::trials::MadeExperiment,
        kilna_lib::actions::BulkOutcome,
        kilna_lib::score::ScoredWork,
        kilna_lib::card::Counts,
        kilna_lib::work::forms::FormsHeld,
        kilna_lib::work::timeline::Moment,
        kilna_lib::clone::Cloned,
        // versions.rs
        kilna_lib::work::version::VersionSummary,
        kilna_lib::work::version::Version,
        kilna_lib::work::version::NewVersion,
        // notes.rs
        kilna_lib::note::NewNote,
        kilna_lib::note::Note,
        kilna_lib::note::NotePatch,
        kilna_lib::note::NoteFilter,
        kilna_lib::note::CastPart,
        kilna_lib::note::Being,
        kilna_lib::note::Promotion,
        kilna_lib::note::Promoted,
        kilna_lib::commands::notes::ResolvedLink,
        kilna_lib::lines::LineRow,
        kilna_lib::lines::LineUse,
        kilna_lib::actions::note::Kept,
        kilna_lib::shelf::Holds,
        kilna_lib::shelf::Shelf,
        kilna_lib::shelf::ShelfView,
        // playlists.rs
        kilna_lib::playlist::Playlist,
        kilna_lib::playlist::NewPlaylist,
        kilna_lib::playlist::PlaylistPatch,
        kilna_lib::commands::playlists::CheckedPlaylist,
        kilna_lib::playlist::UnsortedRelease,
        // register.rs
        kilna_lib::register::RegisterEntry,
        kilna_lib::register::Term,
        kilna_lib::register::NewTerm,
        kilna_lib::register::TermPatch,
        kilna_lib::register::TermUse,
        kilna_lib::register::check::TextCheck,
        kilna_lib::register::gathered::Gathering,
        kilna_lib::register::gathered::GatheredCard,
        kilna_lib::register::proposal::WordsPackage,
        kilna_lib::register::guard::RepeatMark,
        kilna_lib::register::guard::Repeats,
        // canon.rs
        kilna_lib::canon::view::CardFilter,
        kilna_lib::canon::view::CardSummary,
        kilna_lib::canon::view::CardView,
        kilna_lib::canon::appearances::Reach,
        kilna_lib::canon::cast::DescriptionState,
        kilna_lib::canon::cast::Character,
        kilna_lib::canon::cast::CastPatch,
        kilna_lib::canon::view::Dated,
        kilna_lib::canon::Fact,
        kilna_lib::canon::NewFact,
        kilna_lib::canon::FactPatch,
        kilna_lib::canon::CanonLink,
        kilna_lib::canon::NewCanonLink,
        kilna_lib::canon::CanonLinkPatch,
        kilna_lib::canon::proposal::FactReview,
        kilna_lib::assistant::apply::CanonProposal,
        kilna_lib::profile::config::Lens,
        // comments.rs
        kilna_lib::comment::Comment,
        kilna_lib::comment::CommentFilter,
        kilna_lib::comment::CommentPatch,
        kilna_lib::comment::StateCounts,
        kilna_lib::comment::NewComment,
        // styles.rs
        kilna_lib::style_brick::StyleBrickFilter,
        kilna_lib::style_brick::StyleBrick,
        kilna_lib::style_brick::NewStyleBrick,
        kilna_lib::style_brick::StyleBrickPatch,
        kilna_lib::style_set::Shipped,
        kilna_lib::asset::Asset,
        kilna_lib::phrase::FoundPhrase,
        kilna_lib::phrase::artists::NamedArtist,
        kilna_lib::phrase::line::LinePick,
        kilna_lib::phrase::line::LineRequest,
        kilna_lib::phrase::line::LinePhrase,
        kilna_lib::phrase::said::SaidField,
        kilna_lib::phrase::line::WrittenLine,
        kilna_lib::phrase::dna::DnaPhrase,
        kilna_lib::phrase::dna::ChannelDna,
        kilna_lib::phrase::works::StyledWork,
        // folders.rs
        kilna_lib::folder::WorkFolder,
        kilna_lib::folder::FolderFile,
        kilna_lib::work_files::WorkFiles,
        kilna_lib::work_files::WorkFile,
        kilna_lib::work_files::Lies,
        kilna_lib::work_files::FileRole,
        kilna_lib::duplicates::Duplicates,
        kilna_lib::duplicates::DuplicateGroup,
        kilna_lib::duplicates::Duplicate,
        kilna_lib::duplicates::DuplicateRecord,
        kilna_lib::duplicates::DuplicatesProgress,
        kilna_lib::duplicates::DuplicatesStage,
        kilna_lib::actions::file::Merged,
        kilna_lib::actions::file::NotBinned,
        kilna_lib::actions::file::MergeSet,
        kilna_lib::naming::plan::Renaming,
        kilna_lib::naming::NameExample,
        kilna_lib::naming::ExampleFile,
        kilna_lib::actions::asset::Twin,
        kilna_lib::folder::TextFile,
        kilna_lib::media_facts::MediaFacts,
        kilna_lib::folder::FolderMove,
        kilna_lib::folder::relocate::MediaMoveRequest,
        kilna_lib::folder::relocate::MediaMovePlan,
        kilna_lib::folder::relocate::MediaMoved,
        // cloud.rs (v0.193)
        kilna_lib::cloud::marks::WorkCloud,
        kilna_lib::cloud::marks::OutsideWorks,
        kilna_lib::cloud::queue::Transfer,
        kilna_lib::cloud::stock::Stock,
        kilna_lib::cloud::storage::FileStorage,
        kilna_lib::commands::cloud::StorageOffer,
        kilna_lib::commands::cloud::CloudSend,
        kilna_lib::commands::cloud::CloudAsked,
        // pictures.rs (v0.260)
        kilna_lib::commands::pictures::PicturesState,
        kilna_lib::commands::cloud::CloudStatus,
        kilna_lib::as_webp::sweep::PictureEstimate,
        kilna_lib::as_webp::held::HeldOriginal,
        kilna_lib::assistant::settings::AutoScore,
        kilna_lib::commands::assistant::CaughtUp,
        kilna_lib::folder::FolderState,
        // focus.rs
        kilna_lib::focus::Dismissal,
        kilna_lib::focus::DismissalKey,
        kilna_lib::focus::FocusNote,
        kilna_lib::focus::NewFocusNote,
        kilna_lib::focus::FocusNotePatch,
        // scores.rs
        kilna_lib::score::NewScore,
        kilna_lib::score::Score,
        kilna_lib::profile::config::KindVerdict,
        // releases.rs
        kilna_lib::release::NewRelease,
        kilna_lib::release::Release,
        kilna_lib::release::ReleasePatch,
        kilna_lib::release_meta::Field,
        kilna_lib::release_meta::Generated,
        kilna_lib::release_meta::ReleaseProposal,
        kilna_lib::actions::release::GeneratedBatch,
        kilna_lib::release::SlotPreview,
        kilna_lib::release::Scheduling,
        kilna_lib::release::ScheduledRelease,
        kilna_lib::layout::Placement,
        kilna_lib::layout::Move,
        kilna_lib::layout::ShiftPlan,
        kilna_lib::time_off::TimeOff,
        kilna_lib::time_off::NewTimeOff,
        kilna_lib::time_off::TimeOffPatch,
        kilna_lib::pairing::Pair,
        kilna_lib::pairing::NewPairing,
        kilna_lib::pairing::Places,
        kilna_lib::calibration::Calibration,
        kilna_lib::margin::MarginNote,
        kilna_lib::margin::PlacedNote,
        kilna_lib::margin::NewMarginNote,
        kilna_lib::margin::MarginNotePatch,
        kilna_lib::mixtape::MixtapeItem,
        kilna_lib::mixtape::Mixtape,
        kilna_lib::mixtape::NewMixtape,
        kilna_lib::mixtape::MixtapePatch,
        kilna_lib::work_plan::WorkPlan,
        kilna_lib::wikilinks::WikiReport,
        kilna_lib::wikilinks::Unresolved,
        kilna_lib::work_plan::NewWorkPlan,
        kilna_lib::work_plan::WorkPlanPatch,
        kilna_lib::actions::work_plan::Fulfilled,
        kilna_lib::actions::release::UnreadyWarnings,
        // collections.rs
        kilna_lib::collection::Collection,
        kilna_lib::collection::NewCollection,
        kilna_lib::collection::CollectionPatch,
        // links.rs
        kilna_lib::link::Links,
        kilna_lib::link::NewLink,
        kilna_lib::link::Link,
        kilna_lib::publication::Publications,
        // scenes.rs
        kilna_lib::scene::Scene,
        kilna_lib::scene::NewScene,
        kilna_lib::scene::ScenePatch,
        kilna_lib::scene_note::SceneNote,
        kilna_lib::scene_frame::SceneFrame,
        kilna_lib::cover::read::SceneFrameView,
        // cuts.rs
        kilna_lib::cut::Cut,
        kilna_lib::cut::NewCut,
        kilna_lib::cut::CutPatch,
        kilna_lib::cut::Shot,
        kilna_lib::short::ShortView,
        kilna_lib::short::Layer,
        kilna_lib::parts::DonorParts,
        kilna_lib::parts::OfferedPart,
        kilna_lib::parts::PartSource,
        kilna_lib::parts::TakenStretch,
        kilna_lib::parts::HearingState,
        kilna_lib::plan_import::ImportedPlan,
        kilna_lib::plan_import::ImportProblem,
        kilna_lib::plan_import::ImportReason,
        kilna_lib::report::WeekReport,
        kilna_lib::report::Touched,
        kilna_lib::report::SinceVisit,
        // assets.rs
        kilna_lib::asset::NewAsset,
        // search.rs
        kilna_lib::search::Hit,
        // journal.rs
        kilna_lib::journal::Entry,
        // trash.rs
        kilna_lib::trash::Deletion,
        kilna_lib::undo::Undoable,
        kilna_lib::undo::UndoOffer,
        kilna_lib::undo::aside::WorkChange,
        kilna_lib::cut_history::CutsBefore,
        // assistant.rs
        kilna_lib::assistant::cli::Availability,
        kilna_lib::assistant::settings::AssistantSettings,
        kilna_lib::assistant::settings::RunSees,
        kilna_lib::assistant::apply::WaitingScore,
        kilna_lib::assistant::ChatSummary,
        kilna_lib::assistant::NewChat,
        kilna_lib::assistant::Chat,
        kilna_lib::assistant::told::QuestionPart,
        kilna_lib::assistant::told::QuestionSight,
        kilna_lib::assistant::Transcript,
        kilna_lib::assistant::StarredAnswer,
        kilna_lib::actions::proposal::Overrides,
        kilna_lib::actions::proposal::Outcome,
        kilna_lib::assistant::apply::Pending,
        kilna_lib::commands::assistant::QueuedProposal,
        kilna_lib::actions::proposal::ProposalReview,
        kilna_lib::actions::proposal::Part,
        // telegram.rs
        kilna_lib::commands::telegram::TelegramState,
        kilna_lib::commands::telegram::TelegramCode,
        kilna_lib::telegram::TelegramSources,
        // notices.rs
        kilna_lib::notices::Notice,
        kilna_lib::notices::Seen,
        kilna_lib::assistant::apply::CommentProposal,
        kilna_lib::assistant::run::Run,
        kilna_lib::assistant::run::Emission,
        kilna_lib::assistant::task::Composed,
        kilna_lib::assistant::task::PhraseAsked,
        kilna_lib::commands::assistant::TaskAbout,
        kilna_lib::commands::assistant::StartedTask,
        kilna_lib::commands::assistant::PhraseTasks,
        kilna_lib::commands::assistant::PhraseBatch,
        kilna_lib::commands::assistant::PhrasesPreview,
        kilna_lib::commands::assistant::TaskQueue,
        kilna_lib::commands::assistant::StartedBatch,
        kilna_lib::actions::Skipped,
        kilna_lib::assistant::spend::Spend,
        kilna_lib::assistant::spend::ModelCost,
        kilna_lib::assistant::spend::SpendCheck,
        // activity.rs and the tray
        kilna_lib::activity::Activity,
        kilna_lib::tray::TrayWords,
        kilna_lib::commands::refusal::StartRefusal,
        kilna_lib::refusal::RefusalWords,
        kilna_lib::commands::messages::Message,
        kilna_lib::commands::messages::Press,
        // data.rs
        kilna_lib::exchange::export::ExportReport,
        kilna_lib::commands::data::ChatPage,
        kilna_lib::exchange::package::PackageReport,
        kilna_lib::commands::data::WorkPage,
        kilna_lib::exchange::parcel::PackedParcel,
        kilna_lib::exchange::intake::IntakeRequest,
        kilna_lib::exchange::intake::IntakeFound,
        kilna_lib::exchange::intake::IntakeBrought,
        kilna_lib::plugin::manifest::Reads,
        kilna_lib::plugin_check::CheckVerdict,
        kilna_lib::plugin_check::CheckLine,
        kilna_lib::plugin_check::CheckAsked,
        kilna_lib::plugin_check::CheckStanding,
        kilna_lib::plugin_check::CheckAnswer,
        kilna_lib::plugin::Found,
        kilna_lib::plugin::manifest::Place,
        kilna_lib::commands::finds::PluginRead,
        kilna_lib::commands::finds::PluginWrote,
        kilna_lib::commands::finds::FindsSurvey,
        kilna_lib::exchange::finds::Find,
        kilna_lib::exchange::finds::ChosenFind,
        kilna_lib::exchange::finds::FindsKept,
        kilna_lib::exchange::import::ImportReport,
        // upkeep.rs
        kilna_lib::exchange::backup::KeptBackup,
        kilna_lib::upkeep::Storage,
        kilna_lib::upkeep::Compacted,
        kilna_lib::upkeep::Examination,
        kilna_lib::upkeep::SetAside,
        kilna_lib::commands::upkeep::HistoryKeeping,
        kilna_lib::commands::upkeep::Restored,
        kilna_lib::commands::cloud_copies::SpaceCopies,
        kilna_lib::commands::cloud_copies::SpaceCopy,
        kilna_lib::commands::cloud_copies::CopyGoing,
        // plugins.rs
        kilna_lib::plugin::manifest::Plugin,
        kilna_lib::plugin::manifest::Target,
        kilna_lib::commands::plugins::PluginReply,
        // publish.rs
        kilna_lib::commands::publish::PublishPreview,
        kilna_lib::commands::publish::Published,
        kilna_lib::commands::publish::PublisherAccount,
        kilna_lib::commands::publish::FoundLinks,
        kilna_lib::commands::publish::FoundLink,
        kilna_lib::commands::publish::KeptLink,
        kilna_lib::commands::publish::KeptLinks,
        kilna_lib::commands::numbers::NumbersRead,
        // availability.rs
        kilna_lib::commands::availability::AvailabilityRead,
        // channel_playlists.rs
        kilna_lib::playlist::channel::ChannelApart,
        kilna_lib::playlist::channel::Settled,
        kilna_lib::playlist::channel::Desired,
        kilna_lib::commands::channel_playlists::ChannelRun,
        kilna_lib::commands::comments::CommentsRead,
        kilna_lib::commands::pins::PinsRun,
        kilna_lib::commands::pins::PinnedComment,
        kilna_lib::commands::pins::PinChoice,
        kilna_lib::build::BuildSources,
        kilna_lib::build::Endings,
        kilna_lib::actions::plugin::FileSubject,
        kilna_lib::commands::plugins::PluginProgress,
        kilna_lib::plugin::PluginCandidate,
        kilna_lib::plugin::settings::PluginMonthQuota,
        kilna_lib::take::Take,
        kilna_lib::actions::take::Kept,
        kilna_lib::commands::plugins::WorkTakes,
        kilna_lib::work::media::WorkMedia,
        kilna_lib::actions::media::MediaRole,
        kilna_lib::actions::media::TakenMedia,
        kilna_lib::receiver::ReceiverSettings,
        kilna_lib::receiver::ArmedReceiver,
        kilna_lib::receiver::ReceiverFound,
        kilna_lib::receiver::ReceiverEnded,
        kilna_lib::matcher::MatchedBy,
        kilna_lib::matcher::MediaMatch,
        kilna_lib::studio::StudioItem,
        kilna_lib::analytics::AnalyticsRow,
        kilna_lib::diagnostics::Diagnostics,
        kilna_lib::releases::UpdateCheck,
        kilna_lib::releases::Channel,
        kilna_lib::commands::updates::UpdateChannel,
        kilna_lib::commands::self_update::NewKilna,
        kilna_lib::commands::updates::Update,
        kilna_lib::analytics::AnalyticsImport,
        kilna_lib::analytics::WhatWorked,
        kilna_lib::studio::StudioSkip,
        kilna_lib::studio::StudioPack,
        kilna_lib::commands::studio::StudioDone,
        kilna_lib::background::WentOut,
        kilna_lib::background::Told,
        kilna_lib::commands::background::Background,
        kilna_lib::commands::matcher::MediaPick,
        kilna_lib::commands::matcher::MediaBatchReport,
        kilna_lib::commands::matcher::MediaBatchFailure,
        kilna_lib::assistant::apply::MediaAnswer,
        kilna_lib::commands::plugins::PluginBatchItem,
        kilna_lib::commands::plugins::PluginBatchReport,
        kilna_lib::plugin::PluginQuota,
        // a period laid out ahead (v0.152)
        kilna_lib::period::PeriodSlot,
        kilna_lib::period::PeriodMonth,
        kilna_lib::period::PeriodPlan,
        kilna_lib::actions::period::PeriodDraft,
        kilna_lib::actions::period::PeriodMonthLayout,
        kilna_lib::actions::period::PeriodLayout,
        kilna_lib::actions::period::PeriodMade,
        // canon quotas and banks (v0.151)
        kilna_lib::canon::quota::Metric,
        kilna_lib::canon::quota::Scope,
        kilna_lib::canon::quota::Severity,
        kilna_lib::canon::quota::QuotaSubject,
        kilna_lib::canon::quota::QuotaFinding,
        kilna_lib::canon::quota::QuotaReport,
        kilna_lib::canon::bank::BankUse,
        kilna_lib::canon::bank::BankState,
        kilna_lib::assistant::proposal::MonthItem,
        kilna_lib::assistant::proposal::MonthTerm,
        kilna_lib::checklist::ProposalCheck,
        kilna_lib::canon::pool::BankOffer,
        kilna_lib::checklist::BankTaken,
        kilna_lib::checklist::TermSaid,
        // batches going, and the pictures a batch of screenshots is (v0.178)
        kilna_lib::batch::Batch,
        kilna_lib::commands::assistant::PastedShot,
        // error.rs - carried inside `Skipped` and every refusal reason
        kilna_lib::error::Reason,
    };

    Ok(())
}

/// Every file under `dir`, relative to it, with its contents. `\r\n` is
/// folded to `\n` so a Windows checkout of the committed copy compares equal
/// to what this process just wrote.
fn read_tree(dir: &Path) -> std::collections::BTreeMap<PathBuf, String> {
    let mut out = std::collections::BTreeMap::new();
    if !dir.exists() {
        return out;
    }
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        for entry in std::fs::read_dir(&current).expect("the directory is readable") {
            let entry = entry.expect("a directory entry reads");
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else {
                let relative = path.strip_prefix(dir).expect("under dir").to_path_buf();
                let text = std::fs::read_to_string(&path)
                    .unwrap_or_default()
                    .replace("\r\n", "\n");
                out.insert(relative, text);
            }
        }
    }
    out
}

#[test]
fn the_generated_bindings_match_the_types_that_cross_ipc() {
    let bless = std::env::var_os("KILNA_BLESS").is_some();
    let committed_dir = generated_dir();

    if bless {
        // Deleted first, so a type that stopped crossing the wire actually
        // leaves - `export_all` only ever adds files, it never removes one.
        if committed_dir.exists() {
            std::fs::remove_dir_all(&committed_dir)
                .expect("the generated directory can be removed");
        }
        std::fs::create_dir_all(&committed_dir).expect("the generated directory can be made");
        export_all(&committed_dir).expect("the types export");
        return;
    }

    let fresh = tempfile::tempdir().expect("a temporary directory is available");
    export_all(fresh.path()).expect("the types export");

    let expected = read_tree(fresh.path());
    let committed = read_tree(&committed_dir);

    let expected_paths: BTreeSet<&PathBuf> = expected.keys().collect();
    let committed_paths: BTreeSet<&PathBuf> = committed.keys().collect();

    let missing: Vec<&PathBuf> = expected_paths
        .difference(&committed_paths)
        .copied()
        .collect();
    let extra: Vec<&PathBuf> = committed_paths
        .difference(&expected_paths)
        .copied()
        .collect();
    let different: Vec<&PathBuf> = expected_paths
        .intersection(&committed_paths)
        .copied()
        .filter(|path| expected[*path] != committed[*path])
        .collect();

    assert!(
        missing.is_empty() && extra.is_empty() && different.is_empty(),
        "src/lib/api/generated/ no longer matches the types that cross IPC.\n\
         missing: {missing:?}\nextra: {extra:?}\ndifferent: {different:?}\n\
         Write it again with `KILNA_BLESS=1 cargo test --test bindings`."
    );
}

/// The root list above is written by hand, so it is held to the commands: a
/// type named in any command's signature that has no generated file is a
/// type the window would have to write by hand again - the drift this file
/// exists against, come back through a new command.
#[test]
fn every_type_a_command_names_is_generated() {
    // While the other test is rewriting the folder it reads a half-written
    // one; the plain run that follows a bless is the one that counts.
    if std::env::var_os("KILNA_BLESS").is_some() {
        return;
    }
    // Names in signatures that are not the wire's: Tauri's and std's.
    // `Response` is Tauri's raw answer - bytes, which arrive in the window as
    // an `ArrayBuffer` and have no shape to generate. `Launch` is managed state
    // like `AppState`: the link the start was handed, kept for the window.
    const NOT_ON_THE_WIRE: [&str; 17] = [
        "State",
        "AppState",
        "AppHandle",
        // The window a command acts on, handed in by Tauri (v0.202).
        "WebviewWindow",
        "Launch",
        // What waits for the window, managed state too (v1.13).
        "Outbox",
        // The bot, which the window never sees whole.
        "Telegram",
        // What stands in place of the state in a kilna that did not start.
        "Refused",
        "Result",
        "Option",
        "Vec",
        "String",
        "BTreeMap",
        "BTreeSet",
        "Value",
        "Response",
        // The raw request of a command that takes bytes as its body (v0.243).
        "Request",
    ];
    let commands_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/commands");
    let generated: BTreeSet<String> = read_tree(&generated_dir())
        .keys()
        .filter_map(|path| {
            path.file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
        })
        .collect();

    let mut named = BTreeSet::new();
    for entry in std::fs::read_dir(&commands_dir).expect("the commands are readable") {
        let path = entry.expect("an entry").path();
        // A command's own folder holds its tests, which declare no command.
        if path.extension().is_none_or(|extension| extension != "rs") {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("a command file reads");
        for (at, _) in text.match_indices("#[tauri::command") {
            let Some(open) = text[at..].find("pub fn ").map(|offset| at + offset) else {
                continue;
            };
            let Some(body) = text[open..].find('{').map(|offset| open + offset) else {
                continue;
            };
            let signature = &text[open..body];
            for word in signature.split(|c: char| !(c.is_alphanumeric() || c == '_')) {
                if word.starts_with(|c: char| c.is_ascii_uppercase())
                    && !NOT_ON_THE_WIRE.contains(&word)
                {
                    named.insert(word.to_owned());
                }
            }
        }
    }
    // The scan's watchdog: commands name dozens of types.
    assert!(
        named.len() >= 40,
        "read only {} type names from the commands",
        named.len()
    );

    let missing: Vec<&String> = named.difference(&generated).collect();
    assert!(
        missing.is_empty(),
        "these types cross IPC in a command's signature but are not generated: {missing:?}
         Derive `ts_rs::TS` on each, add it to `export_all`, and bless."
    );
}

/// The serde attributes that make a type write something other than its
/// fields: a binding generated from the fields would then lie about the
/// wire. ts-rs warned of every serde attribute it does not read - most of
/// them only change how a value is read (`deserialize_with`, `from`), which
/// the binding rightly ignores - and the warnings for those buried any
/// that mattered, so they are off (`no-serde-warnings`) and this test
/// refuses the ones that matter instead, wherever they are written.
const WRITES_PAST_THE_FIELDS: [&str; 4] = ["serialize_with", "into", "remote", "getter"];

#[test]
fn no_type_writes_past_the_shape_its_binding_says() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let files: Vec<(PathBuf, String)> = read_tree(&src)
        .into_iter()
        .filter(|(path, _)| path.extension().is_some_and(|ext| ext == "rs"))
        .collect();
    let mut attributes = 0;
    let mut found = Vec::new();
    for (path, text) in &files {
        for (at, _) in text.match_indices("#[serde(") {
            let end = text[at..]
                .find(")]")
                .map_or(text.len(), |offset| at + offset);
            attributes += 1;
            let keys = text[at + "#[serde(".len()..end]
                .split(',')
                .filter_map(|part| part.split('=').next())
                .map(str::trim);
            for key in keys {
                if WRITES_PAST_THE_FIELDS.contains(&key) {
                    let line = text[..at].lines().count() + 1;
                    found.push(format!(
                        "src/{}:{line} `{key}`",
                        path.to_string_lossy().replace('\\', "/")
                    ));
                }
            }
        }
    }
    // The scan's watchdog: the crate writes hundreds of serde attributes.
    assert!(
        files.len() >= 100 && attributes >= 200,
        "read only {} files and {attributes} serde attributes under src/",
        files.len()
    );
    assert!(
        found.is_empty(),
        "these serde attributes change what a type writes, which its binding \
         would not show - give the type `#[ts(as = ...)]` or `#[ts(type = ...)]` \
         and widen this test, or write the type another way: {found:#?}"
    );
}

/// The fields of the types that only go out whose binding says "absent when
/// there is none" and which are written as `null` all the same. The window
/// asks such a field `=== undefined` and is answered no: every profile kilna
/// ships was called the person's own in the change of base (v1.40).
fn absent_fields_written_as_null(text: &str) -> (usize, Vec<String>) {
    let mut outgoing = 0;
    let mut found = Vec::new();
    // The attributes over the line being read, and the struct it stands in:
    // its name, and whether all its options are said to be absent.
    let mut attributes = String::new();
    let mut inside: Option<(String, bool)> = None;
    for line in text.lines() {
        let said = line.trim();
        if said.starts_with("//") {
            continue;
        }
        if line.starts_with('}') {
            inside = None;
            attributes.clear();
        } else if said.starts_with("#[")
            || attributes.matches('[').count() > attributes.matches(']').count()
        {
            attributes.push_str(said);
        } else if let Some((name, whole)) = &inside {
            let own = attributes.contains("ts(optional)") || attributes.contains("ts(optional,");
            if (*whole || own)
                && said.contains(": Option<")
                && !attributes.contains("skip_serializing_if")
            {
                let field = said.split(':').next().unwrap_or(said);
                found.push(format!("{name}.{}", field.trim_start_matches("pub ")));
            }
            attributes.clear();
        } else {
            if let Some(name) = said.strip_prefix("pub struct ")
                && said.ends_with('{')
                && attributes.contains("ts_rs::TS")
                && attributes.contains(" Serialize")
                && !attributes.contains("Deserialize")
            {
                outgoing += 1;
                let whole = attributes.contains("optional_fields")
                    && !attributes.contains("optional_fields = nullable");
                inside = Some((name.trim_end_matches(" {").to_owned(), whole));
            }
            attributes.clear();
        }
    }
    (outgoing, found)
}

#[test]
fn a_field_said_to_be_absent_is_left_out_of_what_is_written() {
    let caught = absent_fields_written_as_null(
        "#[derive(Debug, Serialize, ts_rs::TS)]\n\
         #[ts(optional_fields)]\n\
         pub struct Offer {\n\
             /// The type it is.\n\
             pub type_id: Option<String>,\n\
             #[serde(skip_serializing_if = \"Option::is_none\")]\n\
             pub day: Option<String>,\n\
         }\n",
    );
    assert_eq!(caught, (1, vec!["Offer.type_id".to_owned()]), "the guard");

    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut outgoing = 0;
    let mut found = Vec::new();
    for (path, text) in read_tree(&src) {
        if path.extension().is_some_and(|ext| ext == "rs") {
            let (types, fields) = absent_fields_written_as_null(&text);
            outgoing += types;
            found.extend(fields);
        }
    }
    assert!(outgoing >= 100, "read only {outgoing} types that go out");
    assert!(
        found.is_empty(),
        "these fields are bound as absent and written as null - give each \
         `skip_serializing_if`, or bind it `optional = nullable`: {found:#?}"
    );
}
