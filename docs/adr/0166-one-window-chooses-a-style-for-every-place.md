# 0166 — One window chooses a style for every place

Date: 2026-12-22
Status: Accepted

## Context

A place of a cover, a frame or a scene was filled from a list in a popover:
six rows at a time, forty pixels of each style, found by letters of its name
or description. With the packs a place is offered over a hundred styles, and
nobody scrolls a hundred rows to compare what they look like.

## Decision

- **One window** (`StyleChooser`) chooses the image style, the lettering, the
  treatment, the dressing and every layer, wherever the place stands. On the
  left where to look - all, favorites, recent, the channel's, the packs, the
  families; in the middle the facets the shelf holds and a grid of samples;
  on the right the style stood on, told whole.
- **Standing on a style is not taking it.** A click or an arrow stands;
  **Choose**, Enter or a click on the one stood on takes it.
- **A lettering's sample is the publication's own title**, drawn smaller where
  it is too long, never cut to the word the dictionary shows.
- **The search is ranked in the window**: every word has to stand somewhere; a
  name outweighs what the style is filed under - type, family, facets, in the
  window's words - and that outweighs the text, because descriptions also say
  what a style never has.
- **A star set in the window does not move its card**: favorites are lifted as
  they stood when it opened.
- **What was taken last is kept on the machine**, sixty styles, as every "what
  have I looked at" is.
- **The Styles screen shares the search, the recent and the keys** and keeps
  its own cards: it is where styles are edited and switched off, not chosen.
- **A pack that is a family of its own is listed once**, under the packs.

## Considered

- *A wider popover*: it has no room for the description, which is what two
  styles that look alike are told apart by.
- *Choosing by one click*: the first look at a style would write it into the
  cover and rewrite the prompt.
- *Ranking in SQL*: the facets and families are words of the window's
  language, which the database does not have.

## Consequences

- `list_style_bricks` with a query is left to the picker of an action, the
  canon and the agents.
