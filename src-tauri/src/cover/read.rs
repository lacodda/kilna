//! Reading what a cover is built from out of the workspace: the bricks, the
//! hero, the channel's card - and the views the window draws from them.
//!
//! What the channel's card gives a picture is read through the cover's lens
//! (`canon::seen_by`): only settled public facts of the sections a cover may
//! read. Each section's shape says who reads it - signature details are the
//! switches, marks the family a mark is picked from, a palette the accents,
//! bans the negative, house styles the bricks offered first, slots the
//! captions a dressing is filled with.

use std::collections::BTreeSet;

use rusqlite::Connection;
use serde::Serialize;

use super::framing::{self, Colours, Drawing, Layout, Rect, Scheme, Shape, Spot, Subject};
use super::prompt::{self, HeroText, Ingredients, MarkText, Prompts, Target};
use super::{Cover, MarkWay};
use crate::asset::Asset;
use crate::canon::view::CardFilter;
use crate::error::{Error, Result};
use crate::profile::config::{CoverTitle, Label, Lens, ProfileConfig, SectionShape, TitleBand};
use crate::style_brick::StyleBrick;
use crate::style_set::SlotValues;
use crate::work::Work;

/// The roles of a card's pictures that are handed to a generator as the
/// hero's likeness.
const LIKENESS: [&str; 3] = ["portrait", "reference", "outfit"];

/// The slots a cover fills itself, which the captions editor does not offer.
const OWN_SLOTS: [&str; 3] = ["accent", "ink", "title"];

/// A signature detail of the channel, as a picture's switch.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[ts(rename = "CoverDetail")]
pub struct DetailState {
    /// The fact's id: what the cover remembers its switch by.
    pub id: String,
    pub name: String,
    /// What goes into the prompt, the cards it names written in. Empty for
    /// a detail that [needs translating](Self::needs_translation).
    pub template: String,
    /// The detail is written in the channel's own language and has no words
    /// for a generator: it stays out of the prompt until it has (v0.115).
    pub needs_translation: bool,
    /// The pictures it belongs in: `cover`, `frame`, `scene`.
    pub places: Vec<String>,
    /// As the channel says.
    pub default_on: bool,
    /// As this picture has it.
    pub on: bool,
}

/// A variant of the channel's mark.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[ts(rename = "CoverMarkOption")]
pub struct MarkOption {
    pub id: String,
    /// The variant's code: a status, a number.
    pub code: Option<String>,
    /// What it means.
    pub name: String,
    /// How a generator is told to draw it.
    pub prompt: String,
    /// Its file, the newest picture attached to it.
    pub file: Option<Asset>,
}

/// A colour of the channel's palette.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[ts(rename = "CoverPaletteColour")]
pub struct PaletteColour {
    pub id: String,
    /// The words a generator is given for it: the fact up to its first dash
    /// or full stop.
    pub name: String,
    pub color: String,
}

/// A slot of the chosen lettering and dressing, and what fills it.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[ts(rename = "CoverSlot")]
pub struct SlotState {
    pub name: String,
    /// The cover's own lines.
    pub own: Vec<String>,
    /// The channel's lines - what fills it while the cover has none.
    pub channel: Vec<String>,
}

/// A shape a work's covers take: one per door of its kind that states one.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct CoverFormat {
    pub door: String,
    pub label: Label,
    pub format: String,
    /// The work already goes out through that door.
    pub held: bool,
}

/// A layout, with its starting frame drawn small - one of the eight, or a
/// frame the owner saved (v0.173).
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[ts(rename = "CoverLayoutOption")]
pub struct LayoutOption {
    pub framing: framing::Framing,
    pub scheme: Scheme,
    /// The brick a saved frame is kept in; absent for the eight layouts.
    pub preset: Option<Preset>,
}

/// A frame the owner saved, as a brick of the form `framing` (v0.173).
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[ts(rename = "CoverPreset")]
pub struct Preset {
    pub id: String,
    pub name: String,
    /// The name in each language, for a frame a pack shipped (v0.214);
    /// none for one the owner saved or renamed.
    pub label: Option<Label>,
    pub favorite: bool,
}

/// A chosen hero, in the order the cover names them.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[ts(rename = "CoverHeroState")]
pub struct HeroState {
    pub id: String,
    pub title: Option<String>,
    pub kind: String,
    /// The card's description for a generator, when it has one.
    pub description: Option<String>,
    /// The pictures of the hero's likeness.
    pub pictures: Vec<Asset>,
    /// Where it stands, for a hero after the first (v0.254): the place it is
    /// given, or the free one it takes when it is given none. The first
    /// stands where the frame says.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spot: Option<Spot>,
}

/// A file to hand the generator with the prompt.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[ts(rename = "CoverReference")]
pub struct Reference {
    pub asset: Asset,
    /// What it is for: `hero`, `mark`, `style`.
    pub role: String,
    /// Whose likeness it is, for a hero's (v0.254): their card's name. The
    /// heroes' pictures come in the order the prompt names the heroes.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub of: Option<String>,
}

/// Something the window should say about a cover: a part that is chosen and
/// cannot be used as it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(rename = "CoverProblem")]
pub enum Problem {
    /// A chosen brick is not in the dictionary any more.
    BrickGone { place: String },
    /// The hero's card is gone.
    HeroGone,
    /// The hero's card has no description for a generator yet, so the
    /// prompt does not name the hero.
    HeroUndescribed { title: String },
    /// The chosen variant of the mark is gone from the channel.
    MarkGone,
    /// The mark is to be laid over the picture, and the variant has no file.
    MarkWithoutFile { code: String },
    /// A slot of the chosen lettering or dressing has nothing to say: its
    /// phrase drops out of the prompt.
    SlotEmpty { slot: String },
    /// A detail of the channel that is on has no words for a generator -
    /// only the channel's own language - and is left out of the prompt.
    DetailNeedsTranslation { name: String },
    /// A lettering is chosen and the cover has no title: there is nothing to
    /// letter, and the lettering is left out.
    TypographyWithoutTitle,
    /// The title and the channel's mark are both sent to the same corner.
    TitleOnMark,
    /// A hero after the first is placed in the third the title's part of
    /// the frame keeps free of the subject (v0.254).
    HeroOnTitle { title: String },
    /// The first hero fills the frame, and there are heroes after them with
    /// nowhere to stand (v0.254): seen on the live run, a second hero hid
    /// behind a close look at the first's eyes.
    NoRoomBeside { title: String },
    /// More pictures are handed over than the profile says its generator
    /// takes with one prompt (v0.254).
    TooManyReferences { count: u32, most: u32 },
    /// The title is to stand behind the subject, and the picture is of
    /// nobody (v0.173): it stands beside the scene instead. `fix` puts it
    /// there.
    BehindDepthWithoutSubject { place: String, fix: ContractFix },
    /// A loop has five movements already: this one is left out (v0.134).
    TooManyMovements { name: String },
    /// A chosen brick is of a set switched off since it was chosen
    /// (v0.175): the pickers no longer offer it, and the prompt still says
    /// it - the choice is the owner's until they make another.
    BrickSetOff {
        place: String,
        id: String,
        name: String,
        set: Label,
    },
    /// A chosen brick needs what the picture is not (v0.134): left out of
    /// the prompt, kept in the cover. `fix` is the one change that lets it in.
    ContractUnmet {
        place: String,
        /// The brick's id and name.
        id: String,
        name: String,
        need: String,
        fix: ContractFix,
    },
    /// A chosen brick cannot stand a tag of the picture's, or one a brick
    /// kept before it brings (`by`, that brick's place).
    ContractConflict {
        place: String,
        id: String,
        name: String,
        tag: String,
        by: Option<String>,
        fix: ContractFix,
    },
}

/// The one change that lets a left-out brick into the picture (v0.134).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ContractFix {
    /// Show this much of the subject.
    Crop { crop: framing::Crop },
    /// Make the picture of this.
    Subject { subject: Subject },
    /// Take the background as a palette, or as the whole ground.
    Ground { ground: super::Ground },
    /// Stand the title at this depth against the subject (v0.173).
    Depth { depth: framing::Depth },
    /// Let the camera move.
    MovingCamera,
    /// Take a brick out of its place - this one, or the one in its way:
    /// nothing about the picture lets it in otherwise.
    Remove { place: String, id: String },
}

impl ContractFix {
    /// What would let in a brick whose `need` failed, in `place`.
    fn for_need(place: &str, id: &str, need: &str) -> Self {
        let crop = |word: &str| {
            framing::Crop::ALL.into_iter().find(|crop| {
                super::contract::crop_tag(*crop, framing::Size::Large) == format!("crop:{word}")
            })
        };
        if let Some(word) = need
            .strip_prefix("crop:min:")
            .or_else(|| need.strip_prefix("crop:max:"))
            && let Some(crop) = crop(word)
        {
            return Self::Crop { crop };
        }
        if let Some(subject) = Subject::ALL
            .into_iter()
            .find(|subject| super::contract::subject_tag(*subject) == need)
        {
            return Self::Subject { subject };
        }
        if let Some(depth) = framing::Depth::ALL
            .into_iter()
            .find(|depth| depth.tag() == need)
        {
            return Self::Depth { depth };
        }
        match need {
            "scenery:yes" => Self::Ground {
                ground: super::Ground::Palette,
            },
            "scenery:flat" => Self::Ground {
                ground: super::Ground::Flat,
            },
            _ => Self::Remove {
                place: place.to_owned(),
                id: id.to_owned(),
            },
        }
    }

    /// What would let in a brick that cannot stand `tag`: the picture's own
    /// tag changed, or the brick that brings it (`by`: its place and id)
    /// taken out.
    fn for_conflict(place: &str, id: &str, tag: &str, by: Option<(&str, &str)>) -> Self {
        match (tag, by) {
            ("camera:static", None) => Self::MovingCamera,
            ("scenery:flat", None) => Self::Ground {
                ground: super::Ground::Palette,
            },
            ("depth:middle", None) => Self::Depth {
                depth: framing::Depth::Front,
            },
            ("depth:front" | "depth:back", None) => Self::Depth {
                depth: framing::Depth::Middle,
            },
            (_, Some((place, id))) => Self::Remove {
                place: place.to_owned(),
                id: id.to_owned(),
            },
            _ => Self::Remove {
                place: place.to_owned(),
                id: id.to_owned(),
            },
        }
    }
}

/// What to say of a chosen brick whose set is switched off (v0.175).
fn set_off(config: &ProfileConfig, place: &str, brick: &StyleBrick) -> Option<Problem> {
    crate::style_brick::switched_off(config, brick).map(|family| Problem::BrickSetOff {
        place: place.to_owned(),
        id: brick.id.clone(),
        name: brick.name.clone(),
        set: family.label.clone(),
    })
}

/// The tags of a picture a contract is read against (v0.134): who it is of,
/// how much of them shows, whether the ground is flat, whether a title is
/// lettered - and, in a built frame, where the title stands against the
/// subject (v0.173).
pub fn picture_tags(cover: &Cover, target: Target, title: &str) -> BTreeSet<String> {
    let mut tags = BTreeSet::new();
    let subject = cover.subject_of();
    tags.insert(super::contract::subject_tag(subject).to_owned());
    if let Some(framing) = cover.framing {
        tags.insert(super::contract::crop_tag(framing.crop, framing.size));
    }
    let flat = cover.bricks.background.is_some() && cover.staging.ground == super::Ground::Flat;
    tags.insert(if flat { "scenery:flat" } else { "scenery:yes" }.to_owned());
    if target.lettering() && !title.trim().is_empty() {
        tags.insert("title:present".to_owned());
        if let Some(framing) = cover.framing {
            tags.insert(framing.depth_for(subject).tag().to_owned());
        }
    }
    tags
}

/// Read the chosen bricks of `chosen` against `tags` and say each one left
/// out. The verdicts come back in the same order; `tags` gains what the kept
/// ones bring.
fn judge(
    tags: &mut BTreeSet<String>,
    chosen: &[(&str, &StyleBrick)],
    problems: &mut Vec<Problem>,
) -> Vec<bool> {
    let read: Vec<super::contract::Chosen<'_>> = chosen
        .iter()
        .map(|(place, brick)| super::contract::Chosen {
            place,
            contract: &brick.contract,
        })
        .collect();
    let verdicts = super::contract::resolve(tags, &read);
    let mut kept = Vec::with_capacity(chosen.len());
    for ((place, brick), verdict) in chosen.iter().zip(verdicts) {
        let name = brick.name.clone();
        let id = brick.id.clone();
        match verdict {
            super::contract::Verdict::Kept => {
                tags.extend(brick.contract.provides.iter().cloned());
                kept.push(true);
            }
            super::contract::Verdict::Unmet { need } => {
                problems.push(Problem::ContractUnmet {
                    place: (*place).to_owned(),
                    fix: ContractFix::for_need(place, &id, &need),
                    id,
                    name,
                    need,
                });
                kept.push(false);
            }
            super::contract::Verdict::Conflict { tag, by } => {
                let by = by
                    .and_then(|at| chosen.get(at))
                    .map(|(place, other)| (*place, other.id.as_str()));
                problems.push(Problem::ContractConflict {
                    place: (*place).to_owned(),
                    fix: ContractFix::for_conflict(place, &id, &tag, by),
                    id,
                    name,
                    tag,
                    by: by.map(|(place, _)| place.to_owned()),
                });
                kept.push(false);
            }
        }
    }
    kept
}

/// What the Cover tab draws: the prompt, the scheme, and everything the
/// constructor offers from the workspace.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct CoverView {
    /// Anything is chosen in the constructor; a cover that is not is its
    /// own words exactly.
    pub built: bool,
    pub prompts: Prompts,
    /// The shape the prompt and the scheme are written for.
    pub format: String,
    /// How the places of that shape set its title (v0.255), settled: the
    /// band always said.
    pub title_rules: CoverTitle,
    pub formats: Vec<CoverFormat>,
    pub scheme: Option<Scheme>,
    pub layouts: Vec<LayoutOption>,
    /// The title as lettered.
    pub title: String,
    /// The title of what the publication is made from: the default.
    pub source_title: String,
    pub slots: Vec<SlotState>,
    pub details: Vec<DetailState>,
    pub marks: Vec<MarkOption>,
    pub palette: Vec<PaletteColour>,
    /// The channel's house styles, by brick id: offered first.
    pub house_styles: Vec<String>,
    /// The chosen heroes, the first first (v0.254).
    pub heroes: Vec<HeroState>,
    pub references: Vec<Reference>,
    pub problems: Vec<Problem>,
    /// The prompt was copied out before and has changed since.
    pub sent_differs: bool,
    /// Where the mark's file is laid over the picture at export, as shares
    /// of its width and height - the box the scheme draws it in. Absent
    /// unless a variant is laid over in a corner.
    pub mark_box: Option<framing::Rect>,
}

/// What the channel's card gives a picture.
#[derive(Debug, Clone, Default)]
pub struct Channel {
    pub details: Vec<DetailState>,
    pub marks: Vec<MarkOption>,
    pub palette: Vec<PaletteColour>,
    pub bans: Vec<String>,
    pub house_styles: Vec<String>,
    pub slots: SlotValues,
}

impl Channel {
    /// Read every root card of the profile through the cover's lens.
    pub fn read(conn: &Connection, profile_id: &str, config: &ProfileConfig) -> Result<Self> {
        let mut channel = Channel::default();
        let roots = crate::canon::view::cards(conn, profile_id, &CardFilter::default())?
            .into_iter()
            .filter(|card| config.card_kind(&card.kind).is_some_and(|kind| kind.root));
        for root in roots {
            let Some(kind) = config.card_kind(&root.kind) else {
                continue;
            };
            let view = crate::canon::view::card(conn, &root.id)?;
            for read in &view.facts {
                if !read.lenses.contains(&Lens::Cover) {
                    continue;
                }
                let fact = &read.fact;
                let Some(section) = kind.section(&fact.section) else {
                    continue;
                };
                let text = |key: &str| {
                    fact.data
                        .get(key)
                        .and_then(|value| value.as_str())
                        .map(str::trim)
                        .filter(|value| !value.is_empty())
                        .map(str::to_owned)
                };
                let body = fact.body.trim().to_owned();
                match section.shape {
                    SectionShape::Details => {
                        // What a generator is told: the detail's template, or
                        // its own words where it has none. Words in the
                        // channel's language are no words for a generator - a
                        // template left empty or filled in Russian went into
                        // an English prompt as it stood until v0.115 - so
                        // such a detail has nothing to send, and says so.
                        let said = text("template").unwrap_or_else(|| body.clone());
                        let needs_translation = said.is_empty() || foreign(&said);
                        let template = if needs_translation {
                            String::new()
                        } else {
                            crate::canon::view::expand_cards(conn, &said)?
                        };
                        let places = fact
                            .data
                            .get("places")
                            .and_then(|value| value.as_array())
                            .map(|places| {
                                places
                                    .iter()
                                    .filter_map(|place| place.as_str().map(str::to_owned))
                                    .collect()
                            })
                            .unwrap_or_else(|| {
                                crate::canon::fact::DETAIL_PLACES
                                    .iter()
                                    .map(|place| (*place).to_owned())
                                    .collect()
                            });
                        let default_on = fact
                            .data
                            .get("on")
                            .and_then(|value| value.as_bool())
                            .unwrap_or(true);
                        channel.details.push(DetailState {
                            id: fact.id.clone(),
                            name: body,
                            template,
                            needs_translation,
                            places,
                            default_on,
                            on: default_on,
                        });
                    }
                    SectionShape::Marks => {
                        let file = view
                            .pictures
                            .iter()
                            .rfind(|picture| picture.canon_fact_id.as_deref() == Some(&fact.id))
                            .cloned();
                        channel.marks.push(MarkOption {
                            id: fact.id.clone(),
                            code: text("code"),
                            prompt: text("prompt").unwrap_or_else(|| body.clone()),
                            name: body,
                            file,
                        });
                    }
                    SectionShape::Palette => {
                        if let Some(color) = text("color") {
                            channel.palette.push(PaletteColour {
                                id: fact.id.clone(),
                                name: colour_name(&body),
                                color,
                            });
                        }
                    }
                    SectionShape::Bans => {
                        if !body.is_empty() {
                            channel.bans.push(body);
                        }
                    }
                    SectionShape::Styles => {
                        if let Some(id) = text("styleId") {
                            channel.house_styles.push(id);
                        }
                    }
                    SectionShape::Slots => {
                        if let Some(slot) = text("slot")
                            && !body.is_empty()
                        {
                            channel.slots.entry(slot).or_default().push(body);
                        }
                    }
                    // The channel's kits are drawn on their own, not into a
                    // cover (v0.147).
                    SectionShape::Facts
                    | SectionShape::Playlists
                    | SectionShape::Relations
                    | SectionShape::Appearances
                    | SectionShape::Branding
                    | SectionShape::Quotas
                    | SectionShape::Bank => {}
                }
            }
        }
        Ok(channel)
    }

    /// The details that belong in `target`, each switched as `cover` has it.
    pub fn details_for(&self, cover: &Cover, target: Target) -> Vec<DetailState> {
        self.details
            .iter()
            .filter(|detail| detail.places.iter().any(|place| place == target.place()))
            .map(|detail| DetailState {
                on: cover
                    .details
                    .get(&detail.id)
                    .copied()
                    .unwrap_or(detail.default_on),
                ..detail.clone()
            })
            .collect()
    }
}

/// Whether a text is written in letters a generator's English is not: any
/// Cyrillic at all.
fn foreign(text: &str) -> bool {
    text.chars().any(|c| matches!(c, '\u{0400}'..='\u{052F}'))
}

/// The words a generator is given for a palette's colour: "Lime - the left
/// eye of the mark" is "Lime".
fn colour_name(body: &str) -> String {
    let cut = [" - ", " — ", " – ", ". ", ": ", ", "]
        .iter()
        .filter_map(|mark| body.find(mark))
        .min()
        .unwrap_or(body.len());
    body[..cut].trim().trim_end_matches('.').to_owned()
}

/// What a cover's chosen parts read as, and what is wrong with them.
struct Resolved {
    parts: Ingredients,
    /// The picture's tags with what the kept bricks bring: what a frame's
    /// movements are read against.
    tags: BTreeSet<String>,
    heroes: Vec<HeroState>,
    /// Where the heroes after the first stand, for the scheme.
    beside: Vec<Spot>,
    references: Vec<Reference>,
    problems: Vec<Problem>,
}

/// The title a cover letters: the song's, for its clip, its audio and its
/// shorts - a short is often cut from the clip, and "the song - clip" is a
/// name for the catalogue. The nearest work up the chain it was made from
/// that never goes out itself (a kind with no doors), or else the furthest
/// one up, or else the work's own.
fn source_title(conn: &Connection, config: &ProfileConfig, work: &Work) -> Result<String> {
    crate::publication::origin_title(conn, config, work)
}

/// Read what `cover` names, for `target`.
fn resolve(
    conn: &Connection,
    config: &ProfileConfig,
    channel: &Channel,
    cover: &Cover,
    target: Target,
    title: String,
    rules: CoverTitle,
) -> Result<Resolved> {
    // The frame as the place the cover goes out to sets its title (v0.255):
    // the title in the place's band, and the heroes beside the first placed
    // around it there.
    let fitted;
    let cover =
        if rules.band.is_some_and(|band| band != TitleBand::Frame) && cover.framing.is_some() {
            fitted = Cover {
                framing: cover.framing.map(|framing| framing.for_title(&rules)),
                ..cover.clone()
            };
            &fitted
        } else {
            cover
        };
    let mut problems = Vec::new();
    let mut references = Vec::new();
    let mut brick = |id: Option<&str>, place: &str| -> Result<Option<StyleBrick>> {
        let Some(id) = id else {
            return Ok(None);
        };
        let found = crate::style_brick::get(conn, id)?;
        match &found {
            None => problems.push(Problem::BrickGone {
                place: place.to_owned(),
            }),
            Some(chosen) => problems.extend(set_off(config, place, chosen)),
        }
        Ok(found)
    };
    let style = brick(cover.bricks.style.as_deref(), "style")?;
    let lettering = target.lettering();
    // A lettering letters a title. With none there is nothing for it to
    // say, and its description - "tall condensed capitals" - would be read
    // as words to draw.
    let typography = if lettering && !title.trim().is_empty() {
        brick(cover.bricks.typography.as_deref(), "typography")?
    } else {
        None
    };
    // A treatment works a title's letters (v0.256): with no title there are
    // none, as with a lettering.
    let treatment = if lettering && !title.trim().is_empty() {
        brick(cover.bricks.treatment.as_deref(), "treatment")?
    } else {
        None
    };
    let dressing = if lettering {
        brick(cover.bricks.dressing.as_deref(), "dressing")?
    } else {
        None
    };
    // A scene's picture is given only its own ground (v0.174): the clip's
    // never reaches it, and a scene with none keeps its own surroundings.
    let background = brick(cover.bricks.background_brick(), "background")?;
    // A ground of the cover's own colour, which no brick holds (v0.173).
    let own_ground = cover.bricks.background_colour();
    let mut layers: Vec<(&str, StyleBrick)> = Vec::new();
    for (place, id) in cover.bricks.layers() {
        if let Some(found) = brick(Some(id), place)? {
            layers.push((place, found));
        }
    }

    // One rule for every chosen brick (v0.134): read in their order against
    // the picture's tags; a brick left out stays in the cover and is said.
    let mut tags = picture_tags(cover, target, &title);
    let (mut style, mut background, mut typography, mut treatment, mut dressing) =
        (style, background, typography, treatment, dressing);
    {
        let mut chosen: Vec<(&str, &StyleBrick)> = Vec::new();
        for (place, found) in [
            ("style", style.as_ref()),
            ("background", background.as_ref()),
        ] {
            if let Some(found) = found {
                chosen.push((place, found));
            }
        }
        chosen.extend(layers.iter().map(|(place, found)| (*place, found)));
        for (place, found) in [
            ("typography", typography.as_ref()),
            ("treatment", treatment.as_ref()),
            ("dressing", dressing.as_ref()),
        ] {
            if let Some(found) = found {
                chosen.push((place, found));
            }
        }
        let kept = judge(&mut tags, &chosen, &mut problems);
        let left_out: Vec<&str> = chosen
            .iter()
            .zip(&kept)
            .filter(|(_, kept)| !**kept)
            .map(|((place, _), _)| *place)
            .collect();
        drop(chosen);
        for place in left_out {
            match place {
                "style" => style = None,
                "background" => background = None,
                "typography" => typography = None,
                "treatment" => treatment = None,
                "dressing" => dressing = None,
                layer => layers.retain(|(one, _)| *one != layer),
            }
        }
    }

    if let Some(style) = &style {
        for picture in crate::asset::for_style_brick(conn, &style.id)? {
            references.push(Reference {
                asset: picture,
                role: "style".into(),
                of: None,
            });
        }
    }

    let mut bans = channel.bans.clone();
    // The heroes whose cards are there, in their order: a card gone since is
    // said, and the next takes its place.
    let mut found: Vec<(&super::Hero, crate::note::Note)> = Vec::new();
    for hero in &cover.heroes {
        match crate::note::get(conn, &hero.card)? {
            None => problems.push(Problem::HeroGone),
            Some(note) => found.push((hero, note)),
        }
    }
    let standing: Vec<&super::Hero> = found.iter().map(|(hero, _)| *hero).collect();
    let beside = cover.spots(&standing);
    let mut hero_states = Vec::new();
    let mut hero_texts = Vec::new();
    for (at, (hero, note)) in found.into_iter().enumerate() {
        let spot = at.checked_sub(1).map(|before| beside[before]);
        let pictures: Vec<Asset> = crate::asset::for_card(conn, &note.id)?
            .into_iter()
            .filter(|picture| {
                picture.canon_fact_id.is_none() && LIKENESS.contains(&picture.kind.as_str())
            })
            .collect();
        let description = note
            .prompt
            .as_deref()
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_owned);
        if description.is_none() {
            problems.push(Problem::HeroUndescribed {
                title: note.title.clone().unwrap_or_default(),
            });
        }
        let handed = hero.references && !pictures.is_empty();
        if handed {
            references.extend(pictures.iter().map(|asset| Reference {
                asset: asset.clone(),
                role: "hero".into(),
                of: note.title.clone(),
            }));
        }
        bans.extend(card_bans(conn, config, &note.id, true)?);
        hero_texts.push(HeroText {
            description: description.clone(),
            references: handed,
            spot,
        });
        hero_states.push(HeroState {
            id: note.id,
            title: note.title,
            kind: note.kind,
            description,
            pictures,
            spot,
        });
    }

    let mut mark = None;
    if target != Target::Scene
        && let Some(variant) = cover.mark.variant.as_deref()
    {
        match channel.marks.iter().find(|option| option.id == variant) {
            None => problems.push(Problem::MarkGone),
            Some(option) => {
                if cover.mark.drawn() {
                    mark = Some(MarkText {
                        prompt: option.prompt.clone(),
                        has_file: option.file.is_some(),
                    });
                    if let Some(file) = &option.file {
                        references.push(Reference {
                            asset: file.clone(),
                            role: "mark".into(),
                            of: None,
                        });
                    }
                } else if cover.mark.laid_over().is_some()
                    && cover.mark.way == MarkWay::Overlay
                    && option.file.is_none()
                {
                    problems.push(Problem::MarkWithoutFile {
                        code: option.code.clone().unwrap_or_else(|| option.name.clone()),
                    });
                }
            }
        }
    }

    let mut details = Vec::new();
    for detail in channel.details_for(cover, target) {
        if !detail.on {
            continue;
        }
        if detail.needs_translation {
            problems.push(Problem::DetailNeedsTranslation { name: detail.name });
        } else {
            details.push(detail.template);
        }
    }
    if lettering
        && title.trim().is_empty()
        && (cover.bricks.typography.is_some() || cover.bricks.treatment.is_some())
    {
        problems.push(Problem::TypographyWithoutTitle);
    }
    if lettering
        && !title.trim().is_empty()
        && let Some(corner) = cover.framing.and_then(|framing| framing.place.corner())
        && cover.mark.in_corner() == Some(corner)
    {
        problems.push(Problem::TitleOnMark);
    }
    if hero_states.len() > 1
        && let Some(framing) = cover.framing
        && framing.fills_the_frame()
    {
        problems.push(Problem::NoRoomBeside {
            title: hero_states[0].title.clone().unwrap_or_default(),
        });
    }
    if lettering
        && !title.trim().is_empty()
        && let Some(framing) = cover.framing
    {
        let open = framing.open_thirds();
        for state in &hero_states {
            if let Some(spot) = state.spot
                && spot.column != framing.column
                && !open.contains(&spot.column)
            {
                problems.push(Problem::HeroOnTitle {
                    title: state.title.clone().unwrap_or_default(),
                });
            }
        }
    }
    if lettering
        && !title.trim().is_empty()
        && cover.subject_of() == Subject::None
        && cover
            .framing
            .is_some_and(|framing| framing.depth == framing::Depth::Back)
    {
        problems.push(Problem::BehindDepthWithoutSubject {
            place: "depth".to_owned(),
            fix: ContractFix::Depth {
                depth: framing::Depth::Middle,
            },
        });
    }

    let parts = Ingredients {
        title_rules: rules,
        style: style.as_ref().and_then(|brick| brick.description.clone()),
        typography: typography
            .as_ref()
            .and_then(|brick| brick.description.clone()),
        treatment: treatment
            .as_ref()
            .and_then(|brick| brick.description.clone()),
        dressing: dressing
            .as_ref()
            .and_then(|brick| brick.description.clone()),
        background_colour: match own_ground {
            Some(colour) => Some(colour.color.trim().to_owned()),
            None => background
                .as_ref()
                .and_then(|brick| brick.colours.first().cloned()),
        },
        background_name: match own_ground {
            Some(colour) => Some(colour.name.trim().to_owned()).filter(|name| !name.is_empty()),
            None => background.as_ref().map(|brick| brick.name.clone()),
        },
        background: match own_ground {
            Some(colour) => Some(super::Background::flat(colour)),
            None => background.and_then(|brick| brick.description),
        },
        subject: cover.subject_of(),
        scene_words: None,
        heroes: hero_texts,
        details,
        mark,
        bans,
        channel_slots: channel.slots.clone(),
        title,
        layers: layers
            .into_iter()
            .filter_map(|(place, found)| found.description.map(|text| (place.to_owned(), text)))
            .collect(),
        mono: tags.contains("color:mono"),
    };
    if lettering {
        for slot in required_slots_of(&parts) {
            let filled = cover
                .lettering
                .captions
                .get(&slot)
                .is_some_and(|lines| lines.iter().any(|line| !line.trim().is_empty()))
                || channel.slots.contains_key(&slot);
            if !filled {
                problems.push(Problem::SlotEmpty { slot });
            }
        }
    }
    if let Some(most) = config.cover_references
        && references.len() > usize::from(most)
    {
        problems.push(Problem::TooManyReferences {
            count: u32::try_from(references.len()).unwrap_or(u32::MAX),
            most: u32::from(most),
        });
    }
    Ok(Resolved {
        parts,
        tags,
        heroes: hero_states,
        beside,
        references,
        problems,
    })
}

/// The bans a picture of a card keeps out: its sections of bans the cover
/// may read. A card the owner `chosen` as the cover's hero is read as if it
/// were public whatever its layer (v0.133, FR-05 5.3): choosing an inner
/// hero for a picture is showing it - its description and pictures already
/// go - and a hero drawn without its bans would be drawn wrong. Its facts
/// keep their own layers.
fn card_bans(
    conn: &Connection,
    config: &ProfileConfig,
    note_id: &str,
    chosen: bool,
) -> Result<Vec<String>> {
    let Ok((note, kind)) = crate::canon::fact::card_of(conn, config, note_id) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for one in crate::canon::fact::for_card(conn, &note.id)? {
        let section = kind.section(&one.section);
        let card_layer = if chosen {
            crate::canon::Layer::Public
        } else {
            note.layer
        };
        if section.is_some_and(|section| section.shape == SectionShape::Bans)
            && crate::canon::seen_by(Lens::Cover, card_layer, section, one.layer, one.status)
        {
            out.push(one.body.trim().to_owned());
        }
    }
    Ok(out)
}

/// The slots the chosen lettering, its treatment and the dressing ask the
/// cover for.
fn slots_of(parts: &Ingredients) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for text in [
        parts.typography.as_deref(),
        parts.treatment.as_deref(),
        parts.dressing.as_deref(),
    ]
    .into_iter()
    .flatten()
    {
        for slot in crate::style_set::slots(text) {
            if !OWN_SLOTS.contains(&slot.as_str()) && !out.contains(&slot) {
                out.push(slot);
            }
        }
    }
    out
}

/// The slots among them the prompt cannot do without - the ones outside any
/// brackets: only those are a problem when empty.
fn required_slots_of(parts: &Ingredients) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for text in [
        parts.typography.as_deref(),
        parts.treatment.as_deref(),
        parts.dressing.as_deref(),
    ]
    .into_iter()
    .flatten()
    {
        for slot in crate::style_set::required_slots(text) {
            if !OWN_SLOTS.contains(&slot.as_str()) && !out.contains(&slot) {
                out.push(slot);
            }
        }
    }
    out
}

/// The shapes a work's covers take, held or not.
pub(crate) fn formats_of(
    conn: &Connection,
    config: &ProfileConfig,
    work: &Work,
) -> Result<Vec<CoverFormat>> {
    let doors: Vec<String> = crate::release::for_work(conn, &work.profile_id, &work.id)?
        .into_iter()
        .map(|scheduled| scheduled.release.kind)
        .collect();
    Ok(config
        .vocabulary(&work.kind)
        .release_kinds
        .iter()
        .filter_map(|door| {
            let format = door.cover_format.as_deref()?.trim();
            Shape::parse(format)?;
            Some(CoverFormat {
                door: door.key.clone(),
                label: door.label.clone(),
                format: format.to_owned(),
                held: doors.contains(&door.key),
            })
        })
        .collect())
}

/// The shape asked for, when the work has a door of it; else the first door
/// it goes out through; else its kind's first; else a square.
pub(super) fn shape_for(formats: &[CoverFormat], asked: Option<&str>) -> Shape {
    let pick = asked
        .and_then(|asked| formats.iter().find(|format| format.format == asked.trim()))
        .or_else(|| formats.iter().find(|format| format.held))
        .or_else(|| formats.first());
    pick.and_then(|format| Shape::parse(&format.format))
        .unwrap_or(Shape::SQUARE)
}

/// How the title of a work's cover of `shape` is set (v0.255): the
/// strictest rules of the doors of its kind that take this shape - one
/// picture goes out to all of them - settled for the shape.
pub(super) fn title_rules_for(config: &ProfileConfig, work: &Work, shape: Shape) -> CoverTitle {
    let said = config
        .vocabulary(&work.kind)
        .release_kinds
        .iter()
        .filter(|door| {
            door.cover_format
                .as_deref()
                .and_then(Shape::parse)
                .is_some_and(|format| format == shape)
        })
        .filter_map(|door| door.cover_title.as_ref());
    CoverTitle::strictest(said).settled(shape.height > shape.width)
}

/// What the layouts are drawn for.
struct Drawn<'a> {
    shape: Shape,
    lettering: bool,
    colours: &'a Colours,
    subject: Subject,
    disc: bool,
    /// How the place the cover goes out to sets its title (v0.255).
    rules: CoverTitle,
}

/// The eight layouts, and after them the frames the owner saved (v0.173),
/// each drawn small in the cover's colours.
fn layouts(
    conn: &Connection,
    profile_id: &str,
    config: &ProfileConfig,
    drawn: &Drawn<'_>,
) -> Result<Vec<LayoutOption>> {
    let draw = |framing: framing::Framing| {
        framing.for_title(&drawn.rules).scheme(Drawing {
            shape: drawn.shape,
            lettering: drawn.lettering,
            colours: drawn.colours,
            subject: drawn.subject,
            disc: drawn.disc,
            mark: None,
            beside: &[],
            room: Rect::shown(drawn.rules.cut),
        })
    };
    let mut out: Vec<LayoutOption> = Layout::ALL
        .into_iter()
        .map(|layout| {
            let framing = layout.defaults();
            LayoutOption {
                scheme: draw(framing),
                framing,
                preset: None,
            }
        })
        .collect();
    out.extend(
        presets(conn, profile_id, config)?
            .into_iter()
            .map(|(brick, framing)| LayoutOption {
                scheme: draw(framing),
                framing,
                preset: Some(Preset {
                    id: brick.id,
                    name: brick.name,
                    label: brick.label,
                    favorite: brick.favorite,
                }),
            }),
    );
    Ok(out)
}

/// The frames the owner saved: the offered bricks of a type made of frames
/// that hold one, by name.
fn presets(
    conn: &Connection,
    profile_id: &str,
    config: &ProfileConfig,
) -> Result<Vec<(StyleBrick, framing::Framing)>> {
    let framed: Vec<&str> = config
        .style_types
        .iter()
        .filter(|kind| kind.form == crate::profile::config::StyleForm::Framing)
        .map(|kind| kind.key.as_str())
        .collect();
    if framed.is_empty() {
        return Ok(Vec::new());
    }
    Ok(crate::style_brick::list(
        conn,
        profile_id,
        &crate::style_brick::StyleBrickFilter::default(),
    )?
    .into_iter()
    .filter(|brick| {
        framed.contains(&brick.type_key.as_str()) && crate::style_brick::offered(config, brick)
    })
    .filter_map(|brick| brick.framing.map(|framing| (brick, framing)))
    .collect())
}

/// The Cover tab of a work, written for `format` - one of its doors' shapes.
pub fn view(conn: &Connection, work_id: &str, format: Option<&str>) -> Result<CoverView> {
    let work = crate::work::get(conn, work_id)?.ok_or_else(|| Error::not_found("work", work_id))?;
    let config = crate::profile::config_for(conn, &work.profile_id)?;
    let channel = Channel::read(conn, &work.profile_id, &config)?;
    let cover = &work.cover;
    let formats = formats_of(conn, &config, &work)?;
    let shape = shape_for(&formats, format);
    let source_title = source_title(conn, &config, &work)?;
    let title = cover
        .lettering
        .title
        .clone()
        .unwrap_or_else(|| source_title.clone());

    let rules = title_rules_for(&config, &work, shape);
    let room = Rect::shown(rules.cut);
    let resolved = resolve(
        conn,
        &config,
        &channel,
        cover,
        Target::Cover,
        title.clone(),
        rules,
    )?;
    let prompts = prompt::build(cover, Target::Cover, shape, &resolved.parts);
    let colours = Colours::on(
        resolved.parts.background_colour.as_deref(),
        cover.accent.as_ref().map(|accent| accent.color.as_str()),
    );
    let subject = resolved.parts.subject;
    let disc = cover.staging.disc && cover.accent.is_some();
    let scheme = cover.framing.map(|framing| {
        framing.for_title(&rules).scheme(Drawing {
            shape,
            lettering: true,
            colours: &colours,
            subject,
            disc,
            mark: cover.mark.in_corner(),
            beside: &resolved.beside,
            room,
        })
    });
    let slots = slots_of(&resolved.parts)
        .into_iter()
        .map(|name| SlotState {
            own: cover
                .lettering
                .captions
                .get(&name)
                .cloned()
                .unwrap_or_default(),
            channel: channel.slots.get(&name).cloned().unwrap_or_default(),
            name,
        })
        .collect();
    let sent_differs = cover.sent.as_ref().is_some_and(|sent| {
        sent.picture != prompts.picture
            || sent.negative != prompts.negative
            || sent.typography != prompts.typography
    });

    Ok(CoverView {
        mark_box: cover
            .mark
            .laid_over()
            .map(|corner| framing::mark_box(shape, corner, room)),
        built: cover.is_built(),
        format: shape.name(),
        title_rules: rules,
        layouts: layouts(
            conn,
            &work.profile_id,
            &config,
            &Drawn {
                shape: Shape::SQUARE,
                lettering: true,
                colours: &colours,
                subject,
                disc,
                rules,
            },
        )?,
        details: channel.details_for(cover, Target::Cover),
        marks: channel.marks.clone(),
        palette: channel.palette.clone(),
        house_styles: channel.house_styles.clone(),
        heroes: resolved.heroes,
        references: resolved.references,
        problems: resolved.problems,
        prompts,
        formats,
        scheme,
        title,
        source_title,
        slots,
        sent_differs,
    })
}

/// The Frame tab of a work that plays under one picture.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct FrameView {
    pub prompts: crate::work::frame::FramePrompts,
    /// The still is built from the cover, rather than written whole.
    pub from_cover: bool,
    pub format: String,
    pub scheme: Option<Scheme>,
    pub layouts: Vec<LayoutOption>,
    /// The channel's details that belong in a frame, switched as the cover
    /// has them.
    pub details: Vec<DetailState>,
    pub problems: Vec<Problem>,
    /// The channel's palette, for the frame's own accent and ground
    /// (v0.174).
    pub palette: Vec<PaletteColour>,
}

/// A work's frame: the still built from its cover without the words, or
/// written whole, and the loop written from its settings.
pub fn frame_view(conn: &Connection, work_id: &str) -> Result<FrameView> {
    let work = crate::work::get(conn, work_id)?.ok_or_else(|| Error::not_found("work", work_id))?;
    let config = crate::profile::config_for(conn, &work.profile_id)?;
    let formats = formats_of(conn, &config, &work)?;
    // A video frame takes the shape of the first door that shows one - the
    // video platform's, before the square of a streaming cover.
    let shape = formats
        .first()
        .and_then(|format| Shape::parse(&format.format))
        .unwrap_or(Shape {
            width: 16,
            height: 9,
        });
    let frame = &work.frame;
    let cover = frame.over(&work.cover);
    if !frame.from_cover() {
        let mut problems = Vec::new();
        let mut tags = picture_tags(&cover, Target::Frame, "");
        let movements = movements_of(conn, &config, frame, &mut tags, &mut problems)?;
        return Ok(FrameView {
            prompts: frame.prompts_with(&movements),
            from_cover: false,
            format: shape.name(),
            scheme: None,
            layouts: Vec::new(),
            details: Vec::new(),
            problems,
            palette: Vec::new(),
        });
    }

    let channel = Channel::read(conn, &work.profile_id, &config)?;
    let mut resolved = resolve(
        conn,
        &config,
        &channel,
        &cover,
        Target::Frame,
        String::new(),
        CoverTitle::default(),
    )?;
    // The person's own words for the still are words about what it shows:
    // said with the scene, where a generator reads them as the picture,
    // rather than after the channel's mark at the prompt's end (v0.115).
    resolved.parts.scene_words =
        Some(frame.still.trim().to_owned()).filter(|words| !words.is_empty());
    let built = prompt::build(&cover, Target::Frame, shape, &resolved.parts);
    let colours = Colours::on(
        resolved.parts.background_colour.as_deref(),
        cover.accent.as_ref().map(|accent| accent.color.as_str()),
    );
    let subject = resolved.parts.subject;
    let disc = cover.staging.disc && cover.accent.is_some();
    let scheme = cover.framing.map(|framing| {
        framing.scheme(Drawing {
            shape,
            lettering: false,
            colours: &colours,
            subject,
            disc,
            mark: None,
            beside: &resolved.beside,
            room: Rect::FULL,
        })
    });
    let mut tags = resolved.tags.clone();
    let movements = movements_of(conn, &config, frame, &mut tags, &mut resolved.problems)?;
    let written = frame.prompts_with(&movements);
    Ok(FrameView {
        prompts: crate::work::frame::FramePrompts {
            still: built.picture,
            loop_: written.loop_,
            negative: [built.negative, frame.negative.trim().to_owned()]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" "),
        },
        from_cover: true,
        format: shape.name(),
        scheme,
        layouts: layouts(
            conn,
            &work.profile_id,
            &config,
            &Drawn {
                shape,
                lettering: false,
                colours: &colours,
                subject,
                disc,
                rules: CoverTitle::default(),
            },
        )?,
        details: channel.details_for(&cover, Target::Frame),
        problems: resolved.problems,
        palette: channel.palette.clone(),
    })
}

/// The movements of a frame's loop the contracts let in, as their
/// descriptions in their order (v0.134). Read against the picture's `tags`
/// and a camera that holds still when the frame says so; past
/// [`crate::work::frame::MOST_MOVEMENTS`] kept, the rest are said and left
/// out.
fn movements_of(
    conn: &Connection,
    config: &ProfileConfig,
    frame: &crate::work::frame::Frame,
    tags: &mut BTreeSet<String>,
    problems: &mut Vec<Problem>,
) -> Result<crate::work::frame::Movements> {
    if frame.still_camera {
        tags.insert("camera:static".to_owned());
    }
    let mut found = Vec::new();
    for id in &frame.motion_bricks {
        match crate::style_brick::get(conn, id)? {
            Some(brick) => {
                problems.extend(set_off(config, "motion", &brick));
                found.push(brick);
            }
            None => problems.push(Problem::BrickGone {
                place: "motion".to_owned(),
            }),
        }
    }
    let chosen: Vec<(&str, &StyleBrick)> = found.iter().map(|brick| ("motion", brick)).collect();
    let kept = judge(tags, &chosen, problems);
    let mut out = Vec::new();
    let mut camera_moves = false;
    for (brick, kept) in found.iter().zip(kept) {
        if !kept {
            continue;
        }
        if out.len() == crate::work::frame::MOST_MOVEMENTS {
            problems.push(Problem::TooManyMovements {
                name: brick.name.clone(),
            });
            continue;
        }
        if let Some(text) = &brick.description {
            out.push(text.clone());
            camera_moves |= brick
                .contract
                .provides
                .iter()
                .any(|tag| tag == "camera:moving");
        }
    }
    Ok(crate::work::frame::Movements {
        said: out,
        camera_moves,
    })
}

/// A scene's frame, built: what the drawer shows and copies.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct SceneFrameView {
    /// The still, built around the scene's picture block. Absent while the
    /// scene has no built frame.
    pub still: Option<String>,
    pub negative: Option<String>,
    pub format: String,
    pub scheme: Option<Scheme>,
    pub layouts: Vec<LayoutOption>,
    /// The block of the scene the still is built around.
    pub block: Option<String>,
    /// The shot's loop, written from the movements its picture can take
    /// (v0.134). Absent while the scene names none.
    #[serde(rename = "loop")]
    pub loop_: Option<String>,
    pub problems: Vec<Problem>,
    /// What the shot is of: its own subject, or what its cast makes it.
    pub subject: Subject,
    /// What its cast makes it without a subject of its own (v0.174): a
    /// person when it names a character, a thing otherwise.
    pub cast_subject: Subject,
    /// Whether the clip's cover puts its accent on a disc, and has an
    /// accent to put there.
    pub cover_disc: bool,
    pub cover_accent: bool,
    /// The channel's palette, for a ground of the scene's own colour.
    pub palette: Vec<PaletteColour>,
}

/// A scene's frame: the clip's cover without the words, its style and
/// details, the scene's own picture block as the scene, and the characters
/// it is about as its heroes.
pub fn scene_view(conn: &Connection, scene_id: &str) -> Result<SceneFrameView> {
    let scene =
        crate::scene::get(conn, scene_id)?.ok_or_else(|| Error::not_found("scene", scene_id))?;
    let work = crate::work::get(conn, &scene.work_id)?
        .ok_or_else(|| Error::not_found("work", &scene.work_id))?;
    let config = crate::profile::config_for(conn, &work.profile_id)?;
    let kind = config.vocabulary(&work.kind);
    let formats = formats_of(conn, &config, &work)?;
    let shape = formats
        .first()
        .and_then(|format| Shape::parse(&format.format))
        .unwrap_or(Shape {
            width: 16,
            height: 9,
        });
    let block = kind
        .scene_blocks
        .iter()
        .find(|block| block.picture)
        .map(|block| block.key.clone());
    // A scene's subject is its own, or a person when it names a character
    // and a thing otherwise; the disc is its own or the clip's cover's, and
    // drawn only with the cover's accent (v0.174).
    let staging = scene.staging;
    let disc = staging.disc.unwrap_or(work.cover.staging.disc) && work.cover.accent.is_some();
    let cast = crate::scene_note::for_scene(conn, &scene.id)?
        .iter()
        .any(|link| config.card_kind(&link.note_kind).is_some());
    let cast_subject = if cast {
        Subject::Person
    } else {
        Subject::Object
    };
    let subject = staging.subject.unwrap_or(cast_subject);
    let ground = staging.ground.unwrap_or_default();
    let own_ground = scene
        .bricks
        .as_ref()
        .and_then(|bricks| {
            bricks
                .background_colour()
                .map(|colour| colour.color.clone())
        })
        .or_else(|| {
            let id = scene.bricks.as_ref()?.background_brick()?;
            crate::style_brick::get(conn, id)
                .ok()
                .flatten()?
                .colours
                .first()
                .cloned()
        });
    let colours = Colours::on(
        own_ground.as_deref(),
        work.cover.accent.as_ref().map(|a| a.color.as_str()),
    );
    let channel = Channel::read(conn, &work.profile_id, &config)?;
    let layouts = layouts(
        conn,
        &work.profile_id,
        &config,
        &Drawn {
            shape,
            lettering: false,
            colours: &colours,
            subject,
            disc,
            rules: CoverTitle::default(),
        },
    )?;
    let Some(framing) = scene.framing else {
        return Ok(SceneFrameView {
            still: None,
            negative: None,
            format: shape.name(),
            scheme: None,
            layouts,
            block,
            loop_: None,
            problems: Vec::new(),
            subject,
            cast_subject,
            cover_disc: work.cover.staging.disc,
            cover_accent: work.cover.accent.is_some(),
            palette: channel.palette,
        });
    };

    let scene_text = block
        .as_deref()
        .and_then(|key| scene.blocks.get(key))
        .and_then(|value| value.as_str())
        .unwrap_or_default()
        .to_owned();
    // The clip's cover gives the style, the accent and the switches; the
    // scene gives its frame and what it shows. Its characters are its heroes.
    let cover = Cover {
        scene: scene_text,
        framing: Some(framing),
        // The clip's style, under the scene's own bricks (v0.134).
        bricks: scene
            .bricks
            .clone()
            .unwrap_or_default()
            .over(&super::Bricks {
                style: work.cover.bricks.style.clone(),
                ..super::Bricks::default()
            }),
        accent: work.cover.accent.clone(),
        staging: super::Staging {
            disc: staging.disc.unwrap_or(work.cover.staging.disc),
            // Who the scene is of: what its frame places and what a brick's
            // contract is read against.
            subject: Some(subject),
            ground,
        },
        details: work.cover.details.clone(),
        ..Cover::default()
    };
    let mut resolved = resolve(
        conn,
        &config,
        &channel,
        &cover,
        Target::Scene,
        String::new(),
        CoverTitle::default(),
    )?;
    // Its characters are drawn as its heroes only in a picture of a person:
    // a scene of a thing or of nobody is still about them, and shows none.
    let mut heroes: Vec<String> = Vec::new();
    for link in crate::scene_note::for_scene(conn, &scene.id)? {
        if subject != Subject::Person || config.card_kind(&link.note_kind).is_none() {
            continue;
        }
        if let Some(note) = crate::note::get(conn, &link.note_id)? {
            match note
                .prompt
                .as_deref()
                .map(str::trim)
                .filter(|text| !text.is_empty())
            {
                Some(description) => heroes.push(description.to_owned()),
                None => resolved.problems.push(Problem::HeroUndescribed {
                    title: note.title.unwrap_or_default(),
                }),
            }
            resolved
                .parts
                .bans
                .extend(card_bans(conn, &config, &link.note_id, false)?);
        }
    }
    if !heroes.is_empty() {
        resolved.parts.heroes = vec![HeroText {
            description: Some(heroes.join(" Also in the picture: ")),
            references: false,
            spot: None,
        }];
    }
    resolved.parts.subject = subject;
    let built = prompt::build(&cover, Target::Scene, shape, &resolved.parts);
    // The shot's movements, read against its picture: a loop as long as the
    // shot, its camera free unless a movement holds it.
    let shot = crate::work::frame::Frame {
        motion_bricks: scene.motion_bricks.clone(),
        seconds: scene
            .starts_at
            .zip(scene.ends_at)
            .map_or(crate::work::frame::DEFAULT_SECONDS, |(from, to)| {
                (to - from).round().max(0.0) as u32
            }),
        still_camera: false,
        seamless: false,
        ..crate::work::frame::Frame::default()
    };
    let mut tags = resolved.tags.clone();
    let movements = movements_of(conn, &config, &shot, &mut tags, &mut resolved.problems)?;
    let loop_ = (!movements.said.is_empty()).then(|| shot.prompts_with(&movements).loop_);
    Ok(SceneFrameView {
        loop_,
        still: Some(built.picture),
        negative: Some(built.negative),
        format: shape.name(),
        scheme: Some(framing.scheme(Drawing {
            shape,
            lettering: false,
            colours: &colours,
            subject,
            disc,
            mark: None,
            beside: &[],
            room: Rect::FULL,
        })),
        layouts,
        block,
        problems: resolved.problems,
        subject,
        cast_subject,
        cover_disc: work.cover.staging.disc,
        cover_accent: work.cover.accent.is_some(),
        palette: channel.palette,
    })
}

#[cfg(test)]
mod tests {
    use super::super::framing::Layout;
    use super::super::{Background, Bricks, Hero, MarkChoice, MarkPlace, Swatch};
    use super::*;
    use crate::fixtures;
    use crate::work::WorkPatch;
    use serde_json::{Map, Value, json};

    /// A fact of a card with the data its section's shape carries.
    fn fact_with(conn: &Connection, card: &str, section: &str, body: &str, data: Value) -> String {
        crate::canon::fact::create_minted(
            conn,
            crate::canon::NewFact {
                note_id: card.into(),
                section: section.into(),
                body: body.into(),
                data: data.as_object().cloned().unwrap_or_else(Map::new),
                ..crate::canon::NewFact::default()
            },
            crate::minted::Minted::fresh(),
        )
        .unwrap()
        .id
    }

    /// The id of the set brick `key`.
    fn set_brick(conn: &Connection, profile_id: &str, key: &str) -> String {
        crate::style_brick::list(conn, profile_id, &Default::default())
            .unwrap()
            .into_iter()
            .find(|brick| brick.set_key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("the set has `{key}`"))
            .id
    }

    struct Stage {
        conn: Connection,
        profile_id: String,
        clip: Work,
        hero: String,
        mark: String,
        cat: String,
    }

    /// A song and its clip, the channel's card with details of each place, a
    /// mark, a colour and bans of each kind, and a described hero.
    fn stage() -> Stage {
        let (conn, profile_id) = fixtures::workspace();
        crate::style_set::seed(&conn).unwrap();
        let song = fixtures::song(&conn, &profile_id, "Northern Light");
        let clip = fixtures::work(&conn, &profile_id, "video", "Northern Light — clip");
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

        let channel = fixtures::card(&conn, &profile_id, "channel", "The channel");
        let cat = fact_with(
            &conn,
            &channel.id,
            "details",
            "A cat hides",
            json!({ "template": "a small black cat hides somewhere", "places": ["cover", "frame"], "on": true }),
        );
        fact_with(
            &conn,
            &channel.id,
            "details",
            "A stamp",
            json!({ "template": "a red stamp in a corner", "places": ["cover"], "on": false }),
        );
        fact_with(
            &conn,
            &channel.id,
            "details",
            "A leaf falls",
            json!({ "template": "a leaf falls into a tin box", "places": ["scene"], "on": true }),
        );
        let mark = fact_with(
            &conn,
            &channel.id,
            "mark",
            "Tear - for elegies",
            json!({ "code": "410", "prompt": "a cat head with a tear in its eye" }),
        );
        fact_with(
            &conn,
            &channel.id,
            "palette",
            "Hot pink - the accent",
            json!({ "color": "#FF2E63" }),
        );
        fixtures::fact(&conn, &channel.id, "picture_bans", "no skulls");
        fixtures::fact(&conn, &channel.id, "bans", "never call it content");

        let hero = fixtures::card(&conn, &profile_id, "character", "Wren");
        crate::note::update(
            &conn,
            &hero.id,
            crate::note::NotePatch {
                prompt: Some(Some("a small woman with a red scarf".into())),
                ..Default::default()
            },
        )
        .unwrap();
        fixtures::fact(&conn, &hero.id, "picture_bans", "no tattoos on her");
        Stage {
            conn,
            profile_id,
            clip,
            hero: hero.id,
            mark,
            cat,
        }
    }

    fn cover_of(stage: &Stage) -> Cover {
        let brick = |key: &str| Some(set_brick(&stage.conn, &stage.profile_id, key));
        Cover {
            scene: "she waits at the end of a pier".into(),
            heroes: vec![Hero {
                card: stage.hero.clone(),
                references: true,
                spot: None,
            }],
            framing: Some(Layout::Masthead.defaults()),
            bricks: Bricks {
                style: brick("neo-traditional"),
                typography: brick("dry-brush"),
                dressing: brick("minimal"),
                background: brick("bg-ink").map(Background::Brick),
                ..Bricks::default()
            },
            accent: Some(Swatch {
                name: "hot pink".into(),
                color: "#FF2E63".into(),
                ..Swatch::default()
            }),
            mark: MarkChoice {
                variant: Some(stage.mark.clone()),
                place: MarkPlace::Hidden,
                ..MarkChoice::default()
            },
            ..Cover::default()
        }
    }

    fn write(stage: &Stage, cover: Cover) {
        crate::work::update(
            &stage.conn,
            &stage.clip.id,
            WorkPatch {
                cover: Some(cover),
                ..WorkPatch::default()
            },
        )
        .unwrap();
    }

    /// A chosen brick whose set was switched off since stays in the prompt
    /// - the choice is the owner's - and is said, with its set (v0.175).
    #[test]
    fn a_chosen_brick_of_a_set_switched_off_is_kept_and_said() {
        let stage = stage();
        write(&stage, cover_of(&stage));
        let style = crate::style_brick::get(
            &stage.conn,
            &set_brick(&stage.conn, &stage.profile_id, "neo-traditional"),
        )
        .unwrap()
        .unwrap();
        let family = style
            .family
            .clone()
            .expect("a set brick is filed under a set");
        let mut config = crate::profile::config_for(&stage.conn, &stage.profile_id).unwrap();
        for one in &mut config.style_types {
            for set in &mut one.families {
                set.off |= one.key == style.type_key && set.key == family;
            }
        }
        crate::actions::profile::update_config(&stage.conn, &stage.profile_id, &config).unwrap();

        let view = view(&stage.conn, &stage.clip.id, None).unwrap();
        assert!(
            view.problems.iter().any(|problem| matches!(
                problem,
                Problem::BrickSetOff { place, id, .. } if place == "style" && *id == style.id
            )),
            "{:?}",
            view.problems
        );
        assert!(
            view.prompts
                .picture
                .contains("STYLE: neo-traditional tattoo flash"),
            "still in the prompt"
        );
    }

    /// A hero of the inner layer, picked by hand, is drawn whole: its words,
    /// its pictures and its bans reach the cover.
    #[test]
    fn an_inner_hero_picked_by_hand_gives_its_words_pictures_and_bans() {
        let stage = stage();
        crate::note::update(
            &stage.conn,
            &stage.hero,
            crate::note::NotePatch {
                layer: Some(crate::canon::Layer::Internal),
                ..Default::default()
            },
        )
        .unwrap();
        write(&stage, cover_of(&stage));
        let view = view(&stage.conn, &stage.clip.id, None).unwrap();
        assert!(
            view.prompts
                .picture
                .contains("a small woman with a red scarf")
        );
        assert!(
            view.prompts.negative.contains("no tattoos on her."),
            "{}",
            view.prompts.negative
        );
    }

    /// Everything a cover names reaches its prompt from where it lives: the
    /// song's title, the hero's description, the bricks' words with the slots
    /// filled from the cover, the channel's details as switched, the mark,
    /// and the bans a picture keeps out - and only those.
    #[test]
    fn a_built_cover_is_written_from_the_workspace() {
        let stage = stage();
        write(&stage, cover_of(&stage));

        let view = view(&stage.conn, &stage.clip.id, None).unwrap();
        let picture = &view.prompts.picture;
        assert!(view.built);
        assert_eq!(view.format, "16:9");
        assert_eq!(
            view.title, "Northern Light",
            "the song's title, not the clip's"
        );
        for part in [
            "FRAME: a wide 16:9 cover.",
            "STYLE: neo-traditional tattoo flash",
            "HERO: a small woman with a red scarf.",
            "SCENE: she waits at the end of a pier.",
            "PALETTE: Ink black (#0E0D10) sets the picture's main colours and mood",
            "DETAIL: a small black cat hides somewhere.",
            "CHANNEL MARK: a cat head with a tear in its eye, hidden somewhere in the picture, small.",
            "TITLE: the words \"Northern Light\", spelled exactly, set huge across the full width of the top of the frame, behind the hero's head",
            "scattered ink splatter around the edges, in off-white; strokes stay confident",
            "Accent colour: hot pink (#FF2E63), used for highlights",
        ] {
            assert!(picture.contains(part), "`{part}` in: {picture}");
        }
        assert!(
            !picture.contains("attached reference"),
            "a hero with no pictures hands none over"
        );
        assert!(
            !picture.contains("red stamp"),
            "a detail the channel keeps off stays off"
        );
        assert!(
            !picture.contains("leaf falls"),
            "a detail of scenes is not a cover's"
        );
        assert!(view.prompts.negative.contains("no skulls."));
        assert!(
            view.prompts.negative.contains("no tattoos on her."),
            "the hero's own bans"
        );
        assert!(
            !view.prompts.negative.contains("content"),
            "a ban of texts does not reach a picture: {}",
            view.prompts.negative
        );
        assert_eq!(view.details.len(), 2, "the details that belong on a cover");
        assert_eq!(view.marks.len(), 1);
        assert_eq!(view.palette[0].name, "Hot pink");
        // The dressing offers a brand in brackets, and the channel names
        // none: the offer drops out, and nothing is wrong (v0.115). The
        // captions editor still offers the slot.
        assert!(
            !view
                .problems
                .iter()
                .any(|problem| matches!(problem, Problem::SlotEmpty { .. })),
            "{:?}",
            view.problems
        );
        assert!(view.slots.iter().any(|slot| slot.name == "brand"));
        assert!(view.scheme.is_some());
        assert!(view.mark_box.is_none(), "a mark drawn in is not laid over");
    }

    /// A detail written in the channel's language alone stays out of the
    /// prompt and is said: its Russian went into an English prompt as it
    /// stood until v0.115.
    #[test]
    fn a_detail_with_no_words_for_a_generator_stays_out_and_is_said() {
        let stage = stage();
        // A craft has one channel card: the details go on the stage's own.
        let channel: String = stage
            .conn
            .query_row("SELECT id FROM note WHERE kind = 'channel'", [], |row| {
                row.get(0)
            })
            .unwrap();
        fact_with(
            &stage.conn,
            &channel,
            "details",
            "Кот прячется в кадре",
            json!({ "template": "чёрный кот прячется где-то в кадре", "places": ["cover"], "on": true }),
        );
        fact_with(
            &stage.conn,
            &channel,
            "details",
            "A paper boat",
            json!({ "template": "a paper boat floats somewhere", "places": ["cover"], "on": true }),
        );
        write(&stage, cover_of(&stage));

        let view = view(&stage.conn, &stage.clip.id, None).unwrap();

        assert!(
            !view.prompts.picture.contains("кот"),
            "{}",
            view.prompts.picture
        );
        assert!(view.problems.contains(&Problem::DetailNeedsTranslation {
            name: "Кот прячется в кадре".into()
        }));
        // A detail a generator can read is sent as it was.
        assert!(
            view.prompts
                .picture
                .contains("DETAIL: a paper boat floats somewhere.")
        );
        let untranslated = view
            .details
            .iter()
            .find(|detail| detail.name.starts_with("Кот"))
            .unwrap();
        assert!(untranslated.needs_translation && untranslated.template.is_empty());
    }

    /// A lettering letters a title: with none it is left out and said, and
    /// the title sent to the corner the mark sits in is said too.
    #[test]
    fn a_lettering_without_a_title_and_a_title_on_the_mark_are_said() {
        let stage = stage();
        let mut cover = cover_of(&stage);
        cover.lettering.title = Some(String::new());
        write(&stage, cover.clone());
        let view_of = |stage: &Stage| view(&stage.conn, &stage.clip.id, None).unwrap();

        let untitled = view_of(&stage);
        assert!(untitled.problems.contains(&Problem::TypographyWithoutTitle));
        assert!(
            !untitled.prompts.picture.contains("dry-brush"),
            "{}",
            untitled.prompts.picture
        );
        assert!(!untitled.prompts.picture.contains("TITLE"));

        cover.lettering.title = None;
        cover.framing = Some(framing::Framing {
            place: framing::Place::BottomLeft,
            ..Layout::Masthead.defaults()
        });
        cover.mark = MarkChoice {
            variant: Some(stage.mark.clone()),
            place: MarkPlace::Corner,
            corner: framing::Corner::BottomLeft,
            ..MarkChoice::default()
        };
        write(&stage, cover.clone());
        assert!(view_of(&stage).problems.contains(&Problem::TitleOnMark));

        // Any corner the two share (v0.173), and only that one.
        cover.mark.corner = framing::Corner::BottomRight;
        write(&stage, cover.clone());
        assert!(!view_of(&stage).problems.contains(&Problem::TitleOnMark));
        cover.framing = cover.framing.map(|framing| framing::Framing {
            place: framing::Place::BottomRight,
            ..framing
        });
        write(&stage, cover);
        assert!(view_of(&stage).problems.contains(&Problem::TitleOnMark));
    }

    #[test]
    fn a_detail_switched_on_this_cover_goes_against_the_channel() {
        let stage = stage();
        let mut cover = cover_of(&stage);
        cover.details.insert(stage.cat.clone(), false);
        write(&stage, cover);

        let view = view(&stage.conn, &stage.clip.id, None).unwrap();
        assert!(!view.prompts.picture.contains("cat hides"));
        let cat = view.details.iter().find(|d| d.id == stage.cat).unwrap();
        assert!(!cat.on && cat.default_on);
    }

    #[test]
    fn a_mark_laid_over_is_not_asked_of_the_generator_and_has_its_box() {
        let stage = stage();
        let mut cover = cover_of(&stage);
        cover.mark.place = MarkPlace::Corner;
        write(&stage, cover);

        let view = view(&stage.conn, &stage.clip.id, None).unwrap();
        assert!(!view.prompts.picture.contains("CHANNEL MARK"));
        assert!(view.mark_box.is_some());
        assert!(
            view.problems
                .contains(&Problem::MarkWithoutFile { code: "410".into() }),
            "the variant has no file to lay over yet"
        );
    }

    /// A title behind the subject of a picture of nobody stands beside the
    /// scene, and the cover says so with the one change that agrees with it
    /// (v0.173); the depth is a tag a contract reads.
    #[test]
    fn a_title_behind_nobody_is_said_and_its_depth_is_a_tag() {
        let stage = stage();
        let mut cover = cover_of(&stage);
        cover.heroes.clear();
        cover.staging.subject = Some(Subject::None);
        cover.framing = Some(Layout::Masthead.defaults());
        write(&stage, cover.clone());
        let seen = view(&stage.conn, &stage.clip.id, None).unwrap();
        assert!(
            seen.problems.contains(&Problem::BehindDepthWithoutSubject {
                place: "depth".into(),
                fix: ContractFix::Depth {
                    depth: framing::Depth::Middle
                },
            }),
            "{:?}",
            seen.problems
        );
        assert!(!seen.prompts.picture.contains("hides part"));
        let tags = picture_tags(&cover, Target::Cover, "A title");
        assert!(tags.contains("depth:middle"), "{tags:?}");

        cover.staging.subject = Some(Subject::Object);
        write(&stage, cover.clone());
        assert!(
            !view(&stage.conn, &stage.clip.id, None)
                .unwrap()
                .problems
                .iter()
                .any(|problem| matches!(problem, Problem::BehindDepthWithoutSubject { .. }))
        );
        assert!(picture_tags(&cover, Target::Cover, "A title").contains("depth:back"));
        // No title, no depth.
        assert!(
            !picture_tags(&cover, Target::Cover, "")
                .iter()
                .any(|tag| tag.starts_with("depth:"))
        );
    }

    /// A ground typed as a colour reaches the prompt with no brick (v0.173),
    /// and the scheme is painted on it.
    #[test]
    fn a_ground_of_its_own_colour_needs_no_brick() {
        let stage = stage();
        let mut cover = cover_of(&stage);
        cover.bricks.background = Some(Background::Colour(Swatch {
            name: String::new(),
            color: "#0F4C5C".into(),
            ..Swatch::default()
        }));
        cover.staging.ground = super::super::Ground::Flat;
        write(&stage, cover.clone());
        let seen = view(&stage.conn, &stage.clip.id, None).unwrap();
        assert!(
            seen.prompts
                .picture
                .contains("BACKGROUND: perfectly flat solid #0F4C5C, no scenery."),
            "{}",
            seen.prompts.picture
        );
        assert_eq!(seen.scheme.unwrap().colours.background, "#0F4C5C");

        cover.bricks.background = Some(Background::Colour(Swatch {
            color: "teal".into(),
            ..Swatch::default()
        }));
        let refused = crate::work::update(
            &stage.conn,
            &stage.clip.id,
            WorkPatch {
                cover: Some(cover),
                ..WorkPatch::default()
            },
        );
        assert!(
            matches!(refused, Err(crate::error::Error::Refused(ref r)) if r.code == "cover.colourNotHex"),
            "{refused:?}"
        );
    }

    /// The catalogue's canonical loop (§3.5) - a blink, hair in the wind,
    /// rain and a locked tripod - as the shipped styles write it: each
    /// movement once, in the order picked, the camera held and told so. A
    /// camera that moves in a dolly zoom is not then told not to zoom
    /// (v0.215).
    #[test]
    fn the_catalogue_s_loop_is_written_from_the_shipped_styles() {
        let stage = stage();
        let snapshot = crate::packs::snapshot_in_tree();
        let registry = crate::packs::Registry::new(&snapshot, &crate::packs::NoCache);
        for pack in ["subject-micro", "precipitation", "camera-reveals"] {
            crate::packs::install_from(
                &stage.conn,
                &registry,
                &crate::packs::Source::Builtin,
                pack,
                None,
            )
            .unwrap();
        }
        let bricks = crate::style_brick::list(
            &stage.conn,
            &stage.profile_id,
            &crate::style_brick::StyleBrickFilter::default(),
        )
        .unwrap();
        let by_key = |key: &str| {
            bricks
                .iter()
                .find(|brick| brick.set_key.as_deref() == Some(key))
                .unwrap_or_else(|| panic!("{key} is not in the space"))
                .id
                .clone()
        };
        let loop_of = |picked: &[&str], still_camera: bool| {
            let audio = fixtures::work(&stage.conn, &stage.profile_id, "audio", "Canonical loop");
            crate::work::update(
                &stage.conn,
                &audio.id,
                WorkPatch {
                    cover: Some(cover_of(&stage)),
                    frame: Some(crate::work::frame::Frame {
                        motion_bricks: picked.iter().map(|key| by_key(key)).collect(),
                        still_camera,
                        ..Default::default()
                    }),
                    ..WorkPatch::default()
                },
            )
            .unwrap();
            let frame = frame_view(&stage.conn, &audio.id).unwrap();
            assert!(
                !frame.problems.iter().any(|problem| matches!(
                    problem,
                    Problem::ContractConflict { .. }
                        | Problem::ContractUnmet { .. }
                        | Problem::TooManyMovements { .. }
                )),
                "{:?}",
                frame.problems
            );
            frame.prompts.loop_
        };

        let looped = loop_of(
            &[
                "blink-natural-periodic",
                "hair-strands-wind-gusts",
                "rain-steady-streaks",
                "locked-tripod",
            ],
            true,
        );
        assert!(
            looped.starts_with("LOOP (6 s): the subject blinks once naturally"),
            "{looped}"
        );
        let at = |words: &str| {
            looped
                .find(words)
                .unwrap_or_else(|| panic!("{words} is not in: {looped}"))
        };
        assert!(at("blinks") < at("strands of hair"), "{looped}");
        assert!(at("strands of hair") < at("rain streaks"), "{looped}");
        assert!(at("rain streaks") < at("static tripod"), "{looped}");
        assert!(at("The camera does not move at all.") > at("static tripod"));
        assert!(at("Seamless loop") > at("static tripod"));
        assert!(looped.contains("no zoom"), "{looped}");
        assert_eq!(looped.matches("LOOP").count(), 1, "{looped}");

        let zoomed = loop_of(&["dolly-zoom"], false);
        assert!(zoomed.contains("zooming out"), "{zoomed}");
        assert!(!zoomed.contains("no zoom"), "{zoomed}");
    }

    /// A frame a pack ships stands beside the layouts as a saved one does,
    /// named in every language the pack names it in (v0.214).
    #[test]
    fn a_frame_a_pack_ships_is_offered_beside_the_layouts() {
        let stage = stage();
        let snapshot = crate::packs::snapshot_in_tree();
        let registry = crate::packs::Registry::new(&snapshot, &crate::packs::NoCache);
        let done = crate::packs::install_from(
            &stage.conn,
            &registry,
            &crate::packs::Source::Builtin,
            "dramatic-symmetry",
            None,
        )
        .unwrap();
        assert_eq!(done.added, 4);
        let seen = view(&stage.conn, &stage.clip.id, None).unwrap();
        assert_eq!(seen.layouts.len(), 12);
        let centre = seen
            .layouts
            .iter()
            .filter_map(|option| option.preset.as_ref())
            .find(|preset| preset.name == "Dead centre")
            .expect("the pack's frame is offered");
        assert!(
            matches!(&centre.label, Some(Label::PerLocale(words))
                if words.get("ru").is_some_and(|word| !word.is_empty() && word != "Dead centre")),
            "{:?}",
            centre.label
        );
    }

    /// A frame saved as a brick of the form `framing` is offered after the
    /// eight layouts, drawn from its own settings (v0.173).
    #[test]
    fn a_saved_frame_is_offered_beside_the_layouts() {
        let stage = stage();
        let profile_id = stage.profile_id.clone();
        let framing = framing::Framing {
            place: framing::Place::Diagonal,
            depth: framing::Depth::Front,
            ..Layout::Figure.defaults()
        };
        let kept = crate::style_brick::create(
            &stage.conn,
            &profile_id,
            crate::style_brick::NewStyleBrick {
                type_key: "composition".into(),
                name: "Slanted title, small figure".into(),
                framing: Some(framing),
                ..crate::style_brick::NewStyleBrick::default()
            },
        )
        .unwrap();
        assert_eq!(kept.status, crate::style_brick::READY, "born ready");
        let seen = view(&stage.conn, &stage.clip.id, None).unwrap();
        assert_eq!(seen.layouts.len(), 9);
        let saved = seen.layouts.last().unwrap();
        assert_eq!(saved.framing, framing);
        assert_eq!(
            saved.preset.as_ref().map(|preset| preset.name.as_str()),
            Some("Slanted title, small figure")
        );
        assert!(
            seen.layouts[..8]
                .iter()
                .all(|option| option.preset.is_none())
        );

        // A frame is held only by a type made of frames.
        let refused = crate::style_brick::create(
            &stage.conn,
            &profile_id,
            crate::style_brick::NewStyleBrick {
                type_key: "lighting".into(),
                name: "A frame in the wrong place".into(),
                framing: Some(framing),
                ..crate::style_brick::NewStyleBrick::default()
            },
        );
        assert!(
            matches!(refused, Err(crate::error::Error::Refused(ref r)) if r.code == "style.framingOfOtherForm"),
            "{refused:?}"
        );
    }

    /// A cover that names what is not there is refused at the door: a brick
    /// of another form in a place, a hero that is no card.
    #[test]
    fn a_cover_naming_what_is_not_there_is_refused() {
        let stage = stage();
        let mut wrong = cover_of(&stage);
        wrong.bricks.typography = wrong.bricks.background_brick().map(str::to_owned);
        let refused = crate::work::update(
            &stage.conn,
            &stage.clip.id,
            WorkPatch {
                cover: Some(wrong),
                ..WorkPatch::default()
            },
        );
        assert!(
            matches!(refused, Err(crate::error::Error::Refused(ref r)) if r.code == "cover.brickOfOtherForm"),
            "{refused:?}"
        );
        let mut nobody = cover_of(&stage);
        nobody.heroes = vec![Hero {
            card: "no-such-card".into(),
            references: true,
            spot: None,
        }];
        let refused = crate::work::update(
            &stage.conn,
            &stage.clip.id,
            WorkPatch {
                cover: Some(nobody),
                ..WorkPatch::default()
            },
        );
        assert!(
            matches!(refused, Err(crate::error::Error::Refused(ref r)) if r.code == "cover.unknownHero"),
            "{refused:?}"
        );
    }

    /// A cover of several heroes (v0.254): each is said by its place, the
    /// bans of each are kept, the pictures handed over name whose they
    /// are, one in the title's third is said, and a card named twice or a
    /// fifth hero is refused.
    #[test]
    fn a_cover_of_several_heroes_says_each_and_where_it_stands() {
        let stage = stage();
        let otto = fixtures::card(&stage.conn, &stage.profile_id, "character", "Otto");
        crate::note::update(
            &stage.conn,
            &otto.id,
            crate::note::NotePatch {
                prompt: Some(Some("an old fisherman in a yellow coat".into())),
                ..Default::default()
            },
        )
        .unwrap();
        fixtures::fact(&stage.conn, &otto.id, "picture_bans", "no pipe");
        let media = tempfile::tempdir().unwrap();
        for (card, name) in [(&stage.hero, "wren.png"), (&otto.id, "otto.png")] {
            crate::asset::attach(
                &stage.conn,
                &stage.profile_id,
                media.path(),
                &fixtures::file(media.path(), name),
                crate::asset::NewAsset {
                    note_id: Some(card.clone()),
                    kind: Some("portrait".into()),
                    ..crate::asset::NewAsset::default()
                },
            )
            .unwrap();
        }
        let mut cover = cover_of(&stage);
        cover.framing = Some(Layout::EmblemRight.defaults());
        cover.heroes.push(Hero {
            card: otto.id.clone(),
            references: true,
            spot: None,
        });
        write(&stage, cover.clone());
        let seen = view(&stage.conn, &stage.clip.id, None).unwrap();
        let picture = &seen.prompts.picture;
        assert!(
            picture.contains("HERO: a small woman with a red scarf."),
            "{picture}"
        );
        assert!(
            picture.contains("SECOND FIGURE, in the centre of the frame"),
            "the third the title leaves open: {picture}"
        );
        assert!(seen.prompts.negative.contains("no tattoos on her"));
        assert!(seen.prompts.negative.contains("no pipe"));
        let titles: Vec<Option<&str>> = seen
            .heroes
            .iter()
            .map(|hero| hero.title.as_deref())
            .collect();
        assert_eq!(titles, [Some("Wren"), Some("Otto")]);
        assert_eq!(seen.heroes[0].spot, None);
        assert_eq!(
            seen.heroes[1].spot.map(|spot| spot.column),
            Some(framing::Column::Centre)
        );
        assert_eq!(seen.scheme.as_ref().unwrap().beside.len(), 1);
        let whose: Vec<Option<&str>> = seen
            .references
            .iter()
            .filter(|one| one.role == "hero")
            .map(|one| one.of.as_deref())
            .collect();
        assert_eq!(
            whose,
            [Some("Wren"), Some("Otto")],
            "in the order they are named"
        );
        assert!(
            seen.prompts.picture.contains(
                "REFERENCES: the attached reference pictures are of the hero and the second figure"
            ),
            "{}",
            seen.prompts.picture
        );

        // A generator said to take one picture: two do not fit.
        let handed = u32::try_from(seen.references.len()).unwrap();
        stage
            .conn
            .execute(
                "UPDATE profile SET config = json_set(config, '$.cover_references', 1) WHERE id = ?1",
                [&stage.profile_id],
            )
            .unwrap();
        let seen = view(&stage.conn, &stage.clip.id, None).unwrap();
        assert!(
            seen.problems.contains(&Problem::TooManyReferences {
                count: handed,
                most: 1
            }),
            "{:?}",
            seen.problems
        );
        assert!(
            !seen
                .problems
                .iter()
                .any(|problem| matches!(problem, Problem::HeroOnTitle { .. }))
        );

        // Placed by hand in the title's third: said.
        cover.heroes[1].spot = Some(framing::Spot {
            column: framing::Column::Left,
            row: framing::Row::Middle,
            scale: framing::Scale::Same,
        });
        write(&stage, cover.clone());
        let seen = view(&stage.conn, &stage.clip.id, None).unwrap();
        assert!(
            seen.problems.contains(&Problem::HeroOnTitle {
                title: "Otto".into()
            }),
            "{:?}",
            seen.problems
        );

        // A first who fills the frame leaves no room beside them.
        cover.framing = Some(Layout::CloseUp.defaults());
        write(&stage, cover.clone());
        let seen = view(&stage.conn, &stage.clip.id, None).unwrap();
        assert!(
            seen.problems.contains(&Problem::NoRoomBeside {
                title: "Wren".into()
            }),
            "{:?}",
            seen.problems
        );
        cover.framing = Some(Layout::Poster.defaults());
        write(&stage, cover.clone());
        let seen = view(&stage.conn, &stage.clip.id, None).unwrap();
        assert!(
            !seen
                .problems
                .iter()
                .any(|problem| matches!(problem, Problem::NoRoomBeside { .. })),
            "a poster's hero only bigger than the frame leaves room"
        );

        // One card twice, or five heroes, is refused.
        let refused = |heroes: Vec<Hero>| {
            let refused = crate::work::update(
                &stage.conn,
                &stage.clip.id,
                WorkPatch {
                    cover: Some(Cover {
                        heroes,
                        ..cover.clone()
                    }),
                    ..WorkPatch::default()
                },
            );
            match refused {
                Err(crate::error::Error::Refused(r)) => r.code,
                other => panic!("{other:?}"),
            }
        };
        let hero = |card: &str| Hero {
            card: card.into(),
            references: true,
            spot: None,
        };
        assert_eq!(
            refused(vec![hero(&stage.hero), hero(&otto.id), hero(&stage.hero)]),
            "cover.heroTwice"
        );
        let many: Vec<Hero> = ["A", "B", "C", "D", "E"]
            .into_iter()
            .map(|title| {
                hero(&fixtures::card(&stage.conn, &stage.profile_id, "character", title).id)
            })
            .collect();
        assert_eq!(refused(many), "cover.tooManyHeroes");
    }

    /// A check of the prompt reads the prompt as it is copied out (v0.135).
    #[test]
    fn the_cover_prompt_is_read_by_an_action_as_it_is_copied() {
        let stage = stage();
        write(&stage, cover_of(&stage));
        let read = crate::assistant::prompt::for_work(
            &stage.conn,
            &stage.clip.id,
            "Check:\n\n{cover_prompt}",
            Default::default(),
        )
        .unwrap();
        let seen = view(&stage.conn, &stage.clip.id, None).unwrap();
        assert!(
            read.contains("PICTURE:\nFRAME: a wide 16:9 cover."),
            "{read}"
        );
        assert!(read.contains(seen.prompts.picture.trim()), "{read}");
        assert!(read.contains("NEGATIVE:\n"), "{read}");
        // Studio ships the action that reads it.
        let config = crate::profile::config_for(&stage.conn, &stage.profile_id).unwrap();
        assert!(config.prompts.iter().any(
            |prompt| prompt.key == "cover-check" && prompt.template.contains("{cover_prompt}")
        ));
    }

    /// A brick of the owner's, of `type_key`, with `contract`.
    fn contracted(
        stage: &Stage,
        type_key: &str,
        name: &str,
        description: &str,
        contract: crate::style_brick::Contract,
    ) -> String {
        crate::actions::style::create(
            &stage.conn,
            crate::style_brick::NewStyleBrick {
                type_key: type_key.into(),
                name: name.into(),
                description: Some(description.into()),
                contract: Some(contract),
                ..Default::default()
            },
        )
        .unwrap()
        .id
    }

    fn tags(list: &[&str]) -> Vec<String> {
        list.iter().map(|tag| (*tag).to_owned()).collect()
    }

    /// One rule for every chosen layer (v0.134): a pose that needs the hero
    /// to the waist is left out of a head-and-shoulders picture and said with
    /// the crop that lets it in; a grade that cannot stand a monochrome style
    /// is left out and the style named; the choice stays in the cover.
    #[test]
    fn a_layer_the_picture_cannot_take_is_left_out_said_and_kept() {
        let stage = stage();
        let pose = contracted(
            &stage,
            "pose",
            "Arms crossed",
            "POSE: arms crossed, weight on one leg.",
            crate::style_brick::Contract {
                needs: tags(&["subject:person", "crop:min:waist"]),
                ..Default::default()
            },
        );
        let noir = contracted(
            &stage,
            "image-style",
            "Ink noir",
            "STYLE: black ink noir, no colour at all.",
            crate::style_brick::Contract {
                provides: tags(&["color:mono"]),
                ..Default::default()
            },
        );
        let neon = contracted(
            &stage,
            "image-style",
            "Neon grade",
            "neon teal and magenta grade.",
            crate::style_brick::Contract {
                provides: tags(&["color:vivid"]),
                conflicts: tags(&["color:mono"]),
                ..Default::default()
            },
        );
        // A grade is a brick of the grading type; Studio's types are made
        // by the profile, so a grading type is borrowed here from an
        // image style moved into it by its key.
        stage
            .conn
            .execute(
                "UPDATE style_brick SET type_key = 'grading' WHERE id = ?1",
                [&neon],
            )
            .unwrap();
        let mut cover = cover_of(&stage);
        cover.framing = Some(crate::cover::Framing {
            crop: crate::cover::framing::Crop::Bust,
            ..Layout::Masthead.defaults()
        });
        cover.bricks.style = Some(noir.clone());
        cover.bricks.pose = Some(pose.clone());
        cover.bricks.grading = Some(neon.clone());
        write(&stage, cover.clone());

        let seen = view(&stage.conn, &stage.clip.id, None).unwrap();
        let picture = &seen.prompts.picture;
        assert!(picture.contains("STYLE: black ink noir"), "{picture}");
        assert!(!picture.contains("arms crossed"), "{picture}");
        assert!(!picture.contains("neon teal"), "{picture}");
        assert!(
            picture.contains("COLOUR: a monochrome picture; hot pink (#FF2E63) is its only colour"),
            "the accent over a monochrome style is selective colour: {picture}"
        );
        assert!(seen.problems.contains(&Problem::ContractUnmet {
            place: "pose".into(),
            id: pose.clone(),
            name: "Arms crossed".into(),
            need: "crop:min:waist".into(),
            fix: ContractFix::Crop {
                crop: crate::cover::framing::Crop::Waist
            },
        }));
        assert!(seen.problems.contains(&Problem::ContractConflict {
            place: "grading".into(),
            id: neon.clone(),
            name: "Neon grade".into(),
            tag: "color:mono".into(),
            by: Some("style".into()),
            fix: ContractFix::Remove {
                place: "style".into(),
                id: noir.clone(),
            },
        }));
        let stored = crate::work::get(&stage.conn, &stage.clip.id)
            .unwrap()
            .unwrap()
            .cover;
        assert_eq!(
            stored.bricks.pose.as_deref(),
            Some(pose.as_str()),
            "the choice stays"
        );

        // The fix the window offers lets it in.
        cover.framing = Some(crate::cover::Framing {
            crop: crate::cover::framing::Crop::Waist,
            ..Layout::Masthead.defaults()
        });
        write(&stage, cover);
        let seen = view(&stage.conn, &stage.clip.id, None).unwrap();
        assert!(
            seen.prompts.picture.contains("POSE: arms crossed"),
            "{}",
            seen.prompts.picture
        );
    }

    /// A frame's loop is built of the movements its picture can take: one
    /// that moves the camera stays out of a frame whose camera holds still,
    /// one of a person out of a frame of a thing.
    #[test]
    fn a_loop_is_built_of_the_movements_the_frame_can_take() {
        let stage = stage();
        let rain = contracted(
            &stage,
            "motion-atmosphere",
            "Rain",
            "MOTION: steady rain falls straight down; the rest of the frame stays still.",
            crate::style_brick::Contract::default(),
        );
        let push = contracted(
            &stage,
            "motion-camera",
            "Push",
            "MOTION: a slow push-in.",
            crate::style_brick::Contract {
                provides: tags(&["camera:moving"]),
                conflicts: tags(&["camera:static"]),
                ..Default::default()
            },
        );
        let blink = contracted(
            &stage,
            "motion-subject",
            "Blink2",
            "MOTION: the subject blinks.",
            crate::style_brick::Contract {
                needs: tags(&["subject:person"]),
                ..Default::default()
            },
        );
        let push_id = push.clone();
        let audio = fixtures::work(&stage.conn, &stage.profile_id, "audio", "Rain — audio");
        let mut cover = cover_of(&stage);
        cover.heroes.clear();
        crate::work::update(
            &stage.conn,
            &audio.id,
            WorkPatch {
                cover: Some(cover),
                frame: Some(crate::work::frame::Frame {
                    motion_bricks: vec![rain, push, blink],
                    ..Default::default()
                }),
                ..WorkPatch::default()
            },
        )
        .unwrap();

        let frame = frame_view(&stage.conn, &audio.id).unwrap();
        let looped = &frame.prompts.loop_;
        assert!(
            looped.starts_with("LOOP (6 s): steady rain falls straight down"),
            "{looped}"
        );
        assert!(
            !looped.contains("push-in") && !looped.contains("blinks"),
            "{looped}"
        );
        assert!(frame.problems.contains(&Problem::ContractConflict {
            place: "motion".into(),
            id: push_id,
            name: "Push".into(),
            tag: "camera:static".into(),
            by: None,
            fix: ContractFix::MovingCamera,
        }));
        assert!(frame.problems.iter().any(|problem| matches!(
            problem,
            Problem::ContractUnmet { name, fix: ContractFix::Subject { subject: Subject::Person }, .. }
                if name == "Blink2"
        )));
    }

    /// The frame of an audio release is its cover without the words: the
    /// same hero and style, the details of frames, no title, no dressing.
    #[test]
    fn a_frame_is_built_from_the_cover_without_its_words() {
        let stage = stage();
        let audio = fixtures::work(
            &stage.conn,
            &stage.profile_id,
            "audio",
            "Northern Light — audio",
        );
        crate::work::update(
            &stage.conn,
            &audio.id,
            WorkPatch {
                cover: Some(cover_of(&stage)),
                ..WorkPatch::default()
            },
        )
        .unwrap();

        let frame = frame_view(&stage.conn, &audio.id).unwrap();
        assert!(frame.from_cover, "a frame nobody wrote is built");
        let still = &frame.prompts.still;
        assert!(still.starts_with("FRAME: a wide 16:9 video frame that stays on screen"));
        assert!(still.contains("HERO: a small woman with a red scarf"));
        assert!(still.contains("DETAIL: a small black cat hides somewhere."));
        assert!(!still.contains("TITLE"), "{still}");
        assert!(!still.contains("barcode"), "no dressing: {still}");
        assert!(frame.prompts.loop_.starts_with("LOOP (6 s)"));
        assert!(frame.scheme.is_some());
    }

    /// A scene's own bricks lie over the clip's style, and its movements
    /// make the shot's loop - as long as the shot (v0.134).
    #[test]
    fn a_scene_takes_its_own_layers_and_movements() {
        let stage = stage();
        write(&stage, cover_of(&stage));
        let pose = contracted(
            &stage,
            "pose",
            "Looking back",
            "she looks back over her shoulder",
            crate::style_brick::Contract {
                needs: tags(&["subject:person"]),
                ..Default::default()
            },
        );
        let rain = contracted(
            &stage,
            "motion-atmosphere",
            "Rain on the pier",
            "MOTION: rain falls on the boards; nothing else moves.",
            crate::style_brick::Contract::default(),
        );
        let scene = crate::actions::scene::create(
            &stage.conn,
            crate::scene::NewScene {
                work_id: stage.clip.id.clone(),
                starts_at: Some(2.0),
                ends_at: Some(10.0),
                blocks: json!({ "still": "the end of the pier at dusk" })
                    .as_object()
                    .cloned(),
                bricks: Some(Bricks {
                    pose: Some(pose),
                    ..Bricks::default()
                }),
                motion_bricks: Some(vec![rain]),
                ..Default::default()
            },
        )
        .unwrap();
        crate::scene_note::attach(&stage.conn, &scene.id, &stage.hero).unwrap();
        crate::scene::update(
            &stage.conn,
            &scene.id,
            crate::scene::ScenePatch {
                framing: Some(Some(Layout::CloseUp.defaults())),
                ..Default::default()
            },
        )
        .unwrap();

        let built = scene_view(&stage.conn, &scene.id).unwrap();
        let still = built.still.unwrap();
        assert!(
            still.contains("STYLE: neo-traditional tattoo flash"),
            "the clip's style: {still}"
        );
        assert!(
            still.contains("POSE: she looks back over her shoulder"),
            "{still}"
        );
        assert_eq!(
            built
                .loop_
                .as_deref()
                .map(|text| text.starts_with("LOOP (8 s): rain falls on the boards")),
            Some(true),
            "{:?}",
            built.loop_
        );

        // A movement of another form is refused at the door.
        let refused = crate::actions::scene::update(
            &stage.conn,
            &scene.id,
            crate::scene::ScenePatch {
                motion_bricks: Some(vec![cover_of(&stage).bricks.style.unwrap()]),
                ..Default::default()
            },
        );
        assert!(
            matches!(refused, Err(crate::error::Error::Refused(ref r)) if r.code == "cover.notAMovement"),
            "{refused:?}"
        );
    }

    /// A scene with a built frame is written around its picture block, in
    /// the clip's style, with the scene's characters as its heroes.
    #[test]
    fn a_scene_is_built_around_its_picture_block() {
        let stage = stage();
        write(&stage, cover_of(&stage));
        let scene = crate::scene::create(
            &stage.conn,
            &stage.profile_id,
            crate::scene::NewScene {
                work_id: stage.clip.id.clone(),
                blocks: json!({ "still": "a brass spyglass on a windowsill" })
                    .as_object()
                    .cloned(),
                ..Default::default()
            },
        )
        .unwrap();
        let before = scene_view(&stage.conn, &scene.id).unwrap();
        assert_eq!(before.still, None, "no built frame until one is picked");
        assert_eq!(before.block.as_deref(), Some("still"));

        crate::scene_note::attach(&stage.conn, &scene.id, &stage.hero).unwrap();
        crate::scene::update(
            &stage.conn,
            &scene.id,
            crate::scene::ScenePatch {
                framing: Some(Some(Layout::CloseUp.defaults())),
                ..Default::default()
            },
        )
        .unwrap();

        let built = scene_view(&stage.conn, &scene.id).unwrap();
        let still = built.still.unwrap();
        assert!(
            still.contains("SCENE: a brass spyglass on a windowsill."),
            "{still}"
        );
        assert!(
            still.contains("HERO: a small woman with a red scarf."),
            "{still}"
        );
        assert!(
            still.contains("STYLE: neo-traditional tattoo flash"),
            "the clip's style"
        );
        assert!(
            still.contains("DETAIL: a leaf falls into a tin box."),
            "a detail of scenes"
        );
        assert!(
            !still.contains("cat hides"),
            "a detail of covers and frames only"
        );
        assert!(
            !still.contains("BACKGROUND"),
            "a scene keeps its own surroundings"
        );
        assert!(built.negative.unwrap().contains("no tattoos on her."));
    }

    /// A scene says what it is of (v0.174, FR-07 7.2): one that names a
    /// character and is of a thing draws no hero, its disc is its own, and
    /// a ground of its own bricks is taken flat when it says so. Saying
    /// nothing, it is as it was: a person by its cast, the cover's disc.
    #[test]
    fn a_scene_stages_its_own_subject_disc_and_ground() {
        let stage = stage();
        write(&stage, cover_of(&stage));
        let scene = crate::scene::create(
            &stage.conn,
            &stage.profile_id,
            crate::scene::NewScene {
                work_id: stage.clip.id.clone(),
                blocks: json!({ "still": "a brass spyglass on a windowsill" })
                    .as_object()
                    .cloned(),
                framing: Some(Layout::CloseUp.defaults()),
                bricks: Some(Bricks {
                    background: Some(Background::Brick(set_brick(
                        &stage.conn,
                        &stage.profile_id,
                        "bg-ink",
                    ))),
                    ..Bricks::default()
                }),
                ..Default::default()
            },
        )
        .unwrap();
        crate::scene_note::attach(&stage.conn, &scene.id, &stage.hero).unwrap();

        let by_cast = scene_view(&stage.conn, &scene.id).unwrap();
        assert_eq!(by_cast.cast_subject, Subject::Person);
        assert_eq!(by_cast.subject, Subject::Person);
        let still = by_cast.still.unwrap();
        assert!(still.contains("HERO: a small woman"), "{still}");
        assert!(!still.contains("flat circle"), "the cover has no disc");

        crate::scene::update(
            &stage.conn,
            &scene.id,
            crate::scene::ScenePatch {
                staging: Some(crate::scene::SceneStaging {
                    subject: Some(Subject::Object),
                    disc: Some(true),
                    ground: Some(super::super::Ground::Flat),
                }),
                ..Default::default()
            },
        )
        .unwrap();
        let own = scene_view(&stage.conn, &scene.id).unwrap();
        assert_eq!(own.subject, Subject::Object);
        assert_eq!(
            own.cast_subject,
            Subject::Person,
            "still what its cast says"
        );
        let still = own.still.unwrap();
        assert!(!still.contains("HERO:"), "a picture of a thing: {still}");
        assert!(!still.contains("the hero"), "{still}");
        assert!(
            still.contains(
                "A large flat circle in hot pink (#FF2E63) sits behind the main subject."
            ),
            "its own disc: {still}"
        );
        assert!(
            still.contains("BACKGROUND: "),
            "its own ground, flat, is said as written: {still}"
        );
        assert!(
            !own.negative.unwrap().contains("no tattoos on her."),
            "a hero not drawn brings no bans of hers"
        );
    }

    /// A short cut from the clip letters the song's title, not "the song -
    /// clip": the title is read up the chain to what never goes out itself.
    #[test]
    fn a_short_cut_from_the_clip_letters_the_songs_title() {
        let stage = stage();
        let short = fixtures::work(
            &stage.conn,
            &stage.profile_id,
            "short",
            "Northern Light · short 1",
        );
        crate::link::create(
            &stage.conn,
            &stage.profile_id,
            crate::link::NewLink {
                work_id: short.id.clone(),
                source_id: stage.clip.id.clone(),
                role: None,
                source_version_id: None,
            },
        )
        .unwrap();
        let view = view(&stage.conn, &short.id, None).unwrap();
        assert_eq!(view.source_title, "Northern Light");
        assert_eq!(view.format, "9:16");
    }

    #[test]
    fn a_colour_is_named_by_its_first_words() {
        assert_eq!(colour_name("Lime - the left eye of the mark."), "Lime");
        assert_eq!(colour_name("Paper. The ground of the print."), "Paper");
        assert_eq!(colour_name("Hot pink"), "Hot pink");
        assert_eq!(colour_name("Ink black, the second paint"), "Ink black");
    }

    /// A short's cover takes its door's title rules (v0.255): the title in
    /// the middle band, in front of a hero it now shares rows with, broken
    /// into lines; what the door cuts off is said and drawn.
    #[test]
    fn a_shorts_cover_sets_its_title_as_its_door_says() {
        let stage = stage();
        let short = fixtures::work(&stage.conn, &stage.profile_id, "short", "Northern Light");
        crate::work::update(
            &stage.conn,
            &short.id,
            WorkPatch {
                cover: Some(Cover {
                    scene: "a keeper climbs the lighthouse stairs".into(),
                    heroes: vec![Hero {
                        card: stage.hero.clone(),
                        references: false,
                        spot: None,
                    }],
                    framing: Some(Layout::EmblemRight.defaults()),
                    ..Cover::default()
                }),
                ..WorkPatch::default()
            },
        )
        .unwrap();

        let seen = view(&stage.conn, &short.id, None).unwrap();
        assert_eq!(seen.format, "9:16");
        assert_eq!(seen.title_rules.band, Some(TitleBand::Middle));
        assert_eq!(seen.title_rules.lines, Some(3));
        let picture = &seen.prompts.picture;
        assert!(
            picture.contains(
                "set as a wide line across the middle of the frame, in front of the hero"
            ),
            "{picture}"
        );
        assert!(
            picture.contains("Break a long title into up to 3 lines"),
            "{picture}"
        );
        assert!(!picture.contains("SAFE AREA"), "{picture}");
        assert!(seen.scheme.as_ref().unwrap().cut.is_empty());

        // The door says what the feed cuts off: said, and drawn.
        let mut config = crate::profile::config_for(&stage.conn, &stage.profile_id).unwrap();
        let door = &mut config
            .work_kinds
            .iter_mut()
            .find(|kind| kind.key == "short")
            .unwrap()
            .release_kinds[0];
        door.cover_title = Some(CoverTitle {
            cut: crate::profile::config::Cut {
                top: 15,
                bottom: 20,
                ..Default::default()
            },
            ..door.cover_title.unwrap_or_default()
        });
        crate::profile::update_config(&stage.conn, &stage.profile_id, &config).unwrap();
        let seen = view(&stage.conn, &short.id, None).unwrap();
        assert!(
            seen.prompts
                .picture
                .contains("the top 15% and the bottom 20% of the frame are cut off"),
            "{}",
            seen.prompts.picture
        );
        assert_eq!(seen.scheme.unwrap().cut.len(), 2);

        // The clip's 16:9 cover is untouched: its doors say nothing.
        let clip = view(&stage.conn, &stage.clip.id, None).unwrap();
        assert_eq!(clip.title_rules.band, Some(TitleBand::Frame));
        assert!(!clip.prompts.picture.contains("SAFE AREA"));
    }
}
