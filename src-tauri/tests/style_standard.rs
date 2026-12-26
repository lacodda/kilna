//! The standard a style's description is written to (catalogue §3, FR-05),
//! checked on every style kilna ships: the core set of each profile and
//! every pack of the registry.
//!
//! A picture's style names its medium and says what it must not turn into; a
//! layer of the picture starts with the name of its layer; lettering keeps
//! the ink slot and stays readable; a ground says what is not there; an
//! accent gives its colour as #RRGGBB and says where it stops - since
//! v0.207 its words are the prompt's accent line; the dressing, which
//! carries on from the title, holds each caption in brackets, so one nobody
//! fills drops out with its phrase; a look, a place, an angle, a pose, the
//! light, the lens and the grade each end on what they keep out; a movement
//! is one clause of the loop that says how often and what holds still - a
//! camera, what it never does; a sound is production tags with what it does
//! in the mix, when to reach for it, and no artist's name; the rules of a text
//! (v1.40) are sentences the writer can be held to, with what they come to and
//! when to reach for them - known by the type's shape in its profile, for a
//! form of a verse and a form of a song go by one key.
//!
//! A gate since v0.208: every style the line ships meets every point, and a
//! miss fails with the report - every style that misses, under the point it
//! misses. Until then it was a report kept beside the tests, while the core
//! set and the packs were written up to it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use regex::Regex;
use serde_json::Value;

/// One style as shipped, with where it ships.
struct Style {
    /// `core music` or `pack monochrome`.
    source: String,
    key: String,
    type_key: String,
    /// Its type says how a text is written: the profile's word, not the key's.
    rules: bool,
    /// The English name.
    name: String,
    description: String,
    when: Option<String>,
    explanation: Option<Value>,
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(path: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap())
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn styles_of(source: String, list: &Value, rules: &BTreeSet<&str>) -> Vec<Style> {
    list.as_array()
        .into_iter()
        .flatten()
        .map(|entry| Style {
            source: source.clone(),
            key: entry["key"].as_str().unwrap().to_owned(),
            type_key: entry["type"].as_str().unwrap().to_owned(),
            rules: rules.contains(entry["type"].as_str().unwrap()),
            name: entry["label"]["en"]
                .as_str()
                .or_else(|| entry["label"].as_str())
                .unwrap_or_default()
                .to_owned(),
            description: entry["description"].as_str().unwrap_or_default().to_owned(),
            when: entry["when"].as_str().map(str::to_owned),
            explanation: entry.get("explanation").cloned(),
        })
        .collect()
}

/// Every style kilna ships. A profile whose set is the same as one read
/// before it - the track channel ships the Studio's - is read once.
fn shipped() -> Vec<Style> {
    let mut styles = Vec::new();
    let mut sets_seen: BTreeSet<String> = BTreeSet::new();
    let mut profiles: Vec<PathBuf> = std::fs::read_dir(root().join("profiles"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    profiles.sort();
    for path in profiles {
        let profile = read(&path);
        let set = &profile["style_set"];
        if set.as_array().is_none_or(Vec::is_empty) || !sets_seen.insert(set.to_string()) {
            continue;
        }
        let key = profile["key"].as_str().unwrap();
        let rules = profile["config"]["style_types"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|one| one["form"] == "rules")
            .filter_map(|one| one["key"].as_str())
            .collect();
        styles.extend(styles_of(format!("core {key}"), set, &rules));
    }
    let mut packs: Vec<PathBuf> = std::fs::read_dir(root().join("resources/style-registry/packs"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    packs.sort();
    for path in packs {
        let pack = read(&path);
        let id = pack["id"].as_str().unwrap();
        styles.extend(styles_of(
            format!("pack {id}"),
            &pack["bricks"],
            &BTreeSet::new(),
        ));
    }
    styles
}

const SOUND: [&str; 12] = [
    "genre",
    "vocal",
    "bass",
    "mood",
    "texture",
    "tempo",
    "dynamics",
    "era",
    "form",
    "knob",
    "instrument",
    "groove",
];

/// The word a description of a type of picture starts with, as the set
/// writes it: the prompt reads which layer a sentence is about from it.
fn prefix_of(type_key: &str) -> Option<&'static str> {
    Some(match type_key {
        "image-style" => "STYLE:",
        "typography" => "TYPOGRAPHY:",
        "background" => "BACKGROUND:",
        "accent" => "ACCENT:",
        "look" => "LOOK:",
        "environment" => "ENVIRONMENT:",
        "angle" => "ANGLE:",
        "pose" => "POSE:",
        "layering" => "LAYERING:",
        "composition" => "COMPOSITION:",
        "lighting" => "LIGHTING:",
        "optics" => "OPTICS:",
        "grading" => "GRADING:",
        key if key.starts_with("motion-") => "MOTION:",
        _ => return None,
    })
}

/// Names a sound must not carry (catalogue §2.2): a pack is "in the spirit
/// of" an artist, and the prompt it writes names none.
const ARTISTS: [&str; 26] = [
    "prodigy",
    "depeche",
    "кино",
    "молчат дома",
    "portishead",
    "massive attack",
    "radiohead",
    "billie eilish",
    "finneas",
    "linkin park",
    "bring me the horizon",
    "carpenter brut",
    "perturbator",
    "земфир",
    "сплин",
    "max richter",
    "arnalds",
    "deftones",
    "nine inch nails",
    "m83",
    "kavinsky",
    "burial",
    "moderat",
    "tame impala",
    "shortparis",
    "аукцыон",
];

fn words(text: &str) -> usize {
    text.split_whitespace().count()
}

/// The points `style` misses, by name.
fn misses(style: &Style) -> Vec<&'static str> {
    let text = style.description.as_str();
    let has = |pattern: &str| Regex::new(pattern).unwrap().is_match(text);
    let mut missed = Vec::new();
    if let Some(prefix) = prefix_of(&style.type_key)
        && !text.starts_with(prefix)
    {
        missed.push("prefix");
    }
    let said = |lang: &str| {
        style
            .explanation
            .as_ref()
            .and_then(|one| one[lang].as_str())
            .is_some_and(|words| !words.trim().is_empty())
    };
    let explained = said("en") && said("ru");
    let timed = style
        .when
        .as_deref()
        .is_some_and(|when| !when.trim().is_empty());
    match style.type_key.as_str() {
        _ if style.rules => {
            // A name and a wave of the hand hold nobody to anything.
            if words(text) < 40 || !text.trim_end().ends_with('.') {
                missed.push("rules");
            }
            if !explained {
                missed.push("explanation");
            }
            if !timed {
                missed.push("when");
            }
        }
        "image-style" => {
            // Medium, optics, grain, light and palette take words: the
            // catalogue's samples run to fifty and more.
            if words(text) < 40 {
                missed.push("exhaustive");
            }
            if !has(r"(?i)\b(avoid|no|not|never|without|zero|strictly)\b") {
                missed.push("exclusion");
            }
        }
        "typography" => {
            if !has(r"\[[^\]]*\{ink\}[^\]]*\]") {
                missed.push("inkSlot");
            }
            if !has(r"(?i)legib|readab") {
                missed.push("legible");
            }
        }
        "background" => {
            if !has(r"(?i)\b(strictly|only|without|no|never|not)\b") {
                missed.push("boundary");
            }
        }
        "accent" => {
            if !has(r"#[0-9A-Fa-f]{6}\b") {
                missed.push("hex");
            }
            if !has(r"(?i)\b(strictly|only|without|never|not|no)\b") {
                missed.push("boundary");
            }
        }
        "dressing" => {
            // What is left once every bracketed phrase drops out: no slot.
            let bare = Regex::new(r"\[[^\]]*\]").unwrap().replace_all(text, "");
            if bare.contains('{') {
                missed.push("bareSlot");
            }
        }
        "look" | "environment" | "angle" | "pose" | "lighting" | "optics" | "grading" => {
            if !has(r"(?i)\b(avoid|no|not|never|without|zero|strictly)\b") {
                missed.push("exclusion");
            }
        }
        key if key.starts_with("motion-") => {
            if words(text) < 18 {
                missed.push("physics");
            }
            // Joined with the others into the loop's one sentence.
            if text.trim_end().trim_end_matches('.').contains(['.', ';']) {
                missed.push("clause");
            }
            if !has(
                r"(?i)\b(every|once|twice|steady|steadily|even|gentle|gently|intermittent|intermittently|occasional|occasionally|periodic|rhythm|pace|slow|slowly|throughout|brief|briefly)\b",
            ) {
                missed.push("periodicity");
            }
            let still = if key == "motion-camera" {
                r"(?i)\b(no|never|zero|without)\b.*\b(pan|pans|tilt|tilts|zoom|zooms|shake|roll)\b"
            } else {
                r"(?i)\b(still|stillness|calm|static|unmoving|motionless|rest of|everything else)\b"
            };
            if !has(still) {
                missed.push("stillness");
            }
        }
        key if SOUND.contains(&key) => {
            if text.trim_end().ends_with('.') || words(text) > 16 {
                missed.push("tags");
            }
            if !explained {
                missed.push("explanation");
            }
            if !timed {
                missed.push("when");
            }
            let lower = text.to_lowercase();
            // As a word of its own: "moderate" does not name Moderat.
            if ARTISTS.iter().any(|name| {
                Regex::new(&format!(r"\b{}\b", regex::escape(name)))
                    .unwrap()
                    .is_match(&lower)
            }) {
                missed.push("artist");
            }
        }
        _ => {}
    }
    missed
}

/// The report: a line of totals, then every point with the styles missing
/// it, by type.
fn report(styles: &[Style]) -> String {
    let mut by_point: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut missing = 0;
    for style in styles {
        let missed = misses(style);
        if !missed.is_empty() {
            missing += 1;
        }
        for point in missed {
            by_point
                .entry(format!("{}.{point}", style.type_key))
                .or_default()
                .push(format!("{}: {}", style.source, style.key));
        }
    }
    let points: usize = by_point.values().map(Vec::len).sum();
    let mut page = format!(
        "# The style standard (catalogue §3) on every style kilna ships.\n\
         # {missing} of {} styles miss {points} points.\n",
        styles.len()
    );
    for (point, styles) in &by_point {
        page.push_str(&format!("\n{point} {}\n", styles.len()));
        for style in styles {
            page.push_str(&format!("  {style}\n"));
        }
    }
    page
}

#[test]
fn every_shipped_style_is_held_to_the_standard() {
    let styles = shipped();
    assert!(
        styles.len() > 500,
        "the core set and the packs are read: {} styles",
        styles.len()
    );
    let missing = styles
        .iter()
        .filter(|style| !misses(style).is_empty())
        .count();
    assert_eq!(missing, 0, "{}", report(&styles));
}

/// A type with a standard of its own (v1.7, ADR 0167) is held to all its
/// parts: what a style is silent about is drawn anew every time.
#[test]
fn every_shipped_style_of_a_type_with_a_standard_says_all_its_parts() {
    let mut held = 0;
    let mut short = Vec::new();
    for style in shipped() {
        let Some(standard) = kilna_lib::style_standard::of(&style.type_key) else {
            continue;
        };
        held += 1;
        let lacks = standard.lacks(&style.description);
        if !lacks.is_empty() {
            short.push(format!(
                "{}: {} lacks {}",
                style.source,
                style.key,
                lacks.join(", ")
            ));
        }
    }
    assert!(
        held >= 625,
        "every type of picture with a standard is read: {held}"
    );
    assert!(short.is_empty(), "{}", short.join("\n"));
}

/// The points are the catalogue's own samples' points: each of them passes.
#[test]
fn the_catalogues_samples_meet_the_standard() {
    let sample = |type_key: &str, description: &str| Style {
        source: "catalogue".into(),
        key: "sample".into(),
        type_key: type_key.into(),
        rules: false,
        name: "Sample".into(),
        description: description.into(),
        when: Some("When the song is a quiet story told close.".into()),
        explanation: Some(
            serde_json::json!({"en": "A low alto, close.", "ru": "Низкий альт, близко."}),
        ),
    };
    let samples = [
        sample(
            "image-style",
            "STYLE: raw monochrome 35mm black-and-white street photograph shot on pushed Ilford Delta 3200 film with silver-gelatin darkroom contrast: coarse organic silver grain, crushed ink-black shadows swallowing background clutter, chalk-white blown highlights under direct compact flash, slight motion blur and candid asymmetrical street framing, zero grey digital smoothness. Strictly black-and-white monochrome; no colour tint, no sepia, no CGI polish.",
        ),
        sample(
            "typography",
            "TYPOGRAPHY: utilitarian industrial stencil lettering set in bold condensed grotesk with crisp spray-bridge cutouts inside closed counters[, in {ink}]; keep letterforms legible and unbent without 3D bevels or glossy shadows.",
        ),
        sample(
            "background",
            "BACKGROUND: deep matte charcoal cyclorama backdrop (#141519) with a seamless curved floor-to-wall gradient; strictly no room corners, furniture or props.",
        ),
        sample(
            "accent",
            "ACCENT: tactile fluorescent risograph pink pigment (#FF48B0), applied strictly to secondary key details without flooding the overall scene.",
        ),
        sample(
            "dressing",
            "Dressing framing element: a narrow vertical paper sash hugging one outer edge of the frame[, carrying a tiny stacked label \"{brand}\" at the top][, serial index \"{num}\" in crisp monospace].",
        ),
        sample(
            "lighting",
            "LIGHTING: controlled theatrical split lighting balancing a cool cyan-slate key against a restrained deep magenta-amber rim; crisp falloff without clipping skin highlights.",
        ),
        sample(
            "motion-subject",
            "MOTION: the subject stands nearly still and blinks once naturally every few seconds with soft unhurried eyelids, keeping posture, head angle and expression completely calm between blinks.",
        ),
        sample(
            "motion-camera",
            "MOTION: the camera stays strictly locked on a static tripod with zero pan, tilt or zoom throughout the clip, so every bit of life comes from the scene.",
        ),
        sample(
            "vocal",
            "low smoky female alto vocal, restrained close-mic delivery",
        ),
    ];
    for one in &samples {
        assert_eq!(misses(one), Vec::<&str>::new(), "{}", one.type_key);
    }
    let named = sample("bass", "chorused bassline in the manner of Depeche Mode");
    assert_eq!(misses(&named), ["artist"]);
    let bare = sample("dressing", "Add the number {num} in a corner.");
    assert_eq!(misses(&bare), ["bareSlot"]);
}

/// A pack brings what the set has not (v0.206): the set took the first
/// styles of some packs, and a pack that still carried one would meet the
/// set's style of the same name and leave it out unsaid.
#[test]
fn a_pack_never_repeats_a_style_of_the_set() {
    let styles = shipped();
    let core: Vec<&Style> = styles
        .iter()
        .filter(|s| s.source.starts_with("core "))
        .collect();
    let mut repeated = Vec::new();
    for style in styles.iter().filter(|s| s.source.starts_with("pack ")) {
        if core.iter().any(|one| {
            one.type_key == style.type_key
                && (one.key == style.key || one.name.eq_ignore_ascii_case(&style.name))
        }) {
            repeated.push(format!("{}: {}", style.source, style.key));
        }
    }
    assert_eq!(repeated, Vec::<String>::new());
}
