//! A work named almost right (v0.238).
//!
//! An agent names works by title, and a title typed from memory has a small
//! letter for a capital, no brackets round "short 2", a letter missing. Only
//! the exact title was taken, and the refusal said no more than that - the
//! agent then read the catalogue to find what it had nearly named.

/// A title as a hand types it: its letters and digits, in lower case, a space
/// between words. What two titles are the same by when only their case, their
/// punctuation or their `ё` differ.
pub(super) fn folded(title: &str) -> String {
    title
        .to_lowercase()
        .replace('ё', "е")
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The least two titles are alike by to be offered as one for the other.
const ALIKE: f64 = 0.6;

/// Those of `titles` most like `named`, the most alike first, `most` of them:
/// by their place in the list.
pub(super) fn nearest(named: &str, titles: &[&str], most: usize) -> Vec<usize> {
    let wanted = folded(named);
    if wanted.is_empty() {
        return Vec::new();
    }
    let mut ranked: Vec<(f64, usize)> = titles
        .iter()
        .enumerate()
        .map(|(at, title)| (likeness(&wanted, &folded(title)), at))
        .filter(|(alike, _)| *alike >= ALIKE)
        .collect();
    ranked.sort_by(|(a, left), (b, right)| b.total_cmp(a).then(left.cmp(right)));
    ranked.into_iter().take(most).map(|(_, at)| at).collect()
}

/// How alike two folded titles are, from 0 to 1. One that holds the other
/// whole is alike whatever their lengths: "pixel" is looked for in "Broken
/// pixel (short 2)".
fn likeness(one: &str, other: &str) -> f64 {
    let one: Vec<char> = one.chars().collect();
    let other: Vec<char> = other.chars().collect();
    let longest = one.len().max(other.len());
    let shortest = one.len().min(other.len());
    if shortest == 0 {
        return 0.0;
    }
    #[allow(clippy::cast_precision_loss, reason = "titles are short")]
    let share = |part: usize| part as f64 / longest as f64;
    let within = if shortest >= 3 && holds(&one, &other) {
        // Under a title spelt whole with a letter wrong, over the rest.
        share(shortest).mul_add(0.2, 0.7)
    } else {
        0.0
    };
    within.max(1.0 - share(distance(&one, &other)))
}

fn holds(one: &[char], other: &[char]) -> bool {
    let (short, long) = if one.len() <= other.len() {
        (one, other)
    } else {
        (other, one)
    };
    long.windows(short.len()).any(|part| part == short)
}

/// How many letters have to be put in, left out or changed to make one of the
/// other.
fn distance(one: &[char], other: &[char]) -> usize {
    let mut row: Vec<usize> = (0..=other.len()).collect();
    for (i, a) in one.iter().enumerate() {
        let mut corner = row[0];
        row[0] = i + 1;
        for (j, b) in other.iter().enumerate() {
            let changed = corner + usize::from(a != b);
            corner = row[j + 1];
            row[j + 1] = changed.min(row[j] + 1).min(corner + 1);
        }
    }
    row[other.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_is_the_same_whatever_its_case_and_its_brackets() {
        assert_eq!(folded("Harbour Lights (short 2)"), "harbour lights short 2");
        assert_eq!(
            folded("  harbour   lights, SHORT 2 "),
            "harbour lights short 2"
        );
        assert_eq!(folded("Ёлка"), folded("елка"));
        assert_eq!(folded("…"), "");
    }

    #[test]
    fn the_nearest_are_a_letter_away_or_hold_what_was_named() {
        let titles = [
            "Harbour lights",
            "Harbour lights (short)",
            "Winter road",
            "Tide",
        ];
        assert_eq!(nearest("Harbor lights", &titles, 5), [0, 1]);
        assert_eq!(nearest("winter", &titles, 5), [2]);
        assert!(nearest("Paper lanterns", &titles, 5).is_empty());
        assert!(nearest("", &titles, 5).is_empty());
        assert_eq!(nearest("Harbor lights", &titles, 1), [0]);
    }
}
