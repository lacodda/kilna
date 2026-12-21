# 0154 — a picture drawn small is drawn from a small copy

Date: 2026-12-21
Status: Accepted

## Context

A cover, a portrait or a style's reference is drawn small almost
everywhere: a chip on the calendar, a tile in the catalogue's gallery, an
avatar in a list. Each was drawn from its file, through the `asset`
scheme. A cover a generator made is four thousand pixels on its shorter
side; the webview decodes all of it to show sixty, and keeps it decoded
while the screen is open.

Measured on a copy of a real space of 492 works, the calendar's month -
thirty-nine covers - took the webview to 1.8-2.3 GB of memory, against
0.5-0.6 GB with nothing open, and its pictures took 1.0-1.5 s to arrive.

## Decision

**A picture drawn small is drawn from a small copy of it, made once and
kept in the machine's cache; only the viewer, and what is judged rather
than glanced at, draws the file itself.**

- **The copy is made in Rust, as lossy WebP**, the original scaled down
  until its shorter side is one of five sizes: 128, 256, 384, 576 and 768
  pixels. A size asked for between two takes the next one up, so a
  picture has few copies however many boxes draw it.
- **It is served by a scheme of its own, `thumb`**, beside `asset`: the
  URL is the file's path and the size asked for. The scheme hands out only
  a file the `asset` scheme would - the same scope, granted the same way -
  and refuses a path that climbs.
- **The window says the size, the scheme picks the copy.** A box asks for
  its own size in CSS pixels, times the screen's density: the longer side
  of a box a picture fills, the shorter side of one it is shown whole in.
  `thumbSrc(path, across)` builds the URL; `useCovers(across)`,
  `MediaPreview` and `Picture` take the size as a required argument, so a
  new place cannot forget to say it.
- **A copy is named by what it was made of**: the file's path, its size,
  when it was written and the size of the copy. A file changed on the disk
  is a new file to the cache, and the old copy is swept away unread.
- **The cache is the machine's, not the space's.** It lies in the system's
  cache folder (`%LOCALAPPDATA%\com.lacodda.kilna\thumbs` on Windows), or
  in `cache/thumbs` beside the folder of data for a portable copy and for a
  rehearsal on a folder of its own. It is never in a space and never under
  a media folder: nothing carries it, backs it up or sends it to a cloud,
  and throwing it away costs only the time to make it again.
- **New pictures are made at once, old ones as they are asked for.** A
  file that arrives is handed to a background thread that makes its chip
  and tile sizes from one decoding; a picture attached before this version
  is made the first time a box asks for it. At most three pictures are
  decoded at once, so a screen of a hundred tiles does not hold a hundred
  decoded originals in memory while it fills.
- **What a copy cannot help is drawn as it is**: a picture already as small
  as the size asked for, an animated GIF, a format no decoder here reads
  (AVIF, HEIC, SVG), and a file the decoder fails on, which the webview may
  still read. The scheme answers with the file itself, by its type.
- **A copy not asked for in sixty days goes**, swept when the app starts.
  A copy read is marked as read at most once a week: marking is a write.
- **The window asks again rather than trusting what it holds**: every
  answer carries the copy's name as its ETag and `no-cache`, and a copy the
  window already holds is answered with `304` and nothing else.

## Consequences

- On the same copy, the calendar's month holds 0.8 GB instead of
  1.8-2.3 GB, and its pictures arrive in 0.3 s instead of 1.0-1.5 s. The
  catalogue's gallery of shorts shows its first row in 0.25-0.3 s instead
  of 0.35-0.55 s; its rows were already drawn only as they scroll into
  view, so its memory stayed where it was. The thirty-nine copies take
  2 MB of the cache.
- The first time a screen shows pictures attached before this version, it
  waits while their copies are made: the month took 2.3 s, once.
- The viewer, a result to keep or throw away, the cover's own stage and
  what reads a picture's pixels (the frame of a short, the cut of a video,
  copying a picture) still take the file itself: there the original is the
  point.
- Five sizes and a cache keyed by path mean a picture moved on the disk is
  made again at its new place; the copy at the old one goes with the sweep.
- `image` (JPEG, PNG, WebP, BMP, TIFF) and `webp` (libwebp) are built into
  the app; in development they are built optimised, since unoptimised
  decoding takes seconds.
