//! What an answer weighs, and what a wrong question is told (v0.238).

use super::*;

/// What a call was refused with, said in English.
fn refused(conn: &Connection, name: &str, with: Value) -> String {
    run_tool(conn, &claude(), name, &args(with))
        .unwrap_err()
        .reason()
        .english()
}

fn titles(answer: &Value) -> Vec<&str> {
    answer["works"]
        .as_array()
        .unwrap()
        .iter()
        .map(|work| work["title"].as_str().unwrap())
        .collect()
}

/// An argument a tool does not take was read past, and the answer was of
/// another question: every tool refuses it, with what it takes.
#[test]
fn an_argument_no_tool_takes_is_refused_with_those_it_takes() {
    let (conn, work_id) = workspace();
    let said = refused(&conn, "calendar", json!({ "until": "2026-10-01" }));
    assert!(said.contains("until") && said.contains("month"), "{said}");
    for tool in tools() {
        let name = tool["name"].as_str().unwrap();
        let cause = run_tool(
            &conn,
            &claude(),
            name,
            &args(json!({ "no_such_argument": 1 })),
        )
        .unwrap_err();
        assert_eq!(
            cause.refusal().map(|refusal| refusal.code),
            Some("mcp.unknownArg"),
            "{name}"
        );
    }
    // `space` is every tool's.
    run_tool(
        &conn,
        &claude(),
        "work",
        &args(json!({ "work": work_id, "space": "Here" })),
    )
    .unwrap();
}

/// An answer is one line: the indents were a third of a long one.
#[test]
fn an_answer_carries_no_indents() {
    let (conn, work_id) = workspace();
    for (name, with) in [
        ("workspace", json!({})),
        ("work", json!({ "work": work_id })),
        ("calendar", json!({})),
    ] {
        let said = run_tool(&conn, &claude(), name, &args(with)).unwrap();
        assert!(!said.contains('\n'), "{name}: {said}");
    }
}

#[test]
fn a_work_is_found_whatever_the_case_and_the_brackets() {
    let (conn, _) = workspace();
    let profile_id = profile::active(&conn).unwrap().unwrap().id;
    let short = fixtures::video(&conn, &profile_id, "Harbour lights (short 2)").id;
    let found = read(
        &conn,
        "work",
        json!({ "work": "harbour LIGHTS short 2", "summary": true }),
    );
    assert_eq!(found["id"], json!(short));

    // Two titles that differ in case alone are told apart by the exact one,
    // and refused when neither is it.
    fixtures::song(&conn, &profile_id, "HARBOUR LIGHTS");
    let exact = read(
        &conn,
        "work",
        json!({ "work": "HARBOUR LIGHTS", "summary": true }),
    );
    assert_eq!(exact["title"], "HARBOUR LIGHTS");
    let both = run_tool(
        &conn,
        &claude(),
        "work",
        &args(json!({ "work": "harbour lights" })),
    )
    .unwrap_err();
    assert_eq!(
        both.refusal().map(|refusal| refusal.code),
        Some("mcp.ambiguousTitle")
    );
}

#[test]
fn a_work_named_with_a_mistake_is_refused_with_the_nearest() {
    let (conn, work_id) = workspace();
    let said = refused(&conn, "work", json!({ "work": "Harbor lihts" }));
    assert!(
        said.contains("“Harbour lights”") && said.contains(&work_id),
        "{said}"
    );
    let said = refused(&conn, "work", json!({ "work": "Nothing like it" }));
    assert!(said.contains("“catalogue” lists them"), "{said}");
}

#[test]
fn the_catalogue_reads_the_line_the_window_reads() {
    let (conn, _) = workspace();
    let profile_id = profile::active(&conn).unwrap().unwrap().id;
    fixtures::video(&conn, &profile_id, "Harbour at noon");
    fixtures::song(&conn, &profile_id, "Ratio: a love song");

    let videos = read(&conn, "catalogue", json!({ "query": "harbour kind:video" }));
    assert_eq!(titles(&videos), ["Harbour at noon"]);
    // By the word the screen shows, in either language, as by the key.
    for line in ["kind:Video", "kind:Видео"] {
        let found = read(&conn, "catalogue", json!({ "query": line }));
        assert_eq!(titles(&found), ["Harbour at noon"], "{line}");
    }
    let none = read(&conn, "catalogue", json!({ "query": "starred:true" }));
    assert_eq!(none["total"], 0);
    // A word before a colon that is no field is the title's own.
    let ratio = read(&conn, "catalogue", json!({ "query": "ratio: a love" }));
    assert_eq!(titles(&ratio), ["Ratio: a love song"]);

    // A word the craft does not have says which it has, in the line and as
    // an argument alike: no works read as "there are none".
    for with in [
        json!({ "query": "kind:audiobook" }),
        json!({ "kind": "audiobook" }),
    ] {
        let said = refused(&conn, "catalogue", with);
        assert!(
            said.contains("audiobook") && said.contains("song, video"),
            "{said}"
        );
    }
    let said = refused(&conn, "catalogue", json!({ "query": "cover:lately" }));
    assert!(said.contains("2026-12"), "{said}");
    let said = refused(&conn, "catalogue", json!({ "query": "released:2026" }));
    assert!(said.contains("`calendar`"), "{said}");
}

/// The calendar is read over days, a page at a time, each release short
/// unless the whole is asked for.
#[test]
fn the_calendar_is_read_over_days_and_short() {
    let (conn, _) = workspace();
    let profile_id = profile::active(&conn).unwrap().unwrap().id;
    for (title, day) in [
        ("September", "2026-09-30"),
        ("October", "2026-10-01"),
        ("Halloween", "2026-10-31"),
        ("November", "2026-11-01"),
    ] {
        let clip = fixtures::video(&conn, &profile_id, title).id;
        fixtures::release(&conn, &clip, "youtube", Some(day));
    }
    let named = |with: Value| -> Vec<String> {
        read(&conn, "calendar", with)["releases"]
            .as_array()
            .unwrap()
            .iter()
            .map(|one| one["work_title"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(
        named(json!({ "month": "2026-10" })),
        ["October", "Halloween"]
    );
    assert_eq!(
        named(json!({ "from": "2026-10-01", "to": "2026-10-31" })),
        ["October", "Halloween"]
    );
    assert_eq!(named(json!({ "to": "2026-09-30" })), ["September"]);
    assert_eq!(
        named(json!({ "from": "2026-10-02" })),
        ["Halloween", "November"]
    );
    let said = refused(
        &conn,
        "calendar",
        json!({ "from": "2026-11-01", "to": "2026-10-01" }),
    );
    assert!(said.contains("2026-11-01"), "{said}");

    // Short: what it lacks to go out, and no text it goes out under.
    let short = read(&conn, "calendar", json!({ "month": "2026-10" }));
    let one = &short["releases"][0];
    assert_eq!(one["scheduled_at"], "2026-10-01");
    assert!(
        one.get("meta").is_none() && one.get("url").is_none(),
        "{one}"
    );
    assert!(
        one["missing"]
            .as_array()
            .unwrap()
            .contains(&json!("field: title")),
        "{one}"
    );
    let whole = read(
        &conn,
        "calendar",
        json!({ "month": "2026-10", "summary": false }),
    );
    assert!(whole["releases"][0]["meta"].is_object());

    // What stands beside the releases comes with the first page alone.
    let first = read(&conn, "calendar", json!({ "limit": 3 }));
    assert_eq!(
        (&first["total"], &first["has_more"]),
        (&json!(4), &json!(true))
    );
    assert!(first.get("what_worked").is_some());
    let next = read(&conn, "calendar", json!({ "limit": 3, "offset": 3 }));
    assert_eq!(next["releases"].as_array().unwrap().len(), 1);
    assert!(next.get("what_worked").is_none() && next.get("closed").is_none());
}

/// `workspace` is an outline of keys; a kind, a piece or the lot is read
/// whole when asked for.
#[test]
fn the_workspace_is_an_outline_until_a_piece_is_asked_for() {
    let (conn, _) = workspace();
    let outline = read(&conn, "workspace", json!({}));
    let whole = read(&conn, "workspace", json!({ "summary": false }));
    assert!(
        outline.to_string().len() * 4 < whole.to_string().len(),
        "{} of {}",
        outline.to_string().len(),
        whole.to_string().len()
    );
    let song = &outline["work_kinds"][0];
    assert_eq!(song["key"], "song");
    assert!(song["axes"].as_array().unwrap().contains(&json!("hook")));
    assert!(song["axes"][0].is_string() && song["statuses"][0].is_string());
    let video = outline["work_kinds"]
        .as_array()
        .unwrap()
        .iter()
        .find(|kind| kind["key"] == "video")
        .unwrap();
    assert_eq!(video["release_kinds"][0]["key"], "youtube");
    assert!(
        video["release_kinds"][0]["fields"]
            .as_array()
            .unwrap()
            .contains(&json!("title"))
    );

    let kind = read(&conn, "workspace", json!({ "kind": "song" }));
    assert_eq!(&kind, &whole["work_kinds"][0]);
    for part in crate::mcp::tools::WORKSPACE_PARTS {
        let read = read(&conn, "workspace", json!({ "part": part }));
        assert_eq!(read[part], whole[part], "{part}");
        assert!(!whole[part].is_null(), "{part} is a piece of the whole");
    }
    let said = refused(&conn, "workspace", json!({ "part": "everything" }));
    assert!(said.contains("style_types"), "{said}");
}

/// The lists of the dictionary are counted, and read by name.
#[test]
fn a_cover_counts_the_lists_it_is_chosen_from() {
    let (conn, _) = workspace();
    crate::style_set::seed(&conn).unwrap();
    let clip = video(&conn);
    let short = read(&conn, "cover", json!({ "work": clip }));
    let styles = short["lists"]["style"].as_u64().unwrap();
    assert!(styles > 0, "{}", short["lists"]);
    let sheet = short["choices"].as_str().unwrap();
    assert!(sheet.contains("`masthead`") && !sheet.contains("Image styles (`style`)"));

    let read_one = read(
        &conn,
        "cover",
        json!({ "work": clip, "choices": ["style"] }),
    );
    let list = read_one["choices"].as_str().unwrap();
    assert!(list.starts_with("Image styles (`style`)"), "{list}");
    let lines = list.lines().filter(|line| line.starts_with("- ")).count();
    assert_eq!(lines as u64, styles);
    assert!(read_one.get("ideas").is_none());

    // Everything at once is what an action in the window is given.
    let whole = read(&conn, "cover", json!({ "work": clip, "summary": false }));
    let work = work::get(&conn, &clip).unwrap().unwrap();
    assert_eq!(
        whole["choices"],
        json!(crate::cover::idea::choices_sheet(&conn, &work).unwrap())
    );
    let said = refused(
        &conn,
        "cover",
        json!({ "work": clip, "choices": ["styles"] }),
    );
    assert!(said.contains("layers.lighting"), "{said}");
}

/// A refusal names the keys there are: an agent that guessed `name` for
/// `title`, or `arguments` for `args`, finds it out in one call.
#[test]
fn a_wrong_key_is_refused_with_the_right_ones() {
    let (conn, _) = workspace();
    let clip = video(&conn);
    fixtures::release(&conn, &clip, "youtube", Some("2026-10-02"));
    let said = refused(
        &conn,
        "propose_release",
        json!({ "work": clip, "fields": { "name": "Harbour lights" } }),
    );
    assert!(said.contains("name") && said.contains("title"), "{said}");

    let said = refused(
        &conn,
        "propose_batch",
        json!({ "items": [{ "tool": "propose_note", "arguments": { "body": "A line" } }] }),
    );
    assert!(
        said.contains("`arguments`") && said.contains("`args`"),
        "{said}"
    );
}
