# 0194 - Two versions are compared by an action of their own

Date: 2026-12-25
Status: Accepted

Extends 0021.

## Context

The Versions tab sets two versions side by side and marks the lines that
differ. What it cannot say is which of the two is better where, and that is the
question a writer with two drafts has. `critique` reads `{previous_version}`
beside the text, but as a footnote to a judgement of one: it says what the
change lost, never what to take from which.

A profile's action is written with placeholders and is about something: a work,
a scene, selected lines. None of those is a pair.

## Decision

- A new scope, `compare`: an action about two versions of one role. It reads
  them as `{version:a}`, the one open, and `{version:b}`, the one it is held
  against. It must read both, and they are filled for it alone - an action
  about a work has `{body}` and `{previous_version}`.
- With no second version named, it is the one the first follows, by the rule
  the tab and `{previous_version}` already use. So an agent, or a batch over
  many works, can start it with a work alone.
- Each version is given under its number, its name and whether it is the
  current one. The letters are the template's; the answer calls the versions
  what the list calls them.
- The two must be of one role. A lyric held against a style prompt differs in
  every line.
- The answer is prose or a version kept in a role - for Studio, a critique,
  bound to the version that was open.
- Every profile that ships a `critique` ships a `compare`. It may not write new
  lines: it ends in a table of what to take from which, and putting that
  together is the writer's.

## Consequences

- An agent reads the skill through `guide` and as a prompt, with an `against`
  argument beside `version`.
- A profile written with the scope does not save in an older kilna: the scope
  is refused by name there.
