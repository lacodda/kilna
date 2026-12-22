//! The facets of a style (v1.0, ADR 0165): what it is found by.
//!
//! A family is the one drawer a style lies in; a facet is anything true of
//! it. A neon lettering is of the eighties, of clubs, made of light, and
//! holds in Cyrillic - four ways to reach it, and no drawer has room for
//! them. Each is an `axis:value` tag of the vocabulary below and of nothing
//! else: a word typed a little apart from the one beside it would narrow to
//! nothing, silently.

use serde::{Deserialize, Deserializer};

use crate::error::{Error, Result};

/// The axes in the order the window asks them, each with its values in the
/// order they are offered. A value stands under one axis only, so it can be
/// said without it. `src/lib/facets.ts` mirrors this list, and a test there
/// holds the two together.
pub const AXES: [(&str, &[&str]); 4] = [
    (
        "era",
        &[
            "ancient",
            "medieval",
            "early-modern",
            "19c",
            "1900s",
            "1920s",
            "1930s",
            "1940s",
            "1950s",
            "1960s",
            "1970s",
            "1980s",
            "1990s",
            "2000s",
            "2010s",
            "2020s",
        ],
    ),
    (
        "genre",
        &[
            "abstract",
            "action",
            "advertising",
            "ambient",
            "bright",
            "calm",
            "children",
            "cinema",
            "city",
            "classical",
            "club",
            "dark",
            "documentary",
            "editorial",
            "electronic",
            "everyday",
            "experimental",
            "fantasy",
            "fashion",
            "folk",
            "hip-hop",
            "horror",
            "industrial",
            "interior",
            "jazz",
            "luxury",
            "melancholic",
            "metal",
            "minimal",
            "music",
            "nature",
            "noir",
            "nostalgic",
            "pop",
            "portrait",
            "propaganda",
            "punk",
            "rock",
            "romance",
            "sacred",
            "sci-fi",
            "scientific",
            "soul",
            "street",
            "surreal",
            "tattoo",
            "tender",
            "tense",
            "travel",
        ],
    ),
    (
        "technique",
        &[
            "3d",
            "animation",
            "arrangement",
            "bass",
            "body",
            "brush",
            "camera",
            "carving",
            "collage",
            "craft",
            "digital",
            "drawing",
            "drum-machine",
            "drums",
            "effects",
            "fabric",
            "film",
            "flat",
            "glitch",
            "gradient",
            "guitar",
            "ink",
            "keys",
            "layout",
            "lens",
            "light",
            "live-room",
            "machine",
            "material",
            "metalwork",
            "mosaic",
            "natural-light",
            "orchestra",
            "ornament",
            "painting",
            "paper",
            "pen",
            "photo",
            "practical-light",
            "print",
            "sampling",
            "stencil",
            "studio-light",
            "synth",
            "tape",
            "type",
            "voice",
            "water",
            "weather",
        ],
    ),
    ("script", &["cyrillic", "latin"]),
];

/// The place of a facet in the vocabulary; nothing for a tag not in it.
fn place(tag: &str) -> Option<(usize, usize)> {
    let (axis, value) = tag.split_once(':')?;
    let at = AXES.iter().position(|(key, _)| *key == axis)?;
    let value = AXES[at].1.iter().position(|one| *one == value)?;
    Some((at, value))
}

fn ordered(mut facets: Vec<String>) -> Vec<String> {
    facets.sort_by_key(|tag| place(tag));
    facets.dedup();
    facets
}

fn tidy(facets: &[String]) -> impl Iterator<Item = String> + '_ {
    facets
        .iter()
        .map(|tag| tag.trim().to_lowercase())
        .filter(|tag| !tag.is_empty())
}

/// Facets as a gesture writes them: in lower case, once each, in the
/// vocabulary's order, and refused when one is not in it.
pub fn checked(facets: &[String]) -> Result<Vec<String>> {
    let facets: Vec<String> = tidy(facets).collect();
    if let Some(unknown) = facets.iter().find(|tag| place(tag).is_none()) {
        return Err(Error::refused("style.unknownFacet").param("value", unknown.clone()));
    }
    Ok(ordered(facets))
}

/// The facets of a list this version knows, and the ones it does not: a pack
/// written for a newer vocabulary, or an agent's guess, loses the word and
/// not the style.
pub fn split(facets: &[String]) -> (Vec<String>, Vec<String>) {
    let (known, unknown) = tidy(facets).partition(|tag| place(tag).is_some());
    (ordered(known), unknown)
}

/// The known facets of a pack's brick, as its file is read.
pub fn known<'de, D: Deserializer<'de>>(from: D) -> std::result::Result<Vec<String>, D::Error> {
    Ok(split(&Vec::<String>::deserialize(from)?).0)
}

/// As the column holds them: nothing while there are none.
pub fn stored(facets: &[String]) -> Result<Option<String>> {
    Ok(if facets.is_empty() {
        None
    } else {
        Some(serde_json::to_string(facets)?)
    })
}

/// Whether a style answers a narrowing: any of the values asked on an axis,
/// and every axis asked.
pub fn answers(facets: &[String], asked: &[String]) -> bool {
    AXES.iter().all(|(axis, _)| {
        let mut of_axis = asked
            .iter()
            .filter(|tag| tag.split(':').next() == Some(*axis))
            .peekable();
        of_axis.peek().is_none() || of_axis.any(|tag| facets.contains(tag))
    })
}

/// What a shipped style of this type lacks of its facets, said for the tests
/// that hold the set and the packs to them; nothing when it has all it owes.
#[cfg(test)]
pub fn lacking(type_key: &str, facets: &[String]) -> Option<&'static str> {
    let of = |axis: &str| {
        facets
            .iter()
            .filter(|tag| tag.split(':').next() == Some(axis))
            .count()
    };
    if facets.is_empty() {
        return Some("has no facets");
    }
    if checked(facets).ok().as_deref() != Some(facets) {
        return Some("has a facet out of the vocabulary or out of its order");
    }
    if ["image-style", "typography"].contains(&type_key) && of("technique") == 0 {
        return Some("does not say its technique");
    }
    if type_key == "typography" && of("script") != 1 {
        return Some("does not say whether it holds in Cyrillic");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tags(list: &[&str]) -> Vec<String> {
        list.iter().map(|tag| (*tag).to_owned()).collect()
    }

    #[test]
    fn a_value_stands_under_one_axis() {
        let mut seen: Vec<&str> = Vec::new();
        for value in AXES.iter().flat_map(|(_, values)| values.iter()) {
            assert!(!seen.contains(value), "{value} is on two axes");
            seen.push(value);
        }
    }

    #[test]
    fn facets_are_written_in_the_vocabularys_order_and_once() {
        assert_eq!(
            checked(&tags(&[
                " Script:Cyrillic",
                "era:1980s",
                "",
                "genre:club",
                "era:1980s"
            ]))
            .unwrap(),
            tags(&["era:1980s", "genre:club", "script:cyrillic"])
        );
        for wrong in ["club", "genre:1980s", "size:big"] {
            assert_eq!(
                checked(&tags(&[wrong]))
                    .unwrap_err()
                    .refusal()
                    .map(|r| r.code),
                Some("style.unknownFacet"),
                "{wrong}"
            );
        }
        assert_eq!(
            split(&tags(&["genre:club", "genre:vaporwave"])),
            (tags(&["genre:club"]), tags(&["genre:vaporwave"]))
        );
    }

    #[test]
    fn a_narrowing_takes_any_value_of_an_axis_and_every_axis() {
        let neon = tags(&["era:1980s", "genre:club", "technique:light"]);
        assert!(answers(&neon, &[]));
        assert!(answers(&neon, &tags(&["era:1970s", "era:1980s"])));
        assert!(answers(&neon, &tags(&["era:1980s", "genre:club"])));
        assert!(!answers(&neon, &tags(&["era:1980s", "genre:noir"])));
        assert!(!answers(&neon, &tags(&["script:cyrillic"])));
    }
}
