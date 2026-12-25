//! Words a text uses more than once, and where.
//!
//! Written into a song, "лестница" three times in different cases is one image
//! leaned on three times, and the writer would rather know it before a listener
//! does. The counter groups the words of a text by their stem, keeps the
//! groups that occur twice or more, and hands back the places so the editor can
//! mark them.
//!
//! Function words are left out: "и", "the" and "не" repeat in every text ever
//! written and a page lit up by them would say nothing. So are stems shorter
//! than three letters, and anything inside square brackets - `[Verse 2]` names a
//! section and repeats by design - and a line that says how an instrumental is
//! played.
//!
//! So does a refrain (v1.38). What a chorus says it says on purpose, however many
//! times: a word met in the chorus alone is not a repeat, and one the rest of the
//! text says too counts the chorus as one place. A chorus sung three times used
//! to put every word of itself at the top of the list, over the ones the writer
//! had leaned on. Outside it, a line that says word for word what a line before
//! it said is the same line sung again, and is counted once.

use std::collections::{HashMap, HashSet};

use serde::Serialize;

use super::{Word, parts, words};

/// Stems shorter than this are pronouns, particles and noise.
const MIN_STEM: usize = 3;

/// One word the text leans on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct RepeatGroup {
    /// The grouping key. Not for showing.
    pub stem: String,
    /// The word as it first appears, for showing.
    pub word: String,
    /// In how many places, the refrain counted as one.
    pub count: usize,
}

/// The groups, most repeated first, and each place in text order with the
/// index of its group.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Repeats {
    pub groups: Vec<RepeatGroup>,
    /// `(start, end, group)`, in UTF-16 units.
    pub places: Vec<(usize, usize, usize)>,
}

/// A word met in the text: its key, how it first appeared, and every place.
struct Seen {
    stem: String,
    word: String,
    /// How many times outside the refrain, a line sung again left out.
    count: usize,
    /// Whether the refrain says it.
    in_refrain: bool,
    places: Vec<(usize, usize)>,
}

/// Which lines are the refrain: those under its name or, in a text that names
/// none, those it says more than once word for word.
fn refrain(lines: &[&str], said: &[Vec<String>]) -> Vec<bool> {
    let mut inside = false;
    let named: Vec<bool> = parts::names(lines)
        .into_iter()
        .map(|name| {
            inside = name.map_or(inside, |name| name.refrain);
            inside
        })
        .collect();
    if named.contains(&true) {
        return named;
    }
    let mut times: HashMap<&[String], usize> = HashMap::new();
    for words in said {
        *times.entry(words).or_default() += 1;
    }
    said.iter()
        .map(|words| !words.is_empty() && times[words.as_slice()] > 1)
        .collect()
}

pub fn find(text: &str) -> Repeats {
    // First appearance order is kept by the vector; the map finds the entry.
    let mut order: Vec<Seen> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();

    // Which line each word stands on, and what each line says: its words,
    // whatever their case and the commas between them.
    let words = words(text);
    let lines: Vec<&str> = text.split('\n').collect();
    let mut starts = Vec::with_capacity(lines.len());
    let mut at = 0;
    for line in &lines {
        starts.push(at);
        at += line.encode_utf16().count() + 1;
    }
    let line_of = |word: &Word| starts.partition_point(|&start| start <= word.start) - 1;
    let mut said: Vec<Vec<String>> = vec![Vec::new(); lines.len()];
    for word in words.iter().filter(|word| !word.bracketed) {
        said[line_of(word)].push(word.lower());
    }
    let refrain = refrain(&lines, &said);
    let mut sung: HashSet<&[String]> = HashSet::new();
    let again: Vec<bool> = said.iter().map(|line| !sung.insert(line)).collect();

    for word in &words {
        if word.bracketed || word.is_stop() {
            continue;
        }
        let key = word.stem();
        if key.chars().count() < MIN_STEM {
            continue;
        }
        let at = *index.entry(key.clone()).or_insert_with(|| {
            order.push(Seen {
                stem: key,
                word: word.text.to_owned(),
                count: 0,
                in_refrain: false,
                places: Vec::new(),
            });
            order.len() - 1
        });
        let line = line_of(word);
        order[at].in_refrain |= refrain[line];
        order[at].count += usize::from(!refrain[line] && !again[line]);
        order[at].places.push((word.start, word.end));
    }

    // A word the refrain alone says is not one the text leans on.
    order.retain(|seen| seen.count > 0);
    for seen in &mut order {
        seen.count += usize::from(seen.in_refrain);
    }

    let mut repeated: Vec<Seen> = order.into_iter().filter(|seen| seen.count > 1).collect();
    // Most repeated first; equal counts in order of first appearance, which
    // a stable sort keeps.
    repeated.sort_by_key(|seen| std::cmp::Reverse(seen.count));

    let mut places: Vec<(usize, usize, usize)> = repeated
        .iter()
        .enumerate()
        .flat_map(|(group, seen)| seen.places.iter().map(move |&(s, e)| (s, e, group)))
        .collect();
    places.sort_unstable();

    Repeats {
        groups: repeated
            .into_iter()
            .map(|seen| RepeatGroup {
                count: seen.count,
                stem: seen.stem,
                word: seen.word,
            })
            .collect(),
        places,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words_of(repeats: &Repeats) -> Vec<(&str, usize)> {
        repeats
            .groups
            .iter()
            .map(|g| (g.word.as_str(), g.count))
            .collect()
    }

    #[test]
    fn a_word_is_counted_across_its_forms() {
        let found = find("Лестница вела вверх.\nПо лестнице шёл дождь.\nЛестницей к небу.");
        assert_eq!(words_of(&found), [("Лестница", 3)]);
        assert!(found.places.iter().all(|&(_, _, group)| group == 0));
    }

    #[test]
    fn the_places_are_exact_and_in_text_order() {
        let text = "rain on the roof, rain in the street";
        let found = find(text);
        let second = text.rfind("rain").unwrap();
        assert_eq!(found.places, [(0, 4, 0), (second, second + 4, 0)]);
    }

    #[test]
    fn function_words_are_left_alone() {
        let found = find("и снова, и снова, и снова — the end and the end");
        let words: Vec<&str> = found.groups.iter().map(|g| g.word.as_str()).collect();
        assert_eq!(words, ["снова", "end"]);
    }

    #[test]
    fn section_labels_are_left_alone() {
        let found = find("[Verse 1]\nverse of the night\n[Verse 2]\nanother night");
        let words: Vec<&str> = found.groups.iter().map(|g| g.word.as_str()).collect();
        assert_eq!(words, ["night"]);
    }

    /// The owner's rule: what only the chorus says is not a repeat, however
    /// often it is sung; what a verse says too is, the chorus as one place.
    #[test]
    fn a_word_of_the_chorus_alone_is_no_repeat() {
        let chorus = "[Chorus]\nГори, пока темно\n[Guitar stab]\nГори за волною\n\n";
        let text = format!(
            "[Verse 1]\nодну волну догнал маяк\n\n{chorus}[Verse 2]\nповис маяк\n\n\
             {chorus}[Final Chorus: louder]\nГори, гори до волны"
        );
        let found = find(&text);
        assert_eq!(words_of(&found), [("волну", 2), ("маяк", 2)]);
        let waves = found.places.iter().filter(|place| place.2 == 0).count();
        assert_eq!(waves, 4, "marked wherever it is sung");
    }

    #[test]
    fn a_text_that_names_no_chorus_has_the_lines_it_comes_back_to() {
        let found = find(
            "Гори, пока темно,\nкому-то светишь\n\nТемно на берегу\n\n\
             Гори, пока темно!\nКому-то светишь\n\nГори, пока темно",
        );
        assert_eq!(words_of(&found), [("темно", 2)]);
        assert_eq!(found.places.len(), 4, "in the verse and in every chorus");
    }

    #[test]
    fn a_line_said_again_in_a_verse_is_counted_once() {
        let found = find("[Verse 1]\nдождь за дождём\nдождь за дождём\n\n[Chorus]\nгори");
        assert_eq!(words_of(&found), [("дождь", 2)]);
        assert_eq!(found.places.len(), 4);
    }

    #[test]
    fn groups_go_most_repeated_first() {
        let found = find("дом дорога дом дорога дом");
        assert_eq!(words_of(&found), [("дом", 3), ("дорога", 2)]);
    }

    #[test]
    fn a_text_that_repeats_nothing_has_no_groups() {
        assert_eq!(find("каждое слово здесь единственное"), Repeats::default());
        assert_eq!(find(""), Repeats::default());
    }

    #[test]
    fn how_an_instrumental_is_played_is_not_a_repeat() {
        let text = "[Instrumental Intro]\n(Harpsichord and cello)\n\n[Verse]\nThe lantern burns\n\n\
                    [Instrumental]\n(Harpsichord, a lantern of strings)\n\n[Verse 2]\n(oh) lantern";
        let found = find(text);
        let words: Vec<_> = found.groups.iter().map(|group| &group.word).collect();
        assert_eq!(words, ["lantern"]);
        assert_eq!(found.groups[0].count, 2);
    }
}
