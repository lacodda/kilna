# 0163 — A stage is a minor after 1.0

Date: 2026-12-22
Status: Accepted

## Context

kilna went 268 minor versions without a first number. The plan tied 1.0 to a
public announcement, signed builds and a frozen format, and each of those kept
moving away while the program was in use every day. A `0.x` said "do not rely
on this" of something its author relied on.

## Decision

**1.0.0 is a number, given when the known defects are closed** - no
announcement goes with it, and no freeze.

**A stage of the plan is a minor**, as before. A fix with nothing beside it is
a patch.

**Until the announcement, a change that breaks a shape and migrates itself is
a minor too.** Nobody outside depends on the format yet, and a major for every
column moved would say nothing. A major is for what kilna cannot carry forward
by itself.

**The format is frozen on the day kilna is announced**: from then on the
columns, the keys of the profile document and the fields of an export change
by addition only, until the next major. The reference page of versions says
which of the two is in force.

## Consequences

- The site and the README stop calling kilna early. What is not promised yet
  is said on one page (`reference/versions`), as a fact about the format
  rather than a mood about the program.
- Signing, macOS and Linux checked by hand, and the freeze are a stage of
  their own, which is a state to reach and not a date.
