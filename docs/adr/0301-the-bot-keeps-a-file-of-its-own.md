# 0301 - The bot keeps a file of its own, and acts on a thing once

Date: 2026-12-26
Status: Accepted

## Context

The bot has to know after a restart whom it answers, what it has heard and what
it still has to say. kilna has databases already: one for each space, and one
for the application. Telegram, for its part, keeps what a bot has not heard for
a day at most, and gives it again until it is told that it was heard - which it
is told only by the next question.

## Decision

1. The bot has a file of its own, `telegram.db`, beside the application's, with
   its own numbered steps. The two lines of releases (ADR 0192) both change the
   application's schema, and cannot both claim its next number.
2. The file is of one bot. A token renewed is of the same bot and changes
   nothing; a token of another starts the file anew, for its chats and its
   numbers are its own.
3. What is heard is written down before it is acted on and marked done after,
   together with the number to go on from. Given again, it is passed over.
4. What fails is not marked, so Telegram gives it again, and everything after
   it in the same order. Begun five times and never finished, it is let go: one
   message must not hold up all the others for ever.
5. An offset older than a day is not given to Telegram. After a quiet week the
   numbers of updates begin anew at any place, and an old offset would have a
   message forgotten that nobody ever heard.

## Considered

- *Tables in the application's database*: the stable line numbers them.
- *Marking a thing done before it is acted on*: a crash in between loses it,
  and what a person sent from the street is worth more than a repeated answer.

## Consequences

- Between acting on a thing and marking it done there is still a moment. What
  kilna does with a message therefore has to be such that doing it twice does it
  once: it is handed the number of the update to know it by.
- The file is of this machine. It is not copied with a space, nor exported.
