# 0111 - A space says how it keeps its files

Date: 2026-12-14
Status: Accepted

## Context

Since v0.164 a file brought into a work goes to the work's folder, and
since v0.190 a file the work already has is not brought in again (ADR
0110). How that happened was kilna's alone to say:

- **Where.** A cover went to `images/`, a candidate to `candidates/`,
  everything else to `raw/`. A space that keeps its takes in `audio/` and
  its clips in `video/` had to move them by hand after every drop.
- **What it is called.** A file kept the name it arrived under. A
  generator's name says nothing of the work: `img_7fc71227.png`,
  `take [0m00s-5m05s] 4x.wav`. A folder of such names is unreadable once
  it holds thirty of them, and the person renamed them by hand.
- **Copy or move.** Every file was copied. A take recorded into a
  downloads folder for this work and no other stayed there as a second
  copy.
- **What is listed.** A generator's sidecar (`*.alignment.json`) and a
  half-downloaded file (`*.part`) stood in the list beside the work's
  files.
- **A file of another work.** ADR 0110 compares an arrival only with the
  work's own files. The same backdrop brought into a second work was
  copied again: twice the disk, and no sign that it was the same file.

Each of these is a habit of the space, not of a work: a music channel and a
video channel keep their files differently, and one person keeps both.

## Decision

**A space says how it keeps its works' files, in its profile, under
`files`, edited in Settings → Files beside the media folder.**

- **The view the Files tab opens in.** The person's own view, once chosen
  on this machine, stands over it. Before v0.191 the view was kept with the
  rest of the tab's look; a view other than the old default there counts
  as chosen, so no one's view changes under them.
- **What is never listed.** Names and masks with `*` and `?`, read by the
  same matcher as the folder templates. The system's own names
  (`desktop.ini`, `Thumbs.db`, names starting with a dot) are hidden
  always, as before. The duplicates reading skips what is hidden as well.
- **Copy or move.** A file moved is taken from where it was, unless the
  space records it there: a file another record names is copied all the
  same, so no record loses its file. A failed record moves the file back.
- **The subfolder for each role.** Cover, cover candidate, video, audio,
  and everything else. A step that climbs (`..`) or holds what no folder
  name may is passed over, so a profile cannot send a file out of the
  work's folder.
- **The name, by a template.** `{title} - {role} {n}` by default. The
  variables are `{title}`, `{kind}`, `{role}`, `{n}` (the first free
  number, two digits), `{date}` (today on this machine) and `{original}`
  (the name it arrived under). A template typed in Russian names files as
  the same one in English does: the variables are read in every language
  the window speaks. An unknown variable is left as written, and the
  settings say which. A template with no `{n}` gets ` (2)`, ` (3)` when
  names meet.
- **The language of the role.** The role is a word (`cover`, `still`,
  `audio`), said in the language the space pins or, by default, the
  window's. The window tells the backend its language as it starts and on
  every change. A process with no window - the MCP server, an agent - says
  roles in English unless the space pins a language. The words are the
  backend's, held to every locale by a test.
- **The generators' tails.** UUIDs, hex ids, time ranges like
  `[0m00s-5m05s]`, `-cloud-xxx`, and upscale marks like `4x` come off the
  original name, so `{original}` and a name kept as it arrived read
  cleanly.
- **A file the space already has.** Where to look - the work (as in v0.190)
  or the whole space, every work's files and the whole media folder - and
  what to do: leave it out (as in v0.190), ask, or link it in. A link is a
  hard link: the work gets a name of its own and the disk holds the bytes
  once. Where a hard link cannot be made (another volume, a file system
  without them), the file is copied. Linking a file the work itself has
  makes no sense, so linking needs the space as the scope.
- **Asking.** A refusal carries `ask`. The window asks once for a batch:
  leave out, bring a copy, or link in (offered only when every file asked
  about is another work's). The answer is sent back with the same files as
  `twin`. Every screen that brings files into a work - the Files tab, a
  catalogue row, a cover's candidates, a frame's results - does this
  through one hook, so none of them answers differently.
- **A shared folder's files follow a rename.** In a folder several works
  share (a kind's `files_named`), a file is named after its work. Renaming
  the work leaves those files under the old title, where the work no longer
  finds them. The question kilna asks after a rename - whether to move the
  folders the old title named (ADR 0091) - now lists these files too, each
  renamed with what followed the old name kept: `Low Tide (2).wav` becomes
  `High Tide (2).wav`. Another work's files stay, a file whose new name is
  taken keeps the old one, and a record naming a renamed file follows it.
- **Naming a work's files again.** **Name by template** on the Files tab
  shows each file of the work's folder as it is called and as the template
  calls it, and renames exactly what it showed, as one gesture: one undo
  puts every name back. A file named by the template already is left alone.
  The file the work is finished as is not renamed. A folder shared by
  several works is refused (`naming.sharedFolder`): its names belong to more
  than one work, and "nothing to rename" would not be true.
  The plan is checked again before anything moves: a file gone or a name
  taken since refuses the whole renaming, and nothing is renamed.

A space that said nothing has kilna's own way, which names new files by the
template. That is a change from v0.190 for every space, and it is meant:
there are no other users to keep the old names for, and the old names were
the problem.

## Consequences

- A new file's name says which work it is of and what it is, in the
  space's language, and sorts by its number.
- The same bytes can now be in two works without being on the disk twice.
  A hard-linked file is one file under two names: changing it in one work
  changes it in the other. That is what a shared backdrop is for; a person
  who wants a copy chooses **Bring a copy**.
- Moving a file in is never the default. A space opts into it, and a file
  the space records elsewhere is never moved.
- The media folder and the reading for duplicates across the space moved
  from Settings → Data to Settings → Files. What stays in Data is about the
  database: backups, history, the log, what comes in from elsewhere.
- A shared folder's files follow a rename of their work (wish 9723), the
  same way its folders do since v0.172: asked after the rename, on the
  person's disk, with no undo of its own.
