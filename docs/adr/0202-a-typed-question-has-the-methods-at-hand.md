# 0202 - A question typed in the panel has the space's methods at hand

Date: 2026-12-25
Status: Accepted

## Context

A button briefs its run with the method of its action (ADR 0021). A question
typed in the panel was briefed with nothing: asked to score a song as the space
does, the assistant made up a way of scoring. The methods were a call away for an
agent outside, which reads them over MCP (FR-17), and out of reach of the one
inside unless the person had given their Claude Code the same server.

ADR 0008 left a run an empty directory and promised that what is in it would be
chosen one day.

## Decision

**A chat no action opened is given the methods as skills of Claude Code.** Each
is told by one line - the action's name and when to reach for it - and read whole
when the question asks for it, so forty methods cost a line each. After the
method stands a note that the answer goes to the conversation, for a person to
read: the shape a button asks for is what kilna reads, and nobody reads it here.

**They are a plugin for the one session** (`--plugin-dir`), in a temporary folder
removed when the run ends. The directory a run starts in stays empty: it is
shared by every run, and two spaces at once would write over each other. Nothing
is written into the person's own Claude Code, where the skills of one space would
stand among those of their other work.

**Only what a conversation can do is given:** methods about a work or its text,
for the kind of work the chat is about. One about a scene, a cover or a release
reads what only its button gives. One that reads the web is not given at all: such
a run has nothing but the web (ADR 0066), and a method must not be a way round it.

A run of an action has its own method and no other: it was asked one thing.

## Consequences

- If the folder cannot be written the run goes without it, and the log says so.
- The methods are read at every turn, so one edited in Settings holds from the
  next question.
