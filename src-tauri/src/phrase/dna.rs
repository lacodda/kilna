//! What a channel sounds like, in the phrases of its own songs (v1.31).
//!
//! Nobody keeps this list: it is read off the main style of every work, each
//! phrase with how many works say it. What the owner keeps is the basket -
//! the phrases that were said and are no longer the channel. They leave this
//! list and stay in the songs.

use std::collections::BTreeMap;

use rusqlite::{Connection, params};
use serde::Serialize;

use super::line::{self, LinePhrase};
use super::{Dictionary, Fields, TAG_WORDS, key_of, looks_like_a_tag};
use crate::error::{Error, Result};

/// A phrase of the channel's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(optional_fields)]
pub struct DnaPhrase {
    pub phrase: String,
    /// The phrase as phrases are compared: what it is taken out by.
    pub key: String,
    /// The block it stands in; none for a phrase nobody put in one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub type_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub brick_id: Option<String>,
    /// How many works say it in their main text.
    pub works: usize,
}

/// The channel's sound.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct ChannelDna {
    /// How many works it was read off.
    pub works: usize,
    /// The phrases, the most widely said first.
    pub phrases: Vec<DnaPhrase>,
    /// The ones taken out, the last taken out first.
    pub out: Vec<DnaPhrase>,
}

/// Read the channel's sound off its works.
pub fn of(conn: &Connection, profile_id: &str, composition_key: &str) -> Result<ChannelDna> {
    let config = crate::profile::config_for(conn, profile_id)?;
    let composition = config
        .composition(composition_key)
        .ok_or_else(|| Error::not_found("composition", composition_key))?;
    let dictionary = Dictionary::of(conn, profile_id, composition)?;

    // The main version of the role, or its newest where none was chosen: the
    // text the role reads as everywhere else.
    let mut statement = conn.prepare(
        "SELECT w.kind, w.meta, v.body, v.meta FROM work w
         JOIN work_version v ON v.id = (
             SELECT one.id FROM work_version one
             WHERE one.work_id = w.id AND one.role = ?2
             ORDER BY one.is_main DESC, one.revision DESC LIMIT 1)
         WHERE w.profile_id = ?1",
    )?;
    let texts = statement
        .query_map(params![profile_id, composition.role], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, Option<String>>(3)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    let json = |text: Option<String>| {
        text.and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
            .unwrap_or_default()
    };
    let mut dna = ChannelDna::default();
    let mut found: BTreeMap<String, DnaPhrase> = BTreeMap::new();
    for (kind, meta, body, version_meta) in texts {
        if !composition.kinds.contains(&kind) || body.trim().is_empty() {
            continue;
        }
        let fields = Fields::of(&config, composition, &json(meta)).with_every_number();
        let filed = line::filed_in(&json(version_meta));
        dna.works += 1;
        for phrase in line::phrases_of(&body, &dictionary, &fields, &filed) {
            if !belongs(&phrase, &dictionary) {
                continue;
            }
            // By the brick where there is one, so either number of a phrase
            // is the same phrase.
            let brick = phrase
                .brick_id
                .as_deref()
                .and_then(|_| dictionary.find(&phrase.text));
            let said = brick
                .and_then(|brick| brick.description.clone())
                .unwrap_or(phrase.text);
            let key = key_of(&said);
            let one = found.entry(key.clone()).or_insert_with(|| DnaPhrase {
                phrase: said,
                key,
                type_key: None,
                brick_id: phrase.brick_id,
                works: 0,
            });
            one.type_key = one.type_key.take().or(phrase.type_key);
            one.works += 1;
        }
    }

    for (key, said) in basket(conn, profile_id, composition_key)? {
        dna.out.push(found.remove(&key).unwrap_or_else(|| {
            let brick = dictionary.find(&said);
            DnaPhrase {
                type_key: brick.map(|brick| brick.type_key.clone()),
                brick_id: brick.map(|brick| brick.id.clone()),
                phrase: said,
                key,
                works: 0,
            }
        }));
    }
    dna.phrases = found.into_values().collect();
    dna.phrases
        .sort_by(|a, b| b.works.cmp(&a.works).then_with(|| a.key.cmp(&b.key)));
    Ok(dna)
}

/// Whether a phrase of a text says anything of the channel: one of the
/// dictionary's or one put in a block, and otherwise a tag nobody set aside -
/// a sentence of a prompt written as prose is that song's alone.
fn belongs(phrase: &LinePhrase, dictionary: &Dictionary) -> bool {
    phrase.type_key.is_some()
        || (phrase.text.split_whitespace().count() <= TAG_WORDS
            && looks_like_a_tag(&phrase.text)
            && !dictionary.aside.contains(&phrase.key))
}

/// The phrases taken out, by key, the last first.
fn basket(conn: &Connection, profile_id: &str, composition: &str) -> Result<Vec<(String, String)>> {
    let mut statement = conn.prepare(
        "SELECT phrase, said FROM phrase_dna_out
         WHERE profile_id = ?1 AND composition = ?2 ORDER BY out_at DESC, phrase",
    )?;
    let rows = statement
        .query_map(params![profile_id, composition], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

/// Take phrases out of the channel's sound, at a recorded moment. Says which
/// were not out already.
pub fn take_out_at(
    conn: &Connection,
    profile_id: &str,
    composition: &str,
    phrases: &[String],
    at: &str,
) -> Result<Vec<String>> {
    let mut statement = conn.prepare(
        "INSERT INTO phrase_dna_out (profile_id, composition, phrase, said, out_at)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT (profile_id, composition, phrase) DO NOTHING",
    )?;
    let mut taken = Vec::new();
    for said in phrases {
        let key = key_of(said);
        if !key.is_empty()
            && statement.execute(params![profile_id, composition, key, said.trim(), at])? > 0
        {
            taken.push(said.clone());
        }
    }
    Ok(taken)
}

/// Bring them back. Says which were out.
pub fn bring_back(
    conn: &Connection,
    profile_id: &str,
    composition: &str,
    phrases: &[String],
) -> Result<Vec<String>> {
    let mut statement = conn.prepare(
        "DELETE FROM phrase_dna_out
         WHERE profile_id = ?1 AND composition = ?2 AND phrase = ?3",
    )?;
    let mut back = Vec::new();
    for said in phrases {
        if statement.execute(params![profile_id, composition, key_of(said)])? > 0 {
            back.push(said.clone());
        }
    }
    Ok(back)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::work::NewWork;
    use crate::work::version::NewVersion;

    fn style(conn: &Connection, work_id: &str, body: &str) -> String {
        crate::actions::version::create(
            conn,
            work_id,
            NewVersion {
                role: "style".into(),
                body: body.into(),
                ..Default::default()
            },
        )
        .unwrap()
        .id
    }

    fn song(conn: &Connection, profile_id: &str, title: &str) -> String {
        crate::work::create(
            conn,
            profile_id,
            NewWork {
                kind: "song".into(),
                title: title.into(),
                ..Default::default()
            },
        )
        .unwrap()
        .id
    }

    fn said(dna: &[DnaPhrase]) -> Vec<(&str, usize)> {
        dna.iter()
            .map(|one| (one.phrase.as_str(), one.works))
            .collect()
    }

    #[test]
    fn a_channel_is_the_phrases_of_its_main_versions() {
        let (conn, profile_id) = fixtures::workspace();
        let first = song(&conn, &profile_id, "Paper lanterns");
        let main = style(&conn, &first, "tin whistle drone, brittle claps, 90 bpm");
        style(&conn, &first, "a sound tried and dropped");
        crate::actions::version::set_main(&conn, &first, &main).unwrap();
        let second = song(&conn, &profile_id, "Harbour lights");
        style(
            &conn,
            &second,
            "Tin Whistle Drone. The voice comes in only after the whole band has left the room.",
        );

        let dna = of(&conn, &profile_id, "sound").unwrap();
        assert_eq!(dna.works, 2);
        assert_eq!(
            said(&dna.phrases),
            [("tin whistle drone", 2), ("brittle claps", 1)],
            "no field, no sentence, nothing of a version that is not the main one"
        );
    }

    #[test]
    fn a_phrase_taken_out_leaves_the_channel_and_comes_back() {
        let (conn, profile_id) = fixtures::workspace();
        let song = song(&conn, &profile_id, "Paper lanterns");
        style(&conn, &song, "tin whistle drone, brittle claps");
        let claps = vec!["Brittle-claps".to_owned()];

        crate::actions::phrase::take_out_of_dna(&conn, "sound", &claps).unwrap();
        let dna = of(&conn, &profile_id, "sound").unwrap();
        assert_eq!(said(&dna.phrases), [("tin whistle drone", 1)]);
        assert_eq!(said(&dna.out), [("brittle claps", 1)]);

        let last = crate::undo::last(&conn).unwrap().unwrap();
        crate::undo::undo(&conn, &last.operation_id).unwrap();
        assert!(of(&conn, &profile_id, "sound").unwrap().out.is_empty());

        crate::actions::phrase::take_out_of_dna(&conn, "sound", &claps).unwrap();
        crate::actions::phrase::bring_back_to_dna(&conn, "sound", &claps).unwrap();
        assert_eq!(of(&conn, &profile_id, "sound").unwrap().phrases.len(), 2);
    }
}
