# 0094 — A registry's site is kept, and offline is found

Date: 2026-12-04
Status: Accepted

## Context

Since v0.131 the dictionary grows from packs read from registries: the
snapshot shipped beside the application, folders, and static sites (FR-06,
ADR 0087 for how a pack's brick is a shipped entry). A site was read live
each time the catalogue opened. A site that could not be reached failed the
whole source. The only way to read without a network was a switch in
Settings, **Offline: read no sites**, kept in the application database's
`style_registry` row.

Three things came up in review of that design (8113 p.3, p.4 and p.7).

- **A switch for being offline is a setting about the weather.** People
  turned it on for a train ride and forgot it, and a fresh pack on their own
  site stayed unread for days. When it was off and the network was gone, the
  catalogue lost the site's packs entirely, though they had been read an
  hour before.
- **The catalogue held the space while a site answered.** It read each pack
  and asked the space where it stood in one pass, holding the space's
  connection across HTTP calls. A slow site froze every other screen that
  needed the database.
- **A pack's brick installed again by hand collided with itself in the
  trash.** Its id is decided by the profile, the pack and the brick
  (ADR 0087). Deleted, it waits in the trash under that id. Installed again,
  it was created anew under the same id. The trash then kept an entry that
  could never be restored, and the pictures the deleted one carried were
  orphaned.

## Decision

**Every file read from a site is kept, and an unreachable site is read from
its copy.** A new application table, `registry_cache (source, path, body,
fetched_at)`, holds each file a site served, keyed by the source's id and
the file's path relative to its index. A `Registry` reads one catalogue's
worth of files through a `Cache`. A site that does not answer is marked
unreachable for the rest of that reading and is not asked again:

- no connection;
- no answer within 6 seconds to connect or 20 seconds for the whole file;
- an HTTP 5xx.

Its index and manifests then come from the copy. The catalogue says, per
source, how it was read: `fresh`, `cached { at }` or `failed { cause }`.
`offline` is true when any site was unreachable. An HTTP 4xx is an answer -
the site is there and the file is not - and is said as a failure, never
served from the copy. Removing a source forgets its copy.

**The switch goes.** Migration 0006 drops `style_registry` along with the
`set_packs_offline` command. Offline is found, not set. That leaves one
path, with nothing to remember to turn back.

**A site is read before the space is asked.** The commands read the
registries first, taking the application database's lock for each kept file
rather than for the reading. Only then do they lock the space to compute
standings (`read_all` then `catalogue`, `read_pack` then `opened`). Previews
for an install are fetched before the install writes.

**A deleted brick installed by hand comes back out of the trash.** If its
deletion is still in the trash, `trash.restore` brings back the very brick,
with its pictures. An untouched one then takes the pack's newer words as one
`style.update`. Only a brick whose deletion is gone is created afresh.
`Installed.restored` counts them.

**"As it ships" is one shape for the set and every pack.** `Shipped` carries
the words the starter set's entry or the pack's brick gives now, where they
come from, and whether they are newer than the words the brick was given.
`style_brick_shipped` reads it for the window's comparison.
`restore_style_brick` writes it back as one `style.update`. For a pack's
brick it reads the first registry that lists the pack. A pack no registry
has any more is refused as `style.packGone`.

## Consequences

- The catalogue opens without a network and shows what was there the last
  time a site answered, with the date. A pack's preview not kept offline is
  simply absent from an install made offline.
- The copy grows with the sites a person adds. It is bounded by those
  registries' size and is dropped with the source.
- A brick can no longer have two lives under one id. The trash holds at most
  the one deletion it can restore.
- Comparing and restoring a pack's brick needs the pack in some registry the
  machine reads. Its own site's copy counts.
