# 0208 - The links of a proposal are answered one by one

Date: 2026-12-26
Status: Accepted

## Context

A proposal is answered once: kept, whole or by the boxes left ticked, or turned
down. An answer about meanings (ADR 0207) proposes links between entries of the
register and works, and those are not read that way. The person reads a line,
knows whether it says the same thing, and has an answer to that one before
looking at the next. With boxes every link starts as a yes nobody has given, and
the answer to the first waits for the last.

An entry and its works were also one item: to refuse one work of three meant
refusing the entry.

## Decision

**In a proposal of links alone each link is a yes or a no of its own, kept at
once.** A link has a key, `word:0:work:1`, beside the key of its whole word.

- **What was said stands on the message** (`links`: the entry it was linked to, or
  null for a no) and the proposal goes on waiting. The last link answered answers
  it: kept when any link was, turned down when none was.
- **The button under them keeps the rest**, and so does everything else that keeps
  a proposal whole - the bell, *apply all* in a chat: what was turned down is not
  brought back by it.
- **Turning the proposal down after some were linked** leaves it kept in part. The
  links are there, and "turned down" would not be true.
- **A link leaves the entry as it is.** An entry the register does not have yet is
  made with its first link.
- A package that also changes an entry, keeps a phrase or says how a word is sung
  is read word by word with boxes, as before.

## Consequences

- An outcome may name links in `chosen`. Whoever reads it finds the word by the
  part of the key before `:work:`.
- Taking a link back by the undo leaves its row saying that it was linked, as a
  proposal kept and taken back does.
- Studio has the skill the properties of ADR 0205 were waiting for: *File it
  away*. A package of nothing but properties says so instead of calling itself a
  package.
