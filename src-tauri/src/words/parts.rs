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

/// The others.
const PARTS: [&str; 22] = [
    "verse",
    "verso",
    "strophe",
    "bridge",
    "puente",
    "intro",
    "outro",
    "interlude",
    "instrumental",
    "breakdown",
    "drop",
    "coda",
    "куплет",
    "бридж",
    "мост",
    "интро",
    "аутро",
    "вступление",
    "проигрыш",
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
    let name = head
        .split(['-', '–', '—'])
        .next()?
        .chars()
        .filter(|letter| !letter.is_numeric())
        .collect::<String>();
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let known = refrain || has(&PARTS);
    (!name.is_empty()).then_some((Name { name, refrain }, known))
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
}
