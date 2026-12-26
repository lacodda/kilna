use std::sync::mpsc::channel;
use std::time::Instant;

use super::*;
use crate::desk::Card;
use crate::fake::{OWNER, Stand};

/// Look until it is so, though not for ever.
fn until(what: &str, is_so: impl Fn() -> bool) {
    let began = Instant::now();
    while !is_so() {
        assert!(began.elapsed() < Duration::from_secs(20), "{what}");
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn it_listens_and_speaks_until_it_is_stopped() {
    let Stand {
        api, store, bot, ..
    } = Stand::bound();
    // A question is held open, as Telegram holds it.
    let (asked, is_asked) = channel();
    *api.held.lock().unwrap() = Some(asked);
    let running = Running::start(bot).unwrap();
    is_asked.recv_timeout(Duration::from_secs(20)).unwrap();
    assert_eq!(store.username().unwrap().as_deref(), Some("made_up_bot"));

    // Said while the question is open, without waiting for its end.
    running.bot().tell(None, &Card::text("hello")).unwrap();
    until("it is said", || !api.sent.lock().unwrap().is_empty());
    assert_eq!(api.said(), [(OWNER, "hello".to_owned())]);

    let began = Instant::now();
    assert!(running.stop(Duration::from_secs(5)));
    assert!(
        began.elapsed() < Duration::from_secs(2),
        "it is not waited for"
    );

    // What the question brings after that is not acted on, nor confirmed.
    api.happens(5, None);
    api.held.lock().unwrap().take();
    thread::sleep(Duration::from_millis(50));
    assert_eq!(store.offset(crate::fake::NOW).unwrap(), None);
    running.bot().tell(None, &Card::text("too late")).unwrap();
    thread::sleep(Duration::from_millis(50));
    assert!(api.sent.lock().unwrap().is_empty());
}

#[test]
fn a_refused_token_ends_the_questions() {
    let Stand { api, bot, .. } = Stand::bound();
    api.fail_reading(crate::api::Fault::Unauthorised);
    let running = Running::start(bot).unwrap();
    until("it is seen", || {
        running.bot().standing() == crate::health::Standing::TokenRefused
    });
    thread::sleep(Duration::from_millis(100));
    assert_eq!(api.offsets.lock().unwrap().len(), 1);
}
