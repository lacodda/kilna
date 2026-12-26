//! The board of ideas for a publication's cover (v0.89, ADR 0050).
//!
//! Before a person settles on a cover they look at several: their own idea,
//! the same idea worked out by the assistant, a handful the assistant
//! proposes from other angles, the cover a neighbouring publication of the
//! same song already has. Each is a concept of the cover's own shape, judged
//! on its own - starred onto the shortlist, turned down, taken into the
//! constructor - and kept between sessions: a row of `cover_idea`
//! (migration 0034).
//!
//! The neighbours' covers are not stored until they are judged here: they
//! are read live from the other publications of the same song, fitted to
//! this publication's shape, and a star copies one onto the board.
//!
//! What the assistant answers - and what an agent outside the window
//! proposes - is read by [`read`]: every brick, card and variant it names is
//! looked up in the workspace by id or by name, and what is not there is
//! left out and said, rather than refusing a whole answer for one misspelt
//! name.

use std::collections::BTreeMap;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::framing::{
    Colours, Column, Crop, Depth, Drawing, Framing, Layout, Place, Row, Scale, Scheme, Size, Spot,
    Subject,
};
use super::read::{Channel, MarkOption};
use super::{
    Background, Cover, Ground, Hero, Lettering, MarkChoice, MarkPlace, Swatch, TitleColour,
};
use crate::asset::Asset;
use crate::error::{Error, Result};
use crate::minted::Minted;
use crate::profile::config::{Label, ProfileConfig, StyleForm};
use crate::style_brick::StyleBrick;
use crate::work::Work;

/// Where an idea came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
#[ts(rename = "IdeaSource")]
pub enum Source {
    /// The person's own idea, in their words.
    Own,
    /// The person's idea worked out by the assistant.
    Refined,
    /// The assistant's own.
    Ai,
    /// A neighbouring publication's cover, copied when it was starred.
    Sibling,
}

impl Source {
    pub fn as_str(self) -> &'static str {
        match self {
            Source::Own => "own",
            Source::Refined => "refined",
            Source::Ai => "ai",
            Source::Sibling => "sibling",
        }
    }

    fn parse(raw: &str) -> Option<Self> {
        match raw {
            "own" => Some(Source::Own),
            "refined" => Some(Source::Refined),
            "ai" => Some(Source::Ai),
            "sibling" => Some(Source::Sibling),
            _ => None,
        }
    }
}

/// What the person said about an idea. None of them is "not judged yet".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
#[ts(rename = "IdeaVerdict")]
pub enum Verdict {
    /// On the shortlist: an example of what is wanted.
    Star,
    /// "Not that": an example of what is not.
    Rejected,
}

impl Verdict {
    pub fn as_str(self) -> &'static str {
        match self {
            Verdict::Star => "star",
            Verdict::Rejected => "rejected",
        }
    }

    fn parse(raw: &str) -> Option<Self> {
        match raw {
            "star" => Some(Verdict::Star),
            "rejected" => Some(Verdict::Rejected),
            _ => None,
        }
    }
}

/// One idea on a publication's board.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct CoverIdea {
    pub id: String,
    pub profile_id: String,
    /// The publication whose board it is on.
    pub work_id: String,
    pub source: Source,
    /// The publication a neighbour's idea was copied from, while it exists.
    pub from_work_id: Option<String>,
    /// What sets it apart from the others on the board.
    pub angle: String,
    /// What the card is called.
    pub headline: String,
    pub concept: Cover,
    pub verdict: Option<Verdict>,
    /// The proposal it came on the board with - the chat message that
    /// carried it (v0.200). The ideas one acceptance put on the board share
    /// it; the person's own have none.
    pub proposal_message_id: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

/// An idea to put on a board - what the operations log carries.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NewIdea {
    pub work_id: String,
    pub source: Source,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_work_id: Option<String>,
    #[serde(default)]
    pub angle: String,
    #[serde(default)]
    pub headline: String,
    #[serde(default)]
    pub concept: Cover,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verdict: Option<Verdict>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposal_message_id: Option<String>,
}

/// What may change about an idea; `None` leaves a part alone, and
/// `Some(None)` takes the verdict back.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct IdeaPatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub angle: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub headline: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub concept: Option<Cover>,
    #[serde(
        default,
        deserialize_with = "crate::reversal::nullable",
        skip_serializing_if = "Option::is_none"
    )]
    pub verdict: Option<Option<Verdict>>,
}

const SELECT: &str = "SELECT id, profile_id, work_id, source, from_work_id, angle, headline, \
                      concept, verdict, created_at, updated_at, proposal_message_id \
                      FROM cover_idea";

fn read_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<CoverIdea> {
    let source: String = row.get(3)?;
    let concept: String = row.get(7)?;
    let verdict: Option<String> = row.get(8)?;
    Ok(CoverIdea {
        id: row.get(0)?,
        profile_id: row.get(1)?,
        work_id: row.get(2)?,
        // The schema's CHECK holds both words to the four and the two; a
        // word this build does not know reads as the assistant's own rather
        // than failing the whole board.
        source: Source::parse(&source).unwrap_or(Source::Ai),
        from_work_id: row.get(4)?,
        angle: row.get(5)?,
        headline: row.get(6)?,
        concept: serde_json::from_str(&concept).unwrap_or_default(),
        verdict: verdict.as_deref().and_then(Verdict::parse),
        created_at: row.get(9)?,
        updated_at: row.get(10)?,
        proposal_message_id: row.get(11)?,
    })
}

/// The publication an idea is for: a work of the profile whose kind has a
/// cover.
fn a_board(conn: &Connection, profile_id: &str, work_id: &str) -> Result<Work> {
    let work = crate::work::get(conn, work_id)?
        .filter(|work| work.profile_id == profile_id)
        .ok_or_else(|| Error::not_found("work", work_id))?;
    let config = crate::profile::config_for(conn, profile_id)?;
    if !config.vocabulary(&work.kind).cover {
        return Err(Error::refused("idea.noCover").param("title", work.title.clone()));
    }
    Ok(work)
}

/// Put an idea on a publication's board.
///
/// Refused when the publication has no cover, when the idea says nothing at
/// all, when a neighbour's idea names no neighbour (or another's does), and
/// when its concept names a brick, a card or a variant that is not there -
/// the same door the cover itself goes through.
pub fn create_minted(
    conn: &Connection,
    profile_id: &str,
    new: NewIdea,
    minted: Minted,
) -> Result<CoverIdea> {
    a_board(conn, profile_id, &new.work_id)?;
    if !new.concept.holds_anything() && new.headline.trim().is_empty() {
        return Err(Error::refused("idea.empty"));
    }
    match (new.source, new.from_work_id.as_deref()) {
        (Source::Sibling, Some(from)) => {
            crate::work::get(conn, from)?.ok_or_else(|| Error::not_found("work", from))?;
        }
        (Source::Sibling, None) => return Err(Error::refused("idea.siblingWithoutWork")),
        (_, Some(_)) => return Err(Error::refused("idea.workOfNoSibling")),
        (_, None) => {}
    }
    super::check(conn, profile_id, &new.concept)?;

    conn.execute(
        "INSERT INTO cover_idea (id, profile_id, work_id, source, from_work_id, angle, headline,
                                 concept, verdict, created_at, updated_at, proposal_message_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10, ?11)",
        params![
            minted.id(),
            profile_id,
            new.work_id,
            new.source.as_str(),
            new.from_work_id,
            new.angle.trim(),
            new.headline.trim(),
            serde_json::to_string(&new.concept)?,
            new.verdict.map(Verdict::as_str),
            minted.at(),
            new.proposal_message_id,
        ],
    )?;
    get(conn, minted.id())?.ok_or_else(|| Error::Internal("the idea vanished after insert".into()))
}

pub fn get(conn: &Connection, id: &str) -> Result<Option<CoverIdea>> {
    Ok(conn
        .query_row(&format!("{SELECT} WHERE id = ?1"), params![id], read_row)
        .optional()?)
}

/// A publication's board, oldest first: the order the ideas arrived in.
pub fn for_work(conn: &Connection, work_id: &str) -> Result<Vec<CoverIdea>> {
    let mut statement = conn.prepare(&format!(
        "{SELECT} WHERE work_id = ?1 ORDER BY created_at, rowid"
    ))?;
    let rows = statement
        .query_map(params![work_id], read_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// Change an idea: its words, its concept, the person's verdict on it.
pub fn update_at(conn: &Connection, id: &str, patch: IdeaPatch, at: &str) -> Result<CoverIdea> {
    let current = get(conn, id)?.ok_or_else(|| Error::not_found("idea", id))?;
    if let Some(concept) = &patch.concept {
        super::check(conn, &current.profile_id, concept)?;
    }
    let angle = patch.angle.unwrap_or(current.angle);
    let headline = patch.headline.unwrap_or(current.headline);
    let concept = patch.concept.unwrap_or(current.concept);
    let verdict = patch.verdict.unwrap_or(current.verdict);
    conn.execute(
        "UPDATE cover_idea SET angle = ?2, headline = ?3, concept = ?4, verdict = ?5,
                               updated_at = ?6
         WHERE id = ?1",
        params![
            id,
            angle.trim(),
            headline.trim(),
            serde_json::to_string(&concept)?,
            verdict.map(Verdict::as_str),
            at,
        ],
    )?;
    get(conn, id)?.ok_or_else(|| Error::not_found("idea", id))
}

/// The cover a publication has once `idea` is taken into its constructor.
///
/// An idea decides the picture: its idea and scene and what the scene keeps
/// out, the hero, the built frame, the four bricks, the accent, which variant
/// of the mark, the captions and the title's colour (v0.200: an idea's colour
/// was read from an agent and lost on the way into the constructor) - each as
/// the idea has it, an absent one absent. What belongs to
/// the publication stays: the lettered title and whether it goes apart,
/// where and how the mark goes, the switches of the channel's details, the
/// person's own words and the prompt as it was last copied.
///
/// An idea of words alone - the person's own, never worked out - is an idea
/// for the cover being built, not a cover to start from: it changes only the
/// words of the idea.
pub fn taken_into(cover: &Cover, idea: &Cover) -> Cover {
    if !idea.is_built() {
        return Cover {
            idea: idea.idea.clone(),
            ..cover.clone()
        };
    }
    Cover {
        idea: idea.idea.clone(),
        scene: idea.scene.clone(),
        avoid: idea.avoid.clone(),
        heroes: idea.heroes.clone(),
        staging: idea.staging,
        framing: idea.framing,
        bricks: idea.bricks.clone(),
        accent: idea.accent.clone(),
        mark: mark_taken(&cover.mark, &idea.mark),
        lettering: Lettering {
            captions: idea.lettering.captions.clone(),
            colour: idea.lettering.colour.clone(),
            ..cover.lettering.clone()
        },
        ..cover.clone()
    }
}

/// The publication's mark once an idea is taken in. The idea decides the
/// variant, and whether there is a mark at all (v0.200): an idea of no mark
/// takes it off, and an idea naming a variant puts back a mark the
/// publication had taken off - in its corner, the place a mark starts in.
/// Where it sits and how it is put on stay the publication's.
fn mark_taken(cover: &MarkChoice, idea: &MarkChoice) -> MarkChoice {
    let place = match (idea.place, idea.variant.is_some()) {
        (MarkPlace::None, _) => MarkPlace::None,
        (_, true) if cover.place == MarkPlace::None => MarkPlace::default(),
        _ => cover.place,
    };
    MarkChoice {
        variant: idea.variant.clone(),
        place,
        ..cover.clone()
    }
}

/// What an idea decides, and nothing else - what two ideas are compared by.
fn decided(concept: &Cover) -> Cover {
    taken_into(&Cover::default(), concept)
}

/// Whether two concepts are one picture: everything they decide but the
/// words the person says it in. A copy of a neighbour's cover whose words
/// were edited on the board is the same copy (v0.242) - the neighbour is not
/// offered again beside it.
fn same_picture(one: &Cover, other: &Cover) -> bool {
    let wordless = |concept: &Cover| Cover {
        idea: String::new(),
        ..decided(concept)
    };
    wordless(one) == wordless(other)
}

/// `concept` in a picture of `shape`. A tall picture has no room beside the
/// hero: a layout built around a side becomes the centred one, and a title
/// kept to a side goes to the top. Everything else reads the same in any
/// shape - the frame is shares of the picture, not pixels.
pub fn fitted(concept: &Cover, shape: super::framing::Shape) -> Cover {
    let Some(framing) = concept.framing else {
        return concept.clone();
    };
    if shape.width >= shape.height {
        return concept.clone();
    }
    let mut fitted = framing;
    if matches!(
        framing.layout,
        Layout::EmblemLeft | Layout::EmblemRight | Layout::Split
    ) {
        fitted = Layout::Centre.defaults();
        fitted.crop = framing.crop;
    }
    fitted.column = Column::Centre;
    if matches!(fitted.place, Place::Left | Place::Right | Place::Vertical) {
        fitted.place = Place::Top;
    }
    Cover {
        framing: Some(fitted),
        ..concept.clone()
    }
}

/// A brick as a card of the board names it.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[ts(rename = "IdeaBrick")]
pub struct Named {
    pub id: String,
    pub name: String,
    /// The name per language, while it is the one the set shipped.
    pub label: Option<Label>,
    /// The colour of a ground.
    pub colour: Option<String>,
    /// The first reference picture of an image style.
    pub picture: Option<Asset>,
}

/// A layer an idea names above its style: the light, the lens, the pose.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[ts(rename = "IdeaLayer")]
pub struct LayerNamed {
    /// The place it fills, which is the key of its type (`LAYERS`).
    pub place: String,
    pub brick: Named,
}

/// What a card of the board shows of a concept.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[ts(rename = "IdeaLook")]
pub struct Look {
    /// The built frame drawn in the board's shape.
    pub scheme: Option<Scheme>,
    pub layout: Option<Layout>,
    pub style: Option<Named>,
    pub background: Option<Named>,
    /// The variant of the mark: its status and file.
    pub mark: Option<MarkOption>,
    /// The heroes' cards, by name, the first first (v0.254).
    pub heroes: Vec<String>,
    /// The layers it names, in the order a prompt says them (v0.242): an
    /// idea has carried them since v0.174, and the board showed them only
    /// once the idea was in the constructor.
    pub layers: Vec<LayerNamed>,
    /// What the picture is of, for a concept that has a picture.
    pub subject: Option<Subject>,
    /// A flat disc of the accent stands behind the subject.
    pub disc: bool,
    /// What the chosen background is to the picture, when one is chosen.
    pub ground: Option<Ground>,
}

/// An idea as the board shows it.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[ts(rename = "IdeaCard")]
pub struct Card {
    pub idea: CoverIdea,
    pub look: Look,
    /// The title of the neighbour a copied idea came from, while it exists.
    pub from_title: Option<String>,
    /// What a generator made of it: the cover, or the newest of the pictures
    /// that came while the cover was built from it (v1.0). For a neighbour's
    /// cover copied as it stands, the neighbour's own.
    pub picture: Option<Asset>,
}

/// A neighbouring publication's cover, offered on the board.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[ts(rename = "SiblingCover")]
pub struct Sibling {
    pub work_id: String,
    pub title: String,
    pub kind: String,
    /// Its cover, fitted to this publication's shape.
    pub concept: Cover,
    pub look: Look,
    /// Its final picture, when it has one.
    pub picture: Option<Asset>,
}

/// A publication's board of ideas.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct CoverBoard {
    /// The shape the schemes are drawn in.
    pub format: String,
    pub ideas: Vec<Card>,
    /// The neighbours' covers not yet copied onto this board as they stand.
    pub siblings: Vec<Sibling>,
}

/// What a board is drawn from: the bricks, cards and the channel, read once.
struct Lookup {
    channel: Channel,
    shape: super::framing::Shape,
    /// How the places of that shape set the title (v0.255).
    rules: crate::profile::config::CoverTitle,
}

impl Lookup {
    fn look(&self, conn: &Connection, concept: &Cover) -> Result<Look> {
        let brick = |id: Option<&str>| -> Result<Option<StyleBrick>> {
            match id {
                Some(id) => crate::style_brick::get(conn, id),
                None => Ok(None),
            }
        };
        let style = match brick(concept.bricks.style.as_deref())? {
            Some(found) => {
                let picture = crate::asset::for_style_brick(conn, &found.id)?
                    .into_iter()
                    .next();
                Some(Named {
                    id: found.id,
                    name: found.name,
                    label: found.label,
                    colour: found.colours.first().cloned(),
                    picture,
                })
            }
            None => None,
        };
        let background = match concept.bricks.background_colour() {
            // A ground of the idea's own colour is named by its words.
            Some(colour) => Some(Named {
                id: String::new(),
                name: if colour.name.trim().is_empty() {
                    colour.color.clone()
                } else {
                    colour.name.clone()
                },
                label: None,
                colour: Some(colour.color.clone()),
                picture: None,
            }),
            None => brick(concept.bricks.background_brick())?.map(|found| Named {
                id: found.id,
                name: found.name,
                label: found.label,
                colour: found.colours.first().cloned(),
                picture: None,
            }),
        };
        let colours = Colours::on(
            background
                .as_ref()
                .and_then(|named| named.colour.as_deref()),
            concept.accent.as_ref().map(|accent| accent.color.as_str()),
        );
        // Drawn as the cover would be: the title in the band its places
        // keep, the heroes beside the first around it (v0.255).
        let framed = concept
            .framing
            .map(|framing| framing.for_title(&self.rules));
        let standing: Vec<&Hero> = concept.heroes.iter().collect();
        let beside = super::spots_in(framed, &standing);
        let scheme = framed.map(|framing| {
            framing.scheme(Drawing {
                shape: self.shape,
                lettering: true,
                colours: &colours,
                subject: concept.subject_of(),
                disc: concept.staging.disc && concept.accent.is_some(),
                mark: concept.mark.in_corner(),
                beside: &beside,
                room: super::framing::Rect::shown(self.rules.cut),
            })
        });
        let mark = concept.mark.variant.as_deref().and_then(|variant| {
            self.channel
                .marks
                .iter()
                .find(|option| option.id == variant)
                .cloned()
        });
        let mut heroes = Vec::new();
        for card in concept.hero_cards() {
            heroes.extend(crate::note::get(conn, card)?.and_then(|note| note.title));
        }
        let mut layers = Vec::new();
        for (place, id) in concept.bricks.layers() {
            if let Some(found) = brick(Some(id))? {
                layers.push(LayerNamed {
                    place: place.to_owned(),
                    brick: Named {
                        id: found.id,
                        name: found.name,
                        label: found.label,
                        colour: None,
                        picture: None,
                    },
                });
            }
        }
        Ok(Look {
            scheme,
            layout: concept.framing.map(|framing| framing.layout),
            style,
            ground: background.as_ref().map(|_| concept.staging.ground),
            background,
            mark,
            heroes,
            layers,
            subject: concept.is_built().then(|| concept.subject_of()),
            disc: concept.staging.disc && concept.accent.is_some(),
        })
    }
}

/// The neighbouring publications of `work`: everything else made from the
/// song it is made from, whose kind has a cover. The song is the nearest
/// work up the chain that never goes out itself - a short cut from a clip
/// has the clip and the audio for neighbours, not only the clip.
fn neighbours(conn: &Connection, config: &ProfileConfig, work: &Work) -> Result<Vec<Work>> {
    let Some(root) = song_of(conn, config, work)? else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for (id, _) in crate::link::descendants(conn, &root.id)? {
        if id == work.id {
            continue;
        }
        if let Some(found) = crate::work::get(conn, &id)?
            && config.vocabulary(&found.kind).cover
        {
            out.push(found);
        }
    }
    Ok(out)
}

/// What `work` is made from, all the way up (`publication::origin`).
fn song_of(conn: &Connection, config: &ProfileConfig, work: &Work) -> Result<Option<Work>> {
    crate::publication::origin(conn, config, &work.id)
}

/// The board of `work`, drawn in the shape its cover is written for.
pub fn board(conn: &Connection, work_id: &str) -> Result<CoverBoard> {
    let work = crate::work::get(conn, work_id)?.ok_or_else(|| Error::not_found("work", work_id))?;
    let config = crate::profile::config_for(conn, &work.profile_id)?;
    let formats = super::read::formats_of(conn, &config, &work)?;
    let shape = super::read::shape_for(&formats, None);
    let lookup = Lookup {
        channel: Channel::read(conn, &work.profile_id, &config)?,
        shape,
        rules: super::read::title_rules_for(&config, &work, shape),
    };

    let stored = for_work(conn, &work.id)?;
    let mut ideas = Vec::with_capacity(stored.len());
    for idea in stored {
        let look = lookup.look(conn, &idea.concept)?;
        let from_title = match idea.from_work_id.as_deref() {
            Some(from) => crate::work::get(conn, from)?.map(|found| found.title),
            None => None,
        };
        ideas.push(Card {
            picture: picture_of(conn, &idea.id)?,
            idea,
            look,
            from_title,
        });
    }

    let mut siblings = Vec::new();
    for neighbour in neighbours(conn, &config, &work)? {
        if !neighbour.cover.is_built() {
            continue;
        }
        let concept = fitted(&neighbour.cover, shape);
        let picture = crate::asset::cover_of(conn, &neighbour.id)?;
        let mut copied = false;
        for card in &mut ideas {
            if card.idea.from_work_id.as_deref() == Some(neighbour.id.as_str())
                && same_picture(&card.idea.concept, &concept)
            {
                copied = true;
                if card.picture.is_none() {
                    card.picture.clone_from(&picture);
                }
            }
        }
        if copied {
            continue;
        }
        siblings.push(Sibling {
            look: lookup.look(conn, &concept)?,
            picture,
            work_id: neighbour.id,
            title: neighbour.title,
            kind: neighbour.kind,
            concept,
        });
    }

    Ok(CoverBoard {
        format: shape.name(),
        ideas,
        siblings,
    })
}

/// Remember that a picture just attached to `work_id` was made from the idea
/// its cover is built from - the one whose words and scene the constructor
/// holds, which is how the window says it too. Nothing when it is built from
/// none, or from an idea edited since.
pub fn pictured(conn: &Connection, work_id: &str, asset_id: &str) -> Result<()> {
    let Some(work) = crate::work::get(conn, work_id)? else {
        return Ok(());
    };
    let said = |cover: &Cover| (cover.idea.trim().to_owned(), cover.scene.trim().to_owned());
    let now = said(&work.cover);
    if now.0.is_empty() && now.1.is_empty() {
        return Ok(());
    }
    let from = for_work(conn, work_id)?
        .into_iter()
        .rev()
        .find(|idea| said(&idea.concept) == now);
    if let Some(idea) = from {
        conn.execute(
            "INSERT OR IGNORE INTO idea_picture (asset_id, idea_id) VALUES (?1, ?2)",
            params![asset_id, idea.id],
        )?;
    }
    Ok(())
}

/// The picture an idea is shown by: the work's cover when it was made from
/// it, or else the newest of the ones that were.
fn picture_of(conn: &Connection, idea_id: &str) -> Result<Option<Asset>> {
    let id: Option<String> = conn
        .query_row(
            "SELECT a.id FROM idea_picture p JOIN asset a ON a.id = p.asset_id
              WHERE p.idea_id = ?1
              ORDER BY a.kind = ?2 DESC, a.created_at DESC, a.rowid DESC LIMIT 1",
            params![idea_id, crate::asset::COVER],
            |row| row.get(0),
        )
        .optional()?;
    match id {
        Some(id) => crate::asset::get(conn, &id),
        None => Ok(None),
    }
}

/// A neighbour's cover as an idea for `work`'s board, fitted to its shape.
pub fn from_sibling(conn: &Connection, work_id: &str, sibling_id: &str) -> Result<NewIdea> {
    let work = crate::work::get(conn, work_id)?.ok_or_else(|| Error::not_found("work", work_id))?;
    let config = crate::profile::config_for(conn, &work.profile_id)?;
    let sibling = neighbours(conn, &config, &work)?
        .into_iter()
        .find(|neighbour| neighbour.id == sibling_id)
        .ok_or_else(|| Error::refused("idea.notASibling").param("title", work.title.clone()))?;
    if !sibling.cover.is_built() {
        return Err(Error::refused("idea.siblingHasNoCover").param("title", sibling.title));
    }
    let formats = super::read::formats_of(conn, &config, &work)?;
    let shape = super::read::shape_for(&formats, None);
    Ok(NewIdea {
        work_id: work.id,
        source: Source::Sibling,
        from_work_id: Some(sibling.id),
        angle: String::new(),
        headline: sibling.title,
        concept: decided(&fitted(&sibling.cover, shape)),
        verdict: None,
        proposal_message_id: None,
    })
}

// ---------------------------------------------------------------------------
// What the assistant is asked, and what it answered.

/// What a person asked the board for.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(default)]
pub struct IdeaRequest {
    /// How many ideas of the assistant's own: none to five.
    pub count: u8,
    /// The person's own idea, to be worked out as one more.
    pub refine: Option<String>,
    /// "More in this direction": the shortlist is what is wanted.
    pub more: bool,
}

/// The most ideas one run is asked for.
pub const MOST: u8 = 5;

/// The number of ideas a "Make…" asks for when the profile does not say.
pub const ON_MAKE: u8 = 3;

impl IdeaRequest {
    /// How many ideas the answer should hold.
    pub fn total(&self) -> usize {
        usize::from(self.count) + usize::from(self.refined().is_some())
    }

    /// The idea to work out, when there is one with words in it.
    pub fn refined(&self) -> Option<&str> {
        self.refine
            .as_deref()
            .map(str::trim)
            .filter(|text| !text.is_empty())
    }

    /// Refuse a request that asks for nothing, or for more than one run gives.
    pub fn check(&self) -> Result<()> {
        if self.count > MOST {
            return Err(Error::refused("idea.tooMany").param("most", MOST));
        }
        if self.total() == 0 {
            return Err(Error::refused("idea.nothingAsked"));
        }
        Ok(())
    }
}

/// An idea inside a proposal: what it is, already checked against the
/// workspace.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(rename = "PackagedIdea")]
pub struct Packaged {
    pub source: Source,
    #[serde(default)]
    pub angle: String,
    #[serde(default)]
    pub headline: String,
    pub concept: Cover,
    /// Put on the board already starred (v0.200): the assistant marks the
    /// ideas it stands behind, the same mark the person's star is.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub starred: bool,
}

/// A part of an answer's idea left out because the workspace has nothing by
/// that name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(rename = "IdeaDropped")]
pub struct Dropped {
    /// The idea's number in the answer, from 1.
    pub idea: usize,
    /// `style`, `typography`, `dressing`, `background`, a layer by its name
    /// (`composition` ... `grading`), `hero`, `subject`, `disc`, `ground`,
    /// `mark`, `accent`, `title_colour`, `layout`, `column`, `row`, `size`,
    /// `crop`, `place`, `depth`, or `idea` for one that said nothing and was
    /// left out whole.
    pub part: String,
    pub value: String,
}

/// What an answer's block came to.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Read {
    pub ideas: Vec<Packaged>,
    pub dropped: Vec<Dropped>,
}

/// The names an answer may use, read once.
struct Names {
    bricks: Vec<(StyleBrick, StyleForm)>,
    cards: Vec<crate::canon::view::CardSummary>,
    marks: Vec<MarkOption>,
    palette: Vec<super::read::PaletteColour>,
}

impl Names {
    fn read(conn: &Connection, profile_id: &str, config: &ProfileConfig) -> Result<Self> {
        let bricks = crate::style_brick::list(
            conn,
            profile_id,
            &crate::style_brick::StyleBrickFilter {
                ready_only: true,
                ..Default::default()
            },
        )?
        .into_iter()
        .filter_map(|brick| {
            let form = config
                .style_types
                .iter()
                .find(|kind| kind.key == brick.type_key)
                .filter(|kind| kind.retired.is_none() && kind.canon_kind.is_none())?
                .form;
            Some((brick, form))
        })
        .collect();
        let cards = crate::canon::view::cards(
            conn,
            profile_id,
            &crate::canon::view::CardFilter::default(),
        )?
        .into_iter()
        .filter(|card| config.card_kind(&card.kind).is_some_and(|kind| !kind.root))
        .collect();
        let channel = Channel::read(conn, profile_id, config)?;
        Ok(Self {
            bricks,
            cards,
            marks: channel.marks,
            palette: channel.palette,
        })
    }

    /// The bricks a place asking for `form` takes: of that form, and of no
    /// layer's type (v0.266, `cover::fills`) - a light is drawn as pictures
    /// and is no image style. What is listed and what is read are this one
    /// set, so an idea cannot name what it was never offered.
    fn of(&self, form: StyleForm) -> impl Iterator<Item = &StyleBrick> + Clone {
        self.bricks
            .iter()
            .filter(move |(brick, f)| *f == form && !super::is_layer(&brick.type_key))
            .map(|(brick, _)| brick)
    }

    /// A brick of `form` named by its id, its name or a word of its label.
    fn brick(&self, named: &str, form: StyleForm) -> Option<&StyleBrick> {
        Self::named(self.of(form), named)
    }

    /// A brick of the layer `place` - of the type of that name (v0.174) -
    /// named by its id, its name or a word of its label. A saved frame is
    /// a frame, not a layer's words.
    fn layer(&self, named: &str, place: &str) -> Option<&StyleBrick> {
        Self::named(
            self.bricks
                .iter()
                .filter(|(brick, form)| brick.type_key == place && *form != StyleForm::Framing)
                .map(|(brick, _)| brick),
            named,
        )
    }

    /// The one of `bricks` named by its id, else by its name or a word of
    /// its label.
    fn named<'a>(
        bricks: impl Iterator<Item = &'a StyleBrick> + Clone,
        named: &str,
    ) -> Option<&'a StyleBrick> {
        let named = named.trim();
        bricks.clone().find(|brick| brick.id == named).or_else(|| {
            bricks.clone().find(|brick| {
                same(&brick.name, named)
                    || brick.label.as_ref().is_some_and(|label| match label {
                        Label::One(word) => same(word, named),
                        Label::PerLocale(words) => words.values().any(|word| same(word, named)),
                    })
            })
        })
    }

    fn card(&self, named: &str) -> Option<&crate::canon::view::CardSummary> {
        let named = named.trim();
        self.cards.iter().find(|card| card.id == named).or_else(|| {
            self.cards.iter().find(|card| {
                card.title
                    .as_deref()
                    .is_some_and(|title| same(title, named))
                    || card.aliases.iter().any(|alias| same(alias, named))
            })
        })
    }

    fn mark(&self, named: &str) -> Option<&MarkOption> {
        let named = named.trim();
        self.marks.iter().find(|mark| mark.id == named).or_else(|| {
            self.marks.iter().find(|mark| {
                mark.code.as_deref().is_some_and(|code| same(code, named))
                    || same(&mark.name, named)
            })
        })
    }
}

fn same(one: &str, other: &str) -> bool {
    one.trim().to_lowercase() == other.trim().to_lowercase()
}

/// A text field of an idea's object.
fn text(object: &serde_json::Map<String, Value>, key: &str) -> Option<String> {
    object
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

/// One of the frame's words, as the code spells it.
fn word<T: serde::de::DeserializeOwned>(raw: &str) -> Option<T> {
    serde_json::from_value(Value::String(raw.trim().to_owned())).ok()
}

/// What an idea says of where a hero stands (v0.254): its third, its row
/// and how big against the first, each a word or left out. A word that is
/// none of them is left out and said.
#[derive(Debug, Clone, Copy, Default)]
struct SpotSaid {
    column: Option<Column>,
    row: Option<Row>,
    scale: Option<Scale>,
}

impl SpotSaid {
    fn of(fields: &serde_json::Map<String, Value>, leave: &mut impl FnMut(&str, &str)) -> Self {
        let read = |key: &str| fields.get(key).and_then(Value::as_str).map(str::trim);
        let mut said = Self::default();
        if let Some(raw) = read("column") {
            said.column = word::<Column>(raw);
            if said.column.is_none() {
                leave("column", raw);
            }
        }
        if let Some(raw) = read("row") {
            said.row = word::<Row>(raw);
            if said.row.is_none() {
                leave("row", raw);
            }
        }
        if let Some(raw) = read("scale") {
            said.scale = word::<Scale>(raw);
            if said.scale.is_none() {
                leave("scale", raw);
            }
        }
        said
    }

    /// The place it says when it says all of it.
    fn whole(&self) -> Option<Spot> {
        Some(Spot {
            column: self.column?,
            row: self.row?,
            scale: self.scale?,
        })
    }

    /// The place it says, what it leaves out taken from the free place
    /// beside the first; none when it says nothing.
    fn spot(self, free: Spot) -> Option<Spot> {
        if self.column.is_none() && self.row.is_none() && self.scale.is_none() {
            return None;
        }
        Some(Spot {
            column: self.column.unwrap_or(free.column),
            row: self.row.unwrap_or(free.row),
            scale: self.scale.unwrap_or(free.scale),
        })
    }
}

/// Read the ideas of an answer's block - or of an agent's proposal - against
/// the workspace.
///
/// The block is `{"ideas": [...]}` or the list alone. Every name is looked up
/// by id first, then by name; what is not found is left out of its idea and
/// said in `dropped`. An idea with neither words nor a scene is left out
/// whole. Refused only when nothing at all could be read.
pub fn read(
    conn: &Connection,
    profile_id: &str,
    config: &ProfileConfig,
    raw: &Value,
    request: Option<&IdeaRequest>,
) -> Result<Read> {
    let list = match raw {
        Value::Array(list) => list,
        Value::Object(object) => object
            .get("ideas")
            .and_then(Value::as_array)
            .ok_or_else(|| Error::refused("idea.noIdeas"))?,
        _ => return Err(Error::refused("idea.noIdeas")),
    };
    let names = Names::read(conn, profile_id, config)?;
    let mut out = Read::default();
    let refining = request.and_then(IdeaRequest::refined).is_some();
    let mut refined_seen = false;

    for (index, raw) in list.iter().enumerate() {
        let number = index + 1;
        let mut leave = |part: &str, value: &str| {
            out.dropped.push(Dropped {
                idea: number,
                part: part.to_owned(),
                value: value.to_owned(),
            });
        };
        let Some(object) = raw.as_object() else {
            leave("idea", &raw.to_string());
            continue;
        };
        let idea = text(object, "idea").unwrap_or_default();
        let scene = text(object, "scene").unwrap_or_default();
        if idea.is_empty() && scene.is_empty() {
            leave("idea", &text(object, "headline").unwrap_or_default());
            continue;
        }

        // The one worked out from the person's idea says so; anything else is
        // the assistant's own. Only one can be, and only when one was asked.
        let source = match text(object, "source").as_deref() {
            Some("refined") if (refining || request.is_none()) && !refined_seen => {
                refined_seen = true;
                Source::Refined
            }
            _ => Source::Ai,
        };

        let mut concept = Cover {
            idea,
            scene,
            avoid: text(object, "avoid").unwrap_or_default(),
            ..Cover::default()
        };

        // The heroes (v0.254): `heroes`, each a card's name or id, or one
        // with where it stands; `hero` alone, as an idea named one before.
        let mut said: Vec<(&'static str, Value)> = Vec::new();
        let mut spots: Vec<SpotSaid> = Vec::new();
        if let Some(one) = object.get("hero").filter(|one| !one.is_null()) {
            said.push(("hero", one.clone()));
        }
        match object.get("heroes") {
            Some(Value::Array(many)) => said.extend(many.iter().map(|one| ("heroes", one.clone()))),
            Some(Value::Null) | None => {}
            Some(other) => said.push(("heroes", other.clone())),
        }
        for (part, one) in said {
            let (named, spot) = match &one {
                Value::Object(fields) => (
                    fields
                        .get("card")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .trim()
                        .to_owned(),
                    SpotSaid::of(fields, &mut leave),
                ),
                Value::String(name) => (name.trim().to_owned(), SpotSaid::default()),
                other => (other.to_string(), SpotSaid::default()),
            };
            let Some(card) = names.card(&named) else {
                leave(part, &named);
                continue;
            };
            if concept.heroes.iter().any(|hero| hero.card == card.id) {
                continue;
            }
            if concept.heroes.len() == super::MOST_HEROES {
                leave(part, &named);
                continue;
            }
            concept.heroes.push(Hero {
                card: card.id.clone(),
                references: true,
                spot: None,
            });
            spots.push(spot);
        }

        if let Some(raw_layout) = text(object, "layout") {
            match word::<Layout>(&raw_layout) {
                Some(layout) => {
                    let mut framing: Framing = layout.defaults();
                    if let Some(raw) = text(object, "column") {
                        match word::<Column>(&raw) {
                            Some(value) => framing.column = value,
                            None => leave("column", &raw),
                        }
                    }
                    if let Some(raw) = text(object, "row") {
                        match word::<Row>(&raw) {
                            Some(value) => framing.row = value,
                            None => leave("row", &raw),
                        }
                    }
                    if let Some(raw) = text(object, "size") {
                        match word::<Size>(&raw) {
                            Some(value) => framing.size = value,
                            None => leave("size", &raw),
                        }
                    }
                    if let Some(raw) = text(object, "crop") {
                        match word::<Crop>(&raw) {
                            Some(value) => framing.crop = value,
                            None => leave("crop", &raw),
                        }
                    }
                    // A word of before v0.173 - "behind", "overlap" - is
                    // still a place, with the depth it meant.
                    if let Some(raw) = text(object, "place") {
                        match Place::read(&raw) {
                            Some((place, depth)) => {
                                framing.place = place;
                                if depth != Depth::Middle {
                                    framing.depth = depth;
                                }
                            }
                            None => leave("place", &raw),
                        }
                    }
                    if let Some(raw) = text(object, "depth") {
                        match word::<Depth>(&raw) {
                            Some(value) => framing.depth = value,
                            None => leave("depth", &raw),
                        }
                    }
                    concept.framing = Some(framing);
                }
                None => leave("layout", &raw_layout),
            }
        }

        // Where the heroes after the first stand, once the frame is known: a
        // part a hero's place leaves out is the free place's beside the
        // first, fitted around the places said whole and those before it.
        let (first, row, open) = concept.room();
        let mut taken: Vec<Spot> = spots.iter().skip(1).filter_map(SpotSaid::whole).collect();
        for (hero, said) in concept.heroes.iter_mut().skip(1).zip(spots.iter().skip(1)) {
            if let Some(whole) = said.whole() {
                hero.spot = Some(whole);
                continue;
            }
            let free = Spot::free(first, row, &open, &taken);
            hero.spot = said.spot(free);
            taken.push(hero.spot.unwrap_or(free));
        }

        // What the picture is of, and what its accent and ground are to it
        // (v0.174). A picture with a hero is of a person whatever is said.
        if let Some(raw) = text(object, "subject") {
            match word::<Subject>(&raw) {
                Some(subject) if !concept.heroes.is_empty() && subject != Subject::Person => {
                    leave("subject", &raw);
                }
                Some(subject) => concept.staging.subject = Some(subject),
                None => leave("subject", &raw),
            }
        }
        match object.get("disc") {
            Some(Value::Bool(disc)) => concept.staging.disc = *disc,
            Some(Value::String(raw)) => match raw.trim() {
                "true" => concept.staging.disc = true,
                "false" => concept.staging.disc = false,
                _ => leave("disc", raw),
            },
            None | Some(Value::Null) => {}
            Some(other) => leave("disc", &other.to_string()),
        }
        if let Some(raw) = text(object, "ground") {
            match word::<Ground>(&raw) {
                Some(ground) => concept.staging.ground = ground,
                None => leave("ground", &raw),
            }
        }

        // The layers above the style (v0.174), each a brick of the type of
        // its own name - under `layers`, since an idea's own `angle` is what
        // sets it apart.
        let layers = object
            .get("layers")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        for place in super::LAYERS {
            let Some(named) = text(&layers, place) else {
                continue;
            };
            let Some(brick) = names.layer(&named, place) else {
                leave(place, &named);
                continue;
            };
            let id = Some(brick.id.clone());
            match place {
                "composition" => concept.bricks.composition = id,
                "environment" => concept.bricks.environment = id,
                "look" => concept.bricks.look = id,
                "pose" => concept.bricks.pose = id,
                "angle" => concept.bricks.angle = id,
                "layering" => concept.bricks.layering = id,
                "lighting" => concept.bricks.lighting = id,
                "optics" => concept.bricks.optics = id,
                "grading" => concept.bricks.grading = id,
                _ => {}
            }
        }

        for (key, form) in [
            ("style", StyleForm::Picture),
            ("typography", StyleForm::Lettering),
            ("treatment", StyleForm::Treatment),
            ("dressing", StyleForm::Dressing),
            ("background", StyleForm::Colour),
        ] {
            let Some(named) = text(object, key) else {
                continue;
            };
            let Some(brick) = names.brick(&named, form) else {
                // A ground no brick holds: a colour, or one of the palette
                // (v0.174).
                match (form, colour_of(&named, &names)) {
                    (StyleForm::Colour, Some(colour)) => {
                        concept.bricks.background = Some(Background::Colour(colour));
                    }
                    _ => leave(key, &named),
                }
                continue;
            };
            let place = match form {
                StyleForm::Picture => &mut concept.bricks.style,
                StyleForm::Lettering => &mut concept.bricks.typography,
                StyleForm::Treatment => &mut concept.bricks.treatment,
                StyleForm::Dressing => &mut concept.bricks.dressing,
                StyleForm::Colour => {
                    concept.bricks.background = Some(Background::Brick(brick.id.clone()));
                    continue;
                }
                // An accent is a value the cover keeps, not a brick it is
                // built from: it is read below. A phrase is never a part of
                // a picture: it is written into a text, and rules are what
                // one is written by.
                StyleForm::Accent
                | StyleForm::Phrase
                | StyleForm::Rules
                | StyleForm::Motion
                | StyleForm::Framing => {
                    continue;
                }
            };
            *place = Some(brick.id.clone());
        }

        match object.get("accent") {
            Some(Value::String(raw)) if !raw.trim().is_empty() => {
                match accent_of(raw, None, &names) {
                    Some(accent) => concept.accent = Some(accent),
                    None => leave("accent", raw),
                }
            }
            Some(Value::Object(accent)) => {
                let colour = text(accent, "color").or_else(|| text(accent, "colour"));
                let name = text(accent, "name");
                match accent_of(
                    colour.as_deref().or(name.as_deref()).unwrap_or_default(),
                    name.as_deref(),
                    &names,
                ) {
                    Some(found) => concept.accent = Some(found),
                    None => leave("accent", &colour.or(name).unwrap_or_default()),
                }
            }
            _ => {}
        }

        // The title's colour (v0.174): read on the ground, from the
        // picture's palette, or one of its own.
        if let Some(raw) = text(object, "title_colour").or_else(|| text(object, "title_color")) {
            match raw.to_lowercase().as_str() {
                "contrast" => concept.lettering.colour = TitleColour::Contrast,
                "harmonious" => concept.lettering.colour = TitleColour::Harmonious,
                _ => match accent_of(&raw, None, &names) {
                    Some(colour) => concept.lettering.colour = TitleColour::Colour(colour),
                    None => leave("title_colour", &raw),
                },
            }
        }

        // `none` is a cover with no mark (v0.200), the constructor's place
        // "none"; left out, the publication's own mark stays as it is.
        if let Some(named) = text(object, "mark") {
            if same(&named, "none") {
                concept.mark.variant = None;
                concept.mark.place = MarkPlace::None;
            } else {
                match names.mark(&named) {
                    Some(mark) => concept.mark.variant = Some(mark.id.clone()),
                    None => leave("mark", &named),
                }
            }
        }

        if let Some(Value::Object(captions)) = object.get("captions") {
            let mut kept: BTreeMap<String, Vec<String>> = BTreeMap::new();
            for (slot, lines) in captions {
                let lines: Vec<String> = match lines {
                    Value::String(line) => vec![line.trim().to_owned()],
                    Value::Array(lines) => lines
                        .iter()
                        .filter_map(Value::as_str)
                        .map(|line| line.trim().to_owned())
                        .collect(),
                    _ => Vec::new(),
                };
                let lines: Vec<String> =
                    lines.into_iter().filter(|line| !line.is_empty()).collect();
                if !lines.is_empty() {
                    kept.insert(slot.trim().to_owned(), lines);
                }
            }
            concept.lettering.captions = kept;
        }

        out.ideas.push(Packaged {
            source,
            angle: text(object, "angle").unwrap_or_default(),
            headline: text(object, "headline").unwrap_or_default(),
            concept,
            // Only an agent's: a run of the window answers the board, and the
            // board's stars are the person's to give - as on a conception's
            // boards (`board::answer`).
            starred: request.is_none()
                && object.get("starred").and_then(Value::as_bool) == Some(true),
        });
    }

    if out.ideas.is_empty() {
        return Err(Error::refused("idea.noIdeas"));
    }
    Ok(out)
}

/// A colour no brick holds (v0.174): `#RRGGBB`, or a colour of the
/// channel's palette by its name.
fn colour_of(raw: &str, names: &Names) -> Option<Swatch> {
    let raw = raw.trim();
    let known = crate::canon::fact::is_hex_colour(raw)
        || names.palette.iter().any(|colour| same(&colour.name, raw));
    if known {
        accent_of(raw, None, names)
    } else {
        None
    }
}

/// An accent named by its colour, by a colour of the channel's palette, or
/// by an accent of the dictionary - its id or its name, a gradient whole.
fn accent_of(raw: &str, name: Option<&str>, names: &Names) -> Option<Swatch> {
    let raw = raw.trim();
    if crate::canon::fact::is_hex_colour(raw) {
        let name = name
            .map(str::to_owned)
            .or_else(|| {
                names
                    .palette
                    .iter()
                    .find(|colour| colour.color.eq_ignore_ascii_case(raw))
                    .map(|colour| colour.name.clone())
            })
            .unwrap_or_default();
        return Some(Swatch {
            name,
            color: raw.to_uppercase(),
            ..Swatch::default()
        });
    }
    names
        .palette
        .iter()
        .find(|colour| same(&colour.name, raw))
        .map(|colour| Swatch {
            name: colour.name.clone(),
            color: colour.color.clone(),
            ..Swatch::default()
        })
        .or_else(|| {
            names
                .brick(raw, StyleForm::Accent)
                .and_then(Swatch::of_brick)
        })
}

/// What the board asks for, and what stands on it: the `{ideas}` of an action
/// about a cover.
pub fn request_sheet(conn: &Connection, work: &Work, request: &IdeaRequest) -> Result<String> {
    let mut out = String::new();
    let count = usize::from(request.count);
    match (count, request.refined()) {
        (0, Some(own)) => out.push_str(&format!(
            "Asked for: the person's own idea, worked out into one cover - nothing else.\n\nTheir idea, in their words: “{own}”\n"
        )),
        (_, Some(own)) => out.push_str(&format!(
            "Asked for: {count} new idea{} of your own, and the person's own idea worked out into one more.\n\nTheir idea, in their words: “{own}”\n",
            if count == 1 { "" } else { "s" }
        )),
        (_, None) => out.push_str(&format!(
            "Asked for: {count} new idea{} of your own.\n",
            if count == 1 { "" } else { "s" }
        )),
    }

    let ideas = for_work(conn, &work.id)?;
    let starred: Vec<&CoverIdea> = ideas
        .iter()
        .filter(|idea| idea.verdict == Some(Verdict::Star))
        .collect();
    let rejected: Vec<&CoverIdea> = ideas
        .iter()
        .filter(|idea| idea.verdict == Some(Verdict::Rejected))
        .collect();
    let open: Vec<&CoverIdea> = ideas.iter().filter(|idea| idea.verdict.is_none()).collect();

    if request.more && !starred.is_empty() {
        out.push_str(
            "\nMore in this direction: the shortlist below is what the person likes. Go further its way - its mood, its hero, its kind of picture - from angles it has not taken yet.\n",
        );
    }
    let mut list = |heading: &str, ideas: &[&CoverIdea]| {
        if ideas.is_empty() {
            return;
        }
        out.push_str(&format!("\n{heading}\n"));
        for idea in ideas {
            out.push_str(&format!("- {}\n", idea_line(conn, idea)));
        }
    };
    list(
        if request.more {
            "The shortlist - examples of what is wanted:"
        } else {
            "On the shortlist already - do not repeat these:"
        },
        &starred,
    );
    list(
        "Turned down - examples of what is NOT wanted; stay away from them:",
        &rejected,
    );
    list("On the board, not judged yet - do not repeat these:", &open);

    if work.cover.holds_anything() {
        out.push_str(&format!(
            "\nThe cover as it stands: {}\n",
            concept_line(conn, &work.cover)
        ));
    }
    let config = crate::profile::config_for(conn, &work.profile_id)?;
    // A short is made from the clip, and the clip from the song: what the
    // action reads as the source is the clip, and the hero lives in the
    // song's lines. So the song is given here whenever it is further up.
    let donor = crate::link::sources(conn, &work.id)?
        .into_iter()
        .find(|source| source.role == crate::link::DONOR)
        .map(|source| source.source_id);
    if let Some(song) = song_of(conn, &config, work)?
        && donor.as_deref() != Some(song.id.as_str())
    {
        let text = match &song.current_version_id {
            Some(id) => crate::work::version::get(conn, id)?.map(|version| version.body),
            None => None,
        }
        .unwrap_or_default();
        out.push_str(&format!("\nThe song it all comes from: “{}”\n", song.title));
        let text = text.trim();
        if !text.is_empty() {
            let excerpt: String = text.chars().take(SONG_EXCERPT).collect();
            let cut = if excerpt.len() < text.len() {
                "\n[…]"
            } else {
                ""
            };
            out.push_str(&format!("\n{excerpt}{cut}\n"));
        }
    }
    let built: Vec<Work> = neighbours(conn, &config, work)?
        .into_iter()
        .filter(|neighbour| neighbour.cover.is_built())
        .collect();
    if !built.is_empty() {
        out.push_str("\nThe covers of the neighbouring publications of the same song - the same world, a cover of its own:\n");
        for neighbour in built {
            out.push_str(&format!(
                "- {} ({}): {}\n",
                neighbour.title,
                neighbour.kind,
                concept_line(conn, &neighbour.cover)
            ));
        }
    }
    Ok(out.trim_end().to_owned())
}

/// How much of the song's text a request quotes when the song is not the
/// publication's own source.
const SONG_EXCERPT: usize = 3000;

/// An idea on one line, for the request.
fn idea_line(conn: &Connection, idea: &CoverIdea) -> String {
    let mut parts = Vec::new();
    if !idea.headline.is_empty() {
        parts.push(format!("“{}”", idea.headline));
    }
    if !idea.angle.is_empty() {
        parts.push(idea.angle.clone());
    }
    parts.push(concept_line(conn, &idea.concept));
    parts.join(" — ")
}

/// What a concept decides, on one line.
fn concept_line(conn: &Connection, concept: &Cover) -> String {
    let mut parts = Vec::new();
    if !concept.idea.trim().is_empty() {
        parts.push(one_line(&concept.idea));
    }
    if !concept.scene.trim().is_empty() {
        parts.push(format!("scene: {}", one_line(&concept.scene)));
    }
    if let Some(framing) = concept.framing {
        parts.push(format!(
            "layout {}",
            serde_json::to_value(framing.layout)
                .ok()
                .and_then(|value| value.as_str().map(str::to_owned))
                .unwrap_or_default()
        ));
    }
    let brick = |id: Option<&str>| {
        id.and_then(|id| crate::style_brick::get(conn, id).ok().flatten())
            .map(|brick| brick.name)
    };
    if let Some(style) = brick(concept.bricks.style.as_deref()) {
        parts.push(format!("style {style}"));
    }
    let heroes: Vec<String> = concept
        .hero_cards()
        .filter_map(|card| crate::note::get(conn, card).ok().flatten())
        .map(|note| note.title.unwrap_or_default())
        .collect();
    match heroes.len() {
        0 => {}
        1 => parts.push(format!("hero {}", heroes[0])),
        _ => parts.push(format!("heroes {}", heroes.join(", "))),
    }
    if parts.is_empty() {
        "(nothing chosen)".to_owned()
    } else {
        parts.join("; ")
    }
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Everything an idea may choose from, with the names to choose it by: the
/// `{choices}` of an action about a cover.
pub fn choices_sheet(conn: &Connection, work: &Work) -> Result<String> {
    let whole: String = choices(conn, work)?
        .into_iter()
        .map(|part| part.text)
        .collect();
    Ok(whole.trim().to_owned())
}

/// How the title of each shape a work's cover goes out in is set (v0.255):
/// one entry per shape, the rules of its places settled for it.
pub fn title_rules(
    config: &ProfileConfig,
    work: &Work,
    formats: &[super::read::CoverFormat],
) -> Vec<(String, crate::profile::config::CoverTitle)> {
    let mut out: Vec<(String, crate::profile::config::CoverTitle)> = Vec::new();
    for format in formats {
        if out.iter().any(|(seen, _)| *seen == format.format) {
            continue;
        }
        let Some(shape) = super::framing::Shape::parse(&format.format) else {
            continue;
        };
        out.push((
            format.format.clone(),
            super::read::title_rules_for(config, work, shape),
        ));
    }
    out
}

/// Title rules in a few words for an agent, or none when they leave the
/// title where the frame puts it and say nothing else.
pub fn rules_words(rules: &crate::profile::config::CoverTitle) -> Option<String> {
    use crate::profile::config::{TitleAlign, TitleBand};
    let mut words: Vec<String> = Vec::new();
    match rules.band {
        Some(TitleBand::Top) => words.push("it stands in the top band".into()),
        Some(TitleBand::Middle) => words.push("it stands in the middle band".into()),
        Some(TitleBand::Bottom) => words.push("it stands in the bottom band".into()),
        Some(TitleBand::Frame) | None => {}
    }
    match rules.lines {
        Some(1) => words.push("on one line".into()),
        Some(lines) => words.push(format!("a long one breaks into up to {lines} lines")),
        None => {}
    }
    match rules.align {
        Some(TitleAlign::Left) => words.push("its lines aligned left".into()),
        Some(TitleAlign::Centre) => words.push("its lines centred".into()),
        Some(TitleAlign::Right) => words.push("its lines aligned right".into()),
        None => {}
    }
    if let Some(smallest) = rules.smallest {
        words.push(format!("no letter under {smallest}% of the height"));
    }
    let cut: Vec<String> = [
        ("top", rules.cut.top),
        ("bottom", rules.cut.bottom),
        ("left", rules.cut.left),
        ("right", rules.cut.right),
    ]
    .into_iter()
    .filter(|(_, percent)| *percent > 0)
    .map(|(side, percent)| format!("the {side} {percent}%"))
    .collect();
    if !cut.is_empty() {
        words.push(format!("{} cut off", cut.join(", ")));
    }
    (!words.is_empty()).then(|| words.join("; "))
}

/// A stretch of what an idea chooses from.
pub struct Choices {
    /// The key of an idea a list of the dictionary fills, and how many bricks
    /// it holds; none for what is read whole, whatever is chosen.
    pub list: Option<(String, usize)>,
    pub text: String,
}

/// [`choices_sheet`] in its parts (v0.238): nine tenths of it are the lists of
/// the dictionary, and an agent outside the window takes those by name.
pub fn choices(conn: &Connection, work: &Work) -> Result<Vec<Choices>> {
    let config = crate::profile::config_for(conn, &work.profile_id)?;
    let names = Names::read(conn, &work.profile_id, &config)?;
    let channel = Channel::read(conn, &work.profile_id, &config)?;
    let formats = super::read::formats_of(conn, &config, work)?;
    let mut parts: Vec<Choices> = Vec::new();
    let mut out = String::new();
    let close = |parts: &mut Vec<Choices>, out: &mut String, list: Option<(String, usize)>| {
        let text = std::mem::take(out);
        if !text.is_empty() {
            parts.push(Choices { list, text });
        }
    };

    if !formats.is_empty() {
        let shapes: Vec<String> = formats
            .iter()
            .map(|format| format!("{} ({})", format.format, format.label.as_str()))
            .collect();
        out.push_str(&format!(
            "The shapes this publication's cover goes out in: {}.\n",
            shapes.join(", ")
        ));
    }
    // How each shape's places set its title (v0.255): kilna says it in every
    // prompt, so an idea leaves it out of its words.
    let rules = title_rules(&config, work, &formats);
    for (format, rules) in &rules {
        if let Some(words) = rules_words(rules) {
            out.push_str(&format!("The title of the {format} cover: {words}.\n"));
        }
    }
    if rules.iter().any(|(_, rules)| rules_words(rules).is_some()) {
        out.push_str("kilna says these in every prompt and draws them on the scheme: leave them out of an idea's words. A `place` outside the band moves into it.\n");
    }

    out.push_str("\nLayouts (`layout`) - each starts its own frame, which the six settings below can move:\n");
    for layout in Layout::ALL {
        let framing = layout.defaults();
        out.push_str(&format!(
            "- `{}`: {} (starts at column {}, row {}, size {}, crop {}, title {}, depth {})\n",
            spelt(&layout),
            layout_meaning(layout),
            spelt(&framing.column),
            spelt(&framing.row),
            spelt(&framing.size),
            spelt(&framing.crop),
            spelt(&framing.place),
            spelt(&framing.depth),
        ));
    }
    out.push_str(&format!(
        "Settings, each optional: `column` {}; `row` {}; `size` {}; `crop` {}; `place` (where the title goes) {}; `depth` (the title in front of the subject, beside it, or behind it - behind only where there is a subject) {}.\n",
        all(&Column::ALL),
        all(&Row::ALL),
        all(&Size::ALL),
        all(&Crop::ALL),
        all(&Place::ALL),
        all(&Depth::ALL),
    ));
    out.push_str(
        "What the picture is of (`subject`): `person` - the hero, a card in `hero` or one the scene describes; `object` - a thing, the main subject, never a head or eyes; `none` - nobody, the scene itself. A picture with a `hero` is of a person.\n\
         The accent on a flat disc behind the subject (`disc`: true) - off unless asked for; otherwise the accent is a colour for highlights and edges.\n\
         What the ground is to the picture (`ground`): `palette` - its colours and mood, the scene keeps the place it describes (the default); `flat` - the whole ground, a backdrop with no scenery.\n\
         The title's colour (`title_colour`): `contrast` - what reads on the ground (the default); `harmonious` - colours of the picture's own palette; or a colour #RRGGBB, a name of the palette or an accent id.\n",
    );

    // The layers above the style (v0.174): each a brick of the type of its
    // own name, said after the style in this order.
    for place in super::LAYERS {
        let mut bricks: Vec<&StyleBrick> = names
            .bricks
            .iter()
            .filter(|(brick, form)| brick.type_key == place && *form != StyleForm::Framing)
            .map(|(brick, _)| brick)
            .collect();
        if bricks.is_empty() {
            continue;
        }
        bricks.sort_by_key(|brick| !channel.house_styles.contains(&brick.id));
        let label = config
            .style_type(place)
            .map(|kind| kind.label.as_str().to_owned())
            .unwrap_or_else(|| place.to_owned());
        close(&mut parts, &mut out, None);
        let count = bricks.len();
        out.push_str(&format!(
            "\n{label} (`layers.{place}`) - a layer above the style:\n"
        ));
        for brick in bricks {
            let mut line = format!("- `{}` {}", brick.id, brick.name);
            if let Some(when) = brick
                .when_to_use
                .as_deref()
                .filter(|when| !when.trim().is_empty())
            {
                line.push_str(&format!(" - when: {}", one_line(when)));
            }
            out.push_str(&line);
            out.push('\n');
        }
        close(
            &mut parts,
            &mut out,
            Some((format!("layers.{place}"), count)),
        );
    }

    let house = &channel.house_styles;
    for (key, form, heading) in [
        (
            "style",
            StyleForm::Picture,
            "Image styles (`style`) - the channel's house styles marked ★, reach for them more often",
        ),
        (
            "typography",
            StyleForm::Lettering,
            "Lettering (`typography`)",
        ),
        (
            "treatment",
            StyleForm::Treatment,
            "Treatments of the title's letters (`treatment`) - worked over whichever lettering: what the letters are made of, an outline, drips, depth; leave it out for plain letters",
        ),
        (
            "dressing",
            StyleForm::Dressing,
            "Dressing of small captions around the title (`dressing`) - its {slots} are filled from `captions`",
        ),
        (
            "background",
            StyleForm::Colour,
            "Grounds (`background`) - an id here, or a colour #RRGGBB or a name of the channel's palette below",
        ),
        (
            "accent",
            StyleForm::Accent,
            "Accents (`accent`) - an id here, or a colour of the channel's palette below; several colours are a gradient",
        ),
    ] {
        let mut bricks: Vec<&StyleBrick> = names.of(form).collect();
        if bricks.is_empty() {
            continue;
        }
        bricks.sort_by_key(|brick| !house.contains(&brick.id));
        close(&mut parts, &mut out, None);
        let count = bricks.len();
        out.push_str(&format!("\n{heading}:\n"));
        for brick in bricks {
            let mut line = format!("- `{}` {}", brick.id, brick.name);
            if house.contains(&brick.id) {
                line.push_str(" ★");
            }
            if form.is_colour() && !brick.colours.is_empty() {
                line.push_str(&format!(" {}", brick.colours.join(" to ")));
            }
            if let Some(when) = brick
                .when_to_use
                .as_deref()
                .filter(|when| !when.trim().is_empty())
            {
                line.push_str(&format!(" - when: {}", one_line(when)));
            }
            if key == "dressing" {
                let slots = brick
                    .description
                    .as_deref()
                    .map(crate::style_set::slots)
                    .unwrap_or_default();
                if !slots.is_empty() {
                    line.push_str(&format!(" - slots: {}", slots.join(", ")));
                }
            }
            out.push_str(&line);
            out.push('\n');
        }
        close(&mut parts, &mut out, Some((key.to_owned(), count)));
    }

    if !channel.palette.is_empty() {
        out.push_str(
            "\nThe channel's palette, for the `accent`, a `background` or a `title_colour` (a colour #RRGGBB, or a name below):\n",
        );
        for colour in &channel.palette {
            out.push_str(&format!("- {} {}\n", colour.name, colour.color));
        }
    }

    if !names.marks.is_empty() {
        out.push_str("\nThe variants of the channel's mark (`mark`) - choose the one whose meaning fits the song:\n");
        for mark in &names.marks {
            let code = mark.code.as_deref().unwrap_or("");
            out.push_str(&format!(
                "- `{}` {} - {}\n",
                mark.id,
                code,
                one_line(&mark.name)
            ));
        }
    }

    // Only the cards this publication, or the song it is made from, shows -
    // its own hero, a name in its text, a scene, a cover, a fact read from
    // it. Every card of the canon was some 175 lines and 62 thousand
    // characters of a short's prompt (wish 3954); the rest are counted, and
    // a hero may still be named by its title.
    let mut here = vec![work.id.clone()];
    here.extend(crate::link::ancestors(conn, &work.id)?);
    let mut heroes = Vec::new();
    let mut elsewhere = 0usize;
    for card in &names.cards {
        let Some(note) = crate::note::get(conn, &card.id)? else {
            continue;
        };
        let lives_here = note
            .work_id
            .as_deref()
            .is_some_and(|work_id| here.iter().any(|id| id == work_id));
        let appears = lives_here
            || crate::canon::appearances::of_card(conn, &note)?
                .iter()
                .any(|appearance| here.contains(&appearance.work_id));
        if appears {
            heroes.push((card, note));
        } else {
            elsewhere += 1;
        }
    }
    if !heroes.is_empty() {
        out.push_str("\nHeroes from the canon (`heroes`) - up to four cards this work shows that the picture is drawn from, the first the one the frame places; each after it may say where it stands (`column`, `row`, `scale`: same, smaller or far against the first). Leave them out to let the scene describe the hero:\n");
        for (card, note) in heroes {
            let described = note
                .prompt
                .as_deref()
                .is_some_and(|prompt| !prompt.trim().is_empty());
            out.push_str(&format!(
                "- `{}` {} ({}){}\n",
                card.id,
                card.title.as_deref().unwrap_or(""),
                card.kind,
                if described {
                    ""
                } else {
                    " - not described for a generator yet"
                }
            ));
        }
    }
    if elsewhere > 0 {
        out.push_str(&format!(
            "\n{elsewhere} more card(s) of the canon appear nowhere in this work; a hero may name one by its title.\n"
        ));
    }

    if !channel.bans.is_empty() {
        out.push_str("\nWhat a picture of this channel never shows - never propose any of it:\n");
        for ban in &channel.bans {
            out.push_str(&format!("- {}\n", one_line(ban)));
        }
    }
    close(&mut parts, &mut out, None);
    Ok(parts)
}

/// A word of the frame as the code spells it: `emblemRight`.
fn spelt<T: Serialize>(value: &T) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default()
}

fn all<T: Serialize>(values: &[T]) -> String {
    values
        .iter()
        .map(|value| format!("`{}`", spelt(value)))
        .collect::<Vec<_>>()
        .join(", ")
}

fn layout_meaning(layout: Layout) -> &'static str {
    match layout {
        Layout::EmblemRight => "an emblem in the right third, the title on the left",
        Layout::EmblemLeft => "an emblem in the left third, the title on the right",
        Layout::Centre => "an emblem in the middle, the whole height of the frame",
        Layout::Poster => "a loud full-bleed poster, the hero bigger than the frame",
        Layout::Masthead => "a magazine cover, the title behind the hero's head",
        Layout::CloseUp => "the face, or the key object, fills the frame",
        Layout::Figure => "a small lonely figure in a vast space",
        Layout::Split => "the hero in one half, a vertical title in the other",
    }
}

/// What an action about a cover appends to its prompt: the block to answer
/// with, spelled out, because "reply with JSON" makes a different shape every
/// time.
pub fn instruction(request: &IdeaRequest) -> String {
    let total = request.total();
    let refined = if request.refined().is_some() {
        "\n- The idea worked out from the person's own says `\"source\": \"refined\"`; every other one `\"source\": \"ai\"`."
    } else {
        ""
    };
    format!(
        "\n\nEnd your answer with one fenced ```json block holding exactly {total} idea{plural}:\n\n\
```json\n\
{{\"ideas\": [\n  {{\n    \"source\": \"ai\",\n    \"angle\": \"what sets this one apart, a few words\",\n    \"headline\": \"what the card is called\",\n    \"idea\": \"what the cover says, one or two sentences in the language of the work\",\n    \"scene\": \"what the picture shows, in English, for the generator: the hero, what they do, the objects around\",\n    \"avoid\": \"what this scene must keep out beyond the channel's bans, in English, or leave it out\",\n    \"hero\":\"a card id from the heroes, or leave it out\",\n    \"layout\": \"one of the layouts\",\n    \"size\": \"optional, moves the layout's frame; so do column, row, crop and place\",\n    \"subject\": \"person, object or none - leave it out with a hero\",\n    \"style\": \"a style id\",\n    \"layers\": {{\"lighting\": \"a brick id of a layer, by its name - so do composition, environment, look, pose, angle, layering, optics and grading\"}},\n    \"typography\": \"a lettering id\",\n    \"treatment\": \"a treatment id of the title's letters, or leave it out\",\n    \"title_colour\": \"contrast, harmonious, or #RRGGBB\",\n    \"dressing\": \"a dressing id\",\n    \"background\": \"a ground id, or #RRGGBB\",\n    \"ground\": \"palette or flat\",\n    \"accent\": \"an accent id, or #RRGGBB\",\n    \"disc\": false,\n    \"mark\": \"a variant id of the mark\",\n    \"captions\": {{\"slot\": [\"a line\"]}}\n  }}\n]}}\n```\n\n\
- Use the ids from the lists exactly; a name that is not in a list is left out of the idea.\n\
- `idea` and `scene` are required; every other key may be left out.{refined}",
        plural = if total == 1 { "" } else { "s" },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cover::framing::Shape;
    use crate::fixtures;

    /// A workspace with the shipped profile and its starter set of styles.
    fn studio() -> (Connection, String) {
        let (conn, profile_id) = fixtures::workspace();
        crate::style_set::seed(&conn).unwrap();
        (conn, profile_id)
    }

    /// The first brick of the starter set of a type.
    fn set_brick(conn: &Connection, profile_id: &str, type_key: &str) -> StyleBrick {
        crate::style_brick::list(conn, profile_id, &Default::default())
            .unwrap()
            .into_iter()
            .find(|brick| brick.type_key == type_key && brick.status == "ready")
            .unwrap_or_else(|| panic!("the set has a ready `{type_key}`"))
    }

    fn built() -> Cover {
        Cover {
            idea: "a keeper's last night".into(),
            scene: "a lighthouse keeper at the window".into(),
            heroes: vec![Hero {
                card: "card".into(),
                references: false,
                spot: None,
            }],
            framing: Some(Layout::EmblemRight.defaults()),
            accent: Some(Swatch {
                name: "teal".into(),
                color: "#1E9E95".into(),
                ..Swatch::default()
            }),
            mark: MarkChoice {
                variant: Some("variant".into()),
                ..MarkChoice::default()
            },
            lettering: Lettering {
                captions: BTreeMap::from([("tagline".into(), vec!["by the sea".into()])]),
                ..Lettering::default()
            },
            ..Cover::default()
        }
    }

    /// Taking an idea replaces what it decides and keeps what belongs to the
    /// publication - and an idea absent a part takes the cover's part away.
    #[test]
    fn an_idea_taken_in_decides_the_picture_and_keeps_the_publication() {
        let cover = Cover {
            idea: "old".into(),
            scene: "an old scene".into(),
            heroes: vec![Hero {
                card: "old-card".into(),
                references: true,
                spot: None,
            }],
            mark: MarkChoice {
                variant: Some("old-variant".into()),
                place: super::super::MarkPlace::Hidden,
                ..MarkChoice::default()
            },
            lettering: Lettering {
                title: Some("Own title".into()),
                apart: true,
                ..Lettering::default()
            },
            details: BTreeMap::from([("detail".into(), false)]),
            picture: "own words".into(),
            ..Cover::default()
        };
        let idea = Cover {
            heroes: Vec::new(),
            avoid: "a drowned body".into(),
            negative: "the idea's own words".into(),
            ..built()
        };
        let taken = taken_into(&cover, &idea);
        assert_eq!(taken.idea, idea.idea);
        assert_eq!(taken.scene, idea.scene);
        assert_eq!(
            taken.avoid, "a drowned body",
            "what the scene keeps out goes with it"
        );
        assert_eq!(taken.negative, "", "the publication's own words stay");
        assert_eq!(
            taken.heroes,
            Vec::new(),
            "an idea without a card takes the card away"
        );
        assert_eq!(taken.framing, idea.framing);
        assert_eq!(taken.accent, idea.accent);
        assert_eq!(taken.mark.variant.as_deref(), Some("variant"));
        assert_eq!(taken.mark.place, super::super::MarkPlace::Hidden);
        assert_eq!(taken.lettering.title.as_deref(), Some("Own title"));
        assert!(taken.lettering.apart);
        assert_eq!(taken.lettering.captions, idea.lettering.captions);
        assert_eq!(taken.details, cover.details);
        assert_eq!(taken.picture, "own words");
    }

    /// Whether there is a mark is the idea's to say (v0.200): an idea of no
    /// mark takes it off, one naming a variant puts back a mark the
    /// publication had taken off, and one saying nothing leaves the place as
    /// the publication keeps it.
    #[test]
    fn an_idea_says_whether_there_is_a_mark() {
        use super::super::MarkPlace;
        let marked = Cover {
            mark: MarkChoice {
                variant: Some("old-variant".into()),
                place: MarkPlace::Hidden,
                ..MarkChoice::default()
            },
            ..built()
        };
        let none = Cover {
            mark: MarkChoice {
                variant: None,
                place: MarkPlace::None,
                ..MarkChoice::default()
            },
            ..built()
        };
        let taken = taken_into(&marked, &none);
        assert_eq!(taken.mark.place, MarkPlace::None);
        assert_eq!(taken.mark.variant, None);

        let unmarked = taken;
        let taken = taken_into(&unmarked, &built());
        assert_eq!(taken.mark.variant.as_deref(), Some("variant"));
        assert_eq!(
            taken.mark.place,
            MarkPlace::Corner,
            "a variant named puts the mark back where a mark starts"
        );

        let silent = Cover {
            mark: MarkChoice::default(),
            ..built()
        };
        assert_eq!(
            taken_into(&marked, &silent).mark.place,
            MarkPlace::Hidden,
            "an idea that names no variant leaves where the mark sits"
        );
    }

    /// An idea of words alone changes only the words of the idea.
    #[test]
    fn an_idea_of_words_changes_only_the_idea() {
        let cover = built();
        let words = Cover {
            idea: "the sea outside the window".into(),
            ..Cover::default()
        };
        let taken = taken_into(&cover, &words);
        assert_eq!(taken.idea, "the sea outside the window");
        assert_eq!(
            Cover {
                idea: cover.idea.clone(),
                ..taken
            },
            cover
        );
    }

    /// In a tall picture a side layout is centred and a side title goes up;
    /// a wide picture keeps the frame as it is.
    #[test]
    fn a_neighbours_frame_is_fitted_to_a_tall_picture() {
        let tall = Shape::parse("9:16").unwrap();
        let wide = Shape::parse("16:9").unwrap();
        let cover = built();
        let fitted_tall = fitted(&cover, tall).framing.unwrap();
        assert_eq!(fitted_tall.layout, Layout::Centre);
        assert_eq!(fitted_tall.column, Column::Centre);
        assert_eq!(fitted_tall.place, Place::Top);
        assert_eq!(fitted_tall.crop, Layout::EmblemRight.defaults().crop);
        assert_eq!(fitted(&cover, wide), cover);

        for layout in Layout::ALL {
            let framing = fitted(
                &Cover {
                    framing: Some(layout.defaults()),
                    ..Cover::default()
                },
                tall,
            )
            .framing
            .unwrap();
            assert_ne!(framing.layout, Layout::EmblemLeft);
            assert_ne!(framing.layout, Layout::EmblemRight);
            assert_ne!(framing.layout, Layout::Split);
            assert!(!matches!(
                framing.place,
                Place::Left | Place::Right | Place::Vertical
            ));
        }
    }

    #[test]
    fn a_request_asks_for_something_and_not_too_much() {
        assert!(IdeaRequest::default().check().is_err());
        assert!(
            IdeaRequest {
                count: MOST + 1,
                ..IdeaRequest::default()
            }
            .check()
            .is_err()
        );
        let refine_only = IdeaRequest {
            refine: Some("  the sea in a room  ".into()),
            ..IdeaRequest::default()
        };
        assert!(refine_only.check().is_ok());
        assert_eq!(refine_only.total(), 1);
        let blank = IdeaRequest {
            refine: Some("   ".into()),
            ..IdeaRequest::default()
        };
        assert!(blank.check().is_err(), "blank words are not an idea");
        assert_eq!(
            IdeaRequest {
                count: 3,
                refine: Some("x".into()),
                more: false
            }
            .total(),
            4
        );
    }

    /// Names are looked up by id or by name; what is not there is left out
    /// and said, and the rest of the idea lands.
    #[test]
    fn an_answer_is_read_against_the_workspace_and_what_is_missing_is_said() {
        let (conn, profile_id) = studio();
        let config = crate::profile::config_for(&conn, &profile_id).unwrap();
        let style = set_brick(&conn, &profile_id, "image-style");
        let ground = set_brick(&conn, &profile_id, "background");

        let raw = serde_json::json!({ "ideas": [
            {
                "source": "refined",
                "angle": "from below",
                "headline": "The keeper",
                "idea": "Хранитель огня",
                "scene": "a keeper on a rock",
                "avoid": "  a drowned body  ",
                "layout": "poster",
                "size": "huge",
                "style": style.id,
                "background": ground.name.to_uppercase(),
                "typography": "No such lettering",
                "accent": "#1e9e95",
                "mark": "nothing",
                "hero": "Nobody",
                "captions": { "tagline": "by the sea", "empty": [""] }
            },
            { "headline": "only a name" },
            { "idea": "a second", "layout": "diagonal" }
        ]});
        let read = read(&conn, &profile_id, &config, &raw, None).unwrap();
        assert_eq!(read.ideas.len(), 2);
        let first = &read.ideas[0];
        assert_eq!(first.source, Source::Refined);
        assert_eq!(
            first.concept.bricks.style.as_deref(),
            Some(style.id.as_str())
        );
        assert_eq!(
            first.concept.bricks.background_brick(),
            Some(ground.id.as_str())
        );
        assert_eq!(first.concept.bricks.typography, None);
        assert_eq!(first.concept.framing.unwrap().layout, Layout::Poster);
        assert_eq!(
            first.concept.framing.unwrap().size,
            Layout::Poster.defaults().size,
            "an unknown size leaves the layout's own"
        );
        assert_eq!(first.concept.accent.as_ref().unwrap().color, "#1E9E95");
        assert_eq!(first.concept.lettering.captions.len(), 1);
        assert_eq!(first.concept.avoid, "a drowned body");
        assert_eq!(read.ideas[1].concept.avoid, "");
        assert_eq!(read.ideas[1].concept.framing, None);
        assert_eq!(read.ideas[1].source, Source::Ai);

        let said: Vec<(usize, &str)> = read
            .dropped
            .iter()
            .map(|dropped| (dropped.idea, dropped.part.as_str()))
            .collect();
        assert_eq!(
            said,
            [
                (1, "hero"),
                (1, "size"),
                (1, "typography"),
                (1, "mark"),
                (2, "idea"),
                (3, "layout"),
            ]
        );
    }

    /// An idea names a treatment of the title's letters by its own form
    /// (v0.256): one of the set lands beside the lettering, and a lettering
    /// named as a treatment is not one - left out and said, as a name the
    /// workspace does not hold. The choices list the treatments.
    #[test]
    fn an_idea_names_a_treatment_of_its_own_form() {
        let (conn, profile_id) = studio();
        let config = crate::profile::config_for(&conn, &profile_id).unwrap();
        let treatment = set_brick(&conn, &profile_id, "treatment");
        let lettering = set_brick(&conn, &profile_id, "typography");

        let raw = serde_json::json!({ "ideas": [
            {
                "idea": "a keeper's last night",
                "typography": lettering.id,
                "treatment": treatment.name,
            },
            { "idea": "a second", "treatment": lettering.id },
        ]});
        let read = read(&conn, &profile_id, &config, &raw, None).unwrap();
        let first = &read.ideas[0].concept.bricks;
        assert_eq!(first.typography.as_deref(), Some(lettering.id.as_str()));
        assert_eq!(first.treatment.as_deref(), Some(treatment.id.as_str()));
        assert_eq!(read.ideas[1].concept.bricks.treatment, None);
        let said: Vec<(usize, &str)> = read
            .dropped
            .iter()
            .map(|dropped| (dropped.idea, dropped.part.as_str()))
            .collect();
        assert_eq!(said, [(2, "treatment")]);

        let audio = fixtures::work(&conn, &profile_id, "audio", "Harbour lights — audio");
        let sheet = choices_sheet(&conn, &audio).unwrap();
        assert!(
            sheet.contains("Treatments of the title's letters (`treatment`)"),
            "{sheet}"
        );
        assert!(
            sheet.contains(&format!("- `{}` {}", treatment.id, treatment.name)),
            "{sheet}"
        );
    }

    /// An idea's style is an image style (v0.266): a light or a look is
    /// drawn as pictures too, and named as the style it is left out and
    /// said - under `layers` it lands in its own place. The list of image
    /// styles offers no layer's brick, and the door refuses one a caller
    /// writes there all the same.
    #[test]
    fn a_layers_brick_is_no_image_style() {
        let (conn, profile_id) = studio();
        let config = crate::profile::config_for(&conn, &profile_id).unwrap();
        let style = set_brick(&conn, &profile_id, "image-style");
        for layer in [
            "look",
            "environment",
            "angle",
            "pose",
            "lighting",
            "optics",
            "grading",
        ] {
            let brick = set_brick(&conn, &profile_id, layer);
            let raw = serde_json::json!({ "ideas": [
                { "idea": "by id", "style": brick.id },
                { "idea": "by name", "style": brick.name },
                { "idea": "in its place", "style": style.id, "layers": { layer: brick.id } },
            ]});
            let read = read(&conn, &profile_id, &config, &raw, None).unwrap();
            assert_eq!(read.ideas[0].concept.bricks.style, None, "{layer}");
            assert_eq!(read.ideas[1].concept.bricks.style, None, "{layer}");
            let said: Vec<(usize, &str)> = read
                .dropped
                .iter()
                .map(|dropped| (dropped.idea, dropped.part.as_str()))
                .collect();
            assert_eq!(said, [(1, "style"), (2, "style")], "{layer}");
            let placed = &read.ideas[2].concept.bricks;
            assert_eq!(placed.style.as_deref(), Some(style.id.as_str()));
            assert!(
                placed
                    .layers()
                    .any(|(place, id)| place == layer && id == brick.id),
                "{layer}"
            );

            let misfiled = Cover {
                idea: "a light for a style".into(),
                bricks: crate::cover::Bricks {
                    style: Some(brick.id.clone()),
                    ..Default::default()
                },
                ..Cover::default()
            };
            let refused = crate::cover::check(&conn, &profile_id, &misfiled);
            assert!(
                matches!(refused, Err(Error::Refused(ref r)) if r.code == "cover.brickOfOtherForm"),
                "{layer}: {refused:?}"
            );
            let frame = crate::cover::check_layers(&conn, &profile_id, Some(&misfiled.bricks), &[]);
            assert!(frame.is_err(), "a frame's style goes through the same door");
        }

        let work = fixtures::video(&conn, &profile_id, "Tide");
        let styles = choices(&conn, &work)
            .unwrap()
            .into_iter()
            .find(|part| part.list.as_ref().is_some_and(|(key, _)| key == "style"))
            .expect("the image styles are a list of the choices");
        let lighting = set_brick(&conn, &profile_id, "lighting");
        assert!(styles.text.contains(&format!("`{}`", style.id)));
        assert!(
            !styles.text.contains(&format!("`{}`", lighting.id)),
            "a light is offered under `layers.lighting`, not as a style"
        );
        let offered = crate::style_brick::list(&conn, &profile_id, &Default::default())
            .unwrap()
            .into_iter()
            .filter(|brick| brick.type_key == "image-style" && brick.status == "ready")
            .count();
        assert_eq!(styles.list.unwrap().1, offered);
    }

    /// A card of the board says what an idea is built from before it is taken
    /// anywhere (v0.242): its layers in the order a prompt says them, what it
    /// is of, its disc and what its ground is - and of an idea of words
    /// alone, none of it.
    #[test]
    fn a_card_shows_the_layers_the_subject_the_disc_and_the_ground() {
        let (conn, profile_id) = studio();
        let audio = fixtures::work(&conn, &profile_id, "audio", "Harbour lights — audio");
        let lighting = set_brick(&conn, &profile_id, "lighting");
        let optics = set_brick(&conn, &profile_id, "optics");
        let raw = serde_json::json!({ "ideas": [{
            "idea": "an empty pier",
            "subject": "none",
            "disc": true,
            "accent": "#1E9E95",
            "ground": "flat",
            "background": "#1A2B3C",
            "layers": { "optics": optics.id, "lighting": lighting.id },
        }]});
        let config = crate::profile::config_for(&conn, &profile_id).unwrap();
        let read = read(&conn, &profile_id, &config, &raw, None).unwrap();
        crate::actions::idea::create(
            &conn,
            NewIdea {
                work_id: audio.id.clone(),
                source: Source::Ai,
                from_work_id: None,
                angle: String::new(),
                headline: "A pier".into(),
                concept: read.ideas[0].concept.clone(),
                verdict: None,
                proposal_message_id: None,
            },
        )
        .unwrap();
        crate::actions::idea::add_own(&conn, &audio.id, "the harbour at dawn").unwrap();

        let board = board(&conn, &audio.id).unwrap();
        let look = &board.ideas[0].look;
        let layers: Vec<(&str, &str)> = look
            .layers
            .iter()
            .map(|one| (one.place.as_str(), one.brick.id.as_str()))
            .collect();
        assert_eq!(
            layers,
            [
                ("lighting", lighting.id.as_str()),
                ("optics", optics.id.as_str()),
            ]
        );
        assert_eq!(look.subject, Some(Subject::None));
        assert!(look.disc);
        assert_eq!(look.ground, Some(Ground::Flat));

        let words = &board.ideas[1].look;
        assert!(words.layers.is_empty());
        assert_eq!(words.subject, None, "words alone are a picture of nothing");
        assert!(!words.disc);
        assert_eq!(words.ground, None);
    }

    /// An idea names its layers, what it is of, its disc and ground, a
    /// ground of a colour no brick holds and the title's colour (v0.174) -
    /// and what it gets wrong is said, not guessed.
    #[test]
    fn an_idea_names_its_layers_its_subject_and_its_own_colours() {
        let (conn, profile_id) = studio();
        let config = crate::profile::config_for(&conn, &profile_id).unwrap();
        let lighting = set_brick(&conn, &profile_id, "lighting");
        let optics = set_brick(&conn, &profile_id, "optics");

        let raw = serde_json::json!({ "ideas": [
            {
                "idea": "one",
                "angle": "from below",
                "subject": "none",
                "disc": true,
                "ground": "flat",
                "background": "#1a2b3c",
                "title_colour": "harmonious",
                "layers": { "lighting": lighting.id, "optics": optics.name.to_uppercase() },
            },
            {
                "idea": "two",
                "subject": "a crowd",
                "ground": "glossy",
                "title_colour": "#ff0000",
                "layers": { "lighting": optics.id, "grading": "No such grade" },
                "mark": "None",
                "starred": true,
            },
        ]});
        let read = read(&conn, &profile_id, &config, &raw, None).unwrap();

        let first = &read.ideas[0];
        assert_eq!(
            first.angle, "from below",
            "an idea's angle is its own words"
        );
        let concept = &first.concept;
        assert_eq!(concept.staging.subject, Some(Subject::None));
        assert!(concept.staging.disc);
        assert_eq!(concept.staging.ground, Ground::Flat);
        assert_eq!(
            concept.bricks.background_colour().map(|c| c.color.as_str()),
            Some("#1A2B3C")
        );
        assert_eq!(concept.lettering.colour, TitleColour::Harmonious);
        assert_eq!(
            concept.bricks.lighting.as_deref(),
            Some(lighting.id.as_str())
        );
        assert_eq!(concept.bricks.optics.as_deref(), Some(optics.id.as_str()));

        // No mark is a choice, not a variant missing (v0.200); a star is
        // carried to the board.
        assert!(!first.starred);
        assert!(read.ideas[1].starred);
        assert_eq!(first.concept.mark.place, super::super::MarkPlace::Corner);
        let second = &read.ideas[1].concept;
        assert_eq!(second.mark.place, super::super::MarkPlace::None);
        assert_eq!(second.mark.variant, None);
        assert_eq!(second.staging.subject, None);
        assert_eq!(second.staging.ground, Ground::Palette);
        assert!(matches!(&second.lettering.colour, TitleColour::Colour(c) if c.color == "#FF0000"));
        assert_eq!(second.bricks.lighting, None, "a brick of another layer");
        let dropped: Vec<&str> = read
            .dropped
            .iter()
            .filter(|dropped| dropped.idea == 2)
            .map(|dropped| dropped.part.as_str())
            .collect();
        for part in ["subject", "ground", "lighting", "grading"] {
            assert!(dropped.contains(&part), "{part} in {dropped:?}");
        }
        assert!(!dropped.contains(&"mark"), "none is a mark's answer");

        let work = fixtures::video(&conn, &profile_id, "Tide");
        let sheet = choices_sheet(&conn, &work).unwrap();
        assert!(sheet.contains("(`layers.lighting`)"), "{sheet}");
        assert!(sheet.contains(&format!("`{}` {}", lighting.id, lighting.name)));
        assert!(sheet.contains("(`subject`)") && sheet.contains("(`ground`)"));
    }

    /// An accent of the dictionary is named by its name or its id and lands
    /// the way the cover keeps it - a gradient with every stop, said as one -
    /// and an accent offered as the ground is not taken for one.
    #[test]
    fn an_accent_of_the_dictionary_lands_whole_and_is_no_ground() {
        let (conn, profile_id) = studio();
        let config = crate::profile::config_for(&conn, &profile_id).unwrap();
        let bricks = crate::style_brick::list(&conn, &profile_id, &Default::default()).unwrap();
        let gradient = bricks
            .iter()
            .find(|b| b.type_key == "accent" && b.colours.len() > 2)
            .expect("the set has a gradient accent of three stops");
        let flat = bricks
            .iter()
            .find(|b| b.type_key == "accent" && b.colours.len() == 1)
            .expect("the set has a flat accent");

        let raw = serde_json::json!({ "ideas": [
            { "idea": "one", "accent": gradient.name.to_uppercase() },
            { "idea": "two", "accent": { "name": flat.id } },
            { "idea": "three", "background": gradient.id },
        ]});
        let read = read(&conn, &profile_id, &config, &raw, None).unwrap();

        let first = read.ideas[0].concept.accent.clone().unwrap();
        assert_eq!(first.stops, gradient.colours);
        assert_eq!(first.color, gradient.colours[0]);
        assert_eq!(
            first.said(),
            format!(
                "{} (a gradient of {})",
                gradient.name,
                gradient.colours.join(" to ")
            )
        );
        let second = read.ideas[1].concept.accent.clone().unwrap();
        assert_eq!(second.color, flat.colours[0]);
        assert!(second.stops.is_empty(), "a flat accent has no stops");
        assert_eq!(
            second.said(),
            format!("{} ({})", flat.name, flat.colours[0])
        );
        assert_eq!(read.ideas[2].concept.bricks.background, None);
        assert!(
            read.dropped
                .iter()
                .any(|dropped| dropped.idea == 3 && dropped.part == "background"),
            "an accent is no ground"
        );

        let work = fixtures::video(&conn, &profile_id, "Tide");
        let sheet = choices_sheet(&conn, &work).unwrap();
        assert!(sheet.contains("Accents (`accent`)"), "{sheet}");
        assert!(
            sheet.contains(&format!(
                "`{}` {} {}",
                gradient.id,
                gradient.name,
                gradient.colours.join(" to ")
            )),
            "a gradient accent is offered with its stops: {sheet}"
        );
    }

    /// The heroes offered are the cards the publication shows - named in the
    /// text of the song it is made from - and the rest of the canon is a
    /// count, not a list (wish 3954).
    #[test]
    fn the_heroes_offered_are_the_cards_the_work_shows() {
        let (conn, profile_id) = studio();
        let song = fixtures::song(&conn, &profile_id, "Tide");
        fixtures::version(&conn, &song.id, "lyrics", "Wren walks the pier at dawn.");
        let clip = fixtures::video(&conn, &profile_id, "Tide (video)");
        crate::link::create(
            &conn,
            &profile_id,
            crate::link::NewLink {
                work_id: clip.id.clone(),
                source_id: song.id.clone(),
                role: None,
                source_version_id: None,
            },
        )
        .unwrap();
        let wren = fixtures::card(&conn, &profile_id, "character", "Wren");
        let others: Vec<String> = ["Otto", "Mara", "The lighthouse keeper"]
            .into_iter()
            .map(|title| fixtures::card(&conn, &profile_id, "character", title).id)
            .collect();

        let sheet = choices_sheet(&conn, &clip).unwrap();

        assert!(sheet.contains(&format!("`{}` Wren", wren.id)), "{sheet}");
        for id in &others {
            assert!(!sheet.contains(id.as_str()), "{sheet}");
        }
        assert!(
            sheet.contains("3 more card(s) of the canon appear nowhere in this work"),
            "{sheet}"
        );
    }

    /// An idea names its heroes by name or id, the first the one the frame
    /// places (v0.254): one after it may say where it stands, a part left
    /// out is the free place's; `hero` alone still names one; a card named
    /// twice is one, a fifth is left out and said.
    #[test]
    fn an_idea_names_several_heroes_and_where_they_stand() {
        let (conn, profile_id) = studio();
        let config = crate::profile::config_for(&conn, &profile_id).unwrap();
        let cards: Vec<String> = ["Wren", "Otto", "Mara", "Ilse", "Bram"]
            .into_iter()
            .map(|title| fixtures::card(&conn, &profile_id, "character", title).id)
            .collect();
        let raw = serde_json::json!({ "ideas": [
            {
                "idea": "two at the pier",
                "layout": "centre",
                "heroes": [
                    "Wren",
                    { "card": cards[1], "column": "right", "scale": "far" },
                    { "card": "Mara", "scale": "huge" },
                    "Wren",
                    "Ilse",
                    "Bram",
                ],
            },
            { "idea": "one alone", "hero": "Otto" },
        ]});
        let read = read(&conn, &profile_id, &config, &raw, None).unwrap();
        let first = &read.ideas[0].concept;
        assert_eq!(
            first.hero_cards().collect::<Vec<_>>(),
            [&cards[0], &cards[1], &cards[2], &cards[3]].map(String::as_str)
        );
        assert_eq!(
            first.heroes[0].spot, None,
            "the first stands where the frame says"
        );
        let row = Layout::Centre.defaults().row;
        assert_eq!(
            first.heroes[1].spot,
            Some(Spot {
                column: Column::Right,
                row,
                scale: Scale::Far,
            }),
            "the row left out is the first's"
        );
        assert_eq!(
            first.heroes[2].spot, None,
            "a place of no known word is the free one"
        );
        assert_eq!(first.heroes[3].spot, None);
        assert_eq!(first.subject_of(), Subject::Person);
        let said: Vec<(usize, &str, &str)> = read
            .dropped
            .iter()
            .map(|dropped| (dropped.idea, dropped.part.as_str(), dropped.value.as_str()))
            .collect();
        assert_eq!(said, [(1, "scale", "huge"), (1, "heroes", "Bram")]);

        let second = &read.ideas[1].concept;
        assert_eq!(second.hero_cards().collect::<Vec<_>>(), [cards[1].as_str()]);
    }

    /// Only one idea of an answer can be the person's worked out, and only
    /// when one was asked for.
    #[test]
    fn refined_is_claimed_once_and_only_when_asked() {
        let (conn, profile_id) = studio();
        let config = crate::profile::config_for(&conn, &profile_id).unwrap();
        let raw = serde_json::json!([
            { "source": "refined", "idea": "one" },
            { "source": "refined", "idea": "two" }
        ]);
        let asked = IdeaRequest {
            count: 1,
            refine: Some("mine".into()),
            more: false,
        };
        let read_asked = read(&conn, &profile_id, &config, &raw, Some(&asked)).unwrap();
        assert_eq!(read_asked.ideas[0].source, Source::Refined);
        assert_eq!(read_asked.ideas[1].source, Source::Ai);
        let not_asked = IdeaRequest {
            count: 2,
            ..IdeaRequest::default()
        };
        let read_plain = read(&conn, &profile_id, &config, &raw, Some(&not_asked)).unwrap();
        assert!(
            read_plain
                .ideas
                .iter()
                .all(|idea| idea.source == Source::Ai)
        );
    }

    #[test]
    fn an_answer_with_nothing_readable_is_refused() {
        let (conn, profile_id) = studio();
        let config = crate::profile::config_for(&conn, &profile_id).unwrap();
        for raw in [
            serde_json::json!({}),
            serde_json::json!({ "ideas": [] }),
            serde_json::json!({ "ideas": [{ "angle": "x" }] }),
            serde_json::json!("text"),
        ] {
            assert!(
                read(&conn, &profile_id, &config, &raw, None).is_err(),
                "{raw}"
            );
        }
    }
}
