//! What the instructions ask for.

use super::*;
use crate::profile::config::{Axis, AxisKind, AxisMark, Tier, WorkKind};

/// The model is told what the author wrote about each axis — the label,
/// the question, the marks of the rubric, the weight — and what the
/// total means; not only a key and a ceiling.
#[test]
fn the_scoring_instruction_carries_labels_rubrics_and_tiers() {
    let mut kind = WorkKind::new("song", "Song");
    kind.axes.push(Axis {
        key: "imagery".into(),
        label: "Imagery".into(),
        weight: 2.0,
        scale: 10.0,
        description: Some("Can the picture be seen?".into()),
        kind: AxisKind::Scale,
        options: Vec::new(),
        rubric: vec![
            AxisMark {
                at: 3.0,
                label: "worn images".into(),
            },
            AxisMark {
                at: 8.0,
                label: "one fresh image per verse".into(),
            },
        ],
    });
    kind.tiers.push(Tier {
        key: "hold".into(),
        label: "Hold".into(),
        min: 55.0,
    });
    kind.tiers.push(Tier {
        key: "clip".into(),
        label: "Clip".into(),
        min: 80.0,
    });
    let config = ProfileConfig {
        format: crate::profile::config::FORMAT,
        work_kinds: vec![kind],
        collection_kinds: Vec::new(),
        work_meta_fields: Vec::new(),
        marks: Vec::new(),
        stages: Vec::new(),
        vibe: None,
        cover_ideas: None,
        cover_references: None,
        guard: None,
        gather_words: None,
        persona: None,
        boards: Vec::new(),
        shorts: None,
        files: None,
        compose: Vec::new(),
        prompts: Vec::new(),
        rhythm: None,
        catalogue_columns: None,
        catalogue_columns_by_kind: None,
        note_kinds: Vec::new(),
        relation_kinds: Vec::new(),
        style_types: Vec::new(),
        overview: None,
        dashboard: None,
    };

    let text = scoring_instruction(&config, "song");

    for expected in [
        "`imagery` — Imagery (0 to 10, weight 2)",
        "Can the picture be seen?",
        "3 — worn images",
        "8 — one fresh image per verse",
        "Clip from 80, Hold from 55",
        "\"imagery\": <0-10>",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in:\n{text}");
    }
}

#[test]
fn a_version_instruction_names_the_role() {
    let text = version_instruction("Critique");
    assert!(text.contains("kept as the Critique"), "{text}");
}
