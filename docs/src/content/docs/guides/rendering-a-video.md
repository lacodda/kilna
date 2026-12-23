---
title: Rendering a video
description: Install the simple-video plugin and render a work's cover over its track into a video in its folder - by a preset or by the work's own timeline, wide, tall or square - render any picture and track from disk on the Tools screen, and measure how loud the track is.
---

kilna keeps a work's track and its cover, and never opens a video itself. A
simple video - the cover, or a short loop, over the track - is made by a
plugin, [kilna-plugin-simple-video](https://github.com/lacodda/kilna-plugin-simple-video)
(v0.148): **Render the video** on a work, and `<title>.mp4` lies in the
work's folder, where kilna finds it as the work's
[finished file](/kilna/guides/files-and-covers/#the-finished-file) when the
kind's rule would not find one by itself.

## Installing it

1. Install **ffmpeg**, which brings **ffprobe** with it (`winget install
   Gyan.FFmpeg` on Windows). Without them kilna lists the plugin with the
   reason instead of its buttons.
2. Install the plugin. On Windows, in PowerShell:

   ```powershell
   irm https://raw.githubusercontent.com/lacodda/kilna-plugin-simple-video/main/tools/install.ps1 | iex
   ```

   On macOS and Linux:

   ```sh
   curl -fsSL https://raw.githubusercontent.com/lacodda/kilna-plugin-simple-video/main/tools/install.sh | sh
   ```

3. In **Settings → Plugins** it stands with its three commands and its
   settings: the preset, the codec, the quality, the frames a second, the
   loudness, the fades.

While it is missing or turned off, the Build tab and the **Tools** screen say
so with a link to **Settings → Plugins**, and the tools list marks the simple
video as off.

## Rendering

**Render the video** stands in the head of a work's Overview. It takes:

- **the picture** - the work's cover: a still, or a loop that plays over and
  over for as long as the video runs, fitted into the frame over black
  unless the work's timeline frames it otherwise (see
  [the frame](#the-frame));
- **the track** - the work's finished file when it is a track, or else the
  newest track on its Files tab, or else the finished track of the work it
  is made from: a clip renders over the song's audio.

The video goes to the work's folder, which it has once the workspace's media
folder is chosen; until then it goes to the folder the plugin's setting
**Where a video goes when the work has no folder** names.

Two presets:

| Preset | Frame | What it is for |
| --- | --- | --- |
| **Stream, 1080p** | 1920x1080 | A channel that publishes often: the fastest encode, a still picture, AAC at 192k, a six-second fade to black and silence at the end. |
| **Master, 4K** | 3840x2160 | A master: a slower encode, AAC at 320k, the file's index at its front so it plays while it arrives. |

**Bring the sound to the loudness** brings the track to -14 LUFS - what
YouTube and Spotify play at - with its peaks under -1 dBTP.

## The Build tab

Since v0.149 a work that goes out itself - a clip, an audio release, a
short - has a **Build** tab while the plugin is installed and on. It lays the
video out on two tracks:

- **V1 - the picture**: the cover, a still or a loop, and the bar of the
  whole video - the picture held **before the sound**, the sound, the picture
  held **after** it - with its fades **from black** and **to black** drawn
  on it; the frame's shape and how the picture takes it (see
  [the frame](#the-frame)).
- **A1 - the sound**: the track's waveform, what plays lit and the rest
  dimmed. Drag an edge of the lit part to trim it, or type **From** and
  **To**; its **fade in** and **fade out** drawn on it; its **gain**, from
  -24 to +18 dB,
  by the slider or a decibel at a time. **Optimal loudness** measures the
  track and sets the gain that brings it to the loudness set in the plugin
  (-14 LUFS unless set otherwise); the gain says **clips** in red when the
  track's peaks would go over full scale.

The track is the work's finished file when that is a sound, else the newest
one attached to it, else the newest lying in its folder (v0.180) - what is in
`candidates` is still to be chosen from, and is not taken - else the finished
track of what it is made from. A track this window cannot decode has no
waveform and no preview, and the timeline is laid on the length its own file
says (v0.180); the render reads the track either way.

### Fades on the tracks

Since v0.176 a fade is set on the track itself, not typed as a number. The
stretch that fades is shaded from the corner of the track to a handle on its
top edge, which says how long the fade is:

- drag a handle along the track - from black and fade in grow to the right,
  to black and fade out to the left;
- or focus it with Tab and move it with the arrows, a tenth of a second a
  press, a second with **Shift**; **Home** takes the fade away, **End** makes
  it as long as it can be;
- a double click, or **Delete**, gives the fade back to the plugin's
  settings.

A reader hears each handle as a slider named for its fade, with its length
in seconds.

### The frame

Since v0.176 a video need not be wide. **Frame** is its shape -
**16:9**, **9:16** for a vertical video, or **1:1** - and **Fit** is how a
picture of another shape takes it:

| Fit | What the frame shows |
| --- | --- |
| **Whole, over black** | The whole picture, with black bars where it does not reach. The default, and what every render did before v0.176. |
| **Whole, over its blur** | The whole picture, over a blurred copy of itself stretched to fill the frame - the usual way a wide cover goes into a vertical video. |
| **Cropped to fill** | The picture enlarged until it fills the frame, what stands outside cut off. |

The preset gives the frame's short side - 1080 for **Stream, 1080p**, 2160
for **Master, 4K** - so a vertical stream video is 1080x1920. The preview
draws the frame in its shape and with its fit.

**Preview** plays it all before anything is rendered - the picture with its
fades, the sound with its trim, gain and fades - by the button or the space
bar, and the slider under it goes to any second.

What is set is kept in the work's fields under `simple_video`, a moment after
the last change, as an ordinary edit: undo takes it back. It is the shape the
plugin renders by - see
[the plugin's README](https://github.com/lacodda/kilna-plugin-simple-video#the-works-own-timeline)
- so the preview is what the render makes. **Render the video** runs the
render, with its progress and **Stop**.

**Render by the preset** is the same render with no editor, marked in
Settings as **for many works at once**: a render that needs nothing but the
preset, or each work's own timeline.

### Templates

The same loop under many tracks wants the same frame, fades and holds each
time. Since v1.36 **Templates**, at the top of the picture's track, keeps them:
**Keep these settings as a template…** gives what is set now a name, and a
press on the name lays it over another video, here and on the Tools screen. The
trim and the gain belong to one track and are not in a template. What a
template does not set goes back to the plugin's settings. Templates are kept on
this computer.

## From files on disk: the Tools screen

Not every video belongs to a work. **Tools → Simple video** (v0.176), in the
rail beside the calendar, renders a picture and a track straight from the
disk:

1. Drop a picture or a loop and a track onto the screen, or press **Choose a
   picture…** and **Choose a track…**. A file of any other kind is named and
   left out; the endings taken are the ones the Build tab finds a work's
   files by.
2. Set the two tracks exactly as on the Build tab: the frame and the fit,
   the picture before and after the sound, the trim, the fades, the gain -
   **Optimal loudness** measures the track as it measures a work's.
3. Under **Where it goes**, choose **Into a file** and name it - `.mp4` is
   added when the name has no ending - or **Into a work** and pick one that
   goes out itself: the video goes to the work's folder, as a render on the
   work would.
4. **Render the video**. When it is done, the message offers **Show in
   folder** for a file, or **Open the work** for a work.

What is set here is kept while the window is open, so a look at another
screen loses nothing, and nowhere after: a simple video from files is a
one-off. To keep a timeline, render from a
work's Build tab, or keep its settings as a [template](#templates).

## In your language

Since v0.176 kilna tells the plugin the language the window is read in, and
the plugin answers in it: its progress, what it says when a render is done
and why one failed. The simple-video plugin speaks English and Russian, and
English for any other language.

## Measuring the loudness

**Measure the loudness** reads the track once and keeps what it found in the
work's fields, under `audio_loudness`: its integrated loudness, its true
peak, its range, and how many dB it is from the loudness set. Nothing of the
track is changed.
