//! The characters (v1.20, ADR 0179): the cards of the canon that are
//! somebody, with what a screen of them sorts and finds them by - a role, a
//! part, the groups they are in, how far each has got, and whether the words a
//! picture is drawn from still hold.
//!
//! Nothing here is a second record of a character: the card is the one place
//! it is written, and everything counted is counted when it is asked for.

use std::collections::BTreeMap;

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use super::appearances::{self, Reach};
use super::view::{self, CardFilter, CardSummary};
use super::{Fact, FactStatus, fact};
use crate::error::Result;
use crate::note::{Being, CastPart, Note};
use crate::profile::config::NoteKind;
use crate::shelf::{self, Holds};
use crate::speech::Speech;

/// The section a character's own way of speaking is kept in, in every craft
/// kilna ships.
const VOICE: &str = "voice";

/// Where the words a generator is given for a character stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum DescriptionState {
    /// Written, and the facts it was written from still say the same.
    Fresh,
    /// The facts have changed since.
    Stale,
    /// There are pictures and no words.
    Missing,
    /// Not one picture to draw the character by.
    NoPictures,
}

/// A character as a list of them shows it.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct Character {
    pub card: CardSummary,
    /// The line under the name: the role the person wrote, or the first
    /// statement of the card's first section while there is none.
    pub role: Option<String>,
    /// Whether `role` is the person's own line rather than a fact read in its
    /// place.
    pub role_written: bool,
    pub part: Option<CastPart>,
    pub being: Option<Being>,
    pub starred: bool,
    /// The groups it is in, by id, in the groups' order.
    pub groups: Vec<String>,
    /// Whether the card says how it speaks.
    pub voiced: bool,
    pub reach: Reach,
    /// In how many works it appears.
    pub works: usize,
    /// How many pictures the card holds.
    pub pictures: usize,
    pub description: DescriptionState,
    /// What it looks like: the statements its description is written from.
    pub features: Vec<String>,
}

/// What a caller sets of a character: an absent field is left as it is.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(optional_fields)]
pub struct CastPatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<CastPart>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub being: Option<Being>,
    /// The groups it is in, by name, the whole list: a name nobody has made
    /// yet is made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub groups: Option<Vec<String>>,
}

impl CastPatch {
    pub fn is_empty(&self) -> bool {
        *self == CastPatch::default()
    }

    /// Everything it says, for a person to read: what is said, and the words.
    pub fn said(&self, speech: Speech<'_>) -> Vec<(String, String)> {
        let label = |key: &str| speech.say(&format!("proposalReview.part.{key}"));
        let mut out = Vec::new();
        if let Some(role) = &self.role {
            out.push((label("role"), role.clone()));
        }
        if let Some(part) = self.part {
            let word = speech.say(&format!("characters.partName.{}", part.as_str()));
            out.push((label("castPart"), word));
        }
        if let Some(being) = self.being {
            let word = speech.say(&format!("characters.beingName.{}", being.as_str()));
            out.push((label("being"), word));
        }
        if let Some(groups) = &self.groups {
            out.push((label("groups"), groups.join(", ")));
        }
        out
    }
}

/// The characters of a profile, kind by kind and by name - or, with
/// `every_kind`, everyone and everything a picture can be of: the choice a
/// cover's heroes are picked from.
pub fn characters(conn: &Connection, profile_id: &str, every_kind: bool) -> Result<Vec<Character>> {
    let config = crate::profile::config_for(conn, profile_id)?;
    let listed = |kind: &NoteKind| {
        kind.is_card() && !kind.root && (kind.character || (every_kind && !kind.pictureless))
    };
    let mut notes: BTreeMap<String, Note> = crate::note::list(
        conn,
        profile_id,
        &crate::note::NoteFilter {
            canon: Some(true),
            ..crate::note::NoteFilter::default()
        },
    )?
    .into_iter()
    .filter(|note| config.note_kind(&note.kind).is_some_and(listed))
    .map(|note| (note.id.clone(), note))
    .collect();
    if notes.is_empty() {
        return Ok(Vec::new());
    }

    let all: Vec<Note> = notes.values().cloned().collect();
    let reach = appearances::reach_of(conn, profile_id, &all)?;
    let pictures = pictures_by_card(conn, profile_id)?;
    let groups = shelf::views(conn, profile_id, Holds::Characters)?;
    let facts = fact::for_profile(conn, profile_id)?;
    let mut by_card: BTreeMap<&str, Vec<&Fact>> = BTreeMap::new();
    for one in facts.iter().filter(|f| f.status != FactStatus::Retired) {
        by_card.entry(one.note_id.as_str()).or_default().push(one);
    }

    let mut out = Vec::with_capacity(notes.len());
    for card in view::cards(conn, profile_id, &CardFilter::default())? {
        let Some(note) = notes.remove(&card.id) else {
            continue;
        };
        let Some(kind) = config.note_kind(&note.kind) else {
            continue;
        };
        let own = by_card.get(note.id.as_str()).cloned().unwrap_or_default();
        let said = |section: &str| {
            own.iter()
                .filter(|fact| fact.section == section)
                .min_by_key(|fact| fact.position)
                .map(|fact| fact.body.clone())
        };
        let held = pictures.get(&note.id).copied().unwrap_or(0);
        let (reach, works) = reach.get(&note.id).copied().unwrap_or((Reach::Nowhere, 0));
        let mut features: Vec<&&Fact> = own
            .iter()
            .filter(|fact| kind.describe_from.contains(&fact.section))
            .collect();
        features.sort_by_key(|fact| fact.position);
        out.push(Character {
            role_written: note.role.is_some(),
            role: note
                .role
                .clone()
                .or_else(|| kind.sections.first().and_then(|first| said(&first.key))),
            part: note.part,
            being: note.being,
            starred: note.starred,
            groups: groups
                .iter()
                .filter(|group| group.note_ids.contains(&note.id))
                .map(|group| group.shelf.id.clone())
                .collect(),
            voiced: own.iter().any(|fact| fact.section == VOICE),
            reach,
            works,
            pictures: held,
            description: description_of(conn, &note, kind, held)?,
            features: features.into_iter().map(|fact| fact.body.clone()).collect(),
            card,
        });
    }
    Ok(out)
}

fn description_of(
    conn: &Connection,
    note: &Note,
    kind: &NoteKind,
    pictures: usize,
) -> Result<DescriptionState> {
    if pictures == 0 {
        return Ok(DescriptionState::NoPictures);
    }
    if note.prompt.is_none() {
        return Ok(DescriptionState::Missing);
    }
    let basis = view::basis_of(conn, note, kind)?;
    Ok(
        if basis.is_some() && note.prompt_basis.as_deref() != basis.as_deref() {
            DescriptionState::Stale
        } else {
            DescriptionState::Fresh
        },
    )
}

fn pictures_by_card(conn: &Connection, profile_id: &str) -> Result<BTreeMap<String, usize>> {
    let mut statement = conn.prepare(
        "SELECT note_id, count(*) FROM asset
          WHERE profile_id = ?1 AND note_id IS NOT NULL GROUP BY note_id",
    )?;
    let rows = statement
        .query_map(params![profile_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows
        .into_iter()
        .map(|(card, count)| (card, usize::try_from(count).unwrap_or(0)))
        .collect())
}

/// The names of the groups a card is in, in the groups' order.
pub fn groups_of(conn: &Connection, note_id: &str) -> Result<Vec<String>> {
    shelf::of_note(conn, note_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canon::Layer;
    use crate::fixtures;
    use crate::note::NotePatch;

    fn one(conn: &Connection, profile_id: &str, id: &str) -> Character {
        characters(conn, profile_id, false)
            .unwrap()
            .into_iter()
            .find(|one| one.card.id == id)
            .unwrap()
    }

    #[test]
    fn only_a_kind_that_is_somebody_is_a_character() {
        let (conn, profile_id) = fixtures::workspace();
        fixtures::card(&conn, &profile_id, "character", "Wren");
        fixtures::card(&conn, &profile_id, "location", "The kiln");
        fixtures::card(&conn, &profile_id, "competitor", "Another studio");
        let names = |every_kind| -> Vec<String> {
            characters(&conn, &profile_id, every_kind)
                .unwrap()
                .into_iter()
                .filter_map(|one| one.card.title)
                .collect()
        };
        assert_eq!(names(false), ["Wren"]);
        assert_eq!(
            names(true),
            ["Wren", "The kiln"],
            "what is never drawn is no hero"
        );
    }

    #[test]
    fn a_role_is_the_written_line_or_the_first_fact() {
        let (conn, profile_id) = fixtures::workspace();
        let wren = fixtures::card(&conn, &profile_id, "character", "Wren");
        assert_eq!(one(&conn, &profile_id, &wren.id).role, None);

        fixtures::fact(&conn, &wren.id, "identity", "The potter's niece");
        let read = one(&conn, &profile_id, &wren.id);
        assert_eq!(read.role.as_deref(), Some("The potter's niece"));
        assert!(!read.role_written);

        crate::note::update(
            &conn,
            &wren.id,
            NotePatch {
                role: Some(Some(" the voice of the yard ".into())),
                part: Some(Some(CastPart::Main)),
                being: Some(Some(Being::Human)),
                starred: Some(true),
                ..NotePatch::default()
            },
        )
        .unwrap();
        let read = one(&conn, &profile_id, &wren.id);
        assert_eq!(read.role.as_deref(), Some("the voice of the yard"));
        assert!(read.role_written && read.starred);
        assert_eq!(
            (read.part, read.being),
            (Some(CastPart::Main), Some(Being::Human))
        );
    }

    #[test]
    fn a_character_reaches_the_words_then_a_picture_then_a_clip() {
        let (conn, profile_id) = fixtures::workspace();
        let wren = fixtures::card(&conn, &profile_id, "character", "Wren");
        let reach = || {
            let read = one(&conn, &profile_id, &wren.id);
            (read.reach, read.works)
        };
        assert_eq!(reach(), (Reach::Nowhere, 0));

        let song = fixtures::song(&conn, &profile_id, "Orbit");
        fixtures::version(&conn, &song.id, "lyrics", "Wren left the kiln on");
        assert_eq!(reach(), (Reach::Texts, 1));

        let other = fixtures::song(&conn, &profile_id, "Harbour");
        conn.execute(
            "UPDATE work SET cover = json_object('scene', 'Wren at the window') WHERE id = ?1",
            params![other.id],
        )
        .unwrap();
        assert_eq!(reach(), (Reach::Pictures, 2));
    }

    #[test]
    fn a_description_says_whether_it_can_be_drawn_by() {
        let (conn, profile_id) = fixtures::workspace();
        let wren = fixtures::card(&conn, &profile_id, "character", "Wren");
        let looks = fixtures::fact(&conn, &wren.id, "looks", "A grey braid");
        fixtures::fact(&conn, &wren.id, "voice", "Short sentences");
        let read = one(&conn, &profile_id, &wren.id);
        assert_eq!(read.description, DescriptionState::NoPictures);
        assert_eq!(read.features, ["A grey braid"]);
        assert!(read.voiced);

        conn.execute(
            "INSERT INTO asset (id, profile_id, note_id, kind, path, created_at)
             VALUES ('p', ?1, ?2, 'portrait', 'wren.jpg', '2026-10-01T00:00:00Z')",
            params![profile_id, wren.id],
        )
        .unwrap();
        assert_eq!(
            one(&conn, &profile_id, &wren.id).description,
            DescriptionState::Missing
        );

        crate::actions::canon::describe(&conn, &wren.id, Some("A grey braid.".into()), None)
            .unwrap();
        assert_eq!(
            one(&conn, &profile_id, &wren.id).description,
            DescriptionState::Fresh
        );

        crate::actions::canon::update_fact(
            &conn,
            &looks.id,
            crate::canon::FactPatch {
                body: Some("A white braid".into()),
                layer: Some(Layer::Public),
                ..crate::canon::FactPatch::default()
            },
        )
        .unwrap();
        assert_eq!(
            one(&conn, &profile_id, &wren.id).description,
            DescriptionState::Stale
        );
    }

    #[test]
    fn a_character_and_its_groups_change_and_come_back_as_one() {
        let (conn, profile_id) = fixtures::workspace();
        let wren = fixtures::card(&conn, &profile_id, "character", "Wren");
        let groups = |names: &[&str]| Some(names.iter().map(|n| (*n).to_owned()).collect());
        let set = |part, names| {
            crate::actions::canon::set_character(
                &conn,
                &wren.id,
                NotePatch {
                    part: Some(Some(part)),
                    ..NotePatch::default()
                },
                names,
            )
            .unwrap();
        };
        set(CastPart::Episodic, groups(&["Relatives"]));
        set(CastPart::Main, groups(&["The yard", "relatives "]));
        assert_eq!(
            groups_of(&conn, &wren.id).unwrap(),
            ["Relatives", "The yard"]
        );
        set(CastPart::Main, groups(&["The yard"]));
        assert_eq!(groups_of(&conn, &wren.id).unwrap(), ["The yard"]);

        for held in [vec!["Relatives", "The yard"], vec!["Relatives"]] {
            let offer = crate::undo::last(&conn).unwrap().unwrap();
            crate::undo::undo(&conn, &offer.operation_id).unwrap();
            assert_eq!(groups_of(&conn, &wren.id).unwrap(), held);
        }
        assert_eq!(
            one(&conn, &profile_id, &wren.id).part,
            Some(CastPart::Episodic)
        );
    }
}
