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
guessing.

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
