# 0165 — A style is found by facets of one vocabulary

Date: 2026-12-22
Status: Accepted

## Context

With the packs the dictionary passes a thousand styles. A style lies in one
family, and a family says one thing: a neon lettering is under *Neon*, and
nobody looking for the eighties, for a club, or for a lettering that holds in
Cyrillic is led to it. The pack it came in was known and not asked for.

## Decision

- **A style carries `facets`: `axis:value` tags** on four axes - `era`,
  `genre` (the mood with it), `technique`, `script` - in one column of
  `style_brick`, a list of JSON as the colours are.
- **The vocabulary is closed and kilna's** (`style_facet::AXES`). A gesture
  that writes another word is refused; an agent's or a newer pack's is left
  off, and the style kept. A value stands under one axis only.
- **`script` is a promise about a lettering**: `script:cyrillic` is given to
  one whose description keeps Cyrillic letters as drawn as its Latin ones.
- **The pack is an axis of the filter and no tag**: it is where a style came
  from, and `source` has it already.
- **Facets are part of what a shipped style is fingerprinted by**, left out
  while there are none: a style nobody touched takes them at the next start,
  a pack's with its update. One whose words the owner changed is given them
  once, as a family was.
- **Values of an axis widen, axes narrow**, in the window and in MCP alike.
- **A shipped style without facets fails the tests**, and so does an image
  style or a lettering with no technique, or a lettering with no script.

## Considered

- *Free tags*: `80s`, `1980s` and `eighties` are three words for one thing,
  and a filter by any of them misses the other two.
- *Asking the profile for the vocabulary*: the packs are shared by every
  profile, and their tags would name words a profile does not have.
- *Reading the facets out of the description*: the word "neon" is in the
  exclusions of half the styles that are not.

## Consequences

- A new value is a change of kilna, with its word in every language.
- An installed pack offers an update once, for the facets alone.
