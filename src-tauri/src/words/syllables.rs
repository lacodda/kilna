//! How many syllables each line of a text is sung in (v1.38), and the lines
//! that will not fit the tune.
//!
//! A verse is sung to the melody of the verse before it, so a line is held
//! against the line at its place in the first part of the same name: `[Verse 2]`
//! against `[Verse 1]`. A part with no such pair, or written to another tune -
//! of other lines, or most of them of another length - is held against itself,
//! and only where the rest of it agrees: a short last line of a chorus is a
//! device, not a slip.
//!
//! Russian has as many syllables as vowels. English does not, and is counted
//! by the runs of its vowels with the silent endings taken off: near enough to
//! see a line two beats longer than its pair, not enough to argue about one.

use std::collections::HashMap;

use super::{Word, pack, plain, words};

/// A line of the text and what it is sung in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// As written, its edges trimmed.
    pub text: String,
    /// How many syllables, or none for what is not sung: a blank line, the
    /// name of a part, a line with no words in it.
    pub syllables: Option<usize>,
    /// How many the tune asks for, where this one is off by two or more.
    pub expected: Option<usize>,
}

/// A line this far from its pair is not sung to the same notes. One syllable
/// is taken by a held note or a pickup.
const OFF: usize = 2;

/// Every line of `text`, in order, one for each line it has.
pub fn lines(text: &str) -> Vec<Line> {
    let mut out: Vec<Line> = text
        .lines()
        .map(|line| Line {
            text: line.trim().to_owned(),
            syllables: sung_in(line),
            expected: None,
        })
        .collect();

    let mut tunes: HashMap<String, Vec<usize>> = HashMap::new();
    for part in parts(&out) {
        let counts: Vec<usize> = part
            .lines
            .iter()
            .filter_map(|&i| out[i].syllables)
            .collect();
        // Another number of lines, or most of them of another length, is
        // another tune: the part is then held against itself.
        let tune = part
            .name
            .as_ref()
            .and_then(|name| tunes.get(name))
            .filter(|tune| tune.len() == counts.len())
            .filter(|tune| {
                let far = tune
                    .iter()
                    .zip(&counts)
                    .filter(|(a, b)| a.abs_diff(**b) >= OFF);
                far.count() * 2 <= counts.len()
            });
        for (place, &index) in part.lines.iter().enumerate() {
            let expected = match tune {
                Some(tune) => Some(tune[place]),
                None => agreed(&counts, place),
            };
            out[index].expected = expected.filter(|&tune| counts[place].abs_diff(tune) >= OFF);
        }
        if let Some(name) = part.name {
            tunes.entry(name).or_insert(counts);
        }
    }
    out
}

/// A run of sung lines under one name.
struct Part {
    name: Option<String>,
    lines: Vec<usize>,
}

/// The parts of a text: each name in brackets begins one, and so does a blank
/// line in a text whose parts are not named.
fn parts(lines: &[Line]) -> Vec<Part> {
    let named = lines.iter().any(|line| name_of(&line.text).is_some());
    let mut out: Vec<Part> = Vec::new();
    let mut open = false;
    for (index, line) in lines.iter().enumerate() {
        if let Some(name) = name_of(&line.text) {
            out.push(Part {
                name: Some(name),
                lines: Vec::new(),
            });
            open = true;
        } else if line.syllables.is_some() {
            if !open {
                out.push(Part {
                    name: None,
                    lines: Vec::new(),
                });
                open = true;
            }
            if let Some(part) = out.last_mut() {
                part.lines.push(index);
            }
        } else if line.text.is_empty() && !named {
            open = false;
        }
    }
    out
}

/// The name a line gives the part under it, without its number and without
/// what follows a colon: `[Verse 2: whispered]` is another `verse`.
fn name_of(line: &str) -> Option<String> {
    let inside = line.strip_prefix('[')?.strip_suffix(']')?;
    let name = inside.split([':', '|', '-', '–', '—']).next()?;
    let name = plain(name)
        .chars()
        .filter(|letter| !letter.is_numeric())
        .collect::<String>();
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    (!name.is_empty()).then_some(name)
}

/// What the rest of a part agrees on, without the line at `place`: three
/// lines or more, none of them a syllable away from another.
fn agreed(counts: &[usize], place: usize) -> Option<usize> {
    let mut rest: Vec<usize> = counts.to_vec();
    rest.remove(place);
    let (least, most) = (*rest.iter().min()?, *rest.iter().max()?);
    if rest.len() < 3 || most - least > 1 {
        return None;
    }
    rest.sort_unstable();
    Some(rest[rest.len() / 2])
}

/// How many syllables a line is sung in. What stands in round brackets is the
/// voices behind it and is not counted, unless the whole line is theirs.
fn sung_in(line: &str) -> Option<usize> {
    let all: Vec<Word> = words(line);
    let own: Vec<&Word> = all.iter().filter(|word| !word.bracketed).collect();
    let behind = behind(line);
    let lead: Vec<&Word> = own
        .iter()
        .copied()
        .filter(|word| {
            !behind
                .iter()
                .any(|&(from, to)| word.start > from && word.start < to)
        })
        .collect();
    let sung = if lead.is_empty() { own } else { lead };
    let count = sung.iter().map(|word| of_word(word.text)).sum();
    (count > 0).then_some(count)
}

/// Where the round brackets of a line stand, in UTF-16 units.
fn behind(line: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut open = None;
    let mut at = 0;
    for letter in line.chars() {
        match letter {
            '(' => open = Some(at),
            ')' => {
                if let Some(from) = open.take() {
                    out.push((from, at));
                }
            }
            _ => {}
        }
        at += letter.len_utf16();
    }
    out
}

/// The syllables of one word: its vowels in Russian, the runs of them in
/// English. A word with none - "в", "hmm" - is sung with the next one.
pub fn of_word(word: &str) -> usize {
    word.split('-')
        .map(|part| {
            if pack::is_cyrillic(part) {
                pack::vowels(part).len()
            } else {
                in_english(&plain(part))
            }
        })
        .sum()
}

fn in_english(word: &str) -> usize {
    let letters: Vec<char> = word
        .chars()
        .filter(|letter| letter.is_alphabetic())
        .collect();
    // A `y` at the head of a word is a consonant: "you", "yellow".
    let vowel = |at: usize| {
        matches!(letters[at], 'a' | 'e' | 'i' | 'o' | 'u') || (letters[at] == 'y' && at > 0)
    };
    let mut count = (0..letters.len())
        .filter(|&at| vowel(at) && (at == 0 || !vowel(at - 1)))
        .count();
    let last = letters.len();
    let ends = |tail: &str| word.ends_with(tail);
    let after = |back: usize| last.checked_sub(back).map(|at| letters[at]);
    // The `e` that is written and not sung: "fire", "burned", "loves" - but
    // not "little", "wanted", "roses".
    let silent = if ends("e") {
        let sounded = ends("le") && last > 2 && !vowel(last - 3);
        last > 1 && !vowel(last - 2) && !sounded
    } else if ends("ed") {
        last > 2 && !vowel(last - 3) && !matches!(after(3), Some('t' | 'd'))
    } else if ends("es") {
        last > 2
            && !vowel(last - 3)
            && !matches!(after(3), Some('s' | 'z' | 'x' | 'c' | 'g'))
            && !ends("ches")
            && !ends("shes")
            && !ends("les")
    } else {
        false
    };
    if silent && count > 1 {
        count -= 1;
    }
    count
}

/// The lines that will not fit, for `{syllables}`: a model asked whether a
/// line is overloaded guesses at the count, and guesses badly.
pub fn sheet(text: &str) -> String {
    let off: Vec<String> = lines(text)
        .into_iter()
        .filter_map(|line| {
            let (count, tune) = (line.syllables?, line.expected?);
            Some(format!("- {} - {count} syllables beside {tune}", line.text))
        })
        .collect();
    if off.is_empty() {
        return "(every line is as long as the line it is sung like)".to_owned();
    }
    format!(
        "The lines longer or shorter by two syllables and more than the same line of the part \
         they repeat, or than the lines around them:\n{}",
        off.join("\n")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counts(text: &str) -> Vec<Option<usize>> {
        lines(text).into_iter().map(|line| line.syllables).collect()
    }

    fn off(text: &str) -> Vec<(String, usize)> {
        lines(text)
            .into_iter()
            .filter_map(|line| line.expected.map(|tune| (line.text, tune)))
            .collect()
    }

    #[test]
    fn a_line_is_counted_and_what_is_not_sung_is_not() {
        assert_eq!(
            counts("[Куплет 1]\nФонарь качает тишину,\n\nв 3/4\n— 808 —"),
            [None, Some(8), None, None, None]
        );
        assert_eq!(counts("замо́к, кто-то, ёлка"), [Some(6)]);
    }

    #[test]
    fn the_voices_behind_a_line_are_not_its_own() {
        assert_eq!(counts("Гори (гори, гори)"), [Some(2)]);
        assert_eq!(counts("(гори, гори)"), [Some(4)], "the line is theirs");
    }

    #[test]
    fn english_words_are_sung_as_said() {
        for (word, sung) in [
            ("fire", 1),
            ("burned", 1),
            ("wanted", 2),
            ("little", 2),
            ("roses", 2),
            ("loves", 1),
            ("the", 1),
            ("yellow", 2),
            ("harbour", 2),
            ("candles", 2),
            ("houses", 2),
            ("free", 1),
            ("window", 2),
            ("hmm", 0),
        ] {
            assert_eq!(of_word(word), sung, "{word}");
        }
    }

    #[test]
    fn a_line_is_held_against_its_place_in_the_first_verse() {
        let song = "[Verse 1]\nФонарь качает тишину\nа мы молчим\n\n[Chorus]\nгори\n\n\
                    [Verse 2: whispered]\nПесок запомнил каждый шаг\nа ветер вымел все следы\n";
        assert_eq!(off(song), [("а ветер вымел все следы".to_owned(), 4)]);
    }

    #[test]
    fn a_verse_in_another_measure_is_not_a_verse_of_slips() {
        let song = "[Verse 1]\nгори\nгори\nгори\nгори\n\
                    [Verse 2]\nпока темно\nпока темно\nпока темно\nгори, пока темно";
        assert_eq!(off(song), [("гори, пока темно".to_owned(), 4)]);
    }

    #[test]
    fn a_verse_of_other_lines_is_another_tune() {
        let song = "[Verse 1]\nФонарь качает тишину\n[Verse 2]\nгори\nгори";
        assert_eq!(off(song), []);
    }

    #[test]
    fn a_part_alone_is_held_against_itself_where_the_rest_agrees() {
        let verse = "Песок запомнил каждый шаг\nА ветер вымел все твои следы\n\
                     И поднимается маяк\nНад чёрной кромкою воды";
        assert_eq!(off(verse), [("А ветер вымел все твои следы".to_owned(), 8)]);
        let chorus = "Гори, пока темно на берегу\nГори, я за тобою побегу\nПока темно";
        assert_eq!(off(chorus), [], "a short last line is a device");
        let crossed = "Фонарь качает тишину\nа мы молчим\nПесок запомнил каждый шаг\nи мы одни";
        assert_eq!(off(crossed), [], "long and short by turns");
    }

    #[test]
    fn the_sheet_names_the_lines_that_do_not_fit() {
        assert!(sheet("гори\nгори\nгори\nгори").starts_with('('));
        let said = sheet("гори\nгори\nгори\nгори, пока темно");
        assert!(
            said.ends_with("- гори, пока темно - 6 syllables beside 2"),
            "{said}"
        );
    }
}
