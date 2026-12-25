# 0195 - A note in the margin keeps what its lines said

Date: 2026-12-25
Status: Accepted

Extends 0014, 0015.

## Context

A writer reads a draft and remarks on lines of it: worn out, too long, end on
the sea instead. There was nowhere to put that. A note of the work is about the
work, a critique is one text about another, and neither stands at a line. And a
draft is not the end of it: the next version is written because of the remarks,
and the ones not dealt with are about that version too.

## Decision

- A note in the margin is a row of its own, `margin_note`: a work, the version
  and role it was written on, its first line, the lines word for word, the
  remark, and when it was dealt with. It is not a note of a special kind:
  notes are pages with a title, tags and a place in the notebook, and this is
  a line about a line.
- Where it stands in another version is not stored. It is found on reading,
  from the quote: the longest run of its lines still there word for word, the
  nearest to where they stood; failing that, the line most like one of them, by
  more than half its words. Nothing is copied when a version is written, so
  nothing falls behind when one is written by an agent, brought in or taken
  back.
- A line that reads otherwise keeps its note and says it changed: that is
  usually the remark being followed, and only the writer knows whether it was.
- With none of its lines left, the note says so and stays in the list. It does
  not point at a line it is not about.
- A version shows its own notes and those of the versions it follows. One
  begun again from v2 has nothing to do with what was noted on v5.
- The version's id is no foreign key. A version thrown away takes its text
  along, not what was remarked about lines that went on into the next one.
- The notes go with their work: into the trash and back, and into the page or
  the archive it is carried to another space in.

## Consequences

- An action reads the open ones as `{margin}`, each under the lines it is
  about.
- Two lines alike in more than half their words can be taken for each other
  when the original is gone. The note then stands at a line marked as changed,
  where it is seen, and not at none.
