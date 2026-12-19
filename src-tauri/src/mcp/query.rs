//! The catalogue's search line, read as the window's box reads it (v0.238).
//!
//! `catalogue` took a substring of the title, and the box of the window takes
//! `harbour kind:audio status:draft`. An agent that had seen the one wrote it
//! to the other, and was told no work is called that. The fields are the
//! box's; a word before a colon that is not one of them is a title's own -
//! `Ratio: a love song` - as it is there.

use crate::collection;
use crate::error::{Error, Result};
use crate::mcp::call::{Call, arg};
use crate::mcp::names::folded;
use crate::profile::config::{Label, ProfileConfig};
use crate::score::ScoredWork;

/// What a row is asked, in the order the box lists its fields.
const FIELDS: [&str; 11] = [
    "kind",
    "status",
    "tier",
    "tag",
    "stage",
    "collection",
    "mood",
    "character",
    "complexity",
    "cover",
    "starred",
];

/// What narrows the catalogue: the words a title holds, and the fields.
pub(super) struct Wanted {
    words: String,
    asked: Vec<(&'static str, String)>,
}

impl Wanted {
    /// Read from the call: the line, and the arguments named after its
    /// fields, which say the same. A value the craft has no word for is
    /// refused with the words it has: no rows at all read as an answer.
    pub(super) fn read(call: &Call) -> Result<Self> {
        let mut words = Vec::new();
        let mut asked = Vec::new();
        for term in terms(arg(call.args, "query").unwrap_or_default()) {
            let Some((field, value)) = term.split_once(':').filter(|(_, v)| !v.is_empty()) else {
                words.push(term);
                continue;
            };
            let field = field.to_lowercase();
            if field == "released" {
                return Err(Error::refused("mcp.releasedNotHere"));
            }
            match FIELDS.iter().find(|known| **known == field) {
                Some(known) => asked.push((*known, value.to_owned())),
                None => words.push(term),
            }
        }
        for field in FIELDS {
            if let Some(value) = arg(call.args, field) {
                asked.push((field, value.to_owned()));
            }
        }
        if let Some(wanted) = call
            .args
            .get("starred")
            .and_then(serde_json::Value::as_bool)
        {
            asked.push(("starred", wanted.to_string()));
        }
        Ok(Self {
            words: words.join(" ").to_lowercase(),
            asked: asked
                .into_iter()
                .map(|(field, value)| Ok((field, meant(call, field, &value)?)))
                .collect::<Result<_>>()?,
        })
    }

    pub(super) fn takes(&self, row: &ScoredWork) -> bool {
        row.title.to_lowercase().contains(&self.words)
            && self.asked.iter().all(|(field, value)| {
                let vibe = row.vibe.as_ref().map(|shown| &shown.vibe);
                let said = match *field {
                    "kind" => Some(row.kind.as_str()),
                    "status" => Some(row.status.as_str()),
                    "tier" => row.tier.as_deref(),
                    "tag" => {
                        return row.tags.iter().any(|tag| tag.to_lowercase() == *value);
                    }
                    "stage" => return row.stage.to_string() == *value,
                    "collection" => row.collection_id.as_deref(),
                    "mood" => vibe.and_then(|vibe| vibe.mood.as_deref()),
                    "character" => vibe.and_then(|vibe| vibe.character.as_deref()),
                    "complexity" => vibe.and_then(|vibe| vibe.complexity.as_deref()),
                    "cover" => {
                        return row
                            .cover_at
                            .as_deref()
                            .is_some_and(|at| at.starts_with(value.as_str()));
                    }
                    _ => return row.bookmarked_at.is_some().to_string() == *value,
                };
                said == Some(value.as_str())
            })
    }
}

/// The line's terms: words, with a quoted run kept whole - `tag:"by the sea"`.
fn terms(line: &str) -> Vec<String> {
    let mut terms = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    for letter in line.chars() {
        if letter == '"' {
            quoted = !quoted;
        } else if !quoted && letter.is_whitespace() {
            terms.extend((!current.is_empty()).then(|| std::mem::take(&mut current)));
        } else {
            current.push(letter);
        }
    }
    terms.extend((!current.is_empty()).then_some(current));
    terms
}

/// What `value` of `field` is kept as: the key of the word it names - by the
/// key or by the word the screen shows, in any language - an id, a lower-case
/// tag, a number.
fn meant(call: &Call, field: &str, value: &str) -> Result<String> {
    let unknown = |known: Vec<String>| {
        Error::refused("mcp.unknownValue")
            .param("field", field.to_owned())
            .param("value", value.to_owned())
            .param("known", known.join(", "))
    };
    match field {
        "tag" => Ok(value.to_lowercase()),
        "starred" => match value {
            "true" | "false" => Ok(value.to_owned()),
            _ => Err(unknown(vec!["true".into(), "false".into()])),
        },
        // A day, a month or a year, as the moment it is compared with begins.
        "cover" => {
            let day = match value.len() {
                4 => format!("{value}-01-01"),
                7 => format!("{value}-01"),
                _ => value.to_owned(),
            };
            match day.parse::<jiff::civil::Date>() {
                Ok(_) => Ok(value.to_owned()),
                Err(_) => Err(Error::refused("mcp.badPeriod").param("value", value.to_owned())),
            }
        }
        "collection" => {
            let all = collection::list(call.conn, &call.profile.id)?;
            all.iter()
                .find(|one| one.id == value || folded(&one.title) == folded(value))
                .map(|one| one.id.clone())
                .ok_or_else(|| unknown(all.iter().map(|one| one.title.clone()).collect()))
        }
        _ => {
            let words = vocabulary(call.config, field);
            let wanted = value.to_lowercase();
            words
                .iter()
                .find(|(key, _)| key.to_lowercase() == wanted)
                .or_else(|| {
                    words.iter().find(|(_, label)| {
                        label
                            .words()
                            .iter()
                            .any(|word| word.to_lowercase() == wanted)
                    })
                })
                .map(|(key, _)| key.clone())
                .ok_or_else(|| unknown(words.into_iter().map(|(key, _)| key).collect()))
        }
    }
}

/// The craft's words for a field, each once, in the profile's order.
fn vocabulary(config: &ProfileConfig, field: &str) -> Vec<(String, Label)> {
    let kinds = || config.work_kinds.iter();
    let vibe = config.vibe();
    let all: Vec<(String, Label)> = match field {
        "kind" => kinds()
            .map(|kind| (kind.key.clone(), kind.label.clone()))
            .collect(),
        "status" => kinds()
            .flat_map(|kind| &kind.statuses)
            .map(|status| (status.key.clone(), status.label.clone()))
            .collect(),
        "tier" => kinds()
            .flat_map(|kind| &kind.tiers)
            .map(|tier| (tier.key.clone(), tier.label.clone()))
            .collect(),
        "stage" => config
            .stages()
            .into_iter()
            .map(|stage| (stage.percent.to_string(), stage.label))
            .collect(),
        "mood" => vibe
            .moods
            .into_iter()
            .map(|mood| (mood.key, mood.label))
            .collect(),
        "character" => vibe
            .characters
            .into_iter()
            .map(|character| (character.key, character.label))
            .collect(),
        _ => vibe
            .complexities
            .into_iter()
            .map(|complexity| (complexity.key, complexity.label))
            .collect(),
    };
    let mut seen = std::collections::BTreeSet::new();
    all.into_iter()
        .filter(|(key, _)| seen.insert(key.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::terms;

    #[test]
    fn a_quoted_run_is_one_term() {
        assert_eq!(
            terms(r#"harbour tag:"by the sea"  kind:audio"#),
            ["harbour", "tag:by the sea", "kind:audio"]
        );
        assert!(terms("   ").is_empty());
    }
}
