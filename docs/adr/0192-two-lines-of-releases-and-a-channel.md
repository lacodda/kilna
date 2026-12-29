# 0192 - Two lines of releases, and a channel to choose one

Date: 2026-12-25
Status: Accepted

## Context

The next major version is built beside the present one for months. It is worth
living in before it is done, and what it changes most is the shape of the data.
So far an installed kilna knew one line of releases: whatever GitHub calls the
latest.

## Decision

1. There are two lines. The stable one is what everybody gets. The alpha is
   early builds of the next major, `2.0.0-alpha.3`, marked on GitHub as
   pre-releases. A machine is on the stable channel until its person chooses
   the alpha in **Settings → About kilna**.
2. The alpha channel gives the newest release of either line, by number: when
   the major is out, it comes there as well.
3. An alpha is found in the list of the project's releases, and its own
   `latest.json` is read. The stable line keeps its one address.
4. Before the first alpha takes a stable kilna's place, every space is copied,
   and the application's own database, which lists them. These copies are a
   kind of their own, `before-alpha-…`: the copies of the updates after it do
   not push them out, and the newest does not leave the disk for the cloud.
5. Going over is asked about once, and says the one thing that cannot be taken
   back by a press: the stable kilna does not read a space the alpha opened.
6. Choosing the stable channel on an alpha installs nothing. The alpha stays
   until its major is out, and says so.
7. A kilna that finds data of a newer one changes nothing, says so in a message
   of the system's own and leads to the releases. Any other start that fails
   says why in the same way.

## Considered

- *A standing tag, `alpha`, whose files are replaced by each build*: one address
  to read, but a tag that is no version, in a repository whose tags are, and a
  release page whose files change under those who read it.
- *A second application beside the first, with data of its own*: nothing could
  be spoilt, and nothing would be found out - an alpha is worth having where the
  real work is.
- *Putting the stable kilna back by a press*: the installers can, but it would
  come up over data it cannot read. The copies have to go back with it.

## Consequences

- The way back from an alpha is by hand: the stable installer, and the copies
  put in place of the databases. A screen that does it is to come before the
  first alpha.
- An alpha is not built for macOS. There the alpha channel gives the newest
  release that is.
- The list is the feed of the releases page, and what a release is built for
  stands in its own `latest.json`. GitHub's API would say both at once, but it
  takes sixty questions an hour from one address on the network, and a machine
  behind a busy one was told that no alpha was out (v1.41.1).
- Versions are compared as semver compares them, those of the plugins too.
