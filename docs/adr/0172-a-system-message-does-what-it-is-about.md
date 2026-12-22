# 0172 — A system message does what it is about

Date: 2026-12-22
Status: Accepted

## Context

Since v1.14 kilna says things with nobody at the window: comments that came,
a release that went out. The notification plugin showed two lines of text and a
click. On Windows it passes no picture on, and it stops listening to a message
once that has moved to the notification centre, which is where a message is
found by somebody who was away.

## Decision

- **A message has a picture and up to three buttons**: the answer or the work,
  the page out there, and **In an hour** for what is to be done rather than
  known.
- **Windows is asked directly**, through `tauri-winrt-notification`, the crate
  the plugin itself stands on. The other systems go through the plugin.
- **What a button does stays in the page** (`lib/outward.ts`); the backend
  hands a press back by the message's number. Opening a page out there, or
  putting a message off, leaves the window where it is.
- **Quiet hours and a limit an hour**, ten by default, hold messages rather
  than drop them; what was held is said together once it may be.
- **An answer to what the person did just now is always said**, and does not
  count: a finished run they are waiting for is not noise.
- **Only comments that wait are counted.** A first read brings in years of
  answered ones.

## Considered

- *`lacodda-toast`*, the crate for command-line programs: its buttons are
  addresses the shell opens, so that they work after the program has gone.
  kilna is there, behind the tray, and has things to do that are no address. It
  has no pictures either.
- *Buttons as `kilna://` links*: a copy of kilna on a folder of its own would
  have to register a scheme, or its messages would open the installed one.

## Consequences

- A press on a message left from before kilna was closed does nothing. The bell
  has what it was about.
- What is held is held by the page: quitting kilna in the quiet hours loses the
  message, not the news.
