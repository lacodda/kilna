//! What an answer about one version of a work is tied to.

use super::*;
use crate::assistant::ASSISTANT;
use crate::assistant::apply::proposal_meta;
use crate::db;
use crate::profile;
use crate::work::version::{self, NewVersion};
use crate::work::{self, NewWork};

fn two_revisions() -> (Connection, String, String, String) {
    let conn = db::open_in_memory().unwrap();
    profile::seed(&conn, profile::DEFAULT_KIND).unwrap();
    let profile_id = profile::active(&conn).unwrap().unwrap().id;
    let work_id = work::create(
        &conn,
        &profile_id,
        NewWork {
            kind: "song".into(),
            title: "Harbour lights".into(),
            ..NewWork::default()
        },
    )
    .unwrap()
    .id;
    let make = |body: &str| {
        version::create(
            &conn,
            &work_id,
            NewVersion {
                role: "lyrics".into(),
                body: body.into(),
                label: None,
                meta: None,
                make_current: true,
                parent_version_id: None,
                trial_id: None,
            },
        )
        .unwrap()
        .id
    };
    let first = make("one");
    make("two");
    (conn, profile_id, work_id, first)
}

fn chat_about(conn: &Connection, profile_id: &str, work_id: &str, version_id: &str) -> String {
    assistant::create(
        conn,
        profile_id,
        assistant::NewChat {
            work_id: Some(work_id.to_owned()),
            title: Some("Critique".into()),
            action: Some("critique".into()),
            version_id: Some(version_id.to_owned()),
            against_id: None,
        },
    )
    .unwrap()
    .id
}

/// A score applied from a chat about revision 1 is a snapshot of
/// revision 1, although revision 2 is current.
#[test]
fn a_score_binds_to_the_version_the_chat_is_about() {
    let (conn, profile_id, work_id, first) = two_revisions();
    let chat_id = chat_about(&conn, &profile_id, &work_id, &first);
    let config = profile::active(&conn).unwrap().unwrap().config;
    let axis = config.vocabulary("song").axes[0].key.clone();
    let mut axes = Map::new();
    axes.insert(axis, serde_json::json!(7));
    let meta = proposal_meta(
        "Claude Code",
        &Proposal::Score {
            vibe_dropped: Vec::new(),
            vibe: None,
            axes,
            note: None,
            unknown: Vec::new(),
            missing: Vec::new(),
        },
        None,
    )
    .unwrap();
    let message_id = assistant::append(&conn, &chat_id, ASSISTANT, "judged", meta)
        .unwrap()
        .id;
    let outcome = apply(&conn, &message_id, Overrides::default()).unwrap();

    let score = crate::score::get(&conn, &outcome.score.unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(score.version_id.as_deref(), Some(first.as_str()));
}

/// A version applied from a chat about revision 1 says it is about
/// revision 1, and the summary reads it back.
#[test]
fn a_commentary_says_which_version_it_is_about() {
    let (conn, profile_id, work_id, first) = two_revisions();
    let chat_id = chat_about(&conn, &profile_id, &work_id, &first);
    let meta = proposal_meta(
        "Claude Code",
        &Proposal::Version {
            role: "critique".into(),
            label: None,
            from: None,
        },
        None,
    )
    .unwrap();
    let message_id = assistant::append(&conn, &chat_id, ASSISTANT, "weak second line", meta)
        .unwrap()
        .id;
    let outcome = apply(&conn, &message_id, Overrides::default()).unwrap();

    let id = &outcome.versions[0];
    let summary = version::list(&conn, &work_id)
        .unwrap()
        .into_iter()
        .find(|v| &v.id == id)
        .unwrap();
    assert_eq!(summary.about_version_id.as_deref(), Some(first.as_str()));
    assert_eq!(summary.role, "critique");
}

/// A critique out of a comparison is about both of its versions.
#[test]
fn a_comparison_says_which_two_versions_it_is_about() {
    let (conn, profile_id, work_id, first) = two_revisions();
    let second = version::latest(&conn, &work_id, "lyrics")
        .unwrap()
        .unwrap()
        .id;
    let chat = assistant::create(
        &conn,
        &profile_id,
        assistant::NewChat {
            work_id: Some(work_id.clone()),
            version_id: Some(second.clone()),
            against_id: Some(first.clone()),
            ..assistant::NewChat::default()
        },
    )
    .unwrap();
    let meta = proposal_meta(
        "Claude Code",
        &Proposal::Version {
            role: "critique".into(),
            label: None,
            from: None,
        },
        None,
    )
    .unwrap();
    let message = assistant::append(&conn, &chat.id, ASSISTANT, "v2 is the stronger", meta);
    apply(&conn, &message.unwrap().id, Overrides::default()).unwrap();

    let listed = version::list(&conn, &work_id).unwrap();
    let kept = listed.iter().find(|v| v.role == "critique").unwrap();
    assert_eq!(kept.about_version_id.as_deref(), Some(second.as_str()));
    assert_eq!(kept.against_version_id.as_deref(), Some(first.as_str()));
    let whole = version::get(&conn, &kept.id).unwrap().unwrap();
    assert_eq!(whole.meta["chat"], chat.id.as_str());
}

/// A rewrite in the role of the version the chat is about is that
/// version's child (ADR 0055): revision 1 rewritten is written from
/// revision 1, although revision 2 is the newest - and it is a draft, not
/// a commentary about revision 1.
#[test]
fn a_rewrite_is_the_child_of_the_version_the_chat_is_about() {
    let (conn, profile_id, work_id, first) = two_revisions();
    let chat_id = chat_about(&conn, &profile_id, &work_id, &first);
    let meta = proposal_meta(
        "Claude Code",
        &Proposal::Version {
            role: "lyrics".into(),
            label: None,
            from: None,
        },
        None,
    )
    .unwrap();
    let message_id = assistant::append(&conn, &chat_id, ASSISTANT, "one, sharper", meta)
        .unwrap()
        .id;
    let outcome = apply(&conn, &message_id, Overrides::default()).unwrap();

    let made = version::get(&conn, &outcome.versions[0]).unwrap().unwrap();
    assert_eq!(made.parent_version_id.as_deref(), Some(first.as_str()));
    assert!(
        !made.meta.contains_key("about"),
        "a draft written from a revision is not a commentary on it"
    );
}

/// The version an agent says it rewrote is the parent, over the one the
/// chat is about; moved by the person into another role, the text has no
/// parent there - lineage does not cross roles.
#[test]
fn the_version_an_agent_rewrote_is_the_parent_while_the_role_holds() {
    let (conn, profile_id, work_id, first) = two_revisions();
    let newest = version::latest(&conn, &work_id, "lyrics")
        .unwrap()
        .unwrap()
        .id;
    let chat_id = chat_about(&conn, &profile_id, &work_id, &first);
    let proposed = |body: &str| {
        let meta = proposal_meta(
            "Claude Code",
            &Proposal::Version {
                role: "lyrics".into(),
                label: None,
                from: Some(newest.clone()),
            },
            None,
        )
        .unwrap();
        assistant::append(&conn, &chat_id, ASSISTANT, body, meta)
            .unwrap()
            .id
    };

    let kept = apply(&conn, &proposed("two, sharper"), Overrides::default()).unwrap();
    let made = version::get(&conn, &kept.versions[0]).unwrap().unwrap();
    assert_eq!(made.parent_version_id.as_deref(), Some(newest.as_str()));

    let moved = apply(
        &conn,
        &proposed("now a style"),
        Overrides {
            role: Some("style".into()),
            ..Overrides::default()
        },
    )
    .unwrap();
    let made = version::get(&conn, &moved.versions[0]).unwrap().unwrap();
    assert_eq!(made.role, "style");
    assert_eq!(made.parent_version_id, None);
}

/// The version the chat was about is gone: the proposal still applies,
/// bound to nothing rather than refused.
#[test]
fn a_deleted_version_binds_to_nothing() {
    let (conn, profile_id, work_id, first) = two_revisions();
    let chat_id = chat_about(&conn, &profile_id, &work_id, &first);
    conn.execute("DELETE FROM work_version WHERE id = ?1", [&first])
        .unwrap();
    let config = profile::active(&conn).unwrap().unwrap().config;
    let axis = config.vocabulary("song").axes[0].key.clone();
    let mut axes = Map::new();
    axes.insert(axis, serde_json::json!(7));
    let meta = proposal_meta(
        "Claude Code",
        &Proposal::Score {
            vibe_dropped: Vec::new(),
            vibe: None,
            axes,
            note: None,
            unknown: Vec::new(),
            missing: Vec::new(),
        },
        None,
    )
    .unwrap();
    let message_id = assistant::append(&conn, &chat_id, ASSISTANT, "judged", meta)
        .unwrap()
        .id;
    let outcome = apply(&conn, &message_id, Overrides::default()).unwrap();
    let score = crate::score::get(&conn, &outcome.score.unwrap())
        .unwrap()
        .unwrap();
    assert_ne!(score.version_id.as_deref(), Some(first.as_str()));
}
