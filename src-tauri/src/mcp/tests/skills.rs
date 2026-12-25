//! The skills, read by `guide` and served as prompts.

use super::*;

#[test]
fn guide_lists_the_skills_and_opens_one_with_the_live_context() {
    let (conn, _) = workspace();
    let catalogue: Value = serde_json::from_str(
        &run_tool(
            &conn,
            &claude(),
            "guide",
            &args(json!({ "scope": "scene" })),
        )
        .unwrap(),
    )
    .unwrap();
    let listed = catalogue["guides"].as_array().unwrap();
    assert!(!listed.is_empty());
    assert!(listed.iter().all(|g| g["scope"] == "scene"));

    let opened: Value = serde_json::from_str(
        &run_tool(
            &conn,
            &claude(),
            "guide",
            &args(json!({ "skill": "score", "kind": "song" })),
        )
        .unwrap(),
    )
    .unwrap();
    assert!(opened["method"].as_str().is_some_and(|m| m.len() > 100));
    assert_eq!(
        opened["answer_with"],
        "`propose_score`, along the kind's axes"
    );
    let kinds = opened["workspace_context"]["kinds"].as_array().unwrap();
    assert_eq!(kinds.len(), 1);
    assert!(kinds[0]["axes"][0]["rubric"].is_array());
    assert!(
        kinds[0]["statuses"]
            .as_array()
            .is_some_and(|s| !s.is_empty())
    );

    let refused = run_tool(
        &conn,
        &claude(),
        "guide",
        &args(json!({ "skill": "nothing" })),
    )
    .unwrap_err();
    assert_eq!(refused.refusal().map(|r| r.code), Some("mcp.unknownSkill"));
}

#[test]
fn the_skills_are_served_as_prompts_filled_from_a_work_when_one_is_named() {
    let (conn, work_id) = workspace();
    let mut session = Session::default();
    let listed = handle(
        &conn,
        &mut session,
        &json!({ "jsonrpc": "2.0", "id": 1, "method": "prompts/list" }),
    )
    .unwrap();
    let prompts = listed["result"]["prompts"].as_array().unwrap();
    let critique = prompts.iter().find(|p| p["name"] == "critique").unwrap();
    assert_eq!(critique["arguments"][0]["name"], "work");

    let got = handle(
        &conn,
        &mut session,
        &json!({ "jsonrpc": "2.0", "id": 2, "method": "prompts/get",
                 "params": { "name": "critique", "arguments": { "work": work_id } } }),
    )
    .unwrap();
    let text = got["result"]["messages"][0]["content"]["text"]
        .as_str()
        .unwrap();
    assert!(
        text.contains("Harbour lights"),
        "the message is filled: {text}"
    );
    assert!(text.contains("---"), "the method comes first: {text}");

    let bare = handle(
        &conn,
        &mut session,
        &json!({ "jsonrpc": "2.0", "id": 3, "method": "prompts/get",
                 "params": { "name": "critique" } }),
    )
    .unwrap();
    let text = bare["result"]["messages"][0]["content"]["text"]
        .as_str()
        .unwrap();
    assert!(text.contains("the work the person names"), "{text}");

    let unknown = handle(
        &conn,
        &mut session,
        &json!({ "jsonrpc": "2.0", "id": 4, "method": "prompts/get",
                 "params": { "name": "nothing" } }),
    )
    .unwrap();
    assert_eq!(unknown["error"]["code"], INVALID_PARAMS);
}

#[test]
fn a_method_names_the_tools_the_server_serves_each_said_in_one_sentence() {
    let entities = crate::mcp::entities();
    let named = |name: &str| entities.iter().find(|entity| entity.name == name);
    for read in ["workspace", "canon", "register", "brief", "notes", "guide"] {
        let entity = named(read).unwrap_or_else(|| panic!("{read} is a tool a method reads"));
        assert_eq!(entity.mode, crate::mcp::ToolMode::Reads, "{read} reads");
    }
    assert_eq!(
        named("propose_canon").unwrap().mode,
        crate::mcp::ToolMode::Proposes
    );
    assert_eq!(
        named("record_release").unwrap().mode,
        crate::mcp::ToolMode::Records
    );
    // As many as a client is told, and each in one line of its own words.
    assert_eq!(entities.len(), tools().len());
    for entity in &entities {
        assert!(!entity.about.is_empty(), "{} says what it is", entity.name);
        assert!(!entity.about.contains("  "), "{} is one line", entity.name);
        assert!(
            !entity.about.trim_end_matches('.').contains(". "),
            "{} is one sentence: {}",
            entity.name,
            entity.about
        );
    }
}

#[test]
fn a_prompt_takes_what_its_message_reads_and_the_list_names_its_space() {
    let (conn, _) = workspace();
    let profile_id = profile::active(&conn).unwrap().unwrap().id;
    let video_id = video(&conn);
    // The skill reads the clip's context: a clip with none is refused.
    fixtures::version(&conn, &video_id, "context", "a clip at the harbour");
    for (section, words) in [
        ("intro", "the harbour at dawn"),
        ("verse 1", "hands on a rope"),
    ] {
        scene::create(
            &conn,
            &profile_id,
            scene::NewScene {
                work_id: video_id.clone(),
                section: Some(section.into()),
                description: Some(words.into()),
                ..Default::default()
            },
        )
        .unwrap();
    }
    let mut session = claude();
    session.space = Some(SpaceInfo {
        name: "Harbour".into(),
        kind: "music".into(),
        read_only_held_by: None,
        others: vec!["Elsewhere".into()],
        neighbours: Vec::new(),
    });

    let listed = handle(
        &conn,
        &mut session,
        &json!({ "jsonrpc": "2.0", "id": 1, "method": "prompts/list" }),
    )
    .unwrap();
    assert_eq!(listed["result"]["_meta"]["kilna/space"], "Harbour");
    let names = |key: &str| -> Vec<String> {
        listed["result"]["prompts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == key)
            .unwrap()["arguments"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a["name"].as_str().unwrap().to_owned())
            .collect()
    };
    let scene_skill = names("prompts");
    assert!(scene_skill.contains(&"scene".to_owned()), "{scene_skill:?}");
    assert_eq!(scene_skill.last().map(String::as_str), Some("space"));
    assert!(!names("score").contains(&"scene".to_owned()));

    // The second scene, by its number: the message is written about it, not
    // with a hole where it should be.
    let got = handle(
        &conn,
        &mut session,
        &json!({ "jsonrpc": "2.0", "id": 2, "method": "prompts/get",
                 "params": { "name": "prompts",
                             "arguments": { "work": video_id, "scene": "2" } } }),
    )
    .unwrap();
    let text = got["result"]["messages"][0]["content"]["text"]
        .as_str()
        .unwrap_or_else(|| panic!("{got}"));
    let (_, message) = text.split_once("---").unwrap();
    let the_scene = message.split("The scene:").nth(1).unwrap();
    assert!(the_scene.contains("hands on a rope"), "{the_scene}");
    assert!(!the_scene.contains("the harbour at dawn"), "{the_scene}");

    let unknown = handle(
        &conn,
        &mut session,
        &json!({ "jsonrpc": "2.0", "id": 3, "method": "prompts/get",
                 "params": { "name": "prompts",
                             "arguments": { "work": video_id, "scene": "9" } } }),
    )
    .unwrap();
    assert_eq!(unknown["error"]["code"], INVALID_PARAMS);
}

#[test]
fn guide_gives_the_boards_and_style_types_whole() {
    let (conn, _) = workspace();
    let opened: Value = serde_json::from_str(
        &run_tool(
            &conn,
            &claude(),
            "guide",
            &args(json!({ "skill": "research" })),
        )
        .unwrap(),
    )
    .unwrap();
    let context = &opened["workspace_context"];
    let board = &context["boards"][0];
    assert!(
        board["cards"].is_array(),
        "a board's kinds of card: {board}"
    );
    let fields = board["cards"][0]["fields"].as_array().unwrap();
    assert!(
        fields.iter().any(|field| field.get("shape").is_some()),
        "each field with its shape where it has one: {fields:?}"
    );
    let style = &context["style_types"][0];
    assert!(style.get("form").is_some(), "a style type's form: {style}");
    assert!(style["families"].is_array());
}

/// With a work named the message comes filled, whatever the skill is about;
/// without one an agent is told it reads a template (v1.23).
#[test]
fn guide_gives_no_message_with_holes_for_a_work() {
    let (conn, work_id) = workspace();
    let clip = video(&conn);
    fixtures::release(&conn, &clip, "youtube", Some("2027-07-15"));
    let config = profile::active(&conn).unwrap().unwrap().config;
    let mut filled = 0;
    for skill in config.prompts.iter().filter(|skill| skill.sends()) {
        use crate::assistant::prompt::Scope;
        let work = if skill.applies_to("song") {
            &work_id
        } else {
            &clip
        };
        let kind = work::get(&conn, work).unwrap().unwrap().kind;
        if !skill.applies_to(&kind)
            || !matches!(
                skill.scope(),
                Scope::Work | Scope::Release | Scope::Cover | Scope::Board
            )
        {
            continue;
        }
        let work = if matches!(skill.scope(), Scope::Release | Scope::Cover) {
            &clip
        } else {
            work
        };
        let Ok(told) = run_tool(
            &conn,
            &claude(),
            "guide",
            &args(json!({ "skill": skill.key, "work": work, "today": "2027-07-10" })),
        ) else {
            // One made from nothing is refused, rather than sent with a hole.
            continue;
        };
        let told: Value = serde_json::from_str(&told).unwrap();
        let message = told["message"].as_str().unwrap();
        for hole in skill.placeholders() {
            assert!(
                !message.contains(&format!("{{{hole}}}")),
                "{} leaves {{{hole}}}",
                skill.key
            );
        }
        assert!(told.get("message_reads").is_none());
        filled += 1;
    }
    assert!(filled > 5, "{filled}");

    let asked = config
        .prompts
        .iter()
        .find(|skill| skill.sends() && !skill.placeholders().is_empty())
        .unwrap();
    let told = read(&conn, "guide", json!({ "skill": asked.key }));
    assert_eq!(
        told["message_reads"]["placeholders"],
        json!(asked.placeholders())
    );
}

/// Claude Code hands a slash command's words to the arguments one by one and
/// drops the ones left over: a title said without quotes is put back together
/// from them, and what comes after it lands where it was meant.
#[test]
fn a_title_cut_into_words_is_put_back_together() {
    let (conn, _) = workspace();
    let profile_id = profile::active(&conn).unwrap().unwrap().id;
    let asked = |arguments: Value| json!({ "name": "critique", "arguments": arguments });
    let put = |arguments: Value, with_space: bool| {
        regrouped(&conn, &asked(arguments), with_space).map(|params| params["arguments"].clone())
    };

    // A clip called after its song does not stand in the song's way.
    video(&conn);
    let version = version::list(&conn, &work_named(&conn, "Harbour lights")).unwrap()[0]
        .id
        .clone();
    assert_eq!(
        put(json!({ "work": "harbour", "version": "lights" }), false).unwrap(),
        json!({ "work": "harbour lights" })
    );
    // The word that fell to the space is one of the line's when no space is
    // called that, and what follows the title moves up to its own argument.
    assert_eq!(
        put(
            json!({ "work": "Harbour", "version": "lights", "space": version }),
            true
        )
        .unwrap(),
        json!({ "work": "Harbour lights", "version": version })
    );
    // In quotes it came whole, and is left as it came.
    let whole = json!({ "work": "Harbour lights", "version": version, "space": "Elsewhere" });
    assert_eq!(put(whole.clone(), true).unwrap(), whole);
    // A title nobody has is refused by the whole line.
    assert_eq!(
        put(json!({ "work": "Harbor", "version": "light" }), false).unwrap(),
        json!({ "work": "Harbor light" })
    );

    // The end of a longer title was dropped: it is found by its beginning,
    // and asked for when another begins the same way.
    fixtures::song(&conn, &profile_id, "Low water at the pier");
    let cut = json!({ "work": "Low", "version": "water", "space": "at" });
    assert_eq!(
        put(cut.clone(), true).unwrap(),
        json!({ "work": "Low water at the pier" })
    );
    fixtures::song(&conn, &profile_id, "Low water at");
    let refused = put(cut, true).unwrap_err();
    assert_eq!(refused.refusal().map(|r| r.code), Some("mcp.titleCut"));
    assert!(refused.reason().english().contains("in quotes"));
}

/// The same through the protocol: the message is written for the song, and a
/// space nobody has is still refused as a space.
#[test]
fn a_prompt_asked_by_a_bare_title_is_written_for_the_work() {
    let (conn, _) = workspace();
    let mut session = claude();
    let request = |arguments: Value| {
        json!({ "jsonrpc": "2.0", "id": 5, "method": "prompts/get",
                "params": { "name": "critique", "arguments": arguments } })
    };
    let answered = handle(
        &conn,
        &mut session,
        &request(json!({ "work": "Harbour", "version": "lights" })),
    )
    .unwrap();
    let text = answered["result"]["messages"][0]["content"]["text"]
        .as_str()
        .unwrap_or_else(|| panic!("{answered}"));
    assert!(text.contains("Harbour lights"), "{text}");

    let elsewhere = request(json!({ "work": "Harbour lights", "space": "Elsewhere" }));
    assert!(without_a_space(&conn, &elsewhere).unwrap().is_none());
}

/// The id of the work called `title`.
fn work_named(conn: &Connection, title: &str) -> String {
    let profile_id = profile::active(conn).unwrap().unwrap().id;
    work::list(conn, &profile_id, &WorkFilter::default())
        .unwrap()
        .into_iter()
        .find(|work| work.title == title)
        .unwrap()
        .id
}
