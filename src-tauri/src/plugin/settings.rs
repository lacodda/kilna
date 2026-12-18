//! What the window keeps for a plugin: whether it is on, and what was set for it
//! (v0.108, ADR 0075).
//!
//! Only what was changed is written. A plugin nobody touched has no row, is on
//! and reads its own defaults, so a default the plugin changes in its next
//! release reaches everyone who left it alone. Past the operations log: which
//! plugins stand on a machine and what they are told is that machine's business.

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Map, Value};

use super::manifest::{Manifest, Plugin};
use crate::error::{Error, Result};
use crate::time::now;

/// What is kept for one plugin.
#[derive(Debug, Clone, PartialEq)]
pub struct Kept {
    pub enabled: bool,
    pub settings: Map<String, Value>,
}

impl Default for Kept {
    fn default() -> Self {
        Self {
            enabled: true,
            settings: Map::new(),
        }
    }
}

fn parse(enabled: i64, settings: &str) -> Kept {
    Kept {
        enabled: enabled != 0,
        // The schema holds the column to an object; anything else is a row
        // nobody wrote, and reads as nothing set.
        settings: serde_json::from_str(settings).unwrap_or_default(),
    }
}

/// What is kept for `executable`: a plugin nobody touched is on, with nothing set.
pub fn kept(conn: &Connection, executable: &str) -> Result<Kept> {
    Ok(conn
        .query_row(
            "SELECT enabled, settings FROM plugin_settings WHERE executable = ?1",
            params![executable],
            |row| Ok(parse(row.get(0)?, &row.get::<_, String>(1)?)),
        )
        .optional()?
        .unwrap_or_default())
}

/// What is kept for every plugin that has a row.
fn every(conn: &Connection) -> Result<HashMap<String, Kept>> {
    let mut statement =
        conn.prepare("SELECT executable, enabled, settings FROM plugin_settings")?;
    let rows = statement.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            parse(row.get(1)?, &row.get::<_, String>(2)?),
        ))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Where a plugin's secrets are kept on this machine: a file of its own in
/// the application's folder, never in a space.
fn secrets_file(app_dir: &std::path::Path, executable: &str) -> std::path::PathBuf {
    app_dir
        .join("plugin-secrets")
        .join(format!("{executable}.json"))
}

/// A plugin's secrets, by key.
pub fn secrets(app_dir: &std::path::Path, executable: &str) -> Map<String, Value> {
    std::fs::read_to_string(secrets_file(app_dir, executable))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Keep, or forget with nothing, one secret of a plugin (v0.155).
pub fn set_secret(
    app_dir: &std::path::Path,
    executable: &str,
    key: &str,
    value: Option<Value>,
) -> Result<()> {
    let mut kept = secrets(app_dir, executable);
    match value {
        Some(value) => {
            kept.insert(key.to_owned(), value);
        }
        None => {
            kept.remove(key);
        }
    }
    let file = secrets_file(app_dir, executable);
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(file, serde_json::to_string_pretty(&kept)?)?;
    Ok(())
}

/// What a plugin's service was spent this month, as its runs said (v0.158).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, ts_rs::TS)]
pub struct PluginMonthQuota {
    /// The month, `YYYY-MM`.
    pub month: String,
    /// Spent this month, summed over the runs.
    pub used: f64,
    /// What the service said is left, at the last run that said.
    pub left: Option<f64>,
    /// What the service allows in a month, at the last run that said
    /// (v0.178). Kept from one month into the next: it is the plan's, not
    /// the month's.
    #[serde(default)]
    pub limit: Option<f64>,
    pub unit: String,
}

fn quota_file(app_dir: &std::path::Path) -> std::path::PathBuf {
    app_dir.join("plugin-quota.json")
}

/// What the file keeps: by executable, by unit (v0.231). A plugin spends
/// in more than one unit - Suno's songs in credits, its downloads in
/// downloads - and a month counted in one must not be begun again by a run
/// in the other. A plugin's month written before, as one object, is read as
/// its one unit.
type Months =
    std::collections::BTreeMap<String, std::collections::BTreeMap<String, PluginMonthQuota>>;

fn read_kept(app_dir: &std::path::Path) -> Months {
    let raw: Map<String, Value> = std::fs::read_to_string(quota_file(app_dir))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    raw.into_iter()
        .map(|(executable, value)| {
            let by_unit = if value.get("month").is_some() {
                serde_json::from_value::<PluginMonthQuota>(value)
                    .ok()
                    .map(|one| std::iter::once((one.unit.clone(), one)).collect())
                    .unwrap_or_default()
            } else {
                serde_json::from_value(value).unwrap_or_default()
            };
            (executable, by_unit)
        })
        .collect()
}

/// Every plugin's spending this month, by executable, one count per unit in
/// the order of the units' names. A month gone by is not this month's: a
/// unit whose allowance the plugin said starts the new month from nothing
/// against that allowance (v0.178), one never said is not counted until it
/// is spent.
pub fn quotas(
    app_dir: &std::path::Path,
    month: &str,
) -> std::collections::BTreeMap<String, Vec<PluginMonthQuota>> {
    read_kept(app_dir)
        .into_iter()
        .filter_map(|(executable, by_unit)| {
            let counts: Vec<PluginMonthQuota> = by_unit
                .into_values()
                .filter_map(|spent| {
                    if spent.month == month {
                        return Some(spent);
                    }
                    spent.limit.map(|limit| PluginMonthQuota {
                        month: month.to_owned(),
                        used: 0.0,
                        left: None,
                        limit: Some(limit),
                        unit: spent.unit,
                    })
                })
                .collect();
            (!counts.is_empty()).then_some((executable, counts))
        })
        .collect()
}

/// Count what a run spent into its plugin's month in its unit: a new month
/// starts from nothing, and each unit is counted apart.
pub fn count_quota(
    app_dir: &std::path::Path,
    executable: &str,
    month: &str,
    spent: &crate::plugin::PluginQuota,
) -> Result<PluginMonthQuota> {
    let mut kept = read_kept(app_dir);
    let units = kept.entry(executable.to_owned()).or_default();
    let kept_before = units.get(&spent.unit).cloned();
    // What the service allows outlives the month it was said in.
    let limit = spent
        .limit
        .or_else(|| kept_before.as_ref().and_then(|one| one.limit));
    let before = kept_before.filter(|one| one.month == month);
    let now = PluginMonthQuota {
        month: month.to_owned(),
        used: before.as_ref().map_or(0.0, |one| one.used) + spent.used,
        left: spent.left.or(before.and_then(|one| one.left)),
        limit,
        unit: spent.unit.clone(),
    };
    units.insert(spent.unit.clone(), now.clone());
    std::fs::create_dir_all(app_dir)?;
    std::fs::write(quota_file(app_dir), serde_json::to_string_pretty(&kept)?)?;
    Ok(now)
}

/// What the window is shown of a secret that is set: that it is, never what.
pub const SET_SECRET: &str = "••••••";

/// Put what is kept beside what was found on this machine.
pub fn fill_in(conn: &Connection, plugins: &mut [Plugin]) -> Result<()> {
    let kept = every(conn)?;
    for plugin in plugins {
        let Some(found) = kept.get(&plugin.executable) else {
            continue;
        };
        plugin.enabled = found.enabled;
        plugin.settings = plugin
            .manifest
            .as_ref()
            .map_or_else(Map::new, |manifest| manifest.standing(&found.settings));
    }
    Ok(())
}

/// Turn a plugin on or off. What was set for it stays.
pub fn set_enabled(conn: &Connection, executable: &str, enabled: bool) -> Result<()> {
    conn.execute(
        "INSERT INTO plugin_settings (executable, enabled, updated_at) VALUES (?1, ?2, ?3)
         ON CONFLICT (executable) DO UPDATE SET
             enabled = excluded.enabled, updated_at = excluded.updated_at",
        params![executable, i64::from(enabled), now()],
    )?;
    Ok(())
}

/// Set one setting of a plugin, or put it back to the plugin's default with
/// `None`.
///
/// Held to what the manifest declares: a key it does not have and a value the
/// setting does not take are refused here rather than handed to a program that
/// has no reason to expect them.
pub fn set_value(
    conn: &Connection,
    executable: &str,
    manifest: &Manifest,
    key: &str,
    value: Option<Value>,
) -> Result<()> {
    let Some(setting) = manifest.settings.iter().find(|setting| setting.key == key) else {
        return Err(Error::refused("plugin.noSuchSetting")
            .param("plugin", executable)
            .param("key", key));
    };
    if let Some(value) = &value
        && !setting.accepts(value)
    {
        return Err(Error::refused("plugin.badSetting")
            .param("plugin", executable)
            .param("key", setting.label.as_str()));
    }

    let mut kept = kept(conn, executable)?;
    match value {
        Some(value) => {
            kept.settings.insert(key.to_owned(), value);
        }
        None => {
            kept.settings.remove(key);
        }
    }
    conn.execute(
        "INSERT INTO plugin_settings (executable, enabled, settings, updated_at)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (executable) DO UPDATE SET
             settings = excluded.settings, updated_at = excluded.updated_at",
        params![
            executable,
            i64::from(kept.enabled),
            serde_json::to_string(&kept.settings)?,
            now()
        ],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::fixtures;

    fn a_manifest() -> Manifest {
        serde_json::from_str(
            r#"{
                "protocol_version": 1, "name": "cut", "version": "0.3.0",
                "settings": [
                    {"key": "channel", "label": "Channel", "type": "text", "default": "Tide"},
                    {"key": "crf", "label": "Quality", "type": "number", "min": 0, "max": 51}
                ]
            }"#,
        )
        .unwrap()
    }

    fn found(name: &str) -> Plugin {
        Plugin {
            executable: name.to_owned(),
            path: format!("plugins/{name}.exe"),
            manifest: Some(a_manifest()),
            usable: true,
            reason: None,
            enabled: true,
            settings: Map::new(),
        }
    }

    #[test]
    fn a_plugin_nobody_touched_is_on_with_nothing_set() {
        let (conn, _profile_id) = fixtures::workspace();

        assert_eq!(kept(&conn, "kilna-plugin-cut").unwrap(), Kept::default());

        let mut plugins = [found("kilna-plugin-cut")];
        fill_in(&conn, &mut plugins).unwrap();
        assert!(plugins[0].enabled);
        assert!(plugins[0].settings.is_empty());
    }

    /// Only what was set is kept, so the rest keep following the plugin's own
    /// defaults; taking a value back leaves the others where they were.
    #[test]
    fn a_setting_is_kept_and_taken_back_on_its_own() {
        let (conn, _profile_id) = fixtures::workspace();
        let manifest = a_manifest();

        set_value(&conn, "p", &manifest, "channel", Some(json!("Sea"))).unwrap();
        set_value(&conn, "p", &manifest, "crf", Some(json!(18))).unwrap();
        assert_eq!(kept(&conn, "p").unwrap().settings.len(), 2);

        set_value(&conn, "p", &manifest, "channel", None).unwrap();

        let settings = kept(&conn, "p").unwrap().settings;
        assert_eq!(settings.get("channel"), None);
        assert_eq!(settings.get("crf"), Some(&json!(18)));
        assert_eq!(
            manifest.values(&settings).get("channel"),
            Some(&json!("Tide")),
            "back to what the plugin does by itself"
        );
    }

    /// A key the plugin does not declare and a value the setting does not take
    /// are refused, and leave what was there.
    #[test]
    fn what_the_manifest_does_not_declare_is_refused() {
        let (conn, _profile_id) = fixtures::workspace();
        let manifest = a_manifest();
        set_value(&conn, "p", &manifest, "crf", Some(json!(18))).unwrap();

        let refused = set_value(&conn, "p", &manifest, "nope", Some(json!(1))).unwrap_err();
        assert_eq!(
            refused.refusal().map(|r| r.code),
            Some("plugin.noSuchSetting")
        );
        let refused = set_value(&conn, "p", &manifest, "crf", Some(json!(99))).unwrap_err();
        assert_eq!(refused.refusal().map(|r| r.code), Some("plugin.badSetting"));

        let settings = kept(&conn, "p").unwrap().settings;
        assert_eq!(settings.len(), 1);
        assert_eq!(settings.get("crf"), Some(&json!(18)));
    }

    /// Turning a plugin off and on again costs it nothing, and setting a value
    /// on one that is off does not turn it back on.
    #[test]
    fn being_off_and_being_set_are_two_things() {
        let (conn, _profile_id) = fixtures::workspace();
        let manifest = a_manifest();

        set_value(&conn, "p", &manifest, "crf", Some(json!(18))).unwrap();
        set_enabled(&conn, "p", false).unwrap();
        assert!(!kept(&conn, "p").unwrap().enabled);
        assert_eq!(
            kept(&conn, "p").unwrap().settings.get("crf"),
            Some(&json!(18))
        );

        set_value(&conn, "p", &manifest, "channel", Some(json!("Sea"))).unwrap();
        assert!(!kept(&conn, "p").unwrap().enabled, "still off");

        set_enabled(&conn, "p", true).unwrap();
        assert!(kept(&conn, "p").unwrap().enabled);
        assert_eq!(kept(&conn, "p").unwrap().settings.len(), 2);
    }

    #[test]
    fn the_list_reads_what_is_kept_for_each_plugin() {
        let (conn, _profile_id) = fixtures::workspace();
        let manifest = a_manifest();
        set_enabled(&conn, "off", false).unwrap();
        set_value(&conn, "set", &manifest, "crf", Some(json!(18))).unwrap();

        let mut plugins = [found("off"), found("set"), found("untouched")];
        fill_in(&conn, &mut plugins).unwrap();

        assert!(!plugins[0].enabled);
        assert!(plugins[1].enabled);
        assert_eq!(plugins[1].settings.get("crf"), Some(&json!(18)));
        assert!(plugins[2].enabled);
        assert!(plugins[2].settings.is_empty());
    }

    /// A secret is kept in a file of this machine, outside any space, and
    /// forgotten with nothing (v0.155).
    #[test]
    fn a_secret_is_kept_beside_the_plugins_and_forgotten() {
        let app = tempfile::tempdir().unwrap();
        set_secret(
            app.path(),
            "kilna-plugin-suno",
            "token",
            Some(serde_json::json!("abc")),
        )
        .unwrap();
        assert_eq!(
            secrets(app.path(), "kilna-plugin-suno").get("token"),
            Some(&serde_json::json!("abc"))
        );
        assert!(
            app.path()
                .join("plugin-secrets")
                .join("kilna-plugin-suno.json")
                .is_file()
        );
        set_secret(app.path(), "kilna-plugin-suno", "token", None).unwrap();
        assert!(secrets(app.path(), "kilna-plugin-suno").is_empty());
        assert!(secrets(app.path(), "kilna-plugin-other").is_empty());
    }

    /// A month's spending is summed over its runs and starts again with
    /// the next month (v0.158).
    #[test]
    fn a_months_spending_is_summed_and_a_new_month_starts_afresh() {
        let app = tempfile::tempdir().unwrap();
        let spent = |used: f64, left: Option<f64>| crate::plugin::PluginQuota {
            used,
            left,
            limit: None,
            unit: "credits".into(),
        };
        count_quota(
            app.path(),
            "kilna-plugin-suno",
            "2026-11",
            &spent(10.0, Some(490.0)),
        )
        .unwrap();
        let now = count_quota(
            app.path(),
            "kilna-plugin-suno",
            "2026-11",
            &spent(5.0, None),
        )
        .unwrap();
        assert!((now.used - 15.0).abs() < f64::EPSILON);
        assert_eq!(
            now.left,
            Some(490.0),
            "the last word on what is left stands"
        );

        assert_eq!(quotas(app.path(), "2026-11")["kilna-plugin-suno"].len(), 1);
        assert!(
            quotas(app.path(), "2026-12").is_empty(),
            "last month is not this one's"
        );
        let next = count_quota(
            app.path(),
            "kilna-plugin-suno",
            "2026-12",
            &spent(2.0, Some(58.0)),
        )
        .unwrap();
        assert!((next.used - 2.0).abs() < f64::EPSILON);
    }

    /// What a service allows in a month is the plan's: said once, it holds
    /// the month's count, `12 / 60`, and the next month starts from nothing
    /// against it before anything is spent (v0.178).
    #[test]
    fn a_monthly_allowance_outlives_its_month() {
        let app = tempfile::tempdir().unwrap();
        let spent = |used: f64, limit: Option<f64>| crate::plugin::PluginQuota {
            used,
            left: None,
            limit,
            unit: "downloads".into(),
        };
        count_quota(
            app.path(),
            "kilna-plugin-suno",
            "2026-11",
            &spent(10.0, Some(60.0)),
        )
        .unwrap();
        let now = count_quota(
            app.path(),
            "kilna-plugin-suno",
            "2026-11",
            &spent(2.0, None),
        )
        .unwrap();
        assert_eq!(now.limit, Some(60.0), "said once, it stands");
        assert!((now.used - 12.0).abs() < f64::EPSILON);

        let december = quotas(app.path(), "2026-12");
        let fresh = &december["kilna-plugin-suno"][0];
        assert!(
            fresh.used.abs() < f64::EPSILON,
            "a new month starts at nothing"
        );
        assert_eq!(fresh.limit, Some(60.0));
        assert_eq!(fresh.month, "2026-12");

        let next = count_quota(
            app.path(),
            "kilna-plugin-suno",
            "2026-12",
            &spent(1.0, None),
        )
        .unwrap();
        assert_eq!(
            next.limit,
            Some(60.0),
            "carried into the month it is spent in"
        );
        assert!((next.used - 1.0).abs() < f64::EPSILON);
    }

    /// One plugin spends in two units - a song in credits, its download in
    /// downloads - and each is counted apart: a run in one does not begin
    /// the other's month again (v0.231).
    #[test]
    fn each_unit_is_counted_apart() {
        let app = tempfile::tempdir().unwrap();
        let spent = |used: f64, unit: &str| crate::plugin::PluginQuota {
            used,
            left: None,
            limit: (unit == "downloads").then_some(60.0),
            unit: unit.into(),
        };
        for run in [
            spent(10.0, "credits"),
            spent(1.0, "downloads"),
            spent(20.0, "credits"),
        ] {
            count_quota(app.path(), "kilna-plugin-suno", "2026-12", &run).unwrap();
        }
        let month = quotas(app.path(), "2026-12");
        let counts: Vec<(String, f64, Option<f64>)> = month["kilna-plugin-suno"]
            .iter()
            .map(|one| (one.unit.clone(), one.used, one.limit))
            .collect();
        assert_eq!(
            counts,
            [
                ("credits".to_owned(), 30.0, None),
                ("downloads".to_owned(), 1.0, Some(60.0))
            ]
        );
    }

    /// A month kept before units were counted apart - one object per
    /// plugin - is read as that plugin's one unit, and counted on.
    #[test]
    fn a_month_kept_before_units_is_read_as_its_unit() {
        let app = tempfile::tempdir().unwrap();
        std::fs::write(
            quota_file(app.path()),
            r#"{"kilna-plugin-youtube": {"month": "2026-12", "used": 1600, "left": null, "limit": 10000, "unit": "units"}}"#,
        )
        .unwrap();
        let read = quotas(app.path(), "2026-12");
        assert_eq!(read["kilna-plugin-youtube"][0].unit, "units");
        let now = count_quota(
            app.path(),
            "kilna-plugin-youtube",
            "2026-12",
            &crate::plugin::PluginQuota {
                used: 50.0,
                left: None,
                limit: None,
                unit: "units".into(),
            },
        )
        .unwrap();
        assert!((now.used - 1650.0).abs() < f64::EPSILON);
        assert_eq!(now.limit, Some(10000.0));
    }
}
