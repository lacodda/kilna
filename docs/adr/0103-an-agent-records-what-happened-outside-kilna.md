# 0103 - An agent records what happened outside kilna

Date: 2026-12-14
Status: Accepted

## Context

ADR 0016 let an agent outside the window read everything and write nothing:
it proposes, and the person applies. That holds for what a person makes - a
version, a score, a note, a storyboard. It never fit what happened somewhere
else. When a video is put up on its platform, the link the platform gives back
and the day it goes out are not anyone's judgement, and a chat message with a
button for each is a click the person cannot weigh: there is nothing to weigh.

So the scripts that put a month's videos up wrote straight into kilna's
database instead, around the application. They set the link and the status,
and a written line in the history. The mark they made was not kilna's mark:
the bank's items the work takes were not used on the day, a song's premiere
tail stayed on the publication that no longer opens it, and a release they
moved to another door kept the fields of the old one. Each time kilna grew a
new consequence of going out, the scripts fell further behind, and nothing
said so. They also wrote into a space another machine held.

A space held by another machine was meant to refuse proposals. It did so only
by accident: its database was opened read-only, so a write failed. A space
taken by another machine after the session had opened it was still open for
writing.

## Decision

**What happened outside kilna is recorded; what a person makes is
proposed.** An agent's tools are of three kinds, named by their verbs:
those that read, `propose_*`, and `record_*`. A record is written at once, as
a gesture of kilna's own, by the same code the window's mark and import run:

- `record_release` takes releases as they went out - a link and, when it is
  out, the day. With a day it is the mark a person makes: its line, the bank's
  items used, the premiere tails settled, the work and what it was made from
  restated. Without a day only the link is kept, and ADR 0099 marks it out
  when its moment comes. The releases come inline, or from a file a script
  wrote, so that no link passes through the agent's hands to be retyped.
- `record_analytics` takes a platform's CSV export and keeps its numbers
  through the importer of ADR 0100.

**kilna checks a fact before it lands.** A link must fit the patterns of the
release's place. A link of another place the work goes out at moves the
release there, read the way the window reads a link pasted into its mark;
a link that fits no place is refused. A link is kept with its scheme. A day is
a calendar day. A release already out keeps its day: it may take a new link,
and it may not change its place.

**A call is one gesture, said once.** Everything a call records is one unit
of work: one undo in kilna takes the whole call back, including a link
recorded with a mark. A mark taken back by hand keeps its link, but a record
taken back must not leave one behind, or the next export would draw its
numbers to the wrong release. One line in the history names the client that
recorded it. Each fact is checked on its own: one that cannot be recorded is
named in the answer with the reason, and the rest lands. A call that changes
nothing leaves nothing - no operation and no line.

**A space held elsewhere refuses every tool that writes, before it runs.**
Both `propose_*` and `record_*` are refused when another machine holds the
space, and the refusal names that machine. The hold is read at every call,
not when the database was opened.

**One reading of a link, held by one table.** The backend now reads a link
to find its door, as the window does. The two readings are held to one table
of cases, `src/lib/releaseLink.cases.json`, which both test suites read - the
pattern of ADR 0102. Both read a link without a scheme as a web address, and
neither takes a place's bare address as a link to something on it.

## Consequences

- The scripts beside kilna stop writing to its database. They write what they
  put up to a file and hand its path to `record_release`. `stats` hands its CSV
  to `record_analytics`.
- A new consequence of a release going out reaches a recorded mark with no
  change outside kilna.
- The sweep of ADR 0099 is still the window's own. An agent's server records
  only what it is told, and it never marks a release out because a moment
  passed.
- The method editor lists the tools in three groups: reads, proposes,
  records.

Rejected:

- Proposing the facts as a message with a button. The person would click
  without anything to judge. A month of releases would be thirty clicks, or
  one click on a list nobody reads.
- Refusing the whole call when one fact is wrong. The facts are independent,
  and a link pasted wrong for one video should not hold up the other
  twenty-nine. The answer names the one, and the agent sends it again.
- A tool that writes any field of a release. Only what a platform says is a
  fact. What a release goes out under is still proposed (`propose_release`).
