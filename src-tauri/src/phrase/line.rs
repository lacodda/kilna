//! A style text as a line of phrases (v1.31, ADR 0187).
//!
//! The style editor writes a prompt the way a generator weighs one: phrase
//! after phrase, the first the heaviest. A text is read into its phrases
//! here, and the phrases are written back as the text - with the work's own
//! fields closing it - so the window, a trial and an agent get the same words
//! out of the same picks.
//!
//! A phrase need not be the dictionary's. One of the owner's own is put into
//! a block by hand, and which block it stands in is nowhere in its words: the
//! version keeps it in its meta under [`FILED`], so the line opens again as
//! it was built.

use std::collections::BTreeMap;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::artists::{self, NamedArtist};
use super::compose::{self, ComposeProblem};
use super::said::{self, SaidField};
use super::{Dictionary, Fields, key_of, pieces};
use crate::error::{Error, Result};
use crate::profile::config::{Composition, ProfileConfig};

/// The key of a version's meta that says which block each phrase of its text
/// that the dictionary lacks was put in: the phrase, as phrases are compared,
/// to the type.
pub const FILED: &str = "blocks";

/// A phrase put into a line: its words, and the block it stands in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(optional_fields)]
pub struct LinePick {
    pub text: String,
    /// The block it was put in; what the dictionary says of the phrase wins.
    #[serde(default)]
    pub type_key: Option<String>,
}

/// What to write.
#[derive(Debug, Clone, Default, Serialize, Deserialize, ts_rs::TS)]
#[ts(optional_fields)]
pub struct LineRequest {
    /// A key of the profile's `compose`.
    pub composition: String,
    /// The phrases, in the order they are weighed.
    pub picks: Vec<LinePick>,
    /// The work whose fields close the text, when there is one.
    #[serde(default)]
    pub work_id: Option<String>,
}

/// A phrase of a line, as the dictionary knows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(optional_fields)]
pub struct LinePhrase {
    pub text: String,
    /// The phrase as phrases are compared: what a version files it under.
    pub key: String,
    /// The block it stands in; none for a phrase nobody put in one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub type_key: Option<String>,
    /// The brick it is, when the dictionary has it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub brick_id: Option<String>,
    /// A name in it a generator refuses, or a word it takes for one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub artist: Option<NamedArtist>,
    /// The work's field it says, when the field does not: `D minor`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<SaidField>,
}

/// The line written out, and what there is to say about it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct WrittenLine {
    pub text: String,
    /// In characters, as the generator counts them.
    pub length: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub limit: Option<u32>,
    /// The phrases, one for each pick and in the same order.
    pub phrases: Vec<LinePhrase>,
    /// What the work's fields close the text with: `92 bpm`.
    pub closing: Vec<String>,
    /// A block picked fewer or more times than the composition says.
    pub problems: Vec<ComposeProblem>,
}

/// The phrases of a text, in its order; the fields the work closes it with
/// are left out, as they are written anew every time.
pub(super) fn phrases_of(
    text: &str,
    dictionary: &Dictionary,
    fields: &Fields,
    filed: &BTreeMap<String, String>,
) -> Vec<LinePhrase> {
    let pieces = pieces(text);
    let keys: Vec<String> = pieces.iter().map(|piece| key_of(piece.text)).collect();
    let mut out: Vec<LinePhrase> = Vec::new();
    let mut at = 0;
    while at < pieces.len() {
        if keys[at].is_empty() || fields.closes(&keys[at]) {
            at += 1;
            continue;
        }
        // A phrase of the dictionary may hold commas of its own - "false
        // ending, silence, then the song returns" - so the longest run of
        // pieces that is one wins.
        let run = (at + 1..=pieces.len())
            .rev()
            .find(|&end| dictionary.index_of(&keys[at..end].join(" ")).is_some())
            .unwrap_or(at + 1);
        let words = if run == at + 1 {
            pieces[at].text.to_owned()
        } else {
            pieces[at..run]
                .iter()
                .map(|piece| piece.text)
                .collect::<Vec<_>>()
                .join(", ")
        };
        let phrase = known(&words, None, dictionary, filed);
        // Said twice, it is one phrase: a repeat is weight nobody meant.
        if !out.iter().any(|one| one.key == phrase.key) {
            out.push(phrase);
        }
        at = run;
    }
    out
}

/// A phrase as the dictionary knows it, and otherwise as it was filed.
fn known(
    text: &str,
    put: Option<&str>,
    dictionary: &Dictionary,
    filed: &BTreeMap<String, String>,
) -> LinePhrase {
    let text = text.trim();
    let key = key_of(text);
    let brick = dictionary.find(text);
    LinePhrase {
        type_key: brick
            .map(|brick| brick.type_key.clone())
            .or_else(|| put.map(str::to_owned))
            .or_else(|| filed.get(&key).cloned()),
        brick_id: brick.map(|brick| brick.id.clone()),
        artist: artists::named(text),
        field: None,
        text: text.to_owned(),
        key,
    }
}

/// Where a version's own phrases were put, as its meta keeps it.
pub(super) fn filed_in(meta: &Value) -> BTreeMap<String, String> {
    meta.get(FILED)
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(key, block)| Some((key.clone(), block.as_str()?.to_owned())))
        .collect()
}

fn composition_of<'a>(config: &'a ProfileConfig, key: &str) -> Result<&'a Composition> {
    config
        .composition(key)
        .ok_or_else(|| Error::not_found("composition", key))
}

/// The phrases of a version's text.
pub fn read(
    conn: &Connection,
    profile_id: &str,
    composition: &str,
    version_id: &str,
) -> Result<Vec<LinePhrase>> {
    let config = crate::profile::config_for(conn, profile_id)?;
    let composition = composition_of(&config, composition)?;
    let version = crate::work::version::get(conn, version_id)?
        .ok_or_else(|| Error::not_found("version", version_id))?;
    let work = crate::work::get(conn, &version.work_id)?
        .ok_or_else(|| Error::not_found("work", version.work_id.clone()))?;
    let meta = Value::Object(work.meta);
    let filed = filed_in(&Value::Object(version.meta));
    Ok(phrases_of(
        &version.body,
        &Dictionary::of(conn, profile_id, composition)?,
        &Fields::of(&config, composition, &meta),
        &filed,
    ))
}

/// The phrases of a text that is no version's: a trial's (v1.32). `work_id` is
/// the work whose fields may close it.
pub fn read_text(
    conn: &Connection,
    profile_id: &str,
    composition: &str,
    text: &str,
    work_id: Option<&str>,
) -> Result<Vec<LinePhrase>> {
    let config = crate::profile::config_for(conn, profile_id)?;
    let composition = composition_of(&config, composition)?;
    let meta = compose::meta_of(conn, &config, composition, work_id)?;
    Ok(phrases_of(
        text,
        &Dictionary::of(conn, profile_id, composition)?,
        &Fields::of(&config, composition, &meta),
        &BTreeMap::new(),
    ))
}

/// Write the line.
pub fn write(conn: &Connection, profile_id: &str, request: &LineRequest) -> Result<WrittenLine> {
    let config = crate::profile::config_for(conn, profile_id)?;
    let composition = composition_of(&config, &request.composition)?;
    let meta = compose::meta_of(conn, &config, composition, request.work_id.as_deref())?;
    let closing = compose::closing(composition, &meta);
    let dictionary = Dictionary::of(conn, profile_id, composition)?;

    let work = request
        .work_id
        .as_deref()
        .map(|id| crate::work::get(conn, id))
        .transpose()?
        .flatten();

    let none = BTreeMap::new();
    let phrases: Vec<LinePhrase> = request
        .picks
        .iter()
        .map(|pick| {
            let put = pick
                .type_key
                .as_deref()
                .filter(|key| composition.types().any(|one| one == *key));
            known(&pick.text, put, &dictionary, &none)
        })
        .map(|phrase| LinePhrase {
            field: work
                .as_ref()
                .and_then(|work| said::field_said(&config, composition, work, &phrase.text)),
            ..phrase
        })
        .collect();
    let blocks: Vec<String> = phrases
        .iter()
        .filter_map(|phrase| phrase.type_key.clone())
        .collect();
    let text = phrases
        .iter()
        .map(|phrase| phrase.text.as_str())
        .filter(|text| !text.is_empty())
        .chain(closing.iter().map(String::as_str))
        .collect::<Vec<_>>()
        .join(composition.separator());

    Ok(WrittenLine {
        length: text.chars().count(),
        text,
        limit: composition.limit,
        closing,
        problems: compose::problems(composition, &blocks),
        phrases,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::style_brick::{NewStyleBrick, create};
    use crate::work::version::NewVersion;
    use crate::work::{NewWork, Work};

    fn phrase(conn: &Connection, profile_id: &str, type_key: &str, text: &str) -> String {
        create(
            conn,
            profile_id,
            NewStyleBrick {
                type_key: type_key.into(),
                name: text.into(),
                description: Some(text.into()),
                ..Default::default()
            },
        )
        .unwrap()
        .id
    }

    fn song(conn: &Connection, profile_id: &str) -> Work {
        crate::work::create(
            conn,
            profile_id,
            NewWork {
                kind: "song".into(),
                title: "Paper lanterns".into(),
                meta: serde_json::json!({ "bpm": 84, "key": "D minor" })
                    .as_object()
                    .cloned(),
                ..Default::default()
            },
        )
        .unwrap()
    }

    fn version(conn: &Connection, work: &Work, body: &str, meta: Option<Value>) -> String {
        crate::actions::version::create(
            conn,
            &work.id,
            NewVersion {
                role: "style".into(),
                body: body.into(),
                meta: meta.and_then(|meta| meta.as_object().cloned()),
                ..Default::default()
            },
        )
        .unwrap()
        .id
    }

    #[test]
    fn a_text_is_read_into_its_phrases_and_written_back_the_same() {
        let (conn, profile_id) = fixtures::workspace();
        let ending = phrase(
            &conn,
            &profile_id,
            "dynamics",
            "false stop, a held breath, then the band again",
        );
        let song = song(&conn, &profile_id);
        let text =
            "paper-thin drums, false stop, a held breath, then the band again, 84 bpm, D minor";
        let id = version(
            &conn,
            &song,
            text,
            Some(serde_json::json!({ "blocks": { "paper thin drums": "groove" } })),
        );

        let read = read(&conn, &profile_id, "sound", &id).unwrap();
        assert_eq!(
            read.len(),
            2,
            "one phrase with its own commas, no fields: {read:?}"
        );
        assert_eq!(
            read[0].type_key.as_deref(),
            Some("groove"),
            "where the version filed it"
        );
        assert_eq!(read[0].brick_id, None);
        assert_eq!(read[1].brick_id.as_deref(), Some(ending.as_str()));

        let written = write(
            &conn,
            &profile_id,
            &LineRequest {
                composition: "sound".into(),
                picks: read
                    .iter()
                    .map(|one| LinePick {
                        text: one.text.clone(),
                        type_key: one.type_key.clone(),
                    })
                    .collect(),
                work_id: Some(song.id),
            },
        )
        .unwrap();
        assert_eq!(written.text, text);
        assert_eq!(written.closing, ["84 bpm", "D minor"]);
        assert!(!written.problems.iter().any(|p| p.type_key == "groove"));
        assert!(written.problems.iter().any(|p| p.type_key == "genre"));
    }

    #[test]
    fn a_phrase_that_says_a_field_the_song_lacks_is_kept_and_told_of() {
        let (conn, profile_id) = fixtures::workspace();
        let song = crate::work::create(
            &conn,
            &profile_id,
            NewWork {
                kind: "song".into(),
                title: "Paper lanterns".into(),
                ..Default::default()
            },
        )
        .unwrap();
        let id = version(&conn, &song, "slow drums, 84 bpm, in d minor", None);
        let picks: Vec<LinePick> = read(&conn, &profile_id, "sound", &id)
            .unwrap()
            .into_iter()
            .map(|one| LinePick {
                text: one.text,
                type_key: None,
            })
            .collect();
        assert_eq!(picks.len(), 3, "the tempo is nowhere but here: {picks:?}");

        let written = write(
            &conn,
            &profile_id,
            &LineRequest {
                composition: "sound".into(),
                picks,
                work_id: Some(song.id),
            },
        )
        .unwrap();
        let fields: Vec<_> = written
            .phrases
            .iter()
            .map(|one| {
                one.field
                    .as_ref()
                    .map(|said| (said.field.as_str(), said.value.clone()))
            })
            .collect();
        assert_eq!(
            fields,
            [
                None,
                Some(("bpm", serde_json::json!(84))),
                Some(("key", serde_json::json!("D minor"))),
            ]
        );
    }

    #[test]
    fn a_name_in_the_line_is_said_beside_its_phrase() {
        let (conn, profile_id) = fixtures::workspace();
        let written = write(
            &conn,
            &profile_id,
            &LineRequest {
                composition: "sound".into(),
                picks: vec![LinePick {
                    text: "Radiohead-style falsetto".into(),
                    type_key: Some("vocal".into()),
                }],
                work_id: None,
            },
        )
        .unwrap();
        let artist = written.phrases[0].artist.clone().unwrap();
        assert!(artist.sure);
        assert_eq!(artist.said, "Radiohead");
    }

    #[test]
    fn a_block_the_composition_lacks_is_no_place_for_a_phrase() {
        let (conn, profile_id) = fixtures::workspace();
        let written = write(
            &conn,
            &profile_id,
            &LineRequest {
                composition: "sound".into(),
                picks: vec![LinePick {
                    text: "paper-thin drums".into(),
                    type_key: Some("typography".into()),
                }],
                work_id: None,
            },
        )
        .unwrap();
        assert_eq!(written.phrases[0].type_key, None);
    }
}
