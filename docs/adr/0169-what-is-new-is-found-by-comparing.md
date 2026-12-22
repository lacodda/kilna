# 0169 — What is new is found by comparing, and kept

Date: 2026-12-22
Status: Accepted

## Context

Packs have newer versions, skills and profile entries have newer words,
plugins and kilna itself have releases, playlists fall behind their channel, a
build ends while the window is hidden. Each was said only on its own screen,
to whoever opened it. The bell reads notices off rows (ADR 0168), and none of
these is a row: each is a comparison, some of them over the network, and none
says when it became true.

## Decision

- **A third group, `News`**, with sources of its own: packs, updates,
  methods, builds, playlists, numbers. Copies that failed join *went wrong*.
- **What a comparison finds is kept** (`news` in the application's database),
  a row a thing, with the moment it was first found. A look replaces what its
  shelf held: a thing still there keeps its moment, one gone leaves. So a
  seen line stays seen, and nothing has to clear it.
- **The version is part of the thing.** `pack@3` seen says nothing about
  `pack@4`.
- **What asks for nothing passes**: a new pack, a build, numbers leave the
  list once seen. What can be dealt with stands until it is.
- **A pack is new only in a registry already known.** The first reading of a
  registry is its ordinary contents, not forty pieces of news.
- **The network is asked after the start and once a day**, for public files
  only, and not at all for a source the person silenced. A look that got no
  answer leaves what was found.
- **A space is read whole when it was written to**, at most every ten seconds,
  over a connection of its own that only reads. A question an older schema
  cannot answer is skipped.
- **A build is news only out of sight.** In front of the person the screen
  has already said it.
- **A plugin names its `repository`** in its manifest to be looked after.

## Considered

- *Working it out at each reading of the bell*: the bell is read every time
  anything changes, and holding every pack against every style is not that
  cheap; nor would there be a moment to count from.
- *Installing updates*: a download run without the person is another promise
  altogether. The bell leads to the page.
- *Asking only on a press*, as **Check for updates** did: what one has to
  remember to ask for is not news.

## Consequences

- kilna now asks the network by itself. It is said where it was denied, and a
  tick in the settings ends it.
- The checks of a playlist moved from the window to the backend, for a space
  that is not open has no window.
