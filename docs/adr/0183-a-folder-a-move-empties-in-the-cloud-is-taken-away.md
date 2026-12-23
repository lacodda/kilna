# 0183 - A folder a move empties in the cloud is taken away

Date: 2026-12-22
Status: Accepted

## Context

Since v0.257 the copy of a file moved on the disk follows it in the cloud (ADR
0152), and the folder it was in may stay there with nothing in it. The cloud
is to read like the disk without kilna (ADR 0113), and after a few months of
renamed works it was half folders of names nothing has any more.

A service may keep folders as things of their own, as MEGA does, or not at
all, as S3 does. Only the plugin knows, and only the service knows what a
folder holds this moment: a listing is a minute old when it has been read.

## Decision

1. A storage plugin may offer `prune`: the folder named goes when it holds
   nothing, then each one over it that this leaves empty, never the one named
   as the last to stay.
2. kilna asks it after a move that took the copy to another folder, up to the
   space's own folder in the cloud.
3. Reading the cloud whole asks it for each empty folder the disk does not
   have, and says how many went. One the disk has too stays, empty in both.
   kilna's own corner is not touched.
4. A `prune` that fails is written in the log. The move stands: the file is
   where it belongs, and an empty folder loses nothing.

## Consequences

- A plugin that does not offer it leaves folders as it did.
- An empty folder a person made in the cloud by hand, under the space's
  folder, goes at the next reading unless the disk has it.
