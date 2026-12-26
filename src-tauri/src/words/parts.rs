//! The parts of a song by the names its text gives them: `[Verse 2]`,
//! `[Chorus: louder]`, `[Припев]`.
//!
//! Square brackets hold directions too - `[Guitar stab]`, `[whispered]` - and
//! those stand in the middle of a part without ending it. So a name is known by
//! its word, and what is no known name is a direction, unless the text knows no
//! other names: then its own are taken for what they are.

use super::plain;

/// The part a song comes back to, and what leads into it and out of it.
const REFRAIN: [&str; 12] = [
    "chorus",
    "prechorus",
    "postchorus",
    "hook",
    "refrain",
    "coro",
    "estribillo",
    "припев",
    "предприпев",
    "постприпев",
    "рефрен",
    "хук",
];

/// Where nobody sings.
const WORDLESS: [&str; 3] = ["instrumental", "инструментал", "проигрыш"];

/// A solo is a part by its last word: `[Guitar Solo]` is one, `[Solo voice]` is
/// how the lines under it are sung.
const SOLO: [&str; 2] = ["solo", "соло"];

/// The others.
const PARTS: [&str; 20] = [
    "verse",
    "verso",
    "strophe",
    "bridge",
    "puente",
    "intro",
    "outro",
    "interlude",
    "breakdown",
    "drop",
    "coda",
    "куплет",
    "бридж",
    "мост",
    "интро",
    "аутро",
    "вступление",
    "кода",
    "концовка",
    "финал",
];

/// The name a line gives the part under it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Name {
    /// Without its number and without what follows a colon: `[Verse 2:
    /// whispered]` is another `verse`.
    pub name: String,
    /// Whether it is the refrain, or leads into it or out of it.
    pub refrain: bool,
    /// Whether nobody sings in it: an instrumental, a solo.
    pub wordless: bool,
}

/// What each line names, one for each line; none for a line that names
/// nothing and for a direction.
pub fn names(lines: &[&str]) -> Vec<Option<Name>> {
    let read: Vec<Option<(Name, bool)>> = lines.iter().map(|line| name_of(line)).collect();
    let known = read.iter().flatten().any(|(_, known)| *known);
    read.into_iter()
        .map(|one| one.filter(|(_, is)| *is || !known).map(|(name, _)| name))
        .collect()
}

/// Which lines say how a part is played: those wholly in round brackets where
/// nobody sings, `(Flute over pizzicato strings)` under `[Instrumental]`, and
/// those right under a part's name in other letters than the text is sung in,
/// `(Cello swells)` over a Russian bridge. Anywhere else round brackets are
/// the voices behind.
pub fn directions(lines: &[&str]) -> Vec<bool> {
    let bracketed = |line: &str| line.starts_with('(') && line.ends_with(')');
    let names = names(lines);
    // Whether the text is sung in Latin letters: by the lines that are neither
    // a name nor in brackets.
    let sung = lines
        .iter()
        .zip(&names)
        .filter(|(line, name)| name.is_none() && !bracketed(line.trim()))
        .flat_map(|(line, _)| line.chars());
    let sung_in_latin = latin(sung);
    let mut inside = false;
    let mut opening = false;
    names
        .into_iter()
        .zip(lines)
        .map(|(name, line)| {
            if let Some(name) = name {
                inside = name.wordless;
                opening = true;
                return false;
            }
            let line = line.trim();
            if !bracketed(line) {
                opening = opening && line.is_empty();
                return false;
            }
            let foreign = latin(line.chars())
                .zip(sung_in_latin)
                .is_some_and(|(one, other)| one != other);
            inside || (opening && foreign)
        })
        .collect()
}

/// Whether most letters are Latin; none when there are no letters.
fn latin(text: impl Iterator<Item = char>) -> Option<bool> {
    let (mut own, mut all) = (0_usize, 0_usize);
    for letter in text.filter(|letter| letter.is_alphabetic()) {
        all += 1;
        own += usize::from(matches!(letter, '\u{0041}'..='\u{024F}'));
    }
    (all > 0).then_some(own * 2 > all)
}

/// The name in a line's brackets, and whether it is one songs are known to
/// use.
fn name_of(line: &str) -> Option<(Name, bool)> {
    let inside = line.trim().strip_prefix('[')?.strip_suffix(']')?;
    let head = plain(inside.split([':', '|']).next()?);
    let has = |list: &[&str]| {
        head.split(|letter: char| !letter.is_alphabetic())
            .any(|word| list.contains(&word))
    };
    let refrain = has(&REFRAIN);
    let solo = head
        .split(|letter: char| !letter.is_alphabetic())
        .rfind(|word| !word.is_empty())
        .is_some_and(|word| SOLO.contains(&word));
    let wordless = solo || has(&WORDLESS);
    let name = head
        .split(['-', '–', '—'])
        .next()?
        .chars()
        .filter(|letter| !letter.is_numeric())
        .collect::<String>();
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let known = refrain || wordless || has(&PARTS);
    let name = Name {
        name,
        refrain,
        wordless,
    };
    (!name.name.is_empty()).then_some((name, known))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(line: &str) -> Option<(String, bool)> {
        names(&[line]).remove(0).map(|one| (one.name, one.refrain))
    }

    #[test]
    fn a_refrain_is_known_by_its_name() {
        for name in [
            "[Chorus]",
            "[Pre-Chorus: half-time drop]",
            "[FINAL CHORUS 2 | soft]",
            "[Предприпев]",
            " [Припев ×2]",
            "[Hook]",
        ] {
            assert!(read(name).unwrap().1, "{name}");
        }
        let verse = read("[Verse 12: a chorus of voices]").unwrap();
        assert_eq!(verse, ("verse".to_owned(), false));
        assert_eq!(read("the chorus"), None);
        assert_eq!(read("sing [chorus] now"), None);
    }

    #[test]
    fn a_direction_names_no_part_unless_nothing_else_does() {
        let found = names(&["[Chorus]", "[Guitar stab]", "burn on", "[whispered]"]);
        assert_eq!(found.iter().flatten().count(), 1);
        let own = names(&["[Letter one]", "dear sea", "[Letter two]"]);
        assert_eq!(own.iter().flatten().count(), 2);
    }

    #[test]
    fn brackets_where_nobody_sings_are_a_direction() {
        let text = [
            "[Instrumental Intro]",
            "(Harpsichord and solo cello)",
            "[Verse]",
            "(oh, the water)",
            "[Solo voice]",
            "(oh, the water)",
            "[Guitar Solo 2]",
            "(bending)",
            "and a line that is sung",
        ];
        assert_eq!(
            directions(&text),
            [false, true, false, false, false, false, false, true, false]
        );
    }

    #[test]
    fn brackets_in_other_letters_over_a_part_are_a_direction() {
        let text = [
            "[Bridge]",
            "(Cello swells, chamber strings)",
            "Мышь пробежит по колкам клавесина",
            "(oh, baby)",
            "[Outro]",
            "",
            "(Full chamber ensemble)",
            "(ля-ля)",
            "Вальс дотанцуй без поклона",
        ];
        assert_eq!(
            directions(&text),
            [false, true, false, false, false, false, true, false, false]
        );
        // The voices behind an English song are in its own letters.
        let sung = ["[Chorus]", "(oh, the water)", "The lantern burns"];
        assert_eq!(directions(&sung), [false, false, false]);
    }
}
