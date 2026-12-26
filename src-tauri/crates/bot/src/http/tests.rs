//! The client against a made-up Telegram on this machine.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::mpsc::{Receiver, channel};
use std::thread;

use super::*;
use crate::api::{FileKind, Heard, Key};

const SECRET: &str = "AAExample_made-up-secret-0123456789";

fn token() -> Token {
    Token::parse(&format!("123456789:{SECRET}")).unwrap()
}

/// What was asked: the path, and the body.
type Asked = (String, Value);

/// A server that gives each call the next of the answers, whole as written.
fn server(answers: Vec<Vec<u8>>) -> (Http, Receiver<Asked>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let home = format!("http://{}", listener.local_addr().unwrap());
    let (asked, heard) = channel();
    thread::spawn(move || {
        for answer in answers {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut first = String::new();
            reader.read_line(&mut first).unwrap();
            let mut length = 0;
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if line.trim().is_empty() {
                    break;
                }
                if let Some((name, value)) = line.split_once(':')
                    && name.eq_ignore_ascii_case("content-length")
                {
                    length = value.trim().parse().unwrap();
                }
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            let path = first.split_whitespace().nth(1).unwrap().to_owned();
            let _ = asked.send((path, serde_json::from_slice(&body).unwrap_or_default()));
            let _ = stream.write_all(&answer);
        }
    });
    (Http::at(&home, token()), heard)
}

fn answer(status: u16, body: &[u8]) -> Vec<u8> {
    let mut whole = format!(
        "HTTP/1.1 {status} Said\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )
    .into_bytes();
    whole.extend_from_slice(body);
    whole
}

fn fine(result: &Value) -> Vec<u8> {
    answer(
        200,
        json!({ "ok": true, "result": result })
            .to_string()
            .as_bytes(),
    )
}

fn refusal(status: u16, said: &str, more: &Value) -> Vec<u8> {
    let mut body = json!({ "ok": false, "error_code": status, "description": said });
    if !more.is_null() {
        body["parameters"] = more.clone();
    }
    answer(status, body.to_string().as_bytes())
}

fn text(text: &str) -> Outgoing {
    Outgoing {
        text: text.into(),
        ..Outgoing::default()
    }
}

#[test]
fn a_call_goes_to_the_bot_and_its_answer_is_read() {
    let (http, asked) = server(vec![fine(
        &json!({ "id": 7, "is_bot": true, "first_name": "Made up", "username": "made_up_bot" }),
    )]);
    assert_eq!(
        http.me().unwrap(),
        Me {
            id: 7,
            username: "made_up_bot".into()
        }
    );
    let (path, _) = asked.recv().unwrap();
    assert_eq!(path, format!("/bot123456789:{SECRET}/getMe"));
}

#[test]
fn what_happened_is_read_and_what_is_not_known_keeps_its_number() {
    let from = json!({ "id": 41, "is_bot": false, "first_name": "Sasha" });
    let chat = json!({ "id": 41, "type": "private" });
    let (http, asked) = server(vec![fine(&json!([
        { "update_id": 1, "message": {
            "message_id": 11, "from": from, "chat": chat, "date": 1_798_000_000, "text": "hello" } },
        { "update_id": 2, "message": {
            "message_id": 12, "from": from, "chat": chat, "date": 1, "caption": "the ferry",
            "media_group_id": "g", "photo": [
                { "file_id": "small", "file_size": 10 },
                { "file_id": "large", "file_size": 900 },
                { "file_id": "past the limit", "file_size": 99_000_000 }] } },
        { "update_id": 3, "message": {
            "message_id": 13, "from": from, "chat": chat, "date": 1,
            "voice": { "file_id": "v", "duration": 14, "mime_type": "audio/ogg" } } },
        { "update_id": 4, "callback_query": {
            "id": "q", "from": from, "data": "5:accept",
            "message": { "message_id": 11, "chat": chat, "date": 0 } } },
        // A kind there was not when this was written, and one gone wrong.
        { "update_id": 5, "wonder": { "id": 1 } },
        { "update_id": 6, "message": { "message_id": "eleven" } },
        // Another bot: two of them would answer each other for ever.
        { "update_id": 7, "message": {
            "message_id": 14, "chat": chat, "date": 1, "text": "hello",
            "from": { "id": 9, "is_bot": true, "first_name": "Echo" } } },
    ]))]);
    let updates = http.updates(Some(1), Duration::from_secs(2)).unwrap();
    let (_, body) = asked.recv().unwrap();
    assert_eq!(body["offset"], 1);
    assert_eq!(body["timeout"], 2);
    assert_eq!(
        body["allowed_updates"],
        json!(["message", "callback_query"])
    );

    let ids: Vec<i64> = updates.iter().map(|one| one.id).collect();
    assert_eq!(ids, [1, 2, 3, 4, 5, 6, 7]);
    let message = |index: usize| match &updates[index].what {
        Some(Heard::Message(message)) => message,
        other => panic!("{other:?}"),
    };
    assert_eq!(message(0).text.as_deref(), Some("hello"));
    assert_eq!(message(0).from.name, "Sasha");
    assert!(message(0).private);
    let picture = message(1).file.as_ref().unwrap();
    assert_eq!(
        (picture.id.as_str(), picture.kind),
        ("large", FileKind::Picture)
    );
    assert_eq!(message(1).text.as_deref(), Some("the ferry"));
    assert_eq!(message(1).album.as_deref(), Some("g"));
    assert_eq!(
        message(2).file.as_ref().unwrap().kind,
        FileKind::Voice { seconds: 14 }
    );
    match &updates[3].what {
        Some(Heard::Press(press)) => {
            assert_eq!((press.message, press.data.as_str()), (11, "5:accept"));
        }
        other => panic!("{other:?}"),
    }
    assert!(updates[4..].iter().all(|one| one.what.is_none()));
}

#[test]
fn a_refusal_is_told_by_what_is_to_be_done_about_it() {
    let cases = [
        (
            refusal(401, "Unauthorized", &Value::Null),
            Fault::Unauthorised,
        ),
        (refusal(404, "Not Found", &Value::Null), Fault::Unauthorised),
        (
            refusal(
                409,
                "Conflict: terminated by other getUpdates request",
                &Value::Null,
            ),
            Fault::Conflict,
        ),
        (
            refusal(
                429,
                "Too Many Requests: retry after 17",
                &json!({ "retry_after": 17 }),
            ),
            Fault::Flood { retry_after: 17 },
        ),
        (
            refusal(403, "Forbidden: bot was blocked by the user", &Value::Null),
            Fault::Blocked,
        ),
        (
            refusal(400, "Bad Request: chat not found", &Value::Null),
            Fault::Refused {
                code: 400,
                said: "Bad Request: chat not found".into(),
            },
        ),
        (
            refusal(500, "Internal Server Error", &Value::Null),
            Fault::Unreachable("it does not answer now"),
        ),
        // The page of a hotel's network.
        (
            answer(200, b"<html>Sign in</html>"),
            Fault::Unreachable("something else answered"),
        ),
        (Vec::new(), Fault::Unreachable("the connection failed")),
    ];
    let (answers, faults): (Vec<_>, Vec<_>) = cases.into_iter().unzip();
    let (http, _asked) = server(answers);
    for expected in faults {
        assert_eq!(http.send(41, &text("hello")), Err(expected));
    }
}

/// The token is in the address of every call, and the client's errors may
/// carry the address. Every way a call can fail, said both ways it can be.
#[test]
fn no_failure_carries_the_token_out() {
    let nobody = {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        format!("http://{}", listener.local_addr().unwrap())
    };
    let mut failed: Vec<Fault> = [
        nobody.as_str(),
        // The first is read as a path alone, and the client's error quotes it.
        "",
        "not an address",
        "http://a b",
        "ftp://127.0.0.1",
        "https://127.0.0.1:1",
    ]
    .into_iter()
    .map(|home| Http::at(home, token()).me().unwrap_err())
    .collect();
    let (http, _asked) = server(vec![
        refusal(
            400,
            &format!("no such method: /bot123456789:{SECRET}/x"),
            &Value::Null,
        ),
        // A path that would make another address of it.
        fine(&json!({ "file_id": "f", "file_path": "../../elsewhere?x=" })),
        fine(&json!({ "file_id": "f", "file_path": "voice/gone.oga" })),
        answer(404, SECRET.as_bytes()),
        answer(302, b""),
    ]);
    failed.push(http.me().unwrap_err());
    failed.push(http.file("f", 100).unwrap_err());
    failed.push(http.file("f", 100).unwrap_err());
    failed.push(http.me().unwrap_err());
    for fault in failed {
        for said in [fault.to_string(), format!("{fault:?}")] {
            assert!(!said.contains("AAExample"), "{said}");
            assert!(!said.contains("0123456789"), "{said}");
        }
    }
}

#[test]
fn a_dead_line_is_let_go() {
    // It accepts, and never says a word.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let home = format!("http://{}", listener.local_addr().unwrap());
    let http = Http::at(&home, token());
    let began = std::time::Instant::now();
    let fault = http
        .call("getMe", &json!({}), Duration::from_millis(300))
        .unwrap_err();
    assert_eq!(fault, Fault::Unreachable("no answer in time"));
    assert!(began.elapsed() < Duration::from_secs(5));
    drop(listener);
}

#[test]
fn a_file_is_brought_down_within_its_limit() {
    let found = |size: u64| {
        fine(&json!({ "file_id": "f", "file_size": size, "file_path": "voice/file_1.oga" }))
    };
    let (http, asked) = server(vec![
        found(5),
        answer(200, b"sound"),
        // Said to be large, and larger than it was said to be.
        found(5000),
        found(5),
        answer(200, &[0; 5000]),
        refusal(400, "Bad Request: file is too big", &Value::Null),
    ]);
    assert_eq!(http.file("f", 100).unwrap(), b"sound");
    assert_eq!(asked.recv().unwrap().1["file_id"], "f");
    assert_eq!(
        asked.recv().unwrap().0,
        format!("/file/bot123456789:{SECRET}/voice/file_1.oga")
    );
    for _ in 0..3 {
        assert_eq!(http.file("f", 100), Err(Fault::TooLarge));
    }
}

#[test]
fn a_message_goes_with_its_title_its_buttons_and_the_standing_ones() {
    let (http, asked) = server(vec![
        fine(&json!({ "message_id": 77 })),
        fine(&json!({ "message_id": 78 })),
    ]);
    let message = Outgoing {
        title: Some("Night \u{1f319} ferry".into()),
        text: "<b>as it was written</b>".into(),
        buttons: vec![vec![
            Key {
                label: "Accept".into(),
                does: KeyDoes::Press("5:accept".into()),
            },
            Key {
                label: "Open page".into(),
                does: KeyDoes::Open("https://example.com/a".into()),
            },
        ]],
        standing: Vec::new(),
    };
    assert_eq!(http.send(41, &message).unwrap(), 77);
    let (path, body) = asked.recv().unwrap();
    assert!(path.ends_with("/sendMessage"));
    assert_eq!(body["chat_id"], 41);
    assert_eq!(
        body["text"],
        "Night \u{1f319} ferry\n<b>as it was written</b>"
    );
    // Told by its length, in the units Telegram counts by: the moon is two.
    assert_eq!(
        body["entities"],
        json!([{ "type": "bold", "offset": 0, "length": 14 }])
    );
    assert_eq!(body.get("parse_mode"), None, "nothing is read as a mark");
    assert_eq!(
        body["reply_markup"]["inline_keyboard"][0],
        json!([
            { "text": "Accept", "callback_data": "5:accept" },
            { "text": "Open page", "url": "https://example.com/a" },
        ])
    );

    let standing = Outgoing {
        standing: vec![vec!["What is in work".into()]],
        ..text("hello")
    };
    http.send(41, &standing).unwrap();
    let markup = &asked.recv().unwrap().1["reply_markup"];
    assert_eq!(markup["keyboard"], json!([["What is in work"]]));
    assert_eq!(markup["is_persistent"], true);
}

#[test]
fn an_edit_that_changes_nothing_is_done() {
    let (http, asked) = server(vec![
        refusal(
            400,
            "Bad Request: message is not modified: specified new message content",
            &Value::Null,
        ),
        refusal(400, "Bad Request: message to edit not found", &Value::Null),
    ]);
    assert_eq!(http.edit(41, 77, &text("hello")), Ok(()));
    let (_, body) = asked.recv().unwrap();
    // Said even when there are none, or the old ones would stay.
    assert_eq!(body["reply_markup"], json!({ "inline_keyboard": [] }));
    assert!(matches!(
        http.edit(41, 77, &text("hello")),
        Err(Fault::Refused { code: 400, .. })
    ));
}

#[test]
fn a_long_text_is_cut_where_a_character_ends() {
    assert_eq!(cut("four", 4), "four");
    assert_eq!(cut("longer", 4), "lon…");
    // Two units each: the third does not fit beside the mark.
    assert_eq!(cut("\u{1f319}\u{1f319}\u{1f319}", 4), "\u{1f319}…");
    let whole = body(&text(&"a".repeat(9000)));
    assert_eq!(whole["text"].as_str().unwrap().encode_utf16().count(), 4096);
}
