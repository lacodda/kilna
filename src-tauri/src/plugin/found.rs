//! What an importing plugin says it found (v1.40, ADR 0217): rows in its own
//! words, which kilna holds against the space (`exchange::finds`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// One row of what an `import` command read: a video of a table, a song of a
/// library, a text of a folder.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(default)]
#[ts(rename = "PluginFound")]
pub struct Found {
    /// What it is called there. A row of no title is called by its link.
    pub title: String,
    /// Where it is out: what it is known by before its title.
    pub url: Option<String>,
    /// The day it went out, `YYYY-MM-DD`.
    pub date: Option<String>,
    /// What the row says of itself, in the plugin's words, shown under its
    /// title when it has no numbers to show.
    pub note: Option<String>,
    /// What its platform counted, by the keys a release keeps: `views`,
    /// `avg_view_pct`, `likes`. A key kilna does not know is left out.
    pub numbers: BTreeMap<String, f64>,
    /// The kind of work it would become, by its key. One the space does not
    /// have is as none: the person says which.
    pub kind: Option<String>,
    /// Its text: the first version of the work it would become.
    pub text: Option<String>,
    pub tags: Vec<String>,
    /// Fields of the work it would become, by their keys. One its kind does
    /// not have is left out.
    #[ts(type = "Record<string, unknown>")]
    pub meta: Map<String, Value>,
}
