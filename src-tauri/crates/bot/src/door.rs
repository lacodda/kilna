//! The one-time code an account is bound by (ADR 0300).
//!
//! Anybody can find a bot and write to it. Who it belongs to is settled by six
//! digits kilna shows on its own screen: whoever sends them has seen it. They
//! live for ten minutes, for one use and for a few tries, in memory alone - a
//! code outlives neither kilna nor its use.

use std::sync::{Mutex, MutexGuard, PoisonError};

use subtle::ConstantTimeEq;

use crate::error::{Error, Result};

/// How long a code is good for, in seconds.
pub const GOOD_FOR: i64 = 10 * 60;

/// How many wrong codes end it, whoever they came from: five guesses at a
/// million are no guess at all.
const TRIES: u8 = 5;

const DIGITS: usize = 6;

/// A code as kilna shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub digits: String,
    /// Until when it is good, in seconds since 1970.
    pub until: i64,
}

struct Code {
    digits: [u8; DIGITS],
    made: i64,
    left: u8,
}

impl Code {
    /// Good now. A clock set back past its making ends it too, rather than
    /// giving it longer.
    fn is_good(&self, now: i64) -> bool {
        self.made <= now && now < self.made + GOOD_FOR
    }
}

/// What came of something sent by an account the bot is not bound to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Knock {
    /// No code is out, or what was sent is none: nothing is answered.
    Nothing,
    /// The code. It is spent.
    Right,
    /// Another one; so many tries are left.
    Wrong { left: u8 },
    /// Another one, and it was the last try: the code is good no more.
    Spent,
}

/// The way in: at most one code at a time.
#[derive(Default)]
pub struct Door(Mutex<Option<Code>>);

impl Door {
    fn code(&self) -> MutexGuard<'_, Option<Code>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Make a code, in the place of the one before it.
    pub fn open(&self, now: i64) -> Result<Shown> {
        let digits = draw()?;
        *self.code() = Some(Code {
            digits,
            made: now,
            left: TRIES,
        });
        Ok(shown(&digits, now))
    }

    /// The code is good no more.
    pub fn shut(&self) {
        *self.code() = None;
    }

    /// The code that is good now, for kilna's own screen.
    pub fn shown(&self, now: i64) -> Option<Shown> {
        let code = self.code();
        let code = code.as_ref().filter(|code| code.is_good(now))?;
        Some(shown(&code.digits, code.made))
    }

    /// Whether somebody may be told how to come in at all.
    pub fn is_open(&self, now: i64) -> bool {
        self.code().as_ref().is_some_and(|code| code.is_good(now))
    }

    /// Hold what somebody sent against the code.
    pub fn knock(&self, said: &str, now: i64) -> Knock {
        let mut kept = self.code();
        if kept.as_ref().is_some_and(|code| !code.is_good(now)) {
            *kept = None;
        }
        let (Some(code), Some(tried)) = (kept.as_mut(), digits_of(said)) else {
            return Knock::Nothing;
        };
        if bool::from(code.digits.ct_eq(&tried)) {
            *kept = None;
            return Knock::Right;
        }
        code.left -= 1;
        match code.left {
            0 => {
                *kept = None;
                Knock::Spent
            }
            left => Knock::Wrong { left },
        }
    }
}

fn shown(digits: &[u8; DIGITS], made: i64) -> Shown {
    Shown {
        digits: digits.iter().map(|digit| char::from(*digit)).collect(),
        until: made + GOOD_FOR,
    }
}

/// Six digits, each code as likely as any other.
fn draw() -> Result<[u8; DIGITS]> {
    const CODES: u32 = 1_000_000;
    // Above the last whole million the low codes would come up more often.
    const EVEN: u32 = u32::MAX - u32::MAX % CODES;
    let mut drawn = loop {
        let mut bytes = [0; 4];
        getrandom::fill(&mut bytes).map_err(|_| Error::NoRandomness)?;
        let number = u32::from_le_bytes(bytes);
        if number < EVEN {
            break number % CODES;
        }
    };
    let mut digits = [b'0'; DIGITS];
    for digit in digits.iter_mut().rev() {
        *digit += (drawn % 10) as u8;
        drawn /= 10;
    }
    Ok(digits)
}

/// Six digits as a person types them: `482915`, `482 915`, `482-915`.
fn digits_of(said: &str) -> Option<[u8; DIGITS]> {
    let mut found = [0; DIGITS];
    let mut count = 0;
    for one in said.trim().chars() {
        if one.is_ascii_digit() {
            *found.get_mut(count)? = one as u8;
            count += 1;
        } else if !(one.is_whitespace() || one == '-') {
            return None;
        }
    }
    (count == DIGITS).then_some(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_798_000_000;

    /// A code that is not the one shown.
    fn other(shown: &Shown) -> String {
        let last = if shown.digits.ends_with('0') {
            '1'
        } else {
            '0'
        };
        format!("{}{last}", &shown.digits[..5])
    }

    #[test]
    fn the_code_shown_opens_once() {
        let door = Door::default();
        let shown = door.open(NOW).unwrap();
        assert_eq!(shown.digits.len(), 6);
        assert_eq!(door.shown(NOW), Some(shown.clone()));
        let typed = format!(" {} {} ", &shown.digits[..3], &shown.digits[3..]);
        assert_eq!(door.knock(&typed, NOW), Knock::Right);
        assert_eq!(door.knock(&shown.digits, NOW), Knock::Nothing);
        assert_eq!(door.shown(NOW), None);
    }

    #[test]
    fn a_code_is_good_for_ten_minutes() {
        let door = Door::default();
        let shown = door.open(NOW).unwrap();
        assert_eq!(shown.until, NOW + 600);
        assert!(door.is_open(NOW + 599));
        assert!(!door.is_open(NOW + 600));
        assert!(
            !door.is_open(NOW - 1),
            "a clock set back gives it no longer"
        );
        assert_eq!(door.knock(&shown.digits, NOW + 600), Knock::Nothing);
        assert_eq!(
            door.knock(&shown.digits, NOW + 1),
            Knock::Nothing,
            "found too old, it is gone"
        );
    }

    #[test]
    fn wrong_codes_end_it() {
        let door = Door::default();
        let shown = door.open(NOW).unwrap();
        let wrong = other(&shown);
        for left in [4, 3, 2, 1] {
            assert_eq!(door.knock(&wrong, NOW), Knock::Wrong { left });
        }
        assert_eq!(door.knock(&wrong, NOW), Knock::Spent);
        assert_eq!(door.knock(&shown.digits, NOW), Knock::Nothing);
    }

    #[test]
    fn what_is_no_code_is_no_try() {
        let door = Door::default();
        let shown = door.open(NOW).unwrap();
        for said in ["", "/start", "48291", "4829150", "482 91a", "hello"] {
            assert_eq!(door.knock(said, NOW), Knock::Nothing, "{said}");
        }
        assert_eq!(door.knock(&other(&shown), NOW), Knock::Wrong { left: 4 });
        door.shut();
        assert_eq!(door.knock(&shown.digits, NOW), Knock::Nothing);
    }

    #[test]
    fn a_new_code_takes_the_place_of_the_old() {
        let door = Door::default();
        let first = door.open(NOW).unwrap();
        let second = loop {
            let drawn = door.open(NOW).unwrap();
            if drawn != first {
                break drawn;
            }
        };
        assert_eq!(door.knock(&first.digits, NOW), Knock::Wrong { left: 4 });
        assert_eq!(door.knock(&second.digits, NOW), Knock::Right);
    }

    /// Every digit in every place, and none of them favoured. Four hundred of
    /// each would be even; the bounds are seven deviations away.
    #[test]
    fn the_digits_are_drawn_evenly() {
        let mut seen = [[0_u32; 10]; DIGITS];
        for _ in 0..4000 {
            for (place, digit) in draw().unwrap().into_iter().enumerate() {
                seen[place][usize::from(digit - b'0')] += 1;
            }
        }
        for count in seen.into_iter().flatten() {
            assert!((250..=550).contains(&count), "{seen:?}");
        }
    }
}
