//! Builds the Russian language pack in `lang/ru/` from open data (ADR 0053).
//!
//!   cargo run --release --example lang_pack -- <sources> <out>
//!
//! `<sources>` holds the files as published:
//!
//! - `accents.json`, `omographs.json`, `yo_words.json`, `yo_homographs.json`:
//!   the dictionaries of ruaccent (MIT), from
//!   <https://huggingface.co/ruaccent/accentuator/tree/main/dictionary>,
//!   unpacked from their `.json.gz`;
//! - `term2freq.dat` - Koziev's word-form frequencies (CC0), from
//!   <https://github.com/Koziev/NLP_Datasets/tree/master/WordformFrequencies>,
//!   unpacked from `term2freq.7z`;
//! - `word2lemma.dat` - his list of word forms with their words (CC0), from
//!   <https://github.com/Koziev/NLP_Datasets/tree/master/Lemmas>, unpacked
//!   from `word2lemma.7z`.
//!
//! It writes `stress.fst` when ruaccent's files are there, and `lemmas.fst`
//! with its `lemmas.txt` and `frequency.fst` when Koziev's are. Rebuild the
//! last three whenever the stemmer changes: the keys are the stemmer's.

mod lemmas;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::Path;

use fst::MapBuilder;
use kilna_lib::words::pack::{self, Reading};
use kilna_lib::words::plain;
use kilna_lib::words::stem::light;

/// How many stems the frequency list keeps: past the hundred thousandth, a
/// stem is rare whatever the threshold.
const RANKS_KEPT: usize = 100_000;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, sources, out] = args.as_slice() else {
        eprintln!("usage: lang_pack <sources> <out>");
        std::process::exit(2);
    };
    let sources = Path::new(sources);
    let out = Path::new(out);
    fs::create_dir_all(out).expect("the output directory can be made");

    if sources.join("accents.json").exists() {
        let stress = stress(sources);
        let forms = stress
            .iter()
            .map(|(form, reading)| (form, pack::encode(reading)));
        write_map(&out.join("stress.fst"), forms);
    }
    if sources.join("term2freq.dat").exists() {
        let met = lemmas::met(sources);
        let lemmas = lemmas::build(sources, &met);
        let keys: BTreeSet<&str> = lemmas.values().map(String::as_str).collect();
        let place: HashMap<&str, u64> = keys.iter().copied().zip(0..).collect();
        write_map(
            &out.join("lemmas.fst"),
            lemmas.iter().map(|(form, key)| (form, place[key.as_str()])),
        );
        let mut text = keys.into_iter().collect::<Vec<_>>().join("\n");
        text.push('\n');
        fs::write(out.join("lemmas.txt"), text).expect("lemmas.txt is written");

        let ranks = frequency(&met, &lemmas);
        write_map(
            &out.join("frequency.fst"),
            ranks.iter().map(|(key, rank)| (key, *rank)),
        );
    }
}

/// Write a finite-state map. The keys come sorted, as a tree gives them.
fn write_map<'k>(path: &Path, entries: impl Iterator<Item = (&'k String, u64)>) {
    let mut builder = MapBuilder::memory();
    let mut count = 0;
    for (key, value) in entries {
        builder.insert(key, value).expect("keys come sorted");
        count += 1;
    }
    let bytes = builder.into_inner().expect("the map is written");
    fs::write(path, &bytes)
        .unwrap_or_else(|cause| panic!("{} is not written: {cause}", path.display()));
    println!("{}: {count} keys, {} bytes", path.display(), bytes.len());
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> T {
    let text = fs::read_to_string(path)
        .unwrap_or_else(|cause| panic!("{} does not read: {cause}", path.display()));
    serde_json::from_str(&text)
        .unwrap_or_else(|cause| panic!("{} is not the JSON expected: {cause}", path.display()))
}

/// Where a stressed spelling ("зам+ок") puts its stress, by the place of the
/// vowel among the word's vowels; and which vowels it writes ё.
fn marks_of(stressed: &str) -> (Option<usize>, Vec<usize>) {
    let mut stress = None;
    let mut yo = Vec::new();
    let mut vowel = 0;
    let mut next_is_stressed = false;
    for letter in stressed.chars() {
        if letter == '+' {
            next_is_stressed = true;
            continue;
        }
        if pack::is_vowel(letter) {
            if next_is_stressed {
                stress = Some(vowel);
            }
            if letter.to_lowercase().next() == Some('ё') {
                yo.push(vowel);
            }
            vowel += 1;
        }
        next_is_stressed = false;
    }
    (stress, yo)
}

fn add_stress(reading: &mut Reading, stress: Option<usize>) {
    if let Some(stress) = stress
        && !reading.stresses.contains(&stress)
    {
        reading.stresses.push(stress);
    }
}

/// Every form, keyed as `plain` writes it, with every stress any source gives
/// it and the vowels its spelling writes ё.
fn stress(sources: &Path) -> BTreeMap<String, Reading> {
    let accents: HashMap<String, String> = read_json(&sources.join("accents.json"));
    let homographs: HashMap<String, Vec<String>> = read_json(&sources.join("omographs.json"));
    let yo_words: HashMap<String, String> = read_json(&sources.join("yo_words.json"));
    let yo_homographs: HashMap<String, String> = read_json(&sources.join("yo_homographs.json"));

    let mut out: BTreeMap<String, Reading> = BTreeMap::new();
    for (form, stressed) in &accents {
        // Affixes ("-де") and forms with no letters are not words of a text.
        if form.starts_with('-') || !form.chars().any(char::is_alphabetic) {
            continue;
        }
        let key = plain(form);
        let (stress, yo) = marks_of(stressed);
        let reading = out.entry(key).or_default();
        add_stress(reading, stress);
        for vowel in yo {
            if !reading.yo.contains(&vowel) {
                reading.yo.push(vowel);
            }
        }
    }
    for (form, variants) in &homographs {
        let reading = out.entry(plain(form)).or_default();
        for variant in variants {
            add_stress(reading, marks_of(variant).0);
        }
    }
    for (plainly, with_yo) in &yo_words {
        let reading = out.entry(plain(plainly)).or_default();
        for vowel in marks_of(with_yo).1 {
            if !reading.yo.contains(&vowel) {
                reading.yo.push(vowel);
            }
        }
    }
    // Only the curated list says the е spelling is a word too: the stress
    // dictionary holds "еж" beside "ёж" for a text typed without ё, and that
    // is not "еж" being a word.
    for plainly in yo_homographs.keys() {
        out.entry(plain(plainly)).or_default().yo_optional = true;
    }
    for reading in out.values_mut() {
        reading.stresses.sort_unstable();
        reading.yo.sort_unstable();
    }
    out
}

/// Every stem of the language by rank, 1 the commonest: each word form's
/// count summed under the key kilna groups it by.
fn frequency(met: &lemmas::Met, lemmas: &BTreeMap<String, String>) -> BTreeMap<String, u64> {
    let mut counts: HashMap<String, u64> = HashMap::new();
    for ((form, _), count) in met {
        let key = lemmas.get(form).cloned().unwrap_or_else(|| light(form));
        *counts.entry(key).or_default() += count;
    }
    let mut ranked: Vec<(String, u64)> = counts.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    ranked
        .into_iter()
        .take(RANKS_KEPT)
        .zip(1..)
        .map(|((key, _), rank)| (key, rank))
        .collect()
}
