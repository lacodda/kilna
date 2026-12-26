use std::time::Duration;

use super::*;
use crate::api::Fault;
use crate::fake::{NOW, OWNER, Stand, message};

const STRANGER: i64 = 42;

/// The texts said since the last look, one after another.
fn said(stand: &Stand) -> Vec<String> {
    stand.api.said().into_iter().map(|(_, text)| text).collect()
}

#[test]
fn an_account_is_bound_by_the_code_kilna_shows() {
    let stand = Stand::new();
    let code = stand.door.open(NOW).unwrap();
    stand.writes(OWNER, "/start");
    assert!(said(&stand)[0].contains("six-digit code"));

    let typed = format!("{} {}", &code.digits[..3], &code.digits[3..]);
    stand.writes(OWNER, &typed);
    let answers = stand.api.said();
    assert_eq!(answers.len(), 2);
    assert_eq!(answers[0], (OWNER, "Bound. I answer only you.".to_owned()));
    assert!(answers[1].1.contains("24 hours"), "said when it is bound");
    let bound = stand.store.binding().unwrap().unwrap();
    assert_eq!((bound.account, bound.chat), (OWNER, OWNER));
    assert_eq!(bound.name, "@made_up_41");
}

/// Whoever finds the bot learns nothing of it: not that it is bound, nor that
/// there is anybody to bind it.
#[test]
fn a_stranger_gets_no_answer() {
    let unbound = Stand::new();
    let bound = Stand::bound();
    for stand in [&unbound, &bound] {
        for text in ["/start", "123456", "hello"] {
            stand.writes(STRANGER, text);
            assert_eq!(said(stand), Vec::<String>::new(), "{text}");
        }
    }
    // While a code is out, only what could be a way in is answered.
    bound.door.open(NOW).unwrap();
    bound.writes(STRANGER, "hello");
    assert_eq!(said(&bound), Vec::<String>::new());
    bound.writes(STRANGER, "/start");
    assert_eq!(said(&bound).len(), 1);
    assert_eq!(bound.store.binding().unwrap().unwrap().account, OWNER);
}

#[test]
fn guessing_ends_the_code() {
    let stand = Stand::new();
    let code = stand.door.open(NOW).unwrap();
    let wrong = if code.digits == "000000" {
        "000001"
    } else {
        "000000"
    };
    for _ in 0..4 {
        stand.writes(STRANGER, wrong);
    }
    assert!(said(&stand)[3].contains("1 try is left"));
    stand.writes(STRANGER, wrong);
    assert!(said(&stand)[0].contains("good no more"));
    stand.writes(STRANGER, &code.digits);
    assert_eq!(said(&stand), Vec::<String>::new());
    assert_eq!(stand.store.binding().unwrap(), None);
}

#[test]
fn an_old_code_binds_nobody() {
    let stand = Stand::new();
    let code = stand.door.open(NOW).unwrap();
    stand.desk.passes(10 * 60);
    stand.writes(OWNER, &code.digits);
    assert_eq!(said(&stand), Vec::<String>::new());
    assert_eq!(stand.store.binding().unwrap(), None);
}

#[test]
fn binding_another_account_ends_the_first() {
    let stand = Stand::bound();
    let code = stand.door.open(NOW).unwrap();
    stand.writes(STRANGER, &code.digits);
    let answers = stand.api.said();
    assert_eq!(
        answers[0],
        (OWNER, "This bot answers another account now.".to_owned())
    );
    assert_eq!(answers[1].0, STRANGER);
    assert_eq!(stand.store.binding().unwrap().unwrap().account, STRANGER);
}

#[test]
fn a_code_sent_in_a_group_is_not_heard() {
    let stand = Stand::new();
    let code = stand.door.open(NOW).unwrap();
    let mut shouted = message(OWNER, &code.digits);
    shouted.private = false;
    shouted.chat = -100;
    stand.sends(shouted);
    assert_eq!(said(&stand), Vec::<String>::new());
    assert_eq!(stand.store.binding().unwrap(), None);
}

/// Telegram is told of what was heard only by the next question, so what was
/// acted on before a crash is given again.
#[test]
fn what_is_given_twice_is_acted_on_once() {
    let stand = Stand::new();
    stand.door.open(NOW).unwrap();
    let start = Some(Heard::Message(message(OWNER, "/start")));
    stand.api.happens(5, start.clone());
    stand.bot.read(Duration::ZERO).unwrap();
    stand.speaks();
    assert_eq!(said(&stand).len(), 1);

    let after = Stand::over(std::sync::Arc::clone(&stand.store));
    after.door.open(NOW).unwrap();
    after.api.happens(5, start);
    // The number to go on from was lost with the crash.
    after
        .store
        .conn()
        .execute("UPDATE bot SET next_update = NULL", [])
        .unwrap();
    assert_eq!(after.bot.read(Duration::ZERO).unwrap(), 1);
    after.speaks();
    assert_eq!(said(&after), Vec::<String>::new());
    assert_eq!(after.store.offset(NOW).unwrap(), Some(6));
}

#[test]
fn what_could_not_be_done_is_given_again() {
    let stand = Stand::new();
    stand.door.open(NOW).unwrap();
    // The file takes nothing for a while.
    let step = |sql: &str| stand.store.conn().execute_batch(sql).unwrap();
    step("ALTER TABLE message RENAME TO gone");
    stand
        .api
        .happens(5, Some(Heard::Message(message(OWNER, "/start"))));
    stand.api.happens(6, None);
    assert!(stand.bot.read(Duration::ZERO).is_err());
    assert_eq!(stand.store.offset(NOW).unwrap(), None);
    step("ALTER TABLE gone RENAME TO message");
    stand.bot.read(Duration::ZERO).unwrap();
    stand.speaks();
    assert_eq!(said(&stand).len(), 1);
    assert_eq!(
        stand.store.offset(NOW).unwrap(),
        Some(7),
        "a kind it does not know is heard as well"
    );
}

/// A mistake in what is done with one message must not end the bot, nor hold
/// up the messages after it for ever.
#[test]
fn what_ends_in_a_mistake_is_let_go_after_a_few_tries() {
    let stand = Stand::new();
    stand.door.open(NOW).unwrap();
    stand
        .api
        .happens(5, Some(Heard::Message(message(OWNER, "/start"))));
    stand
        .api
        .happens(6, Some(Heard::Message(message(OWNER, "/start"))));
    stand
        .store
        .conn()
        .execute_batch(
            "CREATE TRIGGER broken BEFORE INSERT ON message
             WHEN (SELECT count(*) FROM heard) = 1
             BEGIN SELECT RAISE(ABORT, 'broken'); END",
        )
        .unwrap();
    for _ in 0..5 {
        assert!(stand.bot.read(Duration::ZERO).is_err());
    }
    stand.bot.read(Duration::ZERO).unwrap();
    stand.speaks();
    assert_eq!(said(&stand).len(), 1, "the second is answered");
    assert!(
        stand
            .desk
            .log
            .lock()
            .unwrap()
            .iter()
            .any(|line| line.contains("let go"))
    );
}

#[test]
fn the_owner_is_told_again_what_the_bot_does() {
    let stand = Stand::bound();
    stand.writes(OWNER, "/start");
    assert_eq!(said(&stand)[0], "Bound. I answer only you.");
}

#[test]
fn a_token_that_stopped_working_is_seen() {
    let stand = Stand::bound();
    assert_eq!(stand.bot.standing(), Standing::Starting);
    stand.bot.read(Duration::ZERO).unwrap();
    assert_eq!(stand.bot.standing(), Standing::Working);
    stand.api.fail_reading(Fault::Unauthorised);
    assert!(stand.bot.read(Duration::ZERO).is_err());
    assert_eq!(stand.bot.standing(), Standing::TokenRefused);
}
