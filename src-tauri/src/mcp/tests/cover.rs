//! Ideas for a cover.

use super::*;

/// The cover of a short says how its door sets the title (v0.255), and the
/// choices tell an agent to leave it out of an idea's words; a clip whose
/// doors say nothing has no rules to show.
#[test]
fn a_shorts_cover_says_how_its_title_is_set() {
    let (conn, _song) = workspace();
    let profile_id = profile::active(&conn).unwrap().unwrap().id;
    let short = fixtures::work(&conn, &profile_id, "short", "Harbour lights");
    let read = run_tool(
        &conn,
        &claude(),
        "cover",
        &args(json!({ "work": short.id })),
    )
    .unwrap();
    let read: Value = serde_json::from_str(&read).unwrap();
    assert_eq!(
        read["title_rules"],
        json!({ "9:16": { "band": "middle", "lines": 3, "align": "centre" } })
    );
    let choices = read["choices"].as_str().unwrap();
    assert!(
        choices.contains("The title of the 9:16 cover: it stands in the middle band; a long one breaks into up to 3 lines; its lines centred."),
        "{choices}"
    );
    assert!(
        choices.contains("leave them out of an idea's words"),
        "{choices}"
    );

    let clip = fixtures::work(&conn, &profile_id, "video", "Harbour lights — clip");
    let read = run_tool(&conn, &claude(), "cover", &args(json!({ "work": clip.id }))).unwrap();
    let read: Value = serde_json::from_str(&read).unwrap();
    assert!(
        read.get("title_rules")
            .is_none_or(|rules| rules == &json!({})),
        "{read}"
    );
}

/// An agent reads a board and what an idea is built from, proposes ideas
/// onto it, and they wait: the board stays as it was until the person
/// puts them on it. A name not in the workspace is left out and said.
#[test]
fn proposed_ideas_wait_until_the_person_puts_them_on_the_board() {
    let (conn, song) = workspace();
    let profile_id = profile::active(&conn).unwrap().unwrap().id;
    let audio = fixtures::work(&conn, &profile_id, "audio", "Harbour lights — audio");

    let read = run_tool(
        &conn,
        &claude(),
        "cover",
        &args(json!({ "work": audio.id })),
    )
    .unwrap();
    let read: Value = serde_json::from_str(&read).unwrap();
    assert_eq!(read["ideas"], json!([]));
    assert!(
        read["choices"].as_str().unwrap().contains("`masthead`"),
        "the choices name the layouts"
    );

    let answer = run_tool(
        &conn,
        &claude(),
        "propose_cover",
        &args(json!({
            "work": audio.id,
            "ideas": [
                { "idea": "Огни гавани", "scene": "a keeper's face by the lamp", "layout": "closeUp", "angle": "close" },
                { "idea": "Один на молу", "scene": "a small figure on a pier", "style": "No such style" }
            ],
            "note": "two distances",
        })),
    )
    .unwrap();
    assert!(answer.contains("Proposed 2 ideas"), "{answer}");
    assert!(answer.contains("No such style"), "{answer}");
    let message = first_message(&conn, &audio.id);
    assert_eq!(message.meta["proposal"]["kind"], "coverIdeas");
    // What the agent said beside its ideas waits with them (v0.242).
    let waiting = crate::assistant::apply::pending(&conn, &audio.profile_id).unwrap();
    assert_eq!(waiting[0].note.as_deref(), Some("two distances"));
    assert!(message.body.contains("Огни гавани"), "{}", message.body);
    assert!(
        crate::cover::idea::for_work(&conn, &audio.id)
            .unwrap()
            .is_empty(),
        "nothing lands until the person says so"
    );

    crate::actions::proposal::apply(
        &conn,
        &message.id,
        crate::actions::proposal::Overrides {
            items: Some(vec!["idea:1".into()]),
            ..Default::default()
        },
    )
    .unwrap();
    let board = crate::cover::idea::for_work(&conn, &audio.id).unwrap();
    assert_eq!(board.len(), 1, "only the idea kept");
    assert_eq!(board[0].concept.idea, "Один на молу");

    let refused = run_tool(
        &conn,
        &claude(),
        "propose_cover",
        &args(json!({ "work": song, "ideas": [{ "idea": "x", "scene": "y" }] })),
    )
    .unwrap_err();
    assert_eq!(refused.refusal().map(|r| r.code), Some("idea.noCover"));
}

/// An agent says an idea has no mark and stands behind it (v0.200, wishes
/// 10061 and 10062): the idea lands with no mark and starred, and the board
/// says which ideas came together, so the newest are found among the rest.
#[test]
fn an_idea_of_no_mark_lands_starred_and_with_its_proposal() {
    let (conn, _) = workspace();
    let profile_id = profile::active(&conn).unwrap().unwrap().id;
    let audio = fixtures::work(&conn, &profile_id, "audio", "Harbour lights — audio");
    let propose = |ideas: Value| {
        run_tool(
            &conn,
            &claude(),
            "propose_cover",
            &args(json!({ "work": audio.id, "ideas": ideas })),
        )
        .unwrap();
        let chats = assistant::summaries(&conn, &profile_id, Some(&audio.id)).unwrap();
        let message = assistant::transcript(&conn, &chats[0].id)
            .unwrap()
            .unwrap()
            .messages
            .into_iter()
            .rev()
            .find(|message| message.meta.contains_key("proposal"))
            .unwrap();
        crate::actions::proposal::apply(&conn, &message.id, Default::default()).unwrap();
        message
    };

    let earlier = propose(json!([{ "idea": "Old", "scene": "an old pier" }]));
    let message = propose(json!([
        { "idea": "Bare", "scene": "a lamp alone", "mark": "none", "starred": true },
        { "idea": "Plain", "scene": "a lamp in fog" },
    ]));
    assert!(
        message.body.contains("★ ") && message.body.contains("no mark"),
        "{}",
        message.body
    );

    let board = crate::cover::idea::for_work(&conn, &audio.id).unwrap();
    let bare = board
        .iter()
        .find(|idea| idea.concept.idea == "Bare")
        .unwrap();
    let plain = board
        .iter()
        .find(|idea| idea.concept.idea == "Plain")
        .unwrap();
    let old = board
        .iter()
        .find(|idea| idea.concept.idea == "Old")
        .unwrap();
    assert_eq!(bare.concept.mark.place, crate::cover::MarkPlace::None);
    assert_eq!(bare.verdict, Some(crate::cover::idea::Verdict::Star));
    assert_eq!(plain.verdict, None, "a star only where it was asked for");
    assert_eq!(
        bare.proposal_message_id.as_deref(),
        Some(message.id.as_str())
    );
    assert_eq!(bare.proposal_message_id, plain.proposal_message_id);
    assert_eq!(
        old.proposal_message_id.as_deref(),
        Some(earlier.id.as_str())
    );

    // `cover` says it back the way `propose_cover` takes it.
    let read: Value = serde_json::from_str(
        &run_tool(
            &conn,
            &claude(),
            "cover",
            &args(json!({ "work": audio.id })),
        )
        .unwrap(),
    )
    .unwrap();
    let said = |name: &str| {
        read["ideas"]
            .as_array()
            .unwrap()
            .iter()
            .find(|idea| idea["concept"]["idea"] == name)
            .unwrap()
            .clone()
    };
    assert_eq!(said("Bare")["mark"], "none");
    assert_eq!(said("Plain")["mark"], Value::Null);
    assert_eq!(said("Bare")["verdict"], "star");
    assert_eq!(said("Bare")["proposal"], json!(message.id));
}

/// Where an agent stands against the person at the constructor (v0.200):
/// every part of a cover is the idea's - with the name `propose_cover` gives
/// it - or the publication's, kept when an idea is taken in. A part added to
/// the cover fails here until it is said which, and an idea's part with no
/// name in the schema fails here, not in a run of a hundred ideas.
#[test]
fn every_part_an_idea_decides_has_its_name_in_propose_cover() {
    use crate::cover::framing::{Column, Crop, Layout, Row, Size};
    use crate::cover::{
        Background, Bricks, Corner, Cover, Depth, Framing, Ground, Hero, Lettering, MarkChoice,
        MarkPlace, MarkWay, Place, Staging, Subject, Swatch, TitleColour,
    };
    use std::collections::BTreeMap;

    /// Whose a part is.
    enum Part {
        /// The idea's, by its name in `propose_cover`.
        Idea(&'static str),
        /// The publication's: kept when an idea is taken in.
        Publication,
    }
    use Part::{Idea, Publication};
    let parts: Vec<(&str, Part)> = vec![
        ("idea", Idea("idea")),
        ("scene", Idea("scene")),
        ("avoid", Idea("avoid")),
        ("heroes", Idea("heroes")),
        ("staging.subject", Idea("subject")),
        ("staging.disc", Idea("disc")),
        ("staging.ground", Idea("ground")),
        ("framing.layout", Idea("layout")),
        ("framing.column", Idea("column")),
        ("framing.row", Idea("row")),
        ("framing.size", Idea("size")),
        ("framing.crop", Idea("crop")),
        ("framing.place", Idea("place")),
        ("framing.depth", Idea("depth")),
        ("bricks.style", Idea("style")),
        ("bricks.typography", Idea("typography")),
        ("bricks.treatment", Idea("treatment")),
        ("bricks.dressing", Idea("dressing")),
        ("bricks.background", Idea("background")),
        ("bricks.composition", Idea("layers.composition")),
        ("bricks.look", Idea("layers.look")),
        ("bricks.environment", Idea("layers.environment")),
        ("bricks.angle", Idea("layers.angle")),
        ("bricks.pose", Idea("layers.pose")),
        ("bricks.layering", Idea("layers.layering")),
        ("bricks.lighting", Idea("layers.lighting")),
        ("bricks.optics", Idea("layers.optics")),
        ("bricks.grading", Idea("layers.grading")),
        ("accent", Idea("accent")),
        ("lettering.captions", Idea("captions")),
        ("lettering.colour", Idea("title_colour")),
        ("mark.variant", Idea("mark")),
        // Where the mark sits is the publication's; an idea of `none` takes
        // the mark off, held by `an_idea_says_whether_there_is_a_mark`.
        ("mark.place", Publication),
        ("mark.corner", Publication),
        ("mark.way", Publication),
        ("lettering.title", Publication),
        ("lettering.apart", Publication),
        ("lettering.reserve", Publication),
        ("details", Publication),
        ("picture", Publication),
        ("negative", Publication),
        ("typography", Publication),
        ("sent", Publication),
    ];
    // What a card on the board is, beside the cover it carries.
    let of_the_card = ["angle", "headline", "starred"];

    // Two covers apart in every part: what an idea says, and what the
    // publication had before it was taken in.
    let idea = Cover {
        idea: "a keeper's last night".into(),
        scene: "a keeper at the window".into(),
        avoid: "a drowned body".into(),
        heroes: vec![Hero {
            card: "card".into(),
            references: false,
            spot: None,
        }],
        staging: Staging {
            subject: Some(Subject::None),
            disc: true,
            ground: Ground::Flat,
        },
        framing: Some(Framing {
            layout: Layout::EmblemRight,
            column: Column::Right,
            row: Row::Top,
            size: Size::Small,
            crop: Crop::Head,
            place: Place::TopLeft,
            depth: Depth::Back,
        }),
        bricks: Bricks {
            style: Some("style".into()),
            typography: Some("lettering".into()),
            treatment: Some("treatment".into()),
            dressing: Some("dressing".into()),
            background: Some(Background::Brick("ground".into())),
            composition: Some("composition".into()),
            look: Some("look".into()),
            environment: Some("environment".into()),
            angle: Some("angle".into()),
            pose: Some("pose".into()),
            layering: Some("layering".into()),
            lighting: Some("lighting".into()),
            optics: Some("optics".into()),
            grading: Some("grading".into()),
        },
        accent: Some(Swatch {
            name: "teal".into(),
            color: "#1E9E95".into(),
            ..Swatch::default()
        }),
        lettering: Lettering {
            captions: BTreeMap::from([("tagline".into(), vec!["by the sea".into()])]),
            colour: TitleColour::Harmonious,
            ..Lettering::default()
        },
        mark: MarkChoice {
            variant: Some("variant".into()),
            ..MarkChoice::default()
        },
        ..Cover::default()
    };
    let publication = Cover {
        idea: "the publication's own".into(),
        lettering: Lettering {
            title: Some("Own title".into()),
            apart: true,
            reserve: true,
            ..Lettering::default()
        },
        mark: MarkChoice {
            variant: Some("old-variant".into()),
            place: MarkPlace::Hidden,
            corner: Corner::TopLeft,
            way: MarkWay::Drawn,
        },
        details: BTreeMap::from([("grain".into(), false)]),
        picture: "own words".into(),
        negative: "own negative".into(),
        typography: "own lettering words".into(),
        sent: Some(crate::cover::Sent {
            picture: "sent".into(),
            negative: String::new(),
            typography: None,
            at: "2026-12-01T00:00:00Z".into(),
        }),
        ..Cover::default()
    };
    let taken = crate::cover::idea::taken_into(&publication, &idea);

    // Every part of the cover, by its path: the five parts that are records
    // of their own are read a level down.
    let whole = serde_json::to_value(&idea).unwrap();
    let mut paths = Vec::new();
    for (key, value) in whole.as_object().unwrap() {
        match value {
            Value::Object(inner)
                if ["staging", "framing", "bricks", "lettering", "mark"]
                    .contains(&key.as_str()) =>
            {
                paths.extend(inner.keys().map(|part| format!("{key}.{part}")));
            }
            _ => paths.push(key.clone()),
        }
    }
    let said: Vec<&str> = parts.iter().map(|(path, _)| *path).collect();
    for path in &paths {
        assert!(
            said.contains(&path.as_str()),
            "`{path}` is a part of a cover no one has said is the idea's or the publication's"
        );
    }
    for path in &said {
        assert!(
            paths.iter().any(|one| one == path),
            "`{path}` is no part of a cover"
        );
    }

    // The schema names every part of the idea's, and nothing else.
    let schema = super::super::schema::tools()
        .into_iter()
        .find(|tool| tool["name"] == "propose_cover")
        .unwrap();
    let item = &schema["inputSchema"]["properties"]["ideas"]["items"]["properties"];
    let named = |name: &str| match name.split_once('.') {
        Some((group, part)) => item[group]["properties"][part].is_object(),
        None => item[name].is_object(),
    };
    let mut names: Vec<&str> = of_the_card.to_vec();
    for (path, part) in &parts {
        if let Idea(name) = part {
            assert!(named(name), "`{path}` has no `{name}` in propose_cover");
            names.push(name.split_once('.').map_or(*name, |(group, _)| group));
        }
    }
    for key in item.as_object().unwrap().keys() {
        assert!(
            names.contains(&key.as_str()),
            "propose_cover takes `{key}`, which no part of an idea is"
        );
    }

    // And taking an idea in does what the list says.
    let at = |cover: &Cover, path: &str| {
        let value = serde_json::to_value(cover).unwrap();
        path.split('.').fold(value, |node, step| node[step].clone())
    };
    for (path, part) in &parts {
        let (expected, whose) = match part {
            Idea(_) => (at(&idea, path), "the idea's"),
            Publication => (at(&publication, path), "the publication's"),
        };
        assert_eq!(
            at(&taken, path),
            expected,
            "`{path}` is {whose} once an idea is taken in"
        );
    }
}
