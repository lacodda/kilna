# 0108 - A script reads kilna through its server

Date: 2026-12-14
Status: Accepted

## Context

Three scripts outside kilna read its database directly. One uploads a
channel's month. One reads every lyric of a space to count rhymes and
moves. One builds a short from a song's text. Each opened `kilna.db` and
read its tables. The uploader also repeated kilna's own rules in Python:
the usual hour of a kind on a day, the work's folder from its kind's
template, the finished file from its rule, the chosen cover. Every release
that moved a column or refined a rule broke it, or worse, left it
answering otherwise than the window. A month went out at the wrong hour
once because the rhythm had changed shape (v0.182).

kilna already answers all of it. Since v0.159 the window's *Put out by
hand* works out, for each release, the file its place is handed, the cover,
the fields and the moment in the channel's zone. It is just not reachable
from outside.

## Decision

**A script reads kilna through its MCP server, as an agent does.**

- **`outgoing` reads a span of days.** Each release planned for one of them
  comes as the step *Put out by hand* gives it:
  - the release, with its `meta`;
  - the work's title and kind;
  - the door's label and link patterns;
  - the file its place is handed;
  - the cover;
  - the folder;
  - every field;
  - the moment: day, time, zone and offset, and `at`, the instant in UTC,
    so a script hands the platform a moment without a zone database of its
    own.

  A release that is out, or lacks its file, comes in `skipped` with the
  reason. A span is `from`..`to` or a `month`. Without either it is 31 days
  from today on the rhythm's clock. `out` reads what is out as steps too,
  `undated` adds what has no day yet, and `every` is every release of the
  space, each read whether or not its file is here: a script that links a
  channel's videos to their releases needs all of them, the ones the person
  put up from another machine too.
- **`texts` reads many works' texts in one call.** It takes the works named,
  or every work of a kind, oldest first or, with `newest`, newest first. It
  gives each its standing version per role, or every revision. It is paged
  by work.
- **`notes` narrows by tags.** `tags` keeps the notes carrying every tag
  named: a script reads the notes it keeps, not a space's thousands. A
  filter it cannot read is refused, never dropped.
- **`text` takes a version alone.** The id names its work.
- **The studio's step is the one source.** `studio::outgoing` and the
  window's pack share one function for a release's step. The window and a
  script cannot answer differently.
- **What a script writes goes through the tools.** `record_release` records
  links and days, `record_analytics` records numbers, and `propose_*`
  proposes everything the person keeps. A script never writes the database.

## Consequences

- The uploader keeps only what is the platform's: authorization, uploading,
  playlists by name, comments. kilna owns the folder, the file, the hour
  and the text.
- kilna's schema is kilna's to change. A script breaks only when a tool's
  answer changes, and the answers are documented in the MCP reference.
- A script talks to the installed kilna over stdio, so it reads the space
  kilna serves. A space held by another machine is read, not written.

Amends ADR 0016 (an agent outside the window proposes).
