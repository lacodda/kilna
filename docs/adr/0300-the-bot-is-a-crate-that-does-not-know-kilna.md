# 0300 - The bot is a crate that does not know kilna

Date: 2026-12-26
Status: Accepted

## Context

kilna 2 reaches a person on the phone through a Telegram bot of their own, and
takes a word from them while they are away from the desk. It works while kilna
runs, behind the tray too. Later the same bot may stand on a server at home,
where there is no window and no space. Whoever holds its token is the bot, and
anybody at all can find a bot and write to it.

## Decision

1. The bot is a crate, `src-tauri/crates/bot`, a member of the workspace whose
   root stays `src-tauri/Cargo.toml`. It names neither `kilna` nor `tauri`, so
   that it can be carried elsewhere is held by the compiler and not by a rule.
2. What it needs of kilna it asks through one trait, `Desk`. The bot decides
   when something is said, to whom and how often; the desk knows what there is
   to say.
3. The Bot API is a trait as well. What the bot does is tested without a
   network, and the client against a made-up server on this machine.
4. Updates are asked for by long polling. A webhook would need an address the
   world can reach, which a desktop does not have.
5. A failure is told by what is to be done about it: another token, another
   reader, a pause of so many seconds, no network, or one call that will never
   go through.
6. The token cannot be printed: its type has no text form. It is part of every
   address, so no error of the HTTP client is passed on - each is told over in
   words of the bot's own.
7. One account is answered, in a chat with the bot alone. It is bound by six
   digits kilna shows on its own screen: good for ten minutes, for one use and
   for five tries, compared in constant time, and kept in memory only.
8. Anybody else gets no answer, not even that there is nobody. Only while a
   code is out does the bot answer `/start` and a code, whoever they come from.
9. Everything the bot says by itself is in one module, `words`, in English and
   Russian.

## Considered

- *A module of kilna with a rule not to reach into the rest*: the first
  convenient `use crate::` ends it.
- *A program of its own beside kilna*: two processes over the same spaces, and
  something more to install, start and update.
- *A client library for the Bot API*: seven calls are used, and each library
  brings a runtime and puts the token into its errors.
- *Binding by the name of the account*: it can be changed and taken by another.

## Consequences

- CI checks and tests the workspace, not one package. The number of kilna is
  the root package's; the crate has its own, and it is never released.
- Two kilnas with one token take messages from each other. Telegram says so to
  one of them, and it stops asking until it is let.
- `ureq` writes whole addresses to the `log` crate at the level *trace*. kilna
  installs no logger; one that is ever added must leave `ureq` out.
