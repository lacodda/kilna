//! The frame a picture is built in: where its subject stands, how big, how
//! much of it shows, and where the title goes.
//!
//! The subject is a person, an object, or nobody (v0.115, [`Subject`]): a
//! frame says "the hero" only of a person, and of a picture with no subject
//! it places nothing and frames the scene. Until then every sentence said
//! "the hero" - its head, its chest, its eyes - whatever the picture showed,
//! and a cover of an empty street was told where to put the hero's face.
//!
//! A frame is geometry and nothing else: where, how big, how much shows. The
//! sentences that told every picture to be an emblem of interlocked symbolic
//! objects with splatters around it went with v0.115 - what is in the
//! picture is the scene's to say, and how it is drawn is the style's.
//!
//! Built into the code rather than kept as bricks (the owner's decision of
//! 2026-09-27: "the composition is built in and not edited"). Eight layouts,
//! a position on a three by three grid, six steps of size, five ways to frame
//! the hero, thirteen places for the title and three depths it stands at
//! against the subject (v0.173). Each of them says its sentence of
//! the prompt AND draws its part of the scheme from the same numbers - the
//! zone a title is kept to is one rectangle that both the blocks of the scheme
//! and the "keep the left 40%" of the prompt are written from - so the scheme
//! cannot show a picture the prompt does not ask for (ADR 0049). The window
//! draws the shapes it is sent and computes none of them.

use serde::{Deserialize, Serialize};

use crate::profile::config::{CoverTitle, Cut, TitleAlign, TitleBand};

/// The built frame of a picture: a layout and the six settings it starts
/// from, each of which can then be moved on its own.
///
/// Read through [`Stored`]: a frame written before v0.173 named "behind",
/// "overlap" and "corner" as places of the title, which are a place and a
/// depth now, and had no depth at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ts_rs::TS)]
#[serde(try_from = "Stored")]
pub struct Framing {
    pub layout: Layout,
    /// Which third of the frame the hero stands in, left to right.
    pub column: Column,
    /// How the hero sits in the frame, top to bottom.
    pub row: Row,
    pub size: Size,
    /// How much of the hero shows.
    pub crop: Crop,
    /// Where the title goes. Read only where a picture carries words: a
    /// frame under a track and a scene of a clip carry none.
    pub place: Place,
    /// Whether the title stands in front of the subject, beside it, or
    /// behind it (v0.173). Read with the place, and only where there is a
    /// subject to stand behind: see [`Framing::depth_for`].
    pub depth: Depth,
}

/// A frame as it is stored, in any shape it was ever written in.
#[derive(Deserialize)]
struct Stored {
    layout: Layout,
    column: Column,
    row: Row,
    size: Size,
    crop: Crop,
    place: String,
    #[serde(default)]
    depth: Option<Depth>,
}

impl TryFrom<Stored> for Framing {
    type Error = String;

    fn try_from(stored: Stored) -> Result<Self, Self::Error> {
        let (place, implied) = Place::read(&stored.place)
            .ok_or_else(|| format!("unknown place `{}`", stored.place))?;
        Ok(Framing {
            layout: stored.layout,
            column: stored.column,
            row: stored.row,
            size: stored.size,
            crop: stored.crop,
            place,
            depth: stored.depth.unwrap_or(implied),
        })
    }
}

/// What a picture is of, which is what a frame places.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "CoverSubject")]
pub enum Subject {
    /// A person, or a creature drawn as one: the hero.
    Person,
    /// A thing: the main subject, with no head, chest or eyes to speak of.
    #[default]
    Object,
    /// Nobody and nothing in particular: the scene itself.
    None,
}

impl Subject {
    pub const ALL: [Subject; 3] = [Subject::Person, Subject::Object, Subject::None];

    /// What the frame's sentences call the subject. A picture with none has
    /// no word for it: its sentences are written apart.
    fn noun(self) -> &'static str {
        match self {
            Subject::Person => "the hero",
            Subject::Object | Subject::None => "the main subject",
        }
    }
}

/// The eight layouts. Picking one sets the five settings to its own; each can
/// then be moved, and the layout still says how the objects are composed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "CoverLayout")]
pub enum Layout {
    /// An emblem in the right third, the title on the left.
    EmblemRight,
    /// An emblem in the left third, the title on the right.
    EmblemLeft,
    /// An emblem in the middle, the whole height of the frame.
    Centre,
    /// A loud full-bleed poster, the hero bigger than the frame.
    Poster,
    /// A magazine cover: the title behind the hero's head.
    Masthead,
    /// The face, or the key object, fills the frame.
    CloseUp,
    /// A small lonely figure in a vast space.
    Figure,
    /// The hero in one half, a vertical title in the other.
    Split,
}

impl Layout {
    pub const ALL: [Layout; 8] = [
        Layout::EmblemRight,
        Layout::EmblemLeft,
        Layout::Centre,
        Layout::Poster,
        Layout::Masthead,
        Layout::CloseUp,
        Layout::Figure,
        Layout::Split,
    ];

    /// The frame a layout starts from.
    pub fn defaults(self) -> Framing {
        let (column, row, size, crop, place, depth) = match self {
            Layout::EmblemRight => (
                Column::Right,
                Row::Middle,
                Size::Emblem,
                Crop::Bust,
                Place::Left,
                Depth::Middle,
            ),
            Layout::EmblemLeft => (
                Column::Left,
                Row::Middle,
                Size::Emblem,
                Crop::Bust,
                Place::Right,
                Depth::Middle,
            ),
            Layout::Centre => (
                Column::Centre,
                Row::Bottom,
                Size::Full,
                Crop::Waist,
                Place::Top,
                Depth::Middle,
            ),
            // The head over the top line, as a poster has it.
            Layout::Poster => (
                Column::Centre,
                Row::Bottom,
                Size::Over,
                Crop::Bust,
                Place::Poster,
                Depth::Back,
            ),
            // A masthead: the title across the top, behind the head.
            Layout::Masthead => (
                Column::Centre,
                Row::Bottom,
                Size::Full,
                Crop::Bust,
                Place::Top,
                Depth::Back,
            ),
            Layout::CloseUp => (
                Column::Centre,
                Row::Middle,
                Size::Macro,
                Crop::Head,
                Place::BottomLeft,
                Depth::Middle,
            ),
            Layout::Figure => (
                Column::Centre,
                Row::Bottom,
                Size::Small,
                Crop::Full,
                Place::Top,
                Depth::Middle,
            ),
            Layout::Split => (
                Column::Left,
                Row::Bottom,
                Size::Full,
                Crop::Waist,
                Place::Vertical,
                Depth::Middle,
            ),
        };
        Framing {
            layout: self,
            column,
            row,
            size,
            crop,
            place,
            depth,
        }
    }

    /// How the frame is composed: its geometry, and nothing about what is in
    /// it. `open` is what a split frame's other half is left to.
    fn composition(self, subject: Subject, lettering: bool) -> String {
        let n = subject.noun();
        let other_half = if lettering {
            "is left to a huge vertical title"
        } else {
            "stays open"
        };
        if subject == Subject::None {
            return match self {
                Layout::EmblemRight | Layout::EmblemLeft | Layout::Centre => {
                    "One compact composition: the elements of the scene are grouped together; nothing floats separately.".to_owned()
                }
                Layout::Poster => {
                    "A dense full-bleed composition that runs to the frame edges.".to_owned()
                }
                Layout::Masthead => {
                    "A magazine-cover layout: the scene is centred and fills the frame.".to_owned()
                }
                Layout::CloseUp => {
                    "An extreme close-up of a part of the scene, cropped by the frame edges.".to_owned()
                }
                Layout::Figure => "A vast, open view with a lot of empty space.".to_owned(),
                Layout::Split => format!(
                    "A split frame: the scene fills one half of the frame; the other half {other_half}."
                ),
            };
        }
        match self {
            Layout::EmblemRight | Layout::EmblemLeft | Layout::Centre => format!(
                "One compact group: {n} and what surrounds it overlap and frame each other; nothing floats separately."
            ),
            Layout::Poster => format!(
                "A dense full-bleed poster: {n} dominates the frame, and what surrounds it overlaps the frame edges."
            ),
            Layout::Masthead => {
                format!("A magazine-cover layout: {n} stands in front, large and centred.")
            }
            Layout::CloseUp => {
                format!("An extreme close-up: {n} fills the frame and is cropped by its edges.")
            }
            Layout::Figure => {
                format!("A vast space: {n} is small in it, surrounded by a lot of background.")
            }
            Layout::Split => format!(
                "A split frame: {n} fills one half of the frame; the other half {other_half}."
            ),
        }
    }
}

/// Which third of the frame the hero stands in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "CoverColumn")]
pub enum Column {
    Left,
    Centre,
    Right,
}

impl Column {
    pub const ALL: [Column; 3] = [Column::Left, Column::Centre, Column::Right];

    /// Where the middle of the hero stands, as a share of the width.
    fn centre(self) -> f64 {
        match self {
            Column::Left => 0.26,
            Column::Centre => 0.5,
            Column::Right => 0.74,
        }
    }

    fn phrase(self) -> &'static str {
        match self {
            Column::Left => "in the left third of the frame",
            Column::Centre => "in the centre of the frame",
            Column::Right => "in the right third of the frame",
        }
    }
}

/// How the hero sits in the frame, top to bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "CoverRow")]
pub enum Row {
    Top,
    Middle,
    Bottom,
}

impl Row {
    pub const ALL: [Row; 3] = [Row::Top, Row::Middle, Row::Bottom];

    fn phrase(self) -> &'static str {
        match self {
            Row::Top => "near the top",
            Row::Middle => "vertically centred",
            Row::Bottom => "anchored to the bottom edge",
        }
    }
}

/// Where a hero after the first stands (v0.254, ADR 0149): a third, a row,
/// and how big against the first. The first stands where the frame says, and
/// every sentence of the frame that says "the hero" is of the first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ts_rs::TS)]
#[ts(rename = "CoverSpot")]
pub struct Spot {
    pub column: Column,
    pub row: Row,
    pub scale: Scale,
}

impl Spot {
    /// The place a hero is given where none is said, on the first's row: a
    /// third the frame leaves open that no one stands in, a step behind;
    /// with none left, far behind the first in its own third; with that
    /// taken too, far behind whoever stands in an open third. Never a third
    /// the frame keeps for its title: the v0.254 live run saw a fourth hero
    /// put there once the open thirds were full.
    pub fn free(first: Column, row: Row, open: &[Column], taken: &[Spot]) -> Self {
        let spot = |column: Column, scale: Scale| Self { column, row, scale };
        let empty = |column: Column| !taken.iter().any(|one| one.column == column);
        let far = |column: Column| {
            taken
                .iter()
                .any(|one| one.column == column && one.scale == Scale::Far)
        };
        if let Some(column) = open.iter().copied().find(|one| empty(*one)) {
            return spot(column, Scale::Smaller);
        }
        if empty(first) {
            return spot(first, Scale::Far);
        }
        let column = open.iter().copied().find(|one| !far(*one)).unwrap_or(first);
        spot(column, Scale::Far)
    }

    /// Where it is, as the prompt says it: "in the left third of the frame,
    /// near the top, small, far behind the hero".
    pub fn phrase(self) -> String {
        format!(
            "{}, {}, {}",
            self.column.phrase(),
            self.row.phrase(),
            self.scale.phrase()
        )
    }

    /// Its box beside the first's, in the scheme's units: as tall as the
    /// first's by its scale, as wide as the first's shape at that height.
    fn rect(self, first: Rect, width: f64, height: f64) -> Rect {
        let tall = first.h * self.scale.share();
        let wide = first.w * self.scale.share();
        let x = width * self.column.centre() - wide / 2.0;
        let y = match self.row {
            Row::Top => height * 0.06,
            Row::Middle => (height - tall) / 2.0,
            Row::Bottom => height - tall,
        };
        Rect::new(round(x), round(y), round(wide), round(tall))
    }
}

/// How big a hero after the first is, against the first: in the order
/// they are painted back to front, the farthest last.
#[derive(
    Debug,
    Clone,
    Copy,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    ts_rs::TS,
)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "CoverScale")]
pub enum Scale {
    /// As big: two who stand together.
    Same,
    /// A little smaller, a step behind.
    #[default]
    Smaller,
    /// Small, far behind: one seen across the scene.
    Far,
}

impl Scale {
    pub const ALL: [Scale; 3] = [Scale::Same, Scale::Smaller, Scale::Far];

    /// Its height against the first's.
    fn share(self) -> f64 {
        match self {
            Scale::Same => 1.0,
            Scale::Smaller => 0.78,
            Scale::Far => 0.45,
        }
    }

    fn phrase(self) -> &'static str {
        match self {
            Scale::Same => "as large as the hero",
            Scale::Smaller => "a little smaller than the hero, a step behind",
            Scale::Far => "small, far behind the hero",
        }
    }
}

/// How big the hero is, as a share of the frame's height.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "CoverSize")]
pub enum Size {
    Small,
    Emblem,
    Large,
    Full,
    /// Bigger than the frame: cropped by its edges.
    Over,
    /// The face or the key object fills the frame.
    Macro,
}

impl Size {
    pub const ALL: [Size; 6] = [
        Size::Small,
        Size::Emblem,
        Size::Large,
        Size::Full,
        Size::Over,
        Size::Macro,
    ];

    /// The hero's height as a share of the frame's.
    pub fn share(self) -> f64 {
        match self {
            Size::Small => 0.36,
            Size::Emblem => 0.58,
            Size::Large => 0.8,
            Size::Full => 1.0,
            Size::Over => 1.25,
            Size::Macro => 1.9,
        }
    }

    /// The sentence. Every size but the last names its share as a percent,
    /// which is what the test holds the scheme's subject to.
    fn sentence(self, subject: Subject) -> String {
        let percent = percent(self.share());
        let name = subject.noun();
        // The sentence opens with the name.
        let n = format!("T{}", &name[1..]);
        match self {
            Size::Small => format!(
                "{n} is small, about {percent}% of the frame height, with a lot of space around."
            ),
            Size::Emblem => {
                format!("{n} with what surrounds it takes about {percent}% of the frame height.")
            }
            Size::Large => format!("{n} is large, about {percent}% of the frame height."),
            Size::Full => format!(
                "{n} fills {percent}% of the frame height, from the bottom edge almost to the top."
            ),
            Size::Over => format!(
                "{n} is bigger than the frame, about {percent}% of its height, and is cropped by the frame edges."
            ),
            Size::Macro => format!(
                "An extreme close-up: {name} fills the whole frame and is cropped on all sides."
            ),
        }
    }

    /// How much of a scene with no subject the frame takes in.
    fn view(self) -> &'static str {
        match self {
            Size::Small | Size::Emblem => "A wide view of the entire scene.",
            Size::Large | Size::Full => "A medium view of the scene.",
            Size::Over => "A close view of the scene, cropped by the frame edges.",
            Size::Macro => "An extreme close-up of a detail of the scene.",
        }
    }
}

/// How much of the hero shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "CoverCrop")]
pub enum Crop {
    /// Head to feet.
    Full,
    /// From the waist up.
    Waist,
    /// Head and shoulders.
    Bust,
    /// The head alone.
    Head,
    /// The eyes, or the key object.
    Detail,
}

impl Crop {
    pub const ALL: [Crop; 5] = [
        Crop::Full,
        Crop::Waist,
        Crop::Bust,
        Crop::Head,
        Crop::Detail,
    ];

    /// The width of the hero's box against its height.
    fn aspect(self) -> f64 {
        match self {
            Crop::Full => 0.42,
            Crop::Waist => 0.78,
            Crop::Bust => 1.0,
            Crop::Head => 0.82,
            Crop::Detail => 2.0,
        }
    }

    /// How much shows. A person is said by their body; a thing has none, and
    /// is said by how much of it is in the frame. A picture with no subject
    /// has nothing to crop.
    fn sentence(self, subject: Subject) -> &'static str {
        match (subject, self) {
            (Subject::None, _) => "",
            (Subject::Person, Crop::Full) => "Show the hero in full figure, head to feet.",
            (Subject::Person, Crop::Waist) => "Show the hero from the waist up.",
            (Subject::Person, Crop::Bust) => "Show the hero as a head-and-shoulders bust.",
            (Subject::Person, Crop::Head) => "Show only the hero's head, very large.",
            (Subject::Person, Crop::Detail) => "Show only the hero's eyes, extremely close.",
            (Subject::Object, Crop::Full) => "Show the main subject whole.",
            (Subject::Object, Crop::Waist) => "Show most of the main subject.",
            (Subject::Object, Crop::Bust) => "Show the upper part of the main subject.",
            (Subject::Object, Crop::Head) => "Show one part of the main subject, very large.",
            (Subject::Object, Crop::Detail) => {
                "Show only a key detail of the main subject, extremely close."
            }
        }
    }

    /// Where the head is in the hero's box, and how big against the box's
    /// height - where the accent's disc sits behind it.
    fn head(self) -> (f64, f64) {
        match self {
            Crop::Full => (0.085, 0.16),
            Crop::Waist => (0.2, 0.3),
            Crop::Bust => (0.3, 0.36),
            Crop::Head => (0.45, 0.5),
            Crop::Detail => (0.5, 0.4),
        }
    }
}

impl Framing {
    /// Whether the first hero fills the frame (v0.254): the face filling it,
    /// or a detail of it - there is no third left for anyone beside them. A
    /// hero only bigger than the frame, as a poster has it, leaves room.
    pub fn fills_the_frame(&self) -> bool {
        self.size == Size::Macro || self.crop == Crop::Detail
    }

    /// The thirds a hero after the first may be given where none is said
    /// (v0.254), the edges first: not the first's, and not one whose middle
    /// the title's part of the frame keeps free of the subject - a tall block
    /// beside it. A band across the frame, a corner, a title in front or
    /// behind leaves a third open.
    pub fn open_thirds(&self) -> Vec<Column> {
        let zones = self.place.zones(self.column, self.depth);
        let kept = |column: Column| {
            let x = column.centre();
            self.depth == Depth::Middle
                && zones
                    .iter()
                    .any(|zone| zone.h >= 0.5 && zone.x <= x && x <= zone.x + zone.w)
        };
        [Column::Left, Column::Right, Column::Centre]
            .into_iter()
            .filter(|one| *one != self.column && !kept(*one))
            .collect()
    }
}

/// The thirteen places a title can go (v0.173): the nine cells of a three
/// by three grid - a corner holds a small label, an edge a block, the middle
/// a line across - and four ways a title takes the frame as a whole.
///
/// Where a title stands against the subject - in front of it, beside it,
/// behind it - is its [`Depth`], set apart: until v0.173 "behind the head"
/// and "across the chest" were places, and a title could not be at the
/// bottom behind the hero or at the top in front of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "CoverPlace")]
pub enum Place {
    /// Small, in the upper left corner.
    TopLeft,
    Top,
    /// Small, in the upper right corner.
    TopRight,
    Left,
    /// A line across the middle of the frame.
    Centre,
    Right,
    /// Small, in the lower left corner.
    BottomLeft,
    Bottom,
    /// Small, in the lower right corner.
    BottomRight,
    /// A vertical title in the side the hero leaves open.
    Vertical,
    /// Rising across the frame from the lower left corner to the upper right.
    Diagonal,
    /// The letters scattered over the whole frame.
    Chaotic,
    /// Huge across the top and a second line at the bottom.
    Poster,
}

impl Place {
    pub const ALL: [Place; 13] = [
        Place::TopLeft,
        Place::Top,
        Place::TopRight,
        Place::Left,
        Place::Centre,
        Place::Right,
        Place::BottomLeft,
        Place::Bottom,
        Place::BottomRight,
        Place::Vertical,
        Place::Diagonal,
        Place::Chaotic,
        Place::Poster,
    ];

    /// A place as it was ever written, and the depth the old word meant:
    /// "behind" was the top band behind the head, "overlap" the middle in
    /// front of the figure, "corner" the lower left label, and a poster's
    /// top line was always under the head. The words of today mean the
    /// middle depth when nothing says otherwise.
    pub fn read(word: &str) -> Option<(Place, Depth)> {
        let word = word.trim();
        let legacy = match word {
            "behind" => Some((Place::Top, Depth::Back)),
            "overlap" => Some((Place::Centre, Depth::Front)),
            "corner" => Some((Place::BottomLeft, Depth::Middle)),
            "poster" => Some((Place::Poster, Depth::Back)),
            _ => None,
        };
        legacy.or_else(|| {
            serde_json::from_value::<Place>(serde_json::Value::String(word.to_owned()))
                .ok()
                .map(|place| (place, Depth::Middle))
        })
    }

    /// The corner a small title sits in, when it sits in one.
    pub fn corner(self) -> Option<Corner> {
        match self {
            Place::TopLeft => Some(Corner::TopLeft),
            Place::TopRight => Some(Corner::TopRight),
            Place::BottomLeft => Some(Corner::BottomLeft),
            Place::BottomRight => Some(Corner::BottomRight),
            _ => None,
        }
    }

    /// The place a title takes in `band` (v0.255): a place in that band is
    /// kept - a corner label in the top band stays in its corner - and any
    /// other becomes the band's line across the frame.
    pub fn fit(self, band: TitleBand) -> Place {
        match band {
            TitleBand::Frame => self,
            TitleBand::Top => match self {
                Place::TopLeft | Place::Top | Place::TopRight => self,
                _ => Place::Top,
            },
            TitleBand::Middle => Place::Centre,
            TitleBand::Bottom => match self {
                Place::BottomLeft | Place::Bottom | Place::BottomRight => self,
                _ => Place::Bottom,
            },
        }
    }

    /// The parts of the frame the title is kept to inside `room`, the part
    /// of the frame the place shows (v0.255).
    pub fn zones_in(self, hero: Column, depth: Depth, room: Rect) -> Vec<Rect> {
        self.zones(hero, depth)
            .into_iter()
            .map(|zone| zone.within(room))
            .collect()
    }

    /// Whether a title here at `depth` is set huge: a band behind the
    /// subject, which hides part of it - what is left must still read.
    fn huge(self, depth: Depth) -> bool {
        depth == Depth::Back && matches!(self, Place::Top | Place::Bottom | Place::Centre)
    }

    /// The parts of the frame the title is kept to, as shares of its width
    /// and height. A vertical title takes the side the hero leaves; a
    /// diagonal one, four cells stepping up across the frame; scattered
    /// letters, the whole of it; a huge band behind the subject, two fifths
    /// of the height.
    pub fn zones(self, hero: Column, depth: Depth) -> Vec<Rect> {
        if self.huge(depth) {
            let y = match self {
                Place::Top => 0.0,
                Place::Bottom => 0.6,
                _ => 0.3,
            };
            return vec![Rect::new(0.0, y, 1.0, 0.4)];
        }
        match self {
            Place::TopLeft => vec![Rect::new(0.0, 0.0, CORNER_W, CORNER_H)],
            Place::TopRight => vec![Rect::new(1.0 - CORNER_W, 0.0, CORNER_W, CORNER_H)],
            Place::BottomLeft => vec![Rect::new(0.0, 1.0 - CORNER_H, CORNER_W, CORNER_H)],
            Place::BottomRight => vec![Rect::new(
                1.0 - CORNER_W,
                1.0 - CORNER_H,
                CORNER_W,
                CORNER_H,
            )],
            Place::Left => vec![Rect::new(0.0, 0.0, 0.4, 1.0)],
            Place::Right => vec![Rect::new(0.6, 0.0, 0.4, 1.0)],
            Place::Top => vec![Rect::new(0.0, 0.0, 1.0, 0.25)],
            Place::Bottom => vec![Rect::new(0.0, 0.75, 1.0, 0.25)],
            Place::Centre => vec![Rect::new(0.0, 0.35, 1.0, 0.3)],
            Place::Vertical => match vertical_side(hero) {
                Side::Right => vec![Rect::new(0.6, 0.0, 0.4, 1.0)],
                Side::Left => vec![Rect::new(0.0, 0.0, 0.4, 1.0)],
            },
            Place::Diagonal => (0..DIAGONAL_STEPS)
                .map(|step| {
                    let (cx, cy) = diagonal_centre(step);
                    Rect::new(cx - 0.125, cy - 0.2, 0.25, 0.4)
                })
                .collect(),
            Place::Chaotic => vec![Rect::new(0.0, 0.0, 1.0, 1.0)],
            Place::Poster => vec![
                Rect::new(0.0, 0.0, 1.0, 0.25),
                Rect::new(0.0, 0.8, 1.0, 0.2),
            ],
        }
    }

    /// The blocks the scheme draws for the title, as shares of the frame.
    /// Each lies inside a zone of [`zones`](Self::zones) - the test says so.
    fn blocks(self, hero: Column, depth: Depth) -> Vec<Rect> {
        if self.huge(depth) {
            let zone = self.zones(hero, depth)[0];
            return vec![Rect::new(0.03, zone.y + 0.08, 0.94, 0.28)];
        }
        match self {
            Place::TopLeft | Place::TopRight | Place::BottomLeft | Place::BottomRight => {
                let zone = self.zones(hero, depth)[0];
                let y = if zone.y > 0.0 {
                    zone.y + 0.08
                } else {
                    zone.y + 0.06
                };
                vec![Rect::new(zone.x + 0.05, y, 0.26, 0.08)]
            }
            Place::Left => vec![
                Rect::new(0.05, 0.16, 0.34, 0.13),
                Rect::new(0.05, 0.32, 0.28, 0.13),
                Rect::new(0.05, 0.51, 0.2, 0.025),
            ],
            Place::Right => vec![
                Rect::new(0.61, 0.16, 0.34, 0.13),
                Rect::new(0.67, 0.32, 0.28, 0.13),
                Rect::new(0.75, 0.51, 0.2, 0.025),
            ],
            Place::Top => vec![
                Rect::new(0.1, 0.05, 0.8, 0.15),
                Rect::new(0.3, 0.215, 0.4, 0.025),
            ],
            Place::Bottom => vec![
                Rect::new(0.1, 0.77, 0.8, 0.13),
                Rect::new(0.3, 0.92, 0.4, 0.025),
            ],
            Place::Centre => vec![
                Rect::new(0.08, 0.4, 0.84, 0.15),
                Rect::new(0.3, 0.58, 0.4, 0.025),
            ],
            Place::Vertical => {
                let left = match vertical_side(hero) {
                    Side::Right => 0.64,
                    Side::Left => 0.06,
                };
                (0..3)
                    .map(|bar| Rect::new(left + f64::from(bar) * 0.1, 0.08, 0.07, 0.84))
                    .collect()
            }
            Place::Diagonal => (0..DIAGONAL_STEPS)
                .map(|step| {
                    let (cx, cy) = diagonal_centre(step);
                    Rect::new(cx - 0.1, cy - 0.06, 0.2, 0.12)
                })
                .collect(),
            Place::Chaotic => SCATTERED
                .iter()
                .map(|(x, y, w, h)| Rect::new(*x, *y, *w, *h))
                .collect(),
            Place::Poster => vec![
                Rect::new(0.06, 0.03, 0.88, 0.2),
                Rect::new(0.18, 0.85, 0.64, 0.09),
            ],
        }
    }

    /// The sentence that keeps the title's part of the frame for it, written
    /// from the zone's own numbers. A title beside the subject keeps its part
    /// free of it; one in front of it or behind it shares it. Inside a `room`
    /// smaller than the frame (v0.255) a zone may touch no edge, and is said
    /// by where it starts and ends.
    fn space(self, hero: Column, subject: Subject, depth: Depth, room: Rect) -> String {
        let zones = self.zones_in(hero, depth, room);
        let first = zones[0];
        let n = subject.noun();
        let beside = subject != Subject::None && depth == Depth::Middle;
        let whole = room == Rect::FULL;
        if self.huge(depth) {
            let band = match self {
                Place::Top if touches_top(first) => {
                    format!("across the top {}% of the frame", percent(first.h))
                }
                Place::Bottom if touches_bottom(first) => {
                    format!("across the bottom {}% of the frame", percent(first.h))
                }
                Place::Centre => format!(
                    "across the middle of the frame, between {}% and {}% of its height",
                    percent(first.y),
                    percent(first.y + first.h)
                ),
                _ => format!(
                    "across the frame, between {}% and {}% of its height",
                    percent(first.y),
                    percent(first.y + first.h)
                ),
            };
            return format!("Keep a wide calm band {band} for a giant title.");
        }
        match self {
            Place::Left | Place::Right => format!(
                "Keep {} {}: the title goes there.",
                columns_phrase(first),
                if beside {
                    format!("free of {n} and what surrounds it")
                } else {
                    "calm".to_owned()
                }
            ),
            Place::Top | Place::Bottom => format!(
                "Keep {} calm: the title goes there.",
                rows_phrase(first)
            ),
            Place::Centre => format!(
                "Keep a band across the middle of the frame, between {}% and {}% of its height, simple: the title goes there.",
                percent(first.y),
                percent(first.y + first.h)
            ),
            Place::TopLeft | Place::TopRight | Place::BottomLeft | Place::BottomRight => {
                let corner = self.corner().map(Corner::phrase).unwrap_or_default();
                if whole {
                    let edge = if first.y > 0.0 { "bottom" } else { "top" };
                    format!(
                        "Keep the {corner} corner, {}% of the width and the {edge} {}% of the height, free for a small title.",
                        percent(first.w),
                        percent(first.h)
                    )
                } else {
                    format!(
                        "Keep the {corner} corner of the part that is shown, {}% of the width and {}% of the height, free for a small title.",
                        percent(first.w),
                        percent(first.h)
                    )
                }
            }
            Place::Vertical => format!(
                "Keep {} free for a vertical title running top to bottom.",
                columns_phrase(first)
            ),
            Place::Diagonal => "Keep a band rising diagonally from the lower left corner to the upper right corner simple: the title runs along it.".to_owned(),
            Place::Chaotic => "Keep the picture simple enough everywhere for the title's letters, scattered across the whole frame, to be read.".to_owned(),
            Place::Poster if whole => format!(
                "Leave the top {}% and the bottom {}% of the frame to the lettering.",
                percent(zones[0].h),
                percent(zones[1].h)
            ),
            Place::Poster => format!(
                "Leave {} and {} to the lettering.",
                rows_phrase(zones[0]),
                rows_phrase(zones[1])
            ),
        }
    }

    /// How the title is set there - the end of the lettering's sentence -
    /// with what it is to the subject at `depth`.
    ///
    /// A block beside the hero is aligned to its own side, unless the place
    /// the cover goes out to says how its lines run (v0.255).
    pub fn setting(
        self,
        hero: Column,
        subject: Subject,
        depth: Depth,
        align: Option<TitleAlign>,
    ) -> String {
        let aligned = |own: &str| {
            if align.is_some() {
                String::new()
            } else {
                format!("{own}-aligned ")
            }
        };
        let place = match self {
            Place::Left => format!(
                "set as a tall {}block in the left part of the frame",
                aligned("left")
            ),
            Place::Right => format!(
                "set as a tall {}block in the right part of the frame",
                aligned("right")
            ),
            Place::Top | Place::Bottom | Place::Centre if self.huge(depth) => format!(
                "set huge across the full width of the {} of the frame",
                match self {
                    Place::Top => "top",
                    Place::Bottom => "bottom",
                    _ => "middle",
                }
            ),
            Place::Top => "set as a wide line across the top of the frame".to_owned(),
            Place::Bottom => "set as a wide line across the bottom of the frame".to_owned(),
            Place::Centre => "set as a wide line across the middle of the frame".to_owned(),
            Place::TopLeft | Place::TopRight | Place::BottomLeft | Place::BottomRight => format!(
                "set small in the {} corner, like a label",
                self.corner().map(Corner::phrase).unwrap_or_default()
            ),
            Place::Vertical => format!(
                "set as a huge vertical title running top to bottom along the {} side",
                vertical_side(hero).word()
            ),
            Place::Diagonal => {
                "set on a slant, rising across the frame from the lower left to the upper right"
                    .to_owned()
            }
            Place::Chaotic => {
                "its letters scattered across the whole frame at different sizes and angles, as if thrown, still read in order".to_owned()
            }
            // A poster's top line is the one a subject stands in front of.
            Place::Poster if depth == Depth::Back && subject != Subject::None => format!(
                "set huge across the top, {}, with a second smaller line at the bottom",
                if subject == Subject::Person {
                    "partly hidden behind the hero's head"
                } else {
                    "partly hidden behind the main subject"
                }
            ),
            Place::Poster => {
                "set huge across the top, with a second smaller line at the bottom".to_owned()
            }
        };
        let against = match (depth, subject) {
            (Depth::Middle, _) | (Depth::Back, Subject::None) => None,
            (Depth::Back, _) if self == Place::Poster => None,
            (Depth::Back, Subject::Person) if self == Place::Top => {
                Some("behind the hero's head; the head overlaps and hides part of the letters")
            }
            (Depth::Back, Subject::Person) => {
                Some("behind the hero, who overlaps and hides part of the letters")
            }
            (Depth::Back, Subject::Object) => {
                Some("behind the main subject, which overlaps and hides part of the letters")
            }
            (Depth::Front, Subject::Person) => {
                Some("in front of the hero, slightly overlapping the figure")
            }
            (Depth::Front, Subject::Object) => {
                Some("in front of the main subject, slightly overlapping it")
            }
            (Depth::Front, Subject::None) => Some("in front of the scene"),
        };
        match against {
            Some(against) => format!("{place}, {against}"),
            None => place,
        }
    }
}

/// A small title's corner, as shares of the frame.
const CORNER_W: f64 = 0.35;
const CORNER_H: f64 = 0.22;

/// How many cells a diagonal title steps through.
const DIAGONAL_STEPS: u8 = 4;

/// The middle of a diagonal title's cell `step`, from the lower left.
fn diagonal_centre(step: u8) -> (f64, f64) {
    let step = f64::from(step);
    (0.125 + 0.25 * step, 0.8 - 0.2 * step)
}

/// Where the scheme draws scattered letters: over the whole frame, a few in
/// each quarter.
const SCATTERED: [(f64, f64, f64, f64); 7] = [
    (0.06, 0.08, 0.14, 0.1),
    (0.62, 0.12, 0.12, 0.12),
    (0.32, 0.3, 0.1, 0.14),
    (0.78, 0.42, 0.14, 0.1),
    (0.1, 0.56, 0.12, 0.12),
    (0.48, 0.66, 0.14, 0.1),
    (0.74, 0.8, 0.1, 0.12),
];

/// Where a title stands against the subject (v0.173).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "CoverDepth")]
pub enum Depth {
    /// In front of the subject, over it where they meet.
    Front,
    /// Beside it: the title keeps a part of the frame of its own.
    #[default]
    Middle,
    /// Behind it: the subject stands in front and hides part of the letters.
    /// Only where there is a subject - a picture of nobody has nothing to
    /// stand behind.
    Back,
}

impl Depth {
    pub const ALL: [Depth; 3] = [Depth::Front, Depth::Middle, Depth::Back];

    /// The word a contract reads it by: `depth:back`.
    pub fn tag(self) -> &'static str {
        match self {
            Depth::Front => "depth:front",
            Depth::Middle => "depth:middle",
            Depth::Back => "depth:back",
        }
    }

    /// The sentence that says it in the frame's paragraph, where the
    /// subject and the title meet. Nothing for a title beside it.
    fn sentence(self, subject: Subject) -> Option<String> {
        let n = subject.noun();
        match (self, subject) {
            (Depth::Middle, _) | (Depth::Back, Subject::None) => None,
            (Depth::Back, _) => Some(format!(
                "Where they meet, {n} stands in front of the title and hides part of the letters."
            )),
            (Depth::Front, Subject::None) => {
                Some("The title stands in front of the scene.".to_owned())
            }
            (Depth::Front, _) => Some(format!(
                "Where they meet, the title stands in front of {n}."
            )),
        }
    }
}

/// The side a vertical title runs along: the one the hero leaves open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Left,
    Right,
}

impl Side {
    fn word(self) -> &'static str {
        match self {
            Side::Left => "left",
            Side::Right => "right",
        }
    }
}

fn vertical_side(hero: Column) -> Side {
    if hero == Column::Left {
        Side::Right
    } else {
        Side::Left
    }
}

/// Where a mark goes on a picture.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "CoverCorner")]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    #[default]
    BottomRight,
}

impl Corner {
    pub const ALL: [Corner; 4] = [
        Corner::TopLeft,
        Corner::TopRight,
        Corner::BottomLeft,
        Corner::BottomRight,
    ];

    pub fn phrase(self) -> &'static str {
        match self {
            Corner::TopLeft => "upper left",
            Corner::TopRight => "upper right",
            Corner::BottomLeft => "lower left",
            Corner::BottomRight => "lower right",
        }
    }
}

/// The shape of a picture: `16:9`, `9:16`, `1:1`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shape {
    pub width: u32,
    pub height: u32,
}

impl Shape {
    pub const SQUARE: Shape = Shape {
        width: 1,
        height: 1,
    };

    /// Read a profile's `16:9`. Anything that is not two positive numbers
    /// around a colon is none.
    pub fn parse(raw: &str) -> Option<Self> {
        let (width, height) = raw.trim().split_once(':')?;
        let width: u32 = width.trim().parse().ok()?;
        let height: u32 = height.trim().parse().ok()?;
        (width > 0 && height > 0).then_some(Self { width, height })
    }

    /// As the profile writes it.
    pub fn name(self) -> String {
        format!("{}:{}", self.width, self.height)
    }

    /// The opening sentence of a picture's prompt.
    pub fn sentence(self, what: &str) -> String {
        let name = self.name();
        if self.width > self.height {
            format!("FRAME: a wide {name} {what}.")
        } else if self.width < self.height {
            format!("FRAME: a tall {name} {what}.")
        } else {
            format!("FRAME: a square {name} {what}.")
        }
    }

    /// The scheme's width, its height being [`SCHEME_HEIGHT`].
    fn scheme_width(self) -> f64 {
        round(SCHEME_HEIGHT * f64::from(self.width) / f64::from(self.height))
    }
}

/// Every scheme is this tall; its width follows the shape.
const SCHEME_HEIGHT: f64 = 100.0;

/// A rectangle, in the scheme's units or as shares of the frame.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, ts_rs::TS)]
#[ts(rename = "SchemeRect")]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    /// The whole frame, as shares of it.
    pub const FULL: Rect = Rect::new(0.0, 0.0, 1.0, 1.0);

    const fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }

    /// The part of the frame a place shows, as shares of it: all of it but
    /// what the place cuts off (v0.255).
    pub fn shown(cut: Cut) -> Self {
        let share = |percent: u8| f64::from(percent) / 100.0;
        Self::new(
            share(cut.left),
            share(cut.top),
            1.0 - share(cut.left) - share(cut.right),
            1.0 - share(cut.top) - share(cut.bottom),
        )
    }

    /// This rectangle, given as shares of the frame, put into `room` as if
    /// `room` were the frame.
    pub fn within(self, room: Rect) -> Self {
        Self {
            x: room.x + self.x * room.w,
            y: room.y + self.y * room.h,
            w: self.w * room.w,
            h: self.h * room.h,
        }
    }

    /// The strips of the frame outside `room`, the part shown: above it,
    /// below it, and beside it between those.
    fn around(room: Rect) -> Vec<Rect> {
        let bottom = room.y + room.h;
        let right = room.x + room.w;
        [
            Rect::new(0.0, 0.0, 1.0, room.y),
            Rect::new(0.0, bottom, 1.0, 1.0 - bottom),
            Rect::new(0.0, room.y, room.x, room.h),
            Rect::new(right, room.y, 1.0 - right, room.h),
        ]
        .into_iter()
        .filter(|strip| strip.w > EDGE && strip.h > EDGE)
        .collect()
    }

    /// The same rectangle in a frame `width` by `height`.
    fn scaled(self, width: f64, height: f64) -> Self {
        Self {
            x: round(self.x * width),
            y: round(self.y * height),
            w: round(self.w * width),
            h: round(self.h * height),
        }
    }

    /// Whether `other` lies inside this one, allowing for the rounding.
    pub fn holds(&self, other: &Rect) -> bool {
        const SLACK: f64 = 0.051;
        other.x >= self.x - SLACK
            && other.y >= self.y - SLACK
            && other.x + other.w <= self.x + self.w + SLACK
            && other.y + other.h <= self.y + self.h + SLACK
    }
}

/// What a shape of the scheme is painted with. The colours themselves travel
/// once, on the scheme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "SchemePaint")]
pub enum Paint {
    Background,
    /// The hero.
    Figure,
    /// The title, and the pupils of a close look.
    Ink,
    Accent,
}

/// One shape of a scheme.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[serde(tag = "shape", rename_all = "camelCase")]
#[ts(rename = "SchemeShape")]
pub enum SchemeShape {
    Rect {
        rect: Rect,
        paint: Paint,
    },
    Circle {
        cx: f64,
        cy: f64,
        r: f64,
        paint: Paint,
    },
    Ellipse {
        cx: f64,
        cy: f64,
        rx: f64,
        ry: f64,
        paint: Paint,
    },
    /// A closed outline, as SVG path data.
    Path {
        d: String,
        paint: Paint,
    },
}

/// The colours a scheme is painted in: the picture's own, not the window's
/// theme - a scheme on a light background is light in a dark window too.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(rename = "SchemeColours")]
pub struct Colours {
    pub background: String,
    pub figure: String,
    pub ink: String,
    pub accent: String,
}

impl Colours {
    /// The colours of a picture on `background` with `accent`: dark ink and a
    /// dark figure on a light ground, light ones on a dark ground.
    pub fn on(background: Option<&str>, accent: Option<&str>) -> Self {
        let background = background.unwrap_or(NEUTRAL_GROUND).to_owned();
        let dark = is_dark(&background);
        Self {
            figure: if dark { "#8F8C97" } else { "#57525F" }.to_owned(),
            ink: if dark { "#EFEBE3" } else { "#121114" }.to_owned(),
            accent: accent.unwrap_or(NEUTRAL_ACCENT).to_owned(),
            background,
        }
    }
}

/// The ground a scheme is drawn on before a background is chosen.
const NEUTRAL_GROUND: &str = "#D9D6CE";

/// The disc's colour in a scheme before an accent is chosen. The disc is
/// only drawn with an accent, so this paints nothing a person sees today; it
/// keeps the colours whole.
const NEUTRAL_ACCENT: &str = "#9D9A94";

/// Whether a `#RRGGBB` colour is dark enough to want light ink on it.
pub fn is_dark(hex: &str) -> bool {
    let Some(digits) = hex.trim().strip_prefix('#') else {
        return false;
    };
    let Ok(value) = u32::from_str_radix(digits, 16) else {
        return false;
    };
    if digits.len() != 6 {
        return false;
    }
    let channel = |shift: u32| f64::from((value >> shift) & 0xff);
    let luma = (0.299 * channel(16) + 0.587 * channel(8) + 0.114 * channel(0)) / 255.0;
    luma < 0.45
}

/// A picture's built frame, drawn: what the window shows beside the prompt.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct Scheme {
    /// In the scheme's units: every scheme is 100 tall.
    pub width: f64,
    pub height: f64,
    pub colours: Colours,
    /// In the order they are painted.
    pub shapes: Vec<SchemeShape>,
    /// The box the hero stands in. May reach past the frame: a hero bigger
    /// than the frame is cropped by it.
    pub hero: Rect,
    /// The boxes the heroes after the first stand in, in their order
    /// (v0.254).
    pub beside: Vec<Rect>,
    /// The parts of the frame the title is kept to. Empty where the picture
    /// carries no words.
    pub zones: Vec<Rect>,
    /// Where the mark goes when it sits in a corner - the same box the
    /// exported picture puts it in.
    pub mark: Option<Rect>,
    /// What the place the cover goes out to cuts off or covers (v0.255):
    /// strips along the edges, drawn over the picture.
    pub cut: Vec<Rect>,
}

/// What a scheme is drawn for.
#[derive(Debug, Clone, Copy)]
pub struct Drawing<'a> {
    pub shape: Shape,
    /// Whether the picture carries a title.
    pub lettering: bool,
    pub colours: &'a Colours,
    /// What the picture is of: a person is drawn as one, a thing as a
    /// shape, and a picture with no subject draws none.
    pub subject: Subject,
    /// Whether a disc of the accent stands behind the subject: asked for by
    /// its own switch, and only with an accent to paint it in.
    pub disc: bool,
    /// The corner a mark sits in, when it sits in one.
    pub mark: Option<Corner>,
    /// Where the heroes after the first stand (v0.254), in their order.
    pub beside: &'a [Spot],
    /// The part of the frame the place shows (v0.255): the title and the
    /// mark are kept inside it, and what is cut off is drawn so.
    pub room: Rect,
}

/// The side of a mark's square against the shorter side of the frame, and
/// its margin from the edges.
const MARK_SIDE: f64 = 0.22;
const MARK_MARGIN: f64 = 0.04;

/// Where a mark goes in a frame of `shape`, as shares of its width and
/// height - what the scheme draws and what an export composites.
///
/// Inside `room`, the part of the frame the place shows (v0.255): a mark the
/// feed cuts off is no mark.
pub fn mark_box(shape: Shape, corner: Corner, room: Rect) -> Rect {
    let width = f64::from(shape.width);
    let height = f64::from(shape.height);
    let shorter = width.min(height);
    let (side_x, side_y) = (MARK_SIDE * shorter / width, MARK_SIDE * shorter / height);
    let (margin_x, margin_y) = (
        MARK_MARGIN * shorter / width,
        MARK_MARGIN * shorter / height,
    );
    let x = match corner {
        Corner::TopLeft | Corner::BottomLeft => room.x + margin_x,
        Corner::TopRight | Corner::BottomRight => room.x + room.w - margin_x - side_x,
    };
    let y = match corner {
        Corner::TopLeft | Corner::TopRight => room.y + margin_y,
        Corner::BottomLeft | Corner::BottomRight => room.y + room.h - margin_y - side_y,
    };
    Rect::new(round4(x), round4(y), round4(side_x), round4(side_y))
}

/// What a frame's paragraph is said for.
#[derive(Debug, Clone, Copy)]
pub struct Said<'a> {
    pub subject: Subject,
    /// Whether the picture carries words at all: a split frame's other half
    /// is left to a title only where there is one.
    pub lettering: bool,
    /// Whether the title's part of the frame is kept for it in this prompt.
    pub room_for_title: bool,
    /// The accent, as a prompt says it.
    pub accent: Option<&'a str>,
    /// The accent in its own words, what it is made of and where it stops
    /// (v0.207): said instead of the plain sentence about the colour.
    pub accent_line: Option<&'a str>,
    /// The accent is a disc behind the subject rather than a colour.
    pub disc: bool,
    /// The part of the frame the place shows (v0.255): the title's part is
    /// kept inside it.
    pub room: Rect,
}

impl Framing {
    /// This frame as the place the cover goes out to sets its title
    /// (v0.255): the title moved into the place's band. Moved onto the rows
    /// the hero stands in, a title beside the hero has no beside left: it
    /// stands in front of them.
    pub fn for_title(self, rules: &CoverTitle) -> Self {
        let place = self.place.fit(rules.band.unwrap_or(TitleBand::Frame));
        let depth = if place != self.place && self.depth == Depth::Middle && self.rows_meet(place) {
            Depth::Front
        } else {
            self.depth
        };
        Self {
            place,
            depth,
            ..self
        }
    }

    /// Whether a title at `place` shares rows of the frame with the hero:
    /// more than a twentieth of its height - a band that only grazes the top
    /// of a small figure stays beside it.
    fn rows_meet(&self, place: Place) -> bool {
        const GRAZE: f64 = 0.05;
        let share = self.size.share().min(1.0);
        let (top, bottom) = match self.row {
            Row::Top => (0.06, 0.06 + share),
            Row::Middle => ((1.0 - share) / 2.0, (1.0 + share) / 2.0),
            Row::Bottom => (1.0 - share, 1.0),
        };
        place
            .zones(self.column, Depth::Middle)
            .iter()
            .any(|zone| (zone.y + zone.h).min(bottom) - zone.y.max(top) > GRAZE)
    }

    /// The frame's paragraph: where the subject stands, how big, how much of
    /// it shows, how the frame is composed, what the accent is for, and - on
    /// a picture that keeps room for words - the part kept for them.
    ///
    /// One block (v0.115). Until then a PLACEMENT and a COMPOSITION said the
    /// same frame twice, three paragraphs apart, and could disagree.
    pub fn paragraph(&self, said: &Said<'_>) -> String {
        let subject = said.subject;
        let mut out: Vec<String> = Vec::new();
        if subject == Subject::None {
            out.push(format!(
                "FRAMING: no single subject. {} The focal point sits {}, {}.",
                self.size.view(),
                self.column.phrase(),
                self.row.phrase()
            ));
        } else {
            out.push(format!(
                "FRAMING: place {} {}, {}. {} {}",
                subject.noun(),
                self.column.phrase(),
                self.row.phrase(),
                self.size.sentence(subject),
                self.crop.sentence(subject)
            ));
        }
        out.push(self.layout.composition(subject, said.lettering));
        if let Some(accent) = said.accent {
            out.push(if !said.disc {
                said.accent_line.map_or_else(
                    || {
                        format!(
                            "Accent colour: {accent}, used for highlights, light edges and key accents."
                        )
                    },
                    str::to_owned,
                )
            } else if subject == Subject::None {
                format!("A large flat circle in {accent} sits in the background.")
            } else {
                format!(
                    "A large flat circle in {accent} sits behind {}.",
                    subject.noun()
                )
            });
        }
        if said.room_for_title {
            let depth = self.depth_for(subject);
            out.push(self.place.space(self.column, subject, depth, said.room));
            out.extend(depth.sentence(subject));
        }
        out.into_iter()
            .map(|sentence| sentence.trim().to_owned())
            .filter(|sentence| !sentence.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Where the title stands against `subject`: as the frame says, except
    /// behind a subject there is none of - a picture of nobody keeps the
    /// title beside the scene, and the cover says why (v0.173).
    pub fn depth_for(&self, subject: Subject) -> Depth {
        if subject == Subject::None && self.depth == Depth::Back {
            Depth::Middle
        } else {
            self.depth
        }
    }

    /// The hero's box, in the scheme's units.
    fn hero_box(&self, width: f64, height: f64) -> Rect {
        let tall = height * self.size.share();
        let wide = tall * self.crop.aspect();
        let x = width * self.column.centre() - wide / 2.0;
        let y = match self.row {
            Row::Top => height * 0.06,
            Row::Middle => (height - tall) / 2.0,
            Row::Bottom => height - tall,
        };
        Rect::new(round(x), round(y), round(wide), round(tall))
    }

    /// The scheme, drawn from the same settings the placement sentence is
    /// written from.
    pub fn scheme(&self, drawing: Drawing<'_>) -> Scheme {
        let width = drawing.shape.scheme_width();
        let height = SCHEME_HEIGHT;
        let hero = self.hero_box(width, height);
        let mut shapes = vec![SchemeShape::Rect {
            rect: Rect::new(0.0, 0.0, width, height),
            paint: Paint::Background,
        }];

        // The subject as the frame shows it: the part of its box that is in
        // the frame. A subject bigger than the frame is cropped by it, and
        // what is drawn of it is drawn in what is left - a close look at a
        // pair of eyes drew them at twice the frame's height until v0.115.
        let shown = Rect::new(
            hero.x.max(0.0),
            hero.y.max(0.0),
            round(hero.x.max(0.0).mul_add(-1.0, (hero.x + hero.w).min(width))),
            round(hero.y.max(0.0).mul_add(-1.0, (hero.y + hero.h).min(height))),
        );

        if drawing.disc {
            let (head_at, reach) = self.crop.head();
            let (cy, r) = match drawing.subject {
                Subject::Person => (hero.y + head_at * hero.h, reach * hero.h),
                Subject::Object => (shown.y + shown.h / 2.0, 0.5 * shown.h.min(shown.w)),
                Subject::None => (height * 0.5, height * 0.3),
            };
            shapes.push(SchemeShape::Circle {
                cx: round(shown.x + shown.w / 2.0),
                cy: round(cy.clamp(0.0, height)),
                r: round(r.min(height * 0.6)),
                paint: Paint::Accent,
            });
        }

        let depth = self.depth_for(drawing.subject);
        let zones: Vec<Rect> = if drawing.lettering {
            self.place
                .zones_in(self.column, depth, drawing.room)
                .into_iter()
                .map(|zone| zone.scaled(width, height))
                .collect()
        } else {
            Vec::new()
        };
        let blocks: Vec<Rect> = if drawing.lettering {
            self.place
                .blocks(self.column, depth)
                .into_iter()
                .map(|block| block.within(drawing.room).scaled(width, height))
                .collect()
        } else {
            Vec::new()
        };
        // A title behind the subject is painted first, so the subject covers
        // it; of a poster's two lines only the top one is behind.
        let (behind, front): (Vec<Rect>, Vec<Rect>) = if depth != Depth::Back {
            (Vec::new(), blocks)
        } else if self.place == Place::Poster {
            let mut blocks = blocks.into_iter();
            let first = blocks.next();
            (first.into_iter().collect(), blocks.collect())
        } else {
            (blocks, Vec::new())
        };
        shapes.extend(behind.into_iter().map(|rect| SchemeShape::Rect {
            rect,
            paint: Paint::Ink,
        }));
        // The heroes beside the first (v0.254), each in its own crop - one
        // far off, or beside a close look at a detail, is seen whole - and
        // the farthest painted first: the first stands in front of them all.
        let base = if self.crop == Crop::Detail {
            let tall = height * 0.7;
            Rect::new(0.0, 0.0, tall * Crop::Full.aspect(), tall)
        } else {
            hero
        };
        let beside: Vec<(Crop, Rect)> = drawing
            .beside
            .iter()
            .map(|spot| {
                let crop = if spot.scale == Scale::Far || self.crop == Crop::Detail {
                    Crop::Full
                } else {
                    self.crop
                };
                let mut rect = spot.rect(base, width, height);
                if crop != self.crop || self.crop == Crop::Detail {
                    let wide = round(rect.h * crop.aspect());
                    rect = Rect::new(round(rect.x + (rect.w - wide) / 2.0), rect.y, wide, rect.h);
                }
                (crop, rect)
            })
            .collect();
        if drawing.subject == Subject::Person {
            let mut order: Vec<(Scale, Crop, Rect)> = drawing
                .beside
                .iter()
                .zip(&beside)
                .map(|(spot, (crop, rect))| (spot.scale, *crop, *rect))
                .collect();
            order.sort_by_key(|(scale, _, _)| std::cmp::Reverse(*scale));
            for (_, crop, rect) in order {
                shapes.extend(figure(crop, rect));
            }
        }
        match drawing.subject {
            Subject::Person if self.crop == Crop::Detail => {
                shapes.extend(figure(self.crop, shown));
            }
            Subject::Person => shapes.extend(figure(self.crop, hero)),
            // A thing is a shape that fills its box, not a body.
            Subject::Object => shapes.push(SchemeShape::Ellipse {
                cx: round(shown.x + shown.w / 2.0),
                cy: round(shown.y + shown.h / 2.0),
                rx: round(shown.w * 0.42),
                ry: round(shown.h * 0.42),
                paint: Paint::Figure,
            }),
            Subject::None => {}
        }
        shapes.extend(front.into_iter().map(|rect| SchemeShape::Rect {
            rect,
            paint: Paint::Ink,
        }));

        Scheme {
            width,
            height,
            colours: drawing.colours.clone(),
            shapes,
            hero,
            beside: beside.into_iter().map(|(_, rect)| rect).collect(),
            zones,
            mark: drawing
                .mark
                .map(|corner| mark_box(drawing.shape, corner, drawing.room).scaled(width, height)),
            cut: Rect::around(drawing.room)
                .into_iter()
                .map(|strip| strip.scaled(width, height))
                .collect(),
        }
    }
}

/// The hero, drawn as the crop shows them, inside their box.
fn figure(crop: Crop, hero: Rect) -> Vec<SchemeShape> {
    let at = |u: f64, v: f64| (round(hero.x + u * hero.w), round(hero.y + v * hero.h));
    let point = |u: f64, v: f64| {
        let (x, y) = at(u, v);
        format!("{x},{y}")
    };
    let paint = Paint::Figure;
    match crop {
        Crop::Full => {
            let (cx, cy) = at(0.5, 0.085);
            let outline = [
                (0.3, 0.17),
                (0.7, 0.17),
                (0.78, 0.55),
                (0.64, 0.58),
                (0.62, 1.0),
                (0.53, 1.0),
                (0.5, 0.66),
                (0.47, 1.0),
                (0.38, 1.0),
                (0.36, 0.58),
                (0.22, 0.55),
            ]
            .iter()
            .map(|(u, v)| point(*u, *v))
            .collect::<Vec<_>>()
            .join(" L");
            vec![
                SchemeShape::Circle {
                    cx,
                    cy,
                    r: round(0.075 * hero.h),
                    paint,
                },
                SchemeShape::Path {
                    d: format!("M{outline} Z"),
                    paint,
                },
            ]
        }
        Crop::Waist => {
            let (cx, cy) = at(0.5, 0.2);
            vec![
                SchemeShape::Circle {
                    cx,
                    cy,
                    r: round(0.15 * hero.h),
                    paint,
                },
                SchemeShape::Path {
                    d: format!(
                        "M{} L{} Q{} {} L{} Z",
                        point(0.14, 1.0),
                        point(0.2, 0.52),
                        point(0.5, 0.34),
                        point(0.8, 0.52),
                        point(0.86, 1.0)
                    ),
                    paint,
                },
            ]
        }
        Crop::Bust => {
            let (cx, cy) = at(0.5, 0.3);
            vec![
                SchemeShape::Circle {
                    cx,
                    cy,
                    r: round(0.21 * hero.h),
                    paint,
                },
                SchemeShape::Path {
                    d: format!(
                        "M{} L{} Q{} {} L{} Z",
                        point(0.0, 1.0),
                        point(0.06, 0.8),
                        point(0.5, 0.52),
                        point(0.94, 0.8),
                        point(1.0, 1.0)
                    ),
                    paint,
                },
            ]
        }
        Crop::Head => {
            let (nx, ny) = at(0.38, 0.78);
            let (cx, cy) = at(0.5, 0.45);
            vec![
                SchemeShape::Rect {
                    rect: Rect::new(nx, ny, round(0.24 * hero.w), round(0.22 * hero.h)),
                    paint,
                },
                SchemeShape::Ellipse {
                    cx,
                    cy,
                    rx: round(0.38 * hero.w),
                    ry: round(0.42 * hero.h),
                    paint,
                },
            ]
        }
        Crop::Detail => [0.28, 0.72]
            .into_iter()
            .flat_map(|u| {
                let (cx, cy) = at(u, 0.5);
                [
                    SchemeShape::Ellipse {
                        cx,
                        cy,
                        rx: round(0.2 * hero.w),
                        ry: round(0.16 * hero.h),
                        paint,
                    },
                    SchemeShape::Circle {
                        cx,
                        cy,
                        r: round(0.1 * hero.h),
                        paint: Paint::Ink,
                    },
                ]
            })
            .collect(),
    }
}

/// A share as a whole percent: 0.4 is 40.
fn percent(share: f64) -> i64 {
    (share * 100.0).round() as i64
}

/// How near an edge a zone must be to be said by it.
const EDGE: f64 = 1e-6;

fn touches_top(zone: Rect) -> bool {
    zone.y <= EDGE
}

fn touches_bottom(zone: Rect) -> bool {
    zone.y + zone.h >= 1.0 - EDGE
}

/// A zone's rows in words: "the top 25% of the frame" where it starts at
/// the top, "the bottom 25% of the frame" where it ends at the bottom, else
/// where it starts and ends.
fn rows_phrase(zone: Rect) -> String {
    if touches_top(zone) {
        format!("the top {}% of the frame", percent(zone.h))
    } else if touches_bottom(zone) {
        format!("the bottom {}% of the frame", percent(zone.h))
    } else {
        format!(
            "a band between {}% and {}% of the frame's height",
            percent(zone.y),
            percent(zone.y + zone.h)
        )
    }
}

/// A zone's columns in words, as [`rows_phrase`] says its rows.
fn columns_phrase(zone: Rect) -> String {
    if zone.x <= EDGE {
        format!("the left {}% of the frame", percent(zone.w))
    } else if zone.x + zone.w >= 1.0 - EDGE {
        format!("the right {}% of the frame", percent(zone.w))
    } else {
        format!(
            "a column between {}% and {}% of the frame's width",
            percent(zone.x),
            percent(zone.x + zone.w)
        )
    }
}

fn round(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

fn round4(value: f64) -> f64 {
    (value * 10_000.0).round() / 10_000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn colours() -> Colours {
        Colours::on(Some("#EFEBE3"), Some("#FF2E63"))
    }

    /// A place sets the title in its band (v0.255): a place already in it is
    /// kept, any other becomes the band's line; moved onto the hero's rows,
    /// a title beside them stands in front of them.
    #[test]
    fn a_place_moves_the_title_into_its_band() {
        assert_eq!(Place::Left.fit(TitleBand::Middle), Place::Centre);
        assert_eq!(Place::TopRight.fit(TitleBand::Top), Place::TopRight);
        assert_eq!(Place::TopRight.fit(TitleBand::Bottom), Place::Bottom);
        assert_eq!(Place::Poster.fit(TitleBand::Bottom), Place::Bottom);
        assert_eq!(Place::Diagonal.fit(TitleBand::Frame), Place::Diagonal);

        let middle = |band| CoverTitle {
            band: Some(band),
            ..CoverTitle::default()
        };
        let emblem = Layout::EmblemRight.defaults();
        let set = emblem.for_title(&middle(TitleBand::Middle));
        assert_eq!((set.place, set.depth), (Place::Centre, Depth::Front));
        assert_eq!(
            emblem.for_title(&middle(TitleBand::Frame)),
            emblem,
            "the frame's own band changes nothing"
        );
        // A huge band behind the hero stays behind them.
        let poster = Layout::Poster.defaults();
        assert_eq!(poster.depth, Depth::Back);
        assert_eq!(
            poster.for_title(&middle(TitleBand::Middle)).depth,
            Depth::Back
        );
        // A band that only grazes a small figure's head stays beside it.
        let low = Framing {
            row: Row::Bottom,
            size: Size::Small,
            ..emblem
        };
        let set = low.for_title(&middle(TitleBand::Middle));
        assert_eq!((set.place, set.depth), (Place::Centre, Depth::Middle));
        // Small and up top, the hero leaves the bottom band to the title.
        let small = Framing {
            row: Row::Top,
            size: Size::Small,
            ..emblem
        };
        let set = small.for_title(&middle(TitleBand::Bottom));
        assert_eq!((set.place, set.depth), (Place::Bottom, Depth::Middle));
    }

    /// Inside what a place shows (v0.255), the title's part is said by where
    /// it starts and ends, the mark sits in the shown corner, and the scheme
    /// draws what is cut off; with nothing cut off every sentence is as
    /// before.
    #[test]
    fn the_title_and_the_mark_keep_inside_what_a_place_shows() {
        let room = Rect::shown(Cut {
            top: 10,
            bottom: 20,
            left: 5,
            right: 0,
        });
        let say = |place: Place, room: Rect| {
            place.space(Column::Right, Subject::Person, Depth::Middle, room)
        };
        assert_eq!(
            say(Place::Top, Rect::FULL),
            "Keep the top 25% of the frame calm: the title goes there."
        );
        assert_eq!(
            say(Place::Top, room),
            "Keep a band between 10% and 28% of the frame's height calm: the title goes there."
        );
        assert_eq!(
            say(Place::Left, room),
            "Keep a column between 5% and 43% of the frame's width free of the hero and what surrounds it: the title goes there."
        );
        assert_eq!(
            say(Place::Right, room),
            "Keep the right 38% of the frame free of the hero and what surrounds it: the title goes there.",
            "a zone on an edge nothing cuts off is still said by it"
        );
        assert!(say(Place::BottomLeft, room).contains("corner of the part that is shown"));
        assert_eq!(
            say(Place::Poster, Rect::FULL),
            "Leave the top 25% and the bottom 20% of the frame to the lettering."
        );

        let tall = Shape {
            width: 9,
            height: 16,
        };
        let mark = mark_box(tall, Corner::TopRight, room);
        assert!(mark.y >= 0.1 && mark.x + mark.w <= 1.0);
        let low = mark_box(tall, Corner::BottomLeft, room);
        assert!(low.y + low.h <= 0.8 && low.x >= 0.05);

        let framing = Layout::CloseUp.defaults().for_title(&CoverTitle {
            band: Some(TitleBand::Middle),
            ..CoverTitle::default()
        });
        let colours = colours();
        let scheme = framing.scheme(Drawing {
            shape: tall,
            lettering: true,
            colours: &colours,
            subject: Subject::Person,
            disc: false,
            mark: Some(Corner::TopRight),
            beside: &[],
            room,
        });
        let width = tall.scheme_width();
        let shown = room.scaled(width, SCHEME_HEIGHT);
        assert_eq!(scheme.cut.len(), 3, "the top, the bottom and the left");
        assert!(scheme.zones.iter().all(|zone| shown.holds(zone)));
        assert!(shown.holds(&scheme.mark.unwrap()));
    }

    #[test]
    fn a_layout_starts_from_its_own_frame() {
        let right = Layout::EmblemRight.defaults();
        assert_eq!(right.column, Column::Right);
        assert_eq!(right.place, Place::Left);
        let split = Layout::Split.defaults();
        assert_eq!(split.place, Place::Vertical);
        assert_eq!(split.column, Column::Left);
        for layout in Layout::ALL {
            assert_eq!(layout.defaults().layout, layout);
        }
    }

    /// A frame written before v0.173 named "behind", "overlap" and "corner"
    /// as places and had no depth: each reads as the place and the depth it
    /// meant, and is written back in today's words.
    #[test]
    fn a_frame_of_before_depth_reads_as_the_place_and_depth_it_meant() {
        let read = |place: &str| -> Framing {
            serde_json::from_str(&format!(
                r#"{{"layout":"masthead","column":"centre","row":"bottom","size":"full","crop":"bust","place":"{place}"}}"#
            ))
            .unwrap()
        };
        for (word, place, depth) in [
            ("behind", Place::Top, Depth::Back),
            ("overlap", Place::Centre, Depth::Front),
            ("corner", Place::BottomLeft, Depth::Middle),
            ("poster", Place::Poster, Depth::Back),
            ("left", Place::Left, Depth::Middle),
            ("vertical", Place::Vertical, Depth::Middle),
        ] {
            let framing = read(word);
            assert_eq!((framing.place, framing.depth), (place, depth), "{word}");
        }
        let written = serde_json::to_value(read("behind")).unwrap();
        assert_eq!(written["place"], "top");
        assert_eq!(written["depth"], "back");
        // A depth written beside a word of today is the frame's own.
        let own: Framing = serde_json::from_str(
            r#"{"layout":"poster","column":"centre","row":"bottom","size":"over","crop":"bust","place":"poster","depth":"front"}"#,
        )
        .unwrap();
        assert_eq!(own.depth, Depth::Front);
        assert!(
            serde_json::from_str::<Framing>(
                r#"{"layout":"poster","column":"centre","row":"bottom","size":"over","crop":"bust","place":"nowhere"}"#
            )
            .is_err()
        );
    }

    /// Every place's blocks lie in its zones, a corner title sits in its
    /// corner, and a diagonal one rises left to right.
    #[test]
    fn every_place_draws_inside_what_it_keeps() {
        for place in Place::ALL {
            for column in Column::ALL {
                for depth in Depth::ALL {
                    let zones = place.zones(column, depth);
                    for block in place.blocks(column, depth) {
                        assert!(
                            zones.iter().any(|zone| zone.holds(&block)),
                            "{place:?} {column:?} {depth:?}: {block:?} outside {zones:?}"
                        );
                    }
                }
            }
            if let Some(corner) = place.corner() {
                let zone = place.zones(Column::Centre, Depth::Middle)[0];
                assert_eq!(
                    zone.x > 0.5 - zone.w,
                    matches!(corner, Corner::TopRight | Corner::BottomRight),
                    "{place:?}"
                );
                assert_eq!(
                    zone.y > 0.0,
                    matches!(corner, Corner::BottomLeft | Corner::BottomRight),
                    "{place:?}"
                );
            }
        }
        let rising = Place::Diagonal.blocks(Column::Centre, Depth::Middle);
        assert!(
            rising
                .windows(2)
                .all(|pair| pair[1].x > pair[0].x && pair[1].y < pair[0].y)
        );
        assert!(Place::Chaotic.blocks(Column::Centre, Depth::Middle).len() >= 5);
        // Behind the subject a band is set huge, as a masthead's title is.
        assert_eq!(
            Place::Top.zones(Column::Centre, Depth::Back)[0].h,
            0.4,
            "a giant title's band"
        );
    }

    #[test]
    fn a_shape_is_read_from_the_profiles_words() {
        assert_eq!(
            Shape::parse("16:9"),
            Some(Shape {
                width: 16,
                height: 9
            })
        );
        assert_eq!(
            Shape::parse(" 9 : 16 ").map(Shape::name),
            Some("9:16".into())
        );
        assert_eq!(Shape::parse("16x9"), None);
        assert_eq!(Shape::parse("0:9"), None);
        assert!(
            Shape::parse("16:9")
                .unwrap()
                .sentence("cover")
                .contains("wide 16:9")
        );
        assert!(
            Shape::parse("9:16")
                .unwrap()
                .sentence("cover")
                .contains("tall 9:16")
        );
        assert!(Shape::SQUARE.sentence("cover").contains("square 1:1"));
    }

    #[test]
    fn dark_grounds_want_light_ink() {
        assert!(is_dark("#0E0D10"));
        assert!(is_dark("#16203A"));
        assert!(!is_dark("#EFEBE3"));
        assert!(!is_dark("#D3F03B"));
        assert!(!is_dark("not a colour"));
        assert_eq!(Colours::on(Some("#0E0D10"), None).ink, "#EFEBE3");
        assert_eq!(Colours::on(Some("#EFEBE3"), None).ink, "#121114");
    }

    #[test]
    fn a_mark_sits_in_its_corner_inside_the_frame() {
        for shape in ["16:9", "9:16", "1:1"].map(|raw| Shape::parse(raw).unwrap()) {
            for corner in Corner::ALL {
                let mark = mark_box(shape, corner, Rect::FULL);
                assert!(
                    Rect::new(0.0, 0.0, 1.0, 1.0).holds(&mark),
                    "{corner:?} {mark:?}"
                );
                let right = mark.x > 0.5;
                let low = mark.y > 0.5;
                assert_eq!(
                    right,
                    matches!(corner, Corner::TopRight | Corner::BottomRight),
                    "{corner:?}"
                );
                assert_eq!(
                    low,
                    matches!(corner, Corner::BottomLeft | Corner::BottomRight),
                    "{corner:?}"
                );
                // Square on the picture, whatever its shape.
                let wide = mark.w * f64::from(shape.width);
                let tall = mark.h * f64::from(shape.height);
                assert!((wide - tall).abs() < 0.01, "{shape:?} {mark:?}");
            }
        }
    }

    #[test]
    fn a_picture_without_words_keeps_no_part_of_the_frame_for_them() {
        let framing = Layout::EmblemRight.defaults();
        let colours = colours();
        let scheme = framing.scheme(Drawing {
            shape: Shape::parse("16:9").unwrap(),
            lettering: false,
            colours: &colours,
            subject: Subject::Person,
            disc: true,
            mark: None,
            beside: &[],
            room: Rect::FULL,
        });
        assert!(scheme.zones.is_empty());
        assert!(
            !scheme.shapes.iter().any(|shape| matches!(
                shape,
                SchemeShape::Rect {
                    paint: Paint::Ink,
                    ..
                }
            )),
            "no title is drawn"
        );
        let said = |room_for_title: bool| {
            framing.paragraph(&Said {
                subject: Subject::Person,
                lettering: room_for_title,
                room_for_title,
                accent: None,
                accent_line: None,
                disc: false,
                room: Rect::FULL,
            })
        };
        assert!(!said(false).contains("title"));
        assert!(said(true).contains("left 40%"));
    }

    /// Heroes after the first are drawn in their thirds, a far one smaller
    /// and whole, and only in a picture of a person (v0.254).
    #[test]
    fn heroes_beside_the_first_stand_in_their_thirds() {
        let framing = Layout::Centre.defaults();
        let colours = colours();
        let shape = Shape::parse("16:9").unwrap();
        let beside = [
            Spot {
                column: Column::Left,
                row: framing.row,
                scale: Scale::Smaller,
            },
            Spot {
                column: Column::Right,
                row: Row::Middle,
                scale: Scale::Far,
            },
        ];
        let drawn = |subject: Subject, beside: &[Spot]| {
            framing.scheme(Drawing {
                shape,
                lettering: true,
                colours: &colours,
                subject,
                disc: false,
                mark: None,
                beside,
                room: Rect::FULL,
            })
        };
        let alone = drawn(Subject::Person, &[]);
        let three = drawn(Subject::Person, &beside);
        let width = shape.scheme_width();
        assert_eq!(three.beside.len(), 2);
        let centre = |rect: &Rect| (rect.x + rect.w / 2.0) / width;
        assert!((centre(&three.beside[0]) - 0.26).abs() < 0.01, "{three:?}");
        assert!((centre(&three.beside[1]) - 0.74).abs() < 0.01, "{three:?}");
        assert!(three.beside[0].h < three.hero.h);
        assert!(
            three.beside[1].h < three.beside[0].h,
            "the far one is smaller"
        );
        assert_eq!(three.hero, alone.hero, "the first stands where it did");
        let figures = |scheme: &Scheme| {
            scheme
                .shapes
                .iter()
                .filter(|shape| {
                    matches!(
                        shape,
                        SchemeShape::Path {
                            paint: Paint::Figure,
                            ..
                        } | SchemeShape::Circle {
                            paint: Paint::Figure,
                            ..
                        } | SchemeShape::Ellipse {
                            paint: Paint::Figure,
                            ..
                        }
                    )
                })
                .count()
        };
        assert!(figures(&three) > figures(&alone), "{three:?}");
        assert_eq!(framing.open_thirds(), [Column::Left, Column::Right]);
        assert_eq!(
            Layout::EmblemRight.defaults().open_thirds(),
            [Column::Centre],
            "the left is the title's"
        );
        let thing = drawn(Subject::Object, &beside);
        assert_eq!(
            figures(&thing),
            figures(&drawn(Subject::Object, &[])),
            "a picture of a thing draws no one beside it"
        );
    }
}
