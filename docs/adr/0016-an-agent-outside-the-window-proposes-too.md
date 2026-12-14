# 0016 — An agent outside the window proposes too

Date: 2026-09-11
Status: Accepted

## Context

The assistant panel runs the owner's Claude Code CLI inside kilna, and since
v0.28 it has worked under one rule: the assistant proposes, a person applies.
An answer becomes a version through *insert as version*; a score arrives as
a fenced block the panel turns into numbers with an *apply* button. Nothing
the model says reaches the database until someone clicks.

The owner asked for the other direction (decision 2026-09-10, п.10 of the
patch): an interface for neural networks, so that a Claude Code session
running anywhere — in a project directory, over a vault, in a terminal —
can read the workspace and put things into it, without the panel. Three
forms were on the table: a REST port, a headless CLI, an MCP server. And
one question underneath: does an agent outside the window get to write?

## Decision

**The same binary serves MCP on stdio: `kilna --mcp`.** JSON-RPC 2.0, one
line per message, no port and no key; the client starts the process and the
process dies with the pipe. The same protocol `rigger` serves the line's
records over, so the two register in Claude Code the same way and an agent
meets one convention. A REST port would mean a listener, an address and a
credential for a single-user desktop tool; a CLI would mean every agent
learning a private grammar. MCP is what the agents already speak.

**Reading is open; writing is a proposal.** The tools read everything the
card shows — the catalogue, a work, a body, the scores, the calendar, the
notes, a search — and can write nothing directly. `propose_version`,
`propose_score` and `propose_note` put a message into a chat on the work,
named after the client, carrying the proposal in its `meta` exactly as the
panel's own answers do. The buttons that apply those apply these. The owner
chose this over read-only (a session that can read and not answer is half
a conversation) and over direct writes (which would break the one rule
that makes the assistant safe to leave running).

**Proposals are messages, not a new table.** A proposal is a thing someone
said about a work; the chat is where such things already live, with the
apply buttons, the copy button, the history of what was proposed and when.
A second inbox would be a second place to look. The journal gets a line
per proposal, so the bell counts it and the dashboard names it.

**The headless mode resolves the data directory itself.** Tauri's
`app_data_dir` needs an app handle, and there is no app; `db::default_data_dir`
applies the same three platform rules by hand, and `--workspace <dir>`
overrides it for tests and second workspaces.

## Consequences

- Two processes on one SQLite file, both in WAL mode. Writes from the
  server are single inserts; the window learns of them on its next fetch —
  the transcript and the chat lists refetch on an interval while open, and
  the bell already did.
- The chat title is the client's name from `initialize`. A client that gives
  none lands in a chat called *An agent*; a chat is created once per client
  per work and reused.
- A proposal from outside carries `meta.source = "mcp"` and `meta.client`,
  and the panel says who proposed it. Applied, it is an ordinary version,
  score or note with no mark of its origin — the same choice ADR-less v0.28
  made for the panel's own proposals: the note carries the "why", the row
  does not carry the "who".
- Nothing in the server touches the operations log: a chat message was never
  logged, and a proposal is one. What a person applies is logged as their
  own operation, as before.
- MCP-planned work for 1.x (`v1.13`) becomes a matter of coverage: tools for
  what appears after this version, not a server to build.

## Amendment, v0.89.2: pictures and a card's description

Moving the owner's characters, looks and places from an older tool left two
things an agent could not bring: the pictures a generator is handed with a
card, and the card's description for a generator. Both were the window's
alone - a file picked or pasted, the action on the card - so a migration of
dozens of cards and a few hundred pictures meant as many gestures by hand.

`propose_canon` now carries `pictures` (a file on this machine, the card or
the fact it shows, a role) and `descriptions` (a card and the words). They
are items of the same package, each kept or left out by the person: a
picture's file is checked when it is proposed and again when it is kept, and
copied into the workspace only then, as the arrival a chosen file takes
(`asset.attach`); a description is written as the box writes one, its
fingerprint taken from the card's facts at that moment. The workspace's
media directory is found beside the database the connection is open on, the
same rule the window's state follows.

Rejected: a tool that attaches pictures at once (an agent proposes, the
person applies - the rule of this ADR); keeping the refusal of a proposed
description (the reason was that only the action knew the facts it answers
to; an agent reads the same card first, and the fingerprint is taken when
the person keeps it either way).

## Amended by ADR 0103 (v0.183)

What happened outside kilna - a release as it went out on its platform, the
numbers its platform counted - is not proposed but recorded: kilna checks the
fact and writes it at once, as one gesture the person can take back with one
undo, with a line in the history naming the client. What a person makes is
still only proposed. See
[ADR 0103](0103-an-agent-records-what-happened-outside-kilna.md).

## Amended by ADR 0104 (v0.184)

Many proposals made in one pass - each item a `propose_*` call - land as one
card in the agent's chat rather than a card in a chat per work: kept whole or
item by item, as one gesture one undo takes back. The agent reads what became
of its proposals with `proposals`. See
[ADR 0104](0104-many-proposals-land-as-one-card.md).

## Amended by ADR 0105 (v0.185)

A package for an existing work also changes the work's properties - its
title, marks, tags, stage, vibe, star, status, tier, collection and the
version that stands for a role - each shown as it is and as it would
become, and kept one by one. See
[ADR 0105](0105-a-package-changes-a-works-properties.md).

## Amended by ADR 0106 (v0.186)

A package for a new work may make it from another - a short from its clip -
with the stretches it is cut from, the ideas for its cover and its day in
the plan, and with the properties a work that is there would be changed by.
It is made as the card's *Make … from this* makes it, and kept as one gesture. See
[ADR 0106](0106-a-package-makes-a-work-from-another.md).

## Amended by ADR 0107 (v0.187)

The profile itself is proposed too, a piece at a time: a skill's method, the
rhythm's hours, a mark, each named by a path, shown as it is and as it would
become and kept as one edit of the profile. A piece changed meanwhile
refuses the card. See
[ADR 0107](0107-an-agent-proposes-changes-to-the-profile.md).

## Amended by ADR 0108 (v0.188)

A script outside kilna reads it through the same server, never its
database: `outgoing` reads what goes out over a span of days with its file,
cover, fields and moment, and `texts` the texts of many works in one call.
See [ADR 0108](0108-a-script-reads-kilna-through-its-server.md).
