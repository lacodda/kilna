//! Reading a proposal out of an answer.

/// A reply's answer holding the block is three ways to answer; one
/// without it is the reply itself (v0.162).
#[test]
fn a_replys_answer_is_three_ways_when_it_holds_the_block() {
    let body = "```json
{\"language\": \"Spanish\", \"translation\": \"что это за инструмент?\",                     \"context\": \"\", \"variants\": [{\"reply\": \"Es un charango.\", \"translation\":                     \"Это чаранго.\"}, {\"reply\": \"Un charango, ¡pequeño y ruidoso!\"}, {\"reply\": \"  \"}]}
```";
    let Proposal::Reply {
        variants,
        translation,
        context,
        language,
        ..
    } = read_reply(body, "c1")
    else {
        panic!("not a reply")
    };
    assert_eq!(variants.len(), 2, "an empty reply is no way to answer");
    assert_eq!(variants[0].translation.as_deref(), Some("Это чаранго."));
    assert_eq!(translation.as_deref(), Some("что это за инструмент?"));
    assert_eq!(context, None);
    assert_eq!(language.as_deref(), Some("Spanish"));

    let Proposal::Reply { variants, .. } = read_reply("Thank you, friend!", "c1") else {
        panic!("not a reply")
    };
    assert!(variants.is_empty());
}

use super::*;
use crate::db;
use crate::profile;

fn config() -> ProfileConfig {
    let conn = db::open_in_memory().unwrap();
    profile::seed(&conn, profile::DEFAULT_KIND).unwrap();
    profile::active(&conn).unwrap().unwrap().config
}

fn block(inner: &str) -> String {
    format!("Here is what I think.\n\n```json\n{inner}\n```")
}

/// The instructions are prose a model reads: a run of spaces in the middle
/// of a sentence is a line continuation that went wrong in the source —
/// the class of damage a patch script did here once, which compiles and
/// reads as garbage.
#[test]
fn the_comment_instructions_read_as_sentences() {
    for text in [
        comment_instruction("2026-09-22"),
        replies_instruction("Russian"),
    ] {
        assert!(!text.contains("   "), "a hole in the prose: {text:?}");
        assert!(
            text.starts_with("\n\n"),
            "set apart from the prompt above it"
        );
    }
    assert!(comment_instruction("2026-09-22").contains("```json\n{\n  \"author\""));
}

#[test]
fn a_comment_is_read_out_of_its_block() {
    let answer = block(
        r#"{"author": "anna", "text": "  loved the bridge  ", "day": "2026-02-30", "about": "Harbour lights"}"#,
    );

    let Ok(Proposal::Comment {
        channel,
        body,
        author,
        commented_on,
        about,
        work_id,
    }) = read_comment(&answer, "main", Some("w1".into()))
    else {
        panic!("a comment should have been read");
    };

    assert_eq!(channel, "main");
    assert_eq!(work_id.as_deref(), Some("w1"));
    assert_eq!(body, "loved the bridge");
    assert_eq!(author.as_deref(), Some("anna"));
    assert_eq!(
        commented_on, None,
        "the 30th of February is dropped, not kept"
    );
    assert_eq!(about.as_deref(), Some("Harbour lights"));
}

#[test]
fn a_comment_with_no_words_is_refused_with_the_reason() {
    assert!(read_comment("no block at all", "main", None).is_err());
    assert!(read_comment(&block(r#"{"author": "anna", "text": "  "}"#), "main", None).is_err());
    assert!(read_comment(&block(r#"{"text": null}"#), "main", None).is_err());
}

fn score_of(proposal: Proposal) -> (Map<String, Value>, Option<String>, Vec<String>, Vec<String>) {
    let Proposal::Score {
        axes,
        note,
        unknown,
        missing,
        ..
    } = proposal
    else {
        panic!("a fenced block reads as a score");
    };
    (axes, note, unknown, missing)
}

#[test]
fn a_well_formed_block_is_read() {
    let config = config();
    let first = config.work_kinds[0].axes[0].key.clone();
    let body = block(&format!(
        r#"{{"axes": {{"{first}": 7}}, "note": "the chorus carries it"}}"#
    ));

    let (axes, note, _, _) = score_of(read_score(&body, &config, "song").unwrap());

    assert_eq!(axes.get(&first).and_then(Value::as_f64), Some(7.0));
    assert_eq!(note.as_deref(), Some("the chorus carries it"));
}

#[test]
fn a_score_may_say_what_the_work_feels_like_in_the_profiles_words() {
    let config = config();
    let first = config.work_kinds[0].axes[0].key.clone();
    let body = block(&format!(
        r#"{{"axes": {{"{first}": 7}}, "note": "n",
            "vibe": {{"mood": "melancholy", "character": "sunny", "complexity": "complex"}}}}"#
    ));

    let Some(Proposal::Score {
        vibe, vibe_dropped, ..
    }) = read_score(&body, &config, "song")
    else {
        panic!("a score");
    };
    // A word the profile does not have is dropped, and named (v0.169);
    // the marks stand.
    assert_eq!(vibe_dropped, vec!["sunny".to_owned()]);
    assert_eq!(
        vibe,
        Some(crate::work::Vibe {
            mood: Some("melancholy".into()),
            character: None,
            complexity: Some("complex".into()),
        })
    );

    let without = block(&format!(r#"{{"axes": {{"{first}": 7}}}}"#));
    let Some(Proposal::Score {
        vibe, vibe_dropped, ..
    }) = read_score(&without, &config, "song")
    else {
        panic!("a score");
    };
    assert_eq!(vibe, None, "a score without a vibe proposes none");
    assert!(vibe_dropped.is_empty());
    // And the instruction asks for one, by the profile's words.
    let asked = scoring_instruction(&config, "song");
    assert!(asked.contains("\"vibe\""), "{asked}");
    assert!(asked.contains("melancholy"), "{asked}");
}

#[test]
fn prose_without_a_block_proposes_nothing() {
    let config = config();

    assert_eq!(
        read_score("I would call it strong, maybe a 7.", &config, "song"),
        None,
        "an answer in prose is a reply to read, not a failure"
    );
}

#[test]
fn an_axis_the_profile_does_not_have_is_named_not_applied() {
    let config = config();
    let first = config.work_kinds[0].axes[0].key.clone();
    let body = block(&format!(r#"{{"axes": {{"{first}": 5, "vibes": 9}}}}"#));

    let (axes, _, unknown, _) = score_of(read_score(&body, &config, "song").unwrap());

    assert!(!axes.contains_key("vibes"));
    assert_eq!(unknown, vec!["vibes".to_owned()]);
}

#[test]
fn axes_the_answer_skipped_are_reported() {
    let config = config();
    let first = config.work_kinds[0].axes[0].key.clone();
    let body = block(&format!(r#"{{"axes": {{"{first}": 5}}}}"#));

    let (_, _, _, missing) = score_of(read_score(&body, &config, "song").unwrap());

    assert_eq!(missing.len(), config.work_kinds[0].axes.len() - 1);
    assert!(!missing.contains(&first));
}

#[test]
fn a_value_past_the_scale_is_clamped_not_refused() {
    let config = config();
    let axis = config.work_kinds[0].axes[0].clone();
    let body = block(&format!(
        r#"{{"axes": {{"{}": {}}}}}"#,
        axis.key,
        axis.scale + 4.0
    ));

    let (axes, _, _, _) = score_of(read_score(&body, &config, "song").unwrap());

    assert_eq!(
        axes.get(&axis.key).and_then(Value::as_f64),
        Some(axis.scale),
        "\"as high as it goes\" is an opinion worth keeping"
    );
}

#[test]
fn a_negative_value_is_clamped_to_zero() {
    let config = config();
    let first = config.work_kinds[0].axes[0].key.clone();
    let body = block(&format!(r#"{{"axes": {{"{first}": -3}}}}"#));

    let (axes, _, _, _) = score_of(read_score(&body, &config, "song").unwrap());

    assert_eq!(axes.get(&first).and_then(Value::as_f64), Some(0.0));
}

#[test]
fn a_block_naming_only_unknown_axes_proposes_nothing() {
    let config = config();
    let body = block(r#"{"axes": {"vibes": 9, "energy": 4}}"#);

    assert_eq!(
        read_score(&body, &config, "song"),
        None,
        "an empty snapshot is not worth offering to write"
    );
}

#[test]
fn the_last_block_wins_over_an_example() {
    let config = config();
    let axis = config.work_kinds[0].axes[0].key.clone();
    let body = format!(
        "The shape looks like this:\n\n```json\n{{\"axes\": {{\"{axis}\": 0}}}}\n```\n\n\
         And here is my actual answer:\n\n```json\n{{\"axes\": {{\"{axis}\": 8}}}}\n```"
    );

    let (axes, _, _, _) = score_of(read_score(&body, &config, "song").unwrap());

    assert_eq!(
        axes.get(&axis).and_then(Value::as_f64),
        Some(8.0),
        "what the answer settled on comes last"
    );
}

#[test]
fn an_unfenced_object_is_not_a_proposal() {
    let config = config();
    let axis = config.work_kinds[0].axes[0].key.clone();
    let body = format!("I would write {{\"axes\": {{\"{axis}\": 7}}}} if you asked.");

    assert_eq!(read_score(&body, &config, "song"), None);
}

#[test]
fn a_release_answer_keeps_the_kinds_fields_tidied_and_names_the_rest() {
    use crate::profile::config::{ReleaseField, ReleaseFieldType};
    let fields = vec![
        ReleaseField::new("title", "Title", ReleaseFieldType::Line),
        ReleaseField::new("tags", "Tags", ReleaseFieldType::Tags),
    ];
    let body = "Kept it short.\n\n```json\n{\"fields\": {\"title\": \"Harbour\\n  lights\", \"tags\": [\"sea\", \"Sea\", \"night\"], \"mood\": \"x\"}}\n```";

    let Ok(Proposal::Release {
        release_id,
        fields: kept,
        unknown,
        ..
    }) = read_release(body, "r-1", &fields)
    else {
        panic!("a release answer reads as one");
    };

    assert_eq!(release_id, "r-1");
    assert_eq!(kept.get("title"), Some(&Value::from("Harbour lights")));
    assert_eq!(kept.get("tags"), Some(&Value::from("sea, night")));
    assert_eq!(unknown, vec!["mood".to_owned()]);
    assert!(
        read_release("```json\n{\"fields\": {}}\n```", "r-1", &fields).is_err(),
        "an answer that fills nothing is refused with the reason"
    );
    assert!(
        read_release("```json\n{\"title\": \"bare\"}\n```", "r-1", &fields).is_ok(),
        "the bare object a model sometimes writes says the same thing"
    );
}

#[test]
fn a_block_of_another_language_is_ignored() {
    let config = config();
    let axis = config.work_kinds[0].axes[0].key.clone();
    let body = format!("```python\n{{\"axes\": {{\"{axis}\": 7}}}}\n```");

    assert_eq!(read_score(&body, &config, "song"), None);
}

#[test]
fn broken_json_inside_the_fence_proposes_nothing() {
    let config = config();

    assert_eq!(read_score(&block("{axes: oops"), &config, "song"), None);
}

#[test]
fn an_unclosed_fence_proposes_nothing() {
    let config = config();
    let axis = config.work_kinds[0].axes[0].key.clone();
    let body = format!("```json\n{{\"axes\": {{\"{axis}\": 7}}}}");

    assert_eq!(
        read_score(&body, &config, "song"),
        None,
        "a block that never ended may be a truncated answer"
    );
}

#[test]
fn a_blank_note_is_dropped_rather_than_stored_empty() {
    let config = config();
    let first = config.work_kinds[0].axes[0].key.clone();
    let body = block(&format!(r#"{{"axes": {{"{first}": 5}}, "note": "   "}}"#));

    let (_, note, _, _) = score_of(read_score(&body, &config, "song").unwrap());

    assert_eq!(note, None);
}

#[test]
fn the_instruction_names_every_axis_with_its_scale() {
    let config = config();

    let instruction = scoring_instruction(&config, "song");

    for axis in &config.work_kinds[0].axes {
        assert!(
            instruction.contains(&axis.key),
            "every axis must be named: {}",
            axis.key
        );
    }
    assert!(
        instruction.contains("```json"),
        "the block has to be findable"
    );
}

#[test]
fn fields_are_checked_against_the_profile_and_blanks_are_dropped() {
    let config = config();
    let first = config.work_meta_fields[0].key.clone();
    let mut raw = Map::new();
    raw.insert(first.clone(), Value::from("three"));
    raw.insert("colour".into(), Value::from("blue"));
    raw.insert("premise".into(), Value::from("   "));

    let (fields, unknown) = fields_from(raw, &config);

    assert_eq!(fields.get(&first).and_then(Value::as_str), Some("three"));
    assert!(
        !fields.contains_key("premise"),
        "a blank value must not blank a field"
    );
    assert_eq!(unknown, vec!["colour".to_owned()]);
}

#[test]
fn a_stored_proposal_reads_back_as_it_was_written() {
    let proposal = Proposal::Work(Box::new(WorkPackage {
        vibe: None,
        title: Some("Harbour lights".into()),
        work_kind: Some("song".into()),
        fields: Map::new(),
        unknown_fields: Vec::new(),
        versions: vec![PackagedVersion {
            role: "lyrics".into(),
            body: "one line".into(),
            label: None,
            from: None,
        }],
        score: None,
        notes: Vec::new(),
        scenes: Vec::new(),
        releases: Vec::new(),
        trials: Vec::new(),
        boards: Vec::new(),
        bank: Vec::new(),
        properties: Vec::new(),
        properties_left_out: Vec::new(),
        from: None,
        cuts: Vec::new(),
        ideas: Vec::new(),
        ideas_dropped: Vec::new(),
    }));
    let stored = serde_json::to_value(&proposal).unwrap();
    assert_eq!(stored["kind"], "work");
    assert!(
        stored.get("fields").is_none(),
        "empty parts are not written"
    );
    let read: Proposal = serde_json::from_value(stored).unwrap();
    assert_eq!(read, proposal);
}

#[test]
fn a_storyboard_block_is_read_and_a_wrong_word_is_refused_with_its_reason() {
    let config = config();
    let kind = config.vocabulary("video");

    let read = read_scenes(
        &block(
            r#"{"scenes": [{"section": "intro", "shot_type": "wide", "layer": "story", "description": "the harbour", "blocks": {"still": "cranes"}}]}"#,
        ),
        kind,
        BoardChange::Replace,
        None,
        None,
    );
    let ReadScenes::Proposal(boxed) = read else {
        panic!("a board is read: {read:?}");
    };
    let Proposal::Scenes { scenes, change } = *boxed else {
        panic!("a board");
    };
    assert_eq!(change, BoardChange::Replace);
    assert_eq!(scenes[0].shot_type.as_deref(), Some("wide"));
    assert_eq!(scenes[0].layer.as_deref(), Some("story"));
    assert_eq!(scenes[0].blocks["still"], "cranes");

    assert_eq!(
        read_scenes("only prose", kind, BoardChange::Replace, None, None),
        ReadScenes::Nothing
    );
    let ReadScenes::Refused(why) = read_scenes(
        &block(r#"{"scenes": [{"shot_type": "closeup"}]}"#),
        kind,
        BoardChange::Replace,
        None,
        None,
    ) else {
        panic!("a wrong word is refused with its reason");
    };
    assert!(why.contains("closeup"), "{why}");
    let ReadScenes::Refused(why) = read_scenes(
        &block(r#"{"scenes": [{"layer": "backdrop"}]}"#),
        kind,
        BoardChange::Replace,
        None,
        None,
    ) else {
        panic!("a wrong layer is refused with its reason");
    };
    assert!(why.contains("backdrop"), "{why}");
    let ReadScenes::Refused(why) = read_scenes(
        &block(r#"{"scenes": []}"#),
        kind,
        BoardChange::Add,
        None,
        None,
    ) else {
        panic!("an empty board is refused");
    };
    assert!(why.contains("names no scenes"), "{why}");
}

#[test]
fn a_revision_names_its_numbers_and_holds_to_its_scene() {
    let config = config();
    let kind = config.vocabulary("video");

    let ReadScenes::Refused(why) = read_scenes(
        &block(r#"{"scenes": [{"blocks": {"still": "x"}}]}"#),
        kind,
        BoardChange::Revise,
        None,
        None,
    ) else {
        panic!("a revision without numbers is refused");
    };
    assert!(why.contains("has no `position`"), "{why}");

    let ReadScenes::Refused(why) = read_scenes(
        &block(r#"{"scenes": [{"position": 2, "blocks": {"still": "x"}}]}"#),
        kind,
        BoardChange::Revise,
        Some(1),
        None,
    ) else {
        panic!("a revision of another scene is refused");
    };
    assert!(
        why.contains("revised scene 2; the action was about scene 1"),
        "{why}"
    );

    let ReadScenes::Proposal(boxed) = read_scenes(
        &block(r#"{"scenes": [{"position": 1, "blocks": {"still": "x"}}]}"#),
        kind,
        BoardChange::Revise,
        Some(1),
        None,
    ) else {
        panic!("the scene's own revision is read");
    };
    let Proposal::Scenes { scenes, change } = *boxed else {
        panic!("a board");
    };
    assert_eq!(change, BoardChange::Revise);
    assert_eq!(scenes[0].position, Some(1));
}

/// An action aimed at one block says so, and holds the answer to it: a
/// reply that rewrites another block is refused rather than applied
/// quietly over a prompt nobody asked about.
#[test]
fn an_action_about_one_block_asks_for_it_and_holds_the_answer_to_it() {
    let config = config();
    let kind = config.vocabulary("video");

    let aimed = scenes_instruction(kind, BoardChange::Revise, Some(2), Some("motion"));
    assert!(aimed.contains("The scene is number 2."), "{aimed}");
    assert!(
        aimed.contains("`motion` block only"),
        "the instruction names the block: {aimed}"
    );
    assert!(
        aimed.contains("leave every other block out"),
        "and says what to leave alone: {aimed}"
    );
    // A continued line in Rust keeps the next line's indentation unless
    // the backslash eats it, and `cargo fmt` then joins the two with the
    // spaces still in. The sentence is read by a model and, in the
    // preview dialog, by a person; a run of spaces inside it is the tell.
    // Checked on the prose, not on the json example above it, which is
    // indented on purpose.
    let prose = aimed
        .rsplit("```")
        .next()
        .expect("the instruction carries its example");
    assert!(
        !prose.contains("  "),
        "the sentence carries a wrapped line's indentation: {prose:?}"
    );

    let read = read_scenes(
        &block(r#"{"scenes": [{"position": 2, "blocks": {"motion": "a slower push"}}]}"#),
        kind,
        BoardChange::Revise,
        Some(2),
        Some("motion"),
    );
    assert!(
        matches!(read, ReadScenes::Proposal(_)),
        "the block it was asked for is read"
    );

    let ReadScenes::Refused(why) = read_scenes(
        &block(r#"{"scenes": [{"position": 2, "blocks": {"motion": "ok", "still": "and this"}}]}"#),
        kind,
        BoardChange::Revise,
        Some(2),
        Some("motion"),
    ) else {
        panic!("an answer that writes another block is refused");
    };
    assert!(
        why.contains("`still` block") && why.contains("about `motion`"),
        "{why}"
    );
}

#[test]
fn the_scenes_instruction_names_the_kinds_words_and_the_change() {
    let config = config();
    let kind = config.vocabulary("video");

    let whole = scenes_instruction(kind, BoardChange::Replace, None, None);
    assert!(whole.contains("`wide` = Wide"), "{whole}");
    assert!(
        whole.contains("- `still` — Still frame: The frame as a picture"),
        "{whole}"
    );
    assert!(whole.contains("numbered from 1 in order"), "{whole}");
    assert!(
        whole.contains("\"shot_type\": \"<a key from the kinds of shot>\""),
        "{whole}"
    );
    assert!(whole.contains("`story` = Story"), "{whole}");
    assert!(
        whole.contains("\"layer\": \"<a key from the layers>\""),
        "{whole}"
    );

    let one = scenes_instruction(kind, BoardChange::Revise, Some(3), None);
    assert!(one.contains("this one scene only"), "{one}");
    assert!(one.contains("The scene is number 3."), "{one}");

    let added = scenes_instruction(kind, BoardChange::Add, None, None);
    assert!(added.contains("leave `position` out"), "{added}");

    // How long a scene lasts is said only where the kind says it.
    assert!(!whole.contains("A scene lasts"), "{whole}");
    let mut timed = kind.clone();
    timed.scene_seconds = Some(crate::profile::config::SceneSeconds { min: 2.0, max: 8.0 });
    let whole = scenes_instruction(&timed, BoardChange::Replace, None, None);
    assert!(
        whole.contains("A scene lasts from 2 to 8 seconds"),
        "{whole}"
    );
}
