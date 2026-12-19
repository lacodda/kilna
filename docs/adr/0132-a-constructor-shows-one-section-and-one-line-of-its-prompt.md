# 0132. A constructor shows one section and one line of its prompt

Date: 2026-12-19

## Status

Accepted

## Context

The Cover tab held eleven sections, all open: seven screens of the column, with
the shortlist standing over it and taking a third of what was left. The right
side was three regions that scrolled on their own - the prompt, the sketch with
the references, the dock - and the wheel moved whichever the pointer was over.
The largest of the three was the prompt: thousands of characters that nobody
reads on their way to a generator and everybody copies. The picture that came
back, which is what the tab is for, was a tile of 75 pixels in the dock.

Sections could be folded one by one, and the fold was remembered. Nobody folds
ten sections: the default is the interface.

## Decision

- **One section of a constructor is open.** Opening another shuts it. A shut
  section is one line with what is chosen in it, so the column reads as the
  summary of the cover. Which is open is kept for the application, not for the
  work: a pass over many covers stays in the section it is about.
- **The prompt is a line with a copy button.** Its blocks come out on request,
  at full length, in the scroll of the column. What needs a person's attention
  in the prompt - that it changed since it was copied, what was left out and
  why - stays in sight without them.
- **One scroll to a side.** Nothing on a side scrolls inside it, the text fields
  included: they are as tall as their text.
- **What came back is large,** and stands before the sketch once it exists.

The Frame tab is the same constructor and is laid out the same way, from the
same parts (`OneOpenSection`, `PromptBar`, `ResultShelf`).

## Consequences

- Comparing two sections means pressing between them; the summaries carry what
  is chosen, which is what the comparison is mostly about.
- The per-section folds kept under `kilna.folded` no longer apply to these two
  tabs; the other screens that fold their sections keep them.
- A new section has to say itself in one line (`summary`), or it is a dash.
