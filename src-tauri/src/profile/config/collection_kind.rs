//! The kinds a collection can take, and the fields a collection of each
//! keeps.

use serde::{Deserialize, Serialize};

use super::*;

/// The key a collection's month is kept under when its kind declares no field
/// for it: what a period laid out writes, whatever it gathers in.
pub const MONTH_KEY: &str = "month";

/// A kind of collection: an album, a book, a month's pack.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
pub struct CollectionKind {
    pub key: String,
    pub label: Label,
    /// What a collection of the kind says beside its title and its goal, kept
    /// in `collection.meta`: a month's pack says which month it is, how the
    /// month moves and whether it was held against the neighbours. The same
    /// fields a work has, drawn by the same boxes; what only a work means by
    /// them - the kinds, the numbering, the author's key - says nothing here.
    /// Added in v0.179 - a document without it is the same document.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<MetaField>,
}

impl ProfileConfig {
    /// The key a collection of `kind` keeps its month under: the kind's field
    /// of the type `month`, or [`MONTH_KEY`] where it declares none. The one
    /// answer the guard of repeats, the quotas and a period laid out read, so
    /// a profile that calls the field something else is read all the same.
    pub fn month_key(&self, kind: &str) -> &str {
        self.collection_kinds
            .iter()
            .find(|known| known.key == kind)
            .and_then(|known| {
                known
                    .fields
                    .iter()
                    .find(|field| field.field_type == MetaFieldType::Month)
            })
            .map_or(MONTH_KEY, |field| field.key.as_str())
    }
}
