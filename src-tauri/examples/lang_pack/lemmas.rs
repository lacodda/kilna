//! Which word a form is a form of, where its ending does not say (v1.38).
//!
//! The light stemmer takes endings off, and Russian does more than add them:
//! "шел" is a form of "идти", "сна" of "сон", "был" of "быть". A list of every
//! form with its word tells it - and most of that list only repeats what the
//! stemmer already knows. So the map holds what it does not: the forms whose
//! light stem is not the one the rest of their word goes by.
//!
//! What a word goes by is its commonest light stem, so a word the list does
//! not hold still meets the forms it always met. Unless an unrelated word goes
//! by the same one: "стал" would be counted with "статья". Such a word gets a
//! key of its own, and every form of it is written down.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;

use kilna_lib::words::stem::light;
use kilna_lib::words::{is_stop, pack, plain};

/// How often the forms of a word are met in the counted texts, some seven
/// hundred million words, before the word is worth a place in the binary.
const MET: u64 = 50;
/// How often another word has to be met to be in the way of this one.
const IN_THE_WAY: u64 = 500;

/// What a song means by a form of two words, whatever is met more often:
/// weeping, not paying.
const MEANT: &[(&str, &str)] = &[("плачу", "плакать")];

/// One word under two spellings.
const ONE_WORD: &[(&str, &str)] = &[("придти", "прийти"), ("итти", "идти")];

/// What a word is, as far as a clash of two of them goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Class {
    Noun,
    Verb,
    /// Adjectives with their adverbs and participles.
    Adjective,
    /// Pronouns, prepositions and the rest: kilna counts none of them.
    Closed,
}

fn class(part_of_speech: &str) -> Class {
    match part_of_speech {
        "СУЩЕСТВИТЕЛЬНОЕ" => Class::Noun,
        "ГЛАГОЛ" | "ИНФИНИТИВ" | "ДЕЕПРИЧАСТИЕ" | "БЕЗЛИЧ_ГЛАГОЛ" => {
            Class::Verb
        }
        "ПРИЛАГАТЕЛЬНОЕ" | "НАРЕЧИЕ" => Class::Adjective,
        _ => Class::Closed,
    }
}

/// How often each form is met as each class of word.
pub type Met = HashMap<(String, Class), u64>;

pub fn met(sources: &Path) -> Met {
    let mut out = Met::new();
    for line in lines(&sources.join("term2freq.dat")) {
        let mut parts = line.split('\t');
        let (Some(form), Some(part), Some(count)) = (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        if let Ok(count) = count.trim().parse::<u64>()
            && pack::is_cyrillic(form)
        {
            *out.entry((plain(form), class(part))).or_default() += count;
        }
    }
    out
}

fn lines(path: &Path) -> impl Iterator<Item = String> {
    let file = fs::File::open(path)
        .unwrap_or_else(|cause| panic!("{} does not open: {cause}", path.display()));
    BufReader::new(file)
        .lines()
        .map(|line| line.expect("a line reads"))
}

/// A word of the list and what is known of it.
struct Word {
    lemma: String,
    class: Class,
    /// How often its forms are met, those of another word left out.
    weight: u64,
}

impl Word {
    /// How likely `form` is a form of this word rather than of another one.
    ///
    /// The counts tell one class from another by the dictionary alone, half
    /// and half, so a form of two words is told by how common the words are. A
    /// short adjective is far rarer than anything it is taken for: "дороги"
    /// are roads before they are dear, "знаем" is "we know".
    fn claim(&self, form: &str) -> u64 {
        if MEANT.contains(&(form, &self.lemma)) {
            u64::MAX
        } else if self.class == Class::Adjective && self.is_short(form) {
            self.weight / 20
        } else {
            self.weight
        }
    }

    fn is_short(&self, form: &str) -> bool {
        let Some((base, _)) = self
            .lemma
            .char_indices()
            .rev()
            .nth(1)
            .map(|(at, _)| self.lemma.split_at(at))
        else {
            return false;
        };
        form.strip_prefix(base)
            .is_some_and(|rest| matches!(rest, "" | "а" | "я" | "о" | "е" | "ы" | "и"))
    }
}

/// The words of the list, and for every form the ones it may be a form of.
fn readings(sources: &Path) -> (Vec<Word>, BTreeMap<String, Vec<usize>>) {
    let mut words: Vec<Word> = Vec::new();
    let mut index: HashMap<(String, Class), usize> = HashMap::new();
    let mut forms: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for line in lines(&sources.join("word2lemma.dat")) {
        let mut parts = line.trim_start_matches('\u{feff}').split('\t');
        let (Some(form), Some(lemma), Some(part)) = (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        if !pack::is_cyrillic(form) || !pack::is_cyrillic(lemma) {
            continue;
        }
        let mut lemma = plain(lemma);
        if let Some((_, one)) = ONE_WORD.iter().find(|(other, _)| *other == lemma) {
            lemma = (*one).to_owned();
        }
        let class = if is_stop(&lemma) {
            Class::Closed
        } else {
            class(part)
        };
        let word = *index.entry((lemma.clone(), class)).or_insert_with(|| {
            words.push(Word {
                lemma,
                class,
                weight: 0,
            });
            words.len() - 1
        });
        let of = forms.entry(plain(form)).or_default();
        if !of.contains(&word) {
            of.push(word);
        }
    }
    // "Этот" and "весь" are adjectives in the list, and pronouns to kilna,
    // which passes over a form of theirs. The rest are left alone with it.
    for (form, of) in &forms {
        if is_stop(form) {
            for &word in of {
                if words[word].class == Class::Adjective {
                    words[word].class = Class::Closed;
                }
            }
        }
    }
    (words, forms)
}

/// What the words of one kin are counted under.
#[derive(Default)]
struct Kin {
    /// Its words' forms, by index, with how often each is met.
    forms: Vec<(usize, u64)>,
    class: Option<Class>,
    /// Its commonest word, and how common that is.
    word: Option<usize>,
}

/// Every form the light stemmer misplaces, with the key it goes by instead.
pub fn build(sources: &Path, met: &Met) -> BTreeMap<String, String> {
    let (mut words, forms) = readings(sources);
    let count = |form: &str, class: Class| {
        met.get(&(form.to_owned(), class))
            .copied()
            .unwrap_or_default()
    };
    for (form, of) in &forms {
        if let [only] = of.as_slice() {
            words[*only].weight += count(form, words[*only].class);
        }
    }

    // One word for each form, the likeliest. An adverb that is a case of a
    // noun - "зимой", "утром" - is the noun.
    let mut chosen: Vec<(&str, usize, u64)> = Vec::new();
    for (form, of) in &forms {
        let noun = of.iter().any(|&word| words[word].class == Class::Noun);
        let best = of
            .iter()
            .copied()
            .filter(|&word| {
                !(noun && words[word].class == Class::Adjective && words[word].lemma == *form)
            })
            .max_by_key(|&word| words[word].claim(form));
        if let Some(best) = best
            && words[best].class != Class::Closed
        {
            chosen.push((form, best, count(form, words[best].class)));
        }
    }

    // Verbs of one stem are kin, "вернуть" and "вернуться"; so are an
    // adjective and its adverb. Two nouns of one stem are "лед" and "леди".
    let mut kins: BTreeMap<(Class, String), Kin> = BTreeMap::new();
    for (index, &(_, word, count)) in chosen.iter().enumerate() {
        let Word { lemma, class, .. } = &words[word];
        let by = match class {
            Class::Noun => lemma.clone(),
            _ => light(lemma),
        };
        let kin = kins.entry((*class, by)).or_default();
        kin.forms.push((index, count));
        kin.class = Some(*class);
        if kin
            .word
            .is_none_or(|known| words[known].weight < words[word].weight)
        {
            kin.word = Some(word);
        }
    }
    let lights: Vec<String> = chosen.iter().map(|(form, ..)| light(form)).collect();

    // What each light stem is met as.
    let mut taken: HashMap<&str, Vec<(usize, Class, u64)>> = HashMap::new();
    for (at, kin) in kins.values().enumerate() {
        let mut by_light: BTreeMap<&str, u64> = BTreeMap::new();
        for &(form, count) in &kin.forms {
            *by_light.entry(&lights[form]).or_default() += count;
        }
        for (light, count) in by_light {
            taken
                .entry(light)
                .or_default()
                .push((at, kin.class.unwrap_or(Class::Closed), count));
        }
    }

    let mut out = BTreeMap::new();
    for (at, kin) in kins.values().enumerate() {
        let (Some(class), Some(word)) = (kin.class, kin.word) else {
            continue;
        };
        if kin.forms.iter().map(|(_, count)| count).sum::<u64>() < MET {
            continue;
        }
        let mut by_light: BTreeMap<&str, u64> = BTreeMap::new();
        for &(form, count) in &kin.forms {
            *by_light.entry(&lights[form]).or_default() += count + 1;
        }
        if by_light.len() == 1 {
            continue;
        }
        let Some((common, _)) = by_light.iter().max_by_key(|(_, count)| **count) else {
            continue;
        };
        let clash = taken[common].iter().any(|&(other, theirs, count)| {
            other != at && count >= IN_THE_WAY && (class == Class::Noun || theirs == Class::Noun)
        });
        // No word has a dot in it, so no light stem is ever the same.
        let key = if clash {
            format!("{}.", words[word].lemma)
        } else {
            (*common).to_owned()
        };
        for &(form, _) in &kin.forms {
            if lights[form] != key {
                out.insert(chosen[form].0.to_owned(), key.clone());
            }
        }
    }
    out
}
