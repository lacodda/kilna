//! The token of the bot, as BotFather gives it.
//!
//! Whoever has it is the bot. It is part of the address of every call, so it
//! must not come out through an address either: the type cannot be printed or
//! written out by accident, and what the client says of a failure is made here
//! rather than passed on ([`crate::http`]).

use std::fmt;

/// `123456789:AAE…`: the number of the bot, and its secret.
#[derive(Clone, PartialEq, Eq)]
pub struct Token(String);

/// The shortest secret taken for one. Telegram's have been 35 characters for
/// years, and it promises no length.
const LEAST: usize = 20;
const MOST: usize = 128;

impl Token {
    /// A token as it was pasted, with whatever stood around it; none when it
    /// is not one. Only what an address takes as it stands gets through.
    pub fn parse(pasted: &str) -> Option<Self> {
        let token = pasted.trim();
        let (bot, secret) = token.split_once(':')?;
        let number = !bot.is_empty() && bot.bytes().all(|b| b.is_ascii_digit());
        let safe = secret
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
        (number
            && safe
            && secret.len() >= LEAST
            && token.len() <= MOST
            && bot.parse::<i64>().is_ok())
        .then(|| Self(token.to_owned()))
    }

    /// The number of the bot, which is no secret: a token renewed is of the
    /// same bot, and one of another bot has another number.
    pub fn bot(&self) -> i64 {
        self.0
            .split_once(':')
            .and_then(|(bot, _)| bot.parse().ok())
            .unwrap_or_default()
    }

    /// The token itself, for the file it is kept in and the address it goes
    /// into. Nowhere else.
    pub fn expose(&self) -> &str {
        &self.0
    }

    /// `said` without the token, should it ever hold it.
    pub(crate) fn strike(&self, said: &str) -> String {
        let secret = self.0.split_once(':').map_or("", |(_, secret)| secret);
        said.replace(&self.0, "[token]").replace(secret, "[token]")
    }
}

impl fmt::Debug for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Token(..)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = "123456789:AAExample_made-up-secret-0123456789";

    #[test]
    fn a_token_is_a_number_and_a_secret() {
        let token = Token::parse(&format!("  {GOOD}\r\n")).unwrap();
        assert_eq!(token.expose(), GOOD);
        assert_eq!(token.bot(), 123_456_789);
        for bad in [
            "",
            "123456789",
            "123456789:short",
            ":AAExample_made-up-secret-0123456789",
            "bot:AAExample_made-up-secret-0123456789",
            // What an address would read as something else.
            "123456789:AAExample/../made-up-secret-0123456789",
            "123456789:AAExample made up secret 0123456789",
            "123456789:AAExample?made-up-secret-0123456789",
            "99999999999999999999999:AAExample_made-up-secret-0123456789",
        ] {
            assert!(Token::parse(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn a_token_is_not_printed() {
        let token = Token::parse(GOOD).unwrap();
        assert_eq!(format!("{token:?}"), "Token(..)");
        let struck = token.strike(&format!("POST /bot{GOOD}/getMe: secret-0123456789"));
        assert!(!struck.contains("AAExample"), "{struck}");
        assert!(struck.starts_with("POST /bot[token]/getMe"), "{struck}");
    }
}
