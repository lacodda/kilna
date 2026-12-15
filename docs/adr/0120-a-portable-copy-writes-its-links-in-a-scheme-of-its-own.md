# 0120 - A portable copy writes its links in a scheme of its own

Date: 2026-12-15
Status: Accepted

## Context

`kilna://<space>/work/<id>` opens a work from anywhere a link is followed
(#15). The installer registers the scheme for the installed kilna. Since
v0.130 a portable copy runs beside it under an identifier of its own, on its
own folder of data, so it holds spaces the installed kilna does not.

Two things were wrong with that (finding 8108):

- **A portable copy received no links.** The scheme pointed at the installed
  kilna, or at nothing on a machine where only the portable copy runs.
- **Copy link gave a link no one outside the window could follow.** It wrote
  `kilna://works/<id>`, the form a note's body uses inside the window: read
  from outside, `works` was taken for the name of a space.

## Decision

- **Copy link names the space**: `<scheme>://<space name>/work/<id>`, the
  space percent-encoded. A body still follows it inside the window, as it
  follows `kilna://work/<id>`.
- **A portable copy has a scheme of its own**: `kilna-copy` and the ten hex
  digits that already mark its identifier, both from its folder of data. On
  Windows it registers the scheme for the current user as it starts, unless
  it is registered to this executable already, through the deep-link
  plugin's `register`. The window learns the scheme from the open space's
  answer (`link_scheme`) and writes its links in it.
- **The installed kilna's `kilna` is never touched.** A copy taking over the
  plain scheme would send the installed kilna's links to the copy's spaces.
- **Links in a copy's scheme are passed on by hand.** The deep-link plugin
  delivers only the schemes in its configuration; the single-instance
  callback hands the window any other link of kilna's, and a first start
  reads its argument as before. Both forms are read by one parser: `kilna`,
  or `kilna-copy` and hex digits, without regard to case.
- **A rehearsal on `--workspace` registers nothing.** It is a copy for an
  hour, and each would leave a key in the registry.

## Consequences

- A link a portable copy gave opens that copy, and the installed kilna's
  links open the installed kilna, on the same machine.
- A copy moved to another folder - or whose drive gets another letter -
  registers a new scheme; the links it gave before point at the old one,
  whose key stays behind. Nothing removes it: a copy cannot know it was
  moved, and the key is harmless.
- macOS cannot register a scheme at run time, and on Linux the plugin writes
  one `<binary>-handler.desktop` shared by every copy of the same name, so a
  second portable copy would take the first one's links. There a portable
  copy writes `kilna://` links, which open the installed kilna, until a
  registration of its own can be made safely.
