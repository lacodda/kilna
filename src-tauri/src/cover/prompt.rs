//! A picture's prompt, written from what is chosen.
//!
//! Pure: everything the workspace holds - the bricks' descriptions, the
//! hero's, the channel's details, bans and captions - arrives resolved in
//! [`Ingredients`] (see [`super::read`]), so the sentences can be tested on
//! their own and the same function writes the prompt of a cover, of the
//! frame a track plays under, and of a scene of a clip.

use serde::Serialize;

use super::framing::{Framing, Rect, Said, Shape, Spot, Subject};
use super::{Cover, Ground, MarkPlace};
use crate::profile::config::{CoverTitle, Cut, TitleAlign};
use crate::style_set::{self, SlotValues};

/// What a prompt is written for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// A publication's cover: the only picture with words on it.
    Cover,
    /// The still a track plays under, built from its cover without the words.
    Frame,
    /// A scene of a clip.
    Scene,
}

impl Target {
    pub fn lettering(self) -> bool {
        self == Target::Cover
    }

    /// The word a signature detail names the pictures it belongs in by
    /// (`canon::fact::DETAIL_PLACES`).
    pub fn place(self) -> &'static str {
        match self {
            Target::Cover => "cover",
            Target::Frame => "frame",
            Target::Scene => "scene",
        }
    }
}

/// What a prompt needs from beyond the cover, read from the workspace.
#[derive(Debug, Clone, Default)]
pub struct Ingredients {
    /// How the place the cover goes out to sets its title (v0.255), settled
    /// for the cover's shape. A frame or a scene carries no title and keeps
    /// none of it.
    pub title_rules: CoverTitle,
    /// The descriptions of the chosen bricks, slots not yet filled.
    pub style: Option<String>,
    pub typography: Option<String>,
    /// How the title's letters are worked over the lettering (v0.256).
    pub treatment: Option<String>,
    pub dressing: Option<String>,
    pub background: Option<String>,
    /// What the background is called, for a picture that takes it as its
    /// palette rather than as a flat ground.
    pub background_name: Option<String>,
    /// The background's colour: what the ink is chosen against.
    pub background_colour: Option<String>,
    /// What the picture is of - what its frame places.
    pub subject: Subject,
    /// Words of the picture's own that belong to what it shows: a frame's
    /// "own words for the still", said with the scene rather than after
    /// everything else.
    pub scene_words: Option<String>,
    /// The heroes, the first first (v0.254): the first stands where the
    /// frame says, the others where their places do.
    pub heroes: Vec<HeroText>,
    /// The signature details that are on for this picture, their cards'
    /// descriptions written in.
    pub details: Vec<String>,
    /// The chosen variant of the mark, when it is to be drawn.
    pub mark: Option<MarkText>,
    /// What must not appear: the channel's bans for pictures, and the hero's.
    pub bans: Vec<String>,
    /// The captions the channel's card gives a cover.
    pub channel_slots: SlotValues,
    /// The layers above the style that the contracts let in, each with its
    /// place and its description (v0.134).
    pub layers: Vec<(String, String)>,
    /// A kept brick makes the picture monochrome (`color:mono`): an accent is
    /// then the one colour in it - selective colour - rather than a colour
    /// among others.
    pub mono: bool,
    /// The title as lettered; empty for none.
    pub title: String,
}

/// The hero, as a generator is told about them.
#[derive(Debug, Clone, Default)]
pub struct HeroText {
    /// The card's description for a generator. Absent until it is written:
    /// a model does not know who a name is, so then the hero is not said.
    pub description: Option<String>,
    /// Reference pictures go with the prompt.
    pub references: bool,
    /// Where it stands, for a hero after the first.
    pub spot: Option<Spot>,
}

/// What the heroes after the first are called, in their order: the frame's
/// sentences say "the hero" of the first alone.
const FIGURES: [&str; 3] = ["SECOND FIGURE", "THIRD FIGURE", "FOURTH FIGURE"];

/// The heroes' lines (v0.254). One hero is said as it was before there could
/// be more; with more, each after the first by its place, and one sentence
/// says whose likeness the pictures handed over are, in the order the
/// figures are named. A hero with no description is not said.
fn hero_lines(heroes: &[HeroText]) -> Vec<String> {
    const STYLE: &str = "render everything in the chosen style.";
    let said: Vec<(usize, &HeroText, &str)> = heroes
        .iter()
        .enumerate()
        .filter_map(|(at, hero)| Some((at, hero, hero.description.as_deref()?)))
        .collect();
    let handed: Vec<usize> = said
        .iter()
        .filter(|(_, hero, _)| hero.references)
        .map(|(at, _, _)| *at)
        .collect();
    let label = |at: usize| {
        FIGURES
            .get(at.saturating_sub(1))
            .copied()
            .unwrap_or("FIGURE")
    };
    let name = |at: usize| match at {
        0 => "the hero".to_owned(),
        _ => format!("the {}", label(at).to_lowercase()),
    };
    let mut lines: Vec<String> = said
        .iter()
        .map(|(at, hero, description)| {
            if *at == 0 {
                return format!("HERO: {}", sentence(description));
            }
            let place = hero
                .spot
                .map(|spot| format!(", {}", spot.phrase()))
                .unwrap_or_default();
            format!("{}{place}: {}", label(*at), sentence(description))
        })
        .collect();
    match handed.as_slice() {
        [] => {}
        [one] => {
            let likeness = format!(
                " Use the attached reference pictures of {} only for the likeness; {STYLE}",
                name(*one)
            );
            if let Some(at) = said.iter().position(|(at, _, _)| at == one) {
                lines[at].push_str(&likeness);
            }
        }
        many => {
            let whose: Vec<String> = many.iter().map(|at| name(*at)).collect();
            lines.push(format!(
                "REFERENCES: the attached reference pictures are of {}, in that order: use each only for that figure's likeness; {STYLE}",
                join_and(&whose)
            ));
        }
    }
    lines
}

/// Words joined as a sentence lists them: "a, b and c".
fn join_and(words: &[String]) -> String {
    match words {
        [] => String::new(),
        [one] => one.clone(),
        [head @ .., last] => format!("{} and {last}", head.join(", ")),
    }
}

/// The variant of the mark the generator is asked to draw.
#[derive(Debug, Clone, Default)]
pub struct MarkText {
    pub prompt: String,
    /// A file of it goes with the prompt as a reference.
    pub has_file: bool,
}

/// The blocks of a picture's prompt, each pasted into its own box.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(rename = "CoverPrompts")]
pub struct Prompts {
    /// What to draw.
    pub picture: String,
    /// What to keep out.
    pub negative: String,
    /// The title as a second prompt, an edit of the finished picture -
    /// present when the lettering goes apart.
    pub typography: Option<String>,
}

/// The sentence the picture closes with when its words come in a second
/// prompt.
const NO_TEXT_YET: &str =
    "No text, letters or numbers in this picture, except what the scene itself asks for.";

/// The sentence a picture with no words at all closes with.
const NO_TEXT: &str = "No text, letters or numbers in this picture.";

/// What closes a style that speaks of figures and space: how the picture is
/// drawn, never what is in it or how large.
const STYLE_IS_THE_HAND: &str = "The style is only how the picture is drawn; the framing and the scene decide who and what is in it, how large and where.";

/// Write the prompt of `cover` for `target`, in `shape`.
pub fn build(cover: &Cover, target: Target, shape: Shape, parts: &Ingredients) -> Prompts {
    // A cover written by hand is its words, and nothing is added to them.
    if target == Target::Cover && !cover.is_built() {
        return Prompts {
            picture: cover.picture.trim().to_owned(),
            negative: cover.negative.trim().to_owned(),
            typography: Some(cover.typography.trim().to_owned()).filter(|text| !text.is_empty()),
        };
    }

    let values = slot_values(cover, parts);
    let fill = |text: &str| style_set::fill(text, &values);
    let lettering = target.lettering();

    let mut picture: Vec<String> = vec![match target {
        Target::Cover => shape.sentence("cover"),
        Target::Frame => format!(
            "{} No title, no text, no logos.",
            shape.sentence("video frame that stays on screen for the whole track")
        ),
        Target::Scene => format!("{} No title, no text.", shape.sentence("video frame")),
    }];
    // Whether this picture carries words, and whether this prompt keeps
    // room for them: a title that goes apart is the second prompt's, and the
    // first says nothing of it unless the cover asks for the room.
    let words = lettering && (!parts.title.trim().is_empty() || parts.dressing.is_some());
    let accent = cover.accent.as_ref().map(super::Swatch::said);
    let accent_line = cover.accent.as_ref().and_then(super::Swatch::accent_line);
    // The place's rules hold for a picture that carries its title.
    let rules = if lettering {
        parts.title_rules
    } else {
        CoverTitle::default()
    };
    let framing = cover.framing.map(|framing| framing.for_title(&rules));
    match &framing {
        Some(framing) => picture.push(framing.paragraph(&Said {
            subject: parts.subject,
            lettering: words,
            room_for_title: words && (!cover.lettering.apart || cover.lettering.reserve),
            accent: accent.as_deref(),
            accent_line: accent_line.as_deref(),
            disc: cover.staging.disc,
            room: Rect::shown(rules.cut),
        })),
        // No frame to say it in: the accent is still the picture's colour.
        None => picture.extend(
            accent_line
                .clone()
                .or_else(|| accent.as_deref().map(accent_sentence)),
        ),
    }
    if !rules.cut.is_none() {
        picture.push(safe_area(rules.cut, parts.subject, words));
    }
    picture.extend(parts.style.as_deref().map(|style| {
        let style = fill(style);
        // A style that says how it draws people and space (v1.8) says it of
        // every picture; this one's sizes and places are the framing's.
        if framing.is_some() && (style.contains("Figures:") || style.contains("Space:")) {
            format!("{} {STYLE_IS_THE_HAND}", style.trim())
        } else {
            style
        }
    }));
    picture.extend(
        parts
            .layers
            .iter()
            .map(|(place, text)| labelled(place, &fill(text))),
    );
    if parts.mono
        && let Some(accent) = accent.as_deref()
    {
        picture.push(format!(
            "COLOUR: a monochrome picture; {accent} is its only colour, in its accents alone."
        ));
    }
    picture.extend(hero_lines(&parts.heroes));
    let shown: Vec<String> = [Some(cover.scene.as_str()), parts.scene_words.as_deref()]
        .into_iter()
        .flatten()
        .map(sentence)
        .filter(|words| !words.is_empty())
        .collect();
    if !shown.is_empty() {
        picture.push(format!("SCENE: {}", shown.join(" ")));
    }
    picture.extend(ground_paragraph(cover.staging.ground, parts, &fill));
    picture.extend(
        parts
            .details
            .iter()
            .map(|detail| format!("DETAIL: {}", sentence(detail))),
    );
    if let Some(mark) = &parts.mark {
        picture.push(mark_line(cover, mark));
    }

    let mut typography = None;
    if lettering {
        let words = lettering_paragraph(cover, framing, parts, &fill);
        let own = cover.typography.trim();
        if cover.lettering.apart {
            picture.push(NO_TEXT_YET.to_owned());
            let edit: Vec<String> = words
                .into_iter()
                .chain(Some(own.to_owned()).filter(|own| !own.is_empty()))
                .collect();
            if !edit.is_empty() {
                typography = Some(format!(
                    "EDIT THE IMAGE: keep the picture exactly as it is. {}",
                    edit.join(" ")
                ));
            }
        } else {
            match words {
                Some(words) => picture.push(words),
                None if own.is_empty() => picture.push(NO_TEXT.to_owned()),
                None => {}
            }
            if !own.is_empty() {
                picture.push(own.to_owned());
            }
        }
    }
    if target == Target::Cover && !cover.picture.trim().is_empty() {
        picture.push(cover.picture.trim().to_owned());
    }

    Prompts {
        picture: plain_quotes(
            &picture
                .into_iter()
                .map(|paragraph| paragraph.trim().to_owned())
                .filter(|paragraph| !paragraph.is_empty())
                .collect::<Vec<_>>()
                .join("\n\n"),
        ),
        negative: plain_quotes(&negative(cover, target, parts)),
        typography: typography.map(|edit| plain_quotes(&edit)),
    }
}

/// A layer's words under its heading: a description that names its own
/// ("LIGHTING: hard window light") as written, any other under the place it
/// fills ("POSE: ...").
fn labelled(place: &str, text: &str) -> String {
    let text = text.trim();
    let named = text.split_once(':').is_some_and(|(head, _)| {
        !head.is_empty()
            && head
                .chars()
                .all(|c| c.is_ascii_uppercase() || c == ' ' || c == '-')
    });
    if named {
        text.to_owned()
    } else {
        format!("{}: {}", place.to_uppercase(), sentence(text))
    }
}

/// A built prompt as a generator is handed it: every quotation mark a plain
/// one (v0.100.2). A generator draws what it reads, and the guillemets or
/// curly quotes around a title - or around a sign a scene names - come out
/// on the picture as part of the words, whoever wrote the part they stand
/// in: the title, a brick, the channel's captions, the cover's own words.
fn plain_quotes(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '«' | '»' | '“' | '”' | '„' | '‟' => '"',
            '‹' | '›' | '‘' | '’' | '‚' | '‛' => '\'',
            other => other,
        })
        .collect()
}

/// The values a slot is filled from: the channel's captions, the cover's own
/// over them, and what the cover itself says - its accent, the ink its
/// background wants, its title.
fn slot_values(cover: &Cover, parts: &Ingredients) -> SlotValues {
    let mut values = parts.channel_slots.clone();
    for (slot, lines) in &cover.lettering.captions {
        let lines: Vec<String> = lines
            .iter()
            .map(|line| line.trim().to_owned())
            .filter(|line| !line.is_empty())
            .collect();
        if !lines.is_empty() {
            values.insert(slot.clone(), lines);
        }
    }
    if let Some(accent) = &cover.accent {
        values.insert("accent".into(), vec![accent.said()]);
    }
    // The title's colour, which a lettering says through its `{ink}`.
    if let Some(ink) = cover
        .lettering
        .colour
        .said(parts.background_colour.as_deref())
    {
        values.insert("ink".into(), vec![ink]);
    }
    if !parts.title.trim().is_empty() {
        values.insert("title".into(), vec![parts.title.trim().to_owned()]);
    }
    values
}

/// The title, the lettering it is drawn in, and the captions around it -
/// or nothing, when the cover has no title, no lettering and no captions.
fn lettering_paragraph(
    cover: &Cover,
    framing: Option<Framing>,
    parts: &Ingredients,
    fill: &dyn Fn(&str) -> String,
) -> Option<String> {
    let mut words: Vec<String> = Vec::new();
    let title = parts.title.trim();
    if !title.is_empty() {
        let script = if title.chars().any(is_cyrillic) {
            ", in Cyrillic letters"
        } else {
            ""
        };
        let setting = framing
            .map(|framing| {
                format!(
                    ", {}",
                    framing.place.setting(
                        framing.column,
                        parts.subject,
                        framing.depth_for(parts.subject),
                        parts.title_rules.align,
                    )
                )
            })
            .unwrap_or_default();
        // The colour is said once: by the lettering or its treatment,
        // where one has a place for it, else here.
        let inked = [parts.typography.as_deref(), parts.treatment.as_deref()]
            .into_iter()
            .flatten()
            .any(|text| style_set::slots(text).iter().any(|slot| slot == "ink"));
        let colour = if inked {
            String::new()
        } else {
            cover
                .lettering
                .colour
                .said(parts.background_colour.as_deref())
                .map(|colour| format!(", in {colour}"))
                .unwrap_or_default()
        };
        words.push(format!(
            "TITLE: the words \"{title}\", spelled exactly{script}{colour}{setting}."
        ));
        words.extend(title_rules_sentence(&parts.title_rules));
    }
    if let Some(typography) = parts.typography.as_deref() {
        words.push(fill(typography));
    }
    // The treatment after the face it works: "TYPOGRAPHY: tall capitals.
    // TITLE TREATMENT: cut from worn metal…" (v0.256).
    if let Some(treatment) = parts.treatment.as_deref() {
        words.push(fill(treatment));
    }
    if let Some(dressing) = parts.dressing.as_deref() {
        words.push(fill(dressing));
    }
    if words.is_empty() {
        return None;
    }
    words.push("No other text.".to_owned());
    Some(
        words
            .into_iter()
            .filter(|word| !word.trim().is_empty())
            .collect::<Vec<_>>()
            .join(" "),
    )
}

/// How the place the cover goes out to has its title set (v0.255): how many
/// lines a long one takes, how its lines run, its smallest letters.
fn title_rules_sentence(rules: &CoverTitle) -> Option<String> {
    let mut out: Vec<String> = Vec::new();
    match rules.lines {
        Some(1) => out.push("Keep the title on one line.".to_owned()),
        Some(lines) => out.push(format!(
            "Break a long title into up to {lines} lines rather than setting it smaller."
        )),
        None => {}
    }
    if let Some(align) = rules.align {
        out.push(
            match align {
                TitleAlign::Left => "Align its lines to the left.",
                TitleAlign::Centre => "Centre its lines.",
                TitleAlign::Right => "Align its lines to the right.",
            }
            .to_owned(),
        );
    }
    if let Some(smallest) = rules.smallest {
        out.push(format!(
            "No letter smaller than {smallest}% of the frame's height."
        ));
    }
    (!out.is_empty()).then(|| out.join(" "))
}

/// What the place the cover goes out to cuts off or covers (v0.255), and
/// what must stay out of it.
fn safe_area(cut: Cut, subject: Subject, words: bool) -> String {
    let sides: Vec<String> = [
        ("top", cut.top),
        ("bottom", cut.bottom),
        ("left", cut.left),
        ("right", cut.right),
    ]
    .into_iter()
    .filter(|(_, percent)| *percent > 0)
    .map(|(side, percent)| format!("the {side} {percent}%"))
    .collect();
    let verb = if sides.len() == 1 { "is" } else { "are" };
    let mut kept: Vec<String> = Vec::new();
    if words {
        kept.push("the title".to_owned());
    }
    match subject {
        Subject::Person => kept.push("the hero's face".to_owned()),
        Subject::Object => kept.push("the main subject".to_owned()),
        Subject::None => {}
    }
    kept.push("anything else that must be read".to_owned());
    format!(
        "SAFE AREA: where this cover is shown, {} of the frame {verb} cut off or covered. Keep {} inside the rest.",
        join_and(&sides),
        join_and(&kept)
    )
}

/// The accent of a picture that has no frame to say it in.
fn accent_sentence(accent: &str) -> String {
    format!("Accent colour: {accent}, used for highlights, light edges and key accents.")
}

/// The background, as the cover takes it: the whole ground, as its
/// description says - "perfectly flat, no scenery" - or the picture's colours
/// and mood, with the scene keeping the place it describes. Until v0.115
/// every background was the first, and a scene on a street was told, two
/// lines later, to have no scenery.
fn ground_paragraph(
    ground: Ground,
    parts: &Ingredients,
    fill: &dyn Fn(&str) -> String,
) -> Option<String> {
    match ground {
        Ground::Flat => parts.background.as_deref().map(fill),
        Ground::Palette => {
            let said = match (
                parts.background_name.as_deref().map(str::trim),
                parts.background_colour.as_deref().map(str::trim),
            ) {
                (Some(name), Some(colour)) if !name.is_empty() => format!("{name} ({colour})"),
                (Some(name), None) if !name.is_empty() => name.to_owned(),
                (_, Some(colour)) => colour.to_owned(),
                _ => return None,
            };
            Some(format!(
                "PALETTE: {said} sets the picture's main colours and mood; the scene keeps its own setting."
            ))
        }
    }
}

fn mark_line(cover: &Cover, mark: &MarkText) -> String {
    let place = match cover.mark.place {
        MarkPlace::Hidden => "hidden somewhere in the picture, small".to_owned(),
        _ => format!("small, in the {} corner", cover.mark.corner.phrase()),
    };
    let mut line = format!(
        "CHANNEL MARK: {}, {place}.",
        mark.prompt.trim().trim_end_matches('.')
    );
    if mark.has_file {
        line.push_str(" Match the attached mark file exactly in shape.");
    }
    line
}

/// What to keep out: what every picture of the target keeps out, the bans,
/// and the person's own words.
fn negative(cover: &Cover, target: Target, parts: &Ingredients) -> String {
    let mut out: Vec<String> = Vec::new();
    out.push(match target {
        Target::Cover => {
            let mut base = "No watermark, no signature, no frame or border.".to_owned();
            let words = !parts.title.trim().is_empty() || parts.dressing.is_some();
            if cover.lettering.apart || !words {
                base.push_str(" No text, letters or numbers.");
            } else if parts.dressing.is_some() {
                base.push_str(" No readable text except the title and the captions asked for.");
            } else {
                base.push_str(" No readable text except the title.");
            }
            base
        }
        Target::Frame => {
            "No text, no title, no logos, no watermark, no frame or border.".to_owned()
        }
        Target::Scene => "No text, no title, no watermark, no frame or border.".to_owned(),
    });
    out.extend(parts.bans.iter().map(|ban| sentence(ban)));
    if !cover.avoid.trim().is_empty() {
        out.push(sentence(&cover.avoid));
    }
    if target == Target::Cover && !cover.negative.trim().is_empty() {
        out.push(cover.negative.trim().to_owned());
    }
    out.join(" ")
}

/// A piece of text as a sentence: trimmed, ending in a full stop unless it
/// ends in a mark of its own.
fn sentence(text: &str) -> String {
    let text = text.trim();
    if text.is_empty() || text.ends_with(['.', '!', '?', '»', '"', ')']) {
        text.to_owned()
    } else {
        format!("{text}.")
    }
}

fn is_cyrillic(c: char) -> bool {
    matches!(c, '\u{0400}'..='\u{04FF}' | '\u{0500}'..='\u{052F}')
}

#[cfg(test)]
mod tests {
    use super::super::framing::{Corner, Layout, Place};
    use super::super::{Bricks, Hero, Lettering, MarkChoice, MarkWay, Swatch};
    use super::*;

    fn wide() -> Shape {
        Shape::parse("16:9").unwrap()
    }

    fn built() -> Cover {
        Cover {
            framing: Some(Layout::EmblemRight.defaults()),
            scene: "a lighthouse keeper polishes the lamp".into(),
            ..Cover::default()
        }
    }

    fn parts() -> Ingredients {
        Ingredients {
            title: "Northern Light".into(),
            ..Ingredients::default()
        }
    }

    #[test]
    fn a_cover_written_by_hand_is_its_words_exactly() {
        let cover = Cover {
            picture: "  a lantern on dark water ".into(),
            negative: "no people".into(),
            typography: String::new(),
            ..Cover::default()
        };
        let prompts = build(&cover, Target::Cover, wide(), &parts());
        assert_eq!(prompts.picture, "a lantern on dark water");
        assert_eq!(prompts.negative, "no people");
        assert_eq!(prompts.typography, None);

        let lettered = Cover {
            typography: "the title in white".into(),
            ..cover
        };
        assert_eq!(
            build(&lettered, Target::Cover, wide(), &parts()).typography,
            Some("the title in white".into())
        );
    }

    /// The details of the channel do not reach a cover written by hand: it
    /// keeps the prompt it was written with.
    #[test]
    fn nothing_is_added_to_a_cover_written_by_hand() {
        let cover = Cover {
            picture: "a lantern".into(),
            ..Cover::default()
        };
        let with_details = Ingredients {
            details: vec!["a hidden cat".into()],
            bans: vec!["no skulls".into()],
            ..parts()
        };
        let prompts = build(&cover, Target::Cover, wide(), &with_details);
        assert_eq!(prompts.picture, "a lantern");
        assert_eq!(prompts.negative, "");
    }

    #[test]
    fn a_built_cover_says_its_frame_placement_scene_and_title_in_order() {
        let prompts = build(&built(), Target::Cover, wide(), &parts());
        let picture = &prompts.picture;
        let order = [
            "FRAME: a wide 16:9 cover.",
            "FRAMING: place the main subject in the right third of the frame, vertically centred.",
            "One compact group:",
            "SCENE: a lighthouse keeper polishes the lamp.",
            "TITLE: the words \"Northern Light\", spelled exactly, set as a tall left-aligned block",
            "No other text.",
        ];
        let mut from = 0;
        for part in order {
            let at = picture[from..]
                .find(part)
                .unwrap_or_else(|| panic!("`{part}` after {from} in:\n{picture}"));
            from += at + part.len();
        }
        assert!(
            !picture.contains("in Cyrillic"),
            "a Latin title says no script"
        );
        assert_eq!(
            prompts.typography, None,
            "the title is inside the picture by default"
        );
    }

    /// A style's own habits of size and place give way to the framing, and a
    /// style that has none is said as it is written.
    #[test]
    fn a_style_that_speaks_of_space_gives_way_to_the_framing() {
        let said = |style: &str, cover: &Cover| {
            let parts = Ingredients {
                style: Some(style.into()),
                ..parts()
            };
            build(cover, Target::Cover, wide(), &parts).picture
        };
        let spacious = "STYLE: a park poster. Figures: tiny silhouettes. Space: flat layers.";
        let picture = said(spacious, &built());
        assert!(
            picture.contains(&format!("{spacious} {STYLE_IS_THE_HAND}")),
            "{picture}"
        );
        assert!(!said("STYLE: a park poster.", &built()).contains(STYLE_IS_THE_HAND));
    }

    /// A generator draws the marks it is handed: guillemets around a title
    /// come out on the cover beside the letters. Every part of a built prompt
    /// reaches it in plain quotes, whoever wrote the part; a cover written
    /// by hand stays the words it was written in.
    #[test]
    fn a_built_prompt_quotes_in_plain_marks_whoever_wrote_the_part() {
        let cover = Cover {
            scene: "a sign over the door reads «Открыто»".into(),
            negative: "no „curly“ marks".into(),
            ..built()
        };
        let quoted = Ingredients {
            title: "Старый маяк".into(),
            typography: Some("letters like the “gothic” ones on a tomb".into()),
            bans: vec!["no «text» on the walls".into()],
            ..parts()
        };
        let prompts = build(&cover, Target::Cover, wide(), &quoted);
        for text in [&prompts.picture, &prompts.negative] {
            assert!(
                !text.contains(['«', '»', '“', '”', '„']),
                "a typographic quote reached the generator: {text}"
            );
        }
        assert!(prompts.picture.contains("TITLE: the words \"Старый маяк\""));
        assert!(prompts.picture.contains("reads \"Открыто\""));
        assert!(prompts.picture.contains("the \"gothic\" ones"));
        assert!(prompts.negative.contains("no \"text\" on the walls"));
        assert!(prompts.negative.contains("no \"curly\" marks"));

        let apart = Cover {
            lettering: Lettering {
                apart: true,
                ..Lettering::default()
            },
            typography: "in «stencil»".into(),
            ..cover
        };
        let edit = build(&apart, Target::Cover, wide(), &quoted)
            .typography
            .expect("a second prompt");
        assert!(edit.contains("\"Старый маяк\"") && edit.ends_with("in \"stencil\""));

        let by_hand = Cover {
            picture: "a sign reads «Открыто»".into(),
            ..Cover::default()
        };
        assert_eq!(
            build(&by_hand, Target::Cover, wide(), &quoted).picture,
            "a sign reads «Открыто»",
            "a cover written by hand is its words exactly"
        );
    }

    #[test]
    fn a_cyrillic_title_is_said_to_be_one() {
        let cyrillic = Ingredients {
            title: "Северный свет".into(),
            ..parts()
        };
        let prompts = build(&built(), Target::Cover, wide(), &cyrillic);
        assert!(
            prompts
                .picture
                .contains("\"Северный свет\", spelled exactly, in Cyrillic letters")
        );
    }

    #[test]
    fn the_title_apart_is_a_second_prompt_and_the_picture_stays_clean() {
        let cover = Cover {
            lettering: Lettering {
                apart: true,
                ..Lettering::default()
            },
            typography: "tight letter spacing".into(),
            ..built()
        };
        let prompts = build(&cover, Target::Cover, wide(), &parts());
        assert!(!prompts.picture.contains("TITLE:"));
        assert!(
            prompts.picture.ends_with(NO_TEXT_YET),
            "{}",
            prompts.picture
        );
        let edit = prompts.typography.expect("a second prompt");
        assert!(edit.starts_with("EDIT THE IMAGE: keep the picture exactly as it is."));
        assert!(edit.contains("\"Northern Light\""));
        assert!(
            edit.ends_with("tight letter spacing"),
            "own words close it: {edit}"
        );
        assert!(prompts.negative.contains("No text, letters or numbers."));
    }

    #[test]
    fn a_cover_with_no_title_and_no_captions_asks_for_no_text() {
        let untitled = Ingredients {
            title: String::new(),
            ..parts()
        };
        let prompts = build(&built(), Target::Cover, wide(), &untitled);
        assert!(prompts.picture.ends_with(NO_TEXT), "{}", prompts.picture);
        assert!(!prompts.picture.contains("TITLE:"));
    }

    /// The bricks fill their slots from the cover: the accent it chose, the
    /// ink its background wants, its own captions over the channel's.
    #[test]
    fn slots_are_filled_from_the_cover_before_the_channel() {
        let cover = Cover {
            accent: Some(Swatch {
                name: "hot pink".into(),
                color: "#FF2E63".into(),
                ..Swatch::default()
            }),
            lettering: Lettering {
                captions: [("brand".to_owned(), vec!["OWN".to_owned()])].into(),
                ..Lettering::default()
            },
            bricks: Bricks {
                typography: Some("t".into()),
                dressing: Some("d".into()),
                ..Bricks::default()
            },
            ..built()
        };
        let with_bricks = Ingredients {
            typography: Some(
                "TYPOGRAPHY: brush letters[, in {ink}][ with a {accent} echo].".into(),
            ),
            dressing: Some("Add a line[ \"{brand}\"][ and \"{motto}\"].".into()),
            background_colour: Some("#0E0D10".into()),
            channel_slots: [
                ("brand".to_owned(), vec!["CHANNEL".to_owned()]),
                ("motto".to_owned(), vec!["keep going".to_owned()]),
            ]
            .into(),
            ..parts()
        };
        let picture = build(&cover, Target::Cover, wide(), &with_bricks).picture;
        assert!(
            picture.contains("brush letters, in off-white with a hot pink (#FF2E63) echo."),
            "{picture}"
        );
        assert!(
            picture.contains("Add a line \"OWN\" and \"keep going\"."),
            "{picture}"
        );
        assert!(picture.contains("Accent colour: hot pink (#FF2E63)"));
        assert!(!picture.contains("circle"), "{picture}");
    }

    /// An accent of the dictionary says what it is made of and where it
    /// stops (v0.207) - in a frame and without one - while its words name
    /// the colours it holds; changed since, the plain sentence comes back.
    #[test]
    fn an_accent_in_its_own_words_is_said_while_they_name_its_colour() {
        let riso = Swatch {
            name: "risograph pink".into(),
            color: "#FF48B0".into(),
            material: Some(
                "tactile fluorescent risograph pink pigment (#ff48b0), applied strictly to small details".into(),
            ),
            ..Swatch::default()
        };
        let own = "ACCENT: tactile fluorescent risograph pink pigment (#ff48b0), applied strictly to small details";
        for framed in [built(), Cover::default()] {
            let cover = Cover {
                accent: Some(riso.clone()),
                ..framed
            };
            let picture = build(&cover, Target::Cover, wide(), &parts()).picture;
            assert!(picture.contains(own), "{picture}");
            assert!(!picture.contains("Accent colour:"), "said once: {picture}");
        }

        let recoloured = Cover {
            accent: Some(Swatch {
                color: "#00A0E0".into(),
                ..riso.clone()
            }),
            ..built()
        };
        let picture = build(&recoloured, Target::Cover, wide(), &parts()).picture;
        assert!(!picture.contains("ACCENT:"), "{picture}");
        assert!(picture.contains("Accent colour: risograph pink (#00A0E0)"));

        let gradient = Swatch {
            name: "dusk".into(),
            color: "#FA8072".into(),
            stops: vec!["#FA8072".into(), "#7A5CFF".into()],
            material: Some("a soft glow from #FA8072 into #7A5CFF, kept to the rims".into()),
        };
        assert!(gradient.accent_line().is_some());
        let half = Swatch {
            material: Some("a soft glow of #FA8072, kept to the rims".into()),
            ..gradient
        };
        assert_eq!(
            half.accent_line(),
            None,
            "every stop is named or none is said"
        );
    }

    #[test]
    fn without_an_accent_its_phrases_drop_out() {
        let picture = build(&built(), Target::Cover, wide(), &parts()).picture;
        assert!(!picture.contains("circle"), "{picture}");
        assert!(!picture.contains("{accent}"));
    }

    #[test]
    fn a_hero_without_a_description_is_not_named() {
        let cover = Cover {
            heroes: vec![Hero {
                card: "c".into(),
                references: true,
                spot: None,
            }],
            ..built()
        };
        let undescribed = Ingredients {
            heroes: vec![HeroText {
                description: None,
                references: true,
                spot: None,
            }],
            ..parts()
        };
        assert!(
            !build(&cover, Target::Cover, wide(), &undescribed)
                .picture
                .contains("HERO:")
        );

        let described = Ingredients {
            heroes: vec![HeroText {
                description: Some("a grey cat with one green eye".into()),
                references: true,
                spot: None,
            }],
            ..parts()
        };
        let picture = build(&cover, Target::Cover, wide(), &described).picture;
        assert!(
            picture.contains("HERO: a grey cat with one green eye. Use the attached reference")
        );
    }

    fn figure(description: &str, references: bool, spot: Option<Spot>) -> HeroText {
        HeroText {
            description: Some(description.into()),
            references,
            spot,
        }
    }

    /// Heroes after the first are said by their place, and one sentence says
    /// whose likeness the pictures are, in the order the figures are named
    /// (v0.254).
    #[test]
    fn heroes_after_the_first_are_said_by_their_place() {
        use super::super::framing::{Column, Row, Scale};
        let left = Spot {
            column: Column::Left,
            row: Row::Bottom,
            scale: Scale::Far,
        };
        let two = Ingredients {
            heroes: vec![
                figure("a grey cat with one green eye", true, None),
                figure("an old fisherman in a yellow coat", true, Some(left)),
            ],
            ..parts()
        };
        let picture = build(&built(), Target::Cover, wide(), &two).picture;
        assert!(
            picture.contains("HERO: a grey cat with one green eye.\n"),
            "{picture}"
        );
        assert!(
            picture.contains(
                "SECOND FIGURE, in the left third of the frame, anchored to the bottom edge, small, far behind the hero: an old fisherman in a yellow coat."
            ),
            "{picture}"
        );
        assert!(
            picture.contains(
                "REFERENCES: the attached reference pictures are of the hero and the second figure, in that order"
            ),
            "{picture}"
        );
        assert!(
            !picture.contains("Use the attached reference pictures of the hero only"),
            "the likeness is said once: {picture}"
        );

        // Only the second hands its pictures over: its own line says so.
        let second = Ingredients {
            heroes: vec![
                figure("a grey cat with one green eye", false, None),
                figure("an old fisherman in a yellow coat", true, Some(left)),
            ],
            ..parts()
        };
        let picture = build(&built(), Target::Cover, wide(), &second).picture;
        assert!(
            picture.contains(
                "yellow coat. Use the attached reference pictures of the second figure only for the likeness;"
            ),
            "{picture}"
        );
        assert!(!picture.contains("REFERENCES:"), "{picture}");

        // One with no description is not said, and the next keeps its label.
        let unsaid = Ingredients {
            heroes: vec![
                figure("a grey cat with one green eye", false, None),
                HeroText::default(),
                figure("a girl with a kite", false, None),
            ],
            ..parts()
        };
        let picture = build(&built(), Target::Cover, wide(), &unsaid).picture;
        assert!(
            picture.contains("THIRD FIGURE: a girl with a kite."),
            "{picture}"
        );
        assert!(!picture.contains("SECOND FIGURE"), "{picture}");
    }

    #[test]
    fn a_drawn_mark_is_asked_for_where_it_goes() {
        let cover = Cover {
            mark: MarkChoice {
                variant: Some("m".into()),
                place: MarkPlace::Corner,
                corner: Corner::TopLeft,
                way: MarkWay::Drawn,
            },
            ..built()
        };
        let with_mark = Ingredients {
            mark: Some(MarkText {
                prompt: "a cat head with a crossed-out eye.".into(),
                has_file: true,
            }),
            ..parts()
        };
        let picture = build(&cover, Target::Cover, wide(), &with_mark).picture;
        assert!(
            picture.contains("CHANNEL MARK: a cat head with a crossed-out eye, small, in the upper left corner. Match the attached mark file exactly in shape."),
            "{picture}"
        );
    }

    #[test]
    fn bans_and_own_words_close_the_negative() {
        let cover = Cover {
            negative: "no blood".into(),
            ..built()
        };
        let banned = Ingredients {
            bans: vec!["no skulls".into(), "No crowns.".into()],
            ..parts()
        };
        let negative = build(&cover, Target::Cover, wide(), &banned).negative;
        assert!(negative.starts_with("No watermark"));
        assert!(
            negative.ends_with("no skulls. No crowns. no blood"),
            "{negative}"
        );
    }

    /// What the idea keeps out is the scene's own: it follows the channel's
    /// bans in every picture drawn from the scene - the still a track plays
    /// under included - and the person's own words still come last.
    #[test]
    fn what_the_scene_keeps_out_follows_the_bans() {
        let cover = Cover {
            avoid: "gallows, blood on the snow".into(),
            negative: "no blood".into(),
            ..built()
        };
        let banned = Ingredients {
            bans: vec!["no skulls".into()],
            ..parts()
        };
        let negative = build(&cover, Target::Cover, wide(), &banned).negative;
        assert!(
            negative.ends_with("no skulls. gallows, blood on the snow. no blood"),
            "{negative}"
        );
        let frame = build(&cover, Target::Frame, wide(), &banned).negative;
        assert!(
            frame.ends_with("no skulls. gallows, blood on the snow."),
            "{frame}"
        );
    }

    /// A frame and a scene carry no words: no title, no part of the frame
    /// kept for one, no lettering - and none of the cover's own words, which
    /// were written for a picture with a title on it.
    #[test]
    fn a_frame_and_a_scene_carry_no_words() {
        let cover = Cover {
            framing: Some(Framing {
                place: Place::Left,
                ..Layout::Split.defaults()
            }),
            picture: "the title in gold".into(),
            negative: "no gold".into(),
            ..built()
        };
        for target in [Target::Frame, Target::Scene] {
            let prompts = build(&cover, target, wide(), &parts());
            assert!(!prompts.picture.contains("TITLE"), "{target:?}");
            assert!(!prompts.picture.contains("title goes there"), "{target:?}");
            assert!(!prompts.picture.contains("vertical title"), "{target:?}");
            assert!(!prompts.picture.contains("in gold"), "{target:?}");
            assert!(!prompts.negative.contains("no gold"), "{target:?}");
            assert_eq!(prompts.typography, None);
            assert!(
                prompts
                    .picture
                    .starts_with("FRAME: a wide 16:9 video frame")
            );
        }
    }

    use super::super::framing::Framing;

    /// A title that goes apart is the second prompt's: the first keeps no
    /// part of the frame for it unless the cover asks for the room.
    #[test]
    fn a_title_apart_reserves_nothing_unless_asked() {
        let mut cover = built();
        cover.lettering.apart = true;
        let apart = build(&cover, Target::Cover, wide(), &parts());
        assert!(
            !apart.picture.contains("title"),
            "the first prompt speaks of a title: {}",
            apart.picture
        );
        assert!(apart.typography.unwrap().contains("TITLE: the words"));

        cover.lettering.reserve = true;
        let reserved = build(&cover, Target::Cover, wide(), &parts()).picture;
        assert!(
            reserved.contains("Keep the left 40% of the frame"),
            "{reserved}"
        );
    }

    /// The lettering is said as its brick says it, and nothing is added
    /// about matching the picture.
    #[test]
    fn nothing_is_added_to_a_lettering() {
        let with_lettering = Ingredients {
            typography: Some("TYPOGRAPHY: thin grotesque capitals.".into()),
            ..parts()
        };
        let picture = build(&built(), Target::Cover, wide(), &with_lettering).picture;
        assert!(picture.contains("TYPOGRAPHY: thin grotesque capitals. No other text."));
        assert!(!picture.contains("matches the picture"), "{picture}");
    }

    /// A background is the picture's palette unless the cover takes it as a
    /// flat ground: only then is "no scenery" said beside a scene.
    #[test]
    fn a_background_is_a_palette_unless_taken_flat() {
        let with_ground = Ingredients {
            background: Some("BACKGROUND: perfectly flat solid ink black, no scenery.".into()),
            background_name: Some("Ink black".into()),
            background_colour: Some("#0E0D10".into()),
            ..parts()
        };
        let mut cover = built();
        let palette = build(&cover, Target::Cover, wide(), &with_ground).picture;
        assert!(!palette.contains("no scenery"), "{palette}");
        assert!(palette.contains("PALETTE: Ink black (#0E0D10) sets"));

        cover.staging.ground = Ground::Flat;
        let flat = build(&cover, Target::Cover, wide(), &with_ground).picture;
        assert!(flat.contains("BACKGROUND: perfectly flat solid ink black, no scenery."));
        assert!(!flat.contains("PALETTE"));
    }

    /// A treatment works the letters the lettering draws (v0.256): said after
    /// it, in the picture or in the title's own prompt when it goes apart;
    /// its `{ink}` says the colour as a lettering's does, so the title's
    /// sentence does not say it again; with no title it has no letters.
    #[test]
    fn a_treatment_follows_the_lettering_wherever_the_title_is_said() {
        let treated = Ingredients {
            typography: Some("TYPOGRAPHY: thin grotesque capitals.".into()),
            treatment: Some("TITLE TREATMENT: cut from worn metal[, lit in {ink}].".into()),
            background_colour: Some("#0E0D10".into()),
            ..parts()
        };
        let mut cover = built();
        let picture = build(&cover, Target::Cover, wide(), &treated).picture;
        assert!(
            picture.contains(
                "TYPOGRAPHY: thin grotesque capitals. TITLE TREATMENT: cut from worn metal, lit in off-white."
            ),
            "{picture}"
        );
        assert!(picture.contains("spelled exactly, set as"), "{picture}");

        cover.lettering.apart = true;
        let prompts = build(&cover, Target::Cover, wide(), &treated);
        assert!(
            !prompts.picture.contains("TITLE TREATMENT"),
            "{}",
            prompts.picture
        );
        let typography = prompts.typography.unwrap();
        assert!(
            typography.contains("TITLE TREATMENT: cut from worn metal, lit in off-white."),
            "{typography}"
        );

        // A frame carries no title, and so no treatment.
        let frame = build(&built(), Target::Frame, wide(), &treated).picture;
        assert!(!frame.contains("TITLE TREATMENT"), "{frame}");
    }

    /// The title's colour is said once (v0.173): through the lettering's
    /// `{ink}` where it has one, else in the title's sentence - against the
    /// ground for contrast, from the picture for harmony, or as chosen.
    #[test]
    fn the_titles_colour_is_said_once() {
        use super::super::TitleColour;
        let inked = Ingredients {
            typography: Some("TYPOGRAPHY: brush letters[, in {ink}].".into()),
            background_colour: Some("#0E0D10".into()),
            ..parts()
        };
        let plain = Ingredients {
            typography: Some("TYPOGRAPHY: thin grotesque capitals.".into()),
            background_colour: Some("#EFEBE3".into()),
            ..parts()
        };
        let mut cover = built();

        // Contrast, as before v0.173: off-white on a dark ground.
        let picture = build(&cover, Target::Cover, wide(), &inked).picture;
        assert!(
            picture.contains("brush letters, in off-white."),
            "{picture}"
        );
        assert!(picture.contains("spelled exactly, set as"), "{picture}");
        let picture = build(&cover, Target::Cover, wide(), &plain).picture;
        assert!(
            picture.contains("spelled exactly, in black, set as"),
            "{picture}"
        );
        // No ground, no contrast to say.
        let picture = build(&cover, Target::Cover, wide(), &parts()).picture;
        assert!(picture.contains("spelled exactly, set as"), "{picture}");

        cover.lettering.colour = TitleColour::Harmonious;
        let picture = build(&cover, Target::Cover, wide(), &plain).picture;
        assert!(
            picture.contains("in colours taken from the picture's own palette, set as"),
            "{picture}"
        );

        cover.lettering.colour = TitleColour::Colour(Swatch {
            name: "gold".into(),
            color: "#D4AF37".into(),
            ..Swatch::default()
        });
        let picture = build(&cover, Target::Cover, wide(), &inked).picture;
        assert!(
            picture.contains("brush letters, in gold (#D4AF37)."),
            "{picture}"
        );
        assert_eq!(picture.matches("#D4AF37").count(), 1, "{picture}");

        // Apart, the second prompt says it.
        cover.lettering.apart = true;
        let edit = build(&cover, Target::Cover, wide(), &plain)
            .typography
            .unwrap();
        assert!(edit.contains("in gold (#D4AF37), set as"), "{edit}");
    }

    /// A title stands against the subject at its depth: in front, beside,
    /// or behind - and behind nobody it stands beside the scene.
    #[test]
    fn the_title_stands_at_its_depth() {
        use super::super::framing::Depth;
        let person = Ingredients {
            subject: Subject::Person,
            ..parts()
        };
        let mut cover = built();
        cover.framing = Some(Framing {
            place: Place::Bottom,
            depth: Depth::Back,
            ..Layout::Centre.defaults()
        });
        let picture = build(&cover, Target::Cover, wide(), &person).picture;
        assert!(
            picture.contains("set huge across the full width of the bottom of the frame, behind the hero, who overlaps"),
            "{picture}"
        );
        assert!(picture.contains("Where they meet, the hero stands in front of the title"));

        cover.framing = cover.framing.map(|framing| Framing {
            depth: Depth::Front,
            ..framing
        });
        let picture = build(&cover, Target::Cover, wide(), &person).picture;
        assert!(
            picture.contains("in front of the hero, slightly overlapping"),
            "{picture}"
        );

        let nobody = Ingredients {
            subject: Subject::None,
            ..parts()
        };
        cover.framing = cover.framing.map(|framing| Framing {
            depth: Depth::Back,
            ..framing
        });
        let picture = build(&cover, Target::Cover, wide(), &nobody).picture;
        assert!(!picture.contains("behind"), "{picture}");
    }

    /// A ground of the cover's own colour is said as a brick's would be: the
    /// palette by default, the whole flat ground when taken so.
    #[test]
    fn a_ground_of_its_own_colour_is_said_like_a_bricks() {
        let own = Swatch {
            name: "deep teal".into(),
            color: "#0F4C5C".into(),
            ..Swatch::default()
        };
        let with_ground = Ingredients {
            background: Some(super::super::Background::flat(&own)),
            background_name: Some(own.name.clone()),
            background_colour: Some(own.color.clone()),
            ..parts()
        };
        let mut cover = built();
        cover.bricks.background = Some(super::super::Background::Colour(own.clone()));
        let palette = build(&cover, Target::Cover, wide(), &with_ground).picture;
        assert!(
            palette.contains("PALETTE: deep teal (#0F4C5C) sets the picture's main colours"),
            "{palette}"
        );
        cover.staging.ground = Ground::Flat;
        let flat = build(&cover, Target::Cover, wide(), &with_ground).picture;
        assert!(
            flat.contains("BACKGROUND: perfectly flat solid deep teal (#0F4C5C), no scenery."),
            "{flat}"
        );
    }

    /// A frame's own words are words about what it shows, and are said with
    /// the scene.
    #[test]
    fn a_frames_own_words_are_said_with_the_scene() {
        let with_words = Ingredients {
            scene_words: Some("rain on the lamp glass".into()),
            mark: Some(MarkText {
                prompt: "a cat's head".into(),
                has_file: false,
            }),
            ..parts()
        };
        let picture = build(&built(), Target::Frame, wide(), &with_words).picture;
        assert!(
            picture
                .contains("SCENE: a lighthouse keeper polishes the lamp. rain on the lamp glass."),
            "{picture}"
        );
        assert!(
            picture.find("rain on the lamp glass").unwrap() < picture.find("CHANNEL MARK").unwrap()
        );
    }
}
