use serde_json::json;

use super::*;
use crate::fake::{FakeApi, OWNER, Stand, data};
use crate::words::Language;

fn notice(name: &str) -> Card {
    Card::titled(name, "More of it")
        .about(json!(name))
        .link("Open page", Some("https://example.com/a"))
        .later(Language::English)
}

fn said(api: &FakeApi) -> Vec<String> {
    api.said().into_iter().map(|(_, text)| text).collect()
}

fn is_quiet(stand: &Stand, quiet: bool) {
    stand
        .desk
        .quiet
        .store(quiet, std::sync::atomic::Ordering::SeqCst);
}

fn waits(stand: &Stand) -> usize {
    stand
        .store
        .waiting(crate::desk::Desk::now(&*stand.desk))
        .unwrap()
}

#[test]
fn nobody_is_told_until_there_is_somebody() {
    let stand = Stand::new();
    assert!(!stand.bot.tell(None, &notice("One")).unwrap());
    assert_eq!(stand.speaks(), Next::Rest);
    assert_eq!(said(&stand.api), Vec::<String>::new());
}

#[test]
fn a_notice_goes_out_once_with_its_buttons() {
    let stand = Stand::bound();
    assert!(stand.bot.tell(Some("one"), &notice("One")).unwrap());
    assert_eq!(stand.speaks(), Next::Rest);
    let sent = stand.api.sent.lock().unwrap().clone();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].0, OWNER);
    let labels: Vec<_> = sent[0].1.buttons[0].iter().map(|key| &key.label).collect();
    assert_eq!(labels, ["Open page", "In an hour"]);
    stand.speaks();
    assert_eq!(stand.api.sent.lock().unwrap().len(), 1);
}

#[test]
fn what_was_not_sent_is_sent_after_a_restart_and_in_order() {
    let stand = Stand::bound();
    stand.api.fail([Fault::Unreachable("no network")]);
    for name in ["One", "Two", "Three"] {
        stand.bot.tell(None, &notice(name)).unwrap();
    }
    assert!(matches!(stand.speaks(), Next::Wait(_)));
    assert_eq!(waits(&stand), 3);
    let after = Stand::over(std::sync::Arc::clone(&stand.store));
    after.speaks();
    assert_eq!(said(&after.api), ["One", "Two", "Three"]);
    assert_eq!(waits(&after), 0);
}

#[test]
fn a_failure_is_tried_again_after_a_growing_pause() {
    let stand = Stand::bound();
    let no_network = || Fault::Unreachable("no network");
    stand.api.fail(std::iter::repeat_with(no_network).take(12));
    stand.bot.tell(None, &notice("One")).unwrap();
    let mut pauses = Vec::new();
    while let Next::Wait(long) = stand.speaks() {
        assert_eq!(stand.bot.standing(), Standing::Unreachable);
        pauses.push(long.as_secs());
        let long = i64::try_from(long.as_secs()).unwrap();
        // A moment before, nothing is tried.
        stand.desk.passes(long - 1);
        assert_eq!(stand.speaks(), Next::Wait(Duration::from_secs(1)));
        stand.desk.passes(1);
    }
    assert_eq!(pauses[..5], [2, 4, 8, 16, 32]);
    assert_eq!(pauses.len(), 12);
    assert_eq!(*pauses.last().unwrap(), 300);
    assert_eq!(said(&stand.api), ["One"]);
}

#[test]
fn telegram_is_given_the_pause_it_asks_for() {
    let stand = Stand::bound();
    stand.api.fail([Fault::Flood { retry_after: 40 }]);
    stand.bot.tell(None, &notice("One")).unwrap();
    assert_eq!(stand.speaks(), Next::Wait(Duration::from_secs(41)));
    // Neither another message nor "send now" shortens it.
    stand.bot.tell(None, &notice("Two")).unwrap();
    stand.bot.send_waiting().unwrap();
    assert_eq!(stand.speaks(), Next::Wait(Duration::from_secs(41)));
    // A clock set back does not lengthen it.
    stand.desk.passes(-3600);
    assert_eq!(stand.speaks(), Next::Rest);
}

#[test]
fn quiet_hours_hold_notices_and_then_tell_them_in_one() {
    let stand = Stand::bound();
    is_quiet(&stand, true);
    for name in ["One", "Two", "Three", "Four", "Five"] {
        stand.bot.tell(Some(name), &notice(name)).unwrap();
    }
    assert_eq!(stand.speaks(), Next::Rest);
    assert_eq!(said(&stand.api), Vec::<String>::new());
    assert_eq!(waits(&stand), 5);
    // What a person does at night is answered at night.
    stand.writes(OWNER, "/start");
    assert_eq!(said(&stand.api).len(), 2);

    // One was dealt with at the desk meanwhile.
    stand.desk.past.lock().unwrap().push(json!("Two"));
    is_quiet(&stand, false);
    stand.speaks();
    let sent = std::mem::take(&mut *stand.api.sent.lock().unwrap());
    assert_eq!(sent.len(), 1);
    let digest = &sent[0].1;
    assert_eq!(digest.title.as_deref(), Some("4 messages were held"));
    assert_eq!(digest.text, "- One\n- Three\n- Four\n- Five");
    assert_eq!(waits(&stand), 0);

    // And another before the digest is opened.
    stand.desk.past.lock().unwrap().push(json!("Four"));
    let each = data(digest, "Show one by one");
    assert_eq!(stand.presses(OWNER, &each), Some(None));
    stand.speaks();
    assert_eq!(said(&stand.api), ["One", "Three", "Five"]);
    let edited = stand.api.edited.lock().unwrap().clone();
    assert_eq!(edited.len(), 1);
    assert!(edited[0].1.buttons.is_empty(), "it is not shown twice");
    assert_eq!(
        stand.presses(OWNER, &each),
        Some(Some("This button no longer does anything.".into()))
    );
}

#[test]
fn one_held_message_comes_as_it_is() {
    let stand = Stand::bound();
    is_quiet(&stand, true);
    stand.bot.tell(None, &notice("One")).unwrap();
    stand.speaks();
    is_quiet(&stand, false);
    stand.speaks();
    assert_eq!(said(&stand.api), ["One"]);
}

#[test]
fn a_digest_of_what_is_past_says_so() {
    let stand = Stand::bound();
    is_quiet(&stand, true);
    for name in ["One", "Two"] {
        stand.bot.tell(None, &notice(name)).unwrap();
    }
    stand.speaks();
    is_quiet(&stand, false);
    stand.speaks();
    let digest = stand.api.sent.lock().unwrap()[0].1.clone();
    *stand.desk.past.lock().unwrap() = vec![json!("One"), json!("Two")];
    assert_eq!(
        stand.presses(OWNER, &data(&digest, "Show one by one")),
        Some(Some("All of it has been dealt with already.".into()))
    );
}

/// A day without a network is no reason to ring twelve times.
#[test]
fn many_at_once_are_told_in_one() {
    let stand = Stand::bound();
    for number in 0..12 {
        stand
            .bot
            .tell(None, &notice(&format!("N{number}")))
            .unwrap();
    }
    stand.speaks();
    let sent = stand.api.sent.lock().unwrap().clone();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].1.title.as_deref(), Some("12 notices"));
    assert!(sent[0].1.text.ends_with("- N9\n... and 2 more"));
}

#[test]
fn a_newer_word_takes_the_place_of_one_not_sent() {
    let stand = Stand::bound();
    is_quiet(&stand, true);
    stand
        .bot
        .tell(Some("comments"), &notice("1 comment"))
        .unwrap();
    stand
        .bot
        .tell(Some("comments"), &notice("2 comments"))
        .unwrap();
    is_quiet(&stand, false);
    stand.speaks();
    assert_eq!(said(&stand.api), ["2 comments"]);
    // Once it is told, the next is news.
    stand
        .bot
        .tell(Some("comments"), &notice("3 comments"))
        .unwrap();
    stand.speaks();
    assert_eq!(said(&stand.api), ["3 comments"]);
}

#[test]
fn a_notice_put_off_comes_again_in_an_hour() {
    let stand = Stand::bound();
    stand.bot.tell(Some("one"), &notice("One")).unwrap();
    stand.speaks();
    let first = std::mem::take(&mut *stand.api.sent.lock().unwrap())[0]
        .1
        .clone();
    let later = data(&first, "In an hour");
    assert_eq!(stand.presses(OWNER, &later), Some(None));
    // Given twice - a crash before it was marked - it is put off once.
    assert!(stand.presses(OWNER, &later).unwrap().is_some());
    stand.speaks();
    let left = stand.api.edited.lock().unwrap()[0].1.clone();
    assert_eq!(left.text, "More of it\n\nI will remind you at 10:00");
    assert_eq!(left.buttons.concat().len(), 1, "the page still opens");

    stand.desk.passes(60 * 60 - 1);
    stand.speaks();
    assert_eq!(said(&stand.api), Vec::<String>::new());
    // It was promised for that hour, quiet or not.
    is_quiet(&stand, true);
    stand.desk.passes(1);
    stand.speaks();
    let again = std::mem::take(&mut *stand.api.sent.lock().unwrap());
    assert_eq!(again.len(), 1);
    assert_eq!(again[0].1.text, "More of it");
    let later = data(&again[0].1, "In an hour");

    // Put off again, and dealt with in the hour: there is nothing to say.
    stand.presses(OWNER, &later);
    stand.desk.past.lock().unwrap().push(json!("One"));
    stand.desk.passes(60 * 60);
    stand.speaks();
    assert_eq!(said(&stand.api), Vec::<String>::new());
}

#[test]
fn only_the_owners_press_does_anything() {
    let stand = Stand::bound();
    stand.bot.tell(None, &notice("One")).unwrap();
    stand.speaks();
    let first = stand.api.sent.lock().unwrap()[0].1.clone();
    let later = data(&first, "In an hour");
    assert_eq!(stand.presses(OWNER + 1, &later), None);
    assert_eq!(stand.api.edited.lock().unwrap().len(), 0);
    let (row, _) = later.split_once(':').unwrap();
    for nothing in ["", ":", "x:!later", "999:!later", &format!("{row}:accept")] {
        assert!(
            stand.presses(OWNER, nothing).unwrap().is_some(),
            "{nothing}"
        );
    }
}

#[test]
fn a_refused_link_does_not_cost_the_message() {
    let stand = Stand::bound();
    let refused = || Fault::Refused {
        code: 400,
        said: "Bad Request: inline keyboard button URL is invalid".into(),
    };
    stand.api.fail([refused()]);
    stand.bot.tell(None, &notice("One")).unwrap();
    stand.speaks();
    let sent = std::mem::take(&mut *stand.api.sent.lock().unwrap());
    assert_eq!(sent[0].1.buttons.concat().len(), 1);

    // Refused without a link too, it is kept with the reason and said to the
    // log, and does not stand in the way of the next.
    stand.api.fail([refused(), refused()]);
    stand.bot.tell(None, &notice("Two")).unwrap();
    stand.bot.tell(None, &notice("Three")).unwrap();
    stand.speaks();
    assert_eq!(said(&stand.api), ["Three"]);
    let kept: String = stand
        .store
        .conn()
        .query_row(
            "SELECT refused FROM message WHERE refused IS NOT NULL",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert!(kept.contains("URL is invalid"));
    assert_eq!(
        stand
            .desk
            .log
            .lock()
            .unwrap()
            .iter()
            .filter(|line| line.contains("refused"))
            .count(),
        3
    );
}

/// While it was on its way the message was to read otherwise: the chat is made
/// to read that.
#[test]
fn a_change_made_while_it_was_sent_is_not_lost() {
    let stand = Stand::bound();
    stand.bot.tell(None, &notice("One")).unwrap();
    let now = crate::fake::NOW;
    let on_its_way = stand.store.next_out(now, false).unwrap().unwrap();
    stand
        .store
        .rewrite(on_its_way.id, &notice("Other"))
        .unwrap();
    stand.store.is_said(&on_its_way, 77).unwrap();
    stand.speaks();
    let edited = stand.api.edited.lock().unwrap().clone();
    assert_eq!(edited.len(), 1);
    assert_eq!(
        (edited[0].0, edited[0].1.title.as_deref()),
        (77, Some("Other"))
    );
}

#[test]
fn a_person_who_stopped_the_bot_is_waited_for() {
    let stand = Stand::bound();
    stand.api.fail([Fault::Blocked]);
    stand.bot.tell(None, &notice("One")).unwrap();
    assert!(matches!(stand.speaks(), Next::Wait(_)));
    assert_eq!(stand.bot.standing(), Standing::Stopped);
    stand.desk.passes(10);
    stand.speaks();
    assert_eq!(said(&stand.api), ["One"]);
    assert_eq!(stand.bot.standing(), Standing::Working);
}

/// The farewell to an account that stopped the bot must not hold up the
/// account it answers now.
#[test]
fn whoever_was_bound_before_holds_nobody_up() {
    let stand = Stand::bound();
    stand.bot.tell(None, &notice("For the first")).unwrap();
    let code = stand.door.open(crate::fake::NOW).unwrap();
    stand.api.fail([Fault::Blocked]);
    stand.writes(OWNER + 1, &code.digits);
    let answers = stand.api.said();
    assert_eq!(answers.len(), 2);
    assert!(answers.iter().all(|(chat, _)| *chat == OWNER + 1));
}

#[test]
fn a_dead_token_sends_nothing_and_loses_nothing() {
    let stand = Stand::bound();
    stand.api.fail([Fault::Unauthorised]);
    stand.bot.tell(None, &notice("One")).unwrap();
    assert_eq!(stand.speaks(), Next::Stop);
    assert_eq!(stand.bot.standing(), Standing::TokenRefused);
    assert_eq!(waits(&stand), 1);
}

#[test]
fn what_waits_can_be_let_out() {
    let stand = Stand::bound();
    is_quiet(&stand, true);
    stand.bot.tell(None, &notice("One")).unwrap();
    stand.speaks();
    stand.bot.send_waiting().unwrap();
    stand.speaks();
    assert_eq!(said(&stand.api), ["One"]);

    stand.api.fail([Fault::Unreachable("no network")]);
    for name in ["Two", "Three"] {
        stand.bot.tell(None, &notice(name)).unwrap();
    }
    stand.bot.send_waiting().unwrap();
    assert!(matches!(stand.speaks(), Next::Wait(_)));
    // Asked for again, it is tried again at once.
    stand.bot.send_waiting().unwrap();
    stand.speaks();
    assert_eq!(said(&stand.api), ["2 notices"]);
}

#[test]
fn buttons_stand_in_rows_a_phone_can_show() {
    let stand = Stand::bound();
    let card = Card::text("x")
        .button("Reply", "reply")
        .link("Open the page", Some("https://example.com"))
        .button("Another of them", "other");
    stand.bot.answer(&card).unwrap();
    stand.speaks();
    let sent = stand.api.sent.lock().unwrap()[0].1.clone();
    let rows: Vec<usize> = sent.buttons.iter().map(Vec::len).collect();
    assert_eq!(rows, [2, 1]);
}

/// A mistake behind a button ends that press, not the bot.
#[test]
fn a_press_that_stumbles_is_given_again() {
    let stand = Stand::bound();
    is_quiet(&stand, true);
    for name in ["One", "Two"] {
        stand.bot.tell(None, &notice(name)).unwrap();
    }
    stand.speaks();
    is_quiet(&stand, false);
    stand.speaks();
    let digest = stand.api.sent.lock().unwrap()[0].1.clone();
    let stumbles = |yes| {
        stand
            .desk
            .stumbles
            .store(yes, std::sync::atomic::Ordering::SeqCst);
    };
    stumbles(true);
    stand.api.happens(
        5,
        Some(crate::api::Heard::Press(crate::api::Press {
            id: "press".into(),
            from: crate::fake::account(OWNER),
            chat: OWNER,
            private: true,
            message: 1,
            data: data(&digest, "Show one by one"),
        })),
    );
    assert!(matches!(
        stand.bot.read(Duration::ZERO),
        Err(crate::Error::Panicked)
    ));
    stumbles(false);
    stand.bot.read(Duration::ZERO).unwrap();
    stand.api.sent.lock().unwrap().clear();
    stand.speaks();
    assert_eq!(said(&stand.api), ["One", "Two"]);
}

#[test]
fn a_thing_is_told_again_only_when_something_came_to_it() {
    let stand = Stand::bound();
    let tell = |things: &[Mark<'_>], name: &str| {
        let told = stand.bot.tell_new(things, &notice(name)).unwrap();
        stand.speaks();
        told
    };
    assert!(tell(&[("all", "2"), ("a", "1"), ("b", "2")], "Two at once"));
    assert!(!tell(&[("all", "2")], "The same"));
    assert!(!tell(&[("a", "1")], "One of them"));
    assert!(tell(&[("a", "3")], "A newer one"));
    assert!(!tell(&[("a", "2")], "An older one"));
    assert_eq!(said(&stand.api), ["Two at once", "A newer one"]);
    assert!(stand.bot.is_told(("b", "2")).unwrap());
    assert!(!stand.bot.is_told(("b", "3")).unwrap());
}

#[test]
fn an_unbound_bot_says_nothing_more_and_forgets_what_waited() {
    let stand = Stand::bound();
    is_quiet(&stand, true);
    stand.bot.tell(None, &notice("One")).unwrap();
    stand.door.open(crate::fake::NOW).unwrap();
    stand.bot.unbind().unwrap();
    is_quiet(&stand, false);
    stand.speaks();
    assert_eq!(said(&stand.api), Vec::<String>::new());
    assert!(!stand.bot.try_out().unwrap());
    assert!(!stand.door.is_open(crate::fake::NOW));
}

#[test]
fn a_button_of_the_desks_own_changes_the_message_it_is_under() {
    let stand = Stand::bound();
    let card = Card::titled("A version was proposed", "Night Ferry")
        .button("Accept", "accept")
        .button("Ask", "ask")
        .later(Language::English);
    stand.bot.tell(None, &card).unwrap();
    stand.speaks();
    let first = stand.api.sent.lock().unwrap()[0].1.clone();
    assert_eq!(
        stand.presses(OWNER, &data(&first, "Ask")),
        Some(Some("Not today".into()))
    );
    stand.speaks();
    assert!(stand.api.edited.lock().unwrap().is_empty());

    let accept = data(&first, "Accept");
    assert_eq!(stand.presses(OWNER, &accept), Some(None));
    stand.speaks();
    let edited = stand.api.edited.lock().unwrap()[0].1.clone();
    assert_eq!(edited.text, "Night Ferry\n\nAccepted.");
    data(&edited, "Undo");
    // A second tap on the button that is gone does not accept twice.
    assert!(stand.presses(OWNER, &accept).unwrap().is_some());
    assert_eq!(*stand.desk.pressed.lock().unwrap(), ["ask", "accept"]);
}

#[test]
fn what_the_desk_cannot_do_now_is_asked_again() {
    let stand = Stand::bound();
    stand
        .bot
        .answer(&Card::text("x").button("Accept", "busy"))
        .unwrap();
    stand.speaks();
    let first = stand.api.sent.lock().unwrap()[0].1.clone();
    stand.api.happens(
        5,
        Some(crate::api::Heard::Press(crate::api::Press {
            id: "press".into(),
            from: crate::fake::account(OWNER),
            chat: OWNER,
            private: true,
            message: 1,
            data: data(&first, "Accept"),
        })),
    );
    for _ in 0..5 {
        assert!(stand.bot.read(Duration::ZERO).is_err());
    }
    stand.bot.read(Duration::ZERO).unwrap();
    assert_eq!(stand.desk.pressed.lock().unwrap().len(), 5);
}
