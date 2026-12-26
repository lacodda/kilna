use rusqlite::Connection;

use crate::error::{Error, Result};

/// One versioned schema step. Migrations are embedded in the binary so that a
/// workspace can always be upgraded by the build that opens it.
pub struct Migration {
    pub version: i64,
    pub name: &'static str,
    pub sql: &'static str,
    /// Whether the step rebuilds a table: SQLite cannot change a column's
    /// constraint in place, so the table is written anew, its rows copied
    /// across and the old one dropped. Foreign keys are off while it runs -
    /// with them on, dropping the old table would delete every row that
    /// points at it - and checked whole before the step commits.
    pub rebuilds: bool,
}

/// Ordered by version; never edited once released, only appended to.
pub const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "core_schema",
        sql: include_str!("../../migrations/0001_core_schema.sql"),
        rebuilds: false,
    },
    Migration {
        version: 2,
        name: "chat",
        sql: include_str!("../../migrations/0002_chat.sql"),
        rebuilds: false,
    },
    Migration {
        version: 3,
        name: "trash",
        sql: include_str!("../../migrations/0003_trash.sql"),
        rebuilds: false,
    },
    Migration {
        version: 4,
        name: "journal",
        sql: include_str!("../../migrations/0004_journal.sql"),
        rebuilds: false,
    },
    Migration {
        version: 5,
        name: "status_pin",
        sql: include_str!("../../migrations/0005_status_pin.sql"),
        rebuilds: false,
    },
    Migration {
        version: 6,
        name: "slot_pin",
        sql: include_str!("../../migrations/0006_slot_pin.sql"),
        rebuilds: false,
    },
    Migration {
        version: 7,
        name: "chat_run",
        sql: include_str!("../../migrations/0007_chat_run.sql"),
        rebuilds: false,
    },
    Migration {
        version: 8,
        name: "chat_waiting",
        sql: include_str!("../../migrations/0008_chat_waiting.sql"),
        rebuilds: false,
    },
    Migration {
        version: 9,
        name: "focus_board",
        sql: include_str!("../../migrations/0009_focus_board.sql"),
        rebuilds: false,
    },
    Migration {
        version: 10,
        name: "work_tags_and_marks",
        sql: include_str!("../../migrations/0010_work_tags_and_marks.sql"),
        rebuilds: false,
    },
    Migration {
        version: 11,
        name: "tombstones_and_field_clocks",
        sql: include_str!("../../migrations/0011_tombstones_and_field_clocks.sql"),
        rebuilds: false,
    },
    Migration {
        version: 12,
        name: "scoring_and_release_model",
        sql: include_str!("../../migrations/0012_scoring_and_release_model.sql"),
        rebuilds: false,
    },
    Migration {
        version: 13,
        name: "operation_log",
        sql: include_str!("../../migrations/0013_operation_log.sql"),
        rebuilds: false,
    },
    Migration {
        version: 14,
        name: "version_body_clock",
        sql: include_str!("../../migrations/0014_version_body_clock.sql"),
        rebuilds: false,
    },
    Migration {
        version: 15,
        name: "work_link",
        sql: include_str!("../../migrations/0015_work_link.sql"),
        rebuilds: false,
    },
    Migration {
        version: 16,
        name: "scene",
        sql: include_str!("../../migrations/0016_scene.sql"),
        rebuilds: false,
    },
    Migration {
        version: 17,
        name: "chat_action",
        sql: include_str!("../../migrations/0017_chat_action.sql"),
        rebuilds: false,
    },
    Migration {
        version: 18,
        name: "duration_in_seconds",
        sql: include_str!("../../migrations/0018_duration_in_seconds.sql"),
        rebuilds: false,
    },
    Migration {
        version: 19,
        name: "scene_note",
        sql: include_str!("../../migrations/0019_scene_note.sql"),
        rebuilds: false,
    },
    Migration {
        version: 20,
        name: "asset_profile_and_origin",
        sql: include_str!("../../migrations/0020_asset_profile_and_origin.sql"),
        rebuilds: false,
    },
    Migration {
        version: 21,
        name: "scene_frame",
        sql: include_str!("../../migrations/0021_scene_frame.sql"),
        rebuilds: false,
    },
    Migration {
        version: 22,
        name: "scene_media_kind",
        sql: include_str!("../../migrations/0022_scene_media_kind.sql"),
        rebuilds: false,
    },
    Migration {
        version: 23,
        name: "stage_and_search_index",
        sql: include_str!("../../migrations/0023_stage_and_search_index.sql"),
        rebuilds: false,
    },
    Migration {
        version: 24,
        name: "cut",
        sql: include_str!("../../migrations/0024_cut.sql"),
        rebuilds: false,
    },
    Migration {
        version: 25,
        name: "final_stage",
        sql: include_str!("../../migrations/0025_final_stage.sql"),
        rebuilds: false,
    },
    Migration {
        version: 26,
        name: "style_brick",
        sql: include_str!("../../migrations/0026_style_brick.sql"),
        rebuilds: false,
    },
    Migration {
        version: 27,
        name: "comment",
        sql: include_str!("../../migrations/0027_comment.sql"),
        rebuilds: false,
    },
    Migration {
        version: 28,
        name: "style_brick_restore",
        sql: include_str!("../../migrations/0028_style_brick_restore.sql"),
        rebuilds: false,
    },
    Migration {
        version: 29,
        name: "canon",
        sql: include_str!("../../migrations/0029_canon.sql"),
        rebuilds: false,
    },
    Migration {
        version: 30,
        name: "register",
        sql: include_str!("../../migrations/0030_register.sql"),
        rebuilds: false,
    },
    Migration {
        version: 31,
        name: "frame",
        sql: include_str!("../../migrations/0031_frame.sql"),
        rebuilds: false,
    },
    Migration {
        version: 32,
        name: "style_set",
        sql: include_str!("../../migrations/0032_style_set.sql"),
        rebuilds: false,
    },
    Migration {
        version: 33,
        name: "scene_framing",
        sql: include_str!("../../migrations/0033_scene_framing.sql"),
        rebuilds: false,
    },
    Migration {
        version: 34,
        name: "cover_idea",
        sql: include_str!("../../migrations/0034_cover_idea.sql"),
        rebuilds: false,
    },
    Migration {
        version: 35,
        name: "word_and_release",
        sql: include_str!("../../migrations/0035_word_and_release.sql"),
        rebuilds: true,
    },
    Migration {
        version: 36,
        name: "media_root",
        sql: include_str!("../../migrations/0036_media_root.sql"),
        rebuilds: false,
    },
    Migration {
        version: 37,
        name: "brick_explanation",
        sql: include_str!("../../migrations/0037_brick_explanation.sql"),
        rebuilds: false,
    },
    Migration {
        version: 38,
        name: "trial",
        sql: include_str!("../../migrations/0038_trial.sql"),
        rebuilds: false,
    },
    Migration {
        version: 39,
        name: "time_off",
        sql: include_str!("../../migrations/0039_time_off.sql"),
        rebuilds: false,
    },
    Migration {
        version: 40,
        name: "two_shelves",
        sql: include_str!("../../migrations/0040_two_shelves.sql"),
        rebuilds: true,
    },
    Migration {
        version: 41,
        name: "search_by_key",
        sql: include_str!("../../migrations/0041_search_by_key.sql"),
        rebuilds: false,
    },
    Migration {
        version: 42,
        name: "board_card",
        sql: include_str!("../../migrations/0042_board_card.sql"),
        rebuilds: false,
    },
    Migration {
        version: 43,
        name: "library",
        sql: include_str!("../../migrations/0043_library.sql"),
        rebuilds: false,
    },
    Migration {
        version: 44,
        name: "main_version",
        sql: include_str!("../../migrations/0044_main_version.sql"),
        rebuilds: false,
    },
    Migration {
        version: 45,
        name: "work_ordinal_and_file",
        sql: include_str!("../../migrations/0045_work_ordinal_and_file.sql"),
        rebuilds: false,
    },
    Migration {
        version: 46,
        name: "donor_map",
        sql: include_str!("../../migrations/0046_donor_map.sql"),
        rebuilds: false,
    },
    Migration {
        version: 47,
        name: "message_star",
        sql: include_str!("../../migrations/0047_message_star.sql"),
        rebuilds: false,
    },
    Migration {
        version: 48,
        name: "spend",
        sql: include_str!("../../migrations/0048_spend.sql"),
        rebuilds: false,
    },
    Migration {
        version: 49,
        name: "settings_and_plugins",
        sql: include_str!("../../migrations/0049_settings_and_plugins.sql"),
        rebuilds: false,
    },
    Migration {
        version: 50,
        name: "spaces",
        sql: include_str!("../../migrations/0050_spaces.sql"),
        rebuilds: false,
    },
    Migration {
        version: 51,
        name: "scene_layer",
        sql: include_str!("../../migrations/0051_scene_layer.sql"),
        rebuilds: false,
    },
    Migration {
        version: 52,
        name: "operation_gesture",
        sql: include_str!("../../migrations/0052_operation_gesture.sql"),
        rebuilds: false,
    },
    Migration {
        version: 53,
        name: "five_stages",
        sql: include_str!("../../migrations/0053_five_stages.sql"),
        rebuilds: false,
    },
    Migration {
        version: 54,
        name: "work_vibe",
        sql: include_str!("../../migrations/0054_work_vibe.sql"),
        rebuilds: false,
    },
    Migration {
        version: 55,
        name: "shipped_entry",
        sql: include_str!("../../migrations/0055_shipped_entry.sql"),
        rebuilds: false,
    },
    Migration {
        version: 56,
        name: "style_source",
        sql: include_str!("../../migrations/0056_style_source.sql"),
        rebuilds: false,
    },
    Migration {
        version: 57,
        name: "style_favorite",
        sql: include_str!("../../migrations/0057_style_favorite.sql"),
        rebuilds: false,
    },
    Migration {
        version: 58,
        name: "style_contract",
        sql: include_str!("../../migrations/0058_style_contract.sql"),
        rebuilds: false,
    },
    Migration {
        version: 59,
        name: "scene_layers",
        sql: include_str!("../../migrations/0059_scene_layers.sql"),
        rebuilds: false,
    },
    Migration {
        version: 60,
        name: "work_plan",
        sql: include_str!("../../migrations/0060_work_plan.sql"),
        rebuilds: false,
    },
    Migration {
        version: 61,
        name: "note_origin",
        sql: include_str!("../../migrations/0061_note_origin.sql"),
        rebuilds: false,
    },
    Migration {
        version: 62,
        name: "term_scope",
        sql: include_str!("../../migrations/0062_term_scope.sql"),
        rebuilds: false,
    },
    Migration {
        version: 63,
        name: "score_judged_text",
        sql: include_str!("../../migrations/0063_score_judged_text.sql"),
        rebuilds: false,
    },
    Migration {
        version: 64,
        name: "deletion_folder",
        sql: include_str!("../../migrations/0064_deletion_folder.sql"),
        rebuilds: false,
    },
    Migration {
        version: 65,
        name: "style_framing",
        sql: include_str!("../../migrations/0065_style_framing.sql"),
        rebuilds: false,
    },
    Migration {
        version: 66,
        name: "scene_staging",
        sql: include_str!("../../migrations/0066_scene_staging.sql"),
        rebuilds: false,
    },
    Migration {
        version: 67,
        name: "file_index",
        sql: include_str!("../../migrations/0067_file_index.sql"),
        rebuilds: false,
    },
    Migration {
        version: 68,
        name: "cloud",
        sql: include_str!("../../migrations/0068_cloud.sql"),
        rebuilds: false,
    },
    Migration {
        version: 69,
        name: "version_edited_at",
        sql: include_str!("../../migrations/0069_version_edited_at.sql"),
        rebuilds: false,
    },
    Migration {
        version: 70,
        name: "cover_idea_proposal",
        sql: include_str!("../../migrations/0070_cover_idea_proposal.sql"),
        rebuilds: false,
    },
    Migration {
        version: 71,
        name: "cloud_picture",
        sql: include_str!("../../migrations/0071_cloud_picture.sql"),
        rebuilds: false,
    },
    Migration {
        version: 72,
        name: "comment_source",
        sql: include_str!("../../migrations/0072_comment_source.sql"),
        rebuilds: false,
    },
    Migration {
        version: 73,
        name: "gesture_name",
        sql: include_str!("../../migrations/0073_gesture_name.sql"),
        rebuilds: false,
    },
    Migration {
        version: 74,
        name: "take",
        sql: include_str!("../../migrations/0074_take.sql"),
        rebuilds: false,
    },
    Migration {
        version: 75,
        name: "cover_chosen_at",
        sql: include_str!("../../migrations/0075_cover_chosen_at.sql"),
        rebuilds: false,
    },
    Migration {
        version: 76,
        name: "phrase_aside",
        sql: include_str!("../../migrations/0076_phrase_aside.sql"),
        rebuilds: false,
    },
    Migration {
        version: 77,
        name: "search_terms",
        sql: include_str!("../../migrations/0077_search_terms.sql"),
        rebuilds: false,
    },
    Migration {
        version: 78,
        name: "release_availability",
        sql: include_str!("../../migrations/0078_release_availability.sql"),
        rebuilds: false,
    },
    Migration {
        version: 79,
        name: "playlists",
        sql: include_str!("../../migrations/0079_playlists.sql"),
        rebuilds: false,
    },
    Migration {
        version: 80,
        name: "channel_playlists",
        sql: include_str!("../../migrations/0080_channel_playlists.sql"),
        rebuilds: false,
    },
    Migration {
        version: 81,
        name: "cloud_move",
        sql: include_str!("../../migrations/0081_cloud_move.sql"),
        // No row points at a transfer, so it is written anew with the keys
        // checked as it goes: every row copied still names its profile.
        rebuilds: false,
    },
    Migration {
        version: 82,
        name: "pictures_as_webp",
        sql: include_str!("../../migrations/0082_pictures_as_webp.sql"),
        // The transfer table again, as in 0081: nothing points at it.
        rebuilds: false,
    },
    Migration {
        version: 83,
        name: "cloud_pause",
        sql: include_str!("../../migrations/0083_cloud_pause.sql"),
        rebuilds: false,
    },
    Migration {
        version: 84,
        name: "style_is_an_image_style",
        sql: include_str!("../../migrations/0084_style_is_an_image_style.sql"),
        rebuilds: false,
    },
    Migration {
        version: 85,
        name: "short_build",
        sql: include_str!("../../migrations/0085_short_build.sql"),
        rebuilds: false,
    },
    Migration {
        version: 86,
        name: "idea_picture",
        sql: include_str!("../../migrations/0086_idea_picture.sql"),
        rebuilds: false,
    },
    Migration {
        version: 87,
        name: "style_facets",
        sql: include_str!("../../migrations/0087_style_facets.sql"),
        rebuilds: false,
    },
    Migration {
        version: 88,
        name: "characters",
        sql: include_str!("../../migrations/0088_characters.sql"),
        rebuilds: false,
    },
    Migration {
        version: 89,
        name: "playlist_groups",
        sql: include_str!("../../migrations/0089_playlist_groups.sql"),
        rebuilds: false,
    },
    Migration {
        version: 90,
        name: "cloud_place",
        sql: include_str!("../../migrations/0090_cloud_place.sql"),
        rebuilds: false,
    },
    Migration {
        version: 91,
        name: "phrase_dna_out",
        sql: include_str!("../../migrations/0091_phrase_dna_out.sql"),
        rebuilds: false,
    },
    Migration {
        version: 92,
        name: "mixtape",
        sql: include_str!("../../migrations/0092_mixtape.sql"),
        rebuilds: false,
    },
    Migration {
        version: 93,
        name: "margin_note",
        sql: include_str!("../../migrations/0093_margin_note.sql"),
        rebuilds: false,
    },
    Migration {
        version: 94,
        name: "gathered_word",
        sql: include_str!("../../migrations/0094_gathered_word.sql"),
        rebuilds: false,
    },
    Migration {
        version: 95,
        name: "chat_against",
        sql: include_str!("../../migrations/0095_chat_against.sql"),
        rebuilds: false,
    },
    Migration {
        version: 96,
        name: "pairing",
        sql: include_str!("../../migrations/0096_pairing.sql"),
        rebuilds: false,
    },
    Migration {
        version: 97,
        name: "run_model",
        sql: include_str!("../../migrations/0097_run_model.sql"),
        rebuilds: false,
    },
    Migration {
        version: 98,
        name: "chat_told",
        sql: include_str!("../../migrations/0098_chat_told.sql"),
        rebuilds: false,
    },
    Migration {
        version: 99,
        name: "profile_type",
        sql: include_str!("../../migrations/0099_profile_type.sql"),
        rebuilds: false,
    },
    Migration {
        version: 100,
        name: "plugin_check",
        sql: include_str!("../../migrations/0100_plugin_check.sql"),
        rebuilds: false,
    },
];

/// The steps of the application's own database (`app.db`, ADR 0077): what
/// this machine knows about the spaces it has opened, and the settings that
/// are the person's whatever space is open. Numbered apart from a space's: the
/// two files never meet, and each says its own version.
pub const APP_MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "spaces",
        sql: include_str!("../../app-migrations/0001_spaces.sql"),
        rebuilds: false,
    },
    Migration {
        version: 2,
        name: "space_types",
        sql: include_str!("../../app-migrations/0002_space_types.sql"),
        rebuilds: false,
    },
    Migration {
        version: 3,
        name: "auto_score",
        sql: include_str!("../../app-migrations/0003_auto_score.sql"),
        rebuilds: false,
    },
    Migration {
        version: 4,
        name: "welcome",
        sql: include_str!("../../app-migrations/0004_welcome.sql"),
        rebuilds: false,
    },
    Migration {
        version: 5,
        name: "style_registry",
        sql: include_str!("../../app-migrations/0005_style_registry.sql"),
        rebuilds: false,
    },
    Migration {
        version: 6,
        name: "registry_cache",
        sql: include_str!("../../app-migrations/0006_registry_cache.sql"),
        rebuilds: false,
    },
    Migration {
        version: 7,
        name: "notices",
        sql: include_str!("../../app-migrations/0007_notices.sql"),
        rebuilds: false,
    },
    Migration {
        version: 8,
        name: "news",
        sql: include_str!("../../app-migrations/0008_news.sql"),
        rebuilds: false,
    },
    Migration {
        version: 9,
        name: "type_extends",
        sql: include_str!("../../app-migrations/0009_type_extends.sql"),
        rebuilds: false,
    },
    Migration {
        version: 10,
        name: "type_styles",
        sql: include_str!("../../app-migrations/0010_type_styles.sql"),
        rebuilds: false,
    },
    Migration {
        version: 11,
        name: "profile_registry",
        sql: include_str!("../../app-migrations/0011_profile_registry.sql"),
        rebuilds: false,
    },
];

/// The newest schema this build understands.
pub fn latest_version() -> i64 {
    latest_of(MIGRATIONS)
}

/// The newest schema of the application's database this build understands.
pub fn latest_app_version() -> i64 {
    latest_of(APP_MIGRATIONS)
}

fn latest_of(steps: &[Migration]) -> i64 {
    steps.last().map_or(0, |m| m.version)
}

/// Schema version currently stored in the database.
pub fn current_version(conn: &Connection) -> Result<i64> {
    Ok(conn.query_row("PRAGMA user_version", [], |row| row.get(0))?)
}

/// Apply every migration the database has not seen yet.
///
/// Each step runs in its own transaction, so a failure leaves the database on
/// the last version that fully applied rather than half-way through one.
pub fn apply(conn: &mut Connection) -> Result<i64> {
    apply_steps(conn, MIGRATIONS)
}

/// Apply every step of the application's database it has not seen yet.
pub fn apply_app(conn: &mut Connection) -> Result<i64> {
    apply_steps(conn, APP_MIGRATIONS)
}

fn apply_steps(conn: &mut Connection, steps: &[Migration]) -> Result<i64> {
    let mut version = current_version(conn)?;
    let latest = latest_of(steps);

    if version > latest {
        return Err(Error::SchemaTooNew {
            found: version,
            supported: latest,
        });
    }

    let from = version;
    for migration in steps.iter().filter(|m| m.version > from) {
        // Outside the transaction: inside one, the pragma does nothing.
        if migration.rebuilds {
            conn.pragma_update(None, "foreign_keys", false)?;
        }
        let applied = step(conn, migration);
        if migration.rebuilds {
            conn.pragma_update(None, "foreign_keys", true)?;
        }
        applied?;
        version = migration.version;
    }

    Ok(version)
}

/// One migration in its own transaction. A step that rebuilt a table proves,
/// before it commits, that every row still points at a row that exists: the
/// keys were not checked while it ran.
fn step(conn: &mut Connection, migration: &Migration) -> Result<()> {
    let tx = conn.transaction()?;
    tx.execute_batch(migration.sql)?;
    if migration.rebuilds {
        let broken: i64 =
            tx.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |row| {
                row.get(0)
            })?;
        if broken > 0 {
            return Err(Error::Internal(format!(
                "migration `{}` left {broken} rows pointing at nothing",
                migration.name
            )));
        }
    }
    // PRAGMA does not accept bound parameters.
    tx.pragma_update(None, "user_version", migration.version)?;
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_sequential_and_start_at_one() {
        for (index, migration) in MIGRATIONS.iter().enumerate() {
            assert_eq!(
                migration.version,
                index as i64 + 1,
                "migration `{}` breaks the sequence",
                migration.name
            );
        }
    }

    #[test]
    fn the_application_steps_are_sequential_and_start_at_one() {
        for (index, migration) in APP_MIGRATIONS.iter().enumerate() {
            assert_eq!(migration.version, index as i64 + 1, "{}", migration.name);
        }
    }

    /// The application's database is brought up by its own steps, never a
    /// space's: a space's tables in `app.db`, or the registry in a space,
    /// would be a second home for one of them. It holds what this machine
    /// knows whatever space is open: the spaces, the types they are made of
    /// (v0.112, ADR 0079) and the assistant's settings.
    #[test]
    fn the_application_database_holds_the_registry_the_types_and_the_settings_only() {
        let mut conn = Connection::open_in_memory().unwrap();

        assert_eq!(apply_app(&mut conn).unwrap(), latest_app_version());

        let tables: Vec<String> = conn
            .prepare(
                "SELECT name FROM sqlite_master WHERE type = 'table' \
                  AND name NOT LIKE 'sqlite_%' ORDER BY name",
            )
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        // The registries of style packs are the machine's too (v0.131), and
        // so is what was kept of their sites (v0.175).
        assert_eq!(
            tables,
            [
                "assistant_settings",
                "news",
                "notice_quiet",
                "notice_seen",
                "pack_known",
                "profile_registry",
                "registry_cache",
                "space",
                "space_type",
                "space_type_picture",
                "style_source",
            ]
        );
        assert_eq!(apply_app(&mut conn).unwrap(), latest_app_version());
    }

    /// A space's database no longer keeps the assistant's settings: they are
    /// the person's on this machine, in `app.db`, whatever space is open.
    #[test]
    fn a_space_keeps_no_settings_of_the_assistant() {
        let mut conn = Connection::open_in_memory().unwrap();
        apply(&mut conn).unwrap();

        let kept: i64 = conn
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE name = 'assistant_settings'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(kept, 0);
    }

    #[test]
    fn apply_brings_an_empty_database_to_the_latest_version() {
        let mut conn = Connection::open_in_memory().unwrap();
        assert_eq!(current_version(&conn).unwrap(), 0);

        let version = apply(&mut conn).unwrap();

        assert_eq!(version, latest_version());
        assert_eq!(current_version(&conn).unwrap(), latest_version());
    }

    /// The covers chosen before 0075 take their moment from the log: the last
    /// time each was chosen, by the picture it names or by the record a
    /// choice from the folder made.
    #[test]
    fn a_cover_chosen_before_the_column_takes_its_moment_from_the_log() {
        let mut conn = Connection::open_in_memory().unwrap();
        for migration in MIGRATIONS.iter().filter(|one| one.version < 75) {
            step(&mut conn, migration).unwrap();
        }
        conn.execute_batch(
            "PRAGMA foreign_keys = OFF;
             INSERT INTO asset (id, profile_id, kind, path, created_at) VALUES
               ('brought', 'p', 'cover', 'a.png', '2026-01-01T00:00:00.000Z'),
               ('chosen', 'p', 'cover', 'b.png', '2026-01-01T00:00:00.000Z'),
               ('found', 'p', 'cover', 'c.png', '2026-01-01T00:00:00.000Z'),
               ('set-aside', 'p', 'candidate', 'd.png', '2026-01-01T00:00:00.000Z');
             INSERT INTO operation (id, kind, params, recorded_at) VALUES
               ('1', 'asset.chooseCover', '{\"id\":\"chosen\"}', '2026-02-01T00:00:00.000Z'),
               ('2', 'asset.chooseCover', '{\"id\":\"set-aside\"}', '2026-02-02T00:00:00.000Z'),
               ('3', 'asset.chooseCover', '{\"id\":\"chosen\"}', '2026-02-03T00:00:00.000Z'),
               ('4', 'asset.chooseCover', '{\"id\":\"x\",\"attached\":\"found\"}',
                '2026-02-04T00:00:00.000Z');",
        )
        .unwrap();

        apply(&mut conn).unwrap();

        let at = |id: &str| -> Option<String> {
            conn.query_row("SELECT chosen_at FROM asset WHERE id = ?1", [id], |row| {
                row.get(0)
            })
            .unwrap()
        };
        assert_eq!(at("brought"), None);
        assert_eq!(at("chosen").as_deref(), Some("2026-02-03T00:00:00.000Z"));
        assert_eq!(at("found").as_deref(), Some("2026-02-04T00:00:00.000Z"));
        assert_eq!(at("set-aside"), None);
    }

    /// Playlists kept as text before 0079 come over as rows (ADR 0146): the
    /// names the channel's card lists, with their headings, and the names the
    /// releases say - one playlist whether or not its sign is there, whole
    /// when it has a comma, set aside when the card does not list it.
    #[test]
    fn playlists_said_in_text_become_rows_in_order() {
        let mut conn = Connection::open_in_memory().unwrap();
        for migration in MIGRATIONS.iter().filter(|one| one.version < 79) {
            step(&mut conn, migration).unwrap();
        }
        crate::device::ensure(&conn).unwrap();
        conn.execute_batch(
            r#"INSERT INTO profile (id, key, name, config, is_active, created_at, updated_at)
                 VALUES ('p', 'track-channel', 'Lists', '{}', 1, 't0', 't0'),
                        ('q', 'podcast', 'Rules', '{}', 0, 't0', 't0');
               INSERT INTO note (id, profile_id, kind, title, body, created_at, updated_at)
                 VALUES ('card', 'p', 'channel', 'Lists', '', 't0', 't0'),
                        ('card-q', 'q', 'channel', 'Rules', '', 't0', 't0');
               INSERT INTO canon_fact (id, profile_id, note_id, section, body, data, position, created_at, updated_at)
                 VALUES ('f1', 'p', 'card', 'playlists', 'Night Roads · Rain, Wind & Snow', '{"slot": "Places"}', 0, 't0', 't0'),
                        ('f2', 'p', 'card', 'playlists', '☕ Deep Work', '{"slot": "One a track"}', 1, 't0', 't0'),
                        ('f3', 'p', 'card', 'playlists', 'Focus · Sleep', '{"slot": "Uses (one or two)"}', 2, 't0', 't0'),
                        ('f4', 'q', 'card-q', 'playlists', 'for the drive home', '{"slot": "Night Roads"}', 0, 't0', 't0');
               INSERT INTO work (id, profile_id, kind, title, status, meta, created_at, updated_at)
                 SELECT value, 'p', 'track', value, 'draft', '{}', 't0', 't0'
                   FROM json_each('["a", "b", "c"]');
               INSERT INTO release (id, work_id, kind, status, scheduled_at, meta, created_at, updated_at)
                 VALUES ('ra', 'a', 'youtube', 'planned', '2027-02-01', '{"title": "A", "playlists": "Rain, Wind & Snow, 🌌 Night Roads"}', 't0', 't0'),
                        ('rb', 'b', 'youtube', 'planned', '2027-01-01', '{"playlists": ["Night Roads", "Old Days"]}', 't0', 't0'),
                        ('rc', 'c', 'youtube', 'planned', NULL, '{"playlists": ""}', 't0', 't0');"#,
        )
        .unwrap();

        apply(&mut conn).unwrap();

        let rows = |sql: &str| -> Vec<String> {
            conn.prepare(sql)
                .unwrap()
                .query_map([], |row| row.get(0))
                .unwrap()
                .collect::<rusqlite::Result<_>>()
                .unwrap()
        };
        assert_eq!(
            rows(
                "SELECT title || '|' || coalesce(topic, '-') || '|' || coalesce(rule, '-') || '|' || aside
                   FROM playlist WHERE profile_id = 'p' ORDER BY position"
            ),
            [
                "Night Roads|Places|-|0",
                "Rain, Wind & Snow|Places|-|0",
                "Focus|Uses (one or two)|-|0",
                "Sleep|Uses (one or two)|-|0",
                "Old Days|-|-|1",
            ]
        );
        assert_eq!(
            rows("SELECT title || '|' || rule FROM playlist WHERE profile_id = 'q'"),
            ["Night Roads|for the drive home"],
            "a card with no list names one playlist a line, and what goes in it"
        );
        assert_eq!(
            rows(
                "SELECT p.title || '|' || i.position || '|' || i.release_id
                   FROM playlist_item i JOIN playlist p ON p.id = i.playlist_id
                  ORDER BY p.position, i.position"
            ),
            [
                "Night Roads|0|rb",
                "Night Roads|1|ra",
                "Rain, Wind & Snow|0|ra",
                "Old Days|0|rb",
            ]
        );
        assert_eq!(
            rows("SELECT meta FROM release ORDER BY id"),
            [r#"{"title":"A"}"#, "{}", "{}"]
        );
        // A heading that holds a rule, and a line that is one, stay facts.
        assert_eq!(
            rows("SELECT body || '|' || data FROM canon_fact ORDER BY position, rowid"),
            ["☕ Deep Work|{}", "Uses (one or two)|{}"]
        );
        assert_eq!(
            rows("SELECT name FROM sqlite_temp_master"),
            Vec::<String>::new(),
            "nothing of the migration's own is left"
        );
    }

    #[test]
    fn apply_is_idempotent() {
        let mut conn = Connection::open_in_memory().unwrap();
        apply(&mut conn).unwrap();
        // A second run must not attempt to recreate existing tables.
        assert_eq!(apply(&mut conn).unwrap(), latest_version());
    }

    #[test]
    fn a_database_at_an_older_version_is_carried_forward() {
        let mut conn = Connection::open_in_memory().unwrap();
        // Apply only the first migration, as an older build would have left it.
        let first = &MIGRATIONS[0];
        conn.execute_batch(first.sql).unwrap();
        conn.pragma_update(None, "user_version", first.version)
            .unwrap();

        let version = apply(&mut conn).unwrap();

        assert_eq!(version, latest_version());
        let chat_exists: i64 = conn
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = 'chat'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(chat_exists, 1, "the later migration must have run");
    }

    /// A workspace that held two releases on one work comes over without
    /// loss (ADR 0051): the work keeps its first, the second becomes a
    /// publication of its own - made from the same song, with its files -
    /// and a release's own title moves into its title field, or stays beside
    /// it where the field says something else. A third release is refused by
    /// the index from then on.
    #[test]
    fn a_second_release_becomes_a_publication_of_its_own() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", true).unwrap();
        for migration in MIGRATIONS.iter().filter(|m| m.version <= 34) {
            conn.execute_batch(migration.sql).unwrap();
        }
        conn.pragma_update(None, "user_version", 34).unwrap();
        crate::device::ensure(&conn).unwrap();
        conn.execute_batch(
            "INSERT INTO profile (id, key, name, config, is_active, created_at, updated_at)
                 VALUES ('p', 'music', 'Studio', '{}', 1, 't0', 't0');
             INSERT INTO work (id, profile_id, kind, title, status, meta, created_at, updated_at)
                 VALUES ('song', 'p', 'song', 'Tide', 'draft', '{}', 't0', 't0'),
                        ('clip', 'p', 'video', 'Tide (video)', 'draft', '{\"mood\":\"calm\"}', 't1', 't1');
             INSERT INTO work_link (id, profile_id, work_id, source_id, role, created_at)
                 VALUES ('l', 'p', 'clip', 'song', 'donor', 't1');
             INSERT INTO release (id, work_id, kind, status, title, meta, created_at, updated_at)
                 VALUES ('first', 'clip', 'youtube', 'released', 'Old name', '{\"title\":\"Tide\"}', 't2', 't2'),
                        ('second', 'clip', 'premiere', 'planned', 'Tide, premiere', '{}', 't3', 't3');
             INSERT INTO asset (id, work_id, release_id, kind, path, created_at, profile_id)
                 VALUES ('poster', 'clip', 'second', 'image', 'poster.png', 't3', 'p');",
        )
        .unwrap();

        apply(&mut conn).unwrap();

        let owner = |release: &str| -> String {
            conn.query_row(
                "SELECT work_id FROM release WHERE id = ?1",
                [release],
                |row| row.get(0),
            )
            .unwrap()
        };
        assert_eq!(owner("first"), "clip", "the work keeps its first");
        let made = owner("second");
        assert_ne!(made, "clip");
        let (title, kind, meta): (String, String, String) = conn
            .query_row(
                "SELECT title, kind, meta FROM work WHERE id = ?1",
                [&made],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert_eq!(
            (title.as_str(), kind.as_str(), meta.as_str()),
            ("Tide (video) (premiere)", "video", "{\"mood\":\"calm\"}")
        );
        let source: String = conn
            .query_row(
                "SELECT source_id FROM work_link WHERE work_id = ?1",
                [&made],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(
            source, "song",
            "made from what the work it left was made from"
        );
        let poster: String = conn
            .query_row("SELECT work_id FROM asset WHERE id = 'poster'", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(poster, made, "its files go with it");

        let meta = |release: &str| -> String {
            conn.query_row("SELECT meta FROM release WHERE id = ?1", [release], |row| {
                row.get(0)
            })
            .unwrap()
        };
        assert_eq!(
            meta("first"),
            "{\"title\":\"Tide\",\"former_title\":\"Old name\"}",
            "a word the field does not say is kept beside it"
        );
        assert_eq!(meta("second"), "{\"title\":\"Tide, premiere\"}");

        let third = conn.execute(
            "INSERT INTO release (id, work_id, kind, status, meta, created_at, updated_at)
                 VALUES ('third', 'clip', 'premiere', 'planned', '{}', 't4', 't4')",
            [],
        );
        assert!(third.is_err(), "one release per publication");
    }

    /// The two shelves (ADR 0064): a word of the bank becomes a phrase - the
    /// phrase already written in the same words when there is one - its
    /// blocks become shelves, a word only kept stops being a term while a
    /// word sung its own way stays one without its bank, an idea becomes a
    /// note tagged `idea`, and what the trash holds is rewritten to match.
    #[test]
    fn the_bank_becomes_phrases_on_shelves_and_an_idea_a_tagged_note() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", true).unwrap();
        for migration in MIGRATIONS.iter().filter(|m| m.version <= 39) {
            conn.execute_batch(migration.sql).unwrap();
        }
        conn.pragma_update(None, "user_version", 39).unwrap();
        crate::device::ensure(&conn).unwrap();
        conn.execute_batch(
            "INSERT INTO profile (id, key, name, config, is_active, created_at, updated_at)
                 VALUES ('p', 'music', 'Studio', '{}', 1, 't0', 't0');
             INSERT INTO term (id, profile_id, word, forms, kind, strictness, bank, sung, created_at, updated_at)
                 VALUES ('kept', 'p', 'nebula', '[]', 'noun', NULL, 'fresh', '[]', 't1', 't1'),
                        ('parked', 'p', 'pulsar', '[]', 'noun', NULL, 'parked', '[]', 't2', 't2'),
                        ('sung', 'p', 'Marseille', '[]', 'noun', NULL, 'fresh',
                         '[{\"written\":\"Marseille\",\"sung\":\"MarsEille\"}]', 't3', 't3'),
                        ('out', 'p', 'comet', '[]', 'noun', NULL, NULL, '[]', 't4', 't4'),
                        ('spent', 'p', 'window', '[]', 'noun', 'limit', NULL, '[]', 't5', 't5');
             INSERT INTO term_block (id, profile_id, name, position, created_at, updated_at)
                 VALUES ('space', 'p', 'Space', 0, 't1', 't1');
             INSERT INTO term_block_word (id, profile_id, block_id, term_id, created_at)
                 VALUES ('w1', 'p', 'space', 'kept', 't1'),
                        ('w2', 'p', 'space', 'out', 't4');
             INSERT INTO note (id, profile_id, kind, title, body, tags, created_at, updated_at, state)
                 VALUES ('already', 'p', 'phrase', NULL, 'pulsar', '[\"space\"]', 't0', 't0', 'fresh'),
                        ('seed', 'p', 'idea', 'Chickens in Istanbul', 'a yard like ours', '[\"seed\"]', 't6', 't6', 'used'),
                        ('tagged', 'p', 'idea', 'Twice', 'x', '[\"idea\"]', 't7', 't7', 'fresh');
             INSERT INTO deletion (id, profile_id, entity, entity_id, label, snapshot, deleted_at)
                 VALUES ('d-term', 'p', 'term', 'gone', 'gone',
                         '{\"term\":[{\"id\":\"gone\",\"word\":\"gone\",\"bank\":\"fresh\"}],\"term_block_word\":[{\"id\":\"w9\"}]}', 't8'),
                        ('d-block', 'p', 'block', 'kitchen', 'Kitchen',
                         '{\"term_block\":[{\"id\":\"kitchen\",\"name\":\"Kitchen\"}],\"term_block_word\":[]}', 't8'),
                        ('d-note', 'p', 'note', 'old', 'Old',
                         '{\"note\":[{\"id\":\"old\",\"kind\":\"idea\",\"tags\":\"[\\\"x\\\"]\",\"state\":\"used\"}]}', 't8');",
        )
        .unwrap();

        apply(&mut conn).unwrap();

        let query = |sql: &str| -> Vec<String> {
            let mut statement = conn.prepare(sql).unwrap();
            statement
                .query_map([], |row| row.get::<_, String>(0))
                .unwrap()
                .collect::<rusqlite::Result<Vec<_>>>()
                .unwrap()
        };
        assert_eq!(
            query("SELECT body || ':' || state FROM note WHERE kind = 'phrase' ORDER BY body"),
            [
                "Marseille:fresh",
                "comet:dropped",
                "nebula:fresh",
                "pulsar:fresh"
            ],
            "every word kept, or still in a block, is a phrase; `pulsar` is the one already written"
        );
        assert_eq!(
            query("SELECT count(*) || '' FROM note WHERE kind = 'phrase' AND body = 'pulsar'"),
            ["1"],
            "no second copy beside the phrase in the same words"
        );
        assert_eq!(
            query(
                "SELECT s.name || ':' || n.body FROM shelf s JOIN shelf_note p ON p.shelf_id = s.id
                   JOIN note n ON n.id = p.note_id ORDER BY n.body"
            ),
            ["Space:comet", "Space:nebula"],
            "the block is a shelf of the same phrases, under its own id"
        );
        assert_eq!(query("SELECT id FROM shelf"), ["space"]);
        assert_eq!(
            query("SELECT word FROM term ORDER BY word"),
            ["Marseille", "window"],
            "a word only kept said everything as a phrase; sung or spent, it stays a term"
        );
        let columns = query("SELECT name FROM pragma_table_info('term')");
        assert!(!columns.contains(&"bank".to_owned()), "{columns:?}");
        let tables = query("SELECT name FROM sqlite_master WHERE type = 'table'");
        assert!(
            !tables.iter().any(|t| t.starts_with("term_block")),
            "{tables:?}"
        );

        assert_eq!(
            query(
                "SELECT kind || ':' || state || ':' || tags FROM note WHERE id IN ('seed', 'tagged') ORDER BY id"
            ),
            ["note:fresh:[\"seed\",\"idea\"]", "note:fresh:[\"idea\"]"],
            "an idea is a note tagged once, and a note is not spent"
        );

        assert_eq!(
            query("SELECT snapshot FROM deletion WHERE id = 'd-term'"),
            ["{\"term\":[{\"id\":\"gone\",\"word\":\"gone\"}]}"]
        );
        assert_eq!(
            query("SELECT entity || ' ' || snapshot FROM deletion WHERE id = 'd-block'"),
            ["shelf {\"shelf\":[{\"id\":\"kitchen\",\"name\":\"Kitchen\"}]}"]
        );
        assert_eq!(
            query("SELECT snapshot FROM deletion WHERE id = 'd-note'"),
            [
                "{\"note\":[{\"id\":\"old\",\"kind\":\"note\",\"tags\":\"[\\\"x\\\",\\\"idea\\\"]\",\"state\":\"fresh\"}]}"
            ],
            "an idea in the trash comes back as a note, its tags still text"
        );
    }

    /// The index of a workspace made before 0041 is keyed by the rows it
    /// holds: each keeps its rowid as its key, and a thing indexed twice keeps
    /// its later text only - the triggers find one row per key from then on.
    #[test]
    fn the_index_takes_its_rows_as_keys_and_keeps_the_later_of_two() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", true).unwrap();
        for migration in MIGRATIONS.iter().filter(|m| m.version <= 40) {
            conn.execute_batch(migration.sql).unwrap();
        }
        conn.pragma_update(None, "user_version", 40).unwrap();
        conn.execute_batch(
            "INSERT INTO search_index (rowid, entity, entity_id, profile_id, work_id, body)
                 VALUES (3, 'note', 'n1', 'p', NULL, 'older words'),
                        (7, 'note', 'n1', 'p', NULL, 'later words'),
                        (9, 'work', 'w1', 'p', 'w1', 'Harbour lights');",
        )
        .unwrap();

        apply(&mut conn).unwrap();

        let mut statement = conn
            .prepare(
                "SELECT k.id, k.entity, k.entity_id, s.body FROM search_key k
                   JOIN search_index s ON s.rowid = k.id ORDER BY k.rowid",
            )
            .unwrap();
        let rows: Vec<(i64, String, String, String)> = statement
            .query_map([], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
            })
            .unwrap()
            .map(|row| row.unwrap())
            .collect();
        assert_eq!(
            rows,
            [
                (7, "note".into(), "n1".into(), "later words".into()),
                (9, "work".into(), "w1".into(), "Harbour lights".into()),
            ]
        );
        let left: i64 = conn
            .query_row("SELECT count(*) FROM search_index", [], |row| row.get(0))
            .unwrap();
        assert_eq!(left, 2, "the older text of the same note is gone");
    }

    /// 0081: a transfer waiting before it waits on, and one may now be a
    /// move - which names where its copy is, as nothing else does.
    #[test]
    fn a_transfer_waits_on_and_a_move_names_where_its_copy_is() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", false).unwrap();
        for migration in MIGRATIONS.iter().filter(|m| m.version <= 80) {
            conn.execute_batch(migration.sql).unwrap();
        }
        conn.pragma_update(None, "user_version", 80).unwrap();
        conn.execute_batch(
            "INSERT INTO transfer (id, profile_id, written, direction, free, size, state,
                                   created_at, updated_at)
             VALUES ('t1', 'p', 'a.wav', 'up', 1, 6, 'waiting', 'then', 'then');",
        )
        .unwrap();

        apply(&mut conn).unwrap();

        let kept: (String, i64, Option<String>) = conn
            .query_row(
                "SELECT direction, free, moved_from FROM transfer WHERE id = 't1'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert_eq!(kept, ("up".into(), 1, None));
        let write = |id: &str, direction: &str, from: Option<&str>| {
            conn.execute(
                "INSERT INTO transfer (id, profile_id, written, direction, moved_from, size,
                                       state, created_at, updated_at)
                 VALUES (?1, 'p', 'b/a.wav', ?2, ?3, 6, 'waiting', 'now', 'now')",
                rusqlite::params![id, direction, from],
            )
        };
        assert!(write("m1", "move", Some("a.wav")).is_ok());
        assert!(write("m2", "move", None).is_err(), "a move from nowhere");
        assert!(
            write("u2", "up", Some("a.wav")).is_err(),
            "an upload from somewhere"
        );
    }

    /// 0082: a move waiting stays as it was, a transfer may now replace a
    /// copy - naming the one it takes away, as only a move does besides -
    /// and a picture kept as it is is remembered once.
    #[test]
    fn a_transfer_may_replace_a_copy_and_a_kept_picture_is_remembered() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", false).unwrap();
        for migration in MIGRATIONS.iter().filter(|m| m.version <= 81) {
            conn.execute_batch(migration.sql).unwrap();
        }
        conn.pragma_update(None, "user_version", 81).unwrap();
        conn.execute_batch(
            "INSERT INTO transfer (id, profile_id, written, direction, moved_from, free, size,
                                   state, created_at, updated_at)
             VALUES ('m1', 'p', 'b/a.wav', 'move', 'a.wav', 0, 6, 'waiting', 'then', 'then');",
        )
        .unwrap();

        apply(&mut conn).unwrap();

        let kept: (String, Option<String>) = conn
            .query_row(
                "SELECT direction, moved_from FROM transfer WHERE id = 'm1'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(kept, ("move".into(), Some("a.wav".into())));
        let write = |id: &str, direction: &str, from: Option<&str>| {
            conn.execute(
                "INSERT INTO transfer (id, profile_id, written, direction, moved_from, size,
                                       state, created_at, updated_at)
                 VALUES (?1, 'p', 'a.webp', ?2, ?3, 6, 'waiting', 'now', 'now')",
                rusqlite::params![id, direction, from],
            )
        };
        assert!(write("r1", "replace", Some("a.jpg")).is_ok());
        assert!(
            write("r2", "replace", None).is_err(),
            "a replacement of nothing"
        );
        assert!(write("u1", "up", None).is_ok());

        let remember = |path: &str| {
            conn.execute(
                "INSERT INTO picture_kept (profile_id, path, size, modified, why)
                 VALUES ('p', ?1, 10, 20, 'words')",
                rusqlite::params![path],
            )
        };
        assert!(remember("C:/media/a.png").is_ok());
        assert!(remember("C:/media/a.png").is_err(), "once");
        conn.execute(
            "INSERT INTO picture_original (id, profile_id, path, held, size, webp, webp_size,
                                           webp_modified, repointed, converted_at)
             VALUES ('o1', 'p', 'C:/media/b.jpg', 'C:/space/originals/o1.jpg', 30,
                     'C:/media/b.webp', 10, 20, '{}', 'now')",
            [],
        )
        .unwrap();
    }

    /// 0077: the terms of a register written before it are in the index, by
    /// everything a person could type for them, and a search by key finds
    /// each once.
    #[test]
    fn the_terms_already_there_are_indexed() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", false).unwrap();
        for migration in MIGRATIONS.iter().filter(|m| m.version <= 76) {
            conn.execute_batch(migration.sql).unwrap();
        }
        conn.pragma_update(None, "user_version", 76).unwrap();
        conn.execute_batch(
            r#"INSERT INTO term (id, profile_id, word, forms, kind, sung, topic, note, created_at, updated_at)
                 VALUES ('t1', 'p', 'lantern', '["lamp"]', 'noun',
                         '[{"written":"lantern","sung":"lantErn"}]', 'the harbour',
                         'reach for a beacon', 'then', 'then'),
                        ('t2', 'p', 'tide', '[]', 'noun', '[]', NULL, NULL, 'then', 'then');"#,
        )
        .unwrap();

        apply(&mut conn).unwrap();

        let rows: Vec<(String, String)> = conn
            .prepare(
                "SELECT k.entity_id, trim(s.body) FROM search_key k
                   JOIN search_index s ON s.rowid = k.id
                  WHERE k.entity = 'term' ORDER BY k.entity_id",
            )
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .map(|row| row.unwrap())
            .collect();
        assert_eq!(
            rows,
            [
                (
                    "t1".into(),
                    "lantern lamp lantern lantErn the harbour".into()
                ),
                ("t2".into(), "tide".into()),
            ]
        );
    }

    #[test]
    fn a_newer_schema_is_refused_rather_than_downgraded() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "user_version", latest_version() + 1)
            .unwrap();

        let error = apply(&mut conn).unwrap_err();

        assert!(matches!(error, Error::SchemaTooNew { .. }));
    }

    /// 0053: every work lands on the nearest of the five stops, one with no
    /// stage on the first, and a work already on the scale is not written.
    #[test]
    fn every_work_lands_on_one_of_the_five_stops() {
        let (conn, profile_id) = crate::fixtures::workspace();
        let five = MIGRATIONS
            .iter()
            .find(|migration| migration.name == "five_stages")
            .unwrap();
        let before: [Option<i64>; 9] = [
            None,
            Some(0),
            Some(17),
            Some(33),
            Some(50),
            Some(67),
            Some(83),
            Some(100),
            Some(20),
        ];
        let ids: Vec<String> = before
            .iter()
            .enumerate()
            .map(|(at, stage)| {
                let made = crate::work::create(
                    &conn,
                    &profile_id,
                    crate::work::NewWork {
                        kind: "song".into(),
                        title: format!("Work {at}"),
                        ..Default::default()
                    },
                )
                .unwrap();
                // As a space from before v0.119 holds it.
                conn.execute(
                    "UPDATE work SET stage = ?2, updated_at = 'then' WHERE id = ?1",
                    rusqlite::params![made.id, stage],
                )
                .unwrap();
                made.id
            })
            .collect();

        conn.execute_batch(five.sql).unwrap();

        let after: Vec<(Option<i64>, String)> = ids
            .iter()
            .map(|id| {
                conn.query_row(
                    "SELECT stage, updated_at FROM work WHERE id = ?1",
                    [id],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .unwrap()
            })
            .collect();
        assert_eq!(
            after.iter().map(|(stage, _)| *stage).collect::<Vec<_>>(),
            [0, 0, 25, 25, 50, 75, 75, 100, 25].map(Some)
        );
        // Moving a stage onto the scale is not an edit of the work.
        assert!(after.iter().all(|(_, updated)| updated == "then"));

        // Twice is once.
        conn.execute_batch(five.sql).unwrap();
        let left: i64 = conn
            .query_row(
                "SELECT count(*) FROM work
                  WHERE stage IS NULL OR stage NOT IN (0, 25, 50, 75, 100)",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(left, 0);
    }

    /// 0086: a cover still built from an idea of its own board is that idea's
    /// picture; one that came before the idea, or whose words are its own, is
    /// nobody's.
    #[test]
    fn a_cover_still_built_from_its_idea_is_the_ideas_picture() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", false).unwrap();
        for migration in MIGRATIONS.iter().filter(|m| m.version <= 85) {
            conn.execute_batch(migration.sql).unwrap();
        }
        conn.pragma_update(None, "user_version", 85).unwrap();
        let concept = r#"{"idea":"dawn","scene":"a pier at dawn"}"#;
        for (work, cover, drawn) in [
            ("same", concept, "2026-10-02"),
            ("older", concept, "2026-09-30"),
            (
                "own",
                r#"{"idea":"dawn","scene":"a pier at noon"}"#,
                "2026-10-02",
            ),
        ] {
            conn.execute(
                "INSERT INTO work (id, profile_id, kind, title, status, cover, created_at, updated_at)
                 VALUES (?1, 'p', 'audio', ?1, 'draft', ?2, 'then', 'then')",
                [work, cover],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO cover_idea (id, profile_id, work_id, source, angle, headline, concept,
                                         created_at, updated_at)
                 VALUES ('i-' || ?1, 'p', ?1, 'ai', '', '', ?2, '2026-10-01', '2026-10-01')",
                [work, concept],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO asset (id, profile_id, work_id, kind, path, created_at)
                 VALUES ('a-' || ?1, 'p', ?1, 'cover', ?1, ?2)",
                [work, drawn],
            )
            .unwrap();
        }

        apply(&mut conn).unwrap();

        let pairs: Vec<(String, String)> = conn
            .prepare("SELECT asset_id, idea_id FROM idea_picture")
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(pairs, [("a-same".into(), "i-same".into())]);
    }

    /// 0084: a light, a look or a lens chosen as the picture's style goes to
    /// the layer of its own name - a cover's, a frame's, an idea's and a
    /// scene's alike - and stays out of one already taken; an image style
    /// stays where it is, and none of it is an edit of the work.
    #[test]
    fn a_layers_brick_chosen_as_the_style_goes_to_its_layer() {
        let (conn, profile_id) = crate::fixtures::workspace();
        crate::style_set::seed(&conn).unwrap();
        let step = MIGRATIONS
            .iter()
            .find(|migration| migration.name == "style_is_an_image_style")
            .unwrap();
        let bricks = crate::style_brick::list(&conn, &profile_id, &Default::default()).unwrap();
        let of = |type_key: &str, nth: usize| -> String {
            bricks
                .iter()
                .filter(|brick| brick.type_key == type_key)
                .nth(nth)
                .unwrap_or_else(|| panic!("the set has `{type_key}` number {nth}"))
                .id
                .clone()
        };
        let (style, light, other_light, lens) = (
            of("image-style", 0),
            of("lighting", 0),
            of("lighting", 1),
            of("optics", 0),
        );
        let misfiled = crate::fixtures::video(&conn, &profile_id, "Tide");
        let taken = crate::fixtures::video(&conn, &profile_id, "Ebb");
        let right = crate::fixtures::video(&conn, &profile_id, "Flow");
        let write = |id: &str, cover: serde_json::Value, frame: serde_json::Value| {
            conn.execute(
                "UPDATE work SET cover = ?2, frame = ?3, updated_at = 'then' WHERE id = ?1",
                rusqlite::params![id, cover.to_string(), frame.to_string()],
            )
            .unwrap();
        };
        // As a space from before v0.266 holds them.
        write(
            &misfiled.id,
            serde_json::json!({ "idea": "a pier", "bricks": { "style": light } }),
            serde_json::json!({ "bricks": { "style": lens } }),
        );
        write(
            &taken.id,
            serde_json::json!({ "bricks": { "style": light, "lighting": other_light } }),
            serde_json::json!({}),
        );
        write(
            &right.id,
            serde_json::json!({ "bricks": { "style": style, "lighting": light } }),
            serde_json::json!({ "bricks": { "style": style } }),
        );
        let audio = crate::fixtures::work(&conn, &profile_id, "audio", "Tide (audio)");
        let idea = crate::actions::idea::add_own(&conn, &audio.id, "the harbour").unwrap();
        conn.execute(
            "UPDATE cover_idea SET concept = ?2 WHERE id = ?1",
            rusqlite::params![
                idea.id,
                serde_json::json!({ "idea": "the harbour", "bricks": { "style": lens } })
                    .to_string()
            ],
        )
        .unwrap();
        let scene = crate::scene::create_minted(
            &conn,
            &profile_id,
            crate::scene::NewScene {
                work_id: misfiled.id.clone(),
                ..Default::default()
            },
            crate::minted::Minted::fresh(),
        )
        .unwrap();
        conn.execute(
            "UPDATE scene SET bricks = ?2 WHERE id = ?1",
            rusqlite::params![scene.id, serde_json::json!({ "style": light }).to_string()],
        )
        .unwrap();

        let read = |sql: &str, id: &str| -> serde_json::Value {
            let raw: String = conn.query_row(sql, [id], |row| row.get(0)).unwrap();
            serde_json::from_str(&raw).unwrap()
        };
        let cover = |id: &str| read("SELECT cover FROM work WHERE id = ?1", id);
        let frame = |id: &str| read("SELECT frame FROM work WHERE id = ?1", id);
        let null = serde_json::Value::Null;

        for _ in 0..2 {
            // Twice is once.
            conn.execute_batch(step.sql).unwrap();

            let moved = cover(&misfiled.id);
            assert_eq!(moved["bricks"]["style"], null);
            assert_eq!(moved["bricks"]["lighting"], light);
            assert_eq!(
                moved["idea"], "a pier",
                "the rest of the cover is as it was"
            );
            let moved = frame(&misfiled.id);
            assert_eq!(moved["bricks"]["style"], null);
            assert_eq!(moved["bricks"]["optics"], lens);

            let kept = cover(&taken.id);
            assert_eq!(kept["bricks"]["style"], null);
            assert_eq!(
                kept["bricks"]["lighting"], other_light,
                "the light chosen as a light stays"
            );

            let untouched = cover(&right.id);
            assert_eq!(untouched["bricks"]["style"], style);
            assert_eq!(untouched["bricks"]["lighting"], light);
            assert_eq!(frame(&right.id)["bricks"]["style"], style);

            let concept = read("SELECT concept FROM cover_idea WHERE id = ?1", &idea.id);
            assert_eq!(concept["bricks"]["style"], null);
            assert_eq!(concept["bricks"]["optics"], lens);
            let own = read("SELECT bricks FROM scene WHERE id = ?1", &scene.id);
            assert_eq!(own["style"], null);
            assert_eq!(own["lighting"], light);
        }

        // What the migration left is what the door takes.
        for id in [&misfiled.id, &taken.id, &right.id] {
            let stored = crate::work::get(&conn, id).unwrap().unwrap();
            crate::cover::check(&conn, &profile_id, &stored.cover).unwrap();
            let updated: String = conn
                .query_row("SELECT updated_at FROM work WHERE id = ?1", [id], |row| {
                    row.get(0)
                })
                .unwrap();
            assert_eq!(updated, "then", "putting a brick right is not an edit");
        }
    }
}
