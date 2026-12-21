# 0157 — what the cloud holds outside the works has a screen of its own

Date: 2026-12-21
Status: Accepted

## Context

A space's cloud (ADR 0113) mirrors its media folder, and a work's Files tab
marks the files of that work's folder: up, changed since, or only in the
cloud. Not every file lies in a work's folder. A channel keeps pictures
many works share, its fonts, and the covers and shorts a publishing tool
writes, in folders of its own. One owner moved 300 files of an old archive
into such folders in the cloud. **Take what is there** recorded them, but no
screen showed them, so they could be neither seen nor brought back from
kilna.

## Decision

**The files the cloud holds outside every work's folder are listed on a
screen of their own, Outside works, by folder, with the marks and the
download a work's tiles have.**

- A file lies outside the works when no work's folder holds it. Every
  work's folder is placed by its template, whether the folder exists or
  not, and compared step by step: `Harbour lights/` is not inside
  `Harbour/`. kilna's own corner of the cloud (`.kilna`), the originals
  held for pictures written as WebP, and names the space hides are left
  out. A media folder missing on this machine tells nothing apart, so the
  screen says that instead of listing every file as outside.
- The screen reads on opening, off the main thread, and again on
  **Read again** or when a transfer ends while it is shown. Placing every
  work's folder takes a moment on a large space, so it is not read on
  every screen.
- The files stand as the tree of their folders, closed at first. A real
  channel had 2,280 such files in 117 folders, and a flat list of every
  folder read like a log. Each folder counts what lies under it at any
  depth: files, weight, and how many are only in the cloud.
- **Download** on a file brings it back at once. On a folder it brings
  back everything under it that only the cloud holds and is not on its
  way already, after a question that says how many files and how much
  room on the disk they take: one press could ask for hundreds.
- The mark a file wears is the one a work's tile wears: one component
  draws both, so the two cannot drift.
- The screen has a door in the rail's Library, as every screen has but an
  open work - and only for a space placed in a cloud, as Styles have one
  only where the craft names style types: a door to an empty room is
  worse than none. The title bar's cloud and Settings → Files → Cloud lead
  there too.

## Consequences

- What a tool or a person put in the cloud beside the works can be seen and
  brought back without leaving kilna.
- Nothing on this screen sends or frees a file. A file that lies outside the
  works on the disk goes up with **Send everything**, or by itself when new
  files are sent by themselves (ADR 0156).
- A work deleted leaves its folder behind, and what the cloud holds of it
  shows here until the folder is moved or the files go.
