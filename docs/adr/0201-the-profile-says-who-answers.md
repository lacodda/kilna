# 0201 - The profile says who answers, and an action by which model

Date: 2026-12-25
Status: Accepted

## Context

An action carries its method (ADR 0021): how one thing is done. What holds for
everything - the language to answer in, whose editor this is, what never to
praise - had no place, so it was repeated in the method of each action, and a
question typed in the panel was answered by nobody in particular.

The model was one for every run, set on this computer. A mark along the axes
for two hundred songs and the critique of one ask for different ones.

## Decision

**`persona` on the profile** is a standing instruction. A run is briefed with
the persona, then the method of its action, then what it may read; a chat with
no action has the persona alone. It is read at every turn, as the method is,
since the CLI keeps no system prompt across resumes. The preview of a task shows
it where it shows the method: what is shown is what is sent.

It is the profile's and not the computer's: who edits a space of Russian songs
is a matter of the songs. An agent outside, reading over MCP, is not told it -
the person has told that agent who it is already.

**`prompts[].model`** names the model an action's runs start with, and stands
over the one in Settings: the narrower word wins. Only the look of a name is
checked, as in Settings, since it reaches a command line and the list of models
changes under kilna. A name the CLI does not know is answered in the chat, in
its words.

## Consequences

- No profile ships with a persona or a model: a critique worded for one kind of
  writer is an opinion, and what a run costs is the person's to decide.
- Both were fields of the document until v1.39 drew them in Settings → Skills. A
  run keeps the model the CLI said it started with (`chat_run.model`), so what a
  cheaper model saves is read off the runs rather than promised.
