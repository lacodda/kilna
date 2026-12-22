# 0173 — Proposals are answered in one queue

Date: 2026-12-22
Status: Accepted

## Context

What an assistant proposes lands as a card in a chat. There are some twenty
kinds, each with a card of its own, and what a card says is what the proposal
*is*, not what it changes. To answer a morning's worth, one opened the bell,
went to a chat, scrolled to the card, and came back - and changed spaces on the
way. A package could be taken only whole, but for its properties.

## Decision

- **One screen, `/proposals/:messageId?`**, lists whatever waits in every space
  and answers it there. The bell leads to it; the chat keeps its card.
- **The backend reads a proposal as parts** (`actions::proposal::review`): a
  phrase of what accepting changes, then rows of `label`, `was`, `now`. One
  shape for every kind, so one component draws them all and a new kind needs no
  screen.
- **A part's key is the key it is kept by.** `Overrides::items` already took
  `note:0` or `fact:2`; packages, scenes, months and the wordings of a reply
  now take theirs. A test keeps every key a review gives, alone.
- **When parts are named, only they are kept**, a package's included. The chat's
  card, which has ticks for the properties alone, names the rest itself.
- **Another space is written to by a visit** (`commands::desk`), as the
  background does. The window does not move.

## Considered

- *The chat's cards, drawn in a list*: they read the open space's profile and
  works through the window's queries, so another space's could not be drawn.
- *The review built in the page*: it would need the works, the versions and the
  canon of a space that is not open.

## Consequences

- What is accepted in another space is undone there, not from here.
- A kind of proposal is not finished until `review` reads it: the `match` has no
  default arm.
