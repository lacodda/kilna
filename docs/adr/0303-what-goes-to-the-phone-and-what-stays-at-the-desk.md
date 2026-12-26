# 0303 - What goes to the phone, and what stays at the desk

Date: 2026-12-26
Status: Accepted

## Context

The bot ([0300](0300-the-bot-is-a-crate-that-does-not-know-kilna.md)) needs a
token, something to say and a language to say it in. kilna has a bell that holds
everything that asks to be looked at (ADR 0168), quiet hours, and spaces that
are not all open. The bell holds what stands; a phone is told what came.

## Decision

1. The token is in a file of its own, `telegram-token`, beside the application's
   database: not in a database, not in a setting the window reads back. The
   window puts it in and is never given it again.
2. The file names the folder it was written in, and is good there alone. A copy
   of kilna's data, made to try something out on, does not bring up a second bot
   that takes the first one's messages. A portable kilna is carried about whole,
   and its token with it.
3. A notice is told once, as of the moment something last came to it. What
   stood before the phone was bound is not told, nor what was looked at in the
   bell.
4. While the window is in front, something new is left to it for five minutes.
   What nobody has looked at by then is told: a window in front may stand in an
   empty room.
5. Comments are told one by one, with their words and their page. More than ten
   new ones of a space at once are a number: the first reading of a channel
   brings years of them.
6. What goes to the phone is chosen apart from what the bell shows, by the same
   sources and one more, a release that went out. Until the person chooses, what
   waits for them or went wrong goes, and what is only good to know does not.
   Only a choice of their own is written, so a source of a later version comes
   with its own answer.
7. A message is said in the language of the window, from the same sentences of
   the locales. kilna composes them itself: the window may not be there.
8. The bot stops first when kilna ends, before the space is let go.

## Considered

- *The token in the application's database*: it is copied before every alpha and
  goes with every copy of the data.
- *Telling the phone only while the window is hidden or minimised*: a machine
  left with kilna in front would never tell anything.
- *A link that opens the thing in kilna*: Telegram takes `http`, `https` and
  `tg` addresses for a button, and refuses the whole message for any other. The
  button "Open in kilna" of the mockup cannot be made with a `kilna://` link.

## Consequences

- A sentence of the bell with a count has to have every plural form in the
  locales as a key of its own: the backend picks it by itself.
- Moving kilna's data to another folder asks for the token again.
- A build for trying things out reads `KILNA_TELEGRAM_API` for the address of a
  made-up Telegram. A released one does not.
