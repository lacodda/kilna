---
title: When something breaks
description: What to send when kilna misbehaves - the diagnostics in one copy, an issue already written from a crashed screen, and how to tell whether a newer kilna is out.
---

kilna sends nothing about you anywhere by itself: there is no telemetry. When
something goes wrong, what to send is gathered on a press and goes where you
paste it.

## Copy the diagnostics

**Settings → About kilna → Copy the diagnostics** (v0.162) puts one text on
the clipboard: the version, the system, the WebView the window is drawn by,
the assistant's CLI as it answered, and the last errors of kilna's own log.
Any path in those errors that runs through your home folder is written `~`,
so the report does not carry your user name. **Open a new issue** opens the
project's issues to paste it into.

## A screen that stopped working

When a screen fails, kilna shows a panel instead of it, writes the error into
its log, and offers **Try again** - and **Report it on GitHub**, which opens a
new issue already written: the error's message and the top of its stack, a
line for what you were doing, and nothing of yours - paths under a home
folder are cut to `~`. Read it before you send it; add the diagnostics if you
can.

## Is a newer kilna out?

kilna asks its public releases once a day and nothing else of anyone (v1.12),
and says so in [the bell](/kilna/guides/the-history/#the-bell), whose settings
switch that off. The newer version then also stands beside this one's in the
title bar (v1.28). **Check for updates** on the page About kilna asks at once;
when it cannot tell - offline, or the page is down - it says so rather than
guessing. On the alpha channel it may also say when to ask again: the list the
early builds are found in is read sixty times an hour for one network, for
everybody and every program behind it together.

Pressed, the newer version shows what it brings since the one you have, and
**Update and restart** (v1.28): every space on this machine is copied first
(v1.37; until then the open one alone) - the copy stands in **Settings → Data**
of each as *before an upgrade* - then kilna closes, is replaced and opens
again. A space that cannot be copied stops the update and is named; one that
another machine holds, or that lies on a disk not connected, is passed over. Nothing is installed without that press. What is going on - a
run, a build, a transfer - is named before it, since it would be stopped.

- An update is taken only with the signature of kilna's own key on it. One
  that is not signed so is refused.
- A portable copy, or one you built yourself, does not replace itself: it
  shows what is new and leads to the page to download it from.
- An agent that talks to kilna over MCP has to start its connection again
  after an update.

## Stable or alpha

**Settings → About kilna → Update channel** (v1.38) says which releases come
here.

- **Stable** is where everybody starts: releases checked as a whole.
- **Alpha** adds early builds of the next big version, numbered like
  `2.0.0-alpha.3`. What is new comes sooner, and breaks more often. When the big
  version itself is out, it comes through this channel too. There are no alphas
  for macOS.

Going over to the alpha is asked about once, because of what it means for your
data: **the stable kilna cannot read a space an alpha has opened**. Before the
first alpha is installed, every space and kilna's own list of them are copied,
and the copy stands in **Settings → Data** as *before the alpha*. The updates
after it do not push that copy out.

Choosing **Stable** while an alpha is installed installs nothing: kilna stays on
that alpha until the big version is out, and says so.

### Back from an alpha

To go back sooner, the stable kilna and the copies have to go back together, and
everything done since the alpha stays behind:

1. Install the newest stable release over the alpha.
2. Start it. In place of your space the window says that the data was opened by a
   newer kilna. Press **Open the copy of…** (v1.40.1).

Every space the alpha changed, and kilna's own list of them, are replaced by the
copies made before it; a space the alpha never opened stays as it is. The
databases of that day are not deleted: each stands beside the new one, as
`kilna.replaced-` with the moment in its name, for as long as you leave it there.
If anything is in the way - another program at a file, a full disk - nothing is
changed, and the window says what it was.

The files of a space are not part of the copies: pictures and recordings made
under the alpha stay in its folder, and the space of the copy does not know of
them.

## kilna does not start

A kilna older than your data does not open it and changes nothing. The window
then says which kilna opened the data last, and offers to put that one back, to
[open the copies made before an alpha](#back-from-an-alpha) when there are any,
or to close (v1.40.1). Any other reason a start fails is said in a message of the
system's own, with where the log is.
