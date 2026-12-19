# 0138 — The set takes over a style a pack gave

Date: 2026-12-19
Status: Accepted

## Context

A shipped style is known in a space by an id worked out from where it came
from: the profile and the key for the starter set, the profile, the pack and
the key for a pack (ADR 0048, ADR 0087). Styles have since moved from packs
into the set - six of them, from the black and white and the photo studio
packs. In a space that had installed those packs, the set looked for its own
id, did not find it, tried to insert, and was turned away by the one key a
profile may hold. The pack no longer shipped the style and the set could not,
so the style kept its old words for good, and nothing said so.

## Decision

**A shipped style is looked for by its key when its id is not there.** A key
names one style of a profile, whoever shipped it, and the dictionary already
holds that as a rule of the table.

**The set takes the style over under the id it has.** Its source is cleared,
and the one rule for shipped entries then applies as it does to any of the
set's: untouched words are renewed, the owner's stay with the set's beside
them. Giving it the set's own id instead would mean rewriting every idea,
picture and prompt that names it.

**A style deleted while it was a pack's stays deleted.** Its tombstone is
under the pack's id, which the set does not know, so the trash is asked by the
key.

**A pack adds nothing under a key another holds.** It counts as installed, and
the holder's words stay.

## Consequences

- An id no longer says where a style came from; `source` and `set_key` do.
  Refiling under new families asks by the key as well.
- A style deleted as a pack's and emptied from the trash comes back once if
  the set starts shipping it: nothing is left that says its key.
