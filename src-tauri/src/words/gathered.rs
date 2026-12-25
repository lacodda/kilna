//! The words a body of work leans on, found by reading all of it (v1.38).
//!
//! A word stands out when many of the texts say it and speech does not: "ночь"
//! in a third of the songs is a habit, "знать" in a third of them is Russian.
//! So a word is held against how often the language says it. A text of that
//! many words would hold a word of that rank by chance so often; a word met in
//! three times as many texts is the writer's own.
//!
//! What it counts is texts, not times: a word said thirty times in one song is
//! that song's matter, and [`super::repeats`] says so where it is written.
//!
//! Only Russian comes with a list of how common its words are. A word of
//! another language is held against its share alone, and a larger one.

use std::collections::{HashMap, HashSet};

use super::{pack, says_nothing, words};

/// Stems shorter than this are pronouns, particles and noise.
const MIN_STEM: usize = 3;
/// In fewer texts than this nothing is a habit yet.
const FEWEST: usize = 4;
/// The share of the texts a word is in before it is one, in hundredths.
const SHARE: usize = 8;
/// The share for a word kilna cannot tell the commonness of.
const SHARE_UNRANKED: usize = 20;
/// How many times more texts than chance would put it in.
const TIMES: f64 = 3.0;
/// How often the commonest word of a language is said, among all its words:
/// the word at a rank is said that many times less (Zipf).
const COMMONEST: f64 = 0.08;
/// The rank of a word the list does not hold.
const UNLISTED: u64 = 20_000;

/// A word many of the texts say.
#[derive(Debug, Clone, PartialEq)]
pub struct Gathered {
    /// What its forms are grouped by. Not for showing.
    pub stem: String,
    /// The form the texts say most, for showing.
    pub word: String,
    /// How many of the texts say it.
    pub texts: usize,
    /// How many times more texts than speech would put it in; none for a
    /// language whose words kilna does not know the commonness of.
    pub times: Option<f64>,
}

/// Every word the texts lean on, the one in most of them first.
pub fn gather<'t>(texts: impl IntoIterator<Item = &'t str>) -> Vec<Gathered> {
    let mut lengths: Vec<usize> = Vec::new();
    let mut in_texts: HashMap<String, usize> = HashMap::new();
    let mut forms: HashMap<String, HashMap<String, usize>> = HashMap::new();
    // A word is stemmed once, however many texts say it.
    let mut stems: HashMap<String, Option<String>> = HashMap::new();

    for text in texts {
        let mut here: HashSet<String> = HashSet::new();
        let mut length = 0;
        for word in words(text).iter().filter(|word| !word.bracketed) {
            length += 1;
            let lower = word.lower();
            let stem = stems.entry(lower).or_insert_with(|| key(word)).clone();
            let Some(stem) = stem else { continue };
            *forms
                .entry(stem.clone())
                .or_default()
                .entry(word.text.to_lowercase())
                .or_default() += 1;
            here.insert(stem);
        }
        if length > 0 {
            lengths.push(length);
        }
        for stem in here {
            *in_texts.entry(stem).or_default() += 1;
        }
    }

    let mut out: Vec<Gathered> = in_texts
        .into_iter()
        .filter_map(|(stem, count)| {
            let word = said_most(forms.get(&stem)?)?;
            let ranked = pack::is_cyrillic(&word);
            let share = if ranked { SHARE } else { SHARE_UNRANKED };
            if count < FEWEST || count * 100 < share * lengths.len() {
                return None;
            }
            let times = ranked.then(|| times(&stem, count, &lengths));
            if times.is_some_and(|times| times < TIMES) {
                return None;
            }
            Some(Gathered {
                stem,
                word,
                texts: count,
                times,
            })
        })
        .collect();
    out.sort_by(|a, b| b.texts.cmp(&a.texts).then_with(|| a.word.cmp(&b.word)));
    out
}

/// What a word is counted by; none for one that says nothing on its own.
fn key(word: &super::Word) -> Option<String> {
    let stem = word.stem();
    let empty = word.is_stop() || stem.chars().count() < MIN_STEM || says_nothing(&stem);
    (!empty).then_some(stem)
}

/// How many times more texts say it than would by chance.
#[expect(clippy::cast_precision_loss, reason = "a count of texts")]
fn times(stem: &str, count: usize, lengths: &[usize]) -> f64 {
    let rank = pack::rank(stem).unwrap_or(UNLISTED).max(1);
    let missed = 1.0 - COMMONEST / rank as f64;
    let expected: f64 = lengths
        .iter()
        .map(|&length| 1.0 - missed.powf(length as f64))
        .sum();
    count as f64 / expected.max(f64::EPSILON)
}

/// The form met most often; of two met as often, the first by the alphabet.
fn said_most(forms: &HashMap<String, usize>) -> Option<String> {
    forms
        .iter()
        .max_by(|a, b| a.1.cmp(b.1).then_with(|| b.0.cmp(a.0)))
        .map(|(form, _)| form.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words_of(found: &[Gathered]) -> Vec<(&str, usize)> {
        found
            .iter()
            .map(|one| (one.word.as_str(), one.texts))
            .collect()
    }

    /// Ten texts as long as a song, each saying what the closure gives for its
    /// number.
    fn ten(text: impl Fn(usize) -> String) -> Vec<Gathered> {
        let texts: Vec<String> = (0..10).map(|n| text(n) + &" и".repeat(250)).collect();
        gather(texts.iter().map(String::as_str))
    }

    #[test]
    fn a_word_most_texts_say_is_gathered_across_its_forms() {
        let found = ten(|n| match n {
            0 | 1 => "Маяк погас".into(),
            2..=4 => "у маяка темно, и снова нет маяка".into(),
            _ => "просто дорога домой".into(),
        });
        let beacon = found.iter().find(|one| one.stem.starts_with("маяк"));
        let beacon = beacon.expect("a word in half of the texts");
        assert_eq!(
            (beacon.word.as_str(), beacon.texts),
            ("маяка", 5),
            "texts are counted, not times, and the form said most is shown"
        );
        assert!(beacon.times.unwrap() > TIMES);
    }

    #[test]
    fn a_word_everybody_says_is_not_the_writers_own() {
        // In every text here, and in half of any texts of this length.
        let found = ten(|_| "этот год, и кто-то твоими словами".into());
        assert_eq!(words_of(&found), [("словами", 10)]);
    }

    #[test]
    fn a_word_of_few_texts_waits() {
        let found = ten(|n| {
            if n < 3 {
                "сухогруз"
            } else {
                "тишина"
            }
            .into()
        });
        assert_eq!(words_of(&found), [("тишина", 7)]);
        assert_eq!(gather(["", "[Verse]"]), []);
    }

    #[test]
    fn a_word_of_another_language_needs_a_larger_share() {
        let found = ten(|n| {
            let mut text = String::from("I know you're going home");
            if n < 4 {
                text.push_str(", lantern");
            }
            text
        });
        let lantern = found.iter().find(|one| one.word == "lantern").unwrap();
        assert_eq!((lantern.texts, lantern.times), (4, None));
        assert!(!words_of(&found).iter().any(|(word, _)| *word == "know"));
    }
}
