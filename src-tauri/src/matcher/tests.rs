use super::*;
use crate::fixtures;

fn works() -> (Connection, Vec<Work>) {
    let (conn, profile_id) = fixtures::workspace();
    let dawn = fixtures::work(&conn, &profile_id, "video", "Dawn over the Harbour");
    let dusk = fixtures::work(&conn, &profile_id, "video", "Dusk");
    let mut lantern = fixtures::work(&conn, &profile_id, "video", "Ёлка");
    lantern.cover.scene = "Paper lanterns over a river at night, warm light".into();
    (conn, vec![dawn, dusk, lantern])
}

fn by_name<'a>(matched: &'a [MediaMatch], name: &str) -> &'a MediaMatch {
    matched.iter().find(|one| one.name == name).unwrap()
}

#[test]
fn words_are_compared_without_case_punctuation_or_yo() {
    assert_eq!(
        normalized("Dawn: over the HARBOUR!"),
        "dawn over the harbour"
    );
    assert_eq!(normalized("Ёлка_у_дома"), "елка у дома");
    assert_eq!(normalized("  --  "), "");
}

#[test]
fn a_file_named_by_its_works_id_is_that_works() {
    let (_conn, works) = works();
    let short = &works[1].id[..8];
    let matched = match_files(&[format!("C:/dl/render-{short}.mp4")], &works, None);

    assert_eq!(matched[0].work_id.as_deref(), Some(works[1].id.as_str()));
    assert_eq!(matched[0].by, Some(MatchedBy::Id));
    assert_eq!(matched[0].role, MediaRole::Video);
}

#[test]
fn a_title_in_the_name_matches_the_longest_title_it_holds() {
    let (_conn, works) = works();
    let matched = match_files(
        &[
            "C:/dl/Dawn over the Harbour.mp3".to_owned(),
            "C:/dl/dusk-final-mix.wav".to_owned(),
            "C:/dl/ёлка (1).mp3".to_owned(),
            "C:/dl/ёлка.mp3".to_owned(),
        ],
        &works,
        None,
    );

    let dawn = by_name(&matched, "Dawn over the Harbour.mp3");
    assert_eq!(dawn.work_id.as_deref(), Some(works[0].id.as_str()));
    assert_eq!(dawn.by, Some(MatchedBy::Title));
    assert_eq!(dawn.role, MediaRole::FinalAudio);
    let dusk = by_name(&matched, "dusk-final-mix.wav");
    assert_eq!(dusk.work_id.as_deref(), Some(works[1].id.as_str()));
    let again = by_name(&matched, "ёлка (1).mp3");
    assert_eq!(again.work_id.as_deref(), Some(works[2].id.as_str()));
    assert!(again.duplicate, "a second download is marked");
    assert_eq!(
        again.role,
        MediaRole::CandidateAudio,
        "a duplicate is no final"
    );
    let original = by_name(&matched, "ёлка.mp3");
    assert_eq!(
        original.role,
        MediaRole::FinalAudio,
        "a duplicate sorted first takes no place from the original"
    );
}

#[test]
fn a_picture_named_after_its_cover_prompt_is_that_works_cover() {
    let (_conn, works) = works();
    let matched = match_files(
        &[
            "C:/dl/Paper_lanterns_over_a_river_at_night.png".to_owned(),
            "C:/dl/paper_lanterns_over_a.webp".to_owned(),
            "C:/dl/202604112318.png".to_owned(),
        ],
        &works,
        None,
    );

    let first = by_name(&matched, "Paper_lanterns_over_a_river_at_night.png");
    assert_eq!(first.work_id.as_deref(), Some(works[2].id.as_str()));
    assert_eq!(first.by, Some(MatchedBy::CoverPrompt));
    assert_eq!(first.role, MediaRole::FinalCover);
    let second = by_name(&matched, "paper_lanterns_over_a.webp");
    assert_eq!(
        second.role,
        MediaRole::CandidateCover,
        "the next one is to choose from"
    );
    let blind = by_name(&matched, "202604112318.png");
    assert_eq!(blind.work_id, None, "a moment for a name is not guessed");
    assert_eq!(blind.kind, "image");
}

#[test]
fn a_name_two_works_answer_equally_is_left_to_the_person() {
    let (conn, mut works) = works();
    let profile_id = works[0].profile_id.clone();
    works.push(fixtures::work(&conn, &profile_id, "video", "Dusk"));
    let matched = match_files(&["C:/dl/Dusk.mp3".to_owned()], &works, None);

    assert_eq!(matched[0].work_id, None);
    assert_eq!(matched[0].ambiguous.len(), 2);
}

/// Works meant to run 2:00, 3:00 and 3:00 - two of them called the same.
fn timed() -> (Connection, Vec<Work>) {
    let (conn, profile_id) = fixtures::workspace();
    let mut works = vec![
        fixtures::work(&conn, &profile_id, "video", "Morning"),
        fixtures::work(&conn, &profile_id, "video", "Tide"),
        fixtures::work(&conn, &profile_id, "video", "Tide"),
    ];
    works[0]
        .meta
        .insert("duration".into(), serde_json::json!(120));
    works[1]
        .meta
        .insert("duration".into(), serde_json::json!(180));
    works[2]
        .meta
        .insert("duration".into(), serde_json::json!("6:00"));
    (conn, works)
}

/// Lengths handed in by name, as the tracks' files would say.
fn lengths(seconds: &[(&str, f64)]) -> impl Fn(&Path, MediaKind) -> TrackFacts {
    let seconds: Vec<(String, f64)> = seconds
        .iter()
        .map(|(name, length)| ((*name).to_owned(), *length))
        .collect();
    move |path, _| TrackFacts {
        title: None,
        seconds: seconds
            .iter()
            .find(|(name, _)| path.ends_with(name))
            .map(|(_, length)| *length),
    }
}

/// Wish 8231 p.2: a length settles which of two works a name answers, places
/// a track nothing else does when it fits one work alone, and is said when a
/// match by name runs far from it.
#[test]
fn a_tracks_length_is_held_against_its_works() {
    let (_conn, works) = timed();
    let matched = match_read(
        &[
            "C:/dl/tide.mp3".to_owned(),
            "C:/dl/suno-7f3a.mp3".to_owned(),
            "C:/dl/suno-9b1c.mp3".to_owned(),
            "C:/dl/morning.mp3".to_owned(),
        ],
        &works,
        None,
        lengths(&[
            ("tide.mp3", 350.0),
            ("suno-7f3a.mp3", 130.0),
            ("suno-9b1c.mp3", 160.0),
            ("morning.mp3", 300.0),
        ]),
    );

    let tide = by_name(&matched, "tide.mp3");
    assert_eq!(tide.work_id.as_deref(), Some(works[2].id.as_str()));
    assert_eq!(
        tide.by,
        Some(MatchedBy::Title),
        "the length chose among the two"
    );
    let alone = by_name(&matched, "suno-7f3a.mp3");
    assert_eq!(alone.work_id.as_deref(), Some(works[0].id.as_str()));
    assert_eq!(alone.by, Some(MatchedBy::Length));
    assert_eq!(alone.target, Some(120.0));
    let between = by_name(&matched, "suno-9b1c.mp3");
    assert_eq!(between.work_id, None, "2:40 fits both 2:00 and 3:00");
    let off = by_name(&matched, "morning.mp3");
    assert_eq!(off.work_id.as_deref(), Some(works[0].id.as_str()));
    assert!(off.off_length);
    assert!(
        off.confidence.unwrap() < 0.9,
        "a far length makes it less sure"
    );
}

/// Wish 8231 p.1: a batch dropped on a work's row gives that work what
/// nothing else places, and chooses it among the works a name answers - but
/// takes nothing a name gives another work.
#[test]
fn a_batch_dropped_on_a_row_falls_to_that_work() {
    let (_conn, works) = works();
    let matched = match_read(
        &[
            "C:/dl/suno-7f3a.mp3".to_owned(),
            "C:/dl/202604112318.png".to_owned(),
            "C:/dl/Dawn over the Harbour.mp3".to_owned(),
        ],
        &works,
        Some(&works[1].id),
        lengths(&[]),
    );

    let track = by_name(&matched, "suno-7f3a.mp3");
    assert_eq!(track.work_id.as_deref(), Some(works[1].id.as_str()));
    assert_eq!(track.by, Some(MatchedBy::Dropped));
    assert_eq!(track.role, MediaRole::FinalAudio);
    let picture = by_name(&matched, "202604112318.png");
    assert_eq!(picture.work_id.as_deref(), Some(works[1].id.as_str()));
    assert_eq!(picture.role, MediaRole::FinalCover);
    let named = by_name(&matched, "Dawn over the Harbour.mp3");
    assert_eq!(
        named.work_id.as_deref(),
        Some(works[0].id.as_str()),
        "a name wins"
    );
}
