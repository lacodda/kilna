use std::collections::BTreeSet;

use serde_json::json;

use super::*;
use crate::actions::record::{self, ReleaseFact};
use crate::fixtures;
use crate::release::{self, Release};

const TODAY: &str = "2027-01-15";
const PLUGIN: &str = "kilna-plugin-test";

/// A space whose video door goes out through the test plugin.
fn space() -> (Connection, String) {
    let (conn, profile_id) = fixtures::workspace();
    let mut config = crate::profile::config_for(&conn, &profile_id).unwrap();
    for kind in &mut config.work_kinds {
        for door in &mut kind.release_kinds {
            if door.key == "youtube" {
                door.publisher = Some(PLUGIN.to_owned());
            }
        }
    }
    crate::profile::update_config(&conn, &profile_id, &config).unwrap();
    (conn, profile_id)
}

/// A video out on `day` through the plugin, its link kept.
fn out(conn: &Connection, profile_id: &str, title: &str, day: &str) -> Release {
    let work = fixtures::video(conn, profile_id, title);
    let made = fixtures::release(conn, &work.id, "youtube", Some(day));
    record::releases(
        conn,
        PLUGIN,
        &[ReleaseFact {
            release_id: made.id.clone(),
            url: Some(format!("https://youtu.be/{}", title.to_lowercase())),
            out_on: Some(day.to_owned()),
            ..ReleaseFact::default()
        }],
    )
    .unwrap();
    release::get(conn, &made.id).unwrap().unwrap()
}

fn items(conn: &Connection) -> Vec<StudioItem> {
    through(conn, PLUGIN, TODAY)
        .unwrap()
        .into_iter()
        .filter(is_counted)
        .collect()
}

fn outcome(value: serde_json::Value) -> Outcome {
    serde_json::from_value(value).unwrap()
}

fn operations(conn: &Connection) -> BTreeSet<String> {
    crate::operation::all(conn)
        .unwrap()
        .into_iter()
        .map(|op| op.id)
        .collect()
}

fn read_from(conn: &Connection, profile_id: &str, remote_id: &str) -> Comment {
    comment::by_remote(conn, profile_id, PLUGIN, remote_id)
        .unwrap()
        .unwrap()
}

#[test]
fn threads_read_become_comments_under_their_release_once() {
    let (conn, profile_id) = space();
    let dawn = out(&conn, &profile_id, "Dawn", "2027-01-10");
    // The person files their comments under the word they use.
    actions::comment::create(
        &conn,
        NewComment {
            channel: "youtube".into(),
            body: "Pasted from a screenshot".into(),
            ..NewComment::default()
        },
    )
    .unwrap();
    let items = items(&conn);
    let said = json!({
        "comments": [
            { "id": "t1", "release": dawn.id, "author": "@ann", "body": "Love it",
              "at": "2027-01-12T09:30:00Z", "url": "https://www.youtube.com/watch?v=dawn&lc=t1" },
            { "id": "t2", "release": dawn.id, "author": "@bob", "body": "Again!",
              "at": "2027-01-11T20:00:00Z", "reply": "  Thank you, Bob  " },
            { "id": "t3", "release": "elsewhere", "author": "@cy", "body": "Old one",
              "at": "not a time" },
            { "id": "t4", "body": "   " }
        ],
        "message": "Read 3 comments."
    });
    let before = operations(&conn);

    let read = heard(&conn, &items, PLUGIN, "YouTube", outcome(said.clone())).unwrap();

    assert_eq!(
        (read.new, read.answered, read.edited),
        (3, 0, 0),
        "no words, no comment"
    );
    assert_eq!(read.releases, 1);
    assert_eq!(read.message.as_deref(), Some("Read 3 comments."));
    let ann = read_from(&conn, &profile_id, "t1");
    assert_eq!(
        ann.channel, "youtube",
        "the chip the person's own comments make"
    );
    assert_eq!(ann.work_id.as_deref(), Some(dawn.work_id.as_str()));
    assert_eq!(ann.state, comment::OPEN);
    assert_eq!(ann.commented_on.as_deref(), Some("2027-01-12"));
    assert_eq!(ann.author.as_deref(), Some("@ann"));
    assert_eq!(ann.source.as_deref(), Some(PLUGIN));
    assert_eq!(
        ann.url.as_deref(),
        Some("https://www.youtube.com/watch?v=dawn&lc=t1")
    );
    let bob = read_from(&conn, &profile_id, "t2");
    assert_eq!(bob.state, comment::POSTED, "answered there already");
    assert_eq!(bob.reply.as_deref(), Some("Thank you, Bob"));
    let cy = read_from(&conn, &profile_id, "t3");
    assert_eq!(cy.work_id, None, "under a release it was not handed");
    assert_eq!(cy.commented_on, None);
    let gestures: BTreeSet<Option<String>> = crate::operation::all(&conn)
        .unwrap()
        .into_iter()
        .filter(|op| !before.contains(&op.id))
        .map(|op| op.gesture_id)
        .collect();
    assert_eq!(gestures.len(), 1, "one undo takes the read back");

    let again = heard(&conn, &items, PLUGIN, "YouTube", outcome(said)).unwrap();
    assert_eq!((again.new, again.answered, again.edited), (0, 0, 0));
    let mine = comment::list(
        &conn,
        &profile_id,
        &CommentFilter {
            state: None,
            ..CommentFilter::default()
        },
    )
    .unwrap();
    assert_eq!(
        mine.len(),
        4,
        "a second read finds the first one's comments"
    );
}

#[test]
fn an_answer_given_there_marks_a_waiting_comment_and_an_archived_one_is_left() {
    let (conn, profile_id) = space();
    let dawn = out(&conn, &profile_id, "Dawn", "2027-01-10");
    let items = items(&conn);
    heard(
        &conn,
        &items,
        PLUGIN,
        "YouTube",
        outcome(json!({ "comments": [
            { "id": "t1", "release": dawn.id, "body": "First", "at": "2027-01-11T09:00:00Z" },
            { "id": "t2", "release": dawn.id, "body": "Second", "at": "2027-01-12T09:00:00Z" },
            { "id": "t3", "release": dawn.id, "body": "Third", "at": "2027-01-13T09:00:00Z" },
            { "id": "t4", "release": dawn.id, "body": "Fourth", "at": "2027-01-13T10:00:00Z",
              "reply": "Glad you liked it" }
        ] })),
    )
    .unwrap();
    let second = read_from(&conn, &profile_id, "t2");
    actions::comment::update(
        &conn,
        &second.id,
        CommentPatch {
            state: Some(comment::ARCHIVED.to_owned()),
            ..CommentPatch::default()
        },
    )
    .unwrap();
    let first = read_from(&conn, &profile_id, "t1");
    actions::comment::reply(&conn, &first.id, "A draft written here").unwrap();

    assert_eq!(
        comment::read_since(&conn, &profile_id, PLUGIN)
            .unwrap()
            .as_deref(),
        Some("2027-01-13")
    );
    assert_eq!(
        comment::waiting_from(&conn, &profile_id, PLUGIN).unwrap(),
        vec!["t3".to_owned(), "t1".to_owned()],
        "the archived and the answered are not looked at again"
    );

    let read = heard(
        &conn,
        &items,
        PLUGIN,
        "YouTube",
        outcome(json!({ "comments": [
            { "id": "t1", "release": dawn.id, "body": "First", "reply": "Answered in the app" },
            { "id": "t2", "release": dawn.id, "body": "Second, edited", "reply": "Hi" },
            { "id": "t3", "release": dawn.id, "body": "Third,\n  edited" },
            { "id": "t4", "release": dawn.id, "body": "Fourth", "reply": "Glad  you liked it\n" }
        ] })),
    )
    .unwrap();

    assert_eq!((read.new, read.answered, read.edited), (0, 1, 1));
    let first = read_from(&conn, &profile_id, "t1");
    assert_eq!(first.state, comment::POSTED);
    assert_eq!(
        first.reply.as_deref(),
        Some("Answered in the app"),
        "what was said there is what stands"
    );
    let second = read_from(&conn, &profile_id, "t2");
    assert_eq!(second.state, comment::ARCHIVED);
    assert_eq!(
        second.body, "Second",
        "set aside here, whatever happens there"
    );
    assert_eq!(read_from(&conn, &profile_id, "t3").body, "Third,\n  edited");
    assert_eq!(
        read_from(&conn, &profile_id, "t4").reply.as_deref(),
        Some("Glad you liked it"),
        "the same words in other spaces are no change"
    );
}

#[test]
fn a_comment_typed_in_is_not_the_plugins_to_read_again() {
    let (conn, profile_id) = space();
    actions::comment::create(
        &conn,
        NewComment {
            channel: "YouTube".into(),
            body: "Typed in".into(),
            commented_on: Some("2027-01-14".into()),
            ..NewComment::default()
        },
    )
    .unwrap();

    assert_eq!(
        comment::read_since(&conn, &profile_id, PLUGIN).unwrap(),
        None
    );
    assert!(
        comment::waiting_from(&conn, &profile_id, PLUGIN)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn a_comment_pasted_in_before_is_tied_to_its_thread_not_kept_twice() {
    let (conn, profile_id) = space();
    let dawn = out(&conn, &profile_id, "Dawn", "2027-01-10");
    let pasted = |body: &str, work: Option<&str>| {
        actions::comment::create(
            &conn,
            NewComment {
                channel: "YouTube".into(),
                body: body.into(),
                work_id: work.map(str::to_owned),
                commented_on: Some("2027-01-01".into()),
                ..NewComment::default()
            },
        )
        .unwrap()
    };
    // A screenshot cut where "Read more" began, misread in its marks.
    let cut = pasted(
        "This song carries me home, every single evening",
        Some(&dawn.work_id),
    );
    let twice_a = pasted("Wow, just wow", None);
    let twice_b = pasted("Wow just wow!", None);
    let items = items(&conn);

    let read = heard(
        &conn,
        &items,
        PLUGIN,
        "YouTube",
        outcome(json!({ "comments": [
            { "id": "t1", "release": dawn.id, "author": "@ann",
              "body": "This song carries me home every single evening. Thank you for it!",
              "at": "2027-01-12T09:30:00Z", "url": "https://example.com/t1",
              "reply": "Thank you, Ann" },
            { "id": "t2", "release": dawn.id, "body": "WOW just wow", "at": "2027-01-12T10:00:00Z" }
        ] })),
    )
    .unwrap();

    assert_eq!((read.linked, read.new, read.answered), (1, 1, 0));
    let tied = comment::get(&conn, &cut.id).unwrap().unwrap();
    assert_eq!(tied.remote_id.as_deref(), Some("t1"));
    assert_eq!(tied.source.as_deref(), Some(PLUGIN));
    assert_eq!(tied.url.as_deref(), Some("https://example.com/t1"));
    assert_eq!(
        tied.body, "This song carries me home every single evening. Thank you for it!",
        "the platform's words over a screenshot's reading"
    );
    assert_eq!(tied.commented_on.as_deref(), Some("2027-01-12"));
    assert_eq!(
        tied.state,
        comment::POSTED,
        "it waited, and was answered there"
    );
    assert_eq!(tied.reply.as_deref(), Some("Thank you, Ann"));
    for one in [&twice_a, &twice_b] {
        assert_eq!(
            comment::get(&conn, &one.id).unwrap().unwrap().remote_id,
            None,
            "two could be the thread: neither is taken for it"
        );
    }
    assert!(
        comment::by_remote(&conn, &profile_id, PLUGIN, "t2")
            .unwrap()
            .is_some()
    );
}

#[test]
fn a_comment_is_filed_under_its_channel_and_a_reckoned_day_keeps_the_persons() {
    let (conn, profile_id) = space();
    let dawn = out(&conn, &profile_id, "Dawn", "2027-01-10");
    // The person files comments under the channel's name, in their own case.
    let pasted = actions::comment::create(
        &conn,
        NewComment {
            channel: "Night Radio".into(),
            body: "Such a warm sound in the second half".into(),
            commented_on: Some("2027-01-03".into()),
            ..NewComment::default()
        },
    )
    .unwrap();
    let items = items(&conn);

    let read = heard(
        &conn,
        &items,
        PLUGIN,
        "YouTube",
        outcome(json!({ "comments": [
            { "id": "t1", "release": dawn.id, "body": "Such a warm sound in the second half",
              "at": "2027-01-12T00:00:00Z", "channel": "night radio", "rough": true },
            { "id": "t2", "release": dawn.id, "body": "First!",
              "at": "2027-01-12T00:00:00Z", "channel": "NIGHT RADIO", "rough": true },
            { "id": "t3", "release": dawn.id, "body": "No channel said", "at": "2027-01-12T00:00:00Z" },
            { "id": "t4", "release": dawn.id, "body": "Another channel's", "channel": " Morning Show " }
        ] })),
    )
    .unwrap();

    assert_eq!((read.linked, read.new), (1, 3));
    let tied = comment::get(&conn, &pasted.id).unwrap().unwrap();
    assert_eq!(
        tied.commented_on.as_deref(),
        Some("2027-01-03"),
        "a page's reckoning is no better than the person's day"
    );
    assert_eq!(tied.channel, "Night Radio", "the person's word stays");
    let first = read_from(&conn, &profile_id, "t2");
    assert_eq!(
        first.channel, "Night Radio",
        "the word the person files that channel's comments under"
    );
    assert_eq!(
        first.commented_on.as_deref(),
        Some("2027-01-12"),
        "a new one takes the reckoning: there is no other"
    );
    assert_eq!(
        read_from(&conn, &profile_id, "t3").channel,
        "YouTube",
        "the platform's name when the plugin names no channel"
    );
    assert_eq!(read_from(&conn, &profile_id, "t4").channel, "Morning Show");
}

/// A kilna on the disk, with a plugin that answers comments and a comment it
/// read, answered here in words.
fn answering() -> (tempfile::TempDir, AppState, String) {
    let dir = tempfile::tempdir().unwrap();
    let state = AppState::start(dir.path(), None).unwrap();
    let manifest = r#"{"protocol_version":1,"name":"test","version":"0.1.0","commands":[],
        "publish":{"service":"Made-up","offers":["reply"]}}"#;
    crate::plugin::tests::fake_plugin(dir.path(), PLUGIN, manifest);
    let id = {
        let conn = state.conn();
        let made = actions::comment::create(
            &conn,
            NewComment {
                channel: "Harbour".into(),
                body: "Where are the words?".into(),
                ..NewComment::default()
            },
        )
        .unwrap();
        conn.execute(
            "UPDATE comment SET source = ?1, remote_id = 'thread-1' WHERE id = ?2",
            rusqlite::params![PLUGIN, made.id],
        )
        .unwrap();
        actions::comment::reply(&conn, &made.id, "Under the clip.").unwrap();
        made.id
    };
    (dir, state, id)
}

/// [`post`], begun again while the plugin's file is still being let go of by a
/// process another test started (ETXTBSY).
fn posted(
    state: &AppState,
    id: &str,
    mut call: impl FnMut(&[u8]) -> Result<Outcome>,
) -> Result<Comment> {
    let space = state.space_id();
    for _ in 0..50 {
        let done = post(state, &space, id, Some("en"), |_, payload| call(payload));
        match done {
            Err(cause)
                if cause
                    .refusal()
                    .is_some_and(|refusal| refusal.code == "plugin.unusable") =>
            {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            done => return done,
        }
    }
    panic!("the plugin stayed unusable");
}

fn is_refused(done: Result<Comment>, code: &str) {
    let cause = done.unwrap_err();
    assert_eq!(
        cause.refusal().map(|refusal| refusal.code),
        Some(code),
        "{cause}"
    );
}

#[test]
fn an_answer_goes_out_once_and_is_marked() {
    let (_dir, state, id) = answering();
    is_refused(
        posted(&state, &id, |_| Ok(Outcome::default())),
        "publish.notPosted",
    );
    assert_eq!(
        comment::get(&state.conn(), &id).unwrap().unwrap().state,
        comment::OPEN
    );
    let done = posted(&state, &id, |payload| {
        let said: serde_json::Value = serde_json::from_slice(payload).unwrap();
        let said = &said["subject"];
        assert_eq!(said["comment"]["id"], "thread-1");
        assert_eq!(said["text"], "Under the clip.");
        // The other door, while this one is open.
        let twice = posted(&state, &id, |_| panic!("it is on its way already"));
        assert!(matches!(twice, Err(Error::AlreadyRunning)));
        Ok(outcome(json!({ "posted": { "id": "answer-1" } })))
    })
    .unwrap();
    assert_eq!(done.state, comment::POSTED);
    is_refused(
        posted(&state, &id, |_| panic!("it is answered")),
        "comment.notWaiting",
    );
}

/// The window may go to another space while the plugin works: the mark goes
/// where the comment is.
#[test]
fn an_answer_is_marked_in_its_own_space() {
    let (dir, state, id) = answering();
    let new = crate::space::NewSpace {
        name: "Second".into(),
        kind: "novel".into(),
        colour: None,
        mark: None,
        type_id: None,
    };
    let second = crate::space::create(&state.app(), dir.path(), &new, None)
        .unwrap()
        .id;
    let first = state.space_id();
    posted(&state, &id, |_| {
        state.switch(&second).unwrap();
        Ok(outcome(json!({ "posted": { "id": "answer-1" } })))
    })
    .unwrap();
    let conn = desk::to_read(&state, &first).unwrap();
    assert_eq!(
        comment::get(&conn, &id).unwrap().unwrap().state,
        comment::POSTED
    );
}
