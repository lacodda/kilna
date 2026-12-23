//! A phrase of a style that is a field of the song (v1.36).
//!
//! A composition closes its text with the work's own fields - the tempo, the
//! key. A style brought from elsewhere says them as phrases, while the fields
//! stand empty, and nothing that reads the fields knows. Such a phrase is
//! told of here, with the value the field would take.

use serde::Serialize;
use serde_json::Value;

use super::{compose, key_of, number_in};
use crate::profile::config::{Composition, MetaFieldType, ProfileConfig};
use crate::work::Work;

/// The field of a work that holds the musical key.
const TONALITY: &str = "key";

/// A field a phrase says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct SaidField {
    /// The key of the work's field.
    pub field: String,
    /// What the field would hold.
    #[ts(type = "string | number")]
    pub value: Value,
}

/// The field of `work` that `text` says and the work does not.
pub(super) fn field_said(
    config: &ProfileConfig,
    composition: &Composition,
    work: &Work,
    text: &str,
) -> Option<SaidField> {
    let meta = Value::Object(work.meta.clone());
    composition.fields.iter().find_map(|part| {
        let field = config.work_meta_fields.iter().find(|field| {
            field.key == part.field && (field.kinds.is_empty() || field.kinds.contains(&work.kind))
        })?;
        let value = match field.field_type {
            MetaFieldType::Number => {
                let (prefix, suffix) = part.template.split_once("{value}")?;
                number(number_in(&key_of(text), &key_of(prefix), &key_of(suffix))?)
            }
            MetaFieldType::Text if field.key == TONALITY => Value::String(tonality(text)?),
            _ => return None,
        };
        let held = compose::field_value(&meta, &part.field);
        let says = compose::field_value(&serde_json::json!({ "v": value.clone() }), "v");
        (held.map(|held| held.to_lowercase()) != says.map(|says| says.to_lowercase())).then(|| {
            SaidField {
                field: part.field.clone(),
                value,
            }
        })
    })
}

/// A whole number is written without its fraction: `92`, not `92.0`.
#[allow(clippy::cast_possible_truncation)]
fn number(value: f64) -> Value {
    if value.fract() == 0.0 && value.abs() < 1e9 {
        Value::from(value as i64)
    } else {
        Value::from(value)
    }
}

/// The musical key a phrase names and nothing besides: `in F-sharp minor` is
/// `F# minor`, while `a minor quarrel` names none.
fn tonality(text: &str) -> Option<String> {
    let lower = text.trim().to_lowercase().replace('-', " ");
    let mut words = lower.split_whitespace().peekable();
    for lead in ["in", "the", "key", "of"] {
        words.next_if_eq(&lead);
    }
    let mut note = words.next()?.chars();
    let letter = note.next().filter(|one| ('a'..='g').contains(one))?;
    let mut sign = match note.as_str() {
        "" => "",
        "#" | "♯" => "#",
        "b" | "♭" => "b",
        _ => return None,
    };
    if sign.is_empty() {
        if words.next_if_eq(&"sharp").is_some() {
            sign = "#";
        } else if words.next_if_eq(&"flat").is_some() {
            sign = "b";
        }
    }
    let mode = words
        .next()
        .filter(|one| ["major", "minor"].contains(one))?;
    words
        .next()
        .is_none()
        .then(|| format!("{}{sign} {mode}", letter.to_ascii_uppercase()))
}

#[cfg(test)]
mod tests {
    use super::tonality;

    #[test]
    fn a_key_is_read_however_it_is_spelled_and_nothing_else_is_one() {
        for (text, key) in [
            ("D minor", "D minor"),
            ("in f-sharp minor", "F# minor"),
            ("Key of Bb major", "Bb major"),
            ("E♭ major", "Eb major"),
        ] {
            assert_eq!(tonality(text).as_deref(), Some(key), "{text}");
        }
        for text in ["a minor quarrel", "minor", "H minor", "in a minor key", "D"] {
            assert_eq!(tonality(text), None, "{text}");
        }
    }
}
