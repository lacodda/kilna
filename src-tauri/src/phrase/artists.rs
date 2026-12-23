//! The names a generator refuses (v1.31).
//!
//! A music generator takes no artist's name in a style: the call is accepted
//! and both takes come back failed. An assistant is told so in its method; a
//! line written by hand was told nothing. This is the check in code, and it
//! has two answers. A name of the list is named with certainty. A word that
//! only looks like one - a phrase built around "in the style of", or an
//! ordinary word generators are known to take for an artist - is said to be
//! doubtful: the person knows whether it is a name, and kilna does not.
//!
//! A band called by an ordinary word is not on the list: "queen", "cream" and
//! "air" are words of a sound long before they are names in it, and a warning
//! that is wrong most of the time teaches the person to read past it.

/// Names no style says by chance, as phrases are compared: lower case, a
/// hyphen a space.
const NAMES: &[&str] = &[
    "abba",
    "ac dc",
    "adele",
    "aerosmith",
    "alanis morissette",
    "alice in chains",
    "alla pugacheva",
    "amy winehouse",
    "aphex twin",
    "arcade fire",
    "arctic monkeys",
    "ariana grande",
    "aukcyon",
    "auktyon",
    "autechre",
    "avicii",
    "bad bunny",
    "beastie boys",
    "beatles",
    "bee gees",
    "beethoven",
    "beyonce",
    "beyoncé",
    "billie eilish",
    "billie holiday",
    "bjork",
    "björk",
    "black sabbath",
    "blackpink",
    "boards of canada",
    "bob dylan",
    "bob marley",
    "bon iver",
    "bon jovi",
    "bowie",
    "brian eno",
    "bring me the horizon",
    "britney spears",
    "bruce springsteen",
    "bruno mars",
    "bts",
    "carpenter brut",
    "chemical brothers",
    "childish gambino",
    "chopin",
    "coldplay",
    "cocteau twins",
    "crystal castles",
    "daft punk",
    "david bowie",
    "dead can dance",
    "debussy",
    "deftones",
    "depeche mode",
    "drake",
    "dua lipa",
    "duran duran",
    "ed sheeran",
    "einsturzende neubauten",
    "ella fitzgerald",
    "elliott smith",
    "elton john",
    "elvis presley",
    "eminem",
    "ennio morricone",
    "enya",
    "evanescence",
    "fatboy slim",
    "fever ray",
    "finneas",
    "fleetwood mac",
    "florence and the machine",
    "foo fighters",
    "frank ocean",
    "frank sinatra",
    "freddie mercury",
    "gorillaz",
    "grimes",
    "guns n roses",
    "hans zimmer",
    "harry styles",
    "hozier",
    "iggy pop",
    "imagine dragons",
    "iron maiden",
    "james blake",
    "james brown",
    "janis joplin",
    "jay z",
    "jean michel jarre",
    "jeff buckley",
    "jimi hendrix",
    "joan baez",
    "johann johannsson",
    "johnny cash",
    "joni mitchell",
    "joy division",
    "justin bieber",
    "kanye west",
    "kate bush",
    "katy perry",
    "kavinsky",
    "kendrick lamar",
    "king crimson",
    "kino band",
    "korn",
    "kraftwerk",
    "kurt cobain",
    "lady gaga",
    "lana del rey",
    "led zeppelin",
    "leonard cohen",
    "limp bizkit",
    "linkin park",
    "lorde",
    "louis armstrong",
    "ludovico einaudi",
    "m83",
    "madonna",
    "marilyn manson",
    "massive attack",
    "max richter",
    "metallica",
    "michael jackson",
    "miles davis",
    "mitski",
    "mogwai",
    "molchat doma",
    "morrissey",
    "motorhead",
    "mozart",
    "my bloody valentine",
    "nick cave",
    "nick drake",
    "nils frahm",
    "nina simone",
    "nine inch nails",
    "nirvana",
    "notorious b i g",
    "olafur arnalds",
    "ólafur arnalds",
    "olivia rodrigo",
    "ozzy osbourne",
    "pantera",
    "patti smith",
    "paul mccartney",
    "pearl jam",
    "perturbator",
    "philip glass",
    "phoebe bridgers",
    "pink floyd",
    "pj harvey",
    "portishead",
    "post malone",
    "radiohead",
    "rage against the machine",
    "rammstein",
    "ramones",
    "ray charles",
    "red hot chili peppers",
    "rihanna",
    "robert smith",
    "rolling stones",
    "sam smith",
    "sex pistols",
    "shakira",
    "shortparis",
    "sigur ros",
    "sigur rós",
    "simon and garfunkel",
    "siouxsie",
    "skrillex",
    "slipknot",
    "smashing pumpkins",
    "snoop dogg",
    "sonic youth",
    "soundgarden",
    "steve reich",
    "stevie nicks",
    "stevie wonder",
    "stravinsky",
    "sufjan stevens",
    "system of a down",
    "talking heads",
    "tame impala",
    "taylor swift",
    "tchaikovsky",
    "the cranberries",
    "the smiths",
    "the strokes",
    "the weeknd",
    "thom yorke",
    "tina turner",
    "tom waits",
    "travis scott",
    "tupac",
    "tyler the creator",
    "van halen",
    "vangelis",
    "velvet underground",
    "viktor tsoi",
    "vivaldi",
    "white stripes",
    "whitney houston",
    "woodkid",
    "wu tang clan",
    "yann tiersen",
    "zemfira",
    "zz top",
    "земфира",
    "молчат дома",
    "виктор цой",
    "пугачёва",
    "шортпарис",
];

/// Ordinary words a generator has refused as an artist's name: the call went
/// through and both takes failed for "swift" as a tempo, "sugarcane" as a
/// place and "lali" as a drum.
const MISTAKEN: &[&str] = &["lali", "sugarcane", "swift"];

/// The words a name follows when somebody is asked to sound like it.
const LIKE: &[&str] = &[
    "in the style of ",
    "in the vein of ",
    "inspired by ",
    "sounds like ",
    "sounding like ",
    "reminiscent of ",
    "a la ",
    "à la ",
];

/// What a phrase says that a generator may take for an artist's name.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, ts_rs::TS)]
pub struct NamedArtist {
    /// The words, as the phrase writes them.
    pub said: String,
    /// Whether it is one: false for a word that is only taken for a name.
    pub sure: bool,
}

/// The first name `phrase` says, a certain one before a doubtful one.
pub fn named(phrase: &str) -> Option<NamedArtist> {
    // Word by word, each beside the word as written, so what is said back is
    // the person's own spelling.
    let words: Vec<(String, &str)> = phrase
        .split(|c: char| c.is_whitespace() || matches!(c, '-' | '\u{2010}' | '\u{2011}' | '/'))
        .map(|word| (super::key_of(bare(word)), bare(word)))
        .filter(|(key, _)| !key.is_empty())
        .collect();
    let find = |name: &str| -> Option<String> {
        let wanted: Vec<&str> = name.split(' ').collect();
        words
            .windows(wanted.len())
            .find(|run| run.iter().zip(&wanted).all(|((key, _), one)| key == one))
            .map(|run| {
                run.iter()
                    .map(|(_, word)| *word)
                    .collect::<Vec<_>>()
                    .join(" ")
            })
    };
    // The longest first: "nick drake" is one name and not a "drake".
    if let Some(said) = NAMES
        .iter()
        .filter_map(|name| find(name).map(|said| (name.len(), said)))
        .max_by_key(|(length, _)| *length)
        .map(|(_, said)| said)
    {
        return Some(NamedArtist { said, sure: true });
    }
    if let Some(said) = MISTAKEN.iter().find_map(|word| find(word)) {
        return Some(NamedArtist { said, sure: false });
    }
    let lower = phrase.to_lowercase();
    LIKE.iter().find_map(|opening| {
        let at = lower.find(opening)?;
        // Lower case may be of another length than the phrase itself.
        let rest = phrase.get(at + opening.len()..)?.trim();
        rest.starts_with(char::is_uppercase).then(|| NamedArtist {
            said: rest.to_owned(),
            sure: false,
        })
    })
}

/// The first name `text` says for certain, wherever in it.
pub fn in_text(text: &str) -> Option<String> {
    super::pieces(text)
        .iter()
        .filter_map(|piece| named(piece.text))
        .find(|one| one.sure)
        .map(|one| one.said)
}

/// A word without the possessive and the punctuation around it.
fn bare(word: &str) -> &str {
    let word = word.trim_matches(|c: char| !c.is_alphanumeric());
    word.strip_suffix("'s")
        .or_else(|| word.strip_suffix("’s"))
        .or_else(|| word.strip_suffix("esque"))
        .unwrap_or(word)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(phrase: &str) -> Option<(String, bool)> {
        named(phrase).map(|one| (one.said, one.sure))
    }

    #[test]
    fn a_name_is_found_however_it_is_written() {
        for phrase in [
            "Radiohead-style guitars",
            "radiohead's glitches",
            "a RADIOHEAD mood",
        ] {
            assert!(said(phrase).is_some_and(|(_, sure)| sure), "{phrase}");
        }
        assert_eq!(
            said("vocals like Nick Drake"),
            Some(("Nick Drake".into(), true)),
            "the whole name, not the shorter one inside it"
        );
    }

    #[test]
    fn a_word_that_only_looks_like_a_name_is_doubtful() {
        assert_eq!(said("swift strings"), Some(("swift".into(), false)));
        assert_eq!(
            said("ballad in the style of Orla Finch"),
            Some(("Orla Finch".into(), false))
        );
    }

    #[test]
    fn the_words_of_a_sound_are_no_names() {
        for phrase in [
            "moderate tempo",
            "cream-smooth vocal",
            "in the style of a sea shanty",
            "swiftly rising strings",
            "queen of the ballroom",
        ] {
            assert_eq!(said(phrase), None, "{phrase}");
        }
    }

    /// Nothing kilna ships for a sound may trip its own check.
    #[test]
    fn no_shipped_phrase_says_a_name() {
        for profile in crate::profile::builtin().unwrap() {
            let types: Vec<&str> = profile
                .config
                .compose
                .iter()
                .flat_map(|c| c.types())
                .collect();
            for brick in &profile.style_set {
                if types.contains(&brick.type_key.as_str()) {
                    assert_eq!(named(&brick.description), None, "{}", brick.key);
                }
            }
        }
    }
}
