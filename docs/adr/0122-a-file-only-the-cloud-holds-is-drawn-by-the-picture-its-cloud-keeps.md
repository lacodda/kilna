# 0122 - A file only the cloud holds is drawn by the picture its cloud keeps

Date: 2026-12-17
Status: Accepted

## Context

ADR 0113 keeps a picture of a file kilna frees: the window draws it from
the file as it leaves, and the tile keeps it while the file is away. A file
kilna did not free has none. **Take what is there** finds files the cloud
holds that this disk never had - sent from another machine, or put there
before the space had a cloud - and each became a tile of a cloud icon with
its extension under it. A channel's archive moved to the cloud is a few
thousand such tiles, scene pictures and frames of clips alike, and the only
way to see what one is was to download it.

The services keep pictures of their own. MEGA keeps a thumbnail (a square of
200 px, about 8 KB) and a preview (up to 1000 px, about 70 KB) of a picture,
and of a video a frame of it, whenever the client that sent the file made
them - MEGAsync and MEGAcmd do. MEGAcmd's `thumbnail` and `preview` bring
them without the file, in a second or two each.

## Decision

**A storage plugin may offer more than the six commands, and names what it
offers.** The manifest's storage block gains `offers`, a list of command
names: `"storage": { "service": "MEGA", "offers": ["picture"] }`. kilna asks
a plugin only what it names; a plugin written before says nothing more, and
nothing more is asked of it - its files keep their icons. Asking blind and
reading "unknown command" back would cost a process for every file of an
archive and make a refusal mean two things.

**`picture`** is asked with `remote`, `size` - `thumb` or `preview` - and
`local`, and answers with the picture written there, named in `files`. A
file the service keeps no picture of - a sound, a text, a file sent by a
client that made none - is answered with no file, and that is no failure.
As with every storage command, the answer is not taken on its word: the
picture takes its place only once kilna reads it there as a JPEG, PNG or
WebP, written beside its place first so a tile never draws half of one.

**The small picture is the tile's.** It is kept where the picture of a freed
file is kept, under the same name, and the record of the cloud says it is
there and when the cloud was asked. A runner of its own asks for them in the
background, one at a time beside the transfers: the files the window shows
first, then the rest in the order of their steps, after **Take what is
there** and whenever the space is opened. Only a picture or a video only the
cloud holds is asked about. An answer of none is written down too, so a
file is asked about once; a file of another size in the cloud is another
file, and its picture is let go and asked for again. A failed call is not
retried while the space is open, and the runner rests a minute after one, so
a cloud that cannot be reached is not asked a few thousand times in a row.

**The large picture is the viewer's.** A click on a file only the cloud
holds opens it in the viewer, as any file is opened, with its preview drawn
large and **Download** beside it - no longer a download at once. The
arrows page through the folder, the cloud's files among the disk's. Large
pictures are kept in the space's own files, the 200 last looked at.

MEGA's thumbnail is a square cut from the middle of the picture, where a
tile otherwise shows a picture whole. It is taken all the same: it is
eight times lighter than the preview, it says what the file is, and the
whole picture is one click away.

## Consequences

- An archive taken from the cloud fills in its pictures over an hour or two
  of the window being open, without a file brought down.
- MEGAcmd's server turns clients away when too many call at once, and
  transfers fail with them. `kilna-plugin-mega` 0.3.0 runs at most two
  MEGAcmd calls at once, across every copy of it, and asks again a call that
  was turned away; kilna's two runners stay within that.
- The pictures of a file the cloud no longer holds go when **Take what is
  there** forgets it.
- The protocol's way to offer more is the same for what comes next, such
  as moving a file inside the cloud.
