//! An answer that files a work: what it should be called, its tags and marks,
//! its tier, what it feels like, the collection it belongs in (v1.39, ADR
//! 0205).
//!
//! An agent could propose these since v0.185, and nothing kilna asks could.
//! The answer is read by the reader the agent's package is read by, so what is
//! proposed is shown, kept one by one and taken back the same way.

use rusqlite::Connection;
use serde_json::{Map, Value};

use super::property;
use super::proposal::WorkPackage;
use crate::error::{Error, Result};
use crate::profile::config::{Label, ProfileConfig};
use crate::work::{self, Work};

/// The value of `produces` that names what a work is filed under.
pub const PROPERTIES: &str = "properties";

/// What an answer may change: what can be told from the text. The rest - how
/// finished it is, its status, its star, its day - is the author's to say.
const TOLD_FROM_THE_TEXT: [&str; 6] = ["title", "tags", "marks", "tier", "vibe", "collection"];

/// How many of the tags and of the collections there are are named: the most
/// used and the first in order.
const NAMED: usize = 60;

/// What an action that files a work appends to its prompt: the shape, how the
/// work stands now, and the words there are to choose from.
pub fn instruction(conn: &Connection, config: &ProfileConfig, work: &Work) -> Result<String> {
    let kind = config.vocabulary(&work.kind);
    let named = |key: &str, label: &Label| match label.as_str() {
        label if label.eq_ignore_ascii_case(key) => format!("`{key}`"),
        label => format!("`{key}` ({label})"),
    };
    let or_none = |said: String| if said.is_empty() { "none".into() } else { said };

    let mut shape = vec![
        "\"title\": \"another title\"".to_owned(),
        "\"tags\": { \"add\": [\"a tag\"], \"remove\": [\"a tag it has\"] }".to_owned(),
    ];
    let used: Vec<String> = work::tags(conn, &work.profile_id)?
        .into_iter()
        .take(NAMED)
        .map(|(tag, _)| tag)
        .collect();
    let mut stands = vec![
        format!("title: “{}”", work.title),
        format!(
            "tags: {}. In use in the space, to be taken before a new word: {}",
            or_none(work.tags.join(", ")),
            or_none(used.join(", ")),
        ),
    ];

    if !config.marks.is_empty() {
        shape.push("\"marks\": { \"add\": [\"a mark\"], \"remove\": [] }".to_owned());
        let known: Vec<String> = config
            .marks
            .iter()
            .map(|mark| named(&mark.key, &mark.label))
            .collect();
        stands.push(format!(
            "marks: {}. There are: {}",
            or_none(work.marks.join(", ")),
            known.join(", "),
        ));
    }
    if !kind.tiers.is_empty() {
        shape.push(
            "\"tier\": { \"tier\": \"a tier\", \"reason\": \"why, in a few words\" }".to_owned(),
        );
        let now = match (
            &work.tier_pinned,
            crate::score::tiers(conn, &work.profile_id)?.get(&work.id),
        ) {
            (Some(held), _) => format!("held at `{held}` by the author"),
            (None, Some(scored)) => format!("`{scored}` by its score"),
            (None, None) => "none".to_owned(),
        };
        let known: Vec<String> = kind
            .tiers
            .iter()
            .map(|tier| named(&tier.key, &tier.label))
            .collect();
        stands.push(format!("tier: {now}. There are: {}", known.join(", ")));
    }
    let vibe = config.vibe();
    shape.push(
        "\"vibe\": { \"mood\": \"a mood\", \"character\": \"a character\", \"complexity\": \"a \
         complexity\" }"
            .to_owned(),
    );
    let own = work.vibe.clone().unwrap_or_default();
    let said: Vec<String> = [own.mood, own.character, own.complexity]
        .into_iter()
        .flatten()
        .collect();
    let list = |keys: Vec<String>| keys.join(", ");
    stands.push(format!(
        "vibe: {}. Moods: {}. Characters: {}. Complexities: {}",
        or_none(said.join(", ")),
        list(
            vibe.moods
                .iter()
                .map(|one| named(&one.key, &one.label))
                .collect()
        ),
        list(
            vibe.characters
                .iter()
                .map(|one| named(&one.key, &one.label))
                .collect()
        ),
        list(
            vibe.complexities
                .iter()
                .map(|one| named(&one.key, &one.label))
                .collect()
        ),
    ));
    let collections = crate::collection::list(conn, &work.profile_id)?;
    if !collections.is_empty() {
        shape.push("\"collection\": \"the title of one there is\"".to_owned());
        let now = collections
            .iter()
            .find(|one| Some(&one.id) == work.collection_id.as_ref())
            .map_or_else(|| "none".to_owned(), |one| format!("“{}”", one.title));
        let known: Vec<String> = collections
            .iter()
            .take(NAMED)
            .map(|one| format!("“{}”", one.title))
            .collect();
        stands.push(format!(
            "collection: {now}. There are: {}",
            known.join(", ")
        ));
    }

    Ok(format!(
        "\n\nEnd your reply with a fenced json block of what you would change about the work, of \
         these keys and in this shape:\n\n```json\n{{\n  {}\n}}\n```\n\nLeave out every key that \
         should stay as it is, and the block itself when all of them should. How the work \
         stands, and what there is to choose from:\n\n- {}\n\nAbove the block say why, for each \
         change: the person takes or leaves them one by one.",
        shape.join(",\n  "),
        stands.join("\n- "),
    ))
}

/// What the answer changes, read against the work as it stands. None when it
/// says only what already is.
///
/// A word the space does not have is left out and named beside the rest; when
/// nothing else was said, that is why there is nothing to propose.
pub fn read(
    conn: &Connection,
    config: &ProfileConfig,
    work: &Work,
    raw: &Value,
) -> Result<Option<WorkPackage>> {
    let said: Map<String, Value> = raw
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(key, value)| TOLD_FROM_THE_TEXT.contains(&key.as_str()) && !value.is_null())
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    let (properties, properties_left_out) = property::read(conn, config, work, &said, false)?;
    if properties.is_empty() {
        if properties_left_out.is_empty() {
            return Ok(None);
        }
        let left_out: Vec<Value> = properties_left_out.into_iter().map(Value::from).collect();
        return Err(Error::refused("mcp.nothingToChangeLeftOut")
            .param("title", work.title.clone())
            .param("left_out", left_out));
    }
    Ok(Some(WorkPackage {
        work_kind: Some(work.kind.clone()),
        properties,
        properties_left_out,
        ..WorkPackage::default()
    }))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::assistant::property::PropertyChange;
    use crate::fixtures;

    fn song() -> (Connection, ProfileConfig, Work) {
        let (conn, profile_id) = fixtures::workspace();
        let song = fixtures::song(&conn, &profile_id, "Tide");
        let config = crate::profile::config_for(&conn, &profile_id).unwrap();
        (conn, config, song)
    }

    #[test]
    fn the_answer_is_told_what_there_is_to_choose_from() {
        let (conn, config, song) = song();
        let told = instruction(&conn, &config, &song).unwrap();
        assert!(told.contains("title: “Tide”"), "{told}");
        assert!(told.contains("tier: none. There are: "), "{told}");
        for tier in &config.vocabulary("song").tiers {
            assert!(told.contains(&format!("`{}`", tier.key)), "{told}");
        }
        assert!(told.contains("Moods: `"), "{told}");
        assert!(
            !told.contains("\"collection\""),
            "there is none to name: {told}"
        );
    }

    #[test]
    fn only_what_the_text_tells_is_changed_and_an_unknown_word_is_named() {
        let (conn, config, song) = song();
        let tier = config.vocabulary("song").tiers[0].key.clone();
        let answer = json!({
            "title": "Tide",
            "tags": { "add": ["farewell"], "remove": ["winter"] },
            "marks": { "add": ["no such mark"] },
            "tier": { "tier": tier, "reason": "the chorus carries it" },
            "star": true,
            "status": "released",
        });
        let package = read(&conn, &config, &song, &answer).unwrap().unwrap();
        let keys: Vec<_> = package.properties.iter().map(PropertyChange::key).collect();
        assert_eq!(keys, ["tags", "tier"], "{:?}", package.properties);
        assert_eq!(package.properties_left_out.len(), 1);
        assert_eq!(package.work_kind.as_deref(), Some("song"));
        assert!(
            package.title.is_none(),
            "a new title is a change of the work's"
        );
    }

    #[test]
    fn what_already_stands_is_nothing_to_propose() {
        let (conn, config, song) = song();
        for answer in [
            json!({}),
            json!({ "title": "Tide", "tier": null }),
            json!([1]),
        ] {
            assert_eq!(read(&conn, &config, &song, &answer).unwrap(), None);
        }
        let unknown = json!({ "tier": { "tier": "GOLD", "reason": "it shines" } });
        assert!(read(&conn, &config, &song, &unknown).is_err());
    }
}
