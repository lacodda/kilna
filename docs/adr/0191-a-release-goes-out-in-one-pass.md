# 0191 - A release goes out in one pass

Date: 2026-12-24
Status: Accepted

## Context

A release was three runs one after another: CI on the last commit, CI again on
the commit with the number, and the release workflow a tag started, which built
everything a second time. It took close to three hours, much of it waiting for
a macOS machine, and a program on somebody's computer had to wait with it to
set the tag. When GitHub had no machine for a job, a person had to notice.

## Decision

1. CI on a release commit is the release. The same run that checks it builds
   the bundles for every system, and its last job signs them, lays out the
   page, tags the commit and publishes. The tag is set nowhere else, so it only
   names a commit that run found green.
2. A release is due when the manifests carry a number no tag on origin has, a
   commit `chore(release): vX.Y.Z` says it, and no feature was committed since
   (`tools/release-due.mjs`). A fix pushed over a red release commit goes out
   under the same number; the next version's work does not.
3. The page stays a draft until every file on it reads back with the SHA-256 of
   the file that was built. `SHA256SUMS` on the page lists them for whoever
   downloads by hand.
4. macOS is checked once a day and in a release, not on every push.
5. A run in which every failed job had no machine is started again by a
   workflow, five times at most. A run with a failure of its own is left alone.

## Considered

- *Keeping the tag as what starts a release, and handing it CI's bundles*: the
  tag would still be set from a computer that has to wait for CI.
- *A mark in the commit's message alone*: a fix over a red release commit
  carries no mark, and would never go out.

## Consequences

- What breaks on macOS alone is seen within a day, not on the push that broke
  it, and before a tag at the latest.
- Work on the next version pushed before a release is out does not go into it,
  and is not built for macOS.
- `furca release run` waits for CI and finds the tag standing. The tag it then
  makes in the local clone is a second object with the same name: `git fetch
  --tags --force` takes the one that went out.
