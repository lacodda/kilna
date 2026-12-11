//! A reply in three ways, start to end, against a CLI that is not Claude Code
//! (v0.180, FR-22): a process is spawned for a comment, its answer is read
//! off its output as three replies with their translations, waits in the
//! comment's chat, and the one the person picks and edits becomes the
//! comment's reply - which an undo takes back.

#[path = "common/cli.rs"]
mod rehearsal;

use kilna_lib::actions::proposal::{Overrides, apply};
use kilna_lib::assistant::proposal::Proposal;
use kilna_lib::assistant::{self, cli, task};
use kilna_lib::comment::{self, NewComment};
use kilna_lib::{actions, db, profile, undo};
use rehearsal::{run_to_its_end, said, stand_in};

#[test]
fn a_reply_comes_in_three_ways_from_the_process_to_the_comment() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("workspace.db");
    let conn = db::open(&path).unwrap();
    profile::seed(&conn, profile::DEFAULT_KIND).unwrap();
    let asked = actions::comment::create(
        &conn,
        NewComment {
            channel: "YouTube".into(),
            body: "Esta canción me salvó la noche".into(),
            work_id: None,
            author: Some("@listener".into()),
            reply: None,
            commented_on: None,
        },
    )
    .unwrap();

    let answer = serde_json::json!({
        "language": "Spanish",
        "translation": "This song saved my night",
        "context": "",
        "variants": [
            { "reply": "¡Qué alegría leerte!", "translation": "So glad to read you!" },
            { "reply": "Gracias por escuchar", "translation": "Thank you for listening" },
            { "reply": "Que vengan más noches", "translation": "May more nights come" },
        ],
    });
    let cli_dir = tempfile::tempdir().unwrap();
    stand_in(
        cli_dir.path(),
        Some(&said(&format!("```json\n{answer}\n```"))),
    );
    cli::stand_in(Some(cli_dir.path()));

    let prepared =
        task::prepare_for_comment(&conn, &asked.id, "reply-to-comment", Some("en")).unwrap();
    assert!(
        prepared.prompt.contains("into English"),
        "{}",
        prepared.prompt
    );
    run_to_its_end(&conn, &path, &prepared);

    let transcript = assistant::transcript(&conn, &prepared.chat_id)
        .unwrap()
        .unwrap();
    let waiting = transcript
        .messages
        .iter()
        .find(|message| message.meta.contains_key("proposal"))
        .expect("the answer waits as a proposal");
    let proposal: Proposal =
        serde_json::from_value(waiting.meta["proposal"].clone()).expect("a proposal");
    let Proposal::Reply {
        comment_id,
        variants,
        translation,
        context,
        language,
    } = proposal
    else {
        panic!("a reply: {proposal:?}");
    };
    assert_eq!(comment_id, asked.id);
    assert_eq!(variants.len(), 3);
    assert_eq!(
        variants[1].translation.as_deref(),
        Some("Thank you for listening")
    );
    assert_eq!(translation.as_deref(), Some("This song saved my night"));
    assert_eq!(language.as_deref(), Some("Spanish"));
    assert_eq!(context, None, "nothing a literal reading misses");
    let reply = || comment::get(&conn, &asked.id).unwrap().unwrap().reply;
    assert_eq!(reply(), None, "nothing is written until it is kept");

    apply(
        &conn,
        &waiting.id,
        Overrides {
            reply: Some("Gracias por escuchar, de verdad".into()),
            ..Overrides::default()
        },
    )
    .unwrap();
    assert_eq!(reply().as_deref(), Some("Gracias por escuchar, de verdad"));

    let offer = undo::last(&conn).unwrap().unwrap();
    undo::undo(&conn, &offer.operation_id).unwrap();
    assert_eq!(reply(), None);
}
