# 0096 — A media file is what its container holds

Date: 2026-12-07
Status: Accepted

## Context

Until v0.177 kilna told a track from a picture from a video by the file's
extension, in four places with four copies of the same lists: the role a file
is taken as (`actions::media`), the batch matcher, the catalogue's media chips
(`work::media`) and the armed receiver. An extension says enough for most
files, but not for a video container. A generator that hands a track over in
a box made for videos - an `.mp4` holding sound and no picture - got that
track counted as a video: the work showed under *No audio* while holding its
track, the matcher offered it as a video, and taking it in as the track was
refused as the wrong kind (wish 8223 p.4).

Two ways to read what a container holds were open: start `ffprobe`, which a
cutter plugin may bring but kilna itself does not, or read the container's
own index of tracks.

## Decision

**One module, `media_kind`, says what a file is**, and every place that asked
an extension asks it.

- `by_name` reads the extension, from one list each of tracks, pictures and
  videos.
- `of_file` reads the extension and, for a video container, the tracks it
  lists: sound and no picture make it a track. A file that does not read that
  way - an `.avi`, a broken or half-written download - is what its name says.
- The tracks are read from the index, never from the media: the `hdlr` box of
  each `trak` in an ISO media file (`.mp4`, `.mov`, `.m4v`), and the
  `TrackType` of each `TrackEntry` in a Matroska one (`.mkv`, `.webm`). Only
  box and element headers are read, a few small reads per file, with a bound
  on how many headers a walk takes, so a broken file ends the walk instead of
  looping.

`MediaRole::fits` takes a path and asks `of_file`. The receiver first asks
`may_fit` of a name - a track may arrive in a video's box - and reads the file
only once it has stopped growing.

## Consequences

- A track saved as an `.mp4` of sound alone is a track everywhere at once: in
  the chips, in the matcher's table, for the receiver, and when it is taken
  in as a work's track.
- No new dependency and no external process: the reader is about two hundred
  lines with its tests, against `ffprobe` that kilna does not ship.
- Asking `of_file` of a picture or a track costs nothing more than the name.
  A video container costs a few reads; the chips ask it for every file of
  every work only while one of them is on.
- A container kilna does not read stays a video. Reading another one is a
  function beside the two, not a change to anyone who asks.
