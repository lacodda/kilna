//! A release's numbers kept: from YouTube Studio's export (v0.160), or as a
//! publishing plugin read them (v0.227, ADR 0126).

use std::collections::BTreeMap;

use rusqlite::Connection;

use crate::analytics::{self, AnalyticsImport};
use crate::db::unit::atomically;
use crate::error::Result;
use crate::release::{self, ReleasePatch};

/// Keep the numbers of every row matched to a release, as its
/// `meta.analytics`, in one unit: one undo takes the whole import back.
/// How many releases were given numbers.
pub fn keep(conn: &Connection, import: &AnalyticsImport) -> Result<u32> {
    let readings: Vec<(&str, &BTreeMap<String, f64>)> = import
        .rows
        .iter()
        .filter_map(|row| Some((row.release_id.as_deref()?, &row.metrics)))
        .collect();
    keep_readings(conn, &readings, analytics::FROM_EXPORT)
}

/// Keep `readings` - a release's id and its numbers - read `from` one
/// source, in one unit. A release gone since, or a reading with no number,
/// is passed over. How many releases were given numbers.
pub fn keep_readings(
    conn: &Connection,
    readings: &[(&str, &BTreeMap<String, f64>)],
    from: &str,
) -> Result<u32> {
    let at = crate::time::now();
    atomically(conn, |conn| {
        let mut kept = 0;
        for (id, metrics) in readings {
            if metrics.is_empty() {
                continue;
            }
            let Some(found) = release::get(conn, id)? else {
                continue;
            };
            super::release::update(
                conn,
                id,
                ReleasePatch {
                    meta: Some(analytics::with_numbers(&found.meta, metrics, &at, from)),
                    ..ReleasePatch::default()
                },
            )?;
            kept += 1;
        }
        Ok(kept)
    })
}
