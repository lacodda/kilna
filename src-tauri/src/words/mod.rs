//! The words of a text: where each one is, and the key it groups by.
//!
//! What the repeat counter, the register and the neighbours all start from. A
//! word is a run of letters, with an apostrophe or a hyphen inside it allowed
//! ("don't", "кто-то"); its place is given in UTF-16 code units, because the
//! window marks it by offsets into a JavaScript string and a Cyrillic letter is
//! two bytes here and one unit there.

pub mod gathered;
pub mod pack;
pub mod parts;
pub mod repeats;
pub mod stem;
pub mod sung;
pub mod syllables;

use std::collections::HashSet;
use std::sync::OnceLock;

pub use stem::stem;

/// One word of a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Word<'t> {
    /// As written.
    pub text: &'t str,
    /// Where it starts, in UTF-16 code units.
    pub start: usize,
    /// Where it ends, in UTF-16 code units.
    pub end: usize,
    /// Whether it stands inside square brackets: `[Verse 2]` names a section
    /// and repeats by design, so nothing counts it.
    pub bracketed: bool,
}

impl Word<'_> {
    /// The word lowercased, with `ё` read as `е` and stress marks dropped.
    pub fn lower(&self) -> String {
        plain(self.text)
    }

    /// The key it groups by. See [`stem()`].
    pub fn stem(&self) -> String {
        stem(&self.lower())
    }

    /// Whether it says nothing on its own: "и", "the", "не".
    pub fn is_stop(&self) -> bool {
        is_stop(&self.lower())
    }
}

/// A combining mark: the stress a lyric writes over a vowel ("замо́к").
pub(crate) fn is_mark(letter: char) -> bool {
    matches!(letter, '\u{0300}'..='\u{036F}')
}

fn is_letter(letter: char) -> bool {
    letter.is_alphabetic() || is_mark(letter)
}

/// Lowercased, `ё` as `е`, stress marks dropped.
pub fn plain(word: &str) -> String {
    word.chars()
        .filter(|&letter| !is_mark(letter))
        .flat_map(char::to_lowercase)
        .map(|letter| if letter == 'ё' { 'е' } else { letter })
        .collect()
}

/// A title as a hand types it: its letters and digits in [`plain`] form, a
/// space between words. What two titles are the same by when only their case,
/// their punctuation or their `ё` differ.
pub fn folded(title: &str) -> String {
    plain(title)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Whether a stem is of a word that says nothing on its own in any of its
/// forms: "твой", "такой", "которого".
pub(crate) fn says_nothing(stem: &str) -> bool {
    EMPTY
        .get_or_init(|| {
            EMPTY_WORDS
                .split_whitespace()
                .map(|word| self::stem(&plain(word)))
                .collect()
        })
        .contains(stem)
}

static EMPTY: OnceLock<HashSet<String>> = OnceLock::new();

/// The pronouns in the forms the stop words do not list, and what English
/// makes of its own with an apostrophe or says in every other line.
const EMPTY_WORDS: &str = "мной мною тобой тобою нами вами собой собою ними нею ею нём \
    моё мои моих моим моими моей моего моему моём твоё твои твоих твоим твоими твоей твоего \
    твоему твоём своё своих своим своими своей своего своему своём наш наша наше наши наших \
    нашим нашими нашей нашего нашему нашем нашу ваш ваша ваше ваши ваших вашим вашими вашей \
    вашего вашему вашем вашу кого кому кем чему чём этих этим этими этому той тех теми тому та те \
    весь вся всё всему всеми всём сама само сами самого самой самому самих самим такая такое \
    такие таких таким такими такого такому таком такую какие какое каких каким какого какому \
    каком какую который которая которое которые которых которым которыми которого которому \
    котором которой которую каждый каждая каждое каждые каждого каждому каждом каждую каждой \
    никто никого никому ничто ничем ничему некто некого чей чья чьё чьи \
    кто-то кого-то кому-то что-то чего-то чему-то чем-то где-то куда-то откуда-то когда-то \
    как-то какой-то какая-то какое-то какие-то каких-то каким-то какого-то какую-то почему-то \
    зачем-то чей-то кто-нибудь что-нибудь где-нибудь когда-нибудь как-нибудь куда-нибудь \
    i'm i'll i've i'd you're you'll you've you'd he's she's it's we're we'll we've they're they'll \
    that's there's what's who's let's don't can't won't didn't doesn't isn't wasn't ain't aren't \
    couldn't wouldn't shouldn't haven't hasn't never myself yourself himself herself itself \
    ourselves themselves gonna wanna gotta cause because till until while about above across after \
    against along among around before behind below beneath between beyond during near since \
    through toward towards upon without within always still ever even now well also back away \
    get got go goes going gone come comes came make made take took see saw say said know knew \
    let want think look tell give gave need like way thing things one two must shall much many";

/// Every word of `text`, in order.
pub fn words(text: &str) -> Vec<Word<'_>> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut out = Vec::new();
    // Where each char starts, in UTF-16 units: the same walk, counted as the
    // window counts.
    let mut units = Vec::with_capacity(chars.len() + 1);
    let mut unit = 0;
    for &(_, letter) in &chars {
        units.push(unit);
        unit += letter.len_utf16();
    }
    units.push(unit);

    // The spans of `[...]` closed on their own line: section labels. A
    // bracket left open is punctuation, not a label that swallows the verse.
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let mut open: Option<usize> = None;
    for (index, &(_, letter)) in chars.iter().enumerate() {
        match letter {
            '[' => open = Some(index),
            ']' => {
                if let Some(start) = open.take() {
                    spans.push((start, index));
                }
            }
            '\n' => open = None,
            _ => {}
        }
    }
    // And the lines that say how an instrumental is played.
    let lines: Vec<&str> = text.split('\n').collect();
    let mut at = 0;
    for (line, direction) in lines.iter().zip(parts::directions(&lines)) {
        let length = line.chars().count();
        if direction {
            spans.push((at, at + length));
        }
        at += length + 1;
    }
    let inside = |index: usize| {
        spans
            .iter()
            .any(|&(start, end)| index > start && index < end)
    };

    let mut at = 0;
    while at < chars.len() {
        let letter = chars[at].1;
        if !is_letter(letter) {
            at += 1;
            continue;
        }
        let first = at;
        at += 1;
        loop {
            while at < chars.len() && is_letter(chars[at].1) {
                at += 1;
            }
            // An apostrophe or a hyphen joins two runs of letters, and only
            // two: a trailing hyphen is punctuation.
            let joins = at + 1 < chars.len()
                && matches!(chars[at].1, '\'' | '’' | '-')
                && is_letter(chars[at + 1].1);
            if !joins {
                break;
            }
            at += 1;
        }
        let byte_start = chars[first].0;
        let byte_end = chars.get(at).map_or(text.len(), |&(byte, _)| byte);
        out.push(Word {
            text: &text[byte_start..byte_end],
            start: units[first],
            end: units[at],
            bracketed: inside(first),
        });
    }
    out
}

/// Words so common that a text lit up by them would say nothing.
pub fn is_stop(lower: &str) -> bool {
    STOP.binary_search(&lower).is_ok()
}

/// Sorted, for the binary search. The Russian and English function words the
/// repeat counter has always left alone.
const STOP: &[&str] = &{
    let mut words = [
        "и",
        "в",
        "во",
        "не",
        "что",
        "он",
        "на",
        "я",
        "с",
        "со",
        "как",
        "а",
        "то",
        "все",
        "она",
        "так",
        "его",
        "но",
        "да",
        "ты",
        "к",
        "у",
        "же",
        "вы",
        "за",
        "бы",
        "по",
        "только",
        "ее",
        "мне",
        "было",
        "вот",
        "от",
        "меня",
        "еще",
        "нет",
        "о",
        "из",
        "ему",
        "теперь",
        "когда",
        "даже",
        "ну",
        "вдруг",
        "ли",
        "если",
        "уже",
        "или",
        "ни",
        "быть",
        "был",
        "него",
        "до",
        "вас",
        "нибудь",
        "опять",
        "уж",
        "вам",
        "ведь",
        "там",
        "потом",
        "себя",
        "ничего",
        "ей",
        "может",
        "они",
        "тут",
        "где",
        "есть",
        "надо",
        "ней",
        "для",
        "мы",
        "тебя",
        "их",
        "чем",
        "была",
        "сам",
        "чтоб",
        "без",
        "будто",
        "чего",
        "раз",
        "тоже",
        "себе",
        "под",
        "будет",
        "ж",
        "тогда",
        "кто",
        "этот",
        "того",
        "потому",
        "этого",
        "какой",
        "совсем",
        "ним",
        "здесь",
        "этом",
        "один",
        "почти",
        "мой",
        "тем",
        "чтобы",
        "нее",
        "сейчас",
        "были",
        "куда",
        "зачем",
        "всех",
        "никогда",
        "можно",
        "при",
        "наконец",
        "два",
        "об",
        "другой",
        "хоть",
        "после",
        "над",
        "больше",
        "тот",
        "через",
        "эти",
        "нас",
        "про",
        "всего",
        "них",
        "какая",
        "много",
        "разве",
        "три",
        "эту",
        "моя",
        "впрочем",
        "хорошо",
        "свою",
        "этой",
        "перед",
        "иногда",
        "лучше",
        "чуть",
        "том",
        "нельзя",
        "такой",
        "им",
        "более",
        "всегда",
        "конечно",
        "всю",
        "между",
        "это",
        "эта",
        "будут",
        "буду",
        "мою",
        "твой",
        "твоя",
        "твою",
        "свой",
        "своя",
        "the",
        "a",
        "an",
        "and",
        "or",
        "but",
        "of",
        "to",
        "in",
        "on",
        "at",
        "by",
        "for",
        "with",
        "from",
        "as",
        "is",
        "are",
        "was",
        "were",
        "be",
        "been",
        "being",
        "it",
        "its",
        "this",
        "that",
        "these",
        "those",
        "i",
        "you",
        "he",
        "she",
        "we",
        "they",
        "me",
        "him",
        "her",
        "us",
        "them",
        "my",
        "your",
        "his",
        "our",
        "their",
        "not",
        "no",
        "so",
        "if",
        "then",
        "than",
        "too",
        "very",
        "just",
        "do",
        "does",
        "did",
        "have",
        "has",
        "had",
        "will",
        "would",
        "can",
        "could",
        "should",
        "may",
        "might",
        "there",
        "here",
        "what",
        "which",
        "who",
        "whom",
        "when",
        "where",
        "why",
        "how",
        "all",
        "any",
        "each",
        "every",
        "some",
        "more",
        "most",
        "other",
        "into",
        "out",
        "up",
        "down",
        "over",
        "under",
        "again",
        "off",
        "only",
        "own",
        "same",
        "am",
        "oh",
        "yeah",
        "ll",
        "ve",
        "re",
        "свое",
    ];
    // A const sort: the list reads as it was written, and is searched sorted.
    let mut swapped = true;
    while swapped {
        swapped = false;
        let mut at = 1;
        while at < words.len() {
            if less(words[at], words[at - 1]) {
                words.swap(at - 1, at);
                swapped = true;
            }
            at += 1;
        }
    }
    words
};

/// `a < b` as `str` orders them, in a const context.
const fn less(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut at = 0;
    while at < a.len() && at < b.len() {
        if a[at] != b[at] {
            return a[at] < b[at];
        }
        at += 1;
    }
    a.len() < b.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(text: &str) -> Vec<&str> {
        words(text).into_iter().map(|word| word.text).collect()
    }

    #[test]
    fn words_are_runs_of_letters_joined_by_an_apostrophe_or_a_hyphen() {
        assert_eq!(
            texts("Don't stop — кто-то ждёт, rain-soaked- streets"),
            ["Don't", "stop", "кто-то", "ждёт", "rain-soaked", "streets"]
        );
    }

    #[test]
    fn places_are_utf16_units_as_the_window_counts_them() {
        let text = "ночь 🌙 окно";
        let found = words(text);
        assert_eq!(found[0].start, 0);
        assert_eq!(found[0].end, 4);
        // The moon is two units in JavaScript, one char here.
        assert_eq!(found[1].start, 8);
        assert_eq!(found[1].end, 12);
    }

    #[test]
    fn a_stress_mark_stays_in_the_word_and_out_of_its_key() {
        let found = words("замо́к");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].stem(), stem("замок"));
    }

    #[test]
    fn section_labels_are_bracketed_and_an_open_bracket_is_not_a_label() {
        let found = words("[Verse 1] night\n[unclosed\nday]");
        let flags: Vec<(&str, bool)> = found.iter().map(|w| (w.text, w.bracketed)).collect();
        assert_eq!(
            flags,
            [
                ("Verse", true),
                ("night", false),
                ("unclosed", false),
                ("day", false)
            ]
        );
    }

    #[test]
    fn the_stop_list_is_searchable() {
        assert!(STOP.windows(2).all(|pair| pair[0] <= pair[1]), "sorted");
        assert!(is_stop("и"));
        assert!(is_stop("the"));
        assert!(!is_stop("лестница"));
    }
}
