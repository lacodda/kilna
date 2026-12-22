//! The standard of a style's description (v1.7, ADR 0167): what a description
//! has to say for a generator to draw the same style twice.
//!
//! "Bold brush letters, expressive" is drawn a new way every time, because
//! everything it leaves out the generator decides anew. The standard names
//! what must not be left out: each part is a label the description carries
//! and the question it answers, in one order for every style of the type.
//!
//! Everything kilna ships is held to it by the gate in
//! `tests/style_standard.rs`. A person's own words are
//! not: the assistant is told the standard when it describes a style, and an
//! agent is told which parts its proposal leaves out.

/// One part of a standard: the label it stands under in a description, and
/// what is said there.
#[derive(Debug, PartialEq, Eq)]
pub struct Part {
    pub label: &'static str,
    pub asks: &'static str,
}

/// What a description of one type has to hold.
#[derive(Debug, PartialEq, Eq)]
pub struct Standard {
    /// What the description opens with, before its first part: the type's own
    /// word and one line naming the style.
    pub opens: &'static str,
    pub parts: &'static [Part],
    /// The least characters that can say all of it.
    pub at_least: usize,
}

/// The fewest words a part can answer in: "cut flat" leaves the serifs open,
/// "cut flat, no serifs" does not.
const WORDS: usize = 3;

const LETTERING: Standard = Standard {
    opens: "TYPOGRAPHY:",
    parts: &[
        Part {
            label: "Proportions",
            asks: "how wide, tall and heavy the letters stand, their case, which of them are larger",
        },
        Part {
            label: "Stroke",
            asks: "how thick the stroke is and how much it changes between its thick and its thin",
        },
        Part {
            label: "Terminals",
            asks: "how a stroke ends: serif, flat cut, round, point, torn, a drip, a swash",
        },
        Part {
            label: "Spacing",
            asks: "how close the letters stand, whether they touch, join or overlap",
        },
        Part {
            label: "Baseline",
            asks: "level, rising, arched, bouncing, vertical - and what stays upright",
        },
        Part {
            label: "Texture",
            asks: "the surface and the edges: ink, paint, metal, print wear, or none",
        },
        Part {
            label: "Colour",
            asks: "how colour lies on the letters - flat, gradient, outlined, lit - with its slots in brackets",
        },
        Part {
            label: "Never",
            asks: "what the style never has: the nearest wrong looks a generator slips into",
        },
    ],
    at_least: 500,
};

const IMAGE: Standard = Standard {
    opens: "STYLE:",
    parts: &[
        Part {
            label: "Medium",
            asks: "what it is made with and on: paint, film, print, thread, render",
        },
        Part {
            label: "Line",
            asks: "whether there are outlines, how thick and how even, and what an edge looks like without them",
        },
        Part {
            label: "Shading",
            asks: "how form is modelled: blended, stepped, hatched, dotted, or flat",
        },
        Part {
            label: "Palette",
            asks: "the colours by name, how many and how strong; an accent slot stays in its brackets",
        },
        Part {
            label: "Light",
            asks: "where it comes from, how hard it is, what the shadows do",
        },
        Part {
            label: "Texture",
            asks: "the grain, the surface and the wear of the medium",
        },
        Part {
            label: "Figures",
            asks: "how people and things are drawn in it: proportions, faces, how much detail - never who they are",
        },
        Part {
            label: "Space",
            asks: "depth and layout: flat or deep, how the ground is treated, how much stays empty",
        },
        Part {
            label: "Never",
            asks: "what the style never has: the nearest wrong looks a generator slips into",
        },
    ],
    at_least: 500,
};

/// The standard a type's descriptions are held to, where there is one.
pub fn of(type_key: &str) -> Option<&'static Standard> {
    match type_key {
        "typography" => Some(&LETTERING),
        "image-style" => Some(&IMAGE),
        _ => None,
    }
}

impl Standard {
    /// What `description` leaves out, in the words it is told in; empty where
    /// it holds the standard.
    pub fn lacks(&self, description: &str) -> Vec<String> {
        let mut lacks = Vec::new();
        let text = description.trim();
        if !text.starts_with(self.opens) {
            lacks.push(format!("the opening `{}`", self.opens));
        }
        let found: Vec<Option<usize>> = self
            .parts
            .iter()
            .map(|part| labelled(text, part.label))
            .collect();
        for (part, at) in self.parts.iter().zip(&found) {
            let Some(at) = *at else {
                lacks.push(format!("`{}:`", part.label));
                continue;
            };
            let from = at + part.label.len() + 1;
            let to = found
                .iter()
                .flatten()
                .copied()
                .filter(|other| *other > at)
                .min()
                .unwrap_or(text.len());
            if text[from..to].split_whitespace().count() < WORDS {
                lacks.push(format!("words under `{}:`", part.label));
            }
        }
        let order: Vec<usize> = found.iter().flatten().copied().collect();
        if !order.is_sorted() {
            lacks.push("the parts in their order".to_owned());
        }
        let long = text.chars().count();
        if long < self.at_least {
            lacks.push(format!(
                "length: {long} characters of at least {}",
                self.at_least
            ));
        }
        lacks
    }

    /// The standard as a person or a model is told it.
    pub fn told(&self) -> String {
        let mut told = format!(
            "Open with `{}` and one line naming the style, then every part under its own label, in this order:\n",
            self.opens
        );
        for part in self.parts {
            told.push_str(&format!("- `{}:` {}\n", part.label, part.asks));
        }
        told.push_str(&format!(
            "At least {} characters in all. Write what can be seen and measured, not how it feels; leave no part out - where a style has none of it, say so.",
            self.at_least
        ));
        told
    }
}

/// Where `label:` stands as a word of its own.
fn labelled(text: &str, label: &str) -> Option<usize> {
    let sought = format!("{label}:");
    text.match_indices(&sought).map(|(at, _)| at).find(|at| {
        text[..*at]
            .chars()
            .next_back()
            .is_none_or(char::is_whitespace)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn whole() -> String {
        let mut text = "TYPOGRAPHY: plain poster capitals. ".to_owned();
        for part in LETTERING.parts {
            text.push_str(&format!(
                "{}: said here at enough length to be drawn the same way every time it is asked for. ",
                part.label
            ));
        }
        text
    }

    #[test]
    fn a_whole_description_lacks_nothing() {
        assert_eq!(LETTERING.lacks(&whole()), Vec::<String>::new());
    }

    #[test]
    fn a_part_left_out_an_empty_one_and_a_short_text_are_each_named() {
        let without = whole().replace("Baseline:", "Line:");
        assert_eq!(LETTERING.lacks(&without), ["`Baseline:`"]);

        let said =
            "said here at enough length to be drawn the same way every time it is asked for.";
        let empty = whole().replacen(&format!("Texture: {said}"), "Texture: none.", 1);
        assert_eq!(LETTERING.lacks(&empty), ["words under `Texture:`"]);

        let short = LETTERING
            .parts
            .iter()
            .fold("TYPOGRAPHY: capitals.".to_owned(), |text, part| {
                format!("{text} {}: a b c.", part.label)
            });
        let lacks = LETTERING.lacks(&short);
        assert_eq!(lacks.len(), 1, "{lacks:?}");
        assert!(lacks[0].starts_with("length:"), "{lacks:?}");
    }

    #[test]
    fn the_opening_and_the_order_are_held_too() {
        let bare = whole().replace("TYPOGRAPHY: ", "");
        assert_eq!(LETTERING.lacks(&bare), ["the opening `TYPOGRAPHY:`"]);
        let turned = whole()
            .replace("Stroke:", "Held:")
            .replace("Never:", "Stroke:")
            .replace("Held:", "Never:");
        assert_eq!(LETTERING.lacks(&turned), ["the parts in their order"]);
    }
}
