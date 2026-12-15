# 0119 - A file is carried in the window and dragged out past its edge

Date: 2026-12-15
Status: Accepted

## Context

The Files tab took files in - picked, dropped, pasted onto notes - but gave
nothing out: a finished take went to an editor's timeline or a chat by
**Show where it lies** and a second drag from the file manager. Moving a file
between the work's folders was a menu and a typed path. A clip in the viewer
said nothing of itself but its size on disk, and a frame worth a cover had to
be grabbed with another program and brought back.

Two constraints shape every answer here:

- **The window does not own drag and drop.** Tauri takes files dropped on the
  window before the page sees them, and in WebView2 the page's own HTML5 drag
  never reaches another program as files. Since v0.189 a picture is carried
  onto the cover by the pointer's own events for that reason.
- **The core runs no ffmpeg** (decision of 2026-09-11): a cutter's ffmpeg
  lives in a plugin, where a person chose to install it.

## Decision

**One carry, three landings.** Every file of the tab is carried by the
pointer, not by HTML5 drag: pressed, moved past a dead zone, let go. Where it
is let go decides what happens:

- on the cover, a picture the work can wear is worn (as before);
- on a folder's group, while the tab is gathered by folder, the file - and
  the files chosen with it - move there by the same gesture as **Into a
  folder…** (`file.moveAll`), so one **Undo** takes it back. The top of the
  work's folder is a folder too: `into` may be empty;
- past the window's edge, the carry stops and hands the paths to the backend,
  which starts the **system's** drag - OLE on Windows, AppKit on macOS, GTK
  on Linux - through the `drag` crate, on the main thread, while the button is
  still down. The other program takes a copy.

While a carry is out, the window ignores the drop events of its own files, so
a slip of the hand back over kilna attaches nothing. The picture under the
pointer is a 96 px PNG drawn by the window, waited for 120 ms at most; the
backend takes only PNG bytes and falls back to the app's icon, since an
image AppKit cannot read panics the drag on macOS.

**A clip's facts are read from its header, in the core.** `media_facts`
reads MP4 and QuickTime boxes (`mvhd`, each track's `hdlr` and first sample
description), WAV chunks, FLAC's STREAMINFO and an MP3's first frame with its
Xing or VBRI count. Every fact is optional: a container it does not read, or
a header that does not add up, says nothing rather than something wrong. The
viewer fills what is left from the `<video>` element - its picture's size and
its length - so a WebM still says those.

**A frame becomes a cover by the same path as a pasted picture.** The viewer
draws the frame the clip is stopped at, at the clip's own size, as a JPEG at
0.95 - a frame has been through one encoder already, and a PNG of a 4K frame
is tens of megabytes for no gain - and brings it in as the cover through
`paste_asset`, so a frame the space already has is asked about, as any file
is. Its name says the clip and the moment.

**Ctrl+V brings a picture in** on the Files tab, by the same path; a paste
into a text box stays the box's.

## Consequences

- A program whose window lies over kilna's is reached by going past kilna's
  edge first: the handover happens at the edge, not over the other window.
- Moving by carrying needs the tab gathered by folder: in the gathering by
  type there is no folder to let go on. The menu's **Into a folder…** works in
  both.
- MKV, AVI and Ogg are not read by the core; the viewer says what the window
  learns of them, and nothing for one it cannot play.
- The `drag` crate pins `windows` 0.52 alongside the version Tauri uses on
  Windows. It is one more copy in the build, accepted for a drag that is the
  system's own on all three systems.
