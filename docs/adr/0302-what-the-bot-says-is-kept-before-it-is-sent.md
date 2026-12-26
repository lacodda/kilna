# 0302 - What the bot says is kept before it is sent

Date: 2026-12-26
Status: Accepted

## Context

A notice is worth sending because the person is away, which is just when nobody
sees that it did not arrive. A laptop sleeps, a network goes, Telegram asks for
a pause, a person sleeps. And a message lives on after it was sent: it has
buttons, and what they do changes how it should read.

## Decision

1. A message is a row in `telegram.db` that says how it should read. One thread
   makes the chat read that way: what is not there is sent, what reads
   otherwise is edited. There is no second way to say anything.
2. In order, one at a time, no faster than Telegram takes them. No network
   stops the whole queue, with a pause that doubles up to five minutes; a pause
   Telegram asks for is kept to the second. One message that is refused for good
   is marked with the reason and logged, and does not stand in the way of the
   rest. An address Telegram does not like costs the button, not the message.
3. Nothing unasked is said in the quiet hours of kilna. Answers, reminders the
   person set themselves and new words in an old message go at any hour.
4. What the quiet hours held comes after them as one message with "Show one by
   one"; so do more than three notices at once, whatever kept them. One is said
   as it is.
5. What waited is asked about before it is said. A comment answered meanwhile,
   a proposal settled at the desk are not told of.
6. Of the same thing only the newest word waits.
7. "In an hour" leaves the message where it is, says when it comes again, and
   writes the reminder down in the same transaction.
8. A button carries the number of its row and its own key. It does something
   only while the row still has it: a press from before a change, or a second
   one, is told that it does nothing any more.
9. Stopping closes a gate. A question held open is left alone, and what it
   brings is neither acted on nor confirmed; only what is being acted on at that
   moment is waited for, two seconds at most.

## Considered

- *Sending at once and keeping what failed*: two ways out, and what is lost is
  what fell between them.
- *A digest whenever two notices meet*: it hides the buttons one would press.
- *Holding reminders in the quiet hours as well*: the hour was chosen by the
  person, and the bot has said it.

## Consequences

- A message whose answer was lost on the way is sent again: at least once, not
  at most once.
- What was said is remembered for two months. A button older than that does
  nothing.
- A message sent is not taken back when its matter is settled at the desk; its
  buttons ask again before they act.
