//! The frame of a work that plays under one picture for its whole length.
//!
//! An audio release on a video platform is a track with a picture on it: one
//! still that stays on screen for the whole song, and a short loop of what
//! moves in it - a leaf drifting across, dust turning in a beam - repeated end
//! to end. The still and what must stay out of it are text a person writes.
//! The loop is written from settings rather than typed: how long one turn
//! runs, whether the camera holds still, whether the last frame meets the
//! first. Those are not words of a craft but facts of a loop, which is why the
//! frame's shape is the application's and not the profile's (the owner's
//! decision of 2026-09-27: the frame is built in, the way a cover's layout is -
//! ADR 0046). A kind says only whether its works have one (`WorkKind::frame`).

use serde::{Deserialize, Serialize};

/// How long one turn of a loop runs when nobody has said: long enough for a
/// leaf to cross the frame, short enough to join without a visible seam.
pub const DEFAULT_SECONDS: u32 = 6;

/// The most movements one loop is built from (v0.134): past five a loop is
/// a scene, and a generator follows none of them well.
pub const MOST_MOVEMENTS: usize = 5;

/// The movements a loop is written from: their descriptions, in the order
/// they were picked, and whether one of them moves the camera.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Movements {
    pub said: Vec<String>,
    /// A movement the contracts let in provides `camera:moving` (v0.215).
    pub camera_moves: bool,
}

/// The lengths a loop may run, in seconds. A generator makes clips of a few
/// seconds; a turn shorter than two reads as a stutter and one longer than
/// twenty is a scene, not a loop.
pub const SECONDS: std::ops::RangeInclusive<u32> = 2..=20;

/// A work's frame: the still, the loop, and what to keep out of both.
///
/// Every part has a value even before anything is written - the loop's
/// settings start at what a loop under a song nearly always is (six seconds,
/// a camera that does not move, a seamless join) - so a frame read from `{}`
/// is a frame, not an absence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(default)]
pub struct Frame {
    /// The picture that stands for the whole track: who or what, where, the
    /// light, the lens, the mood.
    pub still: String,
    /// What moves in it, round and round - the one thing alive in a picture
    /// that otherwise holds still.
    pub motion: String,
    /// How long one turn of the loop runs.
    pub seconds: u32,
    /// The camera does not move: no push-in, no drift, no shake.
    pub still_camera: bool,
    /// The last frame matches the first, so the loop can repeat for the whole
    /// track without a jump.
    pub seamless: bool,
    /// What must not appear in the still or the loop.
    pub negative: String,
    /// Whether the still is built from the cover's concept without its
    /// words - the idea, the hero, the style, the ground, the mark - with the
    /// still's text added after it as the person's own words; or is the still
    /// as written, whole (v0.88). Absent - every frame written before - it is
    /// built when nobody wrote a still, and theirs when somebody did: see
    /// [`Frame::from_cover`]. A flag rather than a word, so the search, which
    /// reads a frame's words, does not find "cover" in every frame.
    pub built: Option<bool>,
    /// The frame's own layout, when it is built from the cover and a
    /// different one suits a picture with no words on it: absent, the
    /// cover's; `Some(None)` - written `"none"` - no built frame at all where
    /// the cover has one (v0.174), the still staged by its scene alone.
    ///
    /// Not `null` for none, as the hero and the accent are: every frame
    /// since v0.88 was written with `"framing": null` for the cover's, in
    /// the work's row, the log an undo replays, chat proposals and parcels,
    /// and that `null` keeps meaning the cover's (ADR 0093).
    #[serde(with = "own_framing")]
    #[ts(as = "Option<own_framing::Written>")]
    pub framing: Option<Option<crate::cover::Framing>>,
    /// What the frame does differently from the cover it is built from
    /// (v0.134, FR-07 7.2): each absent part is the cover's.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub subject: Option<crate::cover::Subject>,
    /// Its own heroes - an empty list for none where the cover has some.
    /// Before v0.254 one, under `hero`, or `null` for none: read as a list.
    #[serde(
        default,
        alias = "hero",
        deserialize_with = "crate::cover::own_heroes_written",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub heroes: Option<Vec<crate::cover::Hero>>,
    /// Its own bricks, the whole set: the cover's are copied in to start from.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub bricks: Option<crate::cover::Bricks>,
    /// Its own accent - or `null` for none.
    #[serde(
        default,
        deserialize_with = "crate::reversal::nullable",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub accent: Option<Option<crate::cover::Swatch>>,
    /// What its background is to it: a palette or the whole flat ground.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub ground: Option<crate::cover::Ground>,
    /// Whether its accent stands as a flat disc behind the subject (v1.36),
    /// as a scene's may: a cover's disc under a title can crowd a still that
    /// has none, and the other way round.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub disc: Option<bool>,
    /// The movements of the loop, by brick id, from the dictionary's Motion
    /// branch (v0.134): up to [`MOST_MOVEMENTS`], read against the picture
    /// and each other by their contracts, and written before the person's
    /// own words for what moves.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<String>>")]
    pub motion_bricks: Vec<String>,
}

/// A frame's own layout as it is stored: `null` for the cover's, `"none"`
/// for no built frame, a layout for its own (ADR 0093).
mod own_framing {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use crate::cover::Framing;

    /// The word that says "no built frame".
    const NONE: &str = "none";

    /// How the window reads a frame's own layout: a layout, or the word.
    /// The shape alone - a value is written by [`serialize`].
    #[allow(dead_code)]
    #[derive(Serialize, ts_rs::TS)]
    #[serde(untagged)]
    #[ts(rename = "FrameLayout")]
    pub enum Written {
        None(NoLayout),
        Own(Framing),
    }

    /// The word "none", as a type of its own for the window.
    #[allow(dead_code)]
    #[derive(Serialize, ts_rs::TS)]
    #[serde(rename_all = "camelCase")]
    #[ts(rename = "FrameNoLayout")]
    pub enum NoLayout {
        None,
    }

    pub fn serialize<S: Serializer>(
        value: &Option<Option<Framing>>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        match value {
            None => serializer.serialize_none(),
            Some(None) => serializer.serialize_str(NONE),
            Some(Some(framing)) => framing.serialize(serializer),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<Option<Framing>>, D::Error> {
        match serde_json::Value::deserialize(deserializer)? {
            serde_json::Value::Null => Ok(None),
            serde_json::Value::String(word) if word == NONE => Ok(Some(None)),
            serde_json::Value::String(word) => Err(serde::de::Error::custom(format!(
                "a frame's layout is a layout, `{NONE}` or null, not `{word}`"
            ))),
            value => Framing::deserialize(value)
                .map(|framing| Some(Some(framing)))
                .map_err(serde::de::Error::custom),
        }
    }
}

impl Default for Frame {
    fn default() -> Self {
        Self {
            still: String::new(),
            motion: String::new(),
            seconds: DEFAULT_SECONDS,
            still_camera: true,
            seamless: true,
            negative: String::new(),
            built: None,
            framing: None,
            subject: None,
            heroes: None,
            bricks: None,
            accent: None,
            ground: None,
            disc: None,
            motion_bricks: Vec::new(),
        }
    }
}

/// The frame as it is copied into a generator: three blocks, each pasted into
/// its own box - the picture, the motion made from it, what to keep out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct FramePrompts {
    /// The still, as written.
    pub still: String,
    /// The loop, written from its settings around what moves.
    #[serde(rename = "loop")]
    pub loop_: String,
    /// What to keep out, as written.
    pub negative: String,
}

impl Frame {
    /// Whether a person has written anything into the frame yet: the
    /// settings alone are not a frame anyone asked for.
    pub fn is_written(&self) -> bool {
        !(self.still.trim().is_empty()
            && self.motion.trim().is_empty()
            && self.negative.trim().is_empty())
    }

    /// Whether the still is built from the cover. A frame that never said -
    /// written before v0.88 - is built from the cover unless a person wrote
    /// its still, which stays theirs.
    pub fn from_cover(&self) -> bool {
        self.built.unwrap_or_else(|| self.still.trim().is_empty())
    }

    /// The loop's length, held to the lengths a loop may run.
    pub fn seconds(&self) -> u32 {
        self.seconds.clamp(*SECONDS.start(), *SECONDS.end())
    }

    /// The frame as three blocks to copy.
    ///
    /// The loop is the one block the application writes: what moves is the
    /// person's, the rest follows from the settings, in the generator's
    /// English - a still camera and a seamless join are instructions a model
    /// reads, not a mood it guesses from the picture. A loop with nothing
    /// named to move still breathes: an empty motion is the light, barely,
    /// rather than a sentence with a hole in it.
    pub fn prompts(&self) -> FramePrompts {
        self.prompts_with(&Movements::default())
    }

    /// The cover a frame built from `cover` is drawn from: the cover with
    /// the frame's own parts over it.
    pub fn over(&self, cover: &crate::cover::Cover) -> crate::cover::Cover {
        let mut own = cover.clone();
        if let Some(framing) = self.framing {
            own.framing = framing;
        }
        if let Some(subject) = self.subject {
            own.staging.subject = Some(subject);
        }
        if let Some(heroes) = &self.heroes {
            own.heroes.clone_from(heroes);
        }
        if let Some(bricks) = &self.bricks {
            own.bricks = bricks.clone();
        }
        if let Some(accent) = &self.accent {
            own.accent = accent.clone();
        }
        if let Some(ground) = self.ground {
            own.staging.ground = ground;
        }
        if let Some(disc) = self.disc {
            own.staging.disc = disc;
        }
        own
    }

    /// The frame as three blocks, the loop written from `movements` - the
    /// descriptions of the movements the contracts let in, in their order -
    /// and then the person's own words for what moves.
    pub fn prompts_with(&self, movements: &Movements) -> FramePrompts {
        let mut said: Vec<String> = movements
            .said
            .iter()
            .map(|text| {
                let text = text.trim();
                let text = text.strip_prefix("MOTION:").unwrap_or(text).trim();
                text.trim_end_matches('.').to_owned()
            })
            .filter(|text| !text.is_empty())
            .collect();
        let own = self.motion.trim().trim_end_matches('.');
        if !own.is_empty() {
            said.push(own.to_owned());
        }
        let motion = if said.is_empty() {
            "barely noticeable breathing of the light".to_owned()
        } else {
            said.join("; ")
        };
        let mut sentences = vec![format!("LOOP ({} s): {motion}.", self.seconds())];
        if self.still_camera {
            sentences.push("The camera does not move at all.".to_owned());
        }
        if self.seamless {
            sentences.push(
                "Seamless loop: the last frame matches the first exactly, so it can repeat for the whole track."
                    .to_owned(),
            );
        }
        // A camera that moves may be made of a zoom - a dolly zoom is one -
        // and a loop that forbade it would contradict its own movement.
        sentences.push(
            if movements.camera_moves {
                "Keep every other element of the picture still; no cuts, no new objects."
            } else {
                "Keep every other element of the picture still; no cuts, no zoom, no new objects."
            }
            .to_owned(),
        );
        FramePrompts {
            still: self.still.trim().to_owned(),
            loop_: sentences.join(" "),
            negative: self.negative.trim().to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame's own hero before v0.254 - one, or `null` for none where the
    /// cover has some - reads as a list; absent, the cover's stand.
    #[test]
    fn a_frame_of_one_own_hero_reads_as_a_list_of_it() {
        let absent: Frame = serde_json::from_str("{}").unwrap();
        assert_eq!(absent.heroes, None);
        let none: Frame = serde_json::from_str(r#"{"hero":null}"#).unwrap();
        assert_eq!(none.heroes, Some(Vec::new()));
        let one: Frame =
            serde_json::from_str(r#"{"hero":{"card":"keeper","references":true}}"#).unwrap();
        assert_eq!(
            one.heroes.as_deref().map(|heroes| heroes.len()),
            Some(1),
            "{one:?}"
        );
        let written = serde_json::to_value(&none).unwrap();
        assert_eq!(written["heroes"], serde_json::json!([]));
        assert!(written.get("hero").is_none());

        let cover = crate::cover::Cover {
            heroes: vec![crate::cover::Hero {
                card: "keeper".into(),
                ..crate::cover::Hero::default()
            }],
            ..crate::cover::Cover::default()
        };
        assert!(
            none.over(&cover).heroes.is_empty(),
            "none where the cover has one"
        );
        assert_eq!(absent.over(&cover).heroes, cover.heroes, "the cover's");
    }

    #[test]
    fn a_frames_disc_is_the_covers_until_it_has_its_own() {
        let mut cover = crate::cover::Cover::default();
        cover.staging.disc = true;
        let frame: Frame = serde_json::from_str("{}").unwrap();
        assert!(frame.over(&cover).staging.disc, "the cover's");
        let own: Frame = serde_json::from_str(r#"{"disc":false}"#).unwrap();
        assert!(!own.over(&cover).staging.disc, "its own");
        cover.staging.disc = false;
        let own: Frame = serde_json::from_str(r#"{"disc":true}"#).unwrap();
        assert!(own.over(&cover).staging.disc);
        assert_eq!(serde_json::to_value(&own).unwrap()["disc"], true);
    }

    #[test]
    fn a_frame_read_from_nothing_starts_at_what_a_loop_under_a_song_is() {
        let frame: Frame = serde_json::from_str("{}").unwrap();
        assert_eq!(frame, Frame::default());
        assert_eq!(frame.seconds, 6);
        assert!(frame.still_camera && frame.seamless);
        assert!(!frame.is_written(), "settings alone are not a frame");
    }

    #[test]
    fn the_loop_is_written_from_what_moves_and_the_settings() {
        let frame = Frame {
            motion: "autumn leaves drift across the window.".into(),
            seconds: 8,
            ..Frame::default()
        };

        let prompts = frame.prompts();

        assert!(
            prompts
                .loop_
                .starts_with("LOOP (8 s): autumn leaves drift across the window."),
            "{}",
            prompts.loop_
        );
        assert!(prompts.loop_.contains("The camera does not move at all."));
        assert!(prompts.loop_.contains("Seamless loop"));
    }

    #[test]
    fn the_loop_says_the_movements_first_and_the_own_words_after() {
        let frame = Frame {
            motion: "a curtain stirs.".into(),
            seconds: 8,
            ..Frame::default()
        };
        let prompts = frame.prompts_with(&Movements {
            said: vec![
                "MOTION: steady rain falls straight down; the rest of the frame stays still."
                    .into(),
                "MOTION: the subject blinks once every five seconds.".into(),
            ],
            camera_moves: false,
        });
        assert!(
            prompts.loop_.starts_with(
                "LOOP (8 s): steady rain falls straight down; the rest of the frame stays still; the subject blinks once every five seconds; a curtain stirs."
            ),
            "{}",
            prompts.loop_
        );
    }

    /// Each setting says its sentence and nothing else does: a camera allowed
    /// to move is not told to hold still, and a loop allowed to jump is not
    /// promised a seamless join.
    #[test]
    fn a_setting_turned_off_takes_its_sentence_with_it() {
        let frame = Frame {
            motion: "rain on the glass".into(),
            still_camera: false,
            seamless: false,
            ..Frame::default()
        };

        let prompts = frame.prompts();

        assert!(!prompts.loop_.contains("camera does not move"));
        assert!(!prompts.loop_.contains("Seamless"));
        assert!(prompts.loop_.contains("rain on the glass"));
    }

    /// A loop whose camera moves is not told to keep from zooming: a dolly
    /// zoom is made of one (v0.215). A loop whose camera holds still is.
    #[test]
    fn a_moving_camera_is_not_forbidden_its_zoom() {
        let frame = Frame {
            still_camera: false,
            ..Frame::default()
        };
        let moving = frame.prompts_with(&Movements {
            said: vec!["MOTION: the camera dollies in while zooming out.".into()],
            camera_moves: true,
        });
        assert!(!moving.loop_.contains("no zoom"), "{}", moving.loop_);
        assert!(
            moving.loop_.contains("no cuts, no new objects"),
            "{}",
            moving.loop_
        );
        let held = frame.prompts_with(&Movements {
            said: vec!["MOTION: rain falls.".into()],
            camera_moves: false,
        });
        assert!(held.loop_.contains("no zoom"), "{}", held.loop_);
    }

    #[test]
    fn a_loop_with_nothing_named_to_move_still_breathes() {
        let prompts = Frame::default().prompts();
        assert!(
            prompts
                .loop_
                .contains("barely noticeable breathing of the light"),
            "an empty motion is a sentence, not a hole: {}",
            prompts.loop_
        );
    }

    /// A frame that never said where its still comes from keeps a still a
    /// person wrote, and is built from the cover otherwise; one that says is
    /// taken at its word.
    #[test]
    fn a_frame_is_built_from_the_cover_unless_its_still_was_written() {
        assert!(Frame::default().from_cover());
        let written = Frame {
            still: "a lamp on a windowsill".into(),
            ..Frame::default()
        };
        assert!(!written.from_cover());
        let told = Frame {
            built: Some(true),
            ..written.clone()
        };
        assert!(told.from_cover());
        let own = Frame {
            built: Some(false),
            ..Frame::default()
        };
        assert!(!own.from_cover());
    }

    /// `null` - what every frame since v0.88 was written with - is the
    /// cover's layout, `"none"` is no built frame, and a layout is the
    /// frame's own; each is written back as it was read (ADR 0093).
    #[test]
    fn a_frames_layout_is_the_covers_its_own_or_none() {
        use crate::cover::framing::Layout;

        let stored: Frame = serde_json::from_str(r#"{"framing": null}"#).unwrap();
        assert_eq!(stored.framing, None, "null stays the cover's");
        let absent: Frame = serde_json::from_str("{}").unwrap();
        assert_eq!(absent.framing, None);
        let none: Frame = serde_json::from_str(r#"{"framing": "none"}"#).unwrap();
        assert_eq!(none.framing, Some(None));
        let own = Frame {
            framing: Some(Some(Layout::Figure.defaults())),
            ..Frame::default()
        };
        for frame in [Frame::default(), none.clone(), own.clone()] {
            let written = serde_json::to_string(&frame).unwrap();
            assert_eq!(serde_json::from_str::<Frame>(&written).unwrap(), frame);
        }
        assert!(serde_json::from_str::<Frame>(r#"{"framing": "nothing"}"#).is_err());

        let cover = crate::cover::Cover {
            framing: Some(Layout::Poster.defaults()),
            ..crate::cover::Cover::default()
        };
        assert_eq!(
            Frame::default().over(&cover).framing,
            cover.framing,
            "the cover's"
        );
        assert_eq!(none.over(&cover).framing, None, "no frame where it has one");
        assert_eq!(
            own.over(&cover).framing.map(|framing| framing.layout),
            Some(Layout::Figure)
        );
    }

    #[test]
    fn a_length_outside_what_a_loop_can_be_is_held_to_it() {
        let long = Frame {
            seconds: 90,
            ..Frame::default()
        };
        let none = Frame {
            seconds: 0,
            ..Frame::default()
        };
        assert_eq!(long.seconds(), 20);
        assert_eq!(none.seconds(), 2);
        assert!(long.prompts().loop_.starts_with("LOOP (20 s)"));
    }
}
