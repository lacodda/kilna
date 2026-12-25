# 0185 - kilna updates itself when asked

Date: 2026-12-23
Status: Accepted; since v1.37 every space of this machine is copied before an
update, not the open one alone, and an update that cannot copy one of them is
not installed

## Context

The bell says a newer kilna is out (ADR 0169), and led to the page of its
release: download, run, wait, open. With a version every few days that is a
chore done rarely, and what was mended waits with it. ADR 0169 left installing
aside: "a download run without the person is another promise altogether".

## Decision

1. kilna installs an update on a press, **Update and restart**, and never
   without one. The press stands beside what the update brings: every version
   of the changelog later than this one, not only the last.
2. An update is signed with a key of its own, and one whose signature does not
   hold is not installed. The key has nothing to do with signing the installers
   for Windows or macOS: those are still not signed.
3. The release workflow signs what the platforms built, in the job that
   publishes, and writes `latest.json` there. The build knows nothing of the
   key, so anyone can still build kilna, and no platform's job holds it.
4. The open space is copied before the installer starts, as before an upgrade;
   without the copy there is no update. The other spaces are copied as each is
   next opened by the newer kilna.
5. What is going on is named before the press: it ends with this kilna. The
   space is let go and the runs are stopped as at any exit.
6. A copy that no installer put there - a portable one, a build of one's own -
   is not replaced. It is told what is new and shown the page.

## Considered

- *Letting Tauri's bundler sign*: every local `tauri build` would then ask for
  a key only the project has.
- *Installing at the next exit*: an exit is a person leaving, not one with a
  minute to watch an installer.

## Consequences

- The key cannot be replaced: an installed kilna trusts the one it was built
  with. Lost, every copy has to be updated by hand once.
- The first version that can do this has to be installed by hand.
- On Windows the installer ends every running kilna, those serving an agent
  over MCP too: a session holding one has to start it again.
